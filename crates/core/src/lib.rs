//! The platform-independent heart of the app.  It follows `spec/MeetingNotes.tla`:
//! every public method on [`Store`] is one of the spec's actions, and the
//! comments name the promise each rule keeps.
pub mod admin;
pub mod asking;
pub mod keys;
pub mod later;
pub mod leaves;
pub mod likely;
pub mod look;
pub mod words;
pub mod calendar;
pub mod checklist;
pub mod calls;
pub mod checker;
pub mod control;
pub mod copied;
pub mod editing;
pub mod engine;
pub mod heard;
pub mod summarize;
pub mod templates;
pub mod todo;
pub mod tools;
pub mod trace;
pub mod meeting;
pub mod notelang;
pub mod offer;
pub mod page;
pub mod questions;
pub mod shown;
pub mod vault;
pub mod voices;
pub mod welcome;
pub mod update;
pub mod writer;

pub use checker::{Asked, Checker, Verdict};
pub use engine::{EngineEvent, Transcriber};
pub use meeting::{Channel, Error, Kind, Meeting, Phase, SavedMeeting, Segment, Store, Noted};
pub use vault::{Hit, VaultIndex};

use std::{fs, io::Write, path::Path};

/// The ONNX Runtime library installed with the app (the one the speech
/// engine is built with).  The checklist judge and the language detector
/// run on it too, so the app ships one runtime.
pub const ONNX_RUNTIME: &str = if cfg!(windows) { "onnxruntime.dll" } else if cfg!(target_os = "macos") { "libonnxruntime.dylib" } else { "libonnxruntime.so" };

/// Where ONNX_RUNTIME is for a program in `dir`: beside it, as installed.
/// In development, ELG_ONNX_RUNTIME names it (cargo keeps it in
/// target/release, away from test programs).
pub fn onnx_runtime(dir: &Path) -> Option<std::path::PathBuf> {
    runtime_in(dir, std::env::var_os("ELG_ONNX_RUNTIME").filter(|p| !p.is_empty()))
}

fn runtime_in(dir: &Path, named: Option<std::ffi::OsString>) -> Option<std::path::PathBuf> {
    named.map(std::path::PathBuf::from).or_else(|| Some(dir.join(ONNX_RUNTIME))).filter(|p| p.exists())
}

/// The app was called Note Taker before it was Elg: its folder under the
/// old name moves to the new one, once.  A folder already under the new name
/// is never touched.
pub fn move_from_old_name(old: &Path, new: &Path) {
    if new.exists() || !old.is_dir() { return }
    if let Some(parent) = new.parent() { let _ = std::fs::create_dir_all(parent); }
    let _ = std::fs::rename(old, new);
}

/// Write a file so that a crash leaves either the old content or the new,
/// never half of each (spec assumption A3).  A link to a file elsewhere
/// stays a link, and who may read the file stays as it was.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let linked = fs::symlink_metadata(path).is_ok_and(|m| m.is_symlink());
    let real = if linked { fs::canonicalize(path).ok() } else { None };
    let path = real.as_deref().unwrap_or(path);
    let tmp = path.with_extension("tmp~");
    written_with(&tmp, |f| {
        #[cfg(unix)]
        if let Ok(before) = fs::metadata(path) { f.set_permissions(before.permissions())? }
        f.write_all(bytes)
    })?;
    fs::rename(&tmp, path)
}

/// Make `tmp` and fill it with `write`, on the disk for good; when that
/// fails (a full disk), the part made is taken away again, so no stray
/// file is left in the vault.
fn written_with(tmp: &Path, write: impl FnOnce(&mut fs::File) -> std::io::Result<()>) -> std::io::Result<()> {
    let mut f = fs::File::create(tmp)?;
    let done = write(&mut f).and_then(|()| f.sync_all());
    if done.is_err() { drop(f); let _ = fs::remove_file(tmp); }
    done
}

