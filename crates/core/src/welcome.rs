//! The first time Elg is opened (spec: FirstRun.tla): a folder for the
//! notes, the models that listen and write, and a try of the microphone.
//!
//! What the welcome page says, and what can be pressed on it, is worked out
//! here, so the three apps only draw it.  Also here: the download the page
//! follows, and the meetings whose notes wait for the model that writes them.
use crate::words::{amount, fill, language, t};
use crate::{admin, engine, writer, Channel, EngineEvent, Transcriber};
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

/// The user left the page: it does not come back.
pub fn done(data: &Path) { let _ = std::fs::remove_file(marker(data)); }

// ---- the download ----

fn wish(data: &Path) -> PathBuf { data.join("models-wanted") }
fn log(data: &Path) -> PathBuf { data.join("models-download.log") }

/// The user asked for the models, and they are not all here yet.
pub fn wanted(data: &Path) -> bool { wish(data).exists() }

/// Download the models, or go on where it stopped.  What the script says
/// goes to a file and not to us, so the download survives the app being closed.
pub fn download(data: &Path) -> Result<Child, String> {
    let mut command = engine::fetch_models(&data.join("models")).ok_or_else(|| t("This copy of Elg can't download the models. Install it again from elg.michelli.no."))?;
    let started = std::fs::create_dir_all(data).and_then(|_| std::fs::write(wish(data), "")).and_then(|_| std::fs::File::create(log(data)))
        .and_then(|said| command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(said).spawn());
    started.map_err(|e| fill("The download didn't start. Check the connection and try again. ({e})", &[("e", &e)]))
}

/// The download ended.  One that failed is still wanted.
pub fn downloaded(data: &Path, ok: bool) { if ok { let _ = std::fs::remove_file(wish(data)); } }

/// Why the download stopped, in the user's words, from what the script said last.
fn why(said: &str) -> String {
    let said = said.to_lowercase();
    // The last time curl gave up counts, not an earlier try it got over.
    let curl = said.rmatch_indices("curl: (").next().and_then(|(at, m)| said[at + m.len()..].split(')').next()?.parse::<u32>().ok());
    if said.contains("no space left") || said.contains("not enough space") || matches!(curl, Some(23)) { return t("The disk is full.") }
    if said.contains("wrong checksum") || said.contains("was damaged") { return t("A file arrived damaged, so I threw it away.") }
    match curl {
        Some(22) => t("The website with the models refused the download."),
        Some(_) => t("The connection was lost."),
        None => t("The download program stopped unexpectedly."),
    }
}

/// The last lines the script said, for whoever wants to know.  What it said at every try is said once.
fn details(said: &str) -> String {
    let mut lines: Vec<&str> = said.split(['\n', '\r']).map(str::trim).filter(|l| !l.is_empty()).collect();
    lines.dedup();
    lines[lines.len().saturating_sub(8)..].join("\n")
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
    ("writer-gemma4/gemma-4-E2B-it-Q4_K_M.gguf", &[("writer-gemma4/gemma-4-E2B-it-Q4_K_M.gguf", 3_106_738_272)]),
];

/// The models that are not for speech: they come after it.
const LATER: &[&str] = &["meaning-1/heads.json", "writer-gemma4/gemma-4-E2B-it-Q4_K_M.gguf"];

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
    /// Whole minutes left for `rest` bytes, rounded up; nothing while it can't be told.
    fn minutes(&self, rest: u64) -> Option<u64> {
        let ((from, had), (to, have)) = (self.seen.front()?, self.seen.back()?);
        let (time, came) = (to.duration_since(*from), have - had);
        if time < Self::ENOUGH || came == 0 { return None }
        Some((rest as f64 / (came as f64 / time.as_secs_f64()) / 60.0).ceil() as u64)
    }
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
pub fn waiting_said() -> String { t("The model that writes the notes is still downloading. They're written when it's here.") }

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
}

/// The welcome page while it is open.  The microphone is closed when this is dropped.
pub struct Welcome { data: PathBuf, engine: Option<String>, tried: Arc<Mutex<Try>>, listening: Option<Child>, pace: Pace, parts: Option<(Instant, (Part, Part))> }

