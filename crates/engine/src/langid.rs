//! Which language is being spoken: SpeechBrain's VoxLingua107 detector
//! (scripts/lang-id/export.py), run on the ONNX Runtime the engine ships.
//! Raw 16 kHz audio in, a log-probability for each of 107 languages out.

fn norwegian(l: &str) -> &str { if l == "nn" { "no" } else { l } }

/// Norwegian, Danish and Swedish read alike: words do not say which of them a turn is in.
pub fn reads_alike(lang: &str) -> bool { matches!(norwegian(lang), "no" | "da" | "sv") }

/// What the detector made of a piece of speech.
#[derive(Debug, Clone, PartialEq)]
pub struct Guess {
    /// The likeliest of the meeting's languages.
    pub lang: String,
    /// Its share of the chance among the meeting's languages.
    pub share: f32,
    /// Its chance among every language the detector knows.  Low when the
    /// sound is like none of the meeting's languages: noise, a cough, one
    /// word, or speech with a strong accent.
    pub heard: f32,
    /// The chance, among every language, that it is Norwegian, Danish or
    /// Swedish, whichever of them: the detector takes one for another, and
    /// words do not tell them apart either (`wording`).
    pub scandinavian: f32,
}

/// The likeliest language of `among` (all of them when `among` is empty),
/// given the detector's log-probabilities in the order of `labels`.
/// Bokmål and Nynorsk count as one language, Norwegian ("no"): the detector
/// tells them apart poorly, and the same model writes both.
pub fn pick(logp: &[f32], labels: &[String], among: &[String]) -> Option<Guess> {
    let wanted = |l: &str| among.is_empty() || among.iter().any(|a| norwegian(a) == norwegian(l));
    let mut best: Vec<(String, f32)> = vec![];
    for (l, &p) in labels.iter().zip(logp) {
        if !wanted(l) { continue }
        let code = norwegian(l).to_string();
        match best.iter_mut().find(|(c, _)| *c == code) {
            // Bokmål or Nynorsk: either is Norwegian.
            Some((_, q)) => *q = (q.exp() + p.exp()).ln(),
            None => best.push((code, p)),
        }
    }
    let among: f32 = best.iter().map(|(_, p)| p.exp()).sum();
    let all: f32 = logp.iter().map(|p| p.exp()).sum();
    let scandinavian = labels.iter().zip(logp).filter(|(l, _)| reads_alike(l)).map(|(_, p)| p.exp()).sum::<f32>() / all;
    best.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|(lang, p)| Guess { lang, share: p.exp() / among, heard: p.exp() / all, scandinavian })
}

/// How sure the detector must be, between the meeting's languages, before a
/// speaker is taken to have changed language.  Laughter, a cough or one word
/// can look like anything; changing on them would load a model for nothing and
/// write the line, and the ones after it, in the wrong language.
pub const SURE: f32 = 0.9;
/// Being sure is enough when the detector hears the language itself: it has
/// at least this much of the chance among every language.
const HEARD: f32 = 0.5;
/// Otherwise the detector must be this sure, over a turn this long (seconds).
/// Speech with an accent is often like neither of the meeting's languages,
/// and still far more one of them than the other.
const VERY_SURE: f32 = 0.95;
const LONG: f32 = 2.0;

impl Guess {
    /// Whether this is enough to take a speaker to have changed language, in a turn of `seconds`.
    fn is_clear(&self, seconds: f32) -> bool {
        self.share >= SURE && self.heard >= HEARD || self.share >= VERY_SURE && seconds >= LONG
    }

    /// Whether a Norwegian speaker (`state`) surely still sounds Scandinavian.
    /// Such a turn is not another language of the meeting's, however much
    /// of it the detector takes for Swedish or Danish, and the main model's
    /// words would not say which of the three it is.  Without this, where
    /// any language may be spoken, one Norwegian turn in thirteen is in
    /// doubt (`doubts`; 707 turns, the recordings it was measured on and
    /// ones held back from them); seven in ten of those surely sound
    /// Scandinavian, as one English turn in doubt in 174 does.
    fn still_scandinavian(&self, state: &str) -> bool { norwegian(state) == "no" && self.scandinavian >= SURE }
}

