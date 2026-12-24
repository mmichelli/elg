//! Setting Elg up, checking it and putting it right, from a terminal or an
//! assistant: `elg status`, `elg doctor`, `elg config` and `elg models`.
//! The MCP server answers from the same functions, so the two never differ.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Where Elg keeps its settings and models on this kind of computer.
pub fn data_dir() -> PathBuf {
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from).filter(|p| !p.as_os_str().is_empty());
    let home = var("HOME").unwrap_or_default();
    // Note Taker was the app's name before Elg: its folder moves over, once.
    let (base, old, new) = if cfg!(windows) { (var("LOCALAPPDATA").unwrap_or_default(), "NoteTaker", "Elg") }
        else if cfg!(target_os = "macos") { (home.join("Library/Application Support"), "NoteTaker", "Elg") }
        else { (var("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share")), "notetaker", "elg") };
    crate::move_from_old_name(&base.join(old), &base.join(new));
    if cfg!(windows) { base.join(new).join("data") } else { base.join(new) }
}

/// The vault the app last opened, as it wrote it down.
pub fn vault(data: &Path) -> Option<PathBuf> {
    std::fs::read_to_string(data.join("vault")).ok().map(|v| PathBuf::from(v.trim())).filter(|v| v.is_dir())
}

/// What an install consists of, as the checks see it.
pub struct Place {
    pub data: PathBuf,
    pub vault: Option<PathBuf>,
    /// The folder the app's programs are in.
    pub programs: PathBuf,
    /// The audio inputs the engine found; None when it could not be asked.
    pub inputs: Option<Vec<String>>,
}

impl Place {
    /// This computer's install, as the program running now sees it.
    pub fn here() -> Place {
        let data = data_dir();
        let programs = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default();
        Place { vault: vault(&data), data, programs, inputs: None }
    }
    /// The same, with the microphones asked for: that starts the engine, so only the checks do it.
    fn with_inputs(&self) -> Option<Vec<String>> {
        self.inputs.clone().or_else(|| programs_missing(&self.programs).is_empty().then(crate::engine::inputs))
    }
}

/// One check of `elg doctor`.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Check { pub name: &'static str, pub ok: bool, pub says: String, #[serde(skip_serializing_if = "Option::is_none")] pub fix: Option<String> }

/// One model Elg downloads.  `file` is in the models folder, and is there once the whole model is.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Model { pub name: &'static str, pub file: &'static str, pub needed: bool, pub installed: bool, pub bytes: u64 }

/// Whether the user named Norwegian among their languages and the model for it is not here (spec promise 27a).
/// Where no language is named only the home screen tells of it: they may never speak it.
/// With an engine of the user's own (`own`) the models are none of Elg's business.
pub fn norwegian_missing(data: &Path, own: bool) -> bool {
    !own && crate::Transcriber::load(data).languages.iter().any(|l| l == "no") && models(data).iter().any(|m| m.name == NORWEGIAN && m.needed && !m.installed)
}
const NORWEGIAN: &str = "Norwegian speech";

/// Said when Norwegian may be spoken and cannot be written down yet.
pub fn no_norwegian() -> String { crate::words::t("Norwegian isn't downloaded yet. Get it on the home screen.") }

/// What the button on the home screen says when a download would bring something these settings use.
/// Nothing when it is all here.  Speech is not missed where the user has an engine of their `own`.
pub fn to_fetch(data: &Path, own: bool) -> Option<String> {
    let lacking: Vec<_> = models(data).into_iter().filter(|m| m.needed && !m.installed && !(own && crate::welcome::for_speech(m.file))).map(|m| m.name).collect();
    match lacking[..] {
        [] => None,
        [NORWEGIAN] => Some(crate::words::fill("Get Norwegian ({size})", &[("size", &crate::words::amount(crate::welcome::size("nb-whisper-small/nb-whisper-small-tokens.txt"), &crate::words::language()))])),
        _ => Some(crate::words::t("Finish setting up")),
    }
}

/// The command that fetches what is missing.
const GET: &str = "elg models get";

