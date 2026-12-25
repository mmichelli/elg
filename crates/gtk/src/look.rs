//! The look the user, or their assistant, has set (`elg_core::look`), worn
//! by the window and followed while the app runs.

use crate::Ui;
use elg_core::{look::{Look, FILE}, words};
use gtk::{glib, pango, prelude::*};
use std::{cell::{Cell, RefCell}, rc::Rc, time::SystemTime};

thread_local! {
    static WORN: gtk::CssProvider = gtk::CssProvider::new();
    static NOW: RefCell<Look> = RefCell::new(Look::default());
    static OWN_NOW: Cell<f64> = const { Cell::new(OWN) };
    /// The columns text is set in, on every page.
    static COLUMNS: RefCell<Vec<adw::Clamp>> = const { RefCell::new(Vec::new()) };
    /// The faces titles and headings are set in now (none: the face of the text), and how far apart the one of them that is here sets its own lines.
    static TITLES: RefCell<(String, f64)> = const { RefCell::new((String::new(), OWN)) };
}

pub fn now() -> Look { NOW.with_borrow(Look::clone) }

/// A column of text: as wide as the look says, now and when the look changes.
pub fn column(clamp: &adw::Clamp) {
    clamp.set_maximum_size(now().column as i32);
    COLUMNS.with_borrow_mut(|all| all.push(clamp.clone()));
}

/// How close each heading is set, from the smallest, as multiples of its own size.
pub const HEADINGS: [f64; 3] = [1.25, 1.2, 1.15];
/// How far apart the system's own face sets its lines, where it cannot be asked: Adwaita Sans.
const OWN: f64 = 1.21;

/// The factor GTK is to be given for lines that stand `apart` times the size of their letters.
/// It takes a line height as a multiple of the face's own, which is more than the size (1.21
/// times in Adwaita Sans), so that 1.5 asked for plainly comes out as 1.82.
pub fn line(apart: f64) -> f64 { apart / OWN_NOW.get() }

/// How far apart the face in use sets its own lines, as a multiple of its size.
fn own_line(on: &impl IsA<gtk::Widget>, font: &str) -> f64 {
    let context = on.pango_context();
    let mut face = context.font_description().unwrap_or_default();
    if !font.is_empty() { face.set_family(font) }
    // Large, so that rounding to whole pixels does not show.
    let size = 100 * pango::SCALE;
    face.set_absolute_size(size as f64);
    let metrics = context.metrics(Some(&face), None);
    let own = (metrics.ascent() + metrics.descent()) as f64 / size as f64;
    if own > 0.5 { own } else { OWN }
}

/// The look as styles: the one scale every page is set in.  Five sizes, each `scale` times the
/// last: asides, the text that is read, and three headings, of which a page's title is the largest.
/// `system` is the size of the system's text in pixels; the sizes are given against it (a rem is
/// the system's text), so that text the user has asked their computer to enlarge is enlarged here
/// too.  `own` is how far apart the face sets its own lines.  `variables` is whether this GTK
/// knows CSS variables.
fn css(look: &Look, system: f64, own: f64, variables: bool) -> String {
    let text = look.text / system;
    let [h3, _, title] = look.headings().map(|h| h * text);
    let small = text / look.scale;
    let [close_h3, _, close_title] = HEADINGS.map(|h| h / own);
    let read = look.line / own;
    let mut css = format!(".elg, .elg .caption, .elg .person {{ font-size: {small:.4}rem; }}\n.notepad, .reading {{ font-size: {text:.4}rem; line-height: {read:.3}; }}\n.section {{ font-size: {h3:.4}rem; line-height: {close_h3:.3}; }}\n.spot entry {{ font-size: {h3:.4}rem; }}\n.doc-title {{ font-size: {title:.4}rem; line-height: {close_title:.3}; }}\n.transcript, .first-item {{ line-height: {read:.3}; }}\n.tip {{ line-height: {:.3}; }}\n", 1.35 / own);
    // The system's own dimmed text (Settings, an empty field) in the same grey as Elg's.
    if variables { css += ":root { --dim-opacity: 70%; }\n" }
    if !look.font.is_empty() { css += &format!("window, popover, dialog, toast, tooltip {{ font-family: \"{}\"; }}\n", look.font) }
    if !look.accent.is_empty() {
        let a = &look.accent;
        css += &format!("@define-color accent_bg_color {a};\n@define-color accent_color {a};\n");
        if variables { css += &format!(":root {{ --accent-bg-color: {a}; --accent-color: {a}; }}\n") }
    }
    if !look.keys { css += ".key { font-size: 0; opacity: 0; }\n" }
    css
}

/// The face of titles and headings, as on the website and in the Mac and Windows apps.  Its files
/// come with Elg (`packaging/fonts`) and are put where the system looks for fonts when Elg is
/// installed: the app itself only names it.
const TITLE_FACE: &str = "Space Grotesk";

/// What the notes need, to set their headings as the pages set theirs.
pub fn titles_now() -> (String, f64) { TITLES.with_borrow(|now| now.clone()) }

/// The faces of titles and headings: their own, and after it the system's, which stands in where
/// the first is not on this computer.  None where the user chose a face: that one is theirs for
/// titles too.
fn title_faces(chosen: &str, system: Option<&str>) -> String {
    if !chosen.is_empty() { return String::new() }
    system.map_or(TITLE_FACE.into(), |system| format!("{TITLE_FACE},{system}"))
}

