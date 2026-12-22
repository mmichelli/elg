//! The questions from a meeting, when it is over: what was asked and what was
//! said, to be added to the folder of questions and answers one by one
//! (spec: AddOpen, AddQuoted).  Nothing is added without a click.
use crate::Ui;
use adw::prelude::*;
use gtk::glib;
use elg_core::{clock, questions::{self, Entry, Listed}, words::{fill, t}, Transcriber};
use std::{path::{Path, PathBuf}, rc::Rc};

fn data_dir() -> PathBuf { glib::user_data_dir().join("elg") }

/// The folder of questions and answers, once there is a vault.
fn folder(ui: &Ui) -> Option<PathBuf> {
    let store = ui.store.borrow();
    Some(Transcriber::load(&data_dir()).questions_dir(store.as_ref()?.vault()))
}

/// The questions asked in the meeting saved as `note`.
pub fn listed(ui: &Ui, note: &Path) -> Vec<Listed> {
    folder(ui).and_then(|dir| questions::of_meeting(note, &dir).ok()).unwrap_or_default()
}

/// Says on the saved meeting's page how many questions were asked in it.
pub fn show_count(ui: &Ui, note: Option<&Path>) {
    let n = note.map_or(0, |note| listed(ui, note).len());
    // The outcomes come first on the page. The count is for somebody who keeps a folder of
    // answers; for everyone else the questions are in the list of actions.
    ui.asked_row.set_visible(n > 0 && folder(ui).is_some_and(|dir| dir.is_dir()));
    ui.asked_open.set_sensitive(n > 0);
    ui.asked_text.set_text(&if n == 1 { t("One question was asked in this meeting.") } else { fill("{n} questions were asked in this meeting.", &[("n", &n)]) });
}

fn label(text: &str, classes: &[&str]) -> gtk::Label {
    gtk::Label::builder().label(text).xalign(0.0).wrap(true).css_classes(classes.to_vec()).build()
}

fn button(text: &str) -> gtk::Button {
    gtk::Button::builder().label(text).halign(gtk::Align::Start).build()
}

/// Where an answer is read and changed before it is added.
fn answer_box(text: &str) -> (gtk::Frame, gtk::TextView) {
    let view = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).accepts_tab(false)
        .top_margin(8).bottom_margin(8).left_margin(10).right_margin(10).height_request(56).build();
    view.buffer().set_text(text);
    view.update_property(&[gtk::accessible::Property::Label(&t("Answer"))]);
    (gtk::Frame::builder().child(&view).build(), view)
}

fn text_of(view: &gtk::TextView) -> String {
    let b = view.buffer();
    b.text(&b.start_iter(), &b.end_iter(), false).to_string()
}

/// Add the question; an empty answer leaves it open.  True if it was added.
fn add(ui: &Rc<Ui>, note: &Path, question: &str, answer: &str) -> bool {
    let Some(dir) = folder(ui) else { return false };
    let meeting = note.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    match questions::add(&dir, question, answer, meeting) {
        Ok(_) => { ui.reindex(); true }
        Err(e) => { ui.toast(&t(&e.to_string())); false }
    }
}

fn row(ui: &Rc<Ui>, note: &Path, listed: &Listed) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 8);
    row.append(&label(&listed.asked.question, &["heading"]));
    let at = clock(listed.asked.at);
    let by = if listed.asked.by == elg_core::meeting::ME { fill("You asked at {time}", &[("time", &at)]) }
        else { fill("{who} asked at {time}", &[("who", &listed.asked.by), ("time", &at)]) };
    if let Some(entry) = listed.entry.as_ref().filter(|e| e.answered()) {
        row.append(&label(&fill("{by}. Already answered:", &[("by", &by)]), &["caption", "dim-label"]));
        row.append(&label(entry.answer.lines().next().unwrap_or_default(), &[]));
        let open = button(&t("Open"));
        let (u, path) = (ui.clone(), entry.path.clone());
        open.connect_clicked(move |_| crate::lookup::open_note(&u, &path));
        row.append(&open);
        return row;
    }
    let waiting = listed.entry.is_some();
    let about = match (&listed.asked.said, waiting) {
        (Some(said), _) => fill("{by}. {who} answered:", &[("by", &by), ("who", &said.by)]),
        (None, true) => fill("{by}. Nobody answered, so it's in your folder, waiting for an answer.", &[("by", &by)]),
        (None, false) => fill("{by}. Nobody answered.", &[("by", &by)]),
    };
    row.append(&label(&about, &["caption", "dim-label"]));
    let (frame, answer) = answer_box(listed.asked.said.as_ref().map_or("", |s| s.text.as_str()));
    row.append(&frame);
    let keep = button("");
    // Without an answer it can still be added, once, to be answered later.
    let name = move |b: &gtk::Button, empty: bool| {
        b.set_label(&if empty && !waiting { t("Add without an answer") } else { t("Add") });
        b.set_sensitive(!(empty && waiting));
    };
    name(&keep, text_of(&answer).trim().is_empty());
    let (k, a) = (keep.clone(), answer.clone());
    answer.buffer().connect_changed(move |_| name(&k, text_of(&a).trim().is_empty()));
    let (u, note, question) = (ui.clone(), note.to_path_buf(), listed.asked.question.clone());
    keep.connect_clicked(move |b| if add(&u, &note, &question, &text_of(&answer)) {
        b.set_label(&t("Added"));
        answer.set_editable(false);
        // A greyed-out button would take the keyboard with it: Escape must still close the list.
        answer.grab_focus();
        b.set_sensitive(false);
    });
    row.append(&keep);
    row
}

