//! How the app looks, in one small file the user, or their assistant, can
//! change: the size of the text, how open it is set, how wide, in which
//! face and colour.  The app follows the file while it runs.
//!
//! Every value has a range inside which the app still reads well, and a
//! file that asks for anything else changes nothing: the look is never
//! left half changed, and never unreadable.

use crate::words::{fill, t};
use serde_json::{json, Map, Value};
use std::path::Path;

pub const FILE: &str = "look.json";

#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// The size of the text that is read and written, in pixels.
    pub text: f64,
    /// How far apart its lines are, as a multiple of the size.
    pub line: f64,
    /// How much larger each heading is than the one below it.
    pub scale: f64,
    /// How wide the text is set, in pixels.
    pub column: f64,
    /// The typeface, by its name on this computer; empty for the system's own.
    pub font: String,
    /// The colour of buttons, links and marks, as #rrggbb; empty for the app's own.
    pub accent: String,
    /// Whether buttons show their keys beside their names.
    pub keys: bool,
    /// Whether tips are given.
    pub tips: bool,
    /// The language the app speaks, by its code; empty to follow the computer's.
    pub language: String,
}

impl Default for Look {
    fn default() -> Look { Look { text: 17.0, line: 1.5, scale: 1.2, column: 640.0, font: String::new(), accent: String::new(), keys: true, tips: true, language: String::new() } }
}

/// What can be set: its name, what it is, and for a number the least and the most.
pub const FIELDS: &[(&str, &str, Option<(f64, f64)>)] = &[
    ("text", "Size of the text you read and write, in pixels", Some((13.0, 26.0))),
    ("line", "Line height, as a multiple of the text size", Some((1.2, 2.0))),
    ("scale", "How much larger each heading is than the one below it", Some((1.1, 1.5))),
    ("column", "Width the text is set in, in pixels", Some((420.0, 1100.0))),
    ("font", "Typeface, by its name on this computer; empty for the system's own", None),
    ("accent", "Colour of buttons, links and marks, as #rrggbb; empty for Elg's own", None),
    ("keys", "Whether buttons show their keys beside their names", None),
    ("tips", "Whether Elg gives tips", None),
    ("language", "Language Elg speaks, by its code, such as \"nb\" or \"en\"; empty to follow the computer's", None),
];

impl Look {
    pub fn to_json(&self) -> Value {
        json!({"text": self.text, "line": self.line, "scale": self.scale, "column": self.column, "font": self.font, "accent": self.accent, "keys": self.keys, "tips": self.tips, "language": self.language})
    }

