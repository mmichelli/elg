//! Markdown shown formatted while you type.  The text in the editor stays
//! plain Markdown; this only changes how it looks.  The markers (`##`, `**`)
//! are hidden except on the line the cursor is on.  `- [ ] ` is always hidden:
//! a real checkbox stands in its place, as a bullet does for a list's dash.
use elg_core::checklist::{box_mark, in_code, moment_span, next_line, toggle_line, BoxMark, NextLine};

/// The lines of `text` with whether each is in a code block, where nothing is a box or a moment.
/// Whether a line is styled.  Each mark is found by walking its line, so a pasted line of tens
/// of thousands of letters would hold the window up for minutes: it is shown as written.
fn styled(line: &str) -> bool { line.len() <= 4_000 }

fn lines_of(text: &str) -> impl Iterator<Item = (&str, bool)> { text.split('\n').zip(in_code(text).chain(std::iter::repeat(false))) }
use gtk::{glib, prelude::*};
use regex::Regex;
use std::{cell::{Cell, RefCell}, rc::Rc, sync::OnceLock};

/// Room for a checkbox to the left of its words, and for each space a line is indented by.
const BOX_ROOM: i32 = 30;
const STEP: i32 = 7;
/// What the floating bar covers at the bottom of the page.
const BAR: i32 = 90;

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

/// Have a view's headings and links follow the look: each heading so much
/// larger than the one below it, and links in the look's colour if it has one.
pub fn wear(view: &gtk::TextView, look: &elg_core::look::Look) {
    let tags = view.buffer().tag_table();
    // Headings in the faces of titles, their lines as close as the scale says for the one that is here.
    let (faces, own) = crate::look::titles_now();
    for ((name, scale), close) in ["h3", "h2", "h1"].into_iter().zip(look.headings()).zip(crate::look::HEADINGS) {
        let Some(tag) = tags.lookup(name) else { continue };
        tag.set_scale(scale);
        tag.set_line_height(if faces.is_empty() { crate::look::line(close) } else { close / own } as f32);
        tag.set_family((!faces.is_empty()).then_some(faces.as_str()));
    }
    colour(view, look);
    // Bullets and hanging lines are placed by the width of the letters, which has just changed:
    // once the new size is in the view, they are placed again.
    let view = view.clone();
    glib::timeout_add_local_once(std::time::Duration::from_millis(150), move || if tags.lookup("h1").is_some() { restyle(&view) });
}

/// The one grey of everything that is beside the point: the ink at seven tenths, as `.dim-label` is.
pub fn muted(view: &gtk::TextView) -> gtk::gdk::RGBA {
    let ink = view.color();
    ink.with_alpha(ink.alpha() * 0.7)
}

/// Give links the look's colour, or else the accent of the colours the app wears now, and asides
/// their grey: by day, by night, and in the computer's own theme.
#[allow(deprecated)] // GTK has no other way to ask what a named colour is.
pub fn colour(view: &gtk::TextView, look: &elg_core::look::Look) {
    let accent = || view.style_context().lookup_color("accent_color").unwrap_or(LINK);
    let link = gtk::gdk::RGBA::parse(&look.accent).unwrap_or_else(|_| accent());
    let tags = view.buffer().tag_table();
    for (name, colour) in [("link", link), ("fact", muted(view)), ("mark", muted(view)), ("moment", muted(view)), ("who", view.color())] {
        if let Some(tag) = tags.lookup(name).filter(|tag| tag.foreground_rgba() != Some(colour)) { tag.set_foreground_rgba(Some(&colour)) }
    }
}

/// The colour of a link when no accent is known.
const LINK: gtk::gdk::RGBA = gtk::gdk::RGBA::new(0.18, 0.37, 0.68, 1.0);

/// Show a text view's Markdown formatted.  `toggle` is told the line when the
/// user ticks or unticks a box, by a click or Ctrl+Enter; it changes the text
/// with [`toggle()`], and the box follows the text.
pub fn attach(view: &gtk::TextView, toggle: impl Fn(i32) + 'static) {
    let b = view.buffer();
    // The scale of look.rs: each heading 1.2 times the one below it, set closer than the
    // text, with air above.  How large and how close is the look's, given in `wear`.
    b.create_tag(Some("h1"), &[("weight", &700), ("pixels-below-lines", &4)]);
    b.create_tag(Some("h2"), &[("weight", &700), ("pixels-above-lines", &6), ("pixels-below-lines", &2)]);
    b.create_tag(Some("h3"), &[("weight", &700), ("pixels-above-lines", &2)]);
    b.create_tag(Some("bold"), &[("weight", &600)]);
    b.create_tag(Some("gap"), &[("scale", &0.5)]);
    b.create_tag(Some("close"), &[("scale", &0.12)]);
    b.create_tag(Some("fact"), &[("scale", &0.833)]);
    b.create_tag(Some("italic"), &[("style", &gtk::pango::Style::Italic)]);
    b.create_tag(Some("code"), &[("family", &"monospace"), ("scale", &0.92)]);
    b.create_tag(Some("link"), &[("foreground-rgba", &LINK)]);
    b.create_tag(Some("quote"), &[("style", &gtk::pango::Style::Italic), ("left-margin", &14)]);
    b.create_tag(Some("mark"), &[]);
    b.create_tag(Some("hide"), &[("invisible", &true)]);
    // When an item came up: a quiet aside after the words, its digits all one width.
    // Who said it and when is set one way everywhere: the name in the ink, the time in grey, upright also after a quote.
    b.create_tag(Some("moment"), &[("scale", &0.833), ("style", &gtk::pango::Style::Normal), ("font-features", &"tnum"), ("letter-spacing", &(gtk::pango::SCALE / 5))]);
    b.create_tag(Some("who"), &[("weight", &500)]);
    b.create_tag(Some("whole"), &[("allow-breaks", &false)]);
    b.create_tag(Some("moment-room"), &[("letter-spacing", &(ICON_ROOM * gtk::pango::SCALE))]);
    let line = Rc::new(Cell::new(-1));
    let boxes = attach_boxes(view, Rc::new(toggle));
    let due = Rc::new(Cell::new(false));
    let (l, x, d) = (line.clone(), boxes.clone(), due.clone());
    b.connect_changed(move |_| { l.set(cursor_line(&x.view.buffer())); restyle_soon(&x.view, &d); x.place_soon() });
    b.connect_cursor_position_notify(move |b| {
        leave_the_marker(b);
        let now = cursor_line(b);
        if now != line.get() { line.set(now); restyle_soon(&boxes.view, &due); boxes.place_soon() }
    });
    view.set_tabs(&tabs());
    restyle(view);
}

