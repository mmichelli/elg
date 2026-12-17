//! elg-checker: judges, for each finished turn of a meeting, which open
//! checklist items it settled and what kind of turn it is.  It is a small
//! cross-encoder trained for exactly that (crates/checker/train), not a
//! language model: it never writes, only scores.  It opens no network
//! connection and writes no file.
//!
//!     elg-checker --models DIR      DIR holds judge.onnx and judge-tokenizer.json
//!
//! One JSON line each way (see crates/core/src/checker.rs):
//!   asked:   {"id": 7, "turn": "Pricing stays as it is.", "lang": "en", "items": ["pricing"]}
//!   answer:  {"id": 7, "settled": [0], "kind": "decision"}

use serde::{Deserialize, Serialize};
use std::io::{BufRead, Write};

/// The probability a turn must reach for an item to tick.  A wrong tick costs
/// more than a missed one: the user can always tick by hand.
pub const TICK: f32 = 0.9;
/// A turn is given a kind only when the judge is fairly sure of it.
pub const KIND: f32 = 0.5;
/// What the judge was trained to read each kind as (crates/checker/train/train.py).
pub const KINDS: [(&str, &str); 3] =
    [("decision", "a decision was made"), ("action", "someone took on a task"), ("question", "an open question was asked")];

#[derive(Deserialize)]
struct Question { id: u64, #[serde(default)] before: String, turn: String, #[serde(default)] items: Vec<String> }

#[derive(Serialize, Debug, PartialEq)]
struct Answer { id: u64, settled: Vec<usize>, kind: &'static str }

/// From the judge's probabilities to an answer: the items above TICK, and
/// the likeliest kind if it is above KIND, else "other".
fn decide(items: &[f32], kinds: &[f32]) -> (Vec<usize>, &'static str) {
    let settled = items.iter().enumerate().filter(|(_, &p)| p > TICK).map(|(i, _)| i).collect();
    let best = kinds.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1));
    let kind = match best { Some((i, &p)) if p > KIND => KINDS[i].0, _ => "other" };
    (settled, kind)
}

/// What the judge reads: the turn, after what was said just before it.  At
/// most the last 300 characters of that, so the turn itself is never cut.
/// train/train.py builds the same text; the two must match.
fn premise(before: &str, turn: &str) -> String {
    let before = before.trim();
    if before.is_empty() { return turn.to_string() }
    let skip = before.chars().count().saturating_sub(300);
    format!("Before: {}\nNow: {turn}", before.chars().skip(skip).collect::<String>())
}

