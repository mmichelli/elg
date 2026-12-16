//! The checklist checker: a helper program (`notetaker-checker`) that is told
//! each finished turn and the open checklist items, and answers which of them
//! that turn settled, and what kind of line the turn is.  It only judges; the
//! rules about what may be ticked are the core's (see `Store::checked`).
//!
//! One JSON line each way:
//!   asked:   {"id": 7, "turn": "Pricing stays as it is.", "lang": "en", "items": ["pricing"]}
//!   answer:  {"id": 7, "settled": [0], "kind": "decision"}

use crate::Kind;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, io::{self, BufRead, BufReader, Write}, process::{Child, ChildStdin, Command, Stdio}, sync::{Arc, Mutex}};

/// What one turn was checked against.  `turn` is kept so an answer that
/// arrives after its meeting has gone cannot land in another one.
#[derive(Debug, Clone, PartialEq)]
pub struct Asked { pub seg: usize, pub turn: String, pub items: Vec<String> }

/// The checker's answer: indexes into `Asked::items`, and the turn's kind if it judged one.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Verdict { #[serde(default)] pub settled: Vec<usize>, #[serde(default)] pub kind: Option<Kind> }

/// A running checker.  Asking never waits for the answer: `done` is called
/// from a thread of its own as each answer arrives.  A checker that dies or
/// answers nonsense is simply not heard from again; the meeting goes on.
pub struct Checker {
    child: Child,
    stdin: Option<ChildStdin>,
    next: u64,
    asked: Arc<Mutex<HashMap<u64, Asked>>>,
}

#[derive(Serialize)]
struct Question<'a> { id: u64, turn: &'a str, lang: &'a str, items: &'a [String] }

#[derive(Deserialize)]
struct Answer { id: u64, #[serde(flatten)] verdict: Verdict }

impl Checker {
    pub fn start(mut cmd: Command, done: impl Fn(Asked, Verdict) + Send + 'static) -> io::Result<Checker> {
        let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let stdin = child.stdin.take();
        let out = child.stdout.take().ok_or_else(|| io::Error::other("checker: no output"))?;
        let asked: Arc<Mutex<HashMap<u64, Asked>>> = Arc::default();
        let waiting = asked.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let Ok(a) = serde_json::from_str::<Answer>(&line) else { continue };
                let Some(q) = waiting.lock().unwrap_or_else(|e| e.into_inner()).remove(&a.id) else { continue };
                done(q, a.verdict);
            }
        });
        Ok(Checker { child, stdin, next: 0, asked })
    }

    pub fn ask(&mut self, seg: usize, turn: &str, lang: &str, items: Vec<String>) {
        let Some(stdin) = self.stdin.as_mut() else { return };
        self.next += 1;
        let id = self.next;
        let mut line = serde_json::to_string(&Question { id, turn, lang, items: &items }).expect("a question serialises");
        line.push('\n');
        self.asked.lock().unwrap_or_else(|e| e.into_inner()).insert(id, Asked { seg, turn: turn.into(), items });
        if stdin.write_all(line.as_bytes()).and_then(|_| stdin.flush()).is_err() {
            // Gone: nothing more is asked, and the meeting goes on without it.
            self.asked.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
            self.stdin = None;
        }
    }
}

impl Drop for Checker {
    fn drop(&mut self) {
        self.stdin = None;
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The checker installed beside the app, if there is one.
pub fn find() -> Option<Command> {
    let exe = std::env::current_exe().ok()?;
    let path = exe.parent()?.join(if cfg!(windows) { "notetaker-checker.exe" } else { "notetaker-checker" });
    path.exists().then(|| Command::new(path))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{process::Command, sync::mpsc, time::Duration};

    fn fake(script: &str) -> Command { let mut c = Command::new("sh"); c.args(["-c", script]); c }

    #[test]
    fn a_reply_comes_back_with_its_question() {
        let (tx, rx) = mpsc::channel();
        let echo = r#"while read l; do id=$(echo "$l" | sed -E 's/.*"id":([0-9]+).*/\1/'); echo "{\"id\":$id,\"settled\":[0],\"kind\":\"decision\"}"; done"#;
        let mut c = Checker::start(fake(echo), move |a, v| { tx.send((a, v)).unwrap(); }).unwrap();
        c.ask(3, "Pricing stays.", "en", vec!["pricing".into()]);
        c.ask(4, "Roadmap next.", "en", vec!["roadmap".into()]);
        let (a, v) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(a, Asked { seg: 3, turn: "Pricing stays.".into(), items: vec!["pricing".into()] });
        assert_eq!(v, Verdict { settled: vec![0], kind: Some(Kind::Decision) });
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap().0.seg, 4);
    }

    #[test]
    fn garbage_and_a_dead_checker_are_ignored() {
        let (tx, rx) = mpsc::channel::<()>();
        let mut c = Checker::start(fake("read l; echo nonsense; exit 0"), move |_, _| { tx.send(()).unwrap(); }).unwrap();
        c.ask(0, "one", "en", vec![]);
        std::thread::sleep(Duration::from_millis(200));
        c.ask(1, "two", "en", vec![]);
        c.ask(2, "three", "en", vec![]);
        assert!(rx.recv_timeout(Duration::from_millis(500)).is_err());
    }
}
