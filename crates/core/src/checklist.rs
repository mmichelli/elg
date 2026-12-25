//! Markdown task lines in the notepad (`- [ ] ask about pricing`): finding
//! them, noting when one was talked about, and telling which boxes the user changed.  Plain text
//! functions; the rules about who may tick what live in [`crate::Store`].

use std::collections::BTreeMap;

/// One task line.  `line` is its index in the notes (0-based); `words` is
/// what it says, without the box and without `at`: who talked about it
/// and when (`Lina 12:40`), as the checker noted after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item { pub line: usize, pub words: String, pub done: bool, pub at: Option<String> }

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

/// A meeting time: `12:40`, past the hour `1:42:40`, or `102:40` as Elg wrote that before.
fn is_clock(s: &str) -> bool { crate::seconds(s).is_some() }

/// What stands before the moment of an item the user ticked, and of one that was only talked about.
const SETTLED: &str = " ✓ ";
pub(crate) const TALKED: &str = " 💬 ";
/// How Elg 0.2 wrote that: notes written then still read the same.
const TALKED_BEFORE: &str = " ✓? ";

/// The moment noted at the end of a line (` 💬 12:40`, ` ✓ Lina 12:40` or
/// ` ✓ [[...]]`), if any: where it starts, and the moment itself.
pub(crate) fn moment(rest: &str) -> Option<(usize, &str)> {
    let (start, mark) = [SETTLED, TALKED, TALKED_BEFORE].into_iter().filter_map(|m| Some((rest.rfind(m)?, m))).max()?;
    let at = rest[start + mark.len()..].trim_end();
    let clock = at.rsplit(' ').next().is_some_and(is_clock);
    let link = at.starts_with("[[") && at.ends_with("]]");
    (clock || link).then_some((start, at))
}

/// In what stands after a box or a quote's mark: where the mark of something that was only
/// talked about stands, spaces and all, when the line ends with its moment.
pub(crate) fn talked_mark(rest: &str) -> Option<(usize, usize)> {
    let start = moment(rest)?.0;
    [TALKED, TALKED_BEFORE].into_iter().find(|mark| rest[start..].starts_with(mark)).map(|mark| (start, start + mark.len()))
}

/// Whether a line is an item that is done.
pub(crate) fn ticked(line: &str) -> bool { boxed(line).is_some_and(|t| t.done) }

/// What a quoted line says: the words after `> `.
pub(crate) fn quoted(line: &str) -> Option<&str> { line.trim_start().strip_prefix("> ") }

/// Where in a line the moment noted at its end stands, mark and all (` 💬
/// Lina 12:40`), for an editor that sets it apart from the words: the bytes
/// `from..to`.
pub fn moment_span(line: &str) -> Option<(usize, usize)> {
    let rest = boxed(line).map(|t| t.rest).or_else(|| quoted(line))?;
    let from = line.len() - rest.len() + moment(rest)?.0;
    Some((from, line.trim_end().len()))
}

/// What a line says after its box, without a moment at its end.
fn words_of(rest: &str) -> &str { rest[..moment(rest).map_or(rest.len(), |m| m.0)].trim() }

/// Each line without its ending, and the ending (`\n`, `\r\n` or nothing).
/// A line inside a code block comes as `""`: what is written there is an
/// example, not an item, and it is put back from `end`'s line as it was.
fn lines(notes: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut fenced = in_code(notes);
    notes.split_inclusive('\n').map(move |l| {
        let content = l.trim_end_matches(['\n', '\r']);
        if fenced.next().unwrap_or(false) { ("", l) } else { (content, &l[content.len()..]) }
    })
}

/// For each line of `text`, whether it is inside a fenced code block (``` or ~~~),
/// fences included.
pub fn in_code(text: &str) -> impl Iterator<Item = bool> + '_ {
    let mut open: Option<char> = None;
    text.split_inclusive('\n').map(move |l| {
        let fence = ['`', '~'].into_iter().find(|&c| l.trim_start().starts_with(&c.to_string().repeat(3)));
        match (open, fence) {
            (None, Some(c)) => { open = Some(c); true }
            (Some(o), Some(c)) if o == c => { open = None; true }
            (o, _) => o.is_some(),
        }
    })
}

