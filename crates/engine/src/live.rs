//! Words while somebody is still talking.
//!
//! A turn is transcribed when it ends, as a whole: that is the text the
//! meeting keeps.  Until then, while the user is looking at the transcript,
//! the turn so far is transcribed piece by piece, each piece once, and shown
//! as what is being said.  This module decides where a piece ends: at a
//! pause, so that a word is not cut in two.  It knows nothing of models.

use crate::{RATE, speech::LEAST};

/// A finished turn is read with this much of what was heard before it, and after it.  The
/// detector begins a turn where the voice is at its full strength and ends it where the voice
/// drops: a soft first sound falls outside, or a last one, and of words given from their very
/// first moment a model now and then makes nothing at all.
const BEFORE: usize = RATE as usize * 3 / 10;
const AFTER: usize = RATE as usize * 3 / 10;

/// The detector is sure of speech this long after the place it gives for its start: the
/// least voice it needs, and two of its windows, with some room.
const SURE: usize = (LEAST * RATE as f32) as usize + RATE as usize / 10;

/// How far back a turn is read from when it has just been noticed.
pub const LEAD: usize = SURE + BEFORE;

/// What was heard last, kept so that speech still in progress can be read.
/// Places in it are counted in samples since the listening began.
#[derive(Default)]
pub struct Tape {
    samples: Vec<f32>,
    starts: usize,
    /// Up to where a finished turn has been read.
    read: usize,
}

impl Tape {
    pub fn push(&mut self, heard: &[f32]) { self.samples.extend_from_slice(heard) }

    /// The place just after the last sample.
    pub fn end(&self) -> usize { self.starts + self.samples.len() }

    /// What was heard from `from` up to `to`, as far as it is still kept.
    pub fn between(&self, from: usize, to: usize) -> &[f32] {
        let at = |place: usize| place.clamp(self.starts, self.end()) - self.starts;
        &self.samples[at(from)..at(to).max(at(from))]
    }

    /// The sound to read a finished turn from, which the detector found from `start` to
    /// `end`: with a little of what was heard around it, as far as no other turn was read with that.
    pub fn turn(&mut self, start: usize, end: usize) -> Vec<f32> {
        let from = start.saturating_sub(BEFORE).max(self.read.min(start));
        self.read = (end + AFTER).min(self.end());
        self.between(from, self.read).to_vec()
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
    /// Where it begins, a little before it was noticed.  The tape is needed from here for as
    /// long as the turn goes on: when it ends it is read once more, as a whole.
    pub from: usize,
    /// Where the speech not yet read begins: at the start, then at each cut.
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
        let from = noticed.saturating_sub(lead);
        Turn { noticed, from, unread: from, looked: from, words: String::new(), shown, settled: true }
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

    /// Sound where each sample says its place.
    fn numbered(from: usize, to: usize) -> Vec<f32> { (from..to).map(|i| i as f32).collect() }
    fn first_and_last(sound: &[f32]) -> (usize, usize) { (sound[0] as usize, sound[sound.len() - 1] as usize + 1) }

    #[test]
    fn a_finished_turn_is_read_with_a_little_of_what_was_heard_around_it() {
        let mut tape = Tape::default();
        tape.push(&numbered(0, SECOND * 3));
        assert_eq!(first_and_last(&tape.turn(SECOND, SECOND * 2)), (SECOND - BEFORE, SECOND * 2 + AFTER));
        // As far as there is any: the first turn of a meeting, and one that Stop ended.
        let mut tape = Tape::default();
        tape.push(&numbered(0, SECOND));
        assert_eq!(first_and_last(&tape.turn(100, SECOND)), (0, SECOND));
    }

    #[test]
    fn what_one_turn_is_read_with_is_not_read_again_in_the_next() {
        let mut tape = Tape::default();
        tape.push(&numbered(0, SECOND * 9));
        let first = first_and_last(&tape.turn(SECOND, SECOND * 2));
        let second = first_and_last(&tape.turn(SECOND * 2 + AFTER + 100, SECOND * 4));
        assert_eq!(second.0, first.1, "from where the last one was read to");
        // Somebody who goes on past the longest turn: the next has all of its own speech.
        let third = first_and_last(&tape.turn(SECOND * 4 + 100, SECOND * 6));
        assert_eq!(third.0, SECOND * 4 + 100);
    }

    #[test]
    fn a_turn_read_as_it_was_said_can_still_be_read_whole_when_it_ends() {
        let (mut tape, mut turn, mut fed) = (Tape::default(), None::<Turn>, 0usize);
        let (start, end) = (SECOND * 2, SECOND * 9);
        let sure = start + (LEAST * RATE as f32) as usize + 2 * 576;
        for block in voice(SECOND * 10).chunks(SECOND / 10) {
            tape.push(block);
            tape.forget_before(turn.as_ref().map_or(fed.saturating_sub(LEAD), |turn| turn.from));
            fed += block.len();
            if turn.is_none() && fed > sure { turn = Some(Turn::new(fed - block.len(), LEAD, true)) }
            if let Some(turn) = &mut turn { turn.piece(&tape); }
        }
        assert_eq!(tape.turn(start, end).len(), BEFORE + (end - start) + AFTER);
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
