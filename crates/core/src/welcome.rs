//! The first time Elg is opened (spec: FirstRun.tla): a folder for the
//! notes, the languages spoken, the models that listen and write, and a try of the microphone.
//!
//! What the welcome page says, and what can be pressed on it, is worked out
//! here, so the three apps only draw it.  Also here: the download the page
//! follows, and the meetings whose notes wait for the model that writes them.
use crate::words::{amount, fill, language, t};
use crate::{admin, engine, tools, writer, Channel, EngineEvent, Transcriber};
use serde::Serialize;
use std::{collections::VecDeque, io::{BufRead, BufReader}, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{Arc, Mutex}, time::{Duration, Instant}};

// ---- the page is shown until the user leaves it ----

fn marker(data: &Path) -> PathBuf { data.join("first-run") }

/// Whether the welcome page is the one to show.  It is from the first time
/// Elg is opened without a folder until it is left, however often Elg is
/// closed in between; somebody who has a folder already never sees it.
pub fn first_run(data: &Path, has_folder: bool) -> bool {
    if !has_folder && !marker(data).exists() {
        let _ = std::fs::create_dir_all(data);
        let _ = std::fs::write(marker(data), "");
    }
    !has_folder || marker(data).exists()
}

/// Elg may ask which languages are spoken: nobody has said, and nothing is being fetched for them
/// (spec promise 27a).  Any language is an answer too, kept until the page is left.
fn languages_known(data: &Path) -> bool {
    !Transcriber::load(data).languages.is_empty() || wanted(data) || std::fs::read_to_string(marker(data)).is_ok_and(|said| said.trim() == ANY)
}
const ANY: &str = "any language";

/// The user left the page: it does not come back.
pub fn done(data: &Path) { let _ = std::fs::remove_file(marker(data)); }

// ---- the download ----

fn wish(data: &Path) -> PathBuf { data.join("models-wanted") }
fn log(data: &Path) -> PathBuf { data.join("models-download.log") }

/// The user asked for the models, and they are not all here yet.
pub fn wanted(data: &Path) -> bool { wish(data).exists() }

/// Start the script that downloads.  What it says goes to a file and not to us, so the
/// download survives the app being closed.
fn spawn(data: &Path, mut command: Command) -> Result<Child, String> {
    let started = std::fs::create_dir_all(data).and_then(|_| std::fs::write(wish(data), "")).and_then(|_| std::fs::File::create(log(data)))
        .and_then(|said| command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(said).spawn());
    started.map_err(|e| fill("The download didn't start. Check the connection and try again. ({e})", &[("e", &e)]))
}

/// The download ended.  One that failed is still wanted.
pub fn downloaded(data: &Path, ok: bool) { if ok { let _ = std::fs::remove_file(wish(data)); } }

/// Why the download stopped, in the user's words, from what the script said last.  Every way
/// it can stop has its sentence here, so that nobody needs the script's own lines.
fn why(said: &str) -> String {
    let said = said.to_lowercase();
    if said.contains("nothing to download with") { return t("This computer has nothing to download with.") }
    if said.contains("nothing to unpack with") { return t("This computer has nothing to unpack the download with.") }
    // The last time curl or wget gave up counts, not an earlier try it got over.  Each has numbers of its own.
    let gave_up = ["curl: (", "wget: ("].into_iter().filter_map(|tool| {
        let (at, _) = said.rmatch_indices(tool).next()?;
        Some((at, tool, said[at + tool.len()..].split(')').next()?.parse::<u32>().ok()?))
    }).max_by_key(|(at, ..)| *at);
    let (curl, wget) = match gave_up { Some((_, "curl: (", n)) => (Some(n), None), Some((_, _, n)) => (None, Some(n)), None => (None, None) };
    if said.contains("permission denied") || said.contains("read-only file system") { return t("Elg isn't allowed to save the download.") }
    if said.contains("no space left") || said.contains("not enough space") || curl == Some(23) || wget == Some(3) { return t("The disk is full.") }
    if said.contains("wrong checksum") || said.contains("was damaged") { return t("A file arrived damaged, so I threw it away.") }
    // What the website answered when it answered no: "error: 404" from curl, "ERROR 404:" from wget.
    let answer = || said.rmatch_indices("error").find_map(|(at, word)| said[at + word.len()..].trim_start_matches([':', ' ']).get(..3)?.parse::<u32>().ok());
    match (curl, wget) {
        (None, None) => String::new(),
        (Some(22), _) | (_, Some(8)) => match answer() {
            Some(404 | 410) => t("The files have moved. Update Elg to get them."),
            Some(429 | 500..) => t("The website can't send it just now."),
            _ => t("The website refused the download."),
        },
        (Some(6), _) => t("This computer seems to be offline."),
        (_, Some(4)) if said.contains("unable to resolve host") => t("This computer seems to be offline."),
        (Some(5 | 7 | 97), _) => t("I couldn't reach the website."),
        (_, Some(4)) if said.contains("connection refused") => t("I couldn't reach the website."),
        (Some(35 | 51 | 58..=60 | 77), _) | (_, Some(5)) => t("I couldn't make a safe connection. On a company network, ask whoever runs it to let Elg through."),
        _ => t("The connection was lost."),
    }
}

/// What is said of a download that stopped, from what the script `said`: why, what is kept, that Elg
/// tries again where the app does, and last what to type where a program is missing.
fn stopped_said(said: &str, have: u64, again: bool) -> String { stopped_with(said, have, again, lacks(said).and_then(tools::how)) }

/// The same, with the `command` that gets the missing program, where Elg knows it.  Trying again
/// helps only once the program is there, so one sentence says both, and the command ends it.
fn stopped_with(said: &str, have: u64, again: bool, command: Option<String>) -> String {
    let kept = if have < 1_000_000 { String::new() } else { fill("You keep the {have} you already have.", &[("have", &amount(have, &language()))]) };
    let last = match (again, command) {
        (true, Some(command)) => fill("I'll carry on once you've typed this in a terminal: {command}", &[("command", &command)]),
        (true, None) => t("I'll try again in a few minutes."),
        (false, Some(command)) => tools::typed(&command),
        (false, None) => String::new(),
    };
    [t("The download stopped."), why(said), kept, last].into_iter().filter(|said| !said.is_empty()).collect::<Vec<_>>().join(" ")
}

/// What the program the script `said` is missing comes in.
fn lacks(said: &str) -> Option<[&'static str; 4]> {
    if said.contains("nothing to download with") { Some(tools::CURL) } else if said.contains("nothing to unpack with") { Some(tools::BZIP2) } else { None }
}

/// What to type to get it.
fn to_type(said: &str) -> Option<String> { lacks(said).and_then(tools::to_type) }

/// The same for the home screen, which says it once, in one line, when the download stops.  How much
/// is kept is left out there: the button beside it says how much is left.  Something to type is
/// said by itself, so that a narrow window shows the command whole.
pub fn stopped(data: &Path, again: bool) -> String {
    let said = std::fs::read_to_string(log(data)).unwrap_or_default();
    match to_type(&said) { Some(to_type) => format!("{} {to_type}", why(&said)), None => stopped_said(&said, 0, again) }
}

/// The last lines the script said, for whoever wants to know.  What it said at every try is said once.
fn details(said: &str) -> String {
    let mut lines: Vec<&str> = said.split(['\n', '\r']).map(str::trim).filter(|l| !l.is_empty()).collect();
    lines.dedup();
    lines[lines.len().saturating_sub(8)..].join("\n")
}

/// A download that stopped is taken up again after this long, for as long as Elg is open.
pub const AGAIN: Duration = Duration::from_secs(180);

/// What a look at the download found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Came { Nothing, Going, Finished, Stopped }

/// The download while Elg is open (design of 25 December 2026, section 6).  One that stopped
/// is taken up again by itself after a few minutes.  While a meeting listens it gets a third
/// of the line it had, so that the call keeps the rest: for that the script is stopped and
/// started again at the other speed, and goes on where it was.
pub struct Download {
    job: Option<Child>,
    /// It is held back, for a meeting that listens.
    easy: bool,
    /// When it stopped, if it is to be taken up again.
    stopped: Option<Instant>,
    /// The user started it; a try Elg makes by itself is not theirs.
    asked: bool,
    pace: Pace, parts: (Part, Part),
    /// What gives the command that downloads.
    script: fn(&Path) -> Option<Command>,
}

