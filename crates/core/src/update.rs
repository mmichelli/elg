//! Whether there is a newer version of Elg (spec 2d).  The app asks
//! GitHub's public list of its releases, at most once a day, unless the user
//! turned that off.  The question carries nothing of the user's, and the
//! answer is only shown: updating is the user's to do.

use std::path::Path;

/// Where the releases are listed, and where a newer one is downloaded from.
const RELEASES: &str = "https://api.github.com/repos/mmichelli/elg/releases?per_page=30";
pub const DOWNLOAD: &str = "https://elg.michelli.no/download/";
const DAY: i64 = 24 * 60 * 60;

/// When the app last asked, and what the newest version was then.
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Asked { at: i64, newest: String }

/// The newer version there is, as "0.4.0", if any.  `ask` is put to GitHub
/// only when a day has passed since the last time; its answer is kept.
pub fn available(data: &Path, ask: impl FnOnce() -> Option<String>) -> Option<String> {
    if !crate::Transcriber::load(data).ask_for_updates { return None }
    let file = data.join("update.json");
    let mut asked: Asked = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let now = chrono::Utc::now().timestamp();
    if due(asked.at, now) {
        asked.at = now;
        if let Some(v) = ask() { asked.newest = v }
        let _ = crate::write_atomic(&file, &serde_json::to_vec(&asked).unwrap_or_default());
    }
    later(env!("CARGO_PKG_VERSION"), &asked.newest).then_some(asked.newest)
}

/// Ask GitHub for the newest version, with the system's `curl`.  Run it off
/// the window's thread: it can take seconds, or time out.
pub fn ask() -> Option<String> {
    let mut c = std::process::Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    c.args(["-fsSL", "--max-time", "15", "--proto", "=https", "-H", "Accept: application/vnd.github+json", RELEASES])
        .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }   // no console window
    let out = c.output().ok().filter(|o| o.status.success())?;
    newest(&String::from_utf8_lossy(&out.stdout))
}

/// Whether a day has passed since the app last asked.
fn due(at: i64, now: i64) -> bool { now - at >= DAY }

/// The newest release of the app in GitHub's list: a "v" tag, neither a
/// draft nor a pre-release.  The models' releases, in the same list, are not.
fn newest(list: &str) -> Option<String> {
    let list: Vec<serde_json::Value> = serde_json::from_str(list).ok()?;
    list.iter()
        .filter(|r| r["draft"] == false && r["prerelease"] == false)
        .filter_map(|r| r["tag_name"].as_str()?.strip_prefix('v').map(str::to_string))
        .filter(|v| parts(v).is_some())
        .max_by_key(|v| parts(v))
}

/// Whether `newest` is a later version than `current`.
fn later(current: &str, newest: &str) -> bool { matches!((parts(current), parts(newest)), (Some(c), Some(n)) if n > c) }

/// "0.10.2" as numbers, so 0.10 comes after 0.9.
fn parts(v: &str) -> Option<Vec<u64>> { v.split('.').map(|p| p.parse().ok()).collect() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_later_app_version_counts() {
        assert!(later("0.3.1", "0.4.0") && later("0.3.1", "0.3.2") && later("0.9.0", "0.10.0") && later("0.3.1", "1.0.0"));
        assert!(!later("0.3.1", "0.3.1") && !later("0.4.0", "0.3.9") && !later("0.3.1", "") && !later("0.3.1", "nonsense"));
    }

    #[test]
    fn the_newest_app_release_is_read_from_the_list_and_model_releases_are_not_it() {
        let list = r#"[
            {"tag_name": "meaning-2", "draft": false, "prerelease": false},
            {"tag_name": "v0.5.0", "draft": true, "prerelease": false},
            {"tag_name": "v0.4.1-rc1", "draft": false, "prerelease": true},
            {"tag_name": "v0.4.0", "draft": false, "prerelease": false},
            {"tag_name": "v0.3.1", "draft": false, "prerelease": false}]"#;
        assert_eq!(newest(list).as_deref(), Some("0.4.0"));
        assert_eq!(newest("<html>rate limited</html>"), None);
        assert_eq!(newest("[]"), None);
    }

    #[test]
    fn it_asks_at_most_once_a_day_and_never_when_turned_off() {
        let day = 24 * 60 * 60;
        assert!(due(0, 1_000_000));
        assert!(!due(1_000_000, 1_000_000 + day - 1));
        assert!(due(1_000_000, 1_000_000 + day));
        // A clock set back does not make it ask again and again.
        assert!(!due(1_000_000, 999_000));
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
        assert_eq!(available(t.path(), || { asked += 1; Some("99.0.0".into()) }).as_deref(), Some("99.0.0"));
        assert_eq!(available(t.path(), || { asked += 1; None }).as_deref(), Some("99.0.0"), "the day's answer is kept");
        assert_eq!(asked, 1);
        let t = tempfile::tempdir().unwrap();
        assert_eq!(available(t.path(), || Some(env!("CARGO_PKG_VERSION").into())), None, "the same version is not news");
        // No network: nothing to say, and no asking again until tomorrow.
        let t = tempfile::tempdir().unwrap();
        assert_eq!(available(t.path(), || None), None);
        assert_eq!(available(t.path(), || panic!("asked twice in a day")), None);
    }
}
