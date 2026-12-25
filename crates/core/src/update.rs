//! Whether there is a newer version of Elg, and installing it (spec 2d).
//! The app asks GitHub's public list of its releases, at most once a day,
//! unless the user turned that off; the question carries nothing of the
//! user's.  Only when the user says so is the new version downloaded, and it
//! is installed only if its manifest is signed with Elg's own key and the
//! download is the file the manifest names.  The key is kept off GitHub, so
//! whoever could change a release there still could not sign one.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Where the releases are listed, and where a newer one is downloaded from.
const RELEASES: &str = "https://api.github.com/repos/mmichelli/elg/releases?per_page=30";
const FILES: &str = "https://github.com/mmichelli/elg/releases/download";
const LATEST: &str = "https://github.com/mmichelli/elg/releases/latest/download";
pub const DOWNLOAD: &str = "https://elg.michelli.no/download/";
/// The public half of the key releases are signed with (Ed25519).
const KEY: [u8; 32] = [0xcf, 0x7a, 0xcd, 0x50, 0x20, 0x2c, 0x4b, 0x47, 0xbc, 0x67, 0x38, 0x7a, 0xa4, 0x4b, 0x68, 0xae,
                       0xf0, 0xd2, 0xcb, 0x3f, 0x4a, 0x67, 0xb1, 0xb3, 0xcf, 0x8c, 0x29, 0xcc, 0x04, 0x1e, 0xa5, 0x80];
/// What a release of this platform is downloaded as.
const ASSET: &str = if cfg!(target_os = "macos") { "Elg.dmg" } else if cfg!(windows) { "Elg-Setup.exe" } else { "elg-linux-x86_64.tar.gz" };
const DAY: i64 = 24 * 60 * 60;

/// A newer version, and whether its release is signed so it can be installed from the app.
#[derive(Debug, Clone, PartialEq)]
pub struct Newer { pub version: String, pub signed: bool }

/// When the app last asked, and what the newest version was then.
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Asked { at: i64, newest: String, #[serde(default)] signed: bool }

/// A release's signed list of its files and their sha256.
#[derive(serde::Deserialize)]
struct Manifest { version: String, files: std::collections::HashMap<String, String> }

/// The newer version there is, if any.  `ask` is put to GitHub only when a
/// day has passed since the last time; its answer is kept.
pub fn available(data: &Path, ask: impl FnOnce() -> Option<(String, bool)>) -> Option<Newer> {
    if !crate::Transcriber::load(data).ask_for_updates { return None }
    let file = data.join("update.json");
    let mut asked: Asked = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let now = chrono::Utc::now().timestamp();
    if due(asked.at, now) {
        asked.at = now;
        if let Some((v, signed)) = ask() {
            if v != asked.newest { let _ = std::fs::remove_file(data.join("update.tried")); }
            asked.newest = v; asked.signed = signed
        }
        let _ = crate::write_atomic(&file, &serde_json::to_vec(&asked).unwrap_or_default());
    }
    if !later(env!("CARGO_PKG_VERSION"), &asked.newest) {
        // Nothing newer: what was downloaded to get here has done its work.
        let _ = std::fs::remove_dir_all(data.join("update"));
        let _ = std::fs::remove_file(data.join("update.tried"));
        return None;
    }
    // An install of this version was started and the old one is running still:
    // it did not take here, so it is left to the website and not offered again.
    let signed = asked.signed && !data.join("update.tried").exists();
    Some(Newer { version: asked.newest, signed })
}

/// Ask GitHub for the newest version, with the system's `curl`.  Run it off
/// the window's thread: it can take seconds, or time out.
/// GitHub's list turns away a network that has asked it too often in the
/// hour, an office behind one address say: then the newest release's own
/// signed list of files is read, which has no such limit.
pub fn ask() -> Option<(String, bool)> {
    let get = |args: &[&str]| curl(30, args).output().ok().filter(|o| o.status.success()).map(|o| o.stdout);
    get(&["-H", "Accept: application/vnd.github+json", RELEASES]).and_then(|list| newest_release(&String::from_utf8_lossy(&list)))
        .or_else(|| from_manifest(&get(&[&format!("{LATEST}/update.json")])?, &get(&[&format!("{LATEST}/update.json.sig")])?))
}

/// Whether this copy of Elg is one the app can replace itself: one installed
/// from the release, not by a package manager, which keeps its own.
pub fn can_install() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    if cfg!(target_os = "macos") { exe.ancestors().any(|a| a.extension().is_some_and(|e| e == "app")) }
    else if cfg!(windows) { true }
    // The home folder as it really is: on some systems /home is a link to elsewhere.
    else { std::env::var_os("HOME").and_then(|h| std::fs::canonicalize(h).ok()).is_some_and(|h| exe.starts_with(h.join(".local/lib/elg"))) }
}

