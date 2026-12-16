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
//! Known voices: voice signatures saved by the app (`--voices FILE`) are
//! loaded at the start, so people you have named before are named again.
//!
//! Usage:
//!   elg-engine --models DIR [--at SECONDS] [--mic NAME] [--system NAME|off]
//!                    [--languages en,de] [--model NAME] [--voices FILE] [--one-remote-speaker]
//!                    [--no-echo-cancelling] [--noise-removal]
//!   elg-engine --models DIR --mic-wav a.wav --system-wav b.wav   (testing)
//!   elg-engine --devices                                         (list inputs)
mod capture;
mod clean;
mod langid;
mod later;

use elg_core::{Channel, EngineEvent};
use sherpa_rs::{embedding_manager::EmbeddingManager, language_id::{SpokenLanguageId, SpokenLanguageIdConfig}, silero_vad::{SileroVad, SileroVadConfig},
                speaker_id::{EmbeddingExtractor, ExtractorConfig}, transducer::{TransducerConfig, TransducerRecognizer},
                whisper::{WhisperConfig, WhisperRecognizer}};
use std::{collections::VecDeque, io::Write, path::{Path, PathBuf}, sync::mpsc, time::Instant};

/// The languages the main speech model (Parakeet v3) transcribes.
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
    let wanted = if have.norwegian && matches!(lang, "no" | "nn") { Route::Norwegian }
        else if lang.is_empty() || MAIN_MODEL_LANGUAGES.contains(&lang) { Route::Main }
        else { Route::Whisper };
    let there = |r: Route| match r { Route::Main => have.main, Route::Norwegian => have.norwegian, Route::Whisper => have.whisper };
    [wanted, Route::Main, Route::Whisper].into_iter().find(|&r| there(r))
}

const MAIN_MODEL_LANGUAGES: &[&str] = &["bg", "hr", "cs", "da", "nl", "en", "et", "fi", "fr", "de", "el", "hu", "it", "lv", "lt", "mt",
    "pl", "pt", "ro", "sk", "sl", "es", "sv", "ru", "uk"];

pub const RATE: u32 = 16_000;
const WINDOW: usize = 512;

pub type Audio = (Channel, Vec<f32>);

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

struct Lane { vad: SileroVad, pending: Vec<f32>, fed: usize, talking: bool, speech: Vec<f32>, said: String, tries: u8 }

impl Lane {
    fn new(models: &Path) -> Result<Self, String> {
        let cfg = SileroVadConfig { model: models.join("silero_vad.onnx").display().to_string(), min_silence_duration: 0.6,
            min_speech_duration: 0.25, max_speech_duration: 20.0, threshold: 0.5, sample_rate: RATE, window_size: WINDOW as i32, ..Default::default() };
        Ok(Lane { vad: SileroVad::new(cfg, 60.0).map_err(|e| format!("voice detection model: {e}"))?, pending: vec![], fed: 0, talking: false, speech: vec![], said: String::new(), tries: 0 })
    }
    fn feed(&mut self, samples: &[f32]) {
        self.pending.extend_from_slice(samples);
        self.fed += samples.len();
        let whole = self.pending.len() / WINDOW * WINDOW;
        for chunk in self.pending[..whole].chunks(WINDOW) { self.vad.accept_waveform(chunk.to_vec()) }
        self.pending.drain(..whole);
    }
}

/// A transcription service the user chose in place of the models on this
/// computer: OpenAI's, or one with the same protocol.  Each piece of speech
/// goes to it as it is said, through the system's `curl`; the sound is
/// handed over on standard input and is never written to disk.
struct Service { address: String, model: String, auth: Option<String> }

