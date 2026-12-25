//! The key that puts what was said on the page (spec: Page.tla): what a line
//! asks, what was said cut into short quotes, and where a quote goes.
use crate::{words::t, checklist, meeting::{cite, Kind, Segment}, shown};
use std::collections::BTreeMap;

/// How many words a quote holds at most, unless one sentence is cut by it.  Three quotes of up to
/// 45 words held the answer more often than three of up to 25 (57% and 51% of 174 questions).
const WORDS: usize = 45;
/// A piece with fewer words than this says something only if it names a number, a day or a person,
/// or answers yes or no.
const FEW: usize = 4;

/// Something that was said, short enough to read at a glance: the words as they stand in line
/// `seg` of the transcript.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub seg: usize, pub text: String,
    /// Who said it and when, as it stands beside the quote.
    pub cited: String,
    /// It is the last thing said, and was said just now.
    pub now: bool,
}

impl Piece {
    /// Who said it, as beside the quote; empty when nobody has named the voice.
    pub fn who(&self) -> &str { self.cited.rsplit_once(' ').map_or("", |(who, _)| who) }
    /// Who said it and when, for the list.
    pub fn byline(&self) -> String { if self.now { format!("{} \u{b7} {}", t("Just now"), self.cited) } else { self.cited.clone() } }
    /// It asks and says nothing else: no answer to anything.
    pub fn only_asks(&self) -> bool { sentences(&self.text).iter().all(|s| s.ends_with('?')) }
}

/// What line `line` of the notes asks: a line that ends in a question mark, or a label with
/// nothing after or under it ("Budget:").
pub fn asked(notes: &str, line: usize) -> Option<String> {
    let lines: Vec<&str> = notes.lines().collect();
    let whole = lines.get(line)?;
    if checklist::in_code(notes).nth(line)? || whole.trim_start().starts_with('>') { return None }
    let bare = checklist::moment_span(whole).map_or(*whole, |(from, _)| &whole[..from]);
    let text: String = shown::shown(bare).runs.into_iter().map(|r| r.text).collect();
    let text = without_number(text.trim());
    if text.ends_with('?') && text.chars().any(char::is_alphanumeric) { return Some(text.into()) }
    let label = text.strip_suffix(':').filter(|l| l.chars().any(char::is_alphanumeric) && !bare.trim_start().starts_with('#'))?;
    let depth = |l: &str| l.len() - l.trim_start().len();
    let under = lines[line + 1..].iter().find(|l| !l.trim_start().starts_with('>'));
    let filled = under.is_some_and(|l| !l.trim().is_empty() && (depth(l) > depth(whole) || (marker(whole).is_empty() && !marker(l).is_empty())));
    (!filled).then(|| label.into())
}

/// Whether something stands under a line that asks: a quote, a line further in, or the next line
/// of a question that is no list item.
/// The line the key is for when pressed on `line`.  Somebody who wrote a question and pressed
/// Enter is on the empty line under it, and still means the question.
pub fn meant(notes: &str, line: usize) -> usize {
    let lines: Vec<&str> = notes.split('\n').collect();
    let under = line > 0 && lines.get(line).is_some_and(|l| l.trim().is_empty());
    if under && asked(notes, line - 1).is_some() && !answered(&lines, line - 1) { line - 1 } else { line }
}

pub(crate) fn answered(lines: &[&str], line: usize) -> bool {
    let whole = lines[line];
    let depth = |l: &str| l.len() - l.trim_start().len();
    let next = lines.get(line + 1).copied().unwrap_or_default();
    let first = lines[line + 1..].iter().find(|l| !l.trim().is_empty()).copied().unwrap_or_default();
    let told = if whole.trim_start().starts_with('#') { first } else { next };
    first.trim_start().starts_with('>') || (!first.is_empty() && depth(first) > depth(whole))
        || (marker(whole).is_empty() && !told.trim().is_empty() && !told.starts_with('#') && !told.trim_end().ends_with(['?', ':']))
}

/// The line without the number of a list: "2. Who signs?".
fn without_number(text: &str) -> &str {
    text.split_once(". ").filter(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).map_or(text, |(_, rest)| rest.trim_start())
}

