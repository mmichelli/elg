//! The transcription engine: a helper process that listens, and prints what
//! was said as JSON lines (see `elg_core::EngineEvent`).
//!
//! It is the only part of the app that links model runtimes written in C++,
//! which is why it is a separate process: it is handed audio and returns
//! text, opens no network connection and writes no file.  Audio is held in
//! memory only until it has been transcribed.
//!
//!   microphone ──▶ voice detection ──▶ speech-to-text ──────────────▶ "Me"
//!   system audio ─▶ voice detection ──▶ speech-to-text ─▶ voiceprint ─▶ "Speaker N"
//!
//! Meetings in several languages: when a small Whisper model is installed,
//! each piece of speech is first checked for its language.  If you listed
//! your meeting languages, only those are considered.  Languages the main
//! speech model knows are transcribed by it; any other language goes to
//! Whisper.  Every line is reported with its language.
//!
//! Known voices: the voices the app keeps (`--voices FILE`) are loaded at the start, so people
//! you have named before are named again.  So are those of the meeting itself (`--meeting
//! FILE`): after a pause everybody has the name or the number they had.
//!
//! While somebody is still talking: with `--live`, or after "live on" on
//! standard input ("live off" ends it), the words so far are reported as
//! they are said (`saying`), for the app to show while the user is looking
//! at the transcript.  The turn is still transcribed as a whole when it
//! ends, and only that is the transcript (see live.rs).
//!
//! Usage:
//!   elg-engine --models DIR [--at SECONDS] [--mic NAME] [--system NAME|off]
//!                    [--languages en,de] [--model NAME] [--voices FILE] [--meeting FILE] [--one-remote-speaker] [--in-room]
//!                    [--no-echo-cancelling] [--noise-removal] [--live] [--threads N] [--provider cpu|coreml]
//!   elg-engine --models DIR --mic-wav a.wav --system-wav b.wav [--real-time]   (testing: played to the
//!                    end, then finished as after `stop`; a `stop` or the end of the input before that cuts it short)
//!   elg-engine --devices                                         (list inputs)
//!   elg-engine --sound-check [--mic NAME]                        (how loud the microphone is, until `stop`; no models needed)
//!   elg-engine --hear SECONDS [--mic NAME] [--system NAME|off]     (play back what comes in; no models needed)
//! With `--levels` the meeting's engine tells how loud the microphone is too.
mod capture;
mod clean;
mod langid;
mod later;
mod lean;
mod level;
mod live;
mod playback;
mod disk;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod heap;
mod keeper;
mod repeats;
mod sound;
mod speech;
mod still;
mod whose;
mod wording;

use elg_core::{voices::{Heard, VoiceBook}, Channel, EngineEvent};
use langid::reads_alike;
use sound::Sound;
use speech::{Piece, Recognizer, Vad, Voices};
use std::{collections::VecDeque, io::Write, path::{Path, PathBuf}, sync::mpsc, time::{Duration, Instant}};

/// How many threads a speech model works with.  With four a line came a tenth
/// of a second sooner in English, and two tenths in Norwegian, for a fifth to
/// a quarter more of the processor's time, as long as anybody talks.
const THREADS: i32 = 2;

/// Which speech models are installed.
#[derive(Clone, Copy)]
struct Have { main: bool, norwegian: bool, whisper: bool }

#[derive(Debug, Clone, Copy, PartialEq)]
enum Route { Main, Norwegian, Whisper }

/// The model that transcribes a turn in `lang` (empty: not known).  Norwegian
/// has a model of its own (NB-Whisper, trained by the National Library of
/// Norway); the main model takes its 25 languages; a general Whisper the rest.
/// Without the right one, any model there is does what it can.
fn route(lang: &str, have: Have) -> Option<Route> {
    let wanted = if have.norwegian && is_norwegian(lang) { Route::Norwegian }
        else if lang.is_empty() || MAIN_MODEL_LANGUAGES.contains(&lang) { Route::Main }
        else { Route::Whisper };
    let there = |r: Route| match r { Route::Main => have.main, Route::Norwegian => have.norwegian, Route::Whisper => have.whisper };
    [wanted, Route::Main, Route::Whisper].into_iter().find(|&r| there(r))
}

/// The models to give a turn in `lang` to, in order: the one for it first,
/// then the general ones, the widest first.  A model now and then returns
/// nothing for a clear sentence, and a line that reads roughly is worth more
/// than a line that is not there.
fn routes(lang: &str, have: Have) -> Vec<Route> {
    let there = |r: Route| match r { Route::Main => have.main, Route::Norwegian => have.norwegian, Route::Whisper => have.whisper };
    let mut all: Vec<Route> = route(lang, have).into_iter().collect();
    for r in [Route::Whisper, Route::Main] { if there(r) && !all.contains(&r) { all.push(r) } }
    all
}

/// The model a meeting in `languages` (the first is the one mostly spoken;
/// none listed means any) loads before anyone has spoken.
fn opens_with(languages: &[String], have: Have) -> Option<Route> { route(languages.first().map_or("", String::as_str), have) }

/// Whether the model `n`th in line for a turn reads it, the ones before it
/// having made nothing of it.  Two seconds and more of speech (`long`) are
/// worth a second model; a shorter piece that comes out empty was a cough or
/// a click.  A third reads it only when it is `loaded` already: what two
/// models heard nothing in is seldom speech, and not worth the memory.
fn tried(n: usize, long: bool, loaded: bool) -> bool { n == 0 || long && (n == 1 || loaded) }

/// Whether the main model's words can tell a meeting's languages apart
/// (`wording`): it may be in Norwegian and in a language the main model
/// knows that does not read as Norwegian does, and both models are on this
/// computer.
fn words_tell(languages: &[String], have: Have) -> bool {
    let both = languages.iter().any(|l| is_norwegian(l)) && languages.iter().any(|l| MAIN_MODEL_LANGUAGES.contains(&l.as_str()) && !reads_alike(l));
    have.main && have.norwegian && (languages.is_empty() || both)
}

/// A turn under this many seconds is too little to tell its language by.
const TELLS: f32 = 1.0;

/// Whether the model `n`th in line for a turn of `seconds` is needed by it, and
/// so stays in memory the longer (`LET_GO`).  One that stands in for another is
/// not.  Nor, in a meeting that may be in several languages, is one that was
/// given a turn too short to tell which: a "yes" at the start of an English
/// meeting would keep the Norwegian model for ten minutes.
fn needed_by(n: usize, seconds: f32, languages: &[String]) -> bool { n == 0 && (languages.len() == 1 || seconds >= TELLS) }

fn is_norwegian(lang: &str) -> bool { matches!(lang, "no" | "nn") }

/// A meeting in Norwegian and English and nothing else: what the welcome
/// page sets up for a computer in Norway.
fn norwegian_and_english(languages: &[String]) -> bool {
    languages.len() == 2 && languages.iter().any(|l| is_norwegian(l)) && languages.iter().any(|l| l == "en")
}

/// Whether the main model reads a turn of `seconds` first, in a meeting whose
/// words tell.  It does when the speaker's language (`taken`) is one it knows.
/// Otherwise the turn's `sound` says.  While the model is in memory (`loaded`)
/// it reads the turn, as its words are the better judge, unless the turn
/// surely sounds like its speaker's language.  A meeting that has been
/// Norwegian so far does not load it for less than a doubt (`langid::doubts`).
fn asks_main(taken: &str, have: Have, loaded: bool, seconds: f32, sound: impl FnOnce() -> Option<langid::Guess>) -> bool {
    if route(taken, have) == Some(Route::Main) { return true }
    let guess = sound();
    if loaded { !langid::sounds_like(taken, guess.as_ref()) } else { langid::doubts(taken, guess.as_ref(), seconds) }
}

/// The language of a turn the main model has read: its words say whether it
/// was Norwegian or English (`reading`; between those two alone its sound
/// may say so in their place, `by_sound`), and a turn of which neither says
/// leaves its speaker the language they were in (`taken`).  Where the
/// meeting has languages that words cannot tell apart, the detector is asked
/// (`sound`, given the languages to choose among; none for the meeting's
/// own); it is not believed when it alone makes Norwegian of a turn the main
/// model has read otherwise.
fn told(taken: &str, reading: Option<wording::Reads>, languages: &[String], sound: impl FnOnce(&[String]) -> String) -> String {
    use wording::Reads::{English, Scandinavian};
    let english = languages.is_empty() || languages.iter().any(|l| l == "en");
    match reading {
        Some(English) if english => "en".into(),
        Some(Scandinavian) => {
            let alike: Vec<String> = if languages.is_empty() { ["no", "da", "sv"].map(String::from).to_vec() }
                else { languages.iter().filter(|l| reads_alike(l)).cloned().collect() };
            // Where more than one of them may be spoken, the sound says which.
            match alike.as_slice() { [only] => only.clone(), _ => sound(&alike) }
        }
        _ if norwegian_and_english(languages) => taken.into(),
        _ => {
            let heard = sound(&[]);
            if is_norwegian(&heard) && !is_norwegian(taken) { taken.into() } else { heard }
        }
    }
}

