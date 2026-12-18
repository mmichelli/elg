//! Words while somebody is still talking.
//!
//! A turn is transcribed when it ends, as a whole: that is the text the
//! meeting keeps.  Until then, while the user is looking at the transcript,
//! the turn so far is transcribed piece by piece, each piece once, and shown
//! as what is being said.  This module decides where a piece ends: at a
//! pause, so that a word is not cut in two.  It knows nothing of models.

use crate::RATE;

/// What was heard last, kept so that speech still in progress can be read.
/// Places in it are counted in samples since the listening began.
#[derive(Default)]
pub struct Tape { samples: Vec<f32>, starts: usize }

impl Tape {
    pub fn push(&mut self, heard: &[f32]) { self.samples.extend_from_slice(heard) }

    /// The place just after the last sample.
    pub fn end(&self) -> usize { self.starts + self.samples.len() }

    /// What was heard from `from` up to `to`, as far as it is still kept.
    pub fn between(&self, from: usize, to: usize) -> &[f32] {
        let at = |place: usize| place.clamp(self.starts, self.end()) - self.starts;
        &self.samples[at(from)..at(to).max(at(from))]
    }

    /// Everything before `place` is no longer needed.
    pub fn forget_before(&mut self, place: usize) {
        let gone = place.clamp(self.starts, self.end()) - self.starts;
        self.samples.drain(..gone);
        self.starts += gone;
    }
}

/// A piece is at least this long: shorter, and the speech model has too little to go by.
const SHORTEST: usize = RATE as usize * 2;
/// Somebody who never pauses is cut here anyway, where they were quietest.
const LONGEST: usize = RATE as usize * 8;
/// How far back from there the quietest place is looked for.
const BACK: usize = RATE as usize * 3;
/// A pause is this long...
const PAUSE: usize = RATE as usize * 16 / 100;
/// ...and this much quieter than the piece it ends.
const QUIET: f32 = 0.1;
/// The quietest place is looked for in steps of this.
const STEP: usize = RATE as usize / 50;
/// A pause is looked for each time this much more has been heard.
const OFTEN: usize = RATE as usize / 10;

fn loudness(sound: &[f32]) -> f32 {
    if sound.is_empty() { return 0.0 }
    (sound.iter().map(|s| s * s).sum::<f32>() / sound.len() as f32).sqrt()
}

/// Where the speech not yet read can be cut, counted from its start: in the
/// pause it has just come to, or, when it has gone on too long without one,
/// where it was quietest of late.  `None` while it should go on.
pub fn cut(unread: &[f32]) -> Option<usize> {
    if unread.len() < SHORTEST { return None }
    let last = unread.len() - PAUSE;
    if loudness(&unread[last..]) < QUIET * loudness(unread) { return Some(last + PAUSE / 2) }
    if unread.len() < LONGEST { return None }
    let from = (unread.len() - BACK).max(SHORTEST / 2);
    let quietest = (from..=last).step_by(STEP).min_by(|&a, &b| loudness(&unread[a..a + PAUSE]).total_cmp(&loudness(&unread[b..b + PAUSE])))?;
    Some(quietest + PAUSE / 2)
}

/// A turn somebody is in the middle of.
pub struct Turn {
    /// Where the detector noticed the speech.
    pub noticed: usize,
    /// Where the speech not yet read begins: a little before it was noticed, then at each cut.
    unread: usize,
    /// Up to where a pause has been looked for.
    looked: usize,
    /// The words so far.
    pub words: String,
    /// Whether its words are shown as it goes.  Not when nobody is looking,
    /// or when it goes to another model than the one that reads pieces.
    pub shown: bool,
    /// Whether it is settled that they are.  In a meeting held in several
    /// languages it is not until the turn's own language has been heard: the
    /// last turn's language says little about this one's.
    pub settled: bool,
}

impl Turn {
    /// A turn noticed at `noticed`.  The detector needs a moment to be sure
    /// of speech, so the first words are a little before that: `lead`.
    pub fn new(noticed: usize, lead: usize, shown: bool) -> Turn {
        let unread = noticed.saturating_sub(lead);
        Turn { noticed, unread, looked: unread, words: String::new(), shown, settled: true }
    }

    /// The same turn, with whether its words are shown still to be settled or not.
    pub fn settled(mut self, settled: bool) -> Turn { self.settled = settled; self }

    /// The next piece to read, when the speech has come to a place to cut it.
    pub fn piece<'a>(&mut self, tape: &'a Tape) -> Option<&'a [f32]> {
        if tape.end() < self.looked + OFTEN { return None }
        self.looked = tape.end();
        let unread = tape.between(self.unread, tape.end());
        let piece = &unread[..cut(unread)?];
        self.unread += piece.len();
        Some(piece)
    }

    /// From where the tape is still needed: the voice is told from where the
    /// speech was noticed, the words from where they have not been read.
    pub fn unread_from(&self) -> usize { self.noticed.min(self.unread) }

    pub fn add(&mut self, words: &str) {
        if words.is_empty() { return }
        if !self.words.is_empty() { self.words.push(' ') }
        self.words.push_str(words);
    }
}

