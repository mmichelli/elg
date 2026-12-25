//! The Linux app: GTK 4 and libadwaita, so it looks and behaves like any
//! other GNOME application and follows the system's light or dark style.
mod colours;
mod commands;
mod copy;
mod editing;
mod markdown;
mod motion;
mod answer;
mod look;
mod lookup;
mod pages;
mod questions;
mod said;
mod settings;
mod welcome;
#[cfg(test)]
mod words;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use elg_core::words::{fill, t};
use elg_core::writer::Held;
use elg_core::{clock, Asked, Checker, EngineEvent, Noted, Phase, Store, Verdict, VaultIndex};
use serde::{Deserialize, Serialize};
use std::{cell::{Cell, RefCell}, io::{BufRead, BufReader}, path::PathBuf, process::{Child, Stdio},
          rc::Rc, sync::{Arc, RwLock}, time::Instant};

#[derive(Default, Serialize, Deserialize)]
pub struct Config { pub vault: Option<PathBuf>, pub engine: Option<String> }

fn config_path() -> PathBuf { glib::user_config_dir().join("elg").join("config.json") }
/// The settings file: the folder, and an engine only when the user put one there.
fn kept_config(path: &std::path::Path) -> Config {
    let mut c: Config = std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    // Up to 0.4.6 the app's own engine was kept too, with the settings of that day in it,
    // and what was changed in the settings afterwards was never used.
    c.engine = c.engine.filter(|e| !e.contains("\t--models\t"));
    c
}

/// Keep the folder.  The app's own engine is found anew each time, with the settings of the moment.
fn keep_vault(path: &std::path::Path, vault: &std::path::Path) -> std::io::Result<()> {
    if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)? }
    elg_core::write_atomic(path, &serde_json::to_vec_pretty(&Config { vault: Some(vault.into()), ..kept_config(path) }).expect("settings serialise"))
}

/// An engine the user chose in place of the app's own.
fn given_engine() -> Option<String> { std::env::var("ELG_ENGINE").ok().or_else(|| kept_config(&config_path()).engine) }

fn load_config() -> Config {
    let mut c = kept_config(&config_path());
    if let Ok(v) = std::env::var("ELG_VAULT") { c.vault = Some(v.into()) }
    c.engine = given_engine();
    if c.engine.is_none() { c.engine = {
        let data = glib::user_data_dir().join("elg");
        elg_core::engine::bundled(&data.join("models"), &elg_core::Transcriber::load(&data))
    } }
    c
}

/// What waits for the engine to finish the end of a stopped meeting.
#[derive(Clone, Copy)]
pub enum AfterDrain { Nothing, Save, Listen, Close }
/// Said on the engine's line when it has ended, with which engine it was.
const ENDED: &str = "\u{0}ended:";

pub struct Ui {
    pub win: adw::ApplicationWindow,
    pub toasts: adw::ToastOverlay,
    /// The tip in the corner: its words, what it offers to do, and which tip it is,
    /// so that the clock of an older one does not take a newer one away.
    pub tip: gtk::Revealer,
    pub tip_text: gtk::Label,
    pub tip_act: gtk::Button,
    pub tip_run: RefCell<Option<Box<dyn Fn()>>>,
    pub tip_turn: std::cell::Cell<u32>,
    pub split: adw::OverlaySplitView,
    pub stack: gtk::Stack,
    pub title: gtk::EditableLabel,
    pub status: gtk::Box,
    pub sidebar: gtk::ListBox,
    pub vault_label: gtk::Label,
    pub notes: gtk::TextView,
    /// What the empty notes say: on a page that waits, first of all that Elg is not listening yet.
    pub notes_hint: gtk::Label,
    /// Vim's mode, when its keys are the chosen ones.
    pub mode: gtk::Label,
    pub footer: gtk::Stack,
    pub stopped_text: gtk::Label,
    /// The meeting's mode, chosen before Start: everyone in the room, or a call.
    pub in_room: gtk::ToggleButton,
    pub people: gtk::Box,
    pub people_text: gtk::Label,
    pub voice_btn: gtk::MenuButton,
    pub people_key: RefCell<String>,
    pub add_label: gtk::Label,
    pub summary_box: gtk::Box,
    pub summary_more: gtk::Button, pub summary_copy: gtk::Button,
    pub saved_text: gtk::TextView,
    pub saved_doing: gtk::Box,
    pub saved_where: gtk::Label,
    pub saved_offer: gtk::Label,
    pub saved_chips: gtk::ScrolledWindow,
    pub file_name: gtk::Label,
    pub saved_title: gtk::Label,
    pub home_list: gtk::ListBox,
    pub home_text: gtk::Label,
    pub home_people: gtk::Box,
    pub saved_people: gtk::Box,
    /// The heading of the list of meetings, with the people beside it.
    pub home_earlier: gtk::Box,
    /// Whether the pointer is over a link in the saved note.
    pub over_link: Cell<bool>,
    /// How many questions the saved meeting on screen had, and the ones in the vault without an answer.
    pub asked_open: gtk::Button, pub home_open: gtk::Box,
    /// What is still to do from the last month's meetings (spec promise 13c).
    pub home_todo: gtk::Box,
    /// "Elg 0.4.0 is out", when there is a newer version (spec 2d): with
    /// "Update now" when it is signed and this copy can be replaced, else a link.
    pub newer: gtk::Box, pub newer_text: gtk::Label, pub newer_link: gtk::LinkButton, pub update_btn: gtk::Button,
    /// That newer version, as "0.4.0".
    pub newer_version: RefCell<String>,
    pub home_person: RefCell<Option<String>>,
    pub home_paths: RefCell<Vec<Option<PathBuf>>>,
    /// Earlier meetings ticked on the home screen, for the next meeting to follow.
    pub home_picked: RefCell<Vec<PathBuf>>,
    pub home_start: gtk::Button,
    pub transcript: gtk::Box,
    pub transcript_rev: gtk::Revealer,
    pub transcript_scroll: gtk::ScrolledWindow,
    pub transcript_key: RefCell<String>,
    pub load_btn: gtk::Button,
    pub models_btn: gtk::Button,
    pub vault_btn: gtk::Button,
    /// The welcome page, while it is the first thing shown (spec: FirstRun.tla), and where it is drawn.
    pub welcome: RefCell<Option<welcome::Page>>, pub welcome_box: gtk::Box,
    /// The one download: while it runs, and while it waits to be taken up again.
    pub models_job: RefCell<elg_core::welcome::Download>,
    /// That it stopped, said on the home screen until it goes on again.
    pub download_stopped: RefCell<Option<adw::Toast>>,
    /// The offer on the home screen: a call that has started, or the calendar's meeting.
    pub offer: gtk::Box, pub offer_text: gtk::Label, pub offer_no: gtk::Button, pub offer_start: gtk::Button,
    /// Today's meetings from the calendar; the app using the microphone; and the one the user said "not now" to.
    pub today: RefCell<Vec<elg_core::calendar::Event>>,
    pub caller: RefCell<Option<String>>,
    pub not_now: RefCell<Option<String>>,
    /// The call the open meeting is recording, and for how many checks it has been gone.
    pub on_call: RefCell<Option<String>>, pub call_gone: Cell<u8>,
    pub ended: RefCell<Option<adw::Toast>>,
    /// Whether the meeting is over has been asked, and when: Elg asks, and not too often.
    pub has_ended: RefCell<elg_core::offer::Ended>,
    /// The offer to take notes of a call, as it has been made; and its line on a page that waits.
    pub offered: RefCell<elg_core::offer::Offer>, pub call_toast: RefCell<Option<adw::Toast>>,
    /// What is being said of a side that is not heard, and the line that says it.
    pub silent: Cell<Option<&'static str>>, pub silent_toast: RefCell<Option<adw::Toast>>,
    /// What the desktop answered when it was asked to stay awake, for as long as it is asked.
    pub awake: Cell<Option<u32>>,
    /// The call whose meeting has just been saved: no new offer for it until it lets go of the microphone.
    pub just_recorded: RefCell<Option<String>>,
    /// The notes being written for a saved meeting, and where its words arrive.
    pub writing: RefCell<Option<elg_core::writer::Job>>,
    /// Meetings whose notes are written once the one being written is done, in the order they were saved.
    pub to_write: RefCell<std::collections::VecDeque<PathBuf>>,
    pub written: RefCell<Option<std::sync::mpsc::Receiver<elg_core::writer::Progress>>>,
    pub store: RefCell<Option<Store>>,
    pub index: Arc<RwLock<VaultIndex>>,
    /// The vault is being looked at for changes, aside.
    pub checking_vault: Cell<bool>,
    pub config: RefCell<Config>,
    pub engine: RefCell<Option<Child>>,
    /// The engine's input: "stop" asks it to finish what it heard and end.
    pub engine_in: RefCell<Option<std::process::ChildStdin>>,
    /// While the engine is finishing, when it last said something; which engine that is, and what waits for it.
    pub draining: Cell<Option<Instant>>,
    pub engines: Cell<u32>,
    pub after_drain: Cell<AfterDrain>,
    pub events: async_channel::Sender<String>,
    pub running_since: Cell<Option<Instant>>,
    pub base_elapsed: Cell<f32>,
    pub lag: Cell<f32>,
    pub countdown: Cell<u32>,
    pub countdown_timer: RefCell<Option<glib::SourceId>>,
    pub summary_upto: Cell<usize>,
    pub saved_path: RefCell<Option<PathBuf>>,
    /// The meeting whose notes could not be written after it was saved, and why.
    pub unwritten: RefCell<Option<(PathBuf, String)>>,
    /// The saved meeting on screen has enough said in it for notes, has none, and they can be written.
    pub notes_missing: Cell<bool>,
    /// What the saved note's file held when it was last read or written here.
    pub saved_known: RefCell<String>,
    /// Goes between a saved meeting's notes and its transcript.
    pub said_btn: gtk::Button,
    pub sidebar_paths: RefCell<Vec<Option<PathBuf>>>,
    pub loading: Cell<bool>,
    /// The checklist checker while a meeting is recorded, and where its answers go.
    pub checker: RefCell<Option<Checker>>,
    pub verdicts: RefCell<Option<async_channel::Sender<(Asked, Verdict)>>>,
    /// The line for the answer to a question that was just asked.
    pub answer: answer::Line,
    pub said: said::List,
    pub said_saved: said::Saved,
    /// The notepad line the cursor was last on, as the store was told.
    /// How often the engine was started again after falling over, in this meeting.
    pub restarts: Cell<u8>,
    /// The user knows that the meeting is not being kept on disk.
    pub told_unkept: Cell<bool>,
}

impl Ui {
    /// Download what Elg needs (the user asked), or go on where it stopped.
    pub fn get_models(self: &Rc<Self>) {
        if self.models_job.borrow().running() { return }
        if let Some(said) = self.download_stopped.take() { said.dismiss() }
        let started = self.models_job.borrow_mut().start(&glib::user_data_dir().join("elg"));
        match started {
            Ok(()) => { self.models_btn.set_label(&t("Downloading…")); self.models_btn.add_css_class("counting") }
            Err(why) => self.toast(&why),
        }
        self.refresh();
    }

