//! Whose turn it is.  The speaker model turns the sound of a turn into a print: a list of
//! numbers that describe the voice in it.  The print of one turn is rough, so a voice is
//! learned from every longer turn it has, and a turn belongs to the voice its own print is
//! nearest to.  What was measured is in `docs/research/speech.md`.

use elg_core::{meeting::anonymous, voices::{alike, size, Heard, Signature}};
use std::collections::BTreeMap;

/// How near a turn is to a voice heard in this meeting to be in that voice.
const SAME: f32 = 0.40;
/// How near it is to somebody named in an earlier meeting to be them: a stranger given a
/// friend's name is worse than a friend given a number.
const MET: f32 = 0.60;
/// The seconds of speech a print needs to teach a voice, or to be one not heard before.
const LONG: f32 = 2.0;
/// No turn counts for more than this many seconds: a long one may hold more than one person.
const MOST: f32 = 10.0;

struct Voice {
    name: String,
    /// What was known of it before this meeting.
    met: Signature,
    /// How it has sounded in this meeting: the prints of its turns added together, each as
    /// heavy as its seconds.
    heard: Signature,
    /// It has spoken in this meeting.
    here: bool,
    /// How much of it had been heard when the app was told last.
    told: f32,
}

impl Voice {
    /// How near a turn is to the voice, by everything known of it.
    fn nearness(&self, print: &[f32]) -> f32 {
        let known: Signature = self.met.iter().zip(&self.heard).map(|(met, heard)| met + heard).collect();
        alike(&known, print)
    }
}

/// The voices of the meeting, and the people the user has named.
#[derive(Default)]
pub struct Known {
    voices: Vec<Voice>,
    /// The highest number a voice has been given.
    numbered: usize,
}

/// Whose a turn is, with how the voice has sounded in this meeting where that is news for the
/// app: of a voice not heard before, and of one known twice as well as when it was told last.
#[derive(Debug, PartialEq)]
pub struct Turn { pub name: String, pub news: Option<Signature> }

/// A print as heavy as `seconds`; `None` of one that says nothing.
fn weighed(print: &[f32], seconds: f32) -> Option<Signature> {
    let size = size(print);
    size.is_normal().then(|| print.iter().map(|x| x / size * seconds).collect())
}

impl Known {
    /// The people the user has `named`, and the voices of the `meeting` when it goes on after
    /// a pause: they keep their names and their numbers.
    pub fn new(named: &BTreeMap<String, Signature>, meeting: &Heard) -> Known {
        let mut voices: Vec<Voice> = meeting.voices.iter()
            .map(|(name, heard)| Voice { name: name.clone(), met: vec![0.0; heard.len()], heard: heard.clone(), here: true, told: size(heard) }).collect();
        for (name, print) in named.iter().filter(|(name, _)| !anonymous(name)) {
            // As heavy as one long turn: how they sound today soon counts for more.
            let Some(met) = weighed(print, MOST) else { continue };
            match voices.iter_mut().find(|voice| voice.name == *name && voice.heard.len() == met.len()) {
                Some(voice) => voice.met = met,
                None => voices.push(Voice { name: name.clone(), heard: vec![0.0; met.len()], met, here: meeting.names.values().any(|n| n == name), told: 0.0 }),
            }
        }
        let numbers = meeting.voices.keys().chain(meeting.names.keys()).filter_map(|label| label.strip_prefix("Speaker ")?.parse().ok());
        Known { voices, numbered: numbers.max().unwrap_or(0) }
    }

    /// The voice nearest to a print, of those that count at that nearness.
    fn nearest(&self, print: &[f32], counts: impl Fn(&Voice, f32) -> bool) -> Option<usize> {
        let near = self.voices.iter().map(|voice| voice.nearness(print)).enumerate();
        near.filter(|&(at, near)| counts(&self.voices[at], near)).max_by(|a, b| a.1.total_cmp(&b.1)).map(|(at, _)| at)
    }

    fn sure(&self, print: &[f32]) -> Option<usize> {
        self.nearest(print, |voice, near| near >= if voice.here { SAME } else { MET })
    }

    /// The voice a print is surely in: to show while somebody is talking.
    pub fn near(&self, print: &[f32]) -> Option<&str> { self.sure(print).map(|at| self.voices[at].name.as_str()) }

