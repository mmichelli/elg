//! The vault window: answers from the local index as you type.  The same
//! window is used to look something up and to load a note into the notepad.
use crate::Ui;
use adw::prelude::*;
use gtk::{gdk, gio, glib, pango};
use elg_core::meeting::MEETINGS_DIR;
use elg_core::words::{fill, t};
use elg_core::{Hit, Phase};
use std::{cell::RefCell, path::Path, rc::Rc};

#[derive(Clone, Copy, PartialEq)]
pub enum Mode { Lookup, Load }

/// Open a note in the app this computer opens Markdown files with: Obsidian, if that is the one.
pub fn open_note(ui: &Rc<Ui>, path: &Path) {
    let u = ui.clone();
    gtk::FileLauncher::new(Some(&gio::File::for_path(path))).launch(Some(&ui.win), gio::Cancellable::NONE, move |r| if r.is_err() { u.toast(&t("That note didn't open. Is it still in your folder?")) });
}

/// A note's line as it reads: bold words, and a box before a task.
fn line_shown(line: &str) -> gtk::Box {
    let shown = elg_core::shown::shown(line);
    let markup: String = shown.runs.iter().map(|r| {
        let text = glib::markup_escape_text(&r.text);
        if r.bold { format!("<b>{text}</b>") } else { text.to_string() }
    }).collect();
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let words = gtk::Label::builder().label(markup).use_markup(true).xalign(0.0).hexpand(true).wrap(true).lines(3).ellipsize(pango::EllipsizeMode::End).build();
    if let Some(done) = shown.done {
        // A mark and not a control: it is ticked in the note, not here.  Who can't see it hears it with the words.
        row.append(&gtk::Image::builder().icon_name(if done { "checkbox-checked-symbolic" } else { "checkbox-symbolic" }).css_classes(["dim-label"])
            .accessible_role(gtk::AccessibleRole::Presentation).valign(gtk::Align::Start).build());
        let said: String = shown.runs.iter().map(|r| r.text.as_str()).collect();
        words.update_property(&[gtk::accessible::Property::Label(&format!("{said}. {}", if done { t("Done") } else { t("Not done yet") }))]);
    }
    row.append(&words);
    row
}

pub fn open(ui: &Rc<Ui>, mode: Mode) { show(ui, mode); }

/// A letter typed on the home screen, when nothing there took the key, opens the search with
/// that letter in it.  The field types it itself, and those that follow until it has the keyboard.
pub fn follow_typing(ui: &Rc<Ui>) {
    let keys = gtk::EventControllerKey::new();
    let (u, field) = (ui.clone(), glib::WeakRef::<gtk::Text>::new());
    keys.connect_key_pressed(move |keys, key, _, held| {
        if let Some(field) = field.upgrade().filter(|f| f.root().is_some() && !f.has_focus()) {
            return if keys.forward(&field) { glib::Propagation::Stop } else { glib::Propagation::Proceed }
        }
        let command = held.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK | gdk::ModifierType::SUPER_MASK);
        let at_home = u.stack.visible_child_name().as_deref() == Some("home") && u.win.visible_dialog().is_none() && u.store.borrow().is_some();
        if !at_home || !key.to_unicode().is_some_and(|types| elg_core::keys::begins_search(types, command)) { return glib::Propagation::Proceed }
        let Some(typed) = show(&u, Mode::Lookup).and_then(|entry| entry.delegate()).and_downcast::<gtk::Text>() else { return glib::Propagation::Proceed };
        keys.forward(&typed);
        field.set(Some(&typed));
        glib::Propagation::Stop
    });
    ui.win.add_controller(keys);
}

/// What stands over the list where the list does not say it itself: that nothing was found, or
/// that these are not all.  Nothing until something is `asked`.
fn over_the_list(asked: bool, found: usize, more: bool) -> String {
    if !asked { return String::new() }
    if found == 0 { return t("Nothing found.") }
    if more { fill("The {n} that fit best", &[("n", &found)]) } else { String::new() }
}

