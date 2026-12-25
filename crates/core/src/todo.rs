//! What is still to do after the meetings of the last while (spec promise 13c):
//! the action items in the saved notes that nobody has ticked, yours first.
//! The notes are where they are kept; here they are only found, and ticked for the user.
use crate::checklist;
use std::{collections::{BTreeMap, HashMap}, path::PathBuf};

/// Items older than this are left in their notes.
pub const DAYS: i64 = 30;

/// A box in one note: its words as they stand, whether it is ticked, and
/// whether it is an action item or only on somebody's list.
#[derive(Debug, Clone, PartialEq)]
pub struct Box { pub words: String, pub done: bool, pub action: bool }

/// A saved note of the last while, as it was last read.
#[derive(Debug, Clone)]
pub struct Note { pub path: PathBuf, pub title: String, pub date: String, pub people: Vec<String>, pub boxes: Vec<Box> }

/// Something to do.  `key` names it when it is ticked; `path` is the newest note that has it.
#[derive(Debug, Clone, PartialEq)]
pub struct ToDo { pub key: String, pub who: String, pub what: String, pub mine: bool, pub done: bool, pub path: PathBuf, pub title: String, pub date: String }

impl ToDo {
    /// The meeting's name as it stands beside the words, before the day.  A long one is cut here, so that neither
    /// the day nor the words have to give way to it.  It gives up a few letters more where that keeps the words
    /// on one line; words that need two lines leave it its room.
    pub fn beside(&self) -> String {
        const MOST: usize = 22;
        const FEWEST: usize = 10;
        let words = self.what.chars().count() + if self.who.is_empty() { 0 } else { self.who.chars().count() + 2 };
        // The page is 640 pixels wide, and holds 65 letters of the words, or 72 of the name, which is set smaller.
        let left = 650usize.saturating_sub(10 * words) / 9;
        let room = if left < FEWEST { MOST } else { left.min(MOST) };
        if self.title.chars().count() <= room { return self.title.clone() }
        let start: String = self.title.chars().take(room - 1).collect();
        format!("{}…", start.trim_end())
    }
}

/// What names an item: who it is for and what is to be done, whatever its stops and capitals
/// and however the note puts it.  "Me: I'll send it.", "Me will send it" and "I'll send it"
/// are one item, and a copy carried to the next meeting is the same item.
fn key(words: &str, people: &[String]) -> String {
    let (who, what) = owner(words, people);
    format!("{} {what}", if mine(&who) { "me" } else { &who }).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect::<Vec<_>>().join(" ")
}

/// Whether the name on an item is the user's own.
fn mine(who: &str) -> bool { ["me", "i", "jeg", "meg"].contains(&who.to_lowercase().as_str()) }

/// The boxes of a note.
pub fn boxes(note: &str) -> Vec<Box> {
    let text = crate::notelang::english(note).0;
    let mut action = false;
    // Which lines stand under "Action items", in the part of the note that Elg wrote.
    let mut under = vec![];
    let mut notes = false;
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("## ") { notes = name.trim() == "Notes"; action = false }
        else if let Some(name) = line.strip_prefix("### ") { let name = name.to_lowercase(); action = notes && (name.starts_with("action item") || name.starts_with("oppgave")) }
        under.push(action);
    }
    checklist::items(&text).into_iter().map(|i| Box { action: under.get(i.line).copied().unwrap_or(false), words: i.words, done: i.done }).collect()
}

/// Who an item is for, and what is to be done: "Anna: book the room", "Me will send it".
fn owner(words: &str, people: &[String]) -> (String, String) {
    let plain = words.replace("**", "");
    let plain = plain.trim();
    // "I'll send it" is the user's own, with their name in front of it or not.
    let will = |what: &str| ["I'll ", "I\u{2019}ll ", "I will ", "Jeg skal "].iter().find_map(|w| what.strip_prefix(w)).map(|what| what.trim().to_string());
    if let Some((who, what)) = plain.split_once(": ") {
        if !who.is_empty() && who.split_whitespace().count() <= 3 && who.chars().count() <= 40 {
            let (who, what) = (who.trim(), what.trim());
            return (who.into(), mine(who).then_some(what).and_then(will).unwrap_or_else(|| what.into()))
        }
    }
    if let Some(what) = will(plain) { return ("Me".into(), what) }
    let first_two = plain.split_whitespace().take(2).collect::<Vec<_>>().join(" ");
    let speaker = Some(first_two).filter(|n| n.starts_with("Speaker "));
    for who in people.iter().chain(speaker.iter()).map(String::as_str).chain(["Me", "I", "Jeg", "Meg"]) {
        for verb in [" will ", " to ", " skal ", " vil "] {
            if let Some(what) = plain.strip_prefix(who).and_then(|r| r.strip_prefix(verb)) { return (who.into(), what.trim().into()) }
        }
    }
    (String::new(), plain.into())
}

