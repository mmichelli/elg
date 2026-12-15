//! The transcription engine: a helper process that listens, and prints what
//! was said as JSON lines (see `notetaker_core::EngineEvent`).
//!
//! It is the only part of the app that links model runtimes written in C++,
//! which is why it is a separate process: it is handed audio and returns
//! text, opens no network connection and writes no file.  Audio is held in
//! memory only until it has been transcribed.
//!
//!   microphone ──▶ voice detection ──▶ speech-to-text ──────────────▶ "Me"
//!   system audio ─▶ voice detection ──▶ speech-to-text ─▶ voiceprint ─▶ "Speaker N"
//!
//! Usage:
//!   notetaker-engine --models DIR [--at SECONDS] [--mic NAME] [--system NAME]
//!   notetaker-engine --models DIR --mic-wav a.wav --system-wav b.wav   (testing)
//!   notetaker-engine --devices                                         (list inputs)
mod capture;

use notetaker_core::{Channel, EngineEvent};
use sherpa_rs::{embedding_manager::EmbeddingManager, silero_vad::{SileroVad, SileroVadConfig},
                speaker_id::{EmbeddingExtractor, ExtractorConfig}, transducer::{TransducerConfig, TransducerRecognizer}};
use std::{collections::VecDeque, io::Write, path::Path, sync::mpsc, time::Instant};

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

struct Lane { vad: SileroVad, pending: Vec<f32>, fed: usize }

impl Lane {
    fn new(models: &Path) -> Result<Self, String> {
        let cfg = SileroVadConfig { model: models.join("silero_vad.onnx").display().to_string(), min_silence_duration: 0.6,
            min_speech_duration: 0.25, max_speech_duration: 20.0, threshold: 0.5, sample_rate: RATE, window_size: WINDOW as i32, ..Default::default() };
        Ok(Lane { vad: SileroVad::new(cfg, 60.0).map_err(|e| format!("voice detection model: {e}"))?, pending: vec![], fed: 0 })
    }
    fn feed(&mut self, samples: &[f32]) {
        self.pending.extend_from_slice(samples);
        self.fed += samples.len();
        let whole = self.pending.len() / WINDOW * WINDOW;
        for chunk in self.pending[..whole].chunks(WINDOW) { self.vad.accept_waveform(chunk.to_vec()) }
        self.pending.drain(..whole);
    }
}

struct Engine {
    asr: TransducerRecognizer,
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
        if samples.len() < RATE as usize / 4 { return }
        let text = self.asr.transcribe(RATE, &samples).trim().to_string();
        if text.is_empty() { return }
        let at = self.offset + start as f32 / RATE as f32;
        let speaker = match chan {
            Channel::Mic => {
                if is_echo(&text, at, &self.heard) { return }
                String::new()
            }
            Channel::System => {
                self.heard.push_back((at, text.clone()));
                if self.heard.len() > 12 { self.heard.pop_front(); }
                self.who(samples.clone())
            }
        };
        let end = (start + samples.len()) as f32 / RATE as f32;
        emit(&EngineEvent::Segment { at, chan, speaker, text });
        let behind = if self.live { self.started.elapsed().as_secs_f32() - end } else { fed as f32 / RATE as f32 - end };
        emit(&EngineEvent::Lag { seconds: behind.max(0.0) });
    }

    /// Match the voice against the voices heard so far in this meeting.
    fn who(&mut self, samples: Vec<f32>) -> String {
        let long_enough = samples.len() >= RATE as usize * 3 / 2;
        let found = self.voices.compute_speaker_embedding(samples, RATE).ok().and_then(|mut emb| {
            if let Some(name) = self.known.search(&emb, 0.45) { return Some(name) }
            if !long_enough { return None }          // too short to tell a new voice from a known one
            self.speakers += 1;
            let name = format!("Speaker {}", self.speakers);
            self.known.add(name.clone(), &mut emb).ok().map(|_| name)
        });
        let name = found.or_else(|| self.last_remote.clone()).unwrap_or_else(|| "Speaker 1".to_string());
        self.last_remote = Some(name.clone());
        name
    }
}

fn main() {
    if std::env::args().any(|a| a == "--devices") { capture::list(); return }
    if let Err(e) = run() { eprintln!("notetaker-engine: {e}"); std::process::exit(1) }
}

fn run() -> Result<(), String> {
    let models = arg("--models").or_else(|| std::env::var("NOTETAKER_MODELS").ok()).ok_or("say where the models are with --models DIR")?;
    let models = Path::new(&models);
    let asr_dir = std::fs::read_dir(models).map_err(|e| format!("{}: {e}", models.display()))?.flatten().map(|e| e.path())
        .find(|p| p.join("tokens.txt").exists()).ok_or("no speech model folder (with tokens.txt) in the models directory")?;
    let pick = |stem: &str| ["int8.onnx", "onnx"].iter().map(|ext| asr_dir.join(format!("{stem}.{ext}"))).find(|p| p.exists())
        .map(|p| p.display().to_string()).ok_or(format!("{stem} model missing in {}", asr_dir.display()));
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(4)) as i32;
    let asr = TransducerRecognizer::new(TransducerConfig { encoder: pick("encoder")?, decoder: pick("decoder")?, joiner: pick("joiner")?,
        tokens: asr_dir.join("tokens.txt").display().to_string(), num_threads: threads, sample_rate: RATE as i32, feature_dim: 80,
        model_type: "nemo_transducer".into(), decoding_method: "greedy_search".into(), ..Default::default() }).map_err(|e| format!("speech model: {e}"))?;
    let voices = EmbeddingExtractor::new(ExtractorConfig { model: models.join("speaker.onnx").display().to_string(), ..Default::default() })
        .map_err(|e| format!("speaker model: {e}"))?;
    let dim = voices.embedding_size as i32;
    let (tx, rx) = mpsc::channel::<Audio>();
    let files = (arg("--mic-wav"), arg("--system-wav"));
    let live = files.0.is_none() && files.1.is_none();
    let _streams = if live { capture::start(tx, arg("--mic"), arg("--system"))? } else { capture::play_files(tx, files.0, files.1)?; vec![] };

    let mut engine = Engine { asr, voices, known: EmbeddingManager::new(dim), speakers: 0, last_remote: None, heard: VecDeque::new(),
        offset: arg("--at").and_then(|s| s.parse().ok()).unwrap_or(0.0), started: Instant::now(), live };
    let mut mic = Lane::new(models)?;
    let mut system = Lane::new(models)?;
    eprintln!("notetaker-engine: listening");
    let drain = |lane: &mut Lane, chan: Channel, engine: &mut Engine| {
        while !lane.vad.is_empty() {
            let seg = lane.vad.front();
            lane.vad.pop();
            engine.segment(chan, seg.start.max(0) as usize, seg.samples, lane.fed);
        }
    };
    for (chan, samples) in rx {
        let lane = if chan == Channel::Mic { &mut mic } else { &mut system };
        lane.feed(&samples);
        drain(lane, chan, &mut engine);
    }
    // Only reached when reading files: finish what is still in the detectors.
    system.vad.flush(); drain(&mut system, Channel::System, &mut engine);
    mic.vad.flush(); drain(&mut mic, Channel::Mic, &mut engine);
    Ok(())
}
