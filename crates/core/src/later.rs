//! The key that puts what was said on the page, on a saved meeting (spec:
//! Page.tla, by the same rules): what was said is read from its transcript,
//! and a quote links to its line there, as those of the meeting itself do.
use crate::{asking::{Asking, Shows, Why}, checker::{Asked, Verdict}, checklist, meeting::{self, Meeting, Phase, Segment}, page::{self, Edit, Piece}, questions::said_in, writer};
use std::{fs, path::{Path, PathBuf}};

/// A saved meeting that is on screen, and what the key has up there.
pub struct Later {
    note: PathBuf,
    /// The meeting as its transcript has it: over, with everything written out.
    m: Meeting,
    asking: Asking,
}

impl Later {
    /// None when the meeting has no transcript.
    pub fn open(note: &Path) -> Option<Later> {
        let segments: Vec<Segment> = meeting::whole(note).ok()?.lines().filter_map(said_in).collect();
        (!segments.is_empty()).then(|| Later { note: note.into(), m: Meeting { phase: Phase::Stopped, segments, ..Meeting::idle() }, asking: Asking::default() })
    }
    pub fn note(&self) -> &Path { &self.note }

    /// The key, on line `line` of the note as the page shows it.  Nothing was "just said" here, so
    /// on a line that asks nothing it only says what it is for.
    pub fn press(&mut self, text: &str, line: usize) {
        let line = page::meant(text, line);
        if page::asked(text, line).is_none() { self.asking.away(); return self.asking.tell(Why::OnAQuestion) }
        self.asking.press(&self.m, text, line)
    }
    pub fn sought(&mut self) -> Option<(String, Vec<Piece>)> { self.asking.sought(&self.m) }
    /// There is no checker to ask.
    pub fn no_checker(&mut self) { self.asking.no_checker(&self.m) }
    /// The checker's answer.  True when it was to this.
    pub fn found(&mut self, asked: &Asked, verdict: &Verdict) -> bool {
        let Some(found) = &verdict.found else { return false };
        let waited = self.asking.busy();
        self.asking.found(&self.m, &asked.turn, found);
        waited
    }
    pub fn shows(&mut self) -> Shows { self.asking.follow(&self.m); self.asking.shows() }
    pub fn away(&mut self) { self.asking.away() }

    /// The user picked this row: the change that puts it on the page, linked to its line in the transcript.
    pub fn pick(&mut self, row: usize, text: &str) -> Option<Edit> {
        let (note, m) = (&self.note, &self.m);
        self.asking.pick_as(m, row, text, |p| match cited_line(note, m, p.seg) {
            Some(id) => format!("[[{} transcript#^{id}|{}]]", note.file_stem().unwrap_or_default().to_string_lossy(), p.cited),
            None => p.cited.clone(),
        })
    }
}

/// The mark a link to this line of the transcript needs, put there if the line has none yet.  The
/// file is read and written in one step, and only that line changes.  None when the meeting has no
/// transcript of its own, or that line is not in it any more.
fn cited_line(note: &Path, m: &Meeting, seg: usize) -> Option<String> {
    let path = meeting::transcript_path(note);
    let file = fs::read_to_string(&path).ok()?;
    let plain = |l: &str| l.trim_end_matches(['\n', '\r']).len();
    let lines: Vec<&str> = file.split_inclusive('\n').collect();
    let said: Vec<(usize, Segment)> = lines.iter().enumerate().filter_map(|(n, l)| Some((n, said_in(&l[..plain(l)])?))).collect();
    let (at, now) = said.get(seg)?;
    let was = &m.segments[seg];
    if (now.at, &now.text) != (was.at, &was.text) { return None }
    let line = lines[*at];
    let end = plain(line);
    if let Some((_, id)) = line[..end].rsplit_once(" ^t-") { return Some(format!("t-{id}")) }
    let id = meeting::anchors(m).swap_remove(seg);
    if lines.iter().any(|l| l[..plain(l)].ends_with(&format!(" ^{id}"))) { return None }
    let marked: String = lines.iter().enumerate().map(|(n, l)| if n == *at { format!("{} ^{id}{}", &l[..end], &l[end..]) } else { l.to_string() }).collect();
    (crate::write_unless_changed(&path, &file, &marked).ok()? == crate::Kept::Written).then_some(id)
}