/// The line being typed on stays clear of the floating bar.  A cursor that
/// isn't on screen is left alone: ticking a box must not move the page.
fn keep_above_the_bar(view: &gtk::TextView) {
    let view = view.clone();
    glib::idle_add_local_once(move || {
        let Some(bar) = view.vadjustment().filter(|_| view.has_focus()) else { return };
        let (cursor, shown) = (view.cursor_locations(None).0, view.visible_rect());
        let bottom = shown.y() + shown.height();
        let hidden = cursor.y() + cursor.height() + BAR - bottom;
        if hidden > 0 && cursor.y() < bottom { bar.set_value(bar.value() + f64::from(hidden)) }
    });
}

/// Where a line starts and ends, without its line break.
fn line_bounds(b: &gtk::TextBuffer, line: i32) -> Option<(gtk::TextIter, gtk::TextIter)> {
    let start = b.iter_at_line(line)?;
    let mut end = start;
    if !end.ends_line() { end.forward_to_line_end(); }
    Some((start, end))
}

/// Whether `line` of the buffer is in a code block, where a box is only an example.
fn in_code_block(b: &gtk::TextBuffer, line: i32) -> bool {
    let text = b.text(&b.start_iter(), &b.end_iter(), true);
    let code = in_code(&text).nth(line as usize).unwrap_or(false);
    code
}

fn line_text(b: &gtk::TextBuffer, line: i32) -> Option<String> {
    let (start, end) = line_bounds(b, line)?;
    Some(b.text(&start, &end, true).to_string())
}

/// The cursor can't stand inside the hidden `- [ ] `: what is typed there would break the box.
fn leave_the_marker(b: &gtk::TextBuffer) {
    if b.has_selection() { return }
    let at = b.iter_at_mark(&b.get_insert());
    let Some(text) = line_text(b, at.line()) else { return };
    let Some(mark) = box_mark(&text).filter(|_| !in_code_block(b, at.line())) else { return };
    if (hidden_from(mark, &text)..mark.to).contains(&(at.line_index() as usize)) {
        if let Some(to) = b.iter_at_line_index(at.line(), mark.to as i32) { b.place_cursor(&to) }
    }
}

/// Backspace right after a box takes the whole box away and leaves the words.
/// False when the cursor is anywhere else.
fn remove_box(b: &gtk::TextBuffer) -> bool {
    if b.has_selection() { return false }
    let mut at = b.iter_at_mark(&b.get_insert());
    let Some(mark) = line_text(b, at.line()).and_then(|l| box_mark(&l)) else { return false };
    if at.line_index() as usize != mark.to || in_code_block(b, at.line()) { return false }
    let Some(mut from) = b.iter_at_line_index(at.line(), mark.from as i32) else { return false };
    b.begin_user_action();
    b.delete(&mut from, &mut at);
    b.end_user_action();
    true
}

/// Enter at the end of a list line starts the next one, or ends the list if this one is empty.
/// Under a line with things said kept below it, the next line opens after them.
fn go_on_with_the_list(b: &gtk::TextBuffer) -> bool {
    let line = cursor_line(b);
    let Some((mut start, mut end)) = line_bounds(b, line) else { return false };
    if b.has_selection() || b.iter_at_mark(&b.get_insert()) != end || in_code_block(b, line) { return false }
    // Things said are kept under the line: the next line comes after them, not in between.
    if let Some((after, opens)) = elg_core::page::below_quotes(&b.text(&b.start_iter(), &b.end_iter(), true), line as usize) {
        let Some((_, mut below)) = line_bounds(b, after as i32) else { return false };
        b.begin_user_action();
        b.insert(&mut below, &opens);
        b.end_user_action();
        b.place_cursor(&below);
        return true
    }
    let Some(next) = next_line(&b.text(&start, &end, true)) else { return false };
    b.begin_user_action();
    match next {
        NextLine::Item(marker) => b.insert(&mut end, &format!("\n{marker}")),
        NextLine::End => b.delete(&mut start, &mut end),
    }
    b.end_user_action();
    true
}

