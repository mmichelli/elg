//! The folder of questions and answers in the vault (spec: Questions.tla).
use crate::{meeting::{Channel, Kind, Segment}, write_atomic};
use std::{fs, path::{Path, PathBuf}, time::SystemTime};

/// The folder's name when the user has not chosen one.
pub const QUESTIONS_DIR: &str = "Q&A";

/// One answer and the ways of asking for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub path: PathBuf,
    /// Every wording of the question; the first is the one shown.
    pub questions: Vec<String>,
    /// The answer, empty for a question nobody has answered yet.
    pub answer: String,
    /// What to write between `[[` and `]]` to link to it.
    pub link: String,
    pub modified: SystemTime,
    /// The line of the file the answer starts on.
    line: usize,
}

/// A question asked in a meeting, and what was said next.
#[derive(Debug, Clone, PartialEq)]
pub struct Asked { pub question: String, pub by: String, pub at: f32, pub said: Option<Said> }
#[derive(Debug, Clone, PartialEq)]
pub struct Said { pub by: String, pub text: String }

impl Entry {
    pub fn answered(&self) -> bool { !self.answer.is_empty() }
    /// The first line of the answer, as it reads.
    pub fn first_line(&self) -> String {
        let line = self.answer.lines().find(|l| !l.trim().is_empty()).unwrap_or_default();
        crate::shown::shown(line).runs.into_iter().map(|r| r.text).collect()
    }
    pub fn asks(&self, question: &str) -> bool { let q = words(question); self.questions.iter().any(|w| words(w) == q) }
}

/// A question without its capitals and punctuation, to tell whether two are the same.
fn words(question: &str) -> Vec<String> {
    question.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

/// A value as written in the metadata, without its quotes.
fn unquoted(value: &str) -> String {
    let v = value.trim();
    if let Some(inner) = v.strip_prefix('"').and_then(|r| r.strip_suffix('"')) { return inner.replace("\\\"", "\"").replace("\\\\", "\\") }
    v.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')).map_or_else(|| v.to_string(), |inner| inner.replace("''", "'"))
}

/// The values of a list written on one line, between its brackets: a comma inside quotes is part of the value.
fn one_line_list(inner: &str) -> Vec<String> {
    let (mut values, mut value, mut quote) = (vec![], String::new(), None);
    for c in inner.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            None if matches!(c, '"' | '\'') && value.trim().is_empty() => quote = Some(c),
            None if c == ',' => { values.push(std::mem::take(&mut value)); continue }
            _ => {}
        }
        value.push(c);
    }
    values.push(value);
    values.iter().map(|v| unquoted(v)).collect()
}

/// The `questions` in the metadata.
fn metadata_questions(metadata: &[&str]) -> Vec<String> {
    let Some((at, value)) = metadata.iter().enumerate().find_map(|(i, l)| {
        l.strip_prefix("questions:").or_else(|| l.strip_prefix("question:")).map(|v| (i, v.trim()))
    }) else { return vec![] };
    let mut found = if let Some(inner) = value.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        one_line_list(inner)
    } else if value.is_empty() {
        metadata[at + 1..].iter().map_while(|l| l.trim_start().strip_prefix('-')).map(unquoted).collect()
    } else {
        vec![unquoted(value)]
    };
    found.retain(|q| !q.is_empty());
    found
}

/// A heading's level and text.
fn heading(line: &str) -> Option<(usize, &str)> {
    let text = line.trim_start_matches('#');
    let level = line.len() - text.len();
    ((1..=6).contains(&level) && text.starts_with(' ')).then(|| (level, text.trim()))
}