/// Every model get-models fetches: what it is for, the file it is complete
/// with, and whether these settings use it.
pub fn models(data: &Path) -> Vec<Model> {
    let (t, by) = (crate::Transcriber::load(data), crate::writer::By::load(data));
    let here = t.local();
    let writes = by.local() && !crate::writer::too_small(crate::writer::memory());
    let dir = data.join("models");
    [("Finding speech", "silero_vad.onnx", true),
     ("Telling voices apart", "speaker.onnx", true),
     ("Agenda and questions", "meaning-1/heads.json", true),
     ("Finding answers", "meaning-1/sort.onnx", true),
     ("Telling languages apart", "lang-id/lang-id.onnx", true),
     ("Speech", "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/tokens.txt", here),
     ("Other languages", "sherpa-onnx-whisper-tiny/tiny-tokens.txt", here),
     (NORWEGIAN, "nb-whisper-small/nb-whisper-small-tokens.txt", t.hears_norwegian()),
     ("Writing the notes", "writer-gemma4/gemma-4-E2B-it-Q4_K_M.gguf", writes)]
        .into_iter().map(|(name, file, needed)| {
            let path = dir.join(file);
            // A model's size is its folder's, or the file's when it is one file.
            let whole = if file.contains('/') { path.parent().map(Path::to_path_buf).unwrap_or_else(|| path.clone()) } else { path.clone() };
            let bytes = if whole.is_dir() { crate::engine::downloaded(&whole) } else { std::fs::metadata(&whole).map_or(0, |m| m.len()) };
            Model { name, file, needed, installed: path.exists(), bytes }
        }).collect()
}

const ENGINE: &str = if cfg!(windows) { "elg-engine.exe" } else { "elg-engine" };

fn programs_missing(programs: &Path) -> Vec<&'static str> {
    [ENGINE, crate::ONNX_RUNTIME].into_iter().filter(|f| !programs.join(f).exists()).collect()
}

/// Everything Elg needs, checked, each with what puts it right.
pub fn doctor(place: &Place) -> Vec<Check> {
    let check = |name, ok, says: String, fix: Option<&str>| Check { name, ok, says, fix: if ok { None } else { fix.map(str::to_string) } };
    let (t, by) = (crate::Transcriber::load(&place.data), crate::writer::By::load(&place.data));
    let mut all = vec![];

    let missing = programs_missing(&place.programs);
    all.push(check("programs", missing.is_empty(),
        if missing.is_empty() { format!("Installed in {}", place.programs.display()) } else { format!("Not beside the app in {}: {}", place.programs.display(), missing.join(", ")) },
        Some("Install Elg again: https://elg.michelli.no")));

    let vault_ok = place.vault.as_ref().is_some_and(|v| v.is_dir());
    all.push(check("vault", vault_ok,
        match &place.vault { Some(v) if vault_ok => format!("Notes are saved in {}", v.display()), Some(v) => format!("The vault {} is not there", v.display()), None => "No vault chosen yet".into() },
        Some("Open Elg and choose the folder your notes go in")));

    let lacking: Vec<_> = models(&place.data).into_iter().filter(|m| m.needed && !m.installed).map(|m| m.name).collect();
    all.push(check("models", lacking.is_empty(),
        if lacking.is_empty() { "Every model these settings use is installed".into() } else { format!("Missing: {}", lacking.join(", ")) }, Some(GET)));

    if let Some(inputs) = place.with_inputs() {
        let wanted = t.microphone.trim().to_lowercase();
        let found = if wanted.is_empty() { !inputs.is_empty() } else { inputs.iter().any(|i| i.to_lowercase().contains(&wanted)) };
        let says = match (found, wanted.is_empty()) {
            (true, true) => "The computer's usual microphone".into(),
            (true, false) => inputs.iter().find(|i| i.to_lowercase().contains(&wanted)).cloned().unwrap_or_default(),
            (false, true) => "No microphone found".into(),
            (false, false) => format!("No microphone called \"{}\"; found: {}", t.microphone, if inputs.is_empty() { "none".into() } else { inputs.join(", ") }),
        };
        all.push(check("microphone", found, says, Some(if wanted.is_empty() { "Plug in a microphone, or allow Elg to use one in the computer's privacy settings" } else { "elg config microphone \"\"" })));
    }

    let lacks = t.service_lacks(&place.data);
    all.push(check("transcription", lacks.is_none(),
        lacks.map_or_else(|| if t.local() { "On this computer".into() } else { format!("By {}", t.service_address()) }, str::to_string),
        Some("In Elg: Settings → Transcription, or: elg config speech_transcribed_by computer")));

    let notes = if by.local() { crate::writer::refusal(crate::writer::memory()).map(str::to_string) } else { by.lacks(&place.data).map(str::to_string) };
    all.push(check("notes", notes.is_none(),
        notes.clone().unwrap_or_else(|| if by.local() { "Written on this computer".into() } else { format!("Written by {}", by.by) }),
        Some("In Elg: Settings → AI models, or have your assistant write them over Elg's MCP server")));
    all
}