    /// The download, looked at once a second: how far it is, and what follows when it ends.
    /// One that stopped is taken up again by itself, and while a meeting listens it leaves the call most of the line.
    fn follow_download(self: &Rc<Self>) {
        use elg_core::welcome::Came;
        let data = glib::user_data_dir().join("elg");
        let was = self.models_job.borrow().running();
        let came = self.models_job.borrow_mut().look(&data, std::time::Instant::now(), self.phase() == Phase::Recording);
        match came {
            Came::Nothing => {}
            Came::Going => {
                // Speech comes first, and is used as soon as it is here (spec promise 27).
                if self.config.borrow().engine.is_none() && self.models_job.borrow().speech_here() { self.find_engine(); self.refresh() }
                // Elg took it up again by itself.
                if !was {
                    if let Some(said) = self.download_stopped.take() { said.dismiss() }
                    self.refresh();
                }
                self.models_btn.set_label(&self.models_job.borrow().said());
            }
            Came::Finished => {
                self.find_engine();
                // A meeting that is on has its agenda followed from here.
                if self.phase() == Phase::Recording && self.checker.borrow().is_none() { self.start_checker() }
                self.write_waiting();
                if self.welcome.borrow().is_none() { self.toast(&t("Elg is ready.")) }
                self.refresh();
            }
            Came::Stopped => {
                // Said once, and it stays until the download goes on: the tries Elg makes by itself afterwards are made quietly.
                if self.welcome.borrow().is_none() && self.models_job.borrow().asked() {
                    let said = adw::Toast::builder().title(elg_core::welcome::stopped(&data, true)).use_markup(false).timeout(0).build();
                    self.toasts.add_toast(said.clone());
                    *self.download_stopped.borrow_mut() = Some(said);
                }
                self.refresh();
            }
        }
    }

    /// Look for the engine again: the models have come.  A meeting already open is listened to from here on.
    fn find_engine(self: &Rc<Self>) {
        let had = self.config.borrow().engine.is_some();
        let engine = load_config().engine;
        self.config.borrow_mut().engine = engine;
        if !had && self.phase() == Phase::Recording { self.start_engine() }
    }

    /// Meetings saved before the model that writes the notes was here get them now (spec promise 28).
    fn write_waiting(self: &Rc<Self>) {
        for path in elg_core::welcome::can_be_written(&glib::user_data_dir().join("elg")) { self.write_notes(&path, false) }
    }

    /// What notes wait for just now: the meeting that is on, or memory that other programs hold.
    fn held(&self) -> Option<Held> { elg_core::writer::held_now(&glib::user_data_dir().join("elg"), self.engine.borrow().is_some()) }
    /// A meeting begins to listen.  Where memory is short, notes being written stop for it and begin again after it.
    fn make_way(&self) {
        if !elg_core::writer::makes_way(&glib::user_data_dir().join("elg")) { return }
        if let Some(job) = self.writing.borrow_mut().take() { self.to_write.borrow_mut().push_front(job.path.clone()) }
    }
    /// The notes that waited, now that nothing is in their way.
    fn write_next(self: &Rc<Self>) {
        while self.writing.borrow().is_none() && !self.to_write.borrow().is_empty() && self.held().is_none() {
            let Some(next) = self.to_write.borrow_mut().pop_front() else { return };
            self.start_notes(&next, false)
        }
    }

    /// Have the notes of a saved meeting written by the model on this
    /// computer.  The file is updated when they are done.
    pub fn write_notes(self: &Rc<Self>, path: &std::path::Path, asked: bool) {
        // One meeting's notes at a time: another meeting waits its turn and is not forgotten.
        // Nor beside a meeting, where there is no memory for both; nor, unless they are
        // asked for, while other programs hold the memory they take.
        let held = self.held().filter(|held| !(asked && *held == Held::Memory));
        if held.is_some() || self.writing.borrow().as_ref().is_some_and(|job| job.path != path) {
            let mut waiting = self.to_write.borrow_mut();
            if !waiting.iter().any(|p| p == path) { waiting.push_back(path.to_path_buf()) }
            drop(waiting);
            self.show_writing();
            return
        }
        self.to_write.borrow_mut().retain(|p| p != path);
        self.start_notes(path, asked)
    }

    /// Begin on them: nothing is in their way.
    fn start_notes(self: &Rc<Self>, path: &std::path::Path, asked: bool) {
        let (tx, rx) = std::sync::mpsc::channel();
        let job = match elg_core::writer::Job::start(&glib::user_data_dir().join("elg"), path, move |p| { let _ = tx.send(p); }) {
            Ok(job) => Some(job),
            // Asked for, the reason is said at once.  After a save it stands under the title:
            // a meeting without written notes says why, where the notes would have been.
            Err(why) => {
                let data = glib::user_data_dir().join("elg");
                // The model is on its way: they are written when it is here.
                if elg_core::welcome::waits(&data, path, &why) {
                    if asked { self.toast(&elg_core::welcome::waiting_said()) }
                    self.show_writing();
                    return
                }
                elg_core::welcome::waited(&data, path);
                // Without its download Elg heard nothing: that is the reason, not the microphone.
                let deaf = self.config.borrow().engine.is_none() && !elg_core::meeting::transcript_path(path).exists();
                let why = if deaf { t("Elg couldn't listen: the download wasn't finished.") } else { t(&why) };
                if asked { self.toast(&why) } else { *self.unwritten.borrow_mut() = Some((path.to_path_buf(), why)) }
                self.show_writing();
                return
            }
        };
        self.unwritten.borrow_mut().take();
        let first = self.writing.borrow().is_none();
        *self.writing.borrow_mut() = job;
        *self.written.borrow_mut() = Some(rx);
        self.show_writing();
        if !first { return }   // the timer of the job this one replaces carries on
        let ui = self.clone();
        glib::timeout_add_local(std::time::Duration::from_millis(400), move || {
            // Stopped for a meeting: whoever starts them again keeps the time.
            if ui.writing.borrow().is_none() { return glib::ControlFlow::Break }
            let mut done = false;
            if let (Some(rx), Some(job)) = (ui.written.borrow().as_ref(), ui.writing.borrow_mut().as_mut()) {
                loop { match rx.try_recv() {
                    Ok(elg_core::writer::Progress::More(piece)) => job.text.push_str(&piece),
                    Ok(elg_core::writer::Progress::Done(_)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => { done = true; break }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                }}
            }
            if !done { ui.show_writing(); return glib::ControlFlow::Continue }
            let Some(job) = ui.writing.borrow_mut().take() else { return glib::ControlFlow::Break };
            let path = job.path.clone();
            let done = job.finish();
            elg_core::welcome::waited(&glib::user_data_dir().join("elg"), &path);
            ui.reindex();
            if ui.saved_path.borrow().as_deref() == Some(path.as_path()) && ui.stack.visible_child_name().as_deref() == Some("saved") { ui.open_saved(path.clone()); if done.is_ok() { motion::written_notes(&ui.saved_text) } }
            match done {
                Ok(()) => {
                    ui.toast(&t("The notes are ready"));
                    // Gone back to other work meanwhile: called back, to the notes themselves.
                    let meeting = ui.store.borrow().as_ref().and_then(|s| s.library().into_iter().find(|m| m.path == path)).map(|m| m.title).unwrap_or_default();
                    if let (Some((title, body)), Some(app)) = (elg_core::writer::ready(&meeting, ui.win.is_active()), ui.win.application()) {
                        let n = gio::Notification::new(&title);
                        n.set_body(Some(&body));
                        n.set_default_action_and_target_value("app.open-note", Some(&path.to_string_lossy().to_variant()));
                        app.send_notification(Some("written"), &n);
                    }
                }
                // Why not stands under the title too: a message is gone in a few seconds.
                Err(why) => { let why = t(&why.to_string()); ui.toast(&why); *ui.unwritten.borrow_mut() = Some((path, why)); ui.show_writing() }
            }
            ui.write_next();
            // Closed while they were being written: now Elg can end.
            if ui.writing.borrow().is_none() && !ui.win.is_visible() { if let Some(app) = ui.win.application() { app.quit() } }
            glib::ControlFlow::Break
        });
    }

    /// Above a saved meeting: that its notes are being written, or why there are none; and
    /// where they can be had for the asking, the offer to write them now.
    fn show_writing(&self) {
        let Some(path) = self.saved_path.borrow().clone() else { return };
        let job = self.writing.borrow().as_ref().filter(|j| j.path == path).map(|j| (j.text.split_whitespace().count(), j.left()));
        let (said, offer) = match job.as_ref().map(|(words, _)| *words) {
            Some(0) => (t("Writing the notes: reading the meeting…"), false),
            Some(1) => (t("Writing the notes: 1 word so far…"), false),
            Some(n) => (fill("Writing the notes: {n} words so far…", &[("n", &n)]), false),
            None if self.to_write.borrow().contains(&path) => {
                if self.writing.borrow().is_some() { (t("I'm writing another meeting's notes first. These come next."), false) }
                else if self.held() == Some(Held::Meeting) { (t("I'll write these notes when the meeting is over."), false) }
                else { (t("I'll write these notes when there is enough memory free."), true) }
            }
            None if elg_core::welcome::waiting(&glib::user_data_dir().join("elg")).contains(&path) => (elg_core::welcome::waiting_said(), false),
            None => match self.unwritten.borrow().as_ref().filter(|(of, _)| *of == path) {
                Some((_, why)) => (fill("No written notes. {why}", &[("why", why)]), false),
                None if self.notes_missing.get() => (t("I didn't get to write these notes."), true),
                None => (String::new(), false),
            },
        };
        // In the title bar, where what Elg is doing is said: only while this meeting is on the page.
        self.saved_doing.set_visible(!said.is_empty() && self.stack.visible_child_name().as_deref() == Some("saved"));
        self.saved_offer.set_visible(offer);
        let said = match job.and_then(|(_, left)| left) { Some(left) => format!("{said} {left}"), None => said };
        self.saved_where.set_tooltip_text((!said.is_empty()).then_some(said.as_str()));
        self.saved_where.set_text(&said);
        said::show_saved(self);
    }

    /// This meeting's notes are being written, or will be next.
    pub fn will_write(&self, note: &std::path::Path) -> bool {
        self.writing.borrow().as_ref().is_some_and(|j| j.path == note) || self.to_write.borrow().iter().any(|p| p == note)
    }

    /// A message.  Its words are shown as they are: a name with `&` or `<` in it is a name, not markup.
    /// It passes over a line that stays, which comes back after it.
    pub fn toast(&self, text: &str) {
        let stays = self.ended.borrow().is_some() || self.call_toast.borrow().is_some() || self.silent_toast.borrow().is_some();
        let priority = if stays { adw::ToastPriority::High } else { adw::ToastPriority::Normal };
        self.toasts.add_toast(adw::Toast::builder().title(text).use_markup(false).priority(priority).build())
    }

    /// A tip: an offer in the corner that goes away by itself.  One at a time, the newest;
    /// `offer` is what it can do for the user, done on a click.
    pub fn tip(self: &Rc<Self>, text: &str, offer: Option<(&str, Box<dyn Fn()>)>) {
        const STAYS: u64 = 9;
        if !look::now().tips { return }
        self.tip_text.set_text(text);
        self.tip_act.set_visible(offer.is_some());
        // Only a tip with something to click takes clicks: the others let them through to the page.
        self.tip.set_can_target(offer.is_some());
        if let Some((label, _)) = &offer { self.tip_act.set_label(label) }
        *self.tip_run.borrow_mut() = offer.map(|(_, run)| run);
        self.tip.set_reveal_child(true);
        let turn = self.tip_turn.get().wrapping_add(1);
        self.tip_turn.set(turn);
        let ui = self.clone();
        glib::timeout_add_seconds_local_once(STAYS as u32, move || if ui.tip_turn.get() == turn { ui.hide_tip() });
    }

    pub fn hide_tip(&self) {
        self.tip.set_reveal_child(false);
        self.tip.set_can_target(false);
        self.tip_run.borrow_mut().take();
    }
    pub fn phase(&self) -> Phase { self.store.borrow().as_ref().map_or(Phase::Idle, |s| s.meeting.phase) }

    /// What an update waits for, in words.  It installs only when no meeting is open,
    /// no notes are being written and no models are being fetched (spec 2d).
    fn update_waits(&self) -> Option<&'static str> {
        let meeting = self.phase() != Phase::Idle || self.writing.borrow().is_some() || !self.to_write.borrow().is_empty();
        elg_core::update::waits(meeting, self.models_job.borrow().running())
    }
    /// Run `f` on the store and show any refusal to the user.
    pub fn with<T>(&self, f: impl FnOnce(&mut Store) -> Result<T, elg_core::Error>) -> Option<T> {
        let mut guard = self.store.borrow_mut();
        let Some(store) = guard.as_mut() else { drop(guard); self.toast(&t("Choose a folder for your notes first")); return None };
        match f(store) { Ok(v) => Some(v), Err(e) => { drop(guard); self.toast(&e.to_string()); None } }
    }

