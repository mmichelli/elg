use crate::{motion, commands, load_config, lookup, Ui};
use adw::prelude::*;
use gtk::{glib, pango};
use elg_core::words::{fill, t};
use elg_core::{clock, Kind, Phase, VaultIndex};
use std::{path::PathBuf, cell::{Cell, RefCell}, rc::Rc, sync::{Arc, RwLock}};

// The type is the design.  One scale, each step 1.2 times the last, from the size the notes
// are read at (17 px): 0.833 for asides (times, keys, who spoke, what is pressed), 1 for
// reading, 1.2 / 1.44 / 1.728 for the three headings; the title of a page is the largest of
// them.  Reading text is set open (1.5), headings close (1.15 to 1.25) and the large ones a
// little tighter between the letters; times are set in figures of one width.  The sizes and
// how far apart the lines stand are the look's (look.rs): nothing here names a size.
// Four weights, each with a job: 400 reads, 500 can be pressed, 600 stresses, 700 heads.
const CSS: &str = "
.first-item { border-top: 1px solid alpha(currentColor, 0.12); padding: 18px 0; }
.first-item .trouble { color: @warning_color; }
.first-item progressbar trough, .first-item progressbar progress { min-height: 8px; border-radius: 4px; }
.first-tick { min-width: 24px; min-height: 24px; border-radius: 6px; box-shadow: inset 0 0 0 2px alpha(currentColor, 0.55); }
.first-tick.now { box-shadow: inset 0 0 0 2px @accent_bg_color; }
.first-tick.stopped { box-shadow: inset 0 0 0 2px @warning_color; }
.first-tick.done { background: @accent_bg_color; color: @accent_fg_color; box-shadow: none; }
.first-picture { border-radius: 12px; }
.first-row > flowboxchild { padding: 0; background: none; box-shadow: none; }
.first-meter { color: @accent_color; }
.quiet-pill { background: none; box-shadow: inset 0 0 0 1px alpha(currentColor, 0.2); }
.counting { font-feature-settings: 'tnum'; }
.notepad text { background: none; }
.notepad.unplaced, .notepad.unplaced text { caret-color: transparent; }
/* A title is set as a heading in the notes is, so the same words are as wide on every page: a heading there cannot be tracked in. */
.doc-title { font-weight: 700; }
button.pill, .elg .from, .elg toast .heading { font-weight: 500; }
.elg .heading { font-weight: 600; }
.person, .person > button { border-radius: 999px; }
.person { padding: 2px 12px; min-height: 26px; font-weight: 500; background: alpha(currentColor, 0.07); }
.person.talking { background: @accent_bg_color; color: @accent_fg_color; }
.person.last, button.person.flat:checked { box-shadow: inset 0 0 0 1.5px @accent_bg_color; }
.cited { background: alpha(@accent_bg_color, 0.16); box-shadow: 0 0 0 6px alpha(@accent_bg_color, 0.16); border-radius: 6px; transition: background 400ms, box-shadow 400ms; }
/* What floats is one card: raised, the bar's shadow, a hairline; round as a pill when it is one line, 12 px when it is more,
   and a row inside it half of that. */
.floatbar { background: @popover_bg_color; border-radius: 999px; padding: 5px; box-shadow: 0 6px 24px alpha(black, 0.16), 0 0 0 1px alpha(currentColor, 0.12); }
.floatbar button { padding: 4px 16px; font-weight: 500; }
editablelabel.doc-title text { background: none; }
entry.paper { background: @view_bg_color; box-shadow: inset 0 0 0 1px alpha(currentColor, 0.15); border-radius: 12px; }
button.foot { padding-left: 8px; padding-right: 8px; margin-left: -8px; margin-right: 8px; }
.floatbar .in-bar { background: none; padding: 0; }
.floatbar .in-bar > button { border-radius: 999px; }
.floatbar .in-bar arrow { min-width: 0; min-height: 0; -gtk-icon-size: 0; }
.answer { border-radius: 12px; padding: 8px 8px 8px 18px; }
.answer.line { border-radius: 999px; }
.answer button { padding: 4px 10px; }
.answer-row { padding: 3px 8px; margin-left: -8px; border-radius: 6px; }
.said { padding: 8px; }
.said > box:first-child > label { padding-left: 10px; }
.said-row { border-radius: 6px; }
.said-row label { font-weight: normal; font-variant-numeric: tabular-nums; }
.answer-row.chosen { background: alpha(@accent_bg_color, 0.14); }
/* Quiet text is the ink at seven tenths: the design system's muted, in any palette, and easy enough to read.
   It is the one grey: of Elg's own asides, and of the system's (a row's second line, an empty field). */
.dim-label, .dimmed, row .subtitle, placeholder { opacity: 0.7; }
.key { font-weight: 400; opacity: 0.7; }
.suggested-action .key, .stop .key { opacity: 0.9; }
/* The edge of an empty box is what shows it is one. */
checkbutton check:not(:checked):not(:indeterminate) { box-shadow: inset 0 0 0 2px alpha(currentColor, 0.55); }
.stop { color: @destructive_color; }
/* What Elg hears, at the end of the title bar: words, each after a mark that is drawn and not a letter, so the marks are
   one size and take one width whatever fonts the computer has, and no word moves when a mark changes. A disc is a side
   that speaks now, a ring one that is heard, a dotted ring one that gives no sound; the red disc is Elg listening.
   All of it is the one grey, but for a side that speaks now and the red. */
