//! The welcome page: what the first agenda looks like here.  What it says and
//! when is worked out in `elg_core::welcome`.
use crate::Ui;
use adw::prelude::*;
use elg_core::welcome::{Bar, Button, Item, Now, View, Welcome};
use elg_core::words::t;
use gtk::{gdk, gio, glib};
use std::{cell::RefCell, path::PathBuf, rc::Rc, time::{Duration, Instant}};

/// How often the page is brought in line: often enough for a meter that follows a voice.
const LOOK: Duration = Duration::from_millis(100);

/// The page while it is open: what it is about, and what is on the screen.
pub struct Page { about: Welcome, shown: Option<View>, drawn: Drawn }

/// The parts of the page that change by themselves.
struct Drawn { title: gtk::Label, lead: gtk::Label, picture: gtk::Picture, items: Vec<Row>, foot: gtk::Box }

/// An item of the agenda.  The meter and the bars move without the rest being made again.
struct Row { row: gtk::Box, bars: Vec<(gtk::ProgressBar, gtk::Label, gtk::Label)>, meter: Option<gtk::DrawingArea>, levels: Rc<RefCell<Vec<f32>>> }

fn data() -> PathBuf { glib::user_data_dir().join("elg") }

/// Where notes go for somebody who has no folder in mind.
fn offered() -> PathBuf { glib::user_special_dir(glib::UserDirectory::Documents).unwrap_or_else(|| glib::home_dir().join("Documents")).join("Elg") }

fn text(classes: &[&str]) -> gtk::Label { gtk::Label::builder().xalign(0.0).wrap(true).css_classes(classes.to_vec()).build() }

/// A row of buttons that goes on to another line where one is too short for them: the page is
/// as wide whatever its buttons say, and no wider than its window.
fn row_of(ui: &Rc<Ui>, buttons: &[Button], between: u32) -> gtk::FlowBox {
    // As many to a line as there are: the row reckons its width with a gap for each that a line may hold.
    let row = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).max_children_per_line(buttons.len() as u32).column_spacing(between).row_spacing(8).halign(gtk::Align::Start).css_classes(["first-row"]).build();
    // The keyboard goes to the buttons.  The row asks its places, not what is in them, where it
    // can go next: so the place of a button that cannot be pressed cannot be gone to.
    for b in buttons { row.append(&gtk::FlowBoxChild::builder().child(&button(ui, b)).halign(gtk::Align::Start).focusable(false).sensitive(b.on).build()) }
    // An arrow that finds no button further on in the row goes on to what is above, below or beside the row.
    row.connect_keynav_failed(|row, _| { row.stop_signal_emission_by_name("keynav-failed"); glib::Propagation::Proceed });
    row
}

/// Show the page, until it is left.
pub fn open(ui: &Rc<Ui>) {
    let (title, lead) = (text(&["doc-title"]), text(&["reading", "dim-label"]));
    let main = gtk::Box::builder().orientation(gtk::Orientation::Vertical).hexpand(true).valign(gtk::Align::Start).build();
    // Beside the lead stands room for two lines, the most it runs to beside the picture: what is
    // under it stays where it is when the lead says less, or nothing.
    let lead_room = gtk::Box::builder().margin_top(12).margin_bottom(22).build();
    lead.set_hexpand(true);
    lead.set_valign(gtk::Align::Start);
    lead_room.append(&lead);
    lead_room.append(&gtk::Label::builder().label("\n").css_classes(["reading"]).accessible_role(gtk::AccessibleRole::Presentation).build());
    main.append(&title);
    main.append(&lead_room);
    // The folder, the languages, the download, and the microphone.
    let items: Vec<Row> = (0..4).map(|_| Row { row: gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(16).css_classes(["first-item"]).build(), bars: vec![], meter: None, levels: Rc::default() }).collect();
    for item in &items { main.append(&item.row) }
    let foot = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).margin_top(16).build();
    main.append(&foot);
    let picture = gtk::Picture::builder().valign(gtk::Align::Start).content_fit(gtk::ContentFit::Contain).can_shrink(true).css_classes(["first-picture"]).overflow(gtk::Overflow::Hidden).build();
    // The picture stands beside the agenda, and goes where there is no room for both.
    let beside = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(56).margin_top(40).margin_bottom(32).build();
    let side = adw::Clamp::builder().width_request(400).maximum_size(400).tightening_threshold(400).valign(gtk::Align::Start).child(&picture).build();
    beside.append(&main);
    beside.append(&side);
    // One width from step to step, with air beside it in a window that is no wider.
    let page = adw::Clamp::builder().maximum_size(1040).tightening_threshold(1040).margin_start(28).margin_end(28).child(&beside).build();
    let scrolled = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&page).build();
    while let Some(old) = ui.welcome_box.first_child() { ui.welcome_box.remove(&old) }
    let fits = adw::BreakpointBin::builder().child(&scrolled).width_request(320).height_request(300).vexpand(true).build();
    // Below this the page has not its full width, and the words would be squeezed beside the picture.
    let narrow = adw::Breakpoint::new(adw::BreakpointCondition::new_length(adw::BreakpointConditionLengthType::MaxWidth, 1095.0, adw::LengthUnit::Px));
    narrow.add_setter(&side, "visible", Some(&false.to_value()));
    fits.add_breakpoint(narrow);
    ui.welcome_box.append(&fits);

    *ui.welcome.borrow_mut() = Some(Page { about: Welcome::new(&data(), crate::given_engine(), elg_core::engine::computer()), shown: None, drawn: Drawn { title, lead, picture, items, foot } });
    let (ui, which) = (ui.clone(), scrolled.downgrade());
    draw(&ui);
    glib::timeout_add_local(LOOK, move || {
        if which.upgrade().is_some() && draw(&ui) { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
    });
}