/// The mark a list item starts with and the space after it, without the box: "- ", "12. ".
fn marker(line: &str) -> &str {
    let body = line.trim_start();
    let mark = if body.starts_with(['-', '*', '+']) { 1 } else {
        match body.bytes().take_while(u8::is_ascii_digit).count() { n if n > 0 && body[n..].starts_with('.') => n + 1, _ => return "" }
    };
    if body[mark..].starts_with(' ') { &body[..mark + 1] } else { "" }
}

/// The sentences of what somebody said, as they stand.  A point inside a word ends none: "4.5", "elg.no".
fn sentences(said: &str) -> Vec<&str> {
    let (mut found, mut from) = (vec![], 0);
    for (i, c) in said.char_indices() {
        let end = i + c.len_utf8();
        if matches!(c, '.' | '!' | '?') && said[end..].chars().next().is_none_or(char::is_whitespace) { found.push(said[from..end].trim()); from = end }
    }
    found.push(said[from..].trim());
    found.retain(|s| !s.is_empty());
    found
}

fn count(text: &str) -> usize { text.split_whitespace().count() }

/// A sentence in parts of at most `WORDS` words.
fn parts(sentence: &str) -> Vec<&str> {
    let starts: Vec<usize> = sentence.split_whitespace().step_by(WORDS).map(|w| w.as_ptr() as usize - sentence.as_ptr() as usize).collect();
    starts.iter().enumerate().map(|(n, &from)| sentence[from..starts.get(n + 1).copied().unwrap_or(sentence.len())].trim_end()).collect()
}

/// Whether a few words say something on their own: a number, a day, a name, or yes or no to
/// the question just before them.
fn says_something(text: &str, after_a_question: bool) -> bool {
    const YES_OR_NO: [&str; 6] = ["yes", "no", "ja", "nei", "jo", "nope"];
    const NUMBERS: [&str; 45] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "fifteen", "twenty", "thirty", "forty", "fifty", "hundred", "thousand", "million",
        "en", "to", "tre", "fire", "fem", "seks", "sju", "syv", "åtte", "ni", "ti", "elleve", "tolv", "femten", "tjue", "tretti", "førti", "femti", "hundre", "tusen", "millioner", "half", "halv", "today", "tomorrow"];
    const DAYS: [&str; 16] = ["i dag", "i morgen", "mandag", "tirsdag", "onsdag", "torsdag", "fredag", "lørdag", "søndag", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
    if count(text) >= FEW { return true }
    let words: Vec<&str> = text.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).filter(|w| !w.is_empty()).collect();
    let low: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    let name = words.iter().skip(1).any(|w| w.chars().count() > 1 && w.starts_with(char::is_uppercase));
    text.contains(|c: char| c.is_ascii_digit()) || name
        || low.iter().any(|w| NUMBERS.contains(&w.as_str())) || DAYS.iter().any(|d| low.join(" ").contains(d))
        || (after_a_question && low.iter().any(|w| YES_OR_NO.contains(&w.as_str())))
}

/// What can be quoted of the first `upto` lines of the transcript, in the order it was said: not
/// what the user dropped, and not the small talk.
pub fn pieces(segments: &[Segment], upto: usize) -> Vec<Piece> {
    let mut found = vec![];
    let mut after_a_question = false;
    for (seg, s) in segments.iter().enumerate().take(upto) {
        if !s.keep { continue }
        // Where each piece starts and ends in the line, so that it is quoted as it stands.
        let place = |part: &str| { let from = part.as_ptr() as usize - s.text.as_ptr() as usize; (from, from + part.len()) };
        let mut cuts: Vec<(usize, usize)> = vec![];
        for part in sentences(&s.text).into_iter().flat_map(parts) {
            let (from, to) = place(part);
            match cuts.last_mut() {
                Some(last) if count(&s.text[last.0..to]) <= WORDS => last.1 = to,
                _ => cuts.push((from, to)),
            }
        }
        found.extend(cuts.into_iter().map(|(from, to)| &s.text[from..to]).filter(|t| says_something(t, after_a_question))
            .map(|t| Piece { seg, text: t.split_whitespace().collect::<Vec<_>>().join(" "), cited: cite(s), now: false }));
        after_a_question = s.kind == Kind::Question || s.text.trim_end().ends_with('?');
    }
    found
}