impl Service {
    fn ask(&self, wav: &[u8], lang: &str) -> Result<String, String> {
        use std::{io::Write, process::{Command, Stdio}};
        let mut c = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
        c.args(["-sS", "--fail-with-body", "--max-time", "60", "--proto", "=https,http", "-F", "file=@-;filename=speech.wav;type=audio/wav",
            "--form-string", &format!("model={}", self.model), "--form-string", "response_format=json"]);
        if !lang.is_empty() { c.args(["--form-string", &format!("language={lang}")]); }
        // The key is in a file that curl reads the header from, so it is not on the command line.
        if let Some(auth) = &self.auth { c.args(["-H", &format!("@{auth}")]); }
        let mut child = c.arg(&self.address).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("curl: {e}"))?;
        let mut stdin = child.stdin.take().ok_or("curl: no input")?;
        let sound = wav.to_vec();
        let feed = std::thread::spawn(move || { let _ = stdin.write_all(&sound); });
        let out = child.wait_with_output().map_err(|e| format!("curl: {e}"))?;
        let _ = feed.join();
        let said: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_default();
        if let Some(e) = said.get("error") { return Err(e["message"].as_str().or(e.as_str()).unwrap_or("the service reported an error").to_string()) }
        if !out.status.success() { return Err(String::from_utf8_lossy(&out.stderr).trim().trim_start_matches("curl: ").to_string()) }
        said["text"].as_str().map(|t| t.trim().to_string()).ok_or_else(|| "the service's answer had no text".into())
    }

    /// The text of a piece of speech.  One more try when the first fails;
    /// speech that still cannot be sent is marked in the transcript rather than lost without a word.
    fn transcribe(&self, samples: &[f32], lang: &str) -> String {
        let wav = wav(samples);
        self.ask(&wav, lang).or_else(|_| self.ask(&wav, lang)).unwrap_or_else(|why| {
            eprintln!("elg-engine: transcription service: {why}");
            format!("[{:.0} s of speech not transcribed: {why}]", samples.len() as f32 / RATE as f32)
        })
    }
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
    asr: Option<TransducerRecognizer>,
    /// For languages the main model does not know (or when it is not installed).
    whisper: later::Later<WhisperRecognizer>,
    norwegian: later::Later<WhisperRecognizer>,
    /// Works out which language a piece of speech is in.
    /// Which language is spoken: the VoxLingua107 detector when installed,
    /// else the smallest Whisper's guess.
    lang_id: Option<langid::Detector>,
    detector: Option<SpokenLanguageId>,
    /// The meeting languages the user listed; empty means any.
    languages: Vec<String>,
    last_lang: [String; 2],
    split_speakers: bool,
    voices: EmbeddingExtractor,
    known: EmbeddingManager,
    speakers: usize,
    last_remote: Option<String>,
    /// Recent system-audio lines, to spot the far side echoing into the microphone.
    heard: VecDeque<(f32, String)>,
    offset: f32,
    started: Instant,
    live: bool,
}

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

impl Engine {
    fn segment(&mut self, chan: Channel, start: usize, samples: Vec<f32>, fed: usize) {
        if samples.len() < RATE as usize / 4 { return emit(&EngineEvent::Nothing { chan }) }
        let lang = self.language(chan, &samples);
        let have = Have { main: self.asr.is_some(), norwegian: self.norwegian.installed(), whisper: self.whisper.installed() };
        let text = match (&self.service, route(&lang, have)) {
            (Some(service), _) => service.transcribe(&samples, &lang),
            (None, Some(Route::Main)) => self.asr.as_mut().map(|m| m.transcribe(RATE, &samples)).unwrap_or_default(),
            (None, Some(Route::Norwegian)) => self.norwegian.get().map(|m| m.transcribe(RATE, &samples).text).unwrap_or_default(),
            (None, Some(Route::Whisper)) => self.whisper.get().map(|m| m.transcribe(RATE, &samples).text).unwrap_or_default(),
            (None, None) => return emit(&EngineEvent::Nothing { chan }),
        }.trim().to_string();
        if text.is_empty() { return emit(&EngineEvent::Nothing { chan }) }
        let at = self.offset + start as f32 / RATE as f32;
        let speaker = match chan {
            Channel::Mic => {
                if is_echo(&text, at, &self.heard) { return emit(&EngineEvent::Nothing { chan }) }
                String::new()
            }
            Channel::System => {
                self.heard.push_back((at, text.clone()));
                if self.heard.len() > 12 { self.heard.pop_front(); }
                self.who(samples.clone())
            }
        };
        let end = (start + samples.len()) as f32 / RATE as f32;
        emit(&EngineEvent::Segment { at, chan, speaker, text, lang });
        let behind = if self.live { self.started.elapsed().as_secs_f32() - end } else { fed as f32 / RATE as f32 - end };
        emit(&EngineEvent::Lag { seconds: behind.max(0.0) });
    }