/// Bring the page in line with how things are.  False once it is gone.
fn draw(ui: &Rc<Ui>) -> bool {
    let folder = ui.store.borrow().as_ref().map(|s| s.vault().to_path_buf());
    let downloading = ui.models_job.borrow().running();
    let mut page = ui.welcome.borrow_mut();
    let Some(Page { about, shown, drawn }) = page.as_mut() else { return false };
    let now = about.view(Instant::now(), Now { folder: folder.as_deref(), offered: &offered(), downloading, tended: true });
    if shown.as_ref() == Some(&now) { return true }
    let was = shown.replace(now.clone());
    let was = was.as_ref();
    drawn.title.set_label(&now.title);
    drawn.lead.set_label(&now.lead);
    if was.is_none_or(|w| w.picture != now.picture) {
        drawn.picture.set_paintable(picture(now.picture).as_ref());
        drawn.picture.set_alternative_text(Some(&now.picture_said));
    }
    for (i, item) in now.items.iter().enumerate() {
        let before = was.and_then(|w| w.items.get(i));
        if before.is_none_or(|b| still(b) != still(item)) { drawn.items[i].make(ui, item) }
        drawn.items[i].bring_in_line(item);
    }
    if was.is_none_or(|w| (&w.buttons, &w.note) != (&now.buttons, &now.note)) {
        while let Some(old) = drawn.foot.first_child() { drawn.foot.remove(&old) }
        drawn.foot.append(&row_of(ui, &now.buttons, 12));
        if !now.note.is_empty() { let note = text(&["dim-label"]); note.set_label(&now.note); note.set_hexpand(true); note.set_natural_wrap_mode(gtk::NaturalWrapMode::None); drawn.foot.append(&note) }
    }
    true
}

/// An item without what moves in it.
fn still(item: &Item) -> Item {
    let bars = item.bars.iter().map(|_| Bar { share: 0.0, left: String::new(), right: String::new() }).collect();
    Item { bars, levels: item.levels.as_ref().map(|_| vec![]), ..item.clone() }
}

fn picture(name: &str) -> Option<gdk::Texture> {
    let dark = adw::StyleManager::default().is_dark();
    let bytes: &[u8] = match (name, dark) {
        ("cabin", false) => include_bytes!("../../../packaging/welcome/cabin-day.jpg"),
        ("cabin", true) => include_bytes!("../../../packaging/welcome/cabin-evening.jpg"),
        ("parcel", false) => include_bytes!("../../../packaging/welcome/parcel-day.jpg"),
        ("parcel", true) => include_bytes!("../../../packaging/welcome/parcel-evening.jpg"),
        _ => include_bytes!("../../../packaging/welcome/call-day.jpg"),
    };
    gdk::Texture::from_bytes(&glib::Bytes::from_static(bytes)).ok()
}

