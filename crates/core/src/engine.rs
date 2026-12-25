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
    /// The words so far of a turn somebody on `chan` is still in the middle of,
    /// which began `at` seconds into the meeting: to show, never to keep.  The
    /// turn is still answered by its `Segment` (or `Nothing`), which takes
    /// their place.  Empty words: there is nothing to show any more.
    Saying { chan: Channel, at: f32, #[serde(default)] speaker: String, text: String },
    /// How far behind the microphone the transcript is, in seconds.
    Lag { seconds: f32 },
    /// A piece of speech was heard on `chan` and is being transcribed (spec:
    /// Capture).  Every one is answered, in order, by one `Segment` or `Nothing`.
    Heard { chan: Channel },
    /// The piece of speech heard last on `chan` held no words: noise, or the
    /// call heard again through the microphone (spec: Hush).
    Nothing { chan: Channel },
    /// The transcription service did not answer, and the models on this computer
    /// have taken over.  Told once in a meeting, for the user to know.
    FellBack { why: String },
    /// A side gives no sound at all (`on`), or gives sound again: every sample of it is zero,
    /// or none arrives, as from a microphone muted at the headset or the computer, a call in
    /// which nothing plays, and a device that has gone.  Told once it has lasted ten seconds,
    /// with `at` the moment into the meeting that it began, and at the first sound after.
    Silent { chan: Channel, on: bool, at: f32 },
    /// How loud the microphone is now, from 0 (a quiet room) to 1: only while it is tried
    /// (`LEVELS`, `SOUND_CHECK`), ten times a second.
    Level { level: f32 },
    /// Asked to stop, the engine has answered everything it heard and is done.
    Done,
}

impl EngineEvent {
    pub fn parse(line: &str) -> Option<Self> {
        serde_json::from_str(line.trim()).ok()
    }
}

/// The argument that starts an engine with the transcript already looked at.
pub const WATCHED: &str = "--live";

/// The argument that makes an engine also tell how loud the microphone is.
pub const LEVELS: &str = "--levels";
/// The argument that starts an engine that only does that: it needs no models.
pub const SOUND_CHECK: &str = "--sound-check";
/// Listen for so many seconds, and play back what came in.
pub const HEAR: &str = "--hear";

/// Tell a running engine whether the user is looking at the transcript.  Only
/// then does it report words while they are being said (`Saying`): that is
/// more work for it, and nobody would see them otherwise.
pub fn watch(engine: &mut impl std::io::Write, on: bool) -> std::io::Result<()> {
    writeln!(engine, "live {}", if on { "on" } else { "off" })?;
    engine.flush()
}

/// Languages by the names people type for them, in English, Norwegian and the
/// language itself: the ones the speech models here write.
const LANGUAGE_NAMES: &[(&str, &[&str])] = &[
    ("no", &["norwegian", "norsk", "bokmål", "bokmal", "nynorsk", "nb", "nn"]), ("en", &["english", "engelsk"]),
    ("sv", &["swedish", "svensk", "svenska"]), ("da", &["danish", "dansk"]), ("fi", &["finnish", "finsk", "suomi"]),
    ("de", &["german", "tysk", "deutsch"]), ("fr", &["french", "fransk", "français", "francais"]),
    ("es", &["spanish", "spansk", "español", "espanol"]), ("it", &["italian", "italiensk", "italiano"]),
    ("nl", &["dutch", "nederlandsk", "nederlands"]), ("pl", &["polish", "polsk", "polski"]),
    ("pt", &["portuguese", "portugisisk", "português", "portugues"]), ("uk", &["ukrainian", "ukrainsk"]),
    ("ru", &["russian", "russisk"]), ("et", &["estonian", "estisk", "eesti"]), ("lv", &["latvian", "latvisk"]),
    ("lt", &["lithuanian", "litauisk"]), ("cs", &["czech", "tsjekkisk"]), ("sk", &["slovak", "slovakisk"]),
    ("hu", &["hungarian", "ungarsk", "magyar"]), ("ro", &["romanian", "rumensk"]), ("bg", &["bulgarian", "bulgarsk"]),
    ("el", &["greek", "gresk"]), ("hr", &["croatian", "kroatisk"]), ("sl", &["slovenian", "slovensk"]), ("mt", &["maltese", "maltesisk"]),
];

