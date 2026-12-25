//! The words the app says, in the language the user reads.  The English
//! text is the key: [`t`] gives the same text in the chosen language, or the
//! text itself where nobody has translated it yet, so a missing translation
//! is never a missing word.
//!
//! A language is a small file of English texts and what they are in that
//! language.  Norwegian Bokmål comes with the app.  The user, or their
//! assistant, adds or corrects a language by putting `words/<code>.json`
//! beside the app's other settings: what is there wins over what the app
//! comes with, and a file with a mistake in it changes nothing.

use std::{collections::{BTreeMap, BTreeSet}, fmt::Display, path::Path, sync::RwLock};

/// The folder of the user's own languages, beside the app's other settings.
pub const DIR: &str = "words";

/// The languages the app comes with: the code, the name in the language itself, the texts.
const BUILT_IN: &[(&str, &str, &str)] = &[("en", "English", "{}"), ("nb", "Norsk bokmål", include_str!("words/nb.json"))];

/// An entry of a language file that names the language, as it is listed in the settings.
const NAME: &str = "_language";

type Words = BTreeMap<String, String>;

/// The language now spoken, and its texts.  No code yet is English.
static NOW: RwLock<(String, Words)> = RwLock::new((String::new(), Words::new()));

fn now<T>(read: impl FnOnce(&(String, Words)) -> T) -> T { read(&NOW.read().unwrap_or_else(|e| e.into_inner())) }

/// `text` in the chosen language, or as it is.
pub fn t(text: &str) -> String { now(|(_, words)| words.get(text).cloned()).unwrap_or_else(|| text.to_string()) }

/// `text` in the chosen language, with each `{name}` in it replaced by its value.
/// The translation is found first, so it can put the values in the order its language asks for.
pub fn fill(text: &str, with: &[(&str, &dyn Display)]) -> String {
    let said = t(text);
    let (mut out, mut rest) = (String::with_capacity(said.len() + 16), said.as_str());
    // Once through: a value with braces in it is a value, and is not filled in turn.
    while let Some(open) = rest.find('{') {
        let named = rest[open + 1..].find('}').and_then(|close| { let name = &rest[open + 1..open + 1 + close]; with.iter().find(|(n, _)| *n == name).map(|(_, value)| (close, value)) });
        match named {
            Some((close, value)) => { out.push_str(&rest[..open]); out.push_str(&value.to_string()); rest = &rest[open + close + 2..] }
            None => { out.push_str(&rest[..=open]); rest = &rest[open + 1..] }
        }
    }
    out + rest
}

/// The names in braces a text has: a translation must have the same ones.
pub fn holes(text: &str) -> BTreeSet<String> {
    let (mut found, mut rest) = (BTreeSet::new(), text);
    while let Some(open) = rest.find('{') {
        rest = &rest[open + 1..];
        let Some(close) = rest.find('}') else { break };
        let name = &rest[..close];
        if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { found.insert(name.to_string()); rest = &rest[close + 1..] }
    }
    found
}

/// The language the computer is set to, as the system says it: "nb_NO.UTF-8".
pub fn system() -> String { system_from(|name| std::env::var(name).ok()) }

fn system_from(said: impl Fn(&str) -> Option<String>) -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter().find_map(|name| said(name).filter(|v| !v.trim().is_empty())).unwrap_or_default()
}

/// Whether this can be the code of a language, and so the name of its file: "nb", "pt-br".
pub fn is_code(code: &str) -> bool { (2..=8).contains(&code.len()) && code.chars().all(|c| c.is_ascii_alphabetic() || c == '-') }

fn built_in(code: &str) -> Option<&'static str> { BUILT_IN.iter().find(|(c, ..)| *c == code).map(|(.., text)| *text) }

fn file(dir: &Path, code: &str) -> std::path::PathBuf { dir.join(DIR).join(format!("{code}.json")) }

/// Which language to speak.  `setting` is what the user chose, empty or
/// "auto" to follow the `system`.  Every Norwegian is Bokmål here, and a
/// language nobody has translated the app into is English.
pub fn choose(dir: &Path, setting: &str, system: &str) -> String {
    let asked = Some(setting.trim()).filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("auto")).unwrap_or(system);
    // "pt_BR.UTF-8" is Brazil's Portuguese if there are words for it, and else Portuguese.
    let whole = asked.split(['.', '@']).next().unwrap_or_default().trim().to_lowercase().replace('_', "-");
    let short = whole.split('-').next().unwrap_or_default().to_string();
    [whole.clone(), short].into_iter().map(|code| if matches!(code.as_str(), "no" | "nn") { "nb".to_string() } else { code })
        .find(|code| is_code(code) && (built_in(code).is_some() || file(dir, code).is_file())).unwrap_or_else(|| "en".to_string())
}

