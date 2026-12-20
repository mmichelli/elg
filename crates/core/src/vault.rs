//! A local index of the Obsidian vault.  Lookups read only this index, so a
//! key press waits for nothing (promise 4).  The vault itself is never
//! written to here (promise 3).
use crate::questions::{self, Entry};
use std::{collections::{HashMap, HashSet}, fs, path::{Path, PathBuf}, time::SystemTime};

struct Doc { path: PathBuf, title: String, folder: String, modified: SystemTime, lines: Vec<String> }

#[derive(Default)]
pub struct VaultIndex {
    root: PathBuf,
    docs: Vec<Doc>,
    words: HashMap<String, HashSet<usize>>,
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
    pub modified: SystemTime,
    /// The line of the note that best matches the question.
    pub excerpt: String,
    /// What to write between `[[` and `]]` to link to it.
    pub link: String,
}

fn tokens(s: &str) -> impl Iterator<Item = String> + '_ {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 1).map(|w| w.to_lowercase())
}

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

/// The folder a note is in, as shown: "Products / Pricing", or "" at the top.
fn folder_of(path: &Path, root: &Path) -> String {
    path.parent().and_then(|p| p.strip_prefix(root).ok())
        .map(|p| p.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join(" / ")).unwrap_or_default()
}

/// How many of the words are in `text`; the last may be unfinished.
fn matches(words: &[String], text: &str) -> usize {
    let there: HashSet<String> = tokens(text).collect();
    words.iter().enumerate().filter(|(i, w)| there.contains(*w) || (i + 1 == words.len() && there.iter().any(|t| t.starts_with(w.as_str())))).count()
}

impl VaultIndex {
    /// Read every Markdown note under `root`, and the questions and answers in `questions_dir`.
    pub fn build(root: &Path, questions_dir: &Path) -> Self {
        let mut ix = VaultIndex { root: root.into(), questions_dir: questions_dir.into(), questions: questions::folder(questions_dir), ..Default::default() };
        let mut files = vec![];
        walk(root, &mut files);
        files.sort();
        for path in files {
            // A note that cannot be read, or is not all text, is still a note that is there: it is
            // listed with what could be read of it, so that the index and the folder agree.
            let text = fs::read(&path).map(|bytes| String::from_utf8_lossy(&bytes).replace('\0', " ")).unwrap_or_default();
            let modified = fs::metadata(&path).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            let title = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
            let folder = folder_of(&path, root);
            let id = ix.docs.len();
            for w in tokens(&title).chain(tokens(&text)) { ix.words.entry(w).or_default().insert(id); }
            // A line is kept as far as anybody would read of it in a list of hits.
            let lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && *l != "---").map(|l| l.chars().take(LINE).collect()).collect();
            ix.docs.push(Doc { path, title, folder, modified, lines });
        }
        ix
    }

    /// True if any note was added, removed or changed since the index was built.
    pub fn is_stale(&self) -> bool {
        let mut files = vec![];
        walk(&self.root, &mut files);
        files.len() != self.docs.len() || self.docs.iter().any(|d|
            fs::metadata(&d.path).and_then(|m| m.modified()).map_or(true, |m| m != d.modified))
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
            path: e.path.clone(), title: e.questions[0].clone(), folder: folder_of(&e.path, &self.root), modified: e.modified,
            excerpt: e.answer.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("No answer yet").to_string(),
            link: e.link.clone(),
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
                    for id in ids { if seen.insert(*id) { *score.entry(*id).or_default() += 1.0 } }
                }
            }
        }
        let mut ranked: Vec<(f32, usize)> = score.into_iter().filter(|(id, s)| *s >= q.len() as f32 && !self.docs[*id].path.starts_with(&self.questions_dir)).map(|(id, s)| {
            let d = &self.docs[id];
            let t = d.title.to_lowercase();
            let bonus = q.iter().filter(|w| t.contains(w.as_str())).count() as f32;
            (s + 2.0 * bonus, id)
        }).collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(self.docs[b.1].modified.cmp(&self.docs[a.1].modified)));
        hits.extend(ranked.into_iter().map(|(_, id)| {
            let d = &self.docs[id];
            let best = d.lines.iter().filter(|l| !l.starts_with('#')).max_by_key(|l| {
                let low = l.to_lowercase();
                (q.iter().filter(|w| low.contains(w.as_str())).count(), std::cmp::Reverse(l.len()))
            }).or(d.lines.first()).cloned().unwrap_or_default();
            Hit { path: d.path.clone(), title: d.title.clone(), folder: d.folder.clone(), modified: d.modified, excerpt: best, link: d.title.clone() }
        }));
        hits.truncate(limit);
        hits
    }

    /// Every note, most recently changed first; `filter` narrows by title.
    pub fn notes(&self, filter: &str, limit: usize) -> Vec<Hit> {
        let f = filter.to_lowercase();
        let mut v: Vec<&Doc> = self.docs.iter().filter(|d| d.title.to_lowercase().contains(&f)).collect();
        v.sort_by_key(|d| std::cmp::Reverse(d.modified));
        v.into_iter().take(limit).map(|d| Hit { path: d.path.clone(), title: d.title.clone(), folder: d.folder.clone(),
            modified: d.modified, excerpt: d.lines.first().cloned().unwrap_or_default(), link: d.title.clone() }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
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
}