/// The settings, as an assistant reads and changes them.  Keys are never in it.
pub fn settings(data: &Path) -> Value {
    let (t, by) = (crate::Transcriber::load(data), crate::writer::By::load(data));
    json!({
        "languages": t.languages, "microphone": t.microphone, "transcribe_others": t.system_audio != "off",
        "tell_speakers_apart": t.tell_speakers_apart, "in_room": t.in_room, "echo_cancelling": t.echo_cancelling, "noise_removal": t.noise_removal,
        "offer_on_call": t.offer_on_call, "ask_for_updates": t.ask_for_updates, "listen_as_soon_as_a_meeting_opens": t.auto_start, "calendar_set": !t.calendar.is_empty(),
        "speech_transcribed_by": if t.local() { "computer" } else { "service" }, "transcription_model": t.service_model,
        "notes_written_by": if by.local() { "computer" } else { by.by.as_str() }, "notes_model": by.model,
        "provider_key_kept": !crate::writer::key(data).is_empty(),
        "notes_can_be_written": crate::writer::able(data),
    })
}

/// The settings that can be changed from outside the app, and what each takes.
pub const CHANGEABLE: &[(&str, &str)] = &[
    ("languages", "the languages spoken in meetings, as names or two-letter codes; empty for any"),
    ("microphone", "part of the microphone's name; empty for the computer's usual one"),
    ("transcribe_others", "on or off: what the others in a call say, from the computer's sound"),
    ("tell_speakers_apart", "on or off"),
    ("in_room", "on or off: the mode a new meeting opens in, everyone in one room or a call"),
    ("echo_cancelling", "on or off"),
    ("noise_removal", "on or off"),
    ("offer_on_call", "on or off: offer to take notes when a call starts"),
    ("ask_for_updates", "on or off: ask once a day whether there is a newer Elg"),
    ("speech_transcribed_by", "computer or service (a service must be set up in the app first)"),
    ("notes_written_by", "computer, anthropic, openai or command (all but computer must be set up in the app first)"),
    ("notes_model", "the provider's name for the model that writes the notes"),
];