.hears > box > box { min-width: 7px; min-height: 7px; border: 1.5px solid currentColor; border-radius: 999px; }
.hears > box > * { opacity: 0.7; }
.hears > .filled > *, .hears > .listening > box { opacity: 1; }
.hears > .filled > box, .hears > .listening > box { background: currentColor; }
.hears > .dotted > box { border-style: dotted; }
.hears > .listening > box { color: #e01b24; }
.hears > .filled label, .hears > .whole label, .hears > .dotted label { font-weight: 500; }
.transcript { border-left: 1px solid alpha(currentColor, 0.1); }
.glow { background: alpha(@accent_bg_color, 0.14); border-radius: 6px; }
@keyframes lands { from { -gtk-icon-transform: scale(0.2); } to { -gtk-icon-transform: scale(1); } }
checkbutton.ticked check { animation: lands 240ms ease-out; }
/* A menu button is a box around a button: the chip is the button. */
.who-is, .add-person { background: none; padding: 0; }
.add-person > button { border-radius: 999px; padding: 2px 12px; min-height: 26px; font-weight: 500; background: alpha(currentColor, 0.07); }
.who-is > button { border-radius: 999px; padding: 2px 12px; min-height: 26px; font-weight: 500; color: @accent_color; background: alpha(@accent_bg_color, 0.12); }
.person.asks { color: @accent_color; background: alpha(@accent_bg_color, 0.12); padding: 0 3px; }
.asks > button { padding: 0 9px; min-height: 26px; min-width: 0; font-weight: 500; color: inherit; }
.asks > button:last-child { padding: 0 5px; min-height: 20px; }
.saying { font-style: italic; }
.who { font-weight: 500; }
.section { font-weight: 700; }
.quiet { font-weight: 400; opacity: 0.7; }
.meetings { background: none; margin: 0 -8px; }
.offer { padding: 10px 10px 10px 16px; border-radius: 12px; background: alpha(@accent_bg_color, 0.12); }
.meetings row { padding: 0 8px; min-height: 36px; background: none; border-radius: 8px; }
.meeting-name { font-weight: 500; }
.meetings row:hover .meeting-name { color: @accent_color; }
.meetings .follow { opacity: 0; transition: opacity 150ms; }
.meetings row:hover .follow, .meetings row:focus .follow, .meetings .follow:focus, .meetings.picking .follow { opacity: 1; }
.part { font-weight: 600; margin-top: 18px; }
/* A row of names that is cut fades where there are more. */
.names > undershoot.left { background: linear-gradient(to right, @window_bg_color, alpha(@window_bg_color, 0) 40px); }
.names > undershoot.right { background: linear-gradient(to left, @window_bg_color, alpha(@window_bg_color, 0) 40px); }
.todo { min-height: 26px; padding: 5px 8px; }
.todo checkbutton { padding: 0; margin-left: -1px; border-radius: 6px; border-spacing: 8px; }
.todo check { margin-top: 3px; }
.from { padding: 2px 6px; margin: 1px -6px 0 0; min-height: 0; background: none; border-radius: 6px; }
/* The keyboard's place can always be seen: a ring in the accent at its full strength, with room to be drawn
   where a row folds or a list scrolls. A chip's ring stands off it, so the ring of who spoke last is not taken for it. */
*:focus:focus-visible, entry:focus-within { outline-color: @accent_color; }
.folds { margin: 0 -8px; }
.names { margin: -3px; }
.names > viewport > box { margin: 3px; }
.todo checkbutton:focus:focus-visible, .person:focus:focus-visible, .who-is > button:focus:focus-visible, .add-person > button:focus:focus-visible { outline: 2px solid @accent_color; outline-offset: 1px; }
.meetings row:focus:focus-visible { outline: 2px solid @accent_color; outline-offset: -2px; }
editablelabel.doc-title:focus:focus-visible, label:focus:focus-visible { outline: 2px solid @accent_color; outline-offset: 2px; border-radius: 6px; }
.from:hover label { opacity: 1; color: @accent_color; }
toast { margin-bottom: 76px; }
.tip { padding: 8px 13px 8px 10px; border-radius: 12px; color: alpha(currentColor, 0.7); background: @popover_bg_color; box-shadow: 0 2px 10px alpha(black, 0.07), 0 0 0 1px alpha(currentColor, 0.12); }
.tip image { color: @accent_color; }
.tip-act { padding: 0 2px; min-height: 0; font-weight: 500; color: @accent_color; }
/* Look up, Start from a note and All commands have one left edge, 20 px in: the field, the words of each row (8 beside the row and 12 in it) and the line under the list. */
.spot entry { min-height: 44px; background: none; box-shadow: none; outline: none; padding-left: 0; padding-right: 0; margin: 12px 20px 0; }
.spot .beside { margin-left: 20px; margin-right: 20px; }
.spot list { background: none; }
.spot row { border-radius: 6px; margin: 0 8px; padding-left: 12px; padding-right: 12px; }
";

/// Every button here that is only a cross is called "Close".
fn name_crosses(within: &gtk::Widget) {
    if within.downcast_ref::<gtk::Button>().is_some_and(|b| b.icon_name().is_some_and(|icon| icon.contains("close"))) { say(within, &t("Close")) }
    let mut child = within.first_child();
    while let Some(c) = child { name_crosses(&c); child = c.next_sibling() }
}

/// A quiet rounded button for the floating bars.
fn pill(label: &str, tip: &str) -> gtk::Button {
    let b = gtk::Button::builder().label(label).css_classes(["flat", "pill"]).build();
    if !tip.is_empty() { b.set_tooltip_text(Some(tip)) }
    b
}
/// A button that shows a key beside its name; returns where the key stands.
fn key_beside(b: &gtk::Button) -> gtk::Label {
    let name = b.label().unwrap_or_default();
    let both = gtk::Box::new(gtk::Orientation::Horizontal, 7);
    let key = gtk::Label::builder().css_classes(["key"]).build();
    let words = gtk::Label::new(Some(&name));
    both.append(&words);
    both.append(&key);
    b.set_child(Some(&both));
    // The button was named after the label it had, which is gone: a screen reader would say nothing.
    b.update_relation(&[gtk::accessible::Relation::LabelledBy(&[words.upcast_ref()])]);
    key
}
/// A button with a key that is always the same.
fn with_key(b: gtk::Button, key: &str) -> gtk::Button {
    key_beside(&b).set_label(key);
    b.update_property(&[gtk::accessible::Property::KeyShortcuts(key)]);
    b
}
/// A button that shows whichever key the keymap has for an action.
fn with_key_of(b: gtk::Button, action: &'static str) -> gtk::Button {
    commands::show_key(action, &b, Some(key_beside(&b)));
    b
}
/// What a screen reader calls something whose own text does not say it.
fn say(widget: &impl IsA<gtk::Accessible>, name: &str) {
    widget.reset_relation(gtk::AccessibleRelation::LabelledBy);
    widget.update_property(&[gtk::accessible::Property::Label(name)]);
}
/// Change the name of a button made by [`with_key`].
fn rename_button(b: &gtk::Button, name: &str) {
    if let Some(l) = b.child().and_then(|c| c.first_child()).and_downcast::<gtk::Label>() { l.set_label(name) }
}
thread_local! {
    /// When the page on screen, or the bar of a meeting, last changed.
    static CHANGED: Cell<Option<std::time::Instant>> = const { Cell::new(None) };
}

/// Whether a bar that has stood for `shown` takes a click, where a double click takes `double`
/// milliseconds: the second click of one was meant for the button that stood there before.
fn takes_clicks(shown: std::time::Duration, double: i32) -> bool { shown.as_millis() > double.max(0) as u128 }

/// A bar that has only just appeared lets a click pass.
fn rests(bar: &impl IsA<gtk::Widget>) {
    let early = gtk::GestureClick::new();
    early.set_propagation_phase(gtk::PropagationPhase::Capture);
    early.connect_pressed(|click, _, _, _| {
        let double = gtk::Settings::default().map_or(400, |s| s.gtk_double_click_time());
        if CHANGED.get().is_some_and(|at| !takes_clicks(at.elapsed(), double)) { click.set_state(gtk::EventSequenceState::Claimed); }
    });
    bar.add_controller(early);
}

/// A page with one small floating bar of controls over its lower edge.
fn floating(page: &impl IsA<gtk::Widget>, controls: &[&dyn AsRef<gtk::Widget>]) -> gtk::Overlay {
    let bar = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(2).halign(gtk::Align::Center).valign(gtk::Align::End).margin_bottom(22).css_classes(["floatbar"]).build();
    for b in controls { bar.append((*b).as_ref()) }
    rests(&bar);
    let o = gtk::Overlay::builder().child(page).build();
    o.add_overlay(&bar);
    o
}
fn heading(text: &str) -> gtk::Label {
    let l = gtk::Label::builder().label(text).xalign(0.0).build();
    l.add_css_class("heading"); l.add_css_class("dim-label");
    l
}
/// The heading over a part of a page.
fn part(text: &str) -> gtk::Label { gtk::Label::builder().label(text).xalign(0.0).css_classes(["part", "dim-label"]).build() }
/// How wide text is set for reading: some seventy letters to the line.  Every page has
/// the same column, so the left edge stays where it is from one page to the next.
const READING: i32 = 640;
/// How wide the transcript stands beside the notes: with the column in the middle of a window of 1280, it fits without moving it.
const BESIDE: i32 = 320;

fn column(child: &impl IsA<gtk::Widget>, width: i32) -> adw::Clamp {
    let clamp = adw::Clamp::builder().maximum_size(width).child(child).margin_start(18).margin_end(18).build();
    crate::look::column(&clamp);
    clamp
}

pub fn build(app: &adw::Application, events: async_channel::Sender<String>) -> Rc<Ui> {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(CSS);
    let display = gtk::gdk::Display::default().expect("a display");
    gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    crate::colours::follow(&display);

    // --- sidebar: closed until asked for ---
    let sidebar = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["navigation-sidebar"]).build();
    let vault_label = gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["caption", "dim-label"]).build();
    let change = gtk::Button::builder().label(t("Change folder…")).action_name("win.vault").halign(gtk::Align::Start).css_classes(["flat"]).build();
    let side = gtk::Box::new(gtk::Orientation::Vertical, 6);
    side.set_margin_top(12); side.set_margin_bottom(12); side.set_margin_start(8); side.set_margin_end(8);
    let side_head = heading(&t("Meetings")); side_head.set_margin_start(8);
    side.append(&side_head);
    side.append(&gtk::ScrolledWindow::builder().child(&sidebar).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build());
    side.append(&vault_label);
    side.append(&change);

    // --- header ---
    let header = adw::HeaderBar::new();
    let toggle = gtk::Button::builder().icon_name("sidebar-show-symbolic").tooltip_text(t("Show or hide the list of meetings")).action_name("win.sidebar").build();
    commands::show_key("sidebar", &toggle, None);
    header.pack_start(&toggle);
    let title = gtk::EditableLabel::builder().text("").tooltip_text(t("Rename meeting")).build();
    // A long title ends in an ellipsis; the page is never made wider than the window for it.
    let mut inside = vec![title.clone().upcast::<gtk::Widget>()];
    while let Some(w) = inside.pop() {
        if let Some(label) = w.downcast_ref::<gtk::Label>() { label.set_ellipsize(pango::EllipsizeMode::End) }
        if let Some(text) = w.downcast_ref::<gtk::Text>() { text.set_max_width_chars(30); text.set_propagate_text_width(false) }
        let mut child = w.first_child();
        while let Some(c) = child { child = c.next_sibling(); inside.push(c) }
    }
    let file_name = gtk::Label::builder().ellipsize(pango::EllipsizeMode::Middle).css_classes(["caption", "dim-label"]).build();
    header.set_title_widget(Some(&file_name));
    header.add_css_class("flat");
    let load = gtk::Button::builder().icon_name("document-open-symbolic").tooltip_text(t("Start from one of your notes")).action_name("win.load").build();
    commands::show_key("load", &load, None);
    // What Elg hears, at the end of the title bar: up to three words, each after a mark of its own (`.hears`).
    let status = gtk::Box::builder().spacing(12).margin_end(6).accessible_role(gtk::AccessibleRole::Label).css_classes(["caption", "hears"]).build();
    for _ in 0..3 {
        let piece = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        piece.append(&gtk::Box::builder().valign(gtk::Align::Center).build());
        piece.append(&gtk::Label::builder().accessible_role(gtk::AccessibleRole::Presentation).build());
        status.append(&piece);
    }
    header.pack_end(&load);
    header.pack_end(&status);

    // --- home: the meetings, newest first ---
    let home_title = gtk::Label::builder().label(t("Meetings")).xalign(0.0).css_classes(["doc-title"]).build();
    let home_text = gtk::Label::builder().label(t("Choose the folder your notes go in: your Obsidian vault, or any other.")).xalign(0.0).wrap(true).css_classes(["reading", "dim-label"]).build();
    let home_list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["meetings", "reading"]).build();
    let home_page = gtk::Box::new(gtk::Orientation::Vertical, 10);
    // Room below the last row, so the floating bar does not cover it.
    home_page.set_margin_top(36); home_page.set_margin_bottom(110);
    let home_people = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    home_page.append(&home_title); home_page.append(&home_text);
    // A newer version, when there is one: a line to the side, gone once it is installed.
    let newer = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).visible(false).build();
    let newer_text = gtk::Label::builder().xalign(0.0).css_classes(["caption"]).build();
    let update_btn = pill(&t("Update now"), &t("Elg restarts."));
    update_btn.set_action_name(Some("win.update"));
    let newer_link = gtk::LinkButton::builder().uri(elg_core::update::DOWNLOAD).css_classes(["caption"]).build();
    newer.append(&newer_text); newer.append(&update_btn); newer.append(&newer_link);
    home_page.append(&newer);
    // What is on now: a call that has started, or the meeting in the calendar.
    let offer = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).css_classes(["offer"]).visible(false).build();
    let offer_text = gtk::Label::builder().xalign(0.0).hexpand(true).wrap(true).build();
    let offer_no = pill(&t("Not now"), ""); offer_no.set_action_name(Some("win.not-now"));
    let offer_start = pill(&t("Take notes"), ""); offer_start.set_action_name(Some("win.take-notes")); offer_start.remove_css_class("flat"); offer_start.add_css_class("suggested-action");
    offer.append(&offer_text); offer.append(&offer_no); offer.append(&offer_start);
    home_page.append(&offer);
    // Questions nobody could answer, until somebody has.
    let home_open = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).build();
    home_page.append(&home_open);
    // What is still to do from the last meetings.
    let home_todo = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(0).visible(false).build();
    home_page.append(&home_todo);
    // The people narrow the list of meetings, so they stand beside its heading.
    let home_earlier = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(14).visible(false).build();
    home_earlier.append(&part(&t("Earlier meetings")));
    let home_people_row = gtk::ScrolledWindow::builder().child(&home_people).hexpand(true).margin_top(18).vscrollbar_policy(gtk::PolicyType::Never).hscrollbar_policy(gtk::PolicyType::External).min_content_width(6).css_classes(["names"]).build();
    wheel_along(&home_people_row);
    home_earlier.append(&home_people_row);
    home_page.append(&home_earlier);
    home_page.append(&home_list);
    let start = with_key_of(pill(&t("New meeting"), ""), "new"); start.set_action_name(Some("win.new")); start.remove_css_class("flat"); start.add_css_class("suggested-action");
    let vault_btn = pill(&t("Choose your folder…"), ""); vault_btn.set_action_name(Some("win.vault"));
    let models_btn = pill(&t("Finish setting up"), "");
    models_btn.set_action_name(Some("win.models"));
    let settings_btn = with_key_of(pill(&t("Settings"), ""), "settings"); settings_btn.set_action_name(Some("win.settings"));
    let search = with_key_of(pill(&t("Search"), ""), "lookup"); search.set_action_name(Some("win.lookup"));
    // The page scrolls as one: a long list of things to do never pushes the meetings, or the bar, out of the window.
    // As high as it wants to be: at its least, in a low window, names are cut to save the words beside them a line.
    let home_view = gtk::Viewport::builder().child(&column(&home_page, READING)).vscroll_policy(gtk::ScrollablePolicy::Natural).build();
    let home = floating(&gtk::ScrolledWindow::builder().child(&home_view).hscrollbar_policy(gtk::PolicyType::Never).build(), &[&vault_btn, &settings_btn, &search, &models_btn, &start]);

    // --- meeting: title, people, notepad; one small floating bar for the controls ---
    title.add_css_class("doc-title");
    // A long title goes on to a second line while it is only shown, as it does once the meeting is saved, and is cut
    // with an ellipsis after that: it never makes the window wider than the screen.
    if let Some(stack) = std::iter::successors(title.first_child(), |part| part.next_sibling()).find_map(|part| part.downcast::<gtk::Stack>().ok()) {
        if let Some(shown) = stack.first_child().and_downcast::<gtk::Label>() {
            shown.set_wrap(true);
            shown.set_wrap_mode(pango::WrapMode::WordChar);
            shown.set_lines(2);
            shown.set_ellipsize(pango::EllipsizeMode::End);
        }
        // While it is typed in it is one line, where the first of the two was.
        if let Some(typed) = stack.last_child() { typed.set_valign(gtk::Align::Start) }
    }
    let people = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let people_add = gtk::Entry::builder().placeholder_text(t("Names, separated by commas")).width_chars(26).css_classes(["paper"]).build();
    let add_pop = gtk::Popover::builder().child(&people_add).build();
    let add_label = gtk::Label::new(Some(&t("+ Add people")));
    let add_btn = gtk::MenuButton::builder().child(&add_label).popover(&add_pop).css_classes(["flat", "add-person"]).build();
    let people_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    people_row.append(&people); people_row.append(&add_btn);
    // A voice without a name: say whose it is, here and now.
    // As wide as the wider of its two questions, whichever it asks.
    let people_text = gtk::Stack::new();
    for (when, asks) in [("now", t("Who's this?")), ("before", t("Who was that?"))] { people_text.add_named(&gtk::Label::new(Some(&asks)), Some(when)); }
    let voice_pop = gtk::Popover::new();
    let voice_btn = gtk::MenuButton::builder().child(&people_text).popover(&voice_pop).visible(false).css_classes(["flat", "who-is"]).build();
    people_row.append(&voice_btn);
    // Where they are: a call, or one room.  Chosen before the meeting listens.
    let in_room = gtk::ToggleButton::builder().label(t("Everyone is in the room")).css_classes(["flat", "person"]).build();
    people_row.append(&in_room);
    // With more names than fit, the row rests at its end, where somebody is added and the room is chosen; the wheel moves it, and the cut edge fades.
    let people_scroll = gtk::ScrolledWindow::builder().child(&people_row).vscrollbar_policy(gtk::PolicyType::Never).hscrollbar_policy(gtk::PolicyType::External).min_content_width(6).css_classes(["names"]).build();
    for changed in ["upper", "page-size"] {
        // Once the row has its new width.
        people_scroll.hadjustment().connect_notify_local(Some(changed), |along, _| { let along = along.clone(); glib::idle_add_local_once(move || along.set_value(along.upper() - along.page_size())); });
    }
    wheel_along(&people_scroll);
    let notes = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).vexpand(true).top_margin(8).bottom_margin(motion::BELOW).css_classes(["notepad"]).build();
    say(&notes, &t("Your notes"));
    let pad = gtk::Box::new(gtk::Orientation::Vertical, 10);
    pad.set_margin_top(36);
    pad.append(&title); pad.append(&people_scroll);
    pad.append(&gtk::ScrolledWindow::builder().child(&notes).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build());
    clear_of_the_bar(&notes);

    let plain = |label: &str, tip: &str, action: &str| { let b = pill(label, tip); b.set_action_name(Some(action)); b };
    let rec_bar = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    rec_bar.append(&with_key_of(plain(&t("Look up"), "", "win.lookup"), "lookup"));
    rec_bar.append(&with_key_of(plain(&t("Transcript"), "", "win.transcript"), "transcript"));
    rec_bar.append(&with_key_of(plain(&t("Summary"), "", "win.summary"), "summary"));
    let stop = with_key_of(plain(&t("Stop"), "", "win.stop"), "start-stop"); stop.add_css_class("stop");
    rec_bar.append(&stop);
    let ready_bar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    ready_bar.append(&with_key_of(plain(&t("Look up"), "", "win.lookup"), "lookup"));
    ready_bar.append(&plain(&t("Close"), "", "win.close-meeting"));
    let begin = with_key_of(plain(&t("Start"), "", "win.begin"), "start-stop"); begin.remove_css_class("flat"); begin.add_css_class("suggested-action");
    ready_bar.append(&begin);
    let stopped_bar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let stopped_text = gtk::Label::builder().margin_start(14).margin_end(8).css_classes(["counting"]).build();
    stopped_bar.append(&stopped_text);
    stopped_bar.append(&with_key(plain(&t("Resume"), &t("Carry on listening"), "win.resume"), "Ctrl Z"));
    let save = plain(&t("Save now"), "", "win.save"); save.remove_css_class("flat"); save.add_css_class("suggested-action");
    stopped_bar.append(&save);
    let footer = gtk::Stack::builder().hhomogeneous(false).halign(gtk::Align::Center).css_classes(["floatbar"]).build();
    footer.add_named(&ready_bar, Some("ready"));
    footer.add_named(&rec_bar, Some("recording"));
    footer.add_named(&stopped_bar, Some("stopped"));
    rests(&footer);
    footer.connect_visible_child_notify(|_| CHANGED.set(Some(std::time::Instant::now())));
    let notes_column = column(&pad, READING);
    let notes_side = gtk::Overlay::builder().child(&notes_column).hexpand(true).build();
    let (answer, said_list) = (crate::answer::line(), crate::said::list());
    // What stands above the bar is as wide as the page's column.
    let cards = gtk::Box::new(gtk::Orientation::Vertical, 10);
    cards.append(&answer.all); cards.append(&said_list.all);
    let below = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).valign(gtk::Align::End).margin_bottom(22).build();
    footer.set_halign(gtk::Align::Center);
    let cards_column = column(&cards, READING);
    below.append(&cards_column); below.append(&footer);
    notes_side.add_overlay(&below);
    // The live transcript, beside the notes when asked for.
    let transcript = gtk::Box::new(gtk::Orientation::Vertical, 14);
    transcript.set_margin_top(18); transcript.set_margin_bottom(24); transcript.set_margin_start(18); transcript.set_margin_end(18);
    let transcript_scroll = gtk::ScrolledWindow::builder().child(&transcript).hscrollbar_policy(gtk::PolicyType::Never).width_request(BESIDE).css_classes(["transcript"]).build();
    // The newest line stays in view while the user is at the end; scrolled up to read, they are
    // left where they are.  The panel follows when it grows, once the new line has its height
    // (so after the layout that gave it one), and from the end again each time it is opened:
    // closed, it has no height, and nothing can be read from where it stands.
    let transcript_rev = gtk::Revealer::builder().child(&transcript_scroll).transition_type(gtk::RevealerTransitionType::SlideLeft).transition_duration(0).reveal_child(false).build();
    {
        let (a, following) = (transcript_scroll.vadjustment(), Rc::new(std::cell::Cell::new(true)));
        let f = following.clone();
        a.connect_value_changed(move |a| if a.page_size() > 1.0 { f.set(a.value() + a.page_size() >= a.upper() - 48.0) });
        let f = following.clone();
        let to_end = move |a: &gtk::Adjustment| if f.get() {
            let a = a.clone();
            glib::idle_add_local_once(move || a.set_value((a.upper() - a.page_size()).max(a.lower())));
        };
        a.connect_upper_notify(to_end.clone());
        a.connect_page_size_notify(to_end.clone());
        transcript_rev.connect_reveal_child_notify(move |r| if r.reveals_child() { following.set(true); to_end(&a) });
    }
    let meeting = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    meeting.append(&notes_side); meeting.append(&transcript_rev);
    // A page that is opened stands still: the notes, and what floats over them, keep their place when
    // the transcript opens beside them, and give way only as far as the window forces.
    let seat = {
        let (meeting, panel, columns, footer) = (meeting.clone(), transcript_rev.clone(), [notes_column, cards_column], footer.clone());
        move || {
            let (all, wide) = (meeting.width(), columns[0].maximum_size());
            let room = all - BESIDE - wide;
            let open = panel.reveals_child();
            let (start, end) = if open { ((2 * room.min((all - wide) / 2) - room).max(18), 0) } else { (18, 18) };
            // Beside the transcript the column takes all the width there is, up to its own.
            for column in &columns { column.set_margin_start(start); column.set_margin_end(end); column.set_tightening_threshold(if open { wide } else { 400 }) }
            footer.set_margin_start(start - end);
        }
    };
    transcript_rev.connect_reveal_child_notify({ let seat = seat.clone(); move |_| seat() });

    // --- summary ---
    let summary_box = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).css_classes(["reading"]).build();
    // Says since when once there is a summary to add to.
    let summary_more = pill("", "");
    let copy = pill(&t("Copy"), "");
    let back = with_key(pill(&t("Back to notes"), ""), "Esc");
    let sum_page = gtk::Box::new(gtk::Orientation::Vertical, 10);
    sum_page.set_margin_top(36); sum_page.set_margin_bottom(110);
    sum_page.append(&gtk::Label::builder().label(t("Summary")).xalign(0.0).css_classes(["doc-title"]).build());
    sum_page.append(&summary_box);
    let summary = floating(&gtk::ScrolledWindow::builder().child(&column(&sum_page, READING)).hscrollbar_policy(gtk::PolicyType::Never).build(), &[&back, &copy, &summary_more]);

    // --- saved meeting: the file itself, editable ---
    let saved_text = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).vexpand(true).top_margin(8).bottom_margin(motion::BELOW).css_classes(["notepad"]).build();
    say(&saved_text, &t("Notes"));
    let saved_title = gtk::Label::builder().xalign(0.0).wrap(true).lines(2).ellipsize(pango::EllipsizeMode::End).css_classes(["doc-title"]).build();
    // What Elg is doing with the notes takes the room the title bar can spare, and is cut only where there is none; the offer after it is never cut.
    let saved_where = gtk::Label::builder().ellipsize(pango::EllipsizeMode::End).css_classes(["dim-label"]).build();
    let saved_offer = gtk::Label::builder().use_markup(true).label(format!("<a href=\"write\">{}</a>", glib::markup_escape_text(&t("Write them now")))).valign(gtk::Align::Center).build();
    let saved_doing = gtk::Box::builder().spacing(5).visible(false).build();
    saved_doing.append(&saved_where); saved_doing.append(&saved_offer);
    let new_btn = pill(&t("Follow-up"), ""); new_btn.remove_css_class("flat"); new_btn.add_css_class("suggested-action");
    // What the Actions menu does has no button on the bar: each of these is never shown, and only carries the click.
    let [rename, word, open, export] = std::array::from_fn(|_| gtk::Button::new());
    let said = pill(&t("Transcript"), "");
    let saved_page = gtk::Box::new(gtk::Orientation::Vertical, 10);
    saved_page.set_margin_top(36);
    let saved_people = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    // How many questions were asked stands with who the voices are: both are for a click, or to pass by.
    let asked_open = gtk::Button::builder().css_classes(["flat", "person"]).visible(false).build();
    let chips = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let asked_place = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    asked_place.append(&asked_open);
    chips.append(&saved_people); chips.append(&asked_place);
    // The row is as wide as its chips, or as the title bar can spare, down to nothing in a narrow window; more than that scroll sideways.
    let saved_people_row = gtk::ScrolledWindow::builder().child(&chips).vscrollbar_policy(gtk::PolicyType::Never).hscrollbar_policy(gtk::PolicyType::External).valign(gtk::Align::Center).margin_start(12).min_content_width(6).propagate_natural_width(true).css_classes(["names"]).build();
    // With no chip in it the row is no stop for Tab.  The chips are filled in before the page is seen, so what counts
    // is whether they are there: a row that stays shut keeps the keyboard out of the cards that open from it, too.
    let fit = {
        let (row, chips, asked_place, asked_open) = (saved_people_row.clone(), chips.clone(), asked_place.clone(), asked_open.clone());
        let there = move |chip: gtk::Widget| chip.get_visible() && (chip != asked_place || asked_open.get_visible());
        move || row.set_can_focus(std::iter::successors(chips.first_child(), |chip| chip.next_sibling()).any(&there))
    };
    for chip in [saved_people.upcast_ref::<gtk::Widget>(), asked_open.upcast_ref()] { let fit = fit.clone(); chip.connect_visible_notify(move |_| fit()); }
    // Nothing stands above a saved meeting's title: what Elg is doing with it, and what it asks, are in the title bar.
    saved_page.append(&saved_title);
    header.pack_end(&saved_doing); header.pack_end(&saved_people_row);
    saved_page.append(&gtk::ScrolledWindow::builder().child(&saved_text).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build());
    clear_of_the_bar(&saved_text);
    for view in [&notes, &saved_text] { crate::copy::keep_marks(view) }
    let all = pill(&t("All meetings"), "");
    let mut note_actions = vec![];
    // The bar holds where you go from a note: back, to what was said, on to the next meeting.
    // What is done to the note is a short menu: only what the bar lacks.  Every command the app
    // has is in the list with a key of its own.
    let does = gtk::gio::Menu::new();
    for group in [&["resume"][..], &["write", "note-word", "note-rename", "note-questions"], &["note-copy", "note-open", "note-download"]] {
        let section = gtk::gio::Menu::new();
        for a in group.iter().filter_map(|id| elg_core::keys::ACTIONS.iter().find(|a| a.id == *id)) {
            let item = gtk::gio::MenuItem::new(Some(&t(a.title)), Some(&format!("win.{}", a.id)));
            item.set_attribute_value("hidden-when", Some(&"action-disabled".to_variant()));
            section.append_item(&item);
        }
        does.append_section(None, &section);
    }
    let more = gtk::MenuButton::builder().label(t("Actions")).menu_model(&does).direction(gtk::ArrowType::Up).css_classes(["flat", "in-bar"]).build();
    let saved = floating(&column(&saved_page, READING), &[&all, &said, &more, &new_btn]);
    let above = gtk::Box::new(gtk::Orientation::Vertical, 10);
    let said_saved = crate::said::saved(&above);
    let over = column(&above, READING);
    over.set_valign(gtk::Align::End); over.set_margin_bottom(78);
    saved.add_overlay(&over);
    // One chip speaks of questions: those still open, and only otherwise how many the meeting had.
    chips.prepend(&said_saved.open);
    said_saved.open.bind_property("visible", &asked_place, "visible").invert_boolean().sync_create().build();
    said_saved.open_go.connect_label_notify({ let fit = fit.clone(); move |_| fit() });
    said_saved.open.connect_visible_notify({ let fit = fit.clone(); move |_| fit() });
    for (id, button) in [("note-transcript", &said), ("note-rename", &rename), ("note-word", &word), ("note-open", &open), ("note-download", &export), ("note-questions", &asked_open), ("note-follow-up", &new_btn)] {
        let action = gtk::gio::SimpleAction::new(id, None);
        let b = button.clone();
        action.connect_activate(move |_, _| b.emit_clicked());
        // Questions and answers only when the meeting had a question.
        if id == "note-questions" { asked_open.bind_property("sensitive", &action, "enabled").sync_create().build(); }
        note_actions.push(action);
    }

    // Each page is as narrow as it can be itself, whatever the others need.
    let stack = gtk::Stack::builder().hhomogeneous(false).build();
    stack.add_named(&home, Some("home"));
    let welcome_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    stack.add_named(&welcome_box, Some("welcome"));
    stack.add_named(&meeting, Some("meeting"));
    stack.add_named(&summary, Some("summary"));
    stack.add_named(&saved, Some("saved"));

    let mode = gtk::Label::builder().css_classes(["caption", "dim-label"]).visible(false).build();
    header.pack_end(&mode);
    let toasts = adw::ToastOverlay::new();
    // The cross on a message has no name in the older of the system's libraries.
    let messages = toasts.observe_children();
    messages.connect_items_changed(|shown, at, _, new| for i in at..at + new {
        if let Some(message) = shown.item(i).and_downcast::<gtk::Widget>() { name_crosses(&message) }
    });
    // The list lasts as long as what it lists.
    toasts.connect_destroy(move |_| { let _ = &messages; });
    // A tip is not a message.  A message says what happened to your things, and sits in the
    // middle until it is read.  A tip is an offer: small and light, in the corner, out of the
    // way of the notes and the bars, and gone by itself.
    // One width whatever it says, with something to click and without.
    let tip_text = gtk::Label::builder().xalign(0.0).wrap(true).width_chars(34).max_width_chars(34).build();
    let tip_act = gtk::Button::builder().css_classes(["flat", "tip-act"]).halign(gtk::Align::Start).visible(false).build();
    let tip_words = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).build();
    tip_words.append(&tip_text); tip_words.append(&tip_act);
    let tip_card = gtk::Box::builder().spacing(8).css_classes(["tip"]).build();
    tip_card.append(&gtk::Image::builder().icon_name("starred-symbolic").pixel_size(13).valign(gtk::Align::Start).margin_top(3).build());
    tip_card.append(&tip_words);
    let tip = gtk::Revealer::builder().transition_type(gtk::RevealerTransitionType::Crossfade).transition_duration(crate::motion::CHANGE.as_millis() as u32)
        .halign(gtk::Align::End).valign(gtk::Align::Start).margin_top(10).margin_end(14).can_target(false).child(&tip_card).build();
    let under = gtk::Overlay::builder().child(&stack).build();
    under.add_overlay(&tip);
    toasts.set_child(Some(&under));
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&toasts));
    let split = adw::OverlaySplitView::builder().sidebar(&side).content(&view).show_sidebar(false).pin_sidebar(true).min_sidebar_width(240.0).css_classes(["elg"]).build();
    let win = adw::ApplicationWindow::builder().application(app).title("Elg").default_width(1100).default_height(760).width_request(360).height_request(420).content(&split).build();
    win.connect_maximized_notify(move |_| fit());
    // Once the window has its new width.
    win.connect_default_width_notify(move |_| { glib::idle_add_local_once(seat.clone()); });
    // When the widest button bar has no room beside the sidebar, the sidebar slides over the page
    // instead; when it has no room at all, the two buttons that can be done without go.
    let up_to = |width: f64| {
        let b = adw::Breakpoint::new(adw::BreakpointCondition::new_length(adw::BreakpointConditionLengthType::MaxWidth, width, adw::LengthUnit::Px));
        b.add_setter(&split, "collapsed", Some(&true.to_value()));
        b
    };
    win.add_breakpoint(up_to(1080.0));
    // With less room still, the shortcuts in the bars go: the names matter more.
    let no_keys = |b: &adw::Breakpoint| {
        let bars = [&rec_bar, &stopped_bar].into_iter().flat_map(|bar| bar.observe_children().iter::<glib::Object>().flatten().filter_map(|c| c.downcast::<gtk::Button>().ok()).collect::<Vec<_>>());
        for button in bars.chain([start.clone(), settings_btn.clone(), back.clone()]) {
            if let Some(key) = button.child().and_downcast::<gtk::Box>().and_then(|c| c.last_child()) { b.add_setter(&key, "visible", Some(&false.to_value())) }
        }
    };
    let tight = up_to(960.0);
    no_keys(&tight);
    win.add_breakpoint(tight);
    let small = up_to(820.0);
    no_keys(&small);
    win.add_breakpoint(small);

    for action in &note_actions { win.add_action(action) }
    let ui = Rc::new(Ui {
        notes_hint: crate::markdown::hint(&notes, ""),
        win, toasts, tip, tip_text, tip_act, tip_run: RefCell::new(None), tip_turn: std::cell::Cell::new(0), split, stack, title, status, sidebar, vault_label, notes, footer, stopped_text, in_room, people, people_text, voice_btn: voice_btn.clone(), add_label, people_key: RefCell::new(String::new()),
        mode, summary_box, summary_more, summary_copy: copy.clone(), saved_text, file_name, saved_doing, saved_where, saved_offer, saved_chips: saved_people_row, saved_title, home_list, home_text, home_people, home_earlier, over_link: Cell::new(false), saved_people, asked_open: asked_open.clone(), home_open, home_todo, newer, newer_text, newer_link, update_btn, newer_version: Default::default(), home_person: RefCell::new(None), home_paths: RefCell::new(vec![]), writing: RefCell::new(None), to_write: Default::default(), written: RefCell::new(None), offer, offer_text, offer_no, offer_start, today: RefCell::new(vec![]), caller: RefCell::new(None), not_now: RefCell::new(None), on_call: RefCell::new(None), call_gone: Cell::new(0), ended: RefCell::new(None), has_ended: Default::default(), offered: Default::default(), call_toast: Default::default(), silent: Default::default(), silent_toast: Default::default(), awake: Default::default(), just_recorded: RefCell::new(None), home_picked: RefCell::new(vec![]), home_start: start.clone(), transcript, transcript_rev, transcript_scroll, transcript_key: RefCell::new(String::new()), load_btn: load.clone(), models_btn: models_btn.clone(), vault_btn: vault_btn.clone(), models_job: Default::default(), download_stopped: Default::default(), welcome: RefCell::new(None), welcome_box,
        store: RefCell::new(None), index: Arc::new(RwLock::new(VaultIndex::default())), checking_vault: Cell::new(false), config: RefCell::new(load_config()),
        engine: RefCell::new(None), engine_in: RefCell::new(None), draining: Cell::new(None), engines: Cell::new(0),
        after_drain: Cell::new(crate::AfterDrain::Nothing), events, running_since: Cell::new(None), base_elapsed: Cell::new(0.0), lag: Cell::new(0.0),
        countdown: Cell::new(0), countdown_timer: RefCell::new(None), summary_upto: Cell::new(0),
        said_btn: said.clone(), saved_path: RefCell::new(None), unwritten: RefCell::new(None), saved_known: RefCell::new(String::new()), sidebar_paths: RefCell::new(vec![]), loading: Cell::new(false),
        checker: RefCell::new(None), verdicts: RefCell::new(None), answer, said: said_list, said_saved, restarts: Cell::new(0), told_unkept: Cell::new(false), notes_missing: Cell::new(false),
    });
    {
        let u = ui.clone();
        ui.tip_act.connect_clicked(move |_| { let run = u.tip_run.borrow_mut().take(); if let Some(run) = run { run() }; u.hide_tip() });
        // A tip belongs to the page it was given on.
        let u = ui.clone();
        ui.stack.connect_visible_child_notify(move |_| { u.hide_tip(); CHANGED.set(Some(std::time::Instant::now())) });
    }


    let u = ui.clone();
    ui.in_room.connect_toggled(move |b| {
        let on = b.is_active();
        if u.store.borrow().as_ref().is_some_and(|s| s.meeting.in_room != on) { u.with(|s| s.set_in_room(on)); }
    });
    // The name goes to the voice it was asked about, whoever is talking once it is given.
    let asked = Rc::new(Cell::new(None));
    let named: Rc<dyn Fn(&str)> = {
        let (u, pop, asked) = (ui.clone(), voice_pop.clone(), asked.clone());
        Rc::new(move |name: &str| {
            let name = name.trim();
            if name.is_empty() || u.with(|s| s.name_voice(name, asked.get())).is_none() { return }
            pop.popdown(); u.refresh(); u.notes.grab_focus();
        })
    };
    let u = ui.clone();
    // It opens as on a saved meeting: what the voice said, once that is written down, the names it may have, and a field.
    voice_pop.connect_show(move |pop| {
        let store = u.store.borrow();
        let Some(store) = store.as_ref() else { return };
        asked.set(store.speaking_since());
        pop.set_child(Some(&who_asks(store.voice_said(asked.get()), &store.names_now(), named.clone())));
    });
    let u = ui.clone();
    voice_pop.connect_closed(move |_| { u.people_key.borrow_mut().clear(); fill_people(&u) });
    let u = ui.clone();
    people_add.connect_activate(move |e| {
        let names = e.text().to_string();
        if u.with(|s| s.add_people(&names)).is_some() { e.set_text(""); add_pop.popdown(); u.refresh(); u.notes.grab_focus(); }
    });
    let u = ui.clone();
    // Kept once the keys that came together are in, not at each: keeping writes the whole meeting.
    let due = Rc::new(Cell::new(false));
    ui.notes.buffer().connect_changed(move |_| if !u.loading.get() && !due.replace(true) {
        let (u, due) = (u.clone(), due.clone());
        glib::idle_add_local_once(move || { due.set(false); u.flush_notes() });
    });
    // No tick lands on the line being typed on; it waits until the cursor leaves.
    let u = ui.clone();
    ui.notes.buffer().connect_cursor_position_notify(move |b| u.cursor_moved(Some(b.iter_at_mark(&b.get_insert()).line() as usize)));
    let focus = gtk::EventControllerFocus::new();
    let u = ui.clone();
    focus.connect_leave(move |_| u.cursor_moved(None));
    ui.notes.add_controller(focus);
    let u = ui.clone();
    crate::markdown::attach(&ui.notes, move |line| u.toggle_box(line));
    // A click on the time beside an item opens the transcript where it came up.
    let click = gtk::GestureClick::new();
    let u = ui.clone();
    click.connect_released(move |_, presses, x, y| {
        if presses != 1 { return }
        let (bx, by) = u.notes.window_to_buffer_coords(gtk::TextWindowType::Widget, x as i32, y as i32);
        let Some(at) = u.notes.iter_at_location(bx, by) else { return };
        let on_moment = u.notes.buffer().tag_table().lookup("moment").is_some_and(|tag| at.has_tag(&tag));
        if on_moment { show_moment(&u, at.line() as usize) }
    });
    ui.notes.add_controller(click);
    // Tab in the title goes to the notes, like Enter: what is typed next must land there.
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let typed = ui.title.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Tab && typed.is_editing() { typed.stop_editing(true); glib::Propagation::Stop } else { glib::Propagation::Proceed }
    });
    ui.title.add_controller(keys);
    // One click on the title renames it: it looks like a heading, and a heading is not double-clicked.
    let click = gtk::GestureClick::new();
    let typed = ui.title.clone();
    click.connect_released(move |_, _, _, _| if !typed.is_editing() { typed.start_editing() });
    ui.title.add_controller(click);
    // What was selected in the title when the window was left with the title half typed.
    let left: Rc<Cell<Option<(i32, i32)>>> = Rc::default();
    let (u, leaving) = (ui.clone(), left.clone());
    ui.title.connect_editing_notify(move |t| {
        if !t.is_editing() && u.stack.visible_child_name().as_deref() == Some("meeting") && u.phase() != Phase::Idle {
            if !u.win.is_active() { leaving.set(Some(t.selection_bounds().unwrap_or((t.position(), t.position())))) }
            let text = t.text().to_string();
            u.with(|s| s.set_title(&text));
            crate::pages::fill_sidebar(&u);
            u.notes.grab_focus();
        }
    });
    // Whoever went to look the meeting's name up, in an invitation for instance, comes back to the
    // title, with the cursor where it was.  Once Elg listens it is the notes that wait for them.
    let u = ui.clone();
    ui.win.connect_is_active_notify(move |w| {
        if !w.is_active() { return }
        let Some((from, to)) = left.take() else { return };
        if u.phase() != Phase::Ready || u.stack.visible_child_name().as_deref() != Some("meeting") { return }
        u.title.start_editing();
        u.title.select_region(from, to);
    });
    let u = ui.clone();
    ui.sidebar.connect_row_activated(move |_, row| {
        let target = u.sidebar_paths.borrow().get(row.index() as usize).cloned();
        match target { Some(Some(p)) => u.open_saved(p), Some(None) => u.show_meeting(), None => show_all(&u) }
    });
    let u = ui.clone();
    all.connect_clicked(move |_| show_meetings(&u));
    let u = ui.clone();
    asked_open.connect_clicked(move |_| if let Some(p) = u.saved_note() { crate::questions::open(&u, &p) });
    let u = ui.clone();
    new_btn.connect_clicked(move |_| if let Some(p) = u.saved_note() { u.follow_up(&[p], crate::auto_start()) });
    let u = ui.clone();
    said.connect_clicked(move |_| {
        // The same button goes to the transcript and back to the notes.
        let Some(shown) = u.saved_path.borrow().clone() else { return };
        let note = u.saved_note().unwrap_or_else(|| shown.clone());
        u.open_saved(if shown == note { elg_core::meeting::transcript_path(&note) } else { note })
    });
    let u = ui.clone();
    ui.home_list.connect_row_activated(move |_, row| {
        let target = u.home_paths.borrow().get(row.index() as usize).cloned();
        match target { Some(Some(p)) => u.open_saved(p), Some(None) => u.show_meeting(), None => show_all(&u) }
    });
    let u = ui.clone();
    back.connect_clicked(move |_| u.show_meeting());
    let u = ui.clone();
    ui.summary_more.connect_clicked(move |_| show_summary(&u));
    let u = ui.clone();
    copy.connect_clicked(move |_| { crate::copy::piece(&u.win.clipboard(), &summary_markdown(&u)); u.toast(&t("Summary copied")) });
    let esc = gtk::EventControllerKey::new();
    let u = ui.clone();
    esc.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape && u.stack.visible_child_name().as_deref() == Some("summary") { u.show_meeting(); return glib::Propagation::Stop }
        glib::Propagation::Proceed
    });
    ui.win.add_controller(esc);

    // A click on the time beside an item of a saved meeting opens its transcript at that line.
    let cite = gtk::GestureClick::new();
    cite.set_propagation_phase(gtk::PropagationPhase::Capture);
    let u = ui.clone();
    let single = Rc::new(Cell::new(false));
    let once = single.clone();
    cite.connect_pressed(move |gesture, presses, x, y| {
        once.set(presses == 1);
        if presses != 1 { return }
        let Some((line, at)) = line_under(&u.saved_text, x, y) else { return };
        if let Some(name) = person_under(&u, x, y) {
            gesture.set_state(gtk::EventSequenceState::Claimed);
            return show_person(&u, Some(name));
        }
        let Some(id) = crate::markdown::cited_at(&line, at) else { return };
        let Some(note) = u.saved_note() else { return };
        // The click is this, and not a place to put the cursor.
        gesture.set_state(gtk::EventSequenceState::Claimed);
        u.open_saved(elg_core::meeting::transcript_path(&note));
        let u = u.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(150), move || crate::markdown::show_cited(&u.saved_text, &id));
    });
    ui.saved_text.add_controller(cite);
    // A click shows the Markdown of its line, which moves the words under the pointer, and the
    // text takes that for a drag across a letter or two.  A click that did not move places the
    // cursor where it was made, and selects nothing.
    let clicks = gtk::EventControllerLegacy::new();
    clicks.set_propagation_phase(gtk::PropagationPhase::Capture);
    let (u, pressed) = (ui.clone(), Cell::new(None));
    clicks.connect_event(move |_, event| {
        match (event.event_type(), event.position()) {
            (gtk::gdk::EventType::ButtonPress, at) => pressed.set(at.filter(|_| !event.modifier_state().contains(gtk::gdk::ModifierType::SHIFT_MASK))),
            (gtk::gdk::EventType::ButtonRelease, Some((x, y))) => if let Some((px, py)) = pressed.take() {
                let near = f64::from(u.saved_text.settings().gtk_dnd_drag_threshold());
                if single.get() && (x - px).abs() < near && (y - py).abs() < near {
                    let b = u.saved_text.buffer();
                    glib::idle_add_local_once(move || if b.has_selection() { b.place_cursor(&b.iter_at_mark(&b.selection_bound())) });
                }
            },
            _ => {}
        }
        glib::Propagation::Proceed
    });
    ui.saved_text.add_controller(clicks);
    // Somebody's name in the note is the way to their other meetings, and says so.
    let over = gtk::EventControllerMotion::new();
    let u = ui.clone();
    over.connect_motion(move |_, x, y| {
        let link = line_under(&u.saved_text, x, y).is_some_and(|(line, at)| crate::markdown::cited_at(&line, at).is_some()) || person_under(&u, x, y).is_some();
        if u.over_link.replace(link) != link { u.saved_text.set_cursor_from_name(Some(if link { "pointer" } else { "text" })) }
    });
    ui.saved_text.add_controller(over);
    ui.saved_text.set_has_tooltip(true);
    let u = ui.clone();
    ui.saved_text.connect_query_tooltip(move |_, x, y, keyboard, tip| {
        let Some(name) = (!keyboard).then(|| person_under(&u, x as f64, y as f64)).flatten() else { return false };
        tip.set_text(Some(&fill("Other meetings with {name}", &[("name", &name)])));
        true
    });

    // Back from another program: what it changed in the note on the page is shown.
    let u = ui.clone();
    ui.win.connect_is_active_notify(move |w| if w.is_active() { u.refresh_saved() });

    // Saved meeting: every edit is written straight back to the file.
    let u = ui.clone();
    ui.saved_text.buffer().connect_changed(move |_| if !u.loading.get() {
        if u.saved_text.is_focus() { u.saved_text.remove_css_class("unplaced") }
        u.save_saved()
    });
    // A note opens with its cursor not drawn.  It is drawn from when it is put somewhere: by a click
    // or a key that moves it, or, above, by typing.
    let u = ui.clone();
    ui.saved_text.buffer().connect_mark_set(move |b, _, mark| if !u.loading.get() && *mark == b.get_insert() { u.saved_text.remove_css_class("unplaced") });
    let u = ui.clone();
    crate::markdown::attach(&ui.saved_text, move |line| {
        // Written once, when the line is whole again.
        u.loading.set(true);
        crate::markdown::toggle(&u.saved_text.buffer(), line);
        u.loading.set(false);
        u.save_saved();
    });
    let u = ui.clone();
    open.connect_clicked(move |_| if let Some(p) = u.saved_path.borrow().as_ref() { lookup::open_note(&u, p) });
    let u = ui.clone();
    export.connect_clicked(move |_| {
        let Some(p) = u.saved_path.borrow().clone() else { return };
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("meeting.md").to_string();
        let u2 = u.clone();
        gtk::FileDialog::builder().title(t("Save a copy…")).initial_name(name).build().save(Some(&u.win), gtk::gio::Cancellable::NONE, move |res| {
            if let Some(to) = res.ok().and_then(|f| f.path()) {
                match std::fs::copy(&p, &to) { Ok(_) => u2.toast(&t("Copy saved")), Err(e) => u2.toast(&fill("The copy wasn't saved. ({e})", &[("e", &e)])) }
            }
        });
    });
    let u = ui.clone();
    rename.connect_clicked(move |_| rename_speaker(&u));
    let u = ui.clone();
    word.connect_clicked(move |_| put_word_right(&u));
    ui
}