/// The questions a file answers.  They are in its metadata, or are its
/// headings that end in "?", or else the file's name is the question.
pub fn read(path: &Path) -> Vec<Entry> {
    let Ok(text) = fs::read_to_string(path) else { return vec![] };
    let modified = fs::metadata(path).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
    let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    let metadata_end = if lines.first() == Some(&"---") { lines.iter().skip(1).position(|l| *l == "---").map(|i| i + 1) } else { None };
    let start = metadata_end.map_or(0, |end| end + 1);
    let entry = |questions, link, from: usize, to: usize| Entry {
        path: path.into(), questions, answer: lines[from..to].join("\n").trim().to_string(), link, modified, line: from,
    };

    let questions = metadata_end.map(|end| metadata_questions(&lines[1..end])).unwrap_or_default();
    if !questions.is_empty() { return vec![entry(questions, name.into(), start, lines.len())] }

    let mut entries = vec![];
    // The headings whose answer is being read: their level, the questions, and where the answer starts.
    let mut open: Option<(usize, Vec<String>, usize)> = None;
    let mut in_code = false;
    let mut close = |open: Option<(usize, Vec<String>, usize)>, to: usize| if let Some((_, questions, from)) = open {
        let link = format!("{name}#{}", questions[0]);
        entries.push(entry(questions, link, from, to));
    };
    for (i, line) in lines.iter().enumerate().skip(start) {
        if line.trim_start().starts_with("```") { in_code = !in_code }
        let Some((level, text)) = heading(line).filter(|_| !in_code) else { continue };
        if text.ends_with('?') {
            // Headings that follow each other ask the same thing in other words.
            let same = open.as_ref().is_some_and(|(l, _, from)| *l == level && *from == i);
            if same {
                if let Some((_, questions, from)) = open.as_mut() { questions.push(text.into()); *from = i + 1 }
            } else {
                close(open.take(), i);
                open = Some((level, vec![text.into()], i + 1));
            }
        } else if open.as_ref().is_some_and(|(l, ..)| level < *l) {
            close(open.take(), i);
        }
    }
    close(open, lines.len());
    if entries.is_empty() { entries.push(entry(vec![name.into()], name.into(), start, lines.len())) }
    entries
}

/// Every question in the folder and the folders in it.
pub fn folder(dir: &Path) -> Vec<Entry> {
    let mut files = vec![];
    crate::vault::walk(dir, &mut files);
    files.sort();
    files.iter().flat_map(|f| read(f)).collect()
}

/// A question from a saved meeting, and what the folder already has for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed { pub asked: Asked, pub entry: Option<Entry> }

/// Whether somebody who was asked said only that they did not know: "Good question, I am not
/// sure."  That is nothing to keep as an answer.
fn knows_not(said: &str) -> bool {
    const SAYS: [&[&str]; 8] = [&["not", "sure"], &["don", "t", "know"], &["do", "not", "know"], &["no", "idea"], &["vet", "ikke"], &["vet", "jeg", "ikke"], &["ikke", "sikker"], &["usikker"]];
    let mut sentences = said.split(['.', '!', '?']).map(words).filter(|w| !w.is_empty()).peekable();
    let says = |w: &[String]| SAYS.iter().any(|not| w.windows(not.len()).any(|part| part == *not));
    let mut unknown = false;
    // Every sentence is short, and says that or next to nothing.
    sentences.all(|w| { let not = says(&w) && w.len() <= 8; unknown |= not; not || w.len() <= 2 }) && unknown
}

/// The questions of a saved meeting, from its transcript, each with the answer it got.
pub fn of_meeting(note: &Path, dir: &Path) -> std::io::Result<Vec<Listed>> {
    let segments: Vec<Segment> = crate::meeting::whole(note)?.lines().filter_map(said_in).collect();
    let entries = folder(dir);
    Ok(asked_in(&segments).into_iter().map(|mut asked| {
        asked.said = asked.said.filter(|said| !knows_not(&said.text));
        // With the same question in two places, the one that has an answer counts.
        let same = entries.iter().filter(|e| e.asks(&asked.question));
        let entry = same.max_by_key(|e| e.answered()).cloned();
        Listed { asked, entry }
    }).collect())
}

