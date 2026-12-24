//! Which few of the things people said may answer a question the user wrote
//! down (spec: Page.tla, Show).
//!
//! Two steps.  The words the question shares with what was said pick some
//! that may.  Then a small model that reads the question and each of those
//! together sorts them.  While a meeting is on, one of the three is from what
//! was just said: that is when people press the key.
//!
//! Of 174 questions on 18 real meetings, the three held the answer to 62%
//! when asked a few sentences after it was said, and to 57% long after;
//! without the model that sorts, to about half and 45%.  Picking by meaning
//! as well found 3% more long after, for some seconds of work.
use std::collections::{BTreeSet, HashMap};

/// One thing somebody said.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct Said { pub who: String, pub text: String }

/// How many are read together with the question.
const MAY: usize = 20;
/// The same in a saved meeting, where nothing was just said.
const MAY_LATER: usize = 40;
/// How many of the last things said count as just said.
const JUST: usize = 12;
/// How many of the best are read again, alone.
const TWICE: usize = 8;
/// How many are listed.
const LISTED: usize = 3;

/// Reads a question and something that was said, and says how well the one answers the other.
pub type Sorts<'a> = &'a mut dyn FnMut(&str, &str) -> Result<f64, String>;

/// The first six letters of every word of at least `shortest`, in small
/// letters: enough to see that "prisene" and "prisen" are the same word.
pub fn stems(text: &str, shortest: usize) -> std::collections::BTreeSet<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|w| w.chars().count() >= shortest).map(|w| w.chars().take(6).collect()).collect()
}

/// How much of the question's words each thing said shares, counting the two before it: a reply
/// alone says little.  A word that is said all the time counts for less.
fn shared(question: &str, said: &[Said]) -> Vec<f64> {
    let words: Vec<BTreeSet<String>> = said.iter().map(|s| stems(&format!("{} {}", s.who, s.text), 3)).collect();
    let mut used: HashMap<&String, u32> = HashMap::new();
    for w in words.iter().flatten() { *used.entry(w).or_default() += 1 }
    let all = said.len() as f64;
    let asked = stems(question, 3);
    (0..said.len()).map(|n| {
        let near = &words[n.saturating_sub(2)..=n];
        asked.iter().filter(|w| near.iter().any(|s| s.contains(*w))).map(|w| (1.0 + all / f64::from(used[w])).ln()).sum()
    }).collect()
}

/// The places of `scores`, the best first; of two alike the earlier one, which said it itself.
fn best_first(scores: &[f64]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..scores.len()).collect();
    order.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]));
    order
}

/// The things said that may answer `question`, the likeliest first.  `live`: the meeting is on.
pub fn answers(question: &str, said: &[Said], live: bool, sorts: Option<Sorts>) -> Result<Vec<usize>, String> {
    let likely = shared(question, said);
    let just = said.len() - said.len().min(JUST);
    let may: BTreeSet<usize> = best_first(&likely).into_iter().take(if live { MAY } else { MAY_LATER }).chain(if live { just..said.len() } else { 0..0 }).collect();
    let scores = match sorts {
        // Read with what was said just before it, and the best of them alone as well: the reply
        // after the right one holds the answer too when read with it.
        Some(sorts) => {
            let read = |from: usize, n: usize| said[from..=n].iter().map(|s| format!("{}: {}", s.who, s.text)).collect::<Vec<_>>().join(" ");
            let places: Vec<usize> = may.iter().copied().collect();
            let mut scores = places.iter().map(|&n| sorts(question, &read(n.saturating_sub(1), n))).collect::<Result<Vec<f64>, String>>()?;
            let order = best_first(&scores);
            let (best, rest) = order.split_at(order.len().min(TWICE));
            let alone = best.iter().map(|&i| sorts(question, &read(places[i], places[i]))).collect::<Result<Vec<f64>, String>>()?;
            for (&i, alone) in best.iter().zip(alone) { scores[i] = 2.0 * scores[i] + alone }
            // Those read once stay behind, in their own order.
            let least = best.iter().map(|&i| scores[i]).fold(f64::INFINITY, f64::min);
            for (behind, &i) in (1u32..).zip(rest) { scores[i] = least - f64::from(behind) }
            scores
        }
        None => return Ok(by_words(&likely, may, just, live)),
    };
    let may: Vec<usize> = may.into_iter().collect();
    let sorted: Vec<usize> = best_first(&scores).into_iter().map(|i| may[i]).collect();
    let mut listed: Vec<usize> = sorted.iter().copied().take(LISTED).collect();
    if live && !listed.iter().any(|&n| n >= just) {
        listed.truncate(LISTED - 1);
        listed.extend(sorted.into_iter().find(|&n| n >= just));
    }
    Ok(listed)
}

