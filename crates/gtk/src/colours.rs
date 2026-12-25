//! The colours the app wears: Elg's own, as on the website, or the computer's.
//!
//! On Omarchy the computer's are those of its current theme, and they change
//! with it.  Elsewhere they are the desktop's, which libadwaita follows by
//! itself, so nothing is added.

use std::path::PathBuf;

use adw::prelude::*;
use gtk::{gio, glib};

/// A palette: `#rrggbb` each, and nothing else, as they are written into CSS.
#[derive(Debug, Clone, PartialEq)]
struct Palette { dark: bool, ground: String, page: String, raised: String, ink: String, accent: String, on_accent: String }

impl Palette {
    /// The website's colours (docs/design-system.md).
    fn elg(dark: bool) -> Self {
        let [ground, page, raised, ink, accent, on_accent] = if dark {
            ["#12161E", "#1A2030", "#232B3D", "#EEF1F6", "#8FB1EA", "#12161E"]
        } else {
            ["#F5F6F3", "#FFFFFF", "#FFFFFF", "#18233A", "#2F63B0", "#FFFFFF"]
        }.map(String::from);
        Palette { dark, ground, page, raised, ink, accent, on_accent }
    }
    /// The colours of an Omarchy theme, from its colors.toml.  None when one
    /// that is needed is missing or is not a colour.
    fn omarchy(toml: &str) -> Option<Self> {
        let colour = |key: &str| toml.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == key)
            .map(|(_, v)| v.trim().trim_matches('"').to_string()).filter(|v| light(v).is_some());
        let (ground, ink, accent) = (colour("background")?, colour("foreground")?, colour("accent")?);
        let raised = colour("lighter_background").unwrap_or_else(|| ground.clone());
        let dark = light(&ground)? < light(&ink)?;
        // Whichever of the two reads better on the accent.
        let on_accent = if contrast(&ground, &accent)? > contrast(&ink, &accent)? { &ground } else { &ink }.clone();
        Some(Palette { dark, page: ground.clone(), ground, raised, ink, accent, on_accent })
    }
    /// With `variables`, also for a GTK that knows CSS variables.
    fn css(&self, variables: bool) -> String {
        let Palette { ground, page, raised, ink, accent, on_accent, .. } = self;
        let named = [
            ("window-bg", ground), ("window-fg", ink), ("view-bg", page), ("view-fg", ink),
            ("headerbar-bg", ground), ("headerbar-fg", ink), ("headerbar-backdrop", ground),
            ("sidebar-bg", ground), ("sidebar-fg", ink), ("sidebar-backdrop", ground),
            ("card-bg", raised), ("card-fg", ink), ("popover-bg", raised), ("popover-fg", ink), ("dialog-bg", raised), ("dialog-fg", ink),
            ("accent-bg", accent), ("accent-fg", on_accent), ("accent", accent),
        ];
        // libadwaita reads the variables from 1.6 on.  Before that, as on
        // Ubuntu 24.04, it reads the named ones, and GTK would complain of the others.
        let newer: String = named.iter().map(|(name, c)| format!("--{name}-color: {c}; ")).collect();
        let older: String = named.iter().map(|(name, c)| format!("@define-color {}_color {c};\n", name.replace('-', "_"))).collect();
        if variables { format!("{older}:root {{ {newer}}}\n") } else { older }
    }
}

/// Whether this GTK knows CSS variables: 4.16 and later.
fn variables_known() -> bool { (gtk::major_version(), gtk::minor_version()) >= (4, 16) }

