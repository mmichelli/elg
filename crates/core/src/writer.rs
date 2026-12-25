//! Finished notes.  After a meeting is saved, a language model writes its
//! notes from what the user typed and what was said, and they are put into
//! the saved file.
//!
//! Unless the user chooses otherwise the model is a small one on this
//! computer, run in a helper program (`elg-writer`) that ends when it
//! is done, and nothing leaves the machine.  The user can instead choose a
//! provider (see [`By`]): then that meeting's notes and transcript, and
//! nothing else, are sent to it when its notes are written.
//!
//! A model can get a detail wrong, so what it wrote from is kept: the user's
//! own notes stay underneath and the transcript is in the file beside it.
use std::{io::{BufRead, Read, Write}, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{Arc, Mutex}, time::{Duration, Instant}};
use serde::{Deserialize, Serialize};

const ASK: &str = "Write the notes for this meeting in Markdown. Start from my own notes: keep my headings and points and complete them with the details from the transcript, as short bullet points under a few topic headings. End with a section \"Decisions\" and a section \"Action items\", each action item starting with the name of the person who will do it. Say each thing once. Leave out small talk. Use only what was said in the transcript or written in my notes; if something was left open, say that it is open.";
/// Told when the recording was paused, so no point joins what was said on either side.
const PAUSED: &str = " A line in square brackets marks a pause in the recording: nothing was heard there, so do not join what was said before it with what was said after it.";
const PAUSED_NB: &str = " En linje i hakeparenteser markerer en pause i opptaket: ingenting ble hørt der, så ikke slå sammen det som ble sagt før og etter den.";
/// Whether a transcript line is the mark of a pause.  A note saved before 0.5 says "Recording cut off".
fn pause(line: &str) -> bool { ["_Paused at ", "_Cut off at ", "_Recording cut off at "].iter().any(|start| line.starts_with(start)) }
const SYSTEM: &str = "You write the notes of a meeting from its transcript and the user's own notes. Reply with the notes only, in Markdown.";
/// The model asked for when the user chose Claude and named no other.
pub const CLAUDE: &str = "claude-opus-5-5";

/// Who writes the notes.  Kept in `writer.json` in the data folder; the key
/// of a provider is kept apart from it, in a file only the user can read.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct By {
    /// "" for the model on this computer, "anthropic" for Claude, "openai"
    /// for OpenAI or any service that speaks its chat protocol, "command"
    /// for a program of the user's own.
    pub by: String,
    /// The provider's name for the model.  Empty is [`CLAUDE`] for Claude; "openai" needs one.
    pub model: String,
    /// For "openai": where the service is, when it is not OpenAI itself,
    /// for example `http://localhost:11434/v1`.
    pub address: String,
    /// For "command": a command line that reads the request on its standard
    /// input and prints the notes.
    pub command: String,
}

impl By {
    pub fn load(data: &Path) -> By { std::fs::read(data.join("writer.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    pub fn save(&self, data: &Path) -> std::io::Result<()> { crate::write_atomic(&data.join("writer.json"), &serde_json::to_vec_pretty(self).unwrap_or_default()) }
    /// True when the notes are written on this computer by the app's own model.
    pub fn local(&self) -> bool { !["anthropic", "openai", "command"].contains(&self.by.as_str()) }
    fn model(&self) -> &str { if self.by == "anthropic" && self.model.trim().is_empty() { CLAUDE } else { self.model.trim() } }
    pub(crate) fn address(&self) -> String {
        let a = self.address.trim().trim_end_matches('/');
        match self.by.as_str() {
            "anthropic" => "https://api.anthropic.com/v1/messages".into(),
            _ if a.is_empty() => "https://api.openai.com/v1/chat/completions".into(),
            _ if a.ends_with("/chat/completions") => a.into(),
            _ => format!("{a}/chat/completions"),
        }
    }
    /// Why notes cannot be written with these settings, if they cannot.
    pub fn lacks(&self, data: &Path) -> Option<&'static str> {
        let a = self.address();
        let own = crate::own_network(&a);
        match self.by.as_str() {
            "anthropic" if key(data).is_empty() => Some("Add your Anthropic API key in Settings"),
            "openai" if self.model.trim().is_empty() => Some("Enter the model's name in Settings"),
            // A key is only ever sent encrypted, or to the user's own computers.
            "openai" if !a.starts_with("https://") && !own => Some("The service's address must start with https://"),
            "openai" if key(data).is_empty() && !own => Some("Add the service's API key in Settings"),
            "command" if self.command.trim().is_empty() => Some("Enter the command in Settings"),
            _ => None,
        }
    }
    /// These settings once the command of one's own has been given, or taken away, in Settings:
    /// a command given writes the notes from then on, and without it this computer does again.
    pub fn with_command(self, command: &str) -> By {
        let command = command.trim().to_string();
        let by = if !command.is_empty() { "command".into() } else if self.by == "command" { String::new() } else { self.by };
        By { by, command, ..self }
    }
    /// The line put above the written notes, saying who wrote them.
    fn line(&self) -> String {
        match self.by.as_str() {
            "anthropic" | "openai" => format!("_Written by Elg with {}._", self.model()),
            "command" => "_Written by your own command._".into(),
            _ => "_Written by Elg._".into(),
        }
    }
}

/// Everybody who can write the notes, as `writer.json` names them: this computer first.
pub const WRITERS: [&str; 4] = ["", "anthropic", "openai", "command"];

/// Who can be chosen to write the notes, as Settings lists them.  A command of one's own is
/// among them only once one has been given: few have one, and it is given where few look.
pub fn choices(by: &By) -> &'static [&'static str] {
    if by.by == "command" || !by.command.trim().is_empty() { &WRITERS } else { &WRITERS[..3] }
}

/// Whether what a choice lacks is said while Settings is open.  Not what would only send
/// the user to Settings: the row it asks for stands empty in front of them.
pub fn said_in_settings(lacks: &str) -> bool { !lacks.ends_with(" in Settings") }

fn key_file(data: &Path) -> PathBuf { data.join("writer-key") }

/// The provider's API key, or "" when none is kept.
pub fn key(data: &Path) -> String { std::fs::read_to_string(key_file(data)).map(|k| k.trim().to_string()).unwrap_or_default() }

/// Keep the provider's API key, in a file only the user can read; "" forgets it.
pub fn set_key(data: &Path, new: &str) -> std::io::Result<()> {
    keep_secret(&key_file(data), new, "")
}

/// Keep a key in a file only the user can read, after `before` (a file that
/// `curl` reads a header from has the header's name there); "" forgets it.
pub fn keep_secret(file: &Path, new: &str, before: &str) -> std::io::Result<()> {
    let (file, new) = (file.to_path_buf(), new.trim());
    if new.is_empty() { return match std::fs::remove_file(&file) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) } }
    if !new.chars().all(|c| c.is_ascii_graphic() && c != '"' && c != '\\') { return Err(std::io::Error::other("That doesn't look like an API key")) }
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    { use std::os::unix::fs::OpenOptionsExt; o.mode(0o600); }
    // Made anew, so that the permissions are the ones asked for here.
    let _ = std::fs::remove_file(&file);
    o.open(&file)?.write_all(format!("{before}{new}").as_bytes())
}

/// A value inside double quotes in what `curl` reads as its options.
fn quoted(v: &str) -> String { v.replace('\\', "\\\\").replace('"', "\\\"") }

/// The request to a provider, as options for `curl` given on its standard
/// input: neither the key nor the meeting is on a command line or in a file.
fn posted(by: &By, key: &str, request: &str) -> String {
    let (mut headers, body) = (vec!["content-type: application/json".to_string()], if by.by == "anthropic" {
        let mut b = serde_json::json!({"model": by.model(), "max_tokens": 16000, "stream": true, "system": SYSTEM, "messages": [{"role": "user", "content": request}]});
        // Should the model decline, the provider lets another of its models write instead.
        if by.model() == CLAUDE { b["fallbacks"] = "default".into() }
        b
    } else {
        serde_json::json!({"model": by.model(), "stream": true, "messages": [{"role": "system", "content": SYSTEM}, {"role": "user", "content": request}]})
    });
    if by.by == "anthropic" {
        headers.push(format!("x-api-key: {key}"));
        headers.push("anthropic-version: 2026-10-21".into());
        if by.model() == CLAUDE { headers.push("anthropic-beta: server-side-fallback-2026-07-01".into()) }
    } else if !key.is_empty() { headers.push(format!("authorization: Bearer {key}")) }
    let mut o = format!("url = \"{}\"\n", quoted(&by.address()));
    for h in headers { o.push_str(&format!("header = \"{}\"\n", quoted(&h))) }
    o.push_str(&format!("data = \"{}\"\n", quoted(&body.to_string())));
    o
}

/// What one line of a provider's answer adds to the notes, or what went wrong.
fn piece(line: &str) -> Result<String, String> {
    let line = line.trim();
    let json = line.strip_prefix("data:").map(str::trim).unwrap_or(line);
    if json.is_empty() || json == "[DONE]" || line.starts_with("event:") || line.starts_with(':') { return Ok(String::new()) }
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Ok(String::new()) };
    if let Some(e) = v.get("error") {
        return Err(e.get("message").and_then(|m| m.as_str()).or(e.as_str()).unwrap_or("The service reported an error").to_string())
    }
    if v["delta"]["stop_reason"] == "refusal" { return Err("The service declined to write these notes".into()) }
    // Claude sends "delta.text"; the OpenAI protocol "choices[0].delta.content".
    let text = if v["type"] == "content_block_delta" { v["delta"]["text"].as_str() } else { v["choices"][0]["delta"]["content"].as_str() };
    Ok(text.unwrap_or("").to_string())
}
/// Longer transcripts lose their middle before they are given to the model.
const MOST: usize = 90_000;

/// Added to the request for a meeting that was not held in English.
const SAME_LANGUAGE: &str = " Write the notes in the language the meeting was held in, but keep the two headings \"Decisions\" and \"Action items\" in English. Do not copy lines from the transcript and do not write who said what: sum up what was said, in your own words. Do not repeat the title, date or participants.";
/// What a Norwegian meeting is asked, in Norwegian: a small model writes in
/// the language it is asked in, whatever it is told about the meeting's.
const ASK_NB: &str = "Skriv referatet fra dette møtet på norsk (bokmål), i Markdown. Start fra mine egne notater: behold overskriftene og punktene mine, og fyll dem ut med detaljene fra transkripsjonen, som korte kulepunkter under noen få emneoverskrifter. Avslutt med en del \"Beslutninger\" og en del \"Oppgaver\", der hver oppgave starter med navnet på den som skal gjøre den. Si hver ting én gang. Utelat småprat. Bruk bare det som ble sagt i transkripsjonen eller står i notatene mine; er noe uavklart, si at det er uavklart. Ikke kopier linjer fra transkripsjonen og ikke skriv hvem som sa hva: oppsummer med egne ord. Ikke gjenta tittel, dato eller deltakere.";
/// The folder of the model that writes the notes, in every language (spec 19).
/// The folders of earlier versions' models ("writer", "writer-any") are not it.
const WRITER: &str = "writer-gemma4";
/// Memory a computer needs to write the notes itself: the model takes about
/// 5.5 GB while it writes, so a computer of 8 GB can and one of 6 GB cannot.
/// A computer sold as 8 GB reports somewhat less, what its graphics keep, so
/// the line is drawn between the two.
const ENOUGH: u64 = 7_000_000_000;

/// Memory it takes to write notes while a meeting is on: the speech models and a
/// video call want theirs too.  A computer of 16 GB has it, one of 12 does not.
const ENOUGH_FOR_BOTH: u64 = 14_000_000_000;
fn tight(memory: Option<u64>) -> bool { memory.is_some_and(|m| m < ENOUGH_FOR_BOTH) }

/// Memory that has to be free for the notes to be written here: what the model takes
/// while it writes, about 5.5 GB, and a little for everything else to go on.
const ROOM: u64 = 6_000_000_000;

/// What notes written on this computer wait for.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Held { Meeting, Memory }

/// Whether notes wait, on a computer with `total` memory of which `free` is free at this
/// moment, while a meeting is on or not.  It is what is free that decides, whatever the
/// computer has: a call and a browser can hold most of a large one.  It is asked for only
/// where it decides: not while a meeting holds the notes anyway.
pub fn held(total: Option<u64>, free: impl FnOnce() -> Option<u64>, meeting: bool) -> Option<Held> {
    if meeting && tight(total) { Some(Held::Meeting) } else if free().is_some_and(|free| free < ROOM) { Some(Held::Memory) } else { None }
}

impl Held {
    /// Whether notes wait for this also when they are `asked` for.  A meeting that is on holds them
    /// either way; memory that other programs hold does not: whoever asks has judged that.
    pub fn holds(self, asked: bool) -> bool { !(asked && self == Held::Memory) }
}

/// What the notes wait for just now, where they are written by the model on this computer.
pub fn held_now(data: &Path, meeting: bool) -> Option<Held> {
    if By::load(data).local() { held(memory(), || free(meeting), meeting) } else { None }
}

/// Free memory is asked for ahead of the notes, and nothing waits for the answer: where a
/// program is started to read it, the reading is there when the notes are asked for.
pub fn ahead(data: &Path) { if By::load(data).local() { free(true); } }

/// A figure of Linux's own account of its memory, in bytes.
fn kb(info: &str, field: &str) -> Option<u64> {
    Some(info.lines().find_map(|l| l.strip_prefix(field))?.trim().trim_end_matches("kB").trim().parse::<u64>().ok()? * 1024)
}

/// What the Mac counts as memory a program can be given, from what its `vm_stat` says: the
/// pages that are free, those that hold a file and those that can be purged.
fn free_pages(vm_stat: &str) -> Option<u64> {
    let pages = |field: &str| vm_stat.lines().find_map(|l| l.strip_prefix(field))?.trim().trim_end_matches('.').parse::<u64>().ok();
    let size: u64 = vm_stat.lines().next()?.split_once("page size of ")?.1.split(' ').next()?.parse().ok()?;
    Some((pages("Pages free:")? + pages("File-backed pages:")? + pages("Pages purgeable:")?) * size)
}

/// A figure Windows gives of itself, asked of PowerShell with no window.
fn windows_says(figure: &str) -> Option<u64> {
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-Command", figure]);
    #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    String::from_utf8_lossy(&c.output().ok()?.stdout).trim().parse().ok()
}

/// How long free memory that was read stands, where a program is started to read it.
const STANDS: Duration = Duration::from_secs(30);

/// The free memory as it was read last, when that was asked for, and whether it is being read again.
struct Free { read: Option<(Instant, Option<u64>)>, reading: bool }

/// The free memory by a reading that stands for half a minute, also one that could not be taken.
/// An older one is read again: at once, or, while a meeting is `listening`, behind its back,
/// so that the meeting never waits for it and goes by the reading there was.
fn standing(last: &'static Mutex<Free>, now: Instant, listening: bool, read: impl FnOnce() -> Option<u64> + Send + 'static) -> Option<u64> {
    let mut known = last.lock().unwrap();
    let old = known.read.and_then(|(_, free)| free);
    if known.read.is_some_and(|(at, _)| now.duration_since(at) < STANDS) { return old }
    if !listening {
        let free = read();
        known.read = Some((now, free));
        return free
    }
    if !known.reading {
        known.reading = true;
        std::thread::spawn(move || { let free = read(); *last.lock().unwrap() = Free { read: Some((now, free)), reading: false } });
    }
    old
}

/// How much memory is free at this moment: what a program can be given without others
/// being pushed out.  Linux says it in a file.  The Mac and Windows are asked with a program,
/// so there a reading stands ([`standing`]).  What cannot be read is not known, and not held
/// against the computer.
fn free(listening: bool) -> Option<u64> {
    if cfg!(target_os = "linux") { return kb(&std::fs::read_to_string("/proc/meminfo").ok()?, "MemAvailable:") }
    static LAST: Mutex<Free> = Mutex::new(Free { read: None, reading: false });
    standing(&LAST, Instant::now(), listening, || {
        if cfg!(target_os = "macos") { free_pages(&String::from_utf8_lossy(&Command::new("vm_stat").output().ok()?.stdout)) }
        else if cfg!(windows) { Some(windows_says("(Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory")? * 1024) }
        else { None }
    })
}

/// Whether notes wait while a meeting is on: they are written by the model on
/// this computer, and it has no memory for that and the meeting at once.
pub fn makes_way(data: &Path) -> bool { By::load(data).local() && tight(memory()) }

