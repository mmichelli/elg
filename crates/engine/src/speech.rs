//! The speech models the engine runs, on sherpa-onnx: finding speech,
//! transcribing it, and telling voices apart.  Each is shaped the way the
//! engine uses it, so the engine reads the same whatever sherpa's API is.

use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig, OfflineTransducerModelConfig, OfflineWhisperModelConfig,
    SileroVadModelConfig, SpeakerEmbeddingExtractor, SpeakerEmbeddingExtractorConfig, SpeakerEmbeddingManager, VadModelConfig,
    VoiceActivityDetector, Wave};

/// Finds where speech starts and stops.
pub struct Vad(VoiceActivityDetector);

/// A piece of speech the detector has finished: where it starts (in samples
/// fed so far) and its audio.
pub struct Piece { pub start: usize, pub samples: Vec<f32> }

impl Vad {
    pub fn new(model: &std::path::Path, rate: u32, window: usize) -> Result<Vad, String> {
        let config = VadModelConfig {
            silero_vad: SileroVadModelConfig { model: Some(model.display().to_string()), threshold: 0.5, min_silence_duration: 0.6,
                min_speech_duration: 0.25, max_speech_duration: 20.0, window_size: window as i32 },
            sample_rate: rate as i32, num_threads: 1, ..Default::default()
        };
        VoiceActivityDetector::create(&config, 60.0).map(Vad).ok_or_else(|| format!("voice detection model: cannot load {}", model.display()))
    }
    pub fn accept_waveform(&self, samples: &[f32]) { self.0.accept_waveform(samples) }
    pub fn is_speech(&self) -> bool { self.0.detected() }
    pub fn flush(&self) { self.0.flush() }
    /// The next finished piece, taken off the queue.
    pub fn next(&self) -> Option<Piece> {
        if self.0.is_empty() { return None }
        let seg = self.0.front()?;
        let piece = Piece { start: seg.start().max(0) as usize, samples: seg.samples().to_vec() };
        self.0.pop();
        Some(piece)
    }
}

/// The runtime's worker threads normally spin, waiting for more work, after
/// each step.  The main model is three models, each with its own threads,
/// that spin between every word: three times the processor for the same
/// transcript.  Told to sleep instead, it costs a third, and the transcript
/// is a fraction of a second later.
///
/// The runtime also keeps a pool of memory as large as the longest turn it
/// has transcribed, for the rest of the meeting.  Without the pool the same
/// meeting needs a fifth less memory, for the same processor time and the
/// same transcript, so it is switched off.
///
/// sherpa takes the settings from a file named with the provider
/// ("cpu:FILE"); it is written into `dir`.
///
/// `on` says what runs the speech models.  `Cpu` is the processor, on every
/// computer.  `CoreMl` hands what it can to Apple's own runtime, which may
/// use a Mac's graphics chip and neural engine; where it is not to be had
/// the runtime says so and uses the processor.
///
/// `asked` are settings for that runtime given on the command line, to try
/// it out ("ModelFormat=NeuralNetwork"); without any, its newer model format
/// on any chip the Mac has.
pub fn calm_cpu(dir: &std::path::Path, on: RunsOn, asked: &[&str]) -> Result<String, String> {
    let file = dir.join(format!("elg-onnx-runtime-{}.config", std::process::id()));
    let mut settings = String::from("SessionConfig.session.intra_op.allow_spinning=0\nSessionConfig.session.inter_op.allow_spinning=0\nEnableCpuMemArena=0\n");
    let usual: &[&str] = if on == RunsOn::CoreMl { &["ModelFormat=MLProgram", "MLComputeUnits=ALL"] } else { &[] };
    for setting in if asked.is_empty() { usual } else { asked } { settings.push_str(setting); settings.push('\n') }
    std::fs::write(&file, settings).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(format!("{}:{}", on.provider(), file.display()))
}

/// What runs the speech models.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum RunsOn {
    #[default]
    Cpu,
    CoreMl,
}

impl RunsOn {
    /// As named on the command line: `--provider cpu` or `--provider coreml`.
    pub fn named(name: &str) -> Option<RunsOn> {
        match name.trim().to_lowercase().as_str() {
            "cpu" => Some(RunsOn::Cpu),
            "coreml" => Some(RunsOn::CoreMl),
            _ => None,
        }
    }

    fn provider(self) -> &'static str {
        match self { RunsOn::Cpu => "cpu", RunsOn::CoreMl => "coreml" }
    }
}

/// The file calm_cpu wrote, removed when the engine is done.
pub fn calm_cpu_done(dir: &std::path::Path) {
    let _ = std::fs::remove_file(dir.join(format!("elg-onnx-runtime-{}.config", std::process::id())));
}

/// Speech to text.
pub struct Recognizer(OfflineRecognizer);

impl Recognizer {
    /// The main model: a NeMo transducer (Parakeet).
    pub fn transducer(encoder: String, decoder: String, joiner: String, tokens: String, threads: i32, provider: &str) -> Result<Recognizer, String> {
        let mut config = OfflineRecognizerConfig::default();
        config.model_config.transducer = OfflineTransducerModelConfig { encoder: Some(encoder), decoder: Some(decoder), joiner: Some(joiner) };
        config.model_config.model_type = Some("nemo_transducer".into());
        Self::open(config, tokens, threads, provider)
    }

