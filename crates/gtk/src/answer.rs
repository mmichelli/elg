//! Answers from the questions and answers, above the bar: one quiet line for
//! a question that was just asked, or the short list the user asked for with
//! a key.  Neither changes the notes or takes the keyboard, and both go away by
//! themselves (spec: Questions.tla, HintIsQuiet, ListIsQuiet).
use crate::{commands, lookup, motion, Ui};
use adw::prelude::*;
use elg_core::{questions::Entry, words::{fill, t}};
use gtk::pango;
use std::rc::Rc;

/// One answer: its question, and how the answer starts.
struct Row { all: gtk::Box, question: gtk::Label, text: gtk::Label }

/// What stands above the bar: a word on what is going on, the answers, and what to do with the chosen one.
pub struct Line {
    pub all: gtk::Revealer, status: gtk::Label, rows: Vec<Row>, buttons: [gtk::Button; 2], next: gtk::Button,
    /// There is an answer to show, once nothing else stands above the bar.
    pub wanted: std::cell::Cell<bool>,
}

/// How many answers a list holds at most: as many as the checker lists.
const ROWS: usize = 3;

pub fn line() -> Line {
    let words = |class: &str| gtk::Label::builder().xalign(0.0).ellipsize(pango::EllipsizeMode::End).css_classes([class]).build();
    let rows: Vec<Row> = (0..ROWS).map(|n| {
        let (question, text) = (words("dim-label"), words("answer-text"));
        let all = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).css_classes(["answer-row"]).build();
        all.append(&question); all.append(&text);
        // A click chooses that answer.  It leaves the cursor where it is, in the notes.
        let click = gtk::GestureClick::new();
        click.connect_released(move |g, _, _, _| { let _ = g.widget().and_then(|w| w.activate_action("win.answer-choose", Some(&(n as u32).to_variant())).ok()); });
        all.add_controller(click);
        Row { all, question, text }
    }).collect();
    let status = words("dim-label");
    let said = gtk::Box::new(gtk::Orientation::Vertical, 4);
    said.set_hexpand(true); said.set_valign(gtk::Align::Center);
    said.append(&status);
    for row in &rows { said.append(&row.all) }
    let button = |b: gtk::Button, tip: &str, action: &str| { b.set_tooltip_text(Some(tip)); b.set_action_name(Some(action)); b.set_can_focus(false); b.add_css_class("flat"); b.set_valign(gtk::Align::Center); b };
    let open = button(gtk::Button::with_label(&t("Open")), &t("Open the answer"), "win.answer-open");
    let link = button(gtk::Button::with_label(&t("Link")), &t("Link to it in your notes"), "win.answer-link");
    commands::show_key("answer-open", &open, None);
    commands::show_key("answer-link", &link, None);
    let next = button(gtk::Button::with_label(&t("Next")), &t("Go to the next answer"), "win.answer-find");
    commands::show_key("answer-find", &next, None);
    let away = button(gtk::Button::from_icon_name("window-close-symbolic"), &t("Hide this answer"), "win.answer-away");
    said.set_hexpand(true);
    let row = gtk::Box::builder().spacing(4).css_classes(["floatbar", "answer"]).build();
    row.append(&said); row.append(&next); row.append(&open); row.append(&link); row.append(&away);
    Line { all: motion::over(&row), status, rows, buttons: [open, link], next, wanted: Default::default() }
}

/// Hand what was just said to the checker once it is all written out, and
/// show what is up now: a list, a word that it is listening, a line, or nothing.
pub fn show(ui: &Ui) {
    line_up(ui);
    crate::said::show(ui);
}

fn line_up(ui: &Ui) {
    let mut store = ui.store.borrow_mut();
    let Some(s) = store.as_mut() else { return };
    if let Some(turns) = s.sought() {
        if !ui.checker.borrow_mut().as_mut().is_some_and(|c| c.find(&turns)) { s.nothing_found() }
    }
    let (list, chosen) = (s.found(), s.chosen());
    let shown: Vec<&Entry> = match list { Some(found) => found.iter().take(ROWS).collect(), None => s.hint().into_iter().collect() };
    let status = match list {
        _ if s.looking() => t("Listening\u{2026}"),
        Some([]) => t("Nothing about that in your questions and answers"),
        // The line shown is not the only answer the folder has: say so, lightly.
        None if s.hint_also() == 1 => t("Another note answers this too"),
        None if s.hint_also() > 1 => fill("{n} more notes answer this too", &[("n", &s.hint_also())]),
        _ => String::new(),
    };
    ui.answer.status.set_text(&status);
    ui.answer.status.set_visible(!status.is_empty());
    for (n, row) in ui.answer.rows.iter().enumerate() {
        row.all.set_visible(n < shown.len());
        let Some(e) = shown.get(n) else { continue };
        row.question.set_text(&e.questions[0]);
        row.text.set_text(&e.first_line());
        // With several to choose from, the chosen one stands out.
        if list.is_some() && shown.len() > 1 && n == chosen { row.all.add_css_class("chosen") } else { row.all.remove_css_class("chosen") }
    }
    for b in &ui.answer.buttons { b.set_visible(!shown.is_empty()) }
    ui.answer.next.set_visible(list.is_some() && shown.len() > 1);
    if let Some(card) = ui.answer.all.child() { if shown.is_empty() { card.add_css_class("line") } else { card.remove_css_class("line") } }
    ui.answer.wanted.set(!shown.is_empty() || !status.is_empty());
}

/// The key: find the answers to what was just said, or go to the next one in the list.
pub fn find(ui: &Rc<Ui>) {
    let asked = ui.store.borrow_mut().as_mut().map(|s| s.find_answers().is_ok());
    if asked != Some(true) { ui.toast(&t("Answers turn up while Elg is listening to a meeting")) }
    show(ui);
}

/// Choose the answer at this place in the list.
pub fn choose(ui: &Rc<Ui>, n: usize) {
    if let Some(s) = ui.store.borrow_mut().as_mut() { s.choose(n) }
    show(ui);
}

/// Put away what is up, and return the answer that was chosen.
pub fn take(ui: &Ui) -> Option<Entry> {
    let entry = ui.store.borrow().as_ref().and_then(|s| s.answer_up()).cloned();
    if let Some(s) = ui.store.borrow_mut().as_mut() { s.put_away() }
    show(ui);
    entry
}

pub fn open(ui: &Rc<Ui>) { if let Some(e) = take(ui) { lookup::open_note(ui, &e.path) } }

/// Link to the answer where the cursor is in the notes.
/// Link to the offered note at the cursor, a space away from the words before it.
pub fn link(ui: &Rc<Ui>) {
    let Some(e) = take(ui) else { return };
    let buffer = ui.notes.buffer();
    let at = buffer.iter_at_mark(&buffer.get_insert());
    let mut before = at;
    let glued = before.backward_char() && !before.char().is_whitespace();
    buffer.insert_at_cursor(&format!("{}[[{}]]", if glued { " " } else { "" }, e.link));
}

/// What stands above the bar.
#[derive(Debug, PartialEq)]
pub enum Card { Said, Answer, Nothing }

/// One card at a time: the list of what was said, else the answer, else nothing.
pub fn card(said: bool, answer: bool) -> Card {
    if said { Card::Said } else if answer { Card::Answer } else { Card::Nothing }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_card_stands_above_the_bar_and_the_list_of_what_was_said_comes_first() {
        assert_eq!(card(true, true), Card::Said, "the answer waits while the list is up");
        assert_eq!(card(true, false), Card::Said);
        assert_eq!(card(false, true), Card::Answer);
        assert_eq!(card(false, false), Card::Nothing);
    }
}