impl Drop for Welcome { fn drop(&mut self) { self.hush() } }

impl Welcome {
    /// `engine` is one the user configured in place of the app's own.
    pub fn new(data: &Path, engine: Option<String>) -> Welcome {
        Welcome { data: data.into(), engine, tried: Arc::default(), listening: None, pace: Pace::default(), parts: None }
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
    pub fn view(&mut self, now: Instant, is: Now) -> View {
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
        let items = vec![folder(is), self.models(is, can_listen, stopped, speech, rest), sound(now, is, can_listen, &tried)];
        let start = |on| Button { act: "start", label: t("Start a meeting"), main: true, on };
        let (title, lead, picture, picture_said) = if can_start {
            let lead = if rest.here { t("Everything is here, and everything stays here: nothing you say leaves this computer.") }
                else if is.downloading { t("The speech model is ready, so you can hold a meeting. The rest downloads while you talk.") }
                else { t("The speech model is ready, so you can hold a meeting.") };
            (t("Ready when you are"), lead, "call", t("Elg on a video call, smiling"))
        } else if stopped {
            (t("Our first agenda"), t("One thing needs your help, and then we can go on."), "parcel", t("Elg taking in a parcel at the cabin door while a hare runs off through the snow"))
        } else if is.downloading {
            (t("Our first agenda"), t("Have a coffee, or carry on. This goes on by itself, and picks up where it was if the connection drops."), "parcel", t("Elg taking in a parcel at the cabin door while a hare runs off through the snow"))
        } else {
            (t("Our first agenda"), t("I'm Elg. I listen to your meetings and write the notes, all on this computer. Three things, and we can begin."), "cabin", t("Elg, a moose with headphones, ticking off a paper agenda beside a laptop"))
        };
        // Without speech, only somebody whose download stopped is offered to go on without it.
        let typing = is.folder.is_some() && !can_listen && (stopped || engine::fetch_models(&self.data.join("models")).is_none());
        let (buttons, note) = if can_start { (vec![start(true), Button { act: "look", label: t("Look around first"), main: false, on: true }], String::new()) }
            else if typing { (vec![Button { act: "type", label: t("Take notes without listening"), main: false, on: true }], t("You type, and nothing is transcribed.")) }
            else { (vec![start(false)], t("Ready once the speech model is.")) };
        View { title, lead, picture, picture_said, items, buttons, note, details: if stopped { details(&std::fs::read_to_string(log(&self.data)).unwrap_or_default()) } else { String::new() }, can_start }
    }

    fn models(&self, is: Now, can_listen: bool, stopped: bool, speech: Part, rest: Part) -> Item {
        let title = t("Models for speech and notes");
        let said = |bytes| amount(bytes, &language());
        if can_listen && rest.here { return Item { state: "done", title, text: t("Speech, agenda, and notes: all downloaded."), ..Item::default() } }
        if engine::fetch_models(&self.data.join("models")).is_none() {
            if can_listen { return Item { state: "done", title, text: String::new(), ..Item::default() } }
            return Item { state: "stopped", title, text: t("This copy of Elg can't download the models. Install it again from elg.michelli.no."), ..Item::default() }
        }
        let download = |label| vec![Button { act: "download", label, main: true, on: true }];
        if !is.downloading && !stopped {
            let size = said(speech.size + rest.size - speech.have - rest.have);
            let text = fill("{size}, once. The speech model comes first, so you can hold a meeting long before the rest is here.", &[("size", &size)]);
            return Item { state: if is.folder.is_some() { "now" } else { "later" }, title, text, buttons: if is.folder.is_some() { download(fill("Download {size}", &[("size", &size)])) } else { vec![] }, ..Item::default() }
        }
        // The two parts, each with how far it is and how long it takes.
        let share = |p: Part| if p.size == 0 { 1.0 } else { p.have as f32 / p.size as f32 };
        let mut bars = vec![];
        if !speech.here {
            let right = if stopped { t("stopped") } else if speech.have == speech.size { t("unpacking") } else { time_left(self.pace.minutes(speech.size - speech.have)) };
            bars.push(Bar { share: share(speech), left: fill("Speech: {have} of {size}", &[("have", &said(speech.have)), ("size", &said(speech.size))]), right });
        }
        if !rest.here && !(stopped && !speech.here) {
            let (left, right) = if speech.here { (fill("Agenda and notes: {have} of {size}", &[("have", &said(rest.have)), ("size", &said(rest.size))]), if stopped { t("stopped") } else { time_left(self.pace.minutes(rest.size - rest.have)) }) }
                else { (fill("Agenda and notes: {size}", &[("size", &said(rest.size))]), t("after that")) };
            bars.push(Bar { share: share(rest), left, right });
        }
        if stopped {
            let why = why(&std::fs::read_to_string(log(&self.data)).unwrap_or_default());
            let have = speech.have + rest.have;
            let text = if have < 1_000_000 { fill("The download stopped. {why}", &[("why", &why)]) }
                else { fill("The download stopped. {why} You keep the {have} you already have.", &[("why", &why), ("have", &said(have))]) };
            let mut buttons = download(t("Resume the download"));
            buttons.push(Button { act: "why", label: t("What went wrong?"), main: false, on: true });
            return Item { state: "stopped", title, text, bars, buttons, ..Item::default() }
        }
        let text = if can_listen { t("The models for the agenda and the notes are still downloading. If you hold a meeting now, its notes are written when they arrive.") } else { t("Speech first, then the models that follow the agenda and write the notes.") };
        Item { state: if can_listen { "done" } else { "now" }, title, text, bars, ..Item::default() }
    }
}

fn folder(is: Now) -> Item {
    let title = t("A home for your notes");
    match is.folder {
        Some(folder) => Item { state: "done", title, text: short(folder, home().as_deref()), ..Item::default() },
        None => Item { state: "now", title, text: t("Your notes are plain files in a folder of yours. If you use Obsidian, choose your vault."), buttons: vec![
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
        let text = if !tried.saying.is_empty() { format!("“{}…”", tried.saying) }
            else if silent { t("It's very quiet. Is this the right microphone?") }
            else if can_listen { t("I'm listening. Say a few words.") }
            else if tried.spoke() { t("I can hear you. Your words show here once the speech model has arrived.") }
            else { t("I'm listening. Say something.") };
        // The meter is always as wide, so nothing moves when it fills.
        let levels = std::iter::repeat_n(0.0, METER - tried.levels.len()).chain(tried.levels.iter().copied()).collect();
        let mut buttons = vec![Button { act: "quiet", label: t("That's enough"), main: false, on: true }];
        if silent { buttons.push(another()) }
        return Item { levels: Some(levels), ..item(if tried.spoke() { "done" } else { "now" }, text, buttons) }
    }
    if !tried.heard.is_empty() { return item("done", fill("I heard: “{words}”", &[("words", &tried.heard)]), vec![button(t("Try again"), false), another()]) }
    if tried.failed { return item("stopped", t("I can't open a microphone. Plug one in, or allow Elg to use it in the computer's privacy settings."), vec![button(t("Try again"), true), another()]) }
    // Without the models it can only be loud or quiet.
    if tried.spoke() && !can_listen { return item("done", t("I can hear your microphone."), vec![button(t("Try again"), false)]) }
    if tried.spoke() { return item("done", t("I can hear you. Now say a few words, and see them written down."), vec![button(t("Try it"), true)]) }
    if tried.which > 0 { return item("now", t("I didn't hear anything. Is it the right microphone?"), vec![button(t("Try again"), true), another()]) }
    item("now", if can_listen { t("Say a few words, and see them written down.") } else { t("The microphone opens when you press the button, and closes again afterwards.") }, vec![button(t("Try the microphone"), can_listen)])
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
        ("sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/tokens.txt", 1), ("sherpa-onnx-whisper-tiny/tiny-tokens.txt", 1)];
    fn speech_size() -> u64 { 643_854 + 29_281_675 + 86_065_823 + 488_251_891 + 116_204_861 }
    fn acts(item: &Item) -> Vec<&str> { item.buttons.iter().map(|b| b.act).collect() }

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
        assert_eq!(why("curl: (6) Could not resolve host: github.com\nx: the download stopped"), "The connection was lost.");
        assert_eq!(why("curl: (6) Could not resolve host\ncurl: (23) Failure writing output"), "The disk is full.");
        assert_eq!(why("tar: write error: No space left on device"), "The disk is full.");
        assert_eq!(why("meaning-1/talk.onnx: wrong checksum"), "A file arrived damaged, so I threw it away.");
        assert_eq!(why("curl: (22) The requested URL returned error: 503"), "The website with the models refused the download.");
        assert_eq!(why(""), "The download program stopped unexpectedly.");
        assert_eq!(details("curl: (6) No host\n\ncurl: (6) No host\nx: the download stopped\n"), "curl: (6) No host\nx: the download stopped");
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
        assert!(!waits(t.path(), one, "Nothing was transcribed in this meeting"));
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
        w.view(Instant::now(), Now { folder, offered: Path::new("/docs/Elg"), downloading })
    }

    #[test]
    fn a_meeting_starts_once_there_is_a_folder_and_speech() {
        let t = tempfile::tempdir().unwrap();
        let mut w = Welcome::new(t.path(), None);
        let v = page(&mut w, None, false);
        assert_eq!(v.items.iter().map(|i| i.state).collect::<Vec<_>>()[0], "now");
        assert_eq!(acts(&v.items[0]), ["documents", "choose"]);
        assert_eq!(v.items[0].buttons[0].label, "Use /docs/Elg");
        // The microphone is not offered before it is its turn.
        assert!(acts(&v.items[2]).is_empty() && !v.can_start);
        models(t.path(), SPEECH);
        assert!(!page(&mut w, None, true).can_start, "no folder yet");
        let v = page(&mut w, Some(Path::new("/v")), true);
        assert!(v.can_start && v.buttons[0].act == "start" && v.buttons[0].on);
        assert_eq!(v.items[0].text, "/v");
    }

    #[test]
    fn an_engine_of_the_users_own_needs_no_download() {
        let t = tempfile::tempdir().unwrap();
        assert!(page(&mut Welcome::new(t.path(), Some("engine --x".into())), Some(Path::new("/v")), false).can_start);
    }

    #[test]
    fn typing_without_listening_is_offered_only_when_there_is_no_speech_to_come() {
        // The tests' own program has no download beside it: like a copy of Elg that came without.
        let t = tempfile::tempdir().unwrap();
        let mut w = Welcome::new(t.path(), None);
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
        let is = Now { folder: Some(Path::new("/v")), offered: Path::new(""), downloading: true };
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
        panic!("it never came: {:?}", page(w, Some(Path::new("/v")), false).items[2])
    }

    #[cfg(unix)]
    #[test]
    fn the_microphone_is_closed_once_the_words_are_heard() {
        let t = tempfile::tempdir().unwrap();
        let said = serde_json::to_string(&mic("Hello there.")).unwrap();
        let mut w = Welcome::new(t.path(), engine(&t, &format!("echo '{said}'; exec sleep 60")));
        assert!(w.listening.is_none(), "not before it is asked for");
        w.listen();
        let v = until(&mut w, |v| v.items[2].text.contains("Hello there."));
        assert_eq!((v.items[2].state, v.items[2].levels.is_none()), ("done", true));
        assert!(w.listening.is_none(), "the program that listens has ended");
    }

    #[cfg(unix)]
    #[test]
    fn a_microphone_that_will_not_open_is_said() {
        let t = tempfile::tempdir().unwrap();
        let mut w = Welcome::new(t.path(), engine(&t, "exit 1"));
        w.listen();
        let v = until(&mut w, |v| v.items[2].state == "stopped");
        assert!(v.items[2].text.starts_with("I can't open a microphone."));
        assert!(v.can_start, "it stands in nobody's way");
    }

    #[cfg(unix)]
    #[test]
    fn a_try_ends_after_a_minute() {
        let t = tempfile::tempdir().unwrap();
        let mut w = Welcome::new(t.path(), engine(&t, "exec sleep 60"));
        w.listen();
        let later = Instant::now() + TRY;
        w.view(later, Now { folder: Some(Path::new("/v")), offered: Path::new(""), downloading: false });
        assert!(w.listening.is_none());
        assert!(page(&mut w, Some(Path::new("/v")), false).items[2].text.starts_with("I didn't hear anything."));
    }
}