impl Row {
    fn make(&mut self, ui: &Rc<Ui>, item: &Item) {
        while let Some(old) = self.row.first_child() { self.row.remove(&old) }
        let tick = gtk::Box::builder().valign(gtk::Align::Start).halign(gtk::Align::Center).hexpand(false).css_classes(["first-tick", item.state]).build();
        if item.state == "done" { tick.append(&gtk::Image::builder().icon_name("object-select-symbolic").pixel_size(16).hexpand(true).build()) }
        self.row.append(&tick);
        let words = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).hexpand(true).build();
        let title = text(if item.state == "later" { &["section", "dim-label"] } else { &["section"] });
        title.set_label(&item.title);
        // The box beside it is only drawn: who can't see it hears it here.
        let state = match item.state { "done" => t("Done"), "stopped" => t("Needs your help"), _ => t("Not done yet") };
        title.update_property(&[gtk::accessible::Property::Label(&format!("{}. {state}", item.title))]);
        words.append(&title);
        if !item.text.is_empty() {
            let said = text(&[if item.state == "stopped" { "trouble" } else { "dim-label" }]);
            said.set_label(&item.text);
            // Why it stopped may hold a command to type: it can be copied.
            said.set_selectable(item.state == "stopped");
            words.append(&said);
        }
        self.bars = item.bars.iter().map(|_| {
            let bar = gtk::ProgressBar::builder().margin_top(8).build();
            let (left, right) = (text(&["caption", "counting"]), gtk::Label::builder().css_classes(["caption", "dim-label", "counting"]).build());
            left.set_hexpand(true);
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            line.append(&left);
            line.append(&right);
            words.append(&bar);
            words.append(&line);
            (bar, left, right)
        }).collect();
        self.meter = item.levels.is_some().then(|| {
            let area = gtk::DrawingArea::builder().content_width(16 * 9).content_height(36).halign(gtk::Align::Start).margin_top(6).css_classes(["first-meter"]).build();
            area.set_accessible_role(gtk::AccessibleRole::Img);
            area.update_property(&[gtk::accessible::Property::Label(&t("Your microphone, moving as you speak"))]);
            let levels = self.levels.clone();
            area.set_draw_func(move |area, cairo, _, height| {
                let (ink, height) = (area.color(), height as f64);
                cairo.set_source_rgba(ink.red().into(), ink.green().into(), ink.blue().into(), 1.0);
                for (i, level) in levels.borrow().iter().enumerate() {
                    let tall = 5.0 + *level as f64 * (height - 5.0);
                    let (x, y) = (i as f64 * 9.0, (height - tall) / 2.0);
                    // A bar with round ends.
                    cairo.arc(x + 2.5, y + 2.5, 2.5, std::f64::consts::PI, 0.0);
                    cairo.arc(x + 2.5, y + tall - 2.5, 2.5, 0.0, std::f64::consts::PI);
                    cairo.close_path();
                    let _ = cairo.fill();
                }
            });
            words.append(&area);
            area
        });
        if !item.buttons.is_empty() {
            let line = row_of(ui, &item.buttons, 8);
            line.set_margin_top(8);
            words.append(&line);
        }
        self.row.append(&words);
    }

    fn bring_in_line(&self, item: &Item) {
        for ((bar, left, right), now) in self.bars.iter().zip(&item.bars) {
            bar.set_fraction(now.share.into());
            left.set_label(&now.left);
            right.set_label(&now.right);
            bar.update_property(&[gtk::accessible::Property::Label(&now.left)]);
        }
        if let (Some(area), Some(levels)) = (&self.meter, &item.levels) { self.levels.replace(levels.clone()); area.queue_draw() }
    }
}

fn button(ui: &Rc<Ui>, b: &Button) -> gtk::Button {
    let made = gtk::Button::builder().label(&b.label).sensitive(b.on).valign(gtk::Align::Center).css_classes(if b.main { ["pill", "suggested-action"] } else { ["pill", "quiet-pill"] }).build();
    // A folder with a long way to it gives way in the middle, where a line of its own is too short for it.
    if b.act == "documents" { if let Some(says) = made.child().and_downcast::<gtk::Label>() { says.set_ellipsize(gtk::pango::EllipsizeMode::Middle) } }
    let (ui, act) = (ui.clone(), b.act);
    made.connect_clicked(move |b| press(&ui, act, b));
    made
}

