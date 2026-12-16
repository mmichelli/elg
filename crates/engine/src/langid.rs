//! Which language is being spoken: SpeechBrain's VoxLingua107 detector
//! (scripts/lang-id/export.py), run on the ONNX Runtime the engine ships.
//! Raw 16 kHz audio in, a log-probability for each of 107 languages out.

fn norwegian(l: &str) -> &str { if l == "nn" { "no" } else { l } }

/// The likeliest language of `among` (all of them when `among` is empty),
/// given the detector's log-probabilities in the order of `labels`.
/// Bokmål and Nynorsk count as one language, Norwegian ("no"): the detector
/// tells them apart poorly, and the same model writes both.
pub fn pick(logp: &[f32], labels: &[String], among: &[String]) -> Option<String> {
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
    best.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|(c, _)| c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels() -> Vec<String> { ["en", "no", "nn", "sv", "da"].map(String::from).to_vec() }

    #[test]
    fn the_likeliest_language_wins() {
        assert_eq!(pick(&[-0.5, -3.0, -4.0, -2.0, -2.5], &labels(), &[]), Some("en".into()));
    }

    #[test]
    fn only_the_meetings_languages_are_considered() {
        // Swedish is likeliest, but the meeting is in English and Norwegian.
        assert_eq!(pick(&[-3.0, -1.5, -4.0, -0.5, -2.5], &labels(), &["en".into(), "no".into()]), Some("no".into()));
    }

    #[test]
    fn bokmal_and_nynorsk_together_are_norwegian() {
        // Neither alone beats English; together they do.
        assert_eq!(pick(&[-1.0, -1.2, -1.2, -5.0, -5.0], &labels(), &["en".into(), "no".into()]), Some("no".into()));
        assert_eq!(pick(&[-3.0, -4.0, -0.5, -5.0, -5.0], &labels(), &[]), Some("no".into()));
    }

    #[test]
    fn a_meeting_language_the_detector_does_not_know_is_never_picked() {
        assert_eq!(pick(&[-1.0, -2.0, -3.0, -4.0, -5.0], &labels(), &["xx".into()]), None);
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
    pub fn guess(&mut self, samples: &[f32], among: &[String]) -> Option<String> {
        let samples = &samples[..samples.len().min(crate::RATE as usize * 5)];
        let wav = ort::value::Tensor::from_array(([1usize, samples.len()], samples.to_vec())).ok()?;
        let out = self.session.run(ort::inputs!["wav" => wav]).ok()?;
        let (_, logp) = out["logp"].try_extract_tensor::<f32>().ok()?;
        pick(logp, &self.labels, among)
    }
}