/// How light `#rrggbb` is, from 0 to 1 (WCAG's relative luminance).  None for
/// anything else.
fn light(colour: &str) -> Option<f64> {
    let hex = colour.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let part = |i: usize| {
        let c = u8::from_str_radix(&hex[i..i + 2], 16).expect("two hex digits") as f64 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    Some(0.2126 * part(0) + 0.7152 * part(2) + 0.0722 * part(4))
}

/// How well two colours can be told apart, from 1 to 21 (WCAG).
fn contrast(a: &str, b: &str) -> Option<f64> {
    let (a, b) = (light(a)?, light(b)?);
    Some((a.max(b) + 0.05) / (a.min(b) + 0.05))
}

/// Where Omarchy keeps what is current, on a computer that has it.
fn omarchy() -> Option<PathBuf> {
    Some(glib::home_dir().join(".local/state/omarchy/current")).filter(|d| d.join("theme/colors.toml").exists())
}

thread_local! {
    static WORN: gtk::CssProvider = gtk::CssProvider::new();
}

/// Wear the colours the user chose, now.
pub fn wear() {
    let manager = adw::StyleManager::default();
    let of_the_computer = elg_core::Transcriber::load(&glib::user_data_dir().join("elg")).colours == "computer";
    let theme = omarchy().filter(|_| of_the_computer)
        .and_then(|d| std::fs::read_to_string(d.join("theme/colors.toml")).ok()).and_then(|t| Palette::omarchy(&t));
    manager.set_color_scheme(match &theme {
        Some(t) if t.dark => adw::ColorScheme::ForceDark,
        Some(_) => adw::ColorScheme::ForceLight,
        None => adw::ColorScheme::Default,
    });
    let palette = theme.or_else(|| (!of_the_computer).then(|| Palette::elg(manager.is_dark())));
    WORN.with(|w| w.load_from_string(&palette.map(|p| p.css(variables_known())).unwrap_or_default()));
}

/// Wear the colours from the start, and change when the computer does.
pub fn follow(display: &gtk::gdk::Display) {
    WORN.with(|w| gtk::style_context_add_provider_for_display(display, w, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION));
    wear();
    adw::StyleManager::default().connect_dark_notify(|_| wear());
    // Omarchy puts a new theme in place of the old one, then says so in theme.name.
    let Some(dir) = omarchy() else { return };
    let Ok(monitor) = gio::File::for_path(dir).monitor_directory(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE) else { return };
    monitor.connect_changed(|_, _, _, _| wear());
    // It watches for as long as the app runs.
    std::mem::forget(monitor);
}

#[cfg(test)]
mod tests {
    use super::*;

    const NORD: &str = "mode = \"dark\"\n\naccent = \"#81a1c1\"\nbackground = \"#2e3440\"\ndark_background = \"#222730\"\nlighter_background = \"#3b4252\"\nforeground = \"#d8dee9\"\n";

    #[test]
    fn an_omarchy_theme_gives_its_own_colours() {
        let p = Palette::omarchy(NORD).unwrap();
        assert_eq!((p.dark, p.ground.as_str(), p.ink.as_str(), p.accent.as_str(), p.raised.as_str()), (true, "#2e3440", "#d8dee9", "#81a1c1", "#3b4252"));
        assert!(p.css(true).contains("@define-color accent_bg_color #81a1c1;") && p.css(true).contains("--window-bg-color: #2e3440;"));
    }

    #[test]
    fn an_older_gtk_is_given_only_the_named_colours() {
        let css = Palette::elg(false).css(false);
        assert!(css.contains("@define-color window_bg_color #F5F6F3;") && !css.contains("--"), "{css}");
    }

    #[test]
    fn a_light_theme_is_light_whatever_it_says() {
        let p = Palette::omarchy("background = \"#eff1f5\"\nforeground = \"#4c4f69\"\naccent = \"#1e66f5\"").unwrap();
        assert!(!p.dark);
        assert_eq!((p.on_accent.as_str(), p.raised.as_str()), ("#eff1f5", "#eff1f5"));
    }

    #[test]
    fn only_colours_get_into_the_css() {
        assert_eq!(Palette::omarchy(""), None);
        assert_eq!(Palette::omarchy(&NORD.replace("#81a1c1", "#81a1c1; } * { opacity: 0")), None);
        assert_eq!(Palette::omarchy(&NORD.replace("#2e3440", "#ééé")), None);
    }

    #[test]
    fn elgs_own_colours_can_be_read() {
        for dark in [false, true] {
            let p = Palette::elg(dark);
            for (text, on) in [(&p.ink, &p.ground), (&p.ink, &p.page), (&p.ink, &p.raised), (&p.on_accent, &p.accent), (&p.accent, &p.ground), (&p.accent, &p.raised)] {
                assert!(contrast(text, on).unwrap() >= 4.5, "{text} on {on}");
            }
        }
    }
}