/// Languages as they are shown to the user: by name where one is known ("Norwegian, English").
pub fn languages_shown(codes: &[String]) -> String {
    codes.iter().map(|code| match LANGUAGE_NAMES.iter().find(|(c, _)| c == code) {
        Some((_, names)) => { let mut letters = names[0].chars(); letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect()) }
        None => code.clone(),
    }).collect::<Vec<_>>().join(", ")
}

/// A language by name in the language Elg speaks: "Norwegian", or "norsk".
fn language_name(code: &str) -> String {
    let own = usize::from(crate::words::language() == "nb");
    LANGUAGE_NAMES.iter().find(|(c, _)| *c == code).and_then(|(_, names)| names.get(own)).map_or_else(|| code.to_string(), |name| if own == 1 { name.to_string() } else { capital(name) })
}

/// Languages as somebody would say them: "Norwegian and English", or "Norsk og engelsk".
pub fn languages_said(codes: &[String]) -> String {
    let names: Vec<String> = codes.iter().map(|code| language_name(code)).collect();
    capital(&match names.split_last() {
        Some((last, before)) if !before.is_empty() => crate::words::fill("{some} and {last}", &[("some", &before.join(", ")), ("last", last)]),
        _ => names.concat(),
    })
}

fn capital(word: &str) -> String { let mut letters = word.chars(); letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect()) }

/// Countries where one of the languages above is what most people speak.
const SPOKEN_IN: &[(&str, &str)] = &[("NO", "no"), ("SJ", "no"), ("SE", "sv"), ("DK", "da"), ("FI", "fi"), ("DE", "de"), ("AT", "de"), ("FR", "fr"), ("ES", "es"), ("IT", "it"), ("NL", "nl"),
    ("PL", "pl"), ("PT", "pt"), ("BR", "pt"), ("UA", "uk"), ("EE", "et"), ("LV", "lv"), ("LT", "lt"), ("CZ", "cs"), ("SK", "sk"), ("HU", "hu"), ("RO", "ro"), ("BG", "bg"), ("GR", "el"), ("HR", "hr"), ("SI", "sl"), ("MT", "mt")];

/// The language besides English that is probably spoken here, from how the computer is set up:
/// "nb_NO.UTF-8", or "en-NO" for an English computer in Norway.  A language chosen counts before a country.
pub fn spoken_here(settings: &[String]) -> Option<&'static str> {
    let parts = |setting: &str| setting.split(['.', '@']).next().unwrap_or_default().split(['-', '_']).map(str::trim).map(str::to_string).collect::<Vec<_>>();
    let language = settings.iter().find_map(|s| {
        let code = language_code(parts(s).first()?)?;
        LANGUAGE_NAMES.iter().map(|(c, _)| *c).find(|c| *c == code && *c != "en")
    });
    language.or_else(|| settings.iter().find_map(|s| parts(s).iter().skip(1).find_map(|p| SPOKEN_IN.iter().find(|(country, _)| country == p).map(|(_, code)| *code))))
}

/// How this computer is set up, as the system tells every program.
pub fn computer() -> Vec<String> {
    ["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG", "LC_TIME", "LC_MONETARY", "LC_PAPER", "LC_MEASUREMENT"].into_iter().filter_map(|name| std::env::var(name).ok())
        .flat_map(|v| v.split(':').map(str::to_string).collect::<Vec<_>>()).filter(|v| !v.is_empty()).collect()
}

/// The two-letter code of a language given by its code or its name ("no",
/// "Norwegian", "norsk").  None for what is neither.
pub fn language_code(typed: &str) -> Option<String> {
    let typed = typed.trim().to_lowercase();
    // "nb-NO", "en_US.UTF-8": the language is what stands before the country.
    let typed = match typed.split_once(['-', '_']) {
        Some((language, _)) if (2..=3).contains(&language.len()) && language.bytes().all(|b| b.is_ascii_lowercase()) => language.to_string(),
        _ => typed,
    };
    if let Some((code, _)) = LANGUAGE_NAMES.iter().find(|(code, names)| *code == typed || names.contains(&typed.as_str())) { return Some(code.to_string()) }
    // Any other code a Whisper knows is passed on.
    WHISPER_LANGUAGES.split(' ').any(|code| code == typed).then_some(typed)
}