    /// This look with `changes` made to it, or what is wrong with them, in
    /// plain words.  All of them are made or none.
    pub fn with(&self, changes: &Map<String, Value>) -> Result<Look, String> {
        let mut look = self.clone();
        for (name, value) in changes {
            let Some((_, _, range)) = FIELDS.iter().find(|(n, ..)| n == name) else {
                let names: Vec<&str> = FIELDS.iter().map(|(n, ..)| *n).collect();
                return Err(fill("There is no \"{name}\" in the look. What can be set: {names}.", &[("name", name), ("names", &names.join(", "))]));
            };
            if let Some((least, most)) = range {
                let Some(n) = value.as_f64().filter(|n| n.is_finite()) else { return Err(fill("\"{name}\" is a number from {least} to {most}.", &[("name", name), ("least", least), ("most", most)])) };
                if n < *least || n > *most { return Err(fill("\"{name}\" can be from {least} to {most}; {n} would be hard to read.", &[("name", name), ("least", least), ("most", most), ("n", &n)])) }
                match name.as_str() { "text" => look.text = n, "line" => look.line = n, "scale" => look.scale = n, _ => look.column = n }
                continue;
            }
            match name.as_str() {
                "keys" | "tips" => {
                    let Some(on) = value.as_bool() else { return Err(fill("\"{name}\" is true or false.", &[("name", name)])) };
                    if name == "keys" { look.keys = on } else { look.tips = on }
                }
                "font" => {
                    let Some(font) = value.as_str().map(str::trim) else { return Err(t("\"font\" is the name of a typeface, such as \"Inter\"; empty for the system's own.")) };
                    // A name, and nothing that could be read as more style than a name.
                    if font.chars().count() > 60 || !font.chars().all(|c| c.is_alphanumeric() || " -_.".contains(c)) { return Err(t("\"font\" is the plain name of a typeface: letters, figures, spaces, and hyphens.")) }
                    look.font = font.to_string();
                }
                "language" => {
                    // A code and nothing else: it is the name of a file too.
                    let code = value.as_str().map(|code| code.trim().to_lowercase()).filter(|code| code.is_empty() || crate::words::is_code(code));
                    let Some(code) = code else { return Err(t("\"language\" is the code of a language, such as \"nb\" or \"en\"; empty to follow the computer.")) };
                    look.language = if code == "auto" { String::new() } else { code };
                }
                _ => {
                    let Some(colour) = value.as_str().map(str::trim) else { return Err(t("\"accent\" is a colour such as \"#2E5CAB\"; empty for Elg's own.")) };
                    let hex = colour.strip_prefix('#').unwrap_or("-");
                    if !colour.is_empty() && !(hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit())) { return Err(t("\"accent\" is a colour as #rrggbb, such as \"#2E5CAB\"; empty for Elg's own.")) }
                    look.accent = colour.to_lowercase();
                }
            }
        }
        Ok(look)
    }

    /// The look in the file, and what is wrong with the file if anything is:
    /// then it is the look the app comes with.  No file is no complaint.
    pub fn load(dir: &Path) -> (Look, Option<String>) {
        let Ok(text) = std::fs::read_to_string(dir.join(FILE)) else { return (Look::default(), None) };
        let changes = match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(changes)) => changes,
            _ => return (Look::default(), Some(fill("{file} isn't a list of settings in braces, so the look is Elg's own.", &[("file", &FILE)]))),
        };
        match Look::default().with(&changes) {
            Ok(look) => (look, None),
            Err(why) => (Look::default(), Some(fill("{why} Until {file} is put right, the look is Elg's own.", &[("why", &why), ("file", &FILE)]))),
        }
    }

    /// Write the look down: only what differs from the app's own, so that a
    /// later version's better defaults reach those who never changed them.
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        let (mine, own) = (self.to_json(), Look::default().to_json());
        let changed: Map<String, Value> = mine.as_object().into_iter().flatten().filter(|(k, v)| own[k.as_str()] != **v).map(|(k, v)| (k.clone(), v.clone())).collect();
        std::fs::create_dir_all(dir)?;
        crate::write_atomic(&dir.join(FILE), (serde_json::to_string_pretty(&Value::Object(changed))? + "\n").as_bytes())
    }

    /// The three heading sizes, from the smallest, as multiples of the text.
    pub fn headings(&self) -> [f64; 3] { [self.scale, self.scale.powi(2), self.scale.powi(3)] }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changes(v: Value) -> Map<String, Value> { v.as_object().unwrap().clone() }

    #[test]
    fn a_look_is_changed_whole_or_not_at_all() {
        let own = Look::default();
        let look = own.with(&changes(json!({"text": 19, "column": 560, "accent": "#AA3355", "font": " Atkinson Hyperlegible ", "tips": false}))).unwrap();
        assert_eq!((look.text, look.column, look.accent.as_str(), look.font.as_str(), look.tips, look.line), (19.0, 560.0, "#aa3355", "Atkinson Hyperlegible", false, 1.5));
        assert_eq!(look.headings().map(|h| (h * 1000.0).round() / 1000.0), [1.2, 1.44, 1.728]);
        // One thing wrong and nothing is changed: said in words that tell what would be right.
        for (wrong, says) in [
            (json!({"text": 19, "line": 5}), "\"line\" can be from 1.2 to 2; 5 would be hard to read."),
            (json!({"text": "big"}), "\"text\" is a number from 13 to 26."),
            (json!({"colour": "#fff"}), "There is no \"colour\" in the look. What can be set: text, line, scale, column, font, accent, keys, tips, language."),
            (json!({"accent": "red"}), "\"accent\" is a colour as #rrggbb, such as \"#2E5CAB\"; empty for Elg's own."),
            (json!({"font": "Inter; } * { color: red"}), "\"font\" is the plain name of a typeface: letters, figures, spaces, and hyphens."),
            (json!({"keys": "no"}), "\"keys\" is true or false."),
        ] {
            assert_eq!(own.with(&changes(wrong)).unwrap_err(), says);
        }
        // Back to the app's own, one value at a time.
        assert_eq!(look.with(&changes(json!({"accent": "", "font": ""}))).unwrap().accent, "");
    }

    #[test]
    fn the_language_is_a_code_or_left_to_the_system() {
        let own = Look::default();
        assert_eq!(own.language, "", "the system's, until one is chosen");
        for (given, kept) in [("nb", "nb"), (" EN ", "en"), ("pt-BR", "pt-br"), ("auto", ""), ("", "")] {
            assert_eq!(own.with(&changes(json!({"language": given}))).unwrap().language, kept, "{given}");
        }
        for wrong in [json!("n"), json!("norwegian"), json!("../nb"), json!("n8"), json!(47)] {
            assert_eq!(own.with(&changes(json!({"language": wrong}))).unwrap_err(), "\"language\" is the code of a language, such as \"nb\" or \"en\"; empty to follow the computer.", "{wrong}");
        }
        // It is kept in the file like the rest, and only when one was chosen.
        let t = tempfile::tempdir().unwrap();
        Look { language: "nb".into(), ..Look::default() }.save(t.path()).unwrap();
        assert_eq!(std::fs::read_to_string(t.path().join(FILE)).unwrap().trim(), "{\n  \"language\": \"nb\"\n}");
        assert_eq!(Look::load(t.path()).0.language, "nb");
    }

    #[test]
    fn the_file_holds_what_was_changed_and_a_wrong_file_changes_nothing() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(Look::load(t.path()), (Look::default(), None));
        let look = Look { text: 20.0, tips: false, ..Look::default() };
        look.save(t.path()).unwrap();
        let written: Value = serde_json::from_str(&std::fs::read_to_string(t.path().join(FILE)).unwrap()).unwrap();
        assert_eq!(written, json!({"text": 20.0, "tips": false}));
        assert_eq!(Look::load(t.path()), (look, None));
        std::fs::write(t.path().join(FILE), "{\"text\": 99}").unwrap();
        let (look, why) = Look::load(t.path());
        assert_eq!(look, Look::default());
        assert_eq!(why.unwrap(), "\"text\" can be from 13 to 26; 99 would be hard to read. Until look.json is put right, the look is Elg's own.");
        std::fs::write(t.path().join(FILE), "not json").unwrap();
        assert_eq!(Look::load(t.path()).1.unwrap(), "look.json isn't a list of settings in braces, so the look is Elg's own.");
    }
}
