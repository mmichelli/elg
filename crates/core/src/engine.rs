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