/// The language of a speaker's turn of `seconds`, given their last one and
/// the guess.  A speaker who has not spoken yet is taken to speak the
/// meeting's first language; where none is listed they have none ("") until
/// the detector is sure, over a turn of two seconds or more, and the main
/// model reads them meanwhile.  Of 107 languages one is always close:
/// English with an accent comes out as Welsh or Dutch, a short turn of it
/// as Maori, and a speaker once taken for Welsh stays Welsh.
pub fn settle(last: &str, first: &str, guess: Option<Guess>, seconds: f32) -> String {
    let last = if last.is_empty() { first } else { last };
    let any = first.is_empty();
    match guess {
        Some(g) if g.lang == last || g.is_clear(seconds) && (!any || seconds >= LONG) => g.lang,
        _ => last.to_string(),
    }
}

/// Which of `among` a speaker's turn of `seconds` is in, when its words have
/// already said that it is one of them (Norwegian, Danish and Swedish read
/// alike): the one they spoke `last`, unless the sound is clearly another;
/// the likeliest, when they spoke none of these before.
pub fn among(last: &str, guess: Option<Guess>, seconds: f32) -> Option<String> {
    match guess {
        Some(g) if last.is_empty() || g.lang == last || g.is_clear(seconds) => Some(g.lang),
        _ => (!last.is_empty()).then(|| last.to_string()),
    }
}

/// Whether a turn of `seconds` may be in another language than the one its
/// speaker is in (`state`), going by what the detector made of its sound.
/// Not a verdict: a reason to let the main model hear the turn, whose words
/// then decide (`wording`).  So it asks for little.
///
/// Measured on open recordings of conversation (16 English speakers of AMI,
/// 66 Norwegian ones of NB Samtale), between Norwegian and English: this
/// lets the main model hear 81% of English turns of two to five seconds,
/// 97% of longer ones and half of shorter ones, and 0.4% of the Norwegian
/// turns of two to five seconds and none of the others.
pub fn doubts(state: &str, guess: Option<&Guess>, seconds: f32) -> bool {
    sounds_other(state, guess, seconds) || seconds >= HEARD_OUT && guess.is_some_and(|g| g.share < SURE && !g.still_scandinavian(state))
}

/// Whether a turn of `seconds` sounds more like another of the meeting's
/// languages than the one its speaker is in (`state`): the other is the
/// likelier over two seconds or more, or the detector is sure of it over
/// less.  On the same recordings a Norwegian turn does once in 300 and a
/// short one not once in 143, so where its words say nothing a turn that
/// does is taken not to be Norwegian.  A Norwegian speaker's turn that
/// surely sounds Scandinavian is none (`Guess::still_scandinavian`).
pub fn sounds_other(state: &str, guess: Option<&Guess>, seconds: f32) -> bool {
    guess.is_some_and(|g| g.lang != norwegian(state) && !g.still_scandinavian(state) && (seconds >= LONG || g.share >= SURE))
}

/// Whether a turn surely sounds Scandinavian, whichever of the languages it
/// is.  Half of the Norwegian turns under two seconds do, nine in ten of
/// longer ones, and one English turn in 150.
pub fn sounds_scandinavian(guess: Option<&Guess>) -> bool { guess.is_some_and(|g| g.scandinavian >= SURE) }

/// Whether a turn clearly sounds like `lang`: the detector gives it nine
/// tenths of the chance among every language it knows.  It does for four
/// Norwegian turns in five of two seconds and more (two in five of shorter
/// ones) and for one English turn in 400.
pub fn sounds_like(lang: &str, guess: Option<&Guess>) -> bool {
    guess.is_some_and(|g| g.lang == norwegian(lang) && g.heard >= SURE)
}

/// The detector listens to the first five seconds of a turn: one that long it has heard out.
const HEARD_OUT: f32 = 5.0;

/// Whether to say, for each turn, what the detector heard and what was made
/// of it: for measuring the rule above on recordings (DEVELOPERS.md).
pub fn explains() -> bool { std::env::var_os("ELG_EXPLAIN_LANGUAGES").is_some() }

/// The detector, loaded from models/lang-id.
pub struct Detector { session: ort::session::Session, labels: Vec<String> }

impl Detector {
    pub fn open(dir: &std::path::Path) -> Result<Detector, String> {
        let labels: Vec<String> = std::fs::read_to_string(dir.join("lang-id-labels.txt")).map_err(|e| format!("language labels: {e}"))?
            .lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let runtime = exe.parent().and_then(elg_core::onnx_runtime).ok_or(format!("no {} beside {}", elg_core::ONNX_RUNTIME, exe.display()))?;
        let env = ort::init_from(runtime).map_err(|e| e.to_string())?.build().map_err(|e| e.to_string())?;
        let session = ort::session::Session::builder(&env).map_err(|e| e.to_string())?
            .with_intra_threads(1).map_err(|e| e.to_string())?
            .commit_from_file(dir.join("lang-id.onnx")).map_err(|e| format!("language model: {e}"))?;
        Ok(Detector { session, labels })
    }