    /// A Whisper, writing `language` ("" to let it choose).
    pub fn whisper(encoder: String, decoder: String, tokens: String, language: &str, threads: i32, provider: &str) -> Result<Recognizer, String> {
        let mut config = OfflineRecognizerConfig::default();
        config.model_config.whisper = OfflineWhisperModelConfig { encoder: Some(encoder), decoder: Some(decoder),
            language: Some(language.to_string()), task: Some("transcribe".into()), tail_paddings: -1, ..Default::default() };
        Self::open(config, tokens, threads, provider)
    }

    fn open(mut config: OfflineRecognizerConfig, tokens: String, threads: i32, provider: &str) -> Result<Recognizer, String> {
        config.model_config.tokens = Some(tokens.clone());
        config.model_config.num_threads = threads;
        config.model_config.provider = Some(provider.to_string());
        config.decoding_method = Some("greedy_search".into());
        OfflineRecognizer::create(&config).map(Recognizer).ok_or_else(|| format!("cannot load the speech model beside {tokens}"))
    }

    pub fn transcribe(&self, rate: u32, samples: &[f32]) -> String {
        let stream = self.0.create_stream();
        stream.accept_waveform(rate as i32, samples);
        self.0.decode(&stream);
        stream.get_result().map(|r| r.text.trim().to_string()).unwrap_or_default()
    }
}

/// A voice's signature, for telling people apart.
pub struct Voices(SpeakerEmbeddingExtractor);

impl Voices {
    pub fn new(model: &std::path::Path) -> Result<Voices, String> {
        let config = SpeakerEmbeddingExtractorConfig { model: Some(model.display().to_string()), num_threads: 1, ..Default::default() };
        SpeakerEmbeddingExtractor::create(&config).map(Voices).ok_or_else(|| format!("speaker model: cannot load {}", model.display()))
    }
    pub fn dim(&self) -> usize { self.0.dim() as usize }
    pub fn signature(&self, rate: u32, samples: &[f32]) -> Option<Vec<f32>> {
        let stream = self.0.create_stream()?;
        stream.accept_waveform(rate as i32, samples);
        stream.input_finished();
        if !self.0.is_ready(&stream) { return None }
        self.0.compute(&stream)
    }
}

/// The voices heard or named so far.
pub struct Known(SpeakerEmbeddingManager);

impl Known {
    pub fn new(dim: usize) -> Result<Known, String> {
        SpeakerEmbeddingManager::create(dim as i32).map(Known).ok_or_else(|| "speaker list: cannot start".to_string())
    }
    pub fn add(&self, name: &str, signature: &[f32]) -> bool { self.0.add(name, signature) }
    pub fn search(&self, signature: &[f32], threshold: f32) -> Option<String> { self.0.search(signature, threshold) }
}

/// A WAV file's samples and their rate.
pub fn read_wav(path: &str) -> Result<(Vec<f32>, u32), String> {
    let wave = Wave::read(path).ok_or_else(|| format!("{path}: cannot read it as a WAV file"))?;
    Ok((wave.samples().to_vec(), wave.sample_rate() as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_runtime_is_told_to_let_idle_threads_sleep_and_to_keep_no_pool_of_memory() {
        let t = tempfile::tempdir().unwrap();
        let provider = calm_cpu(t.path(), RunsOn::Cpu, &[]).unwrap();
        let (name, file) = provider.split_once(':').unwrap();
        assert_eq!(name, "cpu");
        let settings = std::fs::read_to_string(file).unwrap();
        assert!(settings.contains("SessionConfig.session.intra_op.allow_spinning=0"), "{settings}");
        assert!(settings.contains("SessionConfig.session.inter_op.allow_spinning=0"), "{settings}");
        assert!(settings.lines().any(|l| l == "EnableCpuMemArena=0"), "{settings}");
        calm_cpu_done(t.path());
        assert!(!std::path::Path::new(file).exists());
    }

    #[test]
    fn a_mac_can_be_asked_to_run_the_speech_models_on_its_own_runtime() {
        assert_eq!((RunsOn::named("CoreML"), RunsOn::named("cpu"), RunsOn::named("cuda")), (Some(RunsOn::CoreMl), Some(RunsOn::Cpu), None));
        let t = tempfile::tempdir().unwrap();
        let provider = calm_cpu(t.path(), RunsOn::CoreMl, &[]).unwrap();
        let (name, file) = provider.split_once(':').unwrap();
        assert_eq!(name, "coreml");
        let settings = std::fs::read_to_string(file).unwrap();
        // Idle threads still sleep, and the model goes to Apple's runtime in its newer format, on any chip it has.
        assert!(settings.contains("allow_spinning=0") && settings.contains("ModelFormat=MLProgram") && settings.contains("MLComputeUnits=ALL"), "{settings}");
        assert!(!std::fs::read_to_string(calm_cpu(t.path(), RunsOn::Cpu, &[]).unwrap().split_once(':').unwrap().1).unwrap().contains("MLComputeUnits"));
        // Settings of one's own take the place of the usual ones.
        let tried = std::fs::read_to_string(calm_cpu(t.path(), RunsOn::CoreMl, &["ModelFormat=NeuralNetwork"]).unwrap().split_once(':').unwrap().1).unwrap();
        assert!(tried.contains("ModelFormat=NeuralNetwork") && !tried.contains("MLProgram") && tried.contains("allow_spinning=0"), "{tried}");
    }
}