/// What the main model has `written` of a turn already, when `r` is its own
/// place in line: it is not asked a second time.
fn already(written: &mut Option<String>, r: Route) -> Option<String> { written.take_if(|_| r == Route::Main) }

/// How much talk a model stays in memory for without being needed: ten
/// minutes, and one minute when it was loaded on a guess that came to nothing,
/// or for a turn that another model made nothing of.
const LET_GO: later::Stays = later::Stays { needed: 600.0, tried: 60.0 };

/// What the sound of a turn of `seconds` says where its words say nothing,
/// in a meeting in Norwegian and English.  The detector knows Norwegian
/// when it hears it and little else, so a Norwegian speaker's turn that
/// does not sound Norwegian is English (`langid::sounds_other`), and an
/// English speaker's is Norwegian only when it surely sounds Scandinavian.
fn by_sound(taken: &str, languages: &[String], seconds: f32, sound: impl FnOnce() -> Option<langid::Guess>) -> Option<wording::Reads> {
    use wording::Reads::{English, Scandinavian};
    if !norwegian_and_english(languages) { return None }
    let guess = sound();
    if is_norwegian(taken) { langid::sounds_other(taken, guess.as_ref(), seconds).then_some(English) }
    else { langid::sounds_scandinavian(guess.as_ref()).then_some(Scandinavian) }
}

/// Whether the words of a turn are shown while it is being said: its
/// language (`taken`, what the speaker is taken to speak) and what the
/// detector `heard` in its first seconds are both for the model that reads pieces.
fn said_live(taken: &str, heard: Option<&str>, have: Have) -> bool {
    let main = |lang: &str| route(lang, have) == Some(Route::Main);
    main(taken) && heard.is_none_or(main)
}

const MAIN_MODEL_LANGUAGES: &[&str] = &["bg", "hr", "cs", "da", "nl", "en", "et", "fi", "fr", "de", "el", "hu", "it", "lv", "lt", "mt",
    "pl", "pt", "ro", "sk", "sl", "es", "sv", "ru", "uk"];

pub const RATE: u32 = 16_000;
const WINDOW: usize = 512;

/// What reaches the engine while it runs.
pub enum Input {
    /// Sound from a channel, and when it was heard.
    Heard { chan: Channel, sound: Sound, at: Instant },
    /// The user is looking at the transcript, or no longer is.
    Live(bool),
    /// Stop listening and finish what was heard.
    Stop,
}

impl Input {
    pub fn heard(chan: Channel, samples: &[f32]) -> Input { Input::Heard { chan, sound: Sound::new(samples), at: Instant::now() } }

    /// What a line on standard input asks for.
    fn asked(line: &str) -> Option<Input> {
        match line.trim() {
            "stop" => Some(Input::Stop),
            "live on" => Some(Input::Live(true)),
            "live off" => Some(Input::Live(false)),
            _ => None,
        }
    }
}

/// Sound that waited longer than this to be looked at: the computer is behind,
/// and words are not read as they are said until it has caught up.
const BEHIND: Duration = Duration::from_millis(750);

fn arg(name: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1)).cloned()
}

fn emit(ev: &EngineEvent) {
    let mut out = std::io::stdout();
    if writeln!(out, "{}", serde_json::to_string(ev).expect("event serialises")).and_then(|_| out.flush()).is_err() {
        std::process::exit(0); // the app has gone away
    }
}

/// How often the app is told how much is left once the listening has stopped.
const STILL_THERE: Duration = Duration::from_secs(5);

/// Sound from a side that has been away this long: it was silent.  A device
/// that is changed gives none for a moment, and Windows gives none at all while nothing plays.
const AWAY: Duration = Duration::from_secs(1);
/// Of such a silence this much is listened to, enough to end a turn; the rest is only counted.
const SILENCE: Duration = Duration::from_secs(2);

/// What to make of a side that gave no sound for `quiet`: how much silence to
/// listen to in its place, and how much time to count on top.  Nothing for the
/// usual moment between two blocks.
fn silence(quiet: Duration) -> Option<(Duration, Duration)> {
    (quiet > AWAY).then(|| (quiet.min(SILENCE), quiet.saturating_sub(SILENCE)))
}

struct Lane {
    /// When sound last came, and the time that passed without any, in seconds, that `fed` does not count.
    last: Instant, missed: f32,
    vad: Vad, pending: Vec<f32>, fed: usize, talking: bool,
    /// What was heard last: the turn in progress, or the moment before one.
    tape: live::Tape,
    /// The turn somebody is in the middle of.
    turn: Option<live::Turn>,
    said: String, tries: u8,
    /// Sound there was no room for that the transcript does not mention yet.
    lost: usize,
    /// For how long this side has given no sound at all.
    still: still::Still,
}

/// What stands in the transcript for sound that was let go because the computer was too far behind.
fn not_transcribed(samples: usize) -> String {
    let minutes = (samples as f32 / RATE as f32 / 60.0).ceil();
    format!("[About {minutes:.0} min not transcribed: this computer couldn't keep up]")
}

impl Lane {
    fn new(models: &Path, last: Instant) -> Result<Self, String> {
        Ok(Lane { last, missed: 0.0, vad: Vad::new(&models.join("silero_vad.onnx"), RATE, WINDOW)?, pending: vec![], fed: 0, talking: false, tape: live::Tape::default(), turn: None, said: String::new(), tries: 0, lost: 0, still: still::Still::default() })
    }
    /// Say in the transcript that sound was let go, once it is over.
    /// Both sides lose the same stretch: it is `told` once.
    fn tell_lost(&mut self, chan: Channel, offset: f32, told: &mut Option<f32>) {
        let lost = std::mem::take(&mut self.lost);
        if lost == 0 { return }
        let at = offset + self.missed + self.fed.saturating_sub(lost) as f32 / RATE as f32;
        if told.replace(at).is_some_and(|before| (at - before).abs() < 5.0) { return }
        emit(&EngineEvent::Heard { chan });
        emit(&EngineEvent::Segment { at, chan, speaker: String::new(), text: not_transcribed(lost), lang: String::new() });
    }
    /// Where in the meeting this side is, in seconds: `offset` is where the engine began.
    fn at(&self, offset: f32) -> f32 { offset + self.missed + self.fed as f32 / RATE as f32 }

    /// Tell the app when this side gives no sound at all, and when it gives sound again
    /// (`still`).  `told` is what the count said of the `samples` that are next: of
    /// silence, with the moment it began; of sound, with the moment it is back.
    fn tell_still(&self, chan: Channel, offset: f32, samples: usize, told: Option<bool>) {
        let Some(on) = told else { return };
        let next = self.at(offset);
        let at = if on { (next + samples as f32 / RATE as f32 - self.still.secs()).max(offset) } else { next };
        emit(&EngineEvent::Silent { chan, on, at });
    }

    /// Somebody begins, or goes on past the longest turn: who it is, is a new question.
    fn asks_who(&mut self) {
        self.said.clear();
        self.tries = 0;
    }

    fn feed(&mut self, samples: &[f32]) {
        self.tape.push(samples);
        // A turn is kept until it has been written; between turns, the moment before the next one.
        self.tape.forget_before(self.turn.as_ref().map_or(self.fed.saturating_sub(live::LEAD), |turn| turn.from));
        self.pending.extend_from_slice(samples);
        self.fed += samples.len();
        let whole = self.pending.len() / WINDOW * WINDOW;
        for chunk in self.pending[..whole].chunks(WINDOW) { self.vad.accept_waveform(chunk) }
        self.pending.drain(..whole);
    }
}

/// A transcription service the user chose in place of the models on this
/// computer: OpenAI's, or one with the same protocol.  Each piece of speech
/// goes to it as it is said, through the system's `curl`; the sound is
/// handed over on standard input and is never written to disk.
struct Service { address: String, model: String, auth: Option<String>, down: Down }

/// How long a service that did not answer is left alone.
const LEFT_ALONE: Duration = Duration::from_secs(30);

