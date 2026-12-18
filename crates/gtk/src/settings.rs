//! Settings: where the vault is, how meetings are transcribed, and the
//! voices the app remembers.  Changes are kept as they are made and used
//! from the next time a recording starts.
use elg_core::editing::Style;
use crate::{load_config, Ui};
use adw::prelude::*;
use gtk::glib;
use elg_core::Transcriber;
use std::rc::Rc;

pub fn open(ui: &Rc<Ui>) {
    let data = glib::user_data_dir().join("elg");
    let now = Transcriber::load(&data);
    let dialog = adw::PreferencesDialog::builder().title("Settings").build();
    // What is said about a setting is said here, on top, and not in the window behind.
    let over = dialog.clone();
    let say = Rc::new(move |text: &str| over.add_toast(adw::Toast::new(text)));
    let page = adw::PreferencesPage::new();

    let group = adw::PreferencesGroup::builder().title("Vault").build();
    let where_ = ui.store.borrow().as_ref().map(|s| s.vault().display().to_string()).unwrap_or_else(|| "Not chosen yet".into());
    let vault = adw::ActionRow::builder().title("Obsidian vault folder").subtitle(where_).build();
    let change = gtk::Button::builder().label("Change…").valign(gtk::Align::Center).css_classes(["flat"]).build();
    let (u, d) = (ui.clone(), dialog.clone());
    change.connect_clicked(move |_| { d.close(); u.choose_vault() });
    vault.add_suffix(&change);
    group.add(&vault);
    let questions = adw::EntryRow::builder().title(format!("Questions and answers: a folder in the vault (empty for {})", elg_core::questions::QUESTIONS_DIR).as_str())
        .use_markup(false).text(&now.questions_folder).show_apply_button(true).build();
    group.add(&questions);
    page.add(&group);

    let group = adw::PreferencesGroup::builder().title("Appearance").build();
    let colours = adw::ComboRow::builder().title("Colours").subtitle("Light or dark follows the computer.")
        .model(&gtk::StringList::new(&["Elg", "This computer"])).selected((now.colours == "computer") as u32).build();
    group.add(&colours);
    page.add(&group);

    let group = adw::PreferencesGroup::builder().title("Writing").build();
    let styles = Style::ALL.map(|(_, _, name)| name);
    let editor = adw::ComboRow::builder().title("Keys in the notes").subtitle("The keys your hands know from another editor.")
        .model(&gtk::StringList::new(&styles)).selected(Style::ALL.iter().position(|s| s.1 == now.editor).unwrap_or(0) as u32).build();
    group.add(&editor);
    page.add(&group);

    let group = adw::PreferencesGroup::builder().title("Transcription").description("Used from the next time a recording starts.").build();
    let languages = adw::EntryRow::builder().title("Languages spoken, e.g. English, Norwegian (empty for any)").text(elg_core::engine::languages_shown(&now.languages)).show_apply_button(true).build();
    let mut names = vec!["System default".to_string()];
    names.extend(elg_core::engine::inputs());
    if !now.microphone.is_empty() && !names.iter().any(|n| n.to_lowercase().contains(&now.microphone.to_lowercase())) { names.push(now.microphone.clone()) }
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let picked = if now.microphone.is_empty() { 0 } else { names.iter().position(|n| n.to_lowercase().contains(&now.microphone.to_lowercase())).unwrap_or(0) };
    let microphone = adw::ComboRow::builder().title("Microphone").model(&gtk::StringList::new(&refs)).selected(picked as u32).build();
    let listen = adw::SwitchRow::builder().title("Transcribe the other people").subtitle("Listens to what the computer plays. Off: only your microphone.").active(now.system_audio != "off").build();
    let apart = adw::SwitchRow::builder().title("Tell the other speakers apart").subtitle("By voice. Turn off for one-to-one calls.").active(now.tell_speakers_apart).build();
    let room = adw::SwitchRow::builder().title("Everyone is in the room").subtitle("Tells apart the voices around this computer, not only those on the call. Name your own voice once.").active(now.in_room).build();
    let echo = adw::SwitchRow::builder().title("Cancel echo").subtitle("On loudspeakers, keeps the others' voices out of your own lines. Does nothing with headphones.").active(now.echo_cancelling).build();
    let noise = adw::SwitchRow::builder().title("Remove background noise").subtitle("Rarely needed: the speech model copes with noise by itself.").active(now.noise_removal).build();
    // Who turns speech into text: the models on this computer unless the user says otherwise.
    let by_service = adw::ComboRow::builder().title("Speech is turned into text by")
        .model(&gtk::StringList::new(&["This computer", "OpenAI, or a service like it"])).selected(if now.local() { 0 } else { 1 }).build();
    let service_about = adw::ActionRow::builder().title("What is said is sent to the service")
        .subtitle("Each piece of speech, yours and the others', is sent to the service as it is said, under your own account and key. Nothing is kept here as audio. Voices are still told apart on this computer.").build();
    let service_key = adw::PasswordEntryRow::builder().title(if elg_core::engine::has_speech_key(&data) { "API key (one is kept; type to replace it)" } else { "API key" }).show_apply_button(true).build();
    let service_model = adw::EntryRow::builder().title("Model, e.g. gpt-4o-transcribe").text(&now.service_model).show_apply_button(true).build();
    let service_address = adw::EntryRow::builder().title("Address, if not OpenAI itself").text(&now.service_address).show_apply_button(true).build();
    for row in [languages.upcast_ref::<gtk::Widget>(), microphone.upcast_ref(), listen.upcast_ref(), apart.upcast_ref(), room.upcast_ref(), echo.upcast_ref(), noise.upcast_ref(),
        by_service.upcast_ref(), service_about.upcast_ref(), service_key.upcast_ref(), service_model.upcast_ref(), service_address.upcast_ref()] { group.add(row) }
    for row in [service_about.upcast_ref::<gtk::Widget>(), service_key.upcast_ref(), service_model.upcast_ref(), service_address.upcast_ref()] { row.set_visible(!now.local()) }
    page.add(&group);

    let group = adw::PreferencesGroup::builder().title("Starting a meeting").build();
    let calendar = adw::EntryRow::builder().title("Calendar: an .ics file, or its private address").text(&now.calendar).show_apply_button(true).build();
    let offer = adw::SwitchRow::builder().title("Offer to take notes when a call starts").subtitle("When another app starts using the microphone. Nothing is recorded until you say so.").active(now.offer_on_call).build();
    let at_once = adw::SwitchRow::builder().title("Listen as soon as a meeting opens").subtitle("Off: you get time to write the agenda and let everyone arrive, and Elg listens when you press Start.").active(now.auto_start).build();
    group.add(&at_once); group.add(&calendar); group.add(&offer);
    group.add(&adw::ActionRow::builder().title("About the calendar").subtitle("A new meeting takes its title and people from the event that is on. An address is only downloaded from; nothing about your meetings is sent.").build());
    page.add(&group);

    let save = {
        let (ui, data, names) = (ui.clone(), data.clone(), names.clone());
        let (editor, colours, questions, calendar, offer, at_once) = (editor.clone(), colours.clone(), questions.clone(), calendar.clone(), offer.clone(), at_once.clone());
        let (by_service, service_about, service_key, service_model, service_address) = (by_service.clone(), service_about.clone(), service_key.clone(), service_model.clone(), service_address.clone());
        let (languages, microphone, listen, apart, room, echo, noise) = (languages.clone(), microphone.clone(), listen.clone(), apart.clone(), room.clone(), echo.clone(), noise.clone());
    let say_here = say.clone();
        let kept = now.clone();
        Rc::new(move || {
            // Names are as good as codes ("Norwegian, English"); what is neither is said, not dropped in silence.
            let (spoken, not) = elg_core::engine::languages_from(&languages.text());
            if !not.is_empty() { say_here(&format!("{}? New to me. Try English, Norwegian, or en, no.", not.join(", "))) }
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
                calendar: calendar.text().trim().to_string(), offer_on_call: offer.is_active(),
                service: if by_service.selected() == 1 { "openai".into() } else { String::new() },
                service_model: service_model.text().trim().to_string(), service_address: service_address.text().trim().to_string(),
            };
            for row in [service_about.upcast_ref::<gtk::Widget>(), service_key.upcast_ref(), service_model.upcast_ref(), service_address.upcast_ref()] { row.set_visible(!t.local()) }
            if let Err(e) = t.save(&data) { say_here(&format!("Could not save the settings: {e}")); return }
            crate::colours::wear();
            crate::editing::follow(&ui);
            let typed = service_key.text();
            if !typed.is_empty() {
                match elg_core::engine::set_speech_key(&data, &typed) {
                    Ok(()) => { service_key.set_text(""); service_key.set_title("API key (one is kept; type to replace it)") }
                    Err(e) => { say_here(&e.to_string()); return }
                }
            }
            if let Some(why) = t.service_lacks(&data) { say_here(why) }
            if std::env::var_os("ELG_ENGINE").is_none() { let engine = load_config().engine; ui.config.borrow_mut().engine = engine; }
            ui.read_calendar();
            ui.reindex();
        })
    };
    let s = save.clone(); languages.connect_apply(move |_| s());
    let s = save.clone(); microphone.connect_selected_notify(move |_| s());
    let s = save.clone(); editor.connect_selected_notify(move |_| s());
    let s = save.clone(); colours.connect_selected_notify(move |_| s());
    let s = save.clone(); questions.connect_apply(move |_| s());
    let s = save.clone(); calendar.connect_apply(move |_| s());
    let s = save.clone(); by_service.connect_selected_notify(move |_| s());
    let s = save.clone(); service_key.connect_apply(move |_| s());
    for row in [&service_model, &service_address] { let s = save.clone(); row.connect_apply(move |_| s()); }
    for row in [&at_once, &offer, &listen, &apart, &room, &echo, &noise] { let s = save.clone(); row.connect_active_notify(move |_| s()); }

    // Who writes the notes: the model on this computer unless the user says otherwise.
    let by = elg_core::writer::By::load(&data);
    let group = adw::PreferencesGroup::builder().title("Written notes").build();
    const KINDS: [&str; 4] = ["", "anthropic", "openai", "command"];
    let who = adw::ComboRow::builder().title("Notes are written by")
        .model(&gtk::StringList::new(&["This computer", "Claude (Anthropic API)", "OpenAI, or a service like it", "A command of my own"]))
        .selected(KINDS.iter().position(|k| *k == by.by).unwrap_or(0) as u32).build();
    let about = adw::ActionRow::new();
    let has_key = !elg_core::writer::key(&data).is_empty();
    let key = adw::PasswordEntryRow::builder().title(if has_key { "API key (one is kept; type to replace it)" } else { "API key" }).show_apply_button(true).build();
    let model = adw::EntryRow::builder().text(&by.model).show_apply_button(true).build();
    let address = adw::EntryRow::builder().title("Address, if not OpenAI itself, e.g. http://localhost:11434/v1").text(&by.address).show_apply_button(true).build();
    let command = adw::EntryRow::builder().title("Command: reads the request, prints the notes, e.g. claude -p").text(&by.command).show_apply_button(true).build();
    for row in [who.upcast_ref::<gtk::Widget>(), about.upcast_ref(), key.upcast_ref(), model.upcast_ref(), address.upcast_ref(), command.upcast_ref()] { group.add(row) }
    page.add(&group);
    let show = {
        let (who, about, key, model, address, command) = (who.clone(), about.clone(), key.clone(), model.clone(), address.clone(), command.clone());
        Rc::new(move || {
            let kind = KINDS[who.selected() as usize % 4];
            key.set_visible(kind == "anthropic" || kind == "openai");
            model.set_visible(kind == "anthropic" || kind == "openai");
            model.set_title(&if kind == "anthropic" { format!("Model (empty for {})", elg_core::writer::CLAUDE) } else { "Model, by the provider's name for it".to_string() });
            address.set_visible(kind == "openai");
            command.set_visible(kind == "command");
            about.set_title(match kind { "" => "Nothing leaves this computer", "command" => "Your command is given the meeting", _ => "The meeting is sent to the provider" });
            about.set_subtitle(match kind {
                "" => "A model on this computer writes the notes. It takes about a minute.",
                "command" => "When a meeting's notes are written, its notes and transcript are handed to the command. Where they go from there is up to the command.",
                _ => "When a meeting's notes are written, its notes and transcript are sent to the provider, under your own account and key. Audio is never sent, and nothing else is. This needs an API key, which is separate from a chat subscription.",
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
            if let Err(e) = by.save(&data) { say(&format!("Could not save the settings: {e}")); return }
            let typed = key.text();
            if !typed.is_empty() {
                match elg_core::writer::set_key(&data, &typed) {
                    Ok(()) => { key.set_text(""); key.set_title("API key (one is kept; type to replace it)") }
                    Err(e) => { say(&e.to_string()); return }
                }
            }
            if let Some(why) = by.lacks(&data) { say(why) }
            ui.refresh();
        })
    };
    let k = keep.clone(); who.connect_selected_notify(move |_| k());
    let k = keep.clone(); key.connect_apply(move |_| k());
    for row in [&model, &address, &command] { let k = keep.clone(); row.connect_apply(move |_| k()); }

    let group = adw::PreferencesGroup::builder().title("Voices the app remembers")
        .description("People you have named are recognised in later meetings. What is kept is a list of numbers describing the voice, not audio.").build();
    let known = ui.store.borrow().as_ref().map(|s| s.known_voices()).unwrap_or_default();
    if known.is_empty() { group.add(&adw::ActionRow::builder().title("Nobody yet").subtitle("Name a speaker in a meeting and their voice is remembered.").build()) }
    for name in known {
        let row = adw::ActionRow::builder().title(&name).build();
        let forget = gtk::Button::builder().label("Forget").valign(gtk::Align::Center).css_classes(["flat"]).build();
        let (u, g, r) = (ui.clone(), group.clone(), row.clone());
        forget.connect_clicked(move |_| { if u.with(|s| s.forget_voice(&name)).is_some() { g.remove(&r) } });
        row.add_suffix(&forget);
        group.add(&row);
    }
    page.add(&group);
    dialog.add(&page);
    dialog.present(Some(&ui.win));
}
