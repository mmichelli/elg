//! Everything the app can be asked to do, by name, and the keys that ask for it.
//!
//! One list of actions ([`ACTIONS`]) is behind the command palette, the
//! buttons' key hints and the keymap file, in all three apps.  The keymap
//! file is written as in VS Code: later lines win, and a command with `-`
//! before it lets go of a key.
//!
//! ```json
//! [ { "key": "ctrl+k ctrl+t", "command": "transcript" },
//!   { "key": "ctrl+m", "command": "-summary" } ]
//! ```

use crate::{words::{fill, t}, Phase};
use std::{fmt, path::Path};

/// The user's keymap file, beside the app's other settings.
pub const FILE: &str = "keymap.json";

/// One thing the app can do.  `keys` are its own keys; `mod` is Ctrl, or Cmd on a Mac.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Action { pub id: &'static str, pub title: &'static str, pub keys: &'static str }

const fn action(id: &'static str, title: &'static str, keys: &'static str) -> Action { Action { id, title, keys } }

pub const ACTIONS: &[Action] = &[
    action("palette", "Show all commands", "mod+shift+p"),
    action("new", "New meeting", "mod+n"),
    action("home", "All meetings", ""),
    action("start-stop", "Start or stop the meeting", "mod+shift+s"),
    action("resume", "Resume the meeting", ""),
    action("save", "Save the meeting now", ""),
    action("close-meeting", "Close the meeting", ""),
    action("lookup", "Look up in your notes", "mod+shift+space"),
    action("load", "Start from a note", "mod+l"),
    action("summary", "Summary so far", "mod+m"),
    action("transcript", "Show or hide the transcript", "mod+t"),
    action("said", "Add what was said", "mod+shift+enter"),
    action("answer-open", "Open the answer that came up", "mod+shift+o"),
    action("answer-link", "Link the answer in your notes", "mod+shift+l"),
    action("answer-find", "Find the answer to what was just asked", "mod+shift+a"),
    action("voice", "Who is speaking?", ""),
    action("people", "Add people", ""),
    // The key is GTK's own, and cannot be changed: it is in the name to be found.
    action("leave-notes", "Leave the notes (Ctrl+Tab)", ""),
    action("write", "Write the notes again", ""),
    action("note-transcript", "Read the transcript, or go back to the note", ""),
    action("note-rename", "Rename a speaker", ""),
    action("note-word", "Correct a word", ""),
    action("note-copy", "Copy the notes", ""),
    action("note-open", "Open the note", ""),
    action("note-download", "Save a copy…", ""),
    action("note-questions", "Questions from this meeting", ""),
    action("note-follow-up", "Start a follow-up meeting", ""),
    action("settings", "Settings", "mod+,"),
    action("keymap", "Change the shortcuts", ""),
    action("sidebar", "Show or hide the list of meetings", "f9"),
    action("vault", "Choose the folder for your notes", ""),
    action("models", "Finish setting up", ""),
    action("check", "Check Elg", ""),
    // Ctrl+Q is how Linux desktops quit; the Mac has Cmd+Q and Windows Alt+F4 of their own.
    action("quit", "Quit Elg", if cfg!(target_os = "linux") { "mod+q" } else { "" }),
];

/// What the keymap file holds when it is first opened.
pub const EXAMPLE: &str = "// Your own keys for Elg.  Later lines win; a \"-\" before a command lets go of its key.\n// The commands are listed in the guide, and with their keys under \"Show all commands\".\n[\n  // { \"key\": \"ctrl+k ctrl+t\", \"command\": \"transcript\" },\n  // { \"key\": \"ctrl+m\", \"command\": \"-summary\" }\n]\n";

/// Make the keymap file with its explanation, unless there is one.
pub fn make_file(path: &Path) -> std::io::Result<()> {
    if path.exists() { return Ok(()) }
    if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)? }
    std::fs::write(path, EXAMPLE)
}

