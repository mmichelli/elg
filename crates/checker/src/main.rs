//! elg-checker: judges, for each finished turn of a meeting, which open
//! checklist items the talk is about, what kind of turn it is, and which of
//! the user's own questions it asks.  Two small models turn text into
//! meaning (a list of numbers); a few weights on top of those decide.  It is
//! not a language model: it never writes, only scores.  It opens no network
//! connection and writes no file.
//!
//!     elg-checker --models DIR [--answers]
//!
//! With --answers it only looks for answers to the user's own questions in what was said, as on a
//! saved meeting: it takes no other line, and reads none of the models the others need.
//!
//! DIR holds talk.onnx and ask.onnx (the two models), tokenizer.json (they
//! share one) and heads.json (the weights; crates/checker/train/fit.py).
//! The lines it reads and writes are described in crates/core/src/checker.rs.

mod heads;
mod model;
mod pieces;
mod questions;
mod tables;
mod talk;

use elg_core::likely::{self, stems};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, Write};

#[derive(Deserialize)]
#[serde(untagged)]
enum Line {
    Questions { questions: Vec<Vec<String>> },
    Turn { id: u64, #[serde(default)] before: String, turn: String, #[serde(default)] items: Vec<String> },
    Find { id: u64, find: Vec<String> },
    Answers { id: u64, answers: String, said: Vec<likely::Said>, #[serde(default)] live: bool },
}

#[derive(Serialize, Debug, PartialEq)]
struct Found { id: u64, found: Vec<usize> }

#[derive(Serialize, Debug, PartialEq)]
struct Answer { id: u64, about: Vec<usize>, kind: &'static str, answer: Option<usize> }

/// The model that reads a question and an answer together, when it has been downloaded.
const SORTER: &str = "sort.onnx";

struct Checker {
    dir: std::path::PathBuf,
    pieces: std::rc::Rc<pieces::Reader>,
    heads: heads::Heads,
    talk_model: model::Model,
    talk: talk::Talk,
    /// The second model, read only once there is a question with an answer to look for.
    questions: Option<(model::Model, questions::Known)>,
}

impl Checker {
    fn open(dir: &std::path::Path) -> Result<Checker, String> {
        let pieces = model::reader(dir)?;
        Ok(Checker { dir: dir.into(), heads: heads::Heads::open(&dir.join("heads.json"))?, talk_model: model::Model::open(dir, "talk.onnx", pieces.clone())?, pieces, talk: talk::Talk::default(), questions: None })
    }

    fn know(&mut self, wordings: Vec<Vec<String>>) -> Result<(), String> {
        if wordings.is_empty() { self.questions = None; return Ok(()) }
        let mut model = match self.questions.take() { Some((m, _)) => m, None => model::Model::open(&self.dir, "ask.onnx", self.pieces.clone())? };
        let known = questions::Known::new(wordings, |text| model.meaning(text))?;
        self.questions = Some((model, known));
        Ok(())
    }

    fn judge(&mut self, id: u64, before: &str, turn: &str, items: &[String]) -> Result<Answer, String> {
        let model = &mut self.talk_model;
        let about = self.talk.about(&self.heads.talk, before, turn, items, |text| model.meaning(text))?;
        let mut kind = self.heads.kinds.of(turn, &model.meaning(turn)?);
        let answer = match &mut self.questions {
            Some((model, known)) if kind == "question" || turn.contains('?') => known.asked(&self.heads.asked, turn, &model.meaning(turn)?),
            _ => None,
        };
        if answer.is_some() { kind = "question" }
        Ok(Answer { id, about, kind, answer })
    }

    /// The questions with an answer that fit what was said in these turns, the best first.
    fn find(&mut self, said: &[String]) -> Result<Vec<usize>, String> {
        let Some((model, known)) = &mut self.questions else { return Ok(vec![]) };
        let meanings = read_as(said).iter().map(|t| model.meaning(t)).collect::<Result<Vec<_>, _>>()?;
        Ok(known.fits(&meanings))
    }

}

/// What was said that may answer `question`.  The model that sorts is read for this and let
/// go of again: it is needed only when the user presses a key.
fn answers(dir: &std::path::Path, question: &str, said: &[likely::Said], live: bool) -> Result<Vec<usize>, String> {
    if !dir.join(SORTER).exists() { return likely::answers(question, said, live, None) }
    let mut sorter = model::Model::open(dir, SORTER, model::reader(dir)?)?;
    likely::answers(question, said, live, Some(&mut |question, text| sorter.fits(question, text)))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let Some(dir) = args.iter().position(|a| a == "--models").and_then(|i| args.get(i + 1)) else {
        eprintln!("usage: elg-checker --models DIR [--answers]"); std::process::exit(2)
    };
    let dir = std::path::Path::new(dir);
    let only_answers = args.iter().any(|a| a == elg_core::checker::ANSWERS);
    let mut checker = match (!only_answers).then(|| Checker::open(dir)).transpose() {
        Ok(c) => c,
        Err(e) => { eprintln!("elg-checker: {e}"); std::process::exit(1) }
    };
    let mut out = std::io::stdout();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        match serde_json::from_str(&line) {
            Ok(Line::Questions { questions }) => if let Some(Err(e)) = checker.as_mut().map(|c| c.know(questions)) { eprintln!("elg-checker: {e}") },
            Ok(Line::Turn { id, before, turn, items }) => {
                // A turn it could not judge is left unanswered: nothing is noted, the meeting goes on.
                let Some(Ok(a)) = checker.as_mut().map(|c| c.judge(id, &before, &turn, &items)) else { continue };
                let reply = serde_json::to_string(&a).expect("an answer serialises");
                if writeln!(out, "{reply}").and_then(|_| out.flush()).is_err() { return }
            }
            Ok(Line::Find { id, find }) => {
                // It always answers: the app is waiting to show the list.
                let reply = serde_json::to_string(&Found { id, found: checker.as_mut().and_then(|c| c.find(&find).ok()).unwrap_or_default() }).expect("a list serialises");
                if writeln!(out, "{reply}").and_then(|_| out.flush()).is_err() { return }
            }
            Ok(Line::Answers { id, answers, said, live }) => {
                let found = self::answers(dir, &answers, &said, live).unwrap_or_else(|e| { eprintln!("elg-checker: {e}"); vec![] });
                let reply = serde_json::to_string(&Found { id, found }).expect("a list serialises");
                if writeln!(out, "{reply}").and_then(|_| out.flush()).is_err() { return }
            }
            Err(_) => {}
        }
    }
}

/// How alike two meanings are: both have length one.
fn alike(a: &[f32], b: &[f32]) -> f64 { a.iter().zip(b).map(|(x, y)| f64::from(x * y)).sum() }

/// What a list of answers is looked up by: each turn on its own, and the last two as one, since a
/// question often leans on the turn before it ("The frames are rotten." "Is that mine to pay?").
fn read_as(said: &[String]) -> Vec<String> {
    let mut turns: Vec<String> = said.iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
    if let [.., before, last] = &turns[..] { turns.push(format!("{before} {last}")) }
    turns
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_of_answers_also_reads_the_last_two_turns_as_one() {
        let said = |turns: &[&str]| read_as(&turns.iter().map(|t| t.to_string()).collect::<Vec<_>>());
        assert_eq!(said(&["Hello.", " ", "The frames are rotten.", "Is that mine to pay?"]), ["Hello.", "The frames are rotten.", "Is that mine to pay?", "The frames are rotten. Is that mine to pay?"]);
        assert_eq!(said(&["Is that mine to pay?"]), ["Is that mine to pay?"]);
        assert!(said(&[]).is_empty());
    }

    fn real() -> Option<Checker> { std::env::var_os("ELG_CHECKER_MODELS").map(|d| Checker::open(std::path::Path::new(&d)).unwrap()) }

    /// Runs a meeting through the checker as the app does.  Returns the turn at which each item came up first.
    fn meeting(c: &mut Checker, turns: &[&str], items: &[&str]) -> Vec<Option<usize>> {
        let mut first = vec![None; items.len()];
        for (n, turn) in turns.iter().enumerate() {
            let open: Vec<usize> = (0..items.len()).filter(|&i| first[i].is_none()).collect();
            let asked: Vec<String> = open.iter().map(|&i| items[i].to_string()).collect();
            let a = c.judge(n as u64, &turns[n.saturating_sub(7)..n].join("\n"), turn, &asked).unwrap();
            for i in a.about { first[open[i]] = Some(n) }
        }
        first
    }

    #[test]
    fn stems_are_the_start_of_each_longer_word() {
        assert_eq!(stems("Prisene på Årsrabatten, i Q3!", 4).into_iter().collect::<Vec<_>>(), ["prisen", "årsrab"]);
        assert_eq!(stems("Can we run it?", 3).into_iter().collect::<Vec<_>>(), ["can", "run"]);
    }

    /// With the real models (ELG_CHECKER_MODELS=dir): each item is noted
    /// when the talk comes to it, and one that never comes up is not.
    #[test]
    fn items_are_noted_when_the_talk_comes_to_them() {
        let Some(mut c) = real() else { return };
        let turns = ["Good morning everyone, can you all hear me?", "Yes, good morning. Is Tomas joining today?", "He's on his way, let's begin without him.",
            "So, first the annual discount. We give fifteen percent today.", "I think the discount is fine as it is, nobody complains about it.", "Agreed, we keep the annual discount at fifteen percent.",
            "Next, the office move. The lease ends in June.", "The movers can come in the last week of May.", "I'll book the movers then, and tell the landlord we are moving out of the office."];
        let first = meeting(&mut c, &turns, &["Annual discount", "Office move", "Hiring a designer"]);
        assert!(matches!(first[0], Some(3..=5)), "{first:?}");
        // One that comes up only just is sometimes missed, but never noted at the wrong time.
        assert!(matches!(first[1], None | Some(6..=8)), "{first:?}");
        assert_eq!(first[2], None);
    }

    #[test]
    fn it_works_in_norwegian_too() {
        let Some(mut c) = real() else { return };
        let turns = ["Hei alle sammen, hører dere meg?", "Ja, god morgen. Kommer Tomas i dag?", "Han er på vei, vi begynner uten ham.",
            "Da tar vi budsjettet for neste år først.", "Budsjettet er på fire millioner, og det er litt mer enn i fjor.", "Greit, vi godkjenner budsjettet slik det står.",
            "Så er det sommerfesten. Hvor skal vi være i år?", "Vi kan ha sommerfesten på brygga som sist.", "Jeg ringer og bestiller brygga til festen."];
        let first = meeting(&mut c, &turns, &["Budsjett", "Sommerfest", "Ny nettside"]);
        assert!(matches!(first[0], Some(3..=5)), "{first:?}");
        assert!(matches!(first[1], Some(6..=8)), "{first:?}");
        assert_eq!(first[2], None);
    }

    /// With the real models: the kind of every labelled turn in eval/, none of which the weights were fitted on.
    #[test]
    fn it_tells_decisions_tasks_and_questions_apart() {
        let Some(mut c) = real() else { return };
        for file in ["unseen.jsonl", "context.jsonl", "ami.jsonl"] {
            let (mut right, mut all) = (0, 0);
            for line in std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("eval").join(file)).unwrap().lines() {
                let r: serde_json::Value = serde_json::from_str(line).unwrap();
                let (Some(turn), Some(kind)) = (r["turn"].as_str(), r["kind"].as_str()) else { continue };
                all += 1;
                right += usize::from(c.heads.kinds.of(turn, &c.talk_model.meaning(turn).unwrap()) == kind);
            }
            assert!(right * 100 >= all * 80, "{file}: {right} of {all}");
        }
    }

    #[test]
    fn it_finds_the_question_that_was_asked() {
        let Some(mut c) = real() else { return };
        let known = [vec!["Can we run it on our own servers?", "Is self hosting possible?"], vec!["How long is the notice period?"], vec!["Hvor lagres dataene våre?"], vec!["Who do we call when something breaks at night?"], vec!["What does the enterprise plan include?"]];
        c.know(known.iter().map(|w| w.iter().map(|q| q.to_string()).collect()).collect()).unwrap();
        let mut asked = |turn: &str| c.judge(1, "", turn, &[]).unwrap().answer;
        assert_eq!(asked("Is it possible to run it on our own servers?"), Some(0));
        assert_eq!(asked("And how long is the notice period for this?"), Some(1));
        assert_eq!(asked("Vet du hvor dataene våre lagres?"), Some(2));
        assert_eq!(asked("Shall we take a short break?"), None);
        assert_eq!(asked("The notice period is three months."), None);
    }

    /// With the real models: asked for, an answer is found however the question was worded.
    #[test]
    fn asked_for_it_finds_answers_to_questions_in_other_words() {
        let Some(mut c) = real() else { return };
        let known = [vec!["Can we run it on our own servers?", "Is self hosting possible?"], vec!["How long is the notice period?"], vec!["Hvor lagres dataene våre?"], vec!["Who do we call when something breaks at night?"], vec!["What does the enterprise plan include?"]];
        assert_eq!(c.find(&["Could that be us hosting it".into()]).unwrap(), [] as [usize; 0], "nothing is known yet");
        c.know(known.iter().map(|w| w.iter().map(|q| q.to_string()).collect()).collect()).unwrap();
        let mut first = |said: &[&str]| c.find(&said.iter().map(|t| t.to_string()).collect::<Vec<_>>()).unwrap().first().copied();
        assert_eq!(first(&["And what about hosting, could that be us"]), Some(0));
        assert_eq!(first(&["Right, the contract.", "If we want out, how much warning do you need"]), Some(1));
        assert_eq!(first(&["Og dataene, hvor ligger de egentlig"]), Some(2));
        assert_eq!(first(&["So if it falls over at three in the morning", "who picks up the phone"]), Some(3));
    }

    #[test]
    fn a_request_for_a_list_is_told_apart_from_a_turn() {
        assert!(matches!(serde_json::from_str(r#"{"id": 3, "find": ["Could that be us?"]}"#), Ok(Line::Find { id: 3, .. })));
        assert!(matches!(serde_json::from_str(r#"{"id": 3, "turn": "Could that be us?"}"#), Ok(Line::Turn { id: 3, .. })));
    }
}
