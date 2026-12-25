//! The core as a local helper process, for the Mac and Windows apps.
//!
//! The native app starts this program and talks to it over its standard
//! input and output, one JSON object per line.  Nothing listens on a network
//! port.  Every reply, and every change caused by the transcription engine,
//! carries the complete state, so the app only ever draws what it is given.
//!
//!   -> {"id":1,"cmd":"open","data_dir":"...","vault":"...","engine":"path --flag"}
//!   <- {"id":1,"ok":true,"state":{...}}
//!   <- {"event":"changed","state":{...}}            (unasked, after engine output)
//!   <- {"event":"tip","text":"..."}                 (an offer, to show lightly and let go of)
//!   <- {"event":"said","about":"...","text":"..."}  (told once; "about" names which remark it is)
#![recursion_limit = "256"]   // the state is one big json! literal
use elg_core::editing::{Editing, Style};
use elg_core::{asking::Shows, clock, keys, later::{self, Later}, writer::Held, Asked, Checker, EngineEvent, Hit, Kept, Kind, Phase, Store, Verdict, VaultIndex};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{io::{BufRead, BufReader, Write}, path::PathBuf, process::{Child, Stdio}, sync::{mpsc, Arc}, thread, time::{Duration, Instant}};

/// Whether "mod" in a key is Cmd.
const MAC: bool = cfg!(target_os = "macos");
/// Said when "Update now" is asked of a copy that can't install one: no signed release, or a copy a package manager keeps.
const NOT_HERE: &str = "There's no update to install from here. Get it from the website.";

#[derive(Deserialize)]
struct Req {
    #[serde(default)] id: u64,
    cmd: String,
    #[serde(default)] data_dir: String, #[serde(default)] vault: String, #[serde(default)] engine: String,
    #[serde(default)] title: String, #[serde(default)] text: String, #[serde(default)] path: String,
    #[serde(default)] query: String, #[serde(default)] index: usize, #[serde(default)] name: String,
    #[serde(default)] old: String, #[serde(default)] all: bool, #[serde(default)] paths: Vec<String>,
    #[serde(default)] events: Vec<Given>,
    /// With "start" and "follow_up": listen at once, whatever the settings say.
    #[serde(default)] now: bool,
    /// With "watching": whether the transcript is open on screen.  With "set_in_room": everyone is in the room.
    #[serde(default)] on: bool,
    /// A provider's API key, only with "set_writer"; absent leaves the kept one alone.
    #[serde(default)] key: Option<String>,
    /// With "set_notes" and "set_line": the notepad line the cursor is on.  No suggestion lands there.
    #[serde(default)] line: Option<usize>,
    /// With "set_notes": how many of the moments beside items the app had shown ("ticks_made").
    #[serde(default)] seen_ticks: Option<u64>,
    /// With "rename_speaker": the user has said that two voices are one person.
    #[serde(default)] sure: bool,
    /// With "name_speaking" and "who_was_that": when the voice began to talk; without it, whoever is talking now.
    #[serde(default)] since: Option<f32>,
    /// With "edit_key": the two ends of the selection, the cursor's last, in UTF-16 units; "key" is the key.
    #[serde(default)] anchor: usize, #[serde(default)] at: usize,
}

/// A meeting from the system's own calendar, as the app read it: times in seconds since 1970.
#[derive(Deserialize)]
struct Given { title: String, start: i64, end: i64, #[serde(default)] people: Vec<String> }

enum Msg { Line(String), Engine(String), Written(u32, elg_core::writer::Progress), Calendar(Vec<elg_core::calendar::Event>), Checked(Asked, Verdict), EngineEnded(u32), Tick,
    /// The vault as it was read aside, and which reading that was; nothing when it had not changed.
    Indexed(u32, Option<VaultIndex>),
    Control, Eof,
    /// Something to tell the user once, in a message, and which remark it is: see `said`.
    Said(&'static str, String),
    /// The welcome page is to be looked at again.
    Welcome,
    /// The newer version there is, if any (spec 2d).
    Newer(Option<elg_core::update::Newer>),
    /// The update the user asked for, downloaded and shown to be signed, or why not.
    Fetched(Result<PathBuf, String>) }

struct App {
    /// Counts the readings of the vault, so that an older one never takes the place of a newer,
    /// and whether one is under way.
    reading: u32, looking: bool,
    store: Option<Store>, index: Arc<VaultIndex>, engine_cmd: String, engine: Option<Child>,
    tx: mpsc::Sender<Msg>, since: Option<Instant>, base: f32, summary_upto: usize,
    /// Where the app keeps its data, and whether the speech models are "ready", "missing", "downloading" or "failed".
    data_dir: PathBuf, engine_given: bool, models: &'static str,
    /// The download while Elg is open, and what is said of one that stopped, until it goes on.
    download: elg_core::welcome::Download, download_stopped: Option<String>,
    /// The notes being written for a saved meeting, if any.
    writing: Option<elg_core::writer::Job>,
    /// Saved meetings whose notes are written once those are done, in order.
    to_write: std::collections::VecDeque<PathBuf>,
    /// The meeting whose notes could not be written, and why.
    unwritten: Option<(PathBuf, String)>,
    /// What tells whether notes wait, and for what: the meeting that is on, or memory that other programs hold.
    held_by: fn(&std::path::Path, bool) -> Option<Held>,
    /// What asks for the free memory ahead of the notes, as a meeting stops.
    ahead_by: fn(&std::path::Path),
    /// The saved meeting the app read last, and whether it has enough said in it for notes and has none.
    shown: Option<(PathBuf, bool)>,
    /// What each saved note's file held when the app last read or wrote it (spec promise 21).
    known: std::collections::HashMap<PathBuf, String>,
    /// The voices Elg knows by name and the words put right, as the state gives them.
    voices: AsRead, words: AsRead,
    /// How often the engine was started again after falling over, in this meeting.
    restarts: u8,
    /// The welcome page while it is the first thing shown (spec: FirstRun.tla), with what keeps
    /// it moving, the folder it offers, and what the app was last told of it.
    welcome: Option<(elg_core::welcome::Welcome, Arc<()>)>, offered: PathBuf, welcome_told: Value,
    /// Counts the writing jobs, so a late word from a stopped one is not taken for the current one's.
    job: u32,
    /// Today's meetings from the calendar, and how many ticks ago they were read.
    /// The request that last set the notes.  An app takes the notes from here only when this is
    /// its own latest one, so that a reply to an earlier key press never puts older text back.
    notes_from: u64,
    /// Counts the times the notes changed by something other than typing: a loaded note, a
    /// follow-up, a meeting found again at start.  Only then does an app replace what its editor shows.
    notes_rev: u64,
    /// How the notepads answer to keys, as the user chose.
    editing: Editing,
    events: Vec<elg_core::calendar::Event>, events_age: u32,
    /// Today's meetings from the calendar file, and from the system's calendar; `events` is both.
    from_file: Vec<elg_core::calendar::Event>, from_system: Vec<elg_core::calendar::Event>,
    /// The checklist checker, while a meeting is being recorded and one is installed.
    checker: Option<Checker>,
    /// The saved meeting whose questions the key looks into, what it has up there, and the checker
    /// while it is asked: its model is large.
    later: Option<Later>, later_shows: Shows, later_checker: Option<Checker>,
    /// The answers above the bar, as the app was last told of them.
    answers_told: Value,
    /// A newer version of Elg, when there is one, and whether it is being downloaded.
    newer: Option<elg_core::update::Newer>, updating: bool,
    /// The engine was asked to stop and is finishing what it heard: when it last said something, and the
    /// requests that wait for it (save, resume, start).  `engines` tells one engine's end from the next.
    draining: Option<Instant>,
    /// How many seconds of the meeting it had not transcribed when it last said so.
    lag: f32, waiting: Vec<Req>, engine_in: Option<std::process::ChildStdin>, engines: u32,
    /// The transcript is open in the app: the engine reports words while they are being said.
    watching: bool,
}

fn hit(h: &Hit) -> Value {
    let line = elg_core::shown::shown(&h.excerpt);
    let shown: Vec<Value> = line.runs.iter().map(|r| json!({"text": r.text, "bold": r.bold})).collect();
    let (title, beside) = h.listed(elg_core::calendar::now().date_naive());
    json!({"path": h.path, "note": h.note, "title": title, "beside": beside, "link": h.link, "folder": h.folder, "excerpt": h.excerpt, "words": elg_core::shown::words(&h.excerpt), "shown": shown, "done": line.done})
}

/// The vault's index, with the questions and answers from the folder the user chose.
/// The notes as they are now, where `was` is how they were.
fn index_of(was: &VaultIndex, data_dir: &std::path::Path, vault: &std::path::Path) -> VaultIndex {
    was.again(vault, &elg_core::Transcriber::load(data_dir).questions_dir(vault))
}

/// A question from a meeting, as the end screen lists it.  "have" is what
/// the folder holds: "nothing", "open" (no answer yet) or "answer".
fn question(l: &elg_core::questions::Listed) -> Value {
    let (said, said_by) = l.asked.said.as_ref().map_or(("", ""), |s| (s.text.as_str(), s.by.as_str()));
    let have = match &l.entry { None => "nothing", Some(e) if e.answered() => "answer", Some(_) => "open" };
    json!({"question": l.asked.question, "by": l.asked.by, "at": clock(l.asked.at), "said": said, "said_by": said_by,
           "have": have, "entry": l.entry.as_ref().map(|e| &e.path)})
}

/// What is still to do, as the home screen lists it.
fn todo(s: &Store) -> Value {
    let today = elg_core::calendar::now().date_naive();
    json!(s.todo(today).into_iter().map(|t| json!({"key": t.key, "who": t.who, "what": t.what, "mine": t.mine, "done": t.done, "path": t.path, "title": t.title, "beside": t.beside(),
        "day": elg_core::calendar::day_said(&t.date, today)})).collect::<Vec<_>>())
}

/// Something Elg tells the user once.  `about` names the remark, for an app that treats one
/// of them in a way of its own: "unheard" (one side is not heard), "transcribing_here" (the
/// transcription service was not reached), "no_norwegian" (Norwegian is not downloaded),
/// "not_started" (the transcription did not start), "listening_again" and "not_listening"
/// (the engine ended, and was or was not started again), "unkept" (the meeting is not being
/// kept on disk), "calendar" (what came of reading one), "update" (why none was installed),
/// "download_stopped" (why the download stopped) and "ready" (all of the download is here).
fn said(about: &str, text: &str) -> Value { json!({"event": "said", "about": about, "text": text}) }

/// What a file held when it was read last, as the state gives it, with the file's time and length
/// then.  Nothing before it is read, and after Elg changed the file itself.
type AsRead = std::cell::RefCell<Option<(Option<(std::time::SystemTime, u64)>, Value)>>;

/// What `file` holds, by `read`: read again only when the file's time or length has changed since.
fn as_read(last: &AsRead, file: &std::path::Path, read: impl FnOnce() -> Value) -> Value {
    let seen = std::fs::metadata(file).ok().and_then(|f| Some((f.modified().ok()?, f.len())));
    let mut last = last.borrow_mut();
    if let Some((_, held)) = last.as_ref().filter(|(was, _)| *was == seen) { return held.clone() }
    let held = read();
    *last = Some((seen, held.clone()));
    held
}

/// The note of a saved meeting, of which the app may show the transcript.
fn note_of(shown: &std::path::Path) -> PathBuf { elg_core::meeting::note_of(shown).unwrap_or_else(|| shown.into()) }

/// Which side is heard, and each side as it is drawn: its name, its ring ("filled", "whole" or
/// "dotted") and what is said of it on hover and to a screen reader.
fn hears(h: &elg_core::meeting::Hearing) -> Value {
    use elg_core::meeting::Ring;
    let mut hears = json!(h);
    hears["sides"] = h.sides().iter().map(|s| json!({"name": s.name, "says": s.says,
        "ring": match s.ring { Ring::Filled => "filled", Ring::Whole => "whole", Ring::Dotted => "dotted" }})).collect();
    hears
}

fn event(e: &elg_core::calendar::Event) -> Value {
    json!({"title": e.title, "time": elg_core::calendar::times(e), "people": e.people})
}

impl App {
    fn new(tx: mpsc::Sender<Msg>) -> App {
        App { reading: 0, looking: false, store: None, index: Arc::default(), engine_cmd: String::new(), engine: None, tx, since: None, base: 0.0, summary_upto: 0,
              data_dir: PathBuf::new(), engine_given: false, models: "missing", download: Default::default(), download_stopped: None, writing: None, to_write: Default::default(), unwritten: None,
              // A test never asks this computer how much memory it has free: there nothing holds notes unless the test says so.
              held_by: if cfg!(test) { |_, _| None } else { elg_core::writer::held_now }, ahead_by: if cfg!(test) { |_| () } else { elg_core::writer::ahead }, shown: None, known: Default::default(), voices: Default::default(), words: Default::default(), welcome: None, offered: PathBuf::new(), welcome_told: Value::Null, restarts: 0, job: 0, notes_from: 0, notes_rev: 0,
              editing: Editing::default(), events: vec![], events_age: 0, from_file: vec![], from_system: vec![], checker: None, later: None, later_shows: Shows::Nothing, later_checker: None, answers_told: Value::Null, newer: None, updating: false,
              draining: None, lag: 0.0, waiting: vec![], engine_in: None, engines: 0, watching: false }
    }

    /// A line from the transcription engine.  A finished turn goes to the
    /// checker with the open checklist items.  True if it was applied.
    fn on_engine(&mut self, line: &str) -> bool {
        // Asked to stop, and still answering: it is behind, and is waited for.
        if self.draining.is_some() { self.draining = Some(Instant::now()) }
        let Some(s) = self.store.as_mut() else { return false };
        let Some(ev) = EngineEvent::parse(line) else { return false };
        // After the stop the engine is still finishing what it heard: that is part of the meeting.
        if s.meeting.phase == Phase::Idle { return false }
        let (turn, lang) = match &ev { EngineEvent::Segment { text, lang, .. } => (Some(text.clone()), lang.clone()), _ => (None, String::new()) };
        // How far behind the engine is shows only once the meeting is stopped, in minutes.
        if let EngineEvent::Lag { seconds } = ev {
            let shown = self.left();
            self.lag = seconds;
            return self.left() != shown
        }
        if let EngineEvent::FellBack { why } = &ev { let _ = self.tx.send(Msg::Said("transcribing_here", elg_core::engine::fell_back(why))); return false }
        let _ = s.engine_event(ev);
        if let (Some(turn), Some(c)) = (turn, self.checker.as_mut()) {
            let seg = s.meeting.segments.len() - 1;
            c.ask(seg, &s.said_before(seg), &turn, &lang, s.open_items());
        }
        self.answers_moved();
        true
    }

    /// The answers above the bar: the one Open and Link are for, and the
    /// list the user asked for with a key, or that it is being looked for.
    fn answers(&self) -> Value {
        let Some(s) = self.store.as_ref() else { return json!([null, null, null]) };
        let shown = |e: &elg_core::questions::Entry| json!({"question": e.questions[0], "text": e.first_line(), "path": e.path, "link": e.link});
        let list = (s.looking() || s.found().is_some()).then(|| json!({
            "listening": s.looking(), "chosen": s.chosen(),
            "found": s.found().unwrap_or_default().iter().map(|e| json!({"question": e.questions[0], "text": e.first_line()})).collect::<Vec<_>>(),
        }));
        // What is up for a saved meeting is told with its path, and what is up in the open one without.
        let saved = self.later.as_ref().filter(|_| self.later_shows != Shows::Nothing);
        let page = if saved.is_some() { self.later_shows.clone() } else { s.page_shows() };
        let rows: &[elg_core::page::Piece] = if let Shows::Rows(rows) = &page { rows } else { &[] };
        let said = (page != Shows::Nothing).then(|| {
            let mut said = json!({
                "title": page.title(), "due": page == Shows::Ready,
                "rows": rows.iter().map(|p| json!({"text": p.text, "from": p.byline()})).collect::<Vec<_>>(),
            });
            if let Some(l) = saved { said["path"] = json!(l.note()) }
            said
        });
        json!([s.answer_up().map(shown), list, said])
    }

    /// Hand what was just said to the checker once the user asked for answers
    /// to it and it is all written out (spec: Find).  True if what is above
    /// the bar is not what the app was last told: an answer came up or went
    /// away, the list came, or the wait for it ended.
    fn answers_moved(&mut self) -> bool {
        if let Some(s) = self.store.as_mut() {
            if let Some(turns) = s.sought() {
                if !self.checker.as_mut().is_some_and(|c| c.find(&turns)) { s.nothing_found() }
            }
            if let Some((question, pieces)) = s.page_sought() {
                let live = s.meeting.phase == Phase::Recording;
                if !self.checker.as_mut().is_some_and(|c| c.answers(&question, &pieces, live)) { s.page_unsorted() }
            }
            s.page_due();
        }
        self.look_in_saved();
        let now = self.answers();
        std::mem::replace(&mut self.answers_told, now.clone()) != now
    }

    /// Go on with what the key was pressed for in a saved meeting.
    fn look_in_saved(&mut self) {
        let Some(l) = self.later.as_mut() else { (self.later_shows, self.later_checker) = (Shows::Nothing, None); return };
        if let Some((question, pieces)) = l.sought() {
            let tx = self.tx.clone();
            self.later_checker = elg_core::checker::for_answers(&self.data_dir.join("models")).and_then(|c| Checker::start(c, move |a, v| { let _ = tx.send(Msg::Checked(a, v)); }).ok());
            if !self.later_checker.as_mut().is_some_and(|c| c.answers(&question, &pieces, false)) { l.no_checker() }
        }
        self.later_shows = l.shows();
        if self.later_shows != Shows::Writing { self.later_checker = None }
    }

    /// The key, on a line of a saved meeting's note.
    fn press_saved(&mut self, note: PathBuf, text: &str, line: usize) -> Result<(), String> {
        // Read again unless something is up: a name may have been given since.
        if self.later_shows == Shows::Nothing || self.later.as_ref().is_none_or(|l| l.note() != note) { self.later = Later::open(&note) }
        self.later.as_mut().ok_or("This meeting has no transcript")?.press(text, line);
        Ok(())
    }

    /// The lines of a saved note with a question of the user's that is still open, unless they put
    /// those away, or its written notes are on their way.
    fn open_questions(&self, note: &std::path::Path, text: &str) -> Vec<usize> {
        let coming = self.writing.as_ref().is_some_and(|j| j.path == note) || self.to_write.iter().any(|p| p == note);
        if coming || elg_core::meeting::note_of(note).is_some() || !elg_core::meeting::transcript_path(note).exists() || later::is_left(&self.data_dir, note) { return vec![] }
        later::open_questions(text)
    }

    /// Read the vault again, now: what was just written there is to be found at once.
    fn reindex(&mut self) {
        let Some(s) = self.store.as_ref() else { return };
        let fresh = index_of(&self.index, &self.data_dir, s.vault());
        self.reading += 1;
        self.looking = false;
        self.take_index(fresh);
    }
    /// The checker learns which questions have an answer now, and an answer
    /// that is gone goes from the screen too.
    fn take_index(&mut self, fresh: VaultIndex) {
        self.index = Arc::new(fresh);
        if let Some(s) = self.store.as_mut() { s.answers_changed(self.index.questions()) }
        if let Some(c) = self.checker.as_mut() { c.know(self.index.questions()) }
    }
    /// Read the vault again on a thread of its own, when `changed` or something in it is not as
    /// it was.  A large vault takes seconds, and nobody who types waits for it.
    fn read_vault(&mut self, changed: bool) {
        let Some(s) = self.store.as_ref() else { return };
        self.reading += 1;
        self.looking = true;
        let (tx, which, now) = (self.tx.clone(), self.reading, self.index.clone());
        let (data, vault) = (self.data_dir.clone(), s.vault().to_path_buf());
        thread::spawn(move || { let _ = tx.send(Msg::Indexed(which, (changed || now.is_stale()).then(|| index_of(&now, &data, &vault)))); });
    }
    /// See whether another program changed the vault, unless that is being done.
    fn look_at_vault(&mut self) { if !self.looking { self.read_vault(false) } }
    /// The vault has been read.  True if there is something new in it.
    fn indexed(&mut self, which: u32, fresh: Option<VaultIndex>) -> bool {
        if which != self.reading { return false }
        self.looking = false;
        let Some(fresh) = fresh else { return false };
        self.take_index(fresh);
        true
    }