/// A key with what is held down with it.  `name` is the letter or sign, or a
/// word such as `enter`, `space`, `escape`, `f9`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Key { pub ctrl: bool, pub alt: bool, pub shift: bool, pub cmd: bool, pub name: String }

const NAMES: &[&str] = &["enter", "space", "tab", "escape", "backspace", "delete", "up", "down", "left", "right", "home", "end", "pageup", "pagedown",
    "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12"];

/// Shift, off the Mac.  Windows' own font draws the arrow as a speck, so there it is spelled out.
const SHIFT: &str = if cfg!(windows) { "Shift" } else { "\u{21e7}" };

impl Key {
    /// `ctrl+shift+p`, in any order.  None when there is no such key.
    pub fn parse(text: &str, mac: bool) -> Option<Key> {
        let text = text.trim().to_lowercase();
        // The sign "+" is a key too: "ctrl++".
        let (held, name) = match text.strip_suffix("++") { Some(held) => (held, "+"), None => text.rsplit_once('+').unwrap_or(("", &text)) };
        let mut key = Key::default();
        for h in held.split('+').filter(|h| !h.is_empty()) {
            match h.trim() {
                "ctrl" | "control" => key.ctrl = true,
                "alt" | "option" => key.alt = true,
                "shift" => key.shift = true,
                "cmd" | "meta" | "super" | "win" => key.cmd = true,
                "mod" if mac => key.cmd = true,
                "mod" => key.ctrl = true,
                _ => return None,
            }
        }
        let name = match name.trim() { "esc" => "escape", "return" => "enter", "del" => "delete", other => other };
        if name.chars().count() != 1 && !NAMES.contains(&name) { return None }
        key.name = name.into();
        Some(key)
    }

    /// Whether the key types or moves something when an action does not take it.
    fn types(&self) -> bool {
        let function_key = self.name.len() > 1 && self.name.starts_with('f');
        !self.ctrl && !self.alt && !self.cmd && !function_key
    }

    /// As the buttons show it: `Ctrl ⇧ P`, `Ctrl Shift P` on Windows, or `⇧⌘P` on a Mac.
    fn shown(&self, mac: bool) -> String {
        let mut name = self.name.clone();
        if let Some(first) = name.get_mut(0..1) { first.make_ascii_uppercase() }
        // A Mac's keyboard calls it Return.
        if mac && name == "Enter" { name = "Return".into() }
        // The one key with a word on it that every language has its own for.
        if name == "Space" { name = t("Space") }
        let signs = if mac {
            [(self.ctrl, "\u{2303}"), (self.alt, "\u{2325}"), (self.shift, "\u{21e7}"), (self.cmd, "\u{2318}")]
        } else {
            [(self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.cmd, "Super"), (self.shift, SHIFT)]
        };
        let mut parts: Vec<&str> = signs.iter().filter(|(held, _)| *held).map(|(_, sign)| *sign).collect();
        parts.push(&name);
        parts.join(if mac { "" } else { " " })
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (on, name) in [(self.ctrl, "ctrl+"), (self.alt, "alt+"), (self.shift, "shift+"), (self.cmd, "cmd+")] { if on { f.write_str(name)? } }
        f.write_str(&self.name)
    }
}

/// What a key press comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Run(&'static str),
    /// The first of two keys: the next one decides.
    Wait,
    /// The second key belonged to nothing.  It is used up.
    Broken,
    /// No action's key: it goes where it would have gone.
    Nothing,
}

/// One or two keys, and the action they run.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Binding { keys: Vec<Key>, id: &'static str }

#[derive(Debug, Clone, Default)]
pub struct Keymap { bindings: Vec<Binding>, mac: bool, first: Option<Key> }

#[derive(serde::Deserialize)]
struct Line { key: String, command: String }

