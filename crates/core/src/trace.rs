//! A record of the meeting as the TLA+ specification sees it, so that a real
//! run of the app can be checked against the spec (spec/trace.py).  With
//! `ELG_TRACE=<file>` set, every change the spec can see is appended to
//! the file as one JSON line: what happened (`ev`), then the state after it.

use crate::{checklist, meeting::{Channel, Meeting, Phase}};
use serde_json::{json, Value};
use std::{fs::File, io::{self, Write}, path::Path};

#[derive(Default)]
pub struct Recorder { file: Option<File>, last: Option<Value> }

impl Recorder {
    /// Append to `path`.
    pub fn to(path: &Path) -> io::Result<Self> {
        Ok(Recorder { file: Some(File::options().create(true).append(true).open(path)?), last: None })
    }

    /// Record `ev` if the state the spec sees changed, or if it carries the
    /// checker's judgement of a turn: the segment (counted from 1) and the items it is about.
    /// Returns whether a line was written.
    pub fn record(&mut self, ev: &str, m: &Meeting, judged: Option<(usize, Vec<String>)>) -> bool {
        let Some(file) = self.file.as_mut() else { return false };
        let seen = observe(m);
        if judged.is_none() && self.last.as_ref() == Some(&seen) { return false }
        let mut line = json!({"ev": ev});
        if let Some((seg, about)) = judged { line["seg"] = json!(seg); line["about"] = json!(about) }
        for (k, v) in seen.as_object().expect("an object") { line[k] = v.clone() }
        // A trace that cannot be written is not worth stopping a meeting for.
        let _ = writeln!(file, "{line}").and_then(|_| file.flush());
        self.last = Some(seen);
        true
    }
}

/// The state the spec sees: the phase, each notepad line (its words, its
/// box, the segment the checker cites for it, whether the box is the user's)
/// and each transcript segment; and whether the meeting is held with
/// everyone in the room, the mode every chunk of it is heard in.
pub fn observe(m: &Meeting) -> Value {
    let phase = match m.phase { Phase::Idle => "idle", Phase::Ready => "ready", Phase::Recording => "recording", Phase::Stopped => "stopped" };
    let notes: Vec<Value> = checklist::lines_seen(&m.notes).into_iter().map(|(w, b, timed)| {
        let yours = b != "none" && m.user_boxes.contains(&w);
        let tick = match (timed, m.ticks.get(&w)) { (true, Some(&seg)) => seg + 1, _ => 0 };
        json!({"w": w, "box": b, "tick": tick, "yours": yours})
    }).collect();
    let transcript: Vec<Value> = m.segments.iter().map(|s| {
        json!({"w": s.text, "chan": match s.chan { Channel::Mic => "mic", Channel::System => "system" }, "keep": s.keep})
    }).collect();
    let chan = |c: &Channel| match c { Channel::Mic => "mic", Channel::System => "system" };
    json!({"phase": phase, "room": m.in_room, "notes": notes, "transcript": transcript,
           "captured": m.captured, "answered": m.answered, "unheard": m.unheard.iter().map(chan).collect::<Vec<_>>()})
}
