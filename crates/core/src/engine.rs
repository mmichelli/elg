//! The transcription engine runs in a separate helper process (spec
//! assumption A6) and talks to the app in JSON lines on its standard output.
//! Anything that can produce these lines can be the engine.
use crate::meeting::Channel;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum EngineEvent {
    /// One finished piece of speech, in order.
    Segment {
        at: f32, chan: Channel, #[serde(default)] speaker: String, text: String,
        /// The language that was spoken, as a two-letter code; empty if not known.
        #[serde(default)] lang: String,
    },
    /// A voice not heard before was given the label `speaker`; this is its
    /// signature (a list of numbers describing the voice, not audio).
    Voice { speaker: String, signature: Vec<f32> },
    /// The diarizer changed its mind about who said segment `index` (0-based).
    Speaker { index: usize, speaker: String },
    /// Somebody started (`on`) or stopped talking on a channel, `at` seconds into the meeting.
    /// `speaker` is filled in as soon as the voice is recognised, while they are still talking.
    Talking { chan: Channel, on: bool, at: f32, #[serde(default)] speaker: String },
    /// How far behind the microphone the transcript is, in seconds.
    Lag { seconds: f32 },
}

impl EngineEvent {
    pub fn parse(line: &str) -> Option<Self> {
        serde_json::from_str(line.trim()).ok()
    }
}

/// How the app starts the engine.  `configured` is a command line (split on
/// tabs if it contains any, otherwise on spaces); `done` is the number of
/// segments already delivered and `at` the meeting time so far, so that a
/// resumed recording carries on where it stopped.
pub fn command(configured: &str, done: usize, at: f32) -> Option<std::process::Command> {
    let mut parts: Vec<&str> = if configured.contains('\t') { configured.split('\t').collect() } else { configured.split_whitespace().collect() };
    parts.retain(|p| !p.is_empty());
    let (program, args) = parts.split_first()?;
    let mut c = std::process::Command::new(program);
    c.args(args).arg("--from").arg(done.to_string()).arg("--at").arg(format!("{at:.1}"));
    Some(c)
}

/// The engine shipped with the app: used when nothing else is configured,
/// the program sits next to the app, and the speech models are installed.
pub fn bundled(models: &std::path::Path, how: &Transcriber) -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let engine = exe.parent()?.join(if cfg!(windows) { "notetaker-engine.exe" } else { "notetaker-engine" });
    let has_models = std::fs::read_dir(models).ok()?.flatten().any(|e| e.path().join("tokens.txt").exists());
    (engine.exists() && has_models).then(|| {
        let mut parts = vec![engine.display().to_string(), "--models".into(), models.display().to_string()];
        if let Some(data) = models.parent() { parts.extend(["--voices".to_string(), crate::voices::VoiceBook::path(data).display().to_string()]) }
        parts.extend(how.args());
        parts.join("\t")
    })
}

/// True when the speech models are in `models`.
pub fn has_models(models: &std::path::Path) -> bool {
    std::fs::read_dir(models).is_ok_and(|d| d.flatten().any(|e| e.path().join("tokens.txt").exists()))
        && models.join("silero_vad.onnx").exists() && models.join("speaker.onnx").exists()
}

/// The command that downloads the speech models into `models`: a script
/// shipped with the app, run only when the user asks.  It fetches the
/// models from their publishers on GitHub and sends nothing.  `None` when
/// the app was built without the script or without the engine.
pub fn fetch_models(models: &std::path::Path) -> Option<std::process::Command> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    if !dir.join(if cfg!(windows) { "notetaker-engine.exe" } else { "notetaker-engine" }).exists() { return None }
    let script = if cfg!(windows) { "get-models.ps1" } else { "get-models.sh" };
    let found = [dir.join(script), dir.join("../Resources").join(script), dir.join("../share/notetaker").join(script)].into_iter().find(|p| p.exists())?;
    let mut c = if cfg!(windows) {
        let mut c = std::process::Command::new("powershell");
        c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]);
        c
    } else { std::process::Command::new("bash") };
    c.arg(found).arg(models);
    // With a language other than English set, also the notes model for other languages.
    if models.parent().is_some_and(|d| Transcriber::load(d).languages.iter().any(|l| l != "en")) { c.arg("any"); }
    Some(c)
}

/// The microphones and other audio inputs the engine can listen to, by
/// name.  Empty when the engine is not installed next to the app.
pub fn inputs() -> Vec<String> {
    let Some(engine) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join(if cfg!(windows) { "notetaker-engine.exe" } else { "notetaker-engine" }))) else { return vec![] };
    let Ok(out) = std::process::Command::new(engine).arg("--devices").stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output() else { return vec![] };
    let mut names: Vec<String> = String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| l.strip_prefix("input")).map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty() && !n.to_lowercase().starts_with("monitor of")).collect();
    names.dedup();
    names
}

