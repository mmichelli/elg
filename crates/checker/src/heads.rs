//! The weights that decide, on top of what the models make of the words.
//! train/fit.py fits them; each is a weighted sum and a bar.
use crate::model::failed;
use serde::Deserialize;

/// Yes when the weighted sum of some signals passes the bar.
#[derive(Deserialize)]
pub struct Bar<const N: usize> {
    #[serde(with = "signals")]
    pub weights: [f64; N],
    pub bias: f64,
    pub bar: f64,
    /// What stands in for the runner-up when there are few questions to compare with.
    #[serde(default)]
    pub usual: f64,
    /// So close in meaning that the bar does not matter: the question, nearly word for word.
    #[serde(default)]
    pub near: Option<f64>,
}

mod signals {
    use serde::{de::Error, Deserialize, Deserializer};
    pub fn deserialize<'d, D: Deserializer<'d>, const N: usize>(d: D) -> Result<[f64; N], D::Error> {
        Vec::<f64>::deserialize(d)?.try_into().map_err(|v: Vec<f64>| D::Error::custom(format!("{} weights, not {N}", v.len())))
    }
}

impl<const N: usize> Bar<N> {
    pub fn score(&self, signals: [f64; N]) -> f64 { self.bias + self.weights.iter().zip(signals).map(|(w, s)| w * s).sum::<f64>() }
    pub fn passes(&self, signals: [f64; N]) -> bool { self.score(signals) > self.bar }
}

/// The kinds a turn can be, in the order of their weights.
const KINDS: [&str; 4] = ["other", "decision", "action", "question"];

/// For each kind, a weight for every number of the meaning and for three signs on the surface, then a bias.
#[derive(Deserialize)]
pub struct Kinds { weights: Vec<Vec<f32>> }

impl Kinds {
    /// The likeliest kind, when it is likelier than all the others together.
    pub fn of(&self, turn: &str, meaning: &[f32]) -> &'static str {
        let sign = |yes: bool| if yes { 1.0 } else { 0.0 };
        let surface = [sign(turn.contains('?')), sign(turn.trim().ends_with('?')), (turn.chars().count() as f32 / 200.0).min(2.0), 1.0];
        let scores: Vec<f32> = self.weights.iter().map(|w| w.iter().zip(meaning.iter().chain(&surface)).map(|(w, x)| w * x).sum()).collect();
        let top = scores.iter().copied().fold(f32::MIN, f32::max);
        let all: f32 = scores.iter().map(|s| (s - top).exp()).sum();
        let best = scores.iter().position(|&s| s == top).unwrap_or(0);
        if 1.0 / all > 0.5 { KINDS[best] } else { KINDS[0] }
    }
}

#[derive(Deserialize)]
pub struct Heads { pub talk: Bar<3>, pub asked: Bar<4>, pub kinds: Kinds }

impl Heads {
    pub fn open(path: &std::path::Path) -> Result<Heads, String> {
        let heads: Heads = serde_json::from_slice(&std::fs::read(path).map_err(failed("weights"))?).map_err(failed("weights"))?;
        if heads.kinds.weights.len() != KINDS.len() { return Err("weights: not one set for each kind".into()) }
        Ok(heads)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_is_passed_by_enough_of_its_signals() {
        let bar = Bar { weights: [2.0, 1.0], bias: -1.0, bar: 0.5, usual: 0.0, near: None };
        assert!(bar.passes([0.5, 1.0]));
        assert!(!bar.passes([0.5, 0.5]));
    }

    #[test]
    fn a_turn_is_other_unless_one_kind_is_likely() {
        // One number of meaning; the second sign on the surface is a question mark at the end.
        let w = |meaning: f32, asks: f32| vec![meaning, 0.0, asks, 0.0, 0.0];
        let kinds = Kinds { weights: vec![w(0.0, 0.0), w(3.0, 0.0), w(3.0, 0.0), w(0.0, 4.0)] };
        assert_eq!(kinds.of("Right.", &[0.0]), "other");
        assert_eq!(kinds.of("Is it?", &[0.0]), "question");
        // Two are as likely: neither is likelier than the rest.
        assert_eq!(kinds.of("We'll do it.", &[1.0]), "other");
    }

    #[test]
    fn weights_for_another_number_of_signals_are_refused() {
        assert!(serde_json::from_str::<Bar<3>>(r#"{"weights":[1,2],"bias":0,"bar":0}"#).is_err());
    }
}