/// What an empty page says, until something is typed.
pub fn hint(view: &gtk::TextView, text: &str) -> gtk::Label {
    // No wider than the column: a long hint would stretch the page, and it would jump at the first letter.
    let label = gtk::Label::builder().label(text).xalign(0.0).can_target(false).wrap(true).width_request(560).max_width_chars(58).css_classes(["dim-label"]).build();
    view.add_overlay(&label, view.left_margin(), 0);
    let b = view.buffer();
    label.set_visible(b.char_count() == 0);
    let shown = label.clone();
    b.connect_changed(move |b| shown.set_visible(b.char_count() == 0));
    label
}

/// Where the hidden part of a line with a box starts: its indent goes too, as the box is moved in instead.
fn hidden_from(mark: BoxMark, line: &str) -> usize {
    if line[..mark.from].trim().is_empty() { 0 } else { mark.from }
}

/// Tick or untick a line, or make it an item.  The cursor stays by the same words.
pub fn toggle(b: &gtk::TextBuffer, line: i32) {
    if in_code_block(b, line) { return }
    let Some((mut start, mut end)) = line_bounds(b, line) else { return };
    let old = b.text(&start, &end, true);
    let new = toggle_line(&old);
    let at = b.iter_at_mark(&b.get_insert());
    let column = (at.line() == line).then(|| at.line_offset());
    let grown = if box_mark(&old).is_some() { 0 } else { new.chars().count() as i32 - old.chars().count() as i32 };
    b.begin_user_action();
    b.delete(&mut start, &mut end);
    b.insert(&mut start, &new);
    if let Some(column) = column {
        let column = (column + grown).min(new.chars().count() as i32);
        if let Some(to) = b.iter_at_line_offset(line, column) { b.place_cursor(&to) }
    }
    b.end_user_action();
}

/// Where a list line's dash is, if it is one without a box.
fn dash(line: &str) -> Option<usize> {
    let at = line.len() - line.trim_start().len();
    let item = line[at..].starts_with("- ") || line[at..].starts_with("* ");
    (item && box_mark(line).is_none()).then_some(at)
}

/// How wide text is in the editor's own font.
fn width(view: &gtk::TextView, text: &str) -> i32 {
    let layout = view.create_pango_layout(Some(text));
    layout.set_tabs(Some(&tabs()));
    layout.pixel_size().0
}

/// A tab is as wide as the step it indents a list by.
fn tabs() -> gtk::pango::TabArray {
    let mut tabs = gtk::pango::TabArray::new(8, true);
    for i in 0..8 { tabs.set_tab(i, gtk::pango::TabAlign::Left, (i + 1) * indent("\t")) }
    tabs
}

/// The checkboxes and bullets over a text view, reused as lines come and go.
struct Boxes { view: gtk::TextView, talked: RefCell<Vec<gtk::Image>>, balloon: RefCell<Option<(gtk::gdk::RGBA, gtk::gdk::Texture)>>, bullets: RefCell<Vec<gtk::Label>>, made: RefCell<Vec<(gtk::CheckButton, Rc<Cell<i32>>)>>, placing: Cell<bool>, due: Cell<bool>, toggle: Rc<dyn Fn(i32)> }

fn attach_boxes(view: &gtk::TextView, toggle: Rc<dyn Fn(i32)>) -> Rc<Boxes> {
    let boxes = Rc::new(Boxes { view: view.clone(), talked: RefCell::default(), balloon: RefCell::default(), bullets: RefCell::default(), made: RefCell::default(), placing: Cell::new(false), due: Cell::new(false), toggle: toggle.clone() });
    // Lines move when the width changes and as GTK measures a long note.
    for bar in [view.hadjustment(), view.vadjustment()].into_iter().flatten() {
        let x = boxes.clone();
        bar.connect_changed(move |_| x.place_soon());
        let x = boxes.clone();
        bar.connect_value_changed(move |_| x.place_soon());
    }
    boxes.place_soon();
    let x = boxes.clone();
    crate::motion::follow(view, move || x.place());
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let b = view.buffer();
    keys.connect_key_pressed(move |_, key, _, mods| {
        use gtk::gdk::{Key, ModifierType};
        // Ctrl+Enter ticks or unticks the line, as in Obsidian.
        if matches!(key, Key::Return | Key::KP_Enter) && mods == ModifierType::CONTROL_MASK {
            toggle(cursor_line(&b));
            return glib::Propagation::Stop;
        }
        if matches!(key, Key::Return | Key::KP_Enter) && mods.is_empty() && go_on_with_the_list(&b) { return glib::Propagation::Stop }
        if key == Key::BackSpace && mods.is_empty() && remove_box(&b) { return glib::Propagation::Stop }
        glib::Propagation::Proceed
    });
    view.add_controller(keys);
    boxes
}