/// Write a file that must not be there yet, whole or not at all.  When
/// another program made one under that name meanwhile, theirs stays and
/// the error says `AlreadyExists`: a vault is shared, and a name that was
/// free a moment ago may not be.
pub fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp~");
    written_with(&tmp, |f| f.write_all(bytes))?;
    // A link is made only when nothing has the name, and it is the whole file at once.
    let linked = fs::hard_link(&tmp, path);
    let done = match linked {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(e),
        // A disk that cannot link (some network and USB disks): the name is looked at, then taken.
        Err(_) if path.exists() => Err(std::io::ErrorKind::AlreadyExists.into()),
        Err(_) => return fs::rename(&tmp, path),
        Ok(()) => Ok(()),
    };
    let _ = fs::remove_file(&tmp);
    done
}

/// What became of an edit to a file that other programs may change too.
#[derive(Debug, PartialEq)]
pub enum Kept {
    /// It is in the file.
    Written,
    /// Somebody else changed the file since it was read: theirs stays, and this is what it holds now.
    Changed(String),
    /// The file was moved or deleted, and is not put back.
    Gone,
}

/// Write `new` to a file last seen holding `known`, unless another program
/// changed or removed it meanwhile.  A vault is shared with the user's
/// editor: what they did there is never written over from an old copy.
pub fn write_unless_changed(path: &Path, known: &str, new: &str) -> std::io::Result<Kept> {
    match fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Kept::Gone),
        Err(e) => Err(e),
        Ok(now) if now != known => Ok(Kept::Changed(now)),
        Ok(_) => write_atomic(path, new.as_bytes()).map(|()| Kept::Written),
    }
}

/// A note as a page shows it: line breaks as `\n`, and without the mark some
/// Windows editors put first.
pub fn for_page(file: &str) -> String { file.strip_prefix('\u{feff}').unwrap_or(file).replace("\r\n", "\n") }

/// The page written back in the form `file` came in: its line breaks, and its mark if it had one.
pub fn for_file(page: &str, file: &str) -> String {
    let mut text = if file.contains("\r\n") { page.replace('\n', "\r\n") } else { page.to_string() };
    if file.starts_with('\u{feff}') { text.insert(0, '\u{feff}') }
    text
}

/// Whether plain `http://` to this address stays on the user's own
/// computers: this computer itself, or another of theirs on their Tailscale
/// network, whose traffic Tailscale encrypts.  Speech and keys go anywhere
/// else only over https.
pub fn own_network(address: &str) -> bool {
    let Some(rest) = address.strip_prefix("http://") else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    // A name and password before the host make it hard to tell which host is meant: not taken as ours.
    if authority.contains('@') { return false }
    let host = match authority.strip_prefix('[') { Some(v6) => v6.split(']').next(), None => authority.split(':').next() }.unwrap_or_default().to_ascii_lowercase();
    if let Ok(ip) = host.parse::<std::net::Ipv4Addr>() {
        let [first, second, ..] = ip.octets();
        // 127.x is this computer; Tailscale gives its computers addresses in 100.64.0.0/10.
        return first == 127 || (first == 100 && (64..128).contains(&second))
    }
    host == "localhost" || host == "::1" || host.strip_suffix(".ts.net").is_some_and(|name| !name.is_empty())
}

#[cfg(test)]
mod own_network_tests {
    use super::own_network;

    #[test]
    fn this_computer_and_the_users_tailscale_network_are_their_own() {
        for a in ["http://localhost:11434/v1", "http://127.0.0.1:8080", "http://[::1]:9000/v1", "http://localhost/",
                  "http://100.64.0.12:8732/v1", "http://100.127.255.1", "http://big-laptop.tail1234.ts.net:8732/v1"] {
            assert!(own_network(a), "{a}");
        }
    }