/// Every line of the notes as the spec sees it: its words, its box
/// (`"none"`, `"open"` or `"done"`), and whether it ends in a moment the checker noted.
pub fn lines_seen(notes: &str) -> Vec<(String, &'static str, bool)> {
    lines(notes).map(|(content, _)| match task(content) {
        Some(t) => (words_of(t.rest).to_string(), if t.done { "done" } else { "open" }, moment(t.rest).is_some()),
        None => (content.trim_end().to_string(), "none", false),
    }).collect()
}

/// Every task line in the notes, in order.
pub fn items(notes: &str) -> Vec<Item> {
    lines(notes).enumerate()
        .filter_map(|(line, (content, _))| task(content).map(|t| Item { line, words: words_of(t.rest).into(), done: t.done, at: moment(t.rest).map(|m| m.1.into()) }))
        .collect()
}

/// The notes with every line of an agenda made into a box: plain lines,
/// bullets and numbered points alike.  Headings, quotes, empty lines and
/// lines that already have a box stay as they are.
pub fn as_boxes(notes: &str) -> String {
    notes.split('\n').zip(in_code(notes).chain(std::iter::repeat(false))).map(|(line, code)| {
        let body = line.trim_start();
        if code { return line.to_string() }
        let numbered = body.split_once(". ").filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        if body.is_empty() || body.starts_with(['#', '>', '|', '`']) || box_mark(line).is_some() { line.to_string() }
        else if let Some((n, rest)) = numbered { format!("{}{n}. [ ] {rest}", &line[..line.len() - body.len()]) }
        else { toggle_line(line) }
    }).collect::<Vec<_>>().join("\n")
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

/// Note after the first open item that says `words` that it was talked about
/// `at` that moment.  The box stays open.  Returns its line and the new
/// notes; every other byte stays as it was.  `None` when there is no such
/// item, or it has a moment already: the first one stays.
pub fn note_talk(notes: &str, words: &str, at: &str) -> Option<(usize, String)> {
    if items(notes).iter().any(|i| i.words == words && !i.done && i.at.is_some()) { return None }
    let mut found = None;
    let mut out = String::with_capacity(notes.len() + 12);
    for (i, (content, end)) in lines(notes).enumerate() {
        match task(content) {
            Some(t) if found.is_none() && !t.done && words_of(t.rest) == words => {
                found = Some(i);
                out.push_str(content.trim_end());
                out.push_str(&format!("{TALKED}{at}"));
            }
            _ => out.push_str(content),
        }
        out.push_str(end);
    }
    found.map(|i| (i, out))
}

/// The user ticks or unticks a line by hand (a key or a click).  Ticking an
/// item with a suggested moment confirms it; unticking takes the moment away.
/// A line with no box gets one, and a box with nothing written in it goes.
pub fn toggle_line(line: &str) -> String {
    if let Some(t) = boxed(line) {
        let head = &line[..t.at];
        // An empty box, as Enter leaves one: the key takes it away again.
        if !t.done && t.rest.trim().is_empty() { return line[..line.len() - line.trim_start().len()].to_string() }
        return match (t.done, moment(t.rest)) {
            (true, noted) => format!("{head} ] {}", t.rest[..noted.map_or(t.rest.len(), |m| m.0)].trim_end()),
            (false, Some((start, at))) => format!("{head}x] {}{SETTLED}{at}", &t.rest[..start]),
            (false, None) => format!("{head}x{}", &line[t.at + 1..]),
        };
    }
    let body = line.trim_start();
    let indent = &line[..line.len() - body.len()];
    match body.strip_prefix(['-', '*', '+']).and_then(|r| r.strip_prefix(' ')) {
        Some(rest) => format!("{indent}{} [ ] {rest}", &body[..1]),
        None => format!("{indent}- [ ] {body}"),
    }
}

/// What Enter does at the end of a list line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NextLine {
    /// A new line that starts with this.
    Item(String),
    /// Nothing was written after the marker: it goes away, and the list ends.
    End,
}

/// What Enter does after `line`: `None` for a line that is in no list.
pub fn next_line(line: &str) -> Option<NextLine> {
    let body = line.trim_start();
    let indent = &line[..line.len() - body.len()];
    let (marker, rest) = body.split_once(' ')?;
    let marker = match marker {
        "-" | "*" | "+" => marker.to_string(),
        // Up to three digits: a line that starts with a year is no list.
        _ => format!("{}.", marker.strip_suffix('.').filter(|n| n.len() <= 3)?.parse::<u16>().ok()? + 1),
    };
    let (open_box, words) = match boxed(line) { Some(t) => ("[ ] ", t.rest), None => ("", rest) };
    Some(if words.trim().is_empty() { NextLine::End } else { NextLine::Item(format!("{indent}{marker} {open_box}")) })
}