    /// Which language is this?  One listed language needs no detection.  With
    /// several, a guess outside the list is replaced by what that side spoke
    /// last, because short utterances are easy to mistake.
    fn language(&mut self, chan: Channel, samples: &[f32]) -> String {
        if self.languages.len() == 1 { return self.languages[0].clone() }
        if self.lang_id.is_none() && self.detector.is_none() { return String::new() }
        let side = if chan == Channel::Mic { 0 } else { 1 };
        let heard = match (&mut self.lang_id, &mut self.detector) {
            (Some(lang_id), _) => {
                // Under a second is too little to tell; the speaker keeps their language.
                let short = samples.len() < RATE as usize && !self.last_lang[side].is_empty();
                let guess = if short { None } else { lang_id.guess(samples, &self.languages) };
                let first = self.languages.first().map(String::as_str).unwrap_or("");
                let lang = langid::settle(&self.last_lang[side], first, guess);
                if !lang.is_empty() { self.last_lang[side] = lang.clone(); return lang }
                String::new()
            }
            (None, Some(detector)) => detector.compute(samples.to_vec(), RATE).unwrap_or_default().trim().to_lowercase(),
            (None, None) => String::new(),
        };
        let long_enough = samples.len() >= RATE as usize;
        let lang = if heard.is_empty() || (!self.languages.is_empty() && !self.languages.contains(&heard)) || (!long_enough && !self.last_lang[side].is_empty()) {
            if !self.last_lang[side].is_empty() { self.last_lang[side].clone() } else { self.languages.first().cloned().unwrap_or(heard) }
        } else { heard };
        self.last_lang[side] = lang.clone();
        lang
    }

    /// A quick look at who is talking, from the first second or two of speech.
    /// Only matches voices already known; never registers a new one.
    fn peek(&mut self, samples: Vec<f32>) -> Option<String> {
        if !self.split_speakers { return None }
        let emb = self.voices.compute_speaker_embedding(samples, RATE).ok()?;
        self.known.search(&emb, 0.45)
    }

    /// Match the voice against the people already known and the voices heard
    /// so far in this meeting.  A new voice gets a number, and its signature
    /// is reported so the app can keep it once the user gives it a name.
    fn who(&mut self, samples: Vec<f32>) -> String {
        if !self.split_speakers { return "Speaker 1".to_string() }
        let long_enough = samples.len() >= RATE as usize * 3 / 2;
        let found = self.voices.compute_speaker_embedding(samples, RATE).ok().and_then(|mut emb| {
            if let Some(name) = self.known.search(&emb, 0.45) { return Some(name) }
            if !long_enough { return None }          // too short to tell a new voice from a known one
            self.speakers += 1;
            let name = format!("Speaker {}", self.speakers);
            let signature = emb.clone();
            self.known.add(name.clone(), &mut emb).ok().map(|_| {
                emit(&EngineEvent::Voice { speaker: name.clone(), signature });
                name
            })
        });
        let name = found.or_else(|| self.last_remote.clone()).unwrap_or_else(|| "Speaker 1".to_string());
        self.last_remote = Some(name.clone());
        name
    }
}

fn main() {
    if std::env::args().any(|a| a == "--devices") { capture::list(); return }
    if let Err(e) = run() { eprintln!("elg-engine: {e}"); std::process::exit(1) }
}

