//! Notes on their way out of Elg, by the clipboard: as formatted text for whatever shows
//! it, a mail or a chat, and as plain text for everything else.
use crate::Ui;
use adw::prelude::*;
use elg_core::{copied, words::t};
use gtk::{gdk, glib};
use std::rc::Rc;

fn put(clipboard: &gdk::Clipboard, html: &str, plain: &str) {
    // Said to be UTF-8: a browser handed the bare text reads æ, ø and å as something else.
    let html = format!("<meta http-equiv=\"content-type\" content=\"text/html; charset=utf-8\">{html}");
    let forms = [gdk::ContentProvider::for_bytes("text/html", &glib::Bytes::from_owned(html.into_bytes())), gdk::ContentProvider::for_value(&plain.to_value())];
    if let Err(e) = clipboard.set_content(Some(&gdk::ContentProvider::new_union(&forms))) { eprintln!("elg: nothing was copied ({e})") }
}

/// A piece of notes: formatted, and as it is written.
pub fn piece(clipboard: &gdk::Clipboard, markdown: &str) { put(clipboard, &copied::html(markdown), markdown) }

/// The notes of the saved meeting on screen, to send to the others.
pub fn notes(ui: &Rc<Ui>) {
    let Some(note) = ui.saved_note() else { return };
    match std::fs::read_to_string(note) {
        Ok(text) => {
            let notes = copied::notes(&text);
            put(&ui.win.clipboard(), &notes.html, &notes.plain);
            ui.toast(&t("Notes copied"))
        }
        Err(e) => ui.toast(&elg_core::Error::Io(e).to_string()),
    }
}

/// Ctrl+C and Ctrl+X take the lines as they are written.  The page hides a line's marks,
/// and the editor's own copy leaves behind what is hidden: bullets, boxes, and quote marks.
pub fn keep_marks(view: &gtk::TextView) {
    let copy = |view: &gtk::TextView| {
        let b = view.buffer();
        let Some((from, to)) = b.selection_bounds() else { return false };
        piece(&view.clipboard(), &b.text(&from, &to, true));
        true
    };
    view.connect_copy_clipboard(move |view| if copy(view) { view.stop_signal_emission_by_name("copy-clipboard") });
    view.connect_cut_clipboard(move |view| if copy(view) {
        view.buffer().delete_selection(true, view.is_editable());
        view.stop_signal_emission_by_name("cut-clipboard")
    });
}