/// The piece as it stands in the notes under `line`: a quote that belongs to that line, with who said it and when.
pub fn quote(piece: &Piece, line: &str) -> String {
    let indent = &line[..line.len() - line.trim_start().len()];
    format!("{indent}{}> {}{}{}", " ".repeat(marker(line).len()), piece.text, checklist::TALKED, piece.cited)
}

/// The notes with the piece quoted under line `line`, after the quotes that are there already.  On
/// an empty line it takes that line's place, and in code it goes below the block.
pub fn put(piece: &Piece, notes: &str, line: usize) -> String {
    let mut lines: Vec<String> = notes.split('\n').map(str::to_string).collect();
    let code: Vec<bool> = checklist::in_code(notes).collect();
    let coded = |n: usize| code.get(n).copied().unwrap_or(false);
    let mut line = line.min(lines.len() - 1);
    let in_code = coded(line);
    while in_code && coded(line + 1) { line += 1 }
    let quoted = quote(piece, if in_code { "" } else { &lines[line] });
    if lines[line].trim().is_empty() {
        lines[line] = quoted;
    } else {
        // Past the quotes under the line, and the empty lines between them.
        let mut last = line;
        for (n, l) in lines.iter().enumerate().skip(line + 1) {
            if l.trim_start().starts_with('>') { last = n } else if !l.trim().is_empty() { break }
        }
        let mut new = vec![quoted];
        if last > line { new.insert(0, String::new()) }
        line = last + new.len();
        lines.splice(last + 1..last + 1, new);
    }
    // A plain line straight after a quote is read as more of it.
    if lines.get(line + 1).is_some_and(|l| !l.trim().is_empty() && marker(l).is_empty() && !l.trim_start().starts_with('#')) { lines.insert(line + 1, String::new()) }
    lines.join("\n")
}

/// Where Enter at the end of line `line` opens the next line when things said are kept under
/// it: the line to go on after, and what to put there.  A list goes on as a list; a plain
/// line stands apart, or it would be read as more of the quote.  `None` where nothing said
/// is kept under the line, and Enter is as everywhere.
pub fn below_quotes(notes: &str, line: usize) -> Option<(usize, String)> {
    let lines: Vec<&str> = notes.split('\n').collect();
    let own = lines.get(line).filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('>'))?;
    let (mut last, mut kept) = (line, false);
    for (n, l) in lines.iter().enumerate().skip(line + 1) {
        if l.trim_start().starts_with('>') { last = n; kept |= l.contains(checklist::TALKED) } else if !l.trim().is_empty() { break }
    }
    if !kept { return None }
    match checklist::next_line(own) {
        Some(checklist::NextLine::Item(marker)) => Some((last, format!("\n{marker}"))),
        Some(checklist::NextLine::End) => None,
        None => Some((last, "\n\n".to_string())),
    }
}

/// The quotes in the notes that end in a moment, by line, each with the line of the transcript it
/// was said in: the one of that time that has its words, or else the one of that time and speaker.
pub fn quoted(notes: &str, segments: &[Segment]) -> BTreeMap<usize, usize> {
    let found = notes.lines().zip(checklist::in_code(notes)).enumerate().filter_map(|(n, (line, code))| {
        let rest = checklist::quoted(line).filter(|_| !code)?;
        let (end, cited) = checklist::moment(rest)?;
        if cited.starts_with("[[") { return None }
        // By the second, however the time is written: before, one past the hour was written in minutes.
        let at = crate::seconds(cited.rsplit(' ').next()?)?;
        let then = || segments.iter().enumerate().filter(|(_, s)| s.at.max(0.0) as u32 == at);
        let words = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
        let said = words(&rest[..end]);
        then().find(|(_, s)| words(&s.text).contains(&said)).or_else(|| then().find(|(_, s)| cite(s) == cited)).map(|(seg, _)| (n, seg))
    });
    found.collect()
}