/// Change the settings named in `a`; the rest stay.  All of it or none.
pub fn change_settings(data: &Path, a: &Value) -> Result<Value, String> {
    let mut t = crate::Transcriber::load(data);
    if !a["languages"].is_null() {
        let Some(l) = a["languages"].as_array().filter(|l| l.iter().all(Value::is_string)) else { return Err("languages is a list of names or two-letter codes, such as [\"Norwegian\", \"en\"]. Nothing was changed.".into()) };
        // "nb-NO" and "en-US" are a language and where it is spoken: the language is what counts.
        let typed = l.iter().filter_map(Value::as_str).map(|x| x.split(['-', '_']).next().unwrap_or(x)).collect::<Vec<_>>().join(",");
        let (kept, not) = crate::engine::languages_from(&typed);
        if !not.is_empty() { return Err(format!("Not a language Elg knows: {}. Give names or two-letter codes, such as [\"Norwegian\", \"en\"]. Nothing was changed.", not.join(", "))) }
        t.languages = kept;
    }
    if let Some(m) = a["microphone"].as_str() { t.microphone = m.trim().to_string() }
    if let Some(on) = a["transcribe_others"].as_bool() { if !on { t.system_audio = "off".into() } else if t.system_audio == "off" { t.system_audio.clear() } }
    if let Some(on) = a["tell_speakers_apart"].as_bool() { t.tell_speakers_apart = on }
    if let Some(on) = a["in_room"].as_bool() { t.in_room = on }
    if let Some(on) = a["echo_cancelling"].as_bool() { t.echo_cancelling = on }
    if let Some(on) = a["noise_removal"].as_bool() { t.noise_removal = on }
    if let Some(on) = a["offer_on_call"].as_bool() { t.offer_on_call = on }
    if let Some(on) = a["ask_for_updates"].as_bool() { t.ask_for_updates = on }
    if let Some(who) = a["speech_transcribed_by"].as_str() {
        t.service = match who { "computer" => String::new(), "service" => "openai".into(), _ => return Err("speech_transcribed_by is computer or service".into()) };
    }
    if let Some(why) = t.service_lacks(data) { return Err(format!("{why} (in the app; this cannot be set from here)")) }
    let mut by = crate::writer::By::load(data);
    if let Some(who) = a["notes_written_by"].as_str() {
        by.by = match who { "computer" => String::new(), "anthropic" | "openai" | "command" => who.into(), _ => return Err("notes_written_by is one of computer, anthropic, openai, command".into()) };
    }
    if let Some(m) = a["notes_model"].as_str() { by.model = m.trim().to_string() }
    // A choice that is not set up is refused rather than saved: the key, address and command are the user's to give.
    if let Some(why) = by.lacks(data) { return Err(format!("{why} (in the app; this cannot be set from here)")) }
    t.save(data).map_err(|e| e.to_string())?;
    by.save(data).map_err(|e| e.to_string())?;
    Ok(settings(data))
}

/// How Elg is set up on this computer.
pub fn status(place: &Place) -> Value {
    let models = models(&place.data);
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "data_folder": place.data, "vault": place.vault, "programs": place.programs,
        "models_missing": models.iter().filter(|m| m.needed && !m.installed).map(|m| m.name).collect::<Vec<_>>(),
        "models_bytes": models.iter().map(|m| m.bytes).sum::<u64>(),
        "settings": settings(&place.data),
    })
}

const COMMANDS: &[&str] = &["status", "doctor", "hear", "config", "models", "help", "--help", "-h"];

/// Whether `elg ARG` is one of these commands, not something for the window.
pub fn is_command(arg: &str) -> bool { COMMANDS.contains(&arg) }

const HELP: &str = "Elg: meeting notes on your own computer.

  elg                         open the app
  elg status                  how Elg is set up here
  elg doctor                  check everything, and say how to put each problem right
  elg hear                    listen for 5 seconds, then play back what came in from
                              the microphone and the call; elg hear 20 listens for longer
  elg config                  every setting; elg config NAME shows one
  elg config NAME VALUE       change one, e.g. elg config languages nb,en
  elg models                  the models, which are installed and which these settings use
  elg models get              download the missing ones

Add --json to any of them for output a program or an assistant can read.
doctor ends with 1 when something needs putting right.

Instructions for assistants: https://elg.michelli.no/llms.txt
";