/// How many meetings each list shows until the user asks for all: a row
/// costs memory, and a vault of years has thousands of meetings.
const SHOWN_FIRST: usize = 150;
thread_local! {
    /// The user asked to see every meeting, not only the latest.
    static ALL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What a list's last row says when it does not show every meeting.
fn older(hidden: usize) -> String {
    if hidden == 1 { t("Show 1 older meeting") } else { fill("Show {n} older meetings", &[("n", &hidden)]) }
}

/// A list's last row, when it does not show every meeting: activating it shows them all.
fn show_all_row(hidden: usize) -> gtk::Label {
    gtk::Label::builder().label(older(hidden)).xalign(0.0).margin_top(8).margin_bottom(8).css_classes(["accent"]).build()
}

/// Activating the row after the last meeting, which is the one that shows them all.
/// Both lists stay scrolled where they were: the user goes on reading down.
fn show_all(ui: &Rc<Ui>) {
    let scrolled = [ui.home_list.upcast_ref::<gtk::Widget>(), ui.sidebar.upcast_ref()].map(|list| {
        list.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>().map(|s| { let a = s.vadjustment(); (a.value(), a) })
    });
    ALL.set(true);
    ui.refresh();
    glib::idle_add_local_once(move || for (value, adjustment) in scrolled.into_iter().flatten() { adjustment.set_value(value) });
}

/// A row of a list, and what a screen reader says of it: the texts in it, but for the empty ones.
fn said_row(child: &gtk::Box, said: &[&str]) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::builder().child(child).build();
    let said: Vec<&str> = said.iter().copied().filter(|s| !s.is_empty()).collect();
    row.update_property(&[gtk::accessible::Property::Label(&said.join(", "))]);
    row
}

