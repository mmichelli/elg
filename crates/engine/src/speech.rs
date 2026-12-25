//! The speech models the engine runs, on sherpa-onnx: finding speech,
//! transcribing it, and telling voices apart.  Each is shaped the way the
//! engine uses it, so the engine reads the same whatever sherpa's API is.

use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig, OfflineTransducerModelConfig, OfflineWhisperModelConfig,
    SileroVadModelConfig, SpeakerEmbeddingExtractor, SpeakerEmbeddingExtractorConfig, VadModelConfig,
    VoiceActivityDetector, Wave};

/// For how many seconds a voice is heard before it counts as speech.  The detector's usual
/// quarter of a second loses a "yes", an "okay", and a "right".
pub const LEAST: f32 = 0.1;

/// Finds where speech starts and stops.
pub struct Vad(VoiceActivityDetector);

/// A piece of speech the detector has finished: where it starts (in samples
/// fed so far) and its audio.
pub struct Piece { pub start: usize, pub samples: Vec<f32> }

impl Vad {
    pub fn new(model: &std::path::Path, rate: u32, window: usize) -> Result<Vad, String> {
        let config = VadModelConfig {
            silero_vad: SileroVadModelConfig { model: Some(model.display().to_string()), threshold: 0.5, min_silence_duration: 0.6,
                min_speech_duration: LEAST, max_speech_duration: 20.0, window_size: window as i32 },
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
pub struct Recognizer { model: OfflineRecognizer, kind: Kind }

enum Kind {
    Transducer,
    /// A Whisper, with the languages it chooses among where it is left to
    /// choose and the meeting names its languages.
    Whisper { among: Option<String> },
}

/// What a Whisper is asked to write.
pub enum Writes<'a> {
    /// One language, which it is told: the Norwegian model.  It writes by
    /// Whisper's rules for times, which have it begin a turn with the moment
    /// its first words are said.  Without them it ended one turn in
    /// twenty-five before it began (8 of 199 in a Norwegian conversation,
    /// 100 of 1,214 seconds of speech), and a smaller model wrote those as
    /// nonsense.  With them it writes six of the eight, and the rest as it
    /// did (36.0% of words wrong against 35.8%), for an eighth more
    /// processor time.
    One(&'a str),
    /// Whichever language a turn is in: one of the meeting's, where it names
    /// any.  Left to choose among all ninety-nine, a small Whisper has
    /// written German and Swedish for English and Norwegian speech.
    Any(&'a [String]),
}

impl Writes<'_> {
    /// How the library is to load a Whisper that writes this.
    fn set_up(&self, encoder: String, decoder: String) -> OfflineWhisperModelConfig {
        let (language, timed) = match self { Writes::One(language) => (*language, true), Writes::Any(_) => ("", false) };
        OfflineWhisperModelConfig { encoder: Some(encoder), decoder: Some(decoder), language: Some(language.to_string()), task: Some("transcribe".into()),
            tail_paddings: -1, enable_segment_timestamps: timed, ..Default::default() }
    }
}

/// How many tokens a Whisper may write for each second of a turn.  The
/// library stops it at six, which cut a quarter of the turns of a Norwegian
/// conversation short (49 to 57 of about 200, of every length); at twelve
/// what is still stopped is a click and a turn the model has lost its way in.
const TOKENS_A_SECOND: &str = "12";

/// The languages a Whisper can write, by the codes its model names them with.
const WHISPER_WRITES: &[&str] = &[
    "af", "am", "ar", "as", "az", "ba", "be", "bg", "bn", "bo", "br", "bs", "ca", "cs", "cy", "da", "de", "el", "en", "es",
    "et", "eu", "fa", "fi", "fo", "fr", "gl", "gu", "ha", "haw", "he", "hi", "hr", "ht", "hu", "hy", "id", "is", "it", "ja",
    "jw", "ka", "kk", "km", "kn", "ko", "la", "lb", "ln", "lo", "lt", "lv", "mg", "mi", "mk", "ml", "mn", "mr", "ms", "mt",
    "my", "ne", "nl", "nn", "no", "oc", "pa", "pl", "ps", "pt", "ro", "ru", "sa", "sd", "si", "sk", "sl", "sn", "so", "sq",
    "sr", "su", "sv", "sw", "ta", "te", "tg", "th", "tk", "tl", "tr", "tt", "uk", "ur", "uz", "vi", "yi", "yo", "zh",
];

/// What a Whisper that chooses a turn's language for itself is left to choose
/// among, in a meeting in `languages`: those of them it can write, each once,
/// as the library takes them.  Nothing where none is listed or none is one
/// it writes: then it chooses among all it has.
fn among(languages: &[String]) -> Option<String> {
    let mut codes: Vec<&str> = Vec::new();
    // The detector's name for Hebrew is an older one.
    for lang in languages.iter().map(|l| if l == "iw" { "he" } else { l.as_str() }) {
        if WHISPER_WRITES.contains(&lang) && !codes.contains(&lang) { codes.push(lang) }
    }
    (!codes.is_empty()).then(|| codes.join(","))
}

impl Recognizer {
    /// The main model: a NeMo transducer (Parakeet).
    pub fn transducer(encoder: String, decoder: String, joiner: String, tokens: String, threads: i32, provider: &str) -> Result<Recognizer, String> {
        let mut config = OfflineRecognizerConfig::default();
        config.model_config.transducer = OfflineTransducerModelConfig { encoder: Some(encoder), decoder: Some(decoder), joiner: Some(joiner) };
        config.model_config.model_type = Some("nemo_transducer".into());
        Self::open(config, tokens, threads, provider, Kind::Transducer)
    }

    /// A Whisper, for what it `writes`: on Elg's own steps where it has them for this model (`lean`), or as it was downloaded.
    pub fn whisper(encoder: String, decoder: String, tokens: String, writes: &Writes, threads: i32, provider: &str) -> Result<Recognizer, String> {
        // Apple's runtime makes its own of a model, and is given the one that was downloaded.
        let lean = if provider.starts_with("cpu") { crate::lean::in_place_of(encoder.as_ref(), decoder.as_ref()) } else { None };
        if let Some((encoder, decoder)) = lean {
            match Self::whisper_in(encoder.display().to_string(), decoder.display().to_string(), tokens.clone(), writes, threads, provider) {
                Ok(model) => return Ok(model),
                Err(_) => eprintln!("elg-engine: {} does not open: the model runs as it was downloaded", encoder.display()),
            }
        }
        Self::whisper_in(encoder, decoder, tokens, writes, threads, provider)
    }

    /// The Whisper in these files.
    fn whisper_in(encoder: String, decoder: String, tokens: String, writes: &Writes, threads: i32, provider: &str) -> Result<Recognizer, String> {
        let mut config = OfflineRecognizerConfig::default();
        config.model_config.whisper = writes.set_up(encoder, decoder);
        let among = match writes { Writes::One(_) => None, Writes::Any(languages) => among(languages) };
        Self::open(config, tokens, threads, provider, Kind::Whisper { among })
    }

    fn open(mut config: OfflineRecognizerConfig, tokens: String, threads: i32, provider: &str, kind: Kind) -> Result<Recognizer, String> {
        config.model_config.tokens = Some(tokens.clone());
        config.model_config.num_threads = threads;
        config.model_config.provider = Some(provider.to_string());
        config.decoding_method = Some("greedy_search".into());
        OfflineRecognizer::create(&config).map(|model| Recognizer { model, kind }).ok_or_else(|| format!("cannot load the speech model beside {tokens}"))
    }

    pub fn transcribe(&self, rate: u32, samples: &[f32]) -> String {
        let stream = self.model.create_stream();
        if let Kind::Whisper { among } = &self.kind {
            stream.set_option("max_tokens_per_second", TOKENS_A_SECOND);
            if let Some(among) = among { stream.set_option("language_candidates", among) }
        }
        stream.accept_waveform(rate as i32, samples);
        self.model.decode(&stream);
        let text = stream.get_result().map(|r| r.text.trim().to_string()).unwrap_or_default();
        let text = said(&text).to_string();
        if matches!(self.kind, Kind::Transducer) { return text }
        // A Whisper that loses its way says one thing until it is stopped.
        let once = crate::repeats::said_once(&text);
        if once.len() < text.len() { eprintln!("elg-engine: what a model said over and over is kept once") }
        once
    }
}

/// What somebody said, of what a model wrote: nothing where it has no word ("-"), or only
/// describes a sound ("[Music]", "(laughing) (laughing)").  A Whisper, here or at a service,
/// has that from the subtitles it learned from, and writes it where nobody says anything.
pub fn said(text: &str) -> &str {
    let mut rest = text;
    while let Some(close) = [('[', ']'), ('(', ')'), ('*', '*')].into_iter().find(|(open, _)| rest.starts_with(*open)).map(|(_, close)| close) {
        // One that is never closed goes on to the end.
        rest = rest[1..].split_once(close).map_or("", |(_, after)| after).trim_start_matches([' ', '.', ',']);
    }
    if rest.chars().any(char::is_alphanumeric) { text } else { "" }
}

/// A voice's signature, for telling people apart.
pub struct Voices(SpeakerEmbeddingExtractor);

impl Voices {
    pub fn new(model: &std::path::Path) -> Result<Voices, String> {
        let config = SpeakerEmbeddingExtractorConfig { model: Some(model.display().to_string()), num_threads: 1, ..Default::default() };
        SpeakerEmbeddingExtractor::create(&config).map(Voices).ok_or_else(|| format!("speaker model: cannot load {}", model.display()))
    }
    pub fn signature(&self, rate: u32, samples: &[f32]) -> Option<Vec<f32>> {
        let stream = self.0.create_stream()?;
        stream.accept_waveform(rate as i32, samples);
        stream.input_finished();
        if !self.0.is_ready(&stream) { return None }
        self.0.compute(&stream)
    }
}

/// A WAV file's samples and their rate.
pub fn read_wav(path: &str) -> Result<(Vec<f32>, u32), String> {
    let wave = Wave::read(path).ok_or_else(|| format!("{path}: cannot read it as a WAV file"))?;
    Ok((wave.samples().to_vec(), wave.sample_rate() as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(languages: &[&str]) -> Vec<String> { languages.iter().map(|l| l.to_string()).collect() }

    /// The three resonances of a mouth that says "ee", and "ah", in hertz.
    const EE: [f32; 3] = [280.0, 2250.0, 2900.0];
    const AH: [f32; 3] = [730.0, 1090.0, 2440.0];

    /// A voice: the pulses of the vocal cords, from so many a second to so many, through a mouth
    /// that goes from one shape to another in each part, which is so many seconds long.
    fn voice((high, low): (f32, f32), parts: &[(f32, [f32; 3], [f32; 3])]) -> Vec<f32> {
        const RATE: f32 = 16_000.0;
        let mouth: Vec<[f32; 3]> = parts.iter().flat_map(|&(seconds, from, to)| {
            let n = (seconds * RATE) as usize;
            (0..n).map(move |i| std::array::from_fn(|k| from[k] + (to[k] - from[k]) * i as f32 / n as f32))
        }).collect();
        let n = mouth.len();
        let mut turned = 0.0f32;
        let mut sound: Vec<f32> = (0..n).map(|i| {
            turned += (high + (low - high) * i as f32 / n as f32) / RATE;
            if turned >= 1.0 { turned -= 1.0; 1.0 } else { 0.0 }
        }).collect();
        for (k, width) in [90.0, 110.0, 170.0].into_iter().enumerate() {
            let r = (-std::f32::consts::PI * width / RATE).exp();
            let (mut one, mut two) = (0.0, 0.0);
            for (x, hertz) in sound.iter_mut().zip(&mouth) {
                let y = *x + 2.0 * r * (std::f32::consts::TAU * hertz[k] / RATE).cos() * one - r * r * two;
                (two, one) = (one, y);
                *x = y;
            }
        }
        let loudest = sound.iter().fold(0.0f32, |a, x| a.max(x.abs()));
        let edge = 0.02 * RATE;
        sound.iter().enumerate().map(|(i, x)| x / loudest * 0.4 * (i.min(n - i) as f32 / edge).min(1.0)).collect()
    }

    fn ah(seconds: f32) -> Vec<f32> { voice((120.0, 120.0), &[(seconds, AH, AH)]) }
    /// "Ja", which is "yeah" to an English ear.
    fn ja() -> Vec<f32> { voice((130.0, 95.0), &[(0.06, EE, EE), (0.12, EE, AH), (0.3, AH, AH)]) }

    /// Run where the models are: `ELG_MODELS=DIR cargo test -p elg-engine`.
    #[test]
    fn a_word_as_short_as_yes_is_heard_and_a_click_is_not() {
        let Some(models) = std::env::var_os("ELG_MODELS") else { return };
        let turns = |sound: Vec<f32>| {
            let vad = Vad::new(&std::path::Path::new(&models).join("silero_vad.onnx"), 16_000, 512).unwrap();
            let quiet = vec![0.0; 16_000];
            for block in [&quiet[..], &sound, &quiet].concat().chunks(512) { vad.accept_waveform(block) }
            std::iter::from_fn(|| vad.next()).count()
        };
        assert_eq!(turns(ah(0.8)), 1);
        assert_eq!(turns(ah(0.2)), 1, "yes, okay, right");
        assert_eq!(turns(ah(0.03)), 0);
    }

    /// Run where the models are, as the one above.
    #[test]
    fn a_whisper_runs_on_elg_s_own_steps_and_as_it_was_downloaded_where_they_do_not_open() {
        let Some(models) = std::env::var_os("ELG_MODELS") else { return };
        for (model, name, writes) in [("sherpa-onnx-whisper-tiny", "tiny", Writes::Any(&[])), ("nb-whisper-small", "nb-whisper-small", Writes::One("no"))] {
            let from = std::path::Path::new(&models).join(model);
            if !from.exists() { eprintln!("{model} is not here to be tried"); continue }
            let folder = tempfile::tempdir().unwrap();
            let [encoder, decoder, tokens] = ["encoder.int8.onnx", "decoder.int8.onnx", "tokens.txt"].map(|part| {
                let file = folder.path().join(format!("{name}-{part}"));
                std::fs::copy(from.join(file.file_name().unwrap()), &file).unwrap();
                file.display().to_string()
            });
            let written = || std::fs::read_dir(folder.path()).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".lean.onnx")).count();
            let whisper = |provider: &str| Recognizer::whisper(encoder.clone(), decoder.clone(), tokens.clone(), &writes, 1, provider);
            let sounds = [ja(), [ja(), vec![0.0; 2500], ja()].concat()];
            let said = |model: &Recognizer| sounds.iter().map(|sound| model.transcribe(16_000, sound)).collect::<Vec<_>>();

            // Apple's runtime makes its own of a model, and is given the one that was downloaded.
            let _ = whisper("coreml");
            assert_eq!(written(), 0, "{model}");

            let opened = whisper("cpu").unwrap();
            assert_eq!(written(), 2, "{model}");
            let (lean_encoder, lean_decoder) = crate::lean::in_place_of(encoder.as_ref(), decoder.as_ref()).unwrap();
            let lean = || Recognizer::whisper_in(lean_encoder.display().to_string(), lean_decoder.display().to_string(), tokens.clone(), &writes, 1, "cpu");
            let downloaded = said(&Recognizer::whisper_in(encoder.clone(), decoder.clone(), tokens.clone(), &writes, 1, "cpu").unwrap());
            assert!(downloaded.iter().all(|text| !text.is_empty()), "{model}: {downloaded:?}");
            assert_eq!(said(&lean().unwrap()), downloaded, "{model}");
            assert_eq!(said(&opened), downloaded, "{model}");

            // The runtime reads no tables from a file that has a second name on the disk.
            std::fs::hard_link(&decoder, folder.path().join("a second name")).unwrap();
            assert!(lean().is_err(), "{model}");
            assert_eq!(said(&whisper("cpu").unwrap()), downloaded, "{model}");
        }
    }

    #[test]
    fn a_sound_that_is_described_is_not_something_said() {
        // What the small Whisper made of a dog, a laugh, a clock, and somebody drinking.
        for sound in ["[Music]", "(Birds chirping)", "(laughing) (laughing)", "[XBOX SOUND].", "*sighs*", "[Ballet's \"Ballet's \"Ballet's \"", "♪ ♪", "-", "..."] {
            assert_eq!(said(sound), "", "{sound}");
        }
        for text in ["Yes. [laughter]", "(Ja) det er greit.", "Five * six is thirty.", "Music.", "42", "はい"] { assert_eq!(said(text), text) }
    }

    #[test]
    fn a_whisper_chooses_among_the_languages_of_the_meeting() {
        assert_eq!(among(&listed(&["no", "en"])).as_deref(), Some("no,en"));
        assert_eq!(among(&listed(&["ja"])).as_deref(), Some("ja"));
    }

    #[test]
    fn a_whisper_told_its_language_begins_each_turn_with_a_time() {
        let told = Writes::One("no").set_up("encoder".into(), "decoder".into());
        assert_eq!(told.language.as_deref(), Some("no"));
        assert!(told.enable_segment_timestamps);
        let free = Writes::Any(&[]).set_up("encoder".into(), "decoder".into());
        assert_eq!(free.language.as_deref(), Some(""), "it chooses");
        assert!(!free.enable_segment_timestamps, "measured on the Norwegian model only");
    }

    #[test]
    fn with_no_language_listed_a_whisper_chooses_among_all_it_has() {
        assert_eq!(among(&[]), None);
    }

    #[test]
    fn a_language_is_offered_once_and_by_the_code_whisper_knows_it_by() {
        // The library makes nothing of a turn whose list names a language twice, or one it does not know.
        assert_eq!(among(&listed(&["no", "en", "no"])).as_deref(), Some("no,en"));
        assert_eq!(among(&listed(&["iw", "en", "he"])).as_deref(), Some("he,en"), "the detector calls Hebrew iw");
        assert_eq!(among(&listed(&["ceb", "en", "gv"])).as_deref(), Some("en"));
        assert_eq!(among(&listed(&["ceb", "eo"])), None, "none of them is one it writes: it chooses among all");
    }

    #[test]
    fn the_languages_a_whisper_writes_are_the_ninety_nine_its_model_names() {
        assert_eq!(WHISPER_WRITES.len(), 99);
        assert!(WHISPER_WRITES.windows(2).all(|w| w[0] < w[1]), "in order, each once");
        for known in ["en", "no", "nn", "he", "haw", "zh", "jw"] { assert!(WHISPER_WRITES.contains(&known), "{known}") }
        for unknown in ["iw", "ceb", "eo", "gv", ""] { assert!(!WHISPER_WRITES.contains(&unknown), "{unknown}") }
    }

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