/// Since when the service has not answered.  Meanwhile the models on this computer take
/// over, and it is asked again now and then: each try costs seconds the transcript runs behind.
#[derive(Default)]
struct Down { since: Option<Instant>, said: bool }
impl Down {
    fn asks(&self, now: Instant) -> bool { self.since.is_none_or(|t| now.duration_since(t) >= LEFT_ALONE) }
    /// It failed.  True the first time in a meeting: the user is told once.
    fn failed(&mut self, now: Instant) -> bool { self.since = Some(now); !std::mem::replace(&mut self.said, true) }
    fn answered(&mut self) { self.since = None }
}

impl Service {
    fn ask(&self, wav: &[u8], lang: &str) -> Result<String, String> {
        use std::{io::Write, process::{Command, Stdio}};
        let mut c = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
        c.args(["-sS", "--fail-with-body", "--connect-timeout", "5", "--max-time", "30", "--proto", "=https,http", "-F", "file=@-;filename=speech.wav;type=audio/wav",
            "--form-string", &format!("model={}", self.model), "--form-string", "response_format=json"]);
        if !lang.is_empty() { c.args(["--form-string", &format!("language={lang}")]); }
        // The key is in a file that curl reads the header from, so it is not on the command line.
        if let Some(auth) = &self.auth { c.args(["-H", &format!("@{auth}")]); }
        let mut child = c.arg(&self.address).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| not_started(&e))?;
        let mut stdin = child.stdin.take().ok_or("curl: no input")?;
        let sound = wav.to_vec();
        let feed = std::thread::spawn(move || { let _ = stdin.write_all(&sound); });
        let out = child.wait_with_output().map_err(|e| format!("curl: {e}"))?;
        let _ = feed.join();
        let said: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_default();
        if let Some(e) = said.get("error") { return Err(e["message"].as_str().or(e.as_str()).unwrap_or("the service reported an error").to_string()) }
        if !out.status.success() { return Err(String::from_utf8_lossy(&out.stderr).trim().trim_start_matches("curl: ").to_string()) }
        said["text"].as_str().map(|t| speech::said(t.trim()).to_string()).ok_or_else(|| "the service's answer had no text".into())
    }

    /// The text of a piece of speech.  With no models here to take over there is one more try,
    /// and speech that still cannot be sent is marked in the transcript rather than lost without a word.
    fn transcribe(&self, samples: &[f32], lang: &str) -> String {
        let wav = wav(samples);
        self.ask(&wav, lang).or_else(|_| self.ask(&wav, lang)).unwrap_or_else(|why| {
            eprintln!("elg-engine: transcription service: {why}");
            format!("[{:.0} s of speech not transcribed: {why}]", samples.len() as f32 / RATE as f32)
        })
    }
}

/// Why the speech was not sent, when `curl` would not start: a computer
/// that has none is said to, in words the app knows how to help with.
fn not_started(e: &std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::NotFound { elg_core::engine::NO_CURL.into() } else { format!("curl: {e}") }
}

/// Sound as a WAV file in memory: one channel, 16 bits.
fn wav(samples: &[f32]) -> Vec<u8> {
    let bytes = samples.len() as u32 * 2;
    let mut w = Vec::with_capacity(44 + bytes as usize);
    w.extend_from_slice(b"RIFF"); w.extend_from_slice(&(36 + bytes).to_le_bytes()); w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes()); w.extend_from_slice(&1u16.to_le_bytes()); w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&RATE.to_le_bytes()); w.extend_from_slice(&(RATE * 2).to_le_bytes()); w.extend_from_slice(&2u16.to_le_bytes()); w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data"); w.extend_from_slice(&bytes.to_le_bytes());
    for s in samples { w.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()) }
    w
}

struct Engine {
    /// Set when a service transcribes in place of the models below.
    service: Option<Service>,
    /// The main model.  With a service it loads only when that does not answer.
    asr: later::Later<Recognizer>,
    /// For languages the main model does not know (or when it is not installed).
    whisper: later::Later<Recognizer>,
    norwegian: later::Later<Recognizer>,
    /// Works out which language a piece of speech is in.
    /// Which language is spoken: the VoxLingua107 detector, when installed.
    lang_id: Option<langid::Detector>,
    /// The meeting languages the user listed; empty means any.
    languages: Vec<String>,
    last_lang: [String; 2],
    split_speakers: bool,
    /// Everyone is in the room: the microphone's voices are told apart too.
    in_room: bool,
    voices: Voices,
    known: whose::Known,
    /// Who spoke last on each side (microphone, system), for pieces that say nothing of a voice.
    last: [Option<String>; 2],
    /// Recent system-audio lines, to spot the far side echoing into the microphone.
    heard: VecDeque<(f32, String)>,
    offset: f32,
    started: Instant,
    live: bool,
    /// The user is looking at the transcript: words are reported as they are said.
    watched: bool,
}

/// Where a channel's own things are kept: the microphone first.
fn side(chan: Channel) -> usize { if chan == Channel::Mic { 0 } else { 1 } }

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

/// True when most of `mic`'s words were just said on the system channel:
/// the loudspeaker leaking into the microphone, not the user talking.
fn is_echo(mic: &str, at: f32, heard: &VecDeque<(f32, String)>) -> bool {
    let m = words(mic);
    if m.len() < 3 { return false }
    heard.iter().filter(|(t, _)| (t - at).abs() < 6.0).any(|(_, text)| {
        let sys = words(text);
        m.iter().filter(|w| sys.contains(w)).count() as f32 / m.len() as f32 > 0.7
    })
}

/// A finished turn.  The speech is what the detector found, and says whose voice it is, in
/// which language, and for how long; the sound it is written from has a little more around it.
#[derive(Clone, Copy)]
struct Spoken<'a> { speech: &'a [f32], sound: &'a [f32] }

/// Whether a text is in the letters of one of the meeting's languages.  In a meeting that may
/// be in any language, every text is.
fn in_its_letters(languages: &[String], text: &str) -> bool {
    languages.is_empty() || languages.iter().any(|l| wording::in_its_alphabet(l, text))
}

impl Engine {
    /// Transcribe a finished piece of speech from its `sound` (`live::Tape::turn`) and report it.
    /// Where it starts and `fed` are places in the sound of that side, of which `missed` seconds were not heard.
    fn segment(&mut self, chan: Channel, piece: Piece, sound: &[f32], (fed, missed): (usize, f32)) {
        let Piece { start, samples } = piece;
        let talk = samples.len() as f32 / RATE as f32;
        let turn = Spoken { speech: &samples, sound };
        let (text, lang) = if self.service.is_none() && words_tell(&self.languages, self.have()) { self.by_words(chan, turn) } else {
            let lang = self.language(chan, &samples);
            (self.by_service(sound, &lang).unwrap_or_else(|| self.by_models(turn, &lang, None)), lang)
        };
        if langid::explains() { eprintln!("elg-engine: languages: turn of {talk:.1} s at {:.1} on {chan:?} taken as {lang:?}", start as f32 / RATE as f32) }
        for model in [&mut self.asr, &mut self.norwegian, &mut self.whisper] { model.rest(talk, LET_GO) }
        if text.is_empty() { return emit(&EngineEvent::Nothing { chan }) }
        let at = self.offset + missed + start as f32 / RATE as f32;
        let speaker = match chan {
            Channel::Mic => {
                if is_echo(&text, at, &self.heard) { return emit(&EngineEvent::Nothing { chan }) }
                // An empty name is the person at this computer.
                if self.in_room { self.who(chan, &samples) } else { String::new() }
            }
            Channel::System => {
                self.heard.push_back((at, text.clone()));
                if self.heard.len() > 12 { self.heard.pop_front(); }
                self.who(chan, &samples)
            }
        };
        let end = (start + samples.len()) as f32 / RATE as f32;
        emit(&EngineEvent::Segment { at, chan, speaker, text, lang });
        let until = keeper::STOPPED.get().copied().unwrap_or_else(Instant::now);
        let behind = if self.live { until.saturating_duration_since(self.started).as_secs_f32() - missed - end } else { fed as f32 / RATE as f32 - end };
        emit(&EngineEvent::Lag { seconds: behind.max(0.0) });
    }

    /// What there is to transcribe with on this computer.
    fn have(&self) -> Have { Have { main: self.asr.installed(), norwegian: self.norwegian.installed(), whisper: self.whisper.installed() } }

    /// What the service made of a piece of speech; `None` when the models here are to read it:
    /// no service was chosen, or it does not answer and they are installed.
    fn by_service(&mut self, samples: &[f32], lang: &str) -> Option<String> {
        let here = !routes(lang, self.have()).is_empty();
        let service = self.service.as_mut()?;
        if !here { return Some(service.transcribe(samples, lang)) }
        let now = Instant::now();
        if !service.down.asks(now) { return None }
        match service.ask(&wav(samples), lang) {
            Ok(text) => { service.down.answered(); Some(text) }
            Err(why) => {
                eprintln!("elg-engine: transcription service: {why}; transcribing here");
                if service.down.failed(Instant::now()) { emit(&EngineEvent::FellBack { why }) }
                None
            }
        }
    }

