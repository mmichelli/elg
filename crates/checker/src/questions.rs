//! Which of the user's own questions somebody just asked, if any.
use crate::{alike, heads::Bar, stems};
use std::collections::BTreeSet;

/// With fewer questions than this, the next best says little about how sure the best one is.
const FEW: usize = 5;

/// One wording of a question: its meaning, and its words.
type Wording = (Vec<f32>, BTreeSet<String>);

/// The questions that have an answer, each with all its wordings.
pub struct Known(Vec<Vec<Wording>>);

/// The share of a wording's words that were said.
fn shared(words: &BTreeSet<String>, said: &BTreeSet<String>) -> f64 { words.intersection(said).count() as f64 / words.len().max(1) as f64 }

fn best(of: impl Iterator<Item = f64>) -> f64 { of.fold(f64::MIN, f64::max) }

impl Known {
    pub fn new(wordings: Vec<Vec<String>>, mut meaning: impl FnMut(&str) -> Result<Vec<f32>, String>) -> Result<Known, String> {
        wordings.into_iter().map(|q| q.into_iter().map(|w| Ok((meaning(&w)?, stems(&w, 3)))).collect()).collect::<Result<_, _>>().map(Known)
    }

    /// The question `turn` asks: the closest one, when it is close enough and stands out from the rest.
    pub fn asked(&self, bar: &Bar<4>, turn: &str, meaning: &[f32]) -> Option<usize> {
        let said = stems(turn, 3);
        let close: Vec<f64> = self.0.iter().map(|q| best(q.iter().map(|(m, _)| alike(m, meaning)))).collect();
        let words: Vec<f64> = self.0.iter().map(|q| best(q.iter().map(|(_, w)| shared(w, &said)))).collect();
        let top = (0..close.len()).max_by(|&a, &b| close[a].total_cmp(&close[b]))?;
        let next = |of: &[f64]| best(of.iter().enumerate().filter(|&(i, _)| i != top).map(|(_, &x)| x).chain([0.0]));
        let runner_up = if self.0.len() < FEW { next(&close).max(bar.usual) } else { next(&close) };
        let near = bar.near.is_some_and(|near| close[top] > near);
        (near || bar.passes([close[top], close[top] - runner_up, words[top], words[top] - next(&words)])).then_some(top)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known() -> Known {
        let meaning = |t: &str| Ok(if t.contains("servers") { vec![1.0, 0.0] } else { vec![0.0, 1.0] });
        Known::new(vec![vec!["What does it cost?".into()], vec!["Is it yours?".into(), "Can we use our own servers?".into()]], meaning).unwrap()
    }
    fn bar(usual: f64) -> Bar<4> { Bar { weights: [0.0, 1.0, 0.0, 0.0], bias: 0.0, bar: 0.5, usual, near: None } }

    #[test]
    fn any_wording_finds_its_question() {
        assert_eq!(known().asked(&bar(0.0), "On our servers?", &[1.0, 0.0]), Some(1));
    }

    #[test]
    fn with_few_questions_a_lone_match_has_to_be_closer() {
        assert_eq!(known().asked(&bar(0.6), "On our servers?", &[1.0, 0.0]), None);
    }

    #[test]
    fn a_question_asked_word_for_word_is_always_found() {
        let strict = Bar { weights: [0.0; 4], bias: -1.0, bar: 0.0, usual: 0.0, near: Some(0.9) };
        assert_eq!(known().asked(&strict, "Can we use our own servers?", &[1.0, 0.0]), Some(1));
        assert_eq!(known().asked(&strict, "Our servers?", &[0.8, 0.6]), None);
    }

    #[test]
    fn shared_words_count_against_the_next_best() {
        let words = Bar { weights: [0.0, 0.0, 1.0, 1.0], bias: 0.0, bar: 0.9, usual: 0.0, near: None };
        assert_eq!(known().asked(&words, "Can we use our own servers here?", &[1.0, 0.0]), Some(1));
        assert_eq!(known().asked(&words, "What does our server do?", &[1.0, 0.0]), None);
    }
}