    /// The checker's answer about one turn.  True if the app has something new to show:
    /// changed notes, or the answer to a question that was just asked.
    fn on_checked(&mut self, asked: Asked, verdict: Verdict) -> bool {
        if self.later.as_mut().is_some_and(|l| l.found(&asked, &verdict)) { return self.answers_moved() }
        let Some(s) = self.store.as_mut() else { return false };
        let noted = s.checked(&asked, &verdict).map(|t| !t.is_empty()).unwrap_or(false);
        if noted { self.notes_rev += 1 }
        self.answers_moved() || noted
    }

    fn elapsed(&self) -> f32 { self.base + self.since.map_or(0.0, |t| t.elapsed().as_secs_f32()) }

    /// Take up the keys the user chose for the notepad, if they are others than now.
    fn follow_style(&mut self) {
        let chosen = Style::named(&elg_core::Transcriber::load(&self.data_dir).editor);
        if chosen != self.editing.style() { self.editing = Editing::new(chosen) }
    }

    fn state(&self) -> Value {
        let Some(s) = &self.store else { return json!({"phase": "none"}) };
        let m = &s.meeting;
        let settings = elg_core::Transcriber::load(&self.data_dir);
        let above = self.answers();
        // The folder is looked through once for the list and for everyone in it.
        let library = s.library();
        // About how long the notes being written will take, going by the last time.
        let left = self.writing.as_ref().and_then(|job| job.left());
        let seg = |i: usize| { let x = &m.segments[i]; json!({"index": i, "at": clock(x.at), "speaker": x.speaker, "text": x.text,
            "kind": x.kind.label(), "keep": x.keep, "fixed": x.fixed, "lang": x.lang}) };
        let group = |k: Kind| m.summary(self.summary_upto).into_iter().filter(|&i| m.segments[i].kind == k).map(seg).collect::<Vec<_>>();
        json!({
            "phase": match m.phase { Phase::Idle => "idle", Phase::Ready => "ready", Phase::Recording => "recording", Phase::Stopped => "stopped" },
            "title": m.title, "in_room": m.in_room, "notes": m.notes, "notes_from": self.notes_from, "notes_rev": self.notes_rev, "ticks_made": s.ticks_made(), "loaded_from": m.loaded_from, "elapsed": clock(self.elapsed()),
            "has_engine": !self.engine_cmd.is_empty(),
            "models": if self.models == "downloading" { "downloading" } else if !self.engine_cmd.is_empty() { "ready" } else { self.models },
            "can_get_models": elg_core::engine::fetch_models(&self.data_dir.join("models")).is_some(),
            // True when a download would bring something: speech models, the checklist's, or the one that writes the notes.
            "missing_models": elg_core::engine::fetch_models(&self.data_dir.join("models")).is_some() && self.models != "downloading"
                && elg_core::admin::to_fetch(&self.data_dir, self.engine_given).is_some(),
            // What the button that fetches it says.
            "to_fetch": elg_core::admin::to_fetch(&self.data_dir, self.engine_given),
            "last_remote": s.last_remote().map(|(index, speaker, unnamed)| json!({"index": index, "speaker": speaker, "unnamed": unnamed, "text": s.meeting.segments[index].text})),
            "known_voices": as_read(&self.voices, &elg_core::voices::VoiceBook::path(&self.data_dir), || json!(s.known_voices())),
            // The words the user has put right, each as it was heard and as it should be.
            "words": as_read(&self.words, &self.data_dir.join(elg_core::heard::FILE), || json!(s.words_put_right())),
            // Which side the engine hears: "now", "before" or "not_yet".  Without "call" the call is not listened to.
            // "no_sound": for how many whole minutes you, and the call, have given no sound at all, from one on.
            // "sides": the sides as they are drawn, so that an app decides neither the ring nor the words.
            "hears": (m.phase == Phase::Recording).then(|| hears(&s.hearing())),
            // What is still to do from the last month's meetings, yours first; only for the home screen.
            "todo": if m.phase == Phase::Idle { todo(s) } else { json!([]) },
            "people": s.meeting.people,
            "speaking": s.speaking().map(|(name, now)| json!({"name": name, "now": now, "since": s.speaking_since()})),
            "segments": (0..m.segments.len()).map(seg).collect::<Vec<_>>(),
            // What somebody is in the middle of saying: shown under the transcript, never part of it.
            "saying": s.saying().iter().map(|x| json!({"speaker": x.speaker, "text": x.text})).collect::<Vec<_>>(),
            "summary": {"upto": self.summary_upto, "until": clock(m.segments.get(self.summary_upto.wrapping_sub(1)).map_or(0.0, |s| s.at)),
                        "more": m.segments.len() > self.summary_upto,
                        "points": elg_core::summarize::key_points_upto(m, self.summary_upto).into_iter().map(seg).collect::<Vec<_>>(),
                        "decisions": group(Kind::Decision), "actions": group(Kind::Action), "questions": group(Kind::Question)},
            "library": library.iter().map(|l| json!({"path": l.path, "title": l.title, "date": l.date, "day": elg_core::calendar::day_said(&l.date, elg_core::calendar::now().date_naive()), "people": l.people})).collect::<Vec<_>>(),
            "everyone": elg_core::meeting::everyone_in(&library).iter().map(|(name, n)| json!({"name": name, "meetings": n})).collect::<Vec<_>>(),
            "vault": s.vault(), "vault_notes": self.index.len(),
            // The questions in the folder that nobody has answered yet.
            "open_questions": self.index.open_questions().map(|e| json!({"question": e.questions[0], "path": e.path})).collect::<Vec<_>>(),
            // The answer Open and Link are for: one that came up by itself, or the one chosen in the list.
            // The list the user asked for with a key: its answers, the best first, or that Elg is listening for the question.
            "answer": above[0], "answers": above[1],
            // What the key that adds what was said has up: a list to pick from, a word on the wait, or,
            // when "due", the last thing said: the app then asks for the change with "said_edit".
            "said": above[2],
            "colours": settings.colours,
            // A recording Elg did not stop itself: the meeting came back stopped, and the app says why.
            "cut_off": s.cut_off(),
            // How much of the models is here while they download, as "350 MB".
            "downloaded": (self.models == "downloading").then(|| elg_core::words::amount(elg_core::engine::downloaded(&self.data_dir.join("models")), "en")),
            // While the download runs, what the button that started it says: how much of how much, and about how long.
            "downloading": self.download.running().then(|| self.download.said()),
            // What is said of a download that stopped, for as long as it stands still: why, and what to type where a program is missing.
            "download_stopped": self.download_stopped,
            // The keys a notepad asks about with "edit_key"; with "typing", also every letter, Enter and Backspace.
            "editor": {"wants": self.editing.wanted(MAC), "typing": self.editing.takes_typing(), "mode": self.editing.mode()},
            "calendar": {
                "now": elg_core::calendar::current(&self.events, elg_core::calendar::now()).map(event),
                "next": elg_core::calendar::next(&self.events, elg_core::calendar::now()).map(event) },
            "offer_on_call": settings.offer_on_call, "ask_for_updates": settings.ask_for_updates,
            // A newer version of Elg, as "0.4.0", and where to get it; gone at once when the user turns the asking off.
            "newer": self.newer.as_ref().filter(|_| settings.ask_for_updates).map(|n| &n.version), "download": elg_core::update::DOWNLOAD,
            // Whether "Update now" can install it: signed, and this copy is one the app can replace.
            // While something is in the way, what it waits for, said whole.
            "can_update": self.newer.as_ref().is_some_and(|n| n.signed) && elg_core::update::can_install(),
            "update_waits": self.update_waits(), "updating": self.updating,
            "can_write": elg_core::writer::able(&self.data_dir),
            // A meeting without written notes says why, where the notes would have been.
            "unwritten": self.unwritten.as_ref().map(|(path, why)| json!({"path": path, "why": why})),
            // Saved meetings whose notes are written when the model for it has arrived, and what to say of them.
            "waiting": {"paths": elg_core::welcome::waiting(&self.data_dir), "said": elg_core::welcome::waiting_said()},
            // The end of a stopped meeting is still being transcribed: closing now would lose it.
            "left": self.left(),
            "writing": self.writing.as_ref().map(|j| json!({"path": j.path, "text": j.text, "left": left})),
            // The saved meeting the app read last: what is said above it of its written notes ("" for nothing),
            // whether "Write them now" goes with that, which asks for them with "write_notes", and whether
            // its stop can still be undone, with "resume".
            "saved": self.shown.as_ref().map(|(path, missing)| {
                let (notes, write_now) = self.notes_above(path, *missing, left.clone());
                json!({"path": path, "notes": notes, "write_now": write_now, "can_resume": s.resumable(&note_of(path))})
            }),
        })
    }

    /// Ask whether there is a newer version, aside: at most once a day it goes
    /// to GitHub, and the answer is kept between times.
    fn ask_for_update(&self) {
        let (tx, data) = (self.tx.clone(), self.data_dir.clone());
        thread::spawn(move || { let _ = tx.send(Msg::Newer(elg_core::update::available(&data, elg_core::update::ask))); });
    }

    /// What an update waits for, in words.  It installs only when no meeting is open,
    /// no notes are being written and no models are being fetched (spec 2d).
    fn update_waits(&self) -> Option<&'static str> {
        let meeting = self.writing.is_some() || !self.to_write.is_empty() || self.store.as_ref().is_some_and(|s| s.meeting.phase != Phase::Idle);
        elg_core::update::waits(meeting, self.models == "downloading")
    }

    /// "Update now": download the newer version aside, and check it was signed.
    /// Only a signed release, and only a copy of Elg the app can replace.
    fn update_now(&mut self) -> Result<(), String> {
        let Some(n) = self.newer.clone().filter(|n| n.signed) else { return Err(NOT_HERE.into()) };
        if let Some(why) = self.update_waits() { return Err(why.into()) }
        if !elg_core::update::can_install() { return Err(NOT_HERE.into()) }
        if self.updating { return Ok(()) }
        self.updating = true;
        let (tx, data) = (self.tx.clone(), self.data_dir.clone());
        thread::spawn(move || { let _ = tx.send(Msg::Fetched(elg_core::update::fetch(&data, &n.version))); });
        Ok(())
    }

    /// A new meeting is open: start its clock and the engine, or hold them until it begins.
    fn opened(&mut self, listening: bool) {
        self.base = 0.0;
        self.summary_upto = 0;
        self.since = listening.then(Instant::now);
        self.restarts = 0;
        if listening { self.start_engine(); self.say_no_norwegian() }
    }

    /// Use the engine shipped with the app, once its models are there.
    fn find_engine(&mut self) {
        if self.engine_given { return }
        self.engine_cmd = elg_core::engine::bundled(&self.data_dir.join("models"), &elg_core::Transcriber::load(&self.data_dir)).unwrap_or_default();
    }

    /// Download what Elg needs (the user asked), or go on where it stopped; how it goes is in the state.
    fn get_models(&mut self) -> Result<(), String> {
        if self.download.running() { return Ok(()) }
        self.download.start(&self.data_dir)?;
        (self.models, self.download_stopped) = ("downloading", None);
        Ok(())
    }

    /// The download, looked at once a second: one that stopped is taken up again by itself, and while
    /// a meeting listens it leaves the call most of the line.  True when the app has something new to
    /// draw, and with it what there is to tell the user once.
    fn follow_download(&mut self, now: Instant) -> (bool, Option<Value>) {
        use elg_core::welcome::Came;
        let was = self.download.running();
        let listening = self.store.as_ref().is_some_and(|s| s.meeting.phase == Phase::Recording);
        match self.download.look(&self.data_dir, now, listening) {
            Came::Nothing => (false, None),
            Came::Going => {
                // Elg took it up again by itself: what was said of the stop holds no longer.
                if !was { (self.models, self.download_stopped) = ("downloading", None) }
                // Speech comes first, and is used as soon as it is here (spec promise 27).
                let speech = self.engine_cmd.is_empty() && self.download.speech_here() && { self.models_changed(); !self.engine_cmd.is_empty() };
                (speech || !was, None)
            }
            came => {
                self.models = if came == Came::Finished { "ready" } else { "failed" };
                self.models_changed();
                self.write_waiting();
                // A stop is said once, and stays until the download goes on: the tries Elg makes by itself
                // afterwards are made quietly.  While the welcome page is up, its own line says both.
                let told = self.welcome.is_none() && (came == Came::Finished || self.download.asked());
                self.download_stopped = (told && came == Came::Stopped).then(|| elg_core::welcome::stopped(&self.data_dir, true));
                (true, told.then(|| match &self.download_stopped { Some(why) => said("download_stopped", why), None => said("ready", "Elg is ready.") }))
            }
        }
    }
    /// Look for the engine again.  A meeting already open is listened to, and its agenda followed, from here on.
    fn models_changed(&mut self) {
        self.find_engine();
        if self.store.as_ref().is_none_or(|s| s.meeting.phase != Phase::Recording) || self.engine_cmd.is_empty() { return }
        if self.engine.is_none() { self.start_engine() } else if self.checker.is_none() { self.start_checker() }
    }
    /// Meetings saved before the model that writes the notes was here get them now (spec promise 28).
    fn write_waiting(&mut self) {
        for path in elg_core::welcome::can_be_written(&self.data_dir) { self.write_saved_notes(path) }
    }

    /// The welcome page as it is now, when it is not what the app was last told.
    fn welcome_moved(&mut self) -> Option<Value> {
        let now = match self.welcome.as_mut() {
            Some((w, _)) => json!(w.view(Instant::now(), elg_core::welcome::Now { folder: self.store.as_ref().map(|s| s.vault()), offered: &self.offered, downloading: self.models == "downloading", tended: true })),
            None => Value::Null,
        };
        (now != self.welcome_told).then(|| { self.welcome_told = now.clone(); now })
    }
    /// Tell the user, once, that Norwegian is among their languages and cannot be written down yet.
    fn say_no_norwegian(&self) {
        if elg_core::admin::norwegian_missing(&self.data_dir, self.engine_given) { let _ = self.tx.send(Msg::Said("no_norwegian", elg_core::admin::no_norwegian())); }
    }
    /// Leave the welcome page for good.  The microphone is closed with it.
    fn leave_welcome(&mut self) {
        if self.welcome.take().is_some() { elg_core::welcome::done(&self.data_dir) }
    }

    /// One list from both calendars, in order.  The same meeting in both is listed once.
    fn join_calendars(&mut self) -> bool {
        let mut all = self.from_file.clone();
        for e in &self.from_system { if !all.iter().any(|x| x.title == e.title && x.start == e.start) { all.push(e.clone()) } }
        all.sort_by_key(|e| e.start);
        let changed = all != self.events;
        self.events = all;
        changed
    }

    /// Read the calendar again, on a thread of its own: it may be an address to download.
    /// A calendar the user just gave is read aside, and they are told what came of it.
    fn check_calendar(&self, source: &str) {
        let (tx, dir, source) = (self.tx.clone(), self.data_dir.clone(), source.to_string());
        thread::spawn(move || {
            let said = match elg_core::calendar::checked(&source, &dir) {
                Ok(0) => "Calendar read. Nothing on it today.".to_string(),
                Ok(1) => "Calendar read: one meeting today.".to_string(),
                Ok(n) => format!("Calendar read: {n} meetings today."),
                Err(why) => why.said().to_string(),
            };
            let _ = tx.send(Msg::Said("calendar", said));
        });
    }

    fn read_calendar(&mut self) {
        self.events_age = 0;
        let (tx, dir) = (self.tx.clone(), self.data_dir.clone());
        let known: Vec<String> = self.store.as_ref().map(|s| s.everyone().into_iter().map(|(n, _)| n).collect()).unwrap_or_default();
        thread::spawn(move || { let _ = tx.send(Msg::Calendar(elg_core::calendar::today(&dir, &known))); });
    }

    /// Have the notes of a saved meeting written, by the model on this computer or whoever the user chose.
    fn write_notes(&mut self, path: &std::path::Path, asked: bool) -> Result<(), String> {
        // One meeting's notes at a time: another meeting waits its turn and is not forgotten.
        // Nor beside a meeting, where there is no memory for both; nor, unless they are
        // asked for, while other programs hold the memory they take.
        if self.held().is_some_and(|held| held.holds(asked)) || self.writing.as_ref().is_some_and(|j| j.path != path) {
            if !self.to_write.iter().any(|p| p == path) { self.to_write.push_back(path.into()) }
            return Ok(());
        }
        self.to_write.retain(|p| p != path);
        self.unwritten.take_if(|(of, _)| of == path);
        let tx = self.tx.clone();
        self.job += 1;
        let job = self.job;
        self.writing = None;
        self.writing = Some(elg_core::writer::Job::start(&self.data_dir, path, move |p| { let _ = tx.send(Msg::Written(job, p)); })?);
        Ok(())
    }

    /// Have a saved meeting's notes written without being asked: why not is kept for its page.
    fn write_saved_notes(&mut self, path: PathBuf) {
        let Err(why) = self.write_notes(&path, false) else { return };
        // The model is on its way: they are written when it is here.
        if elg_core::welcome::waits(&self.data_dir, &path, &why) { return }
        elg_core::welcome::waited(&self.data_dir, &path);
        self.unwritten = Some((path, why))
    }
    /// The next meeting that waits for its notes.  One that cannot be started does not hold up the rest.
    fn write_next(&mut self) {
        while self.writing.is_none() && self.held().is_none() {
            let Some(path) = self.to_write.pop_front() else { return };
            self.write_saved_notes(path)
        }
    }

    /// A meeting begins to listen.  Where memory is `short`, notes being written stop for it and begin again after it.
    fn make_way(&mut self, short: bool) {
        if let Some(job) = self.writing.take_if(|_| short) { self.to_write.push_front(job.path.clone()) }
    }
    /// Once stopped: the minutes of the meeting still to be transcribed, 0 for the last seconds.  None when all is.
    fn left(&self) -> Option<u32> { self.draining.map(|_| elg_core::engine::minutes_left(self.lag).unwrap_or(0)) }

    /// What notes wait for just now: the meeting that is on, or memory that other programs hold.
    fn held(&self) -> Option<Held> { (self.held_by)(&self.data_dir, self.engine.is_some()) }

    /// The notes are done: they go into the file, and this is what the app is told of it.
    fn notes_done(&mut self) -> Option<Value> {
        let job = self.writing.take()?;
        let path = job.path.clone();
        let done = job.finish();
        elg_core::welcome::waited(&self.data_dir, &path);
        self.read_vault(true);
        if let Err(why) = &done { self.unwritten = Some((path.clone(), why.to_string())) }
        // Written, they are not missing any more where this meeting is the one on screen.
        if let Some((_, missing)) = self.shown.as_mut().filter(|(shown, _)| done.is_ok() && *shown == path) { *missing = false }
        self.write_next();
        // "ready": what a notification says of them, for an app whose window is not in front; it opens the note.
        let ready = done.is_ok().then(|| self.store.as_ref()?.library().into_iter().find(|m| m.path == path)).flatten()
            .and_then(|meeting| elg_core::writer::ready(&meeting.title, false)).map(|(title, body)| json!({"title": title, "body": body}));
        Some(json!({"event": "written", "path": path, "ok": done.is_ok(), "error": done.err().map(|e| e.to_string()), "ready": ready}))
    }

    /// What is said above the saved meeting at `path` of its written notes, and whether they can be had
    /// for the asking.  `left` is about how long the notes being written will take.
    fn notes_above(&self, path: &std::path::Path, missing: bool, left: Option<String>) -> (String, bool) {
        elg_core::writer::above(&elg_core::writer::Stands {
            writing: self.writing.as_ref().filter(|job| job.path == path).map(|job| (job.text.split_whitespace().count(), left)),
            queued: self.to_write.iter().any(|waiting| waiting == path), another: self.writing.is_some(),
            download: elg_core::welcome::waiting(&self.data_dir).iter().any(|waiting| waiting == path),
            why: self.unwritten.as_ref().filter(|(of, _)| of == path).map(|(_, why)| why.clone()),
            missing,
        }, || self.held())
    }