impl Default for Download {
    fn default() -> Self { let none = Part { have: 0, size: 0, here: false }; Download { job: None, easy: false, stopped: None, asked: false, pace: Pace::default(), parts: (none, none), script: engine::fetch_models } }
}

impl Download {
    /// Whether a download can be held back while a meeting listens: where the script and what it
    /// started can be stopped together, which Windows has no one command for.
    pub const EASES: bool = cfg!(unix);

    /// A download that fetches with `script` in place of Elg's own: for a test of what follows it.
    pub fn with(script: fn(&Path) -> Option<Command>) -> Download { Download { script, ..Download::default() } }

    pub fn running(&self) -> bool { self.job.is_some() }

    /// Speech is here: a meeting can listen though the rest is still on its way (spec promise 27).
    pub fn speech_here(&self) -> bool { self.parts.0.here }

    /// Start it, or go on where it stopped: the user asked.
    pub fn start(&mut self, data: &Path) -> Result<(), String> {
        if self.job.is_some() { return Ok(()) }
        self.asked = true;
        self.run(data, None)
    }

    /// Whether the user started it as it runs now, or as it last stopped: then they are told when it stops.
    pub fn asked(&self) -> bool { self.asked }

    /// `easy` is how many bytes a second it may take, when it is held back.
    fn run(&mut self, data: &Path, easy: Option<u64>) -> Result<(), String> {
        let mut command = (self.script)(&data.join("models")).ok_or_else(|| t("This copy of Elg is incomplete. Install it again from elg.michelli.no."))?;
        if let Some(rate) = easy { command.env("ELG_EASY", rate.to_string()); }
        // A group of its own, so that the script and what it started can be stopped together.
        #[cfg(unix)] std::os::unix::process::CommandExt::process_group(&mut command, 0);
        (self.job, self.easy, self.stopped, self.parts) = (Some(spawn(data, command)?), easy.is_some(), None, parts(data));
        Ok(())
    }

    /// Stop the script and what it started; the files keep what they have.  False when that could not
    /// be done, as on Windows, where the script and its programs are not one group.
    fn halt(&mut self) -> bool {
        let Some(job) = self.job.as_mut() else { return true };
        let halted = Self::EASES && Command::new("kill").args(["-TERM", "--", &format!("-{}", job.id())]).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        if halted { let _ = job.wait(); self.job = None }
        halted
    }

    /// A look at it, about once a second, with whether a meeting is `listening` and shares the line.
    pub fn look(&mut self, data: &Path, now: Instant, listening: bool) -> Came {
        let Some(job) = self.job.as_mut() else {
            // One that stopped is taken up again by itself, for as long as it is wanted.
            if !self.stopped.is_some_and(|at| now.duration_since(at) >= AGAIN) { return Came::Nothing }
            (self.stopped, self.asked) = (wanted(data).then_some(now), false);
            return if self.stopped.is_some() && self.run(data, None).is_ok() { Came::Going } else { Came::Nothing }
        };
        match job.try_wait() {
            Ok(Some(status)) => {
                self.job = None;
                downloaded(data, status.success());
                if status.success() { Came::Finished } else { self.stopped = Some(now); Came::Stopped }
            }
            _ => {
                self.parts = parts(data);
                self.pace.saw(now, self.parts.0.have + self.parts.1.have);
                // A meeting began or ended.  How fast the download goes is known after a few seconds;
                // a third of that, and never so little that it would be given up as stalled.
                if listening != self.easy {
                    let rate = if listening { self.pace.speed().map(|speed| (speed / 3.0).max(50_000.0) as u64) } else { None };
                    if (rate.is_some() || !listening) && self.halt() && self.run(data, rate).is_err() { self.stopped = Some(now); return Came::Stopped }
                }
                Came::Going
            }
        }
    }

    /// What the home screen says while it runs: how much of how much, and about how long.
    pub fn said(&self) -> String {
        let (have, size) = (self.parts.0.have + self.parts.1.have, self.parts.0.size + self.parts.1.size);
        let time = time_left(self.pace.minutes(size - have));
        let (have, size) = (amount(have, &language()), amount(size, &language()));
        if time.is_empty() { fill("Downloading… {have} of {size}", &[("have", &have), ("size", &size)]) }
        else { fill("Downloading… {have} of {size} · {time}", &[("have", &have), ("size", &size), ("time", &time)]) }
    }
}

/// One of the two parts of the download, in bytes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part { pub have: u64, pub size: u64, pub here: bool }

/// What each file of a model is downloaded as, and its size there.  An archive
/// is in place once the model's own last file is.
const DOWNLOADS: &[(&str, &[(&str, u64)])] = &[
    ("silero_vad.onnx", &[("silero_vad.onnx", 643_854)]),
    ("speaker.onnx", &[("speaker.onnx", 29_281_675)]),
    ("lang-id/lang-id.onnx", &[("lang-id/lang-id.onnx", 86_065_823)]),
    ("sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/tokens.txt", &[("sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2", 488_251_891)]),
    ("sherpa-onnx-whisper-tiny/tiny-tokens.txt", &[("sherpa-onnx-whisper-tiny.tar.bz2", 116_204_861)]),
    ("nb-whisper-small/nb-whisper-small-tokens.txt", &[("nb-whisper-small/nb-whisper-small-encoder.int8.onnx", 112_445_311), ("nb-whisper-small/nb-whisper-small-decoder.int8.onnx", 262_210_171), ("nb-whisper-small/nb-whisper-small-tokens.txt", 816_730)]),
    ("meaning-1/heads.json", &[("meaning-1/tokenizer.json", 17_082_889), ("meaning-1/talk.onnx", 278_582_471), ("meaning-1/ask.onnx", 278_582_471), ("meaning-1/heads.json", 29_351)]),
    ("meaning-1/sort.onnx", &[("meaning-1/sort.onnx", 118_620_016)]),
    ("writer-gemma4/gemma-4-E2B-it-Q4_K_M.gguf", &[("writer-gemma4/gemma-4-E2B-it-Q4_K_M.gguf", 3_106_738_272)]),
];

/// The models that are not for speech: they come after it.
const LATER: &[&str] = &["meaning-1/heads.json", "meaning-1/sort.onnx", "writer-gemma4/gemma-4-E2B-it-Q4_K_M.gguf"];

/// Whether a model is for speech.
pub fn for_speech(file: &str) -> bool { !LATER.contains(&file) }

/// What a model is to download, in bytes.
pub fn size(file: &str) -> u64 { DOWNLOADS.iter().find(|(of, _)| *of == file).map_or(0, |(_, files)| files.iter().map(|(_, size)| size).sum()) }

/// How far the download has come: what speech needs, and then the agenda and the notes.
pub fn parts(data: &Path) -> (Part, Part) {
    let dir = data.join("models");
    let (mut speech, mut rest) = (Part { have: 0, size: 0, here: true }, Part { have: 0, size: 0, here: true });
    for model in admin::models(data).iter().filter(|m| m.needed) {
        let part = if LATER.contains(&model.file) { &mut rest } else { &mut speech };
        part.here &= model.installed;
        for (file, size) in DOWNLOADS.iter().find(|(of, _)| *of == model.file).map_or(&[][..], |(_, files)| files) {
            part.size += size;
            let so_far = || [file.to_string(), format!("{file}.part")].iter().filter_map(|f| std::fs::metadata(dir.join(f)).ok()).map(|m| m.len()).max().unwrap_or(0);
            part.have += if model.installed { *size } else { so_far().min(*size) };
        }
    }
    (speech, rest)
}