/// A line of a saved transcript: `**Kari** (02:20, no): What was said ^t-0220`,
/// struck out when the user dropped it.
pub(crate) fn said_in(line: &str) -> Option<Segment> {
    let (inner, keep) = match line.strip_prefix("~~") {
        Some(rest) => (&rest[..rest.rfind("~~")?], false),
        None => (line, true),
    };
    let (speaker, rest) = inner.strip_prefix("**")?.split_once("** (")?;
    let (when, text) = rest.split_once("): ")?;
    let (clock, lang) = when.split_once(", ").unwrap_or((when, ""));
    let (minutes, seconds) = clock.split_once(':')?;
    let at = minutes.parse::<f32>().ok()? * 60.0 + seconds.parse::<f32>().ok()?;
    let text = text.rsplit_once(" ^t-").map_or(text, |(text, _)| text);
    let chan = if speaker == crate::meeting::ME { Channel::Mic } else { Channel::System };
    Some(Segment { at, chan, speaker: speaker.into(), fixed: false, text: text.into(), kind: crate::meeting::tag(text), keep, lang: lang.into() })
}

/// The questions in what somebody said, without the sentences around them.
fn questions_in(said: &str) -> String {
    let (mut sentences, mut from) = (vec![], 0);
    for (i, c) in said.char_indices() {
        let ends = matches!(c, '.' | '!' | '?') && said[i + 1..].chars().next().is_none_or(char::is_whitespace);
        if ends { sentences.push(said[from..=i].trim()); from = i + 1 }
    }
    sentences.retain(|s| s.ends_with('?'));
    if sentences.is_empty() { said.trim().into() } else { sentences.join(" ") }
}

/// The questions asked in a meeting, each with what the next person to
/// answer said.  Lines the user dropped and questions of a word or two are
/// left out (spec: AskedIn, SaidIn).
pub fn asked_in(segments: &[Segment]) -> Vec<Asked> {
    let kept: Vec<&Segment> = segments.iter().filter(|s| s.keep).collect();
    let mut asked: Vec<Asked> = vec![];
    for (i, q) in kept.iter().enumerate().filter(|(_, s)| s.kind == Kind::Question) {
        let mut replies = kept[i + 1..].iter().take_while(|s| s.kind != Kind::Question).skip_while(|s| s.speaker == q.speaker).peekable();
        let said = replies.peek().map(|first| first.speaker.clone()).map(|by| {
            let text = replies.take_while(|s| s.speaker == by).map(|s| s.text.trim()).collect::<Vec<_>>().join(" ");
            Said { by, text }
        });
        let question = questions_in(&q.text);
        // "Right?" and "Sorry, what?" are asked in every meeting and are nothing to keep.
        if words(&question).len() < 3 { continue }
        match asked.iter_mut().find(|a| words(&a.question) == words(&question)) {
            Some(before) => if before.said.is_none() { before.said = said },
            None => asked.push(Asked { question, by: q.speaker.clone(), at: q.at, said }),
        }
    }
    asked
}

/// Add a question from the meeting called `meeting`; an empty answer leaves
/// it open.  A question that stands open is filled in where it is.  One
/// that has an answer is never changed (spec: QuotesOnlyFill).
pub fn add(dir: &Path, question: &str, answer: &str, meeting: &str) -> std::io::Result<PathBuf> {
    let (question, answer) = (question.split_whitespace().collect::<Vec<_>>().join(" "), answer.trim());
    if words(&question).is_empty() { return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "Write the question first")) }
    let same: Vec<Entry> = folder(dir).into_iter().filter(|e| e.asks(&question)).collect();
    if same.iter().any(Entry::answered) { return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "That question already has an answer")) }
    if let Some(open) = same.first() {
        if !answer.is_empty() { fill_in(open, answer)? }
        return Ok(open.path.clone());
    }
    fs::create_dir_all(dir)?;
    let name: String = question.trim_end_matches('?').chars().map(|c| if "/\\:*?\"<>|#^[]".contains(c) { '-' } else { c }).take(80).collect();
    let name = name.trim().trim_start_matches('.');
    let mut path = dir.join(format!("{name}.md"));
    let mut n = 2;
    while path.exists() { path = dir.join(format!("{name} ({n}).md")); n += 1 }
    let quoted = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    let asked = if meeting.is_empty() { String::new() } else { format!("asked: {}\n", quoted(&format!("[[{meeting}]]"))) };
    write_atomic(&path, format!("---\nquestions:\n  - {}\n{asked}---\n\n{answer}\n", quoted(&question)).as_bytes())?;
    Ok(path)
}