/// Run `elg ARGS…`; what it prints goes to `out`.  Returns the exit code:
/// 0 done, 1 doctor found something to put right, 2 a command it could not do.
pub fn run(args: &[String], place: &Place, out: &mut dyn std::io::Write) -> i32 {
    let as_json = args.iter().any(|a| a == "--json");
    let words: Vec<&str> = args.iter().map(String::as_str).filter(|a| *a != "--json").collect();
    let mut say = |text: String| { let _ = out.write_all(text.as_bytes()); };
    let pretty = |v: &Value| serde_json::to_string_pretty(v).unwrap_or_default() + "\n";
    match words.as_slice() {
        ["status"] => {
            let s = status(place);
            say(if as_json { pretty(&s) } else {
                let shown = |v: &Value| v.as_str().map_or_else(|| "none".to_string(), str::to_string);
                let missing = s["models_missing"].as_array().map(|m| m.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).unwrap_or_default();
                format!("Elg {}\nSettings and models: {}\nVault: {}\nModels: {}\n\n{}",
                    s["version"].as_str().unwrap_or(""), shown(&s["data_folder"]), shown(&s["vault"]),
                    if missing.is_empty() { "all that are needed".into() } else { format!("missing {missing} (elg models get)") }, lines(&s["settings"]))
            });
            0
        }
        ["doctor"] => {
            let checks = doctor(place);
            let ok = checks.iter().all(|c| c.ok);
            say(if as_json { pretty(&json!({"ok": ok, "checks": checks})) } else {
                checks.iter().map(|c| format!("{} {}: {}{}\n", if c.ok { "✓" } else { "✗" }, c.name, c.says,
                    c.fix.as_ref().map_or(String::new(), |f| format!("\n    fix: {f}")))).collect()
            });
            if ok { 0 } else { 1 }
        }
        ["hear"] | ["hear", _] => {
            let how = crate::Transcriber::load(&place.data);
            match std::process::Command::new(place.programs.join(ENGINE)).args([crate::engine::HEAR, words.get(1).unwrap_or(&"5")]).args(how.args()).status() {
                Ok(s) if s.success() => 0,
                Ok(_) => 2,
                Err(e) => { say(format!("Elg could not listen: {e}\n")); 2 }
            }
        }
        ["models"] => {
            let all = models(&place.data);
            say(if as_json { pretty(&json!(all)) } else {
                all.iter().map(|m| format!("{} {:<24} {:>8}  {}\n", if m.installed { "✓" } else if m.needed { "✗" } else { "-" }, m.name,
                    if m.installed { crate::words::amount(m.bytes, "en") } else { String::new() },
                    if m.needed { "used" } else { "not used with these settings" })).collect::<String>()
                    + &format!("\nIn {}\n", place.data.join("models").display())
            });
            0
        }
        ["models", "get"] => match crate::engine::fetch_models(&place.data.join("models")) {
            None => { say("This copy of Elg cannot download the models: install it from https://elg.michelli.no\n".into()); 2 }
            Some(mut c) => match c.status() { Ok(s) if s.success() => 0, _ => { say("The download stopped. Run elg models get again: it carries on where it stopped.\n".into()); 2 } },
        },
        ["config"] => { say(if as_json { pretty(&settings(&place.data)) } else { lines(&settings(&place.data)) }); 0 }
        ["config", name] => match settings(&place.data).get(*name) {
            Some(v) => { say(if as_json { pretty(v) } else { v.as_str().map_or_else(|| v.to_string(), str::to_string) + "\n" }); 0 }
            None => { say(unknown(name)); 2 }
        },
        ["config", name, value] => {
            if !CHANGEABLE.iter().any(|(n, _)| n == name) {
                say(if settings(&place.data).get(*name).is_some() { format!("{name} is only set in the app itself.\n") } else { unknown(name) });
                return 2
            }
            let value = match *name {
                "languages" => json!(value.split(',').map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>()),
                _ => match value.to_lowercase().as_str() {
                    "on" | "true" | "yes" => json!(true),
                    "off" | "false" | "no" => json!(false),
                    _ => json!(value),
                },
            };
            match change_settings(&place.data, &json!({ *name: value })) {
                Ok(now) => { say(if as_json { pretty(&now) } else { format!("{name}: {}\nUsed from the next meeting.\n", now[*name]) }); 0 }
                Err(why) => { say(format!("{why}\n")); 2 }
            }
        }
        ["help" | "--help" | "-h"] => { say(HELP.into()); 0 }
        _ => { say(HELP.into()); 2 }
    }
}

fn unknown(name: &str) -> String {
    format!("Elg has no setting called {name}. These can be changed:\n{}",
        CHANGEABLE.iter().map(|(n, about)| format!("  {n}: {about}\n")).collect::<String>())
}

