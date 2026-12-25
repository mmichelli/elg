//! Voice signatures: how the app recognises people it has met before.
//!
//! A signature is a short list of numbers describing a voice.  It is not
//! audio and speech cannot be recovered from it, but it does identify a
//! person, so it is kept only on this computer, in `voices.json` in the
//! app's data folder, and only for people the user has named.  Deleting a
//! name from that file (or calling `forget`) forgets the voice.
use crate::{meeting::anonymous, write_atomic};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::{Path, PathBuf}};

/// The print of a voice.  That of everything somebody said is the prints of their turns
/// added together, each as heavy as its seconds: the larger, the better the voice is known.
pub type Signature = Vec<f32>;

pub fn size(print: &[f32]) -> f32 { print.iter().map(|x| x * x).sum::<f32>().sqrt() }

/// How alike two voices are by their prints, up to 1; -1 where the prints cannot tell.
pub fn alike(a: &[f32], b: &[f32]) -> f32 {
    let alike = a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>() / (size(a) * size(b));
    if a.len() == b.len() && alike.is_finite() { alike } else { -1.0 }
}

/// How alike the voice of one person is in two meetings, at the least.  Measured, from four
/// seconds of speech on: the same person was less alike once in 104 times, and two people
/// were as alike 7 times in 13,600 (`docs/research/speech.md`).
const ONE_PERSON: f32 = 0.65;

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceBook {
    /// People the user has named.
    pub known: BTreeMap<String, Signature>,
    /// The voices of recently saved meetings as they sounded there, by meeting file, so
    /// that naming "Speaker 2" afterwards still teaches the app that voice.
    pub pending: BTreeMap<String, BTreeMap<String, Signature>>,
}

/// The voices of the meeting that is on, as its own file has them: how each has sounded in it,
/// by the name or number the engine gave them, and the names the user gave to others.  An
/// engine started again in the middle of a meeting, after a pause, goes on from them.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default)]
pub struct Heard { pub voices: BTreeMap<String, Signature>, pub names: BTreeMap<String, String> }

impl Heard {
    pub fn read(file: &Path) -> Self { read(file) }
}

