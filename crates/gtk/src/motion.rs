//! The little that moves (docs/design-system.md, Motion): an item that came up,
//! something ticked off, and notes that have just been written.  Nothing here changes
//! any text, and with the desktop set to less motion nothing moves.
use adw::prelude::*;
use elg_core::checklist::moment_span;
use gtk::{gdk, glib, pango};
use std::{cell::RefCell, rc::Rc, time::{Duration, Instant}};

/// How long a change takes.
pub const CHANGE: Duration = Duration::from_millis(220);
/// How long the line of an item that came up glows.
const GLOW: Duration = Duration::from_millis(1400);
/// The time between one line of written notes and the next, and the most all of them take.
const LINE: Duration = Duration::from_millis(45);
const ALL: Duration = Duration::from_millis(1100);

/// The room under the last line of the notes, for the bar that floats there; and how much of it is air.
pub const BELOW: i32 = 110;
const AIR: i32 = 10;

/// Whether anything may move.
pub fn moves(on: &impl IsA<gtk::Widget>) -> bool { on.is_mapped() && on.settings().is_gtk_enable_animations() }

/// Fast at first and settling: from 0 to 1 while `passed` goes from nothing to `whole`.
fn settling(passed: Duration, whole: Duration) -> f64 {
    let left = 1.0 - (passed.as_secs_f64() / whole.as_secs_f64()).clamp(0.0, 1.0);
    1.0 - left * left * left
}

/// How bright the glow is: up quickly, held, and gently gone.
fn glow(passed: Duration) -> f64 {
    let at = passed.as_secs_f64() / GLOW.as_secs_f64();
    match at { _ if at < 0.12 => at / 0.12, _ if at < 0.45 => 1.0, _ if at < 1.0 => 1.0 - (at - 0.45) / 0.55, _ => 0.0 }
}

/// How much of the line number `n` of `lines` is there after `passed`.
fn written(n: usize, lines: usize, passed: Duration) -> f64 {
    let step = LINE.min(ALL / lines.max(1) as u32);
    settling(passed.saturating_sub(step * n as u32), CHANGE)
}

/// What is moving in a text view.
enum What {
    /// The moment noted on the line of this mark comes in.
    Arrives(gtk::TextMark, gtk::Box),
    /// These lines come in one after the other.
    Written(i32, i32),
}
struct Moving { view: gtk::TextView, what: What, since: Instant, letters: i32 }

/// The room a text view has under its last line, or is getting, and what moves it there.
type Glide = (gtk::TextView, i32, Option<adw::TimedAnimation>);
/// Puts what stands over a text view in its place again.
type Follow = Rc<dyn Fn()>;
thread_local! {
    static MOVING: RefCell<Vec<Moving>> = const { RefCell::new(vec![]) };
    static LIGHTS: RefCell<Vec<(gtk::TextView, gtk::Box)>> = const { RefCell::new(vec![]) };
    static GLIDES: RefCell<Vec<Glide>> = const { RefCell::new(vec![]) };
    static FOLLOWS: RefCell<Vec<(gtk::TextView, Follow)>> = const { RefCell::new(vec![]) };
}

/// What comes up over the page and fades away again.  Once gone it takes no room there.
pub fn over(child: &impl IsA<gtk::Widget>) -> gtk::Revealer {
    let all = gtk::Revealer::builder().child(child).transition_type(gtk::RevealerTransitionType::Crossfade).can_target(false).visible(false).build();
    all.connect_child_revealed_notify(|all| all.set_visible(all.reveals_child() || all.is_child_revealed()));
    all
}

/// Bring what lies over the page up, or let it go.
pub fn bring(over: &gtk::Revealer, up: bool) {
    if up { over.set_visible(true) }
    over.set_reveal_child(up);
    over.set_can_target(up);
}

thread_local! {
    /// How far up a toast stands.
    static TOAST: gtk::CssProvider = {
        let toast = gtk::CssProvider::new();
        if let Some(display) = gdk::Display::default() { gtk::style_context_add_provider_for_display(&display, &toast, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1) }
        toast
    };
}

