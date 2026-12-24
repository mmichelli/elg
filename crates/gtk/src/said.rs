//! What was said, put on the page with a key: the short list above the bar,
//! and the change in the notes (spec: Page.tla).  The list moves nothing in
//! the notes and leaves the keyboard there; the change is made as if the user
//! had typed it, so Ctrl+Z takes it back.
use crate::{motion, Ui};
use adw::prelude::*;
use elg_core::{asking::Shows, keys::Key, page::{self, Edit, Piece}, words::t, Phase};
use gtk::pango;
use std::rc::Rc;

/// One thing somebody said: a button, with the key that picks it.
struct Row { all: gtk::Button, text: gtk::Label, from: gtk::Label }

pub struct List { pub all: gtk::Revealer, title: gtk::Label, rows: Vec<Row> }

/// As many as the core lists.
const ROWS: usize = 3;

pub fn list() -> List {
    let rows: Vec<Row> = (0..ROWS).map(|n| {
        let text = gtk::Label::builder().xalign(0.0).wrap(true).wrap_mode(pango::WrapMode::WordChar).lines(3).ellipsize(pango::EllipsizeMode::End).css_classes(["answer-text"]).build();
        let from = gtk::Label::builder().xalign(0.0).css_classes(["dim-label", "caption"]).build();
        let said = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).hexpand(true).build();
        said.append(&text); said.append(&from);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        line.append(&gtk::Label::builder().label((n + 1).to_string()).valign(gtk::Align::Start).css_classes(["key"]).build());
        line.append(&said);
        let all = gtk::Button::builder().child(&line).css_classes(["flat", "said-row"]).build();
        // The cursor stays in the notes.
        all.set_can_focus(false);
        all.update_property(&[gtk::accessible::Property::KeyShortcuts(&format!("Control+{}", n + 1))]);
        all.set_action_target_value(Some(&(n as u32).to_variant()));
        all.set_action_name(Some("win.said-pick"));
        Row { all, text, from }
    }).collect();
    let title = gtk::Label::builder().xalign(0.0).hexpand(true).css_classes(["dim-label"]).build();
    let away = gtk::Button::builder().icon_name("window-close-symbolic").tooltip_text(t("None of these")).action_name("win.said-away").can_focus(false).css_classes(["flat"]).build();
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    head.append(&title); head.append(&away);
    let card = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).css_classes(["floatbar", "answer", "said"]).halign(gtk::Align::Center).width_request(460).build();
    card.append(&head);
    for row in &rows { card.append(&row.all) }
    List { all: gtk::Revealer::builder().child(&card).transition_type(gtk::RevealerTransitionType::Crossfade).can_target(false).build(), title, rows }
}

/// Go on with what the key was pressed for, and show what is up now.
pub fn show(ui: &Ui) {
    let shows = {
        let mut store = ui.store.borrow_mut();
        let Some(s) = store.as_mut() else { return };
        if let Some((question, pieces)) = s.page_sought() {
            if !ui.checker.borrow_mut().as_mut().is_some_and(|c| c.answers(&question, &pieces, s.meeting.phase == Phase::Recording)) { s.page_unsorted() }
        }
        s.page_shows()
    };
    if ui.store.borrow_mut().as_mut().is_some_and(|s| s.page_due()) { change(ui, |s, notes| s.page_put(notes)) }
    let rows: &[Piece] = if let Shows::Rows(rows) = &shows { rows } else { &[] };
    let title = match &shows {
        Shows::Nothing => String::new(),
        Shows::Listening => t("Listening\u{2026}"),
        Shows::Writing => t("Writing it down\u{2026}"),
        Shows::Rows(rows) if rows.len() == 1 => t("Is it this?"),
        Shows::Rows(_) => t("Is it one of these?"),
        Shows::Say(why) => why.text(),
    };
    let up = !title.is_empty();
    // What fades out keeps its words until it is gone.
    if up {
        ui.said.title.set_text(&title);
        for (n, row) in ui.said.rows.iter().enumerate() {
            row.all.set_visible(n < rows.len());
            let Some(p) = rows.get(n) else { continue };
            row.text.set_text(&p.text);
            row.from.set_text(&p.cited);
        }
    }
    ui.said.all.set_reveal_child(up);
    ui.said.all.set_can_target(up);
    if up { ui.toasts.add_css_class("answering") }
}

/// The key, on the line the cursor is on.
pub fn press(ui: &Rc<Ui>) {
    if ui.phase() == Phase::Idle { return }
    let b = ui.notes.buffer();
    let line = b.iter_at_mark(&b.get_insert()).line() as usize;
    if let Some(s) = ui.store.borrow_mut().as_mut() { s.press_page(&text(&b), line) }
    crate::answer::show(ui);
}

/// The keys of the list, while it is up: a number picks, Escape puts it away.
pub fn key(ui: &Ui, key: &Key) -> bool {
    let up = ui.store.borrow().as_ref().map_or(Shows::Nothing, |s| s.page_shows());
    if up == Shows::Nothing || key.alt || key.shift || key.cmd { return false }
    if key.name == "escape" && !key.ctrl { away(ui); return true }
    let Shows::Rows(rows) = up else { return false };
    let Some(n) = key.name.parse::<usize>().ok().filter(|n| key.ctrl && (1..=rows.len()).contains(n)) else { return false };
    pick(ui, n - 1);
    true
}

pub fn pick(ui: &Ui, row: usize) {
    change(ui, |s, notes| s.page_pick(row, notes));
    crate::answer::show(ui);
}

pub fn away(ui: &Ui) {
    if let Some(s) = ui.store.borrow_mut().as_mut() { s.put_away() }
    crate::answer::show(ui);
}

fn text(b: &gtk::TextBuffer) -> String { b.text(&b.start_iter(), &b.end_iter(), true).to_string() }

/// Make the change the core asks for, as one step to undo.
fn change(ui: &Ui, asks: impl FnOnce(&mut elg_core::Store, &str) -> Option<Edit>) {
    let b = ui.notes.buffer();
    let mut now = text(&b);
    let Some(mut edit) = ui.store.borrow_mut().as_mut().and_then(|s| asks(s, &now)) else { return };
    // Going back puts another thing said in place of the last: that is still one step to undo.
    if edit.to > edit.from && b.can_undo() {
        let after = format!("{}{}{}", &now[..edit.from], edit.text, &now[edit.to..]);
        b.undo();
        now = text(&b);
        edit = page::change(&now, &after);
    }
    let place = |bytes: usize| now[..bytes].chars().count() as i32;
    let (from, to) = (place(edit.from), place(edit.to));
    let cursor = b.iter_at_mark(&b.get_insert());
    // The cursor stays at the end of the line that was asked about; on an empty line it follows the words.
    let rests = (cursor.offset() == from && !cursor.starts_line()).then_some(from);
    b.begin_user_action();
    let (mut start, mut end) = (b.iter_at_offset(from), b.iter_at_offset(to));
    b.delete(&mut start, &mut end);
    b.insert(&mut start, &edit.text);
    b.end_user_action();
    if let Some(at) = rests { b.place_cursor(&b.iter_at_offset(at)) }
    let line = b.iter_at_offset(from).line();
    motion::arrives(&ui.notes, if edit.text.starts_with('\n') { line + 1 } else { line });
}
