//! The checklist checker: a helper program (`notetaker-checker`) that is told
//! each finished turn and the open checklist items, and answers which of them
//! that turn settled, and what kind of line the turn is.  It only judges; the
//! rules about what may be ticked are the core's (see `Store::checked`).
//!
//! One JSON line each way:
//!   asked:   {"id": 7, "turn": "Pricing stays as it is.", "lang": "en", "items": ["pricing"]}
//!   answer:  {"id": 7, "settled": [0], "kind": "decision"}

use crate::Kind;
use serde::Deserialize;

/// What one turn was checked against.  `turn` is kept so an answer that
/// arrives after its meeting has gone cannot land in another one.
#[derive(Debug, Clone, PartialEq)]
pub struct Asked { pub seg: usize, pub turn: String, pub items: Vec<String> }

/// The checker's answer: indexes into `Asked::items`, and the turn's kind if it judged one.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Verdict { #[serde(default)] pub settled: Vec<usize>, #[serde(default)] pub kind: Option<Kind> }
