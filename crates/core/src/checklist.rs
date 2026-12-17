//! Markdown task lines in the notepad (`- [ ] ask about pricing`): finding
//! them, ticking one, and telling which boxes the user changed.  Plain text
//! functions; the rules about who may tick what live in [`crate::Store`].

use std::collections::BTreeMap;

/// One task line.  `line` is its index in the notes (0-based); `words` is
/// what it says, without the box and without an automatic tick's time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item { pub line: usize, pub words: String, pub done: bool }

/// A line with a box: where the list marker starts and the box character is,
/// whether it is ticked, and the text after the box.
struct Task<'a> { marker: usize, at: usize, done: bool, rest: &'a str }

/// A line that starts with a box, also one with nothing after it yet.
fn boxed(line: &str) -> Option<Task<'_>> {
    let body = line.trim_start();
    let indent = line.len() - body.len();
    let marker = if body.starts_with(['-', '*', '+']) { 1 } else {
        let digits = body.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 || body.as_bytes().get(digits) != Some(&b'.') { return None }
        digits + 1
    };
    let after = &body[marker..];
    let mark = after.strip_prefix(" [")?;
    let done = match mark.as_bytes().first()? { b' ' => false, b'x' | b'X' => true, _ => return None };
    let rest = mark[1..].strip_prefix("] ")?;
    Some(Task { marker: indent, at: indent + marker + 2, done, rest })
}

/// A task line: a box with words after it.
fn task(line: &str) -> Option<Task<'_>> { boxed(line).filter(|t| !t.rest.trim().is_empty()) }

/// The part of a line an editor shows as a checkbox: the bytes `from..to`
/// (`- [ ] `, or only `[ ] ` after a number).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoxMark { pub from: usize, pub to: usize, pub done: bool }

pub fn box_mark(line: &str) -> Option<BoxMark> {
    let t = boxed(line)?;
    let numbered = line.as_bytes()[t.marker].is_ascii_digit();
    Some(BoxMark { from: if numbered { t.at - 1 } else { t.marker }, to: line.len() - t.rest.len(), done: t.done })
}

/// A ` ✓ 12:40` or ` ✓ [[...]]` the checker added at the end of a line, if any: where it starts.
fn tick_suffix(rest: &str) -> Option<usize> {
    let at = rest.rfind(" ✓ ")?;
    let tail = rest[at + " ✓ ".len()..].trim_end();
    let clock = tail.split_once(':').is_some_and(|(m, s)| !m.is_empty() && m.bytes().all(|b| b.is_ascii_digit()) && s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit()));
    let link = tail.starts_with("[[") && tail.ends_with("]]");
    (clock || link).then_some(at)
}

fn words_of(rest: &str) -> String {
    let end = tick_suffix(rest).unwrap_or(rest.len());
    rest[..end].trim().to_string()
}

/// Each line without its ending, and the ending (`\n`, `\r\n` or nothing).
fn lines(notes: &str) -> impl Iterator<Item = (&str, &str)> {
    notes.split_inclusive('\n').map(|l| {
        let content = l.trim_end_matches(['\n', '\r']);
        (content, &l[content.len()..])
    })
}

/// Every line of the notes as the spec sees it: its words, its box
/// (`"none"`, `"open"` or `"done"`), and whether it ends in an automatic tick's time.
pub fn lines_seen(notes: &str) -> Vec<(String, &'static str, bool)> {
    lines(notes).map(|(content, _)| match task(content) {
        Some(t) => (words_of(t.rest), if t.done { "done" } else { "open" }, tick_suffix(t.rest).is_some()),
        None => (content.trim_end().to_string(), "none", false),
    }).collect()
}

/// Every task line in the notes, in order.
pub fn items(notes: &str) -> Vec<Item> {
    lines(notes).enumerate()
        .filter_map(|(line, (content, _))| task(content).map(|t| Item { line, words: words_of(t.rest), done: t.done }))
        .collect()
}

/// The words of the boxes the user changed between two versions of the
/// notes: ticked or unticked, or a new line typed already ticked.  Items
/// with the same words are paired in order (the second with the second), and
/// each changed item is named once.
pub fn user_changes(before: &str, after: &str) -> Vec<String> {
    let was = items(before);
    let mut seen: Vec<(String, usize)> = vec![];
    let mut changed: Vec<String> = vec![];
    for now in items(after) {
        let k = match seen.iter_mut().find(|(w, _)| *w == now.words) { Some((_, n)) => { *n += 1; *n - 1 } None => { seen.push((now.words.clone(), 1)); 0 } };
        let differs = match was.iter().filter(|w| w.words == now.words).nth(k) { Some(w) => w.done != now.done, None => now.done };
        if differs && !changed.contains(&now.words) { changed.push(now.words) }
    }
    changed
}

