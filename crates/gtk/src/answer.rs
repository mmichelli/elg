//! The answer to a question that was just asked: one quiet line above the bar.
//! It never moves the notes or takes the keyboard, and goes away by itself
//! (spec: Questions.tla, HintIsQuiet).
use crate::{commands, lookup, Ui};
use adw::prelude::*;
use elg_core::questions::Entry;
use gtk::pango;
use std::rc::Rc;

/// The line, and what stands in it.
pub struct Line { pub all: gtk::Revealer, question: gtk::Label, text: gtk::Label }

pub fn line() -> Line {
    let words = |class: &str| gtk::Label::builder().xalign(0.0).ellipsize(pango::EllipsizeMode::End).css_classes([class]).build();
    let (question, text) = (words("dim-label"), words("answer-text"));
    let said = gtk::Box::new(gtk::Orientation::Vertical, 2);
    said.set_hexpand(true); said.set_valign(gtk::Align::Center);
    said.append(&question); said.append(&text);
    // A click on these leaves the cursor where it is, in the notes.
    let button = |b: gtk::Button, tip: &str, action: &str| { b.set_tooltip_text(Some(tip)); b.set_action_name(Some(action)); b.set_can_focus(false); b.add_css_class("flat"); b.set_valign(gtk::Align::Center); b };
    let open = button(gtk::Button::with_label("Open"), "Open the answer", "win.answer-open");
    let link = button(gtk::Button::with_label("Link"), "Link to it in your notes", "win.answer-link");
    commands::show_key("answer-open", &open, None);
    commands::show_key("answer-link", &link, None);
    let away = button(gtk::Button::from_icon_name("window-close-symbolic"), "Put it away", "win.answer-away");
    let row = gtk::Box::builder().spacing(4).css_classes(["floatbar", "answer"]).halign(gtk::Align::Center).width_request(460).build();
    row.append(&said); row.append(&open); row.append(&link); row.append(&away);
    Line { all: gtk::Revealer::builder().child(&row).transition_type(gtk::RevealerTransitionType::Crossfade).can_target(false).build(), question, text }
}

/// Show the answer the store has up now, or none.
pub fn show(ui: &Ui) {
    let store = ui.store.borrow();
    let up = store.as_ref().and_then(|s| s.hint());
    if let Some(e) = up {
        ui.answer.question.set_text(&e.questions[0]);
        ui.answer.text.set_text(&e.first_line());
    }
    ui.answer.all.set_reveal_child(up.is_some());
    ui.answer.all.set_can_target(up.is_some());
}

/// Put the answer away, and return it.
pub fn take(ui: &Ui) -> Option<Entry> {
    let entry = ui.store.borrow().as_ref().and_then(|s| s.hint()).cloned();
    if let Some(s) = ui.store.borrow_mut().as_mut() { s.put_away() }
    show(ui);
    entry
}

pub fn open(ui: &Rc<Ui>) { if let Some(e) = take(ui) { lookup::open_note(ui, &e.path) } }

/// Link to the answer where the cursor is in the notes.
pub fn link(ui: &Rc<Ui>) { if let Some(e) = take(ui) { ui.notes.buffer().insert_at_cursor(&format!("[[{}]]", e.link)) } }
