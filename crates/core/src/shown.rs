//! How a line of a note reads when it is shown outside an editor, as in the
//! search results: the words, which of them are bold, and whether it is a task.
use crate::checklist::{box_mark, quoted, talked_mark};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run { pub text: String, pub bold: bool }

/// `done` is set for a task, which the apps show with a checkbox before the words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown { pub done: Option<bool>, pub runs: Vec<Run> }

pub fn shown(line: &str) -> Shown {
    let (mut runs, said, task) = (vec![], words(line), box_mark(line.trim()));
    // The page draws an icon where an item's line says it came up.  Here its moment is set
    // off with a dot: the mark itself is a character, and reads as nothing.
    match (task.is_some() || quoted(line).is_some()).then(|| talked_mark(said)).flatten() {
        Some((from, to)) => { inline(&said[..from], false, &mut runs); push(" \u{b7} ", false, &mut runs); inline(&said[to..], false, &mut runs) }
        None => inline(said, false, &mut runs),
    }
    Shown { done: task.map(|t| t.done), runs }
}

/// The line without its box, heading, quote or bullet marker, to put inside
/// another line.  A number stays: it says something.
pub fn words(line: &str) -> &str {
    let line = line.trim();
    if let Some(task) = box_mark(line) { return &line[task.to..] }
    let heading = line.trim_start_matches('#');
    if heading.len() < line.len() && heading.starts_with(' ') { return heading.trim_start() }
    ["> ", "- ", "* ", "+ "].iter().find_map(|m| line.strip_prefix(m)).map_or(line, str::trim_start)
}

fn push(text: &str, bold: bool, out: &mut Vec<Run>) {
    if text.is_empty() { return }
    match out.last_mut() {
        Some(run) if run.bold == bold => run.text.push_str(text),
        _ => out.push(Run { text: text.to_string(), bold }),
    }
}

/// What is between `open` at the start of `s` and the next `close`, and what follows.
fn between<'a>(s: &'a str, open: &str, close: &str) -> Option<(&'a str, &'a str)> {
    s.strip_prefix(open)?.split_once(close).filter(|(inner, _)| !inner.trim().is_empty())
}

/// Words between single `*` or `_`.  Neither counts next to a space, and `_` not inside a word.
fn emphasis(s: &str, before: Option<char>) -> Option<(&str, &str)> {
    let mark = if s.starts_with('*') { "*" } else { "_" };
    let (inner, rest) = between(s, mark, mark)?;
    let in_a_word = mark == "_" && [before, rest.chars().next()].into_iter().flatten().any(char::is_alphanumeric);
    let loose = inner.starts_with(char::is_whitespace) || inner.ends_with(char::is_whitespace);
    (!in_a_word && !loose).then_some((inner, rest))
}

fn inline(mut s: &str, bold: bool, out: &mut Vec<Run>) {
    let mut before = None;
    while let Some(c) = s.chars().next() {
        s = if let Some((words, rest)) = between(s, "**", "**") {
            inline(words, true, out);
            rest
        } else if let Some((code, rest)) = between(s, "`", "`") {
            push(code, bold, out);
            rest
        } else if let Some((note, rest)) = between(s, "[[", "]]") {
            push(note.split_once('|').map_or(note, |(_, name)| name), bold, out);
            rest
        } else if let Some((name, rest)) = between(s, "[", "](").and_then(|(name, rest)| Some((name, rest.split_once(')')?.1))) {
            push(name, bold, out);
            rest
        } else if let Some((words, rest)) = emphasis(s, before) {
            inline(words, bold, out);
            rest
        } else {
            let (one, rest) = s.split_at(c.len_utf8());
            push(one, bold, out);
            rest
        };
        before = Some(c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The runs as one string, with bold words in angle brackets.
    fn read(line: &str) -> String {
        shown(line).runs.iter().map(|r| if r.bold { format!("<{}>", r.text) } else { r.text.clone() }).collect()
    }

    #[test]
    fn markers_at_the_start_of_a_line_are_not_shown() {
        assert_eq!(read("- Anna sends the draft"), "Anna sends the draft");
        assert_eq!(read("## Decisions"), "Decisions");
        assert_eq!(read("> quoted"), "quoted");
        assert_eq!(read("2. second"), "2. second");
        assert_eq!(read("#tag and -5 degrees"), "#tag and -5 degrees");
    }

    #[test]
    fn a_task_is_its_words_and_whether_it_is_done() {
        for (line, done, words) in [
            ("- [ ] Annual discount", Some(false), "Annual discount"),
            ("  - [x] **Annual** discount ✓ 02:20", Some(true), "<Annual> discount ✓ 02:20"),
            ("1. [ ] First", Some(false), "First"),
            ("- Annual discount", None, "Annual discount"),
        ] {
            assert_eq!((shown(line).done, read(line).as_str()), (done, words));
        }
    }

    #[test]
    fn the_mark_of_what_came_up_is_an_icon_on_the_page_and_a_dot_here() {
        assert_eq!(read("- [ ] Pricing 💬 [[2026-12-18 Weekly transcript#^t-0126|01:26]]"), "Pricing · 01:26");
        assert_eq!(read("  > Lina signs it, I think. 💬 Kari 12:04"), "Lina signs it, I think. · Kari 12:04");
        assert_eq!(read("1. [ ] **Budget** ✓? 01:00"), "<Budget> · 01:00");
        // A tick is read as a tick, and a bubble somebody typed is theirs.
        assert_eq!(read("- [x] pricing ✓ Lina 12:40"), "pricing ✓ Lina 12:40");
        for line in ["plain 💬 12:40", "- [ ] I 💬 you", "- [ ] 💬 12:40 and more"] { assert_eq!(read(line), words(line)) }
    }

    #[test]
    fn a_line_put_inside_another_brings_only_its_words() {
        assert_eq!(words("- [x] Tomas: ask **finance**"), "Tomas: ask **finance**");
        assert_eq!(words("  - [[Anna]] agreed"), "[[Anna]] agreed");
    }

    #[test]
    fn words_keep_their_weight_and_lose_their_marks() {
        assert_eq!(read("- **Discount:** at most *15%*."), "<Discount:> at most 15%.");
        assert_eq!(read("**Me** (00:04): Okay"), "<Me> (00:04): Okay");
        assert_eq!(read("**see [[Anna Berg|Anna]]**"), "<see Anna>");
        assert_eq!(read("run `a*b*c` _now_"), "run a*b*c now");
        assert_eq!(read("[[Pricing page]] and [the site](https://example.com)"), "Pricing page and the site");
    }

    #[test]
    fn marks_that_are_only_text_stay() {
        for line in ["2 * 3 * 4", "snake_case_name", "**open", "a [note] here", "[[half", "blåbær ** og * mer", "****", "[] ()", ""] {
            assert_eq!(read(line), line);
        }
    }
}