    fn elapsed(&self) -> f32 { self.base_elapsed.get() + self.running_since.get().map_or(0.0, |t| t.elapsed().as_secs_f32()) }

    fn start_checker(&self) {
        let Some(tx) = self.verdicts.borrow().clone() else { return };
        *self.checker.borrow_mut() = elg_core::checker::find(&glib::user_data_dir().join("elg").join("models"))
            .and_then(|c| Checker::start(c, move |a, v| { let _ = tx.send_blocking((a, v)); }).ok());
        self.tell_questions();
    }

    fn start_engine(self: &Rc<Self>) {
        self.stop_engine();
        self.make_way();
        self.start_checker();
        let Some(cmd) = self.config.borrow().engine.clone() else { return };
        let done = self.store.borrow().as_ref().map_or(0, |s| s.meeting.segments.len());
        let Some(mut command) = elg_core::engine::command(&cmd, done, self.elapsed()) else { return };
        let call = elg_core::Transcriber::load(&glib::user_data_dir().join("elg")).system_audio != "off";
        if let Some(s) = self.store.borrow_mut().as_mut() { s.listens(call) }
        if self.transcript_rev.reveals_child() { command.arg(elg_core::engine::WATCHED); }
        if self.store.borrow().as_ref().is_some_and(|s| s.meeting.in_room) { command.arg(elg_core::engine::IN_ROOM); }
        match command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
            Ok(mut child) => {
                self.engines.set(self.engines.get() + 1);
                *self.engine_in.borrow_mut() = child.stdin.take();
                if let Some(out) = child.stdout.take() {
                    let (tx, which) = (self.events.clone(), self.engines.get());
                    std::thread::spawn(move || {
                        for line in BufReader::new(out).lines().map_while(Result::ok) { if tx.send_blocking(line).is_err() { return } }
                        let _ = tx.send_blocking(format!("{ENDED}{which}"));
                    });
                }
                *self.engine.borrow_mut() = Some(child);
            }
            Err(e) => self.toast(&fill("The transcription didn't start. Your notes are safe. ({e})", &[("e", &e)])),
        }
    }
    /// The checker learns which questions have an answer; one that is gone goes from the screen too.
    fn tell_questions(&self) {
        let Ok(index) = self.index.read() else { return };
        if let Some(s) = self.store.borrow_mut().as_mut() { s.answers_changed(index.questions()) }
        if let Some(c) = self.checker.borrow_mut().as_mut() { c.know(index.questions()) }
    }
    /// The engine is told whether the transcript is open: only then does it
    /// report words while they are being said, which is more work for it.
    fn watch(&self) {
        let open = self.transcript_rev.reveals_child();
        // An engine that has gone away is noticed where its output ends.
        if let Some(engine) = self.engine_in.borrow_mut().as_mut() { let _ = elg_core::engine::watch(engine, open); }
    }
    /// Kill the engine: what it had not answered yet is lost.
    fn stop_engine(&self) {
        self.checker.borrow_mut().take();
        self.engine_in.borrow_mut().take();
        self.draining.set(None);
        if let Some(mut c) = self.engine.borrow_mut().take() { let _ = c.kill(); let _ = c.wait(); }
        self.with(|s| s.engine_gone());
    }
    /// Ask the engine to stop listening: it finishes the speech it heard, the
    /// sentence somebody was in the middle of too, and ends (spec: Stop, then
    /// Transcribe until AllTranscribed).  The checker stays for those last turns.
    fn finish_engine(&self) {
        let asked = self.engine_in.borrow_mut().take().is_some_and(|mut i| std::io::Write::write_all(&mut i, b"stop\n").and_then(|_| std::io::Write::flush(&mut i)).is_ok());
        if asked { self.draining.set(Some(Instant::now())) } else { self.stop_engine() }
    }
    /// The engine ended: whatever it never answered is lost.  Then what waited for it.
    fn engine_ended(self: &Rc<Self>) {
        self.lag.set(0.0);
        let failed = self.engine.borrow_mut().take().and_then(|mut c| c.wait().ok()).is_some_and(|status| !status.success());
        self.draining.set(None);
        self.with(|s| s.engine_gone());
        match self.after_drain.replace(AfterDrain::Nothing) {
            AfterDrain::Save => self.save_now(),
            AfterDrain::Listen => self.start_engine(),
            AfterDrain::Close => { self.save_now(); self.win.close(); }
            // Nobody asked it to end: listen again, a few times, and say so.
            AfterDrain::Nothing if self.phase() == Phase::Recording => {
                let mut restarts = self.restarts.get();
                let (again, said) = elg_core::engine::ended_by_itself(failed, &mut restarts);
                self.restarts.set(restarts);
                self.toast(&t(said));
                if again { self.start_engine() } else { self.checker.borrow_mut().take(); }
            }
            AfterDrain::Nothing => self.checker.borrow_mut().take().map_or((), drop),
        }
    }

    /// A program beside the app (the assistant's server) asked for a meeting to
    /// be started or stopped: do it as if the button had been pressed, and say how it went.
    fn asked_from_outside(self: &Rc<Self>) {
        let data = glib::user_data_dir().join("elg");
        if self.store.borrow().is_none() { return }
        let Some(asked) = elg_core::control::take(&data) else { return };
        let how = match (asked.cmd.as_str(), self.phase()) {
            ("start", Phase::Idle) => {
                self.new_meeting(true);
                if !asked.title.trim().is_empty() && self.with(|s| s.set_title(asked.title.trim())).is_some() { self.title.set_text(asked.title.trim()); self.refresh() }
                let title = self.store.borrow().as_ref().map(|s| s.meeting.title.clone()).unwrap_or_default();
                if self.phase() != Phase::Recording { Err("The meeting could not be started.".to_string()) }
                else if self.config.borrow().engine.is_none() { Ok(format!("Started \"{title}\", but nothing is being transcribed: the download isn't finished. Press \"Finish setting up\" on the home screen.")) }
                else { Ok(format!("Started \"{title}\". Elg is listening.")) }
            }
            ("start", Phase::Ready) => { self.begin(); Ok(format!("Started \"{}\", the meeting that was open and waiting. Elg is listening.", self.title.text())) }
            ("start", _) => Err("A meeting is already open in the app. Stop it first.".into()),
            ("stop", Phase::Recording) => { self.stop(); Ok("Stopped. The app saves it to the vault in a few seconds; Resume in the app undoes the stop.".into()) }
            ("stop", _) => Err("Elg isn't listening to a meeting.".into()),
            _ => Err("Only start and stop can be asked for.".into()),
        };
        elg_core::control::answer(&data, asked.id, &how);
    }

    /// Open a new meeting.  It listens at once when `now`, else waits for Start.
    pub fn new_meeting(self: &Rc<Self>, now: bool) {
        // The first meeting waits for what the welcome page is there for.
        if !welcome::may_leave(self) { self.show_meeting(); return }
        if self.store.borrow().is_none() { self.choose_vault(); return }
        if self.phase() != Phase::Idle { self.show_meeting(); return }
        let earlier = self.home_picked.take();
        if !earlier.is_empty() { self.follow_up(&earlier, now); return }
        // The meeting the calendar says is on gives its title and people.
        let on = elg_core::calendar::current(&self.today.borrow(), elg_core::calendar::now()).cloned();
        let named = on.is_some();
        if self.with(|s| match &on { Some(e) => s.start_event(&e.title, &e.people, now), None => s.start_or_prepare(&t("Untitled meeting"), now) }).is_none() { return }
        self.opened(now);
        if named { return }
        self.title.grab_focus();
        self.title.start_editing();
    }

    /// The answer to "Take notes of this call?": the meeting listens from the press.  One that
    /// waits is started; with none open, one is opened listening.
    pub fn take_notes(self: &Rc<Self>) {
        if self.phase() == Phase::Ready { self.show_meeting(); self.begin() } else { self.new_meeting(true) }
    }

    /// A new meeting is open: start its clock and the engine, or hold them until it begins.
    fn opened(self: &Rc<Self>, listening: bool) {
        self.base_elapsed.set(0.0);
        self.running_since.set(listening.then(Instant::now));
        self.restarts.set(0);
        if listening { self.start_engine() }
        self.show_meeting();
    }

    /// Everyone is here: listen.
    pub fn begin(self: &Rc<Self>) {
        if self.phase() != Phase::Ready { return }
        // The page is filled again from the store: what was just typed goes there first.
        self.flush_notes();
        if self.with(|s| s.begin()).is_some() { self.offer_is_off(); self.opened(true); self.say_what_is_followed() }
    }

    /// At the start of a meeting, a friendly tip when the agenda could be
    /// followed and is not: the models are not there, or nothing in the notes
    /// is a checkbox.  A tip, never a complaint.
    fn say_what_is_followed(self: &Rc<Self>) {
        // A tip is for a meeting that is heard.
        if self.config.borrow().engine.is_none() { return }
        // First of all, that what they say can be written down.
        if elg_core::admin::norwegian_missing(&glib::user_data_dir().join("elg"), given_engine().is_some()) { self.tip(&elg_core::admin::no_norwegian(), None); return }
        let buffer = self.notes.buffer();
        // With what is hidden behind a drawn box, or every box would read as a plain line.
        let notes = buffer.text(&buffer.start_iter(), &buffer.end_iter(), true).to_string();
        let boxed = elg_core::checklist::as_boxes(&notes);
        if !elg_core::checklist::items(&notes).is_empty() {
            if elg_core::checker::missing(&glib::user_data_dir().join("elg").join("models")) && std::env::var_os("ELG_CHECKER").is_none() {
                self.tip(&t("Psst: finish setting up, and I can keep an eye on your agenda too."), None);
            }
        } else if boxed != notes {
            let notes = self.notes.clone();
            // The lines as they are when the offer is taken, not as they were when it was made:
            // what was typed in between is the user's too.
            self.tip(&t("Give me checkboxes and I'll note when each one comes up."), Some((&t("Make my lines checkboxes"), Box::new(move || {
                let buffer = notes.buffer();
                let now = buffer.text(&buffer.start_iter(), &buffer.end_iter(), true).to_string();
                if !elg_core::checklist::items(&now).is_empty() { return }
                buffer.begin_user_action();
                buffer.set_text(&elg_core::checklist::as_boxes(&now));
                buffer.end_user_action();
                buffer.place_cursor(&buffer.end_iter());
                notes.grab_focus();
            }))));
        }
    }

    /// Close a meeting that was never started.  What was written in it is kept as a note.
    pub fn close_meeting(self: &Rc<Self>) {
        if self.phase() != Phase::Ready { return }
        self.flush_notes();
        match self.with(|s| s.close()) {
            Some(Some(path)) => { self.reindex(); self.open_saved(path); self.toast(&t("Saved in your folder")) }
            Some(None) => self.show_meeting(),
            None => {}
        }
    }

    /// Read the calendar again, off the main thread: it may be an address to download.
    pub fn read_calendar(self: &Rc<Self>) {
        let known: Vec<String> = self.store.borrow().as_ref().map(|s| s.everyone().into_iter().map(|(n, _)| n).collect()).unwrap_or_default();
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || { let _ = tx.send_blocking(elg_core::calendar::today(&glib::user_data_dir().join("elg"), &known)); });
        let ui = self.clone();
        glib::spawn_future_local(async move { if let Ok(events) = rx.recv().await { *ui.today.borrow_mut() = events; ui.refresh() } });
    }

    /// Ask whether there is a newer version, off the main thread: at most once
    /// a day it goes to GitHub, and the answer is kept between times.
    pub fn ask_for_update(self: &Rc<Self>) {
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || { let _ = tx.send_blocking(elg_core::update::available(&glib::user_data_dir().join("elg"), elg_core::update::ask)); });
        let ui = self.clone();
        glib::spawn_future_local(async move {
            let Ok(newer) = rx.recv().await else { return };
            if let Some(n) = &newer {
                ui.newer_version.replace(n.version.clone());
                let here = n.signed && elg_core::update::can_install();
                ui.newer_text.set_text(&fill("Elg {version} is out.", &[("version", &n.version)]));
                ui.newer_text.set_visible(here);
                ui.update_btn.set_visible(here);
                ui.newer_link.set_label(&if here { t("What's new") } else { fill("Elg {version} is out. Get it from the website.", &[("version", &n.version)]) });
            }
            ui.newer.set_visible(newer.is_some());
        });
    }

    /// "Update now": download the newer version aside, check it was signed,
    /// and install it once this window has gone; only while no meeting is open.
    pub fn update_now(self: &Rc<Self>) {
        if let Some(why) = self.update_waits() { self.toast(&t(why)); return }
        let version = self.newer_version.borrow().clone();
        self.update_btn.set_sensitive(false);
        self.update_btn.set_label(&t("Updating…"));
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || { let _ = tx.send_blocking(elg_core::update::fetch(&glib::user_data_dir().join("elg"), &version)); });
        let ui = self.clone();
        glib::spawn_future_local(async move {
            let Ok(got) = rx.recv().await else { return };
            let done = got.and_then(|file| match ui.update_waits() { None => elg_core::update::install(&file, std::process::id()), Some(why) => Err(why.into()) });
            match done {
                Ok(()) => if let Some(app) = ui.win.application() { app.quit() },
                Err(e) => { ui.toast(&t(&e)); ui.update_btn.set_sensitive(true); ui.update_btn.set_label(&t("Update now")) }
            }
        });
    }

    /// Notice a call starting: a program other than this one has opened the
    /// microphone.  Offer to take notes, here and as a desktop notification.  And while Elg
    /// listens, ask whether the meeting is over when it looks that way.
    fn watch_for_calls(self: &Rc<Self>, app: &adw::Application) {
        let offers = elg_core::Transcriber::load(&glib::user_data_dir().join("elg")).offer_on_call;
        let phase = self.phase();
        if phase != Phase::Recording || !offers {
            if phase != Phase::Recording { self.has_ended.take(); }
            self.on_call.take();
            if let Some(t) = self.ended.take() { t.dismiss(); app.withdraw_notification("ended"); }
        } else {
            // Elg asks, and never stops by itself: a call app can let go of the microphone
            // for a moment, and people can sit quiet.
            let using = elg_core::calls::using_microphone();
            if let Some(name) = &using {
                *self.just_recorded.borrow_mut() = Some(name.clone());
                *self.on_call.borrow_mut() = Some(name.clone());
            }
            let gone = using.is_none() && self.on_call.borrow().is_some();
            self.call_gone.set(if gone { self.call_gone.get().saturating_add(1) } else { 0 });
            let left = self.call_gone.get() >= 2;
            let quiet = self.store.borrow().as_ref().map_or(std::time::Duration::ZERO, Store::quiet_for);
            // The call app is back, or somebody spoke: the question goes with its reason.
            if !elg_core::offer::Ended::stands(left, quiet) { if let Some(t) = self.ended.take() { t.dismiss(); app.withdraw_notification("ended"); } }
            if self.has_ended.borrow_mut().ask(left, quiet, Instant::now()) {
                if let Some(t) = self.ended.take() { t.dismiss() }
                let name = self.on_call.borrow().clone().unwrap_or_default();
                let (text, title) = if left { (fill("{name} has left the microphone. Has the call ended?", &[("name", &name)]), t("Has the call ended?")) }
                    else { (t("It's been quiet for a while. Has the meeting ended?"), t("Has the meeting ended?")) };
                let toast = adw::Toast::builder().title(&text).use_markup(false).button_label(t("Stop and save")).action_name("win.stop").timeout(0).priority(adw::ToastPriority::High).build();
                // Put away, it is answered: the notification goes with it.
                let u = self.clone();
                toast.connect_dismissed(move |_| { u.ended.take(); if let Some(app) = u.win.application() { app.withdraw_notification("ended") } });
                self.toasts.add_toast(toast.clone());
                *self.ended.borrow_mut() = Some(toast);
                // With the notes in front, the line in the window is enough.
                if !self.win.is_active() { app.send_notification(Some("ended"), &notice(&title, &t("Elg is still listening."), Some((&t("Stop and save"), "app.stop-notes")))) }
            }
        }
        // The offer is for the home screen, and for a page that waits.
        if !matches!(phase, Phase::Idle | Phase::Ready) || !offers {
            if self.caller.take().is_some() { self.offer_is_off(); self.refresh() }
            return;
        }
        let mut caller = elg_core::calls::using_microphone();
        if caller.is_none() { self.just_recorded.take(); } else if caller == *self.just_recorded.borrow() { caller = None }
        let ask = self.offered.borrow_mut().ask(caller.as_deref(), Instant::now());
        if caller != *self.caller.borrow() {
            if caller.is_none() { self.not_now.take(); }
            self.offer_is_off();
            *self.caller.borrow_mut() = caller.clone();
            self.refresh();
        }
        // A page closed with its line still up: from here on the home screen asks.
        if phase == Phase::Idle { if let Some(t) = self.call_toast.take() { t.dismiss() } }
        let Some(name) = caller.filter(|_| ask) else { return };
        if phase == Phase::Ready { self.offer_on_the_page(&name) }
        // With a page that waits in front, its line is enough.
        if phase == Phase::Idle || !self.win.is_active() {
            app.send_notification(Some("call"), &notice(&fill("{name} is using the microphone", &[("name", &name)]), &t("Take notes of this call?"), Some((&t("Take notes"), "app.start-notes"))));
        }
    }

    /// The offer on a page that waits: one line at the lower edge, with Start.  Put away by
    /// hand it is answered; taken away by Elg it is not.
    fn offer_on_the_page(self: &Rc<Self>, name: &str) {
        if self.call_toast.borrow().is_some() { return }
        let toast = adw::Toast::builder().title(fill("{app} is using the microphone. Take notes of this call?", &[("app", &name)])).use_markup(false)
            .button_label(t("Start")).action_name("app.start-notes").timeout(0).priority(adw::ToastPriority::High).build();
        let u = self.clone();
        toast.connect_dismissed(move |_| if u.call_toast.take().is_some() { u.offered.borrow_mut().answered() });
        self.toasts.add_toast(toast.clone());
        *self.call_toast.borrow_mut() = Some(toast);
    }

    /// The offer is taken away: the call is over, or it has its answer.
    fn offer_is_off(&self) {
        if let Some(t) = self.call_toast.take() { t.dismiss() }
        if let Some(app) = self.win.application() { app.withdraw_notification("call") }
    }

    /// A side that is not heard at all.  It is no tip: the line stays until that side is
    /// heard or the line is put away, whatever Settings says of tips, and with the window
    /// not in front it is a notification as well.
    fn say_silent_side(self: &Rc<Self>, app: &adw::Application) {
        let silent = self.store.borrow().as_ref().and_then(Store::silent_side);
        if silent == self.silent.replace(silent) { return }
        if let Some(t) = self.silent_toast.take() { t.dismiss(); app.withdraw_notification("silent") }
        let Some(said) = silent.map(t) else { return };
        // The whole sentence, in a window of any width.
        let words = gtk::Label::builder().label(&said).wrap(true).max_width_chars(56).xalign(0.0).css_classes(["heading"]).build();
        let toast = adw::Toast::builder().title(&said).custom_title(&words).timeout(0).build();
        let u = self.clone();
        toast.connect_dismissed(move |_| { u.silent_toast.take(); });
        self.toasts.add_toast(toast.clone());
        *self.silent_toast.borrow_mut() = Some(toast);
        if !self.win.is_active() { let (title, body) = in_two(&said); app.send_notification(Some("silent"), &notice(title, body, None)) }
    }

    /// The computer stays awake while Elg listens and until the transcript has caught up:
    /// it is let go at Stop, once the last words are in.
    fn keep_awake(&self, app: &adw::Application) {
        let needed = stays_awake(self.phase(), self.draining.get().is_some());
        if needed == self.awake.get().is_some() { return }
        if needed { self.awake.set(Some(app.inhibit(Some(&self.win), gtk::ApplicationInhibitFlags::SUSPEND, Some(&t("Elg is taking notes of a meeting"))))) }
        else if let Some(asked) = self.awake.take().filter(|&asked| asked != 0) { app.uninhibit(asked) }
    }

    /// Start a meeting that follows one or more saved ones.
    pub fn follow_up(self: &Rc<Self>, earlier: &[PathBuf], now: bool) {
        if self.phase() != Phase::Idle { self.toast(&t("Finish the meeting that is open first")); return }
        if self.with(|s| s.follow_up(earlier, now)).is_some() { self.opened(now) }
    }

    pub fn stop(self: &Rc<Self>) {
        if self.phase() != Phase::Recording { return }
        // The page is filled again from the store: what was just typed goes there first.
        self.flush_notes();
        self.hide_tip();
        let e = self.elapsed();
        // When the stop could not be written to disk it has still happened: the window follows
        // the meeting, never a state of its own, and the user has been told why.
        if self.with(|s| { s.set_elapsed(e); s.stop() }).is_none() && self.phase() != Phase::Stopped { return }
        self.base_elapsed.set(e);
        self.running_since.set(None);
        self.finish_engine();
        self.show_meeting();
        self.begin_countdown(5);
    }

    /// After stopping, wait a few seconds before saving so the stop can be undone.
    pub fn begin_countdown(self: &Rc<Self>, seconds: u32) {
        self.cancel_countdown();
        self.countdown.set(seconds);
        self.refresh();
        let ui = self.clone();
        let id = glib::timeout_add_seconds_local(1, move || {
            let left = ui.countdown.get().saturating_sub(1);
            ui.countdown.set(left);
            if left == 0 { *ui.countdown_timer.borrow_mut() = None; ui.save_now(); return glib::ControlFlow::Break }
            ui.refresh();
            glib::ControlFlow::Continue
        });
        *self.countdown_timer.borrow_mut() = Some(id);
    }
    /// Closing in the middle of a recording is asked about: the meeting would end with it.
    fn ask_before_closing(self: &Rc<Self>) {
        let d = adw::AlertDialog::new(Some(&t("Elg is listening")), Some(&t("Close now and the meeting is stopped and saved first.")));
        d.add_responses(&[("keep", t("Keep listening").as_str()), ("close", t("Stop, save, and close").as_str())]);
        d.set_response_appearance("close", adw::ResponseAppearance::Suggested);
        d.set_default_response(Some("keep"));
        d.set_close_response("keep");
        let u = self.clone();
        d.connect_response(None, move |_, answer| if answer == "close" { u.stop_and_close() });
        d.present(Some(&self.win));
    }

    /// Closing while the end of the meeting is still being transcribed: it would be lost.  It is
    /// saved first; asked about when that takes minutes.
    fn close_when_transcribed(self: &Rc<Self>) {
        let Some(n) = elg_core::engine::minutes_left(self.lag.get()) else { return self.stop_and_close() };
        let d = adw::AlertDialog::new(Some(&t("Elg is still transcribing")), Some(&fill("The last {n} min aren't written down yet. Elg saves the meeting and closes when they are.", &[("n", &n)])));
        d.add_responses(&[("keep", t("Stay open").as_str()), ("close", t("Close when done").as_str())]);
        d.set_response_appearance("close", adw::ResponseAppearance::Suggested);
        d.set_default_response(Some("close"));
        d.set_close_response("keep");
        let u = self.clone();
        d.connect_response(None, move |_, answer| if answer == "close" { u.stop_and_close() });
        d.present(Some(&self.win));
    }

    /// Stop and Save, as the user would, then close: once the last words are in.
    fn stop_and_close(self: &Rc<Self>) {
        self.stop();
        self.cancel_countdown();
        if self.draining.get().is_some() { self.after_drain.set(AfterDrain::Close); return }
        self.save_now();
        self.win.close();
    }

    fn cancel_countdown(&self) { if let Some(id) = self.countdown_timer.borrow_mut().take() { id.remove() } }

    /// Whether the stop of the meeting on this saved page can still be undone.
    fn resumes_saved(&self) -> bool {
        self.stack.visible_child_name().as_deref() == Some("saved")
            && self.saved_note().is_some_and(|note| self.store.borrow().as_ref().is_some_and(|s| s.resumable(&note)))
    }

    /// The stop undone after the save, from the page of the note: the note is the meeting
    /// again, and Elg listens.  Its notes are written when it is saved again.
    fn resume_saved(self: &Rc<Self>) {
        let Some(note) = self.saved_note().filter(|_| self.resumes_saved()) else { return };
        // As with a stop: the window follows the meeting, also when the disk would not take it.
        if self.with(|s| s.resume_saved(&note)).is_none() && self.phase() != Phase::Recording { return }
        self.writing.borrow_mut().take_if(|job| job.path == note);
        self.to_write.borrow_mut().retain(|waiting| *waiting != note);
        self.unwritten.borrow_mut().take_if(|(of, _)| *of == note);
        elg_core::welcome::waited(&glib::user_data_dir().join("elg"), &note);
        self.saved_path.take();
        self.base_elapsed.set(self.store.borrow().as_ref().map_or(0.0, |s| s.meeting.elapsed));
        self.running_since.set(Some(Instant::now()));
        self.restarts.set(0);
        self.start_engine();
        self.reindex();
        self.show_meeting();
    }

    pub fn resume(self: &Rc<Self>) {
        if self.phase() == Phase::Idle { self.resume_saved(); return }
        if self.phase() != Phase::Stopped { return }
        self.flush_notes();
        self.cancel_countdown();
        if self.with(|s| s.resume()).is_none() { return }
        self.restarts.set(0);
        self.running_since.set(Some(Instant::now()));
        // An engine still finishing the stop goes on to the end; the next one starts after it.
        if self.draining.get().is_some() { self.after_drain.set(AfterDrain::Listen) } else { self.start_engine() }
        self.show_meeting();
    }

    pub fn save_now(self: &Rc<Self>) {
        if self.phase() != Phase::Stopped { return }
        self.cancel_countdown();
        // The end of the meeting is still being transcribed: saved as soon as it is.
        if self.draining.get().is_some() { self.after_drain.set(AfterDrain::Save); return }
        self.flush_notes();
        if let Some(path) = self.with(|s| s.save()) {
            self.reindex();
            self.open_saved(path.clone());
            self.toast(&t("Saved in your folder"));
            self.write_notes(&path, false);
        } else if self.phase() == Phase::Stopped {
            // It could not be saved (the user has been told why): try again in a while, and Save now still works.
            self.begin_countdown(30);
        }
    }

    /// Put the moments the store noted into the notepad: each changes one line,
    /// never the one being typed on, so the cursor stays where it is.
    pub fn show_noted(&self, noted: Vec<Noted>) {
        if noted.is_empty() { return }
        let b = self.notes.buffer();
        self.loading.set(true);
        // Not a step of the user's own: Ctrl+Z never takes a moment away, or half a line with it.
        b.begin_irreversible_action();
        for t in noted {
            let Some(mut start) = b.iter_at_line(t.line as i32) else { continue };
            let mut end = start;
            if !end.ends_line() { end.forward_to_line_end(); }
            // A cursor resting on the line stays where it was, in front of what is added.
            let cursor = b.iter_at_mark(&b.get_insert());
            let rests = (cursor.line() == start.line()).then(|| cursor.offset());
            let was = b.text(&start, &end, true);
            match t.text.strip_prefix(was.as_str()) {
                Some(added) => b.insert(&mut end, added),
                None => { b.delete(&mut start, &mut end); b.insert(&mut start, &t.text) }
            }
            if let Some(at) = rests { b.place_cursor(&b.iter_at_offset(at)) }
            motion::arrives(&self.notes, t.line as i32);
        }
        b.end_irreversible_action();
        self.loading.set(false);
    }

    /// The cursor moved: the store notes nothing on that line, and lets go of the rest.
    pub fn cursor_moved(&self, line: Option<usize>) {
        if self.store.borrow().as_ref().is_none_or(|s| s.editing_line() == line) { return }
        let noted = self.store.borrow_mut().as_mut().and_then(|s| s.set_editing_line(line).ok()).unwrap_or_default();
        self.show_noted(noted);
    }

    /// The user ticks or unticks a line of the notepad (Ctrl+Enter, or a click on the box).
    pub fn toggle_box(&self, line: i32) {
        // One change, not a delete and an insert: in between the item would not exist, and the
        // store would not see that its box changed.  Then the store is told, as of the user's typing.
        self.loading.set(true);
        markdown::toggle(&self.notes.buffer(), line);
        self.loading.set(false);
        self.flush_notes();
    }

    /// The saved note on screen goes back to its file.
    /// Write the saved note as it stands on the page, unless another program changed its file:
    /// then theirs is read in, and a file that was moved or deleted is not put back.
    pub fn save_saved(self: &Rc<Self>) {
        let Some(p) = self.saved_path.borrow().clone() else { return };
        if !self.saved_text.is_editable() { return }
        let b = self.saved_text.buffer();
        let known = self.saved_known.borrow().clone();
        let new = elg_core::for_file(&b.text(&b.start_iter(), &b.end_iter(), true), &known);
        match elg_core::write_unless_changed(&p, &known, &new) {
            Ok(elg_core::Kept::Written) => *self.saved_known.borrow_mut() = new,
            // Not from inside the edit that brought us here: the page is filled once it is over.
            Ok(elg_core::Kept::Changed(_)) => {
                let ui = self.clone();
                glib::idle_add_local_once(move || { ui.open_saved(p); ui.toast(&t("This note was changed in another program, so I read it in again. Your last edit here isn't in it.")) });
            }
            Ok(elg_core::Kept::Gone) => {
                let ui = self.clone();
                glib::idle_add_local_once(move || { ui.saved_path.borrow_mut().take(); ui.show_meeting(); ui.reindex(); ui.toast(&t("That note was moved or deleted in another program. I haven't put it back.")) });
            }
            Err(e) => self.toast(&elg_core::Error::Io(e).to_string()),
        }
    }

    /// Read the saved note in again when another program changed it while the window was away.
    pub fn refresh_saved(self: &Rc<Self>) {
        if self.stack.visible_child_name().as_deref() != Some("saved") { return }
        let Some(p) = self.saved_path.borrow().clone() else { return };
        if std::fs::read_to_string(&p).is_ok_and(|now| now != *self.saved_known.borrow()) { self.open_saved(p) }
    }

    pub fn flush_notes(&self) {
        if self.phase() == Phase::Idle { return }
        let b = self.notes.buffer();
        let text = b.text(&b.start_iter(), &b.end_iter(), true).to_string();
        self.with(|s| s.set_notes(&text));
    }

    pub fn show_meeting(self: &Rc<Self>) {
        if self.phase() == Phase::Idle { self.stack.set_visible_child_name(self.first_page()); self.refresh(); return }
        let (notes, title) = { let g = self.store.borrow(); let m = &g.as_ref().unwrap().meeting; (m.notes.clone(), m.title.clone()) };
        self.loading.set(true);
        let b = self.notes.buffer();
        if b.text(&b.start_iter(), &b.end_iter(), true) != notes.as_str() { b.set_text(&notes) }
        self.title.set_text(&title);
        self.loading.set(false);
        self.stack.set_visible_child_name("meeting");
        self.refresh();
        self.notes.grab_focus();
    }

    /// The page to be on with no meeting open: the meetings, or the welcome page until it is left.
    pub fn first_page(&self) -> &'static str { if self.welcome.borrow().is_some() { "welcome" } else { "home" } }

    /// Beside the red dot: which side is heard (spec promise 13a), or trouble.  The time is there on hover.
    fn show_status(&self) {
        use elg_core::meeting::Ring;
        let Some(hearing) = self.store.borrow().as_ref().map(|s| s.hearing()) else { return };
        let lag = self.lag.get();
        let deaf = self.config.borrow().engine.is_none();
        let trouble = if deaf { t("Only what you type is saved") }
            else if lag >= 120.0 { fill("Transcript is {n} min behind", &[("n", &(lag / 60.0).round())]) }
            else if lag >= 1.0 { fill("Transcript is {n} s behind", &[("n", &lag.round())]) } else { String::new() };
        let (mut pieces, mut words) = (vec![], vec![]);
        if trouble.is_empty() {
            for side in hearing.sides() {
                // Told by the mark as well as by how strong the word is, not by colour alone; the marks are one size and the names one weight, so that no word moves when a side starts to talk.
                pieces.push((match side.ring { Ring::Filled => "filled", Ring::Whole => "whole", Ring::Dotted => "dotted" }, side.name));
                words.push(side.says);
            }
        } else { pieces.push(("words", trouble.clone())); words.push(trouble) }
        // The red dot and the word are for a meeting that is heard.
        if !deaf { pieces.push(("listening", t("Listening"))) }
        self.set_status(&pieces);
        let said = if deaf { cannot_listen() } else { format!("{}\n{}", fill("Listening \u{00b7} {time}", &[("time", &clock(self.elapsed()))]), words.join("\n")) };
        self.status.set_tooltip_text(Some(&said));
        self.status.update_property(&[gtk::accessible::Property::Label(&said)]);
    }

    /// The words at the end of the title bar, each with the kind of mark that stands before it: `.hears` in pages.rs draws them, and plain words have none.
    fn set_status(&self, pieces: &[(&str, String)]) {
        let (mut pieces, mut next) = (pieces.iter(), self.status.first_child());
        while let Some(piece) = next {
            next = piece.next_sibling();
            let shown = pieces.next();
            piece.set_visible(shown.is_some());
            let (Some((kind, words)), Some(mark), Some(label)) = (shown, piece.first_child(), piece.last_child().and_downcast::<gtk::Label>()) else { continue };
            piece.set_css_classes(&[kind]);
            mark.set_visible(*kind != "words");
            label.set_text(words);
        }
    }

    /// Bring every label in line with the state.
    pub fn refresh(self: &Rc<Self>) {
        let page = self.stack.visible_child_name().unwrap_or_default();
        let phase = self.phase();
        let in_meeting = page == "meeting" || page == "summary";
        self.title.set_visible(page != "home" && page != "welcome");
        self.title.set_editable(page == "meeting");
        self.load_btn.set_visible(page == "meeting");
        self.saved_chips.set_visible(page == "saved");
        self.saved_doing.set_visible(page == "saved" && !self.saved_where.text().is_empty());
        // A red dot and the word while Elg listens; the time is there on hover.
        self.status.set_visible(in_meeting && matches!(phase, Phase::Ready | Phase::Recording));
        let can_listen = self.config.borrow().engine.is_some();
        if phase == Phase::Ready {
            self.status.set_tooltip_text((!can_listen).then(cannot_listen).as_deref());
            let waits = if can_listen { t("Not listening yet") } else { t("Can't listen yet") };
            self.status.update_property(&[gtk::accessible::Property::Label(&waits)]);
            self.set_status(&[("words", waits)]);
        } else { self.show_status() }
        self.notes_hint.set_label(&empty_page(phase, can_listen));
        // Resume is there for a stopped meeting, and after the save for as long as its note is still only the meeting.
        // And a voice is named while there is one to name.
        for (id, on) in [("resume", phase == Phase::Stopped || self.resumes_saved()), ("voice", self.voice_btn.is_visible())] {
            if let Some(action) = self.win.lookup_action(id).and_downcast::<gio::SimpleAction>() { action.set_enabled(on) }
        }
        self.in_room.set_visible(phase == Phase::Ready);
        // The file on the page is named in the title bar.
        let file = self.saved_path.borrow().as_ref().filter(|_| page == "saved").and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.file_name.set_text(&file);
        self.footer.set_visible_child_name(match phase { Phase::Ready => "ready", Phase::Stopped => "stopped", _ => "recording" });
        let in_room = self.store.borrow().as_ref().is_some_and(|s| s.meeting.in_room);
        if self.in_room.is_active() != in_room { self.in_room.set_active(in_room) }
        self.show_stopped();
        pages::fill_people(self);
        pages::fill_transcript(self);
        pages::fill_sidebar(self);
    }

    /// In the bar once a meeting is stopped: what is left to transcribe, or when it is saved.
    fn show_stopped(&self) {
        let n = self.countdown.get();
        let left = elg_core::engine::minutes_left(self.lag.get()).filter(|_| self.draining.get().is_some());
        self.stopped_text.set_text(&if let Some(n) = left {
            fill("Stopped \u{00b7} still writing down the last {n} min", &[("n", &n)])
        } else if self.countdown_timer.borrow().is_some() {
            fill("Stopped \u{00b7} saving in {n} s", &[("n", &n)])
        } else { t("Stopped \u{00b7} not saved yet") });
    }

    /// The note of the saved meeting on screen, whether its notes or its transcript is shown.
    pub fn saved_note(&self) -> Option<PathBuf> {
        let shown = self.saved_path.borrow().clone()?;
        Some(elg_core::meeting::note_of(&shown).unwrap_or(shown))
    }

    pub fn open_saved(self: &Rc<Self>, path: PathBuf) {
        // The file as it is, to tell later whether another program changed it; the page shows it
        // with plain line breaks.  A file that is not text is shown as far as it can be, and not changed.
        let (text, plain) = match String::from_utf8(std::fs::read(&path).unwrap_or_default()) {
            Ok(text) => { let plain = !text.contains('\0'); (text, plain) }
            Err(e) => (String::from_utf8_lossy(e.as_bytes()).into_owned(), false),
        };
        let page = if plain { elg_core::for_page(&text) } else { text.replace('\0', " ") };
        self.saved_text.set_editable(plain);
        if !plain { self.toast(&t("This note isn't plain text, so it's shown here but not changed.")) }
        let of = elg_core::meeting::note_of(&path);
        let note = of.clone().unwrap_or_else(|| path.clone());
        self.said_btn.set_label(&if of.is_some() { t("Notes") } else { t("Transcript") });
        self.said_btn.set_visible(of.is_some() || elg_core::meeting::transcript_path(&note).exists());
        self.loading.set(true);
        *self.saved_known.borrow_mut() = text.clone();
        // The same note read in again (written notes arrived, another program changed it) keeps the
        // cursor on its line and the page where it was; another note starts at its top.
        let b = self.saved_text.buffer();
        let again = self.saved_path.borrow().as_deref() == Some(path.as_path());
        let cursor = b.iter_at_mark(&b.get_insert());
        let (line, column) = (cursor.line(), cursor.line_offset());
        let scrolled = self.saved_text.vadjustment().map(|a| a.value());
        b.set_text(&page);
        match b.iter_at_line(line).filter(|_| again) {
            Some(mut at) => {
                let mut end = at;
                if !end.ends_line() { end.forward_to_line_end(); }
                at.forward_chars(column.min(end.line_offset()));
                b.place_cursor(&at)
            }
            // Under the title: the line the cursor is on shows its Markdown.
            None => b.place_cursor(&b.iter_at_line(1).unwrap_or_else(|| b.start_iter())),
        }
        // Opened with the keyboard, the note shows where the keyboard is.
        if self.win.gets_focus_visible() { markdown::show_cursor(&self.saved_text) }
        if let (Some(value), Some(adj)) = (if again { scrolled } else { Some(0.0) }, self.saved_text.vadjustment()) {
            glib::idle_add_local_once(move || adj.set_value(value));
        }
        pages::fill_unnamed(self, &note);
        // Cut off while they were written, or saved before they could be: said once, where they would stand.
        self.notes_missing.set(of.is_none() && elg_core::writer::able(&glib::user_data_dir().join("elg")) && elg_core::meeting::whole(&note).is_ok_and(|whole| elg_core::writer::unwritten(&whole)));
        self.loading.set(false);
        // On the meeting itself, not on its transcript.
        questions::show_count(self, of.is_none().then_some(note.as_path()));
        self.saved_title.set_text(&path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
        // A note that opens with its own title is not given the file's name above it as well.
        self.saved_title.set_visible(!page.starts_with("# "));
        // Its own title stands where every page's title does.
        self.saved_text.set_top_margin(if page.starts_with("# ") { 1 } else { 8 });
        self.title.set_text(path.file_stem().and_then(|s| s.to_str()).unwrap_or(""));
        *self.saved_path.borrow_mut() = Some(path);
        self.show_writing();
        self.stack.set_visible_child_name("saved");
        self.refresh();
        said::show(self);
    }

    /// Rebuild the vault index off the main thread; lookups keep using the old
    /// one meanwhile, and the home screen shows what is new when it is done.
    pub fn reindex(self: &Rc<Self>) {
        let Some(root) = self.store.borrow().as_ref().map(|s| s.vault().to_path_buf()) else { return };
        let index = self.index.clone();
        let questions = elg_core::Transcriber::load(&glib::user_data_dir().join("elg")).questions_dir(&root);
        let ui = self.clone();
        glib::spawn_future_local(async move {
            let read = gio::spawn_blocking(move || { let fresh = index.read().unwrap().again(&root, &questions); *index.write().unwrap() = fresh; });
            let home = ui.stack.visible_child_name().is_some_and(|page| page == "home");
            if read.await.is_err() { return }
            ui.tell_questions();
            if home { ui.refresh() }
        });
    }

    pub fn set_vault(self: &Rc<Self>, vault: PathBuf) {
        // An open meeting would be read in again as if after a crash, stopped,
        // with its engine still listening: it is finished in the vault it began in.
        if self.phase() != Phase::Idle { self.toast(&t("Finish the meeting first, then change the folder.")); return }
        let data = glib::user_data_dir().join("elg");
        match Store::open(&data, &vault) {
            Ok(s) => {
                self.vault_label.set_text(&fill("Folder: {path}", &[("path", &vault.display())]));
                self.base_elapsed.set(s.meeting.elapsed);
                if let Some(aside) = s.set_aside() { self.toast(&fill("The meeting that was open couldn't be read back. I kept the file for you: {path}", &[("path", &aside.display())])) }
                *self.store.borrow_mut() = Some(s);
                if let Err(e) = keep_vault(&config_path(), &vault) { self.toast(&fill("I couldn't save your choice of folder. ({e})", &[("e", &e)])) }
                self.config.borrow_mut().vault = Some(vault);
                self.reindex();
                self.read_calendar();
                self.show_meeting();
                // A meeting cut off by a crash comes back stopped and is saved like any other,
                // but with time to press Resume: the call may still be going on.
                if self.phase() == Phase::Stopped { self.begin_countdown(30) }
                if self.store.borrow().as_ref().is_some_and(|s| s.cut_off()) { self.toast(&t("Elg closed while listening, so the meeting stopped there. Press Resume to carry on.")) }
            }
            Err(e) => self.toast(&fill("I can't use that folder. Choose another one. ({e})", &[("e", &e)])),
        }
    }

    pub fn choose_vault(self: &Rc<Self>) {
        if self.phase() != Phase::Idle { self.toast(&t("Finish the meeting first, then change the folder.")); return }
        let ui = self.clone();
        gtk::FileDialog::builder().title(t("Choose the folder your notes go in")).build()
            .select_folder(Some(&self.win), gio::Cancellable::NONE, move |res| {
                if let Some(p) = res.ok().and_then(|f| f.path()) { ui.set_vault(p) }
            });
    }
}