/// How fast the download goes, from what arrived in the last while.
#[derive(Default)]
struct Pace { seen: VecDeque<(Instant, u64)> }
impl Pace {
    const OVER: Duration = Duration::from_secs(20);
    const ENOUGH: Duration = Duration::from_secs(4);
    fn saw(&mut self, now: Instant, have: u64) {
        // Fewer bytes than before is a file put in place or thrown away: count afresh.
        if self.seen.back().is_some_and(|(_, was)| have < *was) { self.seen.clear() }
        self.seen.push_back((now, have));
        while self.seen.front().is_some_and(|(at, _)| now.duration_since(*at) > Self::OVER) { self.seen.pop_front(); }
    }
    /// Bytes a second; nothing while it can't be told.
    fn speed(&self) -> Option<f64> {
        let ((from, had), (to, have)) = (self.seen.front()?, self.seen.back()?);
        let (time, came) = (to.duration_since(*from), have - had);
        (time >= Self::ENOUGH && came > 0).then(|| came as f64 / time.as_secs_f64())
    }
    /// Whole minutes left for `rest` bytes, rounded up; nothing while it can't be told.
    fn minutes(&self, rest: u64) -> Option<u64> { Some((rest as f64 / self.speed()? / 60.0).ceil() as u64) }
}

fn time_left(minutes: Option<u64>) -> String {
    match minutes {
        None => String::new(),
        Some(0 | 1) => t("about a minute"),
        Some(n) if n < 90 => fill("about {n} min", &[("n", &n)]),
        Some(n) => fill("about {n} hours", &[("n", &((n + 30) / 60))]),
    }
}

// ---- notes that wait ----

fn waiting_file(data: &Path) -> PathBuf { data.join("notes-waiting.json") }

/// Saved meetings whose notes are written once the model that writes them has arrived.
pub fn waiting(data: &Path) -> Vec<PathBuf> {
    std::fs::read(waiting_file(data)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn keep_waiting(data: &Path, all: &[PathBuf]) {
    let kept = if all.is_empty() { std::fs::remove_file(waiting_file(data)) } else { crate::write_atomic(&waiting_file(data), &serde_json::to_vec(all).expect("paths serialise")) };
    if let Err(e) = kept.or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }) { eprintln!("elg: {}: {e}", waiting_file(data).display()) }
}

/// The notes of `path` could not be written because of `why`.  When that is only that
/// the model is still on its way, they wait for it: then this is true.
pub fn waits(data: &Path, path: &Path, why: &str) -> bool {
    if why != writer::NO_MODEL || !wanted(data) { return false }
    let mut all = waiting(data);
    if !all.iter().any(|p| p == path) { all.push(path.into()); keep_waiting(data, &all) }
    true
}

/// The notes of `path` wait no longer: they are written, or never will be.
pub fn waited(data: &Path, path: &Path) {
    let mut all = waiting(data);
    let before = all.len();
    all.retain(|p| p != path);
    if all.len() != before { keep_waiting(data, &all) }
}

/// The meetings to write the notes of now: those that waited, once the model is here.
pub fn can_be_written(data: &Path) -> Vec<PathBuf> { if writer::able(data) { waiting(data) } else { vec![] } }

/// Said under the title of a meeting whose notes wait.
pub fn waiting_said() -> String { t("The notes are written when the download is finished.") }

// ---- trying the microphone ----

/// A try lasts at most this long, and the microphone is closed again.
const TRY: Duration = Duration::from_secs(60);
/// No sound at all for this long: it may be the wrong microphone.
const QUIET: Duration = Duration::from_secs(8);
/// How much of what the microphone gives is speech rather than a quiet room, from 0 to 1.
const LOUD: f32 = 0.3;
/// How many loud moments (a tenth of a second each) are somebody speaking.
const SPOKE: u32 = 10;
/// How many moments the meter shows.
const METER: usize = 16;

/// The microphone while it is tried, and what came of it.
#[derive(Debug, Default, Clone)]
struct Try {
    /// Which try this is: a late word from an earlier one counts for nothing.
    which: u32,
    since: Option<Instant>,
    /// The models are there, so what is said is also written.
    writes: bool,
    levels: VecDeque<f32>,
    loud: u32,
    saying: String, heard: String,
    failed: bool,
}

impl Try {
    fn on(&self) -> bool { self.since.is_some() }
    fn spoke(&self) -> bool { self.loud >= SPOKE }
    fn event(&mut self, event: EngineEvent) {
        match event {
            EngineEvent::Level { level } => {
                if self.levels.len() == METER { self.levels.pop_front(); }
                self.levels.push_back(level);
                if level >= LOUD { self.loud += 1 }
            }
            EngineEvent::Saying { chan: Channel::Mic, text, .. } if self.heard.is_empty() => self.saying = text,
            EngineEvent::Segment { chan: Channel::Mic, text, .. } if !text.trim().is_empty() => {
                if !self.heard.is_empty() { self.heard.push(' ') }
                self.heard.push_str(text.trim());
            }
            _ => {}
        }
    }
}

// ---- the page ----

/// Something to press.  `act` is what the app does, or asks of us.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Button { pub act: &'static str, pub label: String, pub main: bool, pub on: bool }

/// How far one part of the download has come, from 0 to 1.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bar { pub share: f32, pub left: String, pub right: String }

/// An item of the first agenda: "done", "now", "later" or "stopped".
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct Item { pub state: &'static str, pub title: String, pub text: String, pub bars: Vec<Bar>, pub levels: Option<Vec<f32>>, pub buttons: Vec<Button> }

/// The whole page.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    pub title: String, pub lead: String,
    /// Which drawing: "cabin", "parcel" or "call", and what is in it.
    pub picture: &'static str, pub picture_said: String,
    pub items: Vec<Item>,
    pub buttons: Vec<Button>, pub note: String,
    /// What went wrong with the download, when it stopped.
    pub details: String,
    /// A meeting can be started with listening from here.
    pub can_start: bool,
}

/// What the app knows and this does not.
#[derive(Debug, Clone, Copy)]
pub struct Now<'a> {
    pub folder: Option<&'a Path>,
    /// The folder offered to somebody who has none: Elg in their documents.
    pub offered: &'a Path,
    pub downloading: bool,
    /// The app tends the download: it takes up one that stopped by itself, and holds it back while a
    /// meeting listens, where that can be done ([`Download::EASES`]).
    pub tended: bool,
}

/// The welcome page while it is open.  The microphone is closed when this is dropped.
pub struct Welcome { data: PathBuf, engine: Option<String>, computer: Vec<String>, tried: Arc<Mutex<Try>>, listening: Option<Child>, pace: Pace, parts: Option<(Instant, (Part, Part))> }

impl Drop for Welcome { fn drop(&mut self) { self.hush() } }

impl Welcome {
    /// `engine` is one the user configured in place of the app's own.  `computer` is how the
    /// computer is set up, such as "nb-NO": from it Elg guesses what is spoken here.
    pub fn new(data: &Path, engine: Option<String>, computer: Vec<String>) -> Welcome {
        Welcome { data: data.into(), engine, computer, tried: Arc::default(), listening: None, pace: Pace::default(), parts: None }
    }

    /// The answers offered to what is spoken in meetings, the likeliest first.
    fn answers(&self) -> Vec<(&'static str, Vec<String>)> {
        let here = engine::spoken_here(&self.computer);
        let both = ("speak_both", vec![here.unwrap_or("no").to_string(), "en".into()]);
        let english = ("speak_english", vec!["en".to_string()]);
        if here.is_some() { vec![both, english] } else { vec![english, both] }
    }

    /// The user said what is spoken in their meetings, with one of the buttons, or wants to say it again.
    pub fn speak(&mut self, act: &str) -> std::io::Result<()> {
        if act == "speak_again" && (wanted(&self.data) || !languages_known(&self.data)) { return Ok(()) }
        let languages = self.answers().into_iter().find(|(a, _)| *a == act).map(|(_, l)| l).unwrap_or_default();
        Transcriber { languages, ..Transcriber::load(&self.data) }.save(&self.data)?;
        self.parts = None;
        std::fs::write(marker(&self.data), if act == "speak_any" { ANY } else { "" })
    }