/// How the transcriber is set up.  One file, `transcriber.json` in the app's
/// data folder, the same on every platform:
///
/// ```json
/// { "languages": ["en", "no"], "model": "", "microphone": "", "system_audio": "", "tell_speakers_apart": true,
///   "echo_cancelling": true, "noise_removal": false }
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Transcriber {
    /// The languages spoken in your meetings, as two-letter codes.  Empty
    /// means "any".  One language switches language detection off; several
    /// make the detector choose only among them, which avoids wrong guesses.
    pub languages: Vec<String>,
    /// Name of the speech-model folder to prefer; empty picks automatically.
    pub model: String,
    /// Part of the microphone's name; empty is the system default.
    pub microphone: String,
    /// Part of the name of the source that carries what the computer plays;
    /// empty finds it automatically, "off" transcribes the microphone only.
    pub system_audio: String,
    /// Tell remote speakers apart by voice ("Speaker 1", "Speaker 2", ...).
    pub tell_speakers_apart: bool,
    /// Remove the other people's voices from the microphone when they come
    /// out of your loudspeakers, so they are not written down twice.
    pub echo_cancelling: bool,
    /// Turn down steady background noise (fans, traffic) on the microphone.
    /// Off unless you ask: the speech model copes with noise by itself and
    /// is slightly more accurate on the untouched microphone.
    pub noise_removal: bool,
    /// Your calendar: an .ics file, or the private address of one.  The
    /// meeting's title and people are taken from it.  Empty for none.
    pub calendar: String,
    /// Offer to take notes when a call app starts using the microphone.
    pub offer_on_call: bool,
}

impl Default for Transcriber {
    fn default() -> Self {
        Transcriber { languages: vec![], model: String::new(), microphone: String::new(), system_audio: String::new(), tell_speakers_apart: true, echo_cancelling: true, noise_removal: false, calendar: String::new(), offer_on_call: true }
    }
}

impl Transcriber {
    /// Read the settings, writing the defaults the first time so there is a file to edit.
    pub fn load(data_dir: &std::path::Path) -> Self {
        let path = data_dir.join("transcriber.json");
        match std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Transcriber>(&b).ok()) {
            Some(t) => t.cleaned(),
            None => {
                let t = Transcriber::default();
                if !path.exists() {
                    let _ = std::fs::create_dir_all(data_dir);
                    let _ = crate::write_atomic(&path, &serde_json::to_vec_pretty(&t).expect("settings serialise"));
                }
                t
            }
        }
    }
    /// Keep the settings; they are used from the next time a recording starts.
    pub fn save(&self, data_dir: &std::path::Path) -> std::io::Result<()> {
        std::fs::create_dir_all(data_dir)?;
        crate::write_atomic(&data_dir.join("transcriber.json"), &serde_json::to_vec_pretty(&self.clone().cleaned()).expect("settings serialise"))
    }
    fn cleaned(mut self) -> Self {
        self.languages = self.languages.iter().map(|l| l.trim().to_lowercase()).filter(|l| l.len() == 2 && l.chars().all(|c| c.is_ascii_lowercase())).collect();
        self.languages.dedup();
        self
    }
    /// The settings as engine arguments.
    pub fn args(&self) -> Vec<String> {
        let mut a = vec![];
        let mut put = |flag: &str, value: &str| if !value.trim().is_empty() { a.push(flag.to_string()); a.push(value.trim().to_string()) };
        put("--languages", &self.languages.join(","));
        put("--model", &self.model);
        put("--mic", &self.microphone);
        put("--system", &self.system_audio);
        if !self.tell_speakers_apart { a.push("--one-remote-speaker".into()) }
        if !self.echo_cancelling { a.push("--no-echo-cancelling".into()) }
        if self.noise_removal { a.push("--noise-removal".into()) }
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_file_is_created_read_and_turned_into_arguments() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(Transcriber::load(t.path()), Transcriber::default());
        assert!(Transcriber::default().args().is_empty());
        std::fs::write(t.path().join("transcriber.json"), r#"{"languages":["EN"," no ","english"],"system_audio":"off","tell_speakers_apart":false}"#).unwrap();
        let s = Transcriber::load(t.path());
        assert_eq!(s.languages, vec!["en", "no"]);
        assert_eq!(s.args(), vec!["--languages", "en,no", "--system", "off", "--one-remote-speaker"]);
        let old = r#"{"event":"segment","at":1.0,"chan":"mic","text":"hi"}"#;
        assert_eq!(EngineEvent::parse(old), Some(EngineEvent::Segment { at: 1.0, chan: Channel::Mic, speaker: String::new(), text: "hi".into(), lang: String::new() }));
    }
}