/// A notification the desktop is asked to keep until it is answered; `answer` is its button
/// and what the button does.
fn notice(title: &str, body: &str, answer: Option<(&str, &str)>) -> gio::Notification {
    let n = gio::Notification::new(title);
    if !body.is_empty() { n.set_body(Some(body)) }
    if let Some((label, action)) = answer { n.set_default_action(action); n.add_button(label, action) }
    n.set_priority(gio::NotificationPriority::Urgent);
    n
}

/// A remark as a notification: its first sentence is the title, the rest is under it.
fn in_two(said: &str) -> (&str, &str) { said.split_once(". ").unwrap_or((said, "")) }

/// Whether the computer is asked to stay awake: while Elg listens, and after Stop until the
/// transcript has caught up.
fn stays_awake(phase: Phase, catching_up: bool) -> bool { phase == Phase::Recording || catching_up }

/// What an empty page says.  One that waits says so first, in words: Elg is not listening
/// yet, and Start begins it.  Where Elg cannot listen at all, that comes before everything.
fn empty_page(phase: Phase, can_listen: bool) -> String {
    let keys = t("Type your notes, or what you want to find out.\nCtrl+Enter turns a line into a checkbox. When it comes up, Elg adds who and when.\nCtrl+Shift+Enter adds what was just said.");
    if !can_listen { format!("{}\n{keys}", cannot_listen()) }
    else if phase == Phase::Ready { format!("{}\n{keys}", t("Elg isn't listening yet. Press Start when the meeting begins.")) }
    else { keys }
}