    /// The model a route leads to.
    fn model(&mut self, r: Route) -> &mut later::Later<Recognizer> {
        match r { Route::Main => &mut self.asr, Route::Norwegian => &mut self.norwegian, Route::Whisper => &mut self.whisper }
    }

    /// What the models on this computer made of a piece of speech in `lang`.
    /// What the main model has `written` of it already is not written again.
    fn by_models(&mut self, turn: Spoken, lang: &str, mut written: Option<String>) -> String {
        let seconds = turn.speech.len() as f32 / RATE as f32;
        for (n, r) in routes(lang, self.have()).into_iter().enumerate() {
            let own = needed_by(n, seconds, &self.languages);
            let model = self.model(r);
            if !tried(n, seconds >= 2.0, model.loaded()) { continue }
            let text = match already(&mut written, r) {
                Some(text) => { if own && !text.is_empty() { model.needed() } text }
                None => model.ask(own).map(|m| m.transcribe(RATE, turn.sound)).unwrap_or_default(),
            };
            if text.is_empty() || !in_its_letters(&self.languages, &text) { continue }
            if n > 0 { eprintln!("elg-engine: {r:?} read a turn the first model made nothing of") }
            return text;
        }
        String::new()
    }

    /// The words and the language of a turn on `chan`, in a meeting whose
    /// words tell its languages apart (`words_tell`).  The main model reads
    /// the turn first, where `asks_main` says so, and what it wrote says
    /// whether the Norwegian model is to write it instead (`told`).  Where
    /// its words say nothing, its sound may (`by_sound`).
    fn by_words(&mut self, chan: Channel, turn: Spoken) -> (String, String) {
        let taken = self.expected_language(chan).to_string();
        let seconds = turn.speech.len() as f32 / RATE as f32;
        let (have, loaded) = (self.have(), self.asr.loaded());
        let mut sound = None;
        let written = asks_main(&taken, have, loaded, seconds, || self.sound(turn.speech, &mut sound).cloned())
            .then(|| self.asr.consult().map(|m| m.transcribe(RATE, turn.sound)).unwrap_or_default());
        let languages = self.languages.clone();
        let words = written.as_deref().and_then(|text| wording::reads(text, norwegian_and_english(&languages)));
        let reading = words.or_else(|| by_sound(&taken, &languages, seconds, || self.sound(turn.speech, &mut sound).cloned()));
        let lang = told(&taken, reading, &languages, |among| self.sounds(chan, turn.speech, among));
        if langid::explains() {
            let sounds = match reading { Some(by) if words.is_none() => format!("; it sounds {by:?}"), _ => String::new() };
            eprintln!("elg-engine: languages: the main model wrote {:?}, which reads as {words:?}{sounds}", written.as_deref().unwrap_or("nothing: not asked"));
        }
        self.last_lang[side(chan)] = lang.clone();
        (self.by_models(turn, &lang, written), lang)
    }

    /// What the sound of a turn on `chan` says of its language: among the
    /// meeting's languages, or `among` the few its words have left open.
    fn sounds(&mut self, chan: Channel, samples: &[f32], among: &[String]) -> String {
        if among.is_empty() { return self.heard(chan, samples).0 }
        let last = &self.last_lang[side(chan)];
        let last = if among.contains(last) { last.clone() } else { String::new() };
        let guess = self.lang_id.as_mut().and_then(|d| d.guess(samples, among));
        langid::among(&last, guess, samples.len() as f32 / RATE as f32).unwrap_or_else(|| among[0].clone())
    }

    /// What the detector makes of a turn's sound, between the meeting's
    /// languages.  It is asked once a turn at most, the answer kept in
    /// `asked`, and not at all of a turn too short to tell (`TELLS`).
    fn sound<'a>(&mut self, samples: &[f32], asked: &'a mut Option<Option<langid::Guess>>) -> Option<&'a langid::Guess> {
        let enough = samples.len() as f32 / RATE as f32 >= TELLS;
        asked.get_or_insert_with(|| self.lang_id.as_mut().filter(|_| enough).and_then(|d| d.guess(samples, &self.languages))).as_ref()
    }

    /// Which language is this turn in?  Remembered as what that side speaks.
    fn language(&mut self, chan: Channel, samples: &[f32]) -> String {
        let (lang, _) = self.heard(chan, samples);
        self.last_lang[side(chan)] = lang.clone();
        lang
    }

    /// The language the speech on `chan` is taken to be in, and what the
    /// detector made of it.  One listed language needs no detection.  With
    /// several, a speaker goes on in the language they spoke last until the
    /// detector is sure of another (`langid::settle`).
    fn heard(&mut self, chan: Channel, speech: &[f32]) -> (String, Option<String>) {
        if self.languages.len() == 1 { return (self.languages[0].clone(), None) }
        let last = &self.last_lang[side(chan)];
        let first = self.languages.first().map_or("", String::as_str);
        let Some(lang_id) = &mut self.lang_id else { return (first.to_string(), None) };
        // Too little to tell: the speaker keeps their language.
        let seconds = speech.len() as f32 / RATE as f32;
        let short = seconds < TELLS && !last.is_empty();
        let guess = if short { None } else { lang_id.guess(speech, &self.languages) };
        let heard = guess.as_ref().map(|g| g.lang.clone());
        (langid::settle(last, first, guess, seconds), heard)
    }

    /// The language a turn on `chan` is expected to be in before it has been
    /// heard out: the one that side spoke last, or the meeting's first.
    fn expected_language(&self, chan: Channel) -> &str {
        let last = &self.last_lang[side(chan)];
        if self.languages.len() != 1 && !last.is_empty() { last } else { self.languages.first().map_or("", String::as_str) }
    }

    /// Whether the words of a turn on `chan` can be reported while it is
    /// being said: by the main model on this computer, which reads a few
    /// seconds well.  A Whisper wants the whole turn, and a service is not
    /// sent the same speech twice.
    fn can_say(&self, chan: Channel) -> bool {
        let have = self.have();
        self.service.is_none() && route(self.expected_language(chan), have) == Some(Route::Main)
    }

    /// Whether a turn's language has to be heard before its words can be
    /// shown as it goes: in a meeting held in several languages, told apart.
    fn hears_first(&self) -> bool { self.languages.len() != 1 && self.lang_id.is_some() && self.service.is_none() }

    /// Whether the turn that starts with `speech` is in a language the model
    /// that reads pieces knows.  Asked once a turn, about two seconds in.
    fn reads_live(&mut self, chan: Channel, speech: &[f32]) -> bool {
        let (taken, heard) = self.heard(chan, speech);
        said_live(&taken, heard.as_deref(), self.have())
    }

    /// The words of a piece of a turn still in progress, to show until the
    /// turn is over.  Nothing when they are not fit to show: the call heard
    /// again through the microphone, or words in the wrong alphabet.
    fn say(&mut self, chan: Channel, at: f32, piece: &[f32]) -> Option<String> {
        let words = self.asr.get()?.transcribe(RATE, piece);
        let fit = wording::in_its_alphabet(self.expected_language(chan), &words) && !(chan == Channel::Mic && is_echo(&words, at, &self.heard));
        fit.then_some(words)
    }

    /// A quick look at who is talking, from the first second or two of speech, to show until
    /// the turn is over.  Only voices already known are found.
    fn peek(&self, samples: &[f32]) -> Option<String> {
        if !self.split_speakers { return None }
        self.known.near(&self.voices.signature(RATE, samples)?).map(str::to_string)
    }

    /// Whose a finished turn is, by all of it: the first seconds of a turn say much less of a
    /// voice than the whole.  The app is told of a voice it can keep once the user names it.
    fn who(&mut self, chan: Channel, samples: &[f32]) -> String {
        let side = side(chan);
        // Before anyone else is told apart, the microphone is the user; the call is Speaker 1.
        let nobody = if side == 0 { String::new() } else { "Speaker 1".to_string() };
        if !self.split_speakers { return nobody }
        let turn = self.voices.signature(RATE, samples).and_then(|print| self.known.whose(&print, samples.len() as f32 / RATE as f32));
        let name = turn.map(|whose::Turn { name, news }| {
            if let Some(signature) = news { emit(&EngineEvent::Voice { speaker: name.clone(), signature }) }
            name
        });
        let name = name.or_else(|| self.last[side].clone()).unwrap_or(nobody);
        self.last[side] = Some(name.clone());
        name
    }
}