/// Download the version the user asked for into the data folder, and give
/// the file once it is shown to be the one Elg signed.
pub fn fetch(data: &Path, version: &str) -> Result<PathBuf, String> {
    const FAILED: &str = "The update couldn't be downloaded. Try again later, or get it from the website.";
    if parts(version).is_none() { return Err(FAILED.into()) }
    let dir = data.join("update");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|_| FAILED)?;
    let get = |name: &str| -> Result<PathBuf, String> {
        let to = dir.join(name);
        let ok = curl(30 * 60, &["-o", &to.to_string_lossy(), &format!("{FILES}/v{version}/{name}")]).status().is_ok_and(|s| s.success());
        if ok { Ok(to) } else { Err(FAILED.into()) }
    };
    let (manifest, sig) = (std::fs::read(get("update.json")?).map_err(|_| FAILED)?, std::fs::read(get("update.json.sig")?).map_err(|_| FAILED)?);
    let m = checked(&manifest, &sig, &KEY, version)?;
    let want = m.files.get(ASSET).ok_or(FAILED)?;
    let file = get(ASSET)?;
    if !same(&file, want) { let _ = std::fs::remove_file(&file); return Err(UNSIGNED.into()) }
    Ok(file)
}

const UNSIGNED: &str = "The update didn't come from Elg, so it wasn't installed.";
/// What "Update now" waits for, if anything.  A meeting that is open, or whose notes are
/// being written, comes first: closing it is in the user's hands.  Then the first download.
pub fn waits(meeting: bool, downloading: bool) -> Option<&'static str> {
    if meeting { Some("You can update once the meeting is closed and its notes are written.") }
    else if downloading { Some("You can update once the download is finished.") }
    else { None }
}