/// A JSON object as "name: value" lines.
fn lines(v: &Value) -> String {
    v.as_object().map(|o| o.iter().map(|(k, v)| format!("{k}: {}\n", v.as_str().map_or_else(|| v.to_string(), str::to_string))).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(t: &tempfile::TempDir) -> Place {
        let (data, vault, programs) = (t.path().join("data"), t.path().join("vault"), t.path().join("bin"));
        for d in [&data, &vault, &programs] { std::fs::create_dir_all(d).unwrap() }
        Place { data, vault: Some(vault), programs, inputs: Some(vec!["Built-in microphone".into()]) }
    }
    fn touch(p: &Path) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, "x").unwrap() }
    fn install_programs(p: &Place) { for f in ["elg-engine", crate::ONNX_RUNTIME] { touch(&p.programs.join(f)) } }
    #[test]
    fn the_model_that_sorts_answers_is_fetched_by_whoever_updated_without_it() {
        let t = tempfile::tempdir().unwrap();
        let p = place(&t);
        install_models(&p);
        assert_eq!(to_fetch(&p.data, false), None);
        std::fs::remove_file(p.data.join("models/meaning-1/sort.onnx")).unwrap();
        assert_eq!(to_fetch(&p.data, false).as_deref(), Some("Finish setting up"));
        assert_eq!(crate::welcome::size("meaning-1/sort.onnx"), 118_620_016);
        assert!(!crate::welcome::for_speech("meaning-1/sort.onnx"));
    }

    fn install_models(p: &Place) { for m in models(&p.data) { touch(&p.data.join("models").join(m.file)) } }
    fn elg(args: &[&str], p: &Place) -> (i32, String) {
        let mut out = Vec::new();
        let code = run(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>(), p, &mut out);
        (code, String::from_utf8(out).unwrap())
    }
    fn failing(p: &Place) -> Vec<&'static str> { doctor(p).into_iter().filter(|c| !c.ok).map(|c| c.name).collect() }

    #[test]
    fn a_model_that_these_settings_miss_is_told_of() {
        let t = tempfile::tempdir().unwrap();
        let speaks = |languages: &[&str]| crate::Transcriber { languages: languages.iter().map(|l| l.to_string()).collect(), ..Default::default() }.save(t.path()).unwrap();
        speaks(&["en"]);
        assert_eq!(to_fetch(t.path(), false).as_deref(), Some("Finish setting up"));
        for m in models(t.path()).iter().filter(|m| m.name != NORWEGIAN) {
            let path = t.path().join("models").join(m.file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "x").unwrap();
        }
        assert_eq!((to_fetch(t.path(), false), norwegian_missing(t.path(), false)), (None, false));
        // Norwegian is added in Settings, long after the first download.
        speaks(&["en", "no"]);
        assert_eq!(to_fetch(t.path(), false).as_deref(), Some("Get Norwegian (375 MB)"));
        assert!(norwegian_missing(t.path(), false));
        assert_eq!((to_fetch(t.path(), true), norwegian_missing(t.path(), true)), (None, false), "an engine of the user's own");
    }

    #[test]
    fn the_commands_are_told_apart_from_what_the_window_is_given() {
        for c in ["status", "doctor", "hear", "config", "models", "help", "--help"] { assert!(is_command(c), "{c}") }
        for c in ["", "--gapplication-service", "notes.md"] { assert!(!is_command(c), "{c}") }
    }

    #[test]
    fn a_fresh_computer_is_told_what_to_get_and_how() {
        let t = tempfile::tempdir().unwrap();
        let p = place(&t);
        install_programs(&p);
        assert!(models(&p.data).iter().all(|m| !m.installed));
        let speech = doctor(&p).into_iter().find(|c| c.name == "models").unwrap();
        assert!(!speech.ok);
        assert_eq!(speech.fix.as_deref(), Some("elg models get"));
        let (code, text) = elg(&["doctor"], &p);
        assert_eq!(code, 1, "a problem is an exit code an assistant can see");
        assert!(text.contains("elg models get"), "{text}");
    }

    #[test]
    fn a_whole_install_passes_every_check() {
        let t = tempfile::tempdir().unwrap();
        let p = place(&t);
        install_programs(&p);
        install_models(&p);
        assert_eq!(failing(&p), Vec::<&str>::new());
        assert_eq!(elg(&["doctor"], &p).0, 0);
    }

    #[test]
    fn only_the_models_the_settings_use_are_needed() {
        let t = tempfile::tempdir().unwrap();
        let p = place(&t);
        let needed = |p: &Place| models(&p.data).into_iter().filter(|m| m.needed).map(|m| m.file).collect::<Vec<_>>();
        assert!(needed(&p).iter().any(|f| f.starts_with("nb-whisper")), "any language, so Norwegian too");
        change_settings(&p.data, &json!({"languages": ["en", "German"]})).unwrap();
        assert!(!needed(&p).iter().any(|f| f.starts_with("nb-whisper")), "Norwegian only when it is spoken");
        change_settings(&p.data, &json!({"languages": ["Norwegian", "en"]})).unwrap();
        assert!(needed(&p).iter().any(|f| f.starts_with("nb-whisper")));
    }

    #[test]
    fn no_vault_and_a_missing_microphone_each_say_how_to_put_them_right() {
        let t = tempfile::tempdir().unwrap();
        let mut p = place(&t);
        install_programs(&p);
        install_models(&p);
        p.vault = None;
        change_settings(&p.data, &json!({"microphone": "Yeti"})).unwrap();
        let f = failing(&p);
        assert_eq!(f, vec!["vault", "microphone"]);
        let mic = doctor(&p).into_iter().find(|c| c.name == "microphone").unwrap();
        assert_eq!(mic.fix.as_deref(), Some("elg config microphone \"\""));
    }

    #[test]
    fn the_programs_missing_beside_the_app_are_named() {
        let t = tempfile::tempdir().unwrap();
        let p = place(&t);
        install_models(&p);
        let c = doctor(&p).into_iter().find(|c| c.name == "programs").unwrap();
        assert!(!c.ok && c.says.contains("elg-engine"), "{}", c.says);
    }

    #[test]
    fn a_setting_is_read_and_changed_from_the_terminal() {
        let t = tempfile::tempdir().unwrap();
        let p = place(&t);
        assert_eq!(elg(&["config", "noise_removal"], &p), (0, "false\n".into()));
        assert_eq!(elg(&["config", "noise_removal", "on"], &p).0, 0);
        assert_eq!(settings(&p.data)["noise_removal"], true);
        assert_eq!(elg(&["config", "languages", "nb,en"], &p).0, 0);
        assert_eq!(settings(&p.data)["languages"], json!(["no", "en"]));
        let (code, text) = elg(&["config", "colour", "red"], &p);
        assert_eq!(code, 2);
        assert!(text.contains("noise_removal"), "an unknown name lists the known ones: {text}");
        let (code, text) = elg(&["config", "notes_written_by", "anthropic"], &p);
        assert_eq!(code, 2, "a provider without its key is refused: {text}");
        assert_eq!(settings(&p.data)["notes_written_by"], "computer");
    }

    #[test]
    fn every_command_answers_in_json_for_an_assistant() {
        let t = tempfile::tempdir().unwrap();
        let p = place(&t);
        for args in [&["status", "--json"][..], &["doctor", "--json"], &["models", "--json"], &["config", "--json"]] {
            let text = elg(args, &p).1;
            assert!(serde_json::from_str::<Value>(&text).is_ok(), "{args:?}: {text}");
        }
        let status: Value = serde_json::from_str(&elg(&["status", "--json"], &p).1).unwrap();
        assert_eq!(status["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(status["data_folder"], json!(p.data));
    }

    #[test]
    fn help_names_every_command_and_where_the_instructions_are() {
        let t = tempfile::tempdir().unwrap();
        let (code, text) = elg(&["help"], &place(&t));
        assert_eq!(code, 0);
        for w in ["status", "doctor", "config", "models get", "--json", "elg.michelli.no/llms.txt"] { assert!(text.contains(w), "{w}: {text}") }
    }

    #[test]
    fn no_secret_is_ever_shown() {
        let t = tempfile::tempdir().unwrap();
        let p = place(&t);
        crate::writer::set_key(&p.data, "sk-secret-123").unwrap();
        for args in [&["status", "--json"][..], &["config", "--json"], &["config"], &["status"]] {
            assert!(!elg(args, &p).1.contains("sk-secret"), "{args:?}");
        }
    }
}
