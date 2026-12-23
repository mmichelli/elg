//! The look the user, or their assistant, has set (`elg_core::look`), worn
//! by the window and followed while the app runs.

use crate::Ui;
use elg_core::{look::{Look, FILE}, words};
use gtk::glib;
use std::{cell::RefCell, rc::Rc, time::SystemTime};

thread_local! {
    static WORN: gtk::CssProvider = gtk::CssProvider::new();
    static NOW: RefCell<Look> = RefCell::new(Look::default());
    /// The columns text is set in, on every page.
    static COLUMNS: RefCell<Vec<adw::Clamp>> = const { RefCell::new(Vec::new()) };
}

pub fn now() -> Look { NOW.with_borrow(Look::clone) }

/// A column of text: as wide as the look says, now and when the look changes.
pub fn column(clamp: &adw::Clamp) {
    clamp.set_maximum_size(now().column as i32);
    COLUMNS.with_borrow_mut(|all| all.push(clamp.clone()));
}

/// The look as styles.  `system` is the size of the system's text in pixels:
/// the app's sizes are given against it, so that text the user has asked
/// their computer to enlarge is enlarged here too.  `variables` is whether
/// this GTK knows CSS variables.
fn css(look: &Look, system: f64, variables: bool) -> String {
    let em = look.text / system;
    let [h3, _, h1] = look.headings();
    let mut css = format!(".notepad {{ font-size: {em:.4}em; line-height: {:.3}; }}\n.doc-title {{ font-size: {:.4}em; }}\n.section {{ font-size: {h3:.3}em; }}\n", look.line, em * h1);
    if !look.font.is_empty() { css += &format!("window, popover, dialog, toast, tooltip {{ font-family: \"{}\"; }}\n", look.font) }
    if !look.accent.is_empty() {
        let a = &look.accent;
        css += &format!("@define-color accent_bg_color {a};\n@define-color accent_color {a};\n");
        if variables { css += &format!(":root {{ --accent-bg-color: {a}; --accent-color: {a}; }}\n") }
    }
    if !look.keys { css += ".key { font-size: 0; opacity: 0; }\n" }
    css
}

/// The size of the system's text, in pixels.
fn system_text() -> f64 {
    let named = gtk::Settings::default().and_then(|s| s.gtk_font_name()).map(|n| gtk::pango::FontDescription::from_string(&n));
    let points = named.map(|d| d.size() as f64 / gtk::pango::SCALE as f64).filter(|p| *p > 4.0).unwrap_or(12.0);
    points * 4.0 / 3.0
}

fn wear(ui: &Ui, look: &Look) {
    let variables = (gtk::major_version(), gtk::minor_version()) >= (4, 16);
    WORN.with(|w| w.load_from_string(&css(look, system_text(), variables)));
    COLUMNS.with_borrow(|all| for c in all { c.set_maximum_size(look.column as i32) });
    for view in [&ui.notes, &ui.saved_text] { crate::markdown::wear(view, look) }
    if !look.tips { ui.hide_tip() }
    NOW.set(look.clone());
}

/// The name of the language now spoken, in that language.
fn spoken(data: &std::path::Path) -> String {
    let code = words::language();
    words::available(data).into_iter().find(|(c, _)| *c == code).map_or(code, |(_, name)| name)
}

/// Speak the language the look names, or else the computer's.  Called before
/// the window is built; says what is wrong with the user's own words, if anything is.
pub fn speak() -> Option<String> {
    let data = glib::user_data_dir().join("elg");
    words::set(&data, &words::choose(&data, &Look::load(&data).0.language, &words::system()))
}

/// Wear the look in the file, and follow the file when it changes.
pub fn follow(ui: &Rc<Ui>) {
    let file = glib::user_data_dir().join("elg").join(FILE);
    let changed = move || std::fs::metadata(&file).and_then(|m| m.modified()).ok();
    let read = |ui: &Rc<Ui>| {
        let data = glib::user_data_dir().join("elg");
        let (look, wrong) = Look::load(&data);
        wear(ui, &look);
        // Another language: what is said from now on is in it, and what is already on the pages at the next start.
        let code = words::choose(&data, &look.language, &words::system());
        if code != words::language() {
            let unread = words::set(&data, &code);
            ui.toast(&words::fill("{language} from the next time Elg starts. Some of the text changes now.", &[("language", &spoken(&data))]));
            if let Some(unread) = unread { ui.toast(&unread) }
        }
        if let Some(wrong) = wrong { ui.toast(&wrong) }
    };
    // Above the app's own styles and its colours: this is what the user asked for.
    WORN.with(|w| gtk::style_context_add_provider_for_display(&gtk::prelude::WidgetExt::display(&ui.win), w, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1));
    read(ui);
    let (ui, mut seen): (Rc<Ui>, Option<SystemTime>) = (ui.clone(), changed());
    glib::timeout_add_seconds_local(1, move || {
        let at = changed();
        if at != seen { seen = at; read(&ui) }
        // The colours may have changed: evening came, or another theme was chosen.
        for view in [&ui.notes, &ui.saved_text] { crate::markdown::colour_links(view, &now()) }
        glib::ControlFlow::Continue
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_look_is_worn_as_styles_and_nothing_is_added_that_was_not_asked_for() {
        // Elg's own look, where the system's text is 16 px: the sizes the app comes with.
        assert_eq!(css(&Look::default(), 16.0, true), ".notepad { font-size: 1.0625em; line-height: 1.500; }\n.doc-title { font-size: 1.8360em; }\n.section { font-size: 1.200em; }\n");
        let look = Look { text: 20.0, font: "Atkinson Hyperlegible".into(), accent: "#aa3355".into(), keys: false, ..Look::default() };
        let worn = css(&look, 16.0, false);
        assert!(worn.contains(".notepad { font-size: 1.2500em;"));
        assert!(worn.contains("font-family: \"Atkinson Hyperlegible\";"));
        assert!(worn.contains("@define-color accent_bg_color #aa3355;") && !worn.contains(":root"));
        assert!(worn.contains(".key { font-size: 0;"));
        assert!(css(&look, 16.0, true).contains(":root { --accent-bg-color: #aa3355;"));
        // Where the system's text is smaller, the same pixels are more of it.
        assert!(css(&Look::default(), 14.0, true).starts_with(".notepad { font-size: 1.2143em;"));
    }
}