/// The cursor's line in `view` stays in sight while any of these is up, and a toast stands above it, never on it.
pub fn clear_of(view: &gtk::TextView, all: &[&gtk::Revealer]) {
    let (v, all) = (view.clone(), all.iter().map(|over| (*over).clone()).collect::<Vec<_>>());
    let place = move || {
        let tall = all.iter().filter(|over| over.reveals_child()).map(|over| over.height()).max().unwrap_or(0);
        make_room(&v, tall);
        // Whatever is up on the page in sight.
        let up = GLIDES.with_borrow(|all| all.iter().filter(|(view, ..)| view.is_mapped()).map(|(_, margin, _)| margin - BELOW).max().unwrap_or(0));
        TOAST.with(|toast| toast.load_from_string(&format!("toast {{ margin-bottom: {}px; }}", 76 + if up > 0 { up + 10 } else { 0 })));
    };
    // Once what came up has its height: now, where it was up already, and when it has come up.
    glib::idle_add_local_once(place.clone());
    glib::timeout_add_local_once(CHANGE, place);
}

/// How far `view` is to be scrolled for the cursor's line to stand above what floats over it.
pub fn cursor_in_sight(view: &gtk::TextView, adj: &gtk::Adjustment) -> f64 {
    let b = view.buffer();
    let at = view.iter_location(&b.iter_at_mark(&b.get_insert()));
    let bottom = (at.y() + at.height() + view.top_margin()) as f64;
    let floor = adj.value() + adj.page_size() - (view.bottom_margin() - AIR) as f64;
    (adj.value() + (bottom - floor).max(0.0)).min(adj.upper() - adj.page_size())
}

/// Something `tall` stands above the bar now, or nothing any more (0): the page glides just far
/// enough for the cursor's line to stay in sight, and settles when it is gone.
fn make_room(view: &gtk::TextView, tall: i32) {
    let margin = BELOW + tall;
    let old = GLIDES.with_borrow_mut(|all| {
        let n = all.iter().position(|(v, ..)| v == view).unwrap_or_else(|| { all.push((view.clone(), BELOW, None)); all.len() - 1 });
        if all[n].1 == margin { return None }
        all[n].1 = margin;
        Some(all[n].2.take())
    });
    let Some(old) = old else { return };
    if let Some(glide) = old { glide.skip() }
    let more = margin > view.bottom_margin();
    if more { view.set_bottom_margin(margin) }
    let v = view.clone();
    // Once the page has its new height.
    glib::idle_add_local_once(move || {
        let wanted = GLIDES.with_borrow(|all| all.iter().any(|(o, to, _)| *o == v && *to == margin));
        if !wanted { return }
        let Some(adj) = v.vadjustment() else { return v.set_bottom_margin(margin) };
        let last = adj.upper() - adj.page_size() - (v.bottom_margin() - margin) as f64;
        let to = if more { cursor_in_sight(&v, &adj) } else { adj.value().min(last).max(0.0) };
        let glide = adw::TimedAnimation::new(&v, adj.value(), to, CHANGE.as_millis() as u32, adw::CallbackAnimationTarget::new(move |at| adj.set_value(at)));
        let w = v.clone();
        glide.connect_done(move |_| w.set_bottom_margin(margin));
        glide.play();
        GLIDES.with_borrow_mut(|all| if let Some(mine) = all.iter_mut().find(|(o, to, _)| *o == v && *to == margin) { mine.2 = Some(glide) });
    });
}