    /// Kill the engine: what it had not answered yet is lost.
    fn stop_engine(&mut self) {
        self.checker = None;
        self.engine_in = None;
        self.draining = None;
        if let Some(mut c) = self.engine.take() { let _ = c.kill(); let _ = c.wait(); }
        if let Some(s) = self.store.as_mut() { let _ = s.engine_gone(); }
    }
    /// Ask the engine to stop listening.  It finishes the speech it heard -
    /// the sentence somebody was in the middle of, too - and then ends (spec:
    /// Stop, then Transcribe until AllTranscribed).  The checker stays to judge those last turns.
    fn finish_engine(&mut self) {
        // The notes are asked for next.  Free memory is asked for now, and nothing waits for the
        // answer: on the Mac and Windows a program is started to read it, and what was read then
        // stands for the notes.
        (self.ahead_by)(&self.data_dir);
        let Some(mut input) = self.engine_in.take() else { return self.stop_engine() };
        if writeln!(input, "stop").and_then(|_| input.flush()).is_err() { return self.stop_engine() }
        self.draining = Some(Instant::now());
    }
    /// The engine ended.  Whatever it never answered is lost.  When nobody asked it to end it is
    /// started again, a few times (spec promise 25); returns what to tell the user about it,
    /// and which remark that is.
    fn engine_ended(&mut self) -> Option<(&'static str, &'static str)> {
        let failed = self.engine.take().and_then(|mut c| c.wait().ok()).is_some_and(|status| !status.success());
        self.engine_in = None;
        (self.draining, self.lag) = (None, 0.0);
        self.checker = None;
        let s = self.store.as_mut()?;
        let _ = s.engine_gone();
        if s.meeting.phase != Phase::Recording { return None }
        let (again, said) = elg_core::engine::ended_by_itself(failed, &mut self.restarts);
        if again { self.start_engine() }
        Some((if again { "listening_again" } else { "not_listening" }, said))
    }
    /// That one side is not heard, when that is to be said now: once in a meeting.
    fn unheard(&mut self) -> Option<Value> { self.store.as_mut().and_then(Store::unheard_side).map(|text| said("unheard", text)) }
    fn start_checker(&mut self) {
        let tx = self.tx.clone();
        self.checker = elg_core::checker::find(&self.data_dir.join("models")).and_then(|c| Checker::start(c, move |a, v| { let _ = tx.send(Msg::Checked(a, v)); }).ok());
        if let Some(c) = self.checker.as_mut() { c.know(self.index.questions()) }
    }
    fn start_engine(&mut self) {
        self.stop_engine();
        self.make_way(elg_core::writer::makes_way(&self.data_dir));
        self.start_checker();
        let done = self.store.as_ref().map_or(0, |s| s.meeting.segments.len());
        let Some(mut command) = elg_core::engine::command(&self.engine_cmd, done, self.elapsed()) else { return };
        let call = elg_core::Transcriber::load(&self.data_dir).system_audio != "off";
        if let Some(s) = self.store.as_mut() { s.listens(call) }
        if self.watching { command.arg(elg_core::engine::WATCHED); }
        if self.store.as_ref().is_some_and(|s| s.meeting.in_room) { command.arg(elg_core::engine::IN_ROOM); }
        let mut child = match command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
            Ok(child) => child,
            Err(e) => { let _ = self.tx.send(Msg::Said("not_started", format!("The transcription didn't start. Your notes are safe. ({e})"))); return }
        };
        self.engines += 1;
        self.engine_in = child.stdin.take();
        if let Some(out) = child.stdout.take() {
            let (tx, which) = (self.tx.clone(), self.engines);
            thread::spawn(move || {
                for l in BufReader::new(out).lines().map_while(Result::ok) { if tx.send(Msg::Engine(l)).is_err() { return } }
                let _ = tx.send(Msg::EngineEnded(which));
            });
        }
        self.engine = Some(child);
    }

    /// The tip on the key that adds what was said, when its moment has come: the user wrote a
    /// question and went on.  None when tips are turned off, or the command has no key.
    fn question_tip(&mut self) -> Option<String> {
        let key = self.keymap().0.shown("said");
        if key.is_empty() || !elg_core::look::Look::load(&self.data_dir).0.tips { return None }
        self.store.as_mut()?.question_tip().then(|| format!("Good question. When you hear the answer, press {key} and I'll put it under your question."))
    }

    /// The keys, and what is wrong in the user's keymap file.
    fn keymap(&self) -> (keys::Keymap, Vec<String>) {
        // Before a vault is opened there is no data folder to look in.
        if self.store.is_none() { return keys::Keymap::read("", MAC) }
        keys::Keymap::load(&self.data_dir.join(keys::FILE), MAC)
    }

    /// The folder with questions and answers.
    fn questions_dir(&self) -> Result<PathBuf, String> {
        let s = self.store.as_ref().ok_or("Choose a folder for your notes first")?;
        Ok(elg_core::Transcriber::load(&self.data_dir).questions_dir(s.vault()))
    }

