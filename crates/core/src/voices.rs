//! Voice signatures: how the app recognises people it has met before.
//!
//! A signature is a short list of numbers describing a voice.  It is not
//! audio and speech cannot be recovered from it, but it does identify a
//! person, so it is kept only on this computer, in `voices.json` in the
//! app's data folder, and only for people the user has named.  Deleting a
//! name from that file (or calling `forget`) forgets the voice.
use crate::write_atomic;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::{Path, PathBuf}};

pub type Signature = Vec<f32>;

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceBook {
    /// People the user has named.
    pub known: BTreeMap<String, Signature>,
    /// Unnamed voices from recently saved meetings, by meeting file, so that
    /// naming "Speaker 2" afterwards still teaches the app that voice.
    pub pending: BTreeMap<String, BTreeMap<String, Signature>>,
}

const KEEP_PENDING: usize = 20;

impl VoiceBook {
    pub fn path(data_dir: &Path) -> PathBuf { data_dir.join("voices.json") }
    pub fn load(data_dir: &Path) -> Self {
        std::fs::read(Self::path(data_dir)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn save(&self, data_dir: &Path) -> std::io::Result<()> {
        write_atomic(&Self::path(data_dir), &serde_json::to_vec(self).expect("voices serialise"))
    }
    pub fn remember(&mut self, name: &str, signature: Signature) {
        if !name.trim().is_empty() && !signature.is_empty() { self.known.insert(name.trim().to_string(), signature); }
    }
    pub fn forget(&mut self, name: &str) -> bool { self.known.remove(name).is_some() }
    pub fn park(&mut self, meeting_file: &Path, voices: BTreeMap<String, Signature>) {
        if voices.is_empty() { return }
        self.pending.insert(meeting_file.display().to_string(), voices);
        while self.pending.len() > KEEP_PENDING {
            let oldest = self.pending.keys().next().cloned().expect("not empty");
            self.pending.remove(&oldest);
        }
    }
    /// The user named `label` in a saved meeting: keep that voice under the name.
    pub fn name_parked(&mut self, meeting_file: &Path, label: &str, name: &str) -> bool {
        let key = meeting_file.display().to_string();
        let Some(sig) = self.pending.get_mut(&key).and_then(|m| m.remove(label)) else { return false };
        if self.pending.get(&key).is_some_and(|m| m.is_empty()) { self.pending.remove(&key); }
        self.remember(name, sig);
        true
    }
}
