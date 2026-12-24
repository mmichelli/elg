//! The checker: a helper program (`elg-checker`) that is told each finished
//! turn, and answers which of the open checklist items the talk is about, what
//! kind of line the turn is, and which of the user's own questions it asks.
//! It only judges; the rules about what is noted or shown are the core's
//! (see `Store::checked`).
//!
//! One JSON line each way:
//!   asked:   {"id": 7, "before": "Right.\nNext point.", "turn": "Can we keep the price?", "lang": "en", "items": ["pricing"]}
//!   answer:  {"id": 7, "about": [0], "kind": "question", "answer": 2}
//! Asked for the answers to what was just said, turn by turn, it lists the
//! questions that fit, the best first:
//!   asked:   {"id": 8, "find": ["Right, the contract.", "How much warning do you need"]}
//!   answer:  {"id": 8, "found": [1, 4]}
//! Asked what people said that may answer a question the user wrote, it lists
//! their places in `said`, the likeliest first; `live` while the meeting is on:
//!   asked:   {"id": 9, "answers": "Who signs?", "said": [{"who": "Kari", "text": "Lina does."}], "live": true}
//!   answer:  {"id": 9, "found": [0]}
//! Otherwise `answer` and `found` count in the last list of questions it was told, each with all
//! its wordings; nothing comes back for that line:
//!   told:    {"questions": [["Can we run it ourselves?", "Is self hosting possible?"]]}

use crate::{page::{self, Piece}, questions::Entry, Kind};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, io::{self, BufRead, BufReader, Write}, process::{Child, ChildStdin, Command, Stdio}, sync::{mpsc, Arc, Mutex}};

/// What one turn was checked against.  `turn` is kept so an answer that
/// arrives after its meeting has gone cannot land in another one.
#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    pub seg: usize,
    pub turn: String,
    pub items: Vec<String>,
    /// The questions with an answer that the checker knew then.
    pub known: Arc<Vec<Entry>>,
}

/// The checker's answer.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Verdict {
    /// The items being talked about: indexes into `Asked::items`.
    #[serde(default)]
    pub about: Vec<usize>,
    /// The turn's kind, if it judged one.
    #[serde(default)]
    pub kind: Option<Kind>,
    /// The question the turn asks: an index into `Asked::known`.
    #[serde(default)]
    pub answer: Option<usize>,
    /// For a list the user asked for: the questions that fit what was said,
    /// the best first, as indexes into `Asked::known`.
    #[serde(default)]
    pub found: Option<Vec<usize>>,
}

/// A running checker.  Asking never waits for the answer: `done` is called
/// from a thread of its own as each answer arrives.  A checker that dies or
/// answers nonsense is simply not heard from again; the meeting goes on.
pub struct Checker {
    child: Child,
    /// Questions on their way to the checker, written by a thread of its own: a
    /// checker that stops reading fills this small queue, and then questions are
    /// dropped, never waited for.
    questions: Option<mpsc::SyncSender<(u64, String)>>,
    next: u64,
    asked: Arc<Mutex<HashMap<u64, Asked>>>,
    /// The questions with an answer, as the checker was last told them.
    known: Arc<Vec<Entry>>,
}

#[derive(Serialize)]
struct Question<'a> {
    id: u64,
    /// What was said just before, a line for each turn: "I'll do it" or "Thursday, then" needs it.
    #[serde(skip_serializing_if = "str::is_empty")]
    before: &'a str,
    turn: &'a str,
    lang: &'a str,
    items: &'a [String],
}

#[derive(Deserialize)]
struct Answer { id: u64, #[serde(flatten)] verdict: Verdict }

impl Checker {
    pub fn start(mut cmd: Command, done: impl Fn(Asked, Verdict) + Send + 'static) -> io::Result<Checker> {
        let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let mut stdin: ChildStdin = child.stdin.take().ok_or_else(|| io::Error::other("checker: no input"))?;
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
        let (tx, rx) = mpsc::sync_channel::<(u64, String)>(16);
        let forget = asked.clone();
        std::thread::spawn(move || {
            for (id, line) in rx {
                if stdin.write_all(line.as_bytes()).and_then(|_| stdin.flush()).is_err() {
                    forget.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                    return;
                }
            }
        });
        Ok(Checker { child, questions: Some(tx), next: 0, asked, known: Arc::default() })
    }