    fn languages(&self, is: Now, known: bool, settled: bool) -> Item {
        let title = t("What do you speak in meetings?");
        let button = |act, label, main| Button { act, label, main, on: true };
        if known {
            let languages = Transcriber::load(&self.data).languages;
            let text = if languages.is_empty() { t("Any language") } else { engine::languages_said(&languages) };
            return Item { state: "done", title, text, buttons: if settled { vec![] } else { vec![button("speak_again", t("Change"), false)] }, ..Item::default() }
        }
        if is.folder.is_none() { return Item { state: "later", title, ..Item::default() } }
        let mut buttons: Vec<Button> = self.answers().into_iter().enumerate().map(|(i, (act, languages))| button(act, engine::languages_said(&languages), i == 0)).collect();
        buttons.push(button("speak_any", t("Something else"), false));
        Item { state: "now", title, buttons, ..Item::default() }
    }

    /// The sizes, looked at a few times a second at most: the page is drawn more often.
    fn parts(&mut self, now: Instant) -> (Part, Part) {
        match self.parts {
            Some((at, parts)) if now.duration_since(at) < Duration::from_millis(400) => parts,
            _ => { let parts = parts(&self.data); self.parts = Some((now, parts)); self.pace.saw(now, parts.0.have + parts.1.have); parts }
        }
    }

    /// The program that listens for a try: the microphone alone, never the call.
    /// Before the models are here it can only tell how loud it is.
    fn listener(&self, speech: bool) -> Option<(Command, bool)> {
        let how = Transcriber { system_audio: "off".into(), ..Transcriber::load(&self.data) };
        if let Some(whole) = self.engine.clone().or_else(|| speech.then(|| engine::bundled(&self.data.join("models"), &how)).flatten()) {
            let mut c = engine::command(&whole, 0, 0.0)?;
            c.args([engine::LEVELS, engine::WATCHED]);
            return Some((c, true))
        }
        let mut c = Command::new(engine::beside()?);
        c.arg(engine::SOUND_CHECK).args(how.args());
        Some((c, false))
    }

    /// The user wants to try the microphone.
    pub fn listen(&mut self) {
        self.hush();
        let speech = parts(&self.data).0.here;
        let mut tried = self.tried.lock().unwrap_or_else(|e| e.into_inner());
        *tried = Try { which: tried.which + 1, since: Some(Instant::now()), ..Try::default() };
        let which = tried.which;
        let started = self.listener(speech).and_then(|(mut c, writes)| {
            tried.writes = writes;
            c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()
        });
        let Some(mut child) = started else { (tried.since, tried.failed) = (None, true); return };
        drop(tried);
        let out = child.stdout.take();
        self.listening = Some(child);
        let tried = self.tried.clone();
        std::thread::spawn(move || {
            let ours = |f: &mut dyn FnMut(&mut Try)| { let mut now = tried.lock().unwrap_or_else(|e| e.into_inner()); let same = now.which == which && now.on(); if same { f(&mut now) } same };
            for line in out.into_iter().flat_map(|o| BufReader::new(o).lines().map_while(Result::ok)) {
                if let Some(event) = EngineEvent::parse(&line) { let mut event = Some(event); if !ours(&mut |now| now.event(event.take().expect("one event"))) { return } }
            }
            // It ended and nobody asked it to: there is no microphone to open.
            ours(&mut |now| { now.failed = now.heard.is_empty() && !now.spoke(); now.since = None });
        });
    }

    /// Close the microphone; what was heard is still shown.
    pub fn hush(&mut self) {
        self.tried.lock().unwrap_or_else(|e| e.into_inner()).since = None;
        if let Some(mut c) = self.listening.take() { let _ = c.kill(); let _ = c.wait(); }
    }

    /// The page as it is now.  Called many times a second while it is shown.
    /// The page, with one button filled: what to press next.  Starting a meeting comes before
    /// whatever is still open above it; otherwise it is the first step that has something to press.
    pub fn view(&mut self, now: Instant, is: Now) -> View {
        let mut view = self.drawn(now, is);
        let mut filled = false;
        for b in view.buttons.iter_mut().chain(view.items.iter_mut().flat_map(|i| i.buttons.iter_mut())) {
            b.main = b.main && b.on && !filled;
            filled |= b.main;
        }
        view
    }

    fn drawn(&mut self, now: Instant, is: Now) -> View {
        let (speech, rest) = self.parts(now);
        let can_listen = speech.here || self.engine.is_some();
        let tried = self.tried.lock().unwrap_or_else(|e| e.into_inner()).clone();
        // The words are heard, or a minute went by: the microphone is closed.  When speech
        // arrives in the middle of a try, it goes on with words.
        let over = tried.on() && (!tried.heard.is_empty() || tried.since.is_some_and(|s| now.duration_since(s) >= TRY));
        if over || (!tried.on() && self.listening.is_some()) { self.hush() }
        else if tried.on() && !tried.writes && can_listen { self.listen() }
        let tried = self.tried.lock().unwrap_or_else(|e| e.into_inner()).clone();

        let stopped = !is.downloading && wanted(&self.data) && !(can_listen && rest.here);
        let can_start = is.folder.is_some() && can_listen;
        let known = languages_known(&self.data);
        let settled = is.downloading || wanted(&self.data) || can_listen;
        let items = vec![folder(is), self.languages(is, known, settled), self.models(is, known, can_listen, stopped, speech, rest), sound(now, is, can_listen, &tried)];
        let start = |on| Button { act: "start", label: t("Start a meeting"), main: true, on };
        let (title, lead, picture, picture_said) = if can_start {
            let all_here = self.engine.is_none() && Transcriber::load(&self.data).local() && crate::writer::By::load(&self.data).local();
            let lead = if is.downloading && is.tended && Download::EASES { t("You can hold a meeting now. The rest downloads while you talk, and leaves room on the line for the call.") }
                else if is.downloading { t("You can hold a meeting now. The rest downloads while you talk.") }
                else if all_here { t("Nothing you say leaves this computer.") }
                else { String::new() };
            (t("Ready when you are"), lead, "call", t("Elg on a video call, smiling"))
        } else if stopped {
            (t("Our first agenda"), t("One thing needs your help, and then we can go on."), "parcel", t("Elg taking in a parcel at the cabin door while a hare runs off through the snow"))
        } else if is.downloading {
            (t("Our first agenda"), t("Have a coffee, or carry on. This goes on by itself."), "parcel", t("Elg taking in a parcel at the cabin door while a hare runs off through the snow"))
        } else {
            (t("Our first agenda"), t("I'm Elg. I take notes in your meetings, and what you say stays on this computer."), "cabin", t("Elg, a moose with headphones, ticking off a paper agenda beside a laptop"))
        };
        // Without speech, only somebody whose download stopped is offered to go on without it.
        let typing = is.folder.is_some() && !can_listen && (stopped || engine::fetch_models(&self.data.join("models")).is_none());
        let (buttons, note) = if can_start { (vec![start(true), Button { act: "look", label: t("Look around first"), main: false, on: true }], String::new()) }
            else if typing { (vec![Button { act: "type", label: t("Take notes without listening"), main: false, on: true }], t("Only what you type is saved.")) }
            else { (vec![start(false)], String::new()) };
        View { title, lead, picture, picture_said, items, buttons, note, details: if stopped { details(&std::fs::read_to_string(log(&self.data)).unwrap_or_default()) } else { String::new() }, can_start }
    }

    /// One bar for all of the download, and the time that counts: until a meeting can start, then until the end.
    fn progress(&self, can_listen: bool, stopped: bool, speech: Part, rest: Part) -> Bar {
        let said = |bytes| amount(bytes, &language());
        let (have, size) = (speech.have + rest.have, speech.size + rest.size);
        let until = if can_listen { size - have } else { speech.size - speech.have };
        // With all of speech here it is being unpacked, which takes a moment.
        let time = time_left(if until == 0 { Some(1) } else { self.pace.minutes(until) });
        let right = if stopped { t("stopped") } else if can_listen || time.is_empty() { time } else { fill("You can start in {time}", &[("time", &time)]) };
        Bar { share: if size == 0 { 1.0 } else { have as f32 / size as f32 }, left: fill("{have} of {size}", &[("have", &said(have)), ("size", &said(size))]), right }
    }