/// Sound as it is listened to: the microphone without the echo of the call.
fn cleaned(cleaner: &mut Option<clean::Cleaner>, chan: Channel, samples: Vec<f32>) -> Vec<f32> {
    match (cleaner, chan) {
        (Some(c), Channel::System) => { c.played(&samples); samples }
        (Some(c), Channel::Mic) => c.microphone(&samples),
        (None, _) => samples,
    }
}

/// Each piece of speech is announced, then answered by a segment or by nothing (spec: Capture, Transcribe, Hush).
fn drain(lane: &mut Lane, chan: Channel, engine: &mut Engine) -> usize {
    let mut pieces = 0;
    while let Some(piece) = lane.vad.next() {
        emit(&EngineEvent::Heard { chan });
        // Somebody who goes on after a piece this long is in a new turn, from where it ended.
        let (end, first) = (piece.start + piece.samples.len(), engine.hears_first());
        let shown = engine.watched && (first || engine.can_say(chan));
        lane.turn = lane.talking.then(|| live::Turn::new(end, 0, shown).settled(!first));
        if lane.talking { lane.asks_who() }
        let sound = lane.tape.turn(piece.start, end);
        engine.segment(chan, piece, &sound, (lane.fed, lane.missed));
        pieces += 1;
    }
    pieces
}

/// Listen to what came from one side, `heard` then: say who starts and stops
/// talking, the words on their way while they are looked at, and each piece of speech that ended.
fn hear(lane: &mut Lane, chan: Channel, samples: &[f32], heard: Instant, engine: &mut Engine) {
    lane.feed(samples);
    // Tell the app the moment somebody starts or stops talking, and who it
    // is as soon as the voice is recognised, so a name can be put to them.
    let now = lane.vad.is_speech();
    let at = engine.offset + lane.missed + lane.fed as f32 / RATE as f32;
    if now != lane.talking {
        lane.talking = now;
        if now {
            lane.asks_who();
            let first = engine.hears_first();
            let shown = engine.watched && (first || engine.can_say(chan));
            lane.turn = Some(live::Turn::new(lane.fed - samples.len(), live::LEAD, shown).settled(!first));
        }
        emit(&EngineEvent::Talking { chan, on: now, at, speaker: String::new() });
    }
    if let Some(turn) = lane.turn.as_mut().filter(|_| now) {
        if (chan == Channel::System || engine.in_room) && lane.said.is_empty() {
            // Try at 1.5 s of speech, then at 2.5 and 3.5 s; after that it is a new voice.
            let speech = lane.tape.between(turn.noticed, lane.tape.end());
            if speech.len() >= RATE as usize * (3 + 2 * lane.tries as usize) / 2 {
                lane.tries += 1;
                match engine.peek(speech) {
                    Some(name) => { lane.said = name.clone(); emit(&EngineEvent::Talking { chan, on: true, at, speaker: name }) }
                    None if lane.tries >= 3 => lane.said = "?".into(),
                    None => {}
                }
            }
        }
        // The words so far, while the user is looking.  Never at the cost of the
        // transcript: while the computer is behind, sound waits to be read until it has caught up.
        turn.shown &= engine.watched;
        let behind = engine.live && heard.elapsed() > BEHIND;
        if turn.shown && !turn.settled && !behind {
            let speech = lane.tape.between(turn.noticed, lane.tape.end());
            if speech.len() >= 2 * RATE as usize { turn.settled = true; turn.shown = engine.reads_live(chan, speech); }
        }
        if turn.shown && turn.settled && !behind {
            if let Some(piece) = turn.piece(&lane.tape) {
                let began = engine.offset + lane.missed + turn.noticed as f32 / RATE as f32;
                if let Some(words) = engine.say(chan, began, piece) {
                    turn.add(&words);
                    let speaker = if lane.said == "?" { String::new() } else { lane.said.clone() };
                    emit(&EngineEvent::Saying { chan, at: began, speaker, text: turn.words.clone() });
                }
            }
        }
    }
    let pieces = drain(lane, chan, engine);
    // Speech that ended without becoming a piece leaves no words behind.
    if !now && pieces == 0 && lane.turn.take().is_some_and(|turn| !turn.words.is_empty()) {
        emit(&EngineEvent::Saying { chan, at, speaker: String::new(), text: String::new() });
    }
    if !now { lane.turn = None }
}

fn main() {
    if std::env::args().any(|a| a == "--devices") { capture::list(); return }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    heap::start_again();
    let result = run();
    speech::calm_cpu_done(&std::env::temp_dir());
    if let Err(e) = result { eprintln!("elg-engine: {e}"); std::process::exit(1) }
}