pub fn fill_sidebar(ui: &Rc<Ui>) {
    thread_local! { static LISTED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }
    let mut paths = vec![];
    let person = ui.home_person.borrow().clone();
    let mut home_paths = vec![];
    let side_row = |title: &str, sub: &str| {
        let b = gtk::Box::new(gtk::Orientation::Vertical, 2);
        b.set_margin_top(6); b.set_margin_bottom(6);
        b.append(&gtk::Label::builder().label(title).xalign(0.0).ellipsize(pango::EllipsizeMode::End).build());
        b.append(&gtk::Label::builder().label(sub).xalign(0.0).css_classes(["caption", "dim-label"]).build());
        ui.sidebar.append(&said_row(&b, &[title, sub]));
    };
    let home_row = |title: &str, people: &str, sub: &str, path: Option<&PathBuf>| {
        let h = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        h.append(&gtk::Label::builder().label(title).xalign(0.0).ellipsize(pango::EllipsizeMode::End).css_classes(["meeting-name"]).build());
        h.append(&gtk::Label::builder().label(people).xalign(0.0).hexpand(true).ellipsize(pango::EllipsizeMode::End).css_classes(["dim-label"]).build());
        // Tick earlier meetings for the next one to follow.
        if let Some(path) = path {
            let on = ui.home_picked.borrow().contains(path);
            let tip = t("Follow this up in your next meeting");
            let t = gtk::ToggleButton::builder().icon_name(if on { "object-select-symbolic" } else { "list-add-symbolic" }).active(on).css_classes(["flat", "person", "follow"]).valign(gtk::Align::Center).tooltip_text(&tip).build();
            say(&t, &tip);
            if on { t.add_css_class("talking") }
            let (u, path) = (ui.clone(), path.clone());
            t.connect_clicked(move |_| {
                { let mut picked = u.home_picked.borrow_mut(); if on { picked.retain(|p| p != &path) } else { picked.push(path.clone()) } }
                u.refresh();
            });
            h.append(&t);
        }
        // Not in figures of one width: in this face they come with hyphens as wide as a figure, and a date falls apart.
        h.append(&gtk::Label::builder().label(sub).css_classes(["caption", "dim-label"]).build());
        ui.home_list.append(&said_row(&h, &[title, people, sub]));
    };
    let data = glib::user_data_dir().join("elg");
    ui.home_text.set_visible(ui.store.borrow().is_none());
    // What is on now.  A call that has started comes first; then the calendar.
    let now = elg_core::calendar::now();
    let (caller, events) = (ui.caller.borrow().clone().filter(|c| ui.not_now.borrow().as_ref() != Some(c)), ui.today.borrow());
    let people = |e: &elg_core::calendar::Event| if e.people.is_empty() { String::new() } else { format!(" · {}", e.people.join(", ")) };
    let on = elg_core::calendar::current(&events, now);
    let (text, can_start) = match (&caller, on, elg_core::calendar::next(&events, now)) {
        (Some(app), Some(e), _) => (fill("{app} is using the microphone. Take notes for {meeting}?", &[("app", app), ("meeting", &e.title)]), true),
        (Some(app), None, _) => (fill("{app} is using the microphone. Take notes of this call?", &[("app", app)]), true),
        (None, Some(e), _) => (fill("Now: {meeting}", &[("meeting", &format!("{} · {}{}", e.title, elg_core::calendar::times(e), people(e)))]), true),
        (None, None, Some(e)) => (fill("Next: {meeting}", &[("meeting", &format!("{} · {}{}", e.title, elg_core::calendar::times(e), people(e)))]), false),
        _ => (String::new(), false),
    };
    ui.offer.set_visible(!text.is_empty() && ui.phase() == Phase::Idle && ui.store.borrow().is_some());
    ui.offer_text.set_text(&text);
    while let Some(old) = ui.home_open.first_child() { ui.home_open.remove(&old) }
    let unanswered = crate::questions::unanswered(ui);
    if !unanswered.is_empty() { ui.home_open.append(&part(&t("Questions without an answer"))) }
    for entry in unanswered.iter().take(3) {
        let label = gtk::Label::builder().label(&entry.questions[0]).xalign(0.0).ellipsize(pango::EllipsizeMode::End).build();
        let b = gtk::Button::builder().child(&label).css_classes(["flat", "from", "todo", "reading"]).build();
        let (u, path) = (ui.clone(), entry.path.clone());
        b.connect_clicked(move |_| lookup::open_note(&u, &path));
        ui.home_open.append(&b);
    }
    if unanswered.len() > 3 { ui.home_open.append(&gtk::Label::builder().label(fill("and {n} more", &[("n", &(unanswered.len() - 3))])).xalign(0.0).css_classes(["caption", "dim-label"]).build()) }
    fill_todo(ui);
    ui.offer_start.set_visible(can_start);
    ui.offer_no.set_visible(caller.is_some());
    // Offer the models when the app has its engine but not the models, or not this release's checklist model.
    let downloading = ui.models_job.borrow().running();
    let models = data.join("models");
    let missing = elg_core::engine::fetch_models(&models).and_then(|_| elg_core::admin::to_fetch(&data, crate::given_engine().is_some()));
    ui.models_btn.set_visible(missing.is_some() || downloading);
    ui.vault_btn.set_visible(ui.store.borrow().is_none());
    ui.models_btn.set_sensitive(!downloading);
    if let (false, Some(what)) = (downloading, missing) { ui.models_btn.set_label(&what) }

    let guard = ui.store.borrow();
    let Some(store) = guard.as_ref() else { ui.sidebar.remove_all(); ui.home_list.remove_all(); LISTED.set(0); return };
    let n = ui.home_picked.borrow().len();
    rename_button(&ui.home_start, &match n { 0 => t("New meeting"), 1 => t("Follow up 1 meeting"), n => fill("Follow up {n} meetings", &[("n", &n)]) });
    let open = match store.meeting.phase { Phase::Ready => Some(t("Not started yet")), Phase::Recording => Some(t("Listening now")), Phase::Stopped => Some(t("Stopped, not saved yet")), Phase::Idle => None };
    // The lists are built again only when what they show has changed: this runs every second
    // of a meeting, and a few thousand rows built each time leave the window no time for anything else.
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (&person, &*ui.home_picked.borrow(), open.as_deref().map(|state| (&store.meeting.title, state)), ALL.get()).hash(&mut h);
    // While recording this runs every second, and a vault of years has thousands of
    // meetings to look at: then they are looked at again only every ten seconds,
    // unless what the lists show of this meeting changed.
    let asked = h.clone().finish();
    thread_local! { static LOOKED: Cell<Option<(u64, std::time::Instant)>> = const { Cell::new(None) }; }
    let recent = LOOKED.get().is_some_and(|(was, at)| was == asked && at.elapsed() < std::time::Duration::from_secs(10));
    if recent && ui.phase() == Phase::Recording { return }
    LOOKED.set(Some((asked, std::time::Instant::now())));
    let today = now.date_naive();
    let day = |date: &str| elg_core::calendar::day_said(date, today);
    today.hash(&mut h);
    let library = store.library();
    ui.home_earlier.set_visible(!library.is_empty());
    if n > 0 { ui.home_list.add_css_class("picking") } else { ui.home_list.remove_css_class("picking") }
    for m in &library { (&m.path, &m.people).hash(&mut h) }
    let shown = h.finish() | 1;
    if LISTED.replace(shown) == shown { return }
    ui.sidebar.remove_all();
    ui.home_list.remove_all();
    // An empty list says so.  (Set after `remove_all`, which takes it away too.)
    ui.home_list.set_placeholder(Some(&gtk::Label::builder().label(t("No meetings yet.")).xalign(0.0).valign(gtk::Align::Start).margin_top(8).margin_start(8).css_classes(["dim-label"]).build()));
    if let Some(state) = open.as_deref() {
        side_row(&store.meeting.title, state); paths.push(None);
        if person.is_none() { home_row(&store.meeting.title, "", state, None); home_paths.push(None) }
    }
    let (mut side_hidden, mut home_hidden) = (0, 0);
    for m in library {
        if ALL.get() || paths.len() < SHOWN_FIRST { side_row(&m.title, &day(&m.date)); paths.push(Some(m.path.clone())) } else { side_hidden += 1 }
        if person.as_ref().is_none_or(|p| m.people.contains(p)) {
            if ALL.get() || home_paths.len() < SHOWN_FIRST { home_row(&m.title, &m.people.join(", "), &day(&m.date), Some(&m.path)); home_paths.push(Some(m.path)) } else { home_hidden += 1 }
        }
    }
    if side_hidden > 0 { ui.sidebar.append(&show_all_row(side_hidden)) }
    if home_hidden > 0 { ui.home_list.append(&show_all_row(home_hidden)) }
    // Everyone met so far: click a person to see only their meetings.
    while let Some(c) = ui.home_people.first_child() { ui.home_people.remove(&c) }
    for (name, _) in store.everyone() {
        let b = gtk::Button::builder().label(&name).css_classes(["flat", "person"]).build();
        let lit = person.as_ref() == Some(&name);
        if lit { b.add_css_class("talking") }
        let u = ui.clone();
        b.connect_clicked(move |_| show_person(&u, if lit { None } else { Some(name.clone()) }));
        ui.home_people.append(&b);
    }
    drop(guard);
    *ui.sidebar_paths.borrow_mut() = paths;
    *ui.home_paths.borrow_mut() = home_paths;
}