fn model_in(models: &Path, name: &str) -> Option<PathBuf> {
    let dir = models.join(name);
    let has = |ext: &str| std::fs::read_dir(&dir).is_ok_and(|d| d.flatten().any(|e| e.path().extension().is_some_and(|x| x == ext)));
    has("gguf").then_some(dir)
}

/// The folder with the notes model, when it has been downloaded.
pub fn model_dir(models: &Path) -> Option<PathBuf> { model_in(models, WRITER) }

/// Whether the notes model is still to be downloaded.  Not on a computer too
/// small to write with it: there is nothing to fetch for that one.
pub fn missing(models: &Path) -> bool { model_dir(models).is_none() && !too_small(memory()) }

/// Whether a computer with this much memory is too small to write the notes
/// itself.  Memory that could not be read is not held against it.
pub fn too_small(memory: Option<u64>) -> bool { memory.is_some_and(|m| m < ENOUGH) }

/// Why the notes are not written on this computer, when it is too small: the
/// other writers are offered, and no weaker one stands in (spec 19).
pub fn refusal(memory: Option<u64>) -> Option<&'static str> {
    too_small(memory).then_some("This computer doesn't have enough memory to write notes. Choose who writes them in Settings, or ask your own assistant.")
}

/// How much memory this computer has, read once.
pub fn memory() -> Option<u64> {
    static READ: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *READ.get_or_init(|| {
        if cfg!(target_os = "linux") {
            kb(&std::fs::read_to_string("/proc/meminfo").ok()?, "MemTotal:")
        } else if cfg!(target_os = "macos") {
            let out = Command::new("sysctl").args(["-n", "hw.memsize"]).output().ok()?;
            String::from_utf8_lossy(&out.stdout).trim().parse().ok()
        } else if cfg!(windows) { windows_says("(Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory") } else { None }
    })
}

/// Whether a text is Norwegian, by how many of its words are among the commonest Norwegian ones.
/// Danish has the same commonest words, so the words the two spell apart settle it:
/// a text with more of the Danish ones is Danish, and is asked as any other language.
pub fn norwegian(text: &str) -> bool {
    const ONLY_NORWEGIAN: &[&str] = &["av", "bli", "blir", "ble", "vart", "vært", "hva", "kva", "nå", "mye", "noe", "noen", "etter", "uke", "veke", "meg", "deg", "seg", "oss",
        "enn", "inn", "opp", "ut", "ha", "gjøre", "si", "ta", "dere", "ferdig", "kanskje", "ikkje", "eg"];
    const ONLY_DANISH: &[&str] = &["af", "blive", "bliver", "blev", "været", "hvad", "nu", "meget", "noget", "nogen", "nogle", "efter", "uge", "mig", "dig", "sig", "os",
        "end", "ind", "op", "ud", "have", "gøre", "sige", "tage", "jer", "færdig", "færdige", "måske"];
    let count = |these: &[&str]| each_word(text).filter(|w| these.contains(&w.as_str())).count();
    common_share(text, &["og", "det", "er", "som", "på", "ikke", "jeg", "vi", "har", "med", "til", "av", "en", "at", "for", "skal"], 12)
        && count(ONLY_DANISH) <= count(ONLY_NORWEGIAN)
}

/// The words of a text, in small letters.
fn each_word(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).map(|w| w.to_lowercase())
}

/// Whether at least `percent` of the words of a text are among `common`.
fn common_share(text: &str, common: &[&str], percent: usize) -> bool {
    let (mut all, mut hits) = (0usize, 0usize);
    for w in each_word(text) {
        all += 1;
        if common.contains(&w.as_str()) { hits += 1 }
    }
    all > 0 && hits * 100 >= all * percent
}

/// Whether a text is English, by how many of its words are among the
/// commonest English ones: that decides the language the model is asked in.
pub fn english(text: &str) -> bool {
    common_share(text, &["the", "and", "that", "you", "this", "what", "with", "are", "have", "will", "they", "not", "of", "it"], 8)
}

/// Whether a saved meeting was held in English, all but a few words of it:
/// only then can the model that writes English write its notes.  A meeting
/// that is half in another language is not English, however many English
/// words it has.  A line says its own language where the meeting was saved
/// as a mixed one (`(00:10, no)`); elsewhere its longer lines are read.
pub fn held_in_english(saved: &str) -> bool {
    let lines: Vec<(Option<&str>, &str)> = section(saved, "## Transcript").unwrap_or_default().into_iter().filter(|l| l.starts_with("**")).filter_map(|l| {
        let (label, said) = l.split_once("): ")?;
        let lang = label.rsplit_once(", ").map(|(_, lang)| lang).filter(|lang| lang.len() == 2 && lang.chars().all(|c| c.is_ascii_lowercase()));
        Some((lang, said))
    }).collect();
    let count = |text: &str| text.split_whitespace().count();
    let (mut all, mut english_words) = (0, 0);
    if lines.iter().any(|(lang, _)| lang.is_some()) {
        for (lang, said) in &lines { all += count(said); if *lang == Some("en") { english_words += count(said) } }
    } else {
        // Line by line, the ones long enough to tell by; a short one says too little.
        for (_, said) in lines.iter().filter(|(_, said)| count(said) >= 8) { all += count(said); if english(said) { english_words += count(said) } }
        if all == 0 { return english(&spoken(saved)) }
    }
    all > 0 && english_words * 10 >= all * 9
}

/// What was said in a saved meeting, without names and times.
fn spoken(saved: &str) -> String {
    section(saved, "## Transcript").unwrap_or_default().iter().filter_map(|l| l.split_once("): ").map(|(_, said)| said)).collect::<Vec<_>>().join(" ")
}

/// The helper program with the notes model, when both are installed.  One
/// model writes every language: it is asked in the meeting's own (spec 19).
pub fn command(models: &Path) -> Option<Command> {
    let exe = std::env::current_exe().ok()?;
    let writer = exe.parent()?.join(if cfg!(windows) { "elg-writer.exe" } else { "elg-writer" });
    if !writer.exists() { return None }
    let dir = model_dir(models)?;
    let mut c = considerate(&writer);
    c.arg(dir);
    Some(c)
}

/// A program that lets everything else on the computer go first: the notes
/// may take minutes, and the user goes on working.
fn considerate(program: &Path) -> Command {
    #[cfg(unix)] {
        let nice = Path::new("/usr/bin/nice");
        if nice.exists() { let mut c = Command::new(nice); c.args(["-n", "10"]).arg(program); return c }
    }
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut c = Command::new(program);
    #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0000_4000); }   // below normal priority
    c
}

/// The headings of the sections the app itself ends a saved meeting with.
const CLOSING: [&str; 4] = ["## Summary", "## Decisions and action items", "## Questions", "## Transcript"];

/// Whether a line is a point as the app writes them in its closing
/// sections: it ends by citing who said it, `(**Anna**, 01:26)` or `(**Anna**)`.
fn cited(line: &str) -> bool {
    let Some((_, cite)) = line.trim().strip_prefix("- ").and_then(|point| point.rsplit_once("(**")) else { return false };
    let Some((name, after)) = cite.split_once("**") else { return false };
    let clock = |c: &str| !c.is_empty() && c.chars().all(|c| c.is_ascii_digit() || c == ':');
    !name.is_empty() && (after == ")" || after.strip_prefix(", ").and_then(|c| c.strip_suffix(')')).is_some_and(clock))
}

/// Where the app's closing sections start, at or after `from`.  They are
/// told by where they stand and by their shape, never by a heading alone: a
/// heading of the same name that the user typed, with their own words under
/// it, is part of their notes.
fn closing_from(lines: &[&str], from: usize) -> usize {
    let filled = |a: usize, z: usize| lines[a..z].iter().copied().filter(|l| !l.trim().is_empty()).collect::<Vec<_>>();
    let mut end = lines.len();
    // The transcript comes last, under the last heading of that name.  Whatever stands in it
    // belongs to it, a line somebody added by hand as well, as long as there is speech in it.
    if let Some(t) = (from..end).rev().find(|&k| lines[k] == "## Transcript") {
        let said = filled(t + 1, end);
        if said.is_empty() || said.iter().any(|l| l.starts_with("**") || l.starts_with('~')) { end = t }
    }
    // Above it each of our sections in turn, while every line under its heading is a point of ours.
    while let Some(h) = (from..end).rev().find(|&k| CLOSING[..3].contains(&lines[k])) {
        let points = filled(h + 1, end);
        if points.is_empty() || !points.iter().all(|l| cited(l)) { break }
        end = h;
    }
    end
}

/// Whether a line is one the app puts above written notes, in today's words or in those of the
/// notes people already have.  A line that somebody typed is not taken for one, however like it is.
pub(crate) fn by_line(line: &str) -> bool {
    let today = ["_Written by Elg._", "_Written by your assistant._", "_Written by your own command._"].contains(&line)
        || (line.starts_with("_Written by Elg with ") && line.ends_with("._"));
    let before = (line.starts_with("_Written by ") || line.starts_with("_Written on this computer "))
        && (line.ends_with(" the transcript._") || line.ends_with(" the transcript below._"));
    today || before
}

/// A saved meeting taken apart: what stands above the notes, the written
/// notes (once somebody has written them), what the user typed, and the
/// app's closing sections.  Headings the user typed are part of their notes,
/// whatever they say: the app's own are told by where they stand.
struct Parts<'a> { head: Vec<&'a str>, written: Option<Vec<&'a str>>, typed: Vec<&'a str>, closing: Vec<&'a str> }

fn parts(saved: &str) -> Parts<'_> {
    let lines: Vec<&str> = saved.lines().collect();
    let notes = lines.iter().position(|l| *l == "## Notes");
    let from = notes.map_or(0, |n| n + 1);
    let end = closing_from(&lines, from);
    let Some(notes) = notes else {
        return Parts { head: lines[..end].to_vec(), written: None, typed: vec![], closing: lines[end..].to_vec() }
    };
    let by_somebody = lines[from..end].iter().find(|l| !l.trim().is_empty()).is_some_and(|l| by_line(l));
    let (written, typed) = if by_somebody {
        let mine = (from..end).find(|&k| lines[k] == "## My notes");
        (Some(lines[from..mine.unwrap_or(end)].to_vec()), mine.map_or(vec![], |m| lines[m + 1..end].to_vec()))
    } else { (None, lines[from..end].to_vec()) };
    Parts { head: lines[..notes].to_vec(), written, typed, closing: lines[end..].to_vec() }
}

/// The lines of one of the app's own sections, without its heading.
fn section<'a>(saved: &'a str, heading: &str) -> Option<Vec<&'a str>> {
    let p = parts(saved);
    match heading {
        "## Notes" => p.written.or_else(|| saved.lines().any(|l| l == "## Notes").then_some(p.typed)),
        "## My notes" => p.written.map(|_| p.typed),
        _ => {
            // The transcript is what stands under the last heading of that name, to the end.
            if heading == "## Transcript" {
                let at = p.closing.iter().rposition(|l| *l == heading)?;
                return Some(p.closing[at + 1..].to_vec())
            }
            let mut lines = p.closing.into_iter().skip_while(|l| *l != heading);
            lines.next()?;
            Some(lines.take_while(|l| !CLOSING.contains(l)).collect())
        }
    }
}

/// What the user typed: "My notes" once the notes have been written, "Notes" before.
fn own_notes(saved: &str) -> String {
    let text = parts(saved).typed.join("\n");
    let text = text.trim_matches(['\n', '\r']).trim_end();
    if text.trim() == "_No notes typed._" { String::new() } else { text.to_string() }
}

/// Where in a saved meeting, in English, what the user typed stands, by line.
pub(crate) fn own_lines(saved: &str) -> std::ops::Range<usize> {
    let typed = parts(saved).typed;
    let from = typed.first().map_or(0, |l| saved[..l.as_ptr() as usize - saved.as_ptr() as usize].matches('\n').count());
    from..from + typed.len()
}

/// What to ask the model about a saved meeting.  `None` when nothing was transcribed.
pub fn request(saved: &str) -> Option<String> {
    let said: Vec<String> = section(saved, "## Transcript")?.iter().filter(|l| l.starts_with("**") || pause(l)).map(|l| {
        // A pause in the recording: "[Paused at 14:05 and resumed at 14:12. ...]"
        if pause(l) { return format!("[{}]", l.trim_matches('_')) }
        // "**Anna** (01:32): text" -> "**Anna**: text"
        match (l.find("** ("), l.find("): ")) { (Some(a), Some(b)) if a < b => format!("{}**: {}", &l[..a], &l[b + 3..]), _ => l.to_string() }
    }).collect();
    if !said.iter().any(|l| l.starts_with("**")) { return None }
    let paused = said.iter().any(|l| l.starts_with('['));
    let mut said = said.join("\n");
    if said.len() > MOST {
        let (mut a, mut b) = (MOST / 2, said.len() - MOST / 2);
        while !said.is_char_boundary(a) { a -= 1 }
        while !said.is_char_boundary(b) { b += 1 }
        said = format!("{}\n[...]\n{}", &said[..a], &said[b..]);
    }
    let mut head = saved.lines();
    let title = head.next().unwrap_or("").trim_start_matches("# ").to_string();
    let when = head.find(|l| !l.trim().is_empty()).unwrap_or("");
    let (date, length) = when.split_once(" · ").unwrap_or((when, ""));
    let people = crate::meeting::people_in(saved);
    let nb = !held_in_english(saved) && norwegian(&spoken(saved));
    let same = if held_in_english(saved) || nb { "" } else { SAME_LANGUAGE };
    let gap = match (paused, nb) { (false, _) => "", (true, false) => PAUSED, (true, true) => PAUSED_NB };
    let (ask, words) = if nb { (ASK_NB, ["Tittel", "Dato", "Varighet", "Deltakere: Meg", "Mine notater"]) } else { (ASK, ["Title", "Date", "Duration", "Participants: Me", "My notes"]) };
    let [t, d, l, p, n] = words;
    let mut o = format!("{ask}{same}{gap}\n\n{t}: {title}\n{d}: {date}\n");
    if !length.is_empty() { o.push_str(&format!("{l}: {length}\n")) }
    if !people.is_empty() { o.push_str(&format!("{p}, {}\n", people.join(", "))) }
    // My notes as I wrote them: the moments the app noted beside the items are not mine.
    let notes = own_notes(saved);
    let notes = notes.lines().map(|l| crate::checklist::moment_span(l).map_or(l, |(from, _)| &l[..from])).collect::<Vec<_>>().join("\n");
    if !notes.is_empty() { o.push_str(&format!("\n{n}:\n{notes}\n")) }
    o.push_str(&format!("----------\n{said}"));
    Some(o)
}

/// The text without the marks of the transcript's lines (`t-0019`), which
/// the model sometimes copies from what it was given, nor the brackets and
/// commas that only held one.
fn without_marks(text: &str) -> String {
    let (mut out, mut rest, mut found) = (String::new(), text, false);
    while let Some(at) = rest.find("t-") {
        let digits = rest[at + 2..].bytes().take_while(u8::is_ascii_digit).count();
        let (before, after) = (&rest[..at], &rest[at + 2 + digits..]);
        let part_of_word = |c: char| c.is_alphanumeric() || c == '-';
        if digits < 4 || before.ends_with(part_of_word) || after.starts_with(part_of_word) {
            out.push_str(&rest[..at + 2]);
            rest = &rest[at + 2..];
            continue;
        }
        out.push_str(before);
        let kept = out.trim_end_matches('^').trim_end_matches([' ', ',', ';']).len();
        out.truncate(kept);
        (rest, found) = (after, true);
    }
    out.push_str(rest);
    if found { out.replace(" ()", "").replace(" []", "").replace("(, ", "(") } else { out }
}

/// The name of a heading, if the line is one.  A line that is all bold is a
/// heading the model did not mark as one.
fn heading(bare: &str) -> Option<&str> {
    let bold = bare.len() > 4 && bare.starts_with("**") && bare.ends_with("**") && !bare[2..bare.len() - 2].contains("**");
    (bare.starts_with('#') || bold).then(|| bare.trim_start_matches('#').trim().trim_matches('*').trim().trim_end_matches(':').trim_end_matches('*'))
}
/// Whether a heading with this name is where decisions or action items are read from.
fn holds_outcomes(name: &str) -> bool { let n = name.to_lowercase(); ["decision", "action item", "beslutning", "oppgave", "vedtak"].iter().any(|w| n.starts_with(w)) }

/// A point without a box in front of it, ticked or not.
fn unboxed(point: &str) -> &str { ["[ ]", "[x]", "[X]"].iter().find_map(|b| point.strip_prefix(b)).unwrap_or(point).trim_start() }