impl Boxes {
    /// Place the boxes once GTK has measured the changed lines: at idle, after its own work.
    fn place_soon(self: &Rc<Self>) {
        if self.due.replace(true) { return }
        let x = self.clone();
        glib::idle_add_local_once(move || { x.due.set(false); x.place() });
    }

    fn place(self: &Rc<Self>) {
        let b = self.view.buffer();
        let text = b.text(&b.start_iter(), &b.end_iter(), true);
        let marks: Vec<(i32, BoxMark, &str)> = lines_of(&text).enumerate().filter_map(|(n, (l, code))| Some((n as i32, box_mark(l).filter(|_| !code)?, l))).collect();
        while self.made.borrow().len() < marks.len() { self.make() }
        self.placing.set(true);
        for (k, (check, line)) in self.made.borrow().iter().enumerate() {
            let Some((n, mark, words)) = marks.get(k) else { check.set_visible(false); continue };
            let Some(at) = b.iter_at_line_index(*n, mark.to as i32) else { continue };
            // Where the cursor would be: an empty item has no letter to measure.
            let place = self.view.cursor_locations(Some(&at)).0;
            check.set_visible(true);
            check.set_active(mark.done);
            check.update_property(&[gtk::accessible::Property::Label(words[mark.to..].trim())]);
            line.set(*n);
            let size = check.measure(gtk::Orientation::Vertical, -1).1;
            self.view.move_overlay(check, self.view.left_margin() + indent(words), place.y() + (place.height() - size) / 2);
            check.set_opacity(crate::motion::there(&self.view, *n));
        }
        self.placing.set(false);
        self.place_bullets(&text);
        self.place_talked(&text);
    }

    /// A speech bubble before the time of each item that came up, where its mark is hidden.
    fn place_talked(&self, text: &str) {
        let b = self.view.buffer();
        let marks: Vec<(i32, usize, usize)> = lines_of(text).enumerate().filter(|(_, (_, code))| !code)
            .filter_map(|(n, (l, _))| { let (from, to) = moment_span(l)?; talked_mark(l, from).map(|_| (n as i32, from + 1, to)) }).collect();
        let mut icons = self.talked.borrow_mut();
        // The balloon is drawn in the grey of the time beside it, by day and by night.
        let grey = muted(&self.view);
        let drawn = self.balloon.borrow().as_ref().filter(|(of, _)| *of == grey).map(|(_, balloon)| balloon.clone());
        let balloon = drawn.or_else(|| {
            let balloon = gtk::gdk::Texture::from_bytes(&glib::Bytes::from_owned(talked_icon(grey))).ok()?;
            for icon in icons.iter() { icon.set_paintable(Some(&balloon)) }
            self.balloon.replace(Some((grey, balloon.clone())));
            Some(balloon)
        });
        while icons.len() < marks.len() {
            let icon = gtk::Image::from_paintable(balloon.as_ref());
            icon.set_pixel_size(15);
            icon.set_can_target(false);
            self.view.add_overlay(&icon, 0, 0);
            icons.push(icon);
        }
        for (k, icon) in icons.iter().enumerate() {
            let Some((n, at, end)) = marks.get(k) else { icon.set_visible(false); continue };
            let (Some(mark), Some(end)) = (b.iter_at_line_index(*n, *at as i32), b.iter_at_line_index(*n, *end as i32)) else { continue };
            let place = self.view.cursor_locations(Some(&mark)).0;
            // Where the name and the time went on to the next line, the bubble would stand alone at the end of this one.
            let wrapped = self.view.cursor_locations(Some(&end)).0.y() > place.y() + place.height() / 2;
            icon.set_visible(!wrapped);
            let (there, short) = crate::motion::arriving(&self.view, *n);
            icon.set_opacity(there.min(crate::motion::there(&self.view, *n)));
            self.view.move_overlay(icon, place.x() - ICON_ROOM + 3 - short, place.y() + (place.height() - 15) / 2 + 1);
        }
    }

    /// A bullet over each hidden dash.  The cursor's line shows its dash instead.
    fn place_bullets(&self, text: &str) {
        let b = self.view.buffer();
        let here = cursor_line(&b);
        let dashes: Vec<(i32, usize, &str)> = lines_of(text).enumerate().filter(|(_, (_, code))| !code)
            .filter_map(|(n, (l, _))| Some((n as i32, dash(l)?, l))).filter(|(n, ..)| *n != here).collect();
        let mut bullets = self.bullets.borrow_mut();
        while bullets.len() < dashes.len() {
            let bullet = gtk::Label::builder().label("\u{2022}").can_target(false).css_classes(["dim-label"]).build();
            self.view.add_overlay(&bullet, 0, 0);
            bullets.push(bullet);
        }
        for (k, bullet) in bullets.iter().enumerate() {
            let Some((n, at, line)) = dashes.get(k) else { bullet.set_visible(false); continue };
            let Some(words) = b.iter_at_line_index(*n, *at as i32 + 2) else { continue };
            let place = self.view.cursor_locations(Some(&words)).0;
            bullet.set_visible(true);
            let size = bullet.measure(gtk::Orientation::Vertical, -1).1;
            self.view.move_overlay(bullet, self.view.left_margin() + indent(line), place.y() + (place.height() - size) / 2);
            bullet.set_opacity(crate::motion::there(&self.view, *n));
        }
    }