/// For saving: the moment after a quote becomes a link to where it was said.
pub fn link_quotes(notes: &str, links: &BTreeMap<usize, String>) -> String {
    let linked = |(n, line): (usize, &str)| {
        let end = links.get(&n).and_then(|link| Some((line.rfind(checklist::TALKED)?, link)));
        end.map_or_else(|| line.to_string(), |(at, link)| format!("{}{}{link}", &line[..at], checklist::TALKED))
    };
    notes.split('\n').enumerate().map(linked).collect::<Vec<_>>().join("\n")
}

/// One change to a text: the bytes `from..to` become `text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit { pub from: usize, pub to: usize, pub text: String }

impl Edit {
    /// The same change where text is counted in UTF-16 units, as the Mac and Windows editors do.
    pub fn utf16(&self, before: &str) -> (usize, usize) {
        let at = |bytes: usize| before[..bytes].encode_utf16().count();
        (at(self.from), at(self.to))
    }
}

/// The smallest change that makes `after` of `before`, so that the editor leaves the rest alone.
pub fn change(before: &str, after: &str) -> Edit {
    let from = before.char_indices().zip(after.chars()).find(|((_, a), b)| a != b).map_or(before.len().min(after.len()), |((at, _), _)| at);
    let same: usize = before[from..].chars().rev().zip(after[from..].chars().rev()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
    Edit { from, to: before.len() - same, text: after[from..after.len() - same].into() }
}

/// What tells one request to the checker from another.
pub fn asked_as(question: &str, pieces: &[Piece]) -> String {
    format!("{question}\n{}\n{}", pieces.len(), pieces.last().map_or("", |p| &p.text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quote_finds_its_line_past_the_hour_however_its_time_was_written() {
        let talk = [crate::questions::said_in("**Lina** (119:18): Lina signs the contract.").unwrap()];
        for at in ["119:18", "1:59:18"] {
            let notes = format!("Who signs?\n> Lina signs the contract. 💬 Lina {at}\n");
            assert_eq!(quoted(&notes, &talk), BTreeMap::from([(1, 0)]), "{at}");
        }
    }
    use crate::meeting::{Channel, Kind};

    fn said(speaker: &str, at: f32, text: &str) -> Segment {
        Segment { at, chan: Channel::System, speaker: speaker.into(), fixed: false, text: text.into(), kind: Kind::Other, keep: true, lang: String::new() }
    }
    fn texts(segments: &[Segment]) -> Vec<String> { pieces(segments, segments.len()).into_iter().map(|p| p.text).collect() }

    #[test]
    fn enter_after_the_key_opens_the_next_line_below_what_was_said() {
        let said = format!("> We raise it in March.{}Kari 00:12", checklist::TALKED);
        // A plain line: the new one stands apart, or it would read as more of the quote.
        assert_eq!(below_quotes(&format!("Price?\n{said}"), 0), Some((1, "\n\n".to_string())));
        assert_eq!(below_quotes(&format!("Agenda\n## Price\n{said}\n\nNext"), 1), Some((2, "\n\n".to_string())));
        // A list goes on as a list, after the quotes and the empty lines between them.
        assert_eq!(below_quotes(&format!("- [ ] Price\n  {said}\n\n  {said}\nNext"), 0), Some((3, "\n- [ ] ".to_string())));
        assert_eq!(below_quotes(&format!("1. Price\n   {said}\n2. Margin"), 0), Some((1, "\n2. ".to_string())));
        // Nothing said is kept under the line: Enter is as everywhere.
        assert_eq!(below_quotes("Price?\nNext", 0), None);
        assert_eq!(below_quotes("Price?\n> a quote of my own", 0), None);
        assert_eq!(below_quotes(&format!("Price?\nNext\n{said}"), 0), None, "it is under another line");
        assert_eq!(below_quotes(&format!("{said}\n{said}"), 0), None, "on what was said itself");
        assert_eq!(below_quotes(&format!("- \n  {said}"), 0), None, "an empty item ends its list");
        assert_eq!(below_quotes(&format!("Price?\n{said}"), 7), None);
    }

    #[test]
    fn a_line_that_ends_in_a_question_mark_asks_whatever_marks_it_wears() {
        for line in ["Who signs?", "- [ ] **Who signs?**", "  2. Who signs?  ", "## Who signs?", "- [ ] Who signs? 💬 Kari 12:04"] {
            assert_eq!(asked(line, 0), Some("Who signs?".into()), "{line}");
        }
        for line in ["", "?", "- [ ] ", "Lina signs.", "> Who signs? 💬 Kari 12:04", "Who signs? Lina"] { assert_eq!(asked(line, 0), None, "{line}") }
        assert_eq!(asked("Hello\nWho signs?\n", 1), Some("Who signs?".into()));
        assert_eq!(asked("Hello", 7), None);
        assert_eq!(asked("```\nWho signs?\n```", 1), None, "code is an example");
    }

    #[test]
    fn a_label_asks_while_nothing_stands_after_or_under_it() {
        assert_eq!(asked("Budget:", 0), Some("Budget".into()));
        assert_eq!(asked("- [ ] **Budget:**\n- [ ] Next", 0), Some("Budget".into()));
        assert_eq!(asked("Budget: 4 million", 0), None);
        assert_eq!(asked("Budget:\n- Marketing", 0), None);
        assert_eq!(asked("- Budget:\n    - Marketing", 0), None);
        assert_eq!(asked("Budget:\n> Four million. 💬 Kari 12:04", 0), Some("Budget".into()), "a quote does not close it: another can go beside it");
        assert_eq!(asked("## Agenda:", 0), None, "a heading is not waiting for an answer");
    }

    #[test]
    fn what_was_said_is_cut_where_sentences_end() {
        assert_eq!(texts(&[said("Kari", 1.0, "Lina signs. But only after the board has met.")]), ["Lina signs. But only after the board has met."]);
        let long = "This is a sentence of exactly eight words. ".repeat(7);
        let cut = texts(&[said("Kari", 1.0, &long)]);
        assert_eq!(cut.len(), 2);
        assert!(cut.iter().all(|c| c.ends_with("words.") && c.split_whitespace().count() <= WORDS), "{cut:?}");
        assert_eq!(cut.join(" "), long.trim(), "nothing is lost or changed");
    }

    #[test]
    fn a_point_in_a_number_or_an_address_ends_no_sentence() {
        let text = format!("{}end. It costs 4.5 million at elg.no today.", "word ".repeat(40));
        assert_eq!(texts(&[said("Kari", 1.0, &text)]).last().unwrap(), "It costs 4.5 million at elg.no today.");
    }

    #[test]
    fn talk_without_a_stop_is_cut_between_words() {
        let cut = texts(&[said("Kari", 1.0, &"økonomi ".repeat(100))]);
        assert_eq!(cut.iter().map(|c| c.split_whitespace().count()).collect::<Vec<_>>(), [45, 45, 10]);
    }

    #[test]
    fn a_dropped_line_is_never_quoted_and_a_later_one_stays_out() {
        let mut talk = vec![said("Kari", 1.0, "This was dropped by me."), said("Lina", 2.0, "This one is kept here."), said("Kari", 3.0, "This was said after that.")];
        talk[0].keep = false;
        assert_eq!(pieces(&talk, 2).into_iter().map(|p| (p.seg, p.text)).collect::<Vec<_>>(), [(1, "This one is kept here.".to_string())]);
    }

    #[test]
    fn small_talk_is_passed_over_and_short_answers_are_not() {
        let talk = [said("A", 1.0, "We can start on Monday then."), said("B", 2.0, "Yeah."), said("A", 3.0, "Right, okay.")];
        assert_eq!(texts(&talk), ["We can start on Monday then."]);
        assert_eq!(texts(&[said("B", 1.0, "In 2027."), said("B", 2.0, "Around twenty."), said("A", 3.0, "Ask Lina."), said("A", 3.0, "På mandag.")]), ["In 2027.", "Around twenty.", "Ask Lina.", "På mandag."]);
        let mut talk = [said("A", 1.0, "Can we sign it this week?"), said("B", 2.0, "No."), said("A", 3.0, "No.")];
        talk[0].kind = Kind::Question;
        assert_eq!(texts(&talk), ["Can we sign it this week?", "No."], "a yes or no answers the question just before it");
    }

    #[test]
    fn a_question_is_not_offered_as_its_own_answer() {
        let talk = [said("A", 1.0, "So, who signs it?"), said("B", 2.0, "Lina signs it, I think."), said("A", 3.0, "Who signs it? Lina, after the board has met.")];
        let left: Vec<String> = pieces(&talk, 3).into_iter().filter(|p| !p.only_asks()).map(|p| p.text).collect();
        assert_eq!(left, ["Lina signs it, I think.", "Who signs it? Lina, after the board has met."]);
    }

    #[test]
    fn a_quote_says_who_and_when_and_lines_up_with_the_line_it_belongs_to() {
        let p = &pieces(&[said("Kari", 724.0, "Lina signs it, I think.")], 1)[0];
        assert_eq!(quote(p, "Who signs?"), "> Lina signs it, I think. 💬 Kari 12:04");
        assert_eq!(quote(p, "- [ ] Who signs?"), "  > Lina signs it, I think. 💬 Kari 12:04");
        assert_eq!(quote(p, "    1. Who signs?"), "       > Lina signs it, I think. 💬 Kari 12:04");
        assert_eq!(quote(p, "\t- Who signs?"), "\t  > Lina signs it, I think. 💬 Kari 12:04");
        let nobody = &pieces(&[said("Speaker 2", 724.0, "Lina signs it, I think.")], 1)[0];
        assert_eq!(quote(nobody, ""), "> Lina signs it, I think. 💬 12:04");
    }

    #[test]
    fn a_quote_goes_under_the_line_and_after_the_quotes_there() {
        let p = &pieces(&[said("Kari", 724.0, "Lina signs it, I think.")], 1)[0];
        let q = "> Lina signs it, I think. 💬 Kari 12:04";
        assert_eq!(put(p, "Who signs?", 0), format!("Who signs?\n{q}"));
        assert_eq!(put(p, "Who signs?\n- Next", 0), format!("Who signs?\n{q}\n- Next"));
        assert_eq!(put(p, "Who signs?\nNext, the budget.", 0), format!("Who signs?\n{q}\n\nNext, the budget."), "a plain line would be read as part of the quote");
        assert_eq!(put(p, "Who signs?\n> Kari does.\n\nNext", 0), format!("Who signs?\n> Kari does.\n\n{q}\n\nNext"), "two quotes are two quotes");
        assert_eq!(put(p, "One\n\nTwo", 1), format!("One\n{q}\n\nTwo"), "on an empty line it takes that line's place");
        assert_eq!(put(p, "", 0), q);
        assert_eq!(put(p, "```\ncode\n```\nafter", 1), format!("```\ncode\n```\n{q}\n\nafter"), "never inside code");
    }

    #[test]
    fn a_change_is_as_small_as_it_can_be_and_cuts_no_letter() {
        assert_eq!(change("a\nb", "a\nx\nb"), Edit { from: 2, to: 2, text: "x\n".into() });
        assert_eq!(change("", "x"), Edit { from: 0, to: 0, text: "x".into() });
        assert_eq!(change("aa", "aaa"), Edit { from: 2, to: 2, text: "a".into() });
        for (a, b) in [("på", "pø"), ("💬 é", "💬 è"), ("abc", "abc"), ("aba", "ababa")] {
            let e = change(a, b);
            assert_eq!(format!("{}{}{}", &a[..e.from], e.text, &a[e.to..]), b);
        }
    }

    #[test]
    fn a_quote_leads_to_where_it_was_said_also_when_the_voice_got_a_name_or_the_words_were_changed() {
        let talk = [said("Kari", 724.0, "Lina signs it, I think. After the board."), said("Lina", 724.4, "Yes, I will do that.")];
        let notes = "Who?\n> Lina signs it, I think. 💬 12:04\n\n  > Yes, she will. 💬 Lina 12:04\n> Mine own quote.\n> No such time. 💬 99:99";
        let q = quoted(notes, &talk);
        assert_eq!(q, BTreeMap::from([(1, 0), (3, 1)]));
        assert_eq!(link_quotes(notes, &BTreeMap::from([(1, "[[T#^a|Kari 12:04]]".to_string())])).lines().nth(1), Some("> Lina signs it, I think. 💬 [[T#^a|Kari 12:04]]"));
    }
}