/// The list, from the notes with the newest first.  What the newest copy of an item says
/// counts.  Those in `ticked` were ticked here a moment ago and stay, to be taken back.
pub fn list(notes: &[Note], ticked: &HashMap<String, Vec<PathBuf>>) -> Vec<ToDo> {
    let mut newest: BTreeMap<String, (usize, bool, &str)> = BTreeMap::new();
    let mut order: Vec<String> = vec![];
    let mut actions: HashMap<String, &Note> = HashMap::new();
    for (n, note) in notes.iter().enumerate() {
        for b in &note.boxes {
            let key = key(&b.words, &note.people);
            if key.is_empty() { continue }
            if !newest.contains_key(&key) { newest.insert(key.clone(), (n, b.done, &b.words)); order.push(key.clone()) }
            if b.action { actions.entry(key).or_insert(note); }
        }
    }
    let mut all: Vec<ToDo> = order.into_iter().filter_map(|key| {
        let (n, done, words) = newest[&key];
        let from = actions.get(&key)?;
        if done && !ticked.contains_key(&key) { return None }
        let (who, what) = owner(words, &from.people);
        let mine = mine(&who);
        let note = &notes[n];
        // On its own it is a sentence; after somebody's name it goes on from that.
        let what = if mine || who.is_empty() { let mut letters = what.chars(); letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect()) } else { what };
        Some(ToDo { key, who: if mine { String::new() } else { who }, what, mine, done, path: note.path.clone(), title: note.title.clone(), date: note.date.clone() })
    }).collect();
    // Yours, then what nobody's name is on, then what the others said they would do.
    all.sort_by_key(|t| if t.mine { 0 } else if t.who.is_empty() { 1 } else { 2 });
    all
}