impl Keymap {
    /// The app's own keys, changed by the user's file.  Also what was wrong in the file, to be shown.
    pub fn read(text: &str, mac: bool) -> (Keymap, Vec<String>) {
        let own = ACTIONS.iter().filter(|a| !a.keys.is_empty()).filter_map(|a| Some(Binding { keys: vec![Key::parse(a.keys, mac)?], id: a.id }));
        let mut map = Keymap { bindings: own.collect(), mac, first: None };
        let mut wrong = vec![];
        let plain = without_comments(text);
        if plain.trim().is_empty() { return (map, wrong) }
        let lines: Vec<Line> = match serde_json::from_str(&plain) { Ok(l) => l, Err(e) => return (map, vec![fill("The file with your shortcuts has a mistake in it, so Elg's own are used. ({e})", &[("e", &e)])]) };
        for line in lines {
            if let Err(why) = map.add(&line) { wrong.push(why) }
        }
        (map, wrong)
    }

    pub fn load(file: &Path, mac: bool) -> (Keymap, Vec<String>) { Keymap::read(&std::fs::read_to_string(file).unwrap_or_default(), mac) }

    fn add(&mut self, line: &Line) -> Result<(), String> {
        let keys: Vec<Key> = line.key.split_whitespace().map(|k| Key::parse(k, self.mac).ok_or_else(|| fill("There is no key \"{k}\"", &[("k", &k)]))).collect::<Result<_, _>>()?;
        let (gone, id) = match line.command.strip_prefix('-') { Some(id) => (true, id), None => (false, line.command.as_str()) };
        let Some(action) = ACTIONS.iter().find(|a| a.id == id) else { return Err(fill("There is no command \"{id}\"", &[("id", &id)])) };
        if gone { self.bindings.retain(|b| b.keys != keys || b.id != action.id); return Ok(()) }
        let Some(first) = keys.first().filter(|_| keys.len() <= 2) else { return Err(fill("\"{key}\" has to be one key, or two in a row", &[("key", &line.key)])) };
        if first.types() { return Err(fill("\"{first}\" alone is for typing: hold Ctrl, Alt, or Cmd with it", &[("first", first)])) }
        // A key has one meaning: a first key of two is not also a key of its own.
        self.bindings.retain(|b| !b.keys.starts_with(&keys) && !keys.starts_with(&b.keys));
        self.bindings.push(Binding { keys, id: action.id });
        Ok(())
    }

    /// Whether the first of two keys was pressed, so that the next one is the keymap's.
    pub fn waits(&self) -> bool { self.first.is_some() }

    pub fn press(&mut self, key: &Key) -> Press {
        if let Some(first) = self.first.take() {
            let second = self.bindings.iter().find(|b| matches!(b.keys.as_slice(), [one, two] if *one == first && two == key));
            return second.map_or(Press::Broken, |b| Press::Run(b.id));
        }
        let Some(binding) = self.bindings.iter().find(|b| b.keys[0] == *key) else { return Press::Nothing };
        if binding.keys.len() == 1 { return Press::Run(binding.id) }
        self.first = Some(key.clone());
        Press::Wait
    }

    /// The keys for an action as its button shows them; the user's own come first.  Empty without any.
    pub fn shown(&self, id: &str) -> String {
        self.bindings.iter().rev().find(|b| b.id == id).map(|b| b.keys.iter().map(|k| k.shown(self.mac)).collect::<Vec<_>>().join(" ")).unwrap_or_default()
    }

