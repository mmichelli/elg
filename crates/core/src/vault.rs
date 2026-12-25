//! A local index of the Obsidian vault.  Lookups read only this index, so a
//! key press waits for nothing (promise 4).  The vault itself is never
//! written to here (promise 3).
use crate::meeting::{note_of, MEETINGS_DIR};
use crate::questions::{self, Entry};
use chrono::NaiveDate;
use std::{collections::{HashMap, HashSet}, fs, path::{Path, PathBuf}, sync::Arc, time::SystemTime};

/// `front` is how many of the lines are the note's front matter: its own words start after them.
struct Doc { path: PathBuf, title: String, folder: String, modified: SystemTime, size: u64, lines: Vec<String>, front: usize }

#[derive(Default)]
pub struct VaultIndex {
    root: PathBuf,
    docs: Vec<Arc<Doc>>,
    /// The notes each word is in, by their place in `docs`.
    words: HashMap<String, Vec<u32>>,
    /// The folder of questions and answers, and what is in it.
    questions_dir: PathBuf,
    questions: Vec<Entry>,
}

/// So many letters of a line are kept: a note that is one line of five million is still one hit.
const LINE: usize = 400;

/// So many questions at most, so that they never push every note out of a list.
const MOST_QUESTIONS: usize = 5;

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub path: PathBuf,
    pub title: String,
    /// Folder inside the vault, "" for the top level.
    pub folder: String,
    /// The line of the note that best matches the question.
    pub excerpt: String,
    /// What to write between `[[` and `]]` to link to it.
    pub link: String,
    /// When `path` is what was said in a meeting: the note of that meeting.
    pub note: Option<PathBuf>,
}

impl Hit {
    /// The name it is listed by, and what stands beside that: a meeting has its day there, as on
    /// the home screen, and any other note its folder.
    pub fn listed(&self, today: NaiveDate) -> (String, String) {
        day_and_name(&self.folder, &self.title).map_or_else(|| (self.title.clone(), self.folder.clone()), |(day, name)| (name.into(), crate::calendar::day_said(day, today)))
    }
}

/// The day a meeting's name begins with, and the rest of it: "2026-12-16", "Pricing sync".
fn day_and_name<'a>(folder: &str, title: &'a str) -> Option<(&'a str, &'a str)> {
    title.split_once(' ').filter(|(day, _)| folder == MEETINGS_DIR && day.parse::<NaiveDate>().is_ok())
}

/// When a note is from: the day in a meeting's name, or when the file was last changed.
fn when(doc: &Doc) -> SystemTime {
    let day = doc.title.get(..10).filter(|_| doc.folder.starts_with(MEETINGS_DIR)).and_then(|d| d.parse::<NaiveDate>().ok());
    day.and_then(|d| d.and_hms_opt(12, 0, 0)?.and_utc().timestamp().try_into().ok()).map_or(doc.modified, |s| SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(s))
}

fn tokens(s: &str) -> impl Iterator<Item = String> + '_ {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 1).map(|w| w.to_lowercase())
}

/// Whether what was typed has a word to look for yet: one letter is none.
pub fn asks(query: &str) -> bool { tokens(query).next().is_some() }

pub(crate) fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let hidden = p.file_name().and_then(|n| n.to_str()).is_none_or(|n| n.starts_with('.'));
        if hidden { continue }
        // A link to a folder is not followed: it may lead back here, or out of the vault.  And only
        // a file is read: a pipe with a note's name would be waited on for ever.
        let linked = e.file_type().is_ok_and(|t| t.is_symlink());
        if p.is_dir() { if !linked { walk(&p, out) } } else if p.is_file() && p.extension().is_some_and(|x| x == "md") { out.push(p) }
    }
}

/// What a note is listed as: a meeting by its day and its own heading, any other note by its file's name.
fn listed(doc: &Doc) -> String {
    day_and_name(&doc.folder, &doc.title).map_or_else(|| doc.title.clone(), |(day, named)| format!("{day} {}", crate::meeting::listed_title(named, doc.lines.first().map_or("", String::as_str))))
}

/// The folder a note is in, as shown: "Products / Pricing", or "" at the top.
fn folder_of(path: &Path, root: &Path) -> String {
    path.parent().and_then(|p| p.strip_prefix(root).ok())
        .map(|p| p.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join(" / ")).unwrap_or_default()
}