fn run() -> Result<(), String> {
    let given = |name: &str| std::env::args().any(|a| a == name);
    if let Some(seconds) = arg(elg_core::engine::HEAR) {
        let seconds = seconds.parse().ok().filter(|s| (1..=60).contains(s)).ok_or("say for how many seconds, from 1 to 60")?;
        return playback::hear(Duration::from_secs(seconds), arg("--mic"), arg("--system"))
    }
    let only_levels = given(elg_core::engine::SOUND_CHECK);
    // Listen first: the models take a few seconds to load, and what is said
    // meanwhile waits in memory instead of being missed.
    let (tx, rx) = mpsc::channel::<Input>();
    // "stop" on standard input (or the app going away) ends the listening; what was
    // heard is still finished.  "live on" and "live off" say whether the transcript is looked at.
    let asked = tx.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            match Input::asked(&line) {
                Some(Input::Stop) => break,
                Some(input) => if asked.send(input).is_err() { return },
                None => {}
            }
        }
        let _ = asked.send(Input::Stop);
    });
    if only_levels {
        let _listening = capture::start(tx, arg("--mic"), Some("off".into()))?;
        let mut meter = level::Meter::default();
        for input in rx {
            match input { Input::Heard { sound, .. } => meter.hear(&sound.samples(), |level| emit(&EngineEvent::Level { level })), Input::Live(_) => {}, Input::Stop => break }
        }
        return Ok(())
    }
    let models = arg("--models").or_else(|| std::env::var("ELG_MODELS").ok()).ok_or("say where the models are with --models DIR")?;
    let models = Path::new(&models);
    let waiting = elg_core::engine::waiting_dir(&elg_core::admin::data_dir());
    elg_core::engine::clear_waiting(&waiting);
    let heard = keeper::keep(rx, disk::Disk::at(waiting), &sound::WAITING, sound::SOON);
    let tx = if given(elg_core::engine::LEVELS) { level::tap(tx) } else { tx };
    let files = (arg("--mic-wav"), arg("--system-wav"));
    let live = files.0.is_none() && files.1.is_none();
    // --real-time: recordings are played as if heard live, so how far behind
    // the transcript runs is measured as it would be in a meeting.
    let paced = std::env::args().any(|a| a == "--real-time");
    let listening = if live { Some(capture::start(tx, arg("--mic"), arg("--system"))?) } else { capture::play_files(tx, files.0, files.1, paced)?; None };
    let started = Instant::now();
    let wanted = arg("--model").unwrap_or_default().to_lowercase();
    let mut folders: Vec<PathBuf> = std::fs::read_dir(models).map_err(|e| format!("{}: {e}", models.display()))?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    // The folder the user asked for comes first.
    folders.sort_by_key(|p| (wanted.is_empty() || !p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains(&wanted)), p.clone()));
    let threads = arg("--threads").and_then(|n| n.parse().ok()).filter(|&n| n > 0).unwrap_or(THREADS);
    // To try on a Mac: --provider coreml, or with settings of one's own, --provider coreml:ModelFormat=NeuralNetwork,MLComputeUnits=CPUAndGPU.
    // The processor is the default on a Mac too.  Measured on GitHub's virtual M1 (the "Mac benchmark" workflow), three
    // minutes of speech: the processor is 1.0 s behind on a quarter of a core and 1.5 GB; Apple's runtime does not load the
    // model in its newer format, and in the older one is 1.9 to 3.6 s behind on 0.4 to 0.5 of a core and over 4 GB.
    let asked = arg("--provider").unwrap_or_else(|| "cpu".into());
    let (name, settings) = asked.split_once(':').unwrap_or((&asked, ""));
    let runs_on = speech::RunsOn::named(name).ok_or(format!("--provider {name}: cpu or coreml"))?;
    let settings: Vec<&str> = settings.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
    let provider = speech::calm_cpu(&std::env::temp_dir(), runs_on, &settings).unwrap_or_else(|e| { eprintln!("elg-engine: {e}; idle threads will spin"); "cpu".into() });
    let file = |dir: &Path, stem: &str| ["int8.onnx", "onnx"].iter().map(|ext| dir.join(format!("{stem}.{ext}"))).find(|p| p.exists()).map(|p| p.display().to_string());

    // A service instead of the speech models here: those are only used when it does not answer.
    let service = arg("--service").map(|address| Service { address, model: arg("--service-model").unwrap_or_default(), auth: arg("--service-auth"), down: Down::default() });
    if service.is_some() { eprintln!("elg-engine: speech is transcribed by the service chosen in Settings") }

    // Main model: a folder with tokens.txt and encoder / decoder / joiner.
    let transducer = folders.iter().filter(|p| p.join("tokens.txt").exists())
        .find_map(|dir| Some((dir.clone(), file(dir, "encoder")?, file(dir, "decoder")?, file(dir, "joiner")?)));
    let mut asr = match transducer {
        Some((dir, encoder, decoder, joiner)) => {
            eprintln!("elg-engine: main speech model: {}", dir.display());
            let (tokens, provider) = (dir.join("tokens.txt").display().to_string(), provider.clone());
            later::Later::new("the main speech model", move || Recognizer::transducer(encoder.clone(), decoder.clone(), joiner.clone(), tokens.clone(), threads, &provider))
        }
        None => later::Later::none(),
    };
    // Whisper folders hold <size>-encoder, <size>-decoder and <size>-tokens.txt.
    let whisper_parts = |dir: &Path| -> Option<(String, String, String)> {
        let prefix = std::fs::read_dir(dir).ok()?.flatten().filter_map(|e| e.file_name().to_str()?.strip_suffix("-tokens.txt").map(String::from)).next()?;
        Some((file(dir, &format!("{prefix}-encoder"))?, file(dir, &format!("{prefix}-decoder"))?, dir.join(format!("{prefix}-tokens.txt")).display().to_string()))
    };
    let all: Vec<(PathBuf, (String, String, String))> = folders.iter().filter_map(|p| whisper_parts(p).map(|w| (p.clone(), w))).collect();
    // NB-Whisper only transcribes Norwegian; the others tell languages apart and take the rest.
    let is_norwegian = |p: &PathBuf| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("nb-whisper"));
    let (norwegian_models, whispers): (Vec<_>, Vec<_>) = all.into_iter().partition(|(p, _)| is_norwegian(p));
    let languages: Vec<String> = arg("--languages").unwrap_or_default().split(',').map(|l| l.trim().to_lowercase()).filter(|l| !l.is_empty()).collect();
    // The largest Whisper transcribes the other languages.
    let size = |p: &PathBuf| std::fs::read_dir(p).map(|d| d.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum::<u64>()).unwrap_or(0);
    let lang_id = match models.join("lang-id") {
        dir if languages.len() != 1 && dir.join("lang-id.onnx").exists() => {
            let d = langid::Detector::open(&dir)?;
            eprintln!("elg-engine: languages told apart by: {}", dir.display());
            Some(d)
        }
        _ => None,
    };
    // A Whisper that is told `one` language, or that chooses among the meeting's.
    let whisper_for = |what: &'static str, (encoder, decoder, tokens): &(String, String, String), one: Option<&'static str>| {
        let (encoder, decoder, tokens, provider, languages) = (encoder.clone(), decoder.clone(), tokens.clone(), provider.clone(), languages.clone());
        later::Later::new(what, move || {
            let writes = one.map_or(speech::Writes::Any(&languages), speech::Writes::One);
            Recognizer::whisper(encoder.clone(), decoder.clone(), tokens.clone(), &writes, threads, &provider)
        })
    };
    let mut whisper = whispers.iter().max_by_key(|(p, _)| size(p)).map_or_else(later::Later::none, |(_, parts)| whisper_for("the model for other languages", parts, None));
    let mut norwegian = match norwegian_models.first() {
        Some((_, parts)) if languages.is_empty() || languages.iter().any(|l| l == "no" || l == "nn") => whisper_for("the Norwegian model", parts, Some("no")),
        _ => later::Later::none(),
    };
    // The meeting opens with the model for its first language, so its first
    // words do not wait for one.  The others load when a turn first needs them
    // (a couple of seconds, once): a meeting pays only for the languages spoken
    // in it.  With a service, the models here load when it does not answer.
    if service.is_none() {
        let have = Have { main: asr.installed(), norwegian: norwegian.installed(), whisper: whisper.installed() };
        let first = match opens_with(&languages, have) { Some(Route::Main) => Some(&mut asr), Some(Route::Norwegian) => Some(&mut norwegian), Some(Route::Whisper) => Some(&mut whisper), None => None };
        // Loaded on a guess: it stays only if the meeting comes to need it.
        if let Some(model) = first { model.consult(); }
    }
    if service.is_none() && !asr.installed() && !whisper.installed() && !norwegian.installed() { return Err("no speech model found in the models directory".into()) }
    if languages.len() > 1 && lang_id.is_none() { eprintln!("elg-engine: no language detector installed; lines will not be tagged with a language") }
    let voices = Voices::new(&models.join("speaker.onnx"))?;
    let file = |name| PathBuf::from(arg(name).unwrap_or_default());
    let known = whose::Known::new(&VoiceBook::read(&file("--voices")).known, &Heard::read(&file("--meeting")));
    let mut engine = Engine { service, asr, whisper, norwegian, lang_id, languages, last_lang: [String::new(), String::new()],
        split_speakers: !std::env::args().any(|a| a == "--one-remote-speaker"), in_room: std::env::args().any(|a| a == "--in-room"), voices, known, last: [None, None], heard: VecDeque::new(),
        offset: arg("--at").and_then(|s| s.parse().ok()).unwrap_or(0.0), started, live: live || paced, watched: std::env::args().any(|a| a == "--live") };
    let mut mic = Lane::new(models, started)?;
    let mut system = Lane::new(models, started)?;
    let flag = |name: &str| std::env::args().any(|a| a == name);
    let mut cleaner = clean::Cleaner::new(!flag("--no-echo-cancelling"), flag("--noise-removal"));
    eprintln!("elg-engine: ready after {:.1} s", started.elapsed().as_secs_f32());
    // Silence in place of sound that did not come goes the way of sound.
    let missing = |lane: &mut Lane, chan: Channel, now: Instant, cleaner: &mut Option<clean::Cleaner>, engine: &mut Engine| {
        let Some((listen, count)) = silence(now.saturating_duration_since(lane.last)) else { return };
        lane.last = now;
        let nothing = vec![0.0; (listen.as_secs_f32() * RATE as f32) as usize];
        let all = nothing.len() + (count.as_secs_f32() * RATE as f32) as usize;
        let told = lane.still.heard(all, false);
        lane.tell_still(chan, engine.offset, all, told);
        hear(lane, chan, &cleaned(cleaner, chan, nothing), now, engine);
        lane.missed += count.as_secs_f32();
        if let Some(c) = cleaner { if !count.is_zero() { c.missed(chan, count) } }
    };
    let mut told_lost = None;
    let mut told_left = Instant::now();
    for input in heard {
        let (chan, sound, heard) = match input {
            Input::Heard { chan, sound, at } => (chan, sound, at),
            Input::Live(on) => { engine.watched = on; continue }
            Input::Stop => break,
        };
        let (lane, other, elsewhere) = if chan == Channel::Mic { (&mut mic, &mut system, Channel::System) } else { (&mut system, &mut mic, Channel::Mic) };
        if live {
            missing(lane, chan, heard, &mut cleaner, &mut engine);
            lane.last = heard;
            // A turn on the other side that is not going on any more has ended, though no silence came to say so.
            if other.talking { missing(other, elsewhere, heard, &mut cleaner, &mut engine) }
            // A side that nothing comes from gives no sound, and has no block of its own to say so by.
            let told = other.still.away(heard.saturating_duration_since(other.last).as_secs_f32());
            other.tell_still(elsewhere, engine.offset, 0, told);
        }
        // Before it is cleaned: what the side gave, not what is left of it.
        let told = lane.still.heard(sound.len(), !sound.is_silent());
        lane.tell_still(chan, engine.offset, sound.len(), told);
        // After the stop the app waits for as long as the engine answers, and it says nothing
        // while it goes through silence: how much is left is told now and then.
        if let Some(stopped) = keeper::STOPPED.get().filter(|_| live && told_left.elapsed() > STILL_THERE) {
            told_left = Instant::now();
            emit(&EngineEvent::Lag { seconds: stopped.saturating_duration_since(heard).as_secs_f32() });
        }
        let samples = sound.heard();
        // Before what follows a gap, the transcript says that there is one.
        if samples.is_none() { lane.lost += sound.len() } else { lane.tell_lost(chan, engine.offset, &mut told_lost) }
        // Silence in place of what is lost, so that time goes on.
        let samples = samples.unwrap_or_else(|| vec![0.0; sound.len()]);
        hear(lane, chan, &cleaned(&mut cleaner, chan, samples), heard, &mut engine);
    }
    // Asked to stop, or the files ran out: stop listening, and finish what is still in
    // the detectors - the sentence somebody was in the middle of is part of the meeting.
    drop(listening);
    for (lane, chan) in [(&mut system, Channel::System), (&mut mic, Channel::Mic)] {
        lane.vad.flush();
        // Speech in progress that turns out too short to be a piece is still answered.
        if drain(lane, chan, &mut engine) == 0 && lane.talking {
            emit(&EngineEvent::Heard { chan });
            emit(&EngineEvent::Nothing { chan });
        }
        lane.tell_lost(chan, engine.offset, &mut told_lost);
    }
    emit(&EngineEvent::Done);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Have = Have { main: true, norwegian: true, whisper: true };

    #[test]
    fn the_app_asks_for_words_as_they_are_said_and_to_stop() {
        assert!(matches!(Input::asked("stop\n"), Some(Input::Stop)));
        assert!(matches!(Input::asked("live on"), Some(Input::Live(true))));
        assert!(matches!(Input::asked(" live off "), Some(Input::Live(false))));
        assert!(Input::asked("anything else").is_none());
    }

    #[test]
    fn a_computer_with_no_curl_says_so_and_not_what_the_system_calls_it() {
        use std::io::{Error, ErrorKind};
        assert_eq!(not_started(&Error::from(ErrorKind::NotFound)), elg_core::engine::NO_CURL);
        assert!(not_started(&Error::from(ErrorKind::PermissionDenied)).starts_with("curl: "));
    }

    #[test]
    fn a_service_that_does_not_answer_is_left_alone_for_a_while_and_said_once() {
        let (mut down, now) = (Down::default(), Instant::now());
        assert!(down.asks(now));
        assert!(down.failed(now), "the user is told");
        assert!(!down.asks(now + Duration::from_secs(5)));
        assert!(down.asks(now + LEFT_ALONE));
        assert!(!down.failed(now + LEFT_ALONE), "but only once");
        down.answered();
        assert!(down.asks(now + LEFT_ALONE));
    }

    #[test]
    fn sound_that_was_let_go_is_mentioned_in_the_transcript() {
        assert_eq!(not_transcribed(RATE as usize * 60 * 12), "[About 12 min not transcribed: this computer couldn't keep up]");
        assert_eq!(not_transcribed(RATE as usize / 10), "[About 1 min not transcribed: this computer couldn't keep up]");
    }

    #[test]
    fn a_side_that_gives_no_sound_is_silent_and_time_goes_on() {
        let s = Duration::from_secs_f32;
        assert_eq!(silence(s(0.1)), None, "the usual moment between two blocks");
        assert_eq!(silence(s(1.5)), Some((s(1.5), s(0.0))));
        // An hour asleep is counted, not listened through.
        assert_eq!(silence(s(3600.0)), Some((s(2.0), s(3598.0))));
    }

    #[test]
    fn words_in_letters_no_language_of_the_meeting_has_are_not_written() {
        let fits = |languages: &[&str], text: &str| {
            let languages: Vec<String> = languages.iter().map(|l| l.to_string()).collect();
            in_its_letters(&languages, text)
        };
        // What the main model made of "addressing the needs and desires", and of a cough.
        for text in ["Адресіння дезир.", "А ничего!"] { assert!(!fits(&["en"], text) && !fits(&["no", "en"], text), "{text}") }
        assert!(fits(&["no", "en"], "Blåbærsyltetøy på brødskiva.") && fits(&["en"], "We call it the Δ-model.") && fits(&["en"], "42"));
        // One of its languages has them, or it may be in any: a short answer is written as it was heard, whoever spoke before.
        assert!(fits(&["en", "uk"], "Так, добре.") && fits(&[], "Так, добре."));
    }

    #[test]
    fn speech_a_model_made_nothing_of_is_given_to_the_next_one() {
        // A turn its own model returns nothing for is not dropped: the general models try, the widest first.
        assert_eq!(routes("no", ALL), [Route::Norwegian, Route::Whisper, Route::Main]);
        assert_eq!(routes("en", ALL), [Route::Main, Route::Whisper]);
        assert_eq!(routes("is", ALL), [Route::Whisper, Route::Main]);
        assert_eq!(routes("no", Have { whisper: false, ..ALL }), [Route::Norwegian, Route::Main]);
        assert_eq!(routes("en", Have { main: true, norwegian: false, whisper: false }), [Route::Main]);
        assert!(routes("en", Have { main: false, norwegian: false, whisper: false }).is_empty());
        // The first is always the one `route` gives.
        for lang in ["no", "en", "is", ""] { assert_eq!(routes(lang, ALL).first().copied(), route(lang, ALL)); }
    }

    #[test]
    fn a_meeting_opens_with_the_model_for_its_first_language() {
        let listed = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(opens_with(&listed(&["no", "en"]), ALL), Some(Route::Norwegian));
        assert_eq!(opens_with(&listed(&["en", "no"]), ALL), Some(Route::Main));
        assert_eq!(opens_with(&listed(&["no"]), ALL), Some(Route::Norwegian));
        assert_eq!(opens_with(&[], ALL), Some(Route::Main), "any language: the main model knows the most");
        assert_eq!(opens_with(&listed(&["is"]), ALL), Some(Route::Whisper));
        assert_eq!(opens_with(&listed(&["no"]), Have { norwegian: false, ..ALL }), Some(Route::Whisper));
        assert_eq!(opens_with(&listed(&["en"]), Have { main: false, ..ALL }), Some(Route::Whisper));
        assert_eq!(opens_with(&listed(&["en"]), Have { main: false, norwegian: false, whisper: false }), None);
    }

    #[test]
    fn words_are_shown_as_they_are_said_only_when_the_language_is_not_in_doubt() {
        assert!(said_live("en", Some("en"), ALL));
        assert!(said_live("en", None, ALL), "nothing heard against it");
        assert!(said_live("en", Some("sv"), ALL), "both are the main model's");
        // An English speaker who may have gone over to Norwegian, and a Norwegian one who may have gone over to English:
        // the finished line will tell.
        assert!(!said_live("en", Some("no"), ALL));
        assert!(!said_live("no", Some("en"), ALL));
        assert!(!said_live("no", Some("no"), ALL), "a Whisper wants the whole turn");
    }

    fn langs(codes: &[&str]) -> Vec<String> { codes.iter().map(|c| c.to_string()).collect() }
    fn unasked(_: &[String]) -> String { panic!("the sound was asked") }

    #[test]
    fn words_tell_norwegian_from_the_main_models_languages() {
        let all = Have { main: true, norwegian: true, whisper: true };
        assert!(words_tell(&langs(&["no", "en"]), all));
        assert!(words_tell(&langs(&["en", "nn"]), all));
        assert!(words_tell(&langs(&["de", "no", "tr"]), all));
        assert!(words_tell(&[], all), "any language");
        assert!(!words_tell(&langs(&["en", "de"]), all), "no Norwegian: one model writes it all");
        assert!(!words_tell(&langs(&["no", "tr"]), all), "nothing here for the main model");
        assert!(!words_tell(&langs(&["no", "en"]), Have { norwegian: false, ..all }));
        assert!(!words_tell(&langs(&["no", "en"]), Have { main: false, ..all }));
    }

    #[test]
    fn words_do_not_tell_norwegian_from_danish_or_swedish() {
        let all = Have { main: true, norwegian: true, whisper: true };
        assert!(!words_tell(&langs(&["no", "da"]), all), "they read alike: the main model would be asked for nothing");
        assert!(!words_tell(&langs(&["sv", "nn", "da"]), all));
        assert!(words_tell(&langs(&["no", "da", "en"]), all), "English is told from both");
    }

    #[test]
    fn the_main_model_reads_first_what_may_be_in_its_languages() {
        assert!(asks_main("en", ALL, false, 3.0, || panic!("no need to ask")));
        assert!(asks_main("no", ALL, false, 3.0, || sounding("en", 0.95, 0.5)), "a Norwegian speaker may have changed language");
        assert!(asks_main("zh", ALL, false, 3.0, || sounding("en", 0.95, 0.5)));
    }

    #[test]
    fn a_turn_too_short_to_tell_its_language_keeps_no_model_in_memory() {
        let two = langs(&["no", "en"]);
        assert!(needed_by(0, 1.2, &two));
        assert!(!needed_by(0, 0.6, &two));
        assert!(!needed_by(0, 0.6, &[]), "any language");
        assert!(needed_by(0, 0.6, &langs(&["en"])), "there is nothing to tell in a meeting in one language");
        assert!(!needed_by(1, 5.0, &two), "it only stands in for another");
    }

    #[test]
    fn a_norwegian_meeting_does_not_load_the_main_model() {
        assert!(!asks_main("no", ALL, false, 3.0, || sounding("no", 0.99, 0.95)));
        assert!(!asks_main("no", ALL, false, 0.8, || None), "too short to tell");
    }

    #[test]
    fn in_memory_the_main_model_reads_every_turn_but_those_that_surely_sound_like_their_speaker() {
        assert!(asks_main("no", ALL, true, 3.0, || sounding("no", 0.99, 0.6)), "its words are the better judge");
        assert!(asks_main("no", ALL, true, 0.8, || None), "too short to tell");
        assert!(!asks_main("no", ALL, true, 3.0, || sounding("no", 0.99, 0.95)), "Norwegian after Norwegian: there is nothing to judge");
        assert!(!asks_main("nn", ALL, true, 3.0, || sounding("no", 0.99, 0.95)));
        assert!(asks_main("no", ALL, true, 3.0, || sounding("en", 0.99, 0.95)));
        assert!(asks_main("en", ALL, true, 3.0, || panic!("no need to ask")), "an English speaker's turn is read by it either way");
    }

    #[test]
    fn a_turns_words_say_whether_it_was_norwegian_or_english() {
        use wording::Reads::*;
        let two = langs(&["no", "en"]);
        assert_eq!(told("no", Some(English), &two, unasked), "en");
        assert_eq!(told("en", Some(Scandinavian), &two, unasked), "no");
        assert_eq!(told("en", Some(English), &two, unasked), "en");
        assert_eq!(told("", Some(English), &[], unasked), "en", "any language");
    }

    #[test]
    fn words_that_do_not_say_leave_the_speaker_their_language() {
        let two = langs(&["en", "no"]);
        assert_eq!(told("en", None, &two, unasked), "en");
        assert_eq!(told("no", None, &two, unasked), "no");
    }

    #[test]
    fn sound_decides_between_languages_words_cannot_tell_apart() {
        use wording::Reads::*;
        // German and Norwegian: the words of a German turn say nothing.
        assert_eq!(told("no", None, &langs(&["no", "de"]), |_| "de".into()), "de");
        assert_eq!(told("", None, &[], |_| "tr".into()), "tr");
        // English is not spoken in this meeting, whatever the words look like.
        assert_eq!(told("no", Some(English), &langs(&["no", "de"]), |_| "no".into()), "no");
    }

    #[test]
    fn sound_says_which_of_the_scandinavian_languages_a_scandinavian_turn_is_in() {
        use wording::Reads::Scandinavian;
        // Danish and Swedish read as Norwegian does; English is no longer in question.
        assert_eq!(told("en", Some(Scandinavian), &langs(&["en", "no", "da"]), |among| { assert_eq!(among, langs(&["no", "da"])); "da".into() }), "da");
        assert_eq!(told("en", Some(Scandinavian), &langs(&["sv", "en", "nn"]), |among| { assert_eq!(among, langs(&["sv", "nn"])); "nn".into() }), "nn");
        assert_eq!(told("", Some(Scandinavian), &[], |among| { assert_eq!(among, langs(&["no", "da", "sv"])); "sv".into() }), "sv");
    }

    fn sounding(lang: &str, share: f32, heard: f32) -> Option<langid::Guess> {
        Some(langid::Guess { lang: lang.into(), share, heard, scandinavian: if lang == "no" { heard } else { 0.0 } })
    }

    #[test]
    fn where_words_say_nothing_a_norwegian_speakers_turn_that_sounds_english_is_english() {
        use wording::Reads::English;
        let both = langs(&["no", "en"]);
        assert_eq!(by_sound("no", &both, 3.0, || sounding("en", 0.7, 0.3)), Some(English));
        assert_eq!(by_sound("nn", &langs(&["en", "nn"]), 1.5, || sounding("en", 0.95, 0.3)), Some(English), "short, and the detector is sure");
        assert_eq!(by_sound("no", &both, 1.5, || sounding("en", 0.7, 0.3)), None);
        assert_eq!(by_sound("no", &both, 3.0, || sounding("no", 0.99, 0.9)), None);
        assert_eq!(by_sound("no", &both, 3.0, || None), None);
    }

    #[test]
    fn a_norwegian_speakers_turn_that_sounds_swedish_is_not_english() {
        // Of the little that is not Swedish more is English than Norwegian: it is Scandinavian all the same.
        let swedish = || Some(langid::Guess { lang: "en".into(), share: 0.6, heard: 0.06, scandinavian: 0.93 });
        assert_eq!(by_sound("no", &langs(&["no", "en"]), 3.0, swedish), None);
    }

    #[test]
    fn where_words_say_nothing_an_english_speakers_turn_that_sounds_norwegian_is_norwegian() {
        use wording::Reads::Scandinavian;
        let both = langs(&["no", "en"]);
        assert_eq!(by_sound("en", &both, 1.5, || sounding("no", 0.99, 0.95)), Some(Scandinavian));
        let either = || Some(langid::Guess { lang: "no".into(), share: 0.99, heard: 0.6, scandinavian: 0.99 });
        assert_eq!(by_sound("en", &both, 1.5, either), Some(Scandinavian), "Norwegian or Swedish, but surely not English");
        assert_eq!(by_sound("en", &both, 6.0, || sounding("no", 0.99, 0.6)), None, "one English turn in forty sounds this Norwegian");
        assert_eq!(by_sound("en", &both, 3.0, || sounding("en", 0.99, 0.9)), None);
    }

    #[test]
    fn sound_stands_in_for_words_only_between_norwegian_and_english() {
        assert_eq!(by_sound("no", &langs(&["no", "en", "de"]), 3.0, || panic!("the detector was asked")), None);
        assert_eq!(by_sound("", &[], 3.0, || panic!("the detector was asked")), None);
    }

    #[test]
    fn what_the_main_model_wrote_is_kept_for_its_own_place_in_line() {
        let mut written = Some("Hei.".to_string());
        assert_eq!(already(&mut written, Route::Norwegian), None);
        assert_eq!(already(&mut written, Route::Whisper), None);
        assert_eq!(already(&mut written, Route::Main).as_deref(), Some("Hei."), "the main model would be asked a second time");
        assert_eq!(already(&mut written, Route::Main), None);
    }

    #[test]
    fn sound_alone_does_not_make_norwegian_of_what_the_main_model_read_otherwise() {
        assert_eq!(told("de", None, &langs(&["no", "de"]), |_| "no".into()), "de");
        assert_eq!(told("", None, &[], |_| "no".into()), "");
        assert_eq!(told("no", None, &langs(&["no", "de"]), |_| "no".into()), "no", "Norwegian already: it stays");
    }

    #[test]
    fn a_third_model_is_not_loaded_for_a_turn_two_made_nothing_of() {
        // The turn's own model always reads it.
        assert!(tried(0, false, false));
        // A short piece that comes out empty was a cough or a click: nobody else tries.
        assert!(!tried(1, false, true));
        // Two seconds and more go to the next model, loaded for it if need be...
        assert!(tried(1, true, false));
        // ...and to a third only when that one is in memory already: applause is not worth a gigabyte.
        assert!(!tried(2, true, false));
        assert!(tried(2, true, true));
    }

    #[test]
    fn norwegian_goes_to_the_norwegian_model() {
        assert_eq!(route("no", ALL), Some(Route::Norwegian));
        assert_eq!(route("nn", ALL), Some(Route::Norwegian));
    }

    #[test]
    fn languages_the_main_model_knows_stay_with_it() {
        assert_eq!(route("en", ALL), Some(Route::Main));
        assert_eq!(route("sv", ALL), Some(Route::Main));
        assert_eq!(route("", ALL), Some(Route::Main));
    }

    #[test]
    fn other_languages_go_to_the_general_whisper() {
        assert_eq!(route("is", ALL), Some(Route::Whisper));
    }

    #[test]
    fn without_the_norwegian_model_norwegian_goes_to_the_general_whisper() {
        assert_eq!(route("no", Have { norwegian: false, ..ALL }), Some(Route::Whisper));
    }

    #[test]
    fn with_one_model_everything_goes_to_it() {
        let only = |h: Have| ["en", "no", "is", ""].map(|l| route(l, h));
        assert_eq!(only(Have { main: true, norwegian: false, whisper: false }), [Some(Route::Main); 4]);
        assert_eq!(only(Have { main: false, norwegian: false, whisper: true }), [Some(Route::Whisper); 4]);
        assert_eq!(only(Have { main: false, norwegian: false, whisper: false }), [None; 4]);
    }
}