/// Install a downloaded update and start the new version.  The caller quits
/// straight after: on Linux and the Mac the install waits for this app,
/// process `pid`, to have gone; on Windows the installer closes it.
pub fn install(file: &Path, pid: u32) -> Result<(), String> {
    const FAILED: &str = "The update couldn't be installed. Get it from the website instead.";
    let _ = std::fs::write(tried(file), "");
    if cfg!(windows) {
        // The installer closes this app, puts the new one in its place, and starts it.
        // Closing is forced: without that it gives up when anything of Elg's is still
        // running, the MCP server an assistant holds say, and leaves Elg closed and
        // not updated (the "Windows update" workflow shows both).
        let mut c = Command::new(file);
        c.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS", "/FORCECLOSEAPPLICATIONS"]);
        return c.spawn().map(|_| ()).map_err(|_| FAILED.into());
    }
    let script = if cfg!(target_os = "macos") {
        let exe = std::env::current_exe().map_err(|_| FAILED)?;
        mac_script(pid, file, exe.ancestors().find(|a| a.extension().is_some_and(|e| e == "app")).ok_or(FAILED)?)
    } else {
        linux_script(pid, file, Path::new(&std::env::var_os("HOME").ok_or(FAILED)?))
    };
    Command::new("sh").args(["-c", &script]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
        .spawn().map(|_| ()).map_err(|_| FAILED.into())
}

/// The start of an install script: wait until process `pid` has gone.
fn gone(pid: u32) -> String { format!("while kill -0 {pid} 2>/dev/null; do sleep 0.5; done") }

/// What installs a downloaded disk image over the Mac app at `app` once
/// process `pid` has gone, and starts the app again.  The old app is moved
/// aside first and put back if the copy fails, so there is always a whole one.
fn mac_script(pid: u32, file: &Path, app: &Path) -> String {
    format!("{wait}; if hdiutil attach -nobrowse -readonly -mountpoint {m} {f}; then rm -rf {a}.old; \
             if mv {a} {a}.old; then ditto {m}/Elg.app {a} && rm -rf {a}.old || {{ rm -rf {a}; mv {a}.old {a}; }}; fi; \
             hdiutil detach {m} -quiet; fi; open {a}",
        wait = gone(pid), m = quote(&file.with_extension("mount")), f = quote(file), a = quote(app))
}

/// The same for Linux: unpack the archive, run its installer, and start
/// what is installed under `home`, the new version or, if that failed, the old.
fn linux_script(pid: u32, file: &Path, home: &Path) -> String {
    format!("{wait}; rm -rf {t} && mkdir -p {t} && tar -xzf {f} -C {t} && {t}/elg-linux-x86_64/install.sh >/dev/null; setsid {e} >/dev/null 2>&1 &",
        wait = gone(pid), t = quote(&file.with_extension("new")), f = quote(file), e = quote(&home.join(".local/lib/elg/elg")))
}

/// The mark that an install of the downloaded `file` was started.
/// It stands beside the folder the download is in, which the next download empties.
fn tried(file: &Path) -> PathBuf { file.parent().unwrap_or(file).with_extension("tried") }

/// A path in single quotes for `sh`.
fn quote(p: &Path) -> String { format!("'{}'", p.to_string_lossy().replace('\'', "'\\''")) }

/// `curl` as Elg uses it: quiet, https only, given up after `secs`, and with no window on Windows.
fn curl(secs: u32, args: &[&str]) -> Command {
    let mut c = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    c.args(["-fsSL", "--max-time", &secs.to_string(), "--proto", "=https"]).args(args).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    c
}

/// The manifest, when it is signed with `key`.
fn signed(manifest: &[u8], sig: &[u8], key: &[u8; 32]) -> Result<Manifest, String> {
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};
    let sig = Signature::from_slice(sig).map_err(|_| UNSIGNED)?;
    VerifyingKey::from_bytes(key).and_then(|k| k.verify(manifest, &sig)).map_err(|_| UNSIGNED)?;
    serde_json::from_slice(manifest).map_err(|_| UNSIGNED.into())
}

/// The manifest, when it is signed with `key`, is of the version asked for,
/// and that version is newer than this one.
fn checked(manifest: &[u8], sig: &[u8], key: &[u8; 32], version: &str) -> Result<Manifest, String> {
    let m = signed(manifest, sig, key)?;
    if m.version != version || !later(env!("CARGO_PKG_VERSION"), &m.version) { return Err(UNSIGNED.into()) }
    Ok(m)
}

/// Whether a file's sha256 is `hex`.
fn same(file: &Path, hex: &str) -> bool {
    use sha2::{Digest, Sha256};
    let Ok(mut f) = std::fs::File::open(file) else { return false };
    let mut h = Sha256::new();
    if std::io::copy(&mut f, &mut h).is_err() { return false }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>() == hex.to_ascii_lowercase()
}

/// Whether a day has passed since the app last asked.  A time of asking
/// that lies more than a day ahead is a clock that was wrong, and counts for nothing.
fn due(at: i64, now: i64) -> bool { now - at >= DAY || at - now > DAY }

/// The newest release of the app in GitHub's list, and whether it is signed:
/// a "v" tag, neither a draft nor a pre-release.  The models' releases, in
/// the same list, are not.
fn newest_release(list: &str) -> Option<(String, bool)> {
    let list: Vec<serde_json::Value> = serde_json::from_str(list).ok()?;
    list.iter()
        .filter(|r| r["draft"] == false && r["prerelease"] == false)
        .filter_map(|r| {
            let v = r["tag_name"].as_str()?.strip_prefix('v')?.to_string();
            parts(&v)?;
            let signed = r["assets"].as_array().is_some_and(|a| a.iter().any(|x| x["name"] == "update.json.sig"));
            Some((v, signed))
        })
        .max_by_key(|(v, _)| parts(v))
}

