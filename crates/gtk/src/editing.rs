//! The notepads answering to the keys the user chose.  What a key does is the
//! core's to say (elg_core::editing); this asks it, and puts the answer in.
use crate::Ui;
use elg_core::editing::{Did, Editing, Style, Then};
use elg_core::keys::Key;
use gtk::{gdk, glib, prelude::*};
use std::cell::RefCell;

thread_local!(static EDITING: RefCell<Editing> = RefCell::default());

/// Take up the keys the user chose, if they are others than now.
pub fn follow(ui: &Ui) {
    let chosen = Style::named(&elg_core::Transcriber::load(&glib::user_data_dir().join("elg")).editor);
    EDITING.with_borrow_mut(|e| if chosen != e.style() { *e = Editing::new(chosen) });
    show(ui);
}

/// The mode, and a cursor like a block where letters are commands.
fn show(ui: &Ui) {
    let (mode, commands) = EDITING.with_borrow(|e| (e.mode(), e.takes_typing()));
    ui.mode.set_label(mode);
    ui.mode.set_visible(!mode.is_empty());
    for view in [&ui.notes, &ui.saved_text] { view.set_overwrite(commands) }
}

/// A key in a notepad.  True when it was one of the chosen style's: `named`
/// is the key as the keymap has it, `key` what it types as it is held.
/// Whether this key leaves the note for the next stop, or with Shift the one before: Tab does
/// on a saved note, where nothing is moved in; in a meeting's notes it is the list's key.
fn leaves(saved: bool, key: &Key) -> bool { saved && key.name == "tab" }

pub fn press(ui: &Ui, named: &Key, key: gdk::Key) -> bool {
    let Some(view) = [&ui.notes, &ui.saved_text].into_iter().find(|v| v.has_focus() && v.is_editable()) else { return false };
    if leaves(view == &ui.saved_text, named) { return false }
    let typed = letter(key);
    let held = named.ctrl || named.alt || named.cmd;
    // Alt+< is Alt+Shift+, on some keyboards: the sign it types counts too.
    let signed = typed.map(|c| Key { shift: false, name: c.to_lowercase().to_string(), ..named.clone() });
    let buffer = view.buffer();
    let place = |mark: &gtk::TextMark| buffer.iter_at_mark(mark).offset() as usize;
    let (anchor, at) = (place(&buffer.selection_bound()), place(&buffer.get_insert()));
    let did = EDITING.with_borrow_mut(|e| {
        let wanted = |k: &Key| e.wants().iter().find(|w| Key::parse(w, false).as_ref() == Some(k)).copied();
        let sign = signed.as_ref().filter(|s| held && !s.name.chars().all(char::is_alphanumeric));
        let typing = e.takes_typing() && !held;
        let name = match wanted(named).or_else(|| sign.and_then(wanted)) {
            Some(name) => name.to_string(),
            None if typing && matches!(named.name.as_str(), "enter" | "backspace") => named.name.clone(),
            None if typing => typed?.to_string(),
            None => return None,
        };
        let (start, end) = buffer.bounds();
        e.press(&buffer.text(&start, &end, true), anchor, at, &name)
    });
    let Some(did) = did else { return false };
    put(view, did, ui);
    show(ui);
    true
}

/// What a key types, with the accents that wait for a letter as signs of their own: `^` and `~` are commands in Vim.
fn letter(key: gdk::Key) -> Option<char> {
    match key {
        gdk::Key::dead_circumflex => Some('^'),
        gdk::Key::dead_tilde => Some('~'),
        gdk::Key::dead_grave => Some('`'),
        _ => key.to_unicode().filter(|c| !c.is_control()),
    }
}

fn put(view: &gtk::TextView, did: Did, ui: &Ui) {
    let buffer = view.buffer();
    if let Some((from, to, with)) = did.change {
        buffer.begin_user_action();
        let (mut from, mut to) = (buffer.iter_at_offset(from as i32), buffer.iter_at_offset(to as i32));
        buffer.delete(&mut from, &mut to);
        buffer.insert(&mut from, &with);
        buffer.end_user_action();
    }
    match did.then {
        Some(Then::Undo) => buffer.undo(),
        Some(Then::Redo) => buffer.redo(),
        Some(Then::Palette) => { let _ = WidgetExt::activate_action(&ui.win, "win.palette", None); }
        None => buffer.select_range(&buffer.iter_at_offset(did.at as i32), &buffer.iter_at_offset(did.anchor as i32)),
    }
    view.scroll_mark_onscreen(&buffer.get_insert());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_leaves_a_saved_note_and_is_the_list_s_key_in_a_meeting_s_notes() {
        let key = |keys: &str| Key::parse(keys, false).unwrap();
        for tab in ["tab", "shift+tab"] {
            assert!(leaves(true, &key(tab)), "{tab} on a saved note");
            assert!(!leaves(false, &key(tab)), "{tab} in a meeting's notes");
        }
        assert!(!leaves(true, &key("enter")));
    }
}