    /// Every key and its action, for an app that looks them up itself.
    pub fn all(&self) -> impl Iterator<Item = (String, &'static str)> + '_ {
        self.bindings.iter().map(|b| (b.keys.iter().map(Key::to_string).collect::<Vec<_>>().join(" "), b.id))
    }
}

/// JSON as people write it in VS Code: comments, and a comma after the last line.
fn without_comments(text: &str) -> String {
    let (mut out, mut rest, mut quoted) = (String::with_capacity(text.len()), text, false);
    while let Some(c) = rest.chars().next() {
        if !quoted && rest.starts_with("//") { rest = &rest[rest.find('\n').unwrap_or(rest.len())..]; continue }
        if !quoted && rest.starts_with("/*") { rest = rest.find("*/").map_or("", |end| &rest[end + 2..]); continue }
        let taken = if quoted && c == '\\' { rest.chars().take(2).map(char::len_utf8).sum() } else { c.len_utf8() };
        if c == '"' { quoted = !quoted }
        if !quoted && matches!(c, ']' | '}') {
            let end = out.trim_end().len();
            if out[..end].ends_with(',') { out.truncate(end - 1) }
        }
        out.push_str(&rest[..taken]);
        rest = &rest[taken..];
    }
    out
}

/// How well what was typed fits a title, or None: whole words before starts
/// of words, and those before letters that only come in the right order.
fn fit(typed: &str, title: &str) -> Option<u32> {
    let title = title.to_lowercase();
    if title.contains(typed) { return Some(if title.starts_with(typed) { 0 } else { 1 }) }
    if typed.split_whitespace().all(|t| title.split_whitespace().any(|w| w.starts_with(t))) { return Some(2) }
    let first: String = title.split_whitespace().filter_map(|w| w.chars().next()).collect();
    first.contains(typed).then_some(3)
}

/// Whether an action has anything to do while a meeting is at `phase`; `answer`
/// is whether an answer from the questions and answers is up.
pub fn can(id: &str, phase: Phase, answer: bool) -> bool {
    match id {
        "resume" | "save" => phase == Phase::Stopped,
        "close-meeting" => phase == Phase::Ready,
        "start-stop" => matches!(phase, Phase::Ready | Phase::Recording),
        "load" | "transcript" | "summary" | "said" => phase != Phase::Idle,
        "new" | "home" => phase == Phase::Idle,
        id if of_the_note(id) => phase == Phase::Idle,
        "answer-open" | "answer-link" => answer,
        "answer-find" => phase == Phase::Recording,
        // Only the Linux app runs these so far.
        "voice" => cfg!(target_os = "linux") && phase == Phase::Recording,
        "people" | "leave-notes" => cfg!(target_os = "linux") && phase != Phase::Idle,
        "check" => cfg!(target_os = "linux"),
        _ => true,
    }
}

/// Whether an action is done with the saved note on screen, and so has
/// nothing to do anywhere else.
pub fn of_the_note(id: &str) -> bool { id == "write" || id.starts_with("note-") }

/// Whether such an action has anything to do in the meeting at `note`.  Where nothing was said, because the
/// meeting was closed before it was started or nothing was heard, there are no notes to write, nobody to name,
/// and no transcript to read.
pub fn of_use(id: &str, note: &Path) -> bool {
    match id {
        "write" | "note-rename" => crate::meeting::whole(note).is_ok_and(|whole| !crate::meeting::speakers_in(&whole).is_empty()),
        "note-transcript" => crate::meeting::transcript_path(note).exists(),
        _ => true,
    }
}

/// The actions the palette lists for what was typed, best first, where each can be used now,
/// with what is done with the note on screen before the rest.  `saved` is whether a saved
/// meeting is on screen: there what was said can be shown and the stop undone.  `enabled`
/// is asked of every action: the app knows more than the phase, and whether that stop still can be.
pub fn listed(typed: &str, phase: Phase, answer: bool, saved: bool, enabled: impl Fn(&str) -> bool) -> Vec<&'static Action> {
    let mut now: Vec<&Action> = find(typed).into_iter()
        .filter(|a| (can(a.id, phase, answer) || (saved && matches!(a.id, "said" | "resume"))) && enabled(a.id) && (saved || !of_the_note(a.id))).collect();
    // `sort_by_key` keeps the order within each.
    now.sort_by_key(|a| !of_the_note(a.id));
    now
}

/// Whether a key pressed on the home screen begins a search with what it types: a letter or
/// a figure.  Space is for the button the keyboard is on, and a key held with Ctrl, Alt or
/// Cmd (`command`) is a command.
pub fn begins_search(types: char, command: bool) -> bool { !command && types.is_alphanumeric() }

/// The actions the palette lists for what was typed, best first.
pub fn find(typed: &str) -> Vec<&'static Action> { find_as(typed, &crate::words::t) }