    fn models(&self, is: Now, known: bool, can_listen: bool, stopped: bool, speech: Part, rest: Part) -> Item {
        let title = t("One download");
        let said = |bytes| amount(bytes, &language());
        if can_listen && rest.here { return Item { state: "done", title, ..Item::default() } }
        if engine::fetch_models(&self.data.join("models")).is_none() {
            if can_listen { return Item { state: "done", title, ..Item::default() } }
            return Item { state: "stopped", title, text: t("This copy of Elg is incomplete. Install it again from elg.michelli.no."), ..Item::default() }
        }
        let download = |label| vec![Button { act: "download", label, main: true, on: true }];
        if !is.downloading && !stopped {
            let size = said(speech.size + rest.size - speech.have - rest.have);
            let text = t("You can start a meeting before it's finished.");
            // What there is to fetch follows from what is spoken.
            let ready = is.folder.is_some() && known;
            return Item { state: if ready { "now" } else { "later" }, title, text, buttons: if ready { download(fill("Download {size}", &[("size", &size)])) } else { vec![] }, ..Item::default() }
        }
        let have = speech.have + rest.have;
        let bars = vec![self.progress(can_listen, stopped, speech, rest)];
        if stopped {
            let text = stopped_said(&std::fs::read_to_string(log(&self.data)).unwrap_or_default(), have, is.tended);
            let mut buttons = download(t("Resume the download"));
            buttons.push(Button { act: "why", label: t("What went wrong?"), main: false, on: true });
            return Item { state: "stopped", title, text, bars, buttons, ..Item::default() }
        }
        let text = if can_listen { t("A meeting you hold now gets its notes when this is finished.") } else { String::new() };
        Item { state: "now", title, text, bars, ..Item::default() }
    }
}

fn folder(is: Now) -> Item {
    let title = t("A home for your notes");
    match is.folder {
        Some(folder) => Item { state: "done", title, text: short(folder, home().as_deref()), ..Item::default() },
        None => Item { state: "now", title, text: t("If you use Obsidian, choose your vault."), buttons: vec![
            Button { act: "documents", label: fill("Use {folder}", &[("folder", &short(is.offered, home().as_deref()))]), main: true, on: true },
            Button { act: "choose", label: t("Choose a folder…"), main: false, on: true },
        ], ..Item::default() },
    }
}

fn sound(now: Instant, is: Now, can_listen: bool, tried: &Try) -> Item {
    let title = t("A quick sound check");
    let button = |label, main| Button { act: "listen", label, main, on: true };
    let another = || Button { act: "microphone", label: t("Another microphone…"), main: false, on: true };
    let item = |state, text, buttons| Item { state, title: title.clone(), text, buttons, ..Item::default() };
    if is.folder.is_none() { return item("later", t("Say a few words, and see them written down."), vec![]) }
    if tried.on() {
        let silent = tried.since.is_some_and(|s| now.duration_since(s) >= QUIET) && !tried.spoke();
        let text = if !tried.saying.is_empty() { fill("“{words}…”", &[("words", &tried.saying)]) }
            else if silent { t("It's very quiet. Is this the right microphone?") }
            else if can_listen { t("I'm listening. Say a few words.") }
            else if tried.spoke() { t("I can hear you.") }
            else { t("I'm listening. Say a few words.") };
        // The meter is always as wide, so nothing moves when it fills.
        let levels = std::iter::repeat_n(0.0, METER - tried.levels.len()).chain(tried.levels.iter().copied()).collect();
        let mut buttons = vec![Button { act: "quiet", label: t("That's enough"), main: false, on: true }];
        if silent { buttons.push(another()) }
        return Item { levels: Some(levels), ..item(if tried.spoke() { "done" } else { "now" }, text, buttons) }
    }
    if !tried.heard.is_empty() { return item("done", fill("I heard: “{words}”", &[("words", &tried.heard)]), vec![button(t("Try again"), false), another()]) }
    if tried.failed { return item("stopped", t("I can't open a microphone. Plug one in, or allow Elg to use it in the computer's privacy settings."), vec![button(t("Try again"), true), another()]) }
    // Without the models it can only be loud or quiet.
    if tried.spoke() && !can_listen { return item("done", t("I can hear you."), vec![button(t("Try again"), false)]) }
    if tried.spoke() { return item("done", t("I can hear you. Now say a few words, and see them written down."), vec![button(t("Try it"), true)]) }
    if tried.which > 0 { return item("now", t("I didn't hear anything. Is it the right microphone?"), vec![button(t("Try again"), true), another()]) }
    item("now", if can_listen { t("Say a few words, and see them written down.") } else { t("Check that I can hear you.") }, vec![button(t("Try the microphone"), can_listen)])
}

fn home() -> Option<PathBuf> { std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).filter(|h| !h.is_empty()).map(PathBuf::from) }