/// Put the speaker of each cited transcript line beside the moment that cites it.  `said` is who said each line, by its id.
pub fn name_ticks(note: &str, said: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(note.len());
    for (content, end) in lines(note) {
        // Beside an item, and after something quoted from the talk.
        let rest = task(content).map(|t| t.rest).or_else(|| quoted(content));
        let named = rest.and_then(|rest| {
            let cited = moment(rest)?.1;
            let (target, shown) = cited.strip_suffix("]]")?.split_once('|')?;
            let who = said.get(target.rsplit_once("#^")?.1)?;
            let at = shown.rsplit(' ').next().filter(|at| is_clock(at))?;
            Some(format!("{}{target}|{who} {at}]]", &content[..content.trim_end().len() - cited.len()]))
        });
        out.push_str(named.as_deref().unwrap_or(content));
        out.push_str(end);
    }
    out
}

/// Notes written again, with the items that were ticked before ticked again: an open
/// item is ticked when its words are those of one in `ticked`, in small letters and
/// without stops and commas.  Also the ticked words that found no item.
pub fn tick_again(notes: &str, ticked: &[String]) -> (String, Vec<String>) {
    let plain = |s: &str| s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect::<Vec<_>>().join(" ");
    let mut left: Vec<&String> = ticked.iter().collect();
    let mut out = String::with_capacity(notes.len());
    for (content, end) in lines(notes) {
        let found = task(content).filter(|t| !t.done).and_then(|t| left.iter().position(|w| plain(w) == plain(words_of(t.rest))).map(|i| (t.at, i)));
        match found {
            Some((at, i)) => { left.remove(i); out.push_str(&content[..at]); out.push('x'); out.push_str(&content[at + 1..]) }
            None => out.push_str(content),
        }
        out.push_str(end);
    }
    (out, left.into_iter().cloned().collect())
}

