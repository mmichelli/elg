//! That the app can say all of what it says in Norwegian: every text given
//! to `t` or `fill` is read out of the source here and looked up in the
//! Norwegian words, so a new text without a translation fails the tests,
//! and so does a translation nothing says any more.

use std::collections::{BTreeMap, BTreeSet};

/// The core files whose texts the app shows, and so says through `words`.
const CORE: &[&str] = &["asking.rs", "page.rs", "words.rs", "look.rs", "keys.rs", "engine.rs", "meeting.rs", "writer.rs", "welcome.rs", "calendar.rs", "admin.rs", "tools.rs", "calls.rs", "leaves.rs"];

/// What reads like a call that says a text: `t`, `fill`, and a refusal of the store.
const SAY: &[&str] = &["t", "fill", "WrongPhase"];

/// Sentences core hands over whole, in English, which the app translates where it
/// shows them: each is still in its file, word for word, or this list is out of date.
const FROM_CORE: &[(&str, &[&str])] = &[
    ("heard.rs", &["Plain words, at most 60 letters: no * [ ] | # ^ ` < > and no line breaks.", "The notes are being written. Try again when they are done."]),
    ("engine.rs", &[
        "I've stopped listening. What you have is safe. Press Stop to save the meeting, or Stop and then Resume to listen again.",
        "I can't hear the meeting any more. What you have is safe. Press Stop, then Resume, to try again.",
        "I stopped hearing the meeting for a moment, so I started listening again. A few seconds may be missing.",
    ]),
    ("update.rs", &["The update couldn't be downloaded. Try again later, or get it from the website.", "The update didn't come from Elg, so it wasn't installed.",
        "The update couldn't be installed. Get it from the website instead.",
        "You can update once the meeting is closed and its notes are written.", "You can update once the download is finished."]),
    ("meeting.rs", &["I haven't heard anything yet. Is the right microphone chosen in Settings?",
        "I hear the call, but I haven't heard you yet. If you've said something, check the microphone in Settings.",
        "I hear you, but nothing from the call yet. If others are talking, check that you can hear them on this computer."]),
    ("meeting.rs", &["A name is plain words, at most 60 letters: no * [ ] | # ^ ` < > and no line breaks."]),
    ("writer.rs", &[
        "Add your Anthropic API key in Settings", "Enter the model's name in Settings", "The service's address must start with https://", "Add the service's API key in Settings", "Enter the command in Settings",
        "That doesn't look like an API key", "The service reported an error", "The service declined to write these notes",
        "I didn't hear anything in this meeting. Is the right microphone chosen in Settings?", "Elg couldn't listen: the download wasn't finished.",
        "Too little was said to write notes from. All of it is in the transcript.",
        "Elg can't write notes yet. Press \"Finish setting up\" on the home screen.",
        "This computer doesn't have enough memory to write notes. Choose who writes them in Settings, or ask your own assistant.",
        "The notes couldn't be started", "I couldn't finish the notes. \"Write the notes again\" under Actions tries once more.",
        "The notes came back as data, not as notes to read, so I left them out. \"Write the notes again\" under Actions tries once more.",
        "The notes that came back named people and figures that weren't in the meeting, so I left them out.",
    ]),
    ("engine.rs", &["Enter the transcription model's name in Settings", "The transcription service's address must start with https://", "Add the transcription service's API key in Settings", ]),
    ("questions.rs", &["Write the question first", "That question already has an answer"]),
    ("calendar.rs", &[
        "There's no calendar file there. Check the path.",
        "That isn't a calendar. Use the .ics file, or the calendar's private address.",
        "That address didn't answer. Check it, and the connection.",
        "This computer has nothing to download with.",
    ]),
];

/// A string of the source that opens at `at`: what it says, and where the source goes on.
fn string(source: &str, at: usize) -> (String, usize) {
    let (mut said, mut chars) = (String::new(), source[at + 1..].char_indices());
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return (said, at + 1 + i + 1),
            '\\' => match chars.next().map(|(_, c)| c) {
                Some('n') => said.push('\n'),
                Some('t') => said.push('\t'),
                Some('u') => {
                    let hex: String = chars.by_ref().map(|(_, c)| c).skip(1).take_while(|c| *c != '}').collect();
                    said.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                }
                // A line that ends in a backslash goes on after the next line's indent.
                Some('\n') => { let rest = chars.as_str(); let indent = rest.len() - rest.trim_start().len(); if indent > 0 { chars.nth(rest[..indent].chars().count() - 1); } }
                Some(other) => said.push(other),
                None => {}
            },
            c => said.push(c),
        }
    }
    (said, source.len())
}