/// A point with who does it first, wherever it stands: "Me will send it" is "Me: send it".
fn task(point: &str) -> String {
    let point = unboxed(point);
    ["Me will ", "Me to ", "**Me** will ", "**Me** to "].iter().find_map(|w| point.strip_prefix(w)).filter(|what| !what.starts_with("not ")).map_or_else(|| point.to_string(), |what| format!("Me: {what}"))
}

/// What was decided and who does what first: that is what somebody comes back for.
/// A part that only says there was nothing is left out.
fn outcomes_first(tidied: &str) -> String {
    let mut parts: Vec<Vec<&str>> = vec![vec![]];
    for line in tidied.lines() { if line.starts_with("### ") { parts.push(vec![]) } parts.last_mut().expect("one part").push(line) }
    let place = |part: &[&str]| part.first().and_then(|l| l.strip_prefix("### ")).map_or(0, |name| {
        let name = name.to_lowercase();
        if !holds_outcomes(&name) { 3 } else if name.starts_with("action") || name.starts_with("oppgave") { 2 } else { 1 }
    });
    // "No decisions were stated", but not "No discount this year".
    let nothing = |only: &str| { let only = only.to_lowercase(); only.len() < 90 && ["none", "no decision", "no action", "nothing was", "ingen beslutning", "ingen oppgave", "ingen vedtak"].iter().any(|w| only.starts_with(w)) };
    parts.retain(|part| !matches!(place(part), 1 | 2) || !(part.len() == 1 || said_of(part).is_some_and(nothing)));
    // Points the model put under no heading get one, or they would stand under the last action item.
    let decided = parts.iter().filter_map(|p| p.first()).find(|l| l.strip_prefix("### ").is_some_and(holds_outcomes)).copied();
    if let Some(decided) = decided.filter(|_| parts[0].iter().any(|l| l.starts_with("- "))) {
        let norwegian = ["beslutning", "oppgave", "vedtak"].iter().any(|w| decided[4..].to_lowercase().starts_with(w));
        parts[0].insert(0, if norwegian { "### Gjennomgått" } else { "### Discussed" });
    }
    parts.sort_by_key(|part| place(part));
    // One empty line under every heading, as in the rest of the note.
    let spaced = |part: Vec<&str>| match part.split_first() {
        Some((name, under)) if name.starts_with("### ") => format!("{name}\n\n{}", under.join("\n").trim_matches('\n')),
        _ => part.join("\n"),
    };
    parts.into_iter().map(|part| spaced(part).trim().to_string()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n\n")
}
/// The one thing a part says, when it says only one.
fn said_of<'a>(part: &[&'a str]) -> Option<&'a str> {
    let mut said = part[1..].iter().map(|l| unboxed(l.trim_start().trim_start_matches('-').trim_start())).filter(|l| !l.is_empty());
    said.next().filter(|_| said.next().is_none())
}

/// The model's text as it goes into the file: its headings one level under
/// "Notes", plain "-" bullets, and action items as tasks Obsidian can tick.
/// The model ticks nothing (spec promise 14), whatever it wrote.
fn tidy(written: &str, title: &str) -> String {
    let (mut out, mut tasks, mut first, mut top) = (String::new(), false, true, true);
    for line in without_marks(written.trim()).lines() {
        let line = line.trim_end();
        let bare = line.trim();
        // The meeting's own heading already says these.
        if top && ["**Date", "**Duration", "**Participants", "**Title", "Date:", "Duration:", "Participants:", "Title:"].iter().any(|p| bare.starts_with(p)) { continue }
        if let Some(name) = heading(bare) {
            let lower = name.to_lowercase();
            // A heading that only repeats the meeting's title is left out.
            if std::mem::take(&mut first) && (lower.contains(&title.to_lowercase()) || lower.contains("meeting notes")) { continue }
            tasks = lower.starts_with("action item") || lower.starts_with("oppgave");
            out.push_str(&format!("### {name}\n"));
            continue;
        }
        // Some headings come with an empty line under them and some without: `outcomes_first` gives each one.
        if bare.is_empty() && out.lines().last().is_some_and(|l| l.starts_with("### ")) { continue }
        if !bare.is_empty() { first = false; top = false }
        let indent = &line[..line.len() - line.trim_start().len()];
        let body = line.trim_start();
        // "1. " and "2) " in front of an action item say no more than a bullet does.
        let numbered = || body.split_once(['.', ')']).filter(|(n, rest)| !n.is_empty() && n.len() <= 2 && n.chars().all(|c| c.is_ascii_digit()) && rest.starts_with(' ')).map(|(_, rest)| rest.trim_start());
        match body.strip_prefix("* ").or_else(|| body.strip_prefix("- ")) {
            Some(point) if tasks && indent.is_empty() => out.push_str(&format!("- [ ] {}\n", task(point.trim_start()))),
            Some(point) => out.push_str(&format!("{indent}- {}\n", task(point.trim_start()))),
            // Under "Action items" every line is one, with a bullet in front of it or not.
            None if tasks && indent.is_empty() && !body.is_empty() => out.push_str(&format!("- [ ] {}\n", task(numbered().unwrap_or(body)))),
            None => { out.push_str(line); out.push('\n') }
        }
    }
    outcomes_first(out.trim())
}

/// The saved meeting with the written notes in it.  The user's own notes
/// move under "My notes"; the picked-out summary lines give way to the
/// written ones; the transcript stays as it is.
pub fn place(saved: &str, written: &str) -> String { place_by(saved, written, &By::default().line()) }

fn place_by(saved: &str, written: &str, by: &str) -> String {
    let title = saved.lines().next().unwrap_or("").trim_start_matches("# ");
    let head = parts(saved).head;
    // A task the user ticked in the notes written before stays ticked; one the new notes do not have is kept below them.
    let ticked: Vec<String> = parts(saved).written.map(|w| crate::checklist::items(&w.join("\n")).into_iter().filter(|i| i.done).map(|i| i.words).collect()).unwrap_or_default();
    let (mut notes, left) = crate::checklist::tick_again(&tidy(written, title), &ticked);
    if !left.is_empty() {
        notes = format!("{}\n\n### Already done\n\n{}", notes.trim_end(), left.iter().map(|w| format!("- [x] {w}")).collect::<Vec<_>>().join("\n"));
    }
    let mut o = format!("{}\n\n## Notes\n\n{by}\n\n{notes}\n", head.join("\n").trim_end());
    let notes = own_notes(saved);
    if !notes.is_empty() { o.push_str(&format!("\n## My notes\n\n{notes}\n")) }
    if let Some(asked) = section(saved, "## Questions") { o.push_str(&format!("\n## Questions\n\n{}\n", asked.join("\n").trim())) }
    if let Some(said) = section(saved, "## Transcript") { o.push_str(&format!("\n## Transcript\n\n{}\n", said.join("\n").trim())) }
    o
}

/// A decision or an action item in a summary an assistant wrote, with the
/// words from the meeting it rests on.
pub struct Point { pub text: String, pub quote: String }

/// A quote of fewer words than this is in every meeting.
const QUOTE_WORDS: usize = 3;

/// The words of a text, in small letters, one space apart and with a space at each end.
fn words(text: &str) -> String {
    let words: Vec<String> = text.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    format!(" {} ", words.join(" "))
}

/// What an assistant is given of a saved meeting (spec: Given): all of it but
/// the lines the user dropped from the transcript.
pub fn given(whole: &str) -> String {
    let kept: Vec<&str> = whole.lines().filter(|l| !l.starts_with("~~**")).collect();
    let mut out = kept.join("\n").replace("\n\n\n\n", "\n\n");
    if whole.ends_with('\n') { out.push('\n') }
    out
}

/// Why an assistant's summary was not taken.
#[derive(Debug, PartialEq)]
pub enum Refused {
    /// These quotes are not in the meeting.
    Quotes(Vec<String>),
    /// The summary has a heading for decisions or action items of its own.
    Outcomes,
    /// These decisions rest on something that was only asked.
    Asked(Vec<String>),
    /// A point, and a number in it that is not in what it quotes.
    Numbers(Vec<(String, String)>),
    /// These are to do something and were not in the meeting.
    Owners(Vec<String>),
}

/// What a point of a summary may rest on, each as its words: the user's
/// notes, and every line of the transcript that was kept.
fn said_in(whole: &str) -> Vec<String> {
    let mut said: Vec<String> = section(whole, "## Transcript").unwrap_or_default().iter().filter(|l| l.starts_with("**"))
        // What was said, without who said it and when: a name and a clock are not words of the meeting.
        .map(|l| words(l.split_once("): ").map_or(l, |(_, said)| said))).collect();
    said.push(words(&own_notes(whole)));
    said
}
/// Whether the quote is long enough to mean something and is in one of these, word for word.
/// The words of a quote.  Given as the whole line of a transcript, with who
/// spoke and when in front, it is a quote of what was said in that line.
fn quote_words(quote: &str) -> String {
    let line = quote.trim().trim_start_matches('~');
    words(if line.starts_with("**") { line.split_once("): ").map_or(line, |(_, said)| said) } else { line })
}

fn rests_on(said: &[String], quote: &str) -> bool {
    let quote = quote_words(quote);
    quote.split_whitespace().count() >= QUOTE_WORDS && said.iter().any(|part| part.contains(&quote))
}
fn one_line(text: &str) -> String { text.split_whitespace().collect::<Vec<_>>().join(" ") }

/// Whether the quote is only ever part of a question in these: every sentence that holds all of it ends with "?".
fn only_asked<'a>(parts: impl Iterator<Item = &'a str>, quote: &str) -> bool {
    let (quote, mut found, mut asked) = (quote_words(quote), false, true);
    for part in parts {
        for sentence in part.split_inclusive(['.', '?', '!']) {
            if !words(sentence).contains(&quote) { continue }
            found = true;
            asked &= sentence.ends_with('?');
        }
    }
    found && asked
}

/// The small numbers as people say them, in English and Norwegian, so that "two months" bears out "2 months".
const SPOKEN: [(&str, &[&str]); 12] = [("1", &["one", "en", "ett", "én", "ei"]), ("2", &["two", "to"]), ("3", &["three", "tre"]), ("4", &["four", "fire"]),
    ("5", &["five", "fem"]), ("6", &["six", "seks"]), ("7", &["seven", "sju", "syv"]), ("8", &["eight", "åtte"]), ("9", &["nine", "ni"]),
    ("10", &["ten", "ti"]), ("11", &["eleven", "elleve"]), ("12", &["twelve", "tolv"])];

/// Words that say a line is Norwegian.
const NORWEGIAN: [&str; 14] = ["og", "er", "det", "ikke", "vi", "jeg", "som", "har", "med", "skal", "blir", "dem", "kroner", "av"];

/// The first number in a point that none of the parts it quotes from has, as a figure or as a word.
fn unsaid_number(said: &[String], point: &Point) -> Option<String> {
    let quote = quote_words(&point.quote);
    let from: Vec<&str> = said.iter().filter(|part| part.contains(&quote)).flat_map(|part| part.split_whitespace()).collect();
    // "to" is two and "fire" is four in Norwegian; in an English line they are only words.  A line
    // is Norwegian by its own small words, or, when it is too short to tell, by the meeting it is in.
    let norwegian = !english(&from.join(" ")) && (from.iter().any(|w| NORWEGIAN.contains(w)) || !english(&said.join(" ")));
    let counts = |w: &str| norwegian || !["to", "fire", "en", "ti"].contains(&w);
    // "Speaker 2" is what somebody is called, not a figure.
    let text = point.text.strip_prefix("Speaker ").and_then(|rest| rest.split_once(':')).map_or(point.text.as_str(), |(_, rest)| rest);
    let borne_out = |n: &str| from.contains(&n) || SPOKEN.iter().any(|(figure, spoken)| *figure == n && spoken.iter().any(|w| counts(w) && from.contains(w)));
    words(text).split_whitespace().find(|w| w.chars().any(|c| c.is_ascii_digit()) && !borne_out(w)).map(str::to_string)
}

/// Who an action item is for, when it starts with a name and a colon.
fn owner(text: &str) -> Option<&str> {
    let (who, _) = text.split_once(':')?;
    (!who.trim().is_empty() && who.split_whitespace().count() <= 3).then_some(who.trim())
}

/// Whether one of these names is in the meeting: in its heading lines, as a speaker, or in what was said or noted.
fn was_there(whole: &str, said: &[String], who: &str) -> bool {
    let head: Vec<&str> = whole.lines().take_while(|l| !l.starts_with("## ")).collect();
    // Who spoke, by the labels in front of their lines.
    let spoke: Vec<&str> = section(whole, "## Transcript").unwrap_or_default().into_iter()
        .filter_map(|l| l.trim_start_matches('~').strip_prefix("**")?.split_once("** (").map(|(name, _)| name)).collect();
    let head = words(&[head, spoke].concat().join(" "));
    // One letter, an initial, is nobody's name.
    words(who).split_whitespace().filter(|name| name.chars().count() > 1).any(|name| {
        let name = format!(" {name} ");
        head.contains(&name) || said.iter().any(|part| part.contains(&name))
    })
}

/// Whoever a task is for when it is for nobody in particular.
const NOBODY: [&str; 26] = ["team", "all", "everyone", "everybody", "we", "i", "me", "you", "action", "item", "task", "todo", "note", "owner", "open", "tbd", "unassigned", "nobody", "alle", "vi", "jeg", "meg", "du", "deg", "laget", "ingen"];

/// Words that follow a name when notes say what somebody said or thought.  Not "is" or
/// "will": those follow any noun, and "Target is the holidays" names nobody.
const REPORTS: [&str; 22] = ["said", "says", "raised", "noted", "suggested", "proposed", "asked", "agreed", "mentioned", "confirmed", "expressed", "wants", "wanted",
    "thinks", "thought", "volunteered", "offered", "sa", "sier", "foreslo", "mente", "lovet"];

/// How the tens and the teens are said, in English and Norwegian.
const TENS: [(u64, &[&str]); 17] = [(13, &["thirteen", "tretten"]), (14, &["fourteen", "fjorten"]), (15, &["fifteen", "femten"]), (16, &["sixteen", "seksten"]),
    (17, &["seventeen", "sytten"]), (18, &["eighteen", "atten"]), (19, &["nineteen", "nitten"]), (20, &["twenty", "tjue", "tyve"]), (30, &["thirty", "tretti", "tredve"]),
    (40, &["forty", "førti"]), (50, &["fifty", "femti", "half", "halv", "halvparten"]), (60, &["sixty", "seksti"]), (70, &["seventy", "sytti"]), (80, &["eighty", "åtti"]),
    (90, &["ninety", "nitti"]), (100, &["hundred", "hundre"]), (1000, &["thousand", "tusen"])];

/// The words a figure is said with, each as the ways to say it: 45 is "forty" and "five",
/// 1200 is "twelve" and "hundred" or "one" and "thousand" and "two" and "hundred".  `None`
/// for a figure too long to be said.
fn said_as(n: u64) -> Option<Vec<&'static [&'static str]>> {
    let of = |n: u64| -> &'static [&'static str] {
        TENS.iter().find(|(m, _)| *m == n).map(|(_, w)| *w).or_else(|| SPOKEN.iter().find(|(f, _)| f.parse() == Ok(n)).map(|(_, w)| *w)).unwrap_or(&[])
    };
    let mut parts = vec![];
    let (millions, thousands, hundreds, rest) = (n / 1_000_000, n / 1000 % 1000, n / 100 % 10, n % 100);
    if millions > 0 { return (millions < 1000 && n.is_multiple_of(1_000_000)).then(|| vec![&["million", "millioner", "millions"][..]]) }
    if thousands > 0 { parts.extend(said_as(thousands)?); parts.push(of(1000)) }
    if hundreds > 0 { parts.push(of(hundreds)); parts.push(of(100)) }
    if rest > 0 {
        if !of(rest).is_empty() { parts.push(of(rest)) } else { parts.push(of(rest / 10 * 10)); parts.push(of(rest % 10)) }
    }
    Some(parts)
}

/// Words that start a sentence in notes and are nobody's name.
const COMMON: [&str; 24] = ["the", "this", "that", "they", "there", "team", "everyone", "nobody", "someone", "management", "marketing", "sales", "engineering", "design",
    "support", "finance", "legal", "customers", "users", "participants", "attendees", "speakers", "laget", "alle"];

/// Whether so little was said and typed that notes written from it would be mostly made up.
pub fn too_thin(saved: &str) -> bool {
    let said: usize = section(saved, "## Transcript").unwrap_or_default().iter().filter(|l| l.starts_with("**"))
        .map(|l| l.split_once("): ").map_or(*l, |(_, said)| said).split_whitespace().count()).sum();
    said + own_notes(saved).split_whitespace().count() < 40
}

