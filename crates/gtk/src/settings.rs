//! Settings: what leaves this computer, how meetings are transcribed, where the
//! vault is, and the voices the app remembers.  Changes are kept as they are made
//! and used from the next time a recording starts.
use elg_core::editing::Style;
use elg_core::words::{fill, t};
use elg_core::writer::{self, By};
use crate::{load_config, Ui};
use adw::prelude::*;
use gtk::glib;
use elg_core::Transcriber;
use std::{cell::Cell, rc::Rc};

/// Room kept above and below what the keyboard is on, so that the row after it is seen too.
const NEXT_ROW: f64 = 72.0;

/// What Settings calls each of those who can write the notes.
fn writer_named(kind: &str) -> String {
    match kind { "anthropic" => t("Claude (Anthropic API)"), "openai" => t("OpenAI or similar"), "command" => t("A command of my own"), _ => t("This computer") }
}

pub fn open(ui: &Rc<Ui>) {
    let data = glib::user_data_dir().join("elg");
    let now = Transcriber::load(&data);
    let dialog = adw::PreferencesDialog::builder().title(t("Settings")).build();
    // What is said about a setting is said here, on top, and not in the window behind.
    // Once the window is closed, what is left to say goes to the window behind.
    let (over, behind, closed) = (dialog.clone(), ui.clone(), Rc::new(Cell::new(false)));
    let shut = closed.clone();
    let say = Rc::new(move |text: &str| if shut.get() { behind.toast(text) } else { over.add_toast(adw::Toast::new(text)) });
    let page = adw::PreferencesPage::new();

    // First what nobody can see for themselves, said anew whenever a setting below changes it.
    let leaves = adw::PreferencesGroup::builder().title(t("What leaves this computer")).build();
    let tell = { let (leaves, data) = (leaves.clone(), data.clone()); Rc::new(move || leaves.set_description(Some(&glib::markup_escape_text(&elg_core::leaves::lines(&Transcriber::load(&data), &By::load(&data)).join("\n"))))) };
    tell();

    // Then in the order they matter to somebody new: what decides whether the transcript is any good.
    let notes = adw::PreferencesGroup::builder().title(t("Your notes")).build();
    let where_ = ui.store.borrow().as_ref().map(|s| s.vault().display().to_string()).unwrap_or_else(|| t("Not chosen yet"));
    let vault = adw::ActionRow::builder().title(t("Folder")).subtitle(where_).build();
    let change = gtk::Button::builder().label(t("Change…")).valign(gtk::Align::Center).css_classes(["flat"]).build();
    let (u, d) = (ui.clone(), dialog.clone());
    change.connect_clicked(move |_| { d.close(); u.choose_vault() });
    vault.add_suffix(&change);
    notes.add(&vault);

    // What almost nobody changes is folded under one row, the last of the page.
    let more = adw::ExpanderRow::builder().title(t("More"))
        .subtitle(t("Colours, keyboard shortcuts in the notes, the folder for questions and answers, and a command of your own that writes the notes.")).build();
    let colours = adw::ComboRow::builder().title(t("Colours")).subtitle(t("Light or dark follows the computer."))
        .model(&gtk::StringList::new(&["Elg", t("This computer").as_str()])).selected((now.colours == "computer") as u32).build();
    let styles = Style::ALL.map(|(_, _, name)| name);
    let editor = adw::ComboRow::builder().title(t("Keyboard shortcuts in the notes"))
        .model(&gtk::StringList::new(&styles)).selected(Style::ALL.iter().position(|s| s.1 == now.editor).unwrap_or(0) as u32).build();
    let questions = adw::EntryRow::builder().title(fill("Folder for questions and answers, in your notes ({folder} if left empty)", &[("folder", &elg_core::questions::QUESTIONS_DIR)]))
        .use_markup(false).text(&now.questions_folder).show_apply_button(true).build();
    for row in [colours.upcast_ref::<gtk::Widget>(), editor.upcast_ref(), questions.upcast_ref()] { more.add_row(row) }

    // Elg's own language, in the file the assistant can change too, and the app follows.
    let app = adw::PreferencesGroup::builder().title(t("Elg itself")).build();
    let look = elg_core::look::Look::load(&data).0;
    let known = elg_core::words::available(&data);
    let mut spoken = vec![t("The computer's language")];
    spoken.extend(known.iter().map(|(_, name)| name.clone()));
    let refs: Vec<&str> = spoken.iter().map(String::as_str).collect();
    let language = adw::ComboRow::builder().title(t("Elg's language")).subtitle(t("From the next time Elg starts."))
        .model(&gtk::StringList::new(&refs)).selected(known.iter().position(|(code, _)| *code == look.language).map_or(0, |at| at as u32 + 1)).build();
    app.add(&language);
    let (d, said) = (data.clone(), say.clone());
    language.connect_selected_notify(move |row| {
        let code = match row.selected() as usize { 0 => String::new(), at => known.get(at - 1).map(|(code, _)| code.clone()).unwrap_or_default() };
        // Read again, so that what was changed elsewhere meanwhile is kept.
        let look = elg_core::look::Look { language: code, ..elg_core::look::Look::load(&d).0 };
        if let Err(e) = look.save(&d) { said(&fill("The setting wasn't saved. ({e})", &[("e", &e)])) }
    });

    let hearing = adw::PreferencesGroup::builder().title(t("Transcription")).description(t("Used from the next time you press Start.")).build();
    let languages = adw::EntryRow::builder().title(t("Languages spoken, e.g. English, Norwegian (any if left empty)")).text(elg_core::engine::languages_shown(&now.languages)).show_apply_button(true).build();
    let mut names = vec![t("System default")];
    names.extend(elg_core::engine::inputs());
    if !now.microphone.is_empty() && !names.iter().any(|n| n.to_lowercase().contains(&now.microphone.to_lowercase())) { names.push(now.microphone.clone()) }
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let picked = if now.microphone.is_empty() { 0 } else { names.iter().position(|n| n.to_lowercase().contains(&now.microphone.to_lowercase())).unwrap_or(0) };
    let microphone = adw::ComboRow::builder().title(t("Microphone")).model(&gtk::StringList::new(&refs)).selected(picked as u32).build();
    let listen = adw::SwitchRow::builder().title(t("Transcribe the other people")).subtitle(t("Listens to what the computer plays.")).active(now.system_audio != "off").build();
    let apart = adw::SwitchRow::builder().title(t("Tell the other people apart by voice")).subtitle(t("So the transcript says who said what. Turn it off for one-to-one calls.")).active(now.tell_speakers_apart).build();
    // Who turns speech into text: the models on this computer unless the user says otherwise.
    let by_service = adw::ComboRow::builder().title(t("Meetings are transcribed by"))
        .model(&gtk::StringList::new(&[t("This computer").as_str(), t("OpenAI or similar").as_str()])).selected(if now.local() { 0 } else { 1 }).build();
    let service_key = adw::PasswordEntryRow::builder().title(if elg_core::engine::has_speech_key(&data) { t("API key (one is saved; type to replace it)") } else { t("API key (separate from a chat subscription)") }).show_apply_button(true).build();
    let service_model = adw::EntryRow::builder().title(t("Model, e.g. gpt-4o-transcribe")).text(&now.service_model).show_apply_button(true).build();
    let service_address = adw::EntryRow::builder().title(t("Address, if not OpenAI itself")).text(&now.service_address).show_apply_button(true).build();
    for row in [languages.upcast_ref::<gtk::Widget>(), microphone.upcast_ref(), listen.upcast_ref(), apart.upcast_ref()] { hearing.add(row) }
    let work = adw::PreferencesGroup::builder().title(t("Who does the work")).build();
    for row in [by_service.upcast_ref::<gtk::Widget>(), service_key.upcast_ref(), service_model.upcast_ref(), service_address.upcast_ref()] { work.add(row) }
    for row in [service_key.upcast_ref::<gtk::Widget>(), service_model.upcast_ref(), service_address.upcast_ref()] { row.set_visible(!now.local()) }

    let starting = adw::PreferencesGroup::builder().title(t("Starting a meeting")).description(t("With a calendar, a new meeting takes its title and people from the event that is on. Whoever has a calendar's private address can read that calendar, so Elg keeps the address on this computer.")).build();
    let calendar = adw::EntryRow::builder().title(t("Your calendar's private address, or an .ics file")).text(&now.calendar).show_apply_button(true).build();
    let offer = adw::SwitchRow::builder().title(t("Offer to take notes when a call starts")).subtitle(t("When another app starts using the microphone. Elg doesn't listen until you say so.")).active(now.offer_on_call).build();
    let at_once = adw::SwitchRow::builder().title(t("Listen as soon as a meeting opens")).subtitle(t("When it's off, Elg waits for you to press Start.")).active(now.auto_start).build();
    starting.add(&at_once); starting.add(&calendar);
    // Where Elg cannot tell that a call has started, the row says why in place of a switch that would do nothing.
    if elg_core::calls::can_tell() { starting.add(&offer) }
    else { starting.add(&adw::ActionRow::builder().title(offer.title()).subtitle(elg_core::calls::cannot_tell()).subtitle_selectable(true).build()) }

    let updates = adw::SwitchRow::builder().title(t("Ask once a day whether there's a newer version")).subtitle(t("Elg asks GitHub, and sends nothing about you or your meetings.")).active(now.ask_for_updates).build();
    app.add(&updates);
    let check = adw::ActionRow::builder().title(t("Check Elg")).subtitle(t("Whether everything Elg needs is in place, and what to do if not.")).build();
    let look = gtk::Button::builder().label(t("Check")).valign(gtk::Align::Center).css_classes(["flat"]).build();
    let (u, d) = (ui.clone(), dialog.clone());
    look.connect_clicked(move |_| { d.close(); let _ = WidgetExt::activate_action(&u.win, "win.check", None); });
    check.add_suffix(&look);
    app.add(&check);
    // Where Elg keeps what is its own, how much room it takes, and a way there.
    let own = adw::ActionRow::builder().title(t("Elg's own files")).use_markup(false)
        .subtitle(elg_core::admin::keeps(elg_core::engine::downloaded(&data), &data, &elg_core::words::language())).build();
    let there = gtk::Button::builder().label(t("Open")).valign(gtk::Align::Center).css_classes(["flat"]).build();
    let (u, folder) = (ui.clone(), data.clone());
    there.connect_clicked(move |_| gtk::FileLauncher::new(Some(&gtk::gio::File::for_path(&folder))).launch(Some(&u.win), gtk::gio::Cancellable::NONE, |_| {}));
    own.add_suffix(&there);
    app.add(&own);

    let save = {
        let (ui, data, names) = (ui.clone(), data.clone(), names.clone());
        let (editor, colours, questions, calendar, offer, at_once, updates) = (editor.clone(), colours.clone(), questions.clone(), calendar.clone(), offer.clone(), at_once.clone(), updates.clone());
        let (by_service, service_key, service_model, service_address, closed) = (by_service.clone(), service_key.clone(), service_model.clone(), service_address.clone(), closed.clone());
        let (languages, microphone, listen, apart) = (languages.clone(), microphone.clone(), listen.clone(), apart.clone());
    let say_here = say.clone();
        let (kept, tell) = (now.clone(), tell.clone());
        Rc::new(move || {
            // Names are as good as codes ("Norwegian, English"); what is neither is said, not dropped in silence.
            let (spoken, not) = elg_core::engine::languages_from(&languages.text());
            if !not.is_empty() { say_here(&fill("I don't know the language {words}. Try English or Norwegian, or a code such as en or no.", &[("words", &not.join(", "))])) }
            // The field shows what was kept, so a word that was not taken is told of once and is gone.
            let shown = elg_core::engine::languages_shown(&spoken);
            if languages.text() != shown { languages.set_text(&shown) }
            // What Elg takes care of by itself is not asked about here: its file has the last word.
            let file = Transcriber::load(&data);
            let t = Transcriber {
                languages: spoken.clone(),
                model: kept.model.clone(),
                microphone: match microphone.selected() as usize { 0 => String::new(), i => names.get(i).cloned().unwrap_or_default() },
                system_audio: if !listen.is_active() { "off".into() } else if kept.system_audio == "off" { String::new() } else { kept.system_audio.clone() },
                tell_speakers_apart: apart.is_active(), in_room: file.in_room, echo_cancelling: file.echo_cancelling, noise_removal: file.noise_removal, auto_start: at_once.is_active(), questions_folder: questions.text().trim().to_string(),
                colours: if colours.selected() == 1 { "computer".into() } else { String::new() },
                editor: Style::ALL[editor.selected() as usize].1.into(),
                calendar: calendar.text().trim().to_string(), offer_on_call: offer.is_active(), ask_for_updates: updates.is_active(),
                service: if by_service.selected() == 1 { "openai".into() } else { String::new() },
                service_model: service_model.text().trim().to_string(), service_address: service_address.text().trim().to_string(),
            };
            for row in [service_key.upcast_ref::<gtk::Widget>(), service_model.upcast_ref(), service_address.upcast_ref()] { row.set_visible(!t.local()) }
            if let Err(e) = t.save(&data) { say_here(&fill("The setting wasn't saved. ({e})", &[("e", &e)])); return }
            tell();
            crate::colours::wear();
            crate::editing::follow(&ui);
            let typed = service_key.text();
            if !typed.is_empty() {
                match elg_core::engine::set_speech_key(&data, &typed) {
                    Ok(()) => { service_key.set_text(""); service_key.set_title(&elg_core::words::t("API key (one is saved; type to replace it)")) }
                    Err(e) => { say_here(&elg_core::words::t(&e.to_string())); return }
                }
            }
            // An empty row asks for itself: only what is wrong with what was typed is said over it.
            if let Some(why) = t.service_lacks(&data).filter(|why| !closed.get() && writer::said_in_settings(why)) { say_here(&elg_core::words::t(why)) }
            // Norwegian was added, and its model was not part of the first download.
            if t.languages != file.languages && elg_core::admin::norwegian_missing(&data, crate::given_engine().is_some()) { say_here(&elg_core::admin::no_norwegian()) }
            if std::env::var_os("ELG_ENGINE").is_none() { let engine = load_config().engine; ui.config.borrow_mut().engine = engine; }
            ui.read_calendar();
            ui.reindex();
        })
    };
    // A field typed in counts when the window closes, as if Enter had been pressed.
    let typed = Rc::new(std::cell::Cell::new(false));
    for row in [&languages, &questions, &calendar, &service_model, &service_address] { let t = typed.clone(); row.connect_changed(move |_| t.set(true)); }
    { let t = typed.clone(); service_key.connect_changed(move |_| t.set(true)); }
    let applied = { let (save, typed) = (save.clone(), typed.clone()); Rc::new(move || { typed.set(false); save() }) };
    let s2 = applied.clone(); languages.connect_apply(move |_| s2());
    let s = save.clone(); microphone.connect_selected_notify(move |_| s());
    let s = save.clone(); editor.connect_selected_notify(move |_| s());
    let s = save.clone(); colours.connect_selected_notify(move |_| s());
    let s2 = applied.clone(); questions.connect_apply(move |_| s2());
    let s2 = applied.clone(); calendar.connect_apply(move |_| s2());
    // A calendar given is read at once, aside, and the user told what came of it.
    let (field, say_read, data_read) = (calendar.clone(), say.clone(), data.clone());
    calendar.connect_apply(move |_| {
        let source = field.text().trim().to_string();
        if source.is_empty() { return }
        let (tx, rx) = async_channel::bounded(1);
        let data = data_read.clone();
        std::thread::spawn(move || { let _ = tx.send_blocking(elg_core::calendar::checked(&source, &data)); });
        let say = say_read.clone();
        glib::spawn_future_local(async move {
            let Ok(read) = rx.recv().await else { return };
            say(&match read {
                Ok(0) => t("Calendar read. Nothing on it today."),
                Ok(1) => t("Calendar read: one meeting today."),
                Ok(n) => fill("Calendar read: {n} meetings today.", &[("n", &n)]),
                Err(why) => t(why.said()),
            });
        });
    });
    let s = save.clone(); by_service.connect_selected_notify(move |_| s());
    let s2 = applied.clone(); service_key.connect_apply(move |_| s2());
    for row in [&service_model, &service_address] { let s2 = applied.clone(); row.connect_apply(move |_| s2()); }
    for row in [&at_once, &offer, &updates, &listen, &apart] { let s = save.clone(); row.connect_active_notify(move |_| s()); }

    // Who writes the notes: this computer unless the user says otherwise.
    let by = By::load(&data);
    let kinds = gtk::StringList::new(&[]);
    for kind in writer::choices(&by) { kinds.append(&writer_named(kind)) }
    let who = adw::ComboRow::builder().title(t("Notes are written by")).model(&kinds)
        .selected(writer::WRITERS.iter().position(|k| *k == by.by).unwrap_or(0) as u32).build();
    let has_key = !writer::key(&data).is_empty();
    let key = adw::PasswordEntryRow::builder().title(if has_key { t("API key (one is saved; type to replace it)") } else { t("API key (separate from a chat subscription)") }).show_apply_button(true).build();
    // A service like OpenAI must be told which model; Claude has one unless told, so its row is with what few change.
    let (for_claude, for_service) = if by.by == "anthropic" { (by.model.as_str(), "") } else { ("", by.model.as_str()) };
    let model = adw::EntryRow::builder().title(t("Model, as the service names it")).text(for_service).show_apply_button(true).build();
    let claude_model = adw::EntryRow::builder().title(fill("Claude model ({model} if left empty)", &[("model", &writer::CLAUDE)])).text(for_claude).show_apply_button(true).build();
    let address = adw::EntryRow::builder().title(t("Address, if not OpenAI itself, e.g. http://localhost:11434/v1")).text(&by.address).show_apply_button(true).build();
    let command = adw::EntryRow::builder().title(t("A command of my own writes the notes, e.g. claude -p")).text(&by.command).show_apply_button(true).build();
    for row in [who.upcast_ref::<gtk::Widget>(), key.upcast_ref(), model.upcast_ref(), address.upcast_ref()] { work.add(row) }
    more.add_row(&claude_model);
    more.add_row(&command);
    let show = {
        let (who, key, model, claude_model, address) = (who.clone(), key.clone(), model.clone(), claude_model.clone(), address.clone());
        Rc::new(move || {
            let kind = writer::WRITERS[who.selected() as usize % 4];
            key.set_visible(kind == "anthropic" || kind == "openai");
            model.set_visible(kind == "openai");
            claude_model.set_visible(kind == "anthropic");
            address.set_visible(kind == "openai");
        })
    };
    show();
    // `given` is whether it is the command that was given or taken away, which chooses who writes too.
    let keep = {
        let (ui, data, show, tell, say, closed) = (ui.clone(), data.clone(), show.clone(), tell.clone(), say.clone(), closed.clone());
        let (who, kinds, key, model, claude_model, address, command) = (who.clone(), kinds.clone(), key.clone(), model.clone(), claude_model.clone(), address.clone(), command.clone());
        let setting = Cell::new(false);
        Rc::new(move |given: bool| {
            // The list below is put right by this very function, which is no choice of the user's.
            if setting.get() { return }
            let kind = writer::WRITERS[who.selected() as usize % 4];
            let chosen = By { by: kind.into(), model: if kind == "anthropic" { claude_model.text() } else { model.text() }.trim().into(), address: address.text().trim().into(), command: By::load(&data).command };
            let by = if given { chosen.with_command(&command.text()) } else { chosen };
            if let Err(e) = by.save(&data) { say(&fill("The setting wasn't saved. ({e})", &[("e", &e)])); return }
            // A command is a choice once it is given, and the one chosen then.
            setting.set(true);
            let (choices, listed) = (writer::choices(&by), kinds.n_items() as usize);
            if choices.len() > listed { kinds.append(&writer_named("command")) }
            who.set_selected(choices.iter().position(|k| *k == by.by).unwrap_or(0) as u32);
            if choices.len() < listed { kinds.remove(3) }
            setting.set(false);
            show();
            tell();
            let typed = key.text();
            if !typed.is_empty() {
                match writer::set_key(&data, &typed) {
                    Ok(()) => { key.set_text(""); key.set_title(&t("API key (one is saved; type to replace it)")) }
                    Err(e) => { say(&t(&e.to_string())); return }
                }
            }
            if let Some(why) = by.lacks(&data).filter(|why| !closed.get() && writer::said_in_settings(why)) { say(&t(why)) }
            ui.refresh();
        })
    };
    let (typed_writer, typed_command) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
    for row in [&model, &claude_model, &address] { let t = typed_writer.clone(); row.connect_changed(move |_| t.set(true)); }
    { let t = typed_writer.clone(); key.connect_changed(move |_| t.set(true)); }
    { let t = typed_command.clone(); command.connect_changed(move |_| t.set(true)); }
    {
        let (save, keep, typed, typed_writer, typed_command, closed, data, say) = (save.clone(), keep.clone(), typed.clone(), typed_writer.clone(), typed_command.clone(), closed.clone(), data.clone(), say.clone());
        dialog.connect_closed(move |_| {
            closed.set(true);
            if typed.get() { save() }
            if typed_command.get() { keep(true) } else if typed_writer.get() { keep(false) }
            // What a choice still lacks was not said over the row that asks for it: it is said now, behind.
            let lacks = Transcriber::load(&data).service_lacks(&data).or_else(|| By::load(&data).lacks(&data)).map(t);
            if let Some(why) = lacks.or_else(|| writer::unreachable_here(&By::load(&data))) { say(&why) }
        });
    }
    // A choice made in the menu is the last word: a command typed before it and never entered does not take it back.
    let (k, typed) = (keep.clone(), typed_command.clone()); who.connect_selected_notify(move |_| { typed.set(false); k(false) });
    let k = { let (keep, typed) = (keep.clone(), typed_writer.clone()); Rc::new(move || { typed.set(false); keep(false) }) };
    let k2 = k.clone(); key.connect_apply(move |_| k2());
    for row in [&model, &claude_model, &address] { let k2 = k.clone(); row.connect_apply(move |_| k2()); }
    { let (keep, typed) = (keep.clone(), typed_command.clone()); command.connect_apply(move |_| { typed.set(false); keep(true) }); }

    let (known, words) = ui.store.borrow().as_ref().map(|s| (s.known_voices(), s.words_put_right())).unwrap_or_default();
    let kept = adw::PreferencesGroup::builder().title(t("What Elg remembers"))
        .description(if known.is_empty() && words.is_empty() { t("Nothing yet. Name a speaker or correct a word in a meeting, and Elg remembers it.") }
            else { t("People you have named are recognised in later meetings, and a word you corrected is written your way from then on. Of a voice, Elg keeps a list of numbers that describe it, not audio.") }).build();
    let remembered = |title: &str, about: &str, forget: Box<dyn Fn(&Ui) -> bool>| {
        let row = adw::ActionRow::builder().title(title).subtitle(about).use_markup(false).build();
        let button = gtk::Button::builder().label(t("Forget")).valign(gtk::Align::Center).css_classes(["flat"]).build();
        let (u, g, r) = (ui.clone(), kept.clone(), row.clone());
        button.connect_clicked(move |_| if forget(&u) { g.remove(&r) });
        row.add_suffix(&button);
        kept.add(&row);
    };
    for name in known { remembered(&name.clone(), &t("Voice"), Box::new(move |u| u.with(|s| s.forget_voice(&name)).is_some())) }
    for word in words { remembered(&word.right, &fill("Heard as {word}", &[("word", &word.heard)]), Box::new(move |u| u.with(|s| s.forget_word(&word.heard)).is_some())) }
    let last = adw::PreferencesGroup::new();
    last.add(&more);
    for group in [&leaves, &hearing, &starting, &notes, &kept, &work, &app, &last] { page.add(group) }
    dialog.add(&page);
    // What the keyboard is on is shown with room for the row after it: at the very edge, the next cannot be seen.
    // GTK brings a row just inside the edge by itself, and would bring it back there, so that is left to these lines.
    let mut inner = page.first_child();
    while let Some(widget) = inner {
        if let Some(viewport) = widget.downcast_ref::<gtk::Viewport>() { viewport.set_scroll_to_focus(false); break }
        inner = widget.first_child();
    }
    let win = ui.win.clone();
    dialog.connect_focus_widget_notify(move |d| {
        let Some(on) = d.focus().filter(|_| win.gets_focus_visible()) else { return };
        let Some(viewport) = on.ancestor(gtk::Viewport::static_type()).and_downcast::<gtk::Viewport>() else { return };
        let (Some(place), Some(scroll)) = (viewport.child().and_then(|content| on.compute_bounds(&content)), viewport.vadjustment()) else { return };
        scroll.clamp_page(f64::from(place.y()) - NEXT_ROW, f64::from(place.y() + place.height()) + NEXT_ROW);
    });
    dialog.present(Some(&ui.win));
}