/// The line of a page at this place, and the byte in it.
fn line_under(view: &gtk::TextView, x: f64, y: f64) -> Option<(String, usize)> {
    let (x, y) = view.window_to_buffer_coords(gtk::TextWindowType::Widget, x as i32, y as i32);
    let at = view.iter_at_location(x, y)?;
    let from = view.buffer().iter_at_line(at.line())?;
    let mut to = at;
    if !to.ends_line() { to.forward_to_line_end(); }
    Some((view.buffer().text(&from, &to, true).to_string(), at.line_index() as usize))
}

/// Whose name this is, when it is a link to somebody who was in the saved meeting.
fn person_under(ui: &Ui, x: f64, y: f64) -> Option<String> {
    let (line, at) = line_under(&ui.saved_text, x, y)?;
    let name = crate::markdown::linked_at(&line, at)?;
    let b = ui.saved_text.buffer();
    elg_core::meeting::people_in(&b.text(&b.start_iter(), &b.end_iter(), true)).contains(&name).then_some(name)
}

/// Whose meetings are listed when All meetings is asked for on `page`: the person chosen at
/// home is still chosen on the way back from a meeting, and asked for at home it is everyone.
fn back_to(page: &str, chosen: Option<String>) -> Option<String> { chosen.filter(|_| page != "home") }

