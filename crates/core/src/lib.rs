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