    /// Tell the checker which questions have an answer.  When it is too busy
    /// to be told, it goes by the questions it had until this is called again.
    pub fn know(&mut self, entries: &[Entry]) {
        let known: Vec<Entry> = entries.iter().filter(|e| e.answered()).cloned().collect();
        if !known.iter().map(|e| &e.questions).eq(self.known.iter().map(|e| &e.questions)) {
            let Some(questions) = self.questions.as_ref() else { return };
            let wordings: Vec<&[String]> = known.iter().map(|e| &e.questions[..]).collect();
            let line = format!("{}\n", serde_json::json!({ "questions": wordings }));
            if questions.try_send((0, line)).is_err() { return }
        }
        self.known = Arc::new(known);
    }

    pub fn ask(&mut self, seg: usize, before: &str, turn: &str, lang: &str, items: Vec<String>) {
        let Some(questions) = self.questions.as_ref() else { return };
        self.next += 1;
        let id = self.next;
        let mut line = serde_json::to_string(&Question { id, before, turn, lang, items: &items }).expect("a question serialises");
        line.push('\n');
        self.asked.lock().unwrap_or_else(|e| e.into_inner()).insert(id, Asked { seg, turn: turn.into(), items, known: self.known.clone() });
        match questions.try_send((id, line)) {
            Ok(()) => {}
            // Behind: this turn is not judged.  Gone: nothing more is asked.  The meeting goes on either way.
            Err(e) => {
                self.asked.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                if matches!(e, mpsc::TrySendError::Disconnected(_)) { self.questions = None }
            }
        }
    }
}

impl Checker {
    /// Ask which questions fit what was said in `turns`.  The answer comes
    /// to `done` with `Verdict::found` set, and `Asked::turn` the turns, a
    /// line each.  False when it could not be asked.
    pub fn find(&mut self, turns: &[String]) -> bool { self.list(serde_json::json!({ "find": turns }), turns.join("\n")) }
}

impl Checker {
    /// Ask which of the things people said may answer `question`.  The answer comes to `done` with
    /// `Verdict::found` set to their places in `pieces`, and `Asked::turn` what `page::asked_as` makes of them.
    pub fn answers(&mut self, question: &str, pieces: &[Piece], live: bool) -> bool {
        let said: Vec<_> = pieces.iter().map(|p| serde_json::json!({ "who": p.who(), "text": p.text })).collect();
        self.list(serde_json::json!({ "answers": question, "said": said, "live": live }), page::asked_as(question, pieces))
    }