/// All meetings: the list, as it was left.
pub fn show_meetings(ui: &Rc<Ui>) {
    let person = back_to(&ui.stack.visible_child_name().unwrap_or_default(), ui.home_person.borrow().clone());
    show_person(ui, person);
}

/// Show the meetings list, for one person or (None) everyone.
pub fn show_person(ui: &Rc<Ui>, person: Option<String>) {
    // The names stay under the pointer when one is picked: the list above them keeps its height while it holds less.
    let held = if person.is_some() && ui.home_todo.is_visible() { ui.home_todo.height().max(ui.home_todo.height_request()) } else { -1 };
    ui.home_todo.set_height_request(held);
    *ui.home_person.borrow_mut() = person;
    ui.stack.set_visible_child_name(ui.first_page());
    ui.refresh();
}


/// How many things to do are listed until the user asks for all.
const TODO_FIRST: usize = 4;

/// How long a finished item stays, to be taken back, before its row folds away.
const DONE_STAYS: std::time::Duration = std::time::Duration::from_secs(4);
thread_local! {
    /// The list as it is on the screen, and whether all of it is.
    static TODO: RefCell<(Vec<elg_core::todo::ToDo>, bool)> = const { RefCell::new((vec![], false)) };
    /// Whether the user asked for all, and the finished items that have been folded away.
    static TODO_ALL: Cell<bool> = const { Cell::new(false) };
    static FOLDED: RefCell<Vec<String>> = const { RefCell::new(vec![]) };
}

/// What stands under the things to do that are listed.
#[derive(Debug, PartialEq)]
enum Fold { Nothing, More(usize), Fewer }

/// How many of `n` things to do are listed, and what is offered under them.
fn listed(n: usize, all: bool) -> (usize, Fold) {
    // One more is shown rather than hidden behind a button of its own size.
    if n <= TODO_FIRST + 1 { (n, Fold::Nothing) } else if all { (n, Fold::Fewer) } else { (TODO_FIRST, Fold::More(n - TODO_FIRST)) }
}

fn todo_now(ui: &Ui) -> Vec<elg_core::todo::ToDo> {
    let person = ui.home_person.borrow().clone();
    ui.store.borrow().as_ref().filter(|s| s.meeting.phase == Phase::Idle).map(|s| s.todo(elg_core::calendar::now().date_naive())).unwrap_or_default().into_iter()
        .filter(|t| person.as_ref().is_none_or(|p| *p == t.who)).collect()
}

/// What is still to do, on the home screen: yours first, or one person's when the list is theirs.
/// Made again only when it changed, so that a click under way is never lost.
fn fill_todo(ui: &Rc<Ui>) {
    let list = todo_now(ui);
    if TODO.with_borrow(|(was, all)| *was == list && *all == TODO_ALL.get()) { return }
    make_todo(ui, list);
}

fn make_todo(ui: &Rc<Ui>, list: Vec<elg_core::todo::ToDo>) {
    while let Some(old) = ui.home_todo.first_child() { ui.home_todo.remove(&old) }
    ui.home_todo.set_visible(!list.is_empty() || ui.home_todo.height_request() > 0);
    ui.home_todo.append(&part(&t("Still to do")));
    // One that was taken back, or is gone from the notes, is not folded any more.
    FOLDED.with_borrow_mut(|folded| folded.retain(|key| list.iter().any(|t| t.done && t.key == *key)));
    let (folded, shown): (Vec<_>, Vec<_>) = list.iter().partition(|t| FOLDED.with_borrow(|f| f.contains(&t.key)));
    let (first, fold) = listed(shown.len(), TODO_ALL.get());
    for item in shown.iter().take(first) { ui.home_todo.append(&todo_row(ui, item)) }
    if shown.is_empty() { ui.home_todo.append(&gtk::Label::builder().label(t("Nothing left. Well done.")).xalign(0.0).css_classes(["reading", "dim-label"]).build()) }
    let foot = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let quiet = |label: String| gtk::Button::builder().label(label).css_classes(["flat", "caption", "foot", "dim-label"]).build();
    // The whole list, or the first of it again.
    let label = match fold { Fold::More(n) => Some(fill("Show {n} more", &[("n", &n)])), Fold::Fewer => Some(t("Show fewer")), Fold::Nothing => None };
    if let Some(label) = label {
        let turn = quiet(label);
        let (u, all) = (ui.clone(), fold != Fold::Fewer);
        turn.connect_clicked(move |_| { TODO_ALL.set(all); let u = u.clone(); glib::idle_add_local_once(move || fill_todo(&u)); });
        foot.append(&turn);
    }
    if !folded.is_empty() {
        let back = quiet(fill("{n} done", &[("n", &folded.len())]));
        let u = ui.clone();
        back.connect_clicked(move |_| { FOLDED.take(); let u = u.clone(); glib::idle_add_local_once(move || { let list = todo_now(&u); make_todo(&u, list) }); });
        foot.append(&back);
    }
    if foot.first_child().is_some() { ui.home_todo.append(&foot) }
    TODO.set((list, TODO_ALL.get()));
}

fn todo_row(ui: &Rc<Ui>, item: &elg_core::todo::ToDo) -> gtk::Revealer {
    let today = elg_core::calendar::now().date_naive();
    let words = if item.who.is_empty() { item.what.clone() } else { format!("{}: {}", elg_core::meeting::label(&item.who), item.what) };
    let text = gtk::Label::builder().label(&words).xalign(0.0).hexpand(true).wrap(true).build();
    if item.done { crate::motion::strike(&text) }
    let tick = gtk::CheckButton::builder().child(&text).active(item.done).hexpand(true).build();
    // The box and where it comes from stand on the first line of the words, however many there are.
    if let Some(check) = tick.first_child() { check.set_valign(gtk::Align::Start) }
    let from = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    let day = elg_core::calendar::day_in_line(&item.date, today, &elg_core::words::language());
    from.append(&gtk::Label::builder().label(item.beside()).ellipsize(pango::EllipsizeMode::End).css_classes(["caption", "dim-label"]).build());
    from.append(&gtk::Label::builder().label(format!(" · {day}")).css_classes(["caption", "dim-label"]).build());
    let open = gtk::Button::builder().child(&from).valign(gtk::Align::Start).css_classes(["flat", "from"]).build();
    say(&open, &format!("{} · {day}", item.title));
    let (u, path) = (ui.clone(), item.path.clone());
    open.connect_clicked(move |_| u.open_saved(path.clone()));
    let row = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).css_classes(["todo", "reading"]).build();
    row.append(&tick); row.append(&open);
    let fold = gtk::Revealer::builder().child(&row).css_classes(["folds"]).reveal_child(true).transition_type(gtk::RevealerTransitionType::SlideDown).transition_duration(crate::motion::CHANGE.as_millis() as u32).build();
    // A few seconds to change one's mind; then the row folds away.
    let (u, key, folds, ticks) = (ui.clone(), item.key.clone(), fold.downgrade(), tick.downgrade());
    let fold_later = move || {
        let (u, key, folds, ticks) = (u.clone(), key.clone(), folds.clone(), ticks.clone());
        glib::timeout_add_local_once(DONE_STAYS, move || {
            let (Some(row), Some(tick)) = (folds.upgrade(), ticks.upgrade()) else { return };
            if !tick.is_active() || !row.reveals_child() { return }
            row.set_reveal_child(false);
            glib::timeout_add_local_once(crate::motion::CHANGE, move || {
                FOLDED.with_borrow_mut(|folded| if !folded.contains(&key) { folded.push(key) });
                let list = todo_now(&u);
                make_todo(&u, list);
            });
        });
    };
    // Ticked already when the list was made again, because another row folded away.
    if item.done { fold_later() }
    let (u, key) = (ui.clone(), item.key.clone());
    tick.connect_toggled(move |tick| {
        if u.with(|s| s.tick(&key, today)).is_none() { return }
        let done = tick.is_active();
        // This row shows it already: the list is not made again under the click.
        TODO.set((todo_now(&u), TODO_ALL.get()));
        if !done { return crate::motion::unstrike(&text) }
        crate::motion::tick(tick);
        crate::motion::strike(&text);
        fold_later();
    });
    fold
}

/// What opens where Elg asks who a voice is, on a saved meeting and while one runs: what the voice
/// said, the names it may have, each a chip, and a field for another name.  `named` is given the
/// name that is clicked or typed.
fn who_asks(said: Option<&str>, names: &[String], named: Rc<dyn Fn(&str)>) -> gtk::Box {
    let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).margin_top(6).margin_bottom(6).margin_start(6).margin_end(6).width_request(260).build();
    if let Some(said) = said { body.append(&gtk::Label::builder().label(fill("“{words}”", &[("words", &said)])).wrap(true).max_width_chars(34).xalign(0.0).css_classes(["saying", "dim-label"]).build()) }
    let choices = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).max_children_per_line(4).column_spacing(6).row_spacing(6).css_classes(["first-row"]).build();
    for name in names {
        let b = gtk::Button::builder().label(name).css_classes(["flat", "person"]).build();
        let (named, name) = (named.clone(), name.clone());
        b.connect_clicked(move |_| named(&name));
        // The keyboard goes to the name, not to the place it stands in: Enter there would do nothing.
        choices.append(&gtk::FlowBoxChild::builder().child(&b).focusable(false).build());
    }
    if !names.is_empty() { body.append(&choices) }
    let entry = gtk::Entry::builder().placeholder_text(t("Their name")).css_classes(["paper"]).build();
    entry.connect_activate(move |e| named(&e.text()));
    body.append(&entry);
    // The field has the keyboard once this is up.
    body.connect_map(move |_| { let entry = entry.clone(); glib::idle_add_local_once(move || { entry.grab_focus(); }); });
    body
}