fn failed<E: std::fmt::Display>(what: &'static str) -> impl Fn(E) -> String { move |e| format!("{what}: {e}") }

/// The model: (turn, hypothesis) pairs in, the probability each is "yes" out.
struct Judge { session: ort::session::Session, tok: tokenizers::Tokenizer, pad: i64 }

impl Judge {
    fn open(dir: &std::path::Path) -> Result<Judge, String> {
        let mut tok = tokenizers::Tokenizer::from_file(dir.join("judge-tokenizer.json")).map_err(failed("tokenizer"))?;
        // As in training: a pair that is too long loses the end of the turn,
        // never the item it is judged against.
        tok.with_truncation(Some(tokenizers::TruncationParams { max_length: 256, ..Default::default() })).map_err(failed("tokenizer"))?;
        let pad = tok.token_to_id("<pad>").or_else(|| tok.token_to_id("[PAD]")).unwrap_or(0) as i64;
        let exe = std::env::current_exe().map_err(failed("runtime"))?;
        let runtime = exe.parent().and_then(elg_core::onnx_runtime).ok_or(format!("runtime: no {} beside {}", elg_core::ONNX_RUNTIME, exe.display()))?;
        let env = ort::init_from(runtime).map_err(failed("runtime"))?.build().map_err(failed("runtime"))?;
        let session = ort::session::Session::builder(&env)
            .map_err(failed("model"))?
            .with_intra_threads(2)
            .map_err(failed("model"))?
            // Between turns its threads sleep instead of spinning for work.
            .with_intra_op_spinning(false)
            .map_err(failed("model"))?
            .commit_from_file(dir.join("judge.onnx"))
            .map_err(failed("model"))?;
        Ok(Judge { session, tok, pad })
    }

    fn probs(&mut self, turn: &str, hypotheses: &[&str]) -> Result<Vec<f32>, String> {
        if hypotheses.is_empty() { return Ok(vec![]) }
        let enc = self.tok.encode_batch(hypotheses.iter().map(|h| (turn, *h)).collect::<Vec<_>>(), true).map_err(failed("judging"))?;
        let len = enc.iter().map(|e| e.get_ids().len()).max().unwrap_or(1);
        let mut ids = ndarray::Array2::<i64>::from_elem((enc.len(), len), self.pad);
        let mut mask = ndarray::Array2::<i64>::zeros((enc.len(), len));
        for (r, e) in enc.iter().enumerate() {
            for (c, &id) in e.get_ids().iter().enumerate() { ids[[r, c]] = id as i64; mask[[r, c]] = 1 }
        }
        let ids = ort::value::Tensor::from_array(ids).map_err(failed("judging"))?;
        let mask = ort::value::Tensor::from_array(mask).map_err(failed("judging"))?;
        let out = self.session.run(ort::inputs!["input_ids" => ids, "attention_mask" => mask]).map_err(failed("judging"))?;
        let (_, logits) = out["logits"].try_extract_tensor::<f32>().map_err(failed("judging"))?;
        // Two classes per pair: no, yes.  The probability of yes.
        Ok(logits.chunks(2).map(|l| 1.0 / (1.0 + (l[0] - l[1]).exp())).collect())
    }

    fn answer(&mut self, q: &Question) -> Result<Answer, String> {
        let items: Vec<&str> = q.items.iter().map(String::as_str).collect();
        let kinds: Vec<&str> = KINDS.iter().map(|k| k.1).collect();
        let p = self.probs(&premise(&q.before, &q.turn), &[items.as_slice(), kinds.as_slice()].concat())?;
        let (settled, kind) = decide(&p[..items.len()], &p[items.len()..]);
        Ok(Answer { id: q.id, settled, kind })
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let Some(dir) = args.iter().position(|a| a == "--models").and_then(|i| args.get(i + 1)) else {
        eprintln!("usage: elg-checker --models DIR"); std::process::exit(2)
    };
    let mut judge = match Judge::open(std::path::Path::new(dir)) {
        Ok(j) => j,
        Err(e) => { eprintln!("elg-checker: {e}"); std::process::exit(1) }
    };
    let mut out = std::io::stdout();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(q) = serde_json::from_str::<Question>(&line) else { continue };
        // A turn it could not judge is left unanswered: nothing ticks, the meeting goes on.
        let Ok(a) = judge.answer(&q) else { continue };
        let reply = serde_json::to_string(&a).expect("an answer serialises");
        if writeln!(out, "{reply}").and_then(|_| out.flush()).is_err() { return }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_alone_is_read_as_it_is() {
        assert_eq!(premise("", "Fifteen percent it is."), "Fifteen percent it is.");
    }

    #[test]
    fn the_turn_before_is_read_first() {
        assert_eq!(premise("Who writes the email?", "I'll do it."), "Before: Who writes the email?\nNow: I'll do it.");
    }

    #[test]
    fn a_long_turn_before_keeps_its_end() {
        let before = format!("{} who writes the email?", "blah ".repeat(200));
        let p = premise(&before, "I'll do it.");
        assert!(p.ends_with("who writes the email?\nNow: I'll do it."), "{p}");
        assert!(p.len() < 400, "{}", p.len());
    }

    #[test]
    fn the_turn_before_is_cut_by_characters_as_in_training() {
        // 400 "ø" (two bytes each): training keeps the last 300 characters.
        let before = "ø".repeat(400);
        assert_eq!(premise(&before, "Ja."), format!("Before: {}\nNow: Ja.", "ø".repeat(300)));
    }

    #[test]
    fn only_items_the_judge_is_sure_of_tick() {
        let (settled, _) = decide(&[0.95, 0.89, 0.91, 0.2], &[0.1, 0.1, 0.1]);
        assert_eq!(settled, vec![0, 2]);
    }

    #[test]
    fn a_turn_gets_the_kind_the_judge_is_surest_of() {
        assert_eq!(decide(&[], &[0.2, 0.9, 0.6]).1, "action");
    }

    #[test]
    fn a_turn_the_judge_is_unsure_about_is_other() {
        assert_eq!(decide(&[], &[0.4, 0.3, 0.45]).1, "other");
    }

    /// A long monologue is shortened from its end, never by dropping the item.
    #[test]
    fn a_long_turn_is_still_judged_against_its_item() {
        let Some(dir) = std::env::var_os("ELG_CHECKER_MODELS") else { return };
        let mut j = Judge::open(std::path::Path::new(&dir)).unwrap();
        let turn = format!("OK so we agreed the annual discount stays at 15 percent. {}", "And then we talked about the weather and the trains. ".repeat(40));
        let a = j.answer(&Question { id: 1, before: String::new(), turn, items: vec!["annual discount".into()] }).unwrap();
        assert_eq!(a.settled, vec![0]);
    }

    /// With the real model (ELG_CHECKER_MODELS=dir): every labelled turn in
    /// eval/ (written apart from the training data; unseen.jsonl from other
    /// kinds of meetings altogether) is judged by this program as shipped.
    /// No wrong ticks but the two known ones, and most settled turns ticked.
    #[test]
    fn the_trained_judge_ticks_no_turn_that_did_not_settle_its_item() {
        let Some(dir) = std::env::var_os("ELG_CHECKER_MODELS") else { return };
        // What checker-2 gets wrong: the item, and how the turn begins.  Any
        // other wrong tick fails; take these out when a model gets them right.
        const KNOWN: [(&str, &str); 2] = [
            ("Venue for staff Christmas party", "let's do that, the Secret Santa thing"),
            ("Bike shed roof", "patching it is maybe two hundred"),
        ];
        let mut j = Judge::open(std::path::Path::new(&dir)).unwrap();
        let eval = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("eval");
        let (mut settled, mut ticked, mut wrong) = (0, 0, vec![]);
        for file in ["cases.jsonl", "held-out.jsonl", "unseen.jsonl", "context.jsonl"] {
            for line in std::fs::read_to_string(eval.join(file)).unwrap().lines().filter(|l| !l.trim().is_empty()) {
                let c: serde_json::Value = serde_json::from_str(line).unwrap();
                let (turn, item, yes) = (c["turn"].as_str().unwrap(), c["item"].as_str().unwrap(), c["settled"].as_bool().unwrap());
                let before = c["before"].as_str().unwrap_or_default();
                let a = j.answer(&Question { id: 0, before: before.into(), turn: turn.into(), items: vec![item.into()] }).unwrap();
                let tick = a.settled == [0];
                if yes { settled += 1; ticked += tick as usize } else if tick && !KNOWN.iter().any(|(i, t)| *i == item && turn.starts_with(t)) { wrong.push(format!("{item} | {before} || {turn}")) }
            }
        }
        assert!(wrong.is_empty(), "ticked turns that settled nothing: {wrong:#?}");
        assert!(ticked * 100 >= settled * 90, "ticked only {ticked} of {settled} settled turns");
    }

    /// With the real model (ELG_CHECKER_MODELS=dir): a decision ticks its
    /// item and a question about it does not, in English and Norwegian.
    #[test]
    fn the_trained_judge_tells_a_decision_from_a_question() {
        let Some(dir) = std::env::var_os("ELG_CHECKER_MODELS") else { return };
        let mut j = Judge::open(std::path::Path::new(&dir)).unwrap();
        let ask = |j: &mut Judge, turn: &str, item: &str| j.answer(&Question { id: 1, before: String::new(), turn: turn.into(), items: vec![item.into()] }).unwrap();
        assert_eq!(ask(&mut j, "OK, so we agreed the annual discount stays at 15 percent.", "annual discount").settled, vec![0]);
        assert!(ask(&mut j, "What do you all think about the annual discount?", "annual discount").settled.is_empty());
        assert_eq!(ask(&mut j, "Budsjettet for tredje kvartal er godkjent.", "budsjett Q3").settled, vec![0]);
        assert!(ask(&mut j, "Nei, ikke ennå.", "årsrabatt").settled.is_empty());
    }
}