/// The questions from the meeting saved as `note`, and room for one more.
pub fn open(ui: &Rc<Ui>, note: &Path) {
    let list = gtk::Box::new(gtk::Orientation::Vertical, 26);
    list.set_margin_top(6); list.set_margin_bottom(24); list.set_margin_start(24); list.set_margin_end(24);
    list.append(&label(&t("Add the ones worth keeping to your questions and answers. You can change the answer first."), &["dim-label"]));
    for l in listed(ui, note) { list.append(&row(ui, note, &l)) }

    let own = gtk::Box::new(gtk::Orientation::Vertical, 8);
    own.append(&label(&t("Add a question of your own"), &["heading"]));
    let question = gtk::Entry::builder().placeholder_text(t("Question")).build();
    let (frame, answer) = answer_box("");
    let keep = button(&t("Add"));
    keep.set_sensitive(false);
    let k = keep.clone();
    question.connect_changed(move |q| k.set_sensitive(!q.text().trim().is_empty()));
    own.append(&question); own.append(&frame); own.append(&keep);
    let (u, n) = (ui.clone(), note.to_path_buf());
    keep.connect_clicked(move |_| if add(&u, &n, &question.text(), &text_of(&answer)) {
        u.toast(&t("Question added"));
        question.set_text("");
        answer.buffer().set_text("");
        question.grab_focus();
    });
    list.append(&own);

    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&gtk::ScrolledWindow::builder().child(&list).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build()));
    adw::Dialog::builder().title(t("Questions from this meeting")).content_width(620).content_height(620).child(&view).build().present(Some(&ui.win));
}

/// Whether the home screen offers a folder for questions and answers.
/// Not before the first meeting is saved: until then, the meeting is what to start with.
pub fn offered(ui: &Ui) -> bool {
    ui.store.borrow().as_ref().is_some_and(|s| Transcriber::load(&data_dir()).offers_questions(s.vault()) && s.has_saved())
}

/// The offer itself: make the folder, choose one, or neither.
pub fn offer(ui: &Rc<Ui>) -> gtk::Box {
    let row = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).css_classes(["offer"]).build();
    row.append(&label(&t("Keep the answers you give often in a folder, and Elg finds them for you."), &[]));
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    row.append(&buttons);
    let pill = |name: &str, tip: &str| gtk::Button::builder().label(name).tooltip_text(tip).valign(gtk::Align::Center).css_classes(["flat"]).build();
    let no = pill(&t("No thanks"), &t("You can choose a folder in Settings later"));
    let u = ui.clone();
    no.connect_clicked(move |_| done(&u, Transcriber::load(&data_dir()).without_questions(&data_dir())));
    let choose = pill(&t("Choose…"), &t("Use a folder you already have among your notes"));
    let u = ui.clone();
    choose.connect_clicked(move |_| choose_folder(&u));
    let make = pill(&fill("Create {folder}", &[("folder", &questions::QUESTIONS_DIR)]), &t("A new folder among your notes"));
    make.remove_css_class("flat");
    let u = ui.clone();
    make.connect_clicked(move |_| use_folder(&u, None));
    for b in [&make, &choose, &no] { buttons.append(b) }
    row
}

fn choose_folder(ui: &Rc<Ui>) {
    let Some(vault) = ui.store.borrow().as_ref().map(|s| s.vault().to_path_buf()) else { return };
    let u = ui.clone();
    gtk::FileDialog::builder().title(t("Choose the folder with your questions and answers")).initial_folder(&gtk::gio::File::for_path(vault)).build()
        .select_folder(Some(&ui.win), gtk::gio::Cancellable::NONE, move |chosen| {
            if let Some(folder) = chosen.ok().and_then(|f| f.path()) { use_folder(&u, Some(&folder)) }
        });
}

fn use_folder(ui: &Rc<Ui>, folder: Option<&Path>) {
    let Some(vault) = ui.store.borrow().as_ref().map(|s| s.vault().to_path_buf()) else { return };
    done(ui, Transcriber::load(&data_dir()).use_questions(&data_dir(), &vault, folder));
}

fn done(ui: &Rc<Ui>, result: std::io::Result<()>) {
    if let Err(e) = result { ui.toast(&t(&e.to_string())) }
    ui.refresh();
    ui.reindex();
}

/// The questions without an answer, for the home screen.
pub fn unanswered(ui: &Ui) -> Vec<Entry> {
    ui.index.read().map(|ix| ix.open_questions().cloned().collect()).unwrap_or_default()
}