    fn make(self: &Rc<Self>) {
        // Typing goes on in the text after a click: the box never takes the keyboard, and Tab passes it by.
        let check = gtk::CheckButton::builder().can_focus(false).focus_on_click(false).cursor(&gtk::gdk::Cursor::from_name("pointer", None).unwrap()).build();
        let line = Rc::new(Cell::new(0));
        let (x, n) = (Rc::downgrade(self), line.clone());
        check.connect_toggled(move |check| {
            let Some(x) = x.upgrade() else { return };
            if x.placing.get() { return }
            if check.is_active() { crate::motion::tick(check) }
            if line_text(&x.view.buffer(), n.get()).is_some_and(|l| box_mark(&l).is_some()) { (x.toggle)(n.get()) }
            x.place_soon();
        });
        // The press stays with the box: in the text view it would move the cursor here.
        let press = gtk::GestureClick::new();
        press.connect_pressed(|g, _, _, _| { g.set_state(gtk::EventSequenceState::Claimed); });
        let own = check.observe_controllers().iter::<glib::Object>().flatten().find_map(|c| c.downcast::<gtk::GestureClick>().ok());
        check.add_controller(press.clone());
        // Grouped, so that claiming the press doesn't cancel the box's own click.
        if let Some(own) = own { press.group_with(&own) }
        self.view.add_overlay(&check, 0, 0);
        self.made.borrow_mut().push((check, line));
    }
}

/// How far in a line starts, from the spaces and tabs before it.
fn indent(line: &str) -> i32 {
    line.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 * STEP } else { STEP }).sum()
}

/// The margin and indent of a list line whose dash should stand at `at`, with
/// `before` of white space in front of a dash that is `mark` wide.  A negative
/// indent is how much further in the wrapped lines start than the first.
fn hang(at: i32, before: i32, mark: i32, dash_shown: bool) -> (i32, i32) {
    let dash_at = (at - before).max(0);
    if dash_shown { (dash_at, -before - mark) } else { (dash_at + mark, -before) }
}

/// Room for the icon that says an item came up, and the icon: a speech bubble.
const ICON_ROOM: i32 = 20;
fn talked_icon(grey: gtk::gdk::RGBA) -> Vec<u8> {
    let part = |c: f32| (c * 255.0).round() as u8;
    format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 16 16"><path fill="none" stroke="#{:02x}{:02x}{:02x}" stroke-opacity="{:.2}" stroke-width="1.4" stroke-linejoin="round" d="M3.5 2.5h9a2 2 0 0 1 2 2v4.5a2 2 0 0 1-2 2H8.2L5 13.8V11H3.500a2 2 0 0 1-2-2V4.5a2 2 0 0 1 2-2z"/></svg>"##, part(grey.red()), part(grey.green()), part(grey.blue()), grey.alpha()).into_bytes()
}

/// How long the mark for "this came up" is in a line whose moment starts at `from`, when it has one.
fn talked_mark(line: &str, from: usize) -> Option<usize> {
    let after = line.get(from + 1..)?;
    ["\u{1F4AC}", "\u{2713}?"].into_iter().find(|m| after.starts_with(m)).map(str::len)
}

fn cursor_line(b: &gtk::TextBuffer) -> i32 { b.iter_at_mark(&b.get_insert()).line() }

/// Style the text again once the keys that came together are in, and before
/// the window is drawn: styling a long note at every key of a quick typist
/// left the words a second behind the keys.
fn restyle_soon(view: &gtk::TextView, due: &Rc<Cell<bool>>) {
    if due.replace(true) { return }
    let (view, due) = (view.clone(), due.clone());
    glib::idle_add_local_full(glib::Priority::HIGH_IDLE, move || {
        due.set(false);
        restyle(&view);
        keep_above_the_bar(&view);
        glib::ControlFlow::Break
    });
}

/// The lines that say when a saved meeting was and who was there: those between its title and
/// its first heading, when they open with a date or, in a transcript, with where the notes are.
/// None in notes of one's own.
fn facts(text: &str) -> std::ops::Range<usize> {
    let mut lines = text.lines();
    if !lines.next().is_some_and(|title| title.starts_with("# ")) { return 0..0 }
    static OPENS: OnceLock<Regex> = OnceLock::new();
    let opens = |line: &str| OPENS.get_or_init(|| Regex::new(r"^(\d{4}-\d{2}-\d{2}|\w+: \[\[)").unwrap()).is_match(line);
    let Some(heading) = lines.clone().position(|line| line.starts_with('#')) else { return 0..0 };
    if lines.find(|line| !line.trim().is_empty()).is_some_and(opens) { 1..heading + 1 } else { 0..0 }
}

/// Where the name stands in the moment a line ends with (` \u{1F4AC} Lina 12:40`, or a link that reads
/// so), the moment being bytes `from..to` of the line: the name is set in the ink and the time in
/// grey, as everywhere the app says who and when.  None for a moment that is a time and no name.
fn who_in(line: &str, from: usize, to: usize) -> Option<(usize, usize)> {
    let said = line.get(from..to)?.trim_start();
    let cite = said.get(said.find(' ')? + 1..)?;
    // A link reads as what stands after its bar.
    let (cite, end) = match cite.strip_prefix("[[") {
        Some(link) => { let link = link.strip_suffix("]]")?; (link.get(link.find('|')? + 1..)?, to - 2) }
        None => (cite, to),
    };
    let who = cite.rsplit_once(' ')?.0;
    (!who.is_empty()).then_some((end - cite.len(), end - cite.len() + who.len()))
}

