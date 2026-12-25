//! The keys and the command palette.  Which key does what is the shared
//! keymap's ([`elg_core::keys`]); the window's actions carry the same names.
use crate::Ui;
use adw::prelude::*;
use elg_core::keys::{self, Action, Key, Keymap, Press};
use elg_core::words::{fill, t};
use gtk::{gdk, gio, glib, pango};
use std::{cell::RefCell, path::PathBuf, rc::Rc, time::SystemTime};

/// A button that shows an action's key: beside its name, or else in its tooltip.
struct Shown { action: &'static str, button: gtk::Button, beside: Option<gtk::Label>, tip: String }

thread_local! {
    static KEYMAP: RefCell<Keymap> = RefCell::default();
    static SHOWN: RefCell<Vec<Shown>> = const { RefCell::new(vec![]) };
}

fn file() -> PathBuf { glib::user_config_dir().join("elg").join(keys::FILE) }
fn changed() -> Option<SystemTime> { std::fs::metadata(file()).and_then(|m| m.modified()).ok() }

/// Keep a button's key as the keymap has it.
pub fn show_key(action: &'static str, button: &gtk::Button, beside: Option<gtk::Label>) {
    let tip = button.tooltip_text().unwrap_or_default().to_string();
    SHOWN.with_borrow_mut(|all| all.push(Shown { action, button: button.clone(), beside, tip }));
}

/// Read the keymap file, and say what is wrong in it.
fn load(ui: &Ui) {
    let (map, wrong) = Keymap::load(&file(), false);
    SHOWN.with_borrow(|all| for s in all {
        let key = map.shown(s.action);
        match &s.beside {
            Some(label) => label.set_label(&key),
            None if key.is_empty() => s.button.set_tooltip_text(Some(&s.tip)),
            None => s.button.set_tooltip_text(Some(&format!("{} ({key})", s.tip))),
        }
        s.button.update_property(&[gtk::accessible::Property::KeyShortcuts(&key)]);
    });
    KEYMAP.set(map);
    if let Some(first) = wrong.first() { ui.toast(&fill("A line in your shortcuts file was skipped ({first}). The rest is used.", &[("first", first)])) }
}

/// The key that was pressed, named as in the keymap file.  Shift does not
/// change the name: what the key types without it counts.
fn pressed(key: gdk::Key, code: u32, group: i32, held: gdk::ModifierType) -> Option<Key> {
    use gdk::ModifierType as M;
    let plain = gdk::Display::default().and_then(|d| d.translate_key(code, M::empty(), group)).map_or(key, |(k, ..)| k);
    // That is for letters and signs only: Escape is Escape, whatever else its place on the keyboard types.
    let types = |k: gdk::Key| k.to_unicode().is_some_and(|c| !c.is_control());
    let plain = if types(key) && types(plain) { plain } else { key };
    let name = match plain {
        gdk::Key::Return | gdk::Key::KP_Enter => "enter".into(),
        gdk::Key::ISO_Left_Tab => "tab".into(),
        gdk::Key::Page_Up => "pageup".into(),
        gdk::Key::Page_Down => "pagedown".into(),
        gdk::Key::space => "space".into(),
        other => match other.to_unicode().filter(|c| !c.is_control()) {
            Some(c) => c.to_lowercase().to_string(),
            None => other.name()?.to_lowercase(),
        },
    };
    Some(Key { ctrl: held.contains(M::CONTROL_MASK), alt: held.contains(M::ALT_MASK), shift: held.contains(M::SHIFT_MASK), cmd: held.contains(M::SUPER_MASK), name })
}

fn run(ui: &Ui, action: &str) { let _ = WidgetExt::activate_action(&ui.win, &format!("win.{action}"), None); }

/// Have the keymap's keys run their actions, and follow the file when it changes.
pub fn listen(ui: &Rc<Ui>) {
    load(ui);
    crate::editing::follow(ui);
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let u = ui.clone();
    keys.connect_key_pressed(move |on, key, code, held| {
        // Ctrl or Shift on its way down is not the second key of two.
        if on.current_event().and_then(|e| e.downcast::<gdk::KeyEvent>().ok()).is_some_and(|e| e.is_modifier()) { return glib::Propagation::Proceed }
        let Some(named) = pressed(key, code, on.group() as i32, held) else { return glib::Propagation::Proceed };
        // The list that is up has its numbers; Escape is for Vim first.
        if named.name != "escape" && crate::said::key(&u, &named) { return glib::Propagation::Stop }
        // In the notes, the keys of the chosen editor come before the app's own.
        if !KEYMAP.with_borrow(Keymap::waits) && crate::editing::press(&u, &named, key) { return glib::Propagation::Stop }
        if crate::said::key(&u, &named) { return glib::Propagation::Stop }
        match KEYMAP.with_borrow_mut(|map| map.press(&named)) {
            Press::Run(action) => { run(&u, action); glib::Propagation::Stop }
            Press::Wait | Press::Broken => glib::Propagation::Stop,
            Press::Nothing => glib::Propagation::Proceed,
        }
    });
    ui.win.add_controller(keys);
    let (u, mut seen) = (ui.clone(), changed());
    glib::timeout_add_seconds_local(2, move || {
        let now = changed();
        if now != seen { seen = now; load(&u) }
        glib::ControlFlow::Continue
    });
}

/// Open the keymap file in the text editor; the first time it gets an explanation and an example.
pub fn edit_keymap(ui: &Rc<Ui>) {
    let path = file();
    if let Err(e) = keys::make_file(&path) { ui.toast(&fill("I couldn't create the file for your shortcuts. ({e})", &[("e", &e)])); return }
    let u = ui.clone();
    gtk::FileLauncher::new(Some(&gio::File::for_path(&path))).launch(Some(&ui.win), gio::Cancellable::NONE, move |opened| if opened.is_err() {
        u.toast(&fill("Your shortcuts are in {path}", &[("path", &file().display())]));
    });
}

/// Check Elg: what `elg doctor` finds, listed in the window, each with what to do about it.
pub fn check(ui: &Rc<Ui>) {
    let dialog = adw::AlertDialog::new(Some(&t("Checking…")), None);
    dialog.add_response("close", &t("Close"));
    dialog.present(Some(&ui.win));
    let mut place = elg_core::admin::Place::here();
    // The folder the app has open, which it may not have written down yet.
    if let Some(vault) = ui.store.borrow().as_ref().map(|s| s.vault().to_path_buf()) { place.vault = Some(vault) }
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        // Aside: the microphones are asked for, which takes a moment.
        let Ok(found) = gio::spawn_blocking(move || elg_core::admin::shown(&elg_core::admin::doctor(&place))).await else { return };
        dialog.set_heading(Some(&if found.iter().all(|line| line.ok) { t("Everything is in place") } else { t("Something to put right") }));
        let list = gtk::Box::new(gtk::Orientation::Vertical, 10);
        for line in &found {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            row.append(&gtk::Image::builder().icon_name(if line.ok { "object-select-symbolic" } else { "dialog-warning-symbolic" })
                .accessible_role(gtk::AccessibleRole::Presentation).valign(gtk::Align::Start).margin_top(3).build());
            let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
            words.append(&gtk::Label::builder().label(&line.says).wrap(true).wrap_mode(pango::WrapMode::WordChar).xalign(0.0).build());
            if let Some(to_do) = &line.to_do { words.append(&gtk::Label::builder().label(to_do).selectable(true).wrap(true).wrap_mode(pango::WrapMode::WordChar).xalign(0.0).css_classes(["dim-label"]).build()) }
            row.append(&words);
            list.append(&row);
        }
        dialog.set_extra_child(Some(&list));
        // What the app can put right itself is a button, once for each of its commands that can be given now.
        let mut presses: Vec<&str> = found.iter().filter_map(|line| line.press).collect();
        presses.dedup();
        for action in keys::ACTIONS.iter().filter(|a| presses.contains(&a.id) && ui.win.lookup_action(a.id).is_some_and(|action| action.is_enabled())) { dialog.add_response(action.id, &t(action.title)) }
        dialog.connect_response(None, move |_, id| if id != "close" { run(&ui, id) });
    });
}