/// The same from the newest release's list of its files, when Elg signed it:
/// its version, and that it is signed.
fn from_manifest(manifest: &[u8], sig: &[u8]) -> Option<(String, bool)> {
    let m = signed(manifest, sig, &KEY).ok()?;
    parts(&m.version)?;
    Some((m.version, true))
}

/// Whether `newest` is a later version than `current`.
fn later(current: &str, newest: &str) -> bool { matches!((parts(current), parts(newest)), (Some(c), Some(n)) if n > c) }

/// "0.10.2" as numbers, so 0.10 comes after 0.9.
fn parts(v: &str) -> Option<Vec<u64>> { v.split('.').map(|p| p.parse().ok()).collect() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_says_what_it_waits_for() {
        assert_eq!(waits(false, false), None, "nothing in the way");
        assert_eq!(waits(true, false), Some("You can update once the meeting is closed and its notes are written."));
        assert_eq!(waits(false, true), Some("You can update once the download is finished."));
        assert_eq!(waits(true, true), waits(true, false), "the meeting first: closing it is in the user's hands");
    }

    #[test]
    fn only_a_later_app_version_counts() {
        assert!(later("0.3.1", "0.4.0") && later("0.3.1", "0.3.2") && later("0.9.0", "0.10.0") && later("0.3.1", "1.0.0"));
        assert!(!later("0.3.1", "0.3.1") && !later("0.4.0", "0.3.9") && !later("0.3.1", "") && !later("0.3.1", "nonsense"));
    }

    use ed25519_dalek::{Signer, SigningKey};

    fn signed(manifest: &str) -> (Vec<u8>, Vec<u8>, [u8; 32]) {
        let key = SigningKey::from_bytes(&[7; 32]);
        (manifest.as_bytes().to_vec(), key.sign(manifest.as_bytes()).to_bytes().to_vec(), key.verifying_key().to_bytes())
    }

    #[test]
    fn only_a_newer_version_signed_with_our_key_is_taken() {
        let m = r#"{"version": "99.0.0", "files": {"Elg.dmg": "ab", "Elg-Setup.exe": "cd", "elg-linux-x86_64.tar.gz": "ef"}}"#;
        let (bytes, sig, key) = signed(m);
        assert_eq!(checked(&bytes, &sig, &key, "99.0.0").unwrap().files["Elg.dmg"], "ab");
        // Changed by one letter after it was signed.
        assert!(checked(m.replace("ab", "aa").as_bytes(), &sig, &key, "99.0.0").is_err());
        // Signed, but with another key.
        let (_, other, _) = { let k = SigningKey::from_bytes(&[8; 32]); (0, k.sign(m.as_bytes()).to_bytes().to_vec(), 0) };
        assert!(checked(&bytes, &other, &key, "99.0.0").is_err());
        assert!(checked(&bytes, b"short", &key, "99.0.0").is_err());
        // A signed manifest of another version than the one asked for, or of an older one, is not it.
        assert!(checked(&bytes, &sig, &key, "98.0.0").is_err());
        let (old, old_sig, key) = signed(r#"{"version": "0.0.1", "files": {}}"#);
        assert!(checked(&old, &old_sig, &key, "0.0.1").is_err(), "never back to an older version");
    }

    #[test]
    fn the_key_in_the_app_is_the_one_releases_are_signed_with() {
        // Signed with the release key by scripts/sign-release.sh's own command.
        let m = include_bytes!("../tests-data/signed-manifest.json");
        let sig = include_bytes!("../tests-data/signed-manifest.json.sig");
        assert!(checked(m, sig, &KEY, "99.0.0").is_ok());
    }

    #[test]
    fn a_download_must_be_the_file_that_was_signed() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("Elg.dmg");
        std::fs::write(&f, "hello").unwrap();
        assert!(same(&f, "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"));
        assert!(same(&f, "2CF24DBA5FB0A30E26E83B2AC5B9E29E1B161E5C1FA7425E73043362938B9824"));
        assert!(!same(&f, "00f24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"));
        assert!(!same(&t.path().join("missing"), ""));
    }

    #[test]
    fn a_release_is_offered_to_install_only_once_it_is_signed() {
        let list = r#"[{"tag_name": "v0.5.0", "draft": false, "prerelease": false, "assets": [{"name": "Elg.dmg"}, {"name": "update.json"}, {"name": "update.json.sig"}]},
                       {"tag_name": "v0.4.0", "draft": false, "prerelease": false, "assets": [{"name": "Elg.dmg"}]}]"#;
        assert_eq!(newest_release(list), Some(("0.5.0".into(), true)));
        let unsigned = r#"[{"tag_name": "v0.4.0", "draft": false, "prerelease": false, "assets": [{"name": "Elg.dmg"}]}]"#;
        assert_eq!(newest_release(unsigned), Some(("0.4.0".into(), false)));
    }

    #[test]
    fn the_newest_app_release_is_read_from_the_list_and_model_releases_are_not_it() {
        let list = r#"[
            {"tag_name": "meaning-2", "draft": false, "prerelease": false},
            {"tag_name": "v0.5.0", "draft": true, "prerelease": false},
            {"tag_name": "v0.4.1-rc1", "draft": false, "prerelease": true},
            {"tag_name": "v0.4.0", "draft": false, "prerelease": false},
            {"tag_name": "v0.3.1", "draft": false, "prerelease": false}]"#;
        assert_eq!(newest_release(list), Some(("0.4.0".into(), false)));
        assert_eq!(newest_release("<html>rate limited</html>"), None);
        assert_eq!(newest_release("[]"), None);
    }

    #[test]
    fn it_asks_at_most_once_a_day_and_never_when_turned_off() {
        let day = 24 * 60 * 60;
        assert!(due(0, 1_000_000));
        assert!(!due(1_000_000, 1_000_000 + day - 1));
        assert!(due(1_000_000, 1_000_000 + day));
        // A clock set back does not make it ask again and again.
        assert!(!due(1_000_000, 999_000));
        // But one that was far ahead when it asked, and has been put right, does not keep it silent for years.
        assert!(due(1_000_000 + 10 * day, 1_000_000));
        let t = tempfile::tempdir().unwrap();
        let mut s = crate::Transcriber::default();
        assert!(s.ask_for_updates, "on until the user turns it off");
        s.ask_for_updates = false;
        s.save(t.path()).unwrap();
        assert_eq!(available(t.path(), || panic!("asked although it was turned off")), None);
    }

    #[test]
    fn the_answer_is_kept_for_the_day_and_shown_only_when_newer() {
        let t = tempfile::tempdir().unwrap();
        let mut asked = 0;
        assert_eq!(available(t.path(), || { asked += 1; Some(("99.0.0".into(), true)) }), Some(Newer { version: "99.0.0".into(), signed: true }));
        assert_eq!(available(t.path(), || { asked += 1; None }).map(|n| n.version).as_deref(), Some("99.0.0"), "the day's answer is kept");
        assert_eq!(asked, 1);
        let t = tempfile::tempdir().unwrap();
        assert_eq!(available(t.path(), || Some((env!("CARGO_PKG_VERSION").into(), true))), None, "the same version is not news");
        // No network: nothing to say, and no asking again until tomorrow.
        let t = tempfile::tempdir().unwrap();
        assert_eq!(available(t.path(), || None), None);
        assert_eq!(available(t.path(), || panic!("asked twice in a day")), None);
    }

    #[test]
    fn a_download_is_cleared_away_once_this_is_the_newest_version() {
        let t = tempfile::tempdir().unwrap();
        let kept = t.path().join("update");
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(kept.join("Elg.dmg"), "big").unwrap();
        assert!(available(t.path(), || Some(("99.0.0".into(), true))).is_some());
        assert!(kept.exists(), "still wanted: the newer version is not installed yet");
        let t = tempfile::tempdir().unwrap();
        let old = t.path().join("update");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("Elg.dmg"), "big").unwrap();
        assert_eq!(available(t.path(), || Some((env!("CARGO_PKG_VERSION").into(), true))), None);
        assert!(!old.exists(), "the installer of the version now running is not left on the disk");
    }

    /// Run the Mac's install script with stand-ins for its tools; `ditto` is the copy.
    #[cfg(unix)]
    fn mac_install(ditto: &str) -> (tempfile::TempDir, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let t = tempfile::tempdir().unwrap();
        let bin = t.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let tool = |name: &str, body: &str| {
            let f = bin.join(name);
            std::fs::write(&f, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        tool("hdiutil", r#"[ "$1" = attach ] && mkdir -p "$5/Elg.app" && echo new > "$5/Elg.app/version"; exit 0"#);
        tool("ditto", ditto);
        tool("open", r#"touch "$1/opened""#);
        let app = t.path().join("It's here/Elg.app");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(app.join("version"), "old\n").unwrap();
        let mut gone = Command::new("true").spawn().unwrap();
        let pid = gone.id();
        gone.wait().unwrap();
        let script = mac_script(pid, &t.path().join("update/Elg.dmg"), &app);
        let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
        assert!(Command::new("sh").args(["-c", &script]).env("PATH", path).status().unwrap().success());
        (t, app)
    }

    #[cfg(unix)]
    #[test]
    fn the_mac_app_is_replaced_by_the_new_one_and_started() {
        let (_t, app) = mac_install(r#"cp -R "$1" "$2""#);
        assert_eq!(std::fs::read_to_string(app.join("version")).unwrap(), "new\n");
        assert!(app.join("opened").exists());
        assert!(!app.with_extension("app.old").exists(), "the old one is not left beside it");
    }

    #[cfg(unix)]
    #[test]
    fn a_copy_that_fails_half_way_leaves_the_old_mac_app_whole() {
        let (_t, app) = mac_install(r#"mkdir -p "$2"; echo half > "$2/version"; exit 1"#);
        assert_eq!(std::fs::read_to_string(app.join("version")).unwrap(), "old\n");
        assert!(app.join("opened").exists(), "and it is the old one that starts again");
        assert!(!app.with_extension("app.old").exists());
    }

    #[test]
    fn an_update_that_did_not_take_is_left_to_the_website() {
        let t = tempfile::tempdir().unwrap();
        assert!(available(t.path(), || Some(("99.0.0".into(), true))).unwrap().signed);
        // The app is running again as the old version after an install was started.
        let mark = tried(&t.path().join("update").join(ASSET));
        assert_eq!(mark, t.path().join("update.tried"));
        std::fs::write(&mark, "").unwrap();
        assert_eq!(available(t.path(), || panic!("asked twice in a day")), Some(Newer { version: "99.0.0".into(), signed: false }), "not offered again and again");
        // A later release is a new try.
        std::fs::write(t.path().join("update.json"), r#"{"at": 0, "newest": "99.0.0", "signed": true}"#).unwrap();
        assert_eq!(available(t.path(), || Some(("99.1.0".into(), true))), Some(Newer { version: "99.1.0".into(), signed: true }));
        assert!(!mark.exists());
        // And once this is the newest version, nothing is remembered of it.
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("update.tried"), "").unwrap();
        assert_eq!(available(t.path(), || None), None);
        assert!(!t.path().join("update.tried").exists());
    }

    #[test]
    fn the_newest_release_is_also_read_from_its_signed_list_of_files() {
        // GitHub's list of releases turns away a network that has asked it too often in the hour.
        let m = include_bytes!("../tests-data/signed-manifest.json");
        let sig = include_bytes!("../tests-data/signed-manifest.json.sig");
        assert_eq!(from_manifest(m, sig), Some(("99.0.0".into(), true)));
        assert_eq!(from_manifest(b"<html>Not Found</html>", sig), None);
        assert_eq!(from_manifest(m, b"not a signature"), None, "a list nobody signed says nothing");
    }

    /// Asks GitHub for real.  Run by hand: `cargo test -p elg-core asks_github -- --ignored`.
    #[test]
    #[ignore]
    fn asks_github_for_the_newest_release() {
        let (version, signed) = ask().expect("no answer");
        assert!(parts(&version).is_some() && signed, "{version} {signed}");
    }
}