    /// Whose a finished turn is; a longer one teaches the voice.  `None` when it is too short
    /// to be a voice of its own and nobody has been heard yet.
    pub fn whose(&mut self, print: &[f32], seconds: f32) -> Option<Turn> {
        let long = seconds >= LONG;
        let print = weighed(print, seconds.min(MOST))?;
        let at = match self.sure(&print) {
            Some(at) => at,
            None if long => {
                self.numbered += 1;
                let nothing = vec![0.0; print.len()];
                self.voices.push(Voice { name: format!("Speaker {}", self.numbered), met: nothing.clone(), heard: nothing, here: true, told: 0.0 });
                self.voices.len() - 1
            }
            None => self.nearest(&print, |voice, _| voice.here)?,
        };
        let voice = &mut self.voices[at];
        voice.here = true;
        if long { for (heard, turn) in voice.heard.iter_mut().zip(&print) { *heard += turn } }
        let news = long && size(&voice.heard) >= 2.0 * voice.told;
        if news { voice.told = size(&voice.heard) }
        Some(Turn { name: voice.name.clone(), news: news.then(|| voice.heard.clone()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The print of a turn by one of three people, as rough as real ones: `off` says how far
    /// it is from what their voice is like, and in which direction.
    fn turn(person: usize, off: f32, way: usize) -> Vec<f32> {
        let mut print = vec![0.0; 16];
        print[person] = 1.0;
        print[4 + way] = off;
        print
    }
    fn name(known: &mut Known, print: &[f32], seconds: f32) -> String { known.whose(print, seconds).unwrap().name }
    fn nobody() -> Known { Known::new(&BTreeMap::new(), &Heard::default()) }

    #[test]
    fn a_voice_is_learned_from_all_its_turns() {
        // No two of these are near each other (0.36), and all are the same person's.
        let mut known = nobody();
        let turns: Vec<_> = (0..8).map(|way| turn(0, 1.33, way)).collect();
        assert_eq!(name(&mut known, &turn(0, 0.8, 9), 5.0), "Speaker 1");
        for print in &turns { assert_eq!(name(&mut known, print, 5.0), "Speaker 1") }
        assert_eq!(name(&mut known, &turn(1, 0.8, 9), 5.0), "Speaker 2");
        assert_eq!(name(&mut known, &turn(0, 1.8, 10), 5.0), "Speaker 1", "known well by now");
    }

    #[test]
    fn a_short_turn_is_the_nearest_voices_and_never_a_new_one() {
        let mut known = nobody();
        assert_eq!(known.whose(&turn(0, 0.5, 0), 0.4), None, "nobody has been heard");
        name(&mut known, &turn(0, 0.5, 0), 4.0);
        name(&mut known, &turn(1, 0.5, 1), 4.0);
        // Who spoke last says nothing: a "yeah" is usually somebody else's.
        assert_eq!(name(&mut known, &turn(0, 3.0, 5), 0.4), "Speaker 1");
        let stranger = turn(2, 0.0, 0);
        assert!(["Speaker 1", "Speaker 2"].contains(&name(&mut known, &stranger, 0.4).as_str()));
        assert_eq!(name(&mut known, &stranger, 4.0), "Speaker 3");
    }

    #[test]
    fn a_short_turn_teaches_nothing() {
        let mut known = nobody();
        name(&mut known, &turn(0, 0.0, 0), 4.0);
        for _ in 0..50 { name(&mut known, &turn(0, 2.0, 1), 0.4); }
        assert_eq!(known.near(&turn(0, 2.2, 2)), Some("Speaker 1"));
    }

    #[test]
    fn somebody_met_before_has_to_be_surely_them_and_is_then_like_the_others() {
        let lena = BTreeMap::from([("Lena".to_string(), turn(0, 0.0, 0))]);
        let near = |how: f32| { let off = (1.0 / (how * how) - 1.0f32).sqrt(); turn(0, off, 3) };
        let mut known = Known::new(&lena, &Heard::default());
        assert_eq!(known.near(&near(MET - 0.02)), None);
        assert_eq!(name(&mut known, &near(MET - 0.02), 4.0), "Speaker 1", "somebody a little like Lena");
        let mut known = Known::new(&lena, &Heard::default());
        assert_eq!(known.whose(&near(MET - 0.02), 0.4), None, "nor is a word enough");
        assert_eq!(name(&mut known, &near(MET + 0.02), 4.0), "Lena");
        let other = { let mut print = near(SAME + 0.02); print.swap(4 + 3, 4 + 7); print };
        assert_eq!(name(&mut known, &other, 4.0), "Lena", "she is here");
    }

    #[test]
    fn the_app_is_told_of_a_voice_when_it_is_new_and_when_it_is_known_twice_as_well() {
        let mut known = nobody();
        let news: Vec<bool> = (0..8).map(|_| known.whose(&turn(0, 0.5, 0), 4.0).unwrap().news.is_some()).collect();
        assert_eq!(news, [true, true, false, true, false, false, false, true]);      // 4, 8, 16, 32 seconds
        assert_eq!(known.whose(&turn(0, 0.5, 1), 0.4).unwrap().news, None);
    }

    #[test]
    fn a_meeting_that_goes_on_keeps_its_voices_and_their_numbers() {
        let mut before = nobody();
        let mut meeting = Heard::default();
        for person in 0..3 {
            let turn = before.whose(&turn(person, 0.5, person), 4.0).unwrap();
            meeting.voices.insert(turn.name, turn.news.unwrap());
        }
        // The second was named: the voice is in the book by now, and no longer without a name.
        let book = BTreeMap::from([("Lena".to_string(), meeting.voices.remove("Speaker 2").unwrap())]);
        meeting.names.insert("Speaker 2".into(), "Lena".into());
        let mut after = Known::new(&book, &meeting);
        let near = |person| turn(person, 1.9, 9 + person);       // 0.42: the same voice, and no proof of somebody met before
        assert_eq!(name(&mut after, &near(2), 4.0), "Speaker 3");
        assert_eq!(name(&mut after, &near(1), 4.0), "Lena");
        assert_eq!(name(&mut after, &near(0), 4.0), "Speaker 1");
        assert_eq!(name(&mut after, &turn(3, 0.0, 0), 4.0), "Speaker 4", "somebody new gets a number nobody had");
    }

    #[test]
    fn of_somebody_met_before_the_app_is_told_how_they_sound_today() {
        // Known from an earlier meeting by a voice a little unlike today's, and well.
        let lena = BTreeMap::from([("Lena".to_string(), turn(0, 0.4, 0).iter().map(|x| x * 300.0).collect())]);
        let mut known = Known::new(&lena, &Heard::default());
        let today = turn(0, 0.4, 1);
        let told = known.whose(&today, 4.0).unwrap();
        assert_eq!(told.name, "Lena");
        let near = |a: &[f32], b: &[f32]| alike(a, b) > 0.999;
        assert!(near(&told.news.clone().unwrap(), &today), "nothing of what was known already");
        // After a pause she goes on as she was, and is told of again when known twice as well.
        let mut after = Known::new(&lena, &Heard { voices: [("Lena".to_string(), told.news.unwrap())].into(), names: BTreeMap::new() });
        assert_eq!(name(&mut after, &turn(0, 1.6, 9), 1.0), "Lena", "less alike than somebody met before would have to be");
        let news = after.whose(&today, 4.0).unwrap().news.unwrap();
        assert!(near(&news, &today) && (size(&news) - 8.0).abs() < 0.01, "{}", size(&news));
    }

    #[test]
    fn a_print_that_says_nothing_is_nobodys() {
        let mut known = nobody();
        assert_eq!(known.whose(&[], 4.0), None);
        assert_eq!(known.whose(&[0.0; 16], 4.0), None);
        name(&mut known, &turn(0, 0.5, 0), 4.0);
        assert_eq!(known.near(&[f32::NAN; 16]), None);
        assert_eq!(known.whose(&[f32::NAN; 16], 4.0), None);
        // A name kept with the print of another speaker model says nothing here.
        let mut known = Known::new(&BTreeMap::from([("Lena".to_string(), vec![1.0; 3])]), &Heard::default());
        assert_eq!(name(&mut known, &turn(0, 0.5, 0), 4.0), "Speaker 1");
    }
}