    fn handle(&mut self, r: Req) -> Result<Value, String> {
        let e = |x: elg_core::Error| x.to_string();
        let io = |x: std::io::Error| x.to_string();
        if r.cmd == "open" {
            // An open meeting would be read in again as if after a crash, stopped, with its
            // engine still listening: it is finished in the vault it began in.
            if self.store.as_ref().is_some_and(|s| s.meeting.phase != elg_core::Phase::Idle) {
                return Err("Finish the meeting first, then change the folder.".into())
            }
            let store = Store::open(&PathBuf::from(&r.data_dir), &PathBuf::from(&r.vault)).map_err(e)?;
            self.base = store.meeting.elapsed;
            self.store = Some(store);
            self.notes_rev += 1;   // a meeting found again shows its notes
            self.data_dir = PathBuf::from(&r.data_dir);
            elg_core::engine::clear_waiting(&elg_core::engine::waiting_dir(&self.data_dir));
            self.follow_style();
            self.index = Arc::default();
            self.read_vault(true);
            self.engine_given = !r.engine.is_empty();
            self.engine_cmd = r.engine;
            self.find_engine();
            self.read_calendar();
            self.ask_for_update();
            // A download that was asked for goes on, and notes that waited for it are written.
            if elg_core::welcome::wanted(&self.data_dir) { let _ = self.get_models(); }
            self.write_waiting();
            return Ok(Value::Null);
        }
        // Asked before anything else: whether the welcome page is the one to show.  "all": a folder
        // was chosen earlier.  "path" is the folder to offer, "paths" how the computer is set up ("nb-NO").  From then on the page comes as "welcome" events.
        if r.cmd == "welcome" {
            self.data_dir = PathBuf::from(&r.data_dir);
            elg_core::engine::clear_waiting(&elg_core::engine::waiting_dir(&self.data_dir));
            self.offered = PathBuf::from(&r.path);
            if !elg_core::welcome::first_run(&self.data_dir, r.all) { return Ok(json!({"welcome": false})) }
            let open = Arc::new(());
            let (tx, still) = (self.tx.clone(), Arc::downgrade(&open));
            self.welcome = Some((elg_core::welcome::Welcome::new(&self.data_dir, Some(r.engine).filter(|e| !e.is_empty()), if r.paths.is_empty() { elg_core::engine::computer() } else { r.paths }), open));
            // Often enough for a meter that follows a voice, and only while the page is open.
            thread::spawn(move || while still.upgrade().is_some() && tx.send(Msg::Welcome).is_ok() { thread::sleep(Duration::from_millis(100)) });
            return Ok(json!({"welcome": true}));
        }
        if let Some(what) = r.cmd.strip_prefix("welcome_") {
            let Some((w, _)) = self.welcome.as_mut() else { return Ok(Value::Null) };
            match what {
                "listen" => w.listen(),
                "quiet" => w.hush(),
                "microphone" => {
                    elg_core::Transcriber { microphone: r.name, ..elg_core::Transcriber::load(&self.data_dir) }.save(&self.data_dir).map_err(io)?;
                    w.listen();
                    self.find_engine();
                }
                "done" => self.leave_welcome(),
                speak if speak.starts_with("speak_") => { w.speak(speak).map_err(io)?; self.find_engine() }
                other => return Err(format!("Unknown command: welcome_{other}")),
            }
            return Ok(Value::Null);
        }
        if r.cmd == "update_now" {
            self.update_now()?;
            return Ok(Value::Null);
        }
        if r.cmd == "write_notes" {
            let path = PathBuf::from(&r.path);
            return self.write_notes(&path, true).map(|()| Value::Null)
                .map_err(|why| if elg_core::welcome::waits(&self.data_dir, &path, &why) { elg_core::welcome::waiting_said() } else { why });
        }
        if r.cmd == "calendar_events" {
            self.from_system = r.events.iter().filter_map(|e| elg_core::calendar::given(&e.title, e.start, e.end, &e.people)).collect();
            self.join_calendars();
            return Ok(Value::Null);
        }
        if r.cmd == "questions" {
            let listed = elg_core::questions::of_meeting(&PathBuf::from(&r.path), &self.questions_dir()?).map_err(io)?;
            // Whether there is a folder of them: only then does the page say how many there were.
            return Ok(json!({"questions": listed.iter().map(question).collect::<Vec<_>>(), "keeps": self.questions_dir()?.is_dir()}));
        }
        if r.cmd == "add_question" {
            // "path" is the meeting it was asked in; it may have been thought of without one.
            let meeting = PathBuf::from(&r.path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let added = elg_core::questions::add(&self.questions_dir()?, &r.name, &r.text.replace("\r\n", "\n").replace('\r', "\n"), &meeting).map_err(io)?;
            self.reindex();
            return Ok(json!({"added": added}));
        }
        if r.cmd == "keymap" {
            let (map, wrong) = self.keymap();
            let keys: Vec<Value> = map.all().map(|(keys, id)| json!({"keys": keys.split(' ').collect::<Vec<_>>(), "command": id})).collect();
            let shown: serde_json::Map<String, Value> = keys::ACTIONS.iter().map(|a| (a.id.into(), map.shown(a.id).into())).collect();
            return Ok(json!({"keys": keys, "shown": shown, "wrong": wrong}));
        }
        if r.cmd == "commands" {
            let map = self.keymap().0;
            let phase = self.store.as_ref().map_or(Phase::Idle, |s| s.meeting.phase);
            let answer = self.store.as_ref().is_some_and(|s| s.answer_up().is_some());
            // As on Linux: what has nothing to do in the saved meeting on screen is left out, and the stop of
            // that meeting can be undone for as long as its note is still only the meeting.
            let note = self.shown.as_ref().filter(|_| r.on).map(|(shown, _)| note_of(shown));
            let found = keys::listed(&r.query, phase, answer, r.on, |id| match (id, &note) {
                ("resume", _) if phase == Phase::Stopped => true,
                ("resume", note) => self.store.as_ref().is_some_and(|s| note.as_ref().is_some_and(|note| s.resumable(note))),
                ("note-questions", Some(note)) => self.questions_dir().is_ok_and(|dir| elg_core::questions::of_meeting(note, &dir).is_ok_and(|listed| !listed.is_empty())),
                (id, Some(note)) => keys::of_use(id, note),
                _ => true,
            });
            // "note": it is done with the saved meeting on screen; those come first, as the list on Linux has them.
            return Ok(json!({"commands": found.iter().map(|a| json!({"id": a.id, "title": a.title, "key": map.shown(a.id), "note": keys::of_the_note(a.id)})).collect::<Vec<_>>()}));
        }
        if r.cmd == "keymap_file" {
            if self.store.is_none() { return Err("Choose a folder for your notes first".into()) }
            let path = self.data_dir.join(keys::FILE);
            keys::make_file(&path).map_err(io)?;
            return Ok(json!({"path": path}));
        }
        // A key the notepad asks about: what it does to the text, or null when the editor is to do what it always does.
        if r.cmd == "edit_key" {
            let did = self.editing.press_utf16(&r.text, r.anchor, r.at, r.key.as_deref().unwrap_or_default(), MAC);
            let edit = did.map(|d| json!({"from": d.change.as_ref().map(|c| c.0), "to": d.change.as_ref().map(|c| c.1), "with": d.change.as_ref().map(|c| &c.2), "anchor": d.anchor, "at": d.at, "then": d.then}));
            return Ok(json!({"edit": edit}));
        }
        // A box was clicked, or Ctrl/Cmd+Enter pressed: the line as it is once ticked, or unticked.
        if r.cmd == "tick_line" { return Ok(json!({"text": elg_core::checklist::toggle_line(&r.text)})) }
        if r.cmd == "stop_writing" { self.writing = None; self.write_next(); return Ok(Value::Null) }
        // The app opened or closed the transcript: only while it is open does the
        // engine report words as they are said.  An engine that has gone is noticed where its output ends.
        if r.cmd == "watching" {
            self.watching = r.on;
            if let Some(engine) = self.engine_in.as_mut() { let _ = elg_core::engine::watch(engine, r.on); }
            return Ok(Value::Null);
        }
        if r.cmd == "get_models" { self.get_models()?; return Ok(Value::Null) }
        if r.cmd == "settings" {
            return Ok(json!({"transcriber": elg_core::Transcriber::load(&self.data_dir), "inputs": elg_core::engine::inputs(),
                // Who writes the notes.  The key itself is never sent back, only whether one is kept.
                "has_speech_key": elg_core::engine::has_speech_key(&self.data_dir),
                "writer": elg_core::writer::By::load(&self.data_dir), "has_key": !elg_core::writer::key(&self.data_dir).is_empty()}));
        }
        if r.cmd == "set_writer" {
            let by: elg_core::writer::By = serde_json::from_str(&r.text).map_err(|e| format!("Bad settings: {e}"))?;
            by.save(&self.data_dir).map_err(io)?;
            // No key in the request leaves the kept one alone; an empty one forgets it.
            if let Some(key) = &r.key { elg_core::writer::set_key(&self.data_dir, key).map_err(io)? }
            return Ok(json!({"has_key": !elg_core::writer::key(&self.data_dir).is_empty()}));
        }
        if r.cmd == "set_settings" {
            let mut t: elg_core::Transcriber = serde_json::from_str(&r.text).map_err(|e| format!("Bad settings: {e}"))?;
            let calendar_was = elg_core::Transcriber::load(&self.data_dir).calendar;
            // Not settings the apps show: the room is chosen on each meeting.
            let kept = elg_core::Transcriber::load(&self.data_dir);
            t.in_room = kept.in_room;
            t.save(&self.data_dir).map_err(io)?;
            // The transcription service's key, when one was typed; it is kept apart and never sent back.
            if let Some(key) = &r.key { elg_core::engine::set_speech_key(&self.data_dir, key).map_err(io)? }
            self.find_engine();
            // Norwegian was added, and its model was not part of the first download.
            if t.languages != kept.languages { self.say_no_norwegian() }
            self.read_calendar();
            if !t.calendar.trim().is_empty() && t.calendar != calendar_was { self.check_calendar(&t.calendar) }
            self.follow_style();
            // The questions may be in another folder now.
            self.reindex();
            return Ok(Value::Null);
        }
        // The first meeting waits for what the welcome page is there for: a folder, and speech.
        if matches!(r.cmd.as_str(), "start" | "follow_up") && self.welcome.is_some() {
            self.welcome_moved();
            if self.welcome_told["can_start"] != true { return Err("Speech isn't here yet. The welcome page shows how far it is.".into()) }
            self.leave_welcome();
            // Speech may have come this very second.
            if self.engine_cmd.is_empty() { self.find_engine() }
        }
        let elapsed = self.elapsed();
        let now = r.now || elg_core::Transcriber::load(&self.data_dir).auto_start;
        let s = self.store.as_mut().ok_or("Choose a folder for your notes first")?;
        let (mut extra, mut write) = (Value::Null, None);
        let before = s.meeting.notes.clone();
        // Text from Windows comes with its own line ends; a meeting file has "\n" only.
        let text = r.text.replace("\r\n", "\n").replace('\r', "\n");
        match r.cmd.as_str() {
            "state" => {}
            "start" => {
                // A meeting started without a title of its own is the one the calendar says is on.
                match elg_core::calendar::current(&self.events, elg_core::calendar::now()) {
                    Some(ev) if r.title.is_empty() || r.title == "Untitled meeting" => s.start_event(&ev.title, &ev.people, now).map_err(e)?,
                    _ => s.start_or_prepare(&r.title, now).map_err(e)?,
                }
                self.opened(now)
            }
            "begin" => { s.begin().map_err(e)?; self.opened(true) }
            "close" => { if let Some(p) = s.close().map_err(e)? { self.read_vault(true); extra = json!({"saved": p}) } }
            "stop" => { s.set_elapsed(elapsed); s.stop().map_err(e)?; self.base = elapsed; self.since = None; self.finish_engine() }
            "resume" => {
                // One that was closed before it was started waits for its start again.
                let mut listens = true;
                if s.meeting.phase == Phase::Idle {
                    // The stop undone after the save, from the page of the saved meeting: the note is the
                    // meeting again, and its notes are written when it is saved again.
                    let note = self.shown.as_ref().map(|(shown, _)| note_of(shown)).unwrap_or_default();
                    // As with a stop: the app follows the meeting, also when the disk would not take it.
                    if let Err(why) = s.resume_saved(&note) { if s.meeting.phase == Phase::Idle { return Err(e(why)) } }
                    listens = s.meeting.phase == Phase::Recording;
                    self.writing.take_if(|job| job.path == note);
                    self.to_write.retain(|waiting| *waiting != note);
                    self.unwritten.take_if(|(of, _)| *of == note);
                    elg_core::welcome::waited(&self.data_dir, &note);
                    self.shown = None;
                    self.read_vault(true);
                } else { s.resume().map_err(e)? }
                if listens { self.restarts = 0; self.since = Some(Instant::now()); self.start_engine() }
            }
            "save" => { let p = s.save().map_err(e)?; self.read_vault(true); extra = json!({"saved": p}); write = Some(p) }
            "set_notes" => {
                // Counted even when it changes nothing, so the app knows this one has been seen.  A key
                // pressed just as the meeting was saved has nowhere to go and is no error.
                self.notes_from = r.id;
                if s.meeting.phase != elg_core::Phase::Idle {
                    let seen = r.seen_ticks.unwrap_or(s.ticks_made());
                    s.set_notes_seen(&text, seen).map_err(e)?;
                    let landed = !s.set_editing_line(r.line).map_err(e)?.is_empty();
                    // A suggestion the app had not shown was kept, or one waiting for the cursor landed.
                    if landed || s.meeting.notes != text { self.notes_rev += 1 }
                }
            }
            "set_line" => { if !s.set_editing_line(r.line).map_err(e)?.is_empty() { self.notes_rev += 1 } }
            "set_title" => s.set_title(&r.title).map_err(e)?,
            "set_in_room" => s.set_in_room(r.on).map_err(e)?,
            // The user has seen the answer, opened it or linked to it.
            "put_away" => {
                if self.later_shows != Shows::Nothing { if let Some(l) = self.later.as_mut() { l.away() } } else { s.put_away() }
                self.answers_moved();
            }
            // The key: find the answers to what was just said, or go to the next one in the list.
            "find_answer" => { s.find_answers().map_err(e)?; self.answers_moved(); }
            // The key that puts what was said on the page, on line "line" of "text", the notes as the editor has them.
            // With "path" it is that saved meeting's note.
            "add_said" => {
                let line = r.line.unwrap_or_default();
                if r.path.is_empty() { self.later = None; s.press_page(&text, line) } else { self.press_saved(PathBuf::from(&r.path), &text, line)? }
                self.answers_moved();
            }
            // The change in the notes: for the row picked with "on", and else for the last thing said.
            // Another program may have changed a saved note while the list was up: then it is to be read first.
            "said_edit" if !r.path.is_empty() && self.known.get(std::path::Path::new(&r.path)).is_none_or(|known| std::fs::read_to_string(&r.path).ok().as_ref() != Some(known)) => extra = json!({"reread": true}),
            "said_edit" => {
                let edit = if !r.path.is_empty() { self.later.as_mut().filter(|l| l.note() == std::path::Path::new(&r.path)).and_then(|l| l.pick(r.index, &text)) }
                    else if r.on { s.page_pick(r.index, &text) } else { s.page_put(&text) };
                extra = json!({"said": edit.map(|e| { let (from, to) = e.utf16(&text); json!({"from": from, "to": to, "with": e.text}) })});
                self.answers_moved();
            }
            "leave_questions" => { later::leave(&self.data_dir, std::path::Path::new(&r.path)).map_err(io)?; extra = json!({"open": []}) }
            "choose_answer" => { s.choose(r.index); self.answers_moved(); }
            "load_note" => { s.load_note(&PathBuf::from(&r.path)).map_err(e)?; }
            "follow_up" => {
                let earlier: Vec<PathBuf> = if r.paths.is_empty() { vec![PathBuf::from(&r.path)] } else { r.paths.iter().map(PathBuf::from).collect() };
                s.follow_up(&earlier, now).map_err(e)?;
                self.opened(now)
            }
            "add_people" => s.add_people(&r.name).map_err(e)?,
            "remove_person" => s.remove_person(&r.name).map_err(e)?,
            "name_speaking" => { s.name_voice(&r.name, r.since.or(s.speaking_since())).map_err(e)?; }
            // What that voice said, once it is written down, and the names it may have.
            "who_was_that" => extra = json!({"voice": s.voice_said(r.since.or(s.speaking_since())), "names": s.names_now()}),
            "forget_voice" => { s.forget_voice(&r.name).map_err(e)?; self.voices.take(); }
            "forget_word" => { s.forget_word(&r.name).map_err(e)?; self.words.take(); }
            // An item on the home screen's list is ticked, or that is taken back; "name" is its key.
            "tick_todo" => s.tick(&r.name, elg_core::calendar::now().date_naive()).map_err(e)?,
            "toggle_keep" => { s.toggle_keep(r.index).map_err(e)?; }
            "relabel" => { s.relabel(r.index, &r.name, r.all).map_err(e)?; self.voices.take(); }
            "summarize" => self.summary_upto = s.meeting.segments.len(),
            "search" => extra = json!({"hits": self.index.look_up(&r.query, 20).iter().map(hit).collect::<Vec<_>>()}),
            "notes" => extra = json!({"hits": self.index.notes(&r.query, 50).iter().map(hit).collect::<Vec<_>>()}),
            "copy_notes" => {
                // As Linux puts them on the clipboard: formatted for whatever shows that, a mail or a chat, and plain for everything else.
                let notes = elg_core::copied::notes(&std::fs::read_to_string(note_of(&PathBuf::from(&r.path))).map_err(|x| e(x.into()))?);
                extra = json!({"html": notes.html, "plain": notes.plain})
            }
            "read_saved" => {
                // The note is what is shown and edited; who spoke comes from the transcript beside it.
                let path = PathBuf::from(&r.path);
                let file = std::fs::read_to_string(&path).map_err(io)?;
                let text = elg_core::for_page(&file);
                self.known.insert(path.clone(), file);
                // Cut off while they were written, or saved before they could be: said where they would stand.
                let missing = elg_core::meeting::note_of(&path).is_none() && elg_core::writer::able(&self.data_dir) && elg_core::meeting::whole(&path).is_ok_and(|whole| elg_core::writer::unwritten(&whole));
                self.shown = Some((path.clone(), missing));
                // The path may be the transcript itself: then "note" says where its meeting is.
                let of = elg_core::meeting::note_of(&path);
                let note = of.clone().unwrap_or_else(|| path.clone());
                let transcript = elg_core::meeting::transcript_path(&note);
                let whole = elg_core::meeting::whole(&note).unwrap_or_else(|_| text.clone());
                let names = s.names_for(&note);
                if self.later.as_ref().is_some_and(|l| l.note() != path) { self.later = None; self.answers_moved(); }
                extra = json!({
                    // The lines with a question the user wrote that nothing is written under yet; "write_saved" tells them too.
                    "open": self.open_questions(&path, &text),
                    "text": text,
                    "speakers": elg_core::meeting::speakers_in(&whole),
                    // The voices nobody has named, each with something it said, and names they may have.
                    "unnamed": elg_core::meeting::unnamed(&whole), "names": names,
                    "note": of.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
                    "transcript": if transcript.exists() { transcript.to_string_lossy().into_owned() } else { String::new() },
                })
            }
            "write_saved" => {
                // While the model writes this meeting's notes the file is its to finish: an edit made
                // from the text as it was before would wipe what it wrote.
                let busy = self.writing.as_ref().is_some_and(|j| j.path == std::path::Path::new(&r.path));
                let path = PathBuf::from(&r.path);
                // Written only on top of what the app last saw there: what another program did
                // to the note is never undone from the app's copy (spec promise 21).
                match self.known.get(&path) {
                    _ if busy => {}
                    None => extra = json!({"reread": true}),
                    Some(known) => {
                        let new = elg_core::for_file(&text, known);
                        match elg_core::write_unless_changed(&path, known, &new).map_err(io)? {
                            Kept::Written => { extra = json!({"open": self.open_questions(&path, &text)}); self.known.insert(path, new); }
                            Kept::Changed(_) => extra = json!({"reread": true}),
                            Kept::Gone => extra = json!({"gone": true}),
                        }
                    }
                }
            }
            "rename_speaker" => {
                let path = PathBuf::from(&r.path);
                let note = elg_core::meeting::note_of(&path).unwrap_or_else(|| path.clone());
                // Notes on their way were asked for with the old name, and would bring it back.
                if self.writing.as_ref().is_some_and(|job| job.path == note) { return Err(elg_core::heard::WAIT.into()) }
                let joining = elg_core::meeting::whole(&note).ok().and_then(|whole| elg_core::meeting::joining(&whole, &r.old, &r.name));
                // Two voices are made one person only once the user has said so: the app asks, and sends it again with "sure".
                if let Some(title) = joining.as_ref().filter(|_| !r.sure) {
                    return Ok(json!({"ask": {"title": title, "text": "This can't be undone.", "yes": "Rename"}}));
                }
                let n = s.rename_saved_speaker(&path, &r.old, &r.name).map_err(e)?;
                extra = json!({"renamed": n, "tell": elg_core::meeting::renamed(&r.old, &r.name, joining.is_some())});
                self.voices.take();
            }
            // "old" is what was heard and "name" what it should be; with "all", in later meetings too.
            "word_times" => extra = json!({"times": elg_core::heard::times(&PathBuf::from(&r.path), &r.old, &r.name)}),
            "put_right" => {
                // Notes on their way were asked for with the old word, and would bring it back.
                let path = PathBuf::from(&r.path);
                let note = elg_core::meeting::note_of(&path).unwrap_or_else(|| path.clone());
                if self.writing.as_ref().is_some_and(|job| job.path == note) { return Err(elg_core::heard::WAIT.into()) }
                extra = json!({"times": s.put_right(&path, &r.old, &r.name, r.all).map_err(e)?});
                self.words.take();
            }
            other => return Err(format!("Unknown command: {other}")),
        }
        // A saved meeting gets its notes written, unless its language is one the notes model does not write.
        if r.cmd != "set_notes" && self.store.as_ref().is_some_and(|s| s.meeting.notes != before) { self.notes_rev += 1 }
        if let Some(p) = write { self.write_saved_notes(p) }
        Ok(extra)
    }
}

/// Changes this close together are told to the app as one.
const TOGETHER: Duration = Duration::from_millis(100);

/// The parts of the state that grow with the years and with the meeting.
const LARGE: [&str; 6] = ["library", "everyone", "todo", "segments", "summary", "words"];

/// What the app has been told: when it last got everything, whether something changed since,
/// whether it knows that the meeting is not being kept on disk, and the large parts as it has them.
struct Told { all: Instant, due: bool, unkept: bool, large: [Value; LARGE.len()] }
impl Told {
    fn sent(&mut self) { (self.all, self.due) = (Instant::now(), false) }
    /// The state as it goes to the app: a large part it already has is left out, and stays as it was there.
    fn news(&mut self, mut state: Value) -> Value {
        for (part, known) in LARGE.iter().zip(&mut self.large) {
            let Some(now) = state.get(part) else { continue };
            if now == known { state.as_object_mut().map(|all| all.remove(*part)); } else { *known = now.clone() }
        }
        state
    }
}

fn main() {
    let (tx, rx) = mpsc::channel();
    let t = tx.clone();
    thread::spawn(move || { for l in std::io::stdin().lock().lines().map_while(Result::ok) { if t.send(Msg::Line(l)).is_err() { return } } let _ = t.send(Msg::Eof); });
    let t = tx.clone();
    thread::spawn(move || loop { thread::sleep(Duration::from_secs(5)); if t.send(Msg::Tick).is_err() { return } });
    let t = tx.clone();
    thread::spawn(move || loop { thread::sleep(Duration::from_secs(1)); if t.send(Msg::Control).is_err() { return } });
    let mut app = App::new(tx);
    let mut out = std::io::stdout();
    let mut told = Told { all: Instant::now(), due: false, unkept: false, large: Default::default() };
    let mut send = |v: Value| { let _ = writeln!(out, "{v}"); let _ = out.flush(); };
    loop {
        // A change is told with everything there is to show.  Late in a long meeting that is much,
        // so changes that come close together are told as one; a single one is told at once.
        if told.due && told.all.elapsed() >= TOGETHER {
            send(json!({"event": "changed", "state": told.news(app.state())}));
            told.sent();
        }
        let msg = if told.due { rx.recv_timeout(TOGETHER.saturating_sub(told.all.elapsed())) } else { rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected) };
        let msg = match msg { Ok(msg) => msg, Err(mpsc::RecvTimeoutError::Timeout) => continue, Err(mpsc::RecvTimeoutError::Disconnected) => break };
        match msg {
            Msg::Line(l) if l.trim().is_empty() => {}
            Msg::Line(l) => match serde_json::from_str::<Req>(&l) {
                // Saving, resuming or starting waits until the engine has finished what it heard.
                Ok(r) if app.draining.is_some() && matches!(r.cmd.as_str(), "save" | "resume" | "start") => app.waiting.push(r),
                Ok(r) => { let (id, typing) = (r.id, matches!(r.cmd.as_str(), "set_notes" | "set_line")); match app.handle(r) {
                    // The app knows what was typed: what else changed by it follows with the rest.
                    Ok(extra) if typing => { send(json!({"id": id, "ok": true, "result": extra})); told.due = true }
                    Ok(extra) => send(json!({"id": id, "ok": true, "result": extra, "state": told.news(app.state())})),
                    Err(e) => send(json!({"id": id, "ok": false, "error": e, "state": told.news(app.state())})),
                }}
                Err(e) => send(json!({"id": 0, "ok": false, "error": format!("Bad request: {e}")})),
            },
            Msg::EngineEnded(which) if which != app.engines => {}
            Msg::EngineEnded(_) => {
                if let Some((about, text)) = app.engine_ended() { send(said(about, text)) }
                for r in std::mem::take(&mut app.waiting) {
                    let id = r.id;
                    match app.handle(r) {
                        Ok(extra) => send(json!({"id": id, "ok": true, "result": extra, "state": told.news(app.state())})),
                        Err(e) => send(json!({"id": id, "ok": false, "error": e, "state": told.news(app.state())})),
                    }
                }
                told.due = true;
            }
            Msg::Engine(l) => { if app.on_engine(&l) { told.due = true } }
            Msg::Checked(asked, verdict) => { if app.on_checked(asked, verdict) { told.due = true } }
            Msg::Indexed(which, index) => { if app.indexed(which, index) { app.answers_moved(); told.due = true } }
            Msg::Welcome => {}
            Msg::Written(job, _) if job != app.job => {}
            Msg::Written(_, elg_core::writer::Progress::More(piece)) => {
                if let Some(j) = app.writing.as_mut() { j.text.push_str(&piece); told.due = true }
            }
            Msg::Written(_, elg_core::writer::Progress::Done(_)) => {
                if let Some(mut event) = app.notes_done() { event["state"] = told.news(app.state()); send(event) }
            }
            Msg::Newer(v) => { if v != app.newer { app.newer = v; told.due = true } }
            // Downloaded and signed: installed once the app has quit, which it does when told.
            Msg::Fetched(got) => {
                app.updating = false;
                #[cfg(unix)] let pid = std::os::unix::process::parent_id();
                #[cfg(not(unix))] let pid = 0;
                let done = got.and_then(|file| match app.update_waits() { None => elg_core::update::install(&file, pid), Some(why) => Err(why.into()) });
                match done {
                    Ok(()) => send(json!({"event": "update_installing"})),
                    Err(text) => { let mut event = said("update", &text); event["state"] = told.news(app.state()); send(event) }
                }
            }
            Msg::Calendar(events) => {
                app.from_file = events;
                let changed = app.join_calendars();
                if changed { told.due = true }
            }
            Msg::Tick if app.draining.is_some_and(|t| t.elapsed() > elg_core::engine::GIVEN_UP) => {
                if let Some(c) = app.engine.as_mut() { let _ = c.kill(); }
            }
            Msg::Said(about, text) => send(said(about, &text)),
            Msg::Tick => {
                // While the models download, the app shows how far it has got.
                if app.models == "downloading" { told.due = true }
                // The calendar is read again every ten minutes.
                app.events_age += 1;
                if app.store.is_some() && app.events_age >= 120 { app.read_calendar(); app.ask_for_update() }
                let e = app.elapsed();
                if let Some(s) = app.store.as_mut() { if s.meeting.phase == Phase::Recording { s.set_elapsed(e) } }
                if let Some(event) = app.unheard() { send(event) }
                if let Some(text) = app.question_tip() { send(json!({"event": "tip", "text": text})) }
                app.look_at_vault();
                // Notes that waited for a meeting to end.
                if app.writing.is_none() && !app.to_write.is_empty() && app.held().is_none() { app.write_next(); told.due = true }
                if app.answers_moved() {
                    told.due = true;
                }
            }
            // A program beside the app (the assistant's server) asked for a meeting to be started or stopped.
            Msg::Control => {
                let (moved, remark) = app.follow_download(Instant::now());
                if let Some(remark) = remark { send(remark) }
                if moved { told.due = true }
                // Every second: answers the user asked for may have waited long enough for a speaker or the checker.
                if app.store.as_ref().is_some_and(|s| s.looking() || s.page_shows() != Shows::Nothing || app.later_shows != Shows::Nothing) && app.answers_moved() { told.due = true }
                let Some(asked) = (if app.store.is_some() { elg_core::control::take(&app.data_dir) } else { None }) else { continue };
                let phase = app.store.as_ref().map(|s| s.meeting.phase);
                let run = |app: &mut App, cmd: &str, title: &str| serde_json::from_value::<Req>(json!({"cmd": cmd, "title": title, "now": true})).map_err(|e| e.to_string()).and_then(|r| app.handle(r));
                let how = match (asked.cmd.as_str(), phase) {
                    ("start", Some(Phase::Idle)) => {
                        app.find_engine();
                        run(&mut app, "start", &asked.title).map(|_| {
                            let title = app.store.as_ref().map(|s| s.meeting.title.clone()).unwrap_or_default();
                            if app.engine_cmd.is_empty() { format!("Started \"{title}\", but nothing is being transcribed: the download isn't finished. Press \"Finish setting up\" on the home screen.") } else { format!("Started \"{title}\". Elg is listening.") }
                        })
                    }
                    ("start", Some(Phase::Ready)) => run(&mut app, "begin", "").map(|_| format!("Started \"{}\", the meeting that was open and waiting. Elg is listening.", app.store.as_ref().map(|s| s.meeting.title.as_str()).unwrap_or_default())),
                    ("start", _) => Err("A meeting is already open in the app. Stop it first.".into()),
                    ("stop", Some(Phase::Recording)) => run(&mut app, "stop", "").map(|_| "Stopped. The app saves it to the vault in a few seconds; Resume in the app undoes the stop.".into()),
                    ("stop", _) => Err("Elg isn't listening to a meeting.".into()),
                    _ => Err("Only start and stop can be asked for.".into()),
                };
                elg_core::control::answer(&app.data_dir, asked.id, &how);
                told.due = true;
            }
            Msg::Eof => break,
        }
        // The welcome page, when it moved or was left.
        if app.welcome.is_some() || !app.welcome_told.is_null() {
            if let Some(view) = app.welcome_moved() { send(json!({"event": "welcome", "welcome": view})) }
        }
        // The disk stopped taking the open meeting: said once, as long as it lasts.
        let unkept = app.store.as_ref().and_then(Store::unkept);
        if let Some(why) = unkept.as_ref().filter(|_| !told.unkept) { send(said("unkept", why)) }
        told.unkept = unkept.is_some();
    }
    app.stop_engine();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(v: Value) -> Req { serde_json::from_value(v).unwrap() }

    #[test]
    fn a_first_question_gets_a_tip_that_names_the_key_unless_tips_are_off() {
        let t = tempfile::tempdir().unwrap();
        let ask = |app: &mut App| {
            app.handle(req(json!({"cmd": "start", "title": "Sync", "now": true}))).unwrap();
            app.handle(req(json!({"cmd": "set_notes", "text": "Who signs?\n", "line": 0}))).unwrap();
            app.handle(req(json!({"cmd": "set_line", "line": 1}))).unwrap();
            app.store.as_mut().unwrap().set_elapsed(30.0);
        };
        let mut app = opened(&t);
        assert_eq!(app.question_tip(), None, "no question yet");
        ask(&mut app);
        // As the buttons show a key on this system.
        let key = app.keymap().0.shown("said");
        assert!(key.contains("Enter") || key.contains('\u{21a9}') || key.contains("Return"), "{key}");
        assert_eq!(app.question_tip(), Some(format!("Good question. When you hear the answer, press {key} and I'll put it under your question.")));
        assert_eq!(app.question_tip(), None, "once is enough");
        // Tips turned off: none is given, and none is counted as given.
        app.handle(req(json!({"cmd": "stop"}))).unwrap();
        app.handle(req(json!({"cmd": "save"}))).unwrap();
        let mut look = elg_core::look::Look::load(&app.data_dir).0;
        look.tips = false;
        look.save(&app.data_dir).unwrap();
        ask(&mut app);
        assert_eq!(app.question_tip(), None);
    }

    #[test]
    fn a_large_part_is_told_once_and_again_when_it_is_another() {
        let mut told = Told { all: Instant::now(), due: false, unkept: false, large: Default::default() };
        let state = |title: &str, meetings: &[&str]| json!({"title": title, "library": meetings, "segments": []});
        assert_eq!(told.news(state("A", &["Monday"])), state("A", &["Monday"]), "everything the first time");
        assert_eq!(told.news(state("B", &["Monday"])), json!({"title": "B"}), "only what the app does not have");
        assert_eq!(told.news(state("B", &["Monday", "Friday"])), json!({"title": "B", "library": ["Monday", "Friday"]}));
        // Before there is a vault there are no such parts; what is told after that is told whole.
        assert_eq!(told.news(json!({"phase": "none"})), json!({"phase": "none"}));
        assert_eq!(told.news(state("C", &[])), json!({"title": "C", "library": []}), "an emptied list is news too");
    }