/// The notification that a meeting's notes are ready: what it says, and under that which
/// meeting's.  None with Elg in front: there the line in its window says it.
pub fn ready(meeting: &str, in_front: bool) -> Option<(String, String)> {
    (!in_front).then(|| (crate::words::t("The notes are ready"), meeting.to_string()))
}

/// About how many seconds are left of writing notes from `read` characters of meeting,
/// `spent` seconds in, when `last` time so many characters took so many seconds.  None
/// when nothing was written here before, and once it has taken longer than that.
pub fn left(read: usize, spent: u64, last: Option<(usize, u64)>) -> Option<u64> {
    let (was, took) = last?;
    (read as u64 * took).checked_div(was as u64)?.checked_sub(spent).filter(|left| *left > 0)
}

/// That many seconds, as the page says them.
pub fn left_said(seconds: u64) -> String {
    match (seconds + 30) / 60 {
        0 => crate::words::t("Less than a minute left."),
        1 => crate::words::t("About a minute left."),
        n => crate::words::fill("About {n} minutes left.", &[("n", &n)]),
    }
}

/// Where a saved meeting's written notes stand, as the app that shows the meeting knows it.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Stands {
    /// They are being written: the words there are so far, and about how long is left ([`Job::left`]).
    pub writing: Option<(usize, Option<String>)>,
    /// They wait their turn, behind `another` meeting's notes or for what holds them.
    pub queued: bool, pub another: bool,
    /// They wait for the download to bring what writes them ([`crate::welcome::waiting`]).
    pub download: bool,
    /// Why there are none, where they could not be written.
    pub why: Option<String>,
    /// Enough was said and there are none ([`unwritten`]): cut off while they were written, or saved before they could be.
    pub missing: bool,
}

/// What is said above a saved meeting of its written notes, and whether **Write them now** is
/// offered with it: where they can be had for the asking.  `held` tells what notes wait for just
/// now ([`held_now`]), and is asked only where that decides.
pub fn above(notes: &Stands, held: impl Fn() -> Option<Held>) -> (String, bool) {
    use crate::words::{fill, t};
    let (said, offer) = match &notes.writing {
        Some((0, _)) => (t("Writing the notes: reading the meeting…"), false),
        Some((1, _)) => (t("Writing the notes: 1 word so far…"), false),
        Some((n, _)) => (fill("Writing the notes: {n} words so far…", &[("n", n)]), false),
        None if notes.queued && notes.another => (t("I'm writing another meeting's notes first. These come next."), false),
        None if notes.queued && held() == Some(Held::Meeting) => (t("I'll write these notes when the meeting is over."), false),
        None if notes.queued => (t("I'll write these notes when there is enough memory free."), true),
        None if notes.download => (crate::welcome::waiting_said(), false),
        None => match &notes.why {
            Some(why) => (fill("No written notes. {why}", &[("why", why)]), false),
            None if notes.missing => (t("I didn't get to write these notes."), true),
            None => (String::new(), false),
        },
    };
    match &notes.writing { Some((_, Some(left))) => (format!("{said} {left}"), offer), _ => (said, offer) }
}

/// What `by` read the last time it wrote notes here, and the seconds it took.
fn pace(data: &Path, by: &str) -> Option<(usize, u64)> {
    let kept: serde_json::Value = serde_json::from_slice(&std::fs::read(data.join("notes-pace.json")).ok()?).ok()?;
    if kept["by"] != by { return None }
    Some((kept["read"].as_u64()? as usize, kept["seconds"].as_u64()?))
}

fn keep_pace(data: &Path, by: &str, read: usize, seconds: u64) {
    let file = data.join("notes-pace.json");
    if let Err(e) = crate::write_atomic(&file, serde_json::json!({ "by": by, "read": read, "seconds": seconds }).to_string().as_bytes()) { eprintln!("elg: {}: {e}", file.display()) }
}

/// Whether a saved meeting, read with its transcript, has enough said in it to write notes
/// from and has none: the writing was cut off, or never begun.
pub fn unwritten(whole: &str) -> bool {
    parts(whole).written.is_none() && !too_thin(whole) && section(whole, "## Transcript").is_some_and(|said| said.iter().any(|l| l.starts_with("**")))
}

/// Whether what a writer sent back is notes to read, and not data: a model given a very
/// long meeting sometimes answers with a JSON object in place of Markdown.
pub fn reads_as_notes(written: &str) -> bool {
    let text = written.trim().trim_start_matches("```json").trim_start_matches("```").trim_start();
    // An object, or a list of them, opens with a brace and then a name in quotes.  Cut short
    // by the writer's length limit it no longer parses, so it is known by how it starts.
    let inside = text.strip_prefix("[").map_or(text, str::trim_start).strip_prefix('{');
    !inside.is_some_and(|rest| rest.trim_start().starts_with('"'))
}

/// Notes somebody wrote from a meeting, a model as a rule, with the lines
/// taken out that the meeting does not bear out, and how many those were:
/// a figure nobody said, a task for somebody who was not there, a name
/// nobody mentioned.  It is a sieve and not a proof: what it lets through
/// is not thereby true, but what it holds back was never in the meeting.
pub fn honest(whole: &str, written: &str) -> (String, usize) {
    // What the meeting holds: its head, what was typed and what was said.  Not notes written
    // before: what a model made up last time is no evidence this time.
    let head: Vec<&str> = whole.lines().take_while(|l| !l.starts_with("## ")).collect();
    let said = said_in(whole);
    let figures = |text: &str| -> String {
        // "40,000" is one figure.
        let chars: Vec<char> = text.chars().collect();
        (0..chars.len()).filter(|&i| !(matches!(chars[i], ',' | '.') && i > 0 && i + 1 < chars.len() && chars[i - 1].is_ascii_digit() && chars[i + 1].is_ascii_digit())).map(|i| chars[i]).collect()
    };
    let known = words(&figures(&[head.join(" "), section(whole, "## Transcript").unwrap_or_default().join(" "), own_notes(whole)].join(" ")));
    let digits = |token: &str| -> String { token.chars().filter(char::is_ascii_digit).collect() };
    let known_figures: Vec<String> = known.split_whitespace().map(digits).filter(|d| !d.is_empty()).collect();
    let has = |word: &str| known.contains(&format!(" {} ", word.to_lowercase()));
    // Who spoke, by the labels in front of their lines.
    let people: Vec<String> = section(whole, "## Transcript").unwrap_or_default().into_iter()
        .filter_map(|l| l.trim_start_matches('~').strip_prefix("**")?.split_once("** (").map(|(name, _)| name.to_string())).collect();
    // In languages that write every noun with a capital, a capital says nothing about names.
    let names_told = held_in_english(whole) || ["og", "ikke", "jeg", "skal", "blir", "dem"].iter().filter(|w| has(w)).count() >= 2;

    // What in a line the meeting does not bear out, if anything.
    let unfounded = |line: &str, tasks: bool| -> Option<String> {
        let body = line.trim_start().trim_start_matches(['-', '*', '+']).trim_start();
        let body = body.strip_prefix("[ ] ").or_else(|| body.strip_prefix("[x] ")).unwrap_or(body);
        // "1." in front of a line counts the line.
        let body = body.split_once(['.', ')']).filter(|(n, rest)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) && rest.starts_with(' ')).map_or(body, |(_, rest)| rest.trim_start());
        // A figure nobody said, as a figure or in words.  "Speaker 2" is what somebody is called.
        let numbered = body.replace("**", "");
        let tokens: Vec<&str> = numbered.split_whitespace().collect();
        for (n, token) in tokens.iter().enumerate() {
            if n > 0 && tokens[n - 1].trim_matches(|c: char| !c.is_alphanumeric()) == "Speaker" { continue }
            // "12.50" is said "twelve fifty", and "40,000" "forty thousand": the whole or each piece.
            let pieces: Vec<String> = token.split(|c: char| !c.is_alphanumeric()).map(digits).filter(|d| !d.is_empty()).collect();
            let whole_figure = digits(&figures(token));
            let borne = |d: &String| known_figures.contains(d) || d.parse().ok().and_then(said_as).is_some_and(|parts| !parts.is_empty() && parts.iter().all(|ways| ways.iter().any(|w| has(w))));
            if !pieces.is_empty() && !borne(&whole_figure) && !pieces.iter().all(borne) { return Some(format!("figure {token}")) }
        }
        // A task for somebody who was not there.  A label with nothing after it is no task.
        let listed = ["- ", "* ", "+ "].iter().any(|mark| line.trim_start().starts_with(mark));
        let boxed = body.len() < line.trim_start().len() && line.contains("[ ] ") || line.contains("[x] ");
        if (tasks || boxed) && listed {
            let bare = body.replace("**", "");
            if let Some(who) = owner(&bare).filter(|who| bare.trim().len() > who.len() + 1) {
                let nobody = words(who).split_whitespace().all(|w| NOBODY.contains(&w));
                // "Speaker 3" was there only if a speaker has that label.
                let there = if who.starts_with("Speaker ") { whole.contains(&format!("**{who}**")) } else { was_there(whole, &said, who) };
                // "Notes: Anna sends them round" is a task with a label, when Anna was there.
                let label = people.iter().any(|name| bare[who.len()..].contains(name.as_str()));
                if !nobody && !there && !label { return Some(format!("owner {who}")) }
            }
        }
        // Somebody the writer could not name: "[Name]", "[Your Name]".
        if body.contains("[Name") || body.contains("Name]") || body.contains("[Team Member") { return Some("nobody named".into()) }
        if !names_told { return None }
        // A name nobody mentioned: a word with a capital that the notes say did or said
        // something ("Sarah raised").  Labels in bold are the notes' own words, and any other
        // word with a capital may be too: "with Acme" is not told from "with Marketing".
        let mut plain = String::new();
        for (n, piece) in body.split("**").enumerate() { if n % 2 == 0 { plain.push_str(piece) } else { plain.push_str(". ") } }
        let tokens: Vec<&str> = plain.split_whitespace().collect();
        for (n, token) in tokens.iter().enumerate() {
            let word = token.trim_matches(|c: char| !c.is_alphanumeric());
            let named = word.chars().count() > 2 && token.starts_with(char::is_uppercase) && word.chars().skip(1).all(char::is_lowercase);
            if !named || has(word) || COMMON.contains(&word.to_lowercase().as_str()) { continue }
            let reports = token.ends_with(char::is_alphanumeric) && tokens.get(n + 1).is_some_and(|next| REPORTS.contains(&next.to_lowercase().as_str()));
            if reports { return Some(format!("name {word}")) }
        }
        None
    };

    let (mut kept, mut dropped, mut tasks): (Vec<&str>, usize, bool) = (vec![], 0, false);
    for line in written.lines() {
        let bare = line.trim();
        if let Some(name) = heading(bare) {
            let name = name.to_lowercase();
            tasks = ["action", "task", "next step", "to do", "oppgave", "tiltak"].iter().any(|w| name.contains(w));
            kept.push(line);
        } else if bare.is_empty() { kept.push(line) } else {
            match unfounded(line, tasks) {
                None => kept.push(line),
                Some(what) => { dropped += 1; if std::env::var_os("ELG_NOTES").is_some() { eprintln!("[{what}] {line}") } }
            }
        }
    }
    // A heading with nothing left under it says nothing.
    let mut out: Vec<&str> = vec![];
    for (n, line) in kept.iter().enumerate() {
        if dropped > 0 && heading(line.trim()).is_some() {
            let empty = kept[n + 1..].iter().find(|l| !l.trim().is_empty()).is_none_or(|next| heading(next.trim()).is_some());
            if empty { continue }
        }
        if line.trim().is_empty() && out.last().is_none_or(|l| l.trim().is_empty()) { continue }
        out.push(line);
    }
    (out.join("\n").trim_end().to_string(), dropped)
}

/// Something that was to be done after the meeting before: the words there
/// that set it, and the words of this meeting where it came up again, if it did.
pub struct FollowUp { pub text: String, pub quote: String, pub came_up: String }

/// The part of an assistant's summary that says what became of the action
/// items of the meeting before, `earlier` being its file's name and
/// `before` what is in it.  Each has to have been set there and, if it is
/// said to have come up again, the words have to be in this meeting;
/// otherwise the quotes that are not there come back.
pub fn follow_ups(whole: &str, earlier: &str, before: &str, items: &[FollowUp]) -> Result<String, Vec<String>> {
    let (then, now): (Vec<String>, _) = (given(before).lines().map(words).collect(), said_in(whole));
    let mut missing = vec![];
    for i in items {
        if !rests_on(&then, &i.quote) { missing.push(i.quote.clone()) }
        if !i.came_up.is_empty() && !rests_on(&now, &i.came_up) { missing.push(i.came_up.clone()) }
    }
    if !missing.is_empty() { return Err(missing) }
    let mut out = format!("## From last time\n\n_What was to be done after [[{earlier}]]._\n");
    for i in items {
        if i.came_up.is_empty() { out.push_str(&format!("\n- {}: not mentioned this time", one_line(&i.text))) }
        else { out.push_str(&format!("\n- {}\n    - \"{}\"", one_line(&i.text), one_line(&i.came_up))) }
    }
    Ok(out)
}

/// The part of an assistant's summary for what it knows from outside the
/// meeting (spec: outside).  It says so, and no heading in it can pass for
/// one of the summary's own.
pub fn elsewhere(text: &str) -> String {
    let body: Vec<String> = text.trim().lines().map(|l| match heading(l.trim()) { Some(name) => format!("{name}:"), None => l.to_string() }).collect();
    format!("## From elsewhere\n\n_Not from this meeting: your assistant added it._\n\n{}", body.join("\n"))
}

/// The text with only such `[[links]]` as lead to a note there is: the
/// others are written as plain words.
pub fn only_links_to(text: &str, known: impl Fn(&str) -> bool) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, after)) = rest.split_once("[[") {
        out.push_str(before);
        let Some((link, tail)) = after.split_once("]]") else { out.push_str("[["); rest = after; continue };
        let (target, shown) = link.split_once('|').unwrap_or((link, link));
        if known(target.split('#').next().unwrap_or(target).trim()) { out.push_str(&format!("[[{link}]]")) } else { out.push_str(shown) }
        rest = tail;
    }
    out + rest
}

/// The summary an assistant wrote, as the text that goes under "Notes": what
/// was talked about, then the decisions, the action items and what was left
/// open, each over its quote.  Every quote has to be in the user's notes or
/// in a kept line of the transcript; a decision cannot rest on a question; a
/// number has to be in what the point quotes; and an action item is for
/// somebody who was there.  Otherwise nothing is written and what was wrong
/// comes back (spec: AssistantWrites).
pub fn by_assistant(whole: &str, summary: &str, decisions: &[Point], actions: &[Point], open: &[Point]) -> Result<String, Refused> {
    // Decisions and actions written into the summary itself would get past the quotes.
    if summary.lines().filter_map(|l| heading(l.trim())).any(holds_outcomes) { return Err(Refused::Outcomes) }
    let said = said_in(whole);
    let all = || decisions.iter().chain(actions).chain(open);
    let missing: Vec<String> = all().filter(|p| !rests_on(&said, &p.quote)).map(|p| p.quote.clone()).collect();
    if !missing.is_empty() { return Err(Refused::Quotes(missing)) }
    let (lines, notes) = (section(whole, "## Transcript").unwrap_or_default(), own_notes(whole));
    let kept = || lines.iter().filter(|l| l.starts_with("**")).copied().chain(notes.lines());
    let asked: Vec<String> = decisions.iter().filter(|p| only_asked(kept(), &p.quote)).map(|p| p.quote.clone()).collect();
    if !asked.is_empty() { return Err(Refused::Asked(asked)) }
    let numbers: Vec<(String, String)> = all().filter_map(|p| Some((p.text.clone(), unsaid_number(&said, p)?))).collect();
    if !numbers.is_empty() { return Err(Refused::Numbers(numbers)) }
    let strangers: Vec<String> = actions.iter().filter_map(|p| owner(&p.text)).filter(|who| !was_there(whole, &said, who)).map(str::to_string).collect();
    if !strangers.is_empty() { return Err(Refused::Owners(strangers)) }
    let mut out = summary.trim().to_string();
    for (heading, points) in [("Decisions", decisions), ("Action items", actions), ("Open questions", open)] {
        if points.is_empty() { continue }
        out.push_str(&format!("\n\n## {heading}\n"));
        for p in points { out.push_str(&format!("\n- {}\n    - \"{}\"", one_line(&p.text), one_line(&p.quote))) }
    }
    Ok(out)
}

