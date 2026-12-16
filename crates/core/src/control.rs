//! Asking the running app to start or stop a meeting, from a program beside
//! it (the assistant's server).  Recording belongs to the app: it has the
//! microphone, the window that shows a recording is on, and the notes being
//! typed.  So the other program leaves a request in the data folder, the app
//! picks it up within a second or so, does it as if the button had been
//! pressed, and leaves an answer.
use serde::{Deserialize, Serialize};
use std::{path::{Path, PathBuf}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub id: u64,
    /// "start" or "stop".
    pub cmd: String,
    /// For "start": the meeting's title; empty lets the app name it (from the calendar, if it can).
    #[serde(default)] pub title: String,
    /// When it was asked, in seconds since 1970.  A request the app finds later than a few seconds is ignored.
    pub at: u64,
}

#[derive(Serialize, Deserialize)]
struct Answer { id: u64, ok: bool, text: String }

/// A request older than this is not carried out: nobody is waiting for it any more.
const FRESH: u64 = 10;

fn request_file(data: &Path) -> PathBuf { data.join("control-request.json") }
fn answer_file(data: &Path) -> PathBuf { data.join("control-answer.json") }
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

/// Ask the app, and wait for what it says.  An error when it does not
/// answer in time (it is not open), or says no.  A request that was not
/// answered is taken back, so it is not carried out later.
pub fn ask(data: &Path, cmd: &str, title: &str, wait: Duration) -> Result<String, String> {
    let id = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    let _ = std::fs::remove_file(answer_file(data));
    let request = Request { id, cmd: cmd.into(), title: title.into(), at: now() };
    crate::write_atomic(&request_file(data), &serde_json::to_vec(&request).unwrap_or_default()).map_err(|e| e.to_string())?;
    let until = Instant::now() + wait;
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(150));
        let got = std::fs::read(answer_file(data)).ok().and_then(|b| serde_json::from_slice::<Answer>(&b).ok());
        if let Some(a) = got.filter(|a| a.id == id) {
            let _ = std::fs::remove_file(answer_file(data));
            return if a.ok { Ok(a.text) } else { Err(a.text) };
        }
    }
    let _ = std::fs::remove_file(request_file(data));
    Err("Note Taker did not answer. Recording is done by the app, so it has to be open.".into())
}

/// The request waiting for the app, if there is a fresh one.  It is taken: asking again gives nothing.
pub fn take(data: &Path) -> Option<Request> {
    let bytes = std::fs::read(request_file(data)).ok()?;
    let _ = std::fs::remove_file(request_file(data));
    let r: Request = serde_json::from_slice(&bytes).ok()?;
    (now().saturating_sub(r.at) <= FRESH).then_some(r)
}

/// Say how a request went.
pub fn answer(data: &Path, id: u64, how: &Result<String, String>) {
    let a = Answer { id, ok: how.is_ok(), text: how.clone().unwrap_or_else(|e| e) };
    let _ = crate::write_atomic(&answer_file(data), &serde_json::to_vec(&a).unwrap_or_default());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_request_is_answered_once_and_an_old_or_unanswered_one_is_never_carried_out() {
        let t = tempfile::tempdir().unwrap();
        let data = t.path().to_path_buf();
        // Nobody there: an error, and nothing left behind for the app to find when it starts.
        assert!(ask(&data, "start", "", Duration::from_millis(200)).is_err());
        assert_eq!(take(&data), None);
        // The app answers.
        let d = data.clone();
        let app = std::thread::spawn(move || loop {
            if let Some(r) = take(&d) { assert_eq!((r.cmd.as_str(), r.title.as_str()), ("start", "Pricing")); answer(&d, r.id, &Ok("Recording".into())); return }
            std::thread::sleep(Duration::from_millis(20));
        });
        assert_eq!(ask(&data, "start", "Pricing", Duration::from_secs(5)), Ok("Recording".into()));
        app.join().unwrap();
        assert_eq!(take(&data), None);
        // A request that has been lying there is not carried out.
        let old = Request { id: 1, cmd: "start".into(), title: String::new(), at: now() - 60 };
        std::fs::write(request_file(&data), serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!(take(&data), None);
    }
}