/// The boxes, bullets and icons over `view` move with its text.
pub fn follow(view: &gtk::TextView, place: impl Fn() + 'static) { FOLLOWS.with_borrow_mut(|all| all.push((view.clone(), Rc::new(place)))) }

/// How much of what stands over a line of `view` is there now (its box, its bullet): 1 at rest.
pub fn there(view: &gtk::TextView, line: i32) -> f64 {
    MOVING.with_borrow(|all| all.iter().filter(|m| m.view == *view).map(|m| match &m.what {
        What::Written(first, last) if (*first..=*last).contains(&line) => written((line - first) as usize, (last - first + 1) as usize, m.since.elapsed()),
        _ => 1.0,
    }).fold(1.0, f64::min))
}
/// The same for the icon beside a moment, and how far to the left of its place it is.
pub fn arriving(view: &gtk::TextView, line: i32) -> (f64, i32) {
    MOVING.with_borrow(|all| all.iter().find_map(|m| match &m.what {
        What::Arrives(mark, _) if m.view == *view && !mark.is_deleted() && view.buffer().iter_at_mark(mark).line() == line => Some(settling(m.since.elapsed(), CHANGE)),
        _ => None,
    }).map_or((1.0, 0), |at| (at, ((1.0 - at) * 10.0) as i32)))
}

fn start(view: &gtk::TextView, what: What) {
    let first = MOVING.with_borrow_mut(|all| {
        let first = all.iter().all(|m| m.view != *view);
        all.push(Moving { view: view.clone(), what, since: Instant::now(), letters: view.buffer().char_count() });
        first
    });
    // One clock for each view, that stops when nothing moves in it.
    if first { view.add_tick_callback(|view, _| {
        let goes_on = step(view);
        // Also after the last step: then all of it is in its place.
        let follow = FOLLOWS.with_borrow(|all| all.iter().find(|(of, _)| of == view).map(|(_, f)| f.clone()));
        if let Some(follow) = follow { follow() }
        if goes_on { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
    }); }
}

/// A tag that shows letters `there` strong.  A few steps are enough for the eye, and are shared.
fn faded(b: &gtk::TextBuffer, ink: gdk::RGBA, there: f64) -> gtk::TextTag {
    let strength = ((there * 16.0) as i32).min(15);
    let name = format!("faded-{strength}");
    let tag = b.tag_table().lookup(&name).unwrap_or_else(|| b.create_tag(Some(&name), &[]).expect("a new name"));
    // Pango takes no strength at all for "as usual", so nothing is a hair more than that.
    tag.set_foreground_rgba(Some(&ink.with_alpha((ink.alpha() * strength as f32 / 16.0).max(0.005))));
    tag
}
fn unfade(b: &gtk::TextBuffer, from: &gtk::TextIter, to: &gtk::TextIter) {
    for strength in 0..16 { if let Some(tag) = b.tag_table().lookup(&format!("faded-{strength}")) { b.remove_tag(&tag, from, to) } }
}
fn line(b: &gtk::TextBuffer, n: i32) -> Option<(gtk::TextIter, gtk::TextIter)> {
    let from = b.iter_at_line(n)?;
    let mut to = from;
    if !to.ends_line() { to.forward_to_line_end(); }
    Some((from, to))
}

/// Draw what moves in `view` as it is now.  False when all of it has come to rest.
fn step(view: &gtk::TextView) -> bool {
    let b = view.buffer();
    MOVING.with_borrow_mut(|all| {
        all.retain(|m| {
            if m.view != *view { return true }
            let passed = m.since.elapsed();
            match &m.what {
                What::Arrives(mark, light) => {
                    let over = passed >= GLOW || mark.is_deleted();
                    if !mark.is_deleted() {
                        let n = b.iter_at_mark(mark).line();
                        if let Some((from, to)) = line(&b, n) {
                            unfade(&b, &from, &to);
                            let text = b.text(&from, &to, true);
                            if passed < CHANGE { if let Some((at, _)) = moment_span(&text) {
                                if let Some(at) = b.iter_at_line_index(n, at as i32) { b.apply_tag(&faded(&b, crate::markdown::muted(view), settling(passed, CHANGE)), &at, &to) }
                            } }
                            let (top, height) = view.line_yrange(&from);
                            // Around the words, and never so wide that it would push the page.
                            let words = view.iter_location(&to);
                            let left = (view.left_margin() - 4).max(0);
                            let room = view.width() - left - 12;
                            let first = view.iter_location(&from);
                            let wraps = words.y() >= first.y() + first.height();
                            let wide = if wraps { room } else { (words.x() - left + 12).min(room) };
                            light.set_size_request(wide.max(1), height);
                            view.move_overlay(light, left, top);
                            light.set_opacity(glow(passed));
                        }
                    }
                    if over { light.set_visible(false); if !mark.is_deleted() { b.delete_mark(mark) } }
                    !over
                }
                What::Written(first, last) => {
                    let lines = (last - first + 1) as usize;
                    // Somebody types: what they see is all there, at once.
                    let over = b.char_count() != m.letters || written(lines - 1, lines, passed) >= 1.0;
                    for n in *first..=*last {
                        let Some((from, to)) = line(&b, n) else { continue };
                        unfade(&b, &from, &to);
                        let there = written((n - first) as usize, lines, passed);
                        if !over && there < 1.0 { b.apply_tag(&faded(&b, view.color(), there), &from, &to) }
                    }
                    !over
                }
            }
        });
        all.iter().any(|m| m.view == *view)
    })
}

/// The moment beside an item has just been noted on `n`: its line glows, and the moment slides in.
pub fn arrives(view: &gtk::TextView, n: i32) {
    if !moves(view) { return }
    let b = view.buffer();
    let Some(at) = b.iter_at_line(n) else { return };
    // One that has glowed is used again: GTK does not let go of what stands over a text view cleanly.
    let rests = LIGHTS.with_borrow(|all| all.iter().find(|(of, light)| of == view && !light.is_visible()).map(|(_, light)| light.clone()));
    let light = rests.unwrap_or_else(|| {
        let light = gtk::Box::builder().can_target(false).css_classes(["glow"]).build();
        view.add_overlay(&light, 0, 0);
        LIGHTS.with_borrow_mut(|all| all.push((view.clone(), light.clone())));
        light
    });
    light.set_opacity(0.0);
    light.set_visible(true);
    start(view, What::Arrives(b.create_mark(None, &at, true), light));
}

/// The notes on the page have just been written: they come in line by line.
pub fn written_notes(view: &gtk::TextView) {
    if !moves(view) { return }
    let b = view.buffer();
    let text = b.text(&b.start_iter(), &b.end_iter(), true);
    if let Some((first, last)) = notes_in(&text) { start(view, What::Written(first, last)) }
}

/// The lines of a saved meeting that hold its written notes.
fn notes_in(text: &str) -> Option<(i32, i32)> {
    let from = text.split('\n').position(|l| matches!(elg_core::notelang::english(l).0.trim(), "## Notes"))? + 1;
    let len = text.split('\n').skip(from).take_while(|l| !l.starts_with("## ")).count();
    (len > 0).then(|| (from as i32, (from + len) as i32 - 1))
}

/// Draw the line through what `text` says, from its first letter to its last.
pub fn strike(text: &gtk::Label) {
    let all = text.text().len() as u32;
    let through = move |label: &gtk::Label, to: u32| {
        let marks = pango::AttrList::new();
        let mut line = pango::AttrInt::new_strikethrough(true);
        line.set_end_index(to);
        marks.insert(line);
        label.set_attributes(Some(&marks));
    };
    text.add_css_class("dim-label");
    if !moves(text) { return through(text, all) }
    let since = Instant::now();
    text.add_tick_callback(move |label, _| {
        let at = settling(since.elapsed(), CHANGE);
        // Never into the middle of a letter.
        let said = label.text();
        let mut to = (all as f64 * at).round() as usize;
        while !said.is_char_boundary(to.min(said.len())) { to += 1 }
        through(label, to as u32);
        if at < 1.0 { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
    });
}
pub fn unstrike(text: &gtk::Label) { text.set_attributes(None); text.remove_css_class("dim-label") }

/// The tick that was just set lands, instead of being there.
pub fn tick(check: &gtk::CheckButton) {
    if !moves(check) { return }
    check.add_css_class("ticked");
    let check = check.clone();
    glib::timeout_add_local_once(CHANGE + CHANGE / 2, move || check.remove_css_class("ticked"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_comes_to_rest_and_nobody_waits() {
        assert_eq!((settling(Duration::ZERO, CHANGE), settling(CHANGE, CHANGE), settling(CHANGE * 9, CHANGE)), (0.0, 1.0, 1.0));
        assert_eq!((glow(Duration::ZERO), glow(GLOW / 3), glow(GLOW)), (0.0, 1.0, 0.0));
        // A few lines come one after the other; many share the time there is.
        assert!(written(0, 4, LINE) > 0.0 && written(3, 4, LINE) == 0.0);
        for lines in [1, 12, 400] { assert_eq!(written(lines - 1, lines, ALL + CHANGE), 1.0, "{lines}") }
    }

    #[test]
    fn only_the_written_notes_come_in() {
        assert_eq!(notes_in("# Sync\n\n## Notes\n\n_Written_\n\n- a\n\n## My notes\n\n- b"), Some((3, 7)));
        assert_eq!(notes_in("# Møte\n\n## Notater\n- a"), Some((3, 3)));
        assert_eq!(notes_in("# Sync\n\n## Transcript\n"), None);
    }
}