/// The saved meeting with an assistant's summary in it, placed as written notes are.
pub fn place_assistants(saved: &str, written: &str) -> String {
    place_by(saved, written, "_Written by your assistant._")
}

/// The decisions and action items of a saved meeting, as bullets: from the
/// written notes when there are any, else the lines the app picked out.
pub fn outcomes(saved: &str) -> Vec<String> {
    let old: Vec<String> = section(saved, "## Decisions and action items").unwrap_or_default().iter().filter(|l| l.starts_with("- ")).map(|l| l.to_string()).collect();
    if !old.is_empty() { return old }
    let (mut out, mut inside) = (vec![], false);
    for l in section(saved, "## Notes").unwrap_or_default() {
        if let Some(name) = l.strip_prefix("### ") { inside = holds_outcomes(name); continue }
        if inside && l.starts_with("- ") { out.push(l.to_string()) }
    }
    out
}

/// What a running job reports.
pub enum Progress { More(String), Done(bool) }

/// One run of whatever writes the notes.  Dropping it stops the writing.
pub struct Job {
    child: Child, pub path: PathBuf, pub text: String, by: String, trouble: Arc<Mutex<String>>,
    /// For how long it will take: where the last time is kept, how much there is to read, since when, and the last time.
    data: PathBuf, read: usize, started: std::time::Instant, last: Option<(usize, u64)>,
}

/// Why a provider can't write the notes from this computer: Elg reaches it with `curl`, and there is
/// none (on Linux; a Mac and Windows come with one).  `to_type` is the command that gets it, where
/// Elg knows that.  A command of one's own and the computer itself need no `curl`.
pub fn unreachable(by: &By, curl: bool, to_type: Option<String>) -> Option<String> {
    if curl || !matches!(by.by.as_str(), "anthropic" | "openai") { return None }
    let needs = crate::words::t("I can't reach the service that writes the notes without curl.");
    // The command ends it, so that nothing after it can be taken for a part of it.
    Some(match to_type { Some(to_type) => format!("{needs} {to_type}"), None => needs })
}

/// The same of this computer.
pub fn unreachable_here(by: &By) -> Option<String> {
    let curl = !cfg!(target_os = "linux") || crate::tools::among(std::env::var_os("PATH").as_deref(), "curl");
    unreachable(by, curl, crate::tools::to_type(crate::tools::CURL))
}

/// Whether notes can be written at all with what is installed and set.
pub fn able(data: &Path) -> bool {
    let by = By::load(data);
    if by.local() { model_dir(&data.join("models")).is_some() && !too_small(memory()) } else { by.lacks(data).is_none() }
}

/// Why the notes are not written: the model for it has not been downloaded.
pub const NO_MODEL: &str = "Elg can't write notes yet. Press \"Finish setting up\" on the home screen.";

/// Give a program its request, from a thread of its own: one that answers before it has read everything must not
/// block us.  Elg's own writer is told where the request ends, and its input stays open for as long as the thread's
/// answer is kept: once it closes, nobody waits for the notes any more.  Any other program reads until it closes.
fn feed<W: Write + Send + 'static>(mut into: W, request: String, ours: bool) -> std::thread::JoinHandle<Option<W>> {
    std::thread::spawn(move || {
        let request = if ours { request.replace('\0', "") + "\0" } else { request };
        let _ = into.write_all(request.as_bytes());
        ours.then_some(into)
    })
}

impl Job {
    /// Start writing the notes of the saved meeting at `path`.  `tell` is
    /// called from another thread with each new piece and once at the end.
    /// An error says why nothing was started.
    pub fn start(data: &Path, path: &Path, tell: impl Fn(Progress) + Send + 'static) -> Result<Job, String> {
        // The note and, from its own file, what was said.
        let saved = crate::meeting::whole(path).map_err(|e| e.to_string())?;
        // Nothing was said: for want of the download, or of a microphone that hears.
        let request = request(&saved).ok_or(if crate::meeting::unheard(data, path) { "Elg couldn't listen: the download wasn't finished." } else { "I didn't hear anything in this meeting. Is the right microphone chosen in Settings?" })?;
        if too_thin(&saved) { return Err("Too little was said to write notes from.".into()) }
        let read = request.len();
        let by = By::load(data);
        if let Some(why) = by.lacks(data) { return Err(why.into()) }
        if let Some(why) = unreachable_here(&by) { return Err(why) }
        let (mut command, given) = match by.by.as_str() {
            "anthropic" | "openai" => {
                let mut c = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
                c.args(["-sS", "-N", "--fail-with-body", "--max-time", "900", "--proto", "=https,http", "-K", "-"]);
                (c, posted(&by, &key(data), &request))
            }
            "command" => {
                let mut c = Command::new(if cfg!(windows) { "cmd" } else { "sh" });
                c.args([if cfg!(windows) { "/C" } else { "-c" }, by.command.trim()]);
                (c, request)
            }
            _ => {
                if let Some(why) = refusal(memory()) { return Err(why.into()) }
                (command(&data.join("models")).ok_or(NO_MODEL)?, request)
            }
        };
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| crate::words::fill("The notes couldn't be started. ({e})", &[("e", &e)]))?;
        let (Some(stdin), Some(mut out)) = (child.stdin.take(), child.stdout.take()) else { return Err("The notes couldn't be started".into()) };
        let trouble = Arc::new(Mutex::new(String::new()));
        let (events, failed) = (!by.local() && by.by != "command", trouble.clone());
        let feed = feed(stdin, given, by.local());
        std::thread::spawn(move || {
            let mut any = false;
            if events {
                // A provider answers in events, one to a line; anything else it says is an error.
                for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                    match piece(&line) {
                        Ok(text) if text.is_empty() => {}
                        Ok(text) => { any = true; tell(Progress::More(text)) }
                        Err(why) => { *failed.lock().unwrap() = why; break }
                    }
                }
            } else {
                let (mut buf, mut held) = ([0u8; 256], Vec::new());
                while let Ok(n) = out.read(&mut buf) {
                    if n == 0 { break }
                    held.extend_from_slice(&buf[..n]);
                    // Pass on whole characters only.
                    let whole = match std::str::from_utf8(&held) { Ok(_) => held.len(), Err(e) => e.valid_up_to() };
                    if whole > 0 { any = true; tell(Progress::More(String::from_utf8_lossy(&held[..whole]).into_owned())); held.drain(..whole); }
                }
            }
            // The writer has said all it will: only now may its input close.
            let _ = feed.join();
            tell(Progress::Done(any));
        });
        let by = by.line();
        let last = pace(data, &by);
        Ok(Job { child, path: path.to_path_buf(), text: String::new(), by, trouble, data: data.to_path_buf(), read, started: std::time::Instant::now(), last })
    }

    /// About how long is left, as the page says it, going by the last time.
    pub fn left(&self) -> Option<String> {
        left(self.read, self.started.elapsed().as_secs(), self.last).map(left_said)
    }

    /// Put the finished notes into the file.  The file is read again first,
    /// so edits made while the model was writing are kept.
    pub fn finish(mut self) -> std::io::Result<()> {
        let why = self.trouble.lock().unwrap().clone();
        if !why.is_empty() { return Err(std::io::Error::other(crate::words::fill("The notes couldn't be written: {why}", &[("why", &crate::words::t(&why))]))) }
        let ok = self.child.wait().is_ok_and(|s| s.success());
        if !ok || self.text.trim().is_empty() || !reads_as_notes(&self.text) { return Err(std::io::Error::other("I couldn't finish the notes. \"Write the notes again\" under Actions tries once more.")) }
        let (saved, lang) = crate::notelang::english(&std::fs::read_to_string(&self.path)?);
        // Whoever wrote them, the notes keep only what the meeting bears out, and say so.
        let whole = crate::meeting::whole(&self.path).unwrap_or_else(|_| saved.clone());
        let (mut text, dropped) = honest(&whole, &self.text);
        if text.trim().is_empty() { return Err(std::io::Error::other("The notes didn't match what was said, so I left them out.")) }
        match dropped {
            0 => {}
            1 => text.push_str("\n\n_One line was left out: it named somebody or a figure that wasn't in the meeting._"),
            n => text.push_str(&format!("\n\n_{n} lines were left out: they named somebody or a figure that wasn't in the meeting._")),
        }
        crate::write_atomic(&self.path, crate::notelang::localised(&place_by(&saved, &text, &self.by), lang).as_bytes())?;
        keep_pace(&self.data, &self.by, self.read, self.started.elapsed().as_secs());
        Ok(())
    }
}

impl Drop for Job {
    fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_above_a_saved_meeting_says_where_its_written_notes_stand() {
        let said = |notes: Stands| above(&notes, || None);
        assert_eq!(said(Stands::default()), (String::new(), false), "written, or nothing to write: nothing to say");
        assert_eq!(said(Stands { writing: Some((0, None)), ..Stands::default() }), ("Writing the notes: reading the meeting…".into(), false));
        assert_eq!(said(Stands { writing: Some((1, None)), ..Stands::default() }).0, "Writing the notes: 1 word so far…");
        // About how long is left ends it, once that can be told.
        assert_eq!(said(Stands { writing: Some((120, Some("About 2 minutes left.".into()))), queued: true, ..Stands::default() }), ("Writing the notes: 120 words so far… About 2 minutes left.".into(), false));
        // Waiting their turn: behind another meeting's, for the meeting that is on, or for memory, and only then are they offered.
        let queued = Stands { queued: true, missing: true, ..Stands::default() };
        assert_eq!(above(&Stands { another: true, ..queued.clone() }, || Some(Held::Memory)), ("I'm writing another meeting's notes first. These come next.".into(), false));
        assert_eq!(above(&queued, || Some(Held::Meeting)), ("I'll write these notes when the meeting is over.".into(), false));
        assert_eq!(above(&queued, || Some(Held::Memory)), ("I'll write these notes when there is enough memory free.".into(), true));
        assert_eq!(said(queued), ("I'll write these notes when there is enough memory free.".into(), true));
        // Not waiting their turn: for the download, or not at all, and why.
        assert_eq!(said(Stands { download: true, why: Some("Why.".into()), missing: true, ..Stands::default() }), ("The notes are written when the download is finished.".into(), false));
        assert_eq!(said(Stands { why: Some("Too little was said to write notes from.".into()), missing: true, ..Stands::default() }), ("No written notes. Too little was said to write notes from.".into(), false));
        assert_eq!(said(Stands { missing: true, ..Stands::default() }), ("I didn't get to write these notes.".into(), true));
    }

    #[test]
    fn elg_s_own_writer_can_tell_when_nobody_waits_for_the_notes_any_more() {
        let (out, into) = std::io::pipe().unwrap();
        let fed = feed(into, "What was\0 said.".into(), true);
        let mut input = std::io::BufReader::new(out);
        let mut request = vec![];
        input.read_until(0, &mut request).unwrap();
        assert_eq!(String::from_utf8(request).unwrap(), "What was said.\0", "it is told where the request ends");
        let (tell, closed) = std::sync::mpsc::channel();
        std::thread::spawn(move || { let _ = input.read_to_end(&mut vec![]); let _ = tell.send(()); });
        assert!(closed.recv_timeout(std::time::Duration::from_millis(200)).is_err(), "somebody waits");
        drop(fed.join());
        closed.recv_timeout(std::time::Duration::from_secs(5)).expect("nobody does");

        // Any other program reads until its input closes, and is given nothing but the request.
        let (mut out, into) = std::io::pipe().unwrap();
        let _fed = feed(into, "What was said.".into(), false);
        let mut request = String::new();
        out.read_to_string(&mut request).unwrap();
        assert_eq!(request, "What was said.");
    }

    #[test]
    fn notes_that_are_asked_for_do_not_wait_for_memory_and_still_wait_for_a_meeting() {
        assert!(Held::Meeting.holds(false) && Held::Meeting.holds(true));
        assert!(Held::Memory.holds(false) && !Held::Memory.holds(true));
    }

    #[test]
    fn a_command_of_ones_own_is_a_choice_once_one_is_given() {
        let plain = By::default();
        assert_eq!(choices(&plain), ["", "anthropic", "openai"]);
        // Given in Settings, it writes the notes from then on, and is a choice like the others.
        let mine = plain.with_command(" claude -p ");
        assert_eq!((mine.by.as_str(), mine.command.as_str()), ("command", "claude -p"));
        assert_eq!(choices(&mine), ["", "anthropic", "openai", "command"]);
        // Somebody else may be chosen and the command stays a choice; taken away, this computer writes again.
        let claude = By { by: "anthropic".into(), ..mine.clone() };
        assert_eq!(choices(&claude).len(), 4);
        assert_eq!(claude.with_command("").by, "anthropic");
        let none = mine.with_command("");
        assert_eq!((none.by.as_str(), choices(&none).len()), ("", 3));
        // A file from before, where the command was chosen and never given, still shows the choice.
        assert_eq!(choices(&By { by: "command".into(), ..By::default() }).len(), 4);
    }

    #[test]
    fn a_provider_is_not_reached_without_curl_and_the_notes_say_what_gets_it() {
        let by = |kind: &str| By { by: kind.into(), ..Default::default() };
        let typed = || Some("Type this in a terminal: sudo apt install curl".to_string());
        assert_eq!(unreachable(&by("anthropic"), false, typed()).as_deref(), Some("I can't reach the service that writes the notes without curl. Type this in a terminal: sudo apt install curl"));
        assert_eq!(unreachable(&by("openai"), false, None).as_deref(), Some("I can't reach the service that writes the notes without curl."));
        // The computer itself and a command of one's own need none, and with one nothing is in the way.
        for kind in ["", "command"] { assert_eq!(unreachable(&by(kind), false, typed()), None, "{kind}") }
        for kind in ["anthropic", "openai"] { assert_eq!(unreachable(&by(kind), true, typed()), None, "{kind}") }
    }

    #[test]
    fn what_only_sends_one_to_settings_is_not_said_in_settings() {
        let t = tempfile::tempdir().unwrap();
        let by = |by: &str, model: &str, address: &str| By { by: by.into(), model: model.into(), address: address.into(), ..By::default() };
        // The key, the model's name, the command: the row for each stands empty in front of the user.
        for lacking in [by("anthropic", "", ""), by("openai", "", ""), by("openai", "x", ""), by("command", "", "")] {
            let why = lacking.lacks(t.path()).unwrap();
            assert!(!said_in_settings(why), "{why}");
        }
        // What is wrong with what was typed is said where it was typed.
        assert!(said_in_settings(by("openai", "x", "http://example.com/v1").lacks(t.path()).unwrap()));
        let speech = crate::Transcriber { service: "openai".into(), ..Default::default() };
        assert!(!said_in_settings(speech.service_lacks(t.path()).unwrap()));
        let typed = crate::Transcriber { service_model: "x".into(), service_address: "http://example.com".into(), ..speech };
        assert!(said_in_settings(typed.service_lacks(t.path()).unwrap()));
    }
    const SAVED: &str = "# Pricing sync\n\n2026-12-15 · 3 min\n\nPeople: [[Anna]], [[Tomas]]\n\n## Notes\n\n## Pricing\n- tiers before holidays\n\n## Summary\n\n- We want the tiers live. (**Anna**, 00:29)\n\n## Decisions and action items\n\n- Decision: Two months free. (**Anna**, 00:50)\n\n## Transcript\n\n**Me** (00:08): Thanks for joining.\n\n**Anna** (00:29): We want the tiers live.\n\n";
    #[test]
    fn action_items_are_tasks_however_the_model_set_them_out() {
        let written = "## Action Items\n**Tomas Berg:** Draft the migration email.\n1. **Me:** Update the pricing page.\n- Lena: book the room\n\n## Other\nPlain words stay plain.";
        let tidied = tidy(written, "Pricing");
        assert_eq!(tidied, "### Action Items\n\n- [ ] **Tomas Berg:** Draft the migration email.\n- [ ] **Me:** Update the pricing page.\n- [ ] Lena: book the room\n\n### Other\n\nPlain words stay plain.");
        // So the next meeting is handed every one of them.
        let saved = place("# Pricing\n\n## Notes\n\n_No notes typed._\n", written);
        assert_eq!(outcomes(&saved).len(), 3, "{saved}");
    }

