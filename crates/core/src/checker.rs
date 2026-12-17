//! The checklist checker: a helper program (`elg-checker`) that is told
//! each finished turn and the open checklist items, and answers which of them
//! that turn settled, and what kind of line the turn is.  It only judges; the
//! rules about what may be ticked are the core's (see `Store::checked`).
//!
//! One JSON line each way:
//!   asked:   {"id": 7, "turn": "Pricing stays as it is.", "lang": "en", "items": ["pricing"]}
//!   answer:  {"id": 7, "settled": [0], "kind": "decision"}

use crate::Kind;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, io::{self, BufRead, BufReader, Write}, process::{Child, ChildStdin, Command, Stdio}, sync::{mpsc, Arc, Mutex}};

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
    /// Questions on their way to the checker, written by a thread of its own: a
    /// checker that stops reading fills this small queue, and then questions are
    /// dropped, never waited for.
    questions: Option<mpsc::SyncSender<(u64, String)>>,
    next: u64,
    asked: Arc<Mutex<HashMap<u64, Asked>>>,
}

#[derive(Serialize)]
struct Question<'a> {
    id: u64,
    /// What was said just before, which "I'll do it" or "Thursday, then" needs.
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
        Ok(Checker { child, questions: Some(tx), next: 0, asked })
    }

    pub fn ask(&mut self, seg: usize, before: &str, turn: &str, lang: &str, items: Vec<String>) {
        let Some(questions) = self.questions.as_ref() else { return };
        self.next += 1;
        let id = self.next;
        let mut line = serde_json::to_string(&Question { id, before, turn, lang, items: &items }).expect("a question serialises");
        line.push('\n');
        self.asked.lock().unwrap_or_else(|e| e.into_inner()).insert(id, Asked { seg, turn: turn.into(), items });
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

/// The folder of the model this app's checker expects, one per release of
/// the model (get-models.sh fetches it there): a model trained for another
/// question is never used.
const MODEL: &str = "checker-2";

/// Whether the checklist model still has to be downloaded.
pub fn missing(models: &std::path::Path) -> bool { !models.join(MODEL).join("judge.onnx").exists() }

/// The checker installed in `dir`, told where its model is.  None until the
/// model has been downloaded: then nothing ticks by itself, and the rest works.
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
        let echo = r#"while read l; do id=$(echo "$l" | sed -E 's/.*"id":([0-9]+).*/\1/'); echo "{\"id\":$id,\"settled\":[0],\"kind\":\"decision\"}"; done"#;
        let mut c = Checker::start(fake(echo), move |a, v| { tx.send((a, v)).unwrap(); }).unwrap();
        c.ask(3, "", "Pricing stays.", "en", vec!["pricing".into()]);
        c.ask(4, "", "Roadmap next.", "en", vec!["roadmap".into()]);
        let (a, v) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(a, Asked { seg: 3, turn: "Pricing stays.".into(), items: vec!["pricing".into()] });
        assert_eq!(v, Verdict { settled: vec![0], kind: Some(Kind::Decision) });
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap().0.seg, 4);
    }

    #[test]
    fn the_turn_before_goes_with_the_question() {
        // Ticks only when the question says what was said before.
        let (tx, rx) = mpsc::channel();
        let judge = r#"while read l; do id=$(echo "$l" | sed -E 's/.*"id":([0-9]+).*/\1/'); case "$l" in *'"before":"Who writes the email?"'*) s='[0]';; *) s='[]';; esac; echo "{\"id\":$id,\"settled\":$s,\"kind\":\"action\"}"; done"#;
        let mut c = Checker::start(fake(judge), move |a, v| { tx.send((a, v)).unwrap(); }).unwrap();
        c.ask(1, "Who writes the email?", "I'll do it.", "en", vec!["migration email".into()]);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap().1.settled, vec![0]);
    }

    #[test]
    fn a_first_turn_is_asked_without_one() {
        let (tx, rx) = mpsc::channel();
        let judge = r#"while read l; do id=$(echo "$l" | sed -E 's/.*"id":([0-9]+).*/\1/'); case "$l" in *before*) s='[0]';; *) s='[]';; esac; echo "{\"id\":$id,\"settled\":$s,\"kind\":\"other\"}"; done"#;
        let mut c = Checker::start(fake(judge), move |a, v| { tx.send((a, v)).unwrap(); }).unwrap();
        c.ask(0, "", "Hello all.", "en", vec!["pricing".into()]);
        assert!(rx.recv_timeout(Duration::from_secs(5)).unwrap().1.settled.is_empty());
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
        std::fs::create_dir_all(models.join("checker-2")).unwrap();
        std::fs::write(bin.join(PROGRAM), "").unwrap();
        std::fs::write(models.join("checker-2").join("judge.onnx"), "").unwrap();
        let c = beside(&bin, &models).unwrap();
        assert_eq!(c.get_program(), bin.join(PROGRAM));
        let args: Vec<_> = c.get_args().collect();
        assert_eq!(args, [std::ffi::OsStr::new("--models"), models.join("checker-2").as_os_str()]);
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
        std::fs::write(models.join("checker").join("judge.onnx"), "").unwrap();
        assert!(beside(&bin, &models).is_none());
        assert!(missing(&models));
        std::fs::create_dir_all(models.join("checker-2")).unwrap();
        std::fs::write(models.join("checker-2").join("judge.onnx"), "").unwrap();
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
