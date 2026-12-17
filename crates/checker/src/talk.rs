//! Which checklist items the talk is about right now.
//!
//! Three signals for each item: how close the last few turns are to it in
//! meaning, how much closer that is than in the meeting so far (an item can be
//! a little close to everything that is said), and how many of its words were
//! used, where words that come up all the time count for less.
//!
//! And one plain rule beside them: a turn that says an item's own words is
//! about it.  The signals need some of the meeting behind them to compare
//! with; "Next, the migration email" does not.
use crate::{alike, heads::Bar, stems};
use std::collections::HashMap;

/// At most so many characters of what was said are looked at, from the end.
const WINDOW: usize = 900;

#[derive(Default)]
pub struct Talk {
    /// The meaning of the talk at each turn so far.
    windows: Vec<Vec<f32>>,
    /// In how many turns each word was used.
    used: HashMap<String, u32>,
    items: HashMap<String, Vec<f32>>,
}

/// The end of what was said, with this turn last.
fn window(before: &str, turn: &str) -> String {
    let said = if before.is_empty() { turn.to_string() } else { format!("{} {turn}", before.replace('\n', " ")) };
    let cut = said.char_indices().rev().nth(WINDOW - 1).map_or(0, |(i, _)| i);
    said[cut..].to_string()
}

impl Talk {
    /// The items the talk is about after `turn`.  With nothing said before it, a new meeting begins.
    pub fn about(&mut self, bar: &Bar<3>, before: &str, turn: &str, items: &[String], mut meaning: impl FnMut(&str) -> Result<Vec<f32>, String>) -> Result<Vec<usize>, String> {
        if before.is_empty() { *self = Talk::default() }
        let said = window(before, turn);
        self.windows.push(meaning(&format!("passage: {said}"))?);
        for word in stems(turn, 4) { *self.used.entry(word).or_default() += 1 }
        let (said, now) = (stems(&said, 4), stems(turn, 4));
        let mut about = vec![];
        for (i, item) in items.iter().enumerate() {
            if !self.items.contains_key(item) { self.items.insert(item.clone(), meaning(&format!("query: {item}"))?); }
            if named(item, &now) || bar.passes(self.signals(&self.items[item], item, &said)) { about.push(i) }
        }
        Ok(about)
    }

    fn signals(&self, meaning: &[f32], item: &str, said: &std::collections::BTreeSet<String>) -> [f64; 3] {
        let close: Vec<f64> = self.windows.iter().map(|w| alike(w, meaning)).collect();
        let now = close.last().copied().unwrap_or(0.0);
        let usual = close.iter().sum::<f64>() / close.len().max(1) as f64;
        let words = stems(item, 4);
        let weight = |w: &String| 1.0 / f64::from(1 + self.used.get(w).copied().unwrap_or(0)).sqrt();
        let all: f64 = words.iter().map(weight).sum();
        let shared: f64 = words.intersection(said).map(weight).sum();
        [now, now - usual, if all > 0.0 { shared / all } else { 0.0 }]
    }
}

/// Whether a turn uses all of an item's words.  One word alone is too little to go by.
fn named(item: &str, turn: &std::collections::BTreeSet<String>) -> bool {
    let words = stems(item, 4);
    // "emails" says "email".
    words.len() >= 2 && words.iter().all(|word| turn.iter().any(|said| said.starts_with(word.as_str())))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A meaning with one number for prices and one for trains.
    fn meaning(text: &str) -> Result<Vec<f32>, String> {
        let t = text.to_lowercase();
        Ok(vec![if t.contains("pric") { 1.0 } else { 0.0 }, if t.contains("train") { 1.0 } else { 0.0 }])
    }
    fn items() -> Vec<String> { vec!["Pricing".into(), "Trains".into()] }

    #[test]
    fn the_window_ends_with_the_turn_and_is_cut_by_letters() {
        assert_eq!(window("", "Now."), "Now.");
        assert_eq!(window("One.\nTwo.", "Now."), "One. Two. Now.");
        assert_eq!(window(&"å".repeat(2000), "Nå.").chars().count(), WINDOW);
    }

    #[test]
    fn an_item_is_talked_about_when_the_talk_comes_closer_to_it_than_usual() {
        let bar = Bar { weights: [0.0, 1.0, 0.0], bias: 0.0, bar: 0.4, usual: 0.0, near: None };
        let mut t = Talk::default();
        assert!(t.about(&bar, "", "Hello.", &items(), meaning).unwrap().is_empty());
        assert_eq!(t.about(&bar, "Hello.", "The price, then.", &items(), meaning).unwrap(), [0]);
    }

    #[test]
    fn a_turn_that_says_an_items_own_words_is_about_it() {
        let never = Bar { weights: [0.0; 3], bias: -9.0, bar: 0.0, usual: 0.0, near: None };
        let items = vec!["The migration email".to_string(), "Pricing".to_string(), "Email the board".to_string()];
        let mut t = Talk::default();
        assert_eq!(t.about(&never, "", "Next, the migration emails. Who writes them?", &items, meaning).unwrap(), [0]);
        assert!(t.about(&never, "x", "Pricing and an email.", &items, meaning).unwrap().is_empty(), "one word, or half of them, is not the item");
    }

    #[test]
    fn words_used_all_the_time_count_for_less() {
        let mut t = Talk::default();
        let bar = Bar { weights: [0.0; 3], bias: 0.0, bar: 0.0, usual: 0.0, near: None };
        for before in ["", "x", "x"] { t.about(&bar, before, "Our project is fine.", &[], meaning).unwrap(); }
        let said = stems("the project", 4);
        let [_, _, shared] = t.signals(&[0.0, 0.0], "project budget", &said);
        assert!((shared - 0.5 / 1.5).abs() < 1e-9, "{shared}");
        assert_eq!(t.signals(&[0.0, 0.0], "Q3", &said)[2], 0.0, "nothing to compare words with");
    }

    #[test]
    fn a_new_meeting_starts_afresh() {
        let bar = Bar { weights: [0.0; 3], bias: 0.0, bar: 0.0, usual: 0.0, near: None };
        let mut t = Talk::default();
        for before in ["", "x", ""] { t.about(&bar, before, "Our project.", &[], meaning).unwrap(); }
        assert_eq!((t.windows.len(), t.used["projec"]), (1, 1));
    }
}
