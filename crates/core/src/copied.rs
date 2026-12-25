//! A meeting's notes as they leave Elg: on the clipboard as formatted text, which a mail or
//! a chat shows the way the page does, and as plain text that keeps its list marks.
use crate::{checklist::in_code, shown::{shown, Run}};

/// The two forms a copy is offered in.  A program that takes formatted text gets `html`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copied { pub html: String, pub plain: String }

/// A saved meeting's notes for other people: all the page shows, without the lines that
/// are for the note's owner alone.
pub fn notes(note: &str) -> Copied {
    let sent = for_others(note);
    Copied { html: html(&sent), plain: plain(&sent) }
}

/// The note without where its transcript is and who wrote its notes: the first leads
/// nowhere for anybody else, and the second speaks to the owner.
fn for_others(note: &str) -> String {
    let english = crate::notelang::english(note).0;
    let (mut kept, mut head, mut dropped) = (vec![], true, false);
    for (line, en) in note.lines().zip(english.lines()) {
        if en.starts_with("## ") { head = false }
        if (head && en.starts_with("Transcript: [[")) || crate::writer::by_line(en) { dropped = true; continue }
        // The empty line that set it apart goes with it.
        if std::mem::take(&mut dropped) && line.trim().is_empty() { continue }
        kept.push(line);
    }
    kept.join("\n")
}

/// What a line of a note is.  An item has its mark, "- " or "2. ", and whether its box is ticked.
enum Kind<'a> { Blank, Heading(usize), Item { mark: &'a str, done: Option<bool> }, Quote, Code, Text }

/// A line read: what it is, how far in it stands, and its words, bold where the note
/// has them bold and a link's name where it has a link.
fn read(line: &str, code: bool) -> (Kind<'_>, usize, Vec<Run>) {
    let body = line.trim_start();
    let indent = line[..line.len() - body.len()].chars().map(|c| if c == '\t' { 4 } else { 1 }).sum();
    if code { return (Kind::Code, indent, vec![Run { text: body.into(), bold: false }]) }
    if body.is_empty() { return (Kind::Blank, 0, vec![]) }
    // A line of the transcript ends in the mark its links lead to, which nobody reads.
    let body = body.rsplit_once(" ^t-").filter(|(_, id)| id.bytes().all(|b| b.is_ascii_digit() || b == b'-')).map_or(body, |(said, _)| said);
    let hashes = body.bytes().take_while(|b| *b == b'#').count();
    if (1..=6).contains(&hashes) && body[hashes..].starts_with(' ') { return (Kind::Heading(hashes), indent, shown(body).runs) }
    if body.starts_with("> ") { return (Kind::Quote, indent, shown(body).runs) }
    let digits = body.bytes().take_while(u8::is_ascii_digit).count();
    let mark = if digits > 0 && body[digits..].starts_with(". ") { digits + 2 }
        else if ["- ", "* ", "+ "].iter().any(|m| body.starts_with(m)) { 2 }
        else { return (Kind::Text, indent, shown(body).runs) };
    // Read as a bullet, so that a number is the list's and not one of the words.
    let item = shown(&format!("- {}", &body[mark..]));
    (Kind::Item { mark: if mark > 2 { &body[..mark] } else { "- " }, done: item.done }, indent, item.runs)
}

fn lines(markdown: &str) -> impl Iterator<Item = (&str, bool)> { markdown.lines().zip(in_code(markdown)) }

fn ticked(done: bool) -> &'static str { if done { "\u{2611} " } else { "\u{2610} " } }

/// A piece of a note as plain text: the words as they read, each line with its list mark,
/// box or quote mark.
fn plain(markdown: &str) -> String {
    lines(markdown).map(|(line, code)| {
        let (kind, _, runs) = read(line, code);
        let lead = &line[..line.len() - line.trim_start().len()];
        let words: String = runs.iter().map(|r| r.text.as_str()).collect();
        match kind {
            Kind::Blank => String::new(),
            Kind::Quote => format!("{lead}> {words}"),
            Kind::Item { mark, done } => format!("{lead}{mark}{}{words}", match done { Some(true) => "[x] ", Some(false) => "[ ] ", None => "" }),
            Kind::Heading(_) | Kind::Code | Kind::Text => format!("{lead}{words}"),
        }
    }).collect::<Vec<_>>().join("\n")
}

fn escaped(text: &str) -> String { text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }

/// The formatted text being made: the lists that are open, each with how far in it
/// stands, and the paragraph or quote that is being filled.
#[derive(Default)]
struct Page { out: String, lists: Vec<(usize, &'static str)>, block: Option<&'static str> }

impl Page {
    fn end_block(&mut self) { if let Some(tag) = self.block.take() { self.out.push_str(&format!("</{tag}>")) } }

    /// Close the lists that stand further in than `indent`, or all of them.
    fn end_lists(&mut self, indent: Option<usize>) {
        while let Some(&(_, tag)) = self.lists.last().filter(|(at, _)| indent.is_none_or(|i| *at > i)) {
            self.out.push_str(&format!("</li></{tag}>"));
            self.lists.pop();
        }
    }

