//! The platform-independent heart of the app.  It follows `spec/MeetingNotes.tla`:
//! every public method on [`Store`] is one of the spec's actions, and the
//! comments name the promise each rule keeps.
pub mod calendar;
pub mod checklist;
pub mod calls;
pub mod checker;
pub mod control;
pub mod engine;
pub mod summarize;
pub mod trace;
pub mod meeting;
pub mod vault;
pub mod voices;
pub mod writer;

pub use checker::{Asked, Checker, Verdict};
pub use engine::{EngineEvent, Transcriber};
pub use meeting::{Channel, Error, Kind, Meeting, Phase, SavedMeeting, Segment, Store, Ticked};
pub use vault::{Hit, VaultIndex};

use std::{fs, io::Write, path::Path};

/// The app was called Note Taker before it was Elg: its folder under the
/// old name moves to the new one, once.  A folder already under the new name
/// is never touched.
pub fn move_from_old_name(old: &Path, new: &Path) {
    if new.exists() || !old.is_dir() { return }
    if let Some(parent) = new.parent() { let _ = std::fs::create_dir_all(parent); }
    let _ = std::fs::rename(old, new);
}

/// Write a file so that a crash leaves either the old content or the new,
/// never half of each (spec assumption A3).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp~");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}

/// `754.2` seconds -> `12:34`.
pub fn clock(secs: f32) -> String {
    let s = secs.max(0.0) as u32;
    format!("{:02}:{:02}", s / 60, s % 60)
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