/// The two-letter codes of the languages the general speech model (Whisper) transcribes.
const WHISPER_LANGUAGES: &str = "en zh de es ru ko fr ja pt tr pl ca nl ar sv it id hi fi vi he uk el ms cs ro da hu ta no th ur hr bg lt la mi ml cy sk te fa lv bn sr az sl kn et mk br eu is hy ne mn bs kk sq sw gl mr pa si km sn yo so af oc ka be tg sd gu am yi lo uz fo ht ps tk nn mt sa lb my bo tl mg as tt ln ha ba jw su";

/// Words that join languages in a list, and are none themselves.
const JOINING: &[&str] = &["and", "og", "or", "eller", "&", "+"];

/// The languages in what somebody typed ("Norwegian, en"), as codes, each
/// once and in their order; and the words that are no language Elg knows.
pub fn languages_from(typed: &str) -> (Vec<String>, Vec<String>) {
    let (mut kept, mut not) = (Vec::<String>::new(), vec![]);
    for word in typed.split([',', ';', '/', ' ', '\n']).map(str::trim).filter(|w| !w.is_empty() && !JOINING.contains(&w.to_lowercase().as_str())) {
        match language_code(word) {
            Some(code) => if !kept.contains(&code) { kept.push(code) },
            None => not.push(word.to_lowercase()),
        }
    }
    (kept, not)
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
    // Each turn needs memory for a moment, as much as it is long.  Linux's C library learns to keep such
    // blocks instead of giving them back, and after an hour of talk holds 300 MB and more that nobody
    // uses.  With a fixed limit, blocks of 4 MB and up go back at once.  Other systems do not read these.
    for limit in ["MALLOC_MMAP_THRESHOLD_", "MALLOC_TRIM_THRESHOLD_"] { c.env(limit, (4 << 20).to_string()); }
    Some(c)
}

/// The minutes of a meeting still to be transcribed, when it is worth a word: none for the last seconds.
pub fn minutes_left(lag: f32) -> Option<u32> { (lag >= 60.0).then(|| (lag / 60.0).ceil() as u32) }

/// Where the engine keeps sound that waits, encrypted, when the computer is far behind.
pub fn waiting_dir(data: &std::path::Path) -> std::path::PathBuf { data.join("waiting") }

/// Take away what a power cut may have left there; nobody could read it any more.
/// Files that another engine still has open stay: they have no name, or Windows holds on to them.
pub fn clear_waiting(dir: &std::path::Path) {
    for left in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if left.file_type().is_ok_and(|t| t.is_file()) { let _ = std::fs::remove_file(left.path()); }
    }
}

/// Given to the engine when the meeting is held with everyone in the room: it
/// tells the microphone's voices apart too, instead of writing them all as you.
pub const IN_ROOM: &str = "--in-room";

/// The engine's program, when it is installed next to the app.
pub fn beside() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join(if cfg!(windows) { "elg-engine.exe" } else { "elg-engine" })).filter(|p| p.exists())
}

/// The engine shipped with the app: used when nothing else is configured,
/// the program sits next to the app, and the speech models are installed.
pub fn bundled(models: &std::path::Path, how: &Transcriber) -> Option<String> {
    let engine = beside()?;
    let has_models = std::fs::read_dir(models).ok()?.flatten().any(|e| e.path().join("tokens.txt").exists());
    // With a service transcribing, only the two small models that find speech and tell voices apart are needed.
    let service = models.parent().and_then(|data| how.service_args(data));
    let has_models = if service.is_some() { has_small_models(models) } else { has_models };
    has_models.then(|| {
        let mut parts = vec![engine.display().to_string(), "--models".into(), models.display().to_string()];
        if let Some(data) = models.parent() { parts.extend(voices(data)) }
        parts.extend(service.unwrap_or_default());
        parts.extend(how.args());
        parts.join("\t")
    })
}