/// Whether `words` are in the alphabet `lang` is written in.  A short piece
/// is now and then taken for another language altogether; shown, it would be
/// a line of Cyrillic in an English meeting.  An unknown language fits anything.
pub fn in_its_alphabet(lang: &str, words: &str) -> bool {
    let other = |c: char| matches!(c, '\u{0370}'..='\u{03FF}' | '\u{0400}'..='\u{04FF}');
    matches!(lang, "" | "bg" | "ru" | "uk" | "el") || !words.chars().any(other)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: usize = RATE as usize;

    /// A steady tone, like a voice that never stops.
    fn voice(samples: usize) -> Vec<f32> { (0..samples).map(|i| (i as f32 * 0.3).sin() * 0.5).collect() }
    fn silence(samples: usize) -> Vec<f32> { vec![0.0; samples] }

    #[test]
    fn the_tape_gives_back_what_it_still_keeps() {
        let mut tape = Tape::default();
        tape.push(&[1.0, 2.0, 3.0, 4.0]);
        assert_eq!(tape.between(1, 3), [2.0, 3.0]);
        tape.forget_before(2);
        assert_eq!((tape.end(), tape.between(0, 9)), (4, &[3.0, 4.0][..]));
        tape.push(&[5.0]);
        assert_eq!(tape.between(3, 5), [4.0, 5.0]);
        assert!(tape.between(9, 3).is_empty());
        tape.forget_before(99);
        assert_eq!((tape.end(), tape.between(0, 99).len()), (5, 0));
    }

    #[test]
    fn speech_is_not_cut_before_it_is_long_enough_to_read() {
        let mut said = voice(SECOND);
        said.extend(silence(SECOND / 2));
        assert_eq!(cut(&said), None);
    }

    #[test]
    fn speech_is_cut_in_the_pause_it_comes_to() {
        let mut said = voice(SECOND * 3);
        assert_eq!(cut(&said), None, "no pause yet");
        said.extend(silence(PAUSE));
        let at = cut(&said).unwrap();
        assert!(at > SECOND * 3 && at < said.len(), "{at}");
    }

    #[test]
    fn somebody_who_never_pauses_is_cut_where_they_were_quietest() {
        let mut said = voice(LONGEST - SECOND / 10);
        assert_eq!(cut(&said), None);
        // A softer moment two seconds back: not a pause, but the best there is.
        let soft = said.len() - SECOND * 2;
        for s in &mut said[soft..soft + PAUSE] { *s *= 0.3 }
        said.extend(voice(SECOND / 10));
        let at = cut(&said).unwrap();
        assert!(at.abs_diff(soft + PAUSE / 2) <= STEP, "{at} {soft}");
    }

    #[test]
    fn a_turn_is_read_piece_by_piece_each_part_once() {
        let mut tape = Tape::default();
        let mut turn = Turn::new(SECOND, SECOND / 2, true);
        tape.push(&silence(SECOND));
        let mut pieces = vec![];
        for block in voice(SECOND * 3).chunks(SECOND / 100).chain(silence(SECOND / 2).chunks(SECOND / 100)).chain(voice(SECOND * 3).chunks(SECOND / 100)).chain(silence(SECOND / 2).chunks(SECOND / 100)) {
            tape.push(block);
            if let Some(piece) = turn.piece(&tape) { pieces.push(piece.len()) }
        }
        assert_eq!(pieces.len(), 2, "{pieces:?}");
        // Together they are the turn from half a second before it was noticed, up to the last pause.
        let read: usize = pieces.iter().sum();
        assert!(read > SECOND * 7 && read < tape.end() - SECOND / 2, "{read}");
    }

    #[test]
    fn the_words_of_the_pieces_are_put_together() {
        let mut turn = Turn::new(0, 0, true);
        for words in ["So the price", "", "stays as it is."] { turn.add(words) }
        assert_eq!(turn.words, "So the price stays as it is.");
    }

    #[test]
    fn words_in_another_alphabet_than_the_speakers_are_not_shown() {
        assert!(in_its_alphabet("en", "Ask not what your country can do for you."));
        assert!(in_its_alphabet("no", "Blåbærsyltetøy på brødskiva."));
        assert!(!in_its_alphabet("en", "Венелис."));
        assert!(in_its_alphabet("uk", "Доброго ранку."));
        assert!(in_its_alphabet("", "Венелис."));
    }
}