/// The strings of a source, each with where it opens, and the brackets of its
/// calls in the order they stand: comments, characters and tests left out.
fn read(source: &str) -> (Vec<(usize, String)>, Vec<(usize, bool)>) {
    let source = source.split("\n#[cfg(test)]\nmod tests").next().unwrap_or_default();
    let (mut strings, mut brackets, mut at, bytes) = (vec![], vec![], 0, source.as_bytes());
    while at < bytes.len() {
        match bytes[at] {
            b'/' if bytes.get(at + 1) == Some(&b'/') => at += source[at..].find('\n').unwrap_or(source.len() - at),
            // A character: '"' and '\'' open no string.
            b'\'' if bytes.get(at + 1) == Some(&b'\\') => at += 3 + source[at + 3..].find('\'').unwrap_or(0) + 1,
            b'\'' if bytes.get(at + 2) == Some(&b'\'') => at += 3,
            // A raw string says what it says, to its closing mark.
            b'r' if matches!(bytes.get(at + 1), Some(b'"' | b'#')) && !bytes[..at].last().is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_') => {
                let hashes = source[at + 1..].bytes().take_while(|b| *b == b'#').count();
                if bytes.get(at + 1 + hashes) != Some(&b'"') { at += 1; continue }
                let (from, close) = (at + 2 + hashes, format!("\"{}", "#".repeat(hashes)));
                let len = source[from..].find(&close).unwrap_or(source.len() - from);
                strings.push((at, source[from..from + len].to_string()));
                at = from + len + close.len();
            }
            b'"' => { let (said, next) = string(source, at); strings.push((at, said)); at = next }
            b'(' | b')' => { brackets.push((at, bytes[at] == b'(')); at += 1 }
            _ => at += 1,
        }
    }
    (strings, brackets)
}

/// The name of the call that opens just before `at`, if it is one of `calls`.
fn called<'a>(source: &str, at: usize, calls: &[&'a str]) -> Option<&'a str> {
    let before = source[..at].trim_end().strip_suffix('(')?;
    let name = before.rfind(|c: char| !c.is_alphanumeric() && c != '_').map_or(before, |i| &before[i + 1..]);
    // `x.fill(` is something else's own; `words::t(` is ours.
    if before[..before.len() - name.len()].ends_with('.') { return None }
    calls.iter().copied().find(|c| *c == name)
}

/// Every text a source says: the string that opens a call to one of `calls`.
/// Also the calls that hide a text further in, where it would not be found.
fn said(source: &str, calls: &[&str]) -> (Vec<String>, Vec<String>) {
    let source = source.split("\n#[cfg(test)]\nmod tests").next().unwrap_or_default();
    let (strings, brackets) = read(source);
    let (mut texts, mut hidden) = (vec![], vec![]);
    for (n, (open, _)) in brackets.iter().enumerate().filter(|(_, (at, opens))| *opens && called(source, at + 1, calls).is_some()) {
        let mut deep = 0;
        let close = brackets[n..].iter().find(|(_, opens)| { deep += if *opens { 1 } else { -1 }; deep == 0 }).map_or(source.len(), |(at, _)| *at);
        let Some((at, text)) = strings.iter().find(|(at, _)| at > open && *at < close) else { continue };
        // `t(if on { "A" } else { "B" })` would be said in English for ever: the text comes first, or not at all.
        let first = source[open + 1..*at].trim().is_empty();
        let line = source[..*open].rfind('\n').map_or(0, |n| n + 1);
        if !first { hidden.push(format!("{}…\"{text}\"", source[line..open + 1].trim())) } else if !text.is_empty() { texts.push(text.clone()) }
    }
    (texts, hidden)
}

fn source(dir: &str, file: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(dir).join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The files whose texts are shown: the app's own, and the core's that say something.
fn files() -> Vec<(&'static str, String)> {
    let own = std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string());
    own.filter(|f| f.ends_with(".rs") && f != "words.rs").map(|f| ("src", f)).chain(CORE.iter().map(|f| ("../core/src", f.to_string()))).collect()
}

/// Everything the app says, with where it is said.
fn everything() -> BTreeMap<String, String> {
    let mut all = BTreeMap::new();
    let mut hidden = vec![];
    for (dir, file) in files() {
        let (texts, more) = said(&source(dir, &file), SAY);
        for text in texts { all.entry(text).or_insert_with(|| file.clone()); }
        hidden.extend(more.into_iter().map(|h| format!("{file}: {h}")));
    }
    assert!(hidden.is_empty(), "A text has to be the first thing given to t or fill, or the tests cannot see it:\n{}", hidden.join("\n"));
    for (file, sentences) in FROM_CORE {
        let there: BTreeSet<String> = read(&source("../core/src", file)).0.into_iter().map(|(_, text)| text).collect();
        for sentence in *sentences {
            assert!(there.contains(*sentence), "{file} no longer says \"{sentence}\": put FROM_CORE right");
            all.entry(sentence.to_string()).or_insert_with(|| file.to_string());
        }
    }
    for action in elg_core::keys::ACTIONS { all.entry(action.title.to_string()).or_insert_with(|| "keys.rs".to_string()); }
    all
}