/// Without its download Elg cannot listen: said before a meeting starts, and while it is on.
fn cannot_listen() -> String { t("Elg can't listen yet. Finish setting up on the home screen.") }

/// Whether a new meeting listens as soon as it is opened: the user's setting.
pub fn auto_start() -> bool { elg_core::Transcriber::load(&glib::user_data_dir().join("elg")).auto_start }

async fn global_key(ui: Rc<Ui>) -> ashpd::Result<()> {
    use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
    use futures_util::StreamExt;
    let portal = GlobalShortcuts::new().await?;
    let session = portal.create_session().await?;
    let key = NewShortcut::new("lookup", t("Look up in your notes")).preferred_trigger(Some("CTRL+SHIFT+space"));
    portal.bind_shortcuts(&session, &[key], &ashpd::WindowIdentifier::default()).await?.response()?;
    let mut pressed = portal.receive_activated().await?;
    while pressed.next().await.is_some() {
        ui.win.present();
        lookup::open(&ui, lookup::Mode::Lookup);
    }
    Ok(())
}

fn main() -> glib::ExitCode {
    // elg doctor, status, config, models: setting Elg up from a terminal or by an assistant, without a window.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| elg_core::admin::is_command(a)) {
        let code = elg_core::admin::run(&args, &elg_core::admin::Place::here(), &mut std::io::stdout());
        std::process::exit(code);
    }
    // Note Taker was the app's name before Elg: its folders move over, once.
    elg_core::move_from_old_name(&glib::user_data_dir().join("notetaker"), &glib::user_data_dir().join("elg"));
    elg_core::move_from_old_name(&glib::user_config_dir().join("notetaker"), &glib::user_config_dir().join("elg"));
    let app = adw::Application::builder().application_id("com.github.mmichelli.Elg").build();
    app.connect_activate(|app| {
        if let Some(w) = app.active_window() { w.present(); return }
        let (tx, rx) = async_channel::unbounded::<String>();
        // Before anything is built: what is built says its texts once, in the language of that moment.
        let wrong_words = look::speak();
        let ui = pages::build(app, tx);
        let add = |name: &str, f: fn(&Rc<Ui>)| {
            let a = gio::SimpleAction::new(name, None);
            let u = ui.clone();
            a.connect_activate(move |_, _| f(&u));
            ui.win.add_action(&a);
        };
        look::follow(&ui);
        if let Some(wrong) = wrong_words { ui.toast(&wrong) }
        add("palette", commands::palette);
        add("keymap", commands::edit_keymap);
        add("check", commands::check);
        add("new", |u| u.new_meeting(auto_start()));
        // The offer on the home screen: a call that is on is listened to from the press, and the
        // calendar's meeting opens as New meeting does.
        add("take-notes", |u| if u.caller.borrow().is_some() { u.take_notes() } else { u.new_meeting(auto_start()) });
        add("home", pages::show_meetings);
        add("stop", |u| u.stop());
        add("begin", |u| u.begin());
        // One key starts the meeting that is waiting and stops the one being recorded.
        add("start-stop", |u| if u.phase() == Phase::Ready { u.begin() } else { u.stop() });
        add("close-meeting", |u| u.close_meeting());
        add("resume", |u| u.resume());
        // What the page has for the pointer, for the list of commands.
        add("voice", |u| u.voice_btn.popup());
        add("people", |u| if let Some(add) = u.add_label.ancestor(gtk::MenuButton::static_type()).and_downcast::<gtk::MenuButton>() { add.popup() });
        // Once the list of commands has closed and given the notes their focus back.
        add("leave-notes", |u| { let u = u.clone(); glib::idle_add_local_once(move || { u.notes.grab_focus(); u.notes.emit_move_focus(gtk::DirectionType::TabForward) }); });
        add("save", |u| u.save_now());
        add("summary", |u| pages::show_summary(u, true));
        add("lookup", |u| lookup::open(u, lookup::Mode::Lookup));
        add("answer-open", answer::open);
        add("answer-link", answer::link);
        add("answer-away", |u| { answer::take(u); });
        add("answer-find", answer::find);
        add("said", said::press);
        for view in [&ui.notes, &ui.saved_text] { said::in_menu(view) }
        add("said-away", |u| said::away(u));
        add("said-next", said::next);
        add("said-leave", |u| said::leave(u));
        let pick = gio::SimpleAction::new("said-pick", Some(glib::VariantTy::UINT32));
        let u = ui.clone();
        pick.connect_activate(move |_, n| if let Some(n) = n.and_then(|n| n.get::<u32>()) { said::pick(&u, n as usize) });
        ui.win.add_action(&pick);
        let choose = gio::SimpleAction::new("answer-choose", Some(glib::VariantTy::UINT32));
        let u = ui.clone();
        choose.connect_activate(move |_, n| if let Some(n) = n.and_then(|n| n.get::<u32>()) { answer::choose(&u, n as usize) });
        ui.win.add_action(&choose);
        add("load", |u| { if u.phase() == Phase::Idle { u.toast(&t("Start a meeting first")) } else { lookup::open(u, lookup::Mode::Load) } });
        gtk::Window::set_default_icon_name("com.github.mmichelli.Elg");
        add("vault", |u| u.choose_vault());
        add("models", |u| u.get_models());
        add("not-now", |u| { let c = u.caller.borrow().clone(); *u.not_now.borrow_mut() = c; u.offered.borrow_mut().answered(); u.offer_is_off(); u.refresh() });
        // From the notification: come forward and listen.
        let start = gio::SimpleAction::new("start-notes", None);
        let u = ui.clone();
        start.connect_activate(move |_, _| { u.win.present(); u.take_notes() });
        app.add_action(&start);
        // From the notification that a meeting's notes are ready: come forward with them.
        let open = gio::SimpleAction::new("open-note", Some(glib::VariantTy::STRING));
        let u = ui.clone();
        open.connect_activate(move |_, note| if let Some(note) = note.and_then(|n| n.get::<String>()) { u.win.present(); u.open_saved(note.into()) });
        app.add_action(&open);
        // Back in Elg, nobody needs calling.
        ui.win.connect_is_active_notify(|w| if let Some(app) = w.application().filter(|_| w.is_active()) { app.withdraw_notification("written") });
        let stop = gio::SimpleAction::new("stop-notes", None);
        let u = ui.clone();
        stop.connect_activate(move |_, _| { u.win.present(); u.stop() });
        app.add_action(&stop);
        add("write", |u| if let Some(p) = u.saved_note() {
            // Written notes go into the note, so that is what is shown while they are written.
            if u.saved_path.borrow().as_ref() != Some(&p) { u.open_saved(p.clone()) }
            u.write_notes(&p, true)
        });
        add("note-copy", copy::notes);
        // Tab goes on to the bar: a saved note has nothing to indent, and a tab typed into it stays in the file.
        ui.saved_text.set_accepts_tab(false);
        // Where Tab lands in the note the cursor is seen: a note opens with it under the title, on a line a few pixels high.
        // The keyboard's place is shown from the first such key's release on, so both are watched: the keyboard coming to the note, and its place being shown.
        let arrives = gtk::EventControllerFocus::new();
        let u = ui.clone();
        arrives.connect_enter(move |_| if u.win.gets_focus_visible() { markdown::show_cursor(&u.saved_text) });
        ui.saved_text.add_controller(arrives);
        let u = ui.clone();
        ui.win.connect_focus_visible_notify(move |win| if win.gets_focus_visible() && u.saved_text.has_focus() { markdown::show_cursor(&u.saved_text) });
        let u = ui.clone();
        // Once the click is over: writing changes the line the link stands in.
        ui.saved_offer.connect_activate_link(move |_, _| {
            let u = u.clone();
            glib::idle_add_local_once(move || { let _ = WidgetExt::activate_action(&u.win, "win.write", None); });
            glib::Propagation::Stop
        });
        add("settings", settings::open);
        add("transcript", |u| { u.transcript_rev.set_reveal_child(!u.transcript_rev.reveals_child()); u.watch(); pages::fill_transcript(u) });
        add("sidebar", |u| u.split.set_show_sidebar(!u.split.shows_sidebar()));
        // As the window's own close button: the notes are kept first.
        add("quit", |u| u.win.close());
        add("update", |u| u.update_now());

        commands::listen(&ui);
        lookup::follow_typing(&ui);

        // Ctrl+Z undoes the stop; while recording it stays the notepad's own undo.
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let u = ui.clone();
        keys.connect_key_pressed(move |_, key, _, mods| {
            if key == gdk::Key::z && mods == gdk::ModifierType::CONTROL_MASK && u.phase() == Phase::Stopped
                && u.stack.visible_child_name().as_deref() == Some("meeting") { u.resume(); return glib::Propagation::Stop }
            glib::Propagation::Proceed
        });
        ui.win.add_controller(keys);

        // Events from the transcription helper process.
        let u = ui.clone();
        glib::spawn_future_local(async move {
            while let Ok(line) = rx.recv().await {
                if let Some(which) = line.strip_prefix(ENDED) {
                    if which.parse() == Ok(u.engines.get()) { u.engine_ended() }
                    continue;
                }
                let Some(ev) = EngineEvent::parse(&line) else { continue };
                // Asked to stop, and still answering: it is behind, and is waited for.
                if u.draining.get().is_some() { u.draining.set(Some(Instant::now())) }
                if let EngineEvent::FellBack { why } = &ev { u.toast(&elg_core::engine::fell_back(why)); continue }
                if let EngineEvent::Lag { seconds } = ev { u.lag.set(seconds); if u.phase() == Phase::Stopped { u.show_stopped() } }
                // After the stop the engine is still finishing what it heard: that is part of the meeting.
                if u.phase() != Phase::Idle {
                    let show = matches!(ev, EngineEvent::Talking { .. } | EngineEvent::Segment { .. } | EngineEvent::Saying { .. } | EngineEvent::Nothing { .. });
                    let turn = match &ev { EngineEvent::Segment { text, lang, .. } => Some((text.clone(), lang.clone())), _ => None };
                    if let Some(s) = u.store.borrow_mut().as_mut() {
                        let _ = s.engine_event(ev);
                        // Each finished turn goes to the checker with the open checklist items.
                        if let (Some((text, lang)), Some(c)) = (turn, u.checker.borrow_mut().as_mut()) {
                            let seg = s.meeting.segments.len() - 1;
                            c.ask(seg, &s.said_before(seg), &text, &lang, s.open_items());
                        }
                    }
                    // Answers the user asked for wait for this: the speaker to finish, the talk to be written out.
                    answer::show(&u);
                    if show { u.show_status(); pages::fill_people(&u); pages::fill_transcript(&u) }
                }
            }
        });
        // The checker's answers: what it noted lands in the notepad, and an answer above the bar.
        let (vtx, vrx) = async_channel::unbounded::<(Asked, Verdict)>();
        *ui.verdicts.borrow_mut() = Some(vtx);
        let u = ui.clone();
        glib::spawn_future_local(async move {
            while let Ok((asked, verdict)) = vrx.recv().await {
                if said::found(&u, &asked, &verdict) { continue }
                u.flush_notes();
                let noted = u.store.borrow_mut().as_mut().and_then(|s| s.checked(&asked, &verdict).ok()).unwrap_or_default();
                u.show_noted(noted);
                answer::show(&u);
                pages::fill_transcript(&u);
            }
        });
        // The clock, and a regular check for vault changes made in Obsidian.
        let u = ui.clone();
        let app2 = app.clone();
        let ticks = Cell::new(0u32);
        glib::timeout_add_seconds_local(1, move || {
            if u.phase() == Phase::Recording { u.refresh() }
            answer::show(&u);
            if u.draining.get().is_some_and(|t| t.elapsed() > elg_core::engine::GIVEN_UP) {
                if let Some(c) = u.engine.borrow_mut().as_mut() { let _ = c.kill(); }
            }
            // The disk stopped taking the open meeting: said once, as long as it lasts.
            let unkept = u.store.borrow().as_ref().and_then(Store::unkept);
            if !u.told_unkept.replace(unkept.is_some()) { if let Some(why) = unkept { u.toast(&why) } }
            u.say_silent_side(&app2);
            u.keep_awake(&app2);
            let key = commands::key_of("said");
            if look::now().tips && !key.is_empty() && u.store.borrow_mut().as_mut().is_some_and(Store::question_tip) {
                u.tip(&fill("Good question. When you hear the answer, press {key} and I'll put it under your question.", &[("key", &key)]), None)
            }
            u.asked_from_outside();
            u.follow_download();
            ticks.set(ticks.get() + 1);
            if ticks.get().is_multiple_of(3) { u.watch_for_calls(&app2) }
            if ticks.get().is_multiple_of(600) { u.read_calendar() }
            if ticks.get() % 3600 == 1 { u.ask_for_update() }
            if ticks.get().is_multiple_of(30) && u.phase() == Phase::Idle { u.refresh() }   // "next" becomes "now" as the clock moves
            if ticks.get().is_multiple_of(5) {
                u.write_next();
                // The marks beside the red dot change with time too: a side that has given no sound for a minute.
                if u.phase() == Phase::Recording { let e = u.elapsed(); if let Some(s) = u.store.borrow_mut().as_mut() { s.set_elapsed(e) } u.flush_notes(); u.show_status(); }
                // Looking at every file of a large vault takes a while: it is done aside, not in the window's time.
                if !u.checking_vault.replace(true) {
                    let (index, u2) = (u.index.clone(), u.clone());
                    glib::spawn_future_local(async move {
                        let stale = gio::spawn_blocking(move || index.read().map(|i| i.is_stale()).unwrap_or(false)).await.unwrap_or(false);
                        u2.checking_vault.set(false);
                        if stale { u2.reindex() }
                    });
                }
            }
            glib::ControlFlow::Continue
        });
        let u = ui.clone();
        ui.win.connect_close_request(move |_| {
            if u.phase() == Phase::Recording { u.ask_before_closing(); return glib::Propagation::Stop }
            if u.phase() == Phase::Stopped && u.draining.get().is_some() { u.close_when_transcribed(); return glib::Propagation::Stop }
            u.flush_notes();
            u.stop_engine();
            u.write_next();
            // Notes still being written are finished out of sight; Elg ends when they are.
            if u.writing.borrow().is_some() { u.win.set_visible(false); return glib::Propagation::Stop }
            glib::Propagation::Proceed
        });

        // The lookup key, from any app, where the desktop offers it (GNOME, KDE and
        // others on Wayland).  The desktop asks the user to confirm the key once.
        let u = ui.clone();
        glib::spawn_future_local(async move {
            if let Err(e) = global_key(u).await { eprintln!("elg: no system-wide lookup key here ({e})") }
        });

        let vault = ui.config.borrow().vault.clone();
        let data = glib::user_data_dir().join("elg");
        elg_core::engine::clear_waiting(&elg_core::engine::waiting_dir(&data));
        if elg_core::welcome::first_run(&data, vault.is_some()) { welcome::open(&ui) }
        match vault { Some(v) if v.is_dir() => ui.set_vault(v), _ => ui.show_meeting() }
        // A download that was asked for goes on, and notes that waited for it are written.
        if elg_core::welcome::wanted(&data) { ui.get_models() }
        ui.write_waiting();
        ui.win.present();
    });
    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_apps_own_engine_is_never_kept_with_the_settings_of_one_day() {
        let t = tempfile::tempdir().unwrap();
        let file = t.path().join("elg").join("config.json");
        // What earlier versions left behind.
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, r#"{"vault": "/old", "engine": "/usr/lib/elg/elg-engine\t--models\t/m\t--languages\ten"}"#).unwrap();
        assert_eq!(kept_config(&file).engine, None);
        assert_eq!(kept_config(&file).vault, Some("/old".into()));
        // One the user wrote there themselves stays.
        std::fs::write(&file, r#"{"vault": "/old", "engine": "my-engine --fast"}"#).unwrap();
        keep_vault(&file, std::path::Path::new("/new")).unwrap();
        let kept = kept_config(&file);
        assert_eq!((kept.vault, kept.engine), (Some("/new".into()), Some("my-engine --fast".into())));
    }

    #[test]
    fn a_remark_is_a_notification_with_its_first_sentence_as_the_title() {
        assert_eq!(in_two("I hear you, but nothing from the call yet. If others are talking, check that you can hear them on this computer."),
            ("I hear you, but nothing from the call yet", "If others are talking, check that you can hear them on this computer."));
        assert_eq!(in_two("Jeg har ikke hørt noe ennå. Er riktig mikrofon valgt i Innstillinger?"), ("Jeg har ikke hørt noe ennå", "Er riktig mikrofon valgt i Innstillinger?"));
        assert_eq!(in_two("Nothing more to say"), ("Nothing more to say", ""));
    }

    #[test]
    fn the_computer_stays_awake_while_elg_listens_and_until_the_transcript_has_caught_up() {
        assert!(stays_awake(Phase::Recording, false));
        assert!(stays_awake(Phase::Stopped, true), "the end of the meeting is still being written down");
        assert!(stays_awake(Phase::Idle, true), "saved, and the last words are still on their way");
        for phase in [Phase::Idle, Phase::Ready, Phase::Stopped] { assert!(!stays_awake(phase, false), "{phase:?}") }
    }

    #[test]
    fn a_page_that_waits_says_in_its_first_line_that_elg_is_not_listening_yet() {
        let first = |phase, can_listen| empty_page(phase, can_listen).lines().next().unwrap().to_string();
        assert_eq!(first(Phase::Ready, true), "Elg isn't listening yet. Press Start when the meeting begins.");
        assert_eq!(first(Phase::Recording, true), "Type your notes, or what you want to find out.");
        // Without its download Elg cannot listen, before Start and after it.
        for phase in [Phase::Ready, Phase::Recording] { assert_eq!(first(phase, false), "Elg can't listen yet. Finish setting up on the home screen.") }
        // What the keys do is said under it, whatever the first line is.
        for (phase, can_listen) in [(Phase::Ready, true), (Phase::Ready, false), (Phase::Recording, true)] { assert!(empty_page(phase, can_listen).ends_with("Ctrl+Shift+Enter adds what was just said.")) }
    }
}