    #[test]
    fn the_vault_is_not_changed_under_an_open_meeting() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"id": 2, "cmd": "start", "title": "Sync", "now": true}))).unwrap();
        let other = t.path().join("other");
        std::fs::create_dir_all(&other).unwrap();
        let data = t.path().join("data");
        let refused = app.handle(req(json!({"id": 3, "cmd": "open", "data_dir": data, "vault": other})));
        assert_eq!(refused.unwrap_err(), "Finish the meeting first, then change the folder.");
        assert_eq!(app.state()["phase"], "recording");
    }

    /// An engine that is this shell script.
    #[cfg(unix)]
    fn listening_with(t: &tempfile::TempDir, script: &str) -> (App, mpsc::Receiver<Msg>) {
        use std::os::unix::fs::PermissionsExt;
        let (data, vault, engine) = (t.path().join("data"), t.path().join("vault"), t.path().join("engine.sh"));
        std::fs::create_dir_all(&vault).unwrap();
        std::fs::write(&engine, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&engine, std::fs::Permissions::from_mode(0o755)).unwrap();
        let (tx, rx) = mpsc::channel();
        let mut app = App::new(tx);
        app.handle(req(json!({"id": 1, "cmd": "open", "data_dir": data, "vault": vault, "engine": engine}))).unwrap();
        app.handle(req(json!({"id": 2, "cmd": "start", "title": "Sync", "now": true}))).unwrap();
        (app, rx)
    }

    #[cfg(unix)]
    #[test]
    fn listening_that_falls_over_is_started_again_a_few_times_and_then_said() {
        let t = tempfile::tempdir().unwrap();
        let (mut app, rx) = listening_with(&t, "exit 1");
        let mut said = vec![];
        while said.len() < 4 {
            if let Msg::EngineEnded(which) = rx.recv_timeout(Duration::from_secs(10)).expect("every engine's end is noticed") {
                assert_eq!(which, app.engines);
                said.extend(app.engine_ended());
            }
        }
        assert!(said[..3].iter().all(|(about, s)| *about == "listening_again" && s.contains("started listening again")), "{said:?}");
        assert!(said[3].0 == "not_listening" && said[3].1.contains("can't hear the meeting"), "{said:?}");
        assert!(app.engine.is_none());
        assert_eq!(app.state()["phase"], "recording", "the meeting itself goes on");
        // Stop, then Resume, tries afresh.
        app.handle(req(json!({"id": 3, "cmd": "stop"}))).unwrap();
        app.handle(req(json!({"id": 4, "cmd": "resume"}))).unwrap();
        assert_eq!(app.restarts, 0);
    }

    #[cfg(unix)]
    #[test]
    fn an_engine_that_ends_after_the_stop_is_not_started_again() {
        let t = tempfile::tempdir().unwrap();
        let (mut app, rx) = listening_with(&t, "read line; exit 1");
        app.handle(req(json!({"id": 3, "cmd": "stop"}))).unwrap();
        while !matches!(rx.recv_timeout(Duration::from_secs(10)).unwrap(), Msg::EngineEnded(_)) {}
        assert_eq!(app.engine_ended(), None);
        assert!(app.engine.is_none());
    }

    #[test]
    fn an_edit_from_another_program_is_never_written_over() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        let note = t.path().join("vault").join("note.md");
        std::fs::write(&note, "\u{feff}one\r\n").unwrap();
        let read = app.handle(req(json!({"cmd": "read_saved", "path": note}))).unwrap();
        assert_eq!(read["text"], "one\n");
        // Nobody else touched it: the edit goes in, in the form the file had.
        app.handle(req(json!({"cmd": "write_saved", "path": note, "text": "one\ntwo\n"}))).unwrap();
        assert_eq!(std::fs::read_to_string(&note).unwrap(), "\u{feff}one\r\ntwo\r\n");
        // Obsidian adds a line: theirs stays, and the page is to be read in again.
        std::fs::write(&note, "one\ntwo\nfrom Obsidian\n").unwrap();
        let did = app.handle(req(json!({"cmd": "write_saved", "path": note, "text": "one\ntwo!\n"}))).unwrap();
        assert_eq!(did["reread"], true);
        assert_eq!(std::fs::read_to_string(&note).unwrap(), "one\ntwo\nfrom Obsidian\n");
        // Until it has been, what the page holds is still the old text.
        app.handle(req(json!({"cmd": "write_saved", "path": note, "text": "one\ntwo!!\n"}))).unwrap();
        assert_eq!(std::fs::read_to_string(&note).unwrap(), "one\ntwo\nfrom Obsidian\n");
        // Moved away: it is not put back.
        std::fs::remove_file(&note).unwrap();
        let did = app.handle(req(json!({"cmd": "write_saved", "path": note, "text": "one\n"}))).unwrap();
        assert_eq!(did["gone"], true);
        assert!(!note.exists());
    }

    #[test]
    fn the_vault_is_read_again_aside_and_an_older_reading_never_replaces_a_newer_one() {
        let t = tempfile::tempdir().unwrap();
        let (data, vault) = (t.path().join("data"), t.path().join("vault"));
        std::fs::create_dir_all(&vault).unwrap();
        std::fs::write(vault.join("One.md"), "zebra").unwrap();
        let (tx, rx) = mpsc::channel();
        let mut app = App::new(tx);
        app.handle(req(json!({"cmd": "open", "data_dir": data, "vault": vault}))).unwrap();
        let next = || loop { if let Msg::Indexed(which, index) = rx.recv_timeout(Duration::from_secs(10)).unwrap() { return (which, index) } };
        let (which, index) = next();
        assert!(app.indexed(which, index));
        let found = |app: &mut App| app.handle(req(json!({"cmd": "search", "query": "zebra"}))).unwrap()["hits"].as_array().unwrap().len();
        assert_eq!(found(&mut app), 1);
        // Nothing changed: there is nothing to tell.
        app.look_at_vault();
        let (which, index) = next();
        assert!(!app.indexed(which, index));
        // Obsidian adds a note.  While that is being read, the app reads the vault itself.
        std::fs::write(vault.join("Two.md"), "zebra").unwrap();
        app.look_at_vault();
        let (which, old) = next();
        std::fs::write(vault.join("Three.md"), "zebra").unwrap();
        app.reindex();
        assert!(!app.indexed(which, old));
        assert_eq!(found(&mut app), 3);
    }

    #[test]
    fn a_meeting_whose_notes_could_not_be_written_says_why() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "start", "title": "Sync", "now": true}))).unwrap();
        app.handle(req(json!({"cmd": "stop"}))).unwrap();
        let saved = app.handle(req(json!({"cmd": "save"}))).unwrap();
        // Nothing listened here: that is the reason, and the microphone is not asked about.
        assert_eq!(app.state()["unwritten"], json!({"path": saved["saved"], "why": "Elg couldn't listen: the download wasn't finished."}));
    }

    #[cfg(unix)]
    #[test]
    fn a_second_meetings_notes_wait_for_the_firsts() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "set_writer", "text": json!({"by": "command", "command": "cat >/dev/null; sleep 30"}).to_string()}))).unwrap();
        let mut meeting = |title: &str| {
            app.handle(req(json!({"cmd": "start", "title": title, "now": true}))).unwrap();
            for at in 0..12 {
                let said = format!("We decided to ship part {at} of the pricing page on Friday, and Anna writes the announcement for it.");
                app.on_engine(&json!({"event": "segment", "at": at * 20, "chan": "system", "speaker": "Speaker 1", "text": said}).to_string());
            }
            app.handle(req(json!({"cmd": "stop"}))).unwrap();
            app.handle(req(json!({"cmd": "save"}))).unwrap()["saved"].as_str().unwrap().to_string()
        };
        let (first, second) = (meeting("One"), meeting("Two"));
        assert_eq!(app.state()["writing"]["path"], json!(first), "the first is not dropped for the second");
        app.handle(req(json!({"cmd": "stop_writing"}))).unwrap();
        assert_eq!(app.state()["writing"]["path"], json!(second));
    }

    #[cfg(unix)]
    #[test]
    fn where_memory_is_short_the_notes_make_way_for_a_meeting_and_come_after_it() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "set_writer", "text": json!({"by": "command", "command": "cat >/dev/null; sleep 30"}).to_string()}))).unwrap();
        app.handle(req(json!({"cmd": "start", "title": "One", "now": true}))).unwrap();
        for at in 0..12 {
            let said = format!("We decided to ship part {at} of the pricing page on Friday, and Anna writes the announcement for it.");
            app.on_engine(&json!({"event": "segment", "at": at * 20, "chan": "system", "speaker": "Speaker 1", "text": said}).to_string());
        }
        app.handle(req(json!({"cmd": "stop"}))).unwrap();
        let first = app.handle(req(json!({"cmd": "save"}))).unwrap()["saved"].clone();
        assert_eq!(app.state()["writing"]["path"], first);
        app.make_way(false);
        assert_eq!(app.state()["writing"]["path"], first, "with memory to spare they go on");
        app.make_way(true);
        assert_eq!(app.state()["writing"], Value::Null);
        assert_eq!(app.to_write.front().map(|p| json!(p)), Some(first.clone()), "they are not forgotten");
        app.write_next();
        assert_eq!(app.state()["writing"]["path"], first);
    }

    #[test]
    fn the_sentence_finished_after_the_stop_is_kept() {
        let t = tempfile::tempdir().unwrap();
        let (data, vault) = (t.path().join("data"), t.path().join("vault"));
        std::fs::create_dir_all(&vault).unwrap();
        let (tx, _rx) = mpsc::channel();
        let mut app = App::new(tx);
        app.handle(req(json!({"id": 1, "cmd": "open", "data_dir": data, "vault": vault}))).unwrap();
        app.handle(req(json!({"id": 2, "cmd": "start", "title": "Sync", "now": true}))).unwrap();
        assert!(app.on_engine(r#"{"event":"talking","chan":"system","on":true,"at":1.0}"#));
        app.handle(req(json!({"id": 3, "cmd": "stop"}))).unwrap();
        // The engine finishes the sentence after the stop.
        assert!(app.on_engine(r#"{"event":"heard","chan":"system"}"#));
        assert!(app.on_engine(r#"{"event":"segment","at":1.0,"chan":"system","speaker":"","text":"And that is the plan."}"#));
        assert_eq!(app.state()["segments"][0]["text"], "And that is the plan.");
        app.handle(req(json!({"id": 4, "cmd": "save"}))).unwrap();
    }

    #[test]
    fn an_engine_that_is_behind_after_the_stop_is_waited_for_while_it_answers() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "start", "title": "Sync", "now": true}))).unwrap();
        let long_ago = Instant::now().checked_sub(Duration::from_secs(60)).unwrap();
        app.draining = Some(long_ago);
        app.on_engine(r#"{"event":"lag","seconds":90}"#);
        assert!(app.draining.unwrap() > long_ago);
        // The app is told how much is left, and again when that is another minute.
        assert_eq!(app.state()["left"], 2);
        assert!(!app.on_engine(r#"{"event":"lag","seconds":80}"#));
        assert!(app.on_engine(r#"{"event":"lag","seconds":30}"#));
        assert_eq!(app.state()["left"], 0);
        app.draining = None;
        assert_eq!(app.state()["left"], json!(null));
    }

    #[test]
    fn words_on_their_way_are_told_to_the_app_and_are_not_the_transcript() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        // The app says the transcript is open before there is an engine to tell: the next one is started knowing.
        app.handle(req(json!({"id": 2, "cmd": "watching", "on": true}))).unwrap();
        assert!(app.watching);
        app.handle(req(json!({"id": 3, "cmd": "start", "title": "Sync", "now": true}))).unwrap();
        assert!(app.on_engine(r#"{"event":"saying","chan":"system","at":4.0,"text":"So the price"}"#));
        assert_eq!(app.state()["saying"], json!([{"speaker": "Speaker 1", "text": "So the price"}]));
        assert_eq!(app.state()["segments"], json!([]));
        assert!(app.on_engine(r#"{"event":"heard","chan":"system"}"#));
        assert!(app.on_engine(r#"{"event":"segment","at":4.0,"chan":"system","speaker":"","text":"So the price stays."}"#));
        assert_eq!(app.state()["saying"], json!([]));
        assert_eq!(app.state()["segments"][0]["text"], "So the price stays.");
        // How far behind the engine is shows nowhere: the app is not sent everything again for it.
        assert!(!app.on_engine(r#"{"event":"lag","seconds":0.4}"#));
        app.handle(req(json!({"id": 4, "cmd": "watching", "on": false}))).unwrap();
        assert!(!app.watching);
    }

    #[test]
    fn a_meeting_cut_off_by_a_crash_says_so() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        assert_eq!(app.state()["cut_off"], false);
        app.handle(req(json!({"id": 2, "cmd": "start", "title": "Sync", "now": true}))).unwrap();
        // Elg ends without stopping: the next start finds the meeting stopped, and says why.
        let again = opened(&t);
        assert_eq!(again.state()["phase"], "stopped");
        assert_eq!(again.state()["cut_off"], true);
    }

    #[test]
    fn a_download_says_how_far_it_has_got() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        assert!(app.state()["downloaded"].is_null());
        let models = t.path().join("data").join("models");
        std::fs::create_dir_all(&models).unwrap();
        std::fs::write(models.join("part"), vec![0u8; 3_000_000]).unwrap();
        app.models = "downloading";
        assert_eq!(app.state()["downloaded"], "3 MB");
    }

    /// A meeting that listens, with enough said in it to write notes from.
    fn said_enough(app: &mut App, title: &str) {
        app.handle(req(json!({"cmd": "start", "title": title, "now": true}))).unwrap();
        for at in 0..12 {
            let said = format!("We decided to ship part {at} of the pricing page on Friday, and Anna writes the announcement for it.");
            app.on_engine(&json!({"event": "segment", "at": at * 20, "chan": "system", "speaker": "Speaker 1", "text": said}).to_string());
        }
    }
    /// Such a meeting, saved: where its note is.
    fn saved_meeting(app: &mut App, title: &str) -> String {
        said_enough(app, title);
        app.handle(req(json!({"cmd": "stop"}))).unwrap();
        app.handle(req(json!({"cmd": "save"}))).unwrap()["saved"].as_str().unwrap().to_string()
    }
    /// What the app is told of the saved meeting it reads.
    fn read(app: &mut App, note: &str) -> Value {
        app.handle(req(json!({"cmd": "read_saved", "path": note}))).unwrap();
        app.state()["saved"].clone()
    }
    #[test]
    fn the_notes_of_a_saved_meeting_are_handed_to_the_app_as_they_are_copied_on_linux() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "start", "title": "Pricing", "now": true}))).unwrap();
        app.handle(req(json!({"cmd": "set_notes", "text": "- [ ] ask **Lena** about the tiers\n"}))).unwrap();
        app.on_engine(&json!({"event": "segment", "at": 5, "chan": "system", "speaker": "Speaker 1", "text": "We raise the price."}).to_string());
        app.handle(req(json!({"cmd": "stop"}))).unwrap();
        let note = app.handle(req(json!({"cmd": "save"}))).unwrap()["saved"].as_str().unwrap().to_string();
        let copied = app.handle(req(json!({"cmd": "copy_notes", "path": note}))).unwrap();
        let like = elg_core::copied::notes(&std::fs::read_to_string(&note).unwrap());
        assert_eq!(copied, json!({"html": like.html, "plain": like.plain}));
        // Formatted for what shows it, and plain with its marks; neither has the link to the transcript.
        let (html, plain) = (copied["html"].as_str().unwrap(), copied["plain"].as_str().unwrap());
        assert!(html.starts_with("<h1>Pricing</h1>") && html.contains("☐ ask <b>Lena</b> about the tiers") && !html.contains("transcript"), "{html}");
        assert!(plain.starts_with("Pricing\n\n") && plain.contains("- [ ] ask Lena about the tiers") && !plain.contains("[["), "{plain}");
        // From the page of its transcript they are the same notes.
        let transcript = elg_core::meeting::transcript_path(std::path::Path::new(&note));
        assert_eq!(app.handle(req(json!({"cmd": "copy_notes", "path": transcript}))).unwrap(), copied);
        // A note that is gone is said as on Linux.
        let gone = app.handle(req(json!({"cmd": "copy_notes", "path": t.path().join("vault").join("Gone.md")}))).unwrap_err();
        assert!(gone.starts_with("A file or folder I needed is gone."), "{gone}");
    }

    /// What is said above a saved meeting of its written notes, and whether "Write them now" goes with it.
    fn above(saved: &Value) -> (String, bool) { (saved["notes"].as_str().unwrap().to_string(), saved["write_now"] == true) }

    #[test]
    fn a_meeting_closed_before_it_was_started_waits_again_and_does_not_listen_yet() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "start", "title": "Ideas"}))).unwrap();
        app.handle(req(json!({"cmd": "set_notes", "text": "- pricing\n"}))).unwrap();
        let note = app.handle(req(json!({"cmd": "close"}))).unwrap()["saved"].as_str().unwrap().to_string();
        assert_eq!(read(&mut app, &note)["can_resume"], true);
        app.handle(req(json!({"cmd": "resume"}))).unwrap();
        let state = app.state();
        assert_eq!((&state["phase"], &state["title"], &state["notes"], &state["saved"]), (&json!("ready"), &json!("Ideas"), &json!("- pricing\n"), &Value::Null));
        assert!(app.since.is_none(), "its clock stands still until it is started");
        app.handle(req(json!({"cmd": "begin"}))).unwrap();
        assert_eq!(app.state()["phase"], "recording");
    }

    #[cfg(unix)]
    #[test]
    fn a_stop_can_be_undone_from_the_saved_meeting_while_its_note_is_as_elg_wrote_it() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "set_writer", "text": json!({"by": "command", "command": "cat >/dev/null; sleep 30"}).to_string()}))).unwrap();
        said_enough(&mut app, "Pricing");
        app.base = 95.0;
        app.handle(req(json!({"cmd": "stop"}))).unwrap();
        let stopped_at = app.base;
        let note = app.handle(req(json!({"cmd": "save"}))).unwrap()["saved"].as_str().unwrap().to_string();
        let transcript = elg_core::meeting::transcript_path(std::path::Path::new(&note));
        assert_eq!(app.state()["writing"]["path"], json!(note), "its notes are being written");
        // From the page of the note and from that of its transcript.
        assert_eq!(read(&mut app, &note)["can_resume"], true);
        assert_eq!(read(&mut app, transcript.to_str().unwrap()), json!({"path": transcript, "notes": "", "write_now": false, "can_resume": true}));
        app.handle(req(json!({"cmd": "resume"}))).unwrap();
        let state = app.state();
        assert_eq!((&state["phase"], &state["title"], state["segments"].as_array().map(Vec::len), &state["saved"]), (&json!("recording"), &json!("Pricing"), Some(12), &Value::Null));
        assert!(stopped_at >= 95.0 && app.base == stopped_at, "the clock goes on where it stopped: {} {stopped_at}", app.base);
        assert!(!std::path::Path::new(&note).exists() && !transcript.exists(), "the note is the meeting again");
        assert!(app.writing.is_none() && app.to_write.is_empty(), "and its notes are written when it is saved again");
        // Saved again it is the same note; once another meeting has been opened, it is a note like any other.
        app.handle(req(json!({"cmd": "stop"}))).unwrap();
        assert_eq!(app.handle(req(json!({"cmd": "save"}))).unwrap()["saved"], json!(note));
        assert_eq!(read(&mut app, &note)["can_resume"], true);
        app.handle(req(json!({"cmd": "start", "title": "Next"}))).unwrap();
        assert_eq!(app.state()["saved"]["can_resume"], false);
        app.handle(req(json!({"cmd": "close"}))).unwrap();
        assert_eq!(app.state()["saved"]["can_resume"], false);
        assert_eq!(app.handle(req(json!({"cmd": "resume"}))).unwrap_err(), "There is no stopped meeting to resume");
        assert_eq!((&app.state()["phase"], std::path::Path::new(&note).exists()), (&json!("idle"), true));
    }

    #[cfg(unix)]
    #[test]
    fn a_saved_meeting_says_where_its_notes_stand_and_notes_asked_for_do_not_wait_for_memory() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "set_writer", "text": json!({"by": "command", "command": "cat >/dev/null; sleep 30"}).to_string()}))).unwrap();
        // Other programs hold the memory the notes take: they wait, and can be had for the asking.
        app.held_by = |_, _| Some(Held::Memory);
        let first = saved_meeting(&mut app, "One");
        assert_eq!(app.state()["writing"], Value::Null);
        assert_eq!(above(&read(&mut app, &first)), ("I'll write these notes when there is enough memory free.".into(), true));
        // Elg was closed meanwhile, and has forgotten that they waited: they are still to be had.
        assert_eq!(above(&read(&mut opened(&t), &first)), ("I didn't get to write these notes.".into(), true));
        app.handle(req(json!({"cmd": "write_notes", "path": first}))).unwrap();
        assert_eq!(app.state()["writing"]["path"], json!(first), "asked for, they are written");
        assert!(app.to_write.is_empty(), "and wait no longer");
        assert_eq!(above(&app.state()["saved"]), ("Writing the notes: reading the meeting\u{2026}".into(), false));
        // Another meeting's wait their turn.
        app.held_by = |_, _| None;
        let second = saved_meeting(&mut app, "Two");
        assert_eq!(above(&read(&mut app, &second)), ("I'm writing another meeting's notes first. These come next.".into(), false));
        // While a meeting is on where there is no memory for both, asking changes nothing.
        app.held_by = |_, _| Some(Held::Meeting);
        app.handle(req(json!({"cmd": "stop_writing"}))).unwrap();
        app.handle(req(json!({"cmd": "start", "title": "Three", "now": true}))).unwrap();
        assert_eq!(above(&app.state()["saved"]), ("I'll write these notes when the meeting is over.".into(), false));
        app.handle(req(json!({"cmd": "write_notes", "path": second}))).unwrap();
        assert_eq!(app.state()["writing"], Value::Null);
        // Nothing in their way: they are written, and the app is told about how long is left, going by the last time.
        app.held_by = |_, _| None;
        std::fs::write(app.data_dir.join("notes-pace.json"), json!({"by": "_Written by your own command._", "read": 10, "seconds": 600}).to_string()).unwrap();
        app.write_next();
        let state = app.state();
        let left = state["writing"]["left"].as_str().expect("how long is left");
        assert!(left.starts_with("About ") && left.ends_with(" minutes left."), "{left}");
        assert_eq!(state["saved"]["notes"], json!(format!("Writing the notes: reading the meeting\u{2026} {left}")));
        // The transcript is not the place for any of it.
        let transcript = elg_core::meeting::transcript_path(std::path::Path::new(&second));
        assert_eq!(above(&read(&mut app, transcript.to_str().unwrap())), ("".into(), false));
    }

    #[cfg(unix)]
    #[test]
    fn notes_that_are_done_come_with_what_a_notification_says_of_them() {
        let t = tempfile::tempdir().unwrap();
        let (data, vault) = (t.path().join("data"), t.path().join("vault"));
        std::fs::create_dir_all(&vault).unwrap();
        let (tx, rx) = mpsc::channel();
        let mut app = App::new(tx);
        app.handle(req(json!({"cmd": "open", "data_dir": data, "vault": vault}))).unwrap();
        app.handle(req(json!({"cmd": "set_writer", "text": json!({"by": "command", "command": "cat >/dev/null; printf '### Decisions\\n- The pricing page ships on Friday.\\n'"}).to_string()}))).unwrap();
        let note = saved_meeting(&mut app, "Pricing");
        assert_eq!(above(&read(&mut app, &note)), ("Writing the notes: reading the meeting\u{2026}".into(), false));
        // As the service does with what the writer sends.
        loop {
            match rx.recv_timeout(Duration::from_secs(10)).expect("the notes are written") {
                Msg::Written(_, elg_core::writer::Progress::More(piece)) => app.writing.as_mut().unwrap().text.push_str(&piece),
                Msg::Written(_, elg_core::writer::Progress::Done(_)) => break,
                _ => {}
            }
        }
        let event = app.notes_done().unwrap();
        assert_eq!((&event["event"], &event["path"], &event["ok"], &event["error"]), (&json!("written"), &json!(note), &json!(true), &Value::Null));
        assert!(std::fs::read_to_string(&note).unwrap().contains("- The pricing page ships on Friday."));
        // For an app whose window is not in front: what the notification says, and it opens the note.
        assert_eq!(event["ready"], json!({"title": "The notes are ready", "body": "Pricing"}));
        // The line above the meeting has nothing more to say, before the app has read the note again.
        assert_eq!(above(&app.state()["saved"]), (String::new(), false));
        assert_eq!(above(&read(&mut app, &note)), ("".into(), false));
    }

    /// From here on Elg downloads with this shell script in place of its own.
    #[cfg(unix)]
    fn fetching(app: &mut App, script: &str) {
        std::fs::create_dir_all(&app.data_dir).unwrap();
        std::fs::write(app.data_dir.join("fetch.sh"), script).unwrap();
        app.download = elg_core::welcome::Download::with(|models| { let mut c = std::process::Command::new("sh"); c.arg(models.parent()?.join("fetch.sh")); Some(c) });
    }
    /// What Elg tells of the download once it has ended, looked at as often as it takes.
    #[cfg(unix)]
    fn ended(app: &mut App) -> Option<Value> {
        for _ in 0..400 { if let (true, remark) = app.follow_download(Instant::now()) { return remark } thread::sleep(Duration::from_millis(25)) }
        panic!("the download never ended")
    }

    #[cfg(unix)]
    #[test]
    fn the_download_says_how_far_it_is_why_it_stopped_and_that_it_is_done() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        let state = app.state();
        assert_eq!((&state["downloading"], &state["download_stopped"]), (&Value::Null, &Value::Null));
        // A copy without its script: pressing the button says so.
        assert_eq!(app.handle(req(json!({"cmd": "get_models"}))).unwrap_err(), "This copy of Elg is incomplete. Install it again from elg.michelli.no.");
        // The line goes down in the middle of it.
        fetching(&mut app, "echo 'curl: (6) Could not resolve host: github.com' >&2; sleep 0.2; exit 1");
        app.handle(req(json!({"cmd": "get_models"}))).unwrap();
        let state = app.state();
        assert_eq!(state["models"], "downloading");
        assert!(state["downloading"].as_str().is_some_and(|said| said.starts_with("Downloading\u{2026} 0 MB of ")), "the button says how much of how much: {}", state["downloading"]);
        let stopped = "The download stopped. This computer seems to be offline. I'll try again in a few minutes.";
        assert_eq!(ended(&mut app), Some(said("download_stopped", stopped)));
        let state = app.state();
        assert_eq!((&state["models"], &state["downloading"], &state["download_stopped"]), (&json!("failed"), &Value::Null, &json!(stopped)), "it stays until the download goes on");
        // A few minutes on Elg takes it up again by itself; what stops then is not said again.
        let later = Instant::now() + elg_core::welcome::AGAIN;
        assert_eq!(app.follow_download(later), (true, None));
        let state = app.state();
        assert_eq!((&state["models"], &state["download_stopped"]), (&json!("downloading"), &Value::Null));
        while app.download.running() { app.follow_download(later); thread::sleep(Duration::from_millis(25)) }
        assert_eq!((app.state()["models"].clone(), app.state()["download_stopped"].clone()), (json!("failed"), Value::Null), "the tries Elg makes by itself are made quietly");
        // A computer with nothing to download with: the sentence is core's, with what to type where that is known.
        fetching(&mut app, "echo 'nothing to download with: this computer has neither curl nor wget.' >&2; exit 1");
        app.handle(req(json!({"cmd": "get_models"}))).unwrap();
        let told = ended(&mut app).unwrap();
        assert_eq!(told["about"], "download_stopped");
        assert!(told["text"].as_str().unwrap().contains("This computer has nothing to download with."), "{told}");
        assert_eq!(app.state()["download_stopped"], told["text"]);
        // Asked for again it goes on, and when all of it is here Elg says so.
        fetching(&mut app, "exit 0");
        app.handle(req(json!({"cmd": "get_models"}))).unwrap();
        assert_eq!(app.state()["download_stopped"], Value::Null);
        assert_eq!(ended(&mut app), Some(said("ready", "Elg is ready.")));
        assert_eq!((app.state()["models"].clone(), app.state()["downloading"].clone()), (json!("ready"), Value::Null));
    }

    #[test]
    fn the_welcome_page_says_that_a_meeting_can_be_held_while_the_rest_downloads() {
        let t = tempfile::tempdir().unwrap();
        let (data, vault) = (t.path().join("data"), t.path().join("vault"));
        std::fs::create_dir_all(&vault).unwrap();
        let mut app = App::new(mpsc::channel().0);
        app.handle(req(json!({"cmd": "welcome", "data_dir": data, "path": t.path().join("Elg"), "engine": "engine"}))).unwrap();
        app.handle(req(json!({"cmd": "open", "data_dir": data, "vault": vault, "engine": "engine"}))).unwrap();
        app.models = "downloading";
        assert_eq!(app.welcome_moved().unwrap()["lead"], "You can hold a meeting now. The rest downloads while you talk.");
    }

    #[test]
    fn a_calendar_given_in_settings_is_read_at_once_and_said() {
        let t = tempfile::tempdir().unwrap();
        let (data, vault) = (t.path().join("data"), t.path().join("vault"));
        std::fs::create_dir_all(&vault).unwrap();
        let (tx, rx) = mpsc::channel();
        let mut app = App::new(tx);
        app.handle(req(json!({"id": 1, "cmd": "open", "data_dir": data, "vault": vault}))).unwrap();
        let settings = json!({"calendar": t.path().join("nowhere.ics")}).to_string();
        app.handle(req(json!({"id": 2, "cmd": "set_settings", "text": settings}))).unwrap();
        let said = rx.iter().take(20).find_map(|m| match m { Msg::Said(about, text) => Some((about, text)), _ => None });
        assert_eq!(said, Some(("calendar", "There's no calendar file there. Check the path.".to_string())));
        // The same calendar again is not read and said again.
        app.handle(req(json!({"id": 3, "cmd": "set_settings", "text": settings}))).unwrap();
        assert!(rx.recv_timeout(Duration::from_millis(300)).into_iter().all(|m| !matches!(m, Msg::Said(..))));
    }

    #[test]
    fn an_update_installs_only_when_signed_and_no_meeting_is_open() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        assert!(app.handle(req(json!({"cmd": "update_now"}))).is_err(), "nothing newer: nothing to install");
        app.newer = Some(elg_core::update::Newer { version: "99.0.0".into(), signed: false });
        assert!(app.handle(req(json!({"cmd": "update_now"}))).is_err(), "not signed: the website, not the app");
        app.newer = Some(elg_core::update::Newer { version: "99.0.0".into(), signed: true });
        assert_eq!(app.state()["update_waits"], Value::Null, "nothing in the way yet");
        app.handle(req(json!({"cmd": "start", "title": "Sync", "now": true}))).unwrap();
        let meeting = "You can update once the meeting is closed and its notes are written.";
        assert_eq!(app.state()["update_waits"], meeting, "the button says why it is greyed");
        assert_eq!(app.handle(req(json!({"cmd": "update_now"}))).unwrap_err(), meeting);
        assert!(!app.updating);
        // The first download is another reason, and is said as one.
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.newer = Some(elg_core::update::Newer { version: "99.0.0".into(), signed: true });
        app.models = "downloading";
        let download = "You can update once the download is finished.";
        assert_eq!(app.state()["update_waits"], download);
        assert_eq!(app.handle(req(json!({"cmd": "update_now"}))).unwrap_err(), download, "not in the middle of fetching the models");
    }

    #[test]
    fn a_side_that_gives_no_sound_for_a_minute_is_told_in_whole_minutes_until_its_first_sound() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "start", "title": "Sync", "now": true}))).unwrap();
        let engine = |app: &mut App, ev: Value| app.on_engine(&ev.to_string());
        for chan in ["mic", "system"] { for on in [true, false] { engine(&mut app, json!({"event": "talking", "chan": chan, "on": on, "at": 1.0})); } }
        let heard = app.state()["hears"].clone();
        assert_eq!((&heard["you"], &heard["call"], &heard["room"], &heard["no_sound"]), (&json!("before"), &json!("before"), &json!(false), &json!([null, null])));
        // The call gives no sound at all from 100 seconds in, while you go on talking.
        assert!(engine(&mut app, json!({"event": "silent", "chan": "system", "on": true, "at": 100.0})), "the app is told");
        app.store.as_mut().unwrap().set_elapsed(159.0);
        assert_eq!(app.state()["hears"]["no_sound"], json!([null, null]), "not yet a minute");
        app.store.as_mut().unwrap().set_elapsed(100.0 + 3.0 * 60.0 + 59.0);
        let quiet = app.state()["hears"].clone();
        assert_eq!((&quiet["call"], &quiet["no_sound"]), (&json!("before"), &json!([null, 3])), "it was heard, and that stands");
        // Each side as it is drawn, in the words the Linux app has: the apps decide nothing.
        assert_eq!(quiet["sides"], json!([{"name": "You", "ring": "whole", "says": "You: heard"}, {"name": "Call", "ring": "dotted", "says": "Call: no sound for 3 min"}]));
        assert!(engine(&mut app, json!({"event": "silent", "chan": "system", "on": false, "at": 340.0})));
        let again = app.state()["hears"].clone();
        assert_eq!((&again["no_sound"], &again["sides"][1]), (&json!([null, null]), &json!({"name": "Call", "ring": "whole", "says": "Call: heard"})), "whole again at its first sound");
        // The microphone, muted at the headset while somebody on the call talks.
        engine(&mut app, json!({"event": "silent", "chan": "mic", "on": true, "at": 340.0}));
        engine(&mut app, json!({"event": "talking", "chan": "system", "on": true, "at": 341.0}));
        app.store.as_mut().unwrap().set_elapsed(401.0);
        let muted = app.state()["hears"].clone();
        assert_eq!(muted["no_sound"], json!([1, null]));
        assert_eq!(muted["sides"], json!([{"name": "You", "ring": "dotted", "says": "You: no sound for 1 min"}, {"name": "Call", "ring": "filled", "says": "Call: speaking now"}]));
    }

    /// What Elg has to tell just now, as it goes to the app.
    fn told(rx: &mpsc::Receiver<Msg>) -> Vec<Value> {
        rx.try_iter().filter_map(|m| match m { Msg::Said(about, text) => Some(said(about, &text)), _ => None }).collect()
    }

    #[test]
    fn what_elg_says_once_names_which_remark_it_is() {
        let t = tempfile::tempdir().unwrap();
        let (data, vault) = (t.path().join("data"), t.path().join("vault"));
        std::fs::create_dir_all(&vault).unwrap();
        let (tx, rx) = mpsc::channel();
        let mut app = App::new(tx);
        // An engine of the user's own that is not where they said.
        app.handle(req(json!({"cmd": "open", "data_dir": data, "vault": vault, "engine": t.path().join("no-engine")}))).unwrap();
        app.handle(req(json!({"cmd": "start", "title": "Sync", "now": true}))).unwrap();
        let about = |events: Vec<Value>| events.iter().map(|e| (e["event"].as_str().unwrap().to_string(), e["about"].as_str().unwrap_or("nothing").to_string(), e["text"].as_str().unwrap().split(['.', ',']).next().unwrap().to_string())).collect::<Vec<_>>();
        let one = |about: &str, begins: &str| vec![("said".to_string(), about.to_string(), begins.to_string())];
        assert_eq!(about(told(&rx)), one("not_started", "The transcription didn't start"));
        app.on_engine(r#"{"event":"fell_back","why":"timed out"}"#);
        assert_eq!(about(told(&rx)), one("transcribing_here", "The transcription service didn't answer"));
        // The call talks, and two minutes in nothing has come from the microphone.
        assert_eq!(app.unheard(), None);
        for on in [true, false].repeat(5) { app.on_engine(&json!({"event": "talking", "chan": "system", "on": on, "at": 1.0}).to_string()); }
        app.store.as_mut().unwrap().set_elapsed(121.0);
        assert_eq!(about(app.unheard().into_iter().collect()), one("unheard", "I hear the call"));
        assert_eq!(app.unheard(), None, "once in a meeting");
        // The engine ended and nobody asked it to.
        let (which, text) = app.engine_ended().unwrap();
        assert_eq!(about(vec![said(which, text)]), one("not_listening", "I've stopped listening"));
        // Norwegian is spoken, and what writes it down is not here.
        let t = tempfile::tempdir().unwrap();
        let (data, vault) = (t.path().join("data"), t.path().join("vault"));
        std::fs::create_dir_all(&vault).unwrap();
        let (tx, rx) = mpsc::channel();
        let mut app = App::new(tx);
        app.handle(req(json!({"cmd": "open", "data_dir": data, "vault": vault}))).unwrap();
        elg_core::Transcriber { languages: vec!["no".into(), "en".into()], ..Default::default() }.save(&data).unwrap();
        app.handle(req(json!({"cmd": "start", "title": "Sync", "now": true}))).unwrap();
        assert_eq!(about(told(&rx)), one("no_norwegian", "Norwegian isn't downloaded yet"));
    }

    fn opened(t: &tempfile::TempDir) -> App {
        let (data, vault) = (t.path().join("data"), t.path().join("vault"));
        std::fs::create_dir_all(&vault).unwrap();
        let (tx, _rx) = mpsc::channel();
        let mut app = App::new(tx);
        app.handle(req(json!({"id": 1, "cmd": "open", "data_dir": data, "vault": vault}))).unwrap();
        app
    }

    #[test]
    fn the_first_meeting_waits_for_a_folder_and_speech() {
        let t = tempfile::tempdir().unwrap();
        let (data, vault) = (t.path().join("data"), t.path().join("vault"));
        std::fs::create_dir_all(&vault).unwrap();
        let (tx, rx) = mpsc::channel();
        let mut app = App::new(tx);
        let hello = |app: &mut App, engine: &str, had: bool| app.handle(req(json!({"cmd": "welcome", "data_dir": data, "path": t.path().join("Elg"), "engine": engine, "all": had}))).unwrap()["welcome"].clone();
        assert_eq!(hello(&mut app, "", false), true);
        assert!(matches!(rx.recv_timeout(Duration::from_secs(5)), Ok(Msg::Welcome)), "it is looked at by itself");
        let view = app.welcome_moved().unwrap();
        assert_eq!((view["items"][0]["state"].as_str(), view["can_start"].as_bool()), (Some("now"), Some(false)));
        assert!(app.welcome_moved().is_none(), "nothing new to tell");
        app.handle(req(json!({"cmd": "open", "data_dir": data, "vault": vault}))).unwrap();
        assert_eq!(app.welcome_moved().unwrap()["items"][0]["state"], "done");
        assert!(app.handle(req(json!({"cmd": "start", "now": true}))).unwrap_err().starts_with("Speech isn't here yet."));
        assert_eq!(app.state()["phase"], "idle");
        // Opened again with speech there: the page is still the one to show, until the first meeting.
        let mut app = App::new(mpsc::channel().0);
        assert_eq!(hello(&mut app, "engine", true), true);
        app.handle(req(json!({"cmd": "open", "data_dir": data, "vault": vault, "engine": "/nowhere/engine"}))).unwrap();
        app.handle(req(json!({"cmd": "start"}))).unwrap();
        assert!(app.welcome.is_none());
        assert_eq!(app.welcome_moved(), Some(Value::Null), "the app is told that it is over");
        assert_eq!(hello(&mut App::new(mpsc::channel().0), "", true), false);
    }

    #[test]
    fn notes_the_user_goes_on_without_listening_for_are_only_typed() {
        let t = tempfile::tempdir().unwrap();
        let mut app = App::new(mpsc::channel().0);
        let vault = t.path().join("vault");
        std::fs::create_dir_all(&vault).unwrap();
        app.handle(req(json!({"cmd": "welcome", "data_dir": t.path().join("data")}))).unwrap();
        app.handle(req(json!({"cmd": "open", "data_dir": t.path().join("data"), "vault": vault}))).unwrap();
        app.handle(req(json!({"cmd": "welcome_done"}))).unwrap();
        app.handle(req(json!({"cmd": "start", "now": true}))).unwrap();
        assert_eq!(app.state()["phase"], "recording");
    }

    #[test]
    fn the_apps_list_what_is_to_do_and_tick_it_and_show_who_is_heard() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        let dir = t.path().join("vault").join("Meetings");
        std::fs::create_dir_all(&dir).unwrap();
        let note = dir.join(format!("{} Sync.md", elg_core::calendar::now().format("%Y-%m-%d")));
        std::fs::write(&note, "# Sync\n\n## Notes\n\n### Action items\n- [ ] Me: send the offer\n").unwrap();
        let todo = app.state()["todo"].clone();
        assert_eq!((&todo[0]["what"], &todo[0]["day"], &todo[0]["mine"]), (&json!("Send the offer"), &json!("Today"), &json!(true)));
        assert_eq!(todo[0]["beside"], todo[0]["title"], "a short name is shown whole");
        app.handle(req(json!({"cmd": "tick_todo", "name": todo[0]["key"]}))).unwrap();
        assert!(std::fs::read_to_string(&note).unwrap().contains("- [x] Me: send the offer"));
        assert_eq!(app.state()["todo"][0]["done"], true);
        app.handle(req(json!({"cmd": "start", "title": "Next", "now": true}))).unwrap();
        app.on_engine(&json!({"event": "talking", "chan": "mic", "on": true, "at": 1.0}).to_string());
        let state = app.state();
        assert_eq!((&state["hears"]["you"], &state["hears"]["call"], &state["todo"]), (&json!("now"), &json!("not_yet"), &json!([])));
    }

    #[test]
    fn a_meeting_saved_before_the_model_came_waits_for_it() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        std::fs::write(t.path().join("data").join("models-wanted"), "").unwrap();
        app.handle(req(json!({"cmd": "start", "title": "Early", "now": true}))).unwrap();
        for at in 0..12 {
            let said = format!("We decided to ship part {at} of the pricing page on Friday, and Anna writes the announcement for it.");
            app.on_engine(&json!({"event": "segment", "at": at * 20, "chan": "system", "speaker": "Speaker 1", "text": said}).to_string());
        }
        app.handle(req(json!({"cmd": "stop"}))).unwrap();
        let saved = app.handle(req(json!({"cmd": "save"}))).unwrap()["saved"].clone();
        let state = app.state();
        assert_eq!((&state["waiting"]["paths"], &state["unwritten"]), (&json!([saved]), &Value::Null));
        // Asked for in the meantime, the user is told the same.
        assert!(app.handle(req(json!({"cmd": "write_notes", "path": saved}))).unwrap_err().contains("when the download is finished"));
        // It has come (here: somebody else writes them).
        app.handle(req(json!({"cmd": "set_writer", "text": json!({"by": "command", "command": "cat >/dev/null; sleep 5"}).to_string()}))).unwrap();
        app.write_waiting();
        assert_eq!(app.state()["writing"]["path"], saved);
    }

    #[test]
    fn two_voices_become_one_person_only_once_the_user_has_said_so() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "start", "title": "Sync", "now": true}))).unwrap();
        for (at, who, said) in [(5, "Speaker 1", "We raise the price."), (20, "Speaker 2", "Not before January."), (40, "Speaker 1", "Then January it is.")] {
            app.on_engine(&json!({"event": "segment", "at": at, "chan": "system", "speaker": who, "text": said}).to_string());
        }
        app.handle(req(json!({"cmd": "stop"}))).unwrap();
        let path = app.handle(req(json!({"cmd": "save"}))).unwrap()["saved"].as_str().unwrap().to_string();
        let mut rename = |old: &str, name: &str, sure: bool| app.handle(req(json!({"cmd": "rename_speaker", "path": path, "old": old, "name": name, "sure": sure}))).unwrap();
        // A name nobody has yet is given at once.
        assert_eq!(rename("Speaker 1", "Anna", false), json!({"renamed": 2, "tell": "Changed to Anna."}));
        // Somebody else's is asked about first, and nothing is changed meanwhile.
        let asked = json!({"ask": {"title": "Speaker 2 and Anna become one person", "text": "This can't be undone.", "yes": "Rename"}});
        assert_eq!(rename("Speaker 2", " Anna ", false), asked);
        assert_eq!(rename("Speaker 2", "Anna", false), asked);
        assert_eq!(rename("Speaker 2", "Anna", true), json!({"renamed": 1, "tell": "Speaker 2 and Anna are one person now."}));
    }

    #[test]
    fn a_name_and_a_word_wait_for_the_notes_that_are_being_written() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "set_writer", "text": json!({"by": "command", "command": "cat >/dev/null; sleep 5"}).to_string()}))).unwrap();
        app.handle(req(json!({"cmd": "start", "title": "Sync", "now": true}))).unwrap();
        for at in 0..12 {
            let said = format!("We decided to ship part {at} of the pricing page in January, and Lina writes the announcement for it.");
            app.on_engine(&json!({"event": "segment", "at": at * 20, "chan": "system", "speaker": "Speaker 1", "text": said}).to_string());
        }
        app.handle(req(json!({"cmd": "stop"}))).unwrap();
        let note = app.handle(req(json!({"cmd": "save"}))).unwrap()["saved"].as_str().unwrap().to_string();
        assert_eq!(app.state()["writing"]["path"], note, "the notes are on their way");
        // They were asked for with the old name and the old word, and would bring both back.
        let transcript = elg_core::meeting::transcript_path(std::path::Path::new(&note));
        for page in [json!(note), json!(transcript)] {
            for cmd in ["rename_speaker", "put_right"] {
                let old = if cmd == "put_right" { "January" } else { "Speaker 1" };
                assert_eq!(app.handle(req(json!({"cmd": cmd, "path": page, "old": old, "name": "Anna"}))).unwrap_err(), elg_core::heard::WAIT);
            }
        }
        app.handle(req(json!({"cmd": "stop_writing"}))).unwrap();
        let renamed = app.handle(req(json!({"cmd": "rename_speaker", "path": note, "old": "Speaker 1", "name": "Anna"}))).unwrap();
        assert_eq!(renamed["tell"], "Changed to Anna.");
    }

    #[test]
    fn the_apps_get_the_keys_and_the_commands_that_can_be_used_now() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        std::fs::write(t.path().join("data").join(elg_core::keys::FILE), r#"[{"key": "f2 f3", "command": "transcript"}, {"key": "x", "command": "new"}]"#).unwrap();
        let keys = app.handle(req(json!({"cmd": "keymap"}))).unwrap();
        assert!(keys["keys"].as_array().unwrap().contains(&json!({"keys": ["f2", "f3"], "command": "transcript"})));
        assert_eq!(keys["shown"]["transcript"], "F2 F3");
        assert_eq!(keys["wrong"].as_array().unwrap().len(), 1);

        let ids = |v: Value| v["commands"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let idle = ids(app.handle(req(json!({"cmd": "commands"}))).unwrap());
        assert!(idle.contains(&"new".into()) && !idle.contains(&"transcript".into()));
        app.handle(req(json!({"cmd": "start", "title": "Sync"}))).unwrap();
        let found = app.handle(req(json!({"cmd": "commands", "query": "transcript"}))).unwrap();
        assert_eq!(found["commands"], json!([{"id": "transcript", "title": "Show or hide the transcript", "key": "F2 F3", "note": false}]));
    }

    #[test]
    fn the_list_of_commands_hides_what_cannot_be_used_where_the_app_is() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        let listed = |app: &mut App, on: bool| app.handle(req(json!({"cmd": "commands", "on": on}))).unwrap()["commands"].as_array().unwrap().iter()
            .map(|c| c["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let has = |ids: &[String], id: &str| ids.iter().any(|listed| listed == id);
        // Only the Linux app runs these so far.
        let linux = cfg!(target_os = "linux");
        // The home screen: nothing that is done with a note, and nothing of a meeting.
        let home = listed(&mut app, false);
        for id in ["said", "note-copy", "write", "resume", "voice", "people", "leave-notes"] { assert!(!has(&home, id), "{id} on the home screen") }
        assert_eq!(has(&home, "check"), linux);
        // A meeting that listens.
        app.handle(req(json!({"cmd": "start", "title": "Pricing", "now": true}))).unwrap();
        app.on_engine(&json!({"event": "segment", "at": 5, "chan": "system", "speaker": "Speaker 1", "text": "We raise the price."}).to_string());
        let listening = listed(&mut app, false);
        for id in ["note-copy", "write", "resume"] { assert!(!has(&listening, id), "{id} while Elg listens") }
        assert!(has(&listening, "said"));
        for id in ["voice", "people", "leave-notes", "check"] { assert_eq!(has(&listening, id), linux, "{id} while Elg listens") }
        // Stopped: it can go on.
        app.handle(req(json!({"cmd": "stop"}))).unwrap();
        let stopped = listed(&mut app, false);
        assert!(has(&stopped, "resume") && has(&stopped, "said") && !has(&stopped, "voice") && !has(&stopped, "note-copy"), "{stopped:?}");
        // Saved, and on screen: what is done with the note comes first, and is marked; what was said can be shown, and the stop undone.
        let note = app.handle(req(json!({"cmd": "save"}))).unwrap()["saved"].as_str().unwrap().to_string();
        app.handle(req(json!({"cmd": "read_saved", "path": note}))).unwrap();
        let saved = app.handle(req(json!({"cmd": "commands", "on": true}))).unwrap()["commands"].clone();
        assert_eq!((&saved[0]["id"], &saved[0]["note"]), (&json!("write"), &json!(true)));
        assert!(saved.as_array().unwrap().iter().any(|c| c["id"] == "said" && c["note"] == false));
        let saved = listed(&mut app, true);
        for id in ["note-copy", "said", "resume"] { assert!(has(&saved, id), "{id} on a saved meeting") }
        for id in ["voice", "people", "leave-notes"] { assert!(!has(&saved, id), "{id} on a saved meeting") }
        // The app back on the home screen.
        let home = listed(&mut app, false);
        for id in ["said", "note-copy", "write", "resume"] { assert!(!has(&home, id), "{id} on the home screen") }
        // Once the note is no longer as Elg wrote it, the stop stays.
        std::fs::write(&note, format!("{}\nMore.\n", std::fs::read_to_string(&note).unwrap())).unwrap();
        let changed = listed(&mut app, true);
        assert!(!has(&changed, "resume") && has(&changed, "note-copy"), "{changed:?}");
        // Closed before it was started, or nothing heard: there are no notes to write, nobody to name, and no transcript.
        app.handle(req(json!({"cmd": "start", "title": "Ideas"}))).unwrap();
        app.handle(req(json!({"cmd": "set_notes", "text": "- pricing\n"}))).unwrap();
        let note = app.handle(req(json!({"cmd": "close"}))).unwrap()["saved"].as_str().unwrap().to_string();
        app.handle(req(json!({"cmd": "read_saved", "path": note}))).unwrap();
        let unheard = listed(&mut app, true);
        for id in ["write", "note-transcript", "note-rename", "note-questions"] { assert!(!has(&unheard, id), "{id} of a meeting in which nothing was said") }
        for id in ["note-word", "note-copy", "note-open", "note-download", "note-follow-up"] { assert!(has(&unheard, id), "{id} of a meeting in which nothing was said") }
    }

    #[test]
    fn past_the_hour_the_apps_are_given_a_time_as_a_clock_shows_it() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "start", "title": "Long", "now": true}))).unwrap();
        app.on_engine(&json!({"event": "segment", "at": 7158, "chan": "system", "speaker": "Speaker 1", "text": "We raise the price."}).to_string());
        (app.base, app.since) = (7158.0, None);
        let state = app.state();
        assert_eq!((&state["elapsed"], &state["segments"][0]["at"]), (&json!("1:59:18"), &json!("1:59:18")));
    }

    #[test]
    fn the_keymap_file_is_made_once_and_never_replaced() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        let path = app.handle(req(json!({"cmd": "keymap_file"}))).unwrap()["path"].as_str().unwrap().to_string();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), elg_core::keys::EXAMPLE);
        std::fs::write(&path, "[]").unwrap();
        app.handle(req(json!({"cmd": "keymap_file"}))).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[]");
    }

    #[test]
    fn a_follow_up_listens_like_any_new_meeting() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "start", "title": "Sync", "now": true}))).unwrap();
        app.base = 60.0;
        app.handle(req(json!({"cmd": "stop"}))).unwrap();
        let saved = app.handle(req(json!({"cmd": "save"}))).unwrap();
        app.handle(req(json!({"cmd": "follow_up", "paths": [saved["saved"]], "now": true}))).unwrap();
        assert_eq!(app.state()["phase"], "recording");
        assert!(app.since.is_some(), "the clock and the engine are started");
        assert!(app.elapsed() < 5.0);
    }

    #[test]
    fn a_word_is_counted_put_right_and_forgotten_from_the_app() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "start", "title": "Sync", "now": true}))).unwrap();
        app.on_engine(&json!({"event": "segment", "at": 1.0, "chan": "system", "speaker": "", "text": "We decided to call Helgerod."}).to_string());
        app.handle(req(json!({"cmd": "stop"}))).unwrap();
        let note = app.handle(req(json!({"cmd": "save"}))).unwrap()["saved"].as_str().unwrap().to_string();
        app.writing = None;
        let ask = |app: &mut App, cmd: &str| app.handle(req(json!({"cmd": cmd, "path": note, "old": "helgerod", "name": "Helgevold", "all": true})));
        let n = ask(&mut app, "word_times").unwrap()["times"].as_u64().unwrap();
        assert!(n >= 2, "in the transcript and in the note: {n}");
        assert_eq!(app.state()["words"], json!([]));
        assert_eq!(ask(&mut app, "put_right").unwrap()["times"], n);
        assert_eq!(ask(&mut app, "word_times").unwrap()["times"], 0);
        assert_eq!(app.state()["words"], json!([{"heard": "helgerod", "right": "Helgevold"}]));
        assert!(app.handle(req(json!({"cmd": "put_right", "path": note, "old": "a|b", "name": "c"}))).is_err());
        app.handle(req(json!({"cmd": "forget_word", "name": "Helgerod"}))).unwrap();
        assert_eq!(app.state()["words"], json!([]));
        assert_eq!(app.handle(req(json!({"cmd": "questions", "path": note}))).unwrap()["keeps"], false);
    }

    #[test]
    fn who_was_that_is_answered_with_what_was_said_and_the_names_it_may_be() {
        let t = tempfile::tempdir().unwrap();
        let (data, vault) = (t.path().join("data"), t.path().join("vault"));
        std::fs::create_dir_all(&vault).unwrap();
        let mut app = App::new(mpsc::channel().0);
        app.handle(req(json!({"cmd": "open", "data_dir": data, "vault": vault}))).unwrap();
        app.handle(req(json!({"cmd": "start", "title": "Sync", "now": true}))).unwrap();
        app.handle(req(json!({"cmd": "add_people", "name": "Kari, Lina"}))).unwrap();
        for (at, said) in [(20.0, "We go ahead in January."), (40.0, "And who writes to Nordvik?")] {
            app.on_engine(&json!({"event": "segment", "at": at, "chan": "system", "speaker": "", "text": said}).to_string());
        }
        // The one that spoke last, or the one it was asked about.
        let asked = app.handle(req(json!({"cmd": "who_was_that"}))).unwrap();
        assert_eq!((&asked["voice"], &asked["names"]), (&json!("And who writes to Nordvik?"), &json!(["Kari", "Lina"])));
        let asked = app.handle(req(json!({"cmd": "who_was_that", "since": 20.0}))).unwrap();
        assert_eq!(asked["voice"], "We go ahead in January.");
        // Nothing of it is written down yet: only the names.
        assert_eq!(app.handle(req(json!({"cmd": "who_was_that", "since": 90.0}))).unwrap()["voice"], json!(null));
    }

    #[test]
    fn questions_from_a_saved_meeting_go_into_the_folder_only_when_added() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "start", "title": "Sync", "now": true}))).unwrap();
        for (by, text) in [("Kari", "How long is the notice period?"), ("Lina", "Three months."), ("Kari", "Do you support single sign-on?")] {
            assert!(app.on_engine(&json!({"event": "segment", "at": 1.0, "chan": "system", "speaker": by, "text": text}).to_string()));
        }
        app.handle(req(json!({"cmd": "stop"}))).unwrap();
        let note = app.handle(req(json!({"cmd": "save"}))).unwrap()["saved"].clone();
        let dir = t.path().join("vault/Q&A");
        assert!(!dir.exists(), "the app never makes the folder by itself");

        let list = |app: &mut App| app.handle(req(json!({"cmd": "questions", "path": note}))).unwrap()["questions"].clone();
        let l = list(&mut app);
        assert_eq!((&l[0]["question"], &l[0]["said"], &l[0]["said_by"], &l[0]["have"]), (&json!("How long is the notice period?"), &json!("Three months."), &json!("Lina"), &json!("nothing")));
        assert_eq!((&l[1]["said"], &l[1]["have"]), (&json!(""), &json!("nothing")));

        app.handle(req(json!({"cmd": "add_question", "path": note, "name": "How long is the notice period?", "text": "Three months, from the 1st."}))).unwrap();
        app.handle(req(json!({"cmd": "add_question", "path": note, "name": "Do you support single sign-on?"}))).unwrap();
        let l = list(&mut app);
        assert_eq!((&l[0]["have"], &l[1]["have"]), (&json!("answer"), &json!("open")));
        assert!(l[0]["entry"].as_str().unwrap().ends_with(".md"));
        // It can be looked up at once, and the one without an answer waits on the home screen.
        let hits = app.handle(req(json!({"cmd": "search", "query": "notice"}))).unwrap();
        assert_eq!(hits["hits"][0]["excerpt"], "Three months, from the 1st.");
        assert_eq!((&hits["hits"][0]["title"], &hits["hits"][0]["beside"]), (&json!("How long is the notice period?"), &json!("Q&A")));
        // The meeting itself is listed by its name, with its day beside it.
        let hits = app.handle(req(json!({"cmd": "search", "query": ""}))).unwrap();
        assert!(hits["hits"].as_array().unwrap().iter().any(|h| h["folder"] == "Meetings" && h["beside"] == "Today" && !h["title"].as_str().unwrap().starts_with("20")), "{hits}");
        assert_eq!(app.state()["open_questions"].as_array().unwrap().len(), 1);
        assert_eq!(app.state()["open_questions"][0]["question"], "Do you support single sign-on?");
        assert!(app.handle(req(json!({"cmd": "add_question", "path": note, "name": "How long is the notice period?", "text": "No."}))).is_err());
    }

    #[test]
    fn a_new_meeting_waits_for_begin_unless_told_to_start_now() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "start", "title": "Sync"}))).unwrap();
        assert_eq!(app.state()["phase"], "ready");
        assert!(app.since.is_none());
        app.handle(req(json!({"cmd": "begin"}))).unwrap();
        assert_eq!(app.state()["phase"], "recording");
        assert!(app.since.is_some());
        app.handle(req(json!({"cmd": "stop"}))).unwrap();
        app.handle(req(json!({"cmd": "save"}))).unwrap();
        app.handle(req(json!({"cmd": "start", "title": "Asked for", "now": true}))).unwrap();
        assert_eq!(app.state()["phase"], "recording");
        app.handle(req(json!({"cmd": "stop"}))).unwrap();
        app.handle(req(json!({"cmd": "save"}))).unwrap();
        // The setting: every new meeting listens at once.
        elg_core::Transcriber { auto_start: true, ..Default::default() }.save(&app.data_dir).unwrap();
        app.handle(req(json!({"cmd": "start", "title": "Sync"}))).unwrap();
        assert_eq!(app.state()["phase"], "recording");
    }

    #[test]
    fn everyone_in_the_room_is_set_on_the_waiting_meeting() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "start", "title": "Sync"}))).unwrap();
        assert_eq!(app.state()["in_room"], false);
        app.handle(req(json!({"cmd": "set_in_room", "on": true}))).unwrap();
        assert_eq!(app.state()["in_room"], true);
        app.handle(req(json!({"cmd": "begin"}))).unwrap();
        assert!(app.handle(req(json!({"cmd": "set_in_room", "on": false}))).is_err(), "not while it listens");
        assert_eq!(app.state()["in_room"], true);
        // Settings saved from an app's settings page leave the choice alone.
        app.handle(req(json!({"cmd": "set_settings", "text": r#"{"in_room": false}"#}))).unwrap();
        assert!(elg_core::Transcriber::load(&app.data_dir).in_room, "the next meeting still opens in the room");
    }

    #[test]
    fn a_moment_reaches_the_app_through_notes_rev() {
        let t = tempfile::tempdir().unwrap();
        let (data, vault) = (t.path().join("data"), t.path().join("vault"));
        std::fs::create_dir_all(&vault).unwrap();
        let (tx, _rx) = mpsc::channel();
        let mut app = App::new(tx);
        app.handle(req(json!({"id": 1, "cmd": "open", "data_dir": data, "vault": vault}))).unwrap();
        app.handle(req(json!({"id": 2, "cmd": "start", "title": "Sync", "now": true}))).unwrap();
        app.handle(req(json!({"id": 3, "cmd": "set_notes", "text": "- [ ] pricing\n", "line": 0}))).unwrap();
        assert!(app.on_engine(r#"{"event":"segment","at":1.0,"chan":"system","speaker":"","text":"Pricing stays."}"#));
        let rev = app.state()["notes_rev"].as_u64().unwrap();
        let asked = elg_core::Asked { seg: 0, turn: "Pricing stays.".into(), items: vec!["pricing".into()], known: Default::default() };
        let verdict = elg_core::Verdict { about: vec![0], ..Default::default() };
        // The user is on that line: nothing yet.
        assert!(!app.on_checked(asked, verdict));
        assert_eq!(app.state()["notes"], "- [ ] pricing\n");
        // They move on: it lands and the app is told to take the notes.
        app.handle(req(json!({"id": 4, "cmd": "set_line", "line": 1}))).unwrap();
        assert_eq!(app.state()["notes"], "- [ ] pricing 💬 00:01\n");
        assert!(app.state()["notes_rev"].as_u64().unwrap() > rev);
        // A copy typed before the app showed it does not undo it.
        let rev = app.state()["notes_rev"].as_u64().unwrap();
        app.handle(req(json!({"id": 5, "cmd": "set_notes", "text": "- [ ] pricing\nnext\n", "line": 1, "seen_ticks": 0}))).unwrap();
        assert_eq!(app.state()["notes"], "- [ ] pricing 💬 00:01\nnext\n");
        assert!(app.state()["notes_rev"].as_u64().unwrap() > rev);
        assert_eq!(app.state()["ticks_made"], 1);
        // Ctrl/Cmd+Enter on it ticks it, and the moment stays.
        tick(&mut app, 6, 0);
        assert_eq!(app.state()["notes"], "- [x] pricing ✓ 00:01\nnext\n");
    }

    /// Ctrl/Cmd+Enter on a line of the open meeting's notes, as the apps do it: ask, then type the answer.
    fn tick(app: &mut App, id: u64, index: usize) {
        let notes = app.state()["notes"].as_str().unwrap().to_string();
        let mut lines: Vec<String> = notes.split('\n').map(String::from).collect();
        lines[index] = app.handle(req(json!({"cmd": "tick_line", "text": lines[index]}))).unwrap()["text"].as_str().unwrap().into();
        let seen = app.state()["ticks_made"].clone();
        app.handle(req(json!({"id": id, "cmd": "set_notes", "text": lines.join("\n"), "line": index, "seen_ticks": seen}))).unwrap();
    }

    #[test]
    fn a_key_brings_up_what_was_said_and_the_editor_is_told_the_change() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "start", "title": "Sync", "now": true}))).unwrap();
        app.checker = None;
        assert_eq!(app.state()["said"], Value::Null);
        for text in ["Lina signs the contract.", "Then we meet on Friday."] {
            app.on_engine(&json!({"event": "heard", "chan": "system"}).to_string());
            app.on_engine(&json!({"event": "segment", "at": 2.0, "chan": "system", "speaker": "", "text": text}).to_string());
        }
        // As the Windows editor has it: lines end in one sign, and an emoji counts for two.
        let notes = "\u{1F600} hello\rWho signs?";
        app.handle(req(json!({"cmd": "add_said", "text": notes, "line": 1}))).unwrap();
        // Without a checker, what shares a word with the question comes first, then the last things said.
        assert_eq!(app.state()["said"], json!({"title": "Is it one of these?", "due": false, "rows": [
            {"text": "Lina signs the contract.", "from": "00:02"}, {"text": "Then we meet on Friday.", "from": "Just now \u{b7} 00:02"}]}));
        let edit = app.handle(req(json!({"cmd": "said_edit", "text": notes, "index": 0, "on": true}))).unwrap()["said"].clone();
        assert_eq!(edit, json!({"from": 19, "to": 19, "with": "\n> Lina signs the contract. \u{1F4AC} 00:02"}));
        assert_eq!(app.state()["said"], Value::Null);
        // On a plain line the last thing said is ready at once, and handed out once.
        app.handle(req(json!({"cmd": "add_said", "text": "hello", "line": 0}))).unwrap();
        assert_eq!(app.state()["said"]["due"], true);
        assert_eq!(app.handle(req(json!({"cmd": "said_edit", "text": "hello"}))).unwrap()["said"]["with"], "\n> Then we meet on Friday. \u{1F4AC} 00:02");
        assert_eq!(app.handle(req(json!({"cmd": "said_edit", "text": "hello"}))).unwrap()["said"], Value::Null);
        app.handle(req(json!({"cmd": "add_said", "text": "Who signs?", "line": 0}))).unwrap();
        app.handle(req(json!({"cmd": "put_away"}))).unwrap();
        assert_eq!(app.state()["said"], Value::Null);
    }

    #[test]
    fn the_key_looks_for_the_answers_in_a_saved_meeting_too() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        let meetings = t.path().join("vault").join("Meetings");
        std::fs::create_dir_all(meetings.join("Transcripts")).unwrap();
        let (note, transcript) = (meetings.join("Sync.md"), meetings.join("Transcripts").join("Sync transcript.md"));
        let text = "# Sync\n\n2026-12-24 · 9 min\n\nTranscript: [[Sync transcript]]\n\n## Notes\n\nWho signs?\n\nNext\n\nWhen do we meet?\n";
        std::fs::write(&note, text).unwrap();
        std::fs::write(&transcript, "# Sync – transcript\n\nNotes: [[Sync]]\n\n## Transcript\n\n**Lina** (02:00): Lina signs the contract.\n\n**Kari** (03:00): Then we meet on Friday.\n").unwrap();
        assert_eq!(elg_core::meeting::transcript_path(&note), transcript);
        let say = |app: &mut App, cmd: &str, more: Value| {
            let mut all = json!({"cmd": cmd, "path": note});
            all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            app.handle(req(all))
        };
        assert_eq!(say(&mut app, "read_saved", json!({})).unwrap()["open"], json!([8, 12]));
        say(&mut app, "add_said", json!({"text": text, "line": 8})).unwrap();
        // Without a checker, what shares a word with the question, or was said right after.
        assert_eq!(app.state()["said"], json!({"title": "Is it one of these?", "due": false, "path": note, "rows": [
            {"text": "Lina signs the contract.", "from": "Lina 02:00"}, {"text": "Then we meet on Friday.", "from": "Kari 03:00"}]}));
        // Another program changed the note meanwhile: the app reads it again, and asks again.
        let theirs = text.replace("Next", "Next, in Obsidian");
        std::fs::write(&note, &theirs).unwrap();
        assert_eq!(say(&mut app, "said_edit", json!({"text": text, "on": true})).unwrap(), json!({"reread": true}));
        assert_eq!(say(&mut app, "read_saved", json!({})).unwrap()["text"], json!(theirs));
        let edit = say(&mut app, "said_edit", json!({"text": theirs, "on": true})).unwrap()["said"].clone();
        assert_eq!(edit["with"], "> Lina signs the contract. \u{1F4AC} [[Sync transcript#^t-0200|Lina 02:00]]\n");
        assert!(std::fs::read_to_string(&transcript).unwrap().contains("the contract. ^t-0200\n"));
        assert_eq!(app.state()["said"], Value::Null);
        // With the quote in, one is left; on a line that asks nothing the key says what it is for.
        let now = theirs.replace("Who signs?\n", &format!("Who signs?\n{}", edit["with"].as_str().unwrap()));
        assert_eq!(say(&mut app, "write_saved", json!({"text": now})).unwrap(), json!({"open": [13]}));
        say(&mut app, "add_said", json!({"text": now, "line": 11})).unwrap();
        assert_eq!(app.state()["said"]["title"], "Put the cursor on a question, and I'll look for the answer.");
        say(&mut app, "put_away", json!({})).unwrap();
        assert_eq!(app.state()["said"], Value::Null);
        // Put away, the open ones are not told of again; the key goes on working, until another note is read.
        assert_eq!(say(&mut app, "leave_questions", json!({})).unwrap(), json!({"open": []}));
        assert_eq!(say(&mut app, "read_saved", json!({})).unwrap()["open"], json!([]));
        say(&mut app, "add_said", json!({"text": now, "line": 13})).unwrap();
        assert_eq!(app.state()["said"]["rows"][0]["text"], "Then we meet on Friday.");
        app.handle(req(json!({"cmd": "read_saved", "path": transcript}))).unwrap();
        assert_eq!(app.state()["said"], Value::Null);
        std::fs::remove_file(&transcript).unwrap();
        assert_eq!(say(&mut app, "add_said", json!({"text": now, "line": 13})).unwrap_err(), "This meeting has no transcript");
    }

    #[test]
    fn a_click_on_a_box_asks_what_the_line_becomes_in_any_note() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        let mut ticked = |line: &str| app.handle(req(json!({"cmd": "tick_line", "text": line}))).unwrap()["text"].clone();
        assert_eq!(ticked("  - [ ] pricing 💬 Lina 12:40"), "  - [x] pricing ✓ Lina 12:40");
        assert_eq!(ticked("- [x] pricing ✓ Lina 12:40"), "- [ ] pricing");
    }

    #[test]
    fn the_answer_to_a_question_just_asked_is_shown_until_it_is_put_away() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "add_question", "name": "How long is the notice period?", "text": "**Three months**, from the 1st."}))).unwrap();
        app.handle(req(json!({"cmd": "start", "title": "Sync", "now": true}))).unwrap();
        assert_eq!(app.state()["answer"], Value::Null);
        let said = "So how long is the notice period?";
        assert!(app.on_engine(&json!({"event": "segment", "at": 1.0, "chan": "system", "speaker": "", "text": said}).to_string()));
        let asked = elg_core::Asked { seg: 0, turn: said.into(), items: vec![], known: app.index.questions().to_vec().into() };
        assert!(app.on_checked(asked, elg_core::Verdict { kind: Some(Kind::Question), answer: Some(0), ..Default::default() }));
        let shown = app.state()["answer"].clone();
        assert_eq!((shown["question"].as_str(), shown["text"].as_str()), (Some("How long is the notice period?"), Some("Three months, from the 1st.")));
        let can = |app: &mut App| app.handle(req(json!({"cmd": "commands", "query": "answer"}))).unwrap()["commands"].as_array().unwrap().len();
        assert_eq!(can(&mut app), 3);
        assert!(!app.answers_moved());
        app.handle(req(json!({"cmd": "put_away"}))).unwrap();
        assert_eq!((app.state()["answer"].clone(), can(&mut app)), (Value::Null, 1), "finding one can still be asked for");
    }

    /// The answers the user asked for with the key (spec: Seek, Find): nothing is
    /// listed while somebody is still asking, or before what they said is written out.
    #[cfg(unix)]
    #[test]
    fn answers_asked_for_are_listed_once_the_question_is_whole_and_written_out() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        for (q, a) in [("How long is the notice period?", "Three months."), ("Can we host it ourselves?", "Yes.")] {
            app.handle(req(json!({"cmd": "add_question", "name": q, "text": a}))).unwrap();
        }
        app.handle(req(json!({"cmd": "start", "title": "Sync", "now": true}))).unwrap();
        assert!(app.handle(req(json!({"cmd": "commands", "query": "find the answer"}))).unwrap()["commands"].as_array().is_some_and(|c| c.len() == 1));
        // A checker that lists the second question first, whatever was said.
        let (found, list) = mpsc::channel();
        let mut lister = std::process::Command::new("sh");
        lister.args(["-c", r#"while read l; do case "$l" in *find*) id=$(echo "$l" | sed -E 's/.*"id":([0-9]+).*/\1/'); echo "{\"id\":$id,\"found\":[1,0]}";; esac; done"#]);
        app.checker = Checker::start(lister, move |a, v| { let _ = found.send((a, v)); }).ok();
        app.checker.as_mut().unwrap().know(app.index.questions());
        let engine = |app: &mut App, ev: Value| app.on_engine(&ev.to_string());
        engine(&mut app, json!({"event": "talking", "chan": "system", "on": true, "at": 1.0}));
        assert_eq!(app.state()["answers"], Value::Null);
        app.handle(req(json!({"cmd": "find_answer"}))).unwrap();
        assert_eq!(app.state()["answers"], json!({"listening": true, "found": [], "chosen": 0}));
        engine(&mut app, json!({"event": "talking", "chan": "system", "on": false, "at": 5.0}));
        engine(&mut app, json!({"event": "heard", "chan": "system"}));
        assert!(list.recv_timeout(Duration::from_millis(300)).is_err(), "the checker is not asked before the question is written out");
        engine(&mut app, json!({"event": "segment", "at": 1.0, "chan": "system", "speaker": "", "text": "And the servers, with us or with you"}));
        let (asked, verdict) = list.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(asked.turn, "And the servers, with us or with you");
        assert!(app.on_checked(asked, verdict), "the app has a list to show");
        let state = app.state();
        let questions: Vec<&str> = state["answers"]["found"].as_array().unwrap().iter().map(|a| a["question"].as_str().unwrap()).collect();
        assert_eq!((questions.len(), &state["answers"]["listening"], &state["answers"]["chosen"]), (2, &json!(false), &json!(0)));
        assert_eq!(state["answer"]["question"], questions[0], "Open and Link are for the chosen one");
        app.handle(req(json!({"cmd": "find_answer"}))).unwrap();
        assert_eq!((app.state()["answers"]["chosen"].clone(), app.state()["answer"]["question"].as_str()), (json!(1), Some(questions[1])));
        app.handle(req(json!({"cmd": "choose_answer", "index": 0}))).unwrap();
        assert_eq!(app.state()["answer"]["question"], questions[0]);
        app.handle(req(json!({"cmd": "put_away"}))).unwrap();
        assert_eq!((app.state()["answers"].clone(), app.state()["answer"].clone()), (Value::Null, Value::Null));
        // Without a checker there is nothing to find, and the app says so at once.
        app.checker = None;
        app.handle(req(json!({"cmd": "find_answer"}))).unwrap();
        assert_eq!(app.state()["answers"], json!({"listening": false, "found": [], "chosen": 0}));
    }

    #[test]
    fn an_answer_that_comes_right_after_one_was_put_away_is_shown_at_once() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        for (q, a) in [("How long is the notice period?", "Three months."), ("Can we host it ourselves?", "Yes.")] {
            app.handle(req(json!({"cmd": "add_question", "name": q, "text": a}))).unwrap();
        }
        app.handle(req(json!({"cmd": "start", "title": "Sync", "now": true}))).unwrap();
        for (seg, said) in ["So how long is the notice period?", "And can we host it ourselves?"].into_iter().enumerate() {
            app.on_engine(&json!({"event": "segment", "at": seg as f32, "chan": "system", "speaker": "", "text": said}).to_string());
            let asked = elg_core::Asked { seg, turn: said.into(), items: vec![], known: app.index.questions().to_vec().into() };
            assert!(app.on_checked(asked, elg_core::Verdict { kind: Some(Kind::Question), answer: Some(seg), ..Default::default() }), "{said}");
            app.handle(req(json!({"cmd": "put_away"}))).unwrap();
        }
    }

    #[test]
    fn the_notepad_answers_to_the_keys_the_user_chose() {
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        assert_eq!(app.state()["editor"], json!({"wants": ["tab", "shift+tab"], "typing": false, "mode": ""}));
        let settings = serde_json::to_string(&elg_core::Transcriber { editor: "vim".into(), ..Default::default() }).unwrap();
        app.handle(req(json!({"cmd": "set_settings", "text": settings}))).unwrap();
        assert_eq!((app.state()["editor"]["mode"].clone(), app.state()["editor"]["typing"].clone()), (json!("Normal"), json!(true)));
        let key = |app: &mut App, key: &str| app.handle(req(json!({"cmd": "edit_key", "text": "one two", "anchor": 0, "at": 0, "key": key}))).unwrap()["edit"].clone();
        key(&mut app, "d");
        assert_eq!(key(&mut app, "w"), json!({"from": 0, "to": 4, "with": "", "anchor": 0, "at": 0, "then": null}));
        assert_eq!(key(&mut app, "u")["then"], "undo");
        key(&mut app, "i");
        assert_eq!(app.state()["editor"]["mode"], "Insert");
        assert_eq!(key(&mut app, "tab"), Value::Null, "not a list: the editor's own");
    }

    #[test]
    fn a_key_ticks_the_cursors_line_as_the_users_own() {
        let t = tempfile::tempdir().unwrap();
        let (data, vault) = (t.path().join("data"), t.path().join("vault"));
        std::fs::create_dir_all(&vault).unwrap();
        let (tx, _rx) = mpsc::channel();
        let mut app = App::new(tx);
        app.handle(req(json!({"id": 1, "cmd": "open", "data_dir": data, "vault": vault}))).unwrap();
        app.handle(req(json!({"id": 2, "cmd": "start", "title": "Sync", "now": true}))).unwrap();
        app.handle(req(json!({"id": 3, "cmd": "set_notes", "text": "Agenda\npricing\n- [ ] roadmap\n"}))).unwrap();
        tick(&mut app, 4, 1);
        tick(&mut app, 5, 2);
        assert_eq!(app.state()["notes"], "Agenda\n- [ ] pricing\n- [x] roadmap\n");
        // Ticked by hand, so the checker leaves it alone.
        assert!(app.on_engine(r#"{"event":"segment","at":1.0,"chan":"system","speaker":"","text":"Roadmap."}"#));
        let asked = elg_core::Asked { seg: 0, turn: "Roadmap.".into(), items: vec!["roadmap".into()], known: Default::default() };
        tick(&mut app, 6, 2);
        assert!(!app.on_checked(asked, elg_core::Verdict { about: vec![0], ..Default::default() }));
        assert_eq!(app.state()["notes"], "Agenda\n- [ ] pricing\n- [ ] roadmap\n");
    }

    #[test]
    fn free_memory_is_asked_for_as_a_meeting_stops_ahead_of_its_notes() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        let t = tempfile::tempdir().unwrap();
        let mut app = opened(&t);
        app.handle(req(json!({"cmd": "start", "title": "One", "now": true}))).unwrap();
        app.ahead_by = |_| { ASKED.fetch_add(1, Ordering::Relaxed); };
        app.handle(req(json!({"cmd": "stop"}))).unwrap();
        assert_eq!(ASKED.load(Ordering::Relaxed), 1, "while the engine still runs and nothing waits for the answer");
    }

    #[test]
    fn what_a_file_holds_is_read_again_only_when_the_file_has_changed_or_elg_changed_it() {
        let t = tempfile::tempdir().unwrap();
        let (file, names, reads) = (t.path().join("voices.json"), AsRead::default(), std::cell::Cell::new(0));
        let ask = || as_read(&names, &file, || { reads.set(reads.get() + 1); json!(std::fs::read_to_string(&file).unwrap_or_default()) });
        // A file that is not there is asked for once, and not again while there is none.
        assert_eq!((ask(), ask(), reads.get()), (json!(""), json!(""), 1));
        std::fs::write(&file, "Kari").unwrap();
        assert_eq!((ask(), ask(), reads.get()), (json!("Kari"), json!("Kari"), 2));
        // A change shows in the length as well as the time: one within the same tick of the clock is seen.
        std::fs::write(&file, "Kari, Ola").unwrap();
        assert_eq!((ask(), ask(), reads.get()), (json!("Kari, Ola"), json!("Kari, Ola"), 3));
        // What Elg changed itself is read again whatever the file looks like.
        names.take();
        assert_eq!((ask(), reads.get()), (json!("Kari, Ola"), 4));
    }
}