/// Where a line is not broken when it wraps: at the spaces in who said it and when, as a point of
/// the written notes ends (`(**Kari Berg**, 01:26)`) and as an item or a quote does (` \u{1F4AC} Kari
/// Berg 12:40`).  Each is a space and the letter after it, in bytes.  So a name and its time go to
/// the next line whole, and on a page narrower than they are they wrap letter by letter, as a long
/// word does.
fn unbroken(line: &str) -> Vec<(usize, usize)> {
    static CITED: OnceLock<Regex> = OnceLock::new();
    let cited = CITED.get_or_init(|| Regex::new(r"\(\*\*[^*]+\*\*(, [\d:]{4,8})?\)$").unwrap()).find(line.trim_end()).map(|c| (c.start(), c.end()));
    let noted = moment_span(line).map(|(from, to)| (from + 1, to));
    cited.into_iter().chain(noted).flat_map(|(from, to)| line[from..to].match_indices(' ').map(move |(at, _)| from + at))
        .filter_map(|at| Some((at, at + 1 + line[at + 1..].chars().next()?.len_utf8()))).collect()
}

/// Where the cursor goes to be seen, from a line it cannot be seen on: an empty line among the
/// facts under the title is a few pixels high also with the cursor on it, which is where a
/// note opens.  The next line with words.
fn seen_from(text: &str, line: usize) -> Option<usize> {
    let lines: Vec<&str> = text.split('\n').collect();
    if !facts(text).contains(&line) || !lines.get(line)?.trim().is_empty() { return None }
    (line + 1..lines.len()).find(|n| !lines[*n].trim().is_empty())
}

/// Draws the cursor, and puts it where it can be seen: for when the keyboard comes to the note.
pub fn show_cursor(view: &gtk::TextView) {
    view.remove_css_class("unplaced");
    let b = view.buffer();
    let (start, end) = b.bounds();
    let Some(line) = seen_from(b.text(&start, &end, true).as_str(), cursor_line(&b) as usize) else { return };
    if let Some(at) = b.iter_at_line(line as i32) { b.place_cursor(&at) }
}

fn restyle(view: &gtk::TextView) {
    let (b, base) = (view.buffer(), view.left_margin());
    let (start, end) = b.bounds();
    b.remove_all_tags(&start, &end);
    let here = cursor_line(&b);
    let text = b.text(&start, &end, true).to_string();
    let facts = facts(&text);
    for (n, (line, code)) in lines_of(&text).enumerate() {
        let fact = facts.contains(&n);
        let last_fact = n + 1 == facts.end;
        let n = n as i32;
        let tag = |name: &str, from: usize, to: usize| {
            if let (Some(i), Some(j)) = (b.iter_at_line_index(n, from as i32), b.iter_at_line_index(n, to as i32)) { b.apply_tag_by_name(name, &i, &j) }
        };
        // A code block is shown as it is written, in the face for code.
        if code { tag("code", 0, line.len()); continue }
        if !styled(line) { continue }
        // A marker: greyed on the cursor's line, hidden everywhere else.
        let marker = |from: usize, to: usize| tag(if n == here { "mark" } else { "hide" }, from, to);
        let boxed = box_mark(line);
        // An empty line between two paragraphs is half a line of air, not a whole one.  Not
        // where the cursor is: there it is a line to write on.
        if line.trim().is_empty() && (n != here || fact) {
            let air = if fact && !last_fact { "close" } else { "gap" };
            if let (Some(i), Some(j)) = (b.iter_at_line(n), b.iter_at_line(n + 1)) { b.apply_tag_by_name(air, &i, &j) }
            continue;
        }
        if fact { tag("fact", 0, line.len()) }
        for (from, to) in unbroken(line) { tag("whole", from, to) }
        if let Some((from, to)) = moment_span(line) {
            tag("moment", from, to);
            if let Some((from, to)) = who_in(line, from, to) { tag("who", from, to) }
            // The mark in the text gives way to an icon drawn in the room before the time.
            if let Some(mark) = talked_mark(line, from) { tag("moment-room", from, from + 1); tag("hide", from + 1, from + 1 + mark) }
        }
        if let Some(mark) = boxed {
            tag("hide", hidden_from(mark, line), mark.to);
            let margin = base + indent(line) + BOX_ROOM;
            let name = format!("box-{margin}");
            if b.tag_table().lookup(&name).is_none() { b.create_tag(Some(&name), &[("left-margin", &margin), ("pixels-above-lines", &1), ("pixels-below-lines", &1)]); }
            tag(&name, 0, line.len());
        }
        let hashes = line.bytes().take_while(|c| *c == b'#').count();
        if (1..=3).contains(&hashes) && line[hashes..].starts_with(' ') {
            tag(["h1", "h2", "h3"][hashes - 1], 0, line.len());
            marker(0, hashes + 1);
        } else if line.trim_start().starts_with("> ") {
            tag("quote", 0, line.len());
            let inside = line.len() - line.trim_start().len();
            marker(inside, inside + 2);
        } else if let Some(at) = dash(line) {
            // The words stay in place when the dash is hidden, and wrapped lines start below them.
            let (before, mark) = (width(view, &line[..at]), width(view, &line[at..at + 2]));
            let (margin, back) = hang(base + indent(line), before, mark, n == here);
            let name = format!("list-{margin}-{back}");
            if b.tag_table().lookup(&name).is_none() { b.create_tag(Some(&name), &[("left-margin", &margin), ("indent", &back)]); }
            tag(&name, 0, line.len());
            marker(at, at + 2);
        }
        let mut taken: Vec<(usize, usize)> = vec![];
        for (re, name, width) in patterns() {
            for m in re.find_iter(line) {
                if taken.iter().any(|(a, z)| m.start() < *z && *a < m.end()) { continue }
                taken.push((m.start(), m.end()));
                // `[[note|name]]` reads as its name.
                let alias = if *name == "link" { m.as_str().find('|').map(|at| at + 1) } else { None };
                let words = m.start() + alias.unwrap_or(*width);
                tag(name, words, m.end() - width);
                marker(m.start(), words);
                marker(m.end() - width, m.end());
            }
        }
        // The mark a line of a transcript is cited by (` ^t-0126`) is for links, not for reading.
        if let Some(at) = cite_mark(line) { marker(at, line.len()) }
    }
}

