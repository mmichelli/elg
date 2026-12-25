use crate::{asking::{Asking, Shows, Wait, Waited}, checker::{Asked, Verdict}, checklist, clock, engine::EngineEvent, page::{self, Edit, Piece}, questions::Entry, write_atomic};
use serde::{Deserialize, Serialize};
use crate::voices::{Signature, VoiceBook};
use std::{collections::BTreeMap, fmt, fs, path::{Path, PathBuf}, time::{Duration, Instant}};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Idle,
    /// Open, but not listening until the user starts it.
    Ready,
    Recording,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel { Mic, System }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind { Decision, Action, Question, Other }

impl Kind {
    pub fn label(self) -> &'static str {
        match self { Kind::Decision => "Decision", Kind::Action => "Action", Kind::Question => "Question", Kind::Other => "" }
    }
}

pub const ME: &str = "Me";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    pub at: f32,
    pub chan: Channel,
    pub speaker: String,
    /// True once the user has chosen the speaker; the diarizer may then never change it.
    pub fixed: bool,
    pub text: String,
    pub kind: Kind,
    /// False once the user drops the line from the summary and the saved note.
    pub keep: bool,
    /// The language that was spoken (two-letter code), if the engine reported it.
    #[serde(default)]
    pub lang: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Meeting {
    pub phase: Phase,
    pub title: String,
    pub date: String,
    /// The notepad, as Markdown.  Only the user changes it.
    pub notes: String,
    /// Vault notes that were copied into the notepad.
    pub loaded_from: Vec<String>,
    /// The notepad as a follow-up filled it, while the user has written
    /// nothing in it yet: closed like that, it is not worth a note.
    #[serde(default)]
    pub carried: String,
    /// The file name a save has chosen for this meeting.  It is written down
    /// before the first file is, so a save that was cut short, by a crash or
    /// by a disk that said no, is finished under that name and not started
    /// over under another: one meeting is one note.
    #[serde(default)]
    pub saving_as: String,
    pub segments: Vec<Segment>,
    pub elapsed: f32,
    /// How the voices without a name from the user have sounded in this meeting, by the number
    /// or the name the engine gave them.
    #[serde(default)]
    pub voices: BTreeMap<String, Signature>,
    /// Engine labels the user has given a name ("Speaker 2" -> "Tomas").
    #[serde(default)]
    pub names: BTreeMap<String, String>,
    /// The people in this meeting, as the user listed them or as their voices were recognised.
    #[serde(default)]
    pub people: Vec<String>,
    /// Checklist items whose box the user set or cleared: the checker never touches them again.
    #[serde(default)]
    pub user_boxes: Vec<String>,
    /// Checklist items that were talked about, and the segment where each first came up.
    #[serde(default)]
    pub ticks: BTreeMap<String, usize>,
    /// Moments held back while the user is on that line: the item and its segment.
    #[serde(default)]
    pub waiting: Vec<(String, usize)>,
    /// Pieces of speech captured, and how many of them the engine has answered
    /// with a segment or with nothing (spec: audio, heard).  Saving waits for both to be equal.
    #[serde(default)]
    pub captured: usize,
    #[serde(default)]
    pub answered: usize,
    /// Channels whose speech was in progress at the stop: captured then, so the
    /// engine's report of finishing it is not a new piece.
    #[serde(default)]
    pub flushing: Vec<Channel>,
    /// Channels whose speech began and whose piece the engine has not announced
    /// yet: at the stop, that speech is captured audio.  Not kept: after a crash nobody is.
    #[serde(skip)]
    pub unheard: Vec<Channel>,
    /// Everyone is in the room: the microphone hears several people, told
    /// apart by voice like the people on a call.  The meeting's own choice,
    /// made before it listens; a new meeting opens with the last one's.
    #[serde(default)]
    pub in_room: bool,
    /// The questions whose answer came up in this meeting already: each does so once (spec: offered).
    #[serde(default)]
    pub offered: Vec<String>,
    /// Where listening carried on after a stop, the user's or a crash's (spec: gaps).
    #[serde(default)]
    pub pauses: Vec<Pause>,
    /// The time of day of the last stop, "14:05": when a pause began.
    #[serde(default)]
    pub stopped_at: String,
    /// Elg had something to listen with in this meeting.
    #[serde(default)]
    pub listened: bool,
}

/// A pause in the listening, kept on the record (spec 18): after how many
/// lines of the transcript, from and to which time of day, and whether it
/// was a crash that stopped it.  One of under a minute is `brief`: the transcript marks
/// it, and the note says nothing of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pause { pub after: usize, pub from: String, pub to: String, #[serde(default)] pub cut_off: bool, #[serde(default)] pub brief: bool }

/// The time of day, as a pause is told: "14:05".
fn time_of_day() -> String { chrono::Local::now().format("%H:%M").to_string() }

impl Pause {
    /// The line in the transcript where it happened.
    fn mark(&self) -> String {
        if self.cut_off {
            format!("_Cut off at {} when Elg closed, and resumed at {}. Nothing was heard in between._", self.from, self.to)
        } else {
            format!("_Paused at {} and resumed at {}. Nothing was heard in between._", self.from, self.to)
        }
    }
    fn span(&self) -> String { format!("from {} to {}{}", self.from, self.to, if self.cut_off { " when Elg closed" } else { "" }) }
}

/// The line at the top of a note that says the meeting was paused, and when.
fn pauses_line(pauses: &[Pause]) -> Option<String> {
    let spans: Vec<String> = pauses.iter().filter(|p| !p.brief).map(Pause::span).collect();
    match spans.as_slice() {
        [] => None,
        [one] => Some(format!("_Paused once, {one}._")),
        [a, b] => Some(format!("_Paused twice: {a}, and {b}._")),
        [rest @ .., last] => Some(format!("_Paused {} times: {}, and {last}._", spans.len(), rest.join(", "))),
    }
}

/// A notepad line the checker noted a moment on: its index and its new text, so an
/// app can change that one line and nothing else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Noted { pub line: usize, pub text: String }

impl Meeting {
    /// The file the open meeting is kept in; there is none when no meeting is open.
    pub fn path(data_dir: &Path) -> PathBuf { data_dir.join("current.json") }
    pub(crate) fn idle() -> Self {
        Meeting { phase: Phase::Idle, title: String::new(), date: String::new(), notes: String::new(),
                  loaded_from: vec![], carried: String::new(), saving_as: String::new(), segments: vec![], elapsed: 0.0, voices: BTreeMap::new(), names: BTreeMap::new(), people: vec![],
                  user_boxes: vec![], ticks: BTreeMap::new(), waiting: vec![],
                  captured: 0, answered: 0, flushing: vec![], unheard: vec![], in_room: false, offered: vec![], pauses: vec![], stopped_at: String::new(), listened: false }
    }
    /// Indexes of the first `upto` segments that belong in a summary.
    pub fn summary(&self, upto: usize) -> Vec<usize> {
        (0..upto.min(self.segments.len())).filter(|&i| self.segments[i].kind != Kind::Other).collect()
    }
    pub fn speakers(&self) -> Vec<String> {
        let mut v: Vec<String> = vec![];
        for s in &self.segments { if !v.contains(&s.speaker) { v.push(s.speaker.clone()) } }
        v
    }
}

#[derive(Debug)]
pub enum Error { WrongPhase(&'static str), NoSuchLine, Io(std::io::Error), Said(String) }
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            // Said in the user's language where it is shown: the sentence itself is the key.
            Error::WrongPhase(m) => write!(f, "{}", crate::words::t(m)),
            Error::NoSuchLine => write!(f, "{}", crate::words::t("That line isn't there any more")),
            Error::Said(m) => write!(f, "{m}"),
            // Said as a person would: what went wrong and what to do, with the system's own words last.
            Error::Io(e) => match e.kind() {
                std::io::ErrorKind::PermissionDenied => write!(f, "{}", crate::words::fill("I'm not allowed to write to that folder. Your meeting stays open here until I can. ({e})", &[("e", e)])),
                std::io::ErrorKind::StorageFull => write!(f, "{}", crate::words::fill("The disk is full. Your meeting stays open here; make some room and save again. ({e})", &[("e", e)])),
                std::io::ErrorKind::NotFound => write!(f, "{}", crate::words::fill("A file or folder I needed is gone. ({e})", &[("e", e)])),
                _ => write!(f, "{}", crate::words::fill("The disk couldn't save it. Your meeting stays open here. ({e})", &[("e", e)])),
            },
        }
    }
}
impl std::error::Error for Error {}
impl From<std::io::Error> for Error { fn from(e: std::io::Error) -> Self { Error::Io(e) } }
type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq)]
pub struct SavedMeeting { pub path: PathBuf, pub title: String, pub date: String, /// Who was in it, besides the user.
    pub people: Vec<String> }

/// Whether a meeting still has the name every new one gets.
fn untitled(title: &str) -> bool { let title = title.trim(); title.is_empty() || title == "Untitled meeting" || title == crate::words::t("Untitled meeting") }

/// The name the user's notes open with, if their first line reads as one: a few words
/// on a line of their own, and not an item, a sentence, or only "Agenda".
fn title_in(notes: &str) -> Option<String> {
    let line = notes.lines().map(str::trim).find(|l| !l.is_empty())?;
    let name = line.trim_start_matches('#').trim().trim_end_matches(':').trim().trim_matches('*').trim();
    let item = line.starts_with(['-', '*', '+', '>', '[', '|', '`', '!']) && !line.starts_with("**");
    // "What we need to get through:" says what comes after it; under a heading's marks it is still a name.
    let sentence = (line.ends_with(':') && !line.starts_with('#')) || name.ends_with(['.', '?', '!', ',']) || name.split_whitespace().count() > 8 || name.chars().count() > 60;
    let general = ["agenda", "notes", "notater", "todo", "to do", "møte", "meeting", "saksliste"].contains(&name.to_lowercase().as_str());
    (!item && !sentence && !general && !name.contains("[[") && name.chars().filter(|c| c.is_alphabetic()).count() >= 3).then(|| name.to_string())
}

/// The words so far of a turn somebody is still in the middle of.
#[derive(Debug, Clone, PartialEq)]
pub struct Saying { pub chan: Channel, pub at: f32, pub speaker: String, pub text: String }