    #[test]
    fn what_the_user_typed_is_kept_however_much_it_looks_like_ours() {
        const HEAD: &str = "# Pricing\n\n2026-12-16\n\nPeople: [[Anna]]\n\n## Notes\n\n";
        const SAID: &str = "\n\n## Transcript\n\n**Anna** (00:10): Two months free, then.\n";
        // A line of their own that starts as our by-lines do.
        let typed = "_Written in a hurry on the train_\n- real point one\n- real point two";
        assert_eq!(own_notes(&format!("{HEAD}{typed}{SAID}")), typed);
        // A heading of ours, typed last, with bullets that end in a bracket.
        let typed = "before\n\n## Summary\n\n- we ship (maybe)\n- ask Kari (again)";
        assert_eq!(own_notes(&format!("{HEAD}{typed}{SAID}")), typed);
        let ours = "\n\n## Summary\n\n- Two months free, then. (**Anna**, 00:10)\n\n## Questions\n\n- Free? (**Anna**, 00:02)\n  - Yes. (**Me**)";
        assert_eq!(own_notes(&format!("{HEAD}{typed}{ours}{SAID}")), typed);
        assert_eq!(own_notes(&format!("{HEAD}before{ours}{SAID}")), "before");
        // And through a save by an assistant.
        let p = Point { text: "Two months free".into(), quote: "Two months free, then.".into() };
        let note = place_assistants(&format!("{HEAD}{typed}{SAID}"), &by_assistant(&format!("{HEAD}{typed}{SAID}"), "x", &[p], &[], &[]).unwrap());
        assert!(note.contains(&format!("## My notes\n\n{typed}\n")), "{note}");
    }

    #[test]
    fn a_stray_line_in_the_transcript_opens_nothing() {
        let m = "# Pricing\n\n2026-12-16\n\n## Notes\n\nmine\n\n## Transcript\n\n**Anna** (00:10): Two months free, then.\n~~**Me** (01:30): My salary is my business, thanks.~~\n(my comment in the transcript file)\n";
        let p = |quote: &str| vec![Point { text: "o".into(), quote: quote.into() }];
        // A line that was dropped is still not to be quoted, and the transcript is not taken for notes.
        assert!(matches!(by_assistant(m, "x", &[], &[], &p("My salary is my business")), Err(Refused::Quotes(_))));
        assert!(matches!(by_assistant(m, "x", &[], &[], &p("Anna 00 10 Two months")), Err(Refused::Quotes(_))));
        assert_eq!(own_notes(m), "mine");
        // A heading "Transcript" the user typed does not hide the real one, which comes last.
        let m = "# P\n\n## Notes\n\nbefore\n\n## Transcript\n\nUSER TEXT\n\n## Transcript\n\n**Anna** (00:10): Two months free, then.\n";
        assert_eq!(own_notes(m), "before\n\n## Transcript\n\nUSER TEXT");
        assert!(by_assistant(m, "x", &[], &[], &p("Two months free, then.")).is_ok());
    }

    #[test]
    fn short_norwegian_lines_and_whole_lines_are_honest_quotes() {
        const M: &str = "# Salg\n\n2026-12-16\n\nPeople: [[Ola]]\n\n## Notes\n\n_No notes typed._\n\n## Transcript\n\n**Ola** (00:20): Tre måneder gratis, da.\n**Kari** (00:31): To uker holder.\n**Ola** (00:40): Fire nye kunder denne uken.\n**Kari** (00:52): En ny selger starter mandag.\n**Speaker 2** (01:05): I can look at it next quarter.\n";
        const E: &str = "# Sales\n\n2026-12-16\n\nPeople: [[Kari Våge]]\n\n## Notes\n\n_No notes typed._\n\n## Transcript\n\n**Anna** (00:20): We need to ask Kari Våge about it.\n**Tom** (00:31): We need to ship.\n**Anna** (00:40): Then that is what we will do with the plan, and they are fine with it.\n";
        let p = |text: &str, quote: &str| Point { text: text.into(), quote: quote.into() };
        for (text, quote) in [("2 uker holder", "To uker holder."), ("4 nye kunder", "Fire nye kunder denne uken."), ("1 ny selger", "En ny selger starter mandag.")] {
            assert!(by_assistant(M, "", &[p(text, quote)], &[], &[]).is_ok(), "{text}");
        }
        // A name with å in it does not make an English line Norwegian, nor does a short one in an English meeting.
        assert!(matches!(by_assistant(E, "", &[p("Ask 2 people", "We need to ask Kari Våge about it.")], &[], &[]), Err(Refused::Numbers(_))));
        assert!(matches!(by_assistant(E, "", &[p("Ship 2 things", "We need to ship.")], &[], &[]), Err(Refused::Numbers(_))));
        // The line as read_meeting shows it, label and clock in front, is a quote of what was said in it.
        assert!(by_assistant(M, "", &[p("3 måneder gratis", "**Ola** (00:20): Tre måneder gratis, da.")], &[], &[]).is_ok());
        // The number in a speaker's label is their name, not a figure that has to have been said.
        assert!(by_assistant(M, "", &[], &[p("Speaker 2: look at it next quarter", "I can look at it next quarter.")], &[]).is_ok());
    }

    #[test]
    fn a_number_or_a_name_cannot_rest_on_a_label_a_clock_or_a_small_word() {
        const M: &str = "# Pricing\n\n2026-12-16\n\nPeople: [[Anna]]\n\n## Notes\n\n_No notes typed._\n\n## Transcript\n\n**Anna** (10:30): We agreed to extend the trial for them.\n**Tomas** (10:42): Vi gir dem to måneder gratis, og det er avtalt.\n";
        let p = |text: &str, quote: &str| Point { text: text.into(), quote: quote.into() };
        // "to" is two in Norwegian, and only a small word in an English line.
        assert_eq!(by_assistant(M, "", &[p("Extend the trial by 2 years", "We agreed to extend the trial")], &[], &[]), Err(Refused::Numbers(vec![("Extend the trial by 2 years".into(), "2".into())])));
        assert!(by_assistant(M, "", &[p("2 måneder gratis", "Vi gir dem to måneder gratis")], &[], &[]).is_ok());
        // The time a line was said at is not a number that was said.
        assert!(matches!(by_assistant(M, "", &[p("Everyone gets 30 percent", "We agreed to extend the trial")], &[], &[]), Err(Refused::Numbers(_))));
        // Who spoke and when is not something that was said.
        assert!(matches!(by_assistant(M, "", &[p("We will acquire Nordlys", "Anna 10 30")], &[], &[]), Err(Refused::Quotes(_))));
        assert!(matches!(by_assistant(M, "", &[p("We will acquire Nordlys", "Anna (10:30): We agreed")], &[], &[]), Err(Refused::Quotes(_))));
    }

    #[test]
    fn headings_the_user_typed_are_their_notes_even_when_they_read_like_ours() {
        // Every heading the app uses, typed by the user in their own notes.
        let typed = "  indented first line\nbefore\n\n## Summary\n\nmine under Summary\n\n## Notes\n\nmine under Notes\n\n## My notes\n\nmine under My notes\n\n## Decisions and action items\n\n- mine\n\n## Transcript\n\nmine under Transcript\n\n## Later\n\nafter";
        let saved = format!("# Pricing\n\n2026-12-16\n\nPeople: [[Anna]]\n\n## Notes\n\n{typed}\n\n## Summary\n\n- Decision: Two months free, then. (**Anna**, 00:01)\n\n## Questions\n\n- What does it cost? (**Anna**, 00:40)\n  - 99. (**Me**)\n\n## Transcript\n\n**Anna** (00:01): Two months free, then.\n");
        assert_eq!(own_notes(&saved), typed);
        assert_eq!(section(&saved, "## Transcript").unwrap(), ["", "**Anna** (00:01): Two months free, then."]);
        // Written notes go in; what was typed is all still there, and again after a second writing.
        let once = place(&saved, "We settled the trial.");
        assert!(once.contains(&format!("\n## My notes\n\n{typed}\n\n## Questions\n")), "{once}");
        assert_eq!(own_notes(&once), typed);
        let twice = place(&once, "Another go.");
        assert_eq!(own_notes(&twice), typed);
        assert!(twice.contains("Another go.") && !twice.contains("We settled the trial."), "{twice}");
        assert!(twice.ends_with("## Transcript\n\n**Anna** (00:01): Two months free, then.\n"), "{twice}");
    }

    #[test]
    fn a_task_ticked_in_written_notes_stays_ticked_when_they_are_written_again() {
        let saved = "# Pricing\n\n2026-12-16\n\n## Notes\n\n- [ ] pricing\n\n## Transcript\n\n**Anna** (00:01): Two months free.\n";
        let once = place(saved, "### Action items\n\n- [ ] Anna: send the price list\n- [ ] Ola: book the room\n- [ ] Draft the email");
        let ticked = once.replace("- [ ] Anna: send the price list", "- [x] Anna: send the price list").replace("- [ ] Draft the email", "- [x] Draft the email");
        // Written again: the same task, worded a little differently, is still ticked; one the new
        // notes no longer have is kept, ticked, below them; the open one is open.
        let twice = place(&ticked, "### Action items\n\n- [ ] Anna: Send the price list.\n- [ ] Ola: book the room");
        assert!(twice.contains("- [x] Anna: Send the price list."), "{twice}");
        assert!(twice.contains("- [ ] Ola: book the room"), "{twice}");
        assert!(twice.contains("### Already done\n\n- [x] Draft the email"), "{twice}");
        assert!(!twice.contains("- [x] Anna: send the price list"), "{twice}");
        // The user's own notes are not touched.
        assert!(twice.contains("## My notes\n\n- [ ] pricing"), "{twice}");
    }

    #[test]
    fn written_notes_are_never_taken_for_what_the_user_typed() {
        // Nothing was typed: after the notes are written there is still nothing of the user's.
        for none in ["# T\n\n2026-12-16\n\n## Notes\n\n_No notes typed._\n", "# T\n\n2026-12-16\n", "# T\n", ""] {
            let once = place(none, "FIRST: the board approved nine million.");
            assert_eq!(own_notes(&once), "", "{once}");
            let twice = place(&once, "Second.");
            assert!(!twice.contains("FIRST") && !twice.contains("## My notes"), "{twice}");
        }
    }