/// The note with the item `of` ticked, or open again.  Nothing else in it changes.
pub fn tick(note: &str, of: &str, done: bool) -> String {
    let people = crate::meeting::people_in(note);
    let lines: Vec<usize> = checklist::items(note).into_iter().filter(|i| i.done != done && key(&i.words, &people) == of).map(|i| i.line).collect();
    note.split('\n').enumerate().map(|(n, line)| {
        if !lines.contains(&n) { return line.to_string() }
        match line.strip_suffix('\r') { Some(line) => checklist::toggle_line(line) + "\r", None => checklist::toggle_line(line) }
    }).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "# Sync\n\nPeople: [[Anna]]\n\n## Notes\n\n### Action items\n- [ ] Me: Send the offer.\n- [ ] Anna will book the room\n- [x] Me: call Kari\n- [ ] Write the minutes\n\n### Prices\n- [ ] not an action\n\n## My notes\n\n- [ ] pricing\n";
    fn note(name: &str, text: &str) -> Note { Note { path: name.into(), title: name.into(), date: "2026-12-21".into(), people: vec!["Anna".into()], boxes: boxes(text) } }
    fn said(notes: &[Note]) -> Vec<(String, String)> { list(notes, &HashMap::new()).into_iter().map(|t| (t.who, t.what)).collect() }
    fn s(a: &str, b: &str) -> (String, String) { (a.into(), b.into()) }

    #[test]
    fn a_task_worded_another_way_in_the_next_meeting_is_the_same_task() {
        let then = note("a", "## Notes\n\n### Action items\n- [ ] Me: send the offer to Kari by Friday\n- [ ] Anna: fix the login page\n- [ ] Book the demo room\n");
        let now = note("b", "## Notes\n\n### Action items\n- [ ] Me: I'll send the offer to Kari by Friday.\n- [ ] Anna will fix the login page.\n- [ ] Book the Demo room.\n- [ ] Me will call Per\n- [ ] I\u{2019}ll call Per.\n");
        // One task each, in the words of the newest note, and "I'll" is mine.
        assert_eq!(said(&[now.clone(), then]), [s("", "Send the offer to Kari by Friday."), s("", "Call Per"), s("", "Book the Demo room."), s("Anna", "fix the login page.")]);
        // Ticking one ticks it however the note words it.
        let all = list(&[now], &HashMap::new());
        let ticked = tick("### Action items\n- [ ] Me: I'll send the offer to Kari by Friday.\n- [ ] Me will send the offer to Kari by Friday\n", &all[0].key, true);
        assert_eq!(ticked, "### Action items\n- [x] Me: I'll send the offer to Kari by Friday.\n- [x] Me will send the offer to Kari by Friday\n");
    }

    #[test]
    fn what_is_open_under_action_items_is_listed_mine_first() {
        let all = list(&[note("a", NOTE)], &HashMap::new());
        assert_eq!(all.iter().map(|t| (t.mine, t.who.as_str(), t.what.as_str())).collect::<Vec<_>>(), [(true, "", "Send the offer."), (false, "", "Write the minutes"), (false, "Anna", "book the room")]);
        // A Norwegian note, and one an earlier Elg wrote.
        assert_eq!(said(&[note("a", "## Notater\n\n### Oppgaver\n- [ ] Meg: sende tilbudet\n- [ ] Speaker 2 will draft it\n")]), [s("", "Sende tilbudet"), s("Speaker 2", "draft it")]);
    }

    #[test]
    fn the_newest_copy_says_whether_it_is_done() {
        let old = note("old", "## Notes\n\n### Action items\n- [ ] Me: send the offer\n");
        let done = note("new", "## Notes\n\n- [x] Me: Send the offer\n");
        assert_eq!(said(&[done, old.clone()]), []);
        let again = note("new", "## Notes\n\n### Action items\n- [ ] Me: send the offer.\n");
        let all = list(&[again, old], &HashMap::new());
        assert_eq!((all.len(), all[0].path.to_str()), (1, Some("new")), "carried on, it is one item");
    }

    #[test]
    fn a_meetings_name_beside_a_thing_to_do_is_cut_only_where_it_is_long_and_never_to_a_stump() {
        let beside = |title: &str, who: &str, words: usize| {
            ToDo { key: String::new(), who: who.into(), what: "x".repeat(words), mine: false, done: false, path: PathBuf::new(), title: title.into(), date: String::new() }.beside()
        };
        assert_eq!(beside("Customer call Nordvik", "", 30), "Customer call Nordvik");
        assert_eq!(beside("Customer call with Nordvik about the contract", "", 30), "Customer call with No…");
        // A few letters fewer, and the words stay on one line.
        assert_eq!(beside("Customer call Nordvik", "", 50), "Customer call N…");
        assert_eq!(beside("Customer call Nordvik", "Anna", 45), "Customer call…", "who is to do it takes room too, and no space stands before the dots");
        // Words that need two lines whatever is done leave the name its room.
        assert_eq!(beside("Pricing sync", "Speaker 2", 60), "Pricing sync");
        assert_eq!(beside("Customer call Nordvik", "", 400), "Customer call Nordvik");
        assert_eq!(beside("Årsmøte på Røros, økonomi og bærekraft", "", 10), "Årsmøte på Røros, øko…");
    }

    #[test]
    fn ticking_changes_that_item_and_nothing_else_and_can_be_taken_back() {
        let key = list(&[note("a", NOTE)], &HashMap::new())[0].key.clone();
        let ticked = tick(NOTE, &key, true);
        assert_eq!(ticked, NOTE.replace("- [ ] Me: Send", "- [x] Me: Send"));
        assert_eq!(tick(&ticked, &key, false), NOTE);
        let windows = NOTE.replace('\n', "\r\n");
        assert_eq!(tick(&windows, &key, true), windows.replace("- [ ] Me: Send", "- [x] Me: Send"));
        // It stays on the list for the moment, ticked.
        let kept = HashMap::from([(key.clone(), vec![])]);
        assert!(list(&[note("a", &ticked)], &kept)[0].done);
        assert!(list(&[note("a", &ticked)], &HashMap::new()).iter().all(|t| t.key != key));
    }
}
