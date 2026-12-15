//! The transcription engine runs in a separate helper process (spec
//! assumption A6) and talks to the app in JSON lines on its standard output.
//! Anything that can produce these lines can be the engine.
use crate::meeting::Channel;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum EngineEvent {
    /// One finished piece of speech, in order.
    Segment { at: f32, chan: Channel, #[serde(default)] speaker: String, text: String },
    /// The diarizer changed its mind about who said segment `index` (0-based).
    Speaker { index: usize, speaker: String },
    /// How far behind the microphone the transcript is, in seconds.
    Lag { seconds: f32 },
}

impl EngineEvent {
    pub fn parse(line: &str) -> Option<Self> {
        serde_json::from_str(line.trim()).ok()
    }
}

/// How the app starts the engine.  `configured` is a command line (split on
/// tabs if it contains any, otherwise on spaces); `done` is the number of
/// segments already delivered and `at` the meeting time so far, so that a
/// resumed recording carries on where it stopped.
pub fn command(configured: &str, done: usize, at: f32) -> Option<std::process::Command> {
    let mut parts: Vec<&str> = if configured.contains('\t') { configured.split('\t').collect() } else { configured.split_whitespace().collect() };
    parts.retain(|p| !p.is_empty());
    let (program, args) = parts.split_first()?;
    let mut c = std::process::Command::new(program);
    c.args(args).arg("--from").arg(done.to_string()).arg("--at").arg(format!("{at:.1}"));
    Some(c)
}

/// The engine shipped with the app: used when nothing else is configured,
/// the program sits next to the app, and the speech models are installed.
pub fn bundled(models: &std::path::Path) -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let engine = exe.parent()?.join(if cfg!(windows) { "notetaker-engine.exe" } else { "notetaker-engine" });
    let has_models = std::fs::read_dir(models).ok()?.flatten().any(|e| e.path().join("tokens.txt").exists());
    (engine.exists() && has_models).then(|| format!("{}\t--models\t{}", engine.display(), models.display()))
}