/// Whether a line says nothing but where something else is: "Transcript: [[Pricing transcript]]".
fn only_a_link(line: &str) -> bool { line.ends_with("]]") && line.split_once("[[").is_some_and(|(before, _)| before.split_whitespace().count() <= 1) }

/// Whether a line is a remark of Elg's on a meeting: its day and length, or one in italics,
/// "_Written by Elg._" for instance.
fn remark(line: &str) -> bool {
    let day = line.get(..10).is_some_and(|day| day.parse::<NaiveDate>().is_ok()) && (line.len() == 10 || line[10..].starts_with(" · "));
    day || line.len() > 2 && line.starts_with('_') && line.ends_with('_')
}

/// The first line of a note that says something itself, or the first there is.
fn first_of(doc: &Doc) -> String {
    let own = |l: &&String| !l.starts_with('#') && !only_a_link(l) && !remark(l);
    doc.lines.iter().skip(doc.front).find(own).or(doc.lines.get(doc.front)).or(doc.lines.first()).cloned().unwrap_or_default()
}

/// How many of the words are in `text`; the last may be unfinished.
fn matches(words: &[String], text: &str) -> usize {
    let there: HashSet<String> = tokens(text).collect();
    words.iter().enumerate().filter(|(i, w)| there.contains(*w) || (i + 1 == words.len() && there.iter().any(|t| t.starts_with(w.as_str())))).count()
}

impl VaultIndex {
    /// Read every Markdown note under `root`, and the questions and answers in `questions_dir`.
    pub fn build(root: &Path, questions_dir: &Path) -> Self { Self::default().again(root, questions_dir) }