/// What a file holds; nothing when it is not there or is not what it should be.
fn read<T: Default + serde::de::DeserializeOwned>(file: &Path) -> T {
    std::fs::read(file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

const KEEP_PENDING: usize = 20;

impl VoiceBook {
    pub fn path(data_dir: &Path) -> PathBuf { data_dir.join("voices.json") }
    pub fn load(data_dir: &Path) -> Self { Self::read(&Self::path(data_dir)) }
    pub fn read(file: &Path) -> Self {
        let mut book: Self = read(file);
        book.known.retain(|name, _| !anonymous(name));
        book
    }
    pub fn save(&self, data_dir: &Path) -> std::io::Result<()> {
        write_atomic(&Self::path(data_dir), &serde_json::to_vec(self).expect("voices serialise"))
    }
    /// Keep a voice under a name, unless more was heard of the same voice before.
    /// "Speaker 1" is nobody to remember: every meeting has its own.
    pub fn remember(&mut self, name: &str, heard: Signature) {
        let name = name.trim();
        let known_better = |known: &Signature| alike(known, &heard) >= ONE_PERSON && size(known) > size(&heard);
        if anonymous(name) || heard.is_empty() || self.known.get(name).is_some_and(known_better) { return }
        self.known.insert(name.to_string(), heard);
    }
    /// The user says that `old` is `name`; `heard` is how they sounded in that meeting.  In the
    /// voice of `old` it is a new name for the same person.  In another voice Elg was mistaken,
    /// and `old` is still who they were.
    pub fn rename(&mut self, old: &str, name: &str, heard: Option<Signature>) {
        let mistaken = |known: &Signature| heard.as_ref().is_some_and(|heard| alike(heard, known) < ONE_PERSON);
        if !anonymous(name.trim()) && !self.known.get(old).is_some_and(mistaken) {
            if let Some(known) = self.known.remove(old) { self.remember(name, known) }
        }
        if let Some(heard) = heard { self.remember(name, heard) }
    }
    /// A meeting is saved: whoever is known and was heard more in it than ever before is known
    /// by that from now on.  A voice not surely theirs, a name given by mistake, teaches nothing.
    pub fn learn(&mut self, meeting: &BTreeMap<String, Signature>) {
        for (name, heard) in meeting {
            let Some(known) = self.known.get_mut(name) else { continue };
            if alike(known, heard) >= ONE_PERSON && size(heard) > size(known) { *known = heard.clone() }
        }
    }
    /// Forget a voice, also as it sounded in saved meetings.
    pub fn forget(&mut self, name: &str) -> bool {
        for voices in self.pending.values_mut() { voices.remove(name); }
        self.known.remove(name).is_some()
    }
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
        let Some(heard) = self.pending.get_mut(&key).and_then(|m| m.remove(label)) else { return false };
        if self.pending.get(&key).is_some_and(|m| m.is_empty()) { self.pending.remove(&key); }
        self.rename(label, name, Some(heard));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One of a few people, heard for so many seconds.
    fn voice(person: usize, seconds: f32) -> Signature {
        let mut print = vec![0.0; 4];
        print[person] = seconds;
        print
    }
    fn known(book: &VoiceBook) -> Vec<(&str, &Signature)> { book.known.iter().map(|(name, print)| (name.as_str(), print)).collect() }

    #[test]
    fn a_new_name_and_a_mistake_are_told_apart_by_the_voice() {
        let mut book = VoiceBook::default();
        book.remember("Lena", voice(0, 300.0));
        // It is her voice: she has another name now, and is known as well as before.
        book.rename("Lena", "Lena Berg", Some(voice(0, 8.0)));
        assert_eq!(known(&book), [("Lena Berg", &voice(0, 300.0))]);
        // Somebody else was taken for her: both are known, each by their own voice.
        book.rename("Lena Berg", "Kari", Some(voice(1, 8.0)));
        assert_eq!(known(&book), [("Kari", &voice(1, 8.0)), ("Lena Berg", &voice(0, 300.0))]);
        // They only said a word: what was typed is another name for the same person.
        book.rename("Kari", "Kari Moe", None);
        assert_eq!(known(&book), [("Kari Moe", &voice(1, 8.0)), ("Lena Berg", &voice(0, 300.0))]);
        // "That was Speaker 2" says nothing of who it was, and is no reason to forget her.
        book.rename("Lena Berg", "Speaker 2", Some(voice(0, 8.0)));
        assert_eq!(known(&book).len(), 2);
    }

    #[test]
    fn what_was_learned_of_a_voice_stays_until_more_of_it_is_heard() {
        let mut book = VoiceBook::default();
        for (heard, kept) in [(voice(0, 300.0), voice(0, 300.0)), (voice(0, 8.0), voice(0, 300.0)), (voice(0, 400.0), voice(0, 400.0)),
                              // Too unlike to be recognised, on another microphone: how they sound now counts.
                              (voice(1, 8.0), voice(1, 8.0))] {
            book.remember("Lena", heard);
            assert_eq!(known(&book), [("Lena", &kept)]);
        }
    }

    #[test]
    fn somebody_met_again_is_known_better_afterwards() {
        let mut book = VoiceBook::default();
        for (person, name) in ["Lena", "Kari"].into_iter().enumerate() { book.remember(name, voice(person, 20.0)) }
        // Kari's name was given to somebody else this time, and nobody has said so yet.
        let meeting = [("Lena", voice(0, 100.0)), ("Kari", voice(2, 100.0)), ("Speaker 1", voice(3, 100.0))];
        book.learn(&meeting.map(|(name, heard)| (name.to_string(), heard)).into());
        assert_eq!(known(&book), [("Kari", &voice(1, 20.0)), ("Lena", &voice(0, 100.0))]);
        // A few words later on take nothing back.
        book.learn(&[("Lena".to_string(), voice(0, 8.0))].into());
        assert_eq!(book.known["Lena"], voice(0, 100.0));
    }

    #[test]
    fn a_forgotten_voice_is_forgotten_in_the_saved_meetings_too() {
        let mut book = VoiceBook::default();
        book.remember("Lena", voice(0, 300.0));
        book.park(Path::new("Meeting.md"), [("Lena".to_string(), voice(0, 8.0)), ("Speaker 1".to_string(), voice(1, 8.0))].into());
        assert!(book.forget("Lena"));
        assert!(!book.name_parked(Path::new("Meeting.md"), "Lena", "Kari"));
        assert!(book.known.is_empty());
        assert!(book.name_parked(Path::new("Meeting.md"), "Speaker 1", "Kari"), "the others are still there to be named");
    }

    #[test]
    fn a_number_is_nobody_to_remember() {
        let t = tempfile::tempdir().unwrap();
        let file = t.path().join("Meeting.md");
        let mut book = VoiceBook::default();
        book.park(&file, BTreeMap::from([("Speaker 3".to_string(), vec![0.5, 0.25])]));
        // "Speaker 3 is Speaker 1", said of a saved note.
        book.name_parked(&file, "Speaker 3", "Speaker 1");
        assert!(book.known.is_empty(), "every meeting has its own Speaker 1");
        // Nor one that an earlier Elg wrote down.
        std::fs::write(VoiceBook::path(t.path()), r#"{"known":{"Speaker 1":[0.5,0.25],"Lena":[0.25,0.5]}}"#).unwrap();
        assert_eq!(VoiceBook::load(t.path()).known.into_keys().collect::<Vec<_>>(), ["Lena"]);
    }
}
