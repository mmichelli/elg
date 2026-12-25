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

    // First what nobody can see for themselves, said anew whenever a setting below changes it.
    let leaves = adw::PreferencesGroup::builder().title(t("What leaves this computer")).build();
    let tell = { let (leaves, data) = (leaves.clone(), data.clone()); Rc::new(move || leaves.set_description(Some(&glib::markup_escape_text(&elg_core::leaves::lines(&Transcriber::load(&data), &elg_core::writer::By::load(&data)).join("\n"))))) };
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
    let questions = adw::EntryRow::builder().title(fill("Questions and answers: a folder inside it ({folder} if left empty)", &[("folder", &elg_core::questions::QUESTIONS_DIR)]))
        .use_markup(false).text(&now.questions_folder).show_apply_button(true).build();
    notes.add(&questions);

    let looks = adw::PreferencesGroup::builder().title(t("Appearance")).build();
    let colours = adw::ComboRow::builder().title(t("Colours")).subtitle(t("Light or dark follows the computer."))
        .model(&gtk::StringList::new(&["Elg", t("This computer").as_str()])).selected((now.colours == "computer") as u32).build();
    looks.add(&colours);
    // The language is part of the look: the file the assistant can change too, and the app follows.
    let look = elg_core::look::Look::load(&data).0;
    let known = elg_core::words::available(&data);
    let mut spoken = vec![t("The computer's language")];
    spoken.extend(known.iter().map(|(_, name)| name.clone()));
    let refs: Vec<&str> = spoken.iter().map(String::as_str).collect();
    let language = adw::ComboRow::builder().title(t("Elg's language")).subtitle(t("From the next time Elg starts."))
        .model(&gtk::StringList::new(&refs)).selected(known.iter().position(|(code, _)| *code == look.language).map_or(0, |at| at as u32 + 1)).build();
    looks.add(&language);
    let (d, said) = (data.clone(), say.clone());
    language.connect_selected_notify(move |row| {
        let code = match row.selected() as usize { 0 => String::new(), at => known.get(at - 1).map(|(code, _)| code.clone()).unwrap_or_default() };
        // Read again, so that what was changed elsewhere meanwhile is kept.
        let look = elg_core::look::Look { language: code, ..elg_core::look::Look::load(&d).0 };
        if let Err(e) = look.save(&d) { said(&fill("The setting wasn't saved. ({e})", &[("e", &e)])) }
    });

    let styles = Style::ALL.map(|(_, _, name)| name);
    let editor = adw::ComboRow::builder().title(t("Keys in the notes"))
        .model(&gtk::StringList::new(&styles)).selected(Style::ALL.iter().position(|s| s.1 == now.editor).unwrap_or(0) as u32).build();
    looks.add(&editor);

    let hearing = adw::PreferencesGroup::builder().title(t("Transcription")).description(t("Used from the next time you press Start.")).build();
    let languages = adw::EntryRow::builder().title(t("Languages spoken, e.g. English, Norwegian (any if left empty)")).text(elg_core::engine::languages_shown(&now.languages)).show_apply_button(true).build();
    let mut names = vec![t("System default")];
    names.extend(elg_core::engine::inputs());
    if !now.microphone.is_empty() && !names.iter().any(|n| n.to_lowercase().contains(&now.microphone.to_lowercase())) { names.push(now.microphone.clone()) }
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let picked = if now.microphone.is_empty() { 0 } else { names.iter().position(|n| n.to_lowercase().contains(&now.microphone.to_lowercase())).unwrap_or(0) };
    let microphone = adw::ComboRow::builder().title(t("Microphone")).model(&gtk::StringList::new(&refs)).selected(picked as u32).build();
    let listen = adw::SwitchRow::builder().title(t("Transcribe the other people")).subtitle(t("Listens to what the computer plays.")).active(now.system_audio != "off").build();
    let apart = adw::SwitchRow::builder().title(t("Tell the other speakers apart")).subtitle(t("Turn it off for one-to-one calls.")).active(now.tell_speakers_apart).build();
    // Who turns speech into text: the models on this computer unless the user says otherwise.
    let by_service = adw::ComboRow::builder().title(t("Meetings are transcribed by"))
        .model(&gtk::StringList::new(&[t("This computer").as_str(), t("OpenAI or similar").as_str()])).selected(if now.local() { 0 } else { 1 }).build();
    let service_about = adw::ActionRow::builder().title(t("What is said is sent to the service"))
        .subtitle(t("Each piece of speech, yours and the others', is sent to the service as it is said, under your own account and key. Nothing is kept here as audio. Voices are still told apart on this computer.")).build();
    let service_key = adw::PasswordEntryRow::builder().title(if elg_core::engine::has_speech_key(&data) { t("API key (one is saved; type to replace it)") } else { t("API key") }).show_apply_button(true).build();
    let service_model = adw::EntryRow::builder().title(t("Model, e.g. gpt-4o-transcribe")).text(&now.service_model).show_apply_button(true).build();
    let service_address = adw::EntryRow::builder().title(t("Address, if not OpenAI itself")).text(&now.service_address).show_apply_button(true).build();
    for row in [languages.upcast_ref::<gtk::Widget>(), microphone.upcast_ref(), listen.upcast_ref(), apart.upcast_ref()] { hearing.add(row) }
    let work = adw::PreferencesGroup::builder().title(t("Who does the work")).build();
    for row in [by_service.upcast_ref::<gtk::Widget>(), service_about.upcast_ref(), service_key.upcast_ref(), service_model.upcast_ref(), service_address.upcast_ref()] { work.add(row) }
    for row in [service_about.upcast_ref::<gtk::Widget>(), service_key.upcast_ref(), service_model.upcast_ref(), service_address.upcast_ref()] { row.set_visible(!now.local()) }

    let starting = adw::PreferencesGroup::builder().title(t("Starting a meeting")).description(t("With a calendar, a new meeting takes its title and people from the event that is on. Whoever has a calendar's private address can read that calendar, so Elg keeps the address on this computer.")).build();
    let calendar = adw::EntryRow::builder().title(t("Calendar: an .ics file, or its private address")).text(&now.calendar).show_apply_button(true).build();
    let offer = adw::SwitchRow::builder().title(t("Offer to take notes when a call starts")).subtitle(t("When another app starts using the microphone. Elg doesn't listen until you say so.")).active(now.offer_on_call).build();
    let at_once = adw::SwitchRow::builder().title(t("Listen as soon as a meeting opens")).subtitle(t("When it's off, Elg waits for you to press Start.")).active(now.auto_start).build();
    starting.add(&at_once); starting.add(&calendar);
    // Where Elg cannot tell that a call has started, the row says why in place of a switch that would do nothing.
    if elg_core::calls::can_tell() { starting.add(&offer) }
    else { starting.add(&adw::ActionRow::builder().title(offer.title()).subtitle(elg_core::calls::cannot_tell()).subtitle_selectable(true).build()) }

    let newer = adw::PreferencesGroup::builder().title(t("Updates")).build();
    let updates = adw::SwitchRow::builder().title(t("Ask once a day whether there's a newer version")).subtitle(t("Elg asks GitHub, and sends nothing about you or your meetings.")).active(now.ask_for_updates).build();
    newer.add(&updates);

    let save = {
        let (ui, data, names) = (ui.clone(), data.clone(), names.clone());
        let (editor, colours, questions, calendar, offer, at_once, updates) = (editor.clone(), colours.clone(), questions.clone(), calendar.clone(), offer.clone(), at_once.clone(), updates.clone());
        let (by_service, service_about, service_key, service_model, service_address) = (by_service.clone(), service_about.clone(), service_key.clone(), service_model.clone(), service_address.clone());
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
            for row in [service_about.upcast_ref::<gtk::Widget>(), service_key.upcast_ref(), service_model.upcast_ref(), service_address.upcast_ref()] { row.set_visible(!t.local()) }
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
            if let Some(why) = t.service_lacks(&data) { say_here(&elg_core::words::t(why)) }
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

    // Who writes the notes: the model on this computer unless the user says otherwise.
    let by = elg_core::writer::By::load(&data);
    const KINDS: [&str; 4] = ["", "anthropic", "openai", "command"];
    let who = adw::ComboRow::builder().title(t("Notes are written by"))
        .model(&gtk::StringList::new(&[t("This computer").as_str(), t("Claude (Anthropic API)").as_str(), t("OpenAI or similar").as_str(), t("A command of my own").as_str()]))
        .selected(KINDS.iter().position(|k| *k == by.by).unwrap_or(0) as u32).build();
    let about = adw::ActionRow::new();
    let has_key = !elg_core::writer::key(&data).is_empty();
    let key = adw::PasswordEntryRow::builder().title(if has_key { t("API key (one is saved; type to replace it)") } else { t("API key") }).show_apply_button(true).build();
    let model = adw::EntryRow::builder().text(&by.model).show_apply_button(true).build();
    let address = adw::EntryRow::builder().title(t("Address, if not OpenAI itself, e.g. http://localhost:11434/v1")).text(&by.address).show_apply_button(true).build();
    let command = adw::EntryRow::builder().title(t("Command: reads the request, prints the notes, e.g. claude -p")).text(&by.command).show_apply_button(true).build();
    for row in [who.upcast_ref::<gtk::Widget>(), about.upcast_ref(), key.upcast_ref(), model.upcast_ref(), address.upcast_ref(), command.upcast_ref()] { work.add(row) }
    let show = {
        let (who, about, key, model, address, command) = (who.clone(), about.clone(), key.clone(), model.clone(), address.clone(), command.clone());
        Rc::new(move || {
            let kind = KINDS[who.selected() as usize % 4];
            key.set_visible(kind == "anthropic" || kind == "openai");
            model.set_visible(kind == "anthropic" || kind == "openai");
            model.set_title(&if kind == "anthropic" { fill("Model ({model} if left empty)", &[("model", &elg_core::writer::CLAUDE)]) } else { t("Model, as the service names it") });
            address.set_visible(kind == "openai");
            command.set_visible(kind == "command");
            // That the notes are written here, and nothing leaves, is the first line of the page.
            about.set_visible(!kind.is_empty());
            about.set_title(&if kind == "command" { t("Your command receives the meeting") } else { t("The meeting is sent to the service") });
            about.set_subtitle(&if kind == "command" { t("When a meeting's notes are written, its notes and transcript are handed to the command. Where they go from there is up to the command.") }
                else { t("When a meeting's notes are written, its notes and transcript are sent to the service, under your own account and key. Nothing else is sent, and never audio. This needs an API key, which is separate from a chat subscription.") });
        })
    };
    show();
    let keep = {
        let (ui, data, show, tell) = (ui.clone(), data.clone(), show.clone(), tell.clone());
        let (who, key, model, address, command) = (who.clone(), key.clone(), model.clone(), address.clone(), command.clone());
        Rc::new(move || {
            show();
            let by = elg_core::writer::By { by: KINDS[who.selected() as usize % 4].into(), model: model.text().trim().into(), address: address.text().trim().into(), command: command.text().trim().into() };
            if let Err(e) = by.save(&data) { say(&fill("The setting wasn't saved. ({e})", &[("e", &e)])); return }
            tell();
            let typed = key.text();
            if !typed.is_empty() {
                match elg_core::writer::set_key(&data, &typed) {
                    Ok(()) => { key.set_text(""); key.set_title(&t("API key (one is saved; type to replace it)")) }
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

    let kept = adw::PreferencesGroup::builder().title(t("What Elg remembers"))
        .description(t("People you have named are recognised in later meetings. What is kept is a list of numbers describing the voice, not audio.")).build();
    let (known, words) = ui.store.borrow().as_ref().map(|s| (s.known_voices(), s.words_put_right())).unwrap_or_default();
    if known.is_empty() && words.is_empty() { kept.add(&adw::ActionRow::builder().title(t("Nothing yet")).subtitle(t("Name a speaker or correct a word in a meeting, and Elg remembers it.")).build()) }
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
    for group in [&leaves, &hearing, &starting, &notes, &kept, &looks, &work, &newer] { page.add(group) }
    dialog.add(&page);
    dialog.present(Some(&ui.win));
}