fn press(ui: &Rc<Ui>, act: &str, on: &gtk::Button) {
    match act {
        "documents" => {
            let folder = offered();
            match std::fs::create_dir_all(&folder) {
                Ok(()) => ui.set_vault(folder),
                Err(e) => ui.toast(&elg_core::words::fill("I can't use that folder. Choose another one. ({e})", &[("e", &e)])),
            }
        }
        "choose" => ui.choose_vault(),
        "download" => ui.get_models(),
        "why" => why(ui),
        act if act.starts_with("speak_") => {
            let kept = ui.welcome.borrow_mut().as_mut().map_or(Ok(()), |page| page.about.speak(act));
            if let Err(e) = kept { ui.toast(&elg_core::words::fill("The setting wasn't saved. ({e})", &[("e", &e)])) }
            if crate::given_engine().is_none() { ui.find_engine() }
        }
        "listen" => try_it(ui, |about| about.listen()),
        "quiet" => try_it(ui, |about| about.hush()),
        "microphone" => return microphones(ui, on),
        // Having pressed "Start a meeting", it listens.
        "start" => ui.new_meeting(true),
        "type" => { leave(ui); ui.new_meeting(crate::auto_start()) }
        "look" => { leave(ui); ui.show_meeting() }
        _ => {}
    }
    draw(ui);
}

fn try_it(ui: &Ui, what: impl Fn(&mut Welcome)) { if let Some(page) = ui.welcome.borrow_mut().as_mut() { what(&mut page.about) } }

/// Leave the page for good.  The microphone is closed with it.
fn leave(ui: &Ui) {
    ui.welcome.borrow_mut().take();
    elg_core::welcome::done(&data());
}

/// A meeting is asked for: it can be had when there is no welcome page, or the page has
/// what it needs.  Then the page is left.
pub fn may_leave(ui: &Rc<Ui>) -> bool {
    if ui.welcome.borrow().is_none() { return true }
    draw(ui);
    let can = ui.welcome.borrow().as_ref().and_then(|p| p.shown.as_ref()).is_some_and(|v| v.can_start);
    if can {
        leave(ui);
        // Speech may have come this very second.
        if ui.config.borrow().engine.is_none() { ui.find_engine() }
    }
    can
}

/// What the download said last, for whoever wants to know or to ask somebody.
fn why(ui: &Ui) {
    let details = ui.welcome.borrow().as_ref().and_then(|p| p.shown.as_ref()).map(|v| v.details.clone()).unwrap_or_default();
    let dialog = adw::AlertDialog::new(Some(&t("What went wrong?")), Some(&t("The last message from the download:")));
    let said = gtk::Label::builder().label(&details).selectable(true).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).xalign(0.0).css_classes(["monospace", "caption"]).build();
    dialog.set_extra_child(Some(&said));
    dialog.add_response("close", &t("Close"));
    dialog.present(Some(&ui.win));
}

/// The microphones there are, to choose another.  The choice is the one in the settings.
fn microphones(ui: &Rc<Ui>, on: &gtk::Button) {
    let list = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let pop = gtk::Popover::builder().child(&list).build();
    // On the page and not on the button, which may be made again meanwhile.
    pop.set_parent(&ui.welcome_box);
    if let Some(at) = on.compute_bounds(&ui.welcome_box) { pop.set_pointing_to(Some(&gdk::Rectangle::new(at.x() as i32, at.y() as i32, at.width() as i32, at.height() as i32))) }
    pop.connect_closed(|p| { let p = p.clone(); glib::idle_add_local_once(move || p.unparent()); });
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let names = gio::spawn_blocking(elg_core::engine::inputs).await.unwrap_or_default();
        for name in std::iter::once(String::new()).chain(names) {
            let label = if name.is_empty() { t("System default") } else { name.clone() };
            let b = gtk::Button::builder().child(&gtk::Label::builder().label(&label).xalign(0.0).build()).css_classes(["flat"]).build();
            let (ui, pop) = (ui.clone(), pop.clone());
            b.connect_clicked(move |_| {
                pop.popdown();
                choose_microphone(&ui, &name);
            });
            list.append(&b);
        }
        pop.popup();
    });
}

fn choose_microphone(ui: &Rc<Ui>, name: &str) {
    let chosen = elg_core::Transcriber { microphone: name.into(), ..elg_core::Transcriber::load(&data()) };
    if let Err(e) = chosen.save(&data()) { ui.toast(&e.to_string()) }
    ui.find_engine();
    try_it(ui, |about| about.listen());
    draw(ui);
}