/// The window, and the field in it.
fn show(ui: &Rc<Ui>, mode: Mode) -> Option<gtk::SearchEntry> {
    if ui.store.borrow().is_none() { ui.toast(&t("Choose a folder for your notes first")); return None }
    // Only while the meeting's notes are on screen is there somewhere to put a line.
    let typing = ui.phase() != Phase::Idle && ui.stack.visible_child_name().as_deref() == Some("meeting");
    let entry = gtk::SearchEntry::builder().placeholder_text(if mode == Mode::Lookup { t("Search your notes") } else { t("Find a note to start from") }).hexpand(true).build();
    entry.set_search_delay(0);
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).build();
    let count = gtk::Label::builder().xalign(0.0).css_classes(["caption", "dim-label", "beside"]).build();
    // Enter opens what is chosen, as anywhere: only where it does something else is that said, once there is something to choose.
    let says_keys = mode == Mode::Lookup && typing;
    let hint = gtk::Label::builder().label(t("Enter inserts it into your notes  \u{00b7}  Ctrl O opens the note"))
        .xalign(0.0).css_classes(["caption", "dim-label", "beside"]).margin_bottom(8).margin_top(4).build();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 6);
    body.append(&entry); body.append(&count);
    body.append(&gtk::ScrolledWindow::builder().child(&list).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build());
    body.append(&hint);
    let win = adw::Dialog::builder().content_width(680).content_height(440)
        .title(if mode == Mode::Lookup { t("Look up in your notes") } else { t("Start from one of your notes") }).child(&body).focus_widget(&entry).build();
    win.add_css_class("spot");
    win.add_css_class("elg");

    let hits: Rc<RefCell<Vec<Hit>>> = Rc::default();
    let fill = {
        let (ui, list, hits, count, hint) = (ui.clone(), list.clone(), hits.clone(), count.clone(), hint.clone());
        move |q: &str| {
            // One more than is shown is asked for, to know whether there were more.
            let shown = if mode == Mode::Lookup { 20 } else { 50 };
            let mut found = match ui.index.read() {
                Ok(ix) => if mode == Mode::Lookup { ix.look_up(q, shown + 1) } else { ix.notes(q, shown + 1) },
                Err(_) => vec![],
            };
            let more = found.len() > shown;
            found.truncate(shown);
            list.remove_all();
            let months = [t("Jan"), t("Feb"), t("Mar"), t("Apr"), t("May"), t("Jun"), t("Jul"), t("Aug"), t("Sep"), t("Oct"), t("Nov"), t("Dec")];
            for h in &found {
                let when: chrono::DateTime<chrono::Local> = h.modified.into();
                // A meeting has its day in its name.
                let edited = if h.folder == MEETINGS_DIR { String::new() } else { fill("edited {day} {month}", &[("day", &chrono::Datelike::day(&when)), ("month", &months[chrono::Datelike::month0(&when) as usize])]) };
                let meta = [h.folder.as_str(), &edited].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ");
                let head = gtk::Box::new(gtk::Orientation::Horizontal, 10);
                // A long title is cut: the box keeps its width whatever is listed in it.
                head.append(&gtk::Label::builder().label(&h.title).css_classes(["heading"]).xalign(0.0).ellipsize(pango::EllipsizeMode::End).build());
                head.append(&gtk::Label::builder().label(meta).css_classes(["caption", "dim-label"]).xalign(0.0).ellipsize(pango::EllipsizeMode::End).build());
                let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
                row.set_margin_top(8); row.set_margin_bottom(8);
                row.append(&head);
                row.append(&line_shown(&h.excerpt));
                list.append(&row);
            }
            if let Some(first) = list.row_at_index(0) { list.select_row(Some(&first)) }
            let asked = if mode == Mode::Lookup { elg_core::vault::asks(q) } else { !q.trim().is_empty() };
            count.set_text(&over_the_list(asked, found.len(), more));
            hint.set_visible(says_keys && !found.is_empty());
            *hits.borrow_mut() = found;
        }
    };
    fill("");
    let f = fill.clone();
    entry.connect_search_changed(move |e| f(&e.text()));

    let pick = {
        let (ui, list, hits, win) = (ui.clone(), list.clone(), hits.clone(), win.clone());
        move || {
            let Some(hit) = list.selected_row().and_then(|r| hits.borrow().get(r.index() as usize).cloned()) else { return };
            match mode {
                Mode::Lookup if typing => {
                    ui.notes.buffer().insert_at_cursor(&format!("{} ([[{}]])", elg_core::shown::words(&hit.excerpt), hit.link));
                }
                // A meeting opens here; any other note where notes are edited.
                Mode::Lookup if hit.folder == MEETINGS_DIR => ui.open_saved(hit.path.clone()),
                Mode::Lookup => open_note(&ui, &hit.path),
                Mode::Load => {
                    ui.flush_notes();
                    if ui.with(|s| s.load_note(&hit.path)).is_some() { ui.show_meeting() }
                }
            }
            win.close();
        }
    };
    let p = pick.clone();
    entry.connect_activate(move |_| p());
    let p = pick.clone();
    list.connect_row_activated(move |_, _| p());

    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let (ui2, list2, hits2, win2) = (ui.clone(), list.clone(), hits.clone(), win.clone());
    keys.connect_key_pressed(move |_, key, _, mods| {
        let step = |d: i32| {
            let at = list2.selected_row().map_or(-1, |r| r.index());
            if let Some(r) = list2.row_at_index((at + d).max(0)) { list2.select_row(Some(&r)); }
        };
        match key {
            gdk::Key::Escape => { win2.close(); }
            gdk::Key::Down => step(1),
            gdk::Key::Up => step(-1),
            gdk::Key::o if mods.contains(gdk::ModifierType::CONTROL_MASK) && mode == Mode::Lookup => {
                if let Some(h) = list2.selected_row().and_then(|r| hits2.borrow().get(r.index() as usize).cloned()) { open_note(&ui2, &h.path) }
            }
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    win.add_controller(keys);
    win.present(Some(&ui.win));
    Some(entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_that_shows_what_was_found_is_not_counted() {
        assert_eq!([over_the_list(true, 1, false), over_the_list(true, 7, false), over_the_list(false, 50, true), over_the_list(false, 0, false)], [""; 4]);
        assert_eq!(over_the_list(true, 0, false), "Nothing found.");
        assert_eq!(over_the_list(true, 20, true), "The 20 that fit best");
    }
}