#[test]
fn texts_are_read_out_of_the_source_as_they_are_said() {
    let source = r##"
        // t("In a comment") is not said.
        let a = t("Plain");
        let b = words::t( "With \"quotes\" and a \\ and \u{00b7}" );
        let c = fill("Renamed {n} lines.",
            &[("n", &3)]);
        let d = elg_core::words::fill(
            "On the next line",
            &[]);
        let e = self.toast(&t("Inside another call"));
        let f = label.set_text("Not ours"); let g = x.fill("Nor this"); let h = fit("Nor that");
        let i = t(&why); let j = '"'; let k = t("After a character");
        let l = Error::WrongPhase("A refusal"); let m = t(""); let n = t(r#"Raw "one""#);
        let o = t("One line \
                   and the next");
#[cfg(test)]
mod tests { fn x() { t("In a test"); } }
"##;
    assert_eq!(said(source, SAY), (["Plain", "With \"quotes\" and a \\ and ·", "Renamed {n} lines.", "On the next line", "Inside another call", "After a character", "A refusal", "Raw \"one\"", "One line and the next"].map(String::from).to_vec(), vec![]));
    // A text that is not first in its call would never be found, so it is pointed out.
    let (texts, hidden) = said("let a = t(if on { \"A\" } else { \"B\" });\nlet b = fill(&format!(\"{n} lines\"), &[]);\nlet c = t(&why);", SAY);
    assert!(texts.is_empty());
    assert_eq!(hidden, ["let a = t(…\"A\"", "let b = fill(…\"{n} lines\""]);
}

#[test]
fn everything_the_app_says_can_be_said_in_norwegian() {
    let all = everything();
    let nb: BTreeMap<String, String> = serde_json::from_str(include_str!("../../core/src/words/nb.json")).expect("nb.json is a list of texts and their translations");
    let missing: Vec<String> = all.iter().filter(|(text, _)| !nb.contains_key(*text)).map(|(text, file)| format!("{file}: {text:?}")).collect();
    assert!(missing.is_empty(), "{} texts have no Norwegian in crates/core/src/words/nb.json:\n{}", missing.len(), missing.join("\n"));
    let holes: Vec<String> = all.keys().filter(|text| elg_core::words::holes(text) != elg_core::words::holes(&nb[*text])).map(|text| format!("{text:?} is {:?}", nb[text])).collect();
    assert!(holes.is_empty(), "A translation has the same names in braces as its text:\n{}", holes.join("\n"));
    let unused: Vec<&String> = nb.keys().filter(|text| !all.contains_key(*text) && *text != "_language").collect();
    assert!(unused.is_empty(), "nb.json has {} texts the app no longer says:\n{unused:#?}", unused.len());
}

/// One name for one thing.  Each is a word the Norwegian once had for something
/// that already had a name, with the name; the endings of a word count as the word.
const NOT_SAID: &[(&str, &str)] = &[("taler", "stemme"), ("snarvei", "hurtigtast"), ("avkrysningsboks", "sjekkliste, punkt"), ("leverandør", "tjeneste"), ("hjemskjerm", "startsiden")];

#[test]
fn the_norwegian_keeps_to_one_name_for_one_thing() {
    let nb: BTreeMap<String, String> = serde_json::from_str(include_str!("../../core/src/words/nb.json")).expect("nb.json is a list of texts and their translations");
    let wrong: Vec<String> = nb.iter().flat_map(|(text, said)| said.split(|c: char| !c.is_alphabetic())
        .filter_map(move |word| NOT_SAID.iter().find(|(not, _)| word.to_lowercase().starts_with(not)).map(|(_, name)| format!("{text:?} says \"{word}\": the app's word is {name}")))).collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn what_is_quoted_stands_in_the_language_s_own_marks() {
    // Marks written straight into the code would be English in every language: a text that quotes is one the app says.
    let all = everything();
    let fixed: Vec<String> = files().into_iter().flat_map(|(dir, file)| read(&source(dir, &file)).0.into_iter().map(move |(_, text)| (file.clone(), text)))
        .filter(|(_, text)| text.contains(['\u{201c}', '\u{201d}']) && !all.contains_key(text)).map(|(file, text)| format!("{file}: {text:?}")).collect();
    assert!(fixed.is_empty(), "Quotation marks outside a text given to t or fill:\n{}", fixed.join("\n"));
    // And Norwegian quotes with « and », wherever the English has marks of its own.
    let nb: BTreeMap<String, String> = serde_json::from_str(include_str!("../../core/src/words/nb.json")).expect("nb.json is a list of texts and their translations");
    let english: Vec<String> = nb.iter().filter(|(text, said)| *text != "_language" && said.contains(['\u{201c}', '\u{201d}', '"'])).map(|(text, said)| format!("{text:?} is {said:?}")).collect();
    assert!(english.is_empty(), "Norwegian quotes with « and »:\n{}", english.join("\n"));
}