/// Speak `code` from now on.  Says what is wrong with the user's own file
/// for it, if anything is: then nothing in that file is used.
pub fn set(dir: &Path, code: &str) -> Option<String> {
    let speak = |words: Words| *NOW.write().unwrap_or_else(|e| e.into_inner()) = (code.to_string(), words);
    // The app's own words first, so that what is wrong with the file is said in the new language.
    speak(built_in(code).and_then(|text| read(text).ok()).unwrap_or_default());
    let (words, wrong) = words(dir, code);
    speak(words);
    wrong
}

/// A size as people say it: "350 MB", or "1.3 GB" ("1,3 GB" in Norwegian).
pub fn amount(bytes: u64, language: &str) -> String {
    let said = if bytes < 1_000_000_000 { format!("{} MB", bytes / 1_000_000) } else { format!("{:.1} GB", bytes as f64 / 1e9) };
    if language == "en" { said } else { said.replace('.', ",") }
}

/// What the Norwegian the app comes with has for `text`, or the text itself.  For a test
/// of what is shown in Norwegian: the language spoken is one for every test at once, so
/// no test changes it.
#[cfg(test)]
pub(crate) fn norwegian(text: &str) -> String {
    built_in("nb").and_then(|all| read(all).ok()).and_then(|words| words.get(text).cloned()).unwrap_or_else(|| text.to_string())
}

/// The code of the language now spoken.
pub fn language() -> String { now(|(code, _)| if code.is_empty() { "en".to_string() } else { code.clone() }) }

/// The languages there are, by code and by name: the ones the app comes
/// with, then the user's own.
pub fn available(dir: &Path) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = BUILT_IN.iter().map(|(code, name, _)| (code.to_string(), name.to_string())).collect();
    let mut own: Vec<(String, String)> = std::fs::read_dir(dir.join(DIR)).into_iter().flatten().flatten().filter_map(|entry| {
        let path = entry.path();
        let code = path.file_stem()?.to_str().filter(|c| is_code(c) && path.extension().is_some_and(|e| e == "json") && built_in(c).is_none())?.to_string();
        // Named by the file itself, or else by its code.
        let name = std::fs::read_to_string(&path).ok().and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .and_then(|v| v[NAME].as_str().map(str::trim).filter(|n| !n.is_empty()).map(str::to_string)).unwrap_or_else(|| code.clone());
        Some((code, name))
    }).collect();
    own.sort();
    all.extend(own);
    all
}

/// What is wrong with a language file, for [`words`] to say with the file's name.
#[derive(Debug, PartialEq)]
enum Wrong { NotAList, NotAText(String), Lacks(String, String), Adds(String, String) }

/// The texts in a language file, or what is wrong with it.
fn read(text: &str) -> Result<Words, Wrong> {
    let Ok(serde_json::Value::Object(all)) = serde_json::from_str(text) else { return Err(Wrong::NotAList) };
    let mut words = Words::new();
    for (key, said) in all {
        let Some(said) = said.as_str() else { return Err(Wrong::NotAText(key)) };
        if key == NAME { continue }
        // A value has to land somewhere, and only a value can stand in braces.
        let (asked, given) = (holes(&key), holes(said));
        let braced = |names: Vec<&String>| names.iter().map(|n| format!("{{{n}}}")).collect::<Vec<_>>().join(", ");
        if !asked.is_subset(&given) { return Err(Wrong::Lacks(braced(asked.difference(&given).collect()), key)) }
        if !given.is_subset(&asked) { return Err(Wrong::Adds(braced(given.difference(&asked).collect()), key)) }
        words.insert(key, said.to_string());
    }
    Ok(words)
}