    #[test]
    fn a_provider_is_asked_without_the_key_showing_and_its_answer_is_read() {
        let by = By { by: "anthropic".into(), ..By::default() };
        let asked = posted(&by, "sk-test", "He said \"hi\"\nand left");
        assert!(asked.starts_with("url = \"https://api.anthropic.com/v1/messages\"\n"));
        assert!(asked.contains("header = \"x-api-key: sk-test\"\n") && asked.contains("header = \"anthropic-version: 2026-10-21\"\n"));
        // The body is one line; undoing the quoting gives the JSON back.
        let data = asked.lines().find_map(|l| l.strip_prefix("data = \"")).unwrap().strip_suffix('"').unwrap();
        let body: serde_json::Value = serde_json::from_str(&data.replace("\\\"", "\"").replace("\\\\", "\\")).unwrap();
        assert_eq!(body["model"], CLAUDE);
        assert_eq!(body["messages"][0]["content"], "He said \"hi\"\nand left");
        assert_eq!(piece("event: content_block_delta"), Ok(String::new()));
        assert_eq!(piece(r#"data: {"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Pricing"}}"#), Ok("Pricing".into()));
        assert_eq!(piece(r#"data: {"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"hm"}}"#), Ok(String::new()));
        assert_eq!(piece(r#"data: {"choices":[{"delta":{"content":"- tiers"}}]}"#), Ok("- tiers".into()));
        assert_eq!(piece("data: [DONE]"), Ok(String::new()));
        assert_eq!(piece(r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#), Err("invalid x-api-key".into()));
        assert!(piece(r#"data: {"type":"message_delta","delta":{"stop_reason":"refusal"}}"#).is_err());
        // Another service is asked at its own address, and a key never goes out unencrypted.
        let (t, mut other) = (tempfile::tempdir().unwrap(), By { by: "openai".into(), model: "m".into(), address: "http://localhost:11434/v1/".into(), ..By::default() });
        assert!(posted(&other, "", "x").starts_with("url = \"http://localhost:11434/v1/chat/completions\"\n"));
        assert_eq!(other.lacks(t.path()), None);
        other.address = "http://example.com/v1".into();
        assert!(other.lacks(t.path()).is_some());
        assert!(by.lacks(t.path()).is_some());
        set_key(t.path(), " sk-test\n").unwrap();
        assert_eq!((key(t.path()), by.lacks(t.path())), ("sk-test".to_string(), None));
        assert!(set_key(t.path(), "two words").is_err());
        set_key(t.path(), "").unwrap();
        assert_eq!(key(t.path()), "");
    }

    #[test]
    fn a_note_says_in_a_few_words_who_wrote_it_and_is_known_by_them() {
        let by = |by: &str, model: &str| By { by: by.into(), model: model.into(), ..By::default() }.line();
        assert_eq!([by("", ""), by("anthropic", ""), by("openai", "gpt-5.2"), by("command", "")],
            ["_Written by Elg._".to_string(), format!("_Written by Elg with {CLAUDE}._"), "_Written by Elg with gpt-5.2._".into(), "_Written by your own command._".into()]);
        const HEAD: &str = "# Pricing\n\n2026-12-16\n\n## Notes\n\n";
        let written = |line: &str| parts(&format!("{HEAD}{line}\n\n- x\n\n## My notes\n\nmine\n")).written.is_some();
        for line in [by("", ""), by("anthropic", ""), by("openai", "gpt-5.2"), by("command", ""), "_Written by your assistant._".into()] { assert!(written(&line), "{line}") }
        // As it was worded in the notes people already have.
        for line in ["_Written on this computer from your notes and the transcript._", "_Written on this computer from your notes and the transcript below._",
            "_Written by your assistant from your notes and the transcript._", "_Written by Claude (claude-opus-5-5) from your notes and the transcript._"] { assert!(written(line), "{line}") }
        // A line that somebody typed is theirs, and what stands under it too.
        for line in ["_Written by Anna._", "_Written by hand on the train._", "_Written in a hurry._", "Written by Elg."] { assert!(!written(line), "{line}") }
    }

    #[test]
    fn written_notes_keep_only_what_the_meeting_bears_out() {
        let whole = "# Pricing sync\n\n2026-12-19 · 3 min\n\nPeople: [[Anna]]\n\n## Notes\n\n- [ ] New tiers\nAnna thinks two months free is enough\n\n## Transcript\n\n**Me** (00:08): Thanks for joining. Let's settle the pricing page today.\n**Speaker 1** (00:29): We want the new tiers live before the holidays.\n**Tomas** (01:53): I'll draft the migration email for existing customers by Friday.\n**Speaker 1** (02:14): Agreed, the new pricing tiers go live on 21 December.\n";
        let written = "### Discussion Points\n- **New Tiers:** The new pricing tiers are scheduled to launch on December 21st.\n- **Discount:** Two months free, as Anna noted.\n- **Budget:** The launch budget was set at 40000 dollars.\n- **Partners:** The team will coordinate with Marketing on the rollout.\n- **Trial:** Thirty days, at 12.50 a month.\n\n### Decisions\n- The tiers go live before the holidays.\n\n### Action Items\n- [ ] **Tomas:** Draft the migration email by Friday.\n- [ ] **John:** Lead the quarterly review process.\n- [ ] **Team:** Prepare for the launch.\n\n### Risks\n- Sarah raised a concern about churn.\n";
        let (kept, dropped) = honest(whole, written);
        // Two numbers nobody said and two people who were not there: gone.
        assert_eq!(dropped, 4);
        for gone in ["40000", "12.50", "John", "Sarah"] { assert!(!kept.contains(gone), "{gone} in {kept}") }
        // What was said stays, however it is worded: the date the other way round, a label in capitals, a task for everybody.
        for stays in ["December 21st", "**New Tiers:**", "as Anna noted", "**Tomas:** Draft", "**Team:** Prepare", "before the holidays", "with Marketing"] { assert!(kept.contains(stays), "{stays} not in {kept}") }
        // A heading with nothing left under it goes with it.
        assert!(!kept.contains("Risks"), "{kept}");
        assert!(kept.contains("### Decisions") && kept.contains("### Action Items"));
        // Nothing wrong, nothing touched.
        let fine = "### Decisions\n- The tiers go live on 21 December.\n";
        assert_eq!(honest(whole, fine), (fine.trim_end().to_string(), 0));
        // Figures said in words are said: "thirty days" is 30, "twelve fifty" 12.50, "forty thousand" 40,000.
        let spoken = whole.replace("on 21 December.", "on 21 December. The trial is thirty days at twelve fifty a month, forty thousand in all.");
        assert_eq!(honest(&spoken, "- A 30 day trial at €12.50, 40,000 in total.\n- [ ] **Speaker 1:** Confirm the trial.\n").1, 0);
        assert_eq!(honest(&spoken, "- A 60 day trial.\n- [ ] **Speaker 3:** Confirm the trial.\n- [ ] **Notes:** Tomas sends them round.\n").1, 2);
        // A numbered list is not a number, and neither is the date of the meeting.
        assert_eq!(honest(whole, "1. Tiers before the holidays.\n2. Meeting held 2026-12-19.\n").1, 0);
    }

    /// Not a test of anything: `ELG_NOTES=folder cargo test honest_on_real -- --nocapture`
    /// shows what the sieve would take out of the written notes in a folder of meetings.
    #[test]
    fn honest_on_real_notes() {
        let Some(dir) = std::env::var_os("ELG_NOTES") else { return };
        let (mut notes, mut lines, mut out) = (0, 0, 0);
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "md") { continue }
            let Ok(whole) = crate::meeting::whole(&path) else { continue };
            let Some(written) = parts(&whole).written else { continue };
            let written = written.join("\n");
            let (kept, dropped) = honest(&whole, &written);
            notes += 1; lines += written.lines().filter(|l| !l.trim().is_empty()).count(); out += dropped;
            let _ = kept;
        }
        println!("{notes} notes, {lines} lines, {out} taken out");
    }

    #[test]
    fn the_writer_is_asked_with_my_notes_as_i_wrote_them() {
        let saved = "# Pricing\n\n2026-12-19 · 3 min\n\n## Notes\n\n- [ ] New tiers 💬 [[2026-12-19 Pricing transcript#^t-0214|02:14]]\n- [x] Discount ✓ Anna 00:50\nPlain line\n\n## Transcript\n\n**Anna** (00:50): Two months free stays.\n";
        let asked = request(saved).unwrap();
        // The moments Elg noted beside the items are the app's, not mine, and say nothing to a writer.
        assert!(asked.contains("My notes:\n- [ ] New tiers\n- [x] Discount\nPlain line\n"), "{asked}");
        assert!(!asked.contains("💬") && !asked.contains("t-0214") && !asked.contains("✓"));
    }

    #[test]
    fn what_comes_back_as_data_is_not_notes() {
        assert!(!reads_as_notes("{\n  \"executive_summary\": \"This kickoff meeting\",\n  \"detailed_notes\": {}\n}"));
        assert!(!reads_as_notes("```json\n{\"summary\": \"x\"}\n```"));
        assert!(!reads_as_notes("[{\"topic\": \"x\"}]"));
        assert!(reads_as_notes("### Pricing\n- Tiers before the holidays"));
        assert!(reads_as_notes("[Anna](x) said the tiers go live.\n- {curly} in a line is fine"));
    }

    #[test]
    fn too_little_was_said_to_write_notes_from() {
        let meeting = |said: &str, typed: &str| format!("# M\n\n2026-12-19 · 1 min\n\n## Notes\n\n{typed}\n\n## Transcript\n\n{said}\n");
        assert!(too_thin(&meeting("**Me** (00:08): Thanks for joining. Let's settle the pricing page today.", "Alpha")));
        // Enough was said, or enough was typed.
        let said: String = (0..6).map(|i| format!("**Anna** (0{i}:00): We want the new tiers live before the holidays and that is what you asked for.\n")).collect();
        assert!(!too_thin(&meeting(&said, "_No notes typed._")));
        let typed = "Pricing: the new tiers go live before the holidays, the annual discount stays at two months free, and Tomas drafts the migration email for existing customers by Friday; enterprise keeps the twelve month minimum with a break clause after six.";
        assert!(!too_thin(&meeting("**Me** (00:08): Thanks for joining.", typed)));
    }

    #[test]
    fn only_a_meeting_held_in_english_goes_to_the_model_that_writes_english() {
        let meeting = |lines: &[&str]| format!("# M\n\n## Notes\n\n_No notes typed._\n\n## Transcript\n\n{}\n", lines.join("\n"));
        let en = "We want the new tiers live before the holidays and that is what you asked for last week.";
        let no = "Vi må bli ferdige med prismodellen i dag, og salg ønsker den fra første januar neste år.";
        // Half and half, each line saying which language it is in, as a mixed meeting is saved.
        let mixed: Vec<String> = (0..10).map(|i| if i % 2 == 0 { format!("**Anna** (00:{i}0, en): {en}") } else { format!("**Ola** (00:{i}0, no): {no}") }).collect();
        assert!(!held_in_english(&meeting(&mixed.iter().map(String::as_str).collect::<Vec<_>>())));
        // The same without the marks: a good half of it is still not English.
        let bare: Vec<String> = (0..10).map(|i| if i % 2 == 0 { format!("**Anna** (00:{i}0): {en}") } else { format!("**Ola** (00:{i}0): {no}") }).collect();
        assert!(!held_in_english(&meeting(&bare.iter().map(String::as_str).collect::<Vec<_>>())));
        // English with a greeting in Norwegian, and with short lines that say little, is English.
        let mostly: Vec<String> = (0..12).map(|i| if i == 0 { "**Ola** (00:00, no): Hei alle sammen, hyggelig å se dere.".into() } else { format!("**Anna** (0{i}:00, en): {en}") }).collect();
        assert!(held_in_english(&meeting(&mostly.iter().map(String::as_str).collect::<Vec<_>>())));
        assert!(held_in_english(&meeting(&["**Me** (00:08): Thanks for joining.", &format!("**Anna** (00:20): {en}"), "**Me** (00:40): Good question.", &format!("**Anna** (00:50): {en}")])));
        assert!(!held_in_english(&meeting(&[&format!("**Ola** (00:20): {no}"), &format!("**Kari** (00:40): {no}")])));
    }

    #[test]
    fn english_is_told_from_other_languages_and_loose_headings_are_tidied() {
        assert!(english("We want the tiers live before the holidays and that is what you asked for"));
        assert!(!english("Vi må bli ferdige med prismodellen i dag, og salg ønsker den fra første januar"));
        assert!(!english("Wir müssen heute mit dem Preismodell fertig werden und das ist wichtig"));
        let t = tidy("**Date:** 2026-12-15\n**Participants:** Me\n\n- punkt\n\n**Action items**\n- Tomas: plan til fredag\n", "Prismøte");
        assert_eq!(t, "### Action items\n\n- [ ] Tomas: plan til fredag\n\n### Discussed\n\n- punkt");
    }

    #[test]
    fn a_norwegian_meeting_is_asked_in_norwegian() {
        let meeting = |line: &str| format!("# Prising\n\n2026-12-19 · 3 min\n\nPeople: [[Kari]]\n\n## Notes\n\n- prismodell\n\n## Transcript\n\n**Kari** (00:10): {line}\n\n**Me** (00:20): {line}\n");
        let r = request(&meeting("Vi må bli ferdige med prismodellen i dag, og salg ønsker den fra første januar neste år.")).unwrap();
        assert!(r.starts_with("Skriv referatet fra dette møtet på norsk"), "{r}");
        assert!(r.contains("\n\nTittel: Prising\nDato: 2026-12-19\nVarighet: 3 min\nDeltakere: Meg, Kari\n\nMine notater:\n- prismodell\n----------\n**Kari**: Vi må"), "{r}");
        assert!(!r.contains("Write the notes"), "{r}");
        // Another language than English or Norwegian is asked in English, to write in its own.
        let r = request(&meeting("Wir müssen heute mit dem Preismodell fertig werden, und der Vertrieb will es ab Januar haben.")).unwrap();
        assert!(r.starts_with("Write the notes") && r.contains(SAME_LANGUAGE), "{r}");
        // Danish shares its commonest words with Norwegian, but is not asked "på norsk".
        let r = request(&meeting("Vi skal blive færdige med prismodellen i dag, og salg vil have den fra første januar, hvis det ikke bliver for meget for os.")).unwrap();
        assert!(r.starts_with("Write the notes") && r.contains(SAME_LANGUAGE), "{r}");
        assert!(!norwegian("Jeg ved ikke hvad der blev sagt efter mødet, men vi kan godt tage det op igen i næste uge, hvis nogle af jer har noget mere."));
        assert!(norwegian("Jeg vet ikke hva som ble sagt etter møtet, men vi kan godt ta det opp igjen neste uke, hvis noen av dere har noe mer."));
        assert!(norwegian("Eg veit ikkje kva som vart sagt etter møtet, men vi kan ta det opp att neste veke, og det er greitt for oss."), "nynorsk is Norwegian");
        // English is asked in English, as before.
        let r = request(&meeting("We want the new tiers live before the holidays and that is what you asked for last week.")).unwrap();
        assert!(r.starts_with("Write the notes") && !r.contains(SAME_LANGUAGE), "{r}");
    }

    #[test]
    fn what_was_decided_stands_first_and_the_model_ticks_nothing() {
        // As the model wrote it on 22 December 2026, to an agenda nobody had ticked.
        let written = "### Pricing\n-   [x] pricing tiers\n-   [x] migration email\n    -   Live before the holidays.\n\n### Decisions\n-   The new tiers go live.\n\n### Action items\n- [ ]   Speaker 2 will draft the email.\n- [x]   Me will update the page.";
        assert_eq!(tidy(written, "Sync"), "### Decisions\n\n- The new tiers go live.\n\n### Action items\n\n- [ ] Speaker 2 will draft the email.\n- [ ] Me: update the page.\n\n### Pricing\n\n- pricing tiers\n- migration email\n    - Live before the holidays.");
        // Nothing decided is not said at the top, and words before the first heading stay there.
        assert_eq!(tidy("A short one.\n\n### Prices\n- Up.\n\n### Decisions\n- No decisions were explicitly stated in the transcript.", "Sync"), "A short one.\n\n### Prices\n\n- Up.");
        // Points under no heading get one of their own.
        assert_eq!(tidy("- Prices go up.\n\n### Decisions\n- Ship it.", "Sync"), "### Decisions\n\n- Ship it.\n\n### Discussed\n\n- Prices go up.");
        assert_eq!(tidy("- Prisene går opp.\n\n### Beslutninger\n- Vi sender den.", "Sync"), "### Beslutninger\n\n- Vi sender den.\n\n### Gjennomgått\n\n- Prisene går opp.");
        assert_eq!(tidy("### Decisions\n- No discount this year.\n- Ship it.", "Sync"), "### Decisions\n\n- No discount this year.\n- Ship it.");
    }

    #[test]
    fn every_heading_stands_as_close_to_what_is_under_it() {
        // The model leaves a line empty under some headings and not under others.
        let written = "### Decisions\n\n- Ship it.\n\n### Discussed\n- Prices\n\n\n### Support\n\n\nNobody yet.\n\nMore on Monday.";
        assert_eq!(tidy(written, "Sync"), "### Decisions\n\n- Ship it.\n\n### Discussed\n\n- Prices\n\n### Support\n\nNobody yet.\n\nMore on Monday.");
    }

    #[test]
    fn norwegian_headings_for_decisions_and_action_items_are_read_as_such() {
        let written = "## Prismodell\n- Tre nivåer.\n\n## Beslutninger\n- To måneder gratis.\n\n## Oppgaver\n- Kari: sende e-posten\n";
        assert_eq!(tidy(written, "Prising"), "### Beslutninger\n\n- To måneder gratis.\n\n### Oppgaver\n\n- [ ] Kari: sende e-posten\n\n### Prismodell\n\n- Tre nivåer.");
        let saved = place("# Prising\n\n## Notes\n\n_No notes typed._\n", written);
        assert_eq!(outcomes(&saved).len(), 2, "{saved}");
    }

    #[test]
    fn one_model_writes_every_language_and_the_old_ones_are_not_it() {
        let t = tempfile::tempdir().unwrap();
        let models = t.path();
        for old in ["writer", "writer-any"] {
            std::fs::create_dir_all(models.join(old)).unwrap();
            std::fs::write(models.join(old).join("old.gguf"), "x").unwrap();
        }
        assert!(missing(models) && model_dir(models).is_none(), "the models of earlier versions are not this one");
        std::fs::create_dir_all(models.join(WRITER)).unwrap();
        std::fs::write(models.join(WRITER).join("gemma-4-E2B-it-Q4_K_M.gguf"), "x").unwrap();
        assert!(!missing(models));
        assert_eq!(model_dir(models), Some(models.join(WRITER)));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn writing_notes_lets_the_rest_of_the_computer_go_first() {
        let own = Command::new("nice").output().unwrap().stdout;
        let its = considerate(Path::new("/usr/bin/nice")).output().unwrap().stdout;
        let number = |out: Vec<u8>| String::from_utf8(out).unwrap().trim().parse::<i32>().unwrap();
        assert!(number(its) > number(own).min(18));
    }

    #[test]
    fn a_computer_with_room_for_both_writes_notes_during_a_meeting() {
        // The speech models, a video call and the notes model together: 8 GB is not enough for them, 16 is.
        assert!(tight(Some(8_200_000_000)));
        assert!(tight(Some(12_300_000_000)));
        assert!(!tight(Some(15_900_000_000)));
        assert!(!tight(None), "memory that could not be read is not held against it");
    }

    #[test]
    fn a_computer_without_the_memory_offers_the_other_writers() {
        // About 5.5 GB while it writes: a computer of 8 GB can, one of 4 or 6 GB cannot.
        for small in [4_000_000_000u64, 6_400_000_000] { assert!(too_small(Some(small)), "{small}") }
        // A computer sold as 8 GB reports less: some of it is kept for the graphics.
        for big in [7_400_000_000u64, 8_200_000_000, 16_000_000_000] { assert!(!too_small(Some(big)), "{big}") }
        assert!(!too_small(None), "memory that could not be read is not held against it");
        let why = refusal(Some(4_000_000_000)).unwrap();
        assert!(why.contains("Settings") && why.contains("assistant"), "{why}");
        assert!(refusal(Some(16_000_000_000)).is_none());
    }

    #[test]
    fn a_written_line_that_begins_me_will_reads_as_the_others_do() {
        let tidied = tidy("### Pricing page\n- Me will update the pricing page copy.\n- Me will not be at the next meeting.\n\n### Action items\n- Me will send the offer to Kari by Friday.\n", "Pricing");
        assert!(tidied.contains("- Me: update the pricing page copy.\n"), "{tidied}");
        assert!(tidied.contains("- Me will not be at the next meeting."), "{tidied}");
        assert!(tidied.contains("- [ ] Me: send the offer to Kari by Friday."), "{tidied}");
    }

    #[test]
    fn notes_wait_for_the_memory_that_is_free_whatever_the_computer_has() {
        const GB: u64 = 1_000_000_000;
        // A laptop sold as 8 GB, straight after a call: the call and the browser still hold most of it.
        assert_eq!(held(Some(7_600_000_000), || Some(3_100_000_000), false), Some(Held::Memory));
        // The same laptop once they are closed.
        assert_eq!(held(Some(7_600_000_000), || Some(6_300_000_000), false), None);
        // A large computer with little free waits as well.  What cannot be read is not held against one.
        assert_eq!(held(Some(32 * GB), || Some(4 * GB), false), Some(Held::Memory));
        assert_eq!(held(Some(32 * GB), || None, false), None);
        // While a meeting is on, a computer without the memory for both waits for the meeting, as it did.
        assert_eq!(held(Some(7_600_000_000), || Some(6_300_000_000), true), Some(Held::Meeting));
        assert_eq!(held(Some(32 * GB), || Some(20 * GB), true), None);
        // What is free decides nothing then, and is not asked for: on the Mac and Windows a program is started for it.
        assert_eq!(held(Some(7_600_000_000), || panic!("what is free was asked for"), true), Some(Held::Meeting));
        // As Linux gives the figures.
        let info = "MemTotal:        7837404 kB\nMemFree:          212340 kB\nMemAvailable:    3124568 kB\n";
        assert_eq!((kb(info, "MemTotal:"), kb(info, "MemAvailable:")), (Some(7837404 * 1024), Some(3124568 * 1024)));
    }

    #[test]
    fn the_mac_says_how_much_memory_a_program_can_be_given() {
        // As `vm_stat` gives it on a Mac of 8 GB with a call and a browser open.
        let said = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages free:                                3582.\nPages active:                            129330.\nPages inactive:                          127195.\nPages speculative:                         1049.\nPages throttled:                              0.\nPages wired down:                        103064.\nPages purgeable:                           1513.\n\"Translation faults\":                 508470953.\nPages copy-on-write:                   17581862.\nPages zero filled:                    258146457.\nPages reactivated:                     14713594.\nPages purged:                           2870413.\nFile-backed pages:                        87327.\nAnonymous pages:                         170247.\nPages stored in compressor:              574308.\nPages occupied by compressor:            139345.\n";
        // Free, holding a file, or to be purged: 92,422 pages of 16 KB, a gigabyte and a half.
        assert_eq!(free_pages(said), Some(92_422 * 16_384));
        assert_eq!(held(Some(8_000_000_000), || free_pages(said), false), Some(Held::Memory));
        // What cannot be read is not known, and never nothing: that would make the notes wait for ever.
        assert_eq!(free_pages(&said.replace("File-backed pages:", "Pages with a file:")), None);
        assert_eq!(free_pages(&said.replace("(page size of 16384 bytes)", "")), None);
        assert_eq!(free_pages(""), None);
    }

    #[test]
    fn free_memory_that_was_read_stands_for_half_a_minute_and_a_meeting_never_waits_for_it() {
        use std::sync::{atomic::{AtomicUsize, Ordering}, mpsc};
        static LAST: Mutex<Free> = Mutex::new(Free { read: None, reading: false });
        static TWICE: AtomicUsize = AtomicUsize::new(0);
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        assert_eq!(standing(&LAST, at(0), false, || Some(7)), Some(7));
        assert_eq!(standing(&LAST, at(29), false, || Some(3)), Some(7), "it stands");
        assert_eq!(standing(&LAST, at(30), false, || Some(3)), Some(3), "and is read again after half a minute");
        // While a meeting is listened to nothing waits for the reading: what was read last is given,
        // and the new one is taken behind the meeting's back, once.
        let (go, wait) = mpsc::channel::<()>();
        assert_eq!(standing(&LAST, at(60), true, move || { let _ = wait.recv_timeout(Duration::from_secs(5)); Some(9) }), Some(3));
        assert_eq!(standing(&LAST, at(61), true, || { TWICE.fetch_add(1, Ordering::Relaxed); Some(1) }), Some(3));
        go.send(()).unwrap();
        for _ in 0..400 { if !LAST.lock().unwrap().reading { break } std::thread::sleep(Duration::from_millis(25)) }
        assert_eq!(standing(&LAST, at(62), true, || Some(1)), Some(9));
        assert_eq!(TWICE.load(Ordering::Relaxed), 0, "one reading at a time");
        // What could not be read is not known, and stands as long: no program is started at every ask.
        assert_eq!(standing(&LAST, at(120), false, || None), None);
        assert_eq!(standing(&LAST, at(121), false, || Some(5)), None);
    }

    #[test]
    fn a_notification_says_the_notes_are_ready_when_elg_is_not_in_front() {
        assert_eq!(ready("Pricing with Nordvik", false), Some(("The notes are ready".to_string(), "Pricing with Nordvik".to_string())));
        // In front, the line in the window says it.
        assert_eq!(ready("Pricing with Nordvik", true), None);
    }

    #[test]
    fn the_page_says_about_how_long_is_left_from_the_talk_and_the_last_time() {
        // Last time 20,000 characters of meeting took two minutes: twice as much takes four.
        let last = Some((20_000, 120));
        assert_eq!(left(40_000, 0, last), Some(240));
        assert_eq!(left(40_000, 60, last), Some(180));
        // Longer than the last time has it: nothing is promised any more.
        assert_eq!(left(40_000, 240, last), None);
        // Nothing written here yet: there is no figure to go by.
        assert_eq!(left(40_000, 0, None), None);
        assert_eq!([left_said(180), left_said(70), left_said(20)], ["About 3 minutes left.", "About a minute left.", "Less than a minute left."]);
    }

    #[test]
    fn how_fast_the_notes_were_written_is_kept_for_the_one_who_wrote_them() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(pace(t.path(), "on this computer"), None);
        keep_pace(t.path(), "on this computer", 20_000, 120);
        assert_eq!(pace(t.path(), "on this computer"), Some((20_000, 120)));
        // A service is as fast as it is: this computer's time says nothing about it.
        assert_eq!(pace(t.path(), "by a service"), None);
    }

    #[test]
    fn a_meeting_with_enough_said_and_no_written_notes_is_known() {
        let said = format!("**Anna** (00:29): {}", "We want the tiers live before the holidays. ".repeat(6));
        let saved = format!("# Pricing\n\n## Notes\n\n- tiers\n\n## Transcript\n\n{said}\n");
        assert!(unwritten(&saved));
        // Written, by whoever: there is nothing to offer.
        assert!(!unwritten(&place(&saved, "### Decisions\n- The tiers go live.")));
        // Nothing was said, or too little to write from: nothing to offer either.
        assert!(!unwritten("# Pricing\n\n## Notes\n\n- tiers\n"));
        assert!(!unwritten("# Pricing\n\n## Notes\n\n- tiers\n\n## Transcript\n\n**Anna** (00:29): Hello.\n"));
    }

    const WRITTEN: &str = "## Pricing Sync - Meeting Notes\n\n### Pricing\n* Tiers go live on 21 December.\n\n### Decisions\n* Two months free.\n\n### Action Items\n* **Tomas:** Draft the email by Friday.\n";

    #[test]
    fn the_model_is_asked_about_the_users_notes_and_the_transcript() {
        let r = request(SAVED).unwrap();
        assert!(r.contains("Title: Pricing sync\nDate: 2026-12-15\nDuration: 3 min\nParticipants: Me, Anna, Tomas\n"));
        assert!(r.contains("My notes:\n## Pricing\n- tiers before holidays\n----------\n**Me**: Thanks for joining.\n**Anna**: We want the tiers live."));
        assert!(!r.contains("Two months free"), "the picked-out lines are not given twice");
        assert_eq!(request("# T\n\n2026-12-15\n\n## Notes\n\nonly typed\n"), None);
    }

    #[test]
    fn the_marks_of_the_transcript_lines_never_reach_the_notes() {
        let t = |s: &str| tidy(s, "Sync");
        assert_eq!(t("- 15% off from January. (Me, t-0019)"), "- 15% off from January. (Me)");
        assert_eq!(t("- Anna writes it [t-0041]."), "- Anna writes it.");
        assert_eq!(t("- Agreed (^t-0019, t-0027) by all"), "- Agreed by all");
        assert_eq!(t("- The part-t-0019x and t-shirts stay"), "- The part-t-0019x and t-shirts stay");
    }

    #[test]
    fn the_questions_that_were_asked_stay_when_the_notes_are_written() {
        let asked = "## Questions\n\n- What does it cost? (**Anna**, 00:40)\n  - 99. (**Me**)\n";
        let saved = SAVED.replace("## Transcript", &format!("{asked}\n## Transcript"));
        let placed = place(&saved, WRITTEN);
        assert_eq!(placed.matches(asked).count(), 1, "{placed}");
        assert!(placed.find("## My notes") < placed.find("## Questions") && placed.find("## Questions") < placed.find("## Transcript"));
        assert_eq!(place(&placed, WRITTEN), placed);
        assert_eq!(request(&saved), request(SAVED), "they are in the transcript already");
    }

    #[test]
    fn written_notes_go_in_and_nothing_the_user_typed_or_said_is_lost() {
        let placed = place(SAVED, WRITTEN);
        assert!(placed.starts_with("# Pricing sync\n\n2026-12-15 · 3 min\n\nPeople: [[Anna]], [[Tomas]]\n\n## Notes\n\n_Written"));
        assert!(placed.contains("### Decisions\n\n- Two months free.\n\n### Action Items\n\n- [ ] **Tomas:** Draft the email by Friday.\n\n### Pricing\n\n- Tiers go live on 21 December.\n"));
        assert!(!placed.contains("Meeting Notes"));
        assert!(placed.contains("\n## My notes\n\n## Pricing\n- tiers before holidays\n"));
        assert!(placed.ends_with("## Transcript\n\n**Me** (00:08): Thanks for joining.\n\n**Anna** (00:29): We want the tiers live.\n"));
        assert!(!placed.contains("## Summary") && !placed.contains("## Decisions and action items"));
        // Writing again starts from the same notes and transcript, and replaces only what was written.
        assert_eq!(request(&placed), request(SAVED));
        assert_eq!(place(&placed, WRITTEN), placed);
        assert_eq!(crate::meeting::people_in(&placed), vec!["Anna", "Tomas"]);
        assert_eq!(outcomes(SAVED), vec!["- Decision: Two months free. (**Anna**, 00:50)"]);
        assert_eq!(outcomes(&placed), vec!["- Two months free.", "- [ ] **Tomas:** Draft the email by Friday."]);
    }

    const HELD: &str = "# Pricing\n\n2026-12-16\n\nPeople: [[Anna]]\n\n## Notes\n\nAnna wants a trial\n\n## Transcript\n\n**Anna** (00:01): Let's give them two months free, then.\n\n~~**Me** (00:09): My salary is none of their business.~~\n\n**Me** (00:15): I'll send the offer on Friday.\n";
    fn point(text: &str, quote: &str) -> Point { Point { text: text.into(), quote: quote.into() } }

    #[test]
    fn an_assistants_summary_is_taken_when_every_point_rests_on_the_meeting() {
        let written = by_assistant(HELD, "We settled the trial.", &[point("Two months free", "give them two  months FREE")], &[point("Me: send the offer", "I'll send the offer on Friday.")], &[]).unwrap();
        let note = place_assistants(HELD, &written);
        assert!(note.contains("## Notes\n\n_Written by your assistant._\n\nWe settled the trial."), "{note}");
        assert!(note.contains("### Decisions\n\n- Two months free\n    - \"give them two months FREE\""), "{note}");
        assert!(note.contains("### Action items\n\n- [ ] Me: send the offer"), "{note}");
        // What the user typed and what was said stay.
        assert!(note.contains("## My notes\n\nAnna wants a trial") && note.contains("**Anna** (00:01): Let's give them two months free, then."), "{note}");
    }

    #[test]
    fn a_point_whose_quote_is_not_in_the_meeting_is_refused() {
        let made_up = by_assistant(HELD, "", &[point("Three months free", "three months free"), point("Two months", "two months free")], &[], &[]);
        assert_eq!(made_up.unwrap_err(), Refused::Quotes(vec!["three months free".into()]));
        // A word or two is in every meeting; and a dropped line is not something to rest on.
        assert!(by_assistant(HELD, "", &[point("Free", "free then")], &[], &[]).is_err());
        assert!(by_assistant(HELD, "", &[point("Salary", "My salary is none of their business")], &[], &[]).is_err());
        // The user's own notes count.
        assert!(by_assistant(HELD, "", &[point("Trial", "anna wants a trial")], &[], &[]).is_ok());
    }

    #[test]
    fn an_assistant_is_not_given_dropped_lines_and_cannot_write_over_the_transcript() {
        assert!(!given(HELD).contains("salary") && given(HELD).contains("two months free") && given(HELD).contains("Friday"));
        let written = by_assistant(HELD, "Fine.\n## Transcript\n**Anna** (00:01): We pay double.", &[point("Two\n## Transcript\nmonths", "two months free")], &[], &[]).unwrap();
        let note = place_assistants(HELD, &written);
        assert_eq!(note.lines().filter(|l| *l == "## Transcript").count(), 1, "{note}");
        assert!(note.ends_with("**Me** (00:15): I'll send the offer on Friday.\n"), "{note}");
    }

    #[test]
    fn a_number_in_a_point_has_to_be_in_the_line_it_quotes() {
        let wrong = by_assistant(HELD, "", &[point("3 months free", "give them two months free")], &[], &[]);
        assert_eq!(wrong.unwrap_err(), Refused::Numbers(vec![("3 months free".into(), "3".into())]));
        // Written as a figure where it was said as a word, it is the same number.
        assert!(by_assistant(HELD, "", &[point("2 months free", "give them two months free")], &[], &[]).is_ok());
        // A date nobody said, worked out from "Friday".
        let dated = by_assistant(HELD, "", &[], &[point("Me: send the offer by 18 December", "I'll send the offer on Friday")], &[]);
        assert_eq!(dated.unwrap_err(), Refused::Numbers(vec![("Me: send the offer by 18 December".into(), "18".into())]));
    }

    const ASKED: &str = "# Pricing\n\n2026-12-16\n\nPeople: [[Anna]]\n\n## Notes\n\n## Transcript\n\n**Anna** (00:01): Should we give them three months free? I am not sure.\n\n**Me** (00:05): Let's come back to it next week.\n";

    #[test]
    fn a_decision_cannot_rest_on_a_question_but_an_open_matter_can() {
        let decided = by_assistant(ASKED, "", &[point("Three months free", "give them three months free")], &[], &[]);
        assert_eq!(decided.unwrap_err(), Refused::Asked(vec!["give them three months free".into()]));
        // What follows the question in the same line is not a question.
        assert!(by_assistant(ASKED, "", &[point("Anna is unsure", "I am not sure")], &[], &[]).is_ok());
        let written = by_assistant(ASKED, "Trial.", &[], &[], &[point("Whether the trial is three months", "give them three months free")]).unwrap();
        let note = place_assistants(ASKED, &written);
        assert!(note.contains("### Open questions\n\n- Whether the trial is three months\n    - \"give them three months free\""), "{note}");
        // What is open is not among what was decided.
        assert!(outcomes(&note).is_empty(), "{note}");
        // An open matter needs its quote like any other point.
        assert!(by_assistant(ASKED, "", &[], &[], &[point("The price", "what about the price")]).is_err());
    }

    #[test]
    fn an_action_item_is_for_somebody_who_was_there() {
        let stranger = by_assistant(HELD, "", &[], &[point("Tomas: send the offer", "I'll send the offer on Friday")], &[]);
        assert_eq!(stranger.unwrap_err(), Refused::Owners(vec!["Tomas".into()]));
        // Whoever spoke, whoever is listed, and nobody at all.
        for who in ["Me: send the offer", "Anna: send the offer", "Anna B.: send the offer", "Send the offer"] {
            assert!(by_assistant(HELD, "", &[], &[point(who, "I'll send the offer on Friday")], &[]).is_ok(), "{who}");
        }
        // A colon further in is not somebody's name.
        assert!(by_assistant(HELD, "", &[], &[point("Send the offer on Friday as agreed: two months", "I'll send the offer on Friday")], &[]).is_ok());
    }

    const BEFORE: &str = "# Pricing\n\n2026-12-09\n\n## Notes\n\n### Action items\n\n- [ ] Anna: ask legal about the trial\n- [ ] Me: draft the offer\n\n## Transcript\n\n**Anna** (00:01): I'll ask legal.\n";

    #[test]
    fn what_was_to_be_done_since_last_time_is_listed_with_what_became_of_it() {
        let came = FollowUp { text: "Me: draft the offer".into(), quote: "Me: draft the offer".into(), came_up: "I'll send the offer on Friday".into() };
        let silent = FollowUp { text: "Anna: ask legal".into(), quote: "ask legal about the trial".into(), came_up: String::new() };
        let part = follow_ups(HELD, "2026-12-09 Pricing", BEFORE, &[came, silent]).unwrap();
        let note = place_assistants(HELD, &format!("Trial.\n\n{part}"));
        assert!(note.contains("### From last time\n\n_What was to be done after [[2026-12-09 Pricing]]._\n\n- Me: draft the offer\n    - \"I'll send the offer on Friday\"\n- Anna: ask legal: not mentioned this time"), "{note}");
        // An item that was never set, or words that were not said this time, are refused.
        let never = FollowUp { text: "Me: fly to Oslo".into(), quote: "fly to Oslo".into(), came_up: String::new() };
        let unsaid = FollowUp { text: "Me: draft the offer".into(), quote: "draft the offer".into(), came_up: "the offer went out yesterday".into() };
        assert_eq!(follow_ups(HELD, "x", BEFORE, &[never, unsaid]).unwrap_err(), vec!["fly to Oslo", "the offer went out yesterday"]);
    }

    #[test]
    fn what_an_assistant_knows_from_elsewhere_is_kept_apart_from_what_was_decided() {
        let part = elsewhere("## Decisions\n- The board wants three months free\n**Action items**\n- Anna: resign");
        let note = place_assistants(HELD, &format!("Trial.\n\n## Decisions\n\n- Two months free\n\n{part}"));
        assert!(note.contains("### From elsewhere\n\n_Not from this meeting: your assistant added it._"), "{note}");
        assert_eq!(outcomes(&note), vec!["- Two months free"], "{note}");
        // The summary itself cannot carry decisions past the quotes.
        assert!(by_assistant(HELD, "## Decisions\n- Three months free", &[], &[], &[]).is_err());
        assert!(by_assistant(HELD, "**Action items:**\n- Anna: resign", &[], &[], &[]).is_err());
    }

    #[test]
    fn a_link_to_a_note_that_is_not_there_is_written_as_plain_text() {
        let known = |name: &str| name.eq_ignore_ascii_case("anna");
        assert_eq!(only_links_to("[[Anna]] met [[Tomas Berg]] about [[Acme|the customer]] and [[anna|her]] plan", known), "[[Anna]] met Tomas Berg about the customer and [[anna|her]] plan");
    }
}
