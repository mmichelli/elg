//! Words that were heard wrongly, and what they should be (spec promise 13d).
//!
//! The user puts a word right in a saved meeting: in what was said, and in what
//! Elg wrote in the note.  What the user typed, who spoke and the links are left
//! alone.  When the user says so the word is remembered, and put right in later
//! meetings as it is heard.  Only whole words count, and nothing is ever guessed.
use crate::meeting::{note_of, transcript_path};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

/// The words the user has put right, beside the app's other settings.
pub const FILE: &str = "heard.json";

/// Said when a word cannot stand in a note as it is.
pub const NOT_PLAIN: &str = "Plain words, at most 60 letters: no * [ ] | # ^ ` < > and no line breaks.";

/// Said while the notes of the meeting are being written.
pub const WAIT: &str = "The notes are being written. Try again when they are done.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Word { pub heard: String, pub right: String }

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Words { pub list: Vec<Word> }

impl Words {
    /// A file that cannot be read changes no words: a mistake in it must not cost what is said.
    pub fn load(data: &Path) -> Words {
        Words { list: fs::read(data.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    }
    pub fn save(&self, data: &Path) -> io::Result<()> {
        crate::write_atomic(&data.join(FILE), &serde_json::to_vec_pretty(&self.list).unwrap_or_default())
    }

    /// From now on `heard` is `right`.  Each word is there once, and what led to a word that
    /// was itself put right leads to the new one, so that one pass is enough.
    pub fn add(&mut self, heard: &str, right: &str) {
        let (heard, right) = (heard.trim(), right.trim());
        self.list.retain(|w| !same(&w.heard, heard));
        for w in &mut self.list { if same(&w.right, heard) { w.right = right.into() } }
        self.list.push(Word { heard: heard.into(), right: right.into() });
        self.list.retain(|w| w.heard != w.right);
    }

    /// Whether there was such a word to forget.
    pub fn forget(&mut self, heard: &str) -> bool {
        let before = self.list.len();
        self.list.retain(|w| !same(&w.heard, heard));
        self.list.len() < before
    }

    /// What was said, with the words the user has put right.
    pub fn put(&self, said: &str) -> String {
        // A longer name goes before a shorter one that is part of it.
        let mut words: Vec<&Word> = self.list.iter().collect();
        words.sort_by_key(|w| std::cmp::Reverse(w.heard.chars().count()));
        words.into_iter().fold(said.to_string(), |said, w| swap(&said, &w.heard, &w.right).0)
    }
}

/// Whether a word can stand in a note, and in the list, as it is.
pub fn plain(word: &str) -> bool { crate::meeting::plain_name(word) }

fn same(a: &str, b: &str) -> bool { a.trim().to_lowercase() == b.trim().to_lowercase() }

/// Where `word` ends when it stands at the start of `text`, in capitals or not, and is not
/// the first part of a longer word.  A space in it stands for any number of them.
fn stands(text: &str, word: &str) -> Option<usize> {
    let mut rest = text;
    for (i, part) in word.split_whitespace().enumerate() {
        if i > 0 {
            let next = rest.trim_start_matches([' ', '\u{a0}']);
            if next.len() == rest.len() { return None }
            rest = next;
        }
        for c in part.chars() {
            let first = rest.chars().next()?;
            if first != c && !first.to_lowercase().eq(c.to_lowercase()) { return None }
            rest = &rest[first.len_utf8()..];
        }
    }
    let end = text.len() - rest.len();
    (end > 0 && !rest.starts_with(char::is_alphanumeric)).then_some(end)
}

/// Whether what comes after `before` opens a sentence, a heading or an item.
fn opens(before: &str) -> bool { before.trim_end().chars().next_back().is_none_or(|c| ".?!:#-*]".contains(c)) }

/// The word with a capital first, unless it has capitals of its own: iPhone stays iPhone.
fn with_capital(word: &str) -> String {
    let mut letters = word.chars();
    match letters.next() {
        Some(first) if !word.contains(char::is_uppercase) => first.to_uppercase().chain(letters).collect(),
        _ => word.into(),
    }
}

/// The text with every whole `heard` in it made `right`, and how many there were.
/// Where the right word stands already, it is left alone.
pub fn swap(text: &str, heard: &str, right: &str) -> (String, usize) {
    let (heard, right) = (heard.trim(), right.trim());
    let (mut out, mut rest, mut n, mut inside) = (String::with_capacity(text.len()), text, 0, false);
    while let Some(c) = rest.chars().next() {
        let mut taken = c.len_utf8();
        if !inside {
            let there = stands(rest, right).filter(|&end| !same(heard, right) || rest[..end] == *right);
            if let Some(end) = there { taken = end }
            else if let Some(end) = stands(rest, heard) {
                if rest.starts_with(char::is_uppercase) && opens(&out) { out.push_str(&with_capital(right)) } else { out.push_str(right) }
                n += 1;
                rest = &rest[end..];
                inside = right.ends_with(char::is_alphanumeric);
                continue;
            }
        }
        out.push_str(&rest[..taken]);
        inside = rest[..taken].ends_with(char::is_alphanumeric);
        rest = &rest[taken..];
    }
    (out, n)
}

/// The same, leaving what is between `[[` and `]]` alone: a link has to lead where it did.
fn beside_links(mut text: &str, heard: &str, right: &str) -> (String, usize) {
    let (mut out, mut n) = (String::new(), 0);
    while !text.is_empty() {
        let open = text.find("[[").unwrap_or(text.len());
        let close = text[open..].find("]]").map_or(text.len(), |at| open + at + 2);
        let (put, times) = swap(&text[..open], heard, right);
        out.push_str(&put);
        out.push_str(&text[open..close]);
        n += times;
        text = &text[close..];
    }
    (out, n)
}

/// A line of the transcript: only what was said, not who said it, when, or the mark a link leads to.
fn said_line(line: &str, heard: &str, right: &str) -> (String, usize) {
    let start = line.trim_start_matches('~');
    let Some(at) = start.strip_prefix("**").and_then(|_| start.find("): ")).map(|at| line.len() - start.len() + at + 3) else { return (line.into(), 0) };
    let end = line.rfind(" ^t-").filter(|end| *end >= at).unwrap_or(line.len());
    let (put, n) = swap(&line[at..end], heard, right);
    (format!("{}{put}{}", &line[..at], &line[end..]), n)
}

/// A file of a meeting with the word put right where Elg wrote, and in how many places.
fn corrected(file: &str, heard: &str, right: &str) -> (String, usize) {
    let (text, lang) = crate::notelang::english(file);
    // Until the notes are written, what stands under "Notes" is what the user typed.
    let written = text.lines().any(|l| l.starts_with("_Written "));
    let (mut section, mut n) = ("", 0);
    let lines: Vec<String> = text.split('\n').map(|line| {
        if let Some(name) = line.strip_prefix("## ") { section = name.trim(); return line.to_string() }
        let (line, times) = match section {
            "Transcript" => said_line(line, heard, right),
            "Notes" if written && !line.starts_with("_Written ") => beside_links(line, heard, right),
            // Quoted from the transcript, with who said it at the end.
            "Summary" | "Decisions and action items" | "Questions" => match line.rfind(" (**") {
                Some(end) => { let (put, times) = beside_links(&line[..end], heard, right); (put + &line[end..], times) }
                None => (line.to_string(), 0),
            },
            // Put on the page with the key: what was said, with who said it after the mark.
            _ if crate::checklist::quoted(line).is_some() => match line.rfind(" \u{1F4AC} ") {
                Some(end) => { let (put, times) = beside_links(&line[..end], heard, right); (put + &line[end..], times) }
                None => (line.to_string(), 0),
            },
            _ => (line.to_string(), 0),
        };
        n += times;
        line
    }).collect();
    if n == 0 { return (file.into(), 0) }
    (crate::notelang::localised(&lines.join("\n"), lang), n)
}

/// The note of a meeting and its transcript, whichever of them `path` is.
fn files(path: &Path) -> [std::path::PathBuf; 2] {
    let note = note_of(path).unwrap_or_else(|| path.to_path_buf());
    [transcript_path(&note), note]
}

/// In how many places of a saved meeting the word would be put right.
pub fn times(path: &Path, heard: &str, right: &str) -> usize {
    files(path).iter().filter_map(|file| fs::read_to_string(file).ok()).map(|text| corrected(&text, heard, right).1).sum()
}

/// Put the word right in a saved meeting.  Each file is read and written in one step, so
/// what was changed in Obsidian meanwhile is kept.
pub fn put_right(path: &Path, heard: &str, right: &str) -> io::Result<usize> {
    let mut n = 0;
    for file in files(path) {
        let text = match fs::read_to_string(&file) { Err(e) if e.kind() == io::ErrorKind::NotFound => continue, text => text? };
        let (put, times) = corrected(&text, heard, right);
        if times > 0 { crate::write_atomic(&file, put.as_bytes())? }
        n += times;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn swapped(text: &str, heard: &str, right: &str) -> String { swap(text, heard, right).0 }

    #[test]
    fn only_the_whole_word_is_put_right_in_capitals_or_not() {
        assert_eq!(swap("Helgerod called. Ask helgerod, or HELGEROD's boss.", "Helgerod", "Helgevold"), ("Helgevold called. Ask Helgevold, or Helgevold's boss.".into(), 3));
        assert_eq!(swap("Northcap goes north, the northern way", "north", "Nord"), ("Northcap goes Nord, the northern way".into(), 1));
        // Letters beyond English: a word ends where the letters do.
        assert_eq!(swapped("Åse og Åsen", "åse", "Aase"), "Aase og Åsen");
        assert_eq!(swapped("Blåse, Ås.", "Ås", "Os"), "Blåse, Os.");
    }

    #[test]
    fn a_word_that_opens_a_sentence_keeps_its_capital() {
        assert_eq!(swapped("Tiers are mine. Tiers, or tiers?", "tiers", "levels"), "Levels are mine. Levels, or levels?");
        assert_eq!(swapped("### Tiers", "tiers", "årlige nivåer"), "### Årlige nivåer");
        assert_eq!(swapped("- [ ] Tiers", "tiers", "levels"), "- [ ] Levels");
        // In the middle of one it is a name heard wrongly; and a name is spelt as the user spells it.
        assert_eq!(swapped("We like Tiers", "tiers", "levels"), "We like levels");
        assert_eq!(swapped("I phone is out.", "i phone", "iPhone"), "iPhone is out.");
    }

    #[test]
    fn several_words_can_be_one_and_one_can_be_several() {
        assert_eq!(swapped("We met de  Vinco and de Vinco.", "de vinco", "Devinco"), "We met Devinco and Devinco.");
        assert_eq!(swapped("the Mustangs come first", "mustangs", "must-haves"), "the must-haves come first");
        // What is right already is not made right twice.
        assert_eq!(swap("XY Widget and the widget", "widget", "XY Widget"), ("XY Widget and the XY Widget".into(), 1));
        assert_eq!(swap("Devinco", "devinco", "Devinco"), ("Devinco".into(), 0));
        assert_eq!(swap("anything", "", "x").1, 0);
        assert_eq!(swap("a b", " ", "x").1, 0);
    }

    #[test]
    fn a_word_is_remembered_until_it_is_forgotten() {
        let t = tempfile::tempdir().unwrap();
        let mut words = Words::load(t.path());
        assert!(words.list.is_empty());
        words.add(" Helgerod ", "Helgevold");
        words.add("drinkwater", "Devinco");
        words.save(t.path()).unwrap();
        let mut words = Words::load(t.path());
        assert_eq!(words.put("helgerod is at Drinkwater"), "Helgevold is at Devinco");
        assert!(words.forget("Helgerod") && !words.forget("Helgerod"));
        assert_eq!(words.put("Helgerod is at Drinkwater"), "Helgerod is at Devinco");
    }

    #[test]
    fn the_last_word_on_it_wins() {
        let mut words = Words::default();
        words.add("Helgerod", "Helgevoll");
        words.add("HELGEROD", "Helgevold");
        assert_eq!(words.list.len(), 1);
        assert_eq!(words.put("Helgerod"), "Helgevold");
        // What the right word is, was wrong itself: both lead to the new one.
        words.add("Helgevold", "Helgevold AS");
        assert_eq!(words.put("Helgerod"), "Helgevold AS");
        assert_eq!(words.put("Helgevold AS"), "Helgevold AS");
        // Taken back: the two do not chase each other.
        let mut words = Words::default();
        words.add("Kari", "Cari");
        words.add("Cari", "Kari");
        assert_eq!((words.put("Kari"), words.put("Cari")), ("Kari".into(), "Kari".into()));
    }

    #[test]
    fn a_longer_name_goes_before_the_shorter_one_in_it() {
        let mut words = Words::default();
        words.add("eike", "Eik");
        words.add("christian eike", "Kristian Eikemo");
        assert_eq!(words.put("Christian Eike and Eike"), "Kristian Eikemo and Eik");
    }

    #[test]
    fn a_file_with_a_mistake_in_it_changes_no_words() {
        let t = tempfile::tempdir().unwrap();
        fs::write(t.path().join(FILE), "{ not json").unwrap();
        assert_eq!(Words::load(t.path()).put("Helgerod"), "Helgerod");
    }

    /// A meeting whose notes Elg wrote, with the same wrong word everywhere it can stand.
    fn meeting(dir: &Path, lang: &str) -> std::path::PathBuf {
        let note = dir.join("Meetings/2026-12-22 Helgerod.md");
        let said = transcript_path(&note);
        fs::create_dir_all(said.parent().unwrap()).unwrap();
        fs::write(&note, crate::notelang::localised("# Helgerod\n\n2026-12-22 · 3 min\n\nPeople: [[Helgerod]]\n\nTranscript: [[2026-12-22 Helgerod transcript]]\n\n## Notes\n\n_Written on this computer from your notes and the transcript._\n\n### Action items\n- [ ] Me: call Helgerod, see [[Helgerod]]\n\n## My notes\n\n- [ ] ring Helgerod 💬 [[2026-12-22 Helgerod transcript#^t-0001|Helgerod 00:01]]\n- Helgerod is what I typed (**me**)\n\n## Questions\n\n- Who calls Helgerod? (**Helgerod**, 00:01)\n  - I'll ask Helgerod. (**Kari**)\n", lang)).unwrap();
        fs::write(&said, crate::notelang::localised("# Helgerod – transcript\n\nNotes: [[2026-12-22 Helgerod]]\n\n## Transcript\n\n**Helgerod** (00:01): Who calls Helgerod? ^t-0001\n\n~~**Kari** (00:05, no): Not Helgerod.~~\n\n", lang)).unwrap();
        note
    }

    #[test]
    fn it_is_put_right_where_elg_wrote_and_nowhere_else() {
        for lang in ["en", "nb"] {
            let t = tempfile::tempdir().unwrap();
            let note = meeting(t.path(), lang);
            let before = (fs::read_to_string(&note).unwrap(), fs::read_to_string(transcript_path(&note)).unwrap());
            assert_eq!(times(&note, "helgerod", "Helgevold"), 5, "{lang}");
            assert_eq!((fs::read_to_string(&note).unwrap(), fs::read_to_string(transcript_path(&note)).unwrap()), before, "counting changes nothing");
            assert_eq!(put_right(&note, "helgerod", "Helgevold").unwrap(), 5);
            let (now, said) = (fs::read_to_string(&note).unwrap(), fs::read_to_string(transcript_path(&note)).unwrap());
            for kept in ["# Helgerod\n", ": [[Helgerod]]\n", "[[2026-12-22 Helgerod transcript]]", "ring Helgerod 💬 [[2026-12-22 Helgerod transcript#^t-0001|Helgerod 00:01]]", "- Helgerod is what I typed (**me**)", "(**Helgerod**, 00:01)"] { assert!(now.contains(kept), "{kept} in {now}") }
            for right in ["call Helgevold, see [[Helgerod]]", "Who calls Helgevold?", "I'll ask Helgevold."] { assert!(now.contains(right), "{right} in {now}") }
            assert!(said.contains("**Helgerod** (00:01): Who calls Helgevold? ^t-0001") && said.contains("~~**Kari** (00:05, no): Not Helgevold.~~") && said.contains("[[2026-12-22 Helgerod]]"), "{said}");
            assert_eq!(put_right(&note, "helgerod", "Helgevold").unwrap(), 0, "nothing is left to put right");
        }
    }

    #[test]
    fn a_quote_on_the_page_is_put_right_too_but_not_what_the_user_wrote_or_who_said_it() {
        let quote = "- [ ] ask swiftner?\n  > Then swiftner signs. \u{1F4AC} [[Sync transcript#^t-0200|Swiftner 02:00]]\n> swiftner, I wrote\n";
        let right = "- [ ] ask swiftner?\n  > Then Swiftnor signs. \u{1F4AC} [[Sync transcript#^t-0200|Swiftner 02:00]]\n> swiftner, I wrote\n";
        for before in ["# Sync\n\n## Notes\n\n", "# Sync\n\n## Notes\n\n_Written by a model_\n\n## My notes\n\n"] {
            assert_eq!(corrected(&format!("{before}{quote}"), "swiftner", "Swiftnor"), (format!("{before}{right}"), 1), "{before}");
        }
    }

    #[test]
    fn before_elg_has_written_the_notes_they_are_the_users() {
        let t = tempfile::tempdir().unwrap();
        let note = meeting(t.path(), "en");
        fs::write(&note, "# M\n\n2026-12-22\n\n## Notes\n\n- Helgerod\n## Summary\nHelgerod, my own heading\n\n## Decisions and action items\n\n- Action: call Helgerod (**Me**, 00:01)\n").unwrap();
        put_right(&note, "Helgerod", "Helgevold").unwrap();
        assert_eq!(fs::read_to_string(&note).unwrap(), "# M\n\n2026-12-22\n\n## Notes\n\n- Helgerod\n## Summary\nHelgerod, my own heading\n\n## Decisions and action items\n\n- Action: call Helgevold (**Me**, 00:01)\n");
    }

    #[test]
    fn the_transcript_itself_can_be_the_page_on_screen() {
        let t = tempfile::tempdir().unwrap();
        let note = meeting(t.path(), "en");
        assert_eq!(put_right(&transcript_path(&note), "Helgerod", "Helgevold").unwrap(), 5);
    }
}