/// The meetings whose open questions the user put away, in the app's own folder.
const LEFT: &str = "left.json";
fn all_left(data: &Path) -> Vec<PathBuf> { fs::read(data.join(LEFT)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
/// The user put away the line on this meeting's open questions: it does not come back.
pub fn is_left(data: &Path, note: &Path) -> bool { all_left(data).iter().any(|p| p == note) }
pub fn leave(data: &Path, note: &Path) -> std::io::Result<()> {
    let mut left = all_left(data);
    left.retain(|p| p != note && p.exists());
    left.push(note.into());
    crate::write_atomic(&data.join(LEFT), &serde_json::to_vec(&left)?)
}

/// The questions the user wrote in a saved meeting that nothing is written under, by line.  A
/// ticked one is done, and the questions Elg lists are not theirs.
pub fn open_questions(text: &str) -> Vec<usize> {
    let lines: Vec<&str> = text.split('\n').collect();
    writer::own_lines(&crate::notelang::english(text).0).filter(|&n| page::asked(text, n).is_some() && !checklist::ticked(lines[n]) && !page::answered(&lines, n)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_meeting_whose_questions_are_left_stays_left_after_a_restart() {
        let (dir, note) = saved(NOTE, SAID);
        let other = dir.path().join("Other.md");
        assert!(!is_left(dir.path(), &note));
        leave(dir.path(), &note).unwrap();
        leave(dir.path(), &note).unwrap();
        assert_eq!((is_left(dir.path(), &note), is_left(dir.path(), &other)), (true, false));
        // A file that cannot be read is as none, and a note that is gone is dropped from it.
        fs::remove_file(&note).unwrap();
        fs::write(&other, "").unwrap();
        leave(dir.path(), &other).unwrap();
        assert_eq!((is_left(dir.path(), &note), is_left(dir.path(), &other)), (false, true));
        fs::write(dir.path().join(LEFT), "{").unwrap();
        assert!(!is_left(dir.path(), &other));
    }

    const NOTE: &str = "# Sync\n\n2026-12-24 · 9 min\n\nTranscript: [[Sync transcript]]\n\n## Notes\n\nWho signs?\nNext\n";
    const SAID: &str = "# Sync – transcript\n\nNotes: [[Sync]]\n\n## Transcript\n\n**Kari** (01:00): We start with the budget.\n\n**Lina** (02:00): Lina signs the contract.\n\n~~**Kari** (02:00): That was a secret plan.~~\n\n**Kari** (03:00): Then we meet on Friday. ^t-0300\n";
    fn saved(note: &str, said: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Sync.md");
        fs::create_dir(dir.path().join("Transcripts")).unwrap();
        fs::write(&path, note).unwrap();
        fs::write(meeting::transcript_path(&path), said).unwrap();
        (dir, path)
    }
    fn edited(text: &str, e: Edit) -> String { format!("{}{}{}", &text[..e.from], e.text, &text[e.to..]) }
    /// Press on the line, and have the checker find these.
    fn look(l: &mut Later, text: &str, line: usize, found: &[usize]) -> Vec<String> {
        l.press(text, line);
        let (question, pieces) = l.sought().expect("something to look for");
        let asked = Asked { seg: usize::MAX, turn: page::asked_as(&question, &pieces), items: vec![], known: Default::default() };
        assert!(l.found(&asked, &Verdict { found: Some(found.to_vec()), ..Default::default() }));
        match l.shows() { Shows::Rows(rows) => rows.into_iter().map(|r| r.text).collect(), other => panic!("{other:?}") }
    }

    #[test]
    fn a_question_in_a_saved_meeting_gets_a_quote_that_links_to_its_line() {
        let (_dir, note) = saved(NOTE, SAID);
        let mut l = Later::open(&note).unwrap();
        assert_eq!(look(&mut l, NOTE, 8, &[1, 2]), ["Lina signs the contract.", "Then we meet on Friday."], "the line that was dropped is not among them");
        let now = edited(NOTE, l.pick(0, NOTE).unwrap());
        assert!(now.contains("Who signs?\n> Lina signs the contract. 💬 [[Sync transcript#^t-0200|Lina 02:00]]\n\nNext"), "{now}");
        assert_eq!(fs::read_to_string(meeting::transcript_path(&note)).unwrap(), SAID.replace("the contract.", "the contract. ^t-0200"), "one mark, and nothing else");
        assert_eq!(l.shows(), Shows::Nothing);
        // Asked again, what stands there is not offered twice; a line with a mark keeps it.
        assert_eq!(look(&mut l, &now, 8, &[1]), ["Then we meet on Friday."]);
        assert!(edited(&now, l.pick(0, &now).unwrap()).contains("#^t-0300|Kari 03:00]]"));
    }

    #[test]
    fn a_meeting_past_the_hour_is_read_as_elg_wrote_it_before_and_as_it_writes_it_now() {
        // Before, a time past the hour was written in minutes, in the line and in its mark.
        let old = "# Sync – transcript\n\nNotes: [[Sync]]\n\n## Transcript\n\n**Kari** (61:00): We start with the budget.\n\n**Lina** (119:18): Lina signs the contract.\n\n**Kari** (121:00): Then we meet on Friday. ^t-12100\n";
        let (_dir, note) = saved(NOTE, old);
        let mut l = Later::open(&note).unwrap();
        assert_eq!(look(&mut l, NOTE, 8, &[1, 2]), ["Lina signs the contract.", "Then we meet on Friday."]);
        let now = edited(NOTE, l.pick(0, NOTE).unwrap());
        // The mark is as that file's own are; the time beside the quote is as a clock shows it.
        assert!(now.contains("> Lina signs the contract. 💬 [[Sync transcript#^t-11918|Lina 1:59:18]]\n"), "{now}");
        assert_eq!(fs::read_to_string(meeting::transcript_path(&note)).unwrap(), old.replace("the contract.", "the contract. ^t-11918"), "one mark, and nothing else");
        assert_eq!(look(&mut l, &now, 8, &[1]), ["Then we meet on Friday."]);
        assert!(edited(&now, l.pick(0, &now).unwrap()).contains("#^t-12100|Kari 2:01:00]]"), "a line with a mark keeps it");
        // Written now, the same lines are read the same, and marked the same.
        let new = old.replace("(61:00)", "(1:01:00)").replace("(119:18)", "(1:59:18)").replace("(121:00)", "(2:01:00)");
        let (_dir, note) = saved(NOTE, &new);
        let mut l = Later::open(&note).unwrap();
        assert_eq!(look(&mut l, NOTE, 8, &[1, 2]), ["Lina signs the contract.", "Then we meet on Friday."]);
        assert!(edited(NOTE, l.pick(0, NOTE).unwrap()).contains("#^t-11918|Lina 1:59:18]]"));
    }

    #[test]
    fn on_any_other_line_it_says_what_it_is_for_and_adds_nothing() {
        let (_dir, note) = saved(NOTE, SAID);
        let mut l = Later::open(&note).unwrap();
        l.press(NOTE, 9);
        assert_eq!((l.shows(), l.sought().is_none(), l.pick(0, NOTE)), (Shows::Say(Why::OnAQuestion), true, None));
    }

    #[test]
    fn a_transcript_changed_meanwhile_is_left_alone_and_the_quote_has_no_link() {
        let (_dir, note) = saved(NOTE, SAID);
        let mut l = Later::open(&note).unwrap();
        look(&mut l, NOTE, 8, &[1]);
        let theirs = SAID.replace("Lina signs the contract.", "Lina signs the lease.");
        fs::write(meeting::transcript_path(&note), &theirs).unwrap();
        assert!(edited(NOTE, l.pick(0, NOTE).unwrap()).contains("the contract. 💬 Lina 02:00\n"));
        assert_eq!(fs::read_to_string(meeting::transcript_path(&note)).unwrap(), theirs);
    }

    #[test]
    fn windows_line_breaks_and_a_norwegian_transcript_are_read_and_kept() {
        let said = crate::notelang::localised(SAID, "nb").replace('\n', "\r\n");
        let (_dir, note) = saved(NOTE, &said);
        let mut l = Later::open(&note).unwrap();
        look(&mut l, NOTE, 8, &[1]);
        assert!(edited(NOTE, l.pick(0, NOTE).unwrap()).contains("#^t-0200|Lina 02:00]]"));
        assert_eq!(fs::read_to_string(meeting::transcript_path(&note)).unwrap(), said.replace("the contract.", "the contract. ^t-0200"));
    }

    #[test]
    fn without_a_transcript_there_is_nothing_to_look_in() {
        let (_dir, note) = saved(NOTE, "");
        assert!(Later::open(&note).is_none());
        fs::remove_file(meeting::transcript_path(&note)).unwrap();
        assert!(Later::open(&note).is_none());
        // An early version kept it in the note: there is no file to link to.
        fs::write(&note, format!("{NOTE}\n{}", &SAID[SAID.find("## Transcript").unwrap()..])).unwrap();
        let mut l = Later::open(&note).unwrap();
        look(&mut l, NOTE, 8, &[1]);
        assert!(edited(NOTE, l.pick(0, NOTE).unwrap()).contains("💬 Lina 02:00\n"));
    }

    #[test]
    fn the_questions_that_are_open_are_the_users_own_with_nothing_under_them() {
        let typed = "- [ ] Who signs?\n- [x] Who pays?\n- [ ] When?\n    > On Friday. 💬 Kari 03:00\n- Where?\n    - in Oslo\n- pricing\n\nWhy now?\n\nHow much?\nabout ten\n\nBudget:";
        let open = |text: &str| open_questions(text).into_iter().map(|n| text.split('\n').nth(n).unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(open(&NOTE.replace("Who signs?\nNext", typed)), ["- [ ] Who signs?", "Why now?", "Budget:"]);
        // Once notes have been written, only what the user typed counts, in either language.
        let written = format!("# Sync\n\n## Notes\n\n_Written on this computer from your notes and the transcript._\n\n- Is it late?\n\n## My notes\n\n{typed}\n\n## Questions\n\n- Who calls? (**Kari**, 00:01)\n");
        assert_eq!(open(&written).len(), 3);
        assert_eq!(open(&crate::notelang::localised(&written, "nb")).len(), 3);
        assert!(open("# Sync\n\n## Notes\n\n_No notes typed._\n").is_empty());
    }
}