    /// Ask for a list.  `turn` tells its answer from another's.
    fn list(&mut self, mut line: serde_json::Value, turn: String) -> bool {
        let Some(questions) = self.questions.as_ref() else { return false };
        self.next += 1;
        let id = self.next;
        line["id"] = id.into();
        self.asked.lock().unwrap_or_else(|e| e.into_inner()).insert(id, Asked { seg: usize::MAX, turn, items: vec![], known: self.known.clone() });
        let sent = questions.try_send((id, format!("{line}\n")));
        if let Err(e) = &sent {
            self.asked.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
            if matches!(e, mpsc::TrySendError::Disconnected(_)) { self.questions = None }
        }
        sent.is_ok()
    }
}

impl Drop for Checker {
    fn drop(&mut self) {
        self.questions = None;
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The checker installed beside the app, if there is one.
pub fn find(models: &std::path::Path) -> Option<Command> {
    // Another checker, for trying the app and for tests: ELG_CHECKER=/path/to/it.
    if let Some(other) = std::env::var_os("ELG_CHECKER").filter(|p| !p.is_empty()) { return Some(Command::new(other)) }
    let exe = std::env::current_exe().ok()?;
    beside(exe.parent()?, models)
}

const PROGRAM: &str = if cfg!(windows) { "elg-checker.exe" } else { "elg-checker" };

/// The folder of the models this app's checker expects, one per release of
/// them (get-models.sh fetches them there): models made for another question
/// are never used.
const MODEL: &str = "meaning-1";

/// Told this, the checker only looks for answers in what was said, and reads no model it does not
/// need for that.
pub const ANSWERS: &str = "--answers";

/// The checker for a saved meeting, where there is nothing else to judge.
pub fn for_answers(models: &std::path::Path) -> Option<Command> {
    let mut c = find(models)?;
    c.arg(ANSWERS);
    Some(c)
}

/// Whether the checker's models still have to be downloaded.  The weights are fetched last.
pub fn missing(models: &std::path::Path) -> bool { !models.join(MODEL).join("heads.json").exists() }

/// The checker installed in `dir`, told where its model is.  None until the
/// model has been downloaded: then nothing is noted by itself, and the rest works.
fn beside(dir: &std::path::Path, models: &std::path::Path) -> Option<Command> {
    let (program, model) = (dir.join(PROGRAM), models.join(MODEL));
    if !program.exists() || missing(models) { return None }
    let mut c = Command::new(program);
    c.arg("--models").arg(model);
    Some(c)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{process::Command, sync::mpsc, time::Duration};

    fn fake(script: &str) -> Command { let mut c = Command::new("sh"); c.args(["-c", script]); c }

    #[test]
    fn a_reply_comes_back_with_its_question() {
        let (tx, rx) = mpsc::channel();
        let echo = r#"while read l; do id=$(echo "$l" | sed -E 's/.*"id":([0-9]+).*/\1/'); echo "{\"id\":$id,\"about\":[0],\"kind\":\"decision\"}"; done"#;
        let mut c = Checker::start(fake(echo), move |a, v| { tx.send((a, v)).unwrap(); }).unwrap();
        c.ask(3, "", "Pricing stays.", "en", vec!["pricing".into()]);
        c.ask(4, "", "Roadmap next.", "en", vec!["roadmap".into()]);
        let (a, v) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(a, Asked { seg: 3, turn: "Pricing stays.".into(), items: vec!["pricing".into()], known: Default::default() });
        assert_eq!(v, Verdict { about: vec![0], kind: Some(Kind::Decision), answer: None, found: None });
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap().0.seg, 4);
    }

    #[test]
    fn asked_for_a_list_it_answers_with_the_questions_that_fit() {
        let (tx, rx) = mpsc::channel();
        let lister = r#"while read l; do case "$l" in *'"find":["Right.","How much warning?"]'*) id=$(echo "$l" | sed -E 's/.*"id":([0-9]+).*/\1/'); echo "{\"id\":$id,\"found\":[1,0]}";; esac; done"#;
        let mut c = Checker::start(fake(lister), move |a, v| { tx.send((a, v)).unwrap(); }).unwrap();
        assert!(c.find(&["Right.".into(), "How much warning?".into()]));
        let (a, v) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!((a.turn.as_str(), v.found), ("Right.\nHow much warning?", Some(vec![1, 0])));
    }

    #[test]
    fn asked_what_people_said_that_answers_a_question_it_names_their_places() {
        let (tx, rx) = mpsc::channel();
        let lister = r#"while read l; do case "$l" in *'"answers":"Who signs?"'*'"said":['*'"text":"Lina does."'*) id=$(echo "$l" | sed -E 's/.*"id":([0-9]+).*/\1/'); echo "{\"id\":$id,\"found\":[0]}";; esac; done"#;
        let mut c = Checker::start(fake(lister), move |a, v| { tx.send((a, v)).unwrap(); }).unwrap();
        let pieces = [Piece { seg: 4, text: "Lina does.".into(), cited: "Kari 00:09".into(), now: false }];
        assert!(c.answers("Who signs?", &pieces, true));
        let (a, v) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!((a.turn, v.found), (page::asked_as("Who signs?", &pieces), Some(vec![0])));
    }

    #[test]
    fn the_turn_before_goes_with_the_question() {
        // Ticks only when the question says what was said before.
        let (tx, rx) = mpsc::channel();
        let judge = r#"while read l; do id=$(echo "$l" | sed -E 's/.*"id":([0-9]+).*/\1/'); case "$l" in *'"before":"Who writes the email?"'*) s='[0]';; *) s='[]';; esac; echo "{\"id\":$id,\"about\":$s,\"kind\":\"action\"}"; done"#;
        let mut c = Checker::start(fake(judge), move |a, v| { tx.send((a, v)).unwrap(); }).unwrap();
        c.ask(1, "Who writes the email?", "I'll do it.", "en", vec!["migration email".into()]);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap().1.about, vec![0]);
    }

    #[test]
    fn a_first_turn_is_asked_without_one() {
        let (tx, rx) = mpsc::channel();
        let judge = r#"while read l; do id=$(echo "$l" | sed -E 's/.*"id":([0-9]+).*/\1/'); case "$l" in *before*) s='[0]';; *) s='[]';; esac; echo "{\"id\":$id,\"about\":$s,\"kind\":\"other\"}"; done"#;
        let mut c = Checker::start(fake(judge), move |a, v| { tx.send((a, v)).unwrap(); }).unwrap();
        c.ask(0, "", "Hello all.", "en", vec!["pricing".into()]);
        assert!(rx.recv_timeout(Duration::from_secs(5)).unwrap().1.about.is_empty());
    }