    /// The folder as it is now, where this is how it was: only a note that is new or changed is read.
    pub fn again(&self, root: &Path, questions_dir: &Path) -> Self {
        let was: HashMap<&Path, usize> = if root == self.root { self.docs.iter().enumerate().map(|(id, d)| (d.path.as_path(), id)).collect() } else { HashMap::new() };
        // Where each note known before is now, if it is as it was.
        let mut moved: Vec<Option<u32>> = vec![None; self.docs.len()];
        let mut ix = VaultIndex { root: root.into(), questions_dir: questions_dir.into(), questions: questions::folder(questions_dir), ..Default::default() };
        let mut files = vec![];
        walk(root, &mut files);
        files.sort();
        for path in files {
            let id = ix.docs.len() as u32;
            // Looked at before it is read: what is written meanwhile is then a change.
            let (modified, size) = fs::metadata(&path).map(|m| (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len())).unwrap_or((SystemTime::UNIX_EPOCH, 0));
            if let Some(&known) = was.get(path.as_path()) {
                let doc = &self.docs[known];
                if (doc.modified, doc.size) == (modified, size) {
                    moved[known] = Some(id);
                    ix.docs.push(doc.clone());
                    continue;
                }
            }
            // A note that cannot be read, or is not all text, is still a note that is there: it is
            // listed with what could be read of it, so that the index and the folder agree.
            let text = fs::read(&path).map(|bytes| String::from_utf8_lossy(&bytes).replace('\0', " ")).unwrap_or_default();
            let title = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
            let folder = folder_of(&path, root);
            // A line is kept as far as anybody would read of it in a list of hits.
            let lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && *l != "---").map(|l| l.chars().take(LINE).collect()).collect();
            for word in tokens(&title).chain(tokens(&text)) {
                let ids = ix.words.entry(word).or_default();
                if ids.last() != Some(&id) { ids.push(id) }
            }
            ix.docs.push(Arc::new(Doc { path, title, folder, modified, size, lines, front: front_matter(&text) }));
        }
        for (word, ids) in &self.words {
            let mut still = ids.iter().filter_map(|&id| moved[id as usize]).peekable();
            if still.peek().is_some() { ix.words.entry(word.clone()).or_default().extend(still) }
        }
        for ids in ix.words.values_mut() { ids.shrink_to_fit() }
        ix
    }

    /// True if any note was added, removed or changed since the index was built.
    pub fn is_stale(&self) -> bool {
        let mut files = vec![];
        walk(&self.root, &mut files);
        files.len() != self.docs.len() || self.docs.iter().any(|d|
            fs::metadata(&d.path).and_then(|m| Ok((m.modified()?, m.len()))).map_or(true, |now| now != (d.modified, d.size)))
    }

    pub fn len(&self) -> usize { self.docs.len() }
    pub fn is_empty(&self) -> bool { self.docs.is_empty() }

    /// The questions in the folder, with their answers.
    pub fn questions(&self) -> &[Entry] { &self.questions }
    /// The questions in the folder that have no answer yet.
    pub fn open_questions(&self) -> impl Iterator<Item = &Entry> { self.questions.iter().filter(|e| !e.answered()) }

    /// Questions with every word of the query in them or their answer, the ones that ask it first.
    fn search_questions(&self, q: &[String]) -> Vec<Hit> {
        let mut found: Vec<(usize, &Entry)> = self.questions.iter().filter_map(|e| {
            let asked = e.questions.iter().map(|w| matches(q, w)).max().unwrap_or(0);
            let all = format!("{} {}", e.questions.join(" "), e.answer);
            (matches(q, &all) == q.len()).then_some((asked, e))
        }).collect();
        // Among equals, the one that asks it in the wording shown comes first.
        found.sort_by_key(|(asked, e)| std::cmp::Reverse((*asked, matches(q, &e.questions[0]))));
        found.into_iter().take(MOST_QUESTIONS).map(|(_, e)| Hit {
            path: e.path.clone(), title: e.questions[0].clone(), folder: folder_of(&e.path, &self.root),
            excerpt: e.answer.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("No answer yet").to_string(),
            link: e.link.clone(), note: None,
        }).collect()
    }

    /// What the vault has about `query`: questions and answers first, then
    /// notes, best first.  The last word may be unfinished.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Hit> {
        let q: Vec<String> = tokens(query).collect();
        if q.is_empty() { return vec![] }
        let mut hits = self.search_questions(&q);
        let mut score: HashMap<usize, f32> = HashMap::new();
        for (i, w) in q.iter().enumerate() {
            let last = i + 1 == q.len();
            let mut seen = HashSet::new();
            for (word, ids) in &self.words {
                if word == w || (last && word.starts_with(w.as_str())) {
                    for id in ids { if seen.insert(*id) { *score.entry(*id as usize).or_default() += 1.0 } }
                }
            }
        }
        let typed = query.trim().to_lowercase();
        let mut ranked: Vec<(bool, f32, usize, String)> = score.into_iter().filter(|(id, s)| *s >= q.len() as f32 && !self.docs[*id].path.starts_with(&self.questions_dir)).map(|(id, s)| {
            let title = listed(&self.docs[id]);
            let t = title.to_lowercase();
            let bonus = q.iter().filter(|w| t.contains(w.as_str())).count() as f32;
            // The note whose title was typed in full, with or without its day, is the one that was meant.
            let exact = t.strip_suffix(typed.as_str()).is_some_and(|day| day.is_empty() || day.trim_end().parse::<NaiveDate>().is_ok());
            (exact, s + 2.0 * bonus, id, title)
        }).collect();
        ranked.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)).then(when(&self.docs[b.2]).cmp(&when(&self.docs[a.2]))));
        hits.extend(ranked.into_iter().map(|(_, _, id, title)| {
            let d = &self.docs[id];
            // The words the title does not have are what is looked for inside the note.
            let named = title.to_lowercase();
            let found = |l: &str| {
                let low = l.to_lowercase();
                let has = |w: &&String| low.contains(w.as_str());
                (q.iter().filter(|w| has(w) && !named.contains(w.as_str())).count(), q.iter().filter(has).count())
            };
            let best = d.lines.iter().filter(|l| !l.starts_with('#') && !only_a_link(l)).map(|l| (found(l), l)).filter(|(has, _)| *has != (0, 0))
                .max_by_key(|(has, l)| (*has, std::cmp::Reverse(l.len()))).map(|(_, l)| l.clone());
            let excerpt = best.unwrap_or_else(|| first_of(d));
            Hit { path: d.path.clone(), title, folder: d.folder.clone(), excerpt, link: d.title.clone(), note: None }
        }));
        hits.truncate(limit);
        hits
    }

    /// The same for somebody who looks something up: a meeting is there once, by its note, or by
    /// its transcript when it was only said.  Until there is a word to look for, the newest notes.
    pub fn look_up(&self, query: &str, limit: usize) -> Vec<Hit> {
        if !asks(query) { return self.notes("", limit) }
        let mut found: Vec<Hit> = vec![];
        // Where in the list each meeting is.
        let mut meetings: HashMap<PathBuf, usize> = HashMap::new();
        for mut hit in self.search(query, usize::MAX) {
            if let Some(note) = note_of(&hit.path).filter(|note| note.exists()) {
                // The notes are kept in the order of their paths.
                hit.title = self.docs.binary_search_by(|d| d.path.as_path().cmp(&note)).map_or_else(|_| note.file_stem().unwrap_or_default().to_string_lossy().into_owned(), |at| listed(&self.docs[at]));
                hit.folder = MEETINGS_DIR.into();
                hit.note = Some(note);
            }
            if hit.folder == MEETINGS_DIR {
                let meeting = hit.note.as_ref().unwrap_or(&hit.path).clone();
                if let Some(at) = meetings.get(&meeting) {
                    if hit.note.is_none() { found[*at] = hit }
                    continue
                }
                meetings.insert(meeting, found.len());
            }
            found.push(hit);
        }
        found.truncate(limit);
        found
    }

    /// Every note, the newest first; `filter` narrows by title.  What was said is no note.
    pub fn notes(&self, filter: &str, limit: usize) -> Vec<Hit> {
        let f = filter.to_lowercase();
        let mut v: Vec<(&Arc<Doc>, String)> = self.docs.iter().filter(|d| note_of(&d.path).is_none()).map(|d| (d, listed(d)))
            .filter(|(d, title)| title.to_lowercase().contains(&f) || d.title.to_lowercase().contains(&f)).collect();
        v.sort_by_key(|(d, _)| std::cmp::Reverse((when(d), d.modified)));
        v.into_iter().take(limit).map(|(d, title)| Hit { path: d.path.clone(), title, folder: d.folder.clone(),
            excerpt: first_of(d), link: d.title.clone(), note: None }).collect()
    }
}