/// The voices in a saved meeting that nobody has named, each a question with an easy answer (spec promise 13b).
pub fn fill_unnamed(ui: &Rc<Ui>, note: &std::path::Path) {
    while let Some(c) = ui.saved_people.first_child() { ui.saved_people.remove(&c) }
    ui.saved_people.set_visible(false);
    let note = note.to_path_buf();
    // Notes on their way were asked for with the old labels, and would bring them back.
    if ui.writing.borrow().as_ref().is_some_and(|job| job.path == note) { return }
    for voice in elg_core::meeting::unnamed(&elg_core::meeting::whole(&note).unwrap_or_default()) {
        let pop = gtk::Popover::new();
        let named = {
            let (u, note, label, pop) = (ui.clone(), note.clone(), voice.label.clone(), pop.clone());
            Rc::new(move |name: &str| {
                let name = name.trim().to_string();
                if name.is_empty() { return }
                pop.popdown();
                let joining = elg_core::meeting::whole(&note).ok().and_then(|whole| elg_core::meeting::joining(&whole, &label, &name));
                let joined = joining.is_some();
                let go = {
                    let (u, note, label, name) = (u.clone(), note.clone(), label.clone(), name.clone());
                    move || {
                        let done = u.store.borrow().as_ref().map(|s| s.rename_saved_speaker(&note, &label, &name));
                        let shown = u.saved_path.borrow().clone();
                        match done {
                            Some(Ok(_)) => { u.toast(&elg_core::meeting::renamed(&label, &name, joined)); u.reindex(); if let Some(path) = shown { u.open_saved(path) } }
                            Some(Err(e)) => u.toast(&e.to_string()),
                            None => {}
                        }
                    }
                };
                match joining { Some(question) => ask_to_join(&u, &question, go), None => go() }
            })
        };
        let names = ui.store.borrow().as_ref().map(|s| s.names_for(&note)).unwrap_or_default();
        pop.set_child(Some(&who_asks(Some(&voice.said), &names, named)));
        let ask = gtk::MenuButton::builder().label(fill("Who is {label}?", &[("label", &elg_core::meeting::label(&voice.label))])).popover(&pop).css_classes(["flat", "person", "who-is"]).build();
        ui.saved_people.append(&ask);
        ui.saved_people.set_visible(true);
    }
}

/// The summary is a view of the transcript: what was said up to the moment
/// of asking, minus small talk.  Dropped lines stay visible, struck through.
pub fn show_summary(ui: &Rc<Ui>) {
    if ui.phase() == Phase::Idle { ui.toast(&t("Start a meeting first")); return }
    ui.flush_notes();
    let guard = ui.store.borrow();
    let m = &guard.as_ref().unwrap().meeting;
    let upto = m.segments.len();
    ui.summary_upto.set(upto);
    let b = &ui.summary_box;
    while let Some(c) = b.first_child() { b.remove(&c) }
    let until = m.segments.get(upto.wrapping_sub(1)).map_or(0.0, |s| s.at);
    let lines = m.summary(upto);
    let points = elg_core::summarize::key_points_upto(m, upto);
    let empty = lines.is_empty() && points.is_empty();
    let intro = if upto == 0 { t("Nothing has been said yet.") }
        else if empty { fill("No decisions, action items, or questions up to {time}.", &[("time", &clock(until))]) }
        else { fill("What was said up to {time}.", &[("time", &clock(until))]) };
    b.append(&gtk::Label::builder().label(intro).xalign(0.0).wrap(true).css_classes(["dim-label"]).build());
    for (kind, name) in [(Kind::Other, t("Key points")), (Kind::Decision, t("Decisions")), (Kind::Action, t("Action items")), (Kind::Question, t("Open questions"))] {
        let mine: Vec<usize> = if kind == Kind::Other { points.clone() } else { lines.iter().copied().filter(|&i| m.segments[i].kind == kind).collect() };
        if mine.is_empty() { continue }
        let h = gtk::Label::builder().label(name).xalign(0.0).css_classes(["section"]).margin_top(18).build();
        b.append(&h);
        for i in mine {
            let s = &m.segments[i];
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 14);
            let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
            words.set_hexpand(true);
            let text = gtk::Label::builder().xalign(0.0).wrap(true).build();
            words.append(&text);
            words.append(&by_line(&s.speaker, Some(s.at)));
            row.append(&words);
            let btn = gtk::Button::builder().valign(gtk::Align::Center).css_classes(["flat", "circular", "quiet"]).build();
            show_kept(&text, &btn, &s.text, s.keep);
            let u = ui.clone();
            // The line changes where it stands, so that its button keeps the keyboard.
            btn.connect_clicked(move |btn| {
                u.with(|st| st.toggle_keep(i));
                if let Some(s) = u.store.borrow().as_ref().and_then(|st| st.meeting.segments.get(i)) { show_kept(&text, btn, &s.text, s.keep) }
            });
            row.append(&btn);
            row.set_margin_top(6);
            b.append(&row);
        }
    }
    ui.summary_copy.set_visible(!empty);
    ui.summary_more.set_label(&fill("Add what was said since {time}", &[("time", &clock(until))]));
    ui.summary_more.set_visible(m.segments.len() > upto);
    drop(guard);
    ui.stack.set_visible_child_name("summary");
    ui.refresh();
}

/// A line of the summary and its button: struck through once it is left out, with the way back beside it.
fn show_kept(text: &gtk::Label, button: &gtk::Button, said: &str, keep: bool) {
    let (sign, tip) = if keep { ("\u{00d7}".to_string(), t("Leave this line out of the saved note")) } else { (t("Undo"), t("Put this line back")) };
    if keep { text.set_text(said) } else { text.set_markup(&format!("<s>{}</s>", glib::markup_escape_text(said))) }
    text.set_css_classes(if keep { &[] } else { &["dim-label"] });
    button.set_label(&sign);
    button.set_tooltip_text(Some(&tip));
}

fn summary_markdown(ui: &Rc<Ui>) -> String {
    let guard = ui.store.borrow();
    let Some(store) = guard.as_ref() else { return String::new() };
    let m = &store.meeting;
    let mut out = String::new();
    for (kind, name) in [(Kind::Decision, t("Decisions")), (Kind::Action, t("Action items")), (Kind::Question, t("Open questions"))] {
        let mine: Vec<_> = m.summary(ui.summary_upto.get()).into_iter().map(|i| &m.segments[i]).filter(|s| s.kind == kind && s.keep).collect();
        if mine.is_empty() { continue }
        out.push_str(&format!("## {name}\n\n"));
        for s in mine { out.push_str(&format!("- {} ({}, {})\n", s.text, elg_core::meeting::label(&s.speaker), clock(s.at))) }
        out.push('\n');
    }
    out
}

/// The people row: one button per person.  The one who is talking is lit;
/// clicking a name says "this is who is talking".  Right-click removes a name.
pub fn fill_people(ui: &Rc<Ui>) {
    let (people, speaking) = match ui.store.borrow().as_ref() { Some(s) => (s.meeting.people.clone(), s.speaking()), None => (vec![], None) };
    let key = format!("{people:?}{speaking:?}");
    if *ui.people_key.borrow() == key { return }
    *ui.people_key.borrow_mut() = key;
    while let Some(c) = ui.people.first_child() { ui.people.remove(&c) }
    let lit = speaking.as_ref().map(|s| s.0.clone()).unwrap_or_default();
    let now = speaking.as_ref().is_some_and(|s| s.1);
    for name in people.iter() {
        let b = gtk::Button::builder().label(name).css_classes(["flat", "person"]).build();
        b.set_tooltip_text(Some(&t("Click while they talk. Right-click to remove.")));
        if *name == lit { b.add_css_class(if now { "talking" } else { "last" }) }
        let (u, n) = (ui.clone(), name.clone());
        b.connect_clicked(move |_| name_speaking(&u, &n));
        let right = gtk::GestureClick::builder().button(3).build();
        let (u, n) = (ui.clone(), name.clone());
        right.connect_pressed(move |_, _, _, _| { u.with(|s| s.remove_person(&n)); u.refresh() });
        b.add_controller(right);
        ui.people.append(&b);
    }
    ui.people.set_visible(!people.is_empty());
    // A voice without a name: say so, next to the names it could be.
    let unknown = speaking.as_ref().is_some_and(|s| s.0.is_empty());
    // While a name is being given the question stays as it was asked, and is not taken away: the name goes to that voice.
    if !ui.voice_btn.is_active() { ui.people_text.set_visible_child_name(if now { "now" } else { "before" }) }
    ui.voice_btn.set_visible(unknown || ui.voice_btn.is_active());
    ui.add_label.set_text(&if people.is_empty() { t("+ Add people") } else { "+".to_string() });
    // The sign alone says what it is for on hover.
    if let Some(add) = ui.add_label.ancestor(gtk::MenuButton::static_type()) { add.set_tooltip_text((!people.is_empty()).then(|| t("Add people")).as_deref()); say(&add, &t("Add people")) }
}

/// Where a turn of the wheel takes a row of names that is cut, from `at`: 48 px along.  None where
/// the row is whole or at its end, and the page under it scrolls instead.
fn wheeled(at: f64, upper: f64, page: f64, down: f64) -> Option<f64> {
    let to = (at + down * 48.0).clamp(0.0, (upper - page).max(0.0));
    (to != at).then_some(to)
}

/// The wheel moves a row of names that is cut sideways: the people of a meeting, and the names on the home screen.
fn wheel_along(row: &gtk::ScrolledWindow) {
    let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    let along = row.hadjustment();
    wheel.connect_scroll(move |_, _, down| match wheeled(along.value(), along.upper(), along.page_size(), down) {
        Some(to) => { along.set_value(to); glib::Propagation::Stop }
        None => glib::Propagation::Proceed,
    });
    row.add_controller(wheel);
}

/// Who said it and when (once it is known), in the one form the app has for it: the name, then the time in grey.
fn by_line(speaker: &str, at: Option<f32>) -> gtk::Box {
    // Wide enough that "Speaker 2" and "1:59:24" don't read as "Speaker 21:59:24".
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 7);
    line.append(&gtk::Label::builder().label(elg_core::meeting::label(speaker)).css_classes(["caption", "who"]).build());
    if let Some(at) = at { line.append(&gtk::Label::builder().label(clock(at)).css_classes(["caption", "dim-label", "numeric"]).build()) }
    line
}

/// One turn in the transcript panel: who and when, and the words.
fn turn_row(speaker: &str, at: Option<f32>, words: &gtk::Label) -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Vertical, 2);
    line.append(&by_line(speaker, at));
    line.append(words);
    line
}

/// The transcript panel: who, when, what.  Only drawn while it is open.
///
/// Finished turns are in one box and what is being said right now in another
/// below it.  A new turn adds a line and words on their way redraw only their
/// own: an hour's meeting is hundreds of lines, not drawn again for each.
pub fn fill_transcript(ui: &Rc<Ui>) {
    if !ui.transcript_rev.reveals_child() { return }
    let guard = ui.store.borrow();
    let Some(store) = guard.as_ref() else { return };
    let (segs, saying) = (&store.meeting.segments, store.saying());
    let said_key: String = segs.iter().map(|s| format!("{}\u{1}{}\u{1}{}\u{2}", s.speaker, s.keep, s.at)).collect();
    let saying_key: String = saying.iter().map(|s| format!("{}\u{1}{}\u{2}", s.speaker, s.text)).collect();
    let key = format!("{said_key}\u{3}{saying_key}\u{3}");
    let was = ui.transcript_key.replace(key.clone());
    if was == key { return }
    let (was_said, was_saying) = was.split_once('\u{3}').map_or(("", ""), |(said, saying)| (said, saying.trim_end_matches('\u{3}')));
    let boxes = (ui.transcript.first_child().and_downcast::<gtk::Box>(), ui.transcript.last_child().and_downcast::<gtk::Box>());
    let (said, now, fresh) = match boxes {
        (Some(said), Some(now)) if said != now => (said, now, false),
        _ => {
            while let Some(c) = ui.transcript.first_child() { ui.transcript.remove(&c) }
            let (said, now) = (gtk::Box::new(gtk::Orientation::Vertical, 14), gtk::Box::new(gtk::Orientation::Vertical, 14));
            ui.transcript.append(&said); ui.transcript.append(&now);
            (said, now, true)
        }
    };
    // Before the first turn is finished the box holds at most a line that says so.
    if fresh || segs.is_empty() || was_said != said_key {
        // Only the lines that changed are made again, each in its place.  Taking them all
        // away emptied the panel for a moment, which read as being at its end, and somebody
        // reading further up was taken back down whenever a speaker was named.
        let (old, new): (Vec<&str>, Vec<&str>) = (was_said.split_terminator('\u{2}').collect(), said_key.split_terminator('\u{2}').collect());
        if fresh || old.is_empty() { while let Some(c) = said.first_child() { said.remove(&c) } }
        let rows: Vec<gtk::Widget> = said.observe_children().into_iter().flatten().filter_map(|c| c.downcast::<gtk::Widget>().ok()).collect();
        for row in rows.iter().skip(segs.len()) { said.remove(row) }
        if segs.is_empty() && saying.is_empty() && said.first_child().is_none() {
            said.append(&gtk::Label::builder().label(t("Nothing has been said yet.")).xalign(0.0).wrap(true).css_classes(["dim-label"]).build());
        }
        for (i, s) in segs.iter().enumerate() {
            if rows.get(i).is_some() && old.get(i) == new.get(i) { continue }
            let text = gtk::Label::builder().xalign(0.0).wrap(true).selectable(true).build();
            if s.keep { text.set_text(&s.text) } else { text.set_markup(&format!("<s>{}</s>", glib::markup_escape_text(&s.text))); text.add_css_class("dim-label") }
            let row = turn_row(&s.speaker, Some(s.at), &text);
            match rows.get(i) {
                Some(was) => { said.insert_child_after(&row, Some(was)); said.remove(was) }
                None => said.append(&row),
            }
        }
    }
    said.set_visible(said.first_child().is_some());
    if fresh || was_saying != saying_key {
        while let Some(c) = now.first_child() { now.remove(&c) }
        // Words on their way: not the transcript yet, and shown as such.
        for s in saying {
            let text = gtk::Label::builder().label(format!("{} …", s.text)).xalign(0.0).wrap(true).css_classes(["dim-label", "saying"]).build();
            now.append(&turn_row(&s.speaker, None, &text));
        }
    }
    now.set_visible(!saying.is_empty());
}