/// Where the engine finds the voices known already: those of the people the user has named,
/// and those of the meeting that is on.
fn voices(data: &std::path::Path) -> Vec<String> {
    let files = [("--voices", crate::voices::VoiceBook::path(data)), ("--meeting", crate::Meeting::path(data))];
    files.into_iter().flat_map(|(name, file)| [name.to_string(), file.display().to_string()]).collect()
}

/// True when the models that transcription needs are in `models`: all the
/// speech models, or only the two small ones when a service transcribes.
pub fn has_models(models: &std::path::Path) -> bool {
    let service = models.parent().is_some_and(|data| Transcriber::load(data).service_args(data).is_some());
    has_small_models(models) && (service || std::fs::read_dir(models).is_ok_and(|d| d.flatten().any(|e| e.path().join("tokens.txt").exists())))
}

/// The models that find where speech is and tell voices apart.  They stay
/// on this computer whoever transcribes.
fn has_small_models(models: &std::path::Path) -> bool { models.join("silero_vad.onnx").exists() && models.join("speaker.onnx").exists() }

fn speech_key_file(data: &std::path::Path) -> std::path::PathBuf { data.join("speech-key") }

/// Whether a key for the transcription service is kept.
pub fn has_speech_key(data: &std::path::Path) -> bool { std::fs::metadata(speech_key_file(data)).is_ok_and(|m| m.len() > 0) }

/// Keep the transcription service's API key, in a file only the user can
/// read ("" forgets it).  It is kept as the header `curl` sends, so the key
/// is read from the file and is never on a command line.
pub fn set_speech_key(data: &std::path::Path, key: &str) -> std::io::Result<()> {
    crate::writer::keep_secret(&speech_key_file(data), key, "authorization: Bearer ")
}

/// The command that downloads the speech models into `models`: a script
/// shipped with the app, run only when the user asks.  It fetches the
/// models from their publishers on GitHub and sends nothing.  `None` when
/// the app was built without the script or without the engine.
pub fn fetch_models(models: &std::path::Path) -> Option<std::process::Command> {
    let engine = beside()?;
    let dir = engine.parent()?;
    let script = if cfg!(windows) { "get-models.ps1" } else { "get-models.sh" };
    let found = [dir.join(script), dir.join("../Resources").join(script), dir.join("../share/elg").join(script)].into_iter().find(|p| p.exists())?;
    let mut c = if cfg!(windows) {
        let mut c = std::process::Command::new("powershell");
        c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]);
        c
    } else { std::process::Command::new("bash") };
    c.arg(found).arg(models);
    // Nothing big is needed when a service transcribes and the notes are not written here.
    if models.parent().is_some_and(|d| !Transcriber::load(d).local() && !crate::writer::By::load(d).local()) { c.arg("light"); }
    // Where Norwegian may be spoken, also the speech model for it (spec promise 27a).
    else if models.parent().is_some_and(|d| Transcriber::load(d).hears_norwegian()) { c.arg("any"); }
    // The notes model only where the notes are written with it (spec 19).
    if models.parent().is_some_and(|d| !crate::writer::By::load(d).local()) || crate::writer::too_small(crate::writer::memory()) { c.env("ELG_NO_WRITER", "1"); }
    Some(c)
}

/// How many bytes are in the models folder so far, the parts still coming
/// down included: shown while the models are downloaded.
pub fn downloaded(models: &std::path::Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(models) else { return 0 };
    entries.flatten().map(|e| match e.file_type() {
        Ok(kind) if kind.is_dir() => downloaded(&e.path()),
        Ok(kind) if kind.is_file() => e.metadata().map_or(0, |m| m.len()),
        _ => 0,
    }).sum()
}