    #[test]
    fn the_checker_learns_the_questions_that_have_an_answer() {
        let t = tempfile::tempdir().unwrap();
        crate::questions::add(t.path(), "Can we run it ourselves?", "Yes.", "").unwrap();
        crate::questions::add(t.path(), "What does it cost?", "", "").unwrap();
        let (tx, rx) = mpsc::channel();
        // Answers with the first question once it was told of just the answered one.
        let judge = r#"told=null; while read l; do case "$l" in '{"questions":[["Can we run it ourselves?"]]}') told=0; continue;; esac; id=$(echo "$l" | sed -E 's/.*"id":([0-9]+).*/\1/'); echo "{\"id\":$id,\"about\":[],\"kind\":\"question\",\"answer\":$told}"; done"#;
        let mut c = Checker::start(fake(judge), move |a, v| { tx.send((a, v)).unwrap(); }).unwrap();
        c.know(&crate::questions::folder(t.path()));
        c.ask(0, "", "Can we host it?", "en", vec![]);
        let (a, v) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(a.known[v.answer.unwrap()].answer, "Yes.");
    }

    #[test]
    fn elg_checker_names_another_checker() {
        std::env::set_var("ELG_CHECKER", "/bin/cat");
        let found = find(std::path::Path::new("/nowhere")).map(|c| c.get_program().to_owned());
        std::env::remove_var("ELG_CHECKER");
        assert_eq!(found.as_deref(), Some(std::ffi::OsStr::new("/bin/cat")));
    }

    #[test]
    fn the_checker_beside_the_app_is_given_its_model() {
        let t = tempfile::tempdir().unwrap();
        let (bin, models) = (t.path().join("bin"), t.path().join("models"));
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(models.join("meaning-1")).unwrap();
        std::fs::write(bin.join(PROGRAM), "").unwrap();
        std::fs::write(models.join("meaning-1").join("heads.json"), "").unwrap();
        let c = beside(&bin, &models).unwrap();
        assert_eq!(c.get_program(), bin.join(PROGRAM));
        let args: Vec<_> = c.get_args().collect();
        assert_eq!(args, [std::ffi::OsStr::new("--models"), models.join("meaning-1").as_os_str()]);
    }

    /// checker-1 judged a turn alone; this app sends it the turn before as
    /// well, which that model was never trained on.  Its folder is left
    /// alone, and the model counts as missing, so the app offers the download.
    #[test]
    fn a_model_from_an_older_release_is_not_used_and_counts_as_missing() {
        let t = tempfile::tempdir().unwrap();
        let (bin, models) = (t.path().join("bin"), t.path().join("models"));
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(models.join("checker")).unwrap();
        std::fs::write(bin.join(PROGRAM), "").unwrap();
        std::fs::write(models.join("checker").join("heads.json"), "").unwrap();
        assert!(beside(&bin, &models).is_none());
        assert!(missing(&models));
        std::fs::create_dir_all(models.join("meaning-1")).unwrap();
        std::fs::write(models.join("meaning-1").join("heads.json"), "").unwrap();
        assert!(!missing(&models));
    }

    #[test]
    fn without_its_model_the_checker_is_not_started() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join(PROGRAM), "").unwrap();
        assert!(beside(t.path(), &t.path().join("models")).is_none());
    }

    #[test]
    fn a_checker_that_stops_reading_never_holds_up_the_app() {
        let mut c = Checker::start(fake("sleep 30"), |_, _| {}).unwrap();
        let turn = "x".repeat(1000);
        let started = std::time::Instant::now();
        for i in 0..500 { c.ask(i, "", &turn, "en", vec!["pricing".into()]) }
        assert!(started.elapsed() < Duration::from_secs(2), "asking took {:?}", started.elapsed());
    }

    #[test]
    fn garbage_and_a_dead_checker_are_ignored() {
        let (tx, rx) = mpsc::channel::<()>();
        let mut c = Checker::start(fake("read l; echo nonsense; exit 0"), move |_, _| { tx.send(()).unwrap(); }).unwrap();
        c.ask(0, "", "one", "en", vec![]);
        std::thread::sleep(Duration::from_millis(200));
        c.ask(1, "", "two", "en", vec![]);
        c.ask(2, "", "three", "en", vec![]);
        assert!(rx.recv_timeout(Duration::from_millis(500)).is_err());
    }
}