    /// The language of `samples` (16 kHz), among the meeting's languages,
    /// from their first five seconds: a quarter of a second of one core.
    /// Between Norwegian and English it is right for speech read aloud (100%
    /// and 99% on FLEURS).  In conversation it knows Norwegian (99% of turns
    /// over five seconds, 92% of those over two) and not English, which is
    /// the likeliest of its 107 languages for half the turns over five
    /// seconds and a sixth of those under two.  So it never decides alone
    /// where words can (`wording`).
    pub fn guess(&mut self, samples: &[f32], among: &[String]) -> Option<Guess> {
        let samples = &samples[..samples.len().min(crate::RATE as usize * 5)];
        let wav = ort::value::Tensor::from_array(([1usize, samples.len()], samples.to_vec())).ok()?;
        let out = self.session.run(ort::inputs!["wav" => wav]).ok()?;
        let (_, logp) = out["logp"].try_extract_tensor::<f32>().ok()?;
        if explains() {
            let mut all: Vec<(&String, f32)> = self.labels.iter().zip(logp.iter().map(|p| p.exp())).collect();
            all.sort_by(|a, b| b.1.total_cmp(&a.1));
            let top: Vec<String> = all.iter().take(5).map(|(l, p)| format!("{l} {p:.4}")).collect();
            eprintln!("elg-engine: languages: {:.1} s heard as {}", samples.len() as f32 / crate::RATE as f32, top.join(", "));
        }
        pick(logp, &self.labels, among)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels() -> Vec<String> { ["en", "no", "nn", "sv", "da"].map(String::from).to_vec() }

    #[test]
    fn of_languages_that_read_alike_the_likeliest_is_taken_and_then_kept() {
        assert_eq!(among("", guess("sv", 0.5, 0.3), 3.0).as_deref(), Some("sv"), "nothing spoken before: the likeliest");
        assert_eq!(among("sv", guess("no", 0.6, 0.4), 3.0).as_deref(), Some("sv"), "not clearly another");
        assert_eq!(among("sv", guess("no", 0.97, 0.6), 3.0).as_deref(), Some("no"));
        assert_eq!(among("", None, 3.0), None);
    }

    #[test]
    fn with_no_language_listed_a_short_turn_moves_nobody() {
        // Of 107 languages one is always close: a second and a half of English came out as Maori, 96% sure.
        assert_eq!(settle("en", "", guess("mi", 0.96, 0.96), 1.5), "en");
        assert_eq!(settle("", "", guess("te", 0.91, 0.91), 1.0), "");
        assert_eq!(settle("en", "", guess("ja", 0.96, 0.96), 3.0), "ja");
        assert_eq!(settle("en", "en", guess("de", 0.96, 0.96), 1.5), "de", "between two listed languages a short turn is enough");
    }

    #[test]
    fn with_no_language_listed_a_speaker_has_none_until_the_detector_is_sure() {
        assert_eq!(settle("", "", guess("cy", 0.6, 0.6), 3.0), "", "English with an accent, heard as Welsh");
        assert_eq!(settle("", "", guess("tr", 0.97, 0.97), 3.0), "tr");
        assert_eq!(settle("", "", None, 3.0), "");
    }

    #[test]
    fn a_turn_that_sounds_more_like_another_language_is_doubted() {
        assert!(doubts("no", guess("en", 0.6, 0.3).as_ref(), 2.5));
        assert!(!doubts("no", guess("no", 0.6, 0.3).as_ref(), 2.5));
    }

    #[test]
    fn a_turn_sounds_like_another_language_when_that_is_the_likelier_over_two_seconds() {
        assert!(sounds_other("no", guess("en", 0.6, 0.3).as_ref(), 2.5));
        assert!(!sounds_other("no", guess("no", 0.6, 0.3).as_ref(), 6.0), "unsure is not another language");
        assert!(!sounds_other("nn", guess("no", 0.97, 0.9).as_ref(), 6.0), "Bokmål and Nynorsk are one");
        assert!(!sounds_other("no", None, 8.0));
    }

    #[test]
    fn a_shorter_turn_sounds_like_another_language_only_when_the_detector_is_sure() {
        assert!(!sounds_other("no", guess("en", 0.6, 0.3).as_ref(), 1.5), "a Norwegian turn this short sounds English once in seventy");
        assert!(sounds_other("no", guess("en", 0.93, 0.2).as_ref(), 1.5));
    }

    #[test]
    fn a_turn_sounds_like_a_language_when_the_detector_hears_little_else() {
        assert!(sounds_like("no", guess("no", 0.99, 0.93).as_ref()));
        assert!(sounds_like("nn", guess("no", 0.99, 0.93).as_ref()));
        assert!(!sounds_like("no", guess("no", 0.99, 0.6).as_ref()), "likelier than English by far, and still not half of what it could be");
        assert!(!sounds_like("no", guess("en", 0.99, 0.93).as_ref()));
        assert!(!sounds_like("no", None));
    }

    #[test]
    fn a_long_turn_is_doubted_unless_its_language_is_clear() {
        assert!(doubts("no", guess("no", 0.8, 0.7).as_ref(), 6.0));
        assert!(!doubts("no", guess("no", 0.95, 0.4).as_ref(), 6.0));
        assert!(doubts("no", guess("en", 0.3, 0.2).as_ref(), 6.0), "three languages: English likeliest, Norwegian not clear");
    }

    #[test]
    fn a_short_turn_is_doubted_only_when_the_detector_is_sure() {
        assert!(!doubts("no", guess("en", 0.7, 0.4).as_ref(), 1.5));
        assert!(doubts("no", guess("en", 0.99, 0.9).as_ref(), 1.5));
        assert!(!doubts("no", None, 8.0), "nothing heard, nothing doubted");
    }

    #[test]
    fn bokmal_and_nynorsk_are_not_two_languages_to_doubt_between() {
        assert!(!doubts("nn", guess("no", 0.97, 0.9).as_ref(), 6.0));
    }

    #[test]
    fn the_likeliest_language_wins() {
        assert_eq!(pick(&[-0.5, -3.0, -4.0, -2.0, -2.5], &labels(), &[]).map(|g| g.lang), Some("en".into()));
    }

    #[test]
    fn only_the_meetings_languages_are_considered() {
        // Swedish is likeliest, but the meeting is in English and Norwegian.
        assert_eq!(pick(&[-3.0, -1.5, -4.0, -0.5, -2.5], &labels(), &["en".into(), "no".into()]).map(|g| g.lang), Some("no".into()));
    }

    #[test]
    fn bokmal_and_nynorsk_together_are_norwegian() {
        // Neither alone beats English; together they do.
        assert_eq!(pick(&[-1.0, -1.2, -1.2, -5.0, -5.0], &labels(), &["en".into(), "no".into()]).map(|g| g.lang), Some("no".into()));
        assert_eq!(pick(&[-3.0, -4.0, -0.5, -5.0, -5.0], &labels(), &[]).map(|g| g.lang), Some("no".into()));
    }

    #[test]
    fn the_share_is_among_the_meetings_languages() {
        // English and Norwegian equally likely: half each.
        let g = pick(&[-1.0, -1.0, -50.0, -0.1, -5.0], &labels(), &["en".into(), "no".into()]).unwrap();
        assert!((g.share - 0.5).abs() < 0.01, "{g:?}");
    }

    #[test]
    fn what_was_heard_is_the_chance_among_every_language() {
        // Swedish takes most of the chance: little is left for the meeting's own.
        let logp = [-1.0f32, -3.0, -50.0, -0.6, -5.0];
        let all: f32 = logp.iter().map(|p| p.exp()).sum();
        let g = pick(&logp, &labels(), &["en".into(), "no".into()]).unwrap();
        assert_eq!(g.lang, "en");
        assert!((g.heard - (-1.0f32).exp() / all).abs() < 0.001, "{g:?}");
        // With no languages listed the two are the same number.
        let g = pick(&logp, &labels(), &[]).unwrap();
        assert_eq!((g.lang.as_str(), g.share), ("sv", g.heard));
    }

    /// A guess of one language and nothing known of the others: it is Scandinavian as far as that language is.
    fn guess(lang: &str, share: f32, heard: f32) -> Option<Guess> {
        Some(Guess { lang: lang.into(), share, heard, scandinavian: if matches!(lang, "no" | "sv" | "da") { heard } else { 0.0 } })
    }

    /// A guess among every language, of which Norwegian, Danish and Swedish have `scandinavian` between them.
    fn of_all(lang: &str, share: f32, scandinavian: f32) -> Option<Guess> { Some(Guess { lang: lang.into(), share, heard: share, scandinavian }) }

    #[test]
    fn the_chance_of_a_scandinavian_language_is_counted_among_every_language() {
        // English, Bokmål, Nynorsk, Swedish, Danish; and a sixth language the meeting might be in.
        let labels: Vec<String> = ["en", "no", "nn", "sv", "da", "is"].map(String::from).to_vec();
        let logp = [0.05f32, 0.2, 0.1, 0.4, 0.05, 0.2].map(f32::ln);
        let g = pick(&logp, &labels, &[]).unwrap();
        assert_eq!(g.lang, "sv");
        assert!((g.scandinavian - 0.75).abs() < 0.001, "{g:?}");
        // Whatever the meeting's languages are: it says what the sound is like, not what was chosen.
        let g = pick(&logp, &labels, &["en".into(), "no".into()]).unwrap();
        assert!((g.scandinavian - 0.75).abs() < 0.001, "{g:?}");
    }

    #[test]
    fn a_norwegian_speakers_turn_that_surely_sounds_scandinavian_is_not_in_doubt() {
        // Heard as Swedish, or as Norwegian and Swedish by halves: words would not say which, and it is not English.
        let swedish = of_all("sv", 0.74, 0.99);
        assert!(!doubts("no", swedish.as_ref(), 3.5));
        assert!(!sounds_other("no", swedish.as_ref(), 3.5));
        assert!(!doubts("nn", of_all("no", 0.72, 0.99).as_ref(), 9.0));
        // A speaker of another language who sounds Scandinavian has changed language.
        assert!(doubts("ja", swedish.as_ref(), 3.5));
    }

    #[test]
    fn a_norwegian_speakers_turn_that_may_be_in_another_language_is_still_doubted() {
        assert!(doubts("no", of_all("no", 0.5, 0.5).as_ref(), 9.0), "Norwegian and English by halves");
        assert!(doubts("no", of_all("sv", 0.45, 0.75).as_ref(), 3.5), "a quarter of it is something else");
        assert!(sounds_other("no", of_all("fi", 0.63, 0.25).as_ref(), 2.5));
    }

    #[test]
    fn a_speaker_changes_language_when_the_detector_is_sure_and_hears_it() {
        assert_eq!(settle("en", "en", guess("no", 0.97, 0.80), 1.2), "no");
        assert_eq!(settle("en", "en", guess("no", 0.70, 0.65), 6.0), "en", "not sure enough");
    }

    #[test]
    fn a_sound_like_neither_language_changes_nothing() {
        // Measured: 1.3 s of noise, Norwegian 0.002 of the chance and English less.  It was taken for Norwegian,
        // and so were the English sentences after it.
        assert_eq!(settle("en", "en", guess("no", 0.95, 0.002), 1.3), "en");
        // "Ok.", 1.5 s: more Norwegian than English, and mostly something else.
        assert_eq!(settle("en", "en", guess("no", 0.93, 0.40), 1.5), "en");
    }

    #[test]
    fn a_long_turn_can_change_it_without_being_heard_clearly() {
        // English with an accent, after Norwegian: the detector gives most of the chance to other languages,
        // and of the meeting's two it is English by far.
        assert_eq!(settle("no", "en", guess("en", 0.96, 0.03), 8.4), "en");
        assert_eq!(settle("no", "en", guess("en", 0.96, 0.03), 1.9), "no", "too short for that");
        // Measured: eight seconds of English, unclear, nine to one for Norwegian.  Not enough.
        assert_eq!(settle("en", "en", guess("no", 0.91, 0.26), 8.1), "en");
    }

    #[test]
    fn a_speaker_starts_in_the_meetings_first_language() {
        // A first turn of noise that looks Norwegian stays English...
        assert_eq!(settle("", "en", guess("no", 0.89, 0.60), 3.0), "en");
        assert_eq!(settle("", "en", guess("no", 0.99, 0.01), 1.0), "en");
        // ...a first turn that is surely Norwegian does not.
        assert_eq!(settle("", "en", guess("no", 0.95, 0.90), 3.0), "no");
    }

    #[test]
    fn without_a_guess_the_last_language_stays() {
        assert_eq!(settle("en", "en", None, 3.0), "en");
        assert_eq!(settle("", "en", None, 0.5), "en");
    }

    #[test]
    fn a_meeting_language_the_detector_does_not_know_is_never_picked() {
        assert_eq!(pick(&[-1.0, -2.0, -3.0, -4.0, -5.0], &labels(), &["xx".into()]).map(|g| g.lang), None);
    }
}