/// The microphones and other audio inputs the engine can listen to, by
/// name.  Empty when the engine is not installed next to the app.
pub fn inputs() -> Vec<String> {
    let Some(engine) = beside() else { return vec![] };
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
    /// Who turns speech into text: "" for the models on this computer,
    /// "openai" for OpenAI or a service with the same transcription
    /// protocol.  Then each piece of speech is sent there as it is said.
    pub service: String,
    /// The service's name for its model, e.g. "gpt-4o-transcribe".
    pub service_model: String,
    /// Where the service is, when it is not OpenAI itself.
    pub service_address: String,
    /// Offer to take notes when a call app starts using the microphone.
    pub offer_on_call: bool,
    /// The mode the next meeting opens in: everyone in one room around this
    /// computer, or a call.  The last meeting's choice; each meeting keeps its own.
    pub in_room: bool,
    /// Listen as soon as a new meeting is opened.  Off, it waits for Start: time to
    /// write the agenda, talk, and let everyone arrive.
    pub auto_start: bool,
    /// The folder with your questions and answers, inside the vault; empty is "Q&A".
    pub questions_folder: String,
    /// Whose colours the apps wear: empty is Elg's own, "computer" the computer's.
    pub colours: String,
    /// Whose keys the notepad knows: "vscode", "vim" or "emacs"; empty is the usual ones.
    pub editor: String,
    /// Ask once a day whether there is a newer version of Elg (spec 2d).
    pub ask_for_updates: bool,
}

impl Default for Transcriber {
    fn default() -> Self {
        Transcriber { languages: vec![], model: String::new(), microphone: String::new(), system_audio: String::new(), tell_speakers_apart: true, echo_cancelling: true, noise_removal: false, calendar: String::new(), service: String::new(), service_model: String::new(), service_address: String::new(), offer_on_call: true, in_room: false, auto_start: false, questions_folder: String::new(), colours: String::new(), editor: String::new(), ask_for_updates: true }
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
        self.languages = languages_from(&self.languages.join(",")).0;
        self
    }
    /// Whether Norwegian may be spoken in a meeting transcribed here: it was named, or no language
    /// was.  It has a model of its own, and the others write nonsense for it.
    pub fn hears_norwegian(&self) -> bool { self.local() && (self.languages.is_empty() || self.languages.iter().any(|l| l == "no")) }
    /// Where the questions and answers are.  Always inside the vault: a
    /// folder elsewhere, or one that climbs out of it, counts as not chosen.
    pub fn questions_dir(&self, vault: &std::path::Path) -> std::path::PathBuf {
        let chosen = std::path::Path::new(self.questions_folder.trim());
        let inside = chosen.strip_prefix(vault).unwrap_or(chosen);
        let plain = inside.components().all(|c| matches!(c, std::path::Component::Normal(_)));
        vault.join(if plain && inside.components().next().is_some() { inside } else { std::path::Path::new(crate::questions::QUESTIONS_DIR) })
    }

    /// True when speech is transcribed on this computer.
    pub fn local(&self) -> bool { self.service != "openai" }

    pub fn service_address(&self) -> String {
        let a = self.service_address.trim().trim_end_matches('/');
        if a.is_empty() { "https://api.openai.com/v1/audio/transcriptions".into() } else if a.ends_with("/audio/transcriptions") { a.into() } else { format!("{a}/audio/transcriptions") }
    }