/// The same, where `said` gives an action's name in the user's language.  The
/// English name is known too: it is what the guide and other people call it;
/// and so is its id, as the keys file names it.
pub fn find_as(typed: &str, said: &dyn Fn(&str) -> String) -> Vec<&'static Action> {
    let typed = typed.trim().to_lowercase();
    // Looking up is searching: that is the word on the home screen's button.
    let also = |a: &Action| if a.id == "lookup" { "Search your notes" } else { a.title };
    let names = |a: &Action| [said(a.title), a.title.to_string(), a.id.replace('-', " "), said(also(a)), also(a).to_string()];
    let mut found: Vec<(u32, &Action)> = ACTIONS.iter().filter(|a| a.id != "palette").filter_map(|a| Some((names(a).iter().filter_map(|name| fit(&typed, name)).min()?, a))).collect();
    found.sort_by_key(|(how, _)| *how);
    found.into_iter().map(|(_, a)| a).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(s: &str) -> Key { Key::parse(s, false).unwrap() }

    #[test]
    fn the_list_has_only_what_can_be_used_where_the_user_is_and_a_notes_own_first() {
        let ids = |phase: Phase, saved: bool, resumes: bool| listed("", phase, false, saved, |id| id != "resume" || phase == Phase::Stopped || resumes).iter().map(|a| a.id).collect::<Vec<_>>();
        // The home screen: nothing that is done with a note, and nothing of a meeting.
        let home = ids(Phase::Idle, false, true);
        assert!(home.contains(&"new") && !home.iter().any(|id| of_the_note(id) || matches!(*id, "said" | "resume" | "save")), "{home:?}");
        // A saved meeting on screen: what is done with its note first, then the rest, with what was said.
        let saved = ids(Phase::Idle, true, false);
        let rest = saved.iter().position(|id| !of_the_note(id)).unwrap();
        assert_eq!(saved[..rest], ["write", "note-transcript", "note-rename", "note-word", "note-copy", "note-open", "note-download", "note-questions", "note-follow-up"]);
        assert!(saved[rest..].contains(&"said") && saved[rest..].contains(&"new") && !saved[rest..].iter().any(|id| of_the_note(id) || *id == "resume"), "{saved:?}");
        // Its stop is undone only where the app says it still can be.
        assert!(ids(Phase::Idle, true, true).contains(&"resume"));
        // While a meeting is on, a saved one on screen has what was said, and nothing done with its note.
        let beside = ids(Phase::Recording, true, false);
        assert!(beside.contains(&"said") && !beside.iter().any(|id| of_the_note(id) || *id == "resume"), "{beside:?}");
        assert!(ids(Phase::Stopped, false, false).contains(&"resume"));
        // What the app has switched off is not listed, whatever the phase.
        assert!(!listed("", Phase::Recording, false, false, |id| id != "start-stop").iter().any(|a| a.id == "start-stop"));
        // And what was typed still chooses among them.
        assert_eq!(listed("copy the notes", Phase::Idle, false, true, |_| true)[0].id, "note-copy");
        assert!(listed("copy the notes", Phase::Idle, false, false, |_| true).iter().all(|a| a.id != "note-copy"));
    }

    #[test]
    fn check_elg_is_a_command_whatever_the_meeting_is_doing() {
        assert!(ACTIONS.iter().any(|a| a.id == "check" && a.title == "Check Elg"));
        for phase in [Phase::Idle, Phase::Ready, Phase::Recording, Phase::Stopped] { assert_eq!(can("check", phase, false), cfg!(target_os = "linux"), "{phase:?}") }
    }
    fn map(json: &str) -> Keymap { Keymap::read(json, false).0 }

    #[test]
    fn a_letter_or_a_figure_typed_on_the_home_screen_begins_a_search() {
        for types in ['b', 'B', 'ø', 'Å', '7'] { assert!(begins_search(types, false), "{types}") }
        for types in [' ', '-', '/', '?', '\t'] { assert!(!begins_search(types, false), "{types:?}") }
        assert!(!begins_search('n', true), "Ctrl+N is a command");
    }

    #[test]
    fn look_up_is_found_by_the_word_on_the_home_screen_s_button_too() {
        assert_eq!(find("search").first().map(|a| a.id), Some("lookup"));
        assert_eq!(find("look up").first().map(|a| a.id), Some("lookup"));
        let nb = |en: &str| match en { "Look up in your notes" => "Slå opp i notatene dine".to_string(), "Search your notes" => "Søk i notatene dine".into(), other => other.into() };
        assert_eq!(find_as("søk", &nb).first().map(|a| a.id), Some("lookup"));
        assert_eq!(find("").len(), ACTIONS.len() - 1, "nothing typed lists them all, once");
    }

    #[test]
    fn naming_a_voice_adding_people_and_leaving_the_notes_are_commands_of_a_meeting() {
        // Only the Linux app runs them so far: the others are not offered what they cannot do.
        let linux = cfg!(target_os = "linux");
        assert_eq!(find("who is").first().map(|a| a.id), Some("voice"));
        assert_eq!(can("voice", Phase::Recording, false), linux);
        assert!(!can("voice", Phase::Ready, false) && !can("voice", Phase::Idle, false), "nobody is speaking");
        for id in ["people", "leave-notes"] {
            assert!(ACTIONS.iter().any(|a| a.id == id), "{id}");
            assert_eq!(can(id, Phase::Ready, false), linux, "{id}");
            assert_eq!(can(id, Phase::Recording, false), linux, "{id}");
            assert!(!can(id, Phase::Idle, false), "{id}: there is no meeting");
        }
    }

    #[test]
    fn a_key_is_read_in_any_order_and_case() {
        assert_eq!(key("Shift+Ctrl+P"), Key { ctrl: true, shift: true, name: "p".into(), ..Key::default() });
        assert_eq!(key("ctrl++").name, "+");
        assert_eq!(key("esc"), key("escape"));
        for wrong in ["", "ctrl+", "ctrl+banana", "hyper+x"] { assert_eq!(Key::parse(wrong, false), None, "{wrong}") }
    }

    #[test]
    fn mod_is_cmd_on_a_mac_and_ctrl_elsewhere() {
        assert!(Key::parse("mod+n", true).unwrap().cmd);
        assert!(Key::parse("mod+n", false).unwrap().ctrl);
    }

    #[test]
    fn every_action_has_a_name_of_its_own_and_keys_nobody_else_has() {
        for mac in [false, true] {
            let mut seen = vec![];
            for a in ACTIONS {
                assert_eq!(ACTIONS.iter().filter(|b| b.id == a.id).count(), 1, "{}", a.id);
                if a.keys.is_empty() { continue }
                let k = Key::parse(a.keys, mac).unwrap_or_else(|| panic!("{}", a.keys));
                assert!(!seen.contains(&k), "{} twice", a.keys);
                seen.push(k);
            }
        }
    }

    #[test]
    fn without_a_file_the_apps_own_keys_work() {
        let mut m = map("");
        assert_eq!(m.press(&key("ctrl+n")), Press::Run("new"));
        assert_eq!(m.press(&key("ctrl+j")), Press::Nothing);
        assert_eq!(m.shown("new"), "Ctrl N");
        assert_eq!(m.shown("palette"), format!("Ctrl {SHIFT} P"));
        assert_eq!(m.shown("save"), "");
    }

    #[test]
    fn the_users_key_wins_and_shows() {
        let mut m = map(r#"[{"key": "ctrl+n", "command": "transcript"}]"#);
        assert_eq!(m.press(&key("ctrl+n")), Press::Run("transcript"));
        assert_eq!(m.shown("transcript"), "Ctrl N");
        assert_eq!(m.shown("new"), "", "its key was taken");
        assert_eq!(m.press(&key("ctrl+t")), Press::Run("transcript"), "the old key still works");
    }

    #[test]
    fn a_minus_lets_go_of_a_key() {
        let mut m = map(r#"[{"key": "ctrl+m", "command": "-summary"}]"#);
        assert_eq!(m.press(&key("ctrl+m")), Press::Nothing);
        assert_eq!(m.shown("summary"), "");
    }

    #[test]
    fn two_keys_after_each_other() {
        let mut m = map(r#"[{"key": "ctrl+k ctrl+t", "command": "transcript"}]"#);
        assert_eq!(m.press(&key("ctrl+k")), Press::Wait);
        assert_eq!(m.press(&key("ctrl+t")), Press::Run("transcript"));
        assert_eq!(m.press(&key("ctrl+k")), Press::Wait);
        assert_eq!(m.press(&key("x")), Press::Broken, "the second key was not one of them, and is not typed either");
        assert_eq!(m.press(&key("x")), Press::Nothing);
        assert_eq!(m.shown("transcript"), "Ctrl K Ctrl T");
    }

    #[test]
    fn comments_and_a_last_comma_are_fine() {
        let (mut m, wrong) = Keymap::read("// mine\n[ /* a \"note\" */ {\"key\": \"f2\", \"command\": \"new\"}, ]", false);
        assert_eq!(wrong, Vec::<String>::new());
        assert_eq!(m.press(&key("f2")), Press::Run("new"));
        assert_eq!(Keymap::read(EXAMPLE, false).1, Vec::<String>::new());
    }

    #[test]
    fn a_line_that_is_wrong_is_named_and_the_rest_works() {
        let (mut m, wrong) = Keymap::read(r#"[{"key": "ctrl+banana", "command": "new"}, {"key": "f2", "command": "fly"}, {"key": "f3", "command": "new"}]"#, false);
        assert_eq!(wrong, ["There is no key \"ctrl+banana\"", "There is no command \"fly\""]);
        assert_eq!(m.press(&key("f3")), Press::Run("new"));
        let (mut m, wrong) = Keymap::read("[{", false);
        assert_eq!(wrong.len(), 1);
        assert_eq!(m.press(&key("ctrl+n")), Press::Run("new"), "a broken file leaves the app's own keys");
    }

    #[test]
    fn a_plain_letter_cannot_be_an_actions_key() {
        // It could no longer be typed in the notes.
        for k in ["n", "shift+n", "space", "enter"] {
            let (mut m, wrong) = Keymap::read(&format!(r#"[{{"key": "{k}", "command": "new"}}]"#), false);
            assert_eq!(wrong.len(), 1, "{k}");
            assert_eq!(m.press(&key(k)), Press::Nothing);
        }
    }

    #[test]
    fn mac_keys_show_as_on_a_mac() {
        let (m, _) = Keymap::read("", true);
        assert_eq!(m.shown("palette"), "\u{21e7}\u{2318}P");
        assert_eq!(m.shown("said"), "\u{21e7}\u{2318}Return");
        assert_eq!(m.shown("lookup"), "\u{21e7}\u{2318}Space");
    }

    #[test]
    fn quitting_has_the_desktops_own_key() {
        // Ctrl+Q on Linux; the Mac and Windows quit by their own keys, so none is added there.
        let (m, _) = Keymap::read("", false);
        assert_eq!(m.shown("quit"), if cfg!(target_os = "linux") { "Ctrl Q" } else { "" });
        assert!(ACTIONS.iter().any(|a| a.id == "quit"));
        for phase in [Phase::Idle, Phase::Ready, Phase::Recording, Phase::Stopped] { assert!(can("quit", phase, false)) }
    }

    #[test]
    fn only_what_can_be_done_now_is_offered() {
        for (id, phases) in [("save", "Stopped"), ("close-meeting", "Ready"), ("new", "Idle"), ("start-stop", "Ready Recording"), ("settings", "Idle Ready Recording Stopped")] {
            for phase in [Phase::Idle, Phase::Ready, Phase::Recording, Phase::Stopped] {
                assert_eq!(can(id, phase, false), phases.contains(&format!("{phase:?}")), "{id} {phase:?}");
            }
        }
        assert!(can("answer-open", Phase::Recording, true) && !can("answer-open", Phase::Recording, false));
        assert!(can("said", Phase::Stopped, false) && !can("said", Phase::Idle, false));
        assert!(can("answer-find", Phase::Recording, false) && !can("answer-find", Phase::Stopped, false));
    }

    #[test]
    fn the_palette_finds_by_the_letters_typed() {
        let ids = |q: &str| find(q).iter().map(|a| a.id).collect::<Vec<_>>();
        assert_eq!(ids("").len(), ACTIONS.len() - 1, "everything but the palette itself");
        assert_eq!(ids("new meeting")[0], "new");
        assert_eq!(ids("tran")[0], "transcript");
        assert_eq!(ids("sett")[0], "settings");
        assert_eq!(ids("ssf")[0], "summary", "first letters");
        assert!(ids("qqq").is_empty());
    }

    #[test]
    fn the_palette_finds_by_the_name_in_the_users_language_and_in_english() {
        let said = |title: &str| match title { "Settings" => "Innstillinger".to_string(), "New meeting" => "Nytt møte".to_string(), other => other.to_string() };
        let ids = |q: &str| find_as(q, &said).iter().map(|a| a.id).collect::<Vec<_>>();
        assert_eq!(ids("innst"), ["settings"]);
        assert_eq!(ids("sett")[0], "settings", "the English name is still known");
        assert_eq!(ids("nytt møte")[0], "new");
        assert_eq!(ids("new meeting")[0], "new");
        assert_eq!(ids("").len(), ACTIONS.len() - 1);
    }

    #[test]
    fn a_meeting_in_which_nothing_was_said_has_no_notes_to_write_and_nobody_to_name() {
        let t = tempfile::tempdir().unwrap();
        let note = t.path().join("2026-12-25 Ideas.md");
        let all = ["write", "note-transcript", "note-rename", "note-word", "note-copy"];
        let useful = || all.into_iter().filter(|id| of_use(id, &note)).collect::<Vec<_>>();
        std::fs::write(&note, "# Ideas\n\n- pricing\n").unwrap();
        assert_eq!(useful(), ["note-word", "note-copy"]);
        // What was said stands beside the note.
        let (said, transcript) = ("## Transcript\n\n**Anna** (00:01): We raise the price.\n", crate::meeting::transcript_path(&note));
        std::fs::create_dir_all(transcript.parent().unwrap()).unwrap();
        std::fs::write(&transcript, said).unwrap();
        assert_eq!(useful(), all);
        // A meeting saved by an earlier version has it in the note.
        std::fs::remove_file(&transcript).unwrap();
        std::fs::write(&note, format!("# Ideas\n\n{said}")).unwrap();
        assert_eq!(useful(), ["write", "note-rename", "note-word", "note-copy"]);
    }

    #[test]
    fn what_is_done_with_a_saved_note_is_in_the_list_too() {
        let ids = |q: &str| find(q).iter().map(|a| a.id).collect::<Vec<_>>();
        assert_eq!(ids("rename")[0], "note-rename");
        assert_eq!(ids("save a c")[0], "note-download");
        // An action is found by its id too, as the keys file and the guide name it.
        assert_eq!(ids("download")[0], "note-download");
        assert_eq!(ids("follow")[0], "note-follow-up");
        assert_eq!(ids("open the note")[0], "note-open");
        // They are the note's own, and so is writing its notes again; the rest is for everywhere.
        let note: Vec<&str> = ACTIONS.iter().map(|a| a.id).filter(|id| of_the_note(id)).collect();
        assert_eq!(note, ["write", "note-transcript", "note-rename", "note-word", "note-copy", "note-open", "note-download", "note-questions", "note-follow-up"]);
        // The notes are copied by the name anybody would type for it.
        assert_eq!(ids("copy")[0], "note-copy");
        assert!(!of_the_note("transcript") && !of_the_note("new"));
        // With a meeting open there is no saved note on screen.
        for id in note { assert!(!can(id, Phase::Recording, false), "{id}"); assert!(can(id, Phase::Idle, false), "{id}") }
    }
}