/// Where the mark a transcript line is cited by starts, when the line ends in one.
fn cite_mark(line: &str) -> Option<usize> {
    let at = line.rfind(" ^t-")?;
    let id = &line[at + 4..];
    (!id.is_empty() && id.chars().all(|c| c.is_ascii_digit() || c == '-')).then_some(at)
}

/// The line of a transcript a link in a note points to: the `t-0126` of
/// `[[... transcript#^t-0126|01:26]]`, when the byte `at` of the line is inside such a link.
pub fn cited_at(line: &str, at: usize) -> Option<String> {
    let link = patterns()[2].0.find_iter(line).find(|m| m.start() <= at && at < m.end())?;
    let target = link.as_str().trim_start_matches("[[").split(['|', ']']).next()?;
    let id = target.split_once("#^")?.1;
    id.starts_with("t-").then(|| id.to_string())
}

/// The note a link points to, when the byte `at` of the line is inside one: `Anna` of `[[Anna]]`.
pub fn linked_at(line: &str, at: usize) -> Option<String> {
    let link = patterns()[2].0.find_iter(line).find(|m| m.start() <= at && at < m.end())?;
    link.as_str().trim_start_matches("[[").split(['|', '#', ']']).next().filter(|name| !name.is_empty()).map(str::to_string)
}