fn run() -> Result<(), String> {
    let models = arg("--models").or_else(|| std::env::var("ELG_MODELS").ok()).ok_or("say where the models are with --models DIR")?;
    let models = Path::new(&models);
    // Listen first: the models take a few seconds to load, and what is said
    // meanwhile waits in memory instead of being missed.
    let (tx, rx) = mpsc::channel::<Audio>();
    // "stop" on standard input (or the app going away) ends the listening; what was
    // heard is still finished.  An empty piece of audio is the signal: capture never sends one.
    let stop = tx.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines() { if line.map_or(true, |l| l.trim() == "stop") { break } }
        let _ = stop.send((Channel::Mic, Vec::new()));
    });
    let files = (arg("--mic-wav"), arg("--system-wav"));
    let live = files.0.is_none() && files.1.is_none();
    // --real-time: recordings are played as if heard live, so how far behind
    // the transcript runs is measured as it would be in a meeting.
    let paced = std::env::args().any(|a| a == "--real-time");
    let streams = if live { capture::start(tx, arg("--mic"), arg("--system"))? } else { capture::play_files(tx, files.0, files.1, paced)?; vec![] };
    let started = Instant::now();
    let wanted = arg("--model").unwrap_or_default().to_lowercase();
    let mut folders: Vec<PathBuf> = std::fs::read_dir(models).map_err(|e| format!("{}: {e}", models.display()))?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    // The folder the user asked for comes first.
    folders.sort_by_key(|p| (wanted.is_empty() || !p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains(&wanted)), p.clone()));
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(4)) as i32;
    let file = |dir: &Path, stem: &str| ["int8.onnx", "onnx"].iter().map(|ext| dir.join(format!("{stem}.{ext}"))).find(|p| p.exists()).map(|p| p.display().to_string());

    // A service instead of the speech models here: then only speech detection and voices need models.
    let service = arg("--service").map(|address| Service { address, model: arg("--service-model").unwrap_or_default(), auth: arg("--service-auth") });
    if service.is_some() { folders.clear(); eprintln!("elg-engine: speech is transcribed by the service chosen in Settings") }

    // Main model: a folder with tokens.txt and encoder / decoder / joiner.
    let mut asr = None;
    for dir in folders.iter().filter(|p| p.join("tokens.txt").exists()) {
        if let (Some(encoder), Some(decoder), Some(joiner)) = (file(dir, "encoder"), file(dir, "decoder"), file(dir, "joiner")) {
            asr = Some(TransducerRecognizer::new(TransducerConfig { encoder, decoder, joiner, tokens: dir.join("tokens.txt").display().to_string(),
                num_threads: threads, sample_rate: RATE as i32, feature_dim: 80, model_type: "nemo_transducer".into(),
                decoding_method: "greedy_search".into(), ..Default::default() }).map_err(|e| format!("speech model: {e}"))?);
            eprintln!("elg-engine: main speech model: {}", dir.display());
            break;
        }
    }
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
    // The smallest Whisper is enough to tell languages apart; the largest transcribes.
    let size = |p: &PathBuf| std::fs::read_dir(p).map(|d| d.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum::<u64>()).unwrap_or(0);
    let lang_id = match models.join("lang-id") {
        dir if languages.len() != 1 && dir.join("lang-id.onnx").exists() => {
            let d = langid::Detector::open(&dir)?;
            eprintln!("elg-engine: languages told apart by: {}", dir.display());
            Some(d)
        }
        _ => None,
    };
    // Without the detector, the smallest Whisper's guess.
    let detector = whispers.iter().min_by_key(|(p, _)| size(p)).filter(|_| languages.len() != 1 && lang_id.is_none())
        .map(|(_, (encoder, decoder, _))| SpokenLanguageId::new(SpokenLanguageIdConfig { encoder: encoder.clone(), decoder: decoder.clone(), num_threads: Some(1), ..Default::default() }));
    // The Whispers load when a turn first needs them (a couple of seconds,
    // once), so a meeting pays only for the languages actually spoken.  At the
    // start only when there is no main model to take the first turns.
    let whisper_for = |what: &'static str, (encoder, decoder, tokens): &(String, String, String), language: &str| {
        let config = WhisperConfig { encoder: encoder.clone(), decoder: decoder.clone(), tokens: tokens.clone(), language: language.into(),
            num_threads: Some(threads), ..Default::default() };
        later::Later::new(what, move || WhisperRecognizer::new(config.clone()).map_err(|e| e.to_string()))
    };
    let whisper = match whispers.iter().max_by_key(|(p, _)| size(p)) {
        Some((_, parts)) if asr.is_none() => whisper_for("the model for other languages", parts, "").now(),
        Some((_, parts)) => whisper_for("the model for other languages", parts, ""),
        None => later::Later::none(),
    };
    let norwegian = match norwegian_models.first() {
        Some((_, parts)) if languages.is_empty() || languages.iter().any(|l| l == "no" || l == "nn") => whisper_for("the Norwegian model", parts, "no"),
        _ => later::Later::none(),
    };
    if service.is_none() && asr.is_none() && !whisper.installed() && !norwegian.installed() { return Err("no speech model found in the models directory".into()) }
    if languages.len() > 1 && detector.is_none() && lang_id.is_none() { eprintln!("elg-engine: no language detector installed; lines will not be tagged with a language") }
    let voices = EmbeddingExtractor::new(ExtractorConfig { model: models.join("speaker.onnx").display().to_string(), ..Default::default() })
        .map_err(|e| format!("speaker model: {e}"))?;
    let dim = voices.embedding_size as i32;

    let mut known = EmbeddingManager::new(dim);
    // People the user has named before: {"known": {"Anna": [..numbers..]}}
    if let Some(book) = arg("--voices").and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) {
        for (name, sig) in book["known"].as_object().into_iter().flatten() {
            let mut v: Vec<f32> = sig.as_array().into_iter().flatten().filter_map(|x| x.as_f64()).map(|x| x as f32).collect();
            if v.len() == dim as usize { let _ = known.add(name.clone(), &mut v); }
        }
    }
    let mut engine = Engine { service, asr, whisper, norwegian, lang_id, detector, languages, last_lang: [String::new(), String::new()],
        split_speakers: !std::env::args().any(|a| a == "--one-remote-speaker"), voices, known, speakers: 0, last_remote: None, heard: VecDeque::new(),
        offset: arg("--at").and_then(|s| s.parse().ok()).unwrap_or(0.0), started, live: live || paced };
    let mut mic = Lane::new(models)?;
    let mut system = Lane::new(models)?;
    let flag = |name: &str| std::env::args().any(|a| a == name);
    let mut cleaner = clean::Cleaner::new(!flag("--no-echo-cancelling"), flag("--noise-removal"));
    eprintln!("elg-engine: ready after {:.1} s", started.elapsed().as_secs_f32());
    // Each piece of speech is announced, then answered by a segment or by nothing (spec: Capture, Transcribe, Hush).
    let drain = |lane: &mut Lane, chan: Channel, engine: &mut Engine| -> usize {
        let mut pieces = 0;
        while !lane.vad.is_empty() {
            let seg = lane.vad.front();
            lane.vad.pop();
            emit(&EngineEvent::Heard { chan });
            engine.segment(chan, seg.start.max(0) as usize, seg.samples, lane.fed);
            pieces += 1;
        }
        pieces
    };
    for (chan, samples) in rx {
        if samples.is_empty() { break }
        let samples = match (&mut cleaner, chan) {
            (Some(c), Channel::System) => { c.played(&samples); samples }
            (Some(c), Channel::Mic) => c.microphone(&samples),
            (None, _) => samples,
        };
        let lane = if chan == Channel::Mic { &mut mic } else { &mut system };
        lane.feed(&samples);
        // Tell the app the moment somebody starts or stops talking, and who it
        // is as soon as the voice is recognised, so a name can be put to them.
        let now = lane.vad.is_speech();
        let at = engine.offset + lane.fed as f32 / RATE as f32;
        if now != lane.talking {
            lane.talking = now;
            lane.speech.clear();
            lane.said.clear();
            lane.tries = 0;
            emit(&EngineEvent::Talking { chan, on: now, at, speaker: String::new() });
        }
        if now && chan == Channel::System && lane.said.is_empty() {
            lane.speech.extend_from_slice(&samples);
            // Try at 1.5 s of speech, then at 2.5 and 3.5 s; after that it is a new voice.
            let tries = lane.tries as usize;
            if lane.speech.len() >= RATE as usize * (3 + 2 * tries) / 2 {
                lane.tries += 1;
                match engine.peek(lane.speech.clone()) {
                    Some(name) => { lane.said = name.clone(); emit(&EngineEvent::Talking { chan, on: true, at, speaker: name }) }
                    None if lane.tries >= 3 => lane.said = "?".into(),
                    None => {}
                }
            }
        }
        drain(lane, chan, &mut engine);
    }
    // Asked to stop, or the files ran out: stop listening, and finish what is still in
    // the detectors - the sentence somebody was in the middle of is part of the meeting.
    drop(streams);
    for (lane, chan) in [(&mut system, Channel::System), (&mut mic, Channel::Mic)] {
        lane.vad.flush();
        // Speech in progress that turns out too short to be a piece is still answered.
        if drain(lane, chan, &mut engine) == 0 && lane.talking {
            emit(&EngineEvent::Heard { chan });
            emit(&EngineEvent::Nothing { chan });
        }
    }
    emit(&EngineEvent::Done);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Have = Have { main: true, norwegian: true, whisper: true };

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