/// Tick the first open item that says `words`, adding ` ✓ {at}`.  Returns
/// its line and the new notes; every other byte stays as it was.
pub fn tick(notes: &str, words: &str, at: &str) -> Option<(usize, String)> {
    let mut found = None;
    let mut out = String::with_capacity(notes.len() + 12);
    for (i, (content, end)) in lines(notes).enumerate() {
        match task(content) {
            Some(t) if found.is_none() && !t.done && words_of(t.rest) == words => {
                found = Some(i);
                out.push_str(&content[..t.at]);
                out.push('x');
                out.push_str(content[t.at + 1..].trim_end());
                out.push_str(&format!(" ✓ {at}"));
            }
            _ => out.push_str(content),
        }
        out.push_str(end);
    }
    found.map(|i| (i, out))
}

/// The user ticks or unticks a line by hand (a key or a click).  Unticking
/// takes away the time the checker added; a line with no box gets one.
pub fn toggle_line(line: &str) -> String {
    if let Some(t) = boxed(line) {
        let head = &line[..t.at];
        return if t.done {
            let end = tick_suffix(t.rest).unwrap_or(t.rest.len());
            format!("{head} ] {}", t.rest[..end].trim_end())
        } else {
            format!("{head}x{}", &line[t.at + 1..])
        };
    }
    let body = line.trim_start();
    let indent = &line[..line.len() - body.len()];
    match body.strip_prefix(['-', '*', '+']).and_then(|r| r.strip_prefix(' ')) {
        Some(rest) => format!("{indent}{} [ ] {rest}", &body[..1]),
        None => format!("{indent}- [ ] {body}"),
    }
}

