//! Settings: where the vault is, how meetings are transcribed, and the
//! voices the app remembers.  Changes are kept as they are made and used
//! from the next time a recording starts.
use elg_core::editing::Style;
use elg_core::words::{fill, t};
use crate::{load_config, Ui};
use adw::prelude::*;
use gtk::glib;
use elg_core::Transcriber;
use std::rc::Rc;

pub fn open(ui: &Rc<Ui>) {
    let data = glib::user_data_dir().join("elg");
    let now = Transcriber::load(&data);
    let dialog = adw::PreferencesDialog::builder().title(t("Settings")).build();
    // What is said about a setting is said here, on top, and not in the window behind.
    // Once the window is closed, what is left to say goes to the window behind.
    let (over, behind, closed) = (dialog.clone(), ui.clone(), Rc::new(std::cell::Cell::new(false)));
    let shut = closed.clone();
    let say = Rc::new(move |text: &str| if shut.get() { behind.toast(text) } else { over.add_toast(adw::Toast::new(text)) });
    let page = adw::PreferencesPage::new();

    let group = adw::PreferencesGroup::builder().title(t("Vault")).build();
    let where_ = ui.store.borrow().as_ref().map(|s| s.vault().display().to_string()).unwrap_or_else(|| t("Not chosen yet"));
    let vault = adw::ActionRow::builder().title(t("Obsidian vault folder")).subtitle(where_).build();
    let change = gtk::Button::builder().label(t("Change…")).valign(gtk::Align::Center).css_classes(["flat"]).build();
    let (u, d) = (ui.clone(), dialog.clone());
    change.connect_clicked(move |_| { d.close(); u.choose_vault() });
    vault.add_suffix(&change);
    group.add(&vault);
    let questions = adw::EntryRow::builder().title(fill("Questions and answers: a folder in the vault ({folder} if left empty)", &[("folder", &elg_core::questions::QUESTIONS_DIR)]))
        .use_markup(false).text(&now.questions_folder).show_apply_button(true).build();
    group.add(&questions);
    page.add(&group);

    let group = adw::PreferencesGroup::builder().title(t("Appearance")).build();
    let colours = adw::ComboRow::builder().title(t("Colours")).subtitle(t("Light or dark follows the computer."))
        .model(&gtk::StringList::new(&["Elg", t("This computer").as_str()])).selected((now.colours == "computer") as u32).build();
    group.add(&colours);
    // The language is part of the look: the file the assistant can change too, and the app follows.
    let look = elg_core::look::Look::load(&data).0;
    let known = elg_core::words::available(&data);
    let mut spoken = vec![t("Follow the system")];
    spoken.extend(known.iter().map(|(_, name)| name.clone()));
    let refs: Vec<&str> = spoken.iter().map(String::as_str).collect();
    let language = adw::ComboRow::builder().title(t("Language of the interface")).subtitle(t("From the next time Elg starts."))
        .model(&gtk::StringList::new(&refs)).selected(known.iter().position(|(code, _)| *code == look.language).map_or(0, |at| at as u32 + 1)).build();
    group.add(&language);
    let (d, said) = (data.clone(), say.clone());
    language.connect_selected_notify(move |row| {
        let code = match row.selected() as usize { 0 => String::new(), at => known.get(at - 1).map(|(code, _)| code.clone()).unwrap_or_default() };
        // Read again, so that what was changed elsewhere meanwhile is kept.
        let look = elg_core::look::Look { language: code, ..elg_core::look::Look::load(&d).0 };
        if let Err(e) = look.save(&d) { said(&fill("The setting wasn't saved. ({e})", &[("e", &e)])) }
    });
    page.add(&group);

    let group = adw::PreferencesGroup::builder().title(t("Writing")).build();
    let styles = Style::ALL.map(|(_, _, name)| name);
    let editor = adw::ComboRow::builder().title(t("Keys in the notes")).subtitle(t("The keys you're used to from another editor."))
        .model(&gtk::StringList::new(&styles)).selected(Style::ALL.iter().position(|s| s.1 == now.editor).unwrap_or(0) as u32).build();
    group.add(&editor);
    page.add(&group);

    let group = adw::PreferencesGroup::builder().title(t("Transcription")).description(t("Used from the next time a recording starts.")).build();
    let languages = adw::EntryRow::builder().title(t("Languages spoken, e.g. English, Norwegian (any if left empty)")).text(elg_core::engine::languages_shown(&now.languages)).show_apply_button(true).build();
    let mut names = vec![t("System default")];
    names.extend(elg_core::engine::inputs());
    if !now.microphone.is_empty() && !names.iter().any(|n| n.to_lowercase().contains(&now.microphone.to_lowercase())) { names.push(now.microphone.clone()) }
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let picked = if now.microphone.is_empty() { 0 } else { names.iter().position(|n| n.to_lowercase().contains(&now.microphone.to_lowercase())).unwrap_or(0) };
    let microphone = adw::ComboRow::builder().title(t("Microphone")).model(&gtk::StringList::new(&refs)).selected(picked as u32).build();
    let listen = adw::SwitchRow::builder().title(t("Transcribe the other people")).subtitle(t("Listens to what the computer plays. When it's off, only your microphone is heard.")).active(now.system_audio != "off").build();
    let apart = adw::SwitchRow::builder().title(t("Tell the other speakers apart")).subtitle(t("Tells them apart by voice. Turn it off for one-to-one calls.")).active(now.tell_speakers_apart).build();
    let room = adw::SwitchRow::builder().title(t("Everyone is in the room")).subtitle(t("Tells apart the voices around this computer, not only those on the call. Name your own voice once.")).active(now.in_room).build();
    let echo = adw::SwitchRow::builder().title(t("Cancel echo")).subtitle(t("On loudspeakers, keeps the others' voices out of your own lines. Does nothing with headphones.")).active(now.echo_cancelling).build();
    let noise = adw::SwitchRow::builder().title(t("Remove background noise")).subtitle(t("Rarely needed: the speech model copes with noise by itself.")).active(now.noise_removal).build();
    // Who turns speech into text: the models on this computer unless the user says otherwise.
    let by_service = adw::ComboRow::builder().title(t("Speech is turned into text by"))
        .model(&gtk::StringList::new(&[t("This computer").as_str(), t("OpenAI, or a service like it").as_str()])).selected(if now.local() { 0 } else { 1 }).build();
    let service_about = adw::ActionRow::builder().title(t("What is said is sent to the service"))
        .subtitle(t("Each piece of speech, yours and the others', is sent to the service as it is said, under your own account and key. Nothing is kept here as audio. Voices are still told apart on this computer.")).build();
    let service_key = adw::PasswordEntryRow::builder().title(if elg_core::engine::has_speech_key(&data) { t("API key (one is kept; type to replace it)") } else { t("API key") }).show_apply_button(true).build();
    let service_model = adw::EntryRow::builder().title(t("Model, e.g. gpt-4o-transcribe")).text(&now.service_model).show_apply_button(true).build();
    let service_address = adw::EntryRow::builder().title(t("Address, if not OpenAI itself")).text(&now.service_address).show_apply_button(true).build();
    for row in [languages.upcast_ref::<gtk::Widget>(), microphone.upcast_ref(), listen.upcast_ref(), apart.upcast_ref(), room.upcast_ref(), echo.upcast_ref(), noise.upcast_ref(),
        by_service.upcast_ref(), service_about.upcast_ref(), service_key.upcast_ref(), service_model.upcast_ref(), service_address.upcast_ref()] { group.add(row) }
    for row in [service_about.upcast_ref::<gtk::Widget>(), service_key.upcast_ref(), service_model.upcast_ref(), service_address.upcast_ref()] { row.set_visible(!now.local()) }
    page.add(&group);

    let group = adw::PreferencesGroup::builder().title(t("Starting a meeting")).build();
    let calendar = adw::EntryRow::builder().title(t("Calendar: an .ics file, or its private address")).text(&now.calendar).show_apply_button(true).build();
    let offer = adw::SwitchRow::builder().title(t("Offer to take notes when a call starts")).subtitle(t("When another app starts using the microphone. Nothing is recorded until you say so.")).active(now.offer_on_call).build();
    let at_once = adw::SwitchRow::builder().title(t("Listen as soon as a meeting opens")).subtitle(t("When it's off, you have time to write the agenda and let everyone arrive, and Elg listens when you press Start.")).active(now.auto_start).build();
    group.add(&at_once); group.add(&calendar); group.add(&offer);
    group.add(&adw::ActionRow::builder().title(t("About the calendar")).subtitle(t("A new meeting takes its title and people from the event that is on. Elg only downloads from an address; nothing about your meetings is sent.")).build());
    page.add(&group);

    let group = adw::PreferencesGroup::builder().title(t("Updates")).build();
    let updates = adw::SwitchRow::builder().title(t("Ask once a day whether there's a newer version")).subtitle(t("Elg asks GitHub, and the question carries nothing of yours. When there is one, the home screen says so.")).active(now.ask_for_updates).build();
    group.add(&updates);
    page.add(&group);

    let save = {
        let (ui, data, names) = (ui.clone(), data.clone(), names.clone());
        let (editor, colours, questions, calendar, offer, at_once, updates) = (editor.clone(), colours.clone(), questions.clone(), calendar.clone(), offer.clone(), at_once.clone(), updates.clone());
        let (by_service, service_about, service_key, service_model, service_address) = (by_service.clone(), service_about.clone(), service_key.clone(), service_model.clone(), service_address.clone());
        let (languages, microphone, listen, apart, room, echo, noise) = (languages.clone(), microphone.clone(), listen.clone(), apart.clone(), room.clone(), echo.clone(), noise.clone());
    let say_here = say.clone();
        let kept = now.clone();
        Rc::new(move || {
            // Names are as good as codes ("Norwegian, English"); what is neither is said, not dropped in silence.
            let (spoken, not) = elg_core::engine::languages_from(&languages.text());
            if !not.is_empty() { say_here(&fill("{words}? New to me. Try English, Norwegian, or en, no.", &[("words", &not.join(", "))])) }
            // The field shows what was kept, so a word that was not taken is told of once and is gone.
            let shown = elg_core::engine::languages_shown(&spoken);
            if languages.text() != shown { languages.set_text(&shown) }
            let t = Transcriber {
                languages: spoken.clone(),
                model: kept.model.clone(),
                microphone: match microphone.selected() as usize { 0 => String::new(), i => names.get(i).cloned().unwrap_or_default() },
                system_audio: if !listen.is_active() { "off".into() } else if kept.system_audio == "off" { String::new() } else { kept.system_audio.clone() },
                tell_speakers_apart: apart.is_active(), in_room: room.is_active(), echo_cancelling: echo.is_active(), noise_removal: noise.is_active(), auto_start: at_once.is_active(), questions_folder: questions.text().trim().to_string(), questions_declined: kept.questions_declined,
                colours: if colours.selected() == 1 { "computer".into() } else { String::new() },
                editor: Style::ALL[editor.selected() as usize].1.into(),
                calendar: calendar.text().trim().to_string(), offer_on_call: offer.is_active(), ask_for_updates: updates.is_active(),
                service: if by_service.selected() == 1 { "openai".into() } else { String::new() },
                service_model: service_model.text().trim().to_string(), service_address: service_address.text().trim().to_string(),
            };
            for row in [service_about.upcast_ref::<gtk::Widget>(), service_key.upcast_ref(), service_model.upcast_ref(), service_address.upcast_ref()] { row.set_visible(!t.local()) }
            if let Err(e) = t.save(&data) { say_here(&fill("The setting wasn't saved. ({e})", &[("e", &e)])); return }
            crate::colours::wear();
            crate::editing::follow(&ui);
            let typed = service_key.text();
            if !typed.is_empty() {
                match elg_core::engine::set_speech_key(&data, &typed) {
                    Ok(()) => { service_key.set_text(""); service_key.set_title(&elg_core::words::t("API key (one is kept; type to replace it)")) }
                    Err(e) => { say_here(&elg_core::words::t(&e.to_string())); return }
                }
            }
            if let Some(why) = t.service_lacks(&data) { say_here(&elg_core::words::t(why)) }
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
    for row in [&at_once, &offer, &updates, &listen, &apart, &room, &echo, &noise] { let s = save.clone(); row.connect_active_notify(move |_| s()); }

    // Who writes the notes: the model on this computer unless the user says otherwise.
    let by = elg_core::writer::By::load(&data);
    let group = adw::PreferencesGroup::builder().title(t("Written notes")).build();
    const KINDS: [&str; 4] = ["", "anthropic", "openai", "command"];
    let who = adw::ComboRow::builder().title(t("Notes are written by"))
        .model(&gtk::StringList::new(&[t("This computer").as_str(), t("Claude (Anthropic API)").as_str(), t("OpenAI, or a service like it").as_str(), t("A command of my own").as_str()]))
        .selected(KINDS.iter().position(|k| *k == by.by).unwrap_or(0) as u32).build();
    let about = adw::ActionRow::new();
    let has_key = !elg_core::writer::key(&data).is_empty();
    let key = adw::PasswordEntryRow::builder().title(if has_key { t("API key (one is kept; type to replace it)") } else { t("API key") }).show_apply_button(true).build();
    let model = adw::EntryRow::builder().text(&by.model).show_apply_button(true).build();
    let address = adw::EntryRow::builder().title(t("Address, if not OpenAI itself, e.g. http://localhost:11434/v1")).text(&by.address).show_apply_button(true).build();
    let command = adw::EntryRow::builder().title(t("Command: reads the request, prints the notes, e.g. claude -p")).text(&by.command).show_apply_button(true).build();
    for row in [who.upcast_ref::<gtk::Widget>(), about.upcast_ref(), key.upcast_ref(), model.upcast_ref(), address.upcast_ref(), command.upcast_ref()] { group.add(row) }
    page.add(&group);
    let show = {
        let (who, about, key, model, address, command) = (who.clone(), about.clone(), key.clone(), model.clone(), address.clone(), command.clone());
        Rc::new(move || {
            let kind = KINDS[who.selected() as usize % 4];
            key.set_visible(kind == "anthropic" || kind == "openai");
            model.set_visible(kind == "anthropic" || kind == "openai");
            model.set_title(&if kind == "anthropic" { fill("Model ({model} if left empty)", &[("model", &elg_core::writer::CLAUDE)]) } else { t("Model, as the provider names it") });
            address.set_visible(kind == "openai");
            command.set_visible(kind == "command");
            about.set_title(&match kind { "" => t("Nothing leaves this computer"), "command" => t("Your command is given the meeting"), _ => t("The meeting is sent to the provider") });
            about.set_subtitle(&match kind {
                "" => t("A model on this computer writes the notes: about a minute for a short meeting, a few for a long one."),
                "command" => t("When a meeting's notes are written, its notes and transcript are handed to the command. Where they go from there is up to the command."),
                _ => t("When a meeting's notes are written, its notes and transcript are sent to the provider, under your own account and key. Audio is never sent, and nothing else is. This needs an API key, which is separate from a chat subscription."),
            });
        })
    };
    show();
    let keep = {
        let (ui, data, show) = (ui.clone(), data.clone(), show.clone());
        let (who, key, model, address, command) = (who.clone(), key.clone(), model.clone(), address.clone(), command.clone());
        Rc::new(move || {
            show();
            let by = elg_core::writer::By { by: KINDS[who.selected() as usize % 4].into(), model: model.text().trim().into(), address: address.text().trim().into(), command: command.text().trim().into() };
            if let Err(e) = by.save(&data) { say(&fill("The setting wasn't saved. ({e})", &[("e", &e)])); return }
            let typed = key.text();
            if !typed.is_empty() {
                match elg_core::writer::set_key(&data, &typed) {
                    Ok(()) => { key.set_text(""); key.set_title(&t("API key (one is kept; type to replace it)")) }
                    Err(e) => { say(&t(&e.to_string())); return }
                }
            }
            if let Some(why) = by.lacks(&data) { say(&t(why)) }
            ui.refresh();
        })
    };
    let typed_writer = Rc::new(std::cell::Cell::new(false));
    for row in [&model, &address, &command] { let t = typed_writer.clone(); row.connect_changed(move |_| t.set(true)); }
    { let t = typed_writer.clone(); key.connect_changed(move |_| t.set(true)); }
    {
        let (save, keep, typed, typed_writer, closed) = (save.clone(), keep.clone(), typed.clone(), typed_writer.clone(), closed.clone());
        dialog.connect_closed(move |_| {
            closed.set(true);
            if typed.get() { save() }
            if typed_writer.get() { keep() }
        });
    }
    let k = keep.clone(); who.connect_selected_notify(move |_| k());
    let k = { let (keep, typed) = (keep.clone(), typed_writer.clone()); Rc::new(move || { typed.set(false); keep() }) };
    let k2 = k.clone(); key.connect_apply(move |_| k2());
    for row in [&model, &address, &command] { let k2 = k.clone(); row.connect_apply(move |_| k2()); }

    let group = adw::PreferencesGroup::builder().title(t("Voices Elg remembers"))
        .description(t("People you have named are recognised in later meetings. What is kept is a list of numbers describing the voice, not audio.")).build();
    let known = ui.store.borrow().as_ref().map(|s| s.known_voices()).unwrap_or_default();
    if known.is_empty() { group.add(&adw::ActionRow::builder().title(t("Nobody yet")).subtitle(t("Name a speaker in a meeting and their voice is remembered.")).build()) }
    for name in known {
        let row = adw::ActionRow::builder().title(&name).build();
        let forget = gtk::Button::builder().label(t("Forget")).valign(gtk::Align::Center).css_classes(["flat"]).build();
        let (u, g, r) = (ui.clone(), group.clone(), row.clone());
        forget.connect_clicked(move |_| { if u.with(|s| s.forget_voice(&name)).is_some() { g.remove(&r) } });
        row.add_suffix(&forget);
        group.add(&row);
    }
    page.add(&group);
    dialog.add(&page);
    dialog.present(Some(&ui.win));
}
