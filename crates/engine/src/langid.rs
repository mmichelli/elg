//! Which language is being spoken: SpeechBrain's VoxLingua107 detector
//! (scripts/lang-id/export.py), run on the ONNX Runtime the engine ships.
//! Raw 16 kHz audio in, a log-probability for each of 107 languages out.

fn norwegian(l: &str) -> &str { if l == "nn" { "no" } else { l } }

/// The likeliest language of `among` (all of them when `among` is empty),
/// given the detector's log-probabilities in the order of `labels`, and its
/// share of the chance among those languages.
/// Bokmål and Nynorsk count as one language, Norwegian ("no"): the detector
/// tells them apart poorly, and the same model writes both.
pub fn pick(logp: &[f32], labels: &[String], among: &[String]) -> Option<(String, f32)> {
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
    let total: f32 = best.iter().map(|(_, p)| p.exp()).sum();
    best.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|(c, p)| (c, p.exp() / total))
}

/// How sure the detector must be before a speaker is taken to have changed
/// language.  Laughter, a cough or one word can look like anything; changing
/// on them would load a model for nothing and write the line in the wrong one.
pub const SURE: f32 = 0.9;

/// The language of a speaker's turn, given their last one and the guess.
/// A speaker who has not spoken yet is taken to speak the meeting's first
/// language.
pub fn settle(last: &str, first: &str, guess: Option<(String, f32)>) -> String {
    let last = if last.is_empty() { first } else { last };
    match guess {
        Some((lang, share)) if last.is_empty() || lang == last || share >= SURE => lang,
        _ => last.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels() -> Vec<String> { ["en", "no", "nn", "sv", "da"].map(String::from).to_vec() }

    #[test]
    fn the_likeliest_language_wins() {
        assert_eq!(pick(&[-0.5, -3.0, -4.0, -2.0, -2.5], &labels(), &[]).map(|p| p.0), Some("en".into()));
    }

    #[test]
    fn only_the_meetings_languages_are_considered() {
        // Swedish is likeliest, but the meeting is in English and Norwegian.
        assert_eq!(pick(&[-3.0, -1.5, -4.0, -0.5, -2.5], &labels(), &["en".into(), "no".into()]).map(|p| p.0), Some("no".into()));
    }

    #[test]
    fn bokmal_and_nynorsk_together_are_norwegian() {
        // Neither alone beats English; together they do.
        assert_eq!(pick(&[-1.0, -1.2, -1.2, -5.0, -5.0], &labels(), &["en".into(), "no".into()]).map(|p| p.0), Some("no".into()));
        assert_eq!(pick(&[-3.0, -4.0, -0.5, -5.0, -5.0], &labels(), &[]).map(|p| p.0), Some("no".into()));
    }

    #[test]
    fn the_share_is_among_the_meetings_languages() {
        // English and Norwegian equally likely: half each.
        let (_, share) = pick(&[-1.0, -1.0, -50.0, -0.1, -5.0], &labels(), &["en".into(), "no".into()]).unwrap();
        assert!((share - 0.5).abs() < 0.01, "{share}");
    }

    #[test]
    fn a_speaker_changes_language_only_when_the_detector_is_sure() {
        assert_eq!(settle("en", "en", Some(("no".into(), 0.95))), "no");
        assert_eq!(settle("en", "en", Some(("no".into(), 0.70))), "en");
    }

    #[test]
    fn a_speaker_starts_in_the_meetings_first_language() {
        // A first turn of noise that looks Norwegian stays English...
        assert_eq!(settle("", "en", Some(("no".into(), 0.89))), "en");
        // ...a first turn that is surely Norwegian does not.
        assert_eq!(settle("", "en", Some(("no".into(), 0.95))), "no");
    }

    #[test]
    fn without_the_meetings_languages_the_first_turn_takes_any_guess() {
        assert_eq!(settle("", "", Some(("no".into(), 0.60))), "no");
    }

    #[test]
    fn without_a_guess_the_last_language_stays() {
        assert_eq!(settle("en", "en", None), "en");
        assert_eq!(settle("", "en", None), "en");
    }

    #[test]
    fn a_meeting_language_the_detector_does_not_know_is_never_picked() {
        assert_eq!(pick(&[-1.0, -2.0, -3.0, -4.0, -5.0], &labels(), &["xx".into()]).map(|p| p.0), None);
    }
}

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

    /// The language of `samples` (16 kHz), among the meeting's languages.
    /// The first five seconds are enough (100% Norwegian, 99% English right
    /// on FLEURS) and cost a quarter of a second of one core.
    pub fn guess(&mut self, samples: &[f32], among: &[String]) -> Option<(String, f32)> {
        let samples = &samples[..samples.len().min(crate::RATE as usize * 5)];
        let wav = ort::value::Tensor::from_array(([1usize, samples.len()], samples.to_vec())).ok()?;
        let out = self.session.run(ort::inputs!["wav" => wav]).ok()?;
        let (_, logp) = out["logp"].try_extract_tensor::<f32>().ok()?;
        pick(logp, &self.labels, among)
    }
}