/// Titles and headings in their faces, their lines as close as the scale says for a face that
/// sets its own lines `own` apart.  A dialog's title is a heading too, at the size the system
/// gives it: its lines are brought as close as a heading's and never set further apart, so with
/// the system's face it is as the system sets it.
fn titles(faces: &str, own: f64) -> String {
    if faces.is_empty() { return String::new() }
    let family = faces.split(',').map(|name| format!("\"{name}\"")).collect::<Vec<_>>().join(", ");
    let [close_h3, _, close_title] = HEADINGS.map(|h| h / own);
    let close_dialog = close_h3.min(1.0);
    format!(".doc-title {{ font-family: {family}; line-height: {close_title:.3}; }}\n.section {{ font-family: {family}; line-height: {close_h3:.3}; }}\n\
             dialog.alert .heading-bin > label {{ font-family: {family}; line-height: {close_dialog:.3}; }}\ndialog windowtitle .title {{ font-family: {family}; }}\n")
}

/// The size of the system's text, in pixels.
fn system_text() -> f64 {
    let named = gtk::Settings::default().and_then(|s| s.gtk_font_name()).map(|n| gtk::pango::FontDescription::from_string(&n));
    let points = named.map(|d| d.size() as f64 / gtk::pango::SCALE as f64).filter(|p| *p > 4.0).unwrap_or(12.0);
    points * 4.0 / 3.0
}

fn wear(ui: &Ui, look: &Look) {
    let variables = (gtk::major_version(), gtk::minor_version()) >= (4, 16);
    let own = own_line(&ui.win, &look.font);
    OWN_NOW.set(own);
    let faces = title_faces(&look.font, ui.win.pango_context().font_description().and_then(|system| system.family()).as_deref());
    let own_titles = if faces.is_empty() { own } else { own_line(&ui.win, &faces) };
    WORN.with(|w| w.load_from_string(&(css(look, system_text(), own, variables) + &titles(&faces, own_titles))));
    TITLES.set((faces, own_titles));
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
            ui.toast(&words::fill("{language} from the next time Elg starts.", &[("language", &spoken(&data))]));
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
        for view in [&ui.notes, &ui.saved_text] { crate::markdown::colour(view, &now()) }
        glib::ControlFlow::Continue
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_have_their_own_face_with_the_systems_behind_it_unless_the_user_chose_one() {
        assert_eq!(title_faces("", Some("Adwaita Sans")), "Space Grotesk,Adwaita Sans");
        assert_eq!(title_faces("", None), "Space Grotesk");
        assert_eq!(title_faces("Atkinson Hyperlegible", Some("Adwaita Sans")), "", "a face the user chose is theirs for titles too");
        // Lines as close as the scale says, for a face that sets its own 1.276 apart: 1.15 for a title, 1.25 for a heading.
        // A dialog's title is a heading too, at the size the system gives it.
        assert_eq!(titles("Space Grotesk,Adwaita Sans", 1.276),
                   ".doc-title { font-family: \"Space Grotesk\", \"Adwaita Sans\"; line-height: 0.901; }\n.section { font-family: \"Space Grotesk\", \"Adwaita Sans\"; line-height: 0.980; }\n\
                    dialog.alert .heading-bin > label { font-family: \"Space Grotesk\", \"Adwaita Sans\"; line-height: 0.980; }\ndialog windowtitle .title { font-family: \"Space Grotesk\", \"Adwaita Sans\"; }\n");
        assert!(titles("Space Grotesk,Adwaita Sans", 1.21).contains("dialog.alert .heading-bin > label { font-family: \"Space Grotesk\", \"Adwaita Sans\"; line-height: 1.000; }"),
                "where the system's face stands in, a dialog's title is as the system sets it");
        assert_eq!(titles("", 1.21), "", "nothing is added for the user's own face");
    }

    #[test]
    fn the_look_is_worn_as_styles_and_nothing_is_added_that_was_not_asked_for() {
        // Elg's own look, where the system's text is 16 px and the face sets its own lines 1.21 apart:
        // 14.17, 17, 20.4 and 29.38 px (24.48 is the notes' second heading), read 1.5 apart.
        assert_eq!(css(&Look::default(), 16.0, 1.21, true), ".elg, .elg .caption, .elg .person { font-size: 0.8854rem; }\n.notepad, .reading { font-size: 1.0625rem; line-height: 1.240; }\n.section { font-size: 1.2750rem; line-height: 1.033; }\n.spot entry { font-size: 1.2750rem; }\n.doc-title { font-size: 1.8360rem; line-height: 0.950; }\n.transcript, .first-item { line-height: 1.240; }\n.tip { line-height: 1.116; }\n:root { --dim-opacity: 70%; }\n");
        let look = Look { text: 20.0, font: "Atkinson Hyperlegible".into(), accent: "#aa3355".into(), keys: false, ..Look::default() };
        let worn = css(&look, 16.0, 1.21, false);
        assert!(worn.contains(".notepad, .reading { font-size: 1.2500rem;"));
        assert!(worn.contains("font-family: \"Atkinson Hyperlegible\";"));
        assert!(worn.contains("@define-color accent_bg_color #aa3355;") && !worn.contains(":root"), "an older GTK is given no variables");
        assert!(worn.contains(".key { font-size: 0;"));
        assert!(css(&look, 16.0, 1.21, true).contains(":root { --accent-bg-color: #aa3355;"));
        // Where the system's text is smaller, the same pixels are more of it.
        assert!(css(&Look::default(), 14.0, 1.21, true).contains(".notepad, .reading { font-size: 1.2143rem;"));
        // A face that sets its own lines further apart is given a smaller factor for the same 1.5.
        assert!(css(&Look::default(), 16.0, 1.36, true).contains("font-size: 1.0625rem; line-height: 1.103;"));
    }
}
