//! A local index of the Obsidian vault.  Lookups read only this index, so a
//! key press waits for nothing (promise 4).  The vault itself is never
//! written to here (promise 3).
use std::{collections::{HashMap, HashSet}, fs, path::{Path, PathBuf}, time::SystemTime};

struct Doc { path: PathBuf, title: String, folder: String, modified: SystemTime, lines: Vec<String> }

#[derive(Default)]
pub struct VaultIndex {
    root: PathBuf,
    docs: Vec<Doc>,
    words: HashMap<String, HashSet<usize>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub path: PathBuf,
    pub title: String,
    /// Folder inside the vault, "" for the top level.
    pub folder: String,
    pub modified: SystemTime,
    /// The line of the note that best matches the question.
    pub excerpt: String,
}

fn tokens(s: &str) -> impl Iterator<Item = String> + '_ {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 1).map(|w| w.to_lowercase())
}

pub(crate) fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let hidden = p.file_name().and_then(|n| n.to_str()).map_or(true, |n| n.starts_with('.'));
        if hidden { continue }
        if p.is_dir() { walk(&p, out) } else if p.extension().map_or(false, |x| x == "md") { out.push(p) }
    }
}

impl VaultIndex {
    /// Read every Markdown note under `root`.
    pub fn build(root: &Path) -> Self {
        let mut ix = VaultIndex { root: root.into(), ..Default::default() };
        let mut files = vec![];
        walk(root, &mut files);
        files.sort();
        for path in files {
            let Ok(text) = fs::read_to_string(&path) else { continue };
            let modified = fs::metadata(&path).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            let title = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
            let folder = path.parent().and_then(|p| p.strip_prefix(root).ok())
                .map(|p| p.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join(" / ")).unwrap_or_default();
            let id = ix.docs.len();
            for w in tokens(&title).chain(tokens(&text)) { ix.words.entry(w).or_default().insert(id); }
            let lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && *l != "---").map(String::from).collect();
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

    /// Notes about `query`, best first.  The last word may be unfinished.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Hit> {
        let q: Vec<String> = tokens(query).collect();
        if q.is_empty() { return vec![] }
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
        let mut ranked: Vec<(f32, usize)> = score.into_iter().filter(|(_, s)| *s >= q.len() as f32).map(|(id, s)| {
            let d = &self.docs[id];
            let t = d.title.to_lowercase();
            let bonus = q.iter().filter(|w| t.contains(w.as_str())).count() as f32;
            (s + 2.0 * bonus, id)
        }).collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(self.docs[b.1].modified.cmp(&self.docs[a.1].modified)));
        ranked.into_iter().take(limit).map(|(_, id)| {
            let d = &self.docs[id];
            let best = d.lines.iter().filter(|l| !l.starts_with('#')).max_by_key(|l| {
                let low = l.to_lowercase();
                (q.iter().filter(|w| low.contains(w.as_str())).count(), std::cmp::Reverse(l.len()))
            }).or(d.lines.first()).cloned().unwrap_or_default();
            Hit { path: d.path.clone(), title: d.title.clone(), folder: d.folder.clone(), modified: d.modified, excerpt: best }
        }).collect()
    }

    /// Every note, most recently changed first; `filter` narrows by title.
    pub fn notes(&self, filter: &str, limit: usize) -> Vec<Hit> {
        let f = filter.to_lowercase();
        let mut v: Vec<&Doc> = self.docs.iter().filter(|d| d.title.to_lowercase().contains(&f)).collect();
        v.sort_by(|a, b| b.modified.cmp(&a.modified));
        v.into_iter().take(limit).map(|d| Hit { path: d.path.clone(), title: d.title.clone(), folder: d.folder.clone(),
            modified: d.modified, excerpt: d.lines.first().cloned().unwrap_or_default() }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_notes_and_the_matching_line_and_notices_changes() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir_all(t.path().join("Products/Pricing")).unwrap();
        fs::create_dir_all(t.path().join(".obsidian")).unwrap();
        fs::write(t.path().join(".obsidian/x.md"), "enterprise tier").unwrap();
        fs::write(t.path().join("Products/Pricing/Enterprise tier.md"), "# Enterprise\nStarts at 50 seats.\nCustom pricing, minimum 12-month contract for the enterprise tier.\n").unwrap();
        fs::write(t.path().join("Acme.md"), "Asked to move to the enterprise tier in Q1.\n").unwrap();
        fs::write(t.path().join("Other.md"), "nothing here\n").unwrap();
        let ix = VaultIndex::build(t.path());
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
}