/// Open the transcript at the line the item on this line of the notes came up in.
fn show_moment(ui: &Rc<Ui>, line: usize) {
    let seg = ui.store.borrow().as_ref().and_then(|s| {
        let m = &s.meeting;
        let item = elg_core::checklist::items(&m.notes).into_iter().find(|i| i.line == line);
        item.and_then(|i| m.ticks.get(&i.words).copied()).or_else(|| elg_core::page::quoted(&m.notes, &m.segments).get(&line).copied())
    });
    let Some(seg) = seg else { return };
    if !ui.transcript_rev.reveals_child() { ui.transcript_rev.set_reveal_child(true); ui.watch() }
    fill_transcript(ui);
    let (ui, mut tries) = (ui.clone(), 0);
    // The panel slides open and lays out its lines first; then the line is brought into view and lit for a moment.
    glib::timeout_add_local(std::time::Duration::from_millis(120), move || {
        tries += 1;
        let said = ui.transcript.first_child().and_downcast::<gtk::Box>();
        let row = said.and_then(|b| b.observe_children().item(seg as u32)).and_downcast::<gtk::Widget>();
        let Some(row) = row else { return glib::ControlFlow::Break };
        let Some(spot) = row.compute_point(&ui.transcript, &gtk::graphene::Point::new(0.0, 0.0)) else { return glib::ControlFlow::Break };
        if row.height() == 0 && tries < 10 { return glib::ControlFlow::Continue }
        let a = ui.transcript_scroll.vadjustment();
        a.set_value((spot.y() as f64 - 40.0).clamp(a.lower(), (a.upper() - a.page_size()).max(a.lower())));
        row.add_css_class("cited");
        glib::timeout_add_local_once(std::time::Duration::from_millis(2200), move || row.remove_css_class("cited"));
        glib::ControlFlow::Break
    });
}

pub fn name_speaking(ui: &Rc<Ui>, name: &str) {
    if ui.with(|s| s.name_speaking(name)).is_some() { ui.refresh() }
}

/// Ask the `question` before two voices become one person, which cannot be undone.  `go` does it.
fn ask_to_join(ui: &Rc<Ui>, question: &str, go: impl Fn() + 'static) {
    let d = adw::AlertDialog::new(Some(question), Some(&t("This can't be undone.")));
    d.add_responses(&[("cancel", t("Cancel").as_str()), ("rename", t("Rename").as_str())]);
    // Enter, pressed twice after a name, joins nobody.
    d.set_default_response(Some("cancel"));
    d.set_close_response("cancel");
    d.connect_response(None, move |_, resp| if resp == "rename" { go() });
    d.present(Some(&ui.win));
}

/// Fix a speaker name everywhere in a saved meeting.
fn rename_speaker(ui: &Rc<Ui>) {
    let Some(path) = ui.saved_path.borrow().clone() else { return };
    let Some(note) = ui.saved_note() else { return };
    // Notes on their way were asked for with the old name, and would bring it back.
    if ui.writing.borrow().as_ref().is_some_and(|job| job.path == note) { ui.toast(&t(elg_core::heard::WAIT)); return }
    let whole = elg_core::meeting::whole(&note).unwrap_or_default();
    let names = elg_core::meeting::speakers_in(&whole);
    if names.is_empty() { return }
    // Each is shown in the user's language, and renamed by the label the transcript keeps.
    let shown: Vec<String> = names.iter().map(|name| elg_core::meeting::label(name)).collect();
    let who = gtk::DropDown::from_strings(&shown.iter().map(String::as_str).collect::<Vec<_>>());
    // The one most likely to want a name is the first who has none yet.
    if let Some(i) = names.iter().position(|n| elg_core::meeting::anonymous(n)) { who.set_selected(i as u32) }
    let entry = gtk::Entry::builder().placeholder_text(t("Their name")).activates_default(true).css_classes(["paper"]).build();
    // Something the chosen voice said, to know whose it is: as the question on the page shows it.
    let said = gtk::Label::builder().wrap(true).max_width_chars(34).xalign(0.0).css_classes(["saying", "dim-label"]).build();
    let show = {
        let (said, names, voices) = (said.clone(), names.clone(), elg_core::meeting::voices(&whole));
        move |who: &gtk::DropDown| {
            let words = names.get(who.selected() as usize).and_then(|name| voices.iter().find(|v| v.label == *name)).map(|v| fill("“{words}”", &[("words", &v.said)]));
            said.set_visible(words.is_some());
            said.set_label(&words.unwrap_or_default());
        }
    };
    show(&who);
    who.connect_selected_notify(show);
    // As wide as Correct a word, so that the two buttons stand side by side in Norwegian as well.
    let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).width_request(324).build();
    body.append(&who); body.append(&said); body.append(&entry);
    let d = adw::AlertDialog::new(Some(&t("Rename a speaker")), None);
    d.set_extra_child(Some(&body));
    d.add_responses(&[("cancel", t("Cancel").as_str()), ("rename", t("Rename").as_str())]);
    d.set_response_appearance("rename", adw::ResponseAppearance::Suggested);
    d.set_default_response(Some("rename"));
    d.set_close_response("cancel");
    // A name that would be refused is said while it is typed, and Rename waits for one that will do.
    let why = gtk::Label::builder().label(t(elg_core::meeting::NOT_A_NAME)).wrap(true).xalign(0.0).visible(false).css_classes(["caption", "error"]).build();
    body.append(&why);
    {
        let (d, why) = (d.clone(), why.clone());
        entry.connect_changed(move |e| {
            let name = e.text().trim().to_string();
            let refused = !name.is_empty() && !elg_core::meeting::plain_name(&name);
            why.set_visible(refused);
            d.set_response_enabled("rename", !name.is_empty() && !refused);
        });
    }
    d.set_response_enabled("rename", false);
    let (u, field) = (ui.clone(), entry.clone());
    d.connect_response(None, move |_, resp| {
        let new = entry.text().trim().to_string();
        if resp != "rename" || new.is_empty() { return }
        let old = names[who.selected() as usize].clone();
        // Two voices given one name are one person from here on, which is what is wanted when
        // one person was heard as two: it is asked first, since it cannot be taken apart again.
        let joining = elg_core::meeting::joining(&whole, &old, &new);
        let joined = joining.is_some();
        let go = {
            let (u, path) = (u.clone(), path.clone());
            move || {
                let done = u.store.borrow().as_ref().map(|s| s.rename_saved_speaker(&path, &old, &new));
                match done {
                    Some(Ok(_)) => { u.open_saved(path.clone()); u.toast(&elg_core::meeting::renamed(&old, &new, joined)) }
                    Some(Err(e)) => u.toast(&e.to_string()),
                    None => {}
                }
            }
        };
        match joining { Some(question) => ask_to_join(&u, &question, go), None => go() }
    });
    d.present(Some(&ui.win));
    field.grab_focus();
}

/// Put a name or a word that was heard wrongly right (spec promise 13d).  What is selected
/// on the page is taken to be the word, and it is said how often it stands there meanwhile.
fn put_word_right(ui: &Rc<Ui>) {
    use elg_core::heard;
    let Some(path) = ui.saved_path.borrow().clone() else { return };
    let Some(note) = ui.saved_note() else { return };
    // Notes on their way were asked for with the old word, and would bring it back.
    if ui.writing.borrow().as_ref().is_some_and(|job| job.path == note) { ui.toast(&t(heard::WAIT)); return }
    let b = ui.saved_text.buffer();
    let marked = b.selection_bounds().map(|(from, to)| b.text(&from, &to, false).trim().to_string()).filter(|w| heard::plain(w)).unwrap_or_default();
    let was = gtk::Entry::builder().placeholder_text(t("What Elg heard")).text(&marked).activates_default(true).css_classes(["paper"]).build();
    let right = gtk::Entry::builder().placeholder_text(t("What it should be")).activates_default(true).css_classes(["paper"]).build();
    let said = gtk::Label::builder().wrap(true).xalign(0.0).css_classes(["caption", "dim-label"]).build();
    let later = gtk::CheckButton::builder().label(t("Do this in later meetings too")).active(true).build();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    for part in [was.upcast_ref::<gtk::Widget>(), right.upcast_ref(), said.upcast_ref(), later.upcast_ref()] { body.append(part) }
    let d = adw::AlertDialog::new(Some(&t("Correct a word")), None);
    d.set_extra_child(Some(&body));
    d.add_responses(&[("cancel", t("Cancel").as_str()), ("right", t("Correct it").as_str())]);
    d.set_response_appearance("right", adw::ResponseAppearance::Suggested);
    d.set_default_response(Some("right"));
    d.set_close_response("cancel");
    let look = {
        let (d, was, right, note) = (d.clone(), was.clone(), right.clone(), note.clone());
        Rc::new(move || {
            let (old, new) = (was.text(), right.text());
            let blank = |w: &str| w.trim().is_empty();
            let n = if blank(&old) { 0 } else { heard::times(&note, &old, &new) };
            said.set_label(&match n {
                _ if blank(&old) => String::new(),
                _ if !heard::plain(&old) || !(blank(&new) || heard::plain(&new)) => t(heard::NOT_PLAIN),
                0 => t("Elg didn't hear or write that in this meeting."),
                1 => t("In one place in this meeting."),
                n => fill("In {n} places in this meeting.", &[("n", &n)]),
            });
            d.set_response_enabled("right", n > 0 && heard::plain(&old) && heard::plain(&new));
        })
    };
    look();
    for field in [&was, &right] { let look = look.clone(); field.connect_changed(move |_| look()); }
    let (u, field) = (ui.clone(), if marked.is_empty() { was.clone() } else { right.clone() });
    d.connect_response(None, move |_, resp| {
        if resp != "right" { return }
        let new = right.text().trim().to_string();
        let done = u.store.borrow().as_ref().map(|s| s.put_right(&path, &was.text(), &new, later.is_active()));
        match done {
            Some(Ok(n)) => {
                u.open_saved(path.clone());
                u.reindex();
                u.toast(&if n == 1 { fill("Changed to {word} in one place.", &[("word", &new)]) } else { fill("Changed to {word} in {n} places.", &[("word", &new), ("n", &n)]) });
            }
            Some(Err(e)) => u.toast(&t(&e.to_string())),
            None => {}
        }
    });
    d.present(Some(&ui.win));
    field.grab_focus();
}

/// The bar floats over the bottom of the page.  A text view scrolls the cursor only to its own
/// edge, which is behind the bar: the line being typed, or the last one after Ctrl+End, is then
/// hidden.  When the cursor moves, the page is scrolled on until its line is above the bar.
fn clear_of_the_bar(view: &gtk::TextView) {
    let buffer = view.buffer();
    let v = view.clone();
    buffer.connect_mark_set(move |b, _, mark| {
        if *mark != b.get_insert() || !v.has_focus() { return }
        let v = v.clone();
        // After the view has done its own scrolling.
        glib::idle_add_local_once(move || if let Some(adj) = v.vadjustment() { adj.set_value(motion::cursor_in_sight(&v, &adj)) });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheel_moves_a_cut_row_of_names_and_the_page_where_the_row_ends() {
        assert_eq!(wheeled(0.0, 900.0, 600.0, 1.0), Some(48.0));
        assert_eq!(wheeled(280.0, 900.0, 600.0, 1.0), Some(300.0), "no further than its end");
        assert_eq!(wheeled(300.0, 900.0, 600.0, 1.0), None, "at its end the page scrolls");
        assert_eq!(wheeled(0.0, 900.0, 600.0, -1.0), None);
        assert_eq!(wheeled(0.0, 400.0, 600.0, 1.0), None, "a row that is whole");
    }

    #[test]
    fn a_long_list_of_things_to_do_folds_and_can_be_folded_again() {
        assert_eq!(listed(3, false), (3, Fold::Nothing));
        assert_eq!(listed(5, false), (5, Fold::Nothing), "one more is shown, not hidden behind a button");
        assert_eq!(listed(14, false), (4, Fold::More(10)));
        assert_eq!(listed(14, true), (14, Fold::Fewer));
        // Once enough are ticked off, there is nothing left to fold.
        assert_eq!(listed(5, true), (5, Fold::Nothing));
    }

    #[test]
    fn a_bar_that_has_just_appeared_takes_no_click() {
        use std::time::Duration;
        assert!(!takes_clicks(Duration::from_millis(200), 400), "the second click of a double click on New meeting");
        assert!(!takes_clicks(Duration::from_millis(400), 400));
        assert!(takes_clicks(Duration::from_millis(401), 400));
        assert!(takes_clicks(Duration::from_secs(5), 400));
    }

    #[test]
    fn the_person_chosen_at_home_is_still_chosen_when_one_of_their_meetings_was_opened_and_left() {
        let per = Some("Per".to_string());
        for page in ["saved", "meeting", "summary"] { assert_eq!(back_to(page, per.clone()), per, "{page}") }
        assert_eq!(back_to("home", per), None, "asked for at home, All meetings is everyone again");
        assert_eq!(back_to("saved", None), None);
    }

    #[test]
    fn one_older_meeting_is_one() {
        assert_eq!([older(1), older(2), older(150)], ["Show 1 older meeting", "Show 2 older meetings", "Show 150 older meetings"]);
    }
}