/// A folder as people know it: "Documents/Elg", without the way to their home.
fn short(folder: &Path, home: Option<&Path>) -> String {
    home.and_then(|h| folder.strip_prefix(h).ok()).filter(|p| p.components().next().is_some()).unwrap_or(folder).display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn models(data: &Path, files: &[(&str, usize)]) {
        for (file, size) in files {
            let path = data.join("models").join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, vec![0; *size]).unwrap();
        }
    }
    const SPEECH: &[(&str, usize)] = &[("silero_vad.onnx", 1), ("speaker.onnx", 1), ("lang-id/lang-id.onnx", 1),
        ("sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/tokens.txt", 1), ("sherpa-onnx-whisper-tiny/tiny-tokens.txt", 1), ("nb-whisper-small/nb-whisper-small-tokens.txt", 1)];
    fn speech_size() -> u64 { 643_854 + 29_281_675 + 86_065_823 + 488_251_891 + 116_204_861 + 375_472_212 }
    fn acts(item: &Item) -> Vec<&str> { item.buttons.iter().map(|b| b.act).collect() }

    #[test]
    fn one_button_is_filled_at_a_time() {
        let filled = |v: &View| v.items.iter().flat_map(|i| &i.buttons).chain(&v.buttons).filter(|b| b.main).map(|b| b.act).collect::<Vec<_>>();
        let t = tempfile::tempdir().unwrap();
        // Nothing is chosen yet: the folder comes first, and the download waits its turn.
        assert_eq!(filled(&page(&mut Welcome::new(t.path(), None, vec![]), None, false)), ["documents"]);
        // A meeting can be started: that is the one, whatever is still open above it.
        assert_eq!(filled(&page(&mut Welcome::new(t.path(), Some("engine --x".into()), vec![]), Some(Path::new("/v")), false)), ["start"]);
    }

    #[test]
    fn the_page_comes_back_until_it_is_left_and_never_to_somebody_who_has_a_folder() {
        let t = tempfile::tempdir().unwrap();
        assert!(!first_run(t.path(), true), "somebody who used Elg before");
        assert!(first_run(t.path(), false));
        assert!(first_run(t.path(), true), "a folder was chosen, and Elg closed before the end");
        done(t.path());
        assert!(!first_run(t.path(), true));
    }

    #[test]
    fn the_download_is_counted_in_two_parts_with_what_is_half_way() {
        let t = tempfile::tempdir().unwrap();
        let (speech, rest) = parts(t.path());
        assert_eq!((speech.have, speech.size, speech.here), (0, speech_size(), false));
        assert!(rest.size >= 574_277_182 && !rest.here);
        models(t.path(), &[("silero_vad.onnx", 1), ("sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2.part", 5000), ("meaning-1/talk.onnx.part", 70)]);
        let (speech, rest) = parts(t.path());
        // One in place counts as all of it, whatever its size on the disk is.
        assert_eq!((speech.have, rest.have), (643_854 + 5000, 70));
        models(t.path(), SPEECH);
        let (speech, _) = parts(t.path());
        assert_eq!((speech.have, speech.here), (speech.size, true));
    }

    #[test]
    fn every_model_has_its_downloads() {
        let t = tempfile::tempdir().unwrap();
        for model in admin::models(t.path()) { assert!(DOWNLOADS.iter().any(|(file, _)| *file == model.file), "{}", model.file) }
        for file in LATER { assert!(DOWNLOADS.iter().any(|(f, _)| f == file)) }
    }

    #[test]
    fn why_it_stopped_is_said_in_plain_words() {
        assert_eq!(why("curl: (6) Could not resolve host: github.com\nx: the download stopped"), "This computer seems to be offline.");
        assert_eq!(why("wget: unable to resolve host address \u{2018}github.com\u{2019}\nwget: (4)"), "This computer seems to be offline.");
        assert_eq!(why("curl: (7) Failed to connect to github.com port 443 after 21 ms"), "I couldn't reach the website.");
        assert_eq!(why("curl: (28) Operation too slow. Less than 1000 bytes/sec transferred the last 60 seconds"), "The connection was lost.");
        assert_eq!(why("Read error at byte 1000/5000 (Connection timed out).\nwget: (4)"), "The connection was lost.");
        assert_eq!(why("failed: Connection refused.\nwget: (4)"), "I couldn't reach the website.");
        let unsafe_line = "I couldn't make a safe connection. On a company network, ask whoever runs it to let Elg through.";
        assert_eq!(why("curl: (60) SSL certificate problem: unable to get local issuer certificate"), unsafe_line);
        assert_eq!(why("ERROR: The certificate of \u{2018}github.com\u{2019} is not trusted.\nwget: (5)"), unsafe_line);
        assert_eq!(why("curl: (22) The requested URL returned error: 403"), "The website refused the download.");
        assert_eq!(why("curl: (22) The requested URL returned error: 404"), "The files have moved. Update Elg to get them.");
        assert_eq!(why("https://x/y:\n2026-12-25 11:00:00 ERROR 404: Not Found.\nwget: (8)"), "The files have moved. Update Elg to get them.");
        assert_eq!(why("2026-12-25 11:00:00 ERROR 429: Too Many Requests.\nwget: (8)"), "The website can't send it just now.");
        assert_eq!(why("curl: (22) The requested URL returned error: 404\ncurl: (6) Could not resolve host"), "This computer seems to be offline.", "the last try counts");
        assert_eq!(why("Cannot write to \u{2018}x.part\u{2019} (No space left on device).\nwget: (3)"), "The disk is full.");
        assert_eq!(why("mkdir: cannot create directory \u{2018}/x\u{2019}: Permission denied"), "Elg isn't allowed to save the download.");
        assert_eq!(why("nothing to download with: this computer has neither curl nor wget"), "This computer has nothing to download with.");
        assert_eq!(why("nothing to unpack with: this computer has no bzip2"), "This computer has nothing to unpack the download with.");
        assert_eq!(why("curl: (6) Could not resolve host\ncurl: (23) Failure writing output"), "The disk is full.");
        assert_eq!(why("tar: write error: No space left on device"), "The disk is full.");
        assert_eq!(why("meaning-1/talk.onnx: wrong checksum"), "A file arrived damaged, so I threw it away.");
        assert_eq!(why("curl: (22) The requested URL returned error: 503"), "The website can't send it just now.");
        assert_eq!(why(""), "", "that it stopped is said already");
        assert_eq!(details("curl: (6) No host\n\ncurl: (6) No host\nx: the download stopped\n"), "curl: (6) No host\nx: the download stopped");
    }

    #[test]
    fn a_download_that_stopped_says_why_what_is_kept_and_that_elg_tries_again() {
        assert_eq!(stopped_said("tar: write error: No space left on device", 0, false), "The download stopped. The disk is full.");
        assert_eq!(stopped_said("", 0, false), "The download stopped.");
        assert_eq!(stopped_said("", 2_000_000_000, false), "The download stopped. You keep the 2.0 GB you already have.");
        assert_eq!(stopped_said("curl: (56) Recv failure", 2_000_000_000, true), "The download stopped. The connection was lost. You keep the 2.0 GB you already have. I'll try again in a few minutes.");
    }

    #[test]
    fn where_a_program_is_missing_one_sentence_says_what_to_type_and_that_elg_carries_on() {
        let (no_curl, curl) = ("nothing to download with: this computer has neither curl nor wget.", || Some("sudo apt install curl".to_string()));
        // Trying again helps only once the program is there; and the command comes last, where nothing that follows can be taken for a part of it.
        assert_eq!(stopped_with(no_curl, 0, true, curl()), "The download stopped. This computer has nothing to download with. I'll carry on once you've typed this in a terminal: sudo apt install curl");
        assert_eq!(stopped_with("nothing to unpack with: this computer has no bzip2.", 2_000_000_000, true, Some("sudo dnf install bzip2".into())),
            "The download stopped. This computer has nothing to unpack the download with. You keep the 2.0 GB you already have. I'll carry on once you've typed this in a terminal: sudo dnf install bzip2");
        // Where nothing tries again, and on a system whose command Elg does not know.
        assert_eq!(stopped_with(no_curl, 0, false, curl()), "The download stopped. This computer has nothing to download with. Type this in a terminal: sudo apt install curl");
        assert_eq!(stopped_with(no_curl, 0, true, None), "The download stopped. This computer has nothing to download with. I'll try again in a few minutes.");
    }

    #[test]
    fn at_home_a_download_that_stopped_leaves_what_is_kept_to_the_button_beside_it() {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join("models/writer-gemma4")).unwrap();
        std::fs::write(t.path().join("models/writer-gemma4/gemma-4-E2B-it-Q4_K_M.gguf.part"), vec![0; 2_000_000]).unwrap();
        std::fs::write(log(t.path()), "curl: (56) Recv failure").unwrap();
        assert_eq!(stopped(t.path(), true), "The download stopped. The connection was lost. I'll try again in a few minutes.");
        // Something to type is said by itself there, so that a narrow window shows the command whole.
        std::fs::write(log(t.path()), "nothing to download with: this computer has neither curl nor wget.").unwrap();
        let typed = tools::to_type(tools::CURL).map(|typed| format!(" {typed}")).unwrap_or_default();
        assert_eq!(stopped(t.path(), true), format!("This computer has nothing to download with.{typed}"));
    }

    #[test]
    fn at_home_the_download_says_how_much_of_how_much_and_about_how_long() {
        let (mut d, now) = (Download::default(), Instant::now());
        d.parts = (Part { have: 723_000_000, size: 1_000_000_000, here: false }, Part { have: 0, size: 3_500_000_000, here: false });
        assert_eq!(d.said(), "Downloading\u{2026} 723 MB of 4.5 GB");
        // Ten megabytes a second.
        d.pace.saw(now, 623_000_000);
        d.pace.saw(now + Duration::from_secs(10), 723_000_000);
        assert_eq!(d.said(), "Downloading\u{2026} 723 MB of 4.5 GB \u{b7} about 7 min");
    }

    #[cfg(unix)]
    fn fetching(data: &Path, script: &str) -> Download {
        std::fs::write(data.join("fetch.sh"), script).unwrap();
        Download { script: |models| { let mut c = Command::new("sh"); c.arg(models.parent()?.join("fetch.sh")); Some(c) }, ..Download::default() }
    }
    #[cfg(unix)]
    fn runs(data: &Path) -> Vec<String> { std::fs::read_to_string(data.join("runs")).unwrap_or_default().lines().map(str::to_string).collect() }
    #[cfg(unix)]
    fn wait_for(mut what: impl FnMut() -> bool) {
        for _ in 0..400 { if what() { return } std::thread::sleep(Duration::from_millis(25)) }
        panic!("it never came")
    }

    #[cfg(unix)]
    #[test]
    fn a_download_that_stopped_is_taken_up_again_by_itself() {
        let t = tempfile::tempdir().unwrap();
        let (data, start) = (t.path(), Instant::now());
        let mut d = fetching(data, "echo run >> \"$(dirname \"$0\")/runs\"; exit 1");
        assert_eq!(d.look(data, start, false), Came::Nothing, "nobody asked for it");
        d.start(data).unwrap();
        assert!(d.running() && wanted(data));
        wait_for(|| d.look(data, start, false) == Came::Stopped);
        assert!(!d.running() && wanted(data), "one that failed is still wanted");
        assert!(d.asked(), "the user is told when the run they started stops");
        assert_eq!(d.look(data, start + AGAIN - Duration::from_secs(1), false), Came::Nothing);
        assert_eq!(d.look(data, start + AGAIN, false), Came::Going, "after a few minutes");
        wait_for(|| d.look(data, start + AGAIN, false) == Came::Stopped);
        assert!(!d.asked() && runs(data).len() == 2, "and not when a try Elg made by itself does");
        // Somebody who wants it no longer is left alone.
        std::fs::remove_file(wish(data)).unwrap();
        assert_eq!(d.look(data, start + AGAIN * 3, false), Came::Nothing);
        assert_eq!(runs(data).len(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn a_download_that_finished_is_wanted_no_longer() {
        let t = tempfile::tempdir().unwrap();
        let (data, start) = (t.path(), Instant::now());
        let mut d = fetching(data, "exit 0");
        d.start(data).unwrap();
        wait_for(|| d.look(data, start, false) == Came::Finished);
        assert!(!wanted(data));
        assert_eq!(d.look(data, start + AGAIN, false), Came::Nothing);
    }

    #[cfg(unix)]
    #[test]
    fn while_a_meeting_listens_the_download_takes_a_third_of_the_line() {
        let t = tempfile::tempdir().unwrap();
        let (data, start) = (t.path(), Instant::now());
        let mut d = fetching(data, "echo \"${ELG_EASY:-all}\" >> \"$(dirname \"$0\")/runs\"; exec sleep 60");
        d.start(data).unwrap();
        wait_for(|| runs(data).len() == 1);
        models(data, &[("meaning-1/talk.onnx.part", 3_000_000)]);
        assert_eq!(d.look(data, start, true), Came::Going);
        assert_eq!(runs(data), ["all"], "how fast it goes cannot be told yet");
        // Nine megabytes in ten seconds.
        models(data, &[("meaning-1/talk.onnx.part", 12_000_000)]);
        assert_eq!(d.look(data, start + Duration::from_secs(10), true), Came::Going);
        wait_for(|| runs(data).len() == 2);
        // The meeting is over: all of the line again.
        assert_eq!(d.look(data, start + Duration::from_secs(20), false), Came::Going);
        wait_for(|| runs(data).len() == 3);
        assert_eq!(runs(data), ["all", "300000", "all"]);
        assert!(d.halt() && !d.running());
    }

    #[test]
    fn where_the_app_tends_the_download_the_page_says_that_the_call_keeps_its_room() {
        let t = tempfile::tempdir().unwrap();
        let mut w = Welcome::new(t.path(), None, vec![]);
        models(t.path(), SPEECH);
        let mut lead = |tended| { w.parts = None; w.view(Instant::now(), Now { folder: Some(Path::new("/v")), offered: Path::new("/docs/Elg"), downloading: true, tended }).lead };
        assert_eq!(lead(false), "You can hold a meeting now. The rest downloads while you talk.");
        // Only where Elg can hold the download back is the room on the line promised.
        assert_eq!(lead(true), if Download::EASES { "You can hold a meeting now. The rest downloads while you talk, and leaves room on the line for the call." } else { "You can hold a meeting now. The rest downloads while you talk." });
    }

    #[test]
    fn the_time_left_is_told_from_the_last_while() {
        let (mut pace, start) = (Pace::default(), Instant::now());
        pace.saw(start, 0);
        pace.saw(start + Duration::from_secs(2), 2_000_000);
        assert_eq!(pace.minutes(60_000_000), None, "too early to tell");
        pace.saw(start + Duration::from_secs(10), 10_000_000);
        assert_eq!(pace.minutes(60_000_000), Some(1));
        assert_eq!(pace.minutes(61_000_000), Some(2));
        // Ten times slower from here on: soon only that counts.
        for s in 11..=40 { pace.saw(start + Duration::from_secs(s), 10_000_000 + (s - 10) * 100_000) }
        assert_eq!(pace.minutes(60_000_000), Some(10));
        for s in 41..=70 { pace.saw(start + Duration::from_secs(s), 13_000_000) }
        assert_eq!(pace.minutes(1), None, "nothing comes");
        assert_eq!((time_left(Some(1)), time_left(Some(14)), time_left(Some(100))), ("about a minute".into(), "about 14 min".into(), "about 2 hours".into()));
    }

    #[test]
    fn notes_wait_only_for_a_model_that_is_on_its_way() {
        let t = tempfile::tempdir().unwrap();
        let (one, two) = (Path::new("/v/One.md"), Path::new("/v/Two.md"));
        assert!(!waits(t.path(), one, writer::NO_MODEL), "nobody asked for it");
        std::fs::write(wish(t.path()), "").unwrap();
        assert!(!waits(t.path(), one, "I didn't hear anything in this meeting. Is the right microphone chosen in Settings?"));
        assert!(waits(t.path(), one, writer::NO_MODEL) && waits(t.path(), two, writer::NO_MODEL) && waits(t.path(), one, writer::NO_MODEL));
        assert_eq!(waiting(t.path()), [one, two]);
        assert!(can_be_written(t.path()).is_empty(), "it is not here yet");
        waited(t.path(), one);
        assert_eq!(waiting(t.path()), [two]);
        waited(t.path(), two);
        assert!(!waiting_file(t.path()).exists());
    }

    fn page(w: &mut Welcome, folder: Option<&Path>, downloading: bool) -> View {
        w.parts = None;
        w.view(Instant::now(), Now { folder, offered: Path::new("/docs/Elg"), downloading, tended: false })
    }

    #[test]
    fn a_meeting_starts_once_there_is_a_folder_and_speech() {
        let t = tempfile::tempdir().unwrap();
        let mut w = Welcome::new(t.path(), None, vec![]);
        let v = page(&mut w, None, false);
        assert_eq!(v.items.iter().map(|i| i.state).collect::<Vec<_>>()[0], "now");
        assert_eq!(acts(&v.items[0]), ["documents", "choose"]);
        assert_eq!(v.items[0].buttons[0].label, "Use /docs/Elg");
        // The microphone is not offered before it is its turn.
        assert!(acts(&v.items[3]).is_empty() && !v.can_start);
        models(t.path(), SPEECH);
        assert!(!page(&mut w, None, true).can_start, "no folder yet");
        let v = page(&mut w, Some(Path::new("/v")), true);
        assert!(v.can_start && v.buttons[0].act == "start" && v.buttons[0].on);
        assert_eq!(v.items[0].text, "/v");
    }

    fn hear(t: &tempfile::TempDir, computer: &[&str]) -> Welcome { first_run(t.path(), false); Welcome::new(t.path(), None, computer.iter().map(|c| c.to_string()).collect()) }
    fn labels(item: &Item) -> Vec<&str> { item.buttons.iter().map(|b| b.label.as_str()).collect() }
    fn norwegian(data: &Path) -> bool { admin::models(data).iter().any(|m| m.name == "Norwegian speech" && m.needed) }

    /// A newcomer in Norway presses the first button each time, and can be heard.
    #[test]
    fn a_newcomer_in_norway_gets_norwegian_speech() {
        let t = tempfile::tempdir().unwrap();
        let mut w = hear(&t, &["en_US.UTF-8", "nb_NO.UTF-8"]);
        assert_eq!(page(&mut w, None, false).items[1].state, "later", "the folder first");
        let v = page(&mut w, Some(Path::new("/v")), false);
        assert_eq!((v.items[1].state, labels(&v.items[1])), ("now", vec!["Norwegian and English", "English", "Something else"]));
        assert!(v.items[1].buttons[0].main && !v.items[1].buttons[1].main);
        w.speak(v.items[1].buttons[0].act).unwrap();
        let v = page(&mut w, Some(Path::new("/v")), false);
        assert_eq!((v.items[1].state, v.items[1].text.as_str()), ("done", "Norwegian and English"));
        assert_eq!(Transcriber::load(t.path()).languages, ["no", "en"]);
        assert!(norwegian(t.path()));
        // Speech is not here before Norwegian is.
        models(t.path(), &SPEECH[..SPEECH.len() - 1]);
        assert!(!page(&mut w, Some(Path::new("/v")), true).can_start);
        models(t.path(), SPEECH);
        assert!(page(&mut w, Some(Path::new("/v")), true).can_start);
    }

    #[test]
    fn elsewhere_english_is_the_first_answer_and_norwegian_is_not_fetched_for_it() {
        let t = tempfile::tempdir().unwrap();
        let mut w = hear(&t, &["en_GB.UTF-8"]);
        assert_eq!(labels(&page(&mut w, Some(Path::new("/v")), false).items[1]), ["English", "Norwegian and English", "Something else"]);
        w.speak("speak_english").unwrap();
        assert!(!norwegian(t.path()));
        // They think again, and mix them after all.
        assert_eq!(acts(&page(&mut w, Some(Path::new("/v")), false).items[1]), ["speak_again"]);
        w.speak("speak_again").unwrap();
        assert_eq!(page(&mut w, Some(Path::new("/v")), false).items[1].state, "now");
        w.speak("speak_both").unwrap();
        assert!(norwegian(t.path()));
        let mut w = hear(&t, &["de-DE"]);
        assert!(w.speak("speak_again").is_ok());
        assert_eq!(labels(&page(&mut w, Some(Path::new("/v")), false).items[1])[0], "German and English");
    }

    /// One bar for the whole download, and the wait that counts beside it.
    #[test]
    fn the_download_is_one_bar_that_says_when_a_meeting_can_start() {
        let t = tempfile::tempdir().unwrap();
        let mut w = Welcome::new(t.path(), None, vec![]);
        let part = |have, here| Part { have, size: 1_000_000_000, here };
        let now = Instant::now();
        // A hundred megabytes a minute.
        w.pace.saw(now, 0);
        w.pace.saw(now + Duration::from_secs(12), 20_000_000);
        let bar = w.progress(false, false, part(100_000_000, false), part(0, false));
        assert_eq!((bar.share, bar.left.as_str(), bar.right.as_str()), (0.05, "100 MB of 2.0 GB", "You can start in about 9 min"));
        assert_eq!(w.progress(false, false, part(1_000_000_000, false), part(0, false)).right, "You can start in about a minute", "it is being unpacked");
        assert_eq!(w.progress(true, false, part(1_000_000_000, true), part(500_000_000, false)).right, "about 5 min");
        assert_eq!(w.progress(false, true, part(100_000_000, false), part(0, false)).right, "stopped");
    }

    #[test]
    fn any_language_is_an_answer_and_norwegian_is_one_of_them() {
        let t = tempfile::tempdir().unwrap();
        let mut w = hear(&t, &["en_GB.UTF-8"]);
        w.speak("speak_any").unwrap();
        // Also after Elg was closed and opened.
        let mut w = hear(&t, &["en_GB.UTF-8"]);
        let v = page(&mut w, Some(Path::new("/v")), false);
        assert_eq!((v.items[1].state, v.items[1].text.as_str()), ("done", "Any language"));
        assert!(norwegian(t.path()));
        // Once the download is asked for there is no way back here: Settings has it.
        std::fs::write(wish(t.path()), "").unwrap();
        assert!(acts(&page(&mut w, Some(Path::new("/v")), true).items[1]).is_empty());
    }

    #[test]
    fn an_engine_of_the_users_own_needs_no_download() {
        let t = tempfile::tempdir().unwrap();
        assert!(page(&mut Welcome::new(t.path(), Some("engine --x".into()), vec![]), Some(Path::new("/v")), false).can_start);
    }

    #[test]
    fn typing_without_listening_is_offered_only_when_there_is_no_speech_to_come() {
        // The tests' own program has no download beside it: like a copy of Elg that came without.
        let t = tempfile::tempdir().unwrap();
        let mut w = Welcome::new(t.path(), None, vec![]);
        let v = page(&mut w, Some(Path::new("/v")), false);
        assert_eq!(v.buttons.iter().map(|b| b.act).collect::<Vec<_>>(), ["type"]);
        assert_eq!(page(&mut w, None, false).buttons[0].act, "start");
        assert!(!page(&mut w, None, false).buttons[0].on);
    }

    #[test]
    fn a_folder_is_told_as_people_know_it() {
        let home = Some(Path::new("/home/kari"));
        assert_eq!(short(Path::new("/home/kari/Documents/Elg"), home), "Documents/Elg");
        assert_eq!(short(Path::new("/data/notes"), home), "/data/notes");
        assert_eq!(short(Path::new("/home/kari"), home), "/home/kari");
    }

    fn level(level: f32) -> EngineEvent { EngineEvent::Level { level } }
    fn mic(text: &str) -> EngineEvent { EngineEvent::Segment { at: 0.0, chan: Channel::Mic, speaker: String::new(), text: text.into(), lang: String::new() } }

    #[test]
    fn a_try_shows_how_loud_it_is_and_then_the_words() {
        let is = Now { folder: Some(Path::new("/v")), offered: Path::new(""), downloading: true, tended: false };
        let (start, mut tried) = (Instant::now(), Try { which: 1, ..Try::default() });
        tried.since = Some(start);
        for _ in 0..20 { tried.event(level(0.1)) }
        let item = sound(start + QUIET, is, false, &tried);
        assert_eq!((item.state, item.levels.as_ref().unwrap().len()), ("now", METER));
        assert!(item.text.contains("very quiet") && acts(&item).contains(&"microphone"));
        for _ in 0..SPOKE { tried.event(level(0.6)) }
        assert_eq!(sound(start, is, false, &tried).state, "done");
        tried.event(EngineEvent::Saying { chan: Channel::Mic, at: 0.0, speaker: String::new(), text: "Hello".into() });
        assert_eq!(sound(start, is, true, &tried).text, "“Hello…”");
        tried.event(mic("Hello Elg."));
        tried.since = None;
        assert_eq!(sound(start, is, true, &tried).text, "I heard: “Hello Elg.”");
    }

    #[cfg(unix)]
    fn engine(t: &tempfile::TempDir, script: &str) -> Option<String> {
        use std::os::unix::fs::PermissionsExt;
        let path = t.path().join("engine.sh");
        std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        Some(path.display().to_string())
    }
    #[cfg(unix)]
    fn until(w: &mut Welcome, what: impl Fn(&View) -> bool) -> View {
        for _ in 0..200 {
            let v = page(w, Some(Path::new("/v")), false);
            if what(&v) { return v }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!("it never came: {:?}", page(w, Some(Path::new("/v")), false).items[3])
    }

    #[cfg(unix)]
    #[test]
    fn the_microphone_is_closed_once_the_words_are_heard() {
        let t = tempfile::tempdir().unwrap();
        let said = serde_json::to_string(&mic("Hello there.")).unwrap();
        let mut w = Welcome::new(t.path(), engine(&t, &format!("echo '{said}'; exec sleep 60")), vec![]);
        assert!(w.listening.is_none(), "not before it is asked for");
        w.listen();
        let v = until(&mut w, |v| v.items[3].text.contains("Hello there."));
        assert_eq!((v.items[3].state, v.items[3].levels.is_none()), ("done", true));
        assert!(w.listening.is_none(), "the program that listens has ended");
    }

    #[cfg(unix)]
    #[test]
    fn a_microphone_that_will_not_open_is_said() {
        let t = tempfile::tempdir().unwrap();
        let mut w = Welcome::new(t.path(), engine(&t, "exit 1"), vec![]);
        w.listen();
        let v = until(&mut w, |v| v.items[3].state == "stopped");
        assert!(v.items[3].text.starts_with("I can't open a microphone."));
        assert!(v.can_start, "it stands in nobody's way");
    }

    #[cfg(unix)]
    #[test]
    fn a_try_ends_after_a_minute() {
        let t = tempfile::tempdir().unwrap();
        let mut w = Welcome::new(t.path(), engine(&t, "exec sleep 60"), vec![]);
        w.listen();
        let later = Instant::now() + TRY;
        w.view(later, Now { folder: Some(Path::new("/v")), offered: Path::new(""), downloading: false, tended: false });
        assert!(w.listening.is_none());
        assert!(page(&mut w, Some(Path::new("/v")), false).items[3].text.starts_with("I didn't hear anything."));
    }
}
