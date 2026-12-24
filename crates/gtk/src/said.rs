//! What was said, put on the page with a key: the short list above the bar,
//! and the change in the notes (spec: Page.tla).  The list changes nothing in
//! the notes and leaves the keyboard there; the change is made as if the user
//! had typed it, so Ctrl+Z takes it back.  On a saved meeting the same key
//! looks in its transcript, and a line says how many questions are still open.
use crate::{motion, Ui};
use adw::prelude::*;
use elg_core::{asking::Shows, checker::{Asked, Checker, Verdict}, keys::Key, later::{self, Later}, page::{self, Edit, Piece}, words::{fill, t}, Phase};
use gtk::{glib, pango};
use std::{cell::{Cell, RefCell}, path::PathBuf, rc::Rc, time::{Duration, Instant}};

/// One thing somebody said: a button, with the key that picks it.
struct Row { all: gtk::Button, text: gtk::Label, from: gtk::Label }

pub struct List {
    pub all: gtk::Revealer, title: gtk::Label, rows: Vec<Row>,
    /// What was last said aloud, to somebody who does not see the list.
    aloud: RefCell<String>,
    /// When it last went away.
    gone: Cell<Option<Instant>>,
}

impl List {
    /// It was up a moment ago.  A number pressed now was meant for it, and names nobody: the list
    /// goes by itself, and a second press follows the first quickly.
    pub fn just_gone(&self) -> bool { self.gone.get().is_some_and(|at| at.elapsed() < Duration::from_secs(4)) }
}

/// As many as the core lists.
const ROWS: usize = 3;