/// In how many meetings the tip on questions was given, in the app's own folder.  Losing count does
/// no harm.
const QUESTION_TIPS: u8 = 3;
fn tips_given(data: &Path) -> u8 { fs::read(data.join("tips.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(0) }
fn tips_are(data: &Path, given: u8) { let _ = crate::write_atomic(&data.join("tips.json"), given.to_string().as_bytes()); }

/// The meeting in progress, kept on disk after every change so that a crash
/// loses nothing (promise 7), plus the saved meetings in the vault.
/// A meeting as it stood when it was stopped, with the note it was saved as, and what the
/// note and its transcript read as when Elg had written them.
struct Saved { meeting: Meeting, note: PathBuf, text: String, said: Option<String> }

/// What a file looked like when it was read: when it last changed, and how long it is.  The
/// length tells of a change that left the time as it was: two changes within one tick of the
/// clock, or within the second or two by which some drives keep time.
type Seen = (std::time::SystemTime, u64);

fn seen(file: &fs::Metadata) -> Option<Seen> { Some((file.modified().ok()?, file.len())) }

pub struct Store {
    data_dir: PathBuf,
    vault: PathBuf,
    pub meeting: Meeting,
    /// The meeting was recording when the app last closed, and is stopped now.
    cut_off: bool,
    /// Somebody on the call is talking right now: since when, and who, once the voice is recognised.
    talking: Option<(f32, String)>,
    /// Who has just finished on the call, until what they said is written out.
    said: Option<(f32, String)>,
    /// What somebody is in the middle of saying, on each channel where the engine reports it.
    /// Shown while they talk and never kept: the finished turn takes its place.
    saying: Vec<Saying>,
    /// A name the user clicked while that person was still mid-sentence.
    pending: Option<(String, f32)>,
    /// Who was in each saved meeting, remembered until the file changes.
    /// Per saved note, as last read: when it changed, its people, and the title it is listed by.
    people_cache: std::cell::RefCell<std::collections::HashMap<PathBuf, (Seen, Vec<String>, String)>>,
    /// The boxes of each note of the last month, as last read; and what was ticked on the
    /// home screen since a meeting was last open, with the notes it was ticked in.
    todo_cache: std::cell::RefCell<std::collections::HashMap<PathBuf, (Seen, crate::todo::Note)>>,
    ticked: std::collections::HashMap<String, Vec<PathBuf>>,
    /// Who the engine has heard (spec promise 13a): the microphone and the call, each with how
    /// often somebody began to speak there and whether they are speaking now.
    ears: [Ear; 2],
    /// The call is listened to; and what has been said of a side that is not heard.
    hears_call: bool, unheard_said: bool,
    /// When anybody last said something, on either side, since Elg began to listen: words,
    /// not a cough or a keyboard that was taken for speech.
    words: Option<Instant>,
    /// The meeting saved last: its stop can be undone while its note stands as Elg wrote it.
    saved: Option<Saved>,
    /// When the meeting was stopped, in this run of the app: a pause is measured from it.
    stopped: Option<Instant>,
    /// The tip on questions may still be given in this meeting, and the user has just left a line.
    tip_due: bool, left_line: bool,
    /// The notepad line the user is on, as the app last said: nothing is noted there.
    editing_line: Option<usize>,
    /// How many moments were noted, and the one for each item, by that count.
    made: u64,
    made_at: std::collections::HashMap<String, u64>,
    /// The answer on screen, to a question that was just asked, and since when (spec: hint).
    hint: Option<(Entry, Instant)>,
    /// How many other notes in the folder answer the question of the hint.
    hint_also: usize,
    /// The user asked for the answers to what was just said, and they are being looked for (spec: seek).
    seek: Option<Seek>,
    /// The key that puts what was said on the page (spec: Page.tla).
    asking: Asking,
    /// Those answers, the best first, while the list is up (spec: list).
    found: Option<List>,
    /// Where the changes the spec sees are recorded, if anywhere (`ELG_TRACE`).
    trace: std::cell::RefCell<crate::trace::Recorder>,
    /// Why the open meeting could not be written down the last time, while that is so.
    unkept: std::cell::RefCell<Option<String>>,
    /// What the change being made is, in the spec's terms, for the record.
    ev: std::cell::Cell<&'static str>,
}

/// One side of the meeting, as the engine hears it.
#[derive(Debug, Default, Clone, Copy)]
struct Ear {
    turns: u32, on: bool,
    /// Since when, in seconds into the meeting, it has given no sound at all.
    silent: Option<f32>,
}

/// How long a side that was heard gives no sound before its ring is the dotted one again.
/// Less, and the call's ring would turn dotted at every long sentence of your own.
const NO_SOUND: f32 = 60.0;

/// What to show of a side: somebody speaks there now, somebody has, or nobody yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Hears { Now, Before, NotYet }

/// Which side is heard: you (or, in the room, everyone there), and the call when it is listened to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Hearing {
    pub you: Hears, pub call: Option<Hears>, pub room: bool,
    /// For how many whole minutes a side that was heard has given no sound at all, from one
    /// minute on: you, and the call.  Its ring is then the dotted one again.
    pub no_sound: [Option<u32>; 2],
}

/// A side's mark beside the red dot: somebody speaks there now, it is heard, or nothing comes
/// from it, which is a side not heard yet and one that was heard and has given no sound for a minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ring { Filled, Whole, Dotted }

/// A side as it is shown: its name, its mark, and what is said of it on hover and to a screen reader.
#[derive(Debug, Clone, PartialEq)]
pub struct Side { pub name: String, pub ring: Ring, pub says: String }

impl Hearing {
    /// The sides that are listened to, in the order they are shown.
    pub fn sides(&self) -> Vec<Side> {
        use crate::words::{fill, t};
        let you = if self.room { t("Room") } else { t("You") };
        std::iter::once((you, self.you)).chain(self.call.map(|call| (t("Call"), call))).zip(self.no_sound).map(|((name, hears), no_sound)| {
            let side: &[(&str, &dyn fmt::Display)] = &[("side", &name)];
            let (ring, says) = match (hears, no_sound) {
                (Hears::Now, _) => (Ring::Filled, fill("{side}: speaking now", side)),
                (Hears::Before, Some(n)) => (Ring::Dotted, fill("{side}: no sound for {n} min", &[("side", &name), ("n", &n)])),
                (Hears::Before, None) => (Ring::Whole, fill("{side}: heard", side)),
                (Hears::NotYet, _) => (Ring::Dotted, fill("{side}: not heard yet", side)),
            };
            Side { name, ring, says }
        }).collect()
    }
}

fn unheard_file(data: &Path) -> PathBuf { data.join("unheard.json") }

fn unheard_all(data: &Path) -> Vec<PathBuf> { fs::read(unheard_file(data)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }

/// Whether `note` is of a meeting Elg could not listen to, its download not being there.
pub fn unheard(data: &Path, note: &Path) -> bool { unheard_all(data).iter().any(|p| p == note) }

/// A voice in a saved meeting, and something it said to know it by.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Voice { pub label: String, pub said: String }

/// Everyone who spoke in a meeting with its transcript, in the order they spoke, each with something they said.
pub fn voices(whole: &str) -> Vec<Voice> {
    let mut all: Vec<Voice> = vec![];
    for line in whole.lines() {
        let Some((label, after)) = line.strip_prefix("**").and_then(|r| r.split_once("**")) else { continue };
        let Some(said) = after.strip_prefix(" (").and_then(|r| r.split_once("): ")).map(|(_, said)| said) else { continue };
        if label.is_empty() { continue }
        let said = said.rsplit_once(" ^t-").map_or(said, |(said, _)| said).trim();
        let long = |s: &str| s.split_whitespace().count() >= 5;
        match all.iter_mut().find(|u| u.label == label) {
            // The first thing long enough to know somebody by; until then, whatever they said.
            Some(u) => if !long(&u.said) && long(said) { u.said = said.into() },
            None => all.push(Voice { label: label.into(), said: said.into() }),
        }
    }
    for u in &mut all { if u.said.chars().count() > 90 { let cut: String = u.said.chars().take(88).collect(); u.said = format!("{}…", cut.rsplit_once(' ').map_or(cut.as_str(), |(whole, _)| whole)) } }
    all
}

/// The voices nobody has put a name to.
pub fn unnamed(whole: &str) -> Vec<Voice> { voices(whole).into_iter().filter(|v| anonymous(&v.label)).collect() }

/// The moment noted beside an item: who spoke, once they have a name, and when.
pub(crate) fn cite(s: &Segment) -> String {
    if citable(&s.speaker) { format!("{} {}", s.speaker, clock(s.at)) } else { clock(s.at) }
}

/// How long an answer stays on screen when nobody puts it away.
const HINT_STAYS: Duration = Duration::from_secs(60);

/// Answers the user asked for, on their way (spec: seek).
struct Seek { wait: Wait, stage: Stage }
/// The answers found for the user (spec: list): which of them is chosen, and since when it is up.
struct List { entries: Vec<Entry>, chosen: usize, since: Instant }
impl List {
    fn of(entries: Vec<Entry>) -> Option<List> { Some(List { entries, chosen: 0, since: Instant::now() }) }
    fn up(&self) -> bool { self.since.elapsed() < HINT_STAYS }
}
enum Stage {
    /// The talk up to the key is not all written out.
    Waiting,
    /// What was just said then, for the checker.
    Ready(Vec<String>),
    /// The checker has it, as one text, since then.
    Asked(String, Instant),
}
/// A checker that has not answered in this long is not going to.
const CHECKER_ANSWERS: Duration = Duration::from_secs(5);
/// "Just said": so many seconds before the last turn, and at most so many turns (spec: Recent).
const JUST_SAID: f32 = 30.0;
const TURNS_JUST_SAID: usize = 6;
/// How much of the talk before a turn the checker is given: so many turns, and so many characters.
const TURNS_BEFORE: usize = 7;
const CHARS_BEFORE: usize = 900;

/// Whether a name can stand beside an item: these characters would break the link the saved note makes of it.
fn citable(name: &str) -> bool { !anonymous(name) && !name.contains(['[', ']', '|', '\n']) }

pub fn anonymous(label: &str) -> bool { label.is_empty() || label.starts_with("Speaker ") || label == "Them" }

/// A speaker's label as the app shows it.  The transcript keeps "Me" and "Speaker 2" as they
/// are whatever the app speaks, so a saved meeting is read the same in every language; on
/// screen they are in the user's own words.  A name is shown as it is.
pub fn label(kept: &str) -> String { label_in(kept, crate::words::t) }

fn label_in(kept: &str, t: impl Fn(&str) -> String) -> String {
    if kept == ME { return t("Me") }
    match kept.strip_prefix("Speaker ").filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
        Some(n) => t("Speaker {n}").replace("{n}", n),
        None => kept.to_string(),
    }
}

pub const MEETINGS_DIR: &str = "Meetings";

/// A title as it was typed, pasted, or read from a calendar, without the line breaks and tabs
/// that no heading and not every disk can hold.
fn one_line(title: &str) -> String { title.replace(char::is_control, " ").trim().into() }

/// A title as it can stand in a file's name: what a file name cannot hold becomes a dash.
/// A file's name holds 255 bytes on most disks, and " (12) transcript.md" must fit after it:
/// a long title is cut for the name.  The note itself carries all of it.
fn file_title(title: &str) -> String {
    let safe: String = title.chars().map(|c| if "/\\:*?\"<>|#^[]".contains(c) { '-' } else { c }).collect();
    let safe = safe.trim();
    let mut cut = safe.len().min(140);
    while !safe.is_char_boundary(cut) { cut -= 1 }
    safe[..cut].trim_end().to_string()
}

/// The title to list a saved meeting by: the note's own heading, so that "12:30 sync?" is not
/// shown as "12-30 sync-", and a title changed on the page is the meeting's title.  The file
/// keeps its name, since other notes link to it by that.  A note without a heading, or one whose
/// heading still names nothing, goes by its file's name.
pub fn listed_title(named: &str, note: &str) -> String {
    let Some(heading) = note.lines().next().and_then(|l| l.strip_prefix("# ")).map(str::trim).filter(|h| !h.is_empty()) else { return named.into() };
    // "Pricing sync (2)" is the second meeting of that name on its day: the file's name says which.
    match named.strip_prefix(file_title(heading).as_str()).and_then(|rest| rest.strip_prefix(" (")).and_then(|n| n.strip_suffix(')')) {
        Some(n) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => format!("{heading} ({n})"),
        _ if untitled(heading) => named.into(),
        _ => heading.into(),
    }
}

/// Make a folder the meeting is saved in.  A file of that name in its place is said by name:
/// the system's words for it ("File exists") tell nobody what to do.
fn folder(dir: &Path) -> Result<()> {
    if dir.exists() && !dir.is_dir() {
        let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or(MEETINGS_DIR);
        return Err(Error::Said(crate::words::fill("There's a file called {name} in your folder, and Elg needs a folder with that name. Rename the file, then save again.", &[("name", &name)])));
    }
    Ok(fs::create_dir_all(dir)?)
}
/// Inside the meetings folder: what was said, one file per meeting.
pub const TRANSCRIPTS_DIR: &str = "Transcripts";

fn today() -> String { chrono::Local::now().format("%Y-%m-%d").to_string() }

impl Store {
    /// Open the app's state.  A recording that was cut off by a crash comes
    /// back as stopped, so it is still saved (spec: Crash).
    pub fn open(data_dir: &Path, vault: &Path) -> Result<Self> {
        fs::create_dir_all(data_dir)?;
        let current = Meeting::path(data_dir);
        let mut meeting = match fs::read(&current).map(|b| serde_json::from_slice::<Meeting>(&b)) {
            Ok(Ok(meeting)) => meeting,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Meeting::idle(),
            // A file that cannot be read, or not as a meeting, may still hold what was typed: it is
            // put aside, never thrown away, and the app starts empty.  Where it cannot even be
            // moved the app does not start: starting empty would delete it.
            Ok(Err(_)) | Err(_) => { fs::rename(&current, data_dir.join(SET_ASIDE))?; Meeting::idle() }
        };
        let cut_off = meeting.phase == Phase::Recording;
        if cut_off {
            meeting.phase = Phase::Stopped;
            // The pause began when the meeting was last written down, a moment before the crash.
            let last: Option<chrono::DateTime<chrono::Local>> = fs::metadata(&current).and_then(|m| m.modified()).ok().map(Into::into);
            meeting.stopped_at = last.map_or_else(time_of_day, |t| t.format("%H:%M").to_string());
        }
        let s = Store { data_dir: data_dir.into(), vault: vault.into(), meeting, cut_off, asking: Asking::default(), talking: None, said: None, saying: vec![], pending: None, people_cache: Default::default(), todo_cache: Default::default(), ticked: Default::default(), ears: Default::default(), hears_call: true, unheard_said: false, words: None, saved: None, stopped: None, tip_due: false, left_line: false, editing_line: None, made: 0, made_at: Default::default(), hint: None, hint_also: 0, seek: None, found: None, trace: Default::default(), unkept: Default::default(), ev: std::cell::Cell::new("unlabelled") };
        s.persist()?;
        let mut s = s;
        if let Some(path) = std::env::var_os("ELG_TRACE") { let _ = s.trace_to(Path::new(&path)); }
        // The engine that was transcribing went down with the app.
        s.engine_gone()?;
        // Where the vault is, for the programs beside the app that are not told (the assistant's server).
        let _ = crate::write_atomic(&data_dir.join("vault"), vault.to_string_lossy().as_bytes());
        Ok(s)
    }
    pub fn vault(&self) -> &Path { &self.vault }
    /// Why the open meeting is not being kept on disk (a full disk, say), while
    /// that is so: until it is mended, a crash would lose what came after.
    pub fn unkept(&self) -> Option<String> { self.unkept.borrow().clone() }
    /// Whether the meeting was recording when the app closed, and so is stopped now.
    pub fn cut_off(&self) -> bool { self.cut_off }
    /// The file a meeting that could not be read was put aside in, when that
    /// happened in the last minute: for the app to say so once, on opening.
    pub fn set_aside(&self) -> Option<PathBuf> {
        let path = self.data_dir.join(SET_ASIDE);
        let fresh = fs::metadata(&path).and_then(|m| m.modified()).ok()?.elapsed().is_ok_and(|age| age.as_secs() < 60);
        fresh.then_some(path)
    }

    /// Record from now on to `path`, starting with the state as it is: a
    /// meeting that was open when the app stopped comes back as after a crash.
    pub fn trace_to(&mut self, path: &Path) -> std::io::Result<()> {
        *self.trace.get_mut() = crate::trace::Recorder::to(path)?;
        self.ev.set(if self.meeting.phase == Phase::Idle { "init" } else { "crash" });
        self.record(None);
        Ok(())
    }
    /// Name the change about to be made, for the record.
    fn doing(&self, ev: &'static str) { self.ev.set(ev) }
    fn record(&self, judged: Option<(usize, Vec<String>)>) {
        // Once written, the name is used up: a change nobody named is recorded as such.
        if self.trace.borrow_mut().record(self.ev.get(), &self.meeting, judged) { self.ev.set("unlabelled") }
    }

    fn persist(&self) -> Result<()> {
        self.record(None);
        let p = Meeting::path(&self.data_dir);
        if self.meeting.phase == Phase::Idle { let _ = fs::remove_file(p); self.unkept.take(); return Ok(()) }
        let kept = write_atomic(&p, &serde_json::to_vec(&self.meeting).expect("meeting serialises")).map_err(Error::from);
        self.unkept.replace(kept.as_ref().err().map(Error::to_string));
        kept
    }

    /// Open a meeting and listen at once.
    pub fn start(&mut self, title: &str) -> Result<()> {
        self.doing("start");
        self.open_new(title, Phase::Recording)
    }
    /// Open a meeting that waits for `begin`: time to write the agenda, talk,
    /// and let everyone arrive (spec: Prepare).
    pub fn prepare(&mut self, title: &str) -> Result<()> {
        self.doing("prepare");
        self.open_new(title, Phase::Ready)
    }
    fn open_new(&mut self, title: &str, phase: Phase) -> Result<()> {
        if self.meeting.phase != Phase::Idle { return Err(Error::WrongPhase("A meeting is already open")) }
        (self.ears, self.unheard_said, self.saved) = (Default::default(), false, None);
        (self.tip_due, self.left_line) = (tips_given(&self.data_dir) < QUESTION_TIPS, false);
        self.ticked.clear();
        self.meeting = Meeting { phase, title: one_line(title),
            date: today(),
            in_room: self.in_room_now(), ..Meeting::idle() };
        self.persist()
    }
    fn in_room_now(&self) -> bool { crate::engine::Transcriber::load(&self.data_dir).in_room }
    /// Everyone is here: listen.
    pub fn begin(&mut self) -> Result<()> {
        self.doing("begin");
        if self.meeting.phase != Phase::Ready { return Err(Error::WrongPhase("There is no meeting waiting to start")) }
        self.meeting.phase = Phase::Recording;
        self.meeting.date = today();
        self.persist()
    }
    /// Close a meeting that was never started.  What the user wrote in it is
    /// saved as a note; with nothing of theirs in it (empty, or only what a
    /// follow-up carried over, which is still in the earlier meeting), nothing
    /// is left behind.
    pub fn close(&mut self) -> Result<Option<PathBuf>> {
        if self.meeting.phase != Phase::Ready { return Err(Error::WrongPhase("The meeting has started: stop it instead")) }
        if self.meeting.notes.trim().is_empty() || self.meeting.notes.trim() == self.meeting.carried.trim() {
            self.doing("discard");
            self.meeting = Meeting::idle();
            self.persist()?;
            return Ok(None);
        }
        self.doing("stop");
        self.meeting.phase = Phase::Stopped;
        self.persist()?;
        // Not saved: it is again the meeting not started that is on screen, and Close can be tried again.
        self.save().map(Some).inspect_err(|_| { self.meeting.phase = Phase::Ready; let _ = self.persist(); })
    }
    pub fn start_or_prepare(&mut self, title: &str, now: bool) -> Result<()> {
        if now { self.start(title) } else { self.prepare(title) }
    }
    /// Start the meeting the calendar says is on: its title and its people.
    /// When it is one of a series, it follows the last one, so the notes
    /// begin with what was decided and promised then.
    pub fn start_event(&mut self, title: &str, people: &[String], now: bool) -> Result<()> {
        self.doing("start_event");
        let again = format!("{title} (");
        match self.library().into_iter().find(|m| m.title == title || m.title.starts_with(&again)) {
            Some(last) => { self.follow_up(&[last.path], now)?; self.meeting.title = one_line(title) }
            None => self.start_or_prepare(title, now)?,
        }
        for n in people.iter().map(|n| n.trim()).filter(|n| !n.is_empty() && *n != ME) {
            if !self.meeting.people.iter().any(|p| p == n) { self.meeting.people.push(n.into()) }
        }
        self.persist()
    }
    /// Start a meeting that follows one or more earlier ones: the same
    /// people, and what was decided then copied into the notes.  It listens
    /// at once when `now`, else waits for `begin`.
    pub fn follow_up(&mut self, earlier: &[PathBuf], now: bool) -> Result<()> {
        self.doing("follow_up");
        let Some(first) = earlier.first() else { return self.start_or_prepare("", now) };
        let text = fs::read_to_string(first)?;
        let stem = first.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let title = text.lines().next().and_then(|l| l.strip_prefix("# ")).unwrap_or(stem).trim().to_string();
        self.start_or_prepare(&title, now)?;
        for path in earlier { self.bring_in(path)? }
        Ok(())
    }

    /// Bring an earlier meeting into the current one: a link to it, its
    /// decisions and action items, and its people.  Never its whole transcript.
    pub fn bring_in(&mut self, earlier: &Path) -> Result<()> {
        self.doing("bring_in");
        self.open_meeting()?;
        let text = crate::notelang::english(&fs::read_to_string(earlier)?).0;
        let stem = earlier.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
        let shown = earlier.strip_prefix(&self.vault).unwrap_or(earlier).display().to_string();
        if self.meeting.loaded_from.contains(&shown) { return Ok(()) }
        let carried = crate::writer::outcomes(&text);
        let m = &mut self.meeting;
        // Until the user writes something, the notes are only what was carried over.
        let untouched = m.notes.trim().is_empty() || m.notes.trim() == m.carried.trim();
        if !m.notes.is_empty() && !m.notes.ends_with('\n') { m.notes.push('\n') }
        if !m.notes.is_empty() && !m.notes.ends_with("\n\n") { m.notes.push('\n') }
        // The earlier meeting is named once: over what was left from it, when something was.
        // In the user's language, as everything else on their page: nothing reads these lines back.
        m.notes.push_str(&if carried.is_empty() { crate::words::fill("Follows [[{note}]]", &[("note", &stem)]) + "\n" } else { format!("{}\n\n{}\n", crate::words::fill("## From [[{note}]]", &[("note", &stem)]), carried.join("\n")) });
        m.notes.push('\n');
        if untouched { m.carried = m.notes.clone() }
        for p in people_in(&text) { if !m.people.contains(&p) { m.people.push(p) } }
        m.loaded_from.push(shown);
        self.persist()
    }

    pub fn stop(&mut self) -> Result<()> {
        self.doing("stop");
        if self.meeting.phase != Phase::Recording { return Err(Error::WrongPhase("Elg isn't listening")) }
        let last = self.meeting.segments.last().map_or(0.0, |s| s.at);
        self.meeting.elapsed = self.meeting.elapsed.max(last);
        self.meeting.phase = Phase::Stopped;
        self.meeting.stopped_at = time_of_day();
        self.stopped = Some(Instant::now());
        (self.talking, self.said, self.pending, self.hint, self.seek, self.found) = (None, None, None, None, None, None);
        self.saying.clear();
        // Speech in progress is captured audio: the engine finishes it before the meeting is saved.
        for chan in [Channel::System, Channel::Mic] {
            if self.meeting.unheard.contains(&chan) { self.meeting.captured += 1; self.meeting.flushing.push(chan) }
        }
        self.meeting.unheard.clear();
        // Nobody is typing any more: what was waiting for the cursor lands now.
        self.move_to_line(None)?;
        self.persist()
    }
    /// Undo the stop.  Possible until the meeting is saved.
    pub fn resume(&mut self) -> Result<()> {
        self.doing("resume");
        if self.meeting.phase != Phase::Stopped { return Err(Error::WrongPhase("There is no stopped meeting to resume")) }
        self.meeting.phase = Phase::Recording;
        // On the record where it happened: the lines heard before the stop are all in by now.
        let from = std::mem::take(&mut self.meeting.stopped_at);
        let to = time_of_day();
        self.meeting.pauses.push(Pause { after: self.meeting.segments.len(), from: if from.is_empty() { to.clone() } else { from }, to, cut_off: self.cut_off, brief: self.stopped.take().is_some_and(|at| at.elapsed() < Duration::from_secs(60)) });
        self.cut_off = false;
        self.persist()
    }
    /// Whether the stop of the meeting saved last can still be undone, from the page of its
    /// note: for as long as the note and the transcript stand as Elg wrote them.  With
    /// written notes, a voice named, or a word of the user's, it is a note like any other.
    pub fn resumable(&self, shown: &Path) -> bool {
        self.meeting.phase == Phase::Idle && self.saved.as_ref().is_some_and(|saved| saved.note == shown
            && fs::read_to_string(shown).is_ok_and(|text| text == saved.text)
            && fs::read_to_string(transcript_path(shown)).ok() == saved.said)
    }

    /// Undo that stop: the note and the transcript are taken back, and the meeting is on again
    /// where it stopped.  One that was closed before it was started waits for its start, as it did.
    /// Saved again, it has the same name.
    pub fn resume_saved(&mut self, shown: &Path) -> Result<()> {
        let can = self.resumable(shown);
        let Some(saved) = self.saved.take().filter(|_| can) else { return Err(Error::WrongPhase("There is no stopped meeting to resume")) };
        self.meeting = saved.meeting;
        // A file that will not go stays a note: nothing is lost by it.
        let _ = fs::remove_file(&saved.note);
        if saved.said.is_some() { let _ = fs::remove_file(transcript_path(&saved.note)); }
        if self.meeting.stopped_at.is_empty() {
            self.doing("prepare");
            self.meeting.phase = Phase::Ready;
            return self.persist()
        }
        self.resume()
    }

    pub fn set_title(&mut self, title: &str) -> Result<()> {
        self.open_meeting()?;
        self.meeting.title = one_line(title);
        self.persist()
    }
    /// Everyone is in the room, or the meeting is a call: chosen on the meeting
    /// before it listens, and remembered for the next one (spec: OneModeAMeeting).
    pub fn set_in_room(&mut self, on: bool) -> Result<()> {
        if self.meeting.phase != Phase::Ready { return Err(Error::WrongPhase("Choose this before the meeting starts")) }
        self.doing("room");
        self.meeting.in_room = on;
        let mut how = crate::engine::Transcriber::load(&self.data_dir);
        if how.in_room != on { how.in_room = on; let _ = how.save(&self.data_dir); }
        self.persist()
    }
    pub fn set_elapsed(&mut self, secs: f32) { self.meeting.elapsed = secs }

    fn open_meeting(&self) -> Result<()> {
        if self.meeting.phase == Phase::Idle { Err(Error::WrongPhase("No meeting is open")) } else { Ok(()) }
    }

    /// The user typed in the notepad (spec: TypeNote / EditNote / ToggleBox).
    pub fn set_notes(&mut self, markdown: &str) -> Result<()> { self.set_notes_seen(markdown, self.made) }

    /// The same, from an app that had shown the first `seen` moments when
    /// it sent this.  One that is only missing because the app had not shown
    /// it yet is kept (spec: MentionsKept).  A box the user changed, or
    /// whose moment they deleted, is theirs from now on (spec: UserTickWins).
    pub fn set_notes_seen(&mut self, markdown: &str, seen: u64) -> Result<()> {
        self.doing("notes");
        self.open_meeting()?;
        let mut text = markdown.to_string();
        let (before, after) = (checklist::items(&self.meeting.notes), checklist::items(&text));
        for words in checklist::user_changes(&self.meeting.notes, &text) {
            // A box that is ticked still cites what was said.
            let cited = self.meeting.ticks.get(&words).and_then(|&seg| self.meeting.segments.get(seg)).map(cite);
            let confirms = cited.is_some() && after.iter().any(|i| i.words == words && i.done && i.at == cited);
            self.belongs_to_user(&words, confirms);
        }
        let noted: Vec<(String, usize)> = self.meeting.ticks.iter().filter(|(w, _)| !self.meeting.user_boxes.contains(w)).map(|(w, &seg)| (w.clone(), seg)).collect();
        for (words, seg) in noted {
            let at = |items: &[checklist::Item]| items.iter().find(|i| i.words == words && !i.done).map(|i| i.at.clone());
            let (Some(Some(_)), Some(now)) = (at(&before), at(&after)) else { continue };
            if self.made_at.get(&words).is_some_and(|&r| r > seen) {
                let Some(segment) = self.meeting.segments.get(seg) else { continue };
                if let Some((_, again)) = checklist::note_talk(&text, &words, &cite(segment)) { text = again }
            } else if now.is_none() {
                self.belongs_to_user(&words, false);
            }
        }
        if self.meeting.notes != text { self.meeting.notes = text; self.persist()?; }
        Ok(())
    }

    /// The user decided about this item: the checker never touches it again.
    /// `cited`: the moment noted for it stands, since they ticked it as it was.
    fn belongs_to_user(&mut self, words: &str, cited: bool) {
        if !self.meeting.user_boxes.iter().any(|w| w == words) { self.meeting.user_boxes.push(words.into()) }
        self.meeting.waiting.retain(|(w, _)| w != words);
        if !cited { self.meeting.ticks.remove(words); }
    }

    /// How many moments were noted so far; an app passes back what it has shown.
    pub fn ticks_made(&self) -> u64 { self.made }

    /// What was said just before line `seg` of the transcript, a line for each
    /// turn: the last few, cut from the start when they are long.
    pub fn said_before(&self, seg: usize) -> String {
        let upto = seg.min(self.meeting.segments.len());
        let turns: Vec<String> = self.meeting.segments[upto.saturating_sub(TURNS_BEFORE)..upto].iter().map(|s| s.text.replace('\n', " ")).collect();
        let said = turns.join("\n");
        let cut = said.char_indices().rev().nth(CHARS_BEFORE - 1).map_or(0, |(i, _)| i);
        said[cut..].to_string()
    }

    /// The open checklist items that have not come up yet, each once.
    pub fn open_items(&self) -> Vec<String> {
        let items = checklist::items(&self.meeting.notes);
        let came_up = |words: &String| self.meeting.waiting.iter().any(|(w, _)| w == words) || items.iter().any(|i| i.words == *words && !i.done && i.at.is_some());
        let mut v: Vec<String> = vec![];
        for i in &items {
            if !i.done && !self.meeting.user_boxes.contains(&i.words) && !v.contains(&i.words) && !came_up(&i.words) { v.push(i.words.clone()) }
        }
        v
    }

    /// Note beside `words` that they were talked about in `seg`: `None` when there
    /// is nothing to note, `Some(None)` when it has to wait for the user to leave the line.
    fn try_note(&mut self, words: &str, seg: usize) -> Option<Option<Noted>> {
        if self.meeting.user_boxes.iter().any(|w| w == words) { return None }
        let at = cite(self.meeting.segments.get(seg)?);
        let (line, notes) = checklist::note_talk(&self.meeting.notes, words, &at)?;
        if self.editing_line == Some(line) { return Some(None) }
        let text = notes.lines().nth(line).unwrap_or_default().trim_end_matches('\r').to_string();
        self.meeting.notes = notes;
        self.meeting.ticks.insert(words.to_string(), seg);
        self.made += 1;
        self.made_at.insert(words.to_string(), self.made);
        Some(Some(Noted { line, text }))
    }

    /// Apply what the checker said about one turn (spec: Mention, Offer).
    /// Only the user ticks a box: an item that comes up for the first time
    /// gets that moment beside it.  An answer about a turn that is not in this
    /// meeting any more is ignored.
    pub fn checked(&mut self, asked: &Asked, verdict: &Verdict) -> Result<Vec<Noted>> {
        if let Some(found) = &verdict.found { self.listed(asked, found); self.asking.found(&self.meeting, &asked.turn, found); return Ok(vec![]) }
        if self.meeting.phase == Phase::Idle || self.meeting.segments.get(asked.seg).map(|s| &s.text) != Some(&asked.turn) { return Ok(vec![]) }
        let before = (self.meeting.segments[asked.seg].kind, self.meeting.offered.len());
        if let Some(kind) = verdict.kind { self.meeting.segments[asked.seg].kind = kind }
        let mut done = vec![];
        self.doing("tick");
        let judged: Vec<String> = verdict.about.iter().filter_map(|&i| asked.items.get(i)).cloned().collect();
        for words in &judged {
            if self.meeting.waiting.iter().any(|(w, _)| w == words) { continue }
            match self.try_note(words, asked.seg) {
                Some(Some(s)) => done.push(s),
                Some(None) => self.meeting.waiting.push((words.clone(), asked.seg)),
                None => {}
            }
        }
        let noted = !judged.is_empty();
        if noted { self.record(Some((asked.seg + 1, judged))) }
        if let Some(entry) = verdict.answer.and_then(|i| asked.known.get(i)) { self.offer(asked.seg, entry, &asked.known) }
        // Most turns are about nothing on the list: the meeting is not written to disk again for those.
        let after = (self.meeting.segments[asked.seg].kind, self.meeting.offered.len());
        if noted || after != before { self.persist()? }
        Ok(done)
    }

    /// Bring up the answer to a question that was just asked (spec: Offer):
    /// while the meeting is on, for the last thing said, once for each question.
    fn offer(&mut self, seg: usize, entry: &Entry, known: &[Entry]) {
        let busy = self.seek.is_some() || self.found().is_some() || self.asking.busy();
        let m = &mut self.meeting;
        let just_asked = m.phase == Phase::Recording && seg + 1 == m.segments.len() && m.segments[seg].kind == Kind::Question;
        // The list the user asked for and a line that comes by itself are never up together (spec: OneAtATime).
        if !just_asked || !entry.answered() || m.offered.contains(&entry.questions[0]) || busy { return }
        m.offered.push(entry.questions[0].clone());
        self.hint = Some((entry.clone(), Instant::now()));
        // Two notes may answer one question, and not alike: the one shown is not the only word on it.
        self.hint_also = known.iter().filter(|e| e.answered() && e.path != entry.path && entry.questions.iter().any(|q| e.asks(q))).count();
    }
    /// How many other notes answer the question of the hint shown.
    pub fn hint_also(&self) -> usize { if self.hint().is_some() { self.hint_also } else { 0 } }
    /// The answer to show beside the meeting right now, if any.  It goes away by itself.
    pub fn hint(&self) -> Option<&Entry> { self.hint.as_ref().filter(|(_, since)| since.elapsed() < HINT_STAYS).map(|(e, _)| e) }
    /// The user has seen it, or opened it; a list, or the looking for one, goes too (spec: PutAway, Leave).
    pub fn put_away(&mut self) { (self.hint, self.seek, self.found) = (None, None, None); self.asking.away() }
    /// The folder of questions and answers now holds `entries`: an answer that
    /// is gone from it goes from the screen too.
    pub fn answers_changed(&mut self, entries: &[Entry]) {
        if let Some((shown, since)) = self.hint.take() {
            self.hint = entries.iter().find(|e| e.answered() && e.questions[0] == shown.questions[0]).map(|e| (e.clone(), since));
        }
        if let Some(list) = &mut self.found {
            list.entries = list.entries.iter().filter_map(|was| entries.iter().find(|e| e.answered() && e.questions[0] == was.questions[0])).cloned().collect();
            list.chosen = list.chosen.min(list.entries.len().saturating_sub(1));
        }
    }

    /// The key: find the answers to what was just said (spec: Seek).  If
    /// somebody is in the middle of a turn, that turn is part of it.  A line
    /// that came up by itself, or an earlier list, makes way.
    pub fn find_answers(&mut self) -> Result<()> {
        if self.meeting.phase != Phase::Recording { return Err(Error::WrongPhase("Elg isn't listening")) }
        if self.seek.is_some() { return Ok(()) }
        // With a list up, the key goes to its next answer, and past the last puts it away.
        if let Some(list) = self.found.as_mut().filter(|l| l.up() && !l.entries.is_empty()) {
            list.chosen += 1;
            if list.chosen == list.entries.len() { self.found = None }
            return Ok(());
        }
        (self.hint, self.found) = (None, None);
        self.asking.away();
        self.seek = Some(Seek { wait: Wait::start(&self.meeting), stage: Stage::Waiting });
        self.advance();
        Ok(())
    }

    /// Move what is being looked for along: the speaker has finished or is
    /// not waited for any longer (spec: GiveUp, Quiet), and all the talk up to
    /// there is written out (spec: Find's `heard >= seek`).
    fn advance(&mut self) {
        self.asking.follow(&self.meeting);
        let Some(seek) = &mut self.seek else { return };
        let silent = matches!(seek.stage, Stage::Asked(_, since) if since.elapsed() >= CHECKER_ANSWERS);
        let waited = seek.wait.now(&self.meeting);
        if silent || waited == Waited::TooLong { return self.nothing_found() }
        if matches!(seek.stage, Stage::Waiting) && waited == Waited::There {
            let last = self.meeting.segments.last().map_or(0.0, |s| s.at);
            let recent: Vec<&Segment> = self.meeting.segments.iter().rev().take(TURNS_JUST_SAID).filter(|s| s.at >= last - JUST_SAID && !s.text.trim().is_empty()).collect();
            seek.stage = Stage::Ready(recent.into_iter().rev().map(|s| s.text.clone()).collect());
        }
    }

    /// What was just said, for the checker to find answers to: once, when it
    /// is all there.  The apps ask this after every event and a few times a second.
    pub fn sought(&mut self) -> Option<Vec<String>> {
        self.advance();
        let seek = self.seek.as_mut()?;
        let Stage::Ready(turns) = &mut seek.stage else { return None };
        let turns = std::mem::take(turns);
        // Nothing was said: there is nothing to find.
        if turns.is_empty() { self.nothing_found(); return None }
        seek.stage = Stage::Asked(turns.join("\n"), Instant::now());
        Some(turns)
    }

    /// The checker's answer to what `sought` handed out (spec: Find): only
    /// to the request that is still waiting for it.
    fn listed(&mut self, asked: &Asked, found: &[usize]) {
        if !matches!(&self.seek, Some(Seek { stage: Stage::Asked(text, _), .. }) if *text == asked.turn) { return }
        self.seek = None;
        self.found = List::of(found.iter().filter_map(|&i| asked.known.get(i)).filter(|e| e.answered()).cloned().collect());
    }

    /// There is nothing to find, or no checker to ask: the list comes with nothing in it.
    pub fn nothing_found(&mut self) { if self.seek.take().is_some() { self.found = List::of(vec![]) } }
    /// Answers are being looked for: the app says it is listening.
    pub fn looking(&self) -> bool { self.seek.is_some() }
    /// The list to show, the best answer first; empty when the folder has nothing for it.
    /// It goes away by itself, as a line does.
    pub fn found(&self) -> Option<&[Entry]> { self.found.as_ref().filter(|l| l.up()).map(|l| &l.entries[..]) }
    /// Which answer of the list is chosen: the one Open and Link are for.
    pub fn chosen(&self) -> usize { self.found.as_ref().map_or(0, |l| l.chosen) }
    /// The user chose the answer at this place in the list.
    pub fn choose(&mut self, n: usize) { if let Some(l) = self.found.as_mut().filter(|l| n < l.entries.len()) { l.chosen = n } }
    /// The answer Open and Link are for: the one chosen in the list, or the one that came up by itself.
    pub fn answer_up(&self) -> Option<&Entry> {
        match self.found() { Some(list) => list.get(self.chosen()), None => self.hint() }
    }

    /// The key that puts what was said on the page, pressed on line `line` of the notes as the
    /// editor has them (spec: Press).  The answers from the folder make way.
    pub fn press_page(&mut self, notes: &str, line: usize) {
        (self.hint, self.seek, self.found) = (None, None, None);
        // Who uses the key knows it.
        if self.tip_due { self.tip_due = false; tips_are(&self.data_dir, QUESTION_TIPS) }
        self.asking.press(&self.meeting, notes, line);
    }
    /// The question and what was said, for the checker: once, when all of it is there.  The apps
    /// ask this after every event and a few times a second.
    pub fn page_sought(&mut self) -> Option<(String, Vec<Piece>)> { self.asking.sought(&self.meeting) }
    /// There is no checker to ask.
    pub fn page_unsorted(&mut self) { self.asking.no_checker(&self.meeting) }
    /// The last thing said is ready: the editor asks `page_put` what to change.
    pub fn page_due(&mut self) -> bool { self.asking.due(&self.meeting) }
    pub fn page_put(&mut self, notes: &str) -> Option<Edit> { self.asking.put(&self.meeting, notes) }
    /// The user picked row `row` of the list.
    pub fn page_pick(&mut self, row: usize, notes: &str) -> Option<Edit> { self.asking.pick(&self.meeting, row, notes) }
    pub fn page_shows(&self) -> Shows { self.asking.shows() }

    /// The user is on notepad line `line` now (or on none).  Moments that
    /// were waiting for them to leave a line land; returns those.
    pub fn set_editing_line(&mut self, line: Option<usize>) -> Result<Vec<Noted>> {
        self.doing("line");
        self.move_to_line(line)
    }
    /// The line the user is on, as far as is known here: a stop forgets it.
    pub fn editing_line(&self) -> Option<usize> { self.editing_line }
    fn move_to_line(&mut self, line: Option<usize>) -> Result<Vec<Noted>> {
        self.left_line |= self.editing_line != line;
        self.editing_line = line;
        if self.meeting.waiting.is_empty() { return Ok(vec![]) }
        let (mut done, mut still) = (vec![], vec![]);
        for (words, seg) in std::mem::take(&mut self.meeting.waiting) {
            match self.try_note(&words, seg) {
                Some(Some(s)) => done.push(s),
                Some(None) => still.push((words, seg)),
                None => {}
            }
        }
        self.meeting.waiting = still;
        self.persist()?;
        Ok(done)
    }

    /// Copy a vault note into the notepad (spec: LoadNote).  The file is read
    /// from disk right now and is never written to.  Returns the new notepad.
    pub fn load_note(&mut self, path: &Path) -> Result<String> {
        self.doing("load");
        self.open_meeting()?;
        let text = fs::read_to_string(path)?;
        // A saved meeting is brought in as a follow-up, not pasted whole.
        if path.parent() == Some(self.vault.join(MEETINGS_DIR).as_path()) {
            self.bring_in(path)?;
            return Ok(self.meeting.notes.clone());
        }
        let m = &mut self.meeting;
        if !m.notes.is_empty() && !m.notes.ends_with('\n') { m.notes.push('\n') }
        if !m.notes.is_empty() { m.notes.push('\n') }
        m.notes.push_str(text.trim_end());
        m.notes.push('\n');
        let shown = path.strip_prefix(&self.vault).unwrap_or(path).display().to_string();
        if !m.loaded_from.contains(&shown) { m.loaded_from.push(shown) }
        self.persist()?;
        Ok(self.meeting.notes.clone())
    }

    /// Apply what the transcription engine reported (spec: Transcribe / Rediarize).
    pub fn engine_event(&mut self, ev: EngineEvent) -> Result<()> {
        self.doing("segment");
        self.open_meeting()?;
        if matches!(ev, EngineEvent::Segment { .. } | EngineEvent::Saying { .. }) { self.words = Some(Instant::now()) }
        // The turn is answered, or everything is: what was being said is said.
        match &ev {
            EngineEvent::Segment { chan, .. } | EngineEvent::Nothing { chan } => self.saying.retain(|s| s.chan != *chan),
            EngineEvent::Done => self.saying.clear(),
            _ => {}
        }
        match ev {
            EngineEvent::Heard { chan } => {
                self.doing("heard");
                // The end of speech that was in progress at the stop was captured then.
                match self.meeting.flushing.iter().position(|&c| c == chan) {
                    Some(i) => { self.meeting.flushing.remove(i); }
                    None => { self.meeting.captured += 1; self.meeting.unheard.retain(|&c| c != chan) }
                }
            }
            EngineEvent::Nothing { .. } => { self.doing("nothing"); self.answer(); }
            // Everything heard is answered: speech in progress at the stop that never became a piece had no words.
            EngineEvent::Done => {
                if self.meeting.flushing.is_empty() { return Ok(()) }
                self.doing("nothing");
                self.meeting.answered += self.meeting.flushing.len();
                self.meeting.flushing.clear();
            }
            EngineEvent::Segment { at, chan, speaker, text, lang } => {
                self.answer();
                let room = self.meeting.in_room;
                let (speaker, fixed) = self.speaker_of(chan, speaker);
                let text = crate::heard::Words::load(&self.data_dir).put(&text);
                let kind = tag(&text);
                self.meeting.elapsed = self.meeting.elapsed.max(at);
                if (chan == Channel::System || room) && speaker != ME && !anonymous(&speaker) && !self.meeting.people.contains(&speaker) { self.meeting.people.push(speaker.clone()) }
                self.meeting.segments.push(Segment { at, chan, speaker, fixed, text, kind, keep: true, lang });
                if chan == Channel::System && self.said.as_ref().is_some_and(|(since, _)| at >= since - 2.0) { self.said = None }
                // The user clicked a name while this was being said.
                if chan == Channel::System || room {
                    if let Some((name, since)) = self.pending.take() {
                        if at >= since - 2.0 && at <= since + 1.0 { self.relabel(self.meeting.segments.len() - 1, &name, true)?; }
                        else if at < since - 2.0 { self.pending = Some((name, since)) }   // an older line still catching up
                    }
                }
            }
            EngineEvent::Speaker { index, speaker } => {
                // The diarizer never wins against the user, and never touches the mic channel
                // unless everyone is in the room.
                let room = self.meeting.in_room;
                match self.meeting.segments.get_mut(index) {
                    Some(s) if !s.fixed && (s.chan == Channel::System || room) && speaker != ME && !speaker.trim().is_empty() => s.speaker = speaker,
                    _ => return Ok(()),
                }
            }
            EngineEvent::Voice { speaker, signature } => {
                let mut book = VoiceBook::load(&self.data_dir);
                match self.meeting.names.get(&speaker) {
                    // Named while the engine went on learning the voice: it is known better now.
                    Some(name) if book.known.contains_key(name) => { book.remember(name, signature); book.save(&self.data_dir)?; }
                    None if anonymous(&speaker) || book.known.contains_key(&speaker) => { self.meeting.voices.insert(speaker, signature); }
                    // The user has forgotten that voice.
                    _ => {}
                }
            }
            EngineEvent::Talking { chan, on, at, speaker } => {
                // Speech that began is owed a piece until the engine announces one, after
                // the talking ended: a stop in between must not drop it.
                self.doing("talking");
                let ear = &mut self.ears[usize::from(chan == Channel::System)];
                if on && !ear.on { ear.turns += 1 }
                ear.on = on;
                if on && self.meeting.phase == Phase::Recording && !self.meeting.unheard.contains(&chan) { self.meeting.unheard.push(chan) }
                self.record(None);
                // After a stop the engine finishes what it was hearing: nobody is speaking to Elg any more.
                if chan == Channel::System && self.meeting.phase == Phase::Recording {
                    let since = self.talking.as_ref().map_or(at, |t| t.0);
                    let who = self.meeting.names.get(&speaker).cloned().unwrap_or(speaker);
                    let voice = Some((since, who));
                    (self.talking, self.said) = if on { (voice, None) } else { (None, voice) };
                }
                if let Some(seek) = &mut self.seek { seek.wait.talking(chan, on) }
                self.asking.talking(chan, on);
                self.advance();
                return Ok(());
            }
            // Words on their way are shown, not kept: nothing of the meeting changes.
            EngineEvent::Saying { chan, at, speaker, text } => {
                if self.meeting.phase != Phase::Recording || text.trim().is_empty() {
                    self.saying.retain(|s| s.chan != chan);
                    return Ok(());
                }
                let (speaker, _) = self.speaker_of(chan, speaker);
                let now = Saying { chan, at, speaker, text: crate::heard::Words::load(&self.data_dir).put(&text) };
                // A turn keeps its place while its words grow; a new turn on the channel goes last.
                match self.saying.iter_mut().find(|s| s.chan == chan && s.at == at) {
                    Some(same) => *same = now,
                    None => { self.saying.retain(|s| s.chan != chan); self.saying.push(now) }
                }
                return Ok(());
            }
            // What a side's ring shows, and nothing of the meeting itself.
            EngineEvent::Silent { chan, on, at } => { self.ears[usize::from(chan == Channel::System)].silent = on.then_some(at); return Ok(()) }
            EngineEvent::Lag { .. } | EngineEvent::FellBack { .. } | EngineEvent::Level { .. } => return Ok(()),
        }
        self.advance();
        self.persist()
    }

    /// Whose words the engine reports on `chan`, and whether the user gave them that name.
    /// My microphone is me; system audio is somebody else (promise 1).  In the room the
    /// microphone is everyone there, me when not told apart.
    fn speaker_of(&self, chan: Channel, speaker: String) -> (String, bool) {
        let speaker = match chan {
            Channel::Mic if self.meeting.in_room && !speaker.trim().is_empty() => speaker,
            Channel::Mic => ME.to_string(),
            Channel::System if speaker.trim().is_empty() || speaker == ME => "Speaker 1".to_string(),
            Channel::System => speaker,
        };
        // A voice the user named earlier in this meeting keeps that name.
        match self.meeting.names.get(&speaker) { Some(n) => (n.clone(), true), None => (speaker, false) }
    }

    /// What is being said right now, in the order it began: to show under the
    /// transcript until each turn is finished.
    pub fn saying(&self) -> &[Saying] { &self.saying }

    /// The engine answered the oldest piece of speech it was transcribing.  An
    /// engine that does not say when it hears something is taken to have heard
    /// each piece just before answering it.
    fn answer(&mut self) {
        if self.meeting.answered == self.meeting.captured { self.meeting.captured += 1 }
        self.meeting.answered += 1;
    }

    /// The engine is gone without answering everything it heard (it was
    /// killed, or crashed): that speech is lost.  The meeting can be saved
    /// without it, and the record says so (the spec has no step that loses
    /// audio, so a trace with this in it is rejected).
    pub fn engine_gone(&mut self) -> Result<()> {
        if self.meeting.answered >= self.meeting.captured { return Ok(()) }
        self.doing("lost");
        self.meeting.answered = self.meeting.captured;
        self.meeting.flushing.clear();
        self.persist()
    }

    /// Fix a speaker name (spec: Relabel).  With `all`, every line that has
    /// the same current name is renamed.  Returns how many lines changed.
    pub fn relabel(&mut self, index: usize, name: &str, all: bool) -> Result<usize> {
        let name = name.trim();
        let old = self.meeting.segments.get(index).ok_or(Error::NoSuchLine)?.speaker.clone();
        let remote = self.meeting.segments[index].chan == Channel::System || (self.meeting.in_room && old != ME);
        if all && remote && !name.is_empty() && name != old {
            // Keep the name for the rest of this meeting, and the voice for the next ones.
            for n in self.meeting.names.values_mut() { if *n == old { *n = name.into() } }
            self.meeting.names.insert(old.clone(), name.into());
            // A corrected name replaces the wrong one in the list of people.
            if !anonymous(&old) && !self.meeting.people.iter().any(|p| p == name) { self.meeting.people.retain(|p| *p != old) }
            if !anonymous(name) && !self.meeting.people.iter().any(|p| p == name) { self.meeting.people.push(name.into()) }
            let heard = self.meeting.voices.remove(&old);
            if anonymous(name) {
                // "Speaker 3 is Speaker 1" is still nobody in particular.
                if let Some(heard) = heard { self.meeting.voices.entry(name.into()).or_insert(heard); }
            } else {
                let mut book = VoiceBook::load(&self.data_dir);
                book.rename(&old, name, heard);
                book.save(&self.data_dir)?;
            }
        }
        let mut n = 0;
        for (i, s) in self.meeting.segments.iter_mut().enumerate() {
            if i == index || (all && s.speaker == old) { s.speaker = name.into(); s.fixed = true; n += 1 }
        }
        self.persist()?;
        Ok(n)
    }

    /// Drop a line from the summary and the saved note, or restore it (spec: ToggleKeep).
    pub fn toggle_keep(&mut self, index: usize) -> Result<bool> {
        self.doing("keep");
        let s = self.meeting.segments.get_mut(index).ok_or(Error::NoSuchLine)?;
        s.keep = !s.keep;
        let k = s.keep;
        self.persist()?;
        Ok(k)
    }

    /// Save the stopped meeting as one Markdown file in the vault (spec: Save).
    /// An existing file is never overwritten (promise 9).  Nothing but text is
    /// written: there is no audio to keep (promise 10).
    pub fn save(&mut self) -> Result<PathBuf> {
        self.doing("save");
        if self.meeting.phase != Phase::Stopped { return Err(Error::WrongPhase("Stop the meeting before saving")) }
        if self.meeting.answered < self.meeting.captured { return Err(Error::WrongPhase("Still transcribing the last few seconds. Try again in a moment.")) }
        // A vault renamed or moved while the meeting was on is not made again, empty, where it was.
        if !self.vault.is_dir() { return Err(Error::WrongPhase("The folder for your notes isn't where it was. Put it back, or choose it again in Settings, then save. Your meeting stays open here.")) }
        let dir = self.vault.join(MEETINGS_DIR);
        folder(&dir)?;
        // Nobody gave it a name, but the notes open with one.  Not once a save has begun under another.
        if untitled(&self.meeting.title) && self.meeting.saving_as.is_empty() { if let Some(named) = title_in(&self.meeting.notes) { self.meeting.title = named } }
        let title = if self.meeting.title.is_empty() { "Untitled meeting".to_string() } else { self.meeting.title.clone() };
        let base = format!("{} {}", self.meeting.date, file_title(&title));
        let stem_of = |path: &Path| path.file_stem().and_then(|s| s.to_str()).unwrap_or(&base).to_string();
        // Whether what stands under a name is this meeting, from a save that was cut short: its
        // transcript word for word, or with nothing said, its note word for word.  Anything
        // else is the user's, or another meeting.
        let ours = |m: &Meeting, note: &Path| {
            let stem = stem_of(note);
            if m.segments.is_empty() {
                fs::read_to_string(note).is_ok_and(|text| text == in_language(render(m, &title, &stem)))
            } else {
                fs::read_to_string(transcript_path(note)).is_ok_and(|said| said == in_language(render_transcript(m, &title, &stem)))
            }
        };
        let taken = |e: &std::io::Error| e.kind() == std::io::ErrorKind::AlreadyExists;
        let mut wrote = false;
        let path = loop {
            // A save that was cut short goes on under the name it had chosen, when what stands there
            // is its own.  Only that name is looked at: another meeting of the same title, even one
            // that reads the same, is another meeting and keeps its own note.
            let chosen = (!self.meeting.saving_as.is_empty()).then(|| dir.join(&self.meeting.saving_as));
            let path = match chosen {
                // The note is what makes a meeting saved, and it is there: the user may have worked in it since.
                Some(note) if note.exists() && ours(&self.meeting, &note) => break note,
                Some(note) if !note.exists() && (!transcript_path(&note).exists() || ours(&self.meeting, &note)) => note,
                _ => {
                    let mut path = dir.join(format!("{base}.md"));
                    let mut n = 2;
                    // A name is free when neither a note nor a transcript has it: a note the user moved
                    // elsewhere in the vault leaves its transcript here, and that is never written over.
                    while path.exists() || transcript_path(&path).exists() { path = dir.join(format!("{base} ({n}).md")); n += 1 }
                    path
                }
            };
            // The name is on disk before the files are.  When it cannot be written down the save
            // goes on all the same: the meeting in the vault is what matters.
            self.meeting.saving_as = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
            let _ = self.persist();
            // The transcript is a file of its own, written first: the note is what makes the meeting
            // saved, so a crash in between leaves nothing that looks like a meeting.  Both are made
            // as new files: if another program took the name since it was chosen, theirs stays
            // and another name is chosen.
            let (stem, transcript) = (stem_of(&path), transcript_path(&path));
            let mut said_now = false;
            if !self.meeting.segments.is_empty() && !transcript.exists() {
                if let Some(dir) = transcript.parent() { folder(dir)? }
                match crate::write_new(&transcript, in_language(render_transcript(&self.meeting, &title, &stem)).as_bytes()) {
                    Ok(()) => said_now = true,
                    Err(e) if taken(&e) => { self.meeting.saving_as.clear(); continue }
                    Err(e) => return Err(e.into()),
                }
            }
            match crate::write_new(&path, in_language(render(&self.meeting, &title, &stem)).as_bytes()) {
                Ok(()) => { wrote = true; break path }
                Err(e) if taken(&e) => {
                    if said_now { let _ = fs::remove_file(&transcript); }
                    self.meeting.saving_as.clear();
                }
                Err(e) => return Err(e.into()),
            }
        };
        // The stop can still be undone from the note's page, while the note stands as it is now.
        // Held with nothing to listen with: remembered, for when its notes are asked for.
        if !self.meeting.listened && !self.meeting.stopped_at.is_empty() {
            let (file, mut all) = (unheard_file(&self.data_dir), unheard_all(&self.data_dir));
            if !all.contains(&path) {
                all.push(path.clone());
                if let Err(e) = crate::write_atomic(&file, &serde_json::to_vec(&all).expect("paths serialise")) { eprintln!("elg: {}: {e}", file.display()) }
            }
        }
        let kept = wrote.then(|| fs::read_to_string(&path).ok()).flatten()
            .map(|text| Saved { meeting: self.meeting.clone(), said: fs::read_to_string(transcript_path(&path)).ok(), text, note: path.clone() });
        // From here on the meeting is saved, and nothing that fails makes it unsaved again.
        // How they sounded is kept aside, so naming them later, or putting a name right, still works.
        let voices = std::mem::take(&mut self.meeting.voices);
        if !voices.is_empty() {
            let mut book = VoiceBook::load(&self.data_dir);
            book.learn(&voices);
            book.park(&path, voices);
            let _ = book.save(&self.data_dir);
        }
        self.meeting = Meeting::idle();
        self.saved = kept;
        let _ = self.persist();
        Ok(path)
    }

    /// Rename a speaker in a saved meeting, and remember the voice under that name.
    pub fn rename_saved_speaker(&self, path: &Path, old: &str, new: &str) -> Result<usize> {
        let new = new.trim();
        if !plain_name(new) { return Err(Error::WrongPhase(NOT_A_NAME)) }
        let note = note_of(path);
        let path = note.as_deref().unwrap_or(path);
        let n = rename_speaker_in_file(path, old, new)?;
        let mut book = VoiceBook::load(&self.data_dir);
        if n > 0 && book.name_parked(path, old, new) { book.save(&self.data_dir)?; }
        Ok(n)
    }

    /// Put a word that was heard wrongly right in a saved meeting, and in later ones when
    /// `later` says so (spec promise 13d).  Returns in how many places it stood.
    pub fn put_right(&self, path: &Path, heard: &str, right: &str, later: bool) -> Result<usize> {
        use crate::heard;
        if !heard::plain(heard) || !heard::plain(right) { return Err(Error::WrongPhase(heard::NOT_PLAIN)) }
        let n = heard::put_right(path, heard, right)?;
        if later && n > 0 {
            let mut words = heard::Words::load(&self.data_dir);
            words.add(heard, right);
            words.save(&self.data_dir)?;
        }
        Ok(n)
    }
    /// The words that are put right as they are heard.
    pub fn words_put_right(&self) -> Vec<crate::heard::Word> { crate::heard::Words::load(&self.data_dir).list }
    pub fn forget_word(&self, heard: &str) -> Result<bool> {
        let mut words = crate::heard::Words::load(&self.data_dir);
        let gone = words.forget(heard);
        if gone { words.save(&self.data_dir)? }
        Ok(gone)
    }

    /// The people whose voices the app knows.
    pub fn known_voices(&self) -> Vec<String> { VoiceBook::load(&self.data_dir).known.into_keys().collect() }
    pub fn forget_voice(&mut self, name: &str) -> Result<bool> {
        let mut book = VoiceBook::load(&self.data_dir);
        let gone = book.forget(name);
        if gone { book.save(&self.data_dir)?; }
        if self.meeting.voices.remove(name).is_some() { self.persist()?; }
        Ok(gone)
    }

    /// The most recent line by someone other than the user: who is (or was
    /// just) speaking.  `true` if that voice has no name yet.
    pub fn last_remote(&self) -> Option<(usize, &str, bool)> {
        let (i, s) = self.meeting.segments.iter().enumerate().rev().find(|(_, s)| s.chan == Channel::System)?;
        Some((i, s.speaker.as_str(), !s.fixed && anonymous(&s.speaker)))
    }

    /// List the people in the meeting; several names can be given with commas.
    pub fn add_people(&mut self, names: &str) -> Result<()> {
        self.open_meeting()?;
        for n in names.split([',', ';', '\n']).map(str::trim).filter(|n| !n.is_empty() && *n != ME) {
            if !self.meeting.people.iter().any(|p| p == n) { self.meeting.people.push(n.into()) }
        }
        self.persist()
    }
    pub fn remove_person(&mut self, name: &str) -> Result<()> {
        self.meeting.people.retain(|p| p != name);
        self.persist()
    }
    /// The user clicked a person's name: that is who is talking.  If they are
    /// mid-sentence the name lands on that sentence when it arrives (false);
    /// otherwise it goes to whoever spoke last (true).
    pub fn name_speaking(&mut self, name: &str) -> Result<bool> { self.name_voice(name, self.speaking_since()) }

    /// The same for the voice that began at `since`: typing a name takes a while, and
    /// somebody else may be talking by the time it is written.
    pub fn name_voice(&mut self, name: &str, since: Option<f32>) -> Result<bool> {
        self.add_people(name)?;
        let since = since.ok_or(Error::WrongPhase("Nobody on the call has spoken yet"))?;
        let still = self.meeting.phase == Phase::Recording;
        if let Some((_, who)) = self.talking.as_mut().or(self.said.as_mut()).filter(|(began, _)| still && *began == since) {
            *who = name.trim().to_string();
            self.pending = Some((name.trim().into(), since));
            return Ok(false);
        }
        let Some(index) = self.written(since) else {
            // Said, but not written out yet.
            self.pending = Some((name.trim().into(), since));
            return Ok(false);
        };
        self.relabel(index, name, true)?;
        Ok(true)
    }
    /// The line written down for the voice that began at `since`.
    fn written(&self, since: f32) -> Option<usize> {
        let room = self.meeting.in_room;
        self.meeting.segments.iter().enumerate().rev()
            .filter(|(_, s)| (s.chan == Channel::System || (room && s.speaker != ME)) && s.at >= since - 2.0 && s.at <= since + 1.0)
            .min_by(|(_, a), (_, b)| (a.at - since).abs().total_cmp(&(b.at - since).abs())).map(|(i, _)| i)
    }
    /// What the voice that began at `since` said, once it is written down: "Who was that?" shows
    /// it above the names the voice may have.
    pub fn voice_said(&self, since: Option<f32>) -> Option<&str> {
        let since = since?;
        if self.talking.as_ref().or(self.said.as_ref()).is_some_and(|(began, _)| *began == since) { return None }
        self.written(since).map(|line| self.meeting.segments[line].text.as_str())
    }
    /// When whoever `speaking` shows began.
    pub fn speaking_since(&self) -> Option<f32> {
        self.talking.as_ref().or(self.said.as_ref()).map(|(since, _)| *since).or_else(|| self.last_remote().map(|(i, _, _)| self.meeting.segments[i].at))
    }
    /// Who to show as speaking: `(name, talking right now)`.  The name is empty
    /// while a voice that has no name yet is talking.
    pub fn speaking(&self) -> Option<(String, bool)> {
        if let Some((_, who)) = self.talking.as_ref().or(self.said.as_ref()) { return Some((if anonymous(who) { String::new() } else { who.clone() }, self.talking.is_some())) }
        let (_, who, unnamed) = self.last_remote()?;
        Some((if unnamed { String::new() } else { who.to_string() }, false))
    }

    /// Whether the call is listened to in this recording; from the start of an engine on.
    pub fn listens(&mut self, call: bool) {
        self.meeting.listened = true;
        (self.hears_call, self.words) = (call, Some(Instant::now()));
        for ear in &mut self.ears { (ear.on, ear.silent) = (false, None) }
    }

    /// Which side is heard (spec promise 13a).
    pub fn hearing(&self) -> Hearing {
        let ear = |chan: Channel| self.ears[usize::from(chan == Channel::System)];
        let side = |chan: Channel| {
            if ear(chan).on { Hears::Now } else if ear(chan).turns > 0 || self.meeting.segments.iter().any(|s| s.chan == chan) { Hears::Before } else { Hears::NotYet }
        };
        let room = self.meeting.in_room;
        let (you, call) = (side(Channel::Mic), (self.hears_call && !(room && side(Channel::System) == Hears::NotYet)).then(|| side(Channel::System)));
        // Only of a side that was heard: one not heard yet stays that, and one speaking now has sound.
        let no_sound = |chan: Channel, hears: Option<Hears>| {
            let without = self.meeting.elapsed - ear(chan).silent.filter(|_| hears == Some(Hears::Before))?;
            (without >= NO_SOUND).then_some((without / 60.0) as u32)
        };
        Hearing { you, call, room, no_sound: [no_sound(Channel::Mic, Some(you)), no_sound(Channel::System, call)] }
    }

    /// The user has written a question and left its line, and may not know of the key that puts the
    /// answer there: the moment for a tip.  Once in a meeting, in three at most.
    pub fn question_tip(&mut self) -> bool {
        // The tips at the start have had their time by then.
        const SETTLED: f32 = 15.0;
        if !self.tip_due || !self.left_line || self.meeting.phase != Phase::Recording || self.meeting.elapsed < SETTLED { return false }
        self.left_line = false;
        let lines: Vec<&str> = self.meeting.notes.lines().collect();
        let open = |n: usize| self.editing_line != Some(n) && !page::answered(&lines, n) && page::asked(&self.meeting.notes, n).is_some_and(|q| q.ends_with('?'));
        if !(0..lines.len()).any(open) { return false }
        self.tip_due = false;
        tips_are(&self.data_dir, tips_given(&self.data_dir) + 1);
        true
    }

    /// For how long nobody has said anything on either side, while Elg listens.
    pub fn quiet_for(&self) -> Duration { self.quiet_at(Instant::now()) }
    fn quiet_at(&self, now: Instant) -> Duration {
        match self.words {
            Some(then) if self.meeting.phase == Phase::Recording && !self.ears.iter().any(|ear| ear.on) => now.saturating_duration_since(then),
            _ => Duration::ZERO,
        }
    }

    /// What to tell the user of a side that is not heard at all, for as long as that is so;
    /// and only when it is odd: the other side has been talking, or nobody has for a while.
    pub fn silent_side(&self) -> Option<&'static str> {
        const A_WHILE: f32 = 120.0;
        const TALKS: u32 = 5;
        if self.meeting.phase != Phase::Recording || self.meeting.elapsed < A_WHILE { return None }
        let Hearing { you, call, .. } = self.hearing();
        let said = match (you, call) {
            (Hears::NotYet, None | Some(Hears::NotYet)) => "I haven't heard anything yet. Is the right microphone chosen in Settings?",
            (Hears::NotYet, _) if self.ears[1].turns >= TALKS => "I hear the call, but not you yet. Is the right microphone chosen in Settings?",
            (_, Some(Hears::NotYet)) if self.ears[0].turns >= TALKS => "I hear you, but not the call yet. Can you hear the others on this computer?",
            _ => return None,
        };
        Some(said)
    }

    /// The same, once in a meeting: for an app that says it as a message it cannot take back.
    pub fn unheard_side(&mut self) -> Option<&'static str> {
        if self.unheard_said { return None }
        let said = self.silent_side()?;
        self.unheard_said = true;
        Some(said)
    }

    /// Names a voice in a saved meeting may have: first those who were in it and have said
    /// nothing under their name, then the others the user meets, most often first.
    pub fn names_for(&self, note: &Path) -> Vec<String> {
        let whole = whole(note).unwrap_or_default();
        self.names_among(&people_in(&whole), &speakers_in(&whole))
    }
    /// The same for a voice in the meeting that runs.
    pub fn names_now(&self) -> Vec<String> {
        let speak: Vec<String> = self.meeting.segments.iter().map(|s| s.speaker.clone()).collect();
        self.names_among(&self.meeting.people, &speak)
    }
    fn names_among(&self, here: &[String], speak: &[String]) -> Vec<String> {
        let mut names: Vec<String> = here.iter().filter(|n| !speak.contains(n)).cloned().collect();
        for (name, _) in self.everyone() { if !names.contains(&name) && !speak.contains(&name) { names.push(name) } }
        names.truncate(6);
        names
    }

    /// The notes of the last month, the newest first.  Only those are opened, and read again when they changed.
    fn recent(&self, today: chrono::NaiveDate) -> Vec<crate::todo::Note> {
        let mut cache = self.todo_cache.borrow_mut();
        let mut all: Vec<(std::time::SystemTime, crate::todo::Note)> = fs::read_dir(self.vault.join(MEETINGS_DIR)).into_iter().flatten().flatten().filter_map(|e| {
            let path = e.path();
            if path.extension()? != "md" { return None }
            let (date, title) = path.file_stem()?.to_str()?.split_once(' ').map(|(d, t)| (d.to_string(), t.to_string()))?;
            let age = (today - date.parse::<chrono::NaiveDate>().ok()?).num_days();
            if !(0..=crate::todo::DAYS).contains(&age) { return None }
            let now = seen(&fs::metadata(&path).ok().filter(|m| m.is_file())?)?;
            if cache.get(&path).is_none_or(|(then, _)| *then != now) {
                let text = fs::read_to_string(&path).unwrap_or_default();
                let note = crate::todo::Note { path: path.clone(), title: listed_title(&title, &text), date, people: people_in(&text), boxes: crate::todo::boxes(&text) };
                cache.insert(path.clone(), (now, note));
            }
            let made = fs::metadata(transcript_path(&path)).ok().and_then(|m| m.created().or_else(|_| m.modified()).ok()).unwrap_or(now.0);
            Some((made, cache[&path].1.clone()))
        }).collect();
        all.sort_by(|(made_a, a), (made_b, b)| b.date.cmp(&a.date).then(made_b.cmp(made_a)).then(b.path.cmp(&a.path)));
        all.into_iter().map(|(_, note)| note).collect()
    }

    /// What is still to do, yours first (spec promise 13c).
    pub fn todo(&self, today: chrono::NaiveDate) -> Vec<crate::todo::ToDo> { crate::todo::list(&self.recent(today), &self.ticked) }

    /// The user ticks an item on the list, or takes that back.  It is done in each note that
    /// has the item, on what the note holds at that moment.
    pub fn tick(&mut self, key: &str, today: chrono::NaiveDate) -> Result<()> {
        let back = self.ticked.remove(key);
        let done = back.is_none();
        let mut ticked = vec![];
        for path in back.unwrap_or_else(|| self.recent(today).into_iter().map(|n| n.path).collect()) {
            let Ok(text) = fs::read_to_string(&path) else { continue };
            let new = crate::todo::tick(&text, key, done);
            if new == text { continue }
            if crate::write_unless_changed(&path, &text, &new)? == crate::Kept::Written {
                // A ticked note is as long as it was, and may have the time it had: it is read again.
                self.todo_cache.borrow_mut().remove(&path);
                ticked.push(path);
            }
        }
        if done && !ticked.is_empty() { self.ticked.insert(key.into(), ticked); }
        Ok(())
    }

    /// Saved meetings, newest first.  The files are the meetings; there is no second copy.
    /// Whether a meeting has been saved in this vault: the first note found
    /// says so, without the whole list being made.
    pub fn has_saved(&self) -> bool {
        fs::read_dir(self.vault.join(MEETINGS_DIR)).into_iter().flatten().flatten()
            .any(|e| e.path().extension().is_some_and(|x| x == "md") && e.file_type().is_ok_and(|k| !k.is_dir()))
    }

    pub fn library(&self) -> Vec<SavedMeeting> {
        use std::time::SystemTime;
        // When a file was made, or last changed where the file system does not keep that.
        let made = |m: &fs::Metadata| m.created().or_else(|_| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
        let mut v: Vec<(SystemTime, SavedMeeting)> = fs::read_dir(self.vault.join(MEETINGS_DIR)).into_iter().flatten().flatten()
            .filter_map(|e| {
                let path = e.path();
                if path.extension()? != "md" { return None }
                // Only a file is a meeting: a folder or a pipe with a note's name is not opened.
                // One look at the file serves for all that is asked of it: this runs every second.
                let meta = fs::metadata(&path).ok().filter(|m| m.is_file())?;
                let stem = path.file_stem()?.to_str()?.to_string();
                let (date, title) = match stem.split_once(' ') {
                    Some((d, t)) if d.len() == 10 && d.as_bytes()[4] == b'-' => (d.to_string(), t.to_string()),
                    _ => (String::new(), stem),
                };
                let now = seen(&meta)?;
                let mut cache = self.people_cache.borrow_mut();
                let (people, title) = match cache.get(&path) {
                    Some((then, people, title)) if *then == now => (people.clone(), title.clone()),
                    _ => {
                        let note = fs::read_to_string(&path).unwrap_or_default();
                        let (people, title) = (people_in(&note), listed_title(&title, &note));
                        cache.insert(path.clone(), (now, people.clone(), title.clone()));
                        (people, title)
                    }
                };
                // The transcript is written once, when the meeting is saved; the note is written
                // anew each time a box is ticked, so its own time would move it up the list.
                let note_made = made(&meta);
                let when = fs::metadata(transcript_path(&path)).map(|m| made(&m)).unwrap_or(note_made);
                Some((when, SavedMeeting { path, title, date, people }))
            }).collect();
        // Newest first: by the day in the name, and within a day by when the file was made,
        // so the meeting of the afternoon comes before the morning's whatever they are called.
        v.sort_by(|(made_a, a), (made_b, b)| b.date.cmp(&a.date).then(made_b.cmp(made_a)).then(b.path.cmp(&a.path)));
        v.into_iter().map(|(_, m)| m).collect()
    }

    /// Everyone met so far, with how many saved meetings they were in; most first.
    pub fn everyone(&self) -> Vec<(String, usize)> { everyone_in(&self.library()) }
}

/// Everyone in these meetings, with how many they were in; most first.
pub fn everyone_in(meetings: &[SavedMeeting]) -> Vec<(String, usize)> {
    let mut count: BTreeMap<&String, usize> = BTreeMap::new();
    for person in meetings.iter().flat_map(|m| &m.people) { *count.entry(person).or_default() += 1 }
    let mut all: Vec<_> = count.into_iter().map(|(name, n)| (name.clone(), n)).collect();
    all.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    all
}

/// Who was in a saved meeting: the people listed in it and everyone named in
/// its transcript.  Not the user, and not voices that never got a name.
pub fn people_in(text: &str) -> Vec<String> {
    let text = &crate::notelang::english(text).0;
    let mut people: Vec<String> = vec![];
    let mut add = |n: &str| { let n = n.trim(); if !n.is_empty() && n != ME && !anonymous(n) && !people.iter().any(|p| p == n) { people.push(n.to_string()) } };
    for line in text.lines().zip(crate::checklist::in_code(text)).filter(|(_, code)| !code).map(|(l, _)| l) {
        if let Some(list) = line.strip_prefix("People: ") {
            for part in list.split("[[").skip(1) { if let Some((name, _)) = part.split_once("]]") { add(name) } }
        } else if let Some(rest) = line.strip_prefix("**") {
            if let Some((name, after)) = rest.split_once("**") { if after.starts_with(" (") { add(name) } }
        }
    }
    people
}

/// Where a meeting file that could not be read is kept, in the data folder.
pub const SET_ASIDE: &str = "current.unreadable.json";

/// What is asked before giving the voice `old` the name `new` makes two voices of a saved
/// meeting one person, as somebody else speaks under that name already: they cannot be taken
/// apart again.  Nothing where it is only a name.
pub fn joining(whole: &str, old: &str, new: &str) -> Option<String> {
    use crate::words::fill;
    let new = new.trim();
    let joins = new != old && speakers_in(whole).iter().any(|name| name == new);
    joins.then(|| fill("{old} and {new} become one person", &[("old", &label(old)), ("new", &new)]))
}

/// What is said once the voice `old` has the name `new` in a saved meeting, and has become
/// one person with another voice where they are `joined`.
pub fn renamed(old: &str, new: &str, joined: bool) -> String {
    use crate::words::fill;
    let new = new.trim();
    if joined { return fill("{old} and {new} are one person now.", &[("old", &label(old)), ("new", &new)]) }
    if anonymous(old) { return fill("Changed to {name}.", &[("name", &new)]) }
    fill("Changed to {name} in the transcript. Write the notes again, and they'll say {name} too.", &[("name", &new)])
}

/// Rename a speaker in a saved meeting file.  The file is re-read and written
/// in one step, so edits made in Obsidian meanwhile are kept (assumption A7).
pub fn rename_speaker_in_file(path: &Path, old: &str, new: &str) -> Result<usize> {
    let note = note_of(path);
    let path = note.as_deref().unwrap_or(path);
    // Only somebody who speaks in the meeting can be renamed: nothing else in the note is a name.
    if !speakers_in(&whole(path)?).iter().any(|name| name == old) { return Ok(0) }
    let transcript = transcript_path(path);
    let said = if transcript.exists() { rename_speaker_in_one(&transcript, old, new, false)? } else { 0 };
    if said > 0 { name_ticks_in_note(path, &transcript, new.trim())? }
    // Someone who spoke is on the note's list of people even if no line of theirs is in the note.
    Ok(said + rename_speaker_in_one(path, old, new, said > 0)?)
}

/// The ticks in a note that cite a line `who` said get their name.
fn name_ticks_in_note(note: &Path, transcript: &Path, who: &str) -> Result<()> {
    if !citable(who) { return Ok(()) }
    let theirs = format!("**{who}** (");
    let said: BTreeMap<String, String> = fs::read_to_string(transcript)?.lines()
        .filter(|l| l.trim_start_matches('~').starts_with(&theirs))
        .filter_map(|l| Some((l.rsplit_once(" ^")?.1.to_string(), who.to_string()))).collect();
    let text = fs::read_to_string(note)?;
    let named = checklist::name_ticks(&text, &said);
    if named != text { write_atomic(note, named.as_bytes())? }
    Ok(())
}

fn rename_speaker_in_one(path: &Path, old: &str, new: &str, spoke: bool) -> Result<usize> {
    let (text, lang) = crate::notelang::english(&fs::read_to_string(path)?);
    let new = new.trim();
    // A name stands in front of a line somebody said, and in brackets after a point that cites
    // them.  The same words in bold anywhere else are the user's, or part of what was said.
    let (label, cited) = (format!("**{old}** ("), [format!("(**{old}**, "), format!("(**{old}**)")]);
    let mut n = 0;
    // "Speaker 2" is a label nobody would type: where Elg wrote the notes it is put right in the
    // sentences too.  A real name is not, and what the user typed is theirs (spec promise 13b).
    let label_only = anonymous(old) && old.starts_with("Speaker ") && text.lines().any(|l| l.starts_with("_Written "));
    let mut written = false;
    let renamed: Vec<String> = text.split('\n').map(|line| {
        if let Some(name) = line.strip_prefix("## ") { written = label_only && name.trim() == "Notes" }
        if written { return instead_of(line, old, new) }
        let struck = line.len() - line.trim_start_matches('~').len();
        let mut line = match line[struck..].strip_prefix(&label) {
            Some(rest) => { n += 1; format!("{}**{new}** ({rest}", &line[..struck]) }
            None => line.to_string(),
        };
        for from in &cited {
            n += line.matches(from.as_str()).count();
            line = line.replace(from.as_str(), &from.replace(old, new));
        }
        line
    }).collect();
    if n > 0 || spoke {
        // The list of people follows: the old name goes, the new one is on it.
        let somebody = !anonymous(new) && new != "Me";
        let mut lines: Vec<String> = renamed.iter().map(|line| match line.strip_prefix("People: ") {
            Some(list) => {
                let mut names: Vec<&str> = list.split("[[").skip(1).filter_map(|p| p.split_once("]]")).map(|p| p.0).filter(|n| *n != old).collect();
                if !names.contains(&new) && somebody { names.push(new) }
                format!("People: {}", names.iter().map(|n| format!("[[{n}]]")).collect::<Vec<_>>().join(", "))
            }
            None => line.to_string(),
        }).collect();
        // A meeting saved without people gets its list now, where it would have stood: the
        // one just named is in it, at home and in Obsidian.  What was said has no such list.
        if somebody && note_of(path).is_none() && !lines.iter().any(|l| l.starts_with("People: ")) {
            if let Some(at) = lines.iter().position(|l| l.starts_with("Transcript: [[") || l.starts_with("## ")) {
                lines.splice(at..at, [format!("People: [[{new}]]"), String::new()]);
            }
        }
        write_atomic(path, crate::notelang::localised(&lines.join("\n"), lang).as_bytes())?
    }
    Ok(n)
}

/// The line with every whole `old` in it made `new`: "Speaker 1" is not the start of "Speaker 12".
fn instead_of(line: &str, old: &str, new: &str) -> String {
    let (mut out, mut rest) = (String::with_capacity(line.len()), line);
    while let Some(at) = rest.find(old) {
        let after = &rest[at + old.len()..];
        let whole = !out.ends_with(char::is_alphanumeric) && !rest[..at].ends_with(char::is_alphanumeric) && !after.starts_with(char::is_alphanumeric);
        out.push_str(&rest[..at]);
        out.push_str(if whole { new } else { old });
        rest = after;
    }
    out + rest
}

/// Each segment's block id in the transcript file: `t-` and its minutes and seconds, with
/// `-2`, `-3` for further lines in the same second.  In minutes past the hour too (`t-11918`
/// at 1:59:18), as in every transcript Elg has written: what links to a line stays the same.
pub(crate) fn anchors(m: &Meeting) -> Vec<String> {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    m.segments.iter().map(|s| {
        let at = s.at.max(0.0) as u32;
        let base = format!("t-{:02}{:02}", at / 60, at % 60);
        let n = seen.entry(base.clone()).or_default();
        *n += 1;
        if *n == 1 { base } else { format!("{base}-{n}") }
    }).collect()
}

/// The moments still standing in the notes, by item: the segment each cites.
fn standing_ticks(m: &Meeting) -> BTreeMap<String, usize> {
    checklist::items(&m.notes).into_iter().filter(|i| i.at.is_some())
        .filter_map(|i| m.ticks.get(&i.words).filter(|&&seg| seg < m.segments.len()).map(|&seg| (i.words, seg)))
        .collect()
}

/// A note or transcript as it is written to the vault: in the app's language.
fn in_language(text: String) -> String { crate::notelang::localised(&text, &crate::words::language()) }

fn render(m: &Meeting, title: &str, stem: &str) -> String {
    let mut o = format!("# {title}\n\n{}", m.date);
    if m.elapsed > 0.0 { o.push_str(&format!(" · {} min", (m.elapsed / 60.0).ceil() as u32)) }
    // Links, so that in Obsidian each person's page lists the meetings they were in.
    let mut people = m.people.clone();
    for s in &m.segments { if s.chan == Channel::System && !anonymous(&s.speaker) && !people.contains(&s.speaker) { people.push(s.speaker.clone()) } }
    if !people.is_empty() { o.push_str(&format!("\n\nPeople: {}", people.iter().map(|n| format!("[[{n}]]")).collect::<Vec<_>>().join(", "))) }
    if !m.segments.is_empty() { o.push_str(&format!("\n\nTranscript: [[{stem} transcript]]")) }
    if let Some(line) = pauses_line(&m.pauses) { o.push_str(&format!("\n\n{line}")) }
    o.push_str("\n\n## Notes\n\n");
    // The moment beside an item links to the line of the transcript it cites.
    let ids = anchors(m);
    let links = standing_ticks(m).into_iter()
        .map(|(words, seg)| (words, format!("[[{stem} transcript#^{}|{}]]", ids[seg], cite(&m.segments[seg])))).collect();
    let quoted = page::quoted(&m.notes, &m.segments).into_iter()
        .map(|(line, seg)| (line, format!("[[{stem} transcript#^{}|{}]]", ids[seg], cite(&m.segments[seg])))).collect();
    let notes = checklist::link_ticks(&page::link_quotes(&m.notes, &quoted), &links);
    o.push_str(if notes.trim().is_empty() { "_No notes typed._" } else { notes.trim_end() });
    o.push('\n');
    // The summary is picked from the transcript itself, so it can only say what was said.
    let points = crate::summarize::key_points(m);
    if !points.is_empty() {
        o.push_str("\n## Summary\n\n");
        for i in points { let s = &m.segments[i]; o.push_str(&format!("- {} (**{}**, {})\n", s.text, s.speaker, clock(s.at))) }
    }
    let picked: Vec<&Segment> = m.segments.iter().filter(|s| s.keep && matches!(s.kind, Kind::Decision | Kind::Action)).collect();
    if !picked.is_empty() {
        o.push_str("\n## Decisions and action items\n\n");
        for s in picked { o.push_str(&format!("- {}: {} (**{}**, {})\n", s.kind.label(), s.text, s.speaker, clock(s.at))) }
    }
    let asked = crate::questions::asked_in(&m.segments);
    if !asked.is_empty() {
        o.push_str("\n## Questions\n\n");
        for a in asked {
            o.push_str(&format!("- {} (**{}**, {})\n", a.question, a.by, clock(a.at)));
            if let Some(said) = a.said { o.push_str(&format!("  - {} (**{}**)\n", said.text, said.by)) }
        }
    }
    o
}

/// The transcript of a meeting, as the file that goes beside its note.
fn render_transcript(m: &Meeting, title: &str, stem: &str) -> String {
    let mut o = format!("# {title} – transcript\n\nNotes: [[{stem}]]\n\n## Transcript\n\n");
    // In a meeting held in more than one language, each line says which.
    let mut langs: Vec<&str> = m.segments.iter().map(|s| s.lang.as_str()).filter(|l| !l.is_empty()).collect();
    langs.sort_unstable(); langs.dedup();
    let ids = anchors(m);
    let cited: Vec<usize> = standing_ticks(m).into_values().chain(page::quoted(&m.notes, &m.segments).into_values()).collect();
    let marks = |i: usize| m.pauses.iter().filter(move |p| p.after == i).map(|p| format!("{}\n\n", p.mark()));
    for (i, s) in m.segments.iter().enumerate() {
        for mark in marks(i) { o.push_str(&mark) }
        let id = if cited.contains(&i) { format!(" ^{}", ids[i]) } else { String::new() };
        let lang = if langs.len() > 1 && !s.lang.is_empty() { format!(", {}", s.lang) } else { String::new() };
        // A line the user dropped stays in the record, struck out; the notes are never written from it.
        let (open, close) = if s.keep { ("", "") } else { ("~~", "~~") };
        o.push_str(&format!("{open}**{}** ({}{lang}): {}{close}{id}\n\n", s.speaker, clock(s.at), s.text))
    }
    for mark in marks(m.segments.len()) { o.push_str(&mark) }
    o
}

/// Where the transcript of a saved meeting is kept: beside the note, in a
/// folder of its own, so the note is the notes and nothing else.
pub fn transcript_path(note: &Path) -> PathBuf {
    let stem = note.file_stem().and_then(|s| s.to_str()).unwrap_or("meeting");
    note.parent().unwrap_or(Path::new(".")).join(TRANSCRIPTS_DIR).join(format!("{stem} transcript.md"))
}

/// The note a transcript file belongs to, when the file is a transcript.
pub fn note_of(path: &Path) -> Option<PathBuf> {
    let dir = path.parent()?;
    if dir.file_name()? != TRANSCRIPTS_DIR { return None }
    let stem = path.file_stem()?.to_str()?.strip_suffix(" transcript")?;
    Some(dir.parent()?.join(format!("{stem}.md")))
}

/// A saved meeting with its transcript: the note, and after it what was
/// said.  A meeting saved by an earlier version has the transcript in the
/// note already.
pub fn whole(note: &Path) -> std::io::Result<String> {
    let mut text = crate::notelang::english(&fs::read_to_string(note)?).0;
    // The file beside the note is the transcript, whatever heading the user typed in their notes.
    if let Ok(said) = fs::read_to_string(transcript_path(note)).map(|said| crate::notelang::english(&said).0) {
        if let Some(at) = said.find("## Transcript") {
            if !text.ends_with('\n') { text.push('\n') }
            text.push('\n');
            text.push_str(&said[at..]);
        }
    }
    Ok(text)
}

/// Said when a speaker is to be called something that is no name.
pub const NOT_A_NAME: &str = "A name is plain words, at most 60 letters: no * [ ] | # ^ ` < > and no line breaks.";

/// Whether somebody can be called this in a note: the marks that mean
/// something in Markdown and in links would break the lines and links it stands in.
pub fn plain_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 60
        && !name.contains(['*', '[', ']', '|', '#', '^', '`', '<', '>', '\u{2028}', '\u{2029}']) && !name.chars().any(char::is_control)
}

/// Everyone who has a line in a transcript, in order of first speaking.
pub fn speakers_in(text: &str) -> Vec<String> {
    let mut names: Vec<String> = vec![];
    for line in text.lines() {
        if let Some((name, after)) = line.strip_prefix("**").and_then(|r| r.split_once("**")) {
            if after.starts_with(" (") && !names.iter().any(|n| n == name) { names.push(name.to_string()) }
        }
    }
    names
}

/// A stand-in for the small decision model: simple wording rules.  It only
/// decides which lines a summary offers; the user can drop any of them.
pub fn tag(text: &str) -> Kind {
    let t = text.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
    if has(&["i'll ", "i will ", "can you ", "could you ", "need to ", "needs to ", "action item", "follow up", "send ", "draft "]) && !t.trim_end().ends_with('?') {
        Kind::Action
    } else if has(&["we decided", "decided", "agreed", "let's go with", "we'll go with", "we will ", "we'll ", "stays at", "goes first", "go live", "final:"]) && !t.trim_end().ends_with('?') {
        Kind::Decision
    } else if t.trim_end().ends_with('?') && t.split_whitespace().count() > 3 {
        Kind::Question
    } else { Kind::Other }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn me_and_a_voice_without_a_name_are_shown_in_the_app_s_language() {
        for (kept, en, nb) in [("Me", "Me", "Meg"), ("Speaker 2", "Speaker 2", "Stemme 2"), ("Speaker 12", "Speaker 12", "Stemme 12"),
                               // A name is a name, and so is what only looks like a label.
                               ("Lina", "Lina", "Lina"), ("Me too", "Me too", "Me too"), ("Speaker", "Speaker", "Speaker"), ("Speaker two", "Speaker two", "Speaker two"), ("Speaker 2b", "Speaker 2b", "Speaker 2b"), ("", "", "")] {
            assert_eq!(label(kept), en);
            assert_eq!(label_in(kept, crate::words::norwegian), nb, "{kept}");
        }
    }

    #[test]
    fn a_speaker_line_in_a_code_block_is_no_person() {
        let note = "# Notes\n\n**Ada** (00:10): hello\n```\n**Bob** (00:20): an example\n```\n";
        assert_eq!(people_in(note), ["Ada"]);
    }
    fn seg(chan: Channel, speaker: &str, text: &str) -> EngineEvent {
        EngineEvent::Segment { at: 1.0, chan, speaker: speaker.into(), text: text.into(), lang: String::new() }
    }
    fn dirs() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let (d, v) = (t.path().join("data"), t.path().join("vault"));
        fs::create_dir_all(&v).unwrap();
        (t, d, v)
    }

    fn asked(s: &Store, seg: usize, items: &[&str]) -> crate::checker::Asked {
        crate::checker::Asked { seg, turn: s.meeting.segments[seg].text.clone(), items: items.iter().map(|i| i.to_string()).collect(), known: Default::default() }
    }
    fn about(which: &[usize]) -> crate::checker::Verdict { crate::checker::Verdict { about: which.to_vec(), ..Default::default() } }

    fn recorded(path: &Path) -> Vec<serde_json::Value> {
        fs::read_to_string(path).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    #[test]
    fn meetings_of_one_day_come_newest_first_and_a_tick_does_not_move_one() {
        let (_t, d, v) = dirs();
        let s = Store::open(&d, &v).unwrap();
        let dir = v.join(MEETINGS_DIR);
        fs::create_dir_all(&dir).unwrap();
        for name in ["2026-12-18 Old", "2026-12-19 Sync (9)", "2026-12-19 Zebra", "2026-12-19 Sync (10)"] {
            let note = dir.join(format!("{name}.md"));
            // No heading of their own: they are listed by their files' names.
            fs::write(&note, "words\n").unwrap();
            if name != "2026-12-19 Zebra" { fs::create_dir_all(transcript_path(&note).parent().unwrap()).unwrap(); fs::write(transcript_path(&note), "said\n").unwrap() }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        let order = |s: &Store| s.library().into_iter().map(|m| m.title).collect::<Vec<_>>();
        assert_eq!(order(&s), ["Sync (10)", "Zebra", "Sync (9)", "Old"]);
        if fs::metadata(dir.join("2026-12-19 Zebra.md")).and_then(|m| m.created()).is_ok() {
            // A tick is saved as a new file put in the old one's place.
            std::thread::sleep(std::time::Duration::from_millis(30));
            crate::write_atomic(&dir.join("2026-12-19 Sync (9).md"), b"words\n- [x] ticked\n").unwrap();
            assert_eq!(order(&s), ["Sync (10)", "Zebra", "Sync (9)", "Old"]);
        }
    }

    #[test]
    fn a_traced_meeting_is_recorded_in_the_specs_terms() {
        let (t, d, v) = dirs();
        let file = t.path().join("trace.jsonl");
        let mut s = Store::open(&d, &v).unwrap();
        s.trace_to(&file).unwrap();
        s.start("Sync").unwrap();
        s.set_notes("# Agenda\n- [ ] pricing\n- [ ] roadmap").unwrap();
        s.engine_event(seg(Channel::System, "", "Pricing is settled.")).unwrap();
        s.checked(&asked(&s, 0, &["pricing", "roadmap"]), &about(&[0])).unwrap();
        s.set_notes("# Agenda\n- [x] pricing ✓ 00:01\n- [x] roadmap").unwrap();
        s.stop().unwrap();
        s.save().unwrap();
        let r = recorded(&file);
        let evs: Vec<&str> = r.iter().map(|l| l["ev"].as_str().unwrap()).collect();
        assert_eq!(evs, ["init", "start", "notes", "segment", "tick", "notes", "stop", "save"]);
        assert_eq!(r[0]["phase"], "idle");
        assert_eq!(r[2]["notes"], serde_json::json!([
            {"w": "# Agenda", "box": "none", "tick": 0, "yours": false},
            {"w": "pricing", "box": "open", "tick": 0, "yours": false},
            {"w": "roadmap", "box": "open", "tick": 0, "yours": false}]));
        assert_eq!(r[3]["transcript"], serde_json::json!([{"w": "Pricing is settled.", "chan": "system", "keep": true}]));
        // The checker's judgement comes with the suggestion it caused; segments count from 1, as in the spec.
        assert_eq!((r[4]["seg"].clone(), r[4]["about"].clone()), (serde_json::json!(1), serde_json::json!(["pricing"])));
        assert_eq!(r[4]["notes"][1], serde_json::json!({"w": "pricing", "box": "open", "tick": 1, "yours": false}));
        // The user confirmed it: theirs, and still citing that segment.
        assert_eq!(r[5]["notes"][1], serde_json::json!({"w": "pricing", "box": "done", "tick": 1, "yours": true}));
        assert_eq!(r[5]["notes"][2], serde_json::json!({"w": "roadmap", "box": "done", "tick": 0, "yours": true}));
        assert_eq!((r[7]["phase"].clone(), r[7]["notes"].clone()), (serde_json::json!("idle"), serde_json::json!([])));
        assert_eq!((r[3]["captured"].clone(), r[3]["answered"].clone(), r[3]["unheard"].clone()), (serde_json::json!(1), serde_json::json!(1), serde_json::json!([])));
    }

    fn silent(chan: Channel, on: bool, at: f32) -> EngineEvent { EngineEvent::Silent { chan, on, at } }

    #[test]
    fn each_side_has_a_name_a_ring_and_what_is_said_of_it() {
        use Ring::{Dotted, Filled, Whole};
        let said = |h: Hearing| h.sides().into_iter().map(|s| (s.ring, s.says)).collect::<Vec<_>>();
        let both = Hearing { you: Hears::Now, call: Some(Hears::Before), room: false, no_sound: [None, None] };
        assert_eq!(said(both), [(Filled, "You: speaking now".to_string()), (Whole, "Call: heard".to_string())]);
        // A side that was heard and has given no sound for a minute has the ring of one not heard yet, and says for how long.
        let quiet = Hearing { you: Hears::Before, call: Some(Hears::NotYet), room: false, no_sound: [Some(3), None] };
        assert_eq!(said(quiet), [(Dotted, "You: no sound for 3 min".to_string()), (Dotted, "Call: not heard yet".to_string())]);
        // In a room everyone is one side, and the call is none until it is heard.
        let room = Hearing { you: Hears::Before, call: None, room: true, no_sound: [None, None] };
        assert_eq!(room.sides(), [Side { name: "Room".into(), ring: Whole, says: "Room: heard".into() }]);
    }

    #[test]
    fn a_side_that_was_heard_and_gives_no_sound_for_a_minute_has_its_dotted_ring_back_and_nothing_is_said() {
        let t = tempfile::tempdir().unwrap();
        let mut s = Store::open(&t.path().join("data"), t.path()).unwrap();
        s.start("Call").unwrap();
        s.listens(true);
        speaks(&mut s, Channel::Mic, 6);
        speaks(&mut s, Channel::System, 6);
        // The call gives no sound from 100 s on, while I go on talking.
        s.engine_event(silent(Channel::System, true, 100.0)).unwrap();
        s.set_elapsed(159.0);
        assert_eq!(s.hearing().no_sound, [None, None], "not yet a minute");
        s.set_elapsed(160.0);
        assert_eq!(s.hearing().no_sound, [None, Some(1)]);
        assert_eq!(s.hearing().call, Some(Hears::Before), "it was heard, and that stands");
        s.set_elapsed(100.0 + 10.0 * 60.0 + 59.0);
        assert_eq!(s.hearing().no_sound, [None, Some(10)], "in whole minutes");
        assert_eq!(s.silent_side(), None, "nothing is said of it, however long it lasts");
        // Each side by itself: an hour of nothing from my microphone while the call talks.
        s.engine_event(silent(Channel::System, false, 800.0)).unwrap();
        assert_eq!(s.hearing().no_sound, [None, None], "whole again at the first sound");
        s.engine_event(silent(Channel::Mic, true, 800.0)).unwrap();
        s.set_elapsed(800.0 + 3600.0);
        assert_eq!(s.hearing().no_sound, [Some(60), None]);
        assert_eq!(s.silent_side(), None);
        // Somebody speaking there now is not without sound, whatever was said before.
        s.engine_event(talking(Channel::Mic, true)).unwrap();
        assert_eq!((s.hearing().you, s.hearing().no_sound), (Hears::Now, [None, None]));
    }

    #[test]
    fn a_side_not_heard_yet_stays_not_heard_yet_and_a_new_engine_starts_afresh() {
        let t = tempfile::tempdir().unwrap();
        let mut s = Store::open(&t.path().join("data"), t.path()).unwrap();
        s.start("Call").unwrap();
        s.listens(true);
        s.engine_event(silent(Channel::Mic, true, 0.0)).unwrap();
        s.set_elapsed(300.0);
        assert_eq!((s.hearing().you, s.hearing().no_sound), (Hears::NotYet, [None, None]));
        // Heard at last, and without sound again from 400 s on.
        s.engine_event(silent(Channel::Mic, false, 310.0)).unwrap();
        speaks(&mut s, Channel::Mic, 1);
        s.engine_event(silent(Channel::Mic, true, 400.0)).unwrap();
        s.set_elapsed(700.0);
        assert_eq!(s.hearing().no_sound, [Some(5), None]);
        // The engine that said so is gone: the next one has not said anything yet.
        s.listens(true);
        assert_eq!(s.hearing().no_sound, [None, None]);
    }

    fn heard(chan: Channel) -> EngineEvent { EngineEvent::Heard { chan } }
    fn talking(chan: Channel, on: bool) -> EngineEvent { EngineEvent::Talking { chan, on, at: 1.0, speaker: String::new() } }

    fn saying(chan: Channel, speaker: &str, text: &str) -> EngineEvent { EngineEvent::Saying { chan, at: 4.0, speaker: speaker.into(), text: text.into() } }

    #[test]
    fn words_on_their_way_are_shown_until_the_turn_is_finished_and_never_kept() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        let before = fs::read(d.join("current.json")).unwrap();
        s.engine_event(saying(Channel::System, "", "So the price")).unwrap();
        s.engine_event(saying(Channel::Mic, "", "Hold on")).unwrap();
        s.engine_event(saying(Channel::System, "", "So the price stays")).unwrap();
        let shown = |s: &Store| s.saying().iter().map(|x| (x.speaker.clone(), x.text.clone())).collect::<Vec<_>>();
        // In the order the turns began: a line does not move when its words grow.
        assert_eq!(shown(&s), [("Speaker 1".to_string(), "So the price stays".to_string()), ("Me".to_string(), "Hold on".to_string())]);
        // Nothing of the meeting changed: no transcript line, nothing written to disk.
        assert!(s.meeting.segments.is_empty());
        assert_eq!(fs::read(d.join("current.json")).unwrap(), before);
        // The finished turn takes the place of its words; noise leaves none.
        s.engine_event(heard(Channel::System)).unwrap();
        s.engine_event(seg(Channel::System, "", "So the price stays as it is.")).unwrap();
        assert_eq!(shown(&s), [("Me".to_string(), "Hold on".to_string())]);
        s.engine_event(heard(Channel::Mic)).unwrap();
        s.engine_event(EngineEvent::Nothing { chan: Channel::Mic }).unwrap();
        assert!(s.saying().is_empty());
        assert_eq!(s.meeting.segments.len(), 1);
    }

    #[test]
    fn words_on_their_way_carry_the_name_the_user_gave_the_voice_and_go_when_taken_back() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        s.engine_event(heard(Channel::System)).unwrap();
        s.engine_event(seg(Channel::System, "Speaker 2", "Hello.")).unwrap();
        s.relabel(0, "Lena", true).unwrap();
        s.engine_event(saying(Channel::System, "Speaker 2", "And then")).unwrap();
        assert_eq!(s.saying()[0].speaker, "Lena");
        // The engine takes them back: it was not speech after all.
        s.engine_event(saying(Channel::System, "", "")).unwrap();
        assert!(s.saying().is_empty());
        // Once the meeting is stopped, nothing new is shown as being said.
        s.stop().unwrap();
        s.engine_event(saying(Channel::System, "", "Too late")).unwrap();
        assert!(s.saying().is_empty());
    }

    #[test]
    fn a_meeting_is_saved_only_once_every_piece_of_speech_was_answered() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        s.engine_event(heard(Channel::Mic)).unwrap();
        s.engine_event(seg(Channel::Mic, "", "Pricing stays.")).unwrap();
        s.engine_event(heard(Channel::System)).unwrap();
        s.stop().unwrap();
        assert!(s.save().is_err(), "a piece of speech is still being transcribed");
        // No words in it after all: noise, or the call heard through the microphone.
        s.engine_event(EngineEvent::Nothing { chan: Channel::System }).unwrap();
        assert_eq!((s.meeting.captured, s.meeting.answered), (2, 2));
        s.save().unwrap();
    }

    #[test]
    fn speech_in_progress_at_stop_is_captured_audio() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        s.engine_event(talking(Channel::System, true)).unwrap();
        s.stop().unwrap();
        assert_eq!(s.meeting.captured, 1);
        assert!(s.save().is_err());
        // The engine finishes the sentence: its report of it is that same piece, not a new one.
        s.engine_event(heard(Channel::System)).unwrap();
        s.engine_event(seg(Channel::System, "", "...and that is the plan.")).unwrap();
        assert_eq!((s.meeting.captured, s.meeting.answered), (1, 1));
        s.save().unwrap();
    }

    #[test]
    fn speech_that_ended_just_before_the_stop_is_captured_audio_too() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        s.engine_event(talking(Channel::Mic, true)).unwrap();
        s.engine_event(talking(Channel::Mic, false)).unwrap();
        // Stop lands before the engine has announced that piece.
        s.stop().unwrap();
        assert_eq!(s.meeting.captured, 1);
        s.engine_event(heard(Channel::Mic)).unwrap();
        s.engine_event(seg(Channel::Mic, "", "That is all from me.")).unwrap();
        assert_eq!((s.meeting.captured, s.meeting.answered), (1, 1));
    }

    #[test]
    fn speech_in_progress_that_held_no_piece_is_answered_when_the_engine_is_done() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        s.engine_event(talking(Channel::Mic, true)).unwrap();
        s.stop().unwrap();
        s.engine_event(EngineEvent::Done).unwrap();
        assert_eq!((s.meeting.captured, s.meeting.answered), (1, 1));
        s.save().unwrap();
    }

    #[test]
    fn speech_the_engine_never_answered_is_recorded_as_lost() {
        let (t, d, v) = dirs();
        let file = t.path().join("trace.jsonl");
        let mut s = Store::open(&d, &v).unwrap();
        s.trace_to(&file).unwrap();
        s.start("Sync").unwrap();
        s.engine_event(talking(Channel::Mic, true)).unwrap();
        s.stop().unwrap();
        s.engine_gone().unwrap();
        let r = recorded(&file);
        assert_eq!(r.last().unwrap()["ev"], "lost");
        assert_eq!((r.last().unwrap()["captured"].clone(), r.last().unwrap()["answered"].clone()), (serde_json::json!(1), serde_json::json!(1)));
        s.save().unwrap();
    }

    #[test]
    fn nothing_is_recorded_when_nothing_the_spec_sees_changed() {
        let (t, d, v) = dirs();
        let file = t.path().join("trace.jsonl");
        let mut s = Store::open(&d, &v).unwrap();
        s.trace_to(&file).unwrap();
        s.start("Sync").unwrap();
        s.set_title("Another title").unwrap();
        s.set_notes("").unwrap();
        s.set_editing_line(Some(0)).unwrap();
        assert_eq!(recorded(&file).len(), 2);
        // A judgement is recorded even when it ticks nothing.
        s.set_notes("- [x] pricing").unwrap();
        s.engine_event(seg(Channel::System, "", "Pricing is settled.")).unwrap();
        s.checked(&asked(&s, 0, &["pricing"]), &about(&[0])).unwrap();
        assert_eq!(recorded(&file).last().unwrap()["ev"], "tick");
    }

    #[test]
    fn a_meeting_brought_back_after_a_crash_is_recorded_as_one() {
        let (t, d, v) = dirs();
        let file = t.path().join("trace.jsonl");
        let mut s = Store::open(&d, &v).unwrap();
        s.trace_to(&file).unwrap();
        s.start("Sync").unwrap();
        drop(s);
        let mut s = Store::open(&d, &v).unwrap();
        s.trace_to(&file).unwrap();
        let r = recorded(&file);
        assert_eq!((r[2]["ev"].clone(), r[2]["phase"].clone()), (serde_json::json!("crash"), serde_json::json!("stopped")));
    }

    /// A meeting with these notes where `Pricing is settled.` was said and judged to be about `words`.
    fn noted(d: &Path, v: &Path, notes: &str, words: &str) -> Store {
        let mut s = Store::open(d, v).unwrap();
        s.start("Sync").unwrap();
        s.set_notes(notes).unwrap();
        s.engine_event(seg(Channel::System, "", "Pricing is settled.")).unwrap();
        s.checked(&asked(&s, 0, &[words]), &about(&[0])).unwrap();
        s
    }

    #[test]
    fn a_verdict_notes_the_moment_and_leaves_the_box_open() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        s.set_notes("## Agenda\n- [ ] pricing\n- [ ] roadmap\n").unwrap();
        assert_eq!(s.open_items(), ["pricing", "roadmap"]);
        s.engine_event(seg(Channel::System, "", "Pricing stays as it is.")).unwrap();
        let a = asked(&s, 0, &["pricing", "roadmap"]);
        assert_eq!(s.checked(&a, &about(&[0])).unwrap(), vec![Noted { line: 1, text: "- [ ] pricing 💬 00:01".into() }]);
        assert_eq!(s.meeting.notes, "## Agenda\n- [ ] pricing 💬 00:01\n- [ ] roadmap\n");
        // That is when it first came up, and it stays so: the checker is not asked about it again.
        assert_eq!(s.open_items(), ["roadmap"]);
        s.engine_event(seg(Channel::System, "Lina", "So pricing is done.")).unwrap();
        assert!(s.checked(&asked(&s, 1, &["pricing"]), &about(&[0])).unwrap().is_empty());
        assert_eq!(s.meeting.notes, "## Agenda\n- [ ] pricing 💬 00:01\n- [ ] roadmap\n");
        // Kept across a crash, like everything else in the meeting.
        drop(s);
        assert_eq!(Store::open(&d, &v).unwrap().meeting.ticks.get("pricing"), Some(&0));
    }

    #[test]
    fn ticking_keeps_the_moment_and_what_it_cites() {
        let (_t, d, v) = dirs();
        let mut s = noted(&d, &v, "- [ ] pricing\n", "pricing");
        s.set_notes(&checklist::toggle_line("- [ ] pricing 💬 00:01")).unwrap();
        assert_eq!(s.meeting.notes, "- [x] pricing ✓ 00:01");
        assert_eq!(s.meeting.ticks.get("pricing"), Some(&0));
        assert!(s.open_items().is_empty());
        s.stop().unwrap();
        let note = fs::read_to_string(s.save().unwrap()).unwrap();
        assert!(note.contains("- [x] pricing ✓ [[") && note.contains("#^t-0001|00:01]]"), "{note}");
    }

    #[test]
    fn the_checker_never_touches_a_box_the_user_decided_about() {
        let (_t, d, v) = dirs();
        let mut s = noted(&d, &v, "- [ ] pricing\n- [ ] roadmap\n", "pricing");
        // The user disagrees and deletes the suggestion: it does not come back.
        s.set_notes("- [ ] pricing\n- [ ] roadmap\n").unwrap();
        assert_eq!(s.open_items(), ["roadmap"]);
        s.engine_event(seg(Channel::System, "", "Pricing, again.")).unwrap();
        assert!(s.checked(&asked(&s, 1, &["pricing"]), &about(&[0])).unwrap().is_empty());
        // And one the user ticked by hand is theirs too.
        s.set_notes("- [ ] pricing\n- [x] roadmap\n").unwrap();
        s.set_notes("- [ ] pricing\n- [ ] roadmap\n").unwrap();
        assert!(s.checked(&asked(&s, 1, &["roadmap"]), &about(&[0])).unwrap().is_empty());
        assert_eq!(s.meeting.notes, "- [ ] pricing\n- [ ] roadmap\n");
    }

    #[test]
    fn a_turn_about_nothing_on_the_list_does_not_write_the_meeting_to_disk_again() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        s.set_notes("- [ ] pricing").unwrap();
        s.engine_event(seg(Channel::System, "", "Nice weather today.")).unwrap();
        let kept = s.data_dir.join("current.json");
        fs::remove_file(&kept).unwrap();
        s.checked(&asked(&s, 0, &["pricing"]), &about(&[])).unwrap();
        assert!(!kept.exists(), "nothing changed");
        s.checked(&asked(&s, 0, &["pricing"]), &about(&[0])).unwrap();
        assert!(kept.exists(), "a noted item is kept");
    }

    #[test]
    fn a_moment_waits_while_the_cursor_is_on_its_line() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        s.set_notes("- [ ] pricing\n- [ ] roadmap\n").unwrap();
        s.set_editing_line(Some(0)).unwrap();
        for who in ["", "Lina"] { s.engine_event(seg(Channel::System, who, "Pricing is settled.")).unwrap() }
        for i in [0, 1] { assert!(s.checked(&asked(&s, i, &["pricing"]), &about(&[0])).unwrap().is_empty()) }
        assert_eq!(s.meeting.notes, "- [ ] pricing\n- [ ] roadmap\n");
        assert!(s.set_editing_line(Some(0)).unwrap().is_empty());
        // The first of those that waited lands.
        assert_eq!(s.open_items(), ["roadmap"], "it is known when pricing came up");
        assert_eq!(s.set_editing_line(Some(1)).unwrap(), vec![Noted { line: 0, text: "- [ ] pricing 💬 00:01".into() }]);
        assert!(s.set_editing_line(None).unwrap().is_empty());
    }

    #[test]
    fn a_moment_still_waiting_lands_when_the_meeting_stops() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        s.set_notes("- [ ] budget").unwrap();
        s.set_editing_line(Some(0)).unwrap();
        s.engine_event(seg(Channel::System, "", "The budget is agreed.")).unwrap();
        assert!(s.checked(&asked(&s, 0, &["budget"]), &about(&[0])).unwrap().is_empty());
        s.stop().unwrap();
        assert_eq!(s.meeting.notes, "- [ ] budget 💬 00:01");
        assert!(s.meeting.waiting.is_empty());
        // Carrying on, an app has to say again where the cursor is: this is how it knows.
        s.resume().unwrap();
        assert_eq!(s.editing_line(), None);
        s.set_editing_line(Some(0)).unwrap();
        assert_eq!(s.editing_line(), Some(0));
    }

    #[test]
    fn a_typed_copy_from_before_a_moment_does_not_undo_it() {
        let (_t, d, v) = dirs();
        let mut s = noted(&d, &v, "- [ ] pricing\n", "pricing");
        // The app typed on before it had shown the suggestion.
        s.set_notes_seen("- [ ] pricing\nnext\n", 0).unwrap();
        assert_eq!(s.meeting.notes, "- [ ] pricing 💬 00:01\nnext\n");
        // Once it has shown it, deleting it is the user's.
        s.set_notes_seen("- [ ] pricing\nnext\n", s.ticks_made()).unwrap();
        assert_eq!(s.meeting.notes, "- [ ] pricing\nnext\n");
        assert!(s.open_items().is_empty());
    }

    #[test]
    fn two_items_alike_keep_their_own_boxes() {
        let (_t, d, v) = dirs();
        let mut s = noted(&d, &v, "- [ ] pricing\n- [ ] pricing\n", "pricing");
        // Typing elsewhere leaves both as they are.
        s.set_notes("- [ ] pricing 💬 00:01\n- [ ] pricing\nmore\n").unwrap();
        assert!(s.open_items().is_empty(), "the second is the same item: it came up too");
        // A copy from before puts back one moment, not two.
        s.set_notes_seen("- [ ] pricing\n- [ ] pricing\nmore\nx\n", 0).unwrap();
        assert_eq!(s.meeting.notes, "- [ ] pricing 💬 00:01\n- [ ] pricing\nmore\nx\n");
    }

    #[test]
    fn the_checker_is_given_the_talk_before_a_turn() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        for i in 0..12 { s.engine_event(seg(Channel::System, "", &format!("Turn {i}."))).unwrap() }
        assert_eq!(s.said_before(0), "");
        assert_eq!(s.said_before(2), "Turn 0.\nTurn 1.");
        assert_eq!(s.said_before(11), "Turn 4.\nTurn 5.\nTurn 6.\nTurn 7.\nTurn 8.\nTurn 9.\nTurn 10.");
        // A long monologue is cut from its start.
        s.engine_event(seg(Channel::System, "", &"å".repeat(2000))).unwrap();
        s.engine_event(seg(Channel::System, "", "And then?")).unwrap();
        assert_eq!(s.said_before(13), "å".repeat(900));
    }

    /// What the folder of questions and answers holds, for a question asked as the last turn.
    fn known(d: &Path) -> std::sync::Arc<Vec<crate::questions::Entry>> {
        let qa = d.join("qa");
        crate::questions::add(&qa, "Can we run it ourselves?", "Yes, from the Team plan.", "").unwrap();
        crate::questions::add(&qa, "What does it cost?", "", "").unwrap();
        std::sync::Arc::new(crate::questions::folder(&qa))
    }
    fn asks(s: &mut Store, known: &std::sync::Arc<Vec<crate::questions::Entry>>, said: &str, about: &str) -> bool {
        s.engine_event(seg(Channel::System, "", said)).unwrap();
        let a = crate::checker::Asked { known: known.clone(), ..asked(s, s.meeting.segments.len() - 1, &[]) };
        let kind = if said.ends_with('?') { Kind::Question } else { Kind::Other };
        s.checked(&a, &crate::checker::Verdict { kind: Some(kind), answer: known.iter().position(|e| e.questions[0] == about), ..Default::default() }).unwrap();
        s.hint().is_some()
    }

    #[test]
    fn whether_any_meeting_is_saved_is_known_without_listing_them() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        assert!(!s.has_saved());
        fs::create_dir_all(v.join(MEETINGS_DIR).join("Transcripts")).unwrap();
        assert!(!s.has_saved());
        s.start("Sync").unwrap();
        s.stop().unwrap();
        s.save().unwrap();
        assert!(s.has_saved());
    }

    #[test]
    fn the_list_shows_the_title_as_written_not_as_the_file_is_named() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("12:30 sync? yes*no").unwrap();
        s.engine_event(seg(Channel::System, "Speaker 1", "We decided to ship.")).unwrap();
        s.stop().unwrap();
        let path = s.save().unwrap();
        assert!(path.ends_with("2026-12-19 12-30 sync- yes-no.md") || path.to_string_lossy().contains("12-30 sync- yes-no"), "{path:?}");
        assert_eq!(s.library()[0].title, "12:30 sync? yes*no");
        // A note renamed in Obsidian, or with no heading, goes by its file's name.
        fs::write(&path, "no heading here\n").unwrap();
        assert_eq!(s.library()[0].title, "12-30 sync- yes-no");
    }

    #[test]
    fn an_answer_another_note_gives_too_is_said_with_it() {
        let (_t, d, v) = dirs();
        let qa = d.join("qa");
        crate::questions::add(&qa, "Can we run it ourselves?", "Yes, from the Team plan.", "").unwrap();
        fs::write(qa.join("Self hosting.md"), "---\nquestions:\n  - \"Can we run it ourselves?\"\n---\n\nNo, cloud only.\n").unwrap();
        crate::questions::add(&qa, "What does it cost?", "99 a month.", "").unwrap();
        let known = std::sync::Arc::new(crate::questions::folder(&qa));
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        assert!(asks(&mut s, &known, "Can we host it ourselves?", "Can we run it ourselves?"));
        assert_eq!(s.hint_also(), 1, "the other note says something else, and it is said");
        s.put_away();
        assert!(asks(&mut s, &known, "And what does it cost?", "What does it cost?"));
        assert_eq!(s.hint_also(), 0);
    }

    #[test]
    fn a_question_that_has_an_answer_brings_it_up_once() {
        let (_t, d, v) = dirs();
        let (known, ours) = (known(&d), "Can we run it ourselves?");
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        assert!(!asks(&mut s, &known, "What would it cost us?", "What does it cost?"), "nobody has answered that one");
        assert!(!asks(&mut s, &known, "We could run it ourselves.", ours), "a remark is not a question");
        assert!(asks(&mut s, &known, "Is it possible to host it ourselves?", ours));
        assert_eq!(s.hint().unwrap().answer, "Yes, from the Team plan.");
        assert_eq!(s.meeting.notes, "", "nothing is written in the notes");
        s.put_away();
        assert!(!asks(&mut s, &known, "So can we host it?", ours), "once in a meeting is enough");
        // Also after a crash; the next meeting starts afresh.
        drop(s);
        let mut s = Store::open(&d, &v).unwrap();
        s.resume().unwrap();
        assert!(!asks(&mut s, &known, "Can we host it?", ours));
        s.stop().unwrap();
        s.save().unwrap();
        s.start("Next").unwrap();
        assert!(asks(&mut s, &known, "Can we host it?", ours));
    }

    #[test]
    fn an_answer_goes_away_with_the_recording_or_with_the_answer() {
        let (_t, d, v) = dirs();
        let (known, ours) = (known(&d), "Can we run it ourselves?");
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        assert!(asks(&mut s, &known, "Can we host it?", ours));
        s.answers_changed(&known);
        assert!(s.hint().is_some());
        s.answers_changed(&[]);
        assert!(s.hint().is_none(), "it was taken out of the folder");
        s.stop().unwrap();
        s.save().unwrap();
        s.start("Next").unwrap();
        assert!(asks(&mut s, &known, "Can we host it?", ours));
        s.stop().unwrap();
        assert!(s.hint().is_none());
    }

    #[test]
    fn an_answer_goes_away_by_itself() {
        let (_t, d, v) = dirs();
        let known = known(&d);
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        assert!(asks(&mut s, &known, "Can we host it?", "Can we run it ourselves?"));
        s.hint.as_mut().unwrap().1 -= HINT_STAYS;
        assert!(s.hint().is_none());
    }

    fn said_at(at: f32, text: &str) -> EngineEvent { EngineEvent::Segment { at, chan: Channel::System, speaker: String::new(), text: text.into(), lang: String::new() } }
    /// The checker's answer to what was just handed to it: these entries of the folder, by their place in it.
    fn lists(s: &mut Store, known: &std::sync::Arc<Vec<crate::questions::Entry>>, turns: &[String], found: &[usize]) {
        let a = crate::checker::Asked { seg: usize::MAX, turn: turns.join("\n"), items: vec![], known: known.clone() };
        s.checked(&a, &crate::checker::Verdict { found: Some(found.to_vec()), ..Default::default() }).unwrap();
    }
    /// A store with a meeting on, and the answered questions of the folder.
    fn meeting_with_answers() -> (tempfile::TempDir, Store, std::sync::Arc<Vec<crate::questions::Entry>>) {
        let (t, d, v) = dirs();
        let known = std::sync::Arc::new(known(&d).iter().filter(|e| e.answered()).cloned().collect::<Vec<_>>());
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        (t, s, known)
    }

    #[test]
    fn asked_for_the_answers_to_what_was_just_said_are_listed() {
        let (_t, mut s, known) = meeting_with_answers();
        assert_eq!(s.sought(), None, "nobody asked for them");
        s.engine_event(heard(Channel::System)).unwrap();
        s.engine_event(said_at(4.0, "And hosting, could that be us")).unwrap();
        s.find_answers().unwrap();
        assert!(s.looking() && s.found().is_none());
        let turns = s.sought().unwrap();
        assert_eq!(turns, ["And hosting, could that be us"]);
        assert_eq!(s.sought(), None, "the checker is asked once");
        lists(&mut s, &known, &turns, &[0]);
        assert!(!s.looking());
        assert_eq!(s.found().unwrap()[0].answer, "Yes, from the Team plan.");
        assert_eq!(s.meeting.notes, "", "nothing is written in the notes");
        assert!(s.meeting.offered.is_empty(), "it has not come up by itself");
        s.put_away();
        assert!(s.found().is_none());
    }

    #[test]
    fn the_key_again_goes_to_the_next_answer_and_past_the_last_puts_the_list_away() {
        let (_t, d, v) = dirs();
        let qa = d.join("qa");
        for (q, a) in [("Can we run it ourselves?", "Yes, from the Team plan."), ("Where is the data kept?", "In Oslo.")] { crate::questions::add(&qa, q, a, "").unwrap(); }
        let known = std::sync::Arc::new(crate::questions::folder(&qa));
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        s.engine_event(heard(Channel::System)).unwrap();
        s.engine_event(said_at(2.0, "And hosting, where would it live")).unwrap();
        assert!(s.answer_up().is_none());
        s.find_answers().unwrap();
        let turns = s.sought().unwrap();
        lists(&mut s, &known, &turns, &[1, 0]);
        let first = s.found().unwrap()[0].questions[0].clone();
        assert_eq!((s.chosen(), &s.answer_up().unwrap().questions[0]), (0, &first), "the best one is chosen");
        s.find_answers().unwrap();
        assert_eq!(s.chosen(), 1);
        assert_ne!(s.answer_up().unwrap().questions[0], first);
        assert!(!s.looking(), "it does not look again while the list is up");
        s.find_answers().unwrap();
        assert!(s.found().is_none() && !s.looking());
    }

    #[test]
    fn the_list_goes_away_by_itself() {
        let (_t, mut s, known) = meeting_with_answers();
        s.engine_event(heard(Channel::System)).unwrap();
        s.engine_event(said_at(2.0, "What about hosting")).unwrap();
        s.find_answers().unwrap();
        let turns = s.sought().unwrap();
        lists(&mut s, &known, &turns, &[0]);
        s.found.as_mut().unwrap().since -= HINT_STAYS;
        assert!(s.found().is_none() && s.answer_up().is_none());
        s.find_answers().unwrap();
        assert!(s.looking(), "the key looks again");
    }

    #[test]
    fn it_waits_until_the_one_who_is_asking_has_finished_and_is_written_out() {
        let (_t, mut s, _known) = meeting_with_answers();
        s.engine_event(heard(Channel::Mic)).unwrap();
        s.engine_event(EngineEvent::Segment { at: 1.0, chan: Channel::Mic, speaker: String::new(), text: "Any questions?".into(), lang: String::new() }).unwrap();
        s.engine_event(talking(Channel::System, true)).unwrap();
        s.find_answers().unwrap();
        assert_eq!(s.sought(), None, "they are still asking");
        s.engine_event(talking(Channel::System, false)).unwrap();
        s.engine_event(heard(Channel::System)).unwrap();
        assert_eq!(s.sought(), None, "the question is not written out yet");
        // Somebody answers before it is: that is said after the question.
        s.engine_event(talking(Channel::Mic, true)).unwrap();
        s.engine_event(heard(Channel::Mic)).unwrap();
        s.engine_event(said_at(5.0, "Could we host it ourselves")).unwrap();
        s.engine_event(EngineEvent::Segment { at: 9.0, chan: Channel::Mic, speaker: String::new(), text: "Let me check.".into(), lang: String::new() }).unwrap();
        assert_eq!(s.sought().unwrap(), ["Any questions?", "Could we host it ourselves"]);
    }

    #[test]
    fn it_stops_waiting_for_someone_who_talks_on() {
        let (_t, mut s, known) = meeting_with_answers();
        s.engine_event(heard(Channel::System)).unwrap();
        s.engine_event(said_at(2.0, "What about hosting")).unwrap();
        s.engine_event(talking(Channel::System, true)).unwrap();
        s.find_answers().unwrap();
        assert_eq!(s.sought(), None);
        s.seek.as_mut().unwrap().wait.age(crate::asking::WAITS_FOR_SPEAKER);
        let turns = s.sought().unwrap();
        assert_eq!(turns, ["What about hosting"]);
        // A checker that never answers: the list comes all the same, with nothing in it.
        if let Stage::Asked(_, since) = &mut s.seek.as_mut().unwrap().stage { *since -= CHECKER_ANSWERS }
        assert_eq!(s.sought(), None);
        assert!(!s.looking());
        assert_eq!(s.found(), Some(&[][..]));
        lists(&mut s, &known, &turns, &[0]);
        assert_eq!(s.found(), Some(&[][..]), "its answer came too late");
    }

    #[test]
    fn a_noise_that_was_no_speech_does_not_keep_it_waiting() {
        let (_t, mut s, _known) = meeting_with_answers();
        s.engine_event(heard(Channel::System)).unwrap();
        s.engine_event(said_at(2.0, "What about hosting")).unwrap();
        s.engine_event(talking(Channel::System, true)).unwrap();
        s.find_answers().unwrap();
        s.engine_event(talking(Channel::System, false)).unwrap();
        assert_eq!(s.sought(), None, "its piece may still come");
        s.seek.as_mut().unwrap().wait.age(crate::asking::PIECE_FOLLOWS);
        assert_eq!(s.sought().unwrap(), ["What about hosting"]);
    }

    #[test]
    fn only_what_was_said_just_before_is_looked_at() {
        let (_t, mut s, _known) = meeting_with_answers();
        for (at, text) in [(10.0, "The price is fine."), (100.0, "Now, hosting."), (120.0, "Could that be us")] {
            s.engine_event(heard(Channel::System)).unwrap();
            s.engine_event(said_at(at, text)).unwrap();
        }
        s.find_answers().unwrap();
        assert_eq!(s.sought().unwrap(), ["Now, hosting.", "Could that be us"]);
    }

    #[test]
    fn the_list_and_an_answer_that_came_up_are_never_there_together() {
        let (_t, mut s, known) = meeting_with_answers();
        let ours = "Can we run it ourselves?";
        assert!(asks(&mut s, &known, "Can we host it?", ours));
        s.find_answers().unwrap();
        assert!(s.hint().is_none(), "the line makes way");
        let turns = s.sought().unwrap();
        lists(&mut s, &known, &turns, &[0]);
        s.meeting.offered.clear();
        assert!(!asks(&mut s, &known, "So can we host it?", ours), "the list is up");
        assert!(s.found().is_some());
    }

    #[test]
    fn the_list_goes_with_the_recording_the_answer_or_a_new_request() {
        let (_t, mut s, known) = meeting_with_answers();
        s.engine_event(heard(Channel::System)).unwrap();
        s.engine_event(said_at(2.0, "What about hosting")).unwrap();
        let list = |s: &mut Store| { s.find_answers().unwrap(); let turns = s.sought().unwrap(); lists(s, &known, &turns, &[0]); turns };
        let old = list(&mut s);
        s.answers_changed(&[]);
        assert_eq!(s.found(), Some(&[][..]), "it was taken out of the folder");
        s.find_answers().unwrap();
        assert!(s.found().is_none() && s.looking(), "asking again starts afresh");
        s.put_away();
        lists(&mut s, &known, &old, &[0]);
        assert!(s.found().is_none(), "an answer to a request that was put away is not shown");
        list(&mut s);
        s.stop().unwrap();
        assert!(s.found().is_none() && !s.looking());
        assert!(s.find_answers().is_err(), "Elg is not listening");
    }

    #[test]
    fn an_answer_that_comes_late_is_not_shown() {
        let (_t, d, v) = dirs();
        let known = known(&d);
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        s.engine_event(seg(Channel::System, "", "Can we host it?")).unwrap();
        let a = crate::checker::Asked { known: known.clone(), ..asked(&s, 0, &[]) };
        s.engine_event(seg(Channel::System, "", "Right, next point.")).unwrap();
        s.checked(&a, &crate::checker::Verdict { kind: Some(Kind::Question), answer: Some(0), ..Default::default() }).unwrap();
        assert!(s.hint().is_none());
    }

    #[test]
    fn a_verdict_sets_the_turns_kind() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        s.engine_event(seg(Channel::System, "", "Hmm, right.")).unwrap();
        assert_eq!(s.meeting.segments[0].kind, Kind::Other);
        let verdict = crate::checker::Verdict { kind: Some(Kind::Decision), ..Default::default() };
        s.checked(&asked(&s, 0, &[]), &verdict).unwrap();
        assert_eq!(s.meeting.segments[0].kind, Kind::Decision);
    }

    #[test]
    fn a_late_verdict_is_ignored() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("One").unwrap();
        s.set_notes("- [ ] pricing\n").unwrap();
        s.engine_event(seg(Channel::System, "", "Pricing is settled.")).unwrap();
        let late = asked(&s, 0, &["pricing"]);
        s.stop().unwrap();
        s.save().unwrap();
        assert!(s.checked(&late, &about(&[0])).unwrap().is_empty());
        s.start("Two").unwrap();
        s.set_notes("- [ ] pricing\n").unwrap();
        s.engine_event(seg(Channel::System, "", "Something else.")).unwrap();
        assert!(s.checked(&late, &about(&[0])).unwrap().is_empty());
        assert!(s.checked(&asked(&s, 0, &["pricing"]), &about(&[3])).unwrap().is_empty());
        assert_eq!(s.meeting.notes, "- [ ] pricing\n");
    }

    #[test]
    fn saving_links_each_tick_to_its_line_in_the_transcript() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        s.set_notes("- [ ] pricing\n- [ ] roadmap\n- [ ] hiring\n").unwrap();
        for said in ["Pricing is settled.", "Roadmap too.", "And hiring."] { s.engine_event(seg(Channel::System, "", said)).unwrap() }
        s.checked(&asked(&s, 0, &["pricing"]), &about(&[0])).unwrap();
        s.checked(&asked(&s, 1, &["roadmap"]), &about(&[0])).unwrap();
        // The user ticks one, and edits another's words: the moment stays there, without a link.
        s.checked(&asked(&s, 2, &["hiring"]), &about(&[0])).unwrap();
        let typed = s.meeting.notes.replace("[ ] pricing 💬", "[x] pricing ✓").replace("hiring 💬", "hiring now 💬");
        s.set_notes(&typed).unwrap();
        s.stop().unwrap();
        let p = s.save().unwrap();
        let stem = p.file_stem().unwrap().to_str().unwrap().to_string();
        let note = fs::read_to_string(&p).unwrap();
        assert!(note.contains(&format!("- [x] pricing ✓ [[{stem} transcript#^t-0001|00:01]]")), "{note}");
        assert!(note.contains(&format!("- [ ] roadmap 💬 [[{stem} transcript#^t-0001-2|00:01]]")), "{note}");
        assert!(note.contains("- [ ] hiring now 💬 00:01\n"), "{note}");
        let said = fs::read_to_string(transcript_path(&p)).unwrap();
        assert!(said.contains("Pricing is settled. ^t-0001\n"), "{said}");
        assert!(said.contains("Roadmap too. ^t-0001-2\n"), "{said}");
        assert!(said.contains("And hiring.\n"), "{said}");
    }

    /// Press the key on `line`, and make the change it asks for as the editor would.
    fn add_said(s: &mut Store, line: usize) {
        let notes = s.meeting.notes.clone();
        s.press_page(&notes, line);
        assert!(s.page_due(), "{:?}", s.page_shows());
        let e = s.page_put(&notes).unwrap();
        s.set_notes(&format!("{}{}{}", &notes[..e.from], e.text, &notes[e.to..])).unwrap();
    }

    #[test]
    fn a_quote_leads_to_its_line_in_the_transcript_and_gets_a_name_given_later() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        s.set_notes("Budget talk\nNext").unwrap();
        s.engine_event(seg(Channel::System, "Speaker 2", "The budget is settled now.")).unwrap();
        add_said(&mut s, 0);
        assert_eq!(s.meeting.notes, "Budget talk\n> The budget is settled now. 💬 00:01\n\nNext");
        s.stop().unwrap();
        let p = s.save().unwrap();
        let stem = p.file_stem().unwrap().to_str().unwrap().to_string();
        let note = fs::read_to_string(&p).unwrap();
        assert!(note.contains(&format!("> The budget is settled now. 💬 [[{stem} transcript#^t-0001|00:01]]\n")), "{note}");
        assert!(fs::read_to_string(transcript_path(&p)).unwrap().contains("The budget is settled now. ^t-0001\n"));
        rename_speaker_in_file(&p, "Speaker 2", "Lina").unwrap();
        let note = fs::read_to_string(&p).unwrap();
        assert!(note.contains(&format!("> The budget is settled now. 💬 [[{stem} transcript#^t-0001|Lina 00:01]]\n")), "{note}");
    }

    #[test]
    fn a_question_on_the_page_gets_a_list_from_the_checker_and_the_folder_makes_way() {
        let (_t, mut s, _known) = meeting_with_answers();
        for text in ["Lina signs the contract.", "Then we meet on Friday."] {
            s.engine_event(heard(Channel::System)).unwrap();
            s.engine_event(said_at(2.0, text)).unwrap();
        }
        s.find_answers().unwrap();
        s.press_page("Who signs?", 0);
        assert!(!s.looking() && s.sought().is_none(), "never both");
        let (question, pieces) = s.page_sought().unwrap();
        assert_eq!((question.as_str(), pieces.len()), ("Who signs?", 2));
        let asked = crate::checker::Asked { seg: usize::MAX, turn: page::asked_as(&question, &pieces), items: vec![], known: Default::default() };
        s.checked(&asked, &Verdict { found: Some(vec![0]), ..Default::default() }).unwrap();
        assert!(matches!(s.page_shows(), Shows::Rows(rows) if rows[0].text == "Lina signs the contract."));
        assert!(s.found().is_none(), "it is not taken for the folder's");
        s.find_answers().unwrap();
        assert_eq!(s.page_shows(), Shows::Nothing);
        s.press_page("Who signs?", 0);
        s.stop().unwrap();
        s.save().unwrap();
        assert_eq!((s.page_sought(), s.page_shows()), (None, Shows::Nothing), "the meeting is over");
    }

    #[test]
    fn a_moment_says_who_spoke_once_they_have_a_name() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        s.set_notes("- [ ] pricing\n- [ ] roadmap\n- [ ] hiring\n").unwrap();
        s.engine_event(seg(Channel::System, "Lina", "Pricing is settled.")).unwrap();
        s.engine_event(seg(Channel::Mic, "", "So is the roadmap.")).unwrap();
        s.engine_event(seg(Channel::System, "Speaker 1", "And hiring.")).unwrap();
        for (i, words) in ["pricing", "roadmap", "hiring"].into_iter().enumerate() { s.checked(&asked(&s, i, &[words]), &about(&[0])).unwrap(); }
        assert_eq!(s.meeting.notes, "- [ ] pricing 💬 Lina 00:01\n- [ ] roadmap 💬 Me 00:01\n- [ ] hiring 💬 00:01\n");
        // The saved note has the names as they are known by then.
        s.relabel(0, "Line", false).unwrap();
        s.stop().unwrap();
        let p = s.save().unwrap();
        let ticks = |p: &Path| fs::read_to_string(p).unwrap().lines().filter(|l| l.starts_with("- [ ]")).map(|l| l.rsplit('|').next().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(ticks(&p), ["Line 00:01]]", "Me 00:01]]", "00:01]]"]);
        // And a name given later reaches them too.
        s.rename_saved_speaker(&p, "Speaker 1", "Tomas").unwrap();
        s.rename_saved_speaker(&p, "Line", "Lina").unwrap();
        assert_eq!(ticks(&p), ["Lina 00:01]]", "Me 00:01]]", "Tomas 00:01]]"]);
    }

    #[test]
    fn a_meeting_elg_could_not_listen_to_gives_its_download_as_the_reason_afterwards_and_not_the_microphone() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        let why = |note: &Path| crate::writer::Job::start(&d, note, |_| {}).err();
        // Held with nothing to listen with.
        s.prepare("Sync").unwrap();
        s.begin().unwrap();
        s.stop().unwrap();
        let deaf = s.save().unwrap();
        assert_eq!(why(&deaf).as_deref(), Some("Elg couldn't listen: the download wasn't finished."));
        // Listened to, and nothing heard: there the microphone is what to look at.
        s.prepare("Stand-up").unwrap();
        s.begin().unwrap();
        s.listens(false);
        s.stop().unwrap();
        let silent = s.save().unwrap();
        assert_eq!(why(&silent).as_deref(), Some("I didn't hear anything in this meeting. Is the right microphone chosen in Settings?"));
        // Closed before it was started: nothing was listened for.
        s.prepare("Ideas").unwrap();
        s.set_notes("- pricing\n").unwrap();
        let closed = s.close().unwrap().unwrap();
        assert_eq!(why(&closed).as_deref(), Some("I didn't hear anything in this meeting. Is the right microphone chosen in Settings?"));
        assert_eq!(why(&deaf).as_deref(), Some("Elg couldn't listen: the download wasn't finished."), "also after the download has come and other meetings were held");
    }

    #[test]
    fn a_prepared_meeting_waits_to_be_started() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.prepare("Sync").unwrap();
        s.set_notes("- [ ] pricing\n").unwrap();
        s.add_people("Anna").unwrap();
        s.meeting.date = "2026-01-01".into();
        // It still waits after a restart.
        s.persist().unwrap();
        drop(s);
        let mut s = Store::open(&d, &v).unwrap();
        assert_eq!(s.meeting.phase, Phase::Ready);
        assert!(s.save().is_err() && s.resume().is_err());
        s.begin().unwrap();
        assert_eq!((s.meeting.phase, s.meeting.notes.as_str()), (Phase::Recording, "- [ ] pricing\n"));
        assert_eq!(s.meeting.date, today(), "the day it was held, not the day the page was opened");
        assert!(s.begin().is_err());
    }

    #[test]
    fn closing_a_meeting_that_never_started_keeps_what_was_written() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.prepare("Sync").unwrap();
        s.add_people("Anna").unwrap();
        assert!(s.close().unwrap().is_none());
        assert!(s.library().is_empty() && s.meeting.phase == Phase::Idle && s.meeting.people.is_empty());
        s.prepare("Sync").unwrap();
        s.set_notes("- [ ] pricing\n").unwrap();
        let note = s.close().unwrap().unwrap();
        assert!(fs::read_to_string(note).unwrap().contains("- [ ] pricing"));
        assert_eq!(s.meeting.phase, Phase::Idle);
        s.start("Sync").unwrap();
        assert!(s.close().is_err(), "a meeting being recorded is stopped, not closed");
    }

    #[test]
    fn a_follow_up_and_a_calendar_meeting_can_wait_too() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start_event("Weekly", &["Anna".into()], false).unwrap();
        assert_eq!(s.meeting.phase, Phase::Ready);
        s.begin().unwrap();
        s.stop().unwrap();
        let last = s.save().unwrap();
        s.follow_up(&[last], false).unwrap();
        assert_eq!(s.meeting.phase, Phase::Ready);
        assert_eq!(s.meeting.people, ["Anna"]);
    }

    #[test]
    fn a_meeting_closed_before_it_was_started_can_wait_for_its_start_again() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.prepare("Ideas").unwrap();
        s.set_notes("- pricing\n").unwrap();
        let note = s.close().unwrap().unwrap();
        assert!(s.resumable(&note));
        s.resume_saved(&note).unwrap();
        assert_eq!((s.meeting.phase, s.meeting.title.as_str(), s.meeting.notes.as_str(), note.exists()), (Phase::Ready, "Ideas", "- pricing\n", false));
        s.begin().unwrap();
        assert!(s.meeting.pauses.is_empty(), "it was not on before, so nothing was paused");
    }

    #[test]
    fn closing_a_follow_up_nobody_wrote_in_leaves_nothing_behind() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Weekly").unwrap();
        s.engine_event(seg(Channel::System, "Anna", "We decided to ship on Friday.")).unwrap();
        s.stop().unwrap();
        let last = s.save().unwrap();
        let saved = || fs::read_dir(v.join(MEETINGS_DIR)).unwrap().flatten().filter(|e| e.path().is_file()).count();
        assert_eq!(saved(), 1);
        // Opened and closed again: what it holds is still in the meeting before.
        s.follow_up(std::slice::from_ref(&last), false).unwrap();
        assert!(s.meeting.notes.starts_with("## From [[") && s.meeting.notes.matches("Weekly").count() == 1, "{}", s.meeting.notes);
        assert_eq!(s.close().unwrap(), None);
        assert_eq!((s.meeting.phase, saved()), (Phase::Idle, 1));
        // With a line of the user's in it, it is theirs and is kept.
        s.follow_up(&[last], false).unwrap();
        let mine = format!("{}- ask about the invoice\n", s.meeting.notes);
        s.set_notes(&mine).unwrap();
        assert!(s.close().unwrap().is_some());
        assert_eq!(saved(), 2);
    }

    #[test]
    fn a_very_long_title_is_still_saved_under_a_name_the_disk_takes() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        let long = "Weekly pricing sync with the enterprise sales team på Ørlandet 🦌 ".repeat(6);
        s.start(long.trim()).unwrap();
        s.engine_event(seg(Channel::System, "Anna", "We decided to ship on Friday.")).unwrap();
        s.stop().unwrap();
        let path = s.save().unwrap();
        let name = path.file_name().unwrap().to_str().unwrap();
        assert!(name.len() <= 180 && name.starts_with(&format!("{} Weekly pricing sync", today())), "{name}");
        assert!(transcript_path(&path).exists());
        // The whole title is in the note; only the file's name is cut.
        assert!(fs::read_to_string(&path).unwrap().starts_with(&format!("# {}\n", long.trim())));
    }

    /// The meeting file as it stood when a save had chosen `name` and the app then died.
    fn died_while_saving(data: &Path, stopped: &str, name: &str) {
        let mut m: serde_json::Value = serde_json::from_str(stopped).unwrap();
        m["saving_as"] = name.into();
        fs::write(data.join("current.json"), m.to_string()).unwrap();
    }

    #[test]
    fn a_meeting_is_saved_once_however_the_save_was_cut_short() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Weekly").unwrap();
        s.set_notes("- [ ] Pricing").unwrap();
        s.engine_event(seg(Channel::System, "Anna", "We ship the pricing page on Friday.")).unwrap();
        s.stop().unwrap();
        let stopped = fs::read_to_string(d.join("current.json")).unwrap();
        let note = s.save().unwrap();
        let name = note.file_name().unwrap().to_str().unwrap().to_string();
        let notes_in = |v: &Path| fs::read_dir(v.join(MEETINGS_DIR)).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "md")).count();

        // The app died after the note was written, before the meeting was forgotten; the user
        // has ticked a box in the note since.  It is not saved again, and their tick stays.
        fs::write(&note, fs::read_to_string(&note).unwrap().replace("- [ ] Pricing", "- [x] Pricing")).unwrap();
        died_while_saving(&d, &stopped, &name);
        let mut s = Store::open(&d, &v).unwrap();
        assert_eq!(s.meeting.phase, Phase::Stopped);
        assert_eq!(s.save().unwrap(), note);
        assert_eq!((notes_in(&v), s.meeting.phase), (1, Phase::Idle));
        assert!(fs::read_to_string(&note).unwrap().contains("- [x] Pricing"));

        // It died with the transcript written and the note not yet: the save is finished under the same name.
        fs::remove_file(&note).unwrap();
        died_while_saving(&d, &stopped, &name);
        let mut s = Store::open(&d, &v).unwrap();
        assert_eq!(s.save().unwrap(), note);
        assert_eq!(notes_in(&v), 1);
        assert!(fs::read_to_string(&note).unwrap().contains("- [ ] Pricing"));

        // Somebody else's note stands under the chosen name: it is not ours, so it is left alone and ours gets another.
        fs::remove_file(transcript_path(&note)).unwrap();
        fs::write(&note, "# My own note\n\nNothing to do with the meeting.\n").unwrap();
        died_while_saving(&d, &stopped, &name);
        let mut s = Store::open(&d, &v).unwrap();
        let other = s.save().unwrap();
        assert_ne!(other, note);
        assert_eq!(fs::read_to_string(&note).unwrap(), "# My own note\n\nNothing to do with the meeting.\n");
        assert!(fs::read_to_string(&other).unwrap().contains("- [ ] Pricing"));
    }

    #[test]
    fn saving_never_writes_over_a_transcript_whose_note_was_moved_away() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Weekly").unwrap();
        s.engine_event(seg(Channel::System, "Anna", "The first meeting, kept for good.")).unwrap();
        s.stop().unwrap();
        let first = s.save().unwrap();
        let said = fs::read_to_string(transcript_path(&first)).unwrap();
        // The user files the note elsewhere in the vault; its transcript stays where it was.
        fs::rename(&first, v.join("Weekly, filed.md")).unwrap();
        s.start("Weekly").unwrap();
        s.engine_event(seg(Channel::System, "Anna", "Another meeting altogether.")).unwrap();
        s.stop().unwrap();
        let second = s.save().unwrap();
        assert_ne!(second, first);
        assert_eq!(fs::read_to_string(transcript_path(&first)).unwrap(), said);
        assert!(fs::read_to_string(transcript_path(&second)).unwrap().contains("Another meeting altogether."));
    }

    #[test]
    fn a_speaker_is_given_a_plain_name_or_none() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Weekly").unwrap();
        s.engine_event(seg(Channel::System, "Speaker 1", "We decided to ship on Friday.")).unwrap();
        s.stop().unwrap();
        let note = s.save().unwrap();
        let before = (fs::read_to_string(&note).unwrap(), fs::read_to_string(transcript_path(&note)).unwrap());
        // Marks that mean something in a note would break its lines and its links.
        for odd in ["Åse **K** [[x]]|y", "a\nb", "", "   ", "#tag", "^t-1", "x".repeat(61).as_str()] {
            assert!(s.rename_saved_speaker(&note, "Speaker 1", odd).is_err(), "{odd:?}");
        }
        assert_eq!((fs::read_to_string(&note).unwrap(), fs::read_to_string(transcript_path(&note)).unwrap()), before);
        // Their line in the transcript, and where the note cites it.
        assert_eq!(s.rename_saved_speaker(&note, "Speaker 1", " Åse Kårstad-Lie ").unwrap(), 2);
        assert!(fs::read_to_string(transcript_path(&note)).unwrap().contains("**Åse Kårstad-Lie** ("));
    }

    #[test]
    fn a_word_put_right_is_right_in_the_meeting_and_in_the_next_one() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Nordvik").unwrap();
        s.engine_event(seg(Channel::System, "Speaker 1", "Helgerod will call.")).unwrap();
        assert_eq!(s.meeting.segments[0].text, "Helgerod will call.", "nothing is put right unasked");
        s.stop().unwrap();
        let note = s.save().unwrap();
        for odd in ["", "  ", "a|b", "x\ny"] {
            assert!(s.put_right(&note, odd, "Helgevold", true).is_err() && s.put_right(&note, "Helgerod", odd, true).is_err(), "{odd:?}");
        }
        // For this meeting only: the next one is heard as before.
        assert!(s.put_right(&note, "will", "shall", false).unwrap() > 0);
        assert!(s.words_put_right().is_empty());
        assert!(s.put_right(&note, " helgerod ", "Helgevold", true).unwrap() > 0);
        assert!(whole(&note).unwrap().contains("Helgevold shall call."));
        s.start("Next").unwrap();
        s.engine_event(seg(Channel::System, "Speaker 1", "Helgerod will call.")).unwrap();
        s.engine_event(EngineEvent::Saying { chan: Channel::System, at: 9.0, speaker: "Speaker 1".into(), text: "And Helgerod".into() }).unwrap();
        assert_eq!((s.meeting.segments[0].text.as_str(), s.saying()[0].text.as_str()), ("Helgevold will call.", "And Helgevold"));
        assert!(s.forget_word("Helgerod").unwrap());
        s.engine_event(seg(Channel::System, "Speaker 1", "Helgerod again.")).unwrap();
        assert_eq!(s.meeting.segments[1].text, "Helgerod again.");
    }

    #[test]
    fn a_heading_changed_on_the_page_is_what_the_meeting_is_listed_by() {
        // The file keeps its name: other notes link to it by that.
        assert_eq!(listed_title("Untitled meeting", "# Pricing with Nordvik\n\n2026-12-25\n"), "Pricing with Nordvik");
        assert_eq!(listed_title("Untitled meeting (3)", "# Pricing with Nordvik\n"), "Pricing with Nordvik");
        // The second meeting of a name on its day still says which it is.
        assert_eq!(listed_title("Pricing sync (2)", "# Pricing sync\n"), "Pricing sync (2)");
        assert_eq!(listed_title("Untitled meeting (2)", "# Untitled meeting\n"), "Untitled meeting (2)");
        // A heading that names nothing, or none: the file's name, which may have been given in another program.
        for note in ["# Untitled meeting\n", "#  \nwords", "no heading here"] { assert_eq!(listed_title("Kickoff", note), "Kickoff", "{note}") }
    }

    #[test]
    fn giving_a_voice_another_voice_s_name_joins_them_and_the_written_notes_follow() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Weekly").unwrap();
        s.engine_event(seg(Channel::System, "Speaker 1", "We decided to ship on Friday.")).unwrap();
        s.engine_event(seg(Channel::System, "Speaker 2", "I will send the offer to Kari.")).unwrap();
        s.stop().unwrap();
        let note = s.save().unwrap();
        // The notes as Elg wrote them, with the labels the voices had then.
        let saved = fs::read_to_string(&note).unwrap();
        fs::write(&note, saved.replacen("## Notes\n", "## Notes\n\n_Written on this computer from your notes and the transcript._\n\n### Action items\n- [ ] Speaker 2 will send the offer to Kari.\n", 1)).unwrap();
        rename_speaker_in_file(&note, "Speaker 1", "Lena").unwrap();
        // A name nobody has yet is only a name; one that is another voice's makes the two one person.
        let all = whole(&note).unwrap();
        assert_eq!(joining(&all, "Speaker 2", "Anna"), None);
        assert_eq!(joining(&all, "Speaker 2", "Speaker 2"), None);
        assert_eq!(joining(&all, "Speaker 2", " Lena ").as_deref(), Some("Speaker 2 and Lena become one person"));
        assert!(rename_speaker_in_file(&note, "Speaker 2", "Lena").unwrap() > 0);
        let now = fs::read_to_string(&note).unwrap();
        assert!(now.contains("- [ ] Lena will send the offer to Kari."), "{now}");
        assert!(!whole(&note).unwrap().contains("Speaker 2"));
    }

    #[test]
    fn what_is_said_of_a_new_name_says_whether_the_written_notes_have_it() {
        // The notes that Elg writes follow a voice that had no name; a name in them may be anybody's.
        assert_eq!(renamed("Speaker 2", "Lena", false), "Changed to Lena.");
        assert_eq!(renamed("Lina", " Lena ", false), "Changed to Lena in the transcript. Write the notes again, and they'll say Lena too.");
        assert_eq!(renamed("Speaker 2", "Lena", true), "Speaker 2 and Lena are one person now.");
    }

    #[test]
    fn renaming_touches_only_the_labels_of_somebody_who_speaks() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Weekly").unwrap();
        s.set_notes("**Important**: call back\n**Speaker 1** is what I call her").unwrap();
        s.engine_event(seg(Channel::System, "Speaker 1", "We decided to ship on Friday.")).unwrap();
        s.engine_event(seg(Channel::System, "Speaker 10", "I think **Speaker 1** is right, we should.")).unwrap();
        s.stop().unwrap();
        let note = s.save().unwrap();
        let before = (fs::read_to_string(&note).unwrap(), fs::read_to_string(transcript_path(&note)).unwrap());
        // Not a speaker: bold words in the notes, and a label with a line of the transcript glued on.
        for nobody in ["Important", "Speaker 1** (00:00): We decided to ship on Friday.\n\n**Speaker 10", "Speaker", ""] {
            assert_eq!(rename_speaker_in_file(&note, nobody, "Kari").unwrap(), 0, "{nobody}");
            assert_eq!((fs::read_to_string(&note).unwrap(), fs::read_to_string(transcript_path(&note)).unwrap()), before, "{nobody}");
        }
        assert!(rename_speaker_in_file(&note, "Speaker 1", "Kari").unwrap() > 0);
        let (now, said) = (fs::read_to_string(&note).unwrap(), fs::read_to_string(transcript_path(&note)).unwrap());
        // Her lines are hers; what somebody said, what the user typed and the other speaker are as they were.
        assert!(said.contains("**Kari** (") && said.contains("**Speaker 10** (") && said.contains("I think **Speaker 1** is right"), "{said}");
        assert!(now.contains("**Important**: call back\n**Speaker 1** is what I call her") && now.contains("(**Kari**, "), "{now}");
    }

    #[test]
    fn a_meeting_file_that_cannot_be_read_is_put_aside_not_thrown_away() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Pricing").unwrap();
        s.set_notes("- every word I typed").unwrap();
        drop(s);
        // The disk cut the file short.
        let whole = fs::read(d.join("current.json")).unwrap();
        fs::write(d.join("current.json"), &whole[..whole.len() / 2]).unwrap();
        let s = Store::open(&d, &v).unwrap();
        assert_eq!(s.meeting.phase, Phase::Idle);
        let aside = s.set_aside().expect("the app is told where it is");
        assert!(fs::read_to_string(aside).unwrap().contains("every word I typed"));
        // A healthy start has nothing to say.
        fs::remove_file(d.join(SET_ASIDE)).unwrap();
        assert_eq!(Store::open(&d, &v).unwrap().set_aside(), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_meeting_file_the_disk_will_not_hand_over_is_put_aside_too() {
        use std::os::unix::fs::PermissionsExt;
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Pricing").unwrap();
        s.set_notes("- every word I typed").unwrap();
        drop(s);
        let may = |mode| fs::Permissions::from_mode(mode);
        fs::set_permissions(d.join("current.json"), may(0o000)).unwrap();
        let s = Store::open(&d, &v).unwrap();
        assert_eq!(s.meeting.phase, Phase::Idle);
        fs::set_permissions(d.join(SET_ASIDE), may(0o600)).unwrap();
        assert!(fs::read_to_string(d.join(SET_ASIDE)).unwrap().contains("every word I typed"));
    }

    #[test]
    fn a_meeting_that_is_no_longer_kept_on_disk_says_so_until_it_is() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Pricing").unwrap();
        assert_eq!(s.unkept(), None);
        // The app's own folder stops taking writes while the meeting goes on.
        let away = d.with_file_name("away");
        fs::rename(&d, &away).unwrap();
        assert!(s.engine_event(seg(Channel::System, "Speaker 1", "We decided to ship.")).is_err());
        assert!(s.unkept().is_some());
        assert_eq!(s.meeting.segments.len(), 1, "it is still in the meeting");
        fs::rename(&away, &d).unwrap();
        s.engine_event(seg(Channel::System, "Speaker 1", "On Friday.")).unwrap();
        assert_eq!(s.unkept(), None);
    }

    #[test]
    fn the_transcript_beside_a_note_is_read_whatever_the_user_typed() {
        let t = tempfile::tempdir().unwrap();
        let note = t.path().join("2026-12-16 Pricing.md");
        fs::create_dir_all(transcript_path(&note).parent().unwrap()).unwrap();
        fs::write(&note, "# Pricing\n\n## Notes\n\nbefore\n\n## Transcript\n\nUSER TEXT\n").unwrap();
        fs::write(transcript_path(&note), "# Pricing – transcript\n\n## Transcript\n\n**Anna** (00:10): Two months free, then.\n").unwrap();
        let all = whole(&note).unwrap();
        assert!(all.contains("USER TEXT") && all.ends_with("## Transcript\n\n**Anna** (00:10): Two months free, then.\n"), "{all}");
    }

    #[test]
    fn a_disk_error_is_said_in_plain_words() {
        let said = |kind| Error::Io(std::io::Error::new(kind, "os words")).to_string();
        assert!(said(std::io::ErrorKind::PermissionDenied).starts_with("I'm not allowed to write to that folder. Your meeting stays open"));
        assert!(said(std::io::ErrorKind::StorageFull).starts_with("The disk is full."));
        assert!(said(std::io::ErrorKind::Other).contains("Your meeting stays open here") && said(std::io::ErrorKind::Other).ends_with("(os words)"));
    }

    #[test]
    fn a_pasted_title_is_one_line_and_a_name_every_disk_can_hold() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Pricing\nsync").unwrap();
        assert_eq!(s.meeting.title, "Pricing sync");
        s.set_title("Pricing\tsync\nwith Kari").unwrap();
        s.stop().unwrap();
        assert!(s.save().unwrap().ends_with(format!("{} Pricing sync with Kari.md", crate::calendar::now().format("%Y-%m-%d"))));
    }

    #[test]
    fn a_vault_moved_away_is_not_made_again_by_saving() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Pricing").unwrap();
        s.engine_event(seg(Channel::System, "Speaker 1", "We decided to ship.")).unwrap();
        s.stop().unwrap();
        let moved = v.with_file_name("renamed vault");
        fs::rename(&v, &moved).unwrap();
        let said = s.save().unwrap_err().to_string();
        assert!(said.starts_with("The folder for your notes isn't where it was."), "{said}");
        assert!(!v.exists(), "an empty vault was made where the old one was");
        assert_eq!(s.meeting.phase, Phase::Stopped);
    }

    #[test]
    fn a_close_that_cannot_save_leaves_the_meeting_as_it_was() {
        let (_t, d, v) = dirs();
        fs::write(v.join(MEETINGS_DIR), "not a folder").unwrap();
        let mut s = Store::open(&d, &v).unwrap();
        s.prepare("Pricing").unwrap();
        s.set_notes("- [ ] budget").unwrap();
        assert!(s.close().is_err());
        // Still a meeting not started, with its notes: what is on screen still works.
        assert_eq!(s.meeting.phase, Phase::Ready);
        assert_eq!(s.meeting.notes, "- [ ] budget");
        // Once the file is out of the way, Close saves it.
        fs::remove_file(v.join(MEETINGS_DIR)).unwrap();
        assert!(s.close().unwrap().is_some());
    }

    #[test]
    fn a_file_where_the_meetings_folder_goes_is_named_when_saving() {
        let (_t, d, v) = dirs();
        fs::write(v.join(MEETINGS_DIR), "not a folder").unwrap();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Pricing").unwrap();
        s.engine_event(seg(Channel::System, "Speaker 1", "We decided to ship.")).unwrap();
        s.stop().unwrap();
        let said = s.save().unwrap_err().to_string();
        assert_eq!(said, "There's a file called Meetings in your folder, and Elg needs a folder with that name. Rename the file, then save again.");
        // Nothing is lost: the meeting is still there to save.
        assert_eq!(s.meeting.phase, Phase::Stopped);
    }

    #[test]
    fn crash_while_recording_comes_back_stopped_with_everything() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Pricing").unwrap();
        s.set_notes("- a note").unwrap();
        s.engine_event(seg(Channel::System, "Speaker 1", "We decided to ship.")).unwrap();
        drop(s); // crash
        let mut s = Store::open(&d, &v).unwrap();
        assert_eq!(s.meeting.phase, Phase::Stopped);
        // Said once, so the user knows why the meeting is stopped.
        assert!(s.cut_off());
        assert_eq!(s.meeting.notes, "- a note");
        assert_eq!(s.meeting.segments.len(), 1);
        let p = s.save().unwrap();
        assert!(fs::read_to_string(p).unwrap().contains("- a note"));
        assert_eq!(s.meeting.phase, Phase::Idle);
        assert_eq!(Store::open(&d, &v).unwrap().meeting.phase, Phase::Idle);
    }

    #[test]
    fn a_note_saved_in_norwegian_is_read_and_changed_in_norwegian() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Prising").unwrap();
        s.engine_event(seg(Channel::System, "Speaker 1", "We decided to ship on Friday.")).unwrap();
        s.stop().unwrap();
        let note = s.save().unwrap();
        // As the app writes it when its language is Norwegian.
        for path in [note.clone(), transcript_path(&note)] {
            fs::write(&path, crate::notelang::localised(&fs::read_to_string(&path).unwrap(), "nb")).unwrap();
        }
        assert!(fs::read_to_string(&note).unwrap().contains("## Beslutninger og oppgaver\n\n- Beslutning: We decided"));
        assert!(whole(&note).unwrap().contains("## Transcript\n\n**Speaker 1**"), "read in the app's own words");
        assert_eq!(rename_speaker_in_file(&note, "Speaker 1", "Anna").unwrap(), 2);
        let now = fs::read_to_string(&note).unwrap();
        assert!(now.contains("(**Anna**, 00:01)") && now.contains("## Notater") && !now.contains("## Notes"), "{now}");
        assert!(fs::read_to_string(transcript_path(&note)).unwrap().contains("## Transkripsjon\n\n**Anna** ("));
        // Who was there is read from the Norwegian list of people too.
        let listed = crate::notelang::localised("# M\n\nPeople: [[Kari]], [[Ola]]\n\n## Notes\n\nx\n", "nb");
        assert!(listed.contains("Deltakere: ") && people_in(&listed) == ["Kari", "Ola"], "{listed}");
        // A follow-up carries the decision over, Norwegian headings or not.
        s.follow_up(&[note], false).unwrap();
        assert!(s.meeting.notes.contains("We decided to ship on Friday."), "{}", s.meeting.notes);
    }

    fn seg_at(at: f32, text: &str) -> EngineEvent {
        EngineEvent::Segment { at, chan: Channel::System, speaker: "Speaker 1".into(), text: text.into(), lang: String::new() }
    }

    /// The stop was more than a minute ago: a pause the note tells of.
    fn a_minute_passes(s: &mut Store) { s.stopped = s.stopped.and_then(|at| at.checked_sub(Duration::from_secs(61))) }

    #[test]
    fn a_pause_is_on_the_record_in_the_note_and_the_transcript() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Pricing").unwrap();
        s.engine_event(seg_at(1.0, "Before the break.")).unwrap();
        s.set_elapsed(5.0);
        s.stop().unwrap();
        a_minute_passes(&mut s);
        s.resume().unwrap();
        s.engine_event(seg_at(6.0, "After the break.")).unwrap();
        s.stop().unwrap();
        let note = s.save().unwrap();
        let text = fs::read_to_string(&note).unwrap();
        let top = text.split("## Notes").next().unwrap();
        assert!(top.contains("_Paused once, from ") && top.contains(" to "), "{text}");
        let said = fs::read_to_string(transcript_path(&note)).unwrap();
        let (before, mark, after) = (said.find("Before the break").unwrap(), said.find("_Paused at ").expect(&said), said.find("After the break").unwrap());
        assert!(before < mark && mark < after, "{said}");
        assert!(said.contains("Nothing was heard in between._"), "{said}");
        // Whoever writes the notes is told, at the same place.
        let asked = crate::writer::request(&whole(&note).unwrap()).unwrap();
        let (b, m, a) = (asked.find("Before the break").unwrap(), asked.find("[Paused at ").expect(&asked), asked.find("After the break").unwrap());
        assert!(b < m && m < a, "{asked}");
    }

    #[test]
    fn writing_the_notes_again_keeps_the_pause_on_the_record() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Pricing").unwrap();
        s.engine_event(seg_at(1.0, "Before the break.")).unwrap();
        s.stop().unwrap();
        a_minute_passes(&mut s);
        s.resume().unwrap();
        s.engine_event(seg_at(6.0, "We decided to ship.")).unwrap();
        s.stop().unwrap();
        let note = fs::read_to_string(s.save().unwrap()).unwrap();
        for again in [crate::writer::place(&note, "## Decisions\n\n- Ship it."), crate::writer::place_assistants(&note, "## Decisions\n\n- Ship it.")] {
            assert!(again.contains("_Paused once, from ") && again.contains("- Ship it."), "{again}");
        }
    }

    #[test]
    fn a_meeting_cut_off_and_resumed_says_so_where_it_happened() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Pricing").unwrap();
        s.engine_event(seg_at(1.0, "Before the crash.")).unwrap();
        drop(s); // crash
        let mut s = Store::open(&d, &v).unwrap();
        s.resume().unwrap();
        assert!(!s.cut_off(), "said once, and now on the record");
        s.engine_event(seg_at(4.0, "After the crash.")).unwrap();
        s.stop().unwrap();
        let note = s.save().unwrap();
        let said = fs::read_to_string(transcript_path(&note)).unwrap();
        let mark = said.find("_Cut off at ").expect(&said);
        assert!(said.find("Before the crash").unwrap() < mark && mark < said.find("After the crash").unwrap(), "{said}");
        assert!(said.contains("when Elg closed, and resumed at "), "{said}");
        assert!(fs::read_to_string(&note).unwrap().contains("_Paused once, from "));
        // Whoever writes the notes is told of it, also in a note saved when the line began with "Recording".
        let all = whole(&note).unwrap();
        assert!(crate::writer::request(&all).unwrap().contains("[Cut off at "), "{all}");
        assert!(crate::writer::request(&all.replace("_Cut off at ", "_Recording cut off at ")).unwrap().contains("[Recording cut off at "));
    }

    #[test]
    fn a_meeting_without_a_pause_has_no_mark() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Pricing").unwrap();
        s.engine_event(seg_at(1.0, "No break today.")).unwrap();
        s.stop().unwrap();
        let note = s.save().unwrap();
        assert!(!fs::read_to_string(&note).unwrap().contains("Paused"));
        assert!(!fs::read_to_string(transcript_path(&note)).unwrap().contains("Paused"));
    }

    #[test]
    fn a_meeting_stopped_by_the_user_is_not_said_to_be_cut_off() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Pricing").unwrap();
        s.stop().unwrap();
        drop(s);
        let s = Store::open(&d, &v).unwrap();
        assert_eq!(s.meeting.phase, Phase::Stopped);
        assert!(!s.cut_off());
    }

    #[test]
    fn everyone_in_the_room_is_chosen_on_the_meeting_before_it_listens() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.prepare("Board").unwrap();
        assert!(!s.meeting.in_room, "on a call, until the user says otherwise");
        s.set_in_room(true).unwrap();
        assert!(s.meeting.in_room);
        assert!(crate::engine::Transcriber::load(&d).in_room, "the next meeting starts the same way");
        s.begin().unwrap();
        assert!(s.meeting.in_room, "starting keeps the meeting's choice");
        assert!(s.set_in_room(false).is_err(), "not changed while it listens");
        assert!(s.meeting.in_room);
        s.stop().unwrap();
        assert!(s.set_in_room(false).is_err(), "nor once it has listened");
        // A new meeting opens in the mode the last one was chosen in.
        let (_t2, d2, v2) = dirs();
        fs::create_dir_all(&d2).unwrap();
        fs::copy(d.join("transcriber.json"), d2.join("transcriber.json")).unwrap();
        let mut next = Store::open(&d2, &v2).unwrap();
        next.prepare("Board again").unwrap();
        assert!(next.meeting.in_room);
        assert!(Store::open(&d2, &v2).unwrap().meeting.in_room, "kept with the meeting");
    }

    #[test]
    fn in_the_room_the_microphone_is_everyone_there() {
        let (_t, d, v) = dirs();
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("transcriber.json"), r#"{"in_room": true}"#).unwrap();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("x").unwrap();
        assert!(s.meeting.in_room);
        s.engine_event(seg(Channel::Mic, "Speaker 2", "Shall we start?")).unwrap();
        s.engine_event(seg(Channel::Mic, "", "Yes.")).unwrap();
        s.engine_event(seg(Channel::System, "Me", "hi")).unwrap();
        assert_eq!(s.meeting.segments[0].speaker, "Speaker 2");
        assert_eq!(s.meeting.segments[1].speaker, "Me", "a voice not told apart is still the person at this computer");
        assert_eq!(s.meeting.segments[2].speaker, "Speaker 1", "system audio is never me");
        // The diarizer may relabel room voices, as it does call voices.
        s.engine_event(EngineEvent::Speaker { index: 0, speaker: "Speaker 3".into() }).unwrap();
        assert_eq!(s.meeting.segments[0].speaker, "Speaker 3");
        // Naming a voice in the room names it everywhere, like on a call.
        assert_eq!(s.relabel(0, "Kari", true).unwrap(), 1);
        assert!(s.meeting.people.contains(&"Kari".to_string()));
    }

    #[test]
    fn mic_is_me_and_user_fixed_speaker_beats_diarizer() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("x").unwrap();
        s.engine_event(seg(Channel::Mic, "Speaker 9", "hello")).unwrap();
        s.engine_event(seg(Channel::System, "Me", "hi")).unwrap();
        s.engine_event(seg(Channel::System, "Speaker 1", "again")).unwrap();
        assert_eq!(s.meeting.segments[0].speaker, "Me");
        assert_eq!(s.meeting.segments[1].speaker, "Speaker 1");
        s.engine_event(EngineEvent::Speaker { index: 0, speaker: "Speaker 2".into() }).unwrap();
        assert_eq!(s.meeting.segments[0].speaker, "Me");
        assert_eq!(s.relabel(1, "Anna", true).unwrap(), 2);
        s.engine_event(EngineEvent::Speaker { index: 1, speaker: "Speaker 2".into() }).unwrap();
        assert_eq!(s.meeting.segments[1].speaker, "Anna");
    }

    #[test]
    fn saving_never_overwrites_and_dropped_lines_are_left_out_of_the_summary() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        let mut paths = vec![];
        for _ in 0..2 {
            s.start("Same title").unwrap();
            s.engine_event(seg(Channel::System, "", "We decided to wait.")).unwrap();
            s.engine_event(seg(Channel::Mic, "", "I'll send the email.")).unwrap();
            assert_eq!(s.meeting.summary(2), vec![0, 1]);
            assert!(!s.toggle_keep(1).unwrap());
            assert!(s.save().is_err());
            s.stop().unwrap();
            s.resume().unwrap();
            s.stop().unwrap();
            paths.push(s.save().unwrap());
        }
        assert_ne!(paths[0], paths[1]);
        let text = fs::read_to_string(&paths[0]).unwrap();
        assert!(text.contains("- Decision: We decided to wait."));
        assert!(!text.contains("- Action"));
        // The note is the notes; what was said is in the file it links to.
        assert!(!text.contains("## Transcript"));
        let said = transcript_path(&paths[0]);
        let stem = paths[0].file_stem().unwrap().to_str().unwrap();
        assert!(text.contains(&format!("Transcript: [[{stem} transcript]]")));
        assert!(whole(&paths[0]).unwrap().contains("## Transcript\n\n**Speaker 1**"));
        assert_eq!(speakers_in(&whole(&paths[0]).unwrap()), vec!["Speaker 1"]);
        // The line that was dropped is struck out, and whoever writes the notes is not given it.
        assert!(fs::read_to_string(&said).unwrap().contains("~~**Me** (00:01): I'll send the email.~~"));
        let asked = crate::writer::request(&whole(&paths[0]).unwrap()).unwrap();
        assert!(asked.contains("We decided to wait.") && !asked.contains("send the email"));
        assert_eq!(note_of(&said).as_ref(), Some(&paths[0]));
        assert_eq!(note_of(&paths[0]), None);
        // A meeting saved before transcripts had their own file reads as it always did.
        let old = d.join("old.md");
        fs::write(&old, "# Old\n\n## Notes\n\n## Transcript\n\n**Ann** (00:01): Hi.\n").unwrap();
        assert_eq!(speakers_in(&whole(&old).unwrap()), vec!["Ann"]);
        assert_eq!(s.library().len(), 2);
        assert_eq!(rename_speaker_in_file(&paths[0], "Speaker 1", "Lena").unwrap(), 2);
    }

    fn speaks(s: &mut Store, chan: Channel, times: u32) {
        for on in [true, false].repeat(times as usize) { s.engine_event(talking(chan, on)).unwrap() }
    }

    #[test]
    fn the_tip_on_a_question_comes_once_a_meeting_in_three_at_most_and_never_after_the_key() {
        let t = tempfile::tempdir().unwrap();
        let data = t.path().join("data");
        let open = || { let mut s = Store::open(&data, t.path()).unwrap(); s.start("Call").unwrap(); s };
        let ask = |s: &mut Store| { s.set_editing_line(Some(0)).unwrap(); s.set_notes("Who signs?\n").unwrap(); s.set_elapsed(30.0) };
        let mut s = open();
        s.set_elapsed(30.0);
        assert!(!s.question_tip(), "no question yet");
        ask(&mut s);
        assert!(!s.question_tip(), "still on the line");
        s.set_editing_line(Some(1)).unwrap();
        assert!(s.question_tip());
        assert!(!s.question_tip(), "once is enough");
        for _ in 0..2 {
            s.stop().unwrap(); s.save().unwrap();
            s = open();
            s.set_notes("Who signs?\n> Lina. \u{1F4AC} Kari 00:12\nBudget:\n").unwrap();
            s.set_elapsed(30.0);
            assert!(!s.question_tip(), "it has its answer, and a label is no question");
            ask(&mut s);
            s.set_editing_line(None).unwrap();
            assert!(s.question_tip());
        }
        s.stop().unwrap(); s.save().unwrap();
        s = open();
        ask(&mut s);
        s.set_editing_line(None).unwrap();
        assert!(!s.question_tip(), "three meetings are enough");
        // Somebody who uses the key knows it.
        fs::remove_file(data.join("tips.json")).unwrap();
        s.press_page("Who signs?\n", 0);
        assert!(!s.question_tip());
    }

    #[test]
    fn both_sides_are_shown_as_heard_and_a_silent_one_is_said_once() {
        let t = tempfile::tempdir().unwrap();
        let mut s = Store::open(&t.path().join("data"), t.path()).unwrap();
        s.start("Call").unwrap();
        s.listens(true);
        assert_eq!(s.hearing(), Hearing { you: Hears::NotYet, call: Some(Hears::NotYet), room: false, no_sound: [None, None] });
        s.engine_event(talking(Channel::Mic, true)).unwrap();
        assert_eq!(s.hearing().you, Hears::Now);
        s.engine_event(talking(Channel::Mic, false)).unwrap();
        assert_eq!(s.hearing().you, Hears::Before);
        speaks(&mut s, Channel::Mic, 5);
        assert_eq!(s.unheard_side(), None, "it is early yet");
        s.set_elapsed(130.0);
        assert!(s.unheard_side().unwrap().starts_with("I hear you, but not the call yet."));
        assert_eq!(s.unheard_side(), None, "once is enough");
        // The call switched off in Settings is not missed.
        s.listens(false);
        assert_eq!(s.hearing().call, None);
        // The next meeting starts afresh, and this time I am the one not heard.
        s.stop().unwrap(); s.engine_gone().unwrap(); s.save().unwrap();
        s.start("Next").unwrap();
        s.listens(true);
        assert_eq!(s.hearing().you, Hears::NotYet);
        s.set_elapsed(130.0);
        speaks(&mut s, Channel::System, 4);
        assert_eq!(s.unheard_side(), None, "I may only be listening");
        speaks(&mut s, Channel::System, 1);
        assert!(s.unheard_side().unwrap().starts_with("I hear the call, but not you yet."));
    }

    #[test]
    fn past_the_hour_a_time_is_written_as_a_clock_shows_it_and_a_lines_mark_stays_as_it_was() {
        let t = tempfile::tempdir().unwrap();
        let mut s = Store::open(&t.path().join("data"), t.path()).unwrap();
        s.start("Sync").unwrap();
        s.set_notes("- [ ] pricing\n").unwrap();
        s.engine_event(seg_at(7158.0, "Pricing is settled.")).unwrap();
        s.checked(&asked(&s, 0, &["pricing"]), &about(&[0])).unwrap();
        assert!(s.meeting.notes.contains("- [ ] pricing 💬 1:59:18"), "{}", s.meeting.notes);
        s.stop().unwrap();
        let p = s.save().unwrap();
        let stem = p.file_stem().unwrap().to_str().unwrap().to_string();
        let note = fs::read_to_string(&p).unwrap();
        // The mark is minutes and seconds, as in every transcript Elg has written: what links to a line stays the same.
        assert!(note.contains(&format!("- [ ] pricing 💬 [[{stem} transcript#^t-11918|1:59:18]]")), "{note}");
        let said = fs::read_to_string(transcript_path(&p)).unwrap();
        assert!(said.contains("**Speaker 1** (1:59:18): Pricing is settled. ^t-11918\n"), "{said}");
    }

    #[test]
    fn a_stop_can_be_undone_from_the_saved_page_while_the_note_is_still_only_the_meeting() {
        let t = tempfile::tempdir().unwrap();
        let mut s = Store::open(&t.path().join("data"), t.path()).unwrap();
        let held = |s: &mut Store, title: &str| {
            s.start(title).unwrap();
            s.set_notes("Agenda\n").unwrap();
            s.engine_event(seg(Channel::System, "Speaker 1", "We raise the price.")).unwrap();
            s.stop().unwrap(); s.engine_gone().unwrap();
            s.save().unwrap()
        };
        let note = held(&mut s, "Pricing");
        assert!(s.resumable(&note));
        assert!(s.resumable(&note), "for as long as it stands on the page");
        assert!(!s.resumable(&t.path().join("Another.md")));
        s.resume_saved(&note).unwrap();
        assert_eq!(s.meeting.phase, Phase::Recording);
        assert_eq!((s.meeting.title.as_str(), s.meeting.notes.as_str(), s.meeting.segments.len(), s.meeting.pauses.len()), ("Pricing", "Agenda\n", 1, 1));
        assert!(!note.exists() && !transcript_path(&note).exists(), "the note is the meeting again");
        assert!(!s.resumable(&note));
        // Saved again, it is the same note.
        s.engine_event(seg(Channel::System, "Speaker 1", "And from March.")).unwrap();
        s.stop().unwrap(); s.engine_gone().unwrap();
        assert_eq!(s.save().unwrap(), note);
        assert!(fs::read_to_string(transcript_path(&note)).unwrap().contains("And from March."));
        // Once something has been made of it, it is a note like any other: written notes, a
        // voice named, a word of the user's.
        fs::write(&note, format!("{}\nMore.\n", fs::read_to_string(&note).unwrap())).unwrap();
        assert!(!s.resumable(&note));
        assert!(s.resume_saved(&note).is_err());
        assert!(note.exists(), "and it stays");
        // Nor is a stop undone once another meeting is open.
        let next = held(&mut s, "Next");
        s.prepare("Third").unwrap();
        assert!(!s.resumable(&next));
    }

    #[test]
    fn a_pause_of_under_a_minute_is_left_to_the_transcript() {
        let t = tempfile::tempdir().unwrap();
        let mut s = Store::open(&t.path().join("data"), t.path()).unwrap();
        s.start("Call").unwrap();
        s.engine_event(seg(Channel::System, "Speaker 1", "We raise the price.")).unwrap();
        s.stop().unwrap();
        s.resume().unwrap();
        assert!(s.meeting.pauses[0].brief, "stopped and resumed within the minute");
        s.stop().unwrap(); s.engine_gone().unwrap();
        let note = s.save().unwrap();
        assert!(!fs::read_to_string(&note).unwrap().contains("Paused"), "the note she sends says nothing of it");
        assert!(fs::read_to_string(transcript_path(&note)).unwrap().contains("_Paused at "), "the transcript does");
        // A longer pause is told as before, also beside a short one.
        let pause = |brief| Pause { after: 1, from: "09:10".into(), to: "09:25".into(), cut_off: false, brief };
        assert_eq!(pauses_line(&[pause(true), pause(false)]).unwrap(), "_Paused once, from 09:10 to 09:25._");
        assert_eq!(pauses_line(&[pause(true)]), None);
    }

    #[test]
    fn a_side_that_is_not_heard_is_said_for_as_long_as_it_is_not() {
        let t = tempfile::tempdir().unwrap();
        let mut s = Store::open(&t.path().join("data"), t.path()).unwrap();
        s.start("Call").unwrap();
        s.listens(true);
        speaks(&mut s, Channel::Mic, 5);
        assert_eq!(s.silent_side(), None, "it is early yet");
        s.set_elapsed(130.0);
        let said = s.silent_side().unwrap();
        assert!(said.starts_with("I hear you, but not the call yet."));
        assert_eq!(s.silent_side(), Some(said), "it stays");
        // An app that says it as a message still says it once.
        assert_eq!(s.unheard_side(), Some(said));
        assert_eq!(s.unheard_side(), None);
        assert_eq!(s.silent_side(), Some(said));
        speaks(&mut s, Channel::System, 1);
        assert_eq!(s.silent_side(), None, "the call is heard: nothing is left to say");
        // Nor is anything said of a meeting that has stopped.
        s.stop().unwrap(); s.engine_gone().unwrap(); s.save().unwrap();
        s.start("Next").unwrap();
        s.listens(true);
        s.set_elapsed(130.0);
        assert!(s.silent_side().unwrap().starts_with("I haven't heard anything yet"));
        s.stop().unwrap();
        assert_eq!(s.silent_side(), None);
    }

    #[test]
    fn how_long_nobody_has_said_anything_is_known_while_elg_listens() {
        let t = tempfile::tempdir().unwrap();
        let mut s = Store::open(&t.path().join("data"), t.path()).unwrap();
        let later = Instant::now() + Duration::from_secs(700);
        assert_eq!(s.quiet_at(later), Duration::ZERO, "no meeting");
        s.start("Room").unwrap();
        s.listens(false);
        assert!(s.quiet_at(later) >= Duration::from_secs(699), "nobody has said a word since it began to listen");
        assert!(s.quiet_for() < Duration::from_secs(5));
        s.engine_event(talking(Channel::Mic, true)).unwrap();
        assert_eq!(s.quiet_at(later), Duration::ZERO, "somebody is talking, however long the turn");
        s.engine_event(talking(Channel::Mic, false)).unwrap();
        assert!(s.quiet_at(later) >= Duration::from_secs(699));
        // An engine that only sends finished turns is heard by them.
        let much_later = later + Duration::from_secs(700);
        assert!(s.quiet_at(much_later) >= Duration::from_secs(1399));
        s.engine_event(EngineEvent::Segment { at: 1.0, chan: Channel::System, speaker: String::new(), text: "Shall we stop here?".into(), lang: String::new() }).unwrap();
        assert!(s.quiet_at(Instant::now() + Duration::from_secs(60)) <= Duration::from_secs(61));
        s.stop().unwrap();
        assert_eq!(s.quiet_at(later), Duration::ZERO, "nobody is listened to");
    }

    #[test]
    fn a_voice_is_named_from_the_saved_note_where_elg_wrote_its_label_and_nowhere_else() {
        let t = tempfile::tempdir().unwrap();
        let s = Store::open(&t.path().join("data"), t.path()).unwrap();
        let dir = t.path().join(MEETINGS_DIR);
        fs::create_dir_all(dir.join(TRANSCRIPTS_DIR)).unwrap();
        let note = dir.join("2026-12-21 Sync.md");
        fs::write(&note, "# Sync\n\nPeople: [[Kari]], [[Lina]]\n\n## Notes\n\n_Written on this computer from your notes and the transcript._\n\n### Action items\n- [ ] Speaker 1 will draft it with Speaker 12\n\n## My notes\n\nSpeaker 1 is the tall one\n").unwrap();
        fs::write(transcript_path(&note), "# Sync\n\n## Transcript\n\n**Speaker 1** (00:01): Hi.\n\n**Speaker 1** (00:04): I can draft the email for the customers. ^t-0004\n\n**Lina** (00:09): Good.\n\n**Speaker 12** (00:11): Sure.\n").unwrap();
        let voices = unnamed(&whole(&note).unwrap());
        assert_eq!(voices.iter().map(|v| (v.label.as_str(), v.said.as_str())).collect::<Vec<_>>(), [("Speaker 1", "I can draft the email for the customers."), ("Speaker 12", "Sure.")]);
        // Kari was there and has said nothing under her name; Lina has.
        assert_eq!(s.names_for(&note), ["Kari"]);
        s.rename_saved_speaker(&note, "Speaker 1", "Kari").unwrap();
        let now = fs::read_to_string(&note).unwrap();
        assert!(now.contains("- [ ] Kari will draft it with Speaker 12\n") && now.contains("Speaker 1 is the tall one"), "{now}");
        assert_eq!(unnamed(&whole(&note).unwrap()).len(), 1);
    }

    #[test]
    fn a_cough_or_a_keyboard_does_not_keep_a_meeting_going() {
        let t = tempfile::tempdir().unwrap();
        let mut s = Store::open(&t.path().join("data"), t.path()).unwrap();
        s.start("Room").unwrap();
        s.listens(false);
        s.words = Instant::now().checked_sub(Duration::from_secs(650));
        let quiet = |s: &Store| s.quiet_for() >= Duration::from_secs(649);
        assert!(quiet(&s));
        // A sound that is taken for speech, and that nothing could be made of.
        for ev in [talking(Channel::Mic, true), talking(Channel::Mic, false), EngineEvent::Heard { chan: Channel::Mic }, EngineEvent::Nothing { chan: Channel::Mic }] { s.engine_event(ev).unwrap() }
        assert!(quiet(&s), "nobody has said anything");
        s.engine_event(EngineEvent::Segment { at: 1.0, chan: Channel::Mic, speaker: String::new(), text: "Are we done?".into(), lang: String::new() }).unwrap();
        assert!(!quiet(&s));
    }

    #[test]
    fn every_voice_of_a_meeting_is_known_by_something_it_said() {
        let said = "## Transcript\n\n**Lena** (00:01): Hi.\n\n**Speaker 2** (00:03): We should move the launch to March. ^t-0003\n\n**Lena** (00:09): I can have the numbers ready by Friday.\n\n~~**Lena** (00:12): Sorry, my dog.~~\n\n**Me** (00:15): Good.\n";
        let all = voices(said);
        assert_eq!(all.iter().map(|v| (v.label.as_str(), v.said.as_str())).collect::<Vec<_>>(),
            [("Lena", "I can have the numbers ready by Friday."), ("Speaker 2", "We should move the launch to March."), ("Me", "Good.")]);
        // Those nobody has named are the same voices, with the same words.
        assert_eq!(unnamed(said), all[1..2]);
    }

    #[test]
    fn a_voice_named_afterwards_is_one_of_the_meeting_s_people() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Weekly").unwrap();
        s.engine_event(seg(Channel::System, "Speaker 1", "We decided to ship on Friday.")).unwrap();
        s.engine_event(seg(Channel::System, "Speaker 2", "I can draft the email for the customers.")).unwrap();
        s.stop().unwrap();
        let note = s.save().unwrap();
        assert!(!fs::read_to_string(&note).unwrap().contains("People: "));
        s.rename_saved_speaker(&note, "Speaker 1", "Lena").unwrap();
        // The line stands where a meeting saved with people has it: under the day, above the link to what was said.
        let now = fs::read_to_string(&note).unwrap();
        assert!(now.contains("\n\nPeople: [[Lena]]\n\nTranscript: [["), "{now}");
        assert_eq!(s.library()[0].people, ["Lena"]);
        // The next voice joins her.  A label is nobody, and what was said has no such list.
        s.rename_saved_speaker(&note, "Speaker 2", "Speaker 7").unwrap();
        s.rename_saved_speaker(&note, "Speaker 7", "Tomas").unwrap();
        let now = fs::read_to_string(&note).unwrap();
        assert_eq!(now.matches("People: ").count(), 1, "{now}");
        assert!(now.contains("\n\nPeople: [[Lena]], [[Tomas]]\n\nTranscript: [["), "{now}");
        assert!(!fs::read_to_string(transcript_path(&note)).unwrap().contains("People: "));
        // A note written in Norwegian gets the line in Norwegian, and one with what was said inside it gets it above its notes.
        let old = note.with_file_name("2026-12-01 Eldre.md");
        fs::write(&old, "# Eldre\n\n2026-12-01\n\n## Notater\n\n_Ingen notater skrevet._\n\n## Transkripsjon\n\n**Speaker 1** (00:01): Hei alle sammen.\n").unwrap();
        s.rename_saved_speaker(&old, "Speaker 1", "Kari").unwrap();
        let now = fs::read_to_string(&old).unwrap();
        assert!(now.contains("2026-12-01\n\nDeltakere: [[Kari]]\n\n## Notater\n") && now.contains("**Kari** (00:01)"), "{now}");
    }

    #[test]
    fn ticking_what_is_to_do_ticks_it_in_the_notes_and_can_be_taken_back() {
        let t = tempfile::tempdir().unwrap();
        let mut s = Store::open(&t.path().join("data"), t.path()).unwrap();
        let dir = t.path().join(MEETINGS_DIR);
        fs::create_dir_all(&dir).unwrap();
        let today: chrono::NaiveDate = "2026-12-22".parse().unwrap();
        let put = |day: &str, what: &str| { let p = dir.join(format!("{day} Sync.md")); fs::write(&p, format!("# Sync\n\n## Notes\n\n### Action items\n- [ ] {what}\n")).unwrap(); p };
        let (new, old) = (put("2026-12-21", "Me: send the offer"), put("2026-12-14", "Me: Send the offer."));
        put("2026-10-01", "Me: something long gone");
        let list = s.todo(today);
        assert_eq!(list.iter().map(|t| (t.what.as_str(), t.done)).collect::<Vec<_>>(), [("Send the offer", false)]);
        s.tick(&list[0].key, today).unwrap();
        assert!([&new, &old].iter().all(|p| fs::read_to_string(p).unwrap().contains("- [x] ")));
        assert!(s.todo(today)[0].done, "it stays for the moment");
        s.tick(&list[0].key, today).unwrap();
        assert!([&new, &old].iter().all(|p| fs::read_to_string(p).unwrap().contains("- [ ] ")));
        s.tick(&list[0].key, today).unwrap();
        s.start("Next").unwrap();
        assert!(s.todo(today).is_empty(), "gone once there is a meeting in between");
    }

    /// The note with the time it had before: what a drive that keeps a file's time by the second
    /// or two shows of a change made within it, and any drive of two changes within one tick of the clock.
    fn at_the_time_it_had(note: &Path, at: std::time::SystemTime) { fs::File::options().write(true).open(note).unwrap().set_modified(at).unwrap() }

    #[test]
    fn a_tick_shows_at_once_where_the_note_s_time_does_not_move() {
        let t = tempfile::tempdir().unwrap();
        let mut s = Store::open(&t.path().join("data"), t.path()).unwrap();
        let dir = t.path().join(MEETINGS_DIR);
        fs::create_dir_all(&dir).unwrap();
        let today: chrono::NaiveDate = "2026-12-22".parse().unwrap();
        let note = dir.join("2026-12-21 Sync.md");
        fs::write(&note, "# Sync\n\n## Notes\n\n### Action items\n- [ ] Me: send the offer\n").unwrap();
        let at = fs::metadata(&note).unwrap().modified().unwrap();
        let key = s.todo(today)[0].key.clone();
        s.tick(&key, today).unwrap();
        at_the_time_it_had(&note, at);
        assert!(s.todo(today)[0].done, "ticked");
        s.tick(&key, today).unwrap();
        at_the_time_it_had(&note, at);
        assert!(!s.todo(today)[0].done, "and taken back");
    }

    #[test]
    fn a_note_changed_outside_elg_is_read_again_where_its_time_does_not_move() {
        let t = tempfile::tempdir().unwrap();
        let s = Store::open(&t.path().join("data"), t.path()).unwrap();
        let dir = t.path().join(MEETINGS_DIR);
        fs::create_dir_all(&dir).unwrap();
        let today: chrono::NaiveDate = "2026-12-22".parse().unwrap();
        let note = dir.join("2026-12-21 Sync.md");
        fs::write(&note, "# Sync\n\nPeople: [[Kari]]\n\n## Notes\n\n### Action items\n- [ ] Me: send the offer\n").unwrap();
        let at = fs::metadata(&note).unwrap().modified().unwrap();
        assert_eq!((s.todo(today)[0].what.as_str(), s.library()[0].people.clone()), ("Send the offer", vec!["Kari".to_string()]));
        fs::write(&note, "# Sync\n\nPeople: [[Kari]] [[Tomas]]\n\n## Notes\n\n### Action items\n- [ ] Me: send the offer to Lena\n").unwrap();
        at_the_time_it_had(&note, at);
        assert_eq!((s.todo(today)[0].what.as_str(), s.library()[0].people.clone()), ("Send the offer to Lena", vec!["Kari".to_string(), "Tomas".to_string()]));
    }

    #[test]
    fn a_meeting_nobody_named_takes_the_name_its_notes_open_with() {
        assert_eq!(title_in("\nPricing sync\n- [ ] tiers"), Some("Pricing sync".into()));
        assert_eq!(title_in("## Launch: \n"), Some("Launch".into()));
        for not in ["", "- [ ] tiers", "Agenda\n- a", "We talked about the prices.", "What we need to get through:\n- [ ] a", "[[Kari]]", "1.", "one two three four five six seven eight nine"] { assert_eq!(title_in(not), None, "{not}") }
        let t = tempfile::tempdir().unwrap();
        let save = |title: &str| {
            let mut s = Store::open(&t.path().join("data"), t.path()).unwrap();
            s.start(title).unwrap();
            s.set_notes("Pricing sync\n- [ ] tiers").unwrap();
            s.stop().unwrap();
            s.save().unwrap().file_name().unwrap().to_string_lossy()[11..].to_string()
        };
        assert_eq!((save("Untitled meeting"), save("Board")), ("Pricing sync.md".into(), "Board.md".into()));
    }

    #[test]
    fn naming_a_voice_sticks_for_the_meeting_and_is_remembered_afterwards() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("x").unwrap();
        for who in ["Speaker 1", "Speaker 2"] {
            s.engine_event(EngineEvent::Voice { speaker: who.into(), signature: vec![0.5, 0.25] }).unwrap();
            s.engine_event(seg(Channel::System, who, "hello there")).unwrap();
        }
        assert_eq!(s.last_remote(), Some((1, "Speaker 2", true)));
        s.relabel(1, "Tomas", true).unwrap();
        s.engine_event(seg(Channel::System, "Speaker 2", "me again")).unwrap();
        assert_eq!(s.last_remote(), Some((2, "Tomas", false)));
        assert_eq!(s.known_voices(), vec!["Tomas"]);
        // Fixing a spelling renames the remembered voice too.
        s.relabel(2, "Thomas", true).unwrap();
        s.engine_event(seg(Channel::System, "Speaker 2", "and again")).unwrap();
        assert_eq!(s.last_remote(), Some((3, "Thomas", false)));
        assert_eq!(s.known_voices(), vec!["Thomas"]);
        s.relabel(3, "Tomas", true).unwrap();
        s.stop().unwrap();
        let path = s.save().unwrap();
        // Speaker 1 was never named during the meeting; naming them in the saved file still works.
        assert_eq!(s.rename_saved_speaker(&path, "Speaker 1", "Lena").unwrap(), 1);
        assert_eq!(s.known_voices(), vec!["Lena", "Tomas"]);
        // The saved meeting knows who was in it, so their meetings can be found.
        assert_eq!(s.library()[0].people, vec!["Tomas", "Lena"]);
        assert_eq!(s.everyone(), vec![("Lena".to_string(), 1), ("Tomas".to_string(), 1)]);
        assert!(fs::read_to_string(&path).unwrap().contains("People: [[Tomas]], [[Lena]]"));
        // A follow-up starts with the same people and what was decided last time.
        s.follow_up(std::slice::from_ref(&path), true).unwrap();
        assert_eq!(s.meeting.people, vec!["Tomas", "Lena"]);
        assert!(s.meeting.notes.starts_with("Follows [["), "nothing was left from it, so only that it follows");
        s.engine_event(seg(Channel::Mic, "", "We decided to ship on Friday.")).unwrap();
        s.add_people("Ida").unwrap();
        s.stop().unwrap();
        let second = s.save().unwrap();
        // A meeting can follow several earlier ones, and more can be brought in while it runs:
        // picking a saved meeting as a note to load brings its decisions and people, not its transcript.
        s.follow_up(std::slice::from_ref(&path), true).unwrap();
        let notes = s.load_note(&second).unwrap();
        assert_eq!((notes.matches("Follows [[").count(), notes.matches("## From [[").count()), (1, 1));
        assert!(notes.contains("- Decision: We decided to ship on Friday.") && !notes.contains("## Transcript"), "{notes}");
        assert_eq!(s.meeting.people, vec!["Tomas", "Lena", "Ida"]);
        assert_eq!(s.load_note(&second).unwrap(), notes);          // twice is once
        s.stop().unwrap();
        s.save().unwrap();
        assert!(s.forget_voice("Lena").unwrap());
        assert_eq!(s.known_voices(), vec!["Tomas"]);
    }

    #[test]
    fn a_voice_named_during_the_meeting_is_remembered_as_well_as_it_got_to_be_known() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        let voice = |print: [f32; 2]| EngineEvent::Voice { speaker: "Speaker 1".into(), signature: print.to_vec() };
        s.start("x").unwrap();
        s.engine_event(voice([0.5, 0.25])).unwrap();
        s.engine_event(seg(Channel::System, "Speaker 1", "hello there")).unwrap();
        s.relabel(0, "Tomas", true).unwrap();
        // The engine goes on learning the voice, by the label it gave it.
        s.engine_event(voice([5.0, 3.0])).unwrap();
        assert_eq!(VoiceBook::load(&d).known.get("Tomas"), Some(&vec![5.0, 3.0]));
        assert!(s.meeting.voices.is_empty(), "it is not a voice without a name");
        // Forgotten is forgotten, also while they are still talking.
        assert!(s.forget_voice("Tomas").unwrap());
        s.engine_event(voice([9.0, 6.0])).unwrap();
        assert!(s.known_voices().is_empty());
    }

    #[test]
    fn somebody_known_is_known_better_after_every_meeting_they_are_in() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        // One turn is all an earlier Elg kept of a voice.
        let mut book = VoiceBook::default();
        book.remember("Lena", vec![20.0, 0.0]);
        book.save(&d).unwrap();
        s.start("x").unwrap();
        s.engine_event(EngineEvent::Voice { speaker: "Lena".into(), signature: vec![200.0, 25.0] }).unwrap();
        s.engine_event(seg(Channel::System, "Lena", "hello there")).unwrap();
        assert_eq!(VoiceBook::load(&d).known["Lena"], [20.0, 0.0], "not while the meeting is on: it may be put right");
        s.stop().unwrap();
        s.save().unwrap();
        assert_eq!(VoiceBook::load(&d).known["Lena"], [200.0, 25.0]);
    }

    #[test]
    fn somebody_taken_for_a_friend_gets_a_voice_of_their_own_and_the_friend_keeps_theirs() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        let (lena, kari, tomas) = (vec![300.0, 0.0, 0.0], vec![0.0, 8.0, 0.0], vec![0.0, 0.0, 8.0]);
        let mut book = VoiceBook::default();
        book.remember("Lena", lena.clone());
        book.save(&d).unwrap();
        // The engine takes somebody for Lena, and tells how they sounded today.
        let taken_for_her = |s: &mut Store, heard: &Vec<f32>| {
            s.start("x").unwrap();
            s.engine_event(EngineEvent::Voice { speaker: "Lena".into(), signature: heard.clone() }).unwrap();
            s.engine_event(seg(Channel::System, "Lena", "hello there")).unwrap();
        };
        taken_for_her(&mut s, &kari);
        s.relabel(0, "Kari", true).unwrap();
        s.stop().unwrap();
        s.save().unwrap();
        // The same, seen only once the meeting is saved.
        taken_for_her(&mut s, &tomas);
        s.stop().unwrap();
        let note = s.save().unwrap();
        s.rename_saved_speaker(&note, "Lena", "Tomas").unwrap();
        assert_eq!(VoiceBook::load(&d).known, BTreeMap::from([("Kari".to_string(), kari.clone()), ("Lena".to_string(), lena), ("Tomas".to_string(), tomas)]));
        // Forgotten in the middle of a meeting is forgotten: the meeting keeps nothing of it either.
        taken_for_her(&mut s, &kari);
        assert!(s.forget_voice("Lena").unwrap());
        assert!(s.meeting.voices.is_empty());
        s.engine_event(EngineEvent::Voice { speaker: "Lena".into(), signature: kari }).unwrap();
        assert!(s.meeting.voices.is_empty());
    }

    #[test]
    fn two_voices_the_user_makes_one_are_still_nobody_in_particular() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("x").unwrap();
        for who in ["Speaker 1", "Speaker 3"] {
            s.engine_event(EngineEvent::Voice { speaker: who.into(), signature: vec![0.5, 0.25] }).unwrap();
            s.engine_event(seg(Channel::System, who, "hello there")).unwrap();
        }
        s.relabel(1, "Speaker 1", true).unwrap();
        s.engine_event(seg(Channel::System, "Speaker 3", "me again")).unwrap();
        assert_eq!(s.meeting.segments[2].speaker, "Speaker 1");
        assert!(s.known_voices().is_empty(), "the next meeting has another Speaker 1");
        assert!(s.meeting.people.is_empty());
        // Named after all, both are that person.
        s.relabel(2, "Lena", true).unwrap();
        s.engine_event(seg(Channel::System, "Speaker 1", "and me")).unwrap();
        assert!(s.meeting.segments.iter().all(|line| line.speaker == "Lena"));
        assert_eq!((s.known_voices(), s.meeting.people.clone()), (vec!["Lena".to_string()], vec!["Lena".to_string()]));
    }

    #[test]
    fn nobody_is_speaking_in_a_meeting_that_has_stopped() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("Sync").unwrap();
        s.stop().unwrap();
        // The engine was in the middle of a voice, and says so before it has finished.
        s.engine_event(talking(Channel::System, true)).unwrap();
        assert!(!s.speaking().is_some_and(|(_, now)| now));
    }

    #[test]
    fn clicking_a_name_labels_whoever_is_talking() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("x").unwrap();
        s.add_people("Tomas, Lena").unwrap();
        assert_eq!(s.meeting.people, vec!["Tomas", "Lena"]);
        // Nobody is mid-sentence: the click names whoever spoke last.
        s.engine_event(seg(Channel::System, "Speaker 1", "hello there")).unwrap();
        assert_eq!(s.speaking(), Some((String::new(), false)));
        assert!(s.name_speaking("Tomas").unwrap());
        assert_eq!(s.meeting.segments[0].speaker, "Tomas");
        // Somebody is mid-sentence: the click waits for that sentence.
        let talk = |on, speaker: &str| EngineEvent::Talking { chan: Channel::System, on, at: 20.0, speaker: speaker.into() };
        s.engine_event(talk(true, "")).unwrap();
        assert_eq!(s.speaking(), Some((String::new(), true)));
        assert!(!s.name_speaking("Lena").unwrap());
        assert_eq!(s.speaking(), Some(("Lena".into(), true)));
        s.engine_event(talk(false, "")).unwrap();
        s.engine_event(EngineEvent::Segment { at: 19.6, chan: Channel::System, speaker: "Speaker 2".into(), text: "my turn".into(), lang: String::new() }).unwrap();
        assert_eq!(s.meeting.segments[1].speaker, "Lena");
        // Both names now stick, and a recognised voice shows its name while still talking.
        s.engine_event(talk(true, "Speaker 1")).unwrap();
        assert_eq!(s.speaking(), Some(("Tomas".into(), true)));
        s.engine_event(seg(Channel::System, "Speaker 1", "again")).unwrap();
        s.engine_event(seg(Channel::System, "Speaker 2", "and me")).unwrap();
        assert_eq!((s.meeting.segments[2].speaker.as_str(), s.meeting.segments[3].speaker.as_str()), ("Tomas", "Lena"));
    }

    #[test]
    fn who_was_that_is_told_what_the_voice_said_and_the_names_it_may_have() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("x").unwrap();
        s.add_people("Kari, Lina").unwrap();
        let talk = |on, at| EngineEvent::Talking { chan: Channel::System, on, at, speaker: String::new() };
        let said = |at, text: &str| EngineEvent::Segment { at, chan: Channel::System, speaker: "Speaker 1".into(), text: text.into(), lang: String::new() };
        assert_eq!(s.voice_said(s.speaking_since()), None, "nobody has spoken");
        // While the voice talks, and until its words are written down, there is nothing of it to show.
        s.engine_event(talk(true, 20.0)).unwrap();
        let asked = s.speaking_since();
        assert_eq!(s.voice_said(asked), None);
        s.engine_event(talk(false, 24.0)).unwrap();
        assert_eq!(s.voice_said(asked), None);
        s.engine_event(said(20.2, "We go ahead in January.")).unwrap();
        assert_eq!(s.voice_said(asked), Some("We go ahead in January."));
        // Somebody else talks by now: it is still the voice that was asked about.
        s.engine_event(talk(true, 25.0)).unwrap();
        assert_eq!(s.voice_said(asked), Some("We go ahead in January."));
        // The names it may have: the people of the meeting who have said nothing under their name.
        assert_eq!(s.names_now(), ["Kari", "Lina"]);
        s.name_voice("Kari", asked).unwrap();
        assert_eq!(s.names_now(), ["Lina"]);
    }

    #[test]
    fn a_name_typed_slowly_goes_to_the_voice_it_was_asked_about() {
        let (_t, d, v) = dirs();
        let mut s = Store::open(&d, &v).unwrap();
        s.start("x").unwrap();
        let talk = |on, at| EngineEvent::Talking { chan: Channel::System, on, at, speaker: String::new() };
        let said = |at, who: &str| EngineEvent::Segment { at, chan: Channel::System, speaker: who.into(), text: "something".into(), lang: String::new() };
        // Asked while the first is talking; by the time the name is typed, somebody else is.
        s.engine_event(talk(true, 20.0)).unwrap();
        let asked = s.speaking_since();
        assert_eq!(asked, Some(20.0));
        s.engine_event(talk(false, 24.0)).unwrap();
        s.engine_event(said(20.2, "Speaker 1")).unwrap();
        s.engine_event(talk(true, 25.0)).unwrap();
        assert!(s.name_voice("Kari", asked).unwrap());
        assert_eq!(s.meeting.segments[0].speaker, "Kari");
        s.engine_event(said(25.1, "Speaker 2")).unwrap();
        assert_eq!(s.meeting.segments[1].speaker, "Speaker 2", "nobody named this one");
        // Finished talking, but not written out yet: the name waits for the words.
        s.engine_event(talk(false, 26.0)).unwrap();
        s.engine_event(talk(true, 40.0)).unwrap();
        let asked = s.speaking_since();
        s.engine_event(talk(false, 42.0)).unwrap();
        assert_eq!((s.speaking(), s.speaking_since()), (Some((String::new(), false)), Some(40.0)), "still asked about until the words are here");
        assert!(!s.name_voice("Lina", asked).unwrap());
        assert_eq!(s.speaking(), Some(("Lina".into(), false)));
        s.engine_event(said(39.8, "Speaker 3")).unwrap();
        assert_eq!(s.meeting.segments[2].speaker, "Lina");
        assert_eq!(s.meeting.people, ["Kari", "Lina"]);
    }

    #[test]
    fn loading_a_note_copies_it_and_leaves_the_original_alone() {
        let (_t, d, v) = dirs();
        let note = v.join("agenda.md");
        fs::write(&note, "## Agenda\n- pricing\n").unwrap();
        let mut s = Store::open(&d, &v).unwrap();
        assert!(s.load_note(&note).is_err());
        s.start("x").unwrap();
        s.set_notes("mine").unwrap();
        let n = s.load_note(&note).unwrap();
        assert_eq!(n, "mine\n\n## Agenda\n- pricing\n");
        s.set_notes("changed").unwrap();
        assert_eq!(fs::read_to_string(&note).unwrap(), "## Agenda\n- pricing\n");
        assert_eq!(s.meeting.loaded_from, vec!["agenda.md"]);
    }
}