    /// Why the chosen service cannot be used with these settings, if it cannot.
    pub fn service_lacks(&self, data: &std::path::Path) -> Option<&'static str> {
        if self.local() { return None }
        let a = self.service_address();
        let own = crate::own_network(&a);
        if self.service_model.trim().is_empty() { Some("Enter the transcription model's name in Settings") }
        // Speech and the key are only ever sent encrypted, or to the user's own computers.
        else if !a.starts_with("https://") && !own { Some("The transcription service's address must start with https://") }
        else if !has_speech_key(data) && !own { Some("Add the transcription service's API key in Settings") }
        else { None }
    }

    /// The engine arguments that make it use the service; `None` when
    /// speech is transcribed here, or the service is not fully set up.
    fn service_args(&self, data: &std::path::Path) -> Option<Vec<String>> {
        if self.local() || self.service_lacks(data).is_some() { return None }
        let mut a = vec!["--service".to_string(), self.service_address(), "--service-model".into(), self.service_model.trim().to_string()];
        if has_speech_key(data) { a.extend(["--service-auth".to_string(), speech_key_file(data).display().to_string()]) }
        Some(a)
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

/// An engine that was asked to stop is given up on when it has said nothing
/// for this long.  One that is behind and still answers is waited for:
/// what it has not read yet is part of the meeting.
pub const GIVEN_UP: std::time::Duration = std::time::Duration::from_secs(75);

/// The engine's reason when a computer has no `curl`, which sends the speech to the service.
pub const NO_CURL: &str = "this computer has no curl";

/// What the user is told when the service does not answer.
pub fn fell_back(why: &str) -> String { fell_back_where(why, crate::tools::to_type(crate::tools::CURL)) }

/// The same, given what to type to `get` a `curl` on this computer, where Elg knows that.
fn fell_back_where(why: &str, get: Option<String>) -> String {
    if why != NO_CURL { return crate::words::fill("The transcription service didn't answer, so I'm transcribing on this computer for now. ({why})", &[("why", &why)]) }
    let needs = crate::words::t("I can't reach the transcription service without curl, so I'm transcribing on this computer for now.");
    // The command ends it, so that nothing after it can be taken for a part of it.
    match get { Some(get) => format!("{needs} {get}"), None => needs }
}

/// The engine ended in the middle of a meeting without being asked to (spec
/// promise 25): whether to start it again, and what to tell the user.
/// `restarts` counts how often that was done in this meeting.
pub fn ended_by_itself(failed: bool, restarts: &mut u8) -> (bool, &'static str) {
    if !failed { return (false, "I've stopped listening. What you have is safe. Press Stop to save the meeting, or Stop and then Resume to listen again.") }
    if *restarts >= 3 { return (false, "I can't hear the meeting any more. What you have is safe. Press Stop, then Resume, to try again.") }
    *restarts += 1;
    (true, "I stopped hearing the meeting for a moment, so I started listening again. A few seconds may be missing.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_engine_started_again_in_a_meeting_is_given_its_voices() {
        // After a pause it is another engine: without them everybody would get another number.
        let t = tempfile::tempdir().unwrap();
        let mut store = crate::Store::open(t.path(), &t.path().join("vault")).unwrap();
        store.start("x").unwrap();
        for (who, print) in [("Speaker 1", [0.5, 0.25]), ("Speaker 2", [0.25, 0.5])] {
            store.engine_event(EngineEvent::Voice { speaker: who.into(), signature: print.to_vec() }).unwrap();
            store.engine_event(EngineEvent::Segment { at: 1.0, chan: Channel::System, speaker: who.into(), text: "hello there".into(), lang: String::new() }).unwrap();
        }
        store.relabel(0, "Tomas", true).unwrap();
        store.stop().unwrap();
        store.resume().unwrap();
        let given = voices(t.path());
        let file = |name: &str| std::path::PathBuf::from(&given[given.iter().position(|arg| arg == name).unwrap() + 1]);
        let heard = crate::voices::Heard::read(&file("--meeting"));
        assert_eq!(heard.voices, [("Speaker 2".to_string(), vec![0.25, 0.5])].into());
        assert_eq!(heard.names, [("Speaker 1".to_string(), "Tomas".to_string())].into());
        assert_eq!(crate::voices::VoiceBook::read(&file("--voices")).known, [("Tomas".to_string(), vec![0.5, 0.25])].into());
    }

    #[test]
    fn a_side_with_no_sound_is_told_in_a_line_of_its_own() {
        let silent = EngineEvent::Silent { chan: Channel::System, on: true, at: 12.5 };
        assert_eq!(EngineEvent::parse(r#"{"event":"silent","chan":"system","on":true,"at":12.5}"#), Some(silent));
    }

    #[test]
    fn a_service_that_did_not_answer_is_said_with_its_reason() {
        assert_eq!(fell_back_where("timed out", Some("Type this in a terminal: sudo apt install curl".into())),
            "The transcription service didn't answer, so I'm transcribing on this computer for now. (timed out)");
    }

    #[test]
    fn a_computer_with_no_curl_is_told_what_is_missing_and_how_to_get_it() {
        let needs = "I can't reach the transcription service without curl, so I'm transcribing on this computer for now.";
        assert_eq!(fell_back_where(NO_CURL, Some("Type this in a terminal: sudo apt install curl".into())), format!("{needs} Type this in a terminal: sudo apt install curl"));
        assert_eq!(fell_back_where(NO_CURL, None), needs, "a system Elg knows no command for");
    }

    #[test]
    fn only_minutes_are_worth_a_word() {
        assert_eq!([0.0, 59.0, 60.0, 61.0, 7200.0].map(minutes_left), [None, None, Some(1), Some(2), Some(120)]);
    }

    #[test]
    fn what_a_power_cut_left_of_waiting_sound_is_taken_away() {
        let data = tempfile::tempdir().unwrap();
        let dir = waiting_dir(data.path());
        clear_waiting(&dir); // Nothing there yet.
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(".tmpAbc123"), "left").unwrap();
        std::fs::write(data.path().join("current.json"), "the meeting").unwrap();
        clear_waiting(&dir);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        assert!(data.path().join("current.json").exists());
    }

    #[test]
    fn the_engine_gives_memory_back_during_a_long_meeting() {
        let c = command("elg-engine --models x", 0, 0.0).unwrap();
        let set: Vec<_> = c.get_envs().filter_map(|(k, v)| Some((k.to_str()?, v?.to_str()?))).collect();
        assert!(set.contains(&("MALLOC_MMAP_THRESHOLD_", "4194304")) && set.contains(&("MALLOC_TRIM_THRESHOLD_", "4194304")), "{set:?}");
    }

    #[test]
    fn what_is_spoken_here_is_guessed_from_how_the_computer_is_set_up() {
        let guess = |settings: &[&str]| spoken_here(&settings.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(guess(&["nb_NO.UTF-8"]), Some("no"));
        assert_eq!(guess(&["nn-NO"]), Some("no"));
        assert_eq!(guess(&["en_US.UTF-8", "nb_NO.UTF-8"]), Some("no"), "an English computer with Norwegian dates");
        assert_eq!(guess(&["en-NO"]), Some("no"), "a Mac in English, in Norway");
        assert_eq!(guess(&["de_AT@euro"]), Some("de"));
        assert_eq!(guess(&["en-NO", "sv-SE"]), Some("sv"), "a language they chose counts before the country");
        for english in [&["en_US.UTF-8"][..], &["C.UTF-8"], &["POSIX"], &["en-GB"], &["ja-JP"], &[]] { assert_eq!(guess(english), None, "{english:?}") }
    }

    #[test]
    fn norwegian_speech_is_fetched_where_it_may_be_spoken() {
        let with = |languages: &[&str]| Transcriber { languages: languages.iter().map(|l| l.to_string()).collect(), ..Transcriber::default() };
        assert!(with(&["no", "en"]).hears_norwegian() && with(&["no"]).hears_norwegian());
        assert!(with(&[]).hears_norwegian(), "any language is Norwegian too");
        assert!(!with(&["en"]).hears_norwegian() && !with(&["de", "en"]).hears_norwegian());
        assert!(!Transcriber { service: "openai".into(), ..with(&["no"]) }.hears_norwegian(), "a service hears it");
    }

    #[test]
    fn what_has_come_down_counts_every_file_under_the_folder() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("speaker.onnx"), vec![0; 300]).unwrap();
        std::fs::create_dir_all(t.path().join("writer")).unwrap();
        std::fs::write(t.path().join("writer/model.part"), vec![0; 50]).unwrap();
        assert_eq!(downloaded(t.path()), 350);
        assert_eq!(downloaded(&t.path().join("not there")), 0);
    }
    #[test]
    fn a_language_can_be_given_by_its_name_and_what_is_not_one_is_told_apart() {
        // Shown back by name, and a name shown is a name taken.
        assert_eq!(languages_shown(&["no".into(), "en".into(), "is".into()]), "Norwegian, English, is");
        assert_eq!(languages_said(&["no".into(), "en".into()]), "Norwegian and English");
        assert_eq!(languages_said(&["en".into()]), "English");
        assert_eq!(languages_from("Norwegian, English, is").0, ["no", "en", "is"]);
        // Written the way people write it: with "and", with a stroke, in Norwegian.
        for typed in ["norsk og engelsk", "Norsk/Engelsk", "Norwegian and English", "norsk & engelsk", "Norwegian + English", "norsk eller engelsk"] {
            assert_eq!(languages_from(typed), (vec!["no".to_string(), "en".into()], vec![]), "{typed}");
        }
        // Two letters that are no language any of the models knows are not one.
        assert_eq!(languages_from("no, xx, zz"), (vec!["no".to_string()], vec!["xx".to_string(), "zz".into()]));
        assert_eq!(language_code("og"), None);
        assert_eq!(language_code("Norwegian").as_deref(), Some("no"));
        assert_eq!(language_code(" norsk ").as_deref(), Some("no"));
        // A code with its country, as computers write it, is its language.
        for (typed, code) in [("nb-NO", "no"), ("nn_NO", "no"), ("en-GB", "en"), ("en_US.UTF-8", "en"), ("pt-BR", "pt")] {
            assert_eq!(language_code(typed).as_deref(), Some(code), "{typed}");
        }
        assert_eq!(language_code("Bokmål").as_deref(), Some("no"));
        assert_eq!(language_code("English").as_deref(), Some("en"));
        assert_eq!(language_code("engelsk").as_deref(), Some("en"));
        assert_eq!(language_code("Deutsch").as_deref(), Some("de"));
        assert_eq!(language_code("sv").as_deref(), Some("sv"));
        assert_eq!(language_code("NO").as_deref(), Some("no"));
        assert_eq!(language_code("Klingon"), None);
        assert_eq!(language_code("e1"), None);
        let (kept, not) = languages_from("Norwegian, english; fr klingon no");
        assert_eq!((kept, not), (vec!["no".to_string(), "en".into(), "fr".into()], vec!["klingon".to_string()]));
        // Saved settings hold codes, each once, whatever was typed.
        let t = tempfile::tempdir().unwrap();
        Transcriber { languages: vec!["Norwegian".into(), "English".into(), "no".into(), "Klingon".into()], ..Transcriber::default() }.save(t.path()).unwrap();
        assert_eq!(Transcriber::load(t.path()).languages, ["no", "en"]);
    }

    #[test]
    fn the_questions_folder_is_always_inside_the_vault() {
        let vault = std::env::temp_dir().join("vault");
        let dir = |chosen: &str| Transcriber { questions_folder: chosen.into(), ..Default::default() }.questions_dir(&vault);
        assert_eq!(dir(""), vault.join("Q&A"));
        assert_eq!(dir("Work/Answers "), vault.join("Work").join("Answers"));
        assert_eq!(dir(vault.join("FAQ").to_str().unwrap()), vault.join("FAQ"));
        assert_eq!(dir("../elsewhere"), vault.join("Q&A"));
        assert_eq!(dir(std::env::temp_dir().to_str().unwrap()), vault.join("Q&A"));
        assert_eq!(dir(vault.to_str().unwrap()), vault.join("Q&A"));
    }

    #[test]
    fn settings_file_is_created_read_and_turned_into_arguments() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(Transcriber::load(t.path()), Transcriber::default());
        assert!(Transcriber::default().args().is_empty());
        std::fs::write(t.path().join("transcriber.json"), r#"{"languages":["EN"," no ","english"],"system_audio":"off","tell_speakers_apart":false}"#).unwrap();
        let s = Transcriber::load(t.path());
        assert_eq!(s.languages, vec!["en", "no"]);
        assert_eq!(s.args(), vec!["--languages", "en,no", "--system", "off", "--one-remote-speaker"]);
        // In the room or on a call is the meeting's, given when its engine starts: not a setting.
        std::fs::write(t.path().join("transcriber.json"), r#"{"in_room":true}"#).unwrap();
        assert!(Transcriber::load(t.path()).args().is_empty());
        let mut told = vec![];
        watch(&mut told, true).unwrap();
        watch(&mut told, false).unwrap();
        assert_eq!(told, b"live on\nlive off\n");
        let on_its_way = r#"{"event":"saying","chan":"system","at":4.5,"text":"So the price"}"#;
        assert_eq!(EngineEvent::parse(on_its_way), Some(EngineEvent::Saying { chan: Channel::System, at: 4.5, speaker: String::new(), text: "So the price".into() }));
        let old = r#"{"event":"segment","at":1.0,"chan":"mic","text":"hi"}"#;
        assert_eq!(EngineEvent::parse(old), Some(EngineEvent::Segment { at: 1.0, chan: Channel::Mic, speaker: String::new(), text: "hi".into(), lang: String::new() }));
    }
}