/// Bring the line of a transcript with this mark into view and light it for a moment.
pub fn show_cited(view: &gtk::TextView, id: &str) {
    let b = view.buffer();
    let text = b.text(&b.start_iter(), &b.end_iter(), true);
    let Some(n) = text.split('\n').position(|l| l.ends_with(&format!(" ^{id}"))) else { return };
    let (Some(mut from), Some(mut to)) = (b.iter_at_line(n as i32), b.iter_at_line(n as i32)) else { return };
    if !to.ends_line() { to.forward_to_line_end(); }
    view.scroll_to_iter(&mut from, 0.0, true, 0.0, 0.25);
    if b.tag_table().lookup("cited").is_none() { b.create_tag(Some("cited"), &[("paragraph-background-rgba", &gtk::gdk::RGBA::new(0.21, 0.52, 0.89, 0.16))]); }
    b.apply_tag_by_name("cited", &from, &to);
    let b = b.clone();
    glib::timeout_add_local_once(std::time::Duration::from_millis(2200), move || { let (a, z) = b.bounds(); b.remove_tag_by_name("cited", &a, &z) });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_facts_of_a_saved_meeting_are_known_from_notes_of_ones_own() {
        let saved = "# Weekly\n\n2026-12-22 \u{00b7} 24 min\n\nPeople: [[Kari]]\n\nTranscript: [[x]]\n\n## Notes\n\n2026-12-01 was late";
        assert_eq!(facts(saved), 1..8);
        assert_eq!(facts("# Weekly \u{2013} transcript\n\nNotes: [[2026-12-22 Weekly]]\n\n## Transcript"), 1..4);
        for own in ["# Plan\n\nAsk about the price\n\n## Next", "2026-12-22 is the day\n\n## Next", "# Plan\n\n2026-12-22 is the day", ""] { assert!(facts(own).is_empty(), "{own}") }
    }

    #[test]
    fn the_name_in_a_moment_is_found_apart_from_its_time() {
        fn name(line: &str) -> Option<&str> { let (from, to) = elg_core::checklist::moment_span(line)?; who_in(line, from, to).map(|(a, z)| &line[a..z]) }
        assert_eq!(name("- [ ] Annual discount \u{1F4AC} Lina 12:40"), Some("Lina"));
        assert_eq!(name("- [x] Enterprise minimum \u{2713} Speaker 2 61:02"), Some("Speaker 2"));
        assert_eq!(name("> We go ahead. \u{1F4AC} [[2026-12-22 Pricing transcript#^t-0003|Speaker 1 00:29]]"), Some("Speaker 1"));
        assert_eq!(name("- [ ] Annual discount \u{1F4AC} 12:40"), None, "a time and no name");
        assert_eq!(name("- [ ] Annual discount \u{1F4AC} [[2026-12-22 Pricing transcript#^t-0003|00:29]]"), None);
        assert_eq!(name("- [x] Enterprise minimum \u{2713} [[2026-12-22 Pricing transcript#^t-0003]]"), None, "a link that reads as itself");
    }

    #[test]
    fn who_and_when_are_not_parted_where_a_line_wraps() {
        fn kept(line: &str) -> Vec<&str> { unbroken(line).into_iter().map(|(a, z)| &line[a..z]).collect() }
        assert_eq!(kept("- Action: I'll draft the email by Friday. (**Speaker 2**, 01:53)"), [" 2", " 0"]);
        assert_eq!(kept("- Past the hour. (**Kari \u{d8}vreb\u{f8}**, 1:02:14) "), [" \u{d8}", " 1"]);
        assert_eq!(kept("- [ ] Annual discount \u{1F4AC} Lina 12:40"), [" L", " 1"], "the mark, the name and the time");
        assert_eq!(kept("> We go ahead. \u{1F4AC} [[2026-12-22 Pricing#^t-0003|Speaker 1 00:29]]"), [" [", " P", " 1", " 0"]);
        assert_eq!(kept("  - Yes, from the Team plan. (**Sam**)"), [""; 0]);
        assert_eq!(kept("- A point of one's own (see the plan)"), [""; 0]);
        assert_eq!(kept("- (**Anna**, 01:26) said so, and more was said after"), [""; 0], "only where the point ends");
    }

    #[test]
    fn a_cursor_that_cannot_be_seen_goes_to_the_next_line_with_words() {
        let saved = "# Weekly\n\n2026-12-22 \u{00b7} 24 min\n\nPeople: [[Kari]]\n\n## Notes\n\nOurs\n";
        assert_eq!(seen_from(saved, 1), Some(2), "where a note opens, under the title");
        assert_eq!(seen_from(saved, 3), Some(4));
        assert_eq!(seen_from(saved, 2), None, "a line with words shows the cursor");
        assert_eq!(seen_from(saved, 7), None, "an empty line of the notes is a whole line where the cursor is");
        assert_eq!(seen_from("# Plan\n\nAsk about the price", 1), None, "a note of one's own has no facts");
        assert_eq!(seen_from("# Weekly\n\n2026-12-22\n\n## Notes", 9), None);
    }

    #[test]
    fn a_line_too_long_to_style_is_shown_as_written() {
        assert!(styled("A **short** line with [[a link]]"));
        assert!(styled(&"word ".repeat(400)));
        assert!(!styled(&"word **bold** [[link]] ".repeat(2000)));
    }

    #[test]
    fn a_link_to_a_line_of_the_transcript_is_known_by_where_it_is_clicked() {
        let line = "- [ ] Pricing 💬 [[2026-12-18 Weekly transcript#^t-0126|01:26]] and [[Other note]]";
        let inside = line.find("01:26").unwrap();
        assert_eq!(cited_at(line, inside).as_deref(), Some("t-0126"));
        assert_eq!(cited_at(line, 4), None);
        assert_eq!(cited_at(line, line.find("Other").unwrap()), None);
        assert_eq!(linked_at(line, line.find("Other").unwrap()).as_deref(), Some("Other note"));
        assert_eq!(linked_at(line, 4), None);
        let people = "People: [[Anna]], [[Åse Lie|Åse]]";
        assert_eq!(linked_at(people, people.find("Anna").unwrap()).as_deref(), Some("Anna"));
        assert_eq!(linked_at(people, people.find("|").unwrap()).as_deref(), Some("Åse Lie"));
        assert_eq!(linked_at(people, people.find(",").unwrap()), None);
        assert_eq!(cite_mark("**Anna** (01:26): We ship. ^t-0126"), Some("**Anna** (01:26): We ship.".len()));
        assert_eq!(cite_mark("**Anna** (01:26): to the power ^two"), None);
    }

    #[test]
    fn a_level_is_one_step_in_whether_made_with_a_tab_or_four_spaces() {
        assert_eq!(indent("    - Live before the holidays."), indent("\t- Live before the holidays."));
        assert!(indent("  - two") < indent("    - four") && indent("    - four") <= BOX_ROOM);
    }

    #[test]
    fn white_space_wider_than_its_indent_never_makes_a_margin_negative() {
        // GTK ends the program over a negative margin.
        assert_eq!(hang(40, 70, 12, true), (0, -82));
        assert_eq!(hang(40, 70, 12, false), (12, -70));
        assert_eq!(hang(40, 10, 12, true), (30, -22));
    }

    #[test]
    fn a_bullet_stands_for_a_dash_but_not_for_a_box() {
        assert_eq!(dash("- one"), Some(0));
        assert_eq!(dash("  * two"), Some(2));
        for line in ["- [ ] task", "-5 degrees", "--- ", "words - more", "**bold**", "-", ""] { assert_eq!(dash(line), None, "{line}"); }
    }
}