/// The key of a command as a button shows it; empty when it has none.
pub fn key_of(id: &str) -> String { KEYMAP.with_borrow(|map| map.shown(id)) }

/// Everything that can be done now, found by typing.
pub fn palette(ui: &Rc<Ui>) {
    let entry = gtk::SearchEntry::builder().placeholder_text(t("What do you want to do?")).hexpand(true).build();
    entry.set_search_delay(0);
    entry.set_margin_top(12); entry.set_margin_start(12); entry.set_margin_end(12);
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).build();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 6);
    body.append(&entry);
    let scroll = gtk::ScrolledWindow::builder().child(&list).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).margin_bottom(8).build();
    body.append(&scroll);
    let on_note = ui.stack.visible_child_name().as_deref() == Some("saved");
    let dialog = adw::Dialog::builder().title(if on_note { t("Actions") } else { t("Commands") }).content_width(520).content_height(420).child(&body).focus_widget(&entry).css_classes(["spot", "elg"]).build();

    let found: Rc<RefCell<Vec<&'static Action>>> = Rc::default();
    let fill = {
        let (ui, list, found) = (ui.clone(), list.clone(), found.clone());
        move |typed: &str| {
            let phase = ui.phase();
            // Notes are written for the meeting on screen.
            let saved = ui.stack.visible_child_name().as_deref() == Some("saved");
            let answer = ui.store.borrow().as_ref().is_some_and(|s| s.answer_up().is_some());
            let mut now: Vec<&Action> = keys::find(typed).into_iter()
                .filter(|a| (keys::can(a.id, phase, answer) || (saved && matches!(a.id, "said" | "resume"))) && ui.win.lookup_action(a.id).is_some_and(|action| action.is_enabled()) && (saved || !keys::of_the_note(a.id))).collect();
            // What is done with the note on screen comes first; `sort_by_key` keeps the order within each.
            now.sort_by_key(|a| !keys::of_the_note(a.id));
            let rest = now.iter().position(|a| !keys::of_the_note(a.id)).filter(|at| *at > 0);
            list.remove_all();
            // Nothing fits what was typed: say so, rather than show an empty box.  (Set after
            // `remove_all`, which takes the placeholder away too.)
            list.set_placeholder(Some(&gtk::Label::builder().label(t("Nothing by that name. Try another word.")).css_classes(["dim-label"]).margin_top(24).build()));
            for a in &now {
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
                row.set_margin_top(9); row.set_margin_bottom(9); row.set_margin_start(8); row.set_margin_end(8);
                row.append(&gtk::Label::builder().label(t(a.title)).xalign(0.0).hexpand(true).ellipsize(pango::EllipsizeMode::End).build());
                row.append(&gtk::Label::builder().label(key_of(a.id)).css_classes(["key"]).build());
                list.append(&row);
            }
            // A line between what is for this note and what is for everywhere.
            list.set_header_func(move |row, _| row.set_header((Some(row.index() as usize) == rest).then(|| gtk::Separator::new(gtk::Orientation::Horizontal)).as_ref()));
            list.select_row(list.row_at_index(0).as_ref());
            *found.borrow_mut() = now;
        }
    };
    fill("");
    entry.connect_search_changed(move |e| fill(&e.text()));

    let pick = {
        let (ui, list, dialog) = (ui.clone(), list.clone(), dialog.clone());
        move || {
            let Some(action) = list.selected_row().and_then(|r| found.borrow().get(r.index() as usize).copied()) else { return };
            dialog.close();
            run(&ui, action.id);
        }
    };
    let p = pick.clone();
    entry.connect_activate(move |_| p());
    list.connect_row_activated(move |_, _| pick());
    let arrows = gtk::EventControllerKey::new();
    arrows.set_propagation_phase(gtk::PropagationPhase::Capture);
    let d = dialog.clone();
    arrows.connect_key_pressed(move |_, key, _, _| {
        let step = match key { gdk::Key::Down => 1, gdk::Key::Up => -1, gdk::Key::Escape => { d.close(); return glib::Propagation::Stop } _ => return glib::Propagation::Proceed };
        let at = list.selected_row().map_or(0, |r| r.index());
        if let Some(row) = list.row_at_index((at + step).max(0)) {
            list.select_row(Some(&row));
            // Typing goes on in the entry, so the list is moved along by hand.
            if let Some(place) = row.compute_bounds(&list) { scroll.vadjustment().clamp_page(place.y().into(), (place.y() + place.height()).into()) }
        }
        glib::Propagation::Stop
    });
    dialog.add_controller(arrows);
    dialog.present(Some(&ui.win));
}