/// For saving: a ticked item's ` ✓ 12:40` becomes ` ✓ {link}` when its words are in `links`.
pub fn link_ticks(notes: &str, links: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(notes.len());
    for (content, end) in lines(notes) {
        let linked = task(content).filter(|t| t.done).and_then(|t| {
            let at = tick_suffix(t.rest)?;
            let link = links.get(&words_of(t.rest))?;
            if t.rest[at..].contains("[[") { return None }
            let start = content.len() - t.rest.len() + at;
            Some(format!("{} ✓ {link}", &content[..start]))
        });
        out.push_str(linked.as_deref().unwrap_or(content));
        out.push_str(end);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(line: usize, words: &str, done: bool) -> Item { Item { line, words: words.into(), done } }

    #[test]
    fn finds_task_lines_in_every_list_style() {
        let notes = "# Agenda\n- [ ] pricing\n* [x] roadmap\n  + [X] hiring\n3. [ ] budget\n- a plain bullet\nwe said [ ] in text\n-[ ] no space\n";
        assert_eq!(items(notes), vec![item(1, "pricing", false), item(2, "roadmap", true), item(3, "hiring", true), item(4, "budget", false)]);
    }

    #[test]
    fn words_leave_out_the_tick_time_and_link() {
        let notes = "- [x] pricing ✓ 12:40\n- [x] roadmap ✓ [[2026-12-16 Sync transcript#^t-1240|12:40]]\n- [x] a ✓ mark the user typed\n";
        let words: Vec<String> = items(notes).into_iter().map(|i| i.words).collect();
        assert_eq!(words, ["pricing", "roadmap", "a ✓ mark the user typed"]);
    }

    #[test]
    fn ticking_changes_only_the_box_and_adds_the_time() {
        let notes = "Intro\r\n- [ ] pricing\r\n- [ ] roadmap";
        assert_eq!(tick(notes, "pricing", "12:40"), Some((1, "Intro\r\n- [x] pricing ✓ 12:40\r\n- [ ] roadmap".to_string())));
        assert_eq!(tick(notes, "roadmap", "00:05"), Some((2, "Intro\r\n- [ ] pricing\r\n- [x] roadmap ✓ 00:05".to_string())));
        assert_eq!(tick("  1. [ ] budget\n", "budget", "01:00"), Some((0, "  1. [x] budget ✓ 01:00\n".to_string())));
    }

    #[test]
    fn ticking_takes_the_first_open_one_of_two_alike() {
        let notes = "- [x] pricing\n- [ ] pricing\n- [ ] pricing\n";
        assert_eq!(tick(notes, "pricing", "02:00"), Some((1, "- [x] pricing\n- [x] pricing ✓ 02:00\n- [ ] pricing\n".to_string())));
    }

    #[test]
    fn a_done_or_missing_item_is_not_ticked() {
        assert_eq!(tick("- [x] pricing\n", "pricing", "01:00"), None);
        assert_eq!(tick("- [ ] pricing\n", "roadmap", "01:00"), None);
        assert_eq!(tick("pricing\n", "pricing", "01:00"), None);
    }

    #[test]
    fn a_changed_box_is_the_users() {
        // Unticked, deleting the time the checker had added.
        assert_eq!(user_changes("- [x] pricing ✓ 00:01\n", "- [ ] pricing\n"), ["pricing"]);
        // Ticked by hand.
        assert_eq!(user_changes("- [ ] roadmap\n", "- [x] roadmap\n"), ["roadmap"]);
        // A new line typed already done.
        assert_eq!(user_changes("", "- [x] hiring\n"), ["hiring"]);
        // Typed open, or words edited with the box left alone: nothing of the user's.
        assert!(user_changes("", "- [ ] budget\n").is_empty());
        assert!(user_changes("- [x] pricing ✓ 00:01\n", "- [x] pricing ✓ 00:01\nmore\n").is_empty());
        // Two items alike are paired in order: typing elsewhere changes neither box.
        assert!(user_changes("- [x] pricing ✓ 00:01\n- [ ] pricing\n", "- [x] pricing ✓ 00:01\n- [ ] pricing\nmore\n").is_empty());
        // And one changed box is named once.
        assert_eq!(user_changes("- [x] pricing\n- [ ] pricing\n", "- [ ] pricing\n- [ ] pricing\n"), ["pricing"]);
    }

    #[test]
    fn toggling_by_hand_flips_the_box_or_makes_the_line_a_task() {
        assert_eq!(toggle_line("- [ ] pricing"), "- [x] pricing");
        assert_eq!(toggle_line("  1. [X] budget"), "  1. [ ] budget");
        // Unticking an automatic tick takes its time away too.
        assert_eq!(toggle_line("- [x] pricing ✓ 12:40"), "- [ ] pricing");
        assert_eq!(toggle_line("- a bullet"), "- [ ] a bullet");
        assert_eq!(toggle_line("  plain words"), "  - [ ] plain words");
        assert_eq!(toggle_line(""), "- [ ] ");
    }

    #[test]
    fn an_empty_item_has_a_box_to_tick_but_is_no_item_yet() {
        assert_eq!(toggle_line("- [ ] "), "- [x] ");
        assert_eq!(toggle_line("- [x] "), "- [ ] ");
        assert!(items("- [ ] \n").is_empty());
    }

    #[test]
    fn an_editor_knows_which_bytes_the_box_stands_for() {
        let mark = |from, to, done| Some(BoxMark { from, to, done });
        assert_eq!(box_mark("- [ ] pricing"), mark(0, 6, false));
        assert_eq!(box_mark("  * [X] roadmap"), mark(2, 8, true));
        // A number says something, so only its box is replaced.
        assert_eq!(box_mark("10. [x] budget"), mark(4, 8, true));
        // The box is there as soon as it is typed.
        assert_eq!(box_mark("- [ ] "), mark(0, 6, false));
        for plain in ["", "- [ ]", "- pricing", "-[ ] pricing", "we said [ ] in text", "- [?] pricing"] { assert_eq!(box_mark(plain), None, "{plain}") }
    }

    #[test]
    fn saved_ticks_link_to_the_transcript() {
        let links = BTreeMap::from([("pricing".to_string(), "[[Sync transcript#^t-0001|00:01]]".to_string())]);
        let notes = "- [x] pricing ✓ 00:01\n- [x] roadmap ✓ 00:02\n- [x] hiring\n";
        assert_eq!(link_ticks(notes, &links), "- [x] pricing ✓ [[Sync transcript#^t-0001|00:01]]\n- [x] roadmap ✓ 00:02\n- [x] hiring\n");
    }
}