    #[test]
    fn a_name_that_only_starts_like_this_computer_is_somebody_else() {
        for a in ["http://localhost.example.com/v1", "http://127.0.0.1.example.com", "http://100.63.0.1:8732", "http://100.128.0.1",
                  "http://example.com/100.64.0.1", "http://ts.net.example.com", "https://localhost.example.com", "ftp://localhost",
                  "http://user@example.com@localhost", "http://localhost@example.com"] {
            assert!(!own_network(a), "{a}");
        }
    }
}

#[cfg(test)]
mod shared_file_tests {
    use super::*;

    #[test]
    fn a_note_from_windows_is_shown_plain_and_written_back_as_it_came() {
        let file = "\u{feff}# Plan\r\n- [ ] Pricing\r\n";
        let page = for_page(file);
        assert_eq!(page, "# Plan\n- [ ] Pricing\n");
        assert_eq!(for_file(&page.replace("[ ]", "[x]"), file), "\u{feff}# Plan\r\n- [x] Pricing\r\n");
        assert_eq!(for_file("a\nb", "a\nb"), "a\nb");
    }

    #[test]
    fn a_new_file_never_takes_the_place_of_one_that_is_there() {
        let t = tempfile::tempdir().unwrap();
        let note = t.path().join("note.md");
        write_new(&note, b"first").unwrap();
        assert_eq!(fs::read_to_string(&note).unwrap(), "first");
        // Somebody got there first: theirs stays, whole, and nothing of ours is left lying about.
        assert_eq!(write_new(&note, b"second").unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&note).unwrap(), "first");
        assert_eq!(fs::read_dir(t.path()).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_note_that_is_a_link_stays_one_and_keeps_who_may_read_it() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let t = tempfile::tempdir().unwrap();
        let (real, link) = (t.path().join("real.md"), t.path().join("vault.md"));
        fs::write(&real, "before").unwrap();
        fs::set_permissions(&real, fs::Permissions::from_mode(0o600)).unwrap();
        symlink("real.md", &link).unwrap();
        write_atomic(&link, b"after").unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&real).unwrap(), "after");
        assert_eq!(fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn a_note_changed_or_taken_away_by_another_program_is_not_written_over() {
        let t = tempfile::tempdir().unwrap();
        let note = t.path().join("note.md");
        fs::write(&note, "as opened\n").unwrap();
        // Nobody else touched it: the edit goes in.
        assert_eq!(write_unless_changed(&note, "as opened\n", "as opened, edited\n").unwrap(), Kept::Written);
        assert_eq!(fs::read_to_string(&note).unwrap(), "as opened, edited\n");
        // Another editor added a line meanwhile: theirs stays, and it is handed back to be shown.
        fs::write(&note, "as opened, edited\nOUTSIDE LINE\n").unwrap();
        assert_eq!(write_unless_changed(&note, "as opened, edited\n", "as opened, edited!\n").unwrap(), Kept::Changed("as opened, edited\nOUTSIDE LINE\n".into()));
        assert_eq!(fs::read_to_string(&note).unwrap(), "as opened, edited\nOUTSIDE LINE\n");
        // Moved or deleted: it is not put back.
        fs::remove_file(&note).unwrap();
        assert_eq!(write_unless_changed(&note, "as opened, edited\nOUTSIDE LINE\n", "x").unwrap(), Kept::Gone);
        assert!(!note.exists());
    }
}

/// `754.2` seconds -> `12:34`, and past the hour as a clock shows it: `1:59:18`.
pub fn clock(secs: f32) -> String {
    let s = secs.max(0.0) as u32;
    if s < 3600 { format!("{:02}:{:02}", s / 60, s % 60) } else { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) }
}

/// The seconds of a time as `clock` writes it.  Before, Elg wrote a time past the hour in
/// minutes, `119:18`: the notes and transcripts from then are read the same.
pub(crate) fn seconds(clock: &str) -> Option<u32> {
    // Up to four figures: more is no time of a meeting.
    let number = |part: &str, most: usize| ((1..=most).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit())).then(|| part.parse::<u32>().ok()).flatten();
    let two = |part: &str| number(part, 2).filter(|_| part.len() == 2);
    match clock.split(':').collect::<Vec<_>>()[..] {
        [minutes, seconds] => Some(number(minutes, 4)? * 60 + two(seconds)?),
        [hours, minutes, seconds] => Some(number(hours, 4)? * 3600 + two(minutes)? * 60 + two(seconds)?),
        _ => None,
    }
}