/// With nothing to sort them: those that share a word with the question.  While the meeting is
/// on, the last things said make up the number; long after, they answer nothing.
fn by_words(likely: &[f64], may: BTreeSet<usize>, just: usize, live: bool) -> Vec<usize> {
    let mut listed: Vec<usize> = best_first(likely).into_iter().filter(|n| likely[*n] > 0.0 && may.contains(n)).take(LISTED).collect();
    if live {
        if !listed.iter().any(|&n| n >= just) { listed.truncate(LISTED - 1) }
        for n in (just..likely.len()).rev() { if listed.len() < LISTED && !listed.contains(&n) { listed.push(n) } }
    }
    listed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(texts: &[&str]) -> Vec<Said> { texts.iter().map(|t| Said { who: "Kari".into(), text: t.to_string() }).collect() }
    fn talk(n: usize) -> Vec<String> { (0..n).map(|i| format!("Something else entirely, number{i}.")).collect() }
    /// A sorter that likes what names Lina.
    fn sorts(_: &str, text: &str) -> Result<f64, String> { Ok(if text.ends_with("Lina does.") { 1.0 } else { 0.0 }) }
    fn list(question: &str, of: &[Said], live: bool, sorted: bool) -> Vec<usize> {
        let mut sorts = sorts;
        answers(question, of, live, if sorted { Some(&mut sorts) } else { None }).unwrap()
    }

    #[test]
    fn nothing_was_said_and_nothing_is_listed() { assert!(list("Who signs?", &[], true, true).is_empty()) }

    #[test]
    fn a_shared_word_finds_it_far_back_and_a_word_said_all_the_time_does_not() {
        let mut t = talk(60); t[3] = "The contract is signed by the board.".into();
        let t: Vec<&str> = t.iter().map(String::as_str).collect();
        assert!(list("Who signed the contract entirely?", &said(&t), false, false)[..1] == [3]);
    }

    #[test]
    fn with_nothing_to_sort_them_no_shared_word_is_no_answer_but_what_was_just_said_may_be() {
        let t = talk(60);
        let t: Vec<&str> = t.iter().map(String::as_str).collect();
        assert!(list("Hvem signerer?", &said(&t), false, false).is_empty());
        assert_eq!(list("Hvem signerer?", &said(&t), true, false), [59, 58, 57]);
    }

    #[test]
    fn a_reply_is_found_by_the_words_before_it() {
        let mut t = talk(60); t[20] = "And who takes the minutes?".into(); t[21] = "Lina does.".into();
        let t: Vec<&str> = t.iter().map(String::as_str).collect();
        assert_eq!(list("Who takes the minutes?", &said(&t), true, true)[0], 21, "the reply, not the question");
    }

    #[test]
    fn while_the_meeting_is_on_one_of_them_was_just_said() {
        let mut t = talk(60); for line in &mut t[5..15] { *line = "The minutes, the minutes.".into() }
        let t: Vec<&str> = t.iter().map(String::as_str).collect();
        assert!(list("Who takes the minutes?", &said(&t), true, true).iter().any(|&n| n >= 60 - JUST));
        assert!(list("Who takes the minutes?", &said(&t), false, true).iter().all(|&n| n < 60 - JUST), "afterwards nothing is");
    }

    #[test]
    fn the_reply_after_the_right_one_does_not_come_before_it() {
        let t = said(&["Who takes the minutes?", "Lina does.", "Fine by me then."]);
        // Read with what came before, both hold the answer, and the later one a little more.
        let mut sorts = |_: &str, text: &str| Ok(if !text.contains("Lina does.") { 0.0 } else if text.contains("Fine") { 1.1 } else { 1.0 });
        assert_eq!(answers("Who takes the minutes?", &t, true, Some(&mut sorts)).unwrap()[0], 1);
    }

    #[test]
    fn each_is_listed_once_and_no_more_than_three() {
        let t = said(&["Lina does."; 30]);
        let l = list("Who does?", &t, true, true);
        assert_eq!((l.len(), l.iter().collect::<BTreeSet<_>>().len()), (3, 3));
    }
}