/// For saving: the moment beside an item becomes a link when its words are in `links`.
pub fn link_ticks(notes: &str, links: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(notes.len());
    for (content, end) in lines(notes) {
        let linked = task(content).and_then(|t| {
            let (start, at) = moment(t.rest)?;
            let link = links.get(words_of(t.rest))?;
            if at.starts_with("[[") { return None }
            let mark = if t.done { SETTLED } else { TALKED };
            Some(format!("{}{mark}{link}", &content[..content.len() - t.rest.len() + start]))
        });
        out.push_str(linked.as_deref().unwrap_or(content));
        out.push_str(end);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_past_the_hour_is_one_as_elg_wrote_it_before_and_as_it_writes_it_now() {
        for at in ["119:18", "1:59:18"] {
            let line = format!("- [x] pricing ✓ Lina {at}");
            assert_eq!(moment(task(&line).unwrap().rest).map(|m| m.1.to_string()), Some(format!("Lina {at}")), "{line}");
            let said = BTreeMap::from([("t-11918".to_string(), "Lina Berg".to_string())]);
            assert_eq!(name_ticks(&format!("- [x] a ✓ [[S transcript#^t-11918|{at}]]\n"), &said), format!("- [x] a ✓ [[S transcript#^t-11918|Lina Berg {at}]]\n"));
        }
    }

    fn item(line: usize, words: &str, done: bool) -> Item { Item { line, words: words.into(), done, at: None } }

    #[test]
    fn a_box_in_a_code_block_is_an_example_and_not_an_item() {
        let notes = "- [ ] Pricing\n```\n- [ ] not an item\n```\n~~~md\n- [x] nor this\n```\nstill inside\n~~~\n- [ ] Launch\n";
        assert_eq!(items(notes).iter().map(|i| i.words.as_str()).collect::<Vec<_>>(), ["Pricing", "Launch"]);
        assert_eq!(items(notes)[1].line, 9);
        assert!(note_talk(notes, "not an item", "12:40").is_none());
        assert!(user_changes(notes, &notes.replace("- [ ] not an item", "- [x] not an item")).is_empty());
        assert_eq!(as_boxes("Agenda\n```\nfn main() {}\n```\nLaunch"), "- [ ] Agenda\n```\nfn main() {}\n```\n- [ ] Launch");
        assert!(lines_seen(notes).iter().filter(|(_, b, _)| *b != "none").count() == 2);
    }

    #[test]
    fn the_moment_at_the_end_of_an_item_is_found_for_the_editor() {
        let line = "- [ ] Pricing tiers 💬 Lina 12:40";
        assert_eq!(moment_span(line).map(|(a, b)| &line[a..b]), Some(" 💬 Lina 12:40"));
        assert_eq!(moment_span("- [x] done ✓ Me 01:11").map(|(a, _)| a), Some("- [x] done".len()));
        assert_eq!(moment_span("- [ ] nothing yet"), None);
        assert_eq!(moment_span("plain 💬 12:40"), None);
        assert_eq!(moment_span("  > what Lina said 💬 Lina 12:40").map(|(a, _)| a), Some("  > what Lina said".len()));
    }

    #[test]
    fn a_box_with_nothing_written_in_it_is_taken_away_not_ticked() {
        // Enter after a checkbox line starts the next box; the same key on it, before a word is typed, means "no box here".
        assert_eq!(toggle_line("- [ ] "), "");
        assert_eq!(toggle_line("  * [ ] "), "  ");
        assert_eq!(toggle_line("- [ ] milk"), "- [x] milk");
    }

    #[test]
    fn an_agenda_typed_as_plain_lines_or_bullets_can_be_made_into_boxes() {
        let typed = "# Pricing sync\n\nNew tiers go live\n- Annual discount\n  * Enterprise minimum\n1. Migration email\n- [ ] Already a box\n- [x] Done already\n> a quote\n";
        assert_eq!(as_boxes(typed), "# Pricing sync\n\n- [ ] New tiers go live\n- [ ] Annual discount\n  * [ ] Enterprise minimum\n1. [ ] Migration email\n- [ ] Already a box\n- [x] Done already\n> a quote\n");
        assert_eq!(items(&as_boxes(typed)).len(), 6);
        // Nothing to make: the notes come back as they were.
        for same in ["", "\n\n", "# Only a heading\n", "- [ ] one\n- [x] two"] { assert_eq!(as_boxes(same), same) }
    }

    #[test]
    fn finds_task_lines_in_every_list_style() {
        let notes = "# Agenda\n- [ ] pricing\n* [x] roadmap\n  + [X] hiring\n3. [ ] budget\n- a plain bullet\nwe said [ ] in text\n-[ ] no space\n";
        assert_eq!(items(notes), vec![item(1, "pricing", false), item(2, "roadmap", true), item(3, "hiring", true), item(4, "budget", false)]);
    }

    #[test]
    fn words_leave_out_the_tick_time_and_link() {
        let notes = "- [x] pricing ✓ 12:40\n- [ ] budget 💬 Anna Berg 102:40\n- [x] roadmap ✓ [[2026-12-16 Sync transcript#^t-1240|12:40]]\n- [x] a ✓ mark the user typed\n";
        let words: Vec<String> = items(notes).into_iter().map(|i| i.words).collect();
        assert_eq!(words, ["pricing", "budget", "roadmap", "a ✓ mark the user typed"]);
    }

    #[test]
    fn the_moment_is_added_and_the_box_stays_open() {
        let notes = "Intro\r\n- [ ] pricing\r\n- [ ] roadmap";
        assert_eq!(note_talk(notes, "pricing", "12:40"), Some((1, "Intro\r\n- [ ] pricing 💬 12:40\r\n- [ ] roadmap".to_string())));
        assert_eq!(note_talk(notes, "roadmap", "Lina 00:05"), Some((2, "Intro\r\n- [ ] pricing\r\n- [ ] roadmap 💬 Lina 00:05".to_string())));
        assert_eq!(note_talk("  1. [ ] budget  \n", "budget", "01:00"), Some((0, "  1. [ ] budget 💬 01:00\n".to_string())));
    }

    #[test]
    fn a_moment_noted_by_an_older_elg_is_still_one() {
        let old = "- [ ] pricing ✓? Lina 12:40\n";
        assert_eq!((items(old)[0].words.as_str(), items(old)[0].at.as_deref()), ("pricing", Some("Lina 12:40")));
        assert_eq!(note_talk(old, "pricing", "13:00"), None);
        assert_eq!(toggle_line(old.trim_end()), "- [x] pricing ✓ Lina 12:40");
    }

    #[test]
    fn the_first_moment_stays() {
        assert_eq!(note_talk("- [ ] pricing 💬 01:00\n", "pricing", "Lina 02:00"), None);
        assert_eq!(note_talk("- [ ] pricing 💬 01:00\n- [ ] pricing\n", "pricing", "02:00"), None);
    }

    #[test]
    fn the_moment_goes_to_the_first_open_one_of_those_alike() {
        let notes = "- [x] pricing\n- [ ] pricing\n- [ ] pricing\n";
        assert_eq!(note_talk(notes, "pricing", "02:00"), Some((1, "- [x] pricing\n- [ ] pricing 💬 02:00\n- [ ] pricing\n".to_string())));
    }

    #[test]
    fn nothing_is_noted_for_a_done_or_missing_item() {
        for (notes, words) in [("- [x] pricing\n", "pricing"), ("- [ ] pricing\n", "roadmap"), ("pricing\n", "pricing")] {
            assert_eq!(note_talk(notes, words, "01:00"), None, "{notes}");
        }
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
        // Ticking an item with a suggested moment confirms it, and unticking takes the moment away.
        assert_eq!(toggle_line("- [ ] pricing 💬 Lina 12:40"), "- [x] pricing ✓ Lina 12:40");
        assert_eq!(toggle_line("- [x] pricing ✓ 12:40"), "- [ ] pricing");
        assert_eq!(toggle_line("- [x] pricing ✓ Lina 12:40"), "- [ ] pricing");
        assert_eq!(toggle_line("- a bullet"), "- [ ] a bullet");
        assert_eq!(toggle_line("  plain words"), "  - [ ] plain words");
        assert_eq!(toggle_line(""), "- [ ] ");
    }

    #[test]
    fn an_empty_box_is_no_item_yet() {
        assert_eq!(toggle_line("- [ ] "), "");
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
    fn enter_goes_on_with_a_list_and_an_empty_item_ends_it() {
        let item = |s: &str| Some(NextLine::Item(s.into()));
        assert_eq!(next_line("- [ ] pricing"), item("- [ ] "));
        // The next thing to settle is open, also after a done one.
        assert_eq!(next_line("  * [x] pricing \u{2713} Lina 12:40"), item("  * [ ] "));
        assert_eq!(next_line("9. [ ] budget"), item("10. [ ] "));
        assert_eq!(next_line("- a bullet"), item("- "));
        assert_eq!(next_line("2. second"), item("3. "));
        for empty in ["- [ ] ", "- ", "  3. ", "- [x] "] { assert_eq!(next_line(empty), Some(NextLine::End), "{empty}") }
        for plain in ["", "plain words", "-dash", "2026. was a year"] { assert_eq!(next_line(plain), None, "{plain}") }
    }

    #[test]
    fn a_tick_follows_the_speaker_of_its_line() {
        let said = BTreeMap::from([("t-0019".to_string(), "Lina".to_string())]);
        let note = "- [x] a ✓ [[S transcript#^t-0019|00:19]]\n- [x] b ✓ [[S transcript#^t-0019|Speaker 1 00:19]]\n- [ ] c 💬 [[S transcript#^t-0019|00:19]]\nsee [[S transcript#^t-0019|00:19]]\n";
        assert_eq!(name_ticks(note, &said), "- [x] a ✓ [[S transcript#^t-0019|Lina 00:19]]\n- [x] b ✓ [[S transcript#^t-0019|Lina 00:19]]\n- [ ] c 💬 [[S transcript#^t-0019|Lina 00:19]]\nsee [[S transcript#^t-0019|00:19]]\n");
    }

    #[test]
    fn saved_ticks_link_to_the_transcript() {
        let links = BTreeMap::from([("pricing".to_string(), "[[Sync transcript#^t-0001|00:01]]".to_string())]);
        let notes = "- [x] pricing ✓ 00:01\n- [x] roadmap ✓ 00:02\n- [x] hiring\n";
        assert_eq!(link_ticks(notes, &links), "- [x] pricing ✓ [[Sync transcript#^t-0001|00:01]]\n- [x] roadmap ✓ 00:02\n- [x] hiring\n");
        // One nobody confirmed stays open and a question.
        assert_eq!(link_ticks("- [ ] pricing 💬 00:01\n", &links), "- [ ] pricing 💬 [[Sync transcript#^t-0001|00:01]]\n");
    }
}
