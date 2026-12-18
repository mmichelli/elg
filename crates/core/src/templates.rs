//! The user's templates: notes in the vault's `Templates` folder that say how
//! a kind of meeting should be summed up.  The note's title is the template's
//! name, its text the instructions, in the user's own words.  Only read.
use std::path::Path;

/// The folder's name in the vault.
pub const TEMPLATES_DIR: &str = "Templates";

/// One template: what it is called and what it asks for.
#[derive(Debug, Clone, PartialEq)]
pub struct Template { pub name: String, pub text: String }

/// The templates in the vault, by name.  Notes directly in the folder; one
/// with nothing written in it is not a template.
pub fn load(vault: &Path) -> Vec<Template> {
    let mut all: Vec<Template> = std::fs::read_dir(vault.join(TEMPLATES_DIR)).into_iter().flatten().flatten().filter_map(|entry| {
        let file = entry.file_name().to_string_lossy().to_string();
        let name = file.strip_suffix(".md").filter(|_| !file.starts_with('.'))?;
        let text = body(&std::fs::read_to_string(entry.path()).ok()?).trim().to_string();
        (!text.is_empty()).then(|| Template { name: name.to_string(), text })
    }).collect();
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all
}

/// A note without the properties Obsidian keeps at its top.
fn body(note: &str) -> &str {
    let Some(rest) = note.strip_prefix("---\n") else { return note };
    rest.split_once("\n---\n").map_or(note, |(_, after)| after)
}

/// The words of a title or a name, in small letters.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

/// The template a meeting with this title gets: the one whose name stands in
/// the title, as whole words in order.  The longest name when several do.
pub fn for_title<'a>(all: &'a [Template], title: &str) -> Option<&'a Template> {
    let title = words(title);
    all.iter()
        .map(|t| (words(&t.name), t))
        .filter(|(name, _)| !name.is_empty() && title.windows(name.len()).any(|part| part == &name[..]))
        .max_by_key(|(name, _)| name.len())
        .map(|(_, t)| t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vault_with(notes: &[(&str, &str)]) -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join(TEMPLATES_DIR)).unwrap();
        for (file, text) in notes { std::fs::write(t.path().join(TEMPLATES_DIR).join(file), text).unwrap() }
        t
    }

    #[test]
    fn each_note_in_the_folder_is_a_template_named_by_its_title() {
        let t = vault_with(&[
            ("One-to-one.md", "---\ntags: [template]\n---\n\nStart with how they are doing.\n"),
            ("Customer call.md", "What they asked for, then what we promised.\n"),
            ("Empty.md", "  \n"),
            ("picture.png", "not a note"),
            (".hidden.md", "not shown in the vault either"),
        ]);
        std::fs::create_dir_all(t.path().join(TEMPLATES_DIR).join("Old")).unwrap();
        std::fs::write(t.path().join(TEMPLATES_DIR).join("Old/Retro.md"), "Not looked for in folders below.").unwrap();
        assert_eq!(load(t.path()), [
            Template { name: "Customer call".into(), text: "What they asked for, then what we promised.".into() },
            Template { name: "One-to-one".into(), text: "Start with how they are doing.".into() },
        ]);
        // No folder: no templates, and nothing is made.
        let bare = tempfile::tempdir().unwrap();
        assert!(load(bare.path()).is_empty() && !bare.path().join(TEMPLATES_DIR).exists());
    }

    #[test]
    fn a_meeting_gets_the_template_named_in_its_title() {
        let all = [("Call", "short"), ("Customer call", "longer"), ("One-to-one", "1:1")].map(|(name, text)| Template { name: name.into(), text: text.into() });
        let got = |title: &str| for_title(&all, title).map(|t| t.name.as_str());
        assert_eq!(got("One to one with Lena"), Some("One-to-one"));
        assert_eq!(got("ONE-TO-ONE: Tomas"), Some("One-to-one"));
        // The longer name wins when two fit.
        assert_eq!(got("Customer call, Nordlys"), Some("Customer call"));
        assert_eq!(got("Call with the bank"), Some("Call"));
        // Whole words, in order: "recall" is not a call, and "one" alone is not a one-to-one.
        assert_eq!(got("Product recall"), None);
        assert_eq!(got("One more thing"), None);
        assert_eq!(got(""), None);
    }
}