/// The texts of a language: the app's own, with the user's file over them.
fn words(dir: &Path, code: &str) -> (Words, Option<String>) {
    let mut words = built_in(code).and_then(|text| read(text).ok()).unwrap_or_default();
    let Some(text) = Some(code).filter(|c| is_code(c)).and_then(|c| std::fs::read_to_string(file(dir, c)).ok()) else { return (words, None) };
    let named = format!("{DIR}/{code}.json");
    let file: &dyn Display = &named;
    let wrong = match read(&text) {
        Ok(own) => { words.extend(own); None }
        Err(Wrong::NotAList) => Some(fill("{file} isn't a list of texts and their translations in braces, so nothing in it is used.", &[("file", file)])),
        Err(Wrong::NotAText(text)) => Some(fill("In {file}, the translation of \"{text}\" isn't a text, so nothing in the file is used.", &[("file", file), ("text", &text)])),
        Err(Wrong::Lacks(names, text)) => Some(fill("In {file}, the translation of \"{text}\" must have {names} in it, as the original does. Until it does, nothing in the file is used.", &[("file", file), ("text", &text), ("names", &names)])),
        Err(Wrong::Adds(names, text)) => Some(fill("In {file}, the translation of \"{text}\" has {names} in it, which the original doesn't. Until that is gone, nothing in the file is used.", &[("file", file), ("text", &text), ("names", &names)])),
    };
    (words, wrong)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_amount_is_said_in_megabytes_or_gigabytes_with_the_language_s_decimal_mark() {
        assert_eq!(amount(350_000_000, "en"), "350 MB");
        assert_eq!(amount(1_260_000_000, "en"), "1.3 GB");
        assert_eq!(amount(1_260_000_000, "no"), "1,3 GB");
        assert_eq!(amount(0, "en"), "0 MB");
    }

    fn file(dir: &Path, code: &str, text: &str) {
        std::fs::create_dir_all(dir.join(DIR)).unwrap();
        std::fs::write(dir.join(DIR).join(format!("{code}.json")), text).unwrap();
    }

    #[test]
    fn a_text_nobody_translated_is_said_as_it_is() {
        let t_ = tempfile::tempdir().unwrap();
        // Only this test speaks "xx", and only these texts are in it: the others still read English.
        file(t_.path(), "xx", r#"{"_language": "Xxish", "A text only this test says": "Xx xxxx", "{n} lines by {who}, only here": "{who}: {n} xxx"}"#);
        assert_eq!(t("A text nobody translated"), "A text nobody translated");
        assert_eq!(fill("{n} lines by {who}, only here", &[("n", &3), ("who", &"Anna")]), "3 lines by Anna, only here");
        assert_eq!(set(t_.path(), "xx"), None);
        assert_eq!(language(), "xx");
        assert_eq!(t("A text only this test says"), "Xx xxxx");
        assert_eq!(t("A text nobody translated"), "A text nobody translated");
        // The translation is found first and then filled, so it may put the values in its own order.
        assert_eq!(fill("{n} lines by {who}, only here", &[("n", &3), ("who", &"Anna")]), "Anna: 3 xxx");
        assert_eq!(set(t_.path(), "en"), None);
        assert_eq!((language(), t("A text only this test says")), ("en".to_string(), "A text only this test says".to_string()));
    }

    #[test]
    fn values_are_put_where_their_names_stand_and_nowhere_else() {
        assert_eq!(fill("Renamed {n} lines.", &[("n", &3)]), "Renamed 3 lines.");
        // A value that looks like a name is a value; a name nobody gave stays, to be seen and put right.
        assert_eq!(fill("{old} and {new}, {other}", &[("old", &"{new}"), ("new", &"Anna")]), "{new} and Anna, {other}");
        assert_eq!(fill("An open { brace", &[("n", &1)]), "An open { brace");
        assert_eq!(holes("{old} and {new} are one, {new}"), ["new", "old"].map(String::from).into());
        assert!(holes("None { here } or {} there").is_empty());
    }

    #[test]
    fn the_language_follows_the_system_unless_one_is_chosen() {
        let t_ = tempfile::tempdir().unwrap();
        let dir = t_.path();
        // Every Norwegian is Bokmål; what Elg has no words for is English.
        for (system, code) in [("nb_NO.UTF-8", "nb"), ("no_NO", "nb"), ("nn_NO", "nb"), ("nb", "nb"), ("en_GB.UTF-8", "en"), ("de_DE.UTF-8", "en"), ("C", "en"), ("", "en"), ("../../etc", "en")] {
            assert_eq!(choose(dir, "", system), code, "{system}");
            assert_eq!(choose(dir, "auto", system), code, "{system}");
        }
        // A chosen language wins over the system's, if there are words for it.
        assert_eq!(choose(dir, "nb", "en_GB.UTF-8"), "nb");
        assert_eq!(choose(dir, "en", "nb_NO.UTF-8"), "en");
        assert_eq!(choose(dir, "NO", "en_GB.UTF-8"), "nb");
        assert_eq!(choose(dir, "de", "nb_NO.UTF-8"), "en");
        // The user's own language counts like one the app came with.
        file(dir, "de", "{}");
        file(dir, "pt-br", "{}");
        assert_eq!(choose(dir, "de", "nb_NO.UTF-8"), "de");
        assert_eq!(choose(dir, "", "de_DE.UTF-8"), "de");
        assert_eq!(choose(dir, "", "pt_BR.UTF-8"), "pt-br");
        assert_eq!(choose(dir, "", "pt_PT.UTF-8"), "en");
    }

    #[test]
    fn the_system_says_its_language_in_one_of_three_places() {
        let said = |all: &[(&str, &str)]| system_from(|name| all.iter().find(|(n, _)| *n == name).map(|(_, v)| v.to_string()));
        assert_eq!(said(&[("LANG", "en_US.UTF-8"), ("LC_MESSAGES", "nb_NO.UTF-8")]), "nb_NO.UTF-8");
        assert_eq!(said(&[("LANG", "en_US.UTF-8"), ("LC_MESSAGES", "nb_NO.UTF-8"), ("LC_ALL", "sv_SE")]), "sv_SE");
        assert_eq!(said(&[("LANG", "nn_NO"), ("LC_ALL", "")]), "nn_NO");
        assert_eq!(said(&[]), "");
    }

    #[test]
    fn the_users_file_wins_and_a_wrong_file_changes_nothing() {
        let t_ = tempfile::tempdir().unwrap();
        let dir = t_.path();
        let own = words(dir, "nb").0;
        assert_eq!(own["Stop"], "Stopp", "Norwegian comes with the app");
        assert_eq!(words(dir, "en"), (Words::new(), None));
        // One text corrected, one added: the rest is as the app came.
        file(dir, "nb", r#"{"Stop": "Stans", "A text Elg never had": "En tekst Elg aldri hadde"}"#);
        let (mine, wrong) = words(dir, "nb");
        assert_eq!(wrong, None);
        assert_eq!((mine["Stop"].as_str(), mine["A text Elg never had"].as_str(), mine.len()), ("Stans", "En tekst Elg aldri hadde", own.len() + 1));
        // A mistake anywhere and nothing of the file is used: said in words that tell what would be right.
        for (text, says) in [
            ("not json", "words/nb.json isn't a list of texts and their translations in braces, so nothing in it is used."),
            ("[\"Stop\"]", "words/nb.json isn't a list of texts and their translations in braces, so nothing in it is used."),
            (r#"{"Stop": "Stans", "Start": 1}"#, "In words/nb.json, the translation of \"Start\" isn't a text, so nothing in the file is used."),
            (r#"{"Stop": "Stans", "Renamed {n} lines.": "Ga nytt navn til {m} linjer."}"#, "In words/nb.json, the translation of \"Renamed {n} lines.\" must have {n} in it, as the original does. Until it does, nothing in the file is used."),
            (r#"{"Stop": "Stans {now}"}"#, "In words/nb.json, the translation of \"Stop\" has {now} in it, which the original doesn't. Until that is gone, nothing in the file is used."),
        ] {
            file(dir, "nb", text);
            assert_eq!(words(dir, "nb"), (own.clone(), Some(says.to_string())), "{text}");
        }
    }

    #[test]
    fn the_languages_there_are_have_names() {
        let t_ = tempfile::tempdir().unwrap();
        let dir = t_.path();
        assert_eq!(available(dir), [("en", "English"), ("nb", "Norsk bokmål")].map(|(c, n)| (c.to_string(), n.to_string())));
        file(dir, "sv", r#"{"_language": "Svenska", "Stop": "Stopp"}"#);
        file(dir, "de", "{}");
        file(dir, "nb", r#"{"Stop": "Stans"}"#);
        file(dir, "not a code", "{}");
        std::fs::write(dir.join(DIR).join("notes.txt"), "").unwrap();
        assert_eq!(available(dir), [("en", "English"), ("nb", "Norsk bokmål"), ("de", "de"), ("sv", "Svenska")].map(|(c, n)| (c.to_string(), n.to_string())));
        // The name is not a text to say.
        assert!(!words(dir, "sv").0.contains_key(NAME));
    }

    #[test]
    fn what_the_app_comes_with_is_whole() {
        for (code, _, text) in BUILT_IN {
            let read = read(text).unwrap_or_else(|why| panic!("{code}: {why:?}"));
            assert!(read.values().all(|said| !said.trim().is_empty()), "{code} has a text translated to nothing");
        }
    }
}