/// Write the answer to an open question, leaving the rest of its file as it is.
fn fill_in(open: &Entry, answer: &str) -> std::io::Result<()> {
    let text = fs::read_to_string(&open.path)?;
    let mut lines: Vec<&str> = text.lines().collect();
    let at = open.line.min(lines.len());
    lines.insert(at, answer);
    if lines.get(at + 1).is_some_and(|next| !next.trim().is_empty()) { lines.insert(at + 1, "") }
    write_atomic(&open.path, (lines.join("\n") + "\n").as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, text: &str) -> (tempfile::TempDir, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join(name);
        fs::write(&p, text).unwrap();
        (t, p)
    }
    fn seg(by: &str, kind: Kind, text: &str) -> Segment {
        serde_json::from_value(serde_json::json!({"at": 1.0, "chan": Channel::System, "speaker": by, "text": text, "kind": kind, "keep": true, "fixed": false})).unwrap()
    }

    #[test]
    fn the_first_line_of_an_answer_reads_without_its_markdown() {
        let t = tempfile::tempdir().unwrap();
        add(t.path(), "Can we run it ourselves?", "- **Yes**, from the [[Team plan]].\nMore below.", "").unwrap();
        assert_eq!(folder(t.path())[0].first_line(), "Yes, from the Team plan.");
    }

    #[test]
    fn questions_in_the_metadata_make_the_whole_file_one_answer() {
        let (_t, p) = file("Self-hosting.md", "---\ntags: [sales]\nquestions:\n  - \"Can we host it ourselves?\"\n  - 'Kan vi drifte det selv?'\n  - Is there an on-premises version?\nowner: Sam\n---\n\nYes, from the Team plan.\n\n## What about backups?\nYours to run.\n");
        let e = read(&p);
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].questions, ["Can we host it ourselves?", "Kan vi drifte det selv?", "Is there an on-premises version?"]);
        assert_eq!(e[0].answer, "Yes, from the Team plan.\n\n## What about backups?\nYours to run.");
        assert_eq!(e[0].link, "Self-hosting");
        assert!(e[0].answered());
    }

    #[test]
    fn metadata_may_hold_one_question_or_a_list_on_one_line() {
        let (_t, p) = file("a.md", "---\nquestions: What does it cost?\n---\n99\n");
        assert_eq!(read(&p)[0].questions, ["What does it cost?"]);
        let (_t, p) = file("a.md", "---\nquestions: [\"Price, per seat?\", How much?]\n---\n99\n");
        assert_eq!(read(&p)[0].questions, ["Price, per seat?", "How much?"]);
        let (_t, p) = file("a.md", "---\r\nquestions:\r\n- How much?\r\n---\r\n99\r\n");
        assert_eq!((read(&p)[0].questions[0].as_str(), read(&p)[0].answer.as_str()), ("How much?", "99"));
    }

    #[test]
    fn headings_that_ask_something_each_have_their_own_answer() {
        let (_t, p) = file("Pricing.md", "# Pricing\nintro\n\n## What does it cost?\n## Hva koster det?\n99 a month.\n### Discounts\n15% a year.\n\n## Is there a trial?\n\n# Legal\nnot an answer\n\n## Who owns the data?\n```\n# is this a question?\n```\nYou do.\n");
        let e = read(&p);
        assert_eq!(e.len(), 3);
        assert_eq!(e[0].questions, ["What does it cost?", "Hva koster det?"]);
        assert_eq!(e[0].answer, "99 a month.\n### Discounts\n15% a year.");
        assert_eq!(e[0].link, "Pricing#What does it cost?");
        assert_eq!(e[1].questions, ["Is there a trial?"]);
        assert!(!e[1].answered());
        assert_eq!(e[2].answer, "```\n# is this a question?\n```\nYou do.");
    }

    #[test]
    fn otherwise_the_file_name_is_the_question() {
        let (_t, p) = file("Notice period.md", "Three months.\n");
        assert_eq!((read(&p)[0].questions[0].as_str(), read(&p)[0].answer.as_str()), ("Notice period", "Three months."));
    }

    #[test]
    fn the_folder_is_read_with_its_subfolders_and_a_missing_one_is_empty() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir_all(t.path().join("Sales")).unwrap();
        fs::write(t.path().join("Sales/a.md"), "x").unwrap();
        fs::write(t.path().join("b.md"), "y").unwrap();
        fs::write(t.path().join("c.txt"), "z").unwrap();
        assert_eq!(folder(t.path()).len(), 2);
        assert!(folder(&t.path().join("none")).is_empty());
    }

    #[test]
    fn a_meetings_questions_come_with_what_was_said_next_by_somebody_else() {
        let mut dropped = seg("Sam", Kind::Other, "Never mind that.");
        dropped.keep = false;
        let s = [seg("Kari", Kind::Question, "How long is the notice period?"), dropped, seg("Kari", Kind::Other, "I forget."),
                 seg("Lina", Kind::Other, "Three months."), seg("Lina", Kind::Other, "From the first."), seg("Sam", Kind::Other, "Good."),
                 seg("Sam", Kind::Question, "Do you support single sign-on?"), seg("Kari", Kind::Question, "And what does it cost then?"), seg("Sam", Kind::Other, "99.")];
        let a = asked_in(&s);
        assert_eq!(a.len(), 3);
        assert_eq!((a[0].question.as_str(), a[0].by.as_str()), ("How long is the notice period?", "Kari"));
        assert_eq!(a[0].said, Some(Said { by: "Lina".into(), text: "Three months. From the first.".into() }));
        assert!(a[1].said.is_none(), "a new question is not an answer");
        assert_eq!(a[2].said.as_ref().unwrap().text, "99.");
    }

    #[test]
    fn only_the_question_is_kept_of_what_was_said_around_it() {
        let asked = |text: &str| asked_in(&[seg("Kari", Kind::Question, text)]).remove(0).question;
        assert_eq!(asked("Great. And the free trial, should it stay at 14.5 days? "), "And the free trial, should it stay at 14.5 days?");
        assert_eq!(asked("Fine! Can we host it ourselves? And what does that cost?"), "Can we host it ourselves? And what does that cost?");
        assert_eq!(asked("so what does it cost"), "so what does it cost");
    }

    #[test]
    fn a_question_of_a_word_or_two_is_not_worth_listing() {
        let s = [seg("Kari", Kind::Question, "Right?"), seg("Sam", Kind::Question, "Sorry, what?"), seg("Kari", Kind::Question, "Hva koster det?"), seg("Sam", Kind::Other, "99.")];
        let a = asked_in(&s);
        assert_eq!(a.iter().map(|a| a.question.as_str()).collect::<Vec<_>>(), ["Hva koster det?"]);
        assert_eq!(a[0].said.as_ref().unwrap().text, "99.");
    }

    #[test]
    fn a_dropped_question_is_not_listed_and_the_same_one_only_once() {
        let mut dropped = seg("Kari", Kind::Question, "Is this thing on?");
        dropped.keep = false;
        let s = [dropped, seg("Kari", Kind::Question, "What does it cost?"), seg("Sam", Kind::Question, "what does it cost"), seg("Kari", Kind::Other, "99.")];
        let a = asked_in(&s);
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].said.as_ref().unwrap().text, "99.", "the answer given the second time counts");
    }

    #[test]
    fn a_saved_meeting_lists_its_questions_with_what_the_folder_has() {
        let t = tempfile::tempdir().unwrap();
        let (vault, dir) = (t.path().join("vault"), t.path().join("vault/Q&A"));
        fs::create_dir_all(&vault).unwrap();
        let mut s = crate::Store::open(&t.path().join("data"), &vault).unwrap();
        s.start("Sync").unwrap();
        for (by, text, lang) in [("Kari", "Can we host it ourselves?", "en"), ("Sam", "Yes, from the Team plan.", "en"), ("Kari", "Is anybody else cold in here?", "en"),
                                 ("Kari", "Hvor lang er oppsigelsestiden da?", "no"), ("Lina", "Tre måneder.", "no"), ("Kari", "Do you support single sign-on?", "en")] {
            s.engine_event(crate::EngineEvent::Segment { at: 61.0, chan: Channel::System, speaker: by.into(), text: text.into(), lang: lang.into() }).unwrap();
        }
        s.toggle_keep(2).unwrap();
        s.stop().unwrap();
        let note = s.save().unwrap();
        add(&dir, "Can we host it ourselves?", "Yes.", "").unwrap();
        add(&dir, "Do you support single sign-on?", "", "").unwrap();

        let l = of_meeting(&note, &dir).unwrap();
        let seen: Vec<(&str, Option<&str>, Option<bool>)> = l.iter().map(|l| (l.asked.question.as_str(), l.asked.said.as_ref().map(|s| s.text.as_str()), l.entry.as_ref().map(Entry::answered))).collect();
        assert_eq!(seen, [
            ("Can we host it ourselves?", Some("Yes, from the Team plan."), Some(true)),
            ("Hvor lang er oppsigelsestiden da?", Some("Tre måneder."), None),
            ("Do you support single sign-on?", None, Some(false)),
        ]);
        assert_eq!((l[1].asked.by.as_str(), l[1].asked.at), ("Kari", 61.0));
        // The same list is in the note, for whoever reads it there.
        let text = fs::read_to_string(&note).unwrap();
        assert!(text.contains("## Questions\n\n- Can we host it ourselves? (**Kari**, 01:01)\n  - Yes, from the Team plan. (**Sam**)\n- Hvor lang"), "{text}");
        assert!(text.contains("- Do you support single sign-on? (**Kari**, 01:01)\n"), "{text}");
        assert!(!text.contains("cold in here"));
        assert!(!text.contains("- Question: "), "a question is listed once");
    }

    #[test]
    fn not_knowing_is_no_answer_to_keep() {
        for said in ["Good question, I am not sure.", "I don't know.", "No idea, sorry!", "Hmm. Not sure.", "Godt spørsmål, det vet jeg ikke.", "Jeg er usikker."] { assert!(knows_not(said), "{said}") }
        for said in ["Yes, from the Team plan.", "Not sure, but I think it is two months for everyone.", "I don't know. Kari said three months, though.", "Vi vet ikke mer enn at det er 20 prosent.", "Tre måneder.", ""] { assert!(!knows_not(said), "{said}") }
    }

    #[test]
    fn adding_writes_a_file_that_reads_back() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("Q&A");
        let p = add(&dir, "What's the \"list\" price / seat?", "99 a month.", "2026-12-17 Pricing sync").unwrap();
        assert!(p.starts_with(&dir));
        let e = read(&p);
        assert_eq!((e[0].questions[0].as_str(), e[0].answer.as_str()), ("What's the \"list\" price / seat?", "99 a month."));
        assert!(fs::read_to_string(&p).unwrap().contains("asked: \"[[2026-12-17 Pricing sync]]\""));
    }

    #[test]
    fn adding_never_replaces_an_answer() {
        let t = tempfile::tempdir().unwrap();
        let p = add(t.path(), "How much?", "99", "m").unwrap();
        let before = fs::read_to_string(&p).unwrap();
        assert_eq!(add(t.path(), "how much", "5", "m").unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&p).unwrap(), before);
        // A different question that would get the same file name gets a file of its own.
        fs::write(t.path().join("Who- me.md"), "---\nquestions: Something else?\n---\nkeep\n").unwrap();
        let q = add(t.path(), "Who: me?", "you", "m").unwrap();
        assert_ne!(q, t.path().join("Who- me.md"));
        assert_eq!(read(&t.path().join("Who- me.md"))[0].answer, "keep");
    }

    #[test]
    fn an_open_question_is_filled_in_where_it_stands() {
        let t = tempfile::tempdir().unwrap();
        let p = add(t.path(), "Single sign-on?", "", "m").unwrap();
        assert!(!read(&p)[0].answered());
        assert_eq!(add(t.path(), "Single sign-on?", "Yes.", "m2").unwrap(), p);
        assert_eq!(read(&p)[0].answer, "Yes.");
        let shared = t.path().join("Shared.md");
        fs::write(&shared, "## Is there a trial?\n\n## Who owns it?\nYou do.\n").unwrap();
        assert_eq!(add(t.path(), "Is there a trial?", "14 days.", "m").unwrap(), shared);
        let e = read(&shared);
        assert_eq!((e[0].answer.as_str(), e[1].answer.as_str()), ("14 days.", "You do."));
    }
}