/// How many lines with something on them a note's front matter has: what stands between `---` and
/// `---` at its top.  None where the top is not closed.
fn front_matter(text: &str) -> usize {
    let mut lines = text.strip_prefix('\u{feff}').unwrap_or(text).lines().map(str::trim);
    if lines.next() != Some("---") { return 0 }
    let mut front = 0;
    for line in lines {
        if line == "---" { return front }
        if !line.is_empty() { front += 1 }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_letter_is_not_yet_a_word_to_look_for() {
        for typed in ["", " ", "b", "a b", "-"] { assert!(!asks(typed), "{typed:?}") }
        for typed in ["bo", "b nordvik", "12"] { assert!(asks(typed), "{typed:?}") }
    }

    #[test]
    fn a_note_to_start_from_shows_its_first_line_of_words_and_never_its_front_matter() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("Pricing.md"), "---\nquestion: [What does it cost?, What is the price?]\n\ntags: sales\n---\n\nThe Team plan is 49 a month.\n").unwrap();
        std::fs::write(t.path().join("Plain.md"), "A note that starts with its words.\n\n---\n\nAnd has a rule in it.\n").unwrap();
        std::fs::write(t.path().join("Open.md"), "---\nonly a rule at the top\n").unwrap();
        let ix = VaultIndex::build(t.path(), &t.path().join("Q&A"));
        let first = |name: &str| ix.notes(name, 10)[0].excerpt.clone();
        assert_eq!(first("pricing"), "The Team plan is 49 a month.");
        assert_eq!(first("plain"), "A note that starts with its words.");
        assert_eq!(first("open"), "only a rule at the top");
        // What stands in the front matter is still found when it is looked for.
        assert_eq!(ix.search("price", 10)[0].title, "Pricing");
    }

    #[cfg(unix)]
    #[test]
    fn a_hit_shows_the_line_that_holds_the_words_its_title_does_not() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("Kundesamtale Nordvik.md"), "# Kundesamtale Nordvik\n\nKontaktperson: Kari Nordvik.\nPrisen er 12 000 kr i måneden.\n").unwrap();
        let ix = VaultIndex::build(t.path(), &t.path().join("Q&A"));
        // The title found the note: the line is the one with what was looked for in it.
        assert_eq!(ix.search("nordvik pris", 10)[0].excerpt, "Prisen er 12 000 kr i måneden.");
        assert_eq!(ix.search("nordvik", 10)[0].excerpt, "Kontaktperson: Kari Nordvik.");
    }

    #[test]
    fn a_meeting_is_listed_with_a_line_of_its_notes_and_not_with_what_elg_says_of_it() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir_all(t.path().join("Meetings")).unwrap();
        for (day, people, by) in [("2026-12-24", "People", "_Written by Elg._"), ("2026-12-23", "Deltakere", "_Skrevet av Elg._"), ("2026-12-22", "People", "_Paused once, from 10:05 to 10:09._")] {
            fs::write(t.path().join(format!("Meetings/{day} Nordvik.md")),
                format!("# Nordvik\n\n{day} · 32 min\n\n{people}: [[Kari]], [[Lina]]\n\n## Notes\n\n{by}\n\n- She wants the offer in writing by Friday.\n- Ok.\n")).unwrap();
        }
        let ix = VaultIndex::build(t.path(), &t.path().join("Q&A"));
        // Found by its title alone: the first line somebody would read, and not the shortest.
        for hit in ix.look_up("nordvik", 10).iter().chain(&ix.notes("nordvik", 10)) {
            assert_eq!(hit.excerpt, "- She wants the offer in writing by Friday.", "{}", hit.title);
        }
        // What is looked for is shown wherever it stands.
        assert_eq!(ix.look_up("paused", 10)[0].excerpt, "_Paused once, from 10:05 to 10:09._");
    }

    #[test]
    fn meetings_to_start_from_come_newest_first_whichever_file_was_changed_last() {
        let t = tempfile::tempdir().unwrap();
        // The older one is written after it, as when something in it is ticked.
        let ix = meetings(&t, &[("2026-12-16 Sync", "- Tiers.", "-"), ("2026-12-02 Sync", "- Tiers.", "-")]);
        assert_eq!(ix.notes("", 10).iter().map(|h| h.title.as_str()).collect::<Vec<_>>(), ["2026-12-16 Sync", "2026-12-02 Sync"]);
    }

    #[test]
    fn a_note_that_has_not_changed_is_not_read_again() {
        let t = tempfile::tempdir().unwrap();
        let (root, qa) = (t.path(), t.path().join("Q&A"));
        let note = |name: &str, text: &str| fs::write(root.join(name), text).unwrap();
        note("a.md", "apples in May"); note("b.md", "bread and butter"); note("d.md", "dates in July");
        let was = VaultIndex::build(root, &qa);
        // The same length and the same time: nothing says that it changed, and only reading it would show it.
        let when = fs::metadata(root.join("a.md")).unwrap().modified().unwrap();
        note("a.md", "grapes in May");
        fs::File::options().write(true).open(root.join("a.md")).unwrap().set_modified(when).unwrap();
        fs::remove_file(root.join("b.md")).unwrap();
        note("c.md", "cherries in June"); note("d.md", "dates and figs in July");
        let now = was.again(root, &qa);
        let found = |ix: &VaultIndex, what: &str| ix.search(what, 9).into_iter().map(|h| h.title).collect::<Vec<_>>();
        assert_eq!(found(&now, "apples"), ["a"], "as it was read the first time");
        assert!(found(&now, "bread").is_empty(), "gone");
        assert_eq!((found(&now, "cherries"), found(&now, "figs"), found(&now, "dates")), (vec!["c".to_string()], vec!["d".to_string()], vec!["d".to_string()]));
        assert_eq!((now.len(), found(&now, "in").len()), (3, 3));
        // Another folder is read from the beginning.
        assert_eq!(found(&was.again(&root.join("none"), &qa), "apples"), [""; 0]);
    }

    #[test]
    fn a_note_that_grew_at_the_time_it_had_makes_the_index_stale() {
        let t = tempfile::tempdir().unwrap();
        let (root, qa) = (t.path(), t.path().join("Q&A"));
        fs::write(root.join("a.md"), "apples in May").unwrap();
        let ix = VaultIndex::build(root, &qa);
        assert!(!ix.is_stale());
        // A drive that keeps time by the second or two, or two changes within one tick of the clock.
        let when = fs::metadata(root.join("a.md")).unwrap().modified().unwrap();
        fs::write(root.join("a.md"), "apples and pears in May").unwrap();
        fs::File::options().write(true).open(root.join("a.md")).unwrap().set_modified(when).unwrap();
        assert!(ix.is_stale());
    }

    #[test]
    fn only_files_are_read_and_what_cannot_be_read_does_not_keep_the_index_stale() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir_all(t.path().join("Sub")).unwrap();
        fs::write(t.path().join("Sub/Real.md"), "zebra crossing\n").unwrap();
        // A pipe, a folder and a link back up, each named like a note or leading round in a ring.
        assert!(std::process::Command::new("mkfifo").arg(t.path().join("pipe.md")).status().unwrap().success());
        fs::create_dir_all(t.path().join("folder.md")).unwrap();
        std::os::unix::fs::symlink(t.path(), t.path().join("Sub/up")).unwrap();
        // Bytes that are no text, and a line longer than anybody reads.
        fs::write(t.path().join("Latin.md"), b"caf\xe9 zebra\n").unwrap();
        fs::write(t.path().join("Long.md"), "zebra ".repeat(100_000)).unwrap();
        let ix = VaultIndex::build(t.path(), &t.path().join("Q&A"));
        assert_eq!(ix.len(), 3);
        assert!(!ix.is_stale());
        let hits = ix.search("zebra", 10);
        assert_eq!(hits.len(), 3);
        assert!(hits.iter().all(|h| h.excerpt.chars().count() <= LINE));
    }

    #[test]
    fn finds_notes_and_the_matching_line_and_notices_changes() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir_all(t.path().join("Products/Pricing")).unwrap();
        fs::create_dir_all(t.path().join(".obsidian")).unwrap();
        fs::write(t.path().join(".obsidian/x.md"), "enterprise tier").unwrap();
        fs::write(t.path().join("Products/Pricing/Enterprise tier.md"), "# Enterprise\nStarts at 50 seats.\nCustom pricing, minimum 12-month contract for the enterprise tier.\n").unwrap();
        fs::write(t.path().join("Acme.md"), "Asked to move to the enterprise tier in Q1.\n").unwrap();
        fs::write(t.path().join("Other.md"), "nothing here\n").unwrap();
        let ix = VaultIndex::build(t.path(), &t.path().join("Q&A"));
        assert_eq!(ix.len(), 3);
        let hits = ix.search("enterprise ti", 10);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].title, "Enterprise tier");
        assert_eq!(hits[0].folder, "Products / Pricing");
        assert!(hits[0].excerpt.starts_with("Custom pricing"));
        assert!(ix.search("zebra", 10).is_empty());
        assert!(!ix.is_stale());
        fs::write(t.path().join("New.md"), "zebra").unwrap();
        assert!(ix.is_stale());
    }

    #[test]
    fn questions_and_answers_come_first_and_are_listed_once() {
        let t = tempfile::tempdir().unwrap();
        let qa = t.path().join("Q&A");
        fs::create_dir_all(&qa).unwrap();
        fs::write(t.path().join("Hosting hosting.md"), "Hosting, hosting, hosting.\n").unwrap();
        fs::write(qa.join("Servers.md"), "---\nquestions:\n  - Can we run it ourselves?\n  - Is self hosting possible?\n---\n\nYes, from the Team plan.\nMore here.\n").unwrap();
        fs::write(qa.join("Pricing.md"), "## What does hosting cost?\n99 a month.\n\n## Is there a trial?\n").unwrap();
        let ix = VaultIndex::build(t.path(), &qa);
        let hits = ix.search("hosting", 10);
        let seen: Vec<(&str, &str, &str)> = hits.iter().map(|h| (h.title.as_str(), h.excerpt.as_str(), h.link.as_str())).collect();
        assert_eq!(seen, [
            ("What does hosting cost?", "99 a month.", "Pricing#What does hosting cost?"),
            ("Can we run it ourselves?", "Yes, from the Team plan.", "Servers"),
            ("Hosting hosting", "Hosting, hosting, hosting.", "Hosting hosting"),
        ]);
        assert_eq!(hits[0].folder, "Q&A");
        assert_eq!(ix.search("trial", 10)[0].excerpt, "No answer yet");
        // The answer's own words find it too, and a note loaded whole is still a note.
        assert_eq!(ix.search("team plan", 10)[0].title, "Can we run it ourselves?");
        assert_eq!(ix.notes("", 10).len(), 3);
    }

    /// A vault with one meeting of each day, its note and its transcript.
    fn meetings(t: &tempfile::TempDir, all: &[(&str, &str, &str)]) -> VaultIndex {
        let dir = t.path().join("Meetings");
        fs::create_dir_all(dir.join("Transcripts")).unwrap();
        for (name, note, said) in all {
            let note_file = dir.join(format!("{name}.md"));
            fs::write(crate::meeting::transcript_path(&note_file), format!("# {name} – transcript\n\n{said}\n")).unwrap();
            // The heading is the title; the day is in the file's name only.
            let title = name.split_once(' ').map_or(*name, |(_, title)| title);
            fs::write(&note_file, format!("# {title}\n\nTranscript: [[{name} transcript]]\n\n{note}\n")).unwrap();
        }
        VaultIndex::build(t.path(), &t.path().join("Q&A"))
    }

    #[test]
    fn a_meeting_is_found_once() {
        let t = tempfile::tempdir().unwrap();
        let ix = meetings(&t, &[("2026-12-16 Pricing", "- The annual discount stays.", "**Anna** (00:12): The annual discount stays at two months, says Helge.")]);
        let one = |query: &str| { let hits = ix.look_up(query, 10); assert_eq!(hits.len(), 1, "{query}: {hits:?}"); hits[0].clone() };
        // In both: the note's line is the one to read.
        let hit = one("annual discount");
        assert_eq!((hit.title.as_str(), hit.folder.as_str(), hit.excerpt.as_str(), hit.note), ("2026-12-16 Pricing", "Meetings", "- The annual discount stays.", None));
        // Only said: the meeting again, open where it was said.
        let hit = one("Helge");
        assert_eq!((hit.title.as_str(), hit.folder.as_str()), ("2026-12-16 Pricing", "Meetings"));
        assert!(hit.excerpt.contains("says Helge") && hit.path.ends_with("Meetings/Transcripts/2026-12-16 Pricing transcript.md"));
        assert!(hit.note.unwrap().ends_with("Meetings/2026-12-16 Pricing.md"));
        assert_eq!(hit.link, "2026-12-16 Pricing transcript", "a line that is quoted links to where it stands");
        // By its name: not the line that only points to the transcript.
        assert_eq!(one("pricing").excerpt, "- The annual discount stays.");
        // To start from a note is to start from notes.
        assert_eq!(ix.notes("pricing", 10).len(), 1);
        // The assistant is told of each file.
        assert_eq!(ix.search("annual discount", 10).len(), 2);
    }

    #[test]
    fn a_name_finds_the_meetings_with_that_person() {
        let t = tempfile::tempdir().unwrap();
        let ix = meetings(&t, &[("2026-12-02 Sync", "People: [[Kari]], [[Per]]\n\n- Launch in May.", "**Kari** (00:12): Launch in May."), ("2026-12-16 Budget", "- Approved.", "**Kari** (00:03): Approved, then."), ("2026-12-18 Hiring", "People: [[Per]]", "**Per** (00:03): Hello.")]);
        let seen: Vec<_> = ix.look_up("kari", 10).into_iter().map(|h| (h.title, h.excerpt, h.note.is_some())).collect();
        assert_eq!(seen, [("2026-12-16 Budget".into(), "**Kari** (00:03): Approved, then.".into(), true), ("2026-12-02 Sync".into(), "- Launch in May.".to_string(), false)]);
    }

    #[test]
    fn a_meeting_is_listed_by_its_own_heading_and_linked_by_its_file() {
        let t = tempfile::tempdir().unwrap();
        meetings(&t, &[("2026-12-16 Untitled meeting", "- The launch party.", "**Lena** (00:10): A zebra crossed the road.")]);
        fs::write(t.path().join("Meetings/2026-12-16 Untitled meeting.md"), "# Launch plans\n\n- The launch party.\n").unwrap();
        let ix = VaultIndex::build(t.path(), &t.path().join("Q&A"));
        // Typed, said, or picked from the list of notes: the same meeting under the same name.
        for hit in [&ix.look_up("launch party", 10)[0], &ix.look_up("zebra", 10)[0], &ix.notes("plans", 10)[0]] {
            assert_eq!(hit.title, "2026-12-16 Launch plans");
        }
        assert_eq!(ix.look_up("launch party", 10)[0].link, "2026-12-16 Untitled meeting");
        assert_eq!(ix.notes("untitled", 10).len(), 1, "the file's name still finds it");
    }

    #[test]
    fn the_title_typed_in_full_comes_first() {
        let t = tempfile::tempdir().unwrap();
        let ix = meetings(&t, &[("2026-12-16 Pricing sync (2)", "- Tiers.", "-"), ("2026-12-16 Pricing sync", "- Tiers.", "-"), ("2026-12-17 Pricing sync notes", "- Tiers.", "-")]);
        assert_eq!(ix.look_up("Pricing sync (2)", 10)[0].title, "2026-12-16 Pricing sync (2)");
        assert_eq!(ix.look_up(" pricing sync", 10)[0].title, "2026-12-16 Pricing sync");
        assert_eq!(ix.look_up("pricing", 10)[0].title, "2026-12-17 Pricing sync notes", "else the newest, as before");
    }

    #[test]
    fn the_newest_meeting_comes_first_whichever_file_was_changed_last() {
        let t = tempfile::tempdir().unwrap();
        // The older ones are written after it.
        let ix = meetings(&t, &[("2026-12-16 Sync", "- The launch party.", "-"), ("2026-12-02 Sync", "- The launch party.", "-"), ("2026-12-09 Sync", "- The launch party.", "-")]);
        assert_eq!(ix.look_up("launch party", 10).iter().map(|h| h.title.as_str()).collect::<Vec<_>>(), ["2026-12-16 Sync", "2026-12-09 Sync", "2026-12-02 Sync"]);
        assert_eq!(ix.look_up("launch party", 2).len(), 2);
    }

    #[test]
    fn a_meeting_is_listed_with_its_day_and_any_other_note_with_its_folder() {
        let t = tempfile::tempdir().unwrap();
        meetings(&t, &[("2026-12-16 Sync", "- The launch party.", "-")]);
        fs::create_dir_all(t.path().join("Products/Plans")).unwrap();
        fs::write(t.path().join("Products/Plans/Launch.md"), "The launch party.\n").unwrap();
        // Somebody's own note may be named by its day too.
        fs::write(t.path().join("2026-12-16 Diary.md"), "The launch party.\n").unwrap();
        let ix = VaultIndex::build(t.path(), &t.path().join("Q&A"));
        let today = "2026-12-17".parse().unwrap();
        let mut seen: Vec<_> = ix.look_up("launch party", 10).iter().map(|h| h.listed(today)).collect();
        seen.sort();
        let said = |name: &str, beside: &str| (name.to_string(), beside.to_string());
        assert_eq!(seen, [said("2026-12-16 Diary", ""), said("Launch", "Products / Plans"), said("Sync", "Yesterday")]);
    }

    #[test]
    fn a_look_up_starts_from_the_newest_notes() {
        let t = tempfile::tempdir().unwrap();
        let ix = meetings(&t, &[("2026-12-16 Sync", "- The launch party.", "-"), ("2026-12-02 Sync", "- Tiers.", "-"), ("2026-12-09 Sync", "- Tiers.", "-")]);
        // Nothing typed yet, and one letter, which is no word to look for.
        for typed in ["", " ", "p"] {
            assert_eq!(ix.look_up(typed, 2).iter().map(|h| h.title.as_str()).collect::<Vec<_>>(), ["2026-12-16 Sync", "2026-12-09 Sync"], "{typed:?}");
        }
        assert!(ix.look_up("zebra", 10).is_empty(), "what is not there is still not found");
        assert!(ix.search("", 10).is_empty(), "an assistant that asks for nothing is told nothing");
    }
}
