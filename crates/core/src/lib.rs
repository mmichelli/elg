//! The platform-independent heart of the app.  It follows `spec/MeetingNotes.tla`:
//! every public method on [`Store`] is one of the spec's actions, and the
//! comments name the promise each rule keeps.
pub mod keys;
pub mod calendar;
pub mod checklist;
pub mod calls;
pub mod checker;
pub mod control;
pub mod editing;
pub mod engine;
pub mod summarize;
pub mod templates;
pub mod trace;
pub mod meeting;
pub mod questions;
pub mod shown;
pub mod vault;
pub mod voices;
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