pub fn list() -> List {
    let rows: Vec<Row> = (0..ROWS).map(|n| {
        let text = gtk::Label::builder().xalign(0.0).wrap(true).wrap_mode(pango::WrapMode::WordChar).lines(3).ellipsize(pango::EllipsizeMode::End).css_classes(["answer-text"]).build();
        let from = gtk::Label::builder().xalign(0.0).css_classes(["dim-label", "caption"]).build();
        let said = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).hexpand(true).build();
        said.append(&text); said.append(&from);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        // The whole key, as the bar shows keys: a bare number would be typed.
        line.append(&gtk::Label::builder().label(format!("Ctrl {}", n + 1)).valign(gtk::Align::Start).css_classes(["key"]).build());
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
    List { all: motion::over(&card), title, rows, aloud: RefCell::default(), gone: Cell::default() }
}

/// What a saved meeting's page has for the key: the list, the line above the bar, and what is looked for.
pub struct Saved {
    list: List,
    open: gtk::Revealer, open_text: gtk::Label, open_go: gtk::Button,
    later: RefCell<Option<Later>>,
    /// Runs only while something is looked for: its model is large.
    checker: RefCell<Option<Checker>>,
    /// The line of the question looked at last.
    at: Cell<Option<usize>>,
}

/// The list and the line for a saved meeting, to stand above its bar.
pub fn saved(above: &gtk::Box) -> Saved {
    let open_text = gtk::Label::builder().xalign(0.0).margin_start(14).margin_end(8).build();
    let open_go = gtk::Button::builder().css_classes(["flat"]).action_name("win.said-next").can_focus(false).build();
    let away = gtk::Button::builder().icon_name("window-close-symbolic").tooltip_text(t("Close")).action_name("win.said-leave").can_focus(false).css_classes(["flat"]).build();
    let row = gtk::Box::builder().spacing(4).css_classes(["floatbar"]).halign(gtk::Align::Center).build();
    row.append(&open_text); row.append(&open_go); row.append(&away);
    let open = motion::over(&row);
    let list = list();
    above.append(&list.all); above.append(&open);
    Saved { list, open, open_text, open_go, later: RefCell::default(), checker: RefCell::default(), at: Cell::new(None) }
}

/// The note of a saved meeting is on screen, and can be written in.
fn on_saved(ui: &Ui) -> bool {
    ui.stack.visible_child_name().as_deref() == Some("saved") && ui.saved_text.is_editable() && *ui.saved_path.borrow() == ui.saved_note()
}

/// Go on with what the key was pressed for, and show what is up now.
pub fn show(ui: &Ui) {
    show_saved(ui);
    let shows = {
        let mut store = ui.store.borrow_mut();
        let Some(s) = store.as_mut() else { return };
        if let Some((question, pieces)) = s.page_sought() {
            if !ui.checker.borrow_mut().as_mut().is_some_and(|c| c.answers(&question, &pieces, s.meeting.phase == Phase::Recording)) { s.page_unsorted() }
        }
        s.page_shows()
    };
    if ui.store.borrow_mut().as_mut().is_some_and(|s| s.page_due()) { change(&ui.notes, |notes| ui.store.borrow_mut().as_mut()?.page_put(notes)) }
    if ui.said.fill(&shows, &ui.notes) { ui.toasts.add_css_class("answering") }
    motion::clear_of(&ui.notes, [&ui.answer.all, &ui.said.all]);
}

impl List {
    /// Show this over `notes`.  True when something is up.
    fn fill(&self, shows: &Shows, notes: &gtk::TextView) -> bool {
        let rows: &[Piece] = if let Shows::Rows(rows) = shows { rows } else { &[] };
        let title = shows.title();
        let up = !title.is_empty();
        // What fades out keeps its words until it is gone.
        if up {
            self.title.set_text(&title);
            for (n, row) in self.rows.iter().enumerate() {
                row.all.set_visible(n < rows.len());
                let Some(p) = rows.get(n) else { continue };
                row.text.set_text(&p.text);
                row.from.set_text(&p.byline());
            }
        }
        if !up && self.all.reveals_child() { self.gone.set(Some(Instant::now())) }
        motion::bring(&self.all, up);
        // The keyboard stays in the notes, so a screen reader would not come upon it.
        let aloud = shows.aloud();
        if self.aloud.replace(aloud.clone()) != aloud && up { say_aloud(notes, &aloud) }
        up
    }
}

pub fn show_saved(ui: &Ui) {
    let s = &ui.said_saved;
    let here = on_saved(ui);
    // Another page, or another note: what was looked for is no longer wanted.
    if !here || s.later.borrow().as_ref().is_some_and(|l| Some(l.note()) != ui.saved_note().as_deref()) {
        (*s.later.borrow_mut(), *s.checker.borrow_mut()) = (None, None);
        s.at.set(None);
    }
    let shows = s.later.borrow_mut().as_mut().map_or(Shows::Nothing, |l| {
        if let Some((question, pieces)) = l.sought() {
            let started = ui.verdicts.borrow().clone().and_then(|tx| {
                let models = data().join("models");
                Checker::start(elg_core::checker::for_answers(&models)?, move |a, v| { let _ = tx.send_blocking((a, v)); }).ok()
            });
            *s.checker.borrow_mut() = started;
            if !s.checker.borrow_mut().as_mut().is_some_and(|c| c.answers(&question, &pieces, false)) { l.no_checker() }
        }
        l.shows()
    });
    let up = s.list.fill(&shows, &ui.saved_text);
    if !matches!(shows, Shows::Writing) { *s.checker.borrow_mut() = None }
    // While its notes are being written, or are next, the page is about to change.
    let note = ui.saved_note().filter(|note| here && !up && !ui.will_write(note) && !later::is_left(&data(), note) && elg_core::meeting::transcript_path(note).exists());
    let open = if note.is_some() { later::open_questions(&text(&ui.saved_text.buffer())) } else { vec![] };
    if !open.is_empty() {
        s.open_text.set_text(&if open.len() == 1 { t("One of your questions is still open.") } else { fill("{n} of your questions are still open.", &[("n", &open.len())]) });
        // The one looked at last is still open: there has to be another to go on to.
        let on = s.at.get().is_some() && open.iter().any(|n| Some(*n) != s.at.get());
        s.open_go.set_label(&if on { t("Next question") } else { t("Look for answers") });
    }
    motion::bring(&s.open, !open.is_empty());
    // The list takes its place at once.
    if up { s.open.set_visible(false) }
    motion::clear_of(&ui.saved_text, [&s.list.all, &s.open]);
}

/// The checker's answer, if it was to what is looked for in a saved meeting.
pub fn found(ui: &Ui, asked: &Asked, verdict: &Verdict) -> bool {
    let to_it = ui.said_saved.later.borrow_mut().as_mut().is_some_and(|l| l.found(asked, verdict));
    if to_it { show_saved(ui) }
    to_it
}

/// Go to the next question of the saved meeting that is still open, and look for its answer.
pub fn next(ui: &Rc<Ui>) {
    if !on_saved(ui) { return }
    let b = ui.saved_text.buffer();
    let open = later::open_questions(&text(&b));
    let after = ui.said_saved.at.get();
    let Some(&line) = open.iter().find(|n| after.is_none_or(|at| **n > at)).or(open.first()) else { return };
    if let Some(mut at) = b.iter_at_line(line as i32) {
        if !at.ends_line() { at.forward_to_line_end(); }
        b.place_cursor(&at);
        ui.saved_text.scroll_to_iter(&mut at, 0.0, true, 0.0, 0.3);
    }
    ui.saved_text.grab_focus();
    press(ui);
}

/// The line on open questions is put away: it does not come back for this meeting.
pub fn leave(ui: &Ui) {
    if let Some(note) = ui.saved_note() {
        if let Err(e) = later::leave(&data(), &note) { ui.toast(&elg_core::Error::Io(e).to_string()) }
    }
    show_saved(ui);
}

/// For somebody who does not see it.  Without an accessibility service GTK has a stand-in here
/// that crashes on an announcement, or nothing at all when GTK_A11Y turns it off: asked only
/// when it is the real one.
fn say_aloud(from: &gtk::TextView, words: &str) {
    let on = std::env::var("GTK_A11Y").map_or(true, |chosen| chosen == "atspi");
    if on && from.at_context().type_().name() == "GtkAtSpiContext" { from.announce(words, gtk::AccessibleAnnouncementPriority::Medium) }
}

/// The key's command, in the menu of a right click in the notes.
pub fn in_menu(view: &gtk::TextView) {
    let menu = gtk::gio::Menu::new();
    menu.append(Some(&t("Add what was said")), Some("win.said"));
    view.set_extra_menu(Some(&menu));
}

/// The key, on the line the cursor is on.
pub fn press(ui: &Rc<Ui>) {
    if on_saved(ui) { return press_saved(ui) }
    if ui.phase() == Phase::Idle { return }
    // It may be the one about this key.
    ui.hide_tip();
    let b = ui.notes.buffer();
    let line = b.iter_at_mark(&b.get_insert()).line() as usize;
    if let Some(s) = ui.store.borrow_mut().as_mut() { s.press_page(&text(&b), line) }
    crate::answer::show(ui);
}

fn press_saved(ui: &Rc<Ui>) {
    let (s, b) = (&ui.said_saved, ui.saved_text.buffer());
    let line = b.iter_at_mark(&b.get_insert()).line() as usize;
    // Read again unless something is up: a name may have been given since.
    if saved_shows(ui) == Shows::Nothing { *s.later.borrow_mut() = ui.saved_note().and_then(|note| Later::open(&note)) }
    let there = s.later.borrow_mut().as_mut().map(|l| l.press(&text(&b), line)).is_some();
    if !there { return ui.toast(&t("This meeting has no transcript")) }
    s.at.set(Some(line));
    show_saved(ui);
}

fn saved_shows(ui: &Ui) -> Shows { ui.said_saved.later.borrow_mut().as_mut().map_or(Shows::Nothing, Later::shows) }

/// The keys of the list, while it is up: a number picks, Escape puts it away.
pub fn key(ui: &Rc<Ui>, key: &Key) -> bool {
    let up = if on_saved(ui) { saved_shows(ui) } else { ui.store.borrow().as_ref().map_or(Shows::Nothing, |s| s.page_shows()) };
    if up == Shows::Nothing || key.alt || key.shift || key.cmd { return false }
    if key.name == "escape" && !key.ctrl { away(ui); return true }
    let Shows::Rows(rows) = up else { return false };
    let Some(n) = key.name.parse::<usize>().ok().filter(|n| key.ctrl && (1..=rows.len()).contains(n)) else { return false };
    pick(ui, n - 1);
    true
}

pub fn pick(ui: &Rc<Ui>, row: usize) {
    if on_saved(ui) {
        // Another program may have changed the note while the list was up.
        ui.refresh_saved();
        change(&ui.saved_text, |notes| ui.said_saved.later.borrow_mut().as_mut()?.pick(row, notes));
        return show_saved(ui)
    }
    change(&ui.notes, |notes| ui.store.borrow_mut().as_mut()?.page_pick(row, notes));
    crate::answer::show(ui);
}

pub fn away(ui: &Ui) {
    if on_saved(ui) {
        if let Some(l) = ui.said_saved.later.borrow_mut().as_mut() { l.away() }
        return show_saved(ui)
    }
    if let Some(s) = ui.store.borrow_mut().as_mut() { s.put_away() }
    crate::answer::show(ui);
}

fn data() -> PathBuf { glib::user_data_dir().join("elg") }
fn text(b: &gtk::TextBuffer) -> String { b.text(&b.start_iter(), &b.end_iter(), true).to_string() }

/// Make the change the core asks for, as one step to undo.
fn change(view: &gtk::TextView, asks: impl FnOnce(&str) -> Option<Edit>) {
    let b = view.buffer();
    let mut now = text(&b);
    let Some(mut edit) = asks(&now) else { return };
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
    say_aloud(view, &t("Added"));
    motion::arrives(view, if edit.text.starts_with('\n') { line + 1 } else { line });
}