#[cfg(test)]
mod clock_tests {
    use super::*;

    #[test]
    fn past_the_hour_a_time_is_written_as_a_clock_shows_it_and_read_as_it_was_written_before_too() {
        // What Elg wrote before, minutes past sixty, is the same moment.
        assert_eq!((seconds("12:34"), seconds("119:18"), seconds("102:40"), seconds("1:59:18")), (Some(754), Some(7158), Some(6160), Some(7158)));
        for not in ["", "12", "12:4", "1:5:18", "1:59:8", "a:10", "12:40:", ":40", "1:2:3:4", "+1:40", "12345:00"] { assert_eq!(seconds(not), None, "{not}") }
        assert_eq!((clock(0.0), clock(754.2), clock(3599.9)), ("00:00".into(), "12:34".into(), "59:59".into()));
        assert_eq!((clock(3600.0), clock(7158.0), clock(36_000.0)), ("1:00:00".into(), "1:59:18".into(), "10:00:00".into()));
        for at in [0, 59, 754, 3599, 3600, 7158, 36_000] { assert_eq!(seconds(&clock(at as f32)), Some(at)) }
    }
}

#[cfg(test)]
mod moving_tests {
    #[test]
    fn a_folder_under_the_old_name_moves_to_the_new_one() {
        let t = tempfile::tempdir().unwrap();
        let (old, new) = (t.path().join("notetaker"), t.path().join("elg"));
        std::fs::create_dir_all(old.join("models")).unwrap();
        std::fs::write(old.join("current.json"), "{}").unwrap();
        super::move_from_old_name(&old, &new);
        assert!(new.join("current.json").exists() && new.join("models").is_dir());
        assert!(!old.exists());
    }

    #[test]
    fn a_folder_under_the_new_name_is_never_overwritten() {
        let t = tempfile::tempdir().unwrap();
        let (old, new) = (t.path().join("notetaker"), t.path().join("elg"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join("current.json"), "new").unwrap();
        super::move_from_old_name(&old, &new);
        assert_eq!(std::fs::read_to_string(new.join("current.json")).unwrap(), "new");
        assert!(old.exists());
    }
}

#[cfg(test)]
mod runtime_tests {
    use super::*;

    #[test]
    fn the_runtime_beside_a_program_is_found() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join(ONNX_RUNTIME), "").unwrap();
        assert_eq!(runtime_in(t.path(), None), Some(t.path().join(ONNX_RUNTIME)));
    }

    #[test]
    fn a_runtime_named_for_development_comes_first() {
        let t = tempfile::tempdir().unwrap();
        let other = t.path().join("elsewhere.so");
        std::fs::write(t.path().join(ONNX_RUNTIME), "").unwrap();
        std::fs::write(&other, "").unwrap();
        assert_eq!(runtime_in(t.path(), Some(other.clone().into())), Some(other));
    }

    #[test]
    fn without_it_there_is_none() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(runtime_in(t.path(), None), None);
    }
}

#[cfg(test)]
mod writing_tests {
    use super::*;

    #[test]
    fn a_write_that_fails_halfway_leaves_nothing_behind() {
        // A full disk: the file is made, then the bytes do not fit.
        let t = tempfile::tempdir().unwrap();
        let tmp = t.path().join("Meeting.tmp~");
        let full = written_with(&tmp, |_| Err(std::io::Error::other("No space left on device")));
        assert!(full.is_err());
        assert!(!tmp.exists());
        written_with(&tmp, |f| f.write_all(b"whole")).unwrap();
        assert_eq!(std::fs::read_to_string(&tmp).unwrap(), "whole");
    }
}