    /// One more line of the paragraph or quote that is open, or the first of a new one.
    /// Further in than an item it stays with that item; anywhere else the lists are over.
    fn line(&mut self, tag: &'static str, indent: usize, words: &str) {
        if self.lists.last().is_some_and(|(at, _)| indent <= *at) { self.end_block(); self.end_lists(None) }
        if self.block == Some(tag) { self.out.push_str("<br>") } else { self.end_block(); self.out.push_str(&format!("<{tag}>")); self.block = Some(tag) }
        self.out.push_str(words)
    }
}

/// A piece of a note as formatted text: headings, bullets, ticks and quotes, the names of
/// links without their brackets.  A mail does not keep a checkbox, so a box is a sign of
/// its own, and tasks stand as lines, not as bullets with a box after them.
pub fn html(markdown: &str) -> String {
    let mut page = Page::default();
    for (line, code) in lines(markdown) {
        let (kind, indent, runs) = read(line, code);
        let words: String = runs.iter().map(|r| if r.bold { format!("<b>{}</b>", escaped(&r.text)) } else { escaped(&r.text) }).collect();
        match kind {
            // An empty line between two items parts nothing.
            Kind::Blank => page.end_block(),
            Kind::Heading(level) => {
                page.end_block();
                page.end_lists(None);
                page.out.push_str(&format!("<h{level}>{words}</h{level}>"))
            }
            Kind::Item { done: Some(done), .. } if indent == 0 => page.line("p", 0, &format!("{}{words}", ticked(done))),
            Kind::Item { mark, done } => {
                page.end_block();
                page.end_lists(Some(indent));
                match page.lists.last() {
                    Some((at, _)) if *at == indent => page.out.push_str("</li>"),
                    _ => {
                        let tag = if mark == "- " { "ul" } else { "ol" };
                        page.out.push_str(&format!("<{tag}>"));
                        page.lists.push((indent, tag))
                    }
                }
                page.out.push_str(&format!("<li>{}{words}", done.map_or("", ticked)))
            }
            Kind::Quote => page.line("blockquote", indent, &words),
            Kind::Code | Kind::Text => page.line("p", indent, &words),
        }
    }
    page.end_block();
    page.end_lists(None);
    page.out
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "# Pricing sync\n\n2026-12-25 · 24 min\n\nPeople: [[Lena]], [[Tomas]]\n\nTranscript: [[2026-12-25 Pricing sync transcript]]\n\n## Notes\n\n_Written on this computer from your notes and the transcript._\n\n### Decisions\n\n- The new tiers go live in **March**.\n    - Two months free for those who move.\n\n### Action items\n\n- [ ] Tomas: draft the migration email\n- [x] Me: update the pricing page\n\n## My notes\n\n- [ ] pricing tiers 💬 [[2026-12-25 Pricing sync transcript#^t-0012|Lena 00:12]]\n\nWho signs?\n> We sign it in January. 💬 [[2026-12-25 Pricing sync transcript#^t-0031|Lena 00:31]]\n\n1. Ask <finance> & Kari\n2. second\n";

    #[test]
    fn the_notes_are_copied_as_the_page_shows_them_and_as_plain_text_with_their_marks() {
        let copied = notes(NOTE);
        // No brackets, no link into the transcript, and not the line about who wrote them: that one is for the owner.
        assert_eq!(copied.plain, "Pricing sync\n\n2026-12-25 · 24 min\n\nPeople: Lena, Tomas\n\nNotes\n\nDecisions\n\n- The new tiers go live in March.\n    - Two months free for those who move.\n\nAction items\n\n- [ ] Tomas: draft the migration email\n- [x] Me: update the pricing page\n\nMy notes\n\n- [ ] pricing tiers · Lena 00:12\n\nWho signs?\n> We sign it in January. · Lena 00:31\n\n1. Ask <finance> & Kari\n2. second");
        assert_eq!(copied.html, "<h1>Pricing sync</h1><p>2026-12-25 · 24 min</p><p>People: Lena, Tomas</p><h2>Notes</h2><h3>Decisions</h3>\
            <ul><li>The new tiers go live in <b>March</b>.<ul><li>Two months free for those who move.</li></ul></li></ul><h3>Action items</h3>\
            <p>☐ Tomas: draft the migration email<br>☑ Me: update the pricing page</p><h2>My notes</h2><p>☐ pricing tiers · Lena 00:12</p>\
            <p>Who signs?</p><blockquote>We sign it in January. · Lena 00:31</blockquote><ol><li>Ask &lt;finance&gt; &amp; Kari</li><li>second</li></ol>");
    }

    #[test]
    fn a_norwegian_note_loses_the_same_lines_and_keeps_its_own_headings() {
        let copied = notes(&crate::notelang::localised(NOTE, "nb"));
        assert!(copied.plain.starts_with("Pricing sync\n\n2026-12-25 · 24 min\n\nDeltakere: Lena, Tomas\n\nNotater\n\nDecisions\n"), "{}", copied.plain);
        assert!(!copied.html.contains("Transkripsjon") && !copied.html.contains("Skrevet") && copied.html.contains("<h2>Mine notater</h2>"), "{}", copied.html);
    }

    #[test]
    fn a_piece_of_a_note_is_formatted_whatever_it_begins_and_ends_with() {
        // Lines of a paragraph stay lines; an empty line between two items parts nothing; a quote under an item stays with it.
        assert_eq!(html("one\ntwo\n\n- a\n\n- b\n  > said\n- c\nafter"), "<p>one<br>two</p><ul><li>a</li><li>b<blockquote>said</blockquote></li><li>c</li></ul><p>after</p>");
        // A box further in is an item of its list; what was said has no mark at its end.
        assert_eq!(html("- agenda\n    - [x] done\n**Lena** (00:12): We go live. ^t-0012"), "<ul><li>agenda<ul><li>☑ done</li></ul></li></ul><p><b>Lena</b> (00:12): We go live.</p>");
        assert_eq!(html("```\n- [ ] *as typed*\n```"), "<p>```<br>- [ ] *as typed*<br>```</p>");
        assert_eq!(html(""), "");
    }
}
