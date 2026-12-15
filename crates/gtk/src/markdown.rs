//! Markdown shown formatted while you type.  The text in the editor stays
//! plain Markdown; this only changes how it looks.  The markers (`##`, `**`)
//! are hidden except on the line the cursor is on.
use gtk::prelude::*;
use regex::Regex;
use std::{cell::Cell, rc::Rc, sync::OnceLock};

fn patterns() -> &'static [(Regex, &'static str, usize); 5] {
    static P: OnceLock<[(Regex, &'static str, usize); 5]> = OnceLock::new();
    P.get_or_init(|| [
        (Regex::new(r"\*\*([^*]+)\*\*").unwrap(), "bold", 2),
        (Regex::new(r"`([^`]+)`").unwrap(), "code", 1),
        (Regex::new(r"\[\[([^\]]+)\]\]").unwrap(), "link", 2),
        (Regex::new(r"\*([^*\s][^*]*)\*").unwrap(), "italic", 1),
        (Regex::new(r"\b_([^_\s][^_]*)_\b").unwrap(), "italic", 1),
    ])
}

pub fn attach(view: &gtk::TextView) {
    let b = view.buffer();
    let grey = gtk::gdk::RGBA::new(0.5, 0.5, 0.5, 1.0);
    b.create_tag(Some("h1"), &[("weight", &800), ("scale", &1.55)]);
    b.create_tag(Some("h2"), &[("weight", &700), ("scale", &1.3)]);
    b.create_tag(Some("h3"), &[("weight", &700), ("scale", &1.1)]);
    b.create_tag(Some("bold"), &[("weight", &700)]);
    b.create_tag(Some("italic"), &[("style", &gtk::pango::Style::Italic)]);
    b.create_tag(Some("code"), &[("family", &"monospace"), ("scale", &0.92)]);
    b.create_tag(Some("link"), &[("foreground-rgba", &gtk::gdk::RGBA::new(0.21, 0.52, 0.89, 1.0))]);
    b.create_tag(Some("quote"), &[("style", &gtk::pango::Style::Italic), ("foreground-rgba", &grey), ("left-margin", &14)]);
    b.create_tag(Some("mark"), &[("foreground-rgba", &grey)]);
    b.create_tag(Some("hide"), &[("invisible", &true)]);
    let line = Rc::new(Cell::new(-1));
    let l = line.clone();
    b.connect_changed(move |b| { l.set(cursor_line(b)); restyle(b) });
    b.connect_cursor_position_notify(move |b| {
        let now = cursor_line(b);
        if now != line.get() { line.set(now); restyle(b) }
    });
    restyle(&b);
}

fn cursor_line(b: &gtk::TextBuffer) -> i32 { b.iter_at_mark(&b.get_insert()).line() }

fn restyle(b: &gtk::TextBuffer) {
    let (start, end) = b.bounds();
    b.remove_all_tags(&start, &end);
    let here = cursor_line(b);
    let text = b.text(&start, &end, true).to_string();
    for (n, line) in text.split('\n').enumerate() {
        let n = n as i32;
        let tag = |name: &str, from: usize, to: usize| {
            if let (Some(i), Some(j)) = (b.iter_at_line_index(n, from as i32), b.iter_at_line_index(n, to as i32)) { b.apply_tag_by_name(name, &i, &j) }
        };
        // A marker: greyed on the cursor's line, hidden everywhere else.
        let marker = |from: usize, to: usize| tag(if n == here { "mark" } else { "hide" }, from, to);
        let hashes = line.bytes().take_while(|c| *c == b'#').count();
        if (1..=3).contains(&hashes) && line[hashes..].starts_with(' ') {
            tag(["h1", "h2", "h3"][hashes - 1], 0, line.len());
            marker(0, hashes + 1);
        } else if line.starts_with("> ") {
            tag("quote", 0, line.len());
            marker(0, 2);
        } else {
            let indent = line.len() - line.trim_start().len();
            if line[indent..].starts_with("- ") || line[indent..].starts_with("* ") { tag("mark", indent, indent + 1) }
        }
        let mut taken: Vec<(usize, usize)> = vec![];
        for (re, name, width) in patterns() {
            for m in re.find_iter(line) {
                if taken.iter().any(|(a, z)| m.start() < *z && *a < m.end()) { continue }
                taken.push((m.start(), m.end()));
                tag(name, m.start() + width, m.end() - width);
                marker(m.start(), m.start() + width);
                marker(m.end() - width, m.end());
            }
        }
    }
}
