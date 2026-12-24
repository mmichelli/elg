//! How the notepad answers to keys: as any text field does, or like VS Code,
//! Vim or Emacs, as the user chose in Settings.  The apps ask about the keys
//! in [`Editing::wants`] and leave every other key to their own editor, so
//! typing never waits for this.
//!
//! Places in the text are counted in characters.
use crate::keys::Key;
use serde::Serialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Style { #[default] Standard, Vscode, Vim, Emacs }

impl Style {
    /// Every style, what the settings file calls it, and its name in Settings.
    pub const ALL: [(Style, &'static str, &'static str); 4] = [(Style::Standard, "", "Standard"), (Style::Vscode, "vscode", "VS Code"), (Style::Vim, "vim", "Vim"), (Style::Emacs, "emacs", "Emacs")];
    /// The style the settings file names; the standard one for any other word.
    pub fn named(id: &str) -> Style { Style::ALL.iter().find(|s| s.1 == id).map_or(Style::Standard, |s| s.0) }
}

/// What a key asks the app itself to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Then { Undo, Redo, Palette }

/// What a key did: the characters `from..to` are now `with`, and the
/// selection runs from `anchor` to the cursor `at`.
#[derive(Debug, Clone, PartialEq)]
pub struct Did { pub change: Option<(usize, usize, String)>, pub anchor: usize, pub at: usize, pub then: Option<Then> }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode { Insert, Normal, Visual { lines: bool } }

/// Keys every style has: they move a list item in and out.
const LISTS: &[&str] = &["tab", "shift+tab"];
const VSCODE: &[&str] = &["tab", "shift+tab", "alt+up", "alt+down", "shift+alt+up", "shift+alt+down", "mod+shift+k", "mod+]", "mod+["];
const EMACS: &[&str] = &["tab", "shift+tab", "ctrl+a", "ctrl+e", "ctrl+f", "ctrl+b", "ctrl+n", "ctrl+p", "ctrl+d", "ctrl+k", "ctrl+w", "ctrl+y", "ctrl+space", "ctrl+g", "ctrl+/", "ctrl+o", "ctrl+t",
    "alt+f", "alt+b", "alt+d", "alt+w", "alt+backspace", "alt+<", "alt+>", "alt+u", "alt+l", "alt+c", "alt+x"];
const VIM: &[&str] = &["up", "down", "left", "right", "home", "end", "delete", "tab", "shift+tab", "escape", "ctrl+[", "ctrl+r", "ctrl+d", "ctrl+u"];

/// Text being edited, with the cursor in it.
#[derive(Debug, Clone)]
struct Page { text: Vec<char>, anchor: usize, at: usize }

/// The last change made in Vim, for `.`: its keys, and what was typed after them.
#[derive(Debug, Clone, Default)]
struct Change { keys: Vec<String>, typed: Vec<char> }

#[derive(Debug)]
pub struct Editing {
    style: Style,
    mode: Mode,
    /// Vim: the keys of a command that is not complete yet.
    keys: Vec<String>,
    /// What was last cut or copied, and whether it was whole lines.
    kept: (Vec<char>, bool),
    /// Vim: the two ends of what is selected, the cursor's last.
    start: usize,
    caret: usize,
    /// The column up and down aim for.
    column: Option<usize>,
    /// The last letter looked for on a line, and how.
    sought: Option<(char, char)>,
    change: Change,
    /// Typing began here, with so many characters in the text: what was typed is known when it ends.
    typing: Option<(usize, usize)>,
    /// The selection as it was left: one that differs was made with the mouse.
    left: (usize, usize),
    /// Emacs: the mark is set, so moving selects; and the last key cut something.
    mark: bool,
    cutting: bool,
}

impl Default for Editing { fn default() -> Self { Editing::new(Style::Standard) } }

fn is_word(c: char) -> bool { c.is_alphanumeric() || c == '_' }
/// Words, marks and space are different things to a Vim word motion; to a big one only space is.
fn class(c: char, big: bool) -> u8 { if c.is_whitespace() { 0 } else if big || is_word(c) { 1 } else { 2 } }

impl Page {
    fn get(&self, i: usize) -> Option<char> { self.text.get(i).copied() }
    fn line_start(&self, at: usize) -> usize { self.text[..at.min(self.text.len())].iter().rposition(|&c| c == '\n').map_or(0, |i| i + 1) }
    fn line_end(&self, at: usize) -> usize { self.text[at.min(self.text.len())..].iter().position(|&c| c == '\n').map_or(self.text.len(), |i| at + i) }
    /// The first letter of the line, after its checkbox if it has one: the cursor can't stand in a box.
    fn first(&self, at: usize) -> usize {
        let (from, to) = (self.line_start(at), self.line_end(at));
        let first = (from..to).find(|&i| !self.text[i].is_whitespace()).unwrap_or(to);
        match self.text[first..to] { ['-' | '*' | '+', ' ', '[', ' ' | 'x' | 'X', ']', ' ', ..] => first + 6, _ => first }
    }
    fn replace(&mut self, from: usize, to: usize, with: &[char]) { self.text.splice(from..to.max(from).min(self.text.len()), with.iter().copied()); }
    fn set(&mut self, at: usize) { self.at = at.min(self.text.len()); self.anchor = self.at }
    /// So many lines down (or up), keeping to `column`.
    fn vertical(&self, at: usize, by: isize, column: usize) -> usize {
        let mut start = self.line_start(at);
        for _ in 0..by.unsigned_abs() {
            if by < 0 { if start == 0 { break } start = self.line_start(start - 1) }
            else { let end = self.line_end(start); if end == self.text.len() { break } start = end + 1 }
        }
        (start + column).min(self.line_end(start))
    }
    fn next_word(&self, mut at: usize, big: bool) -> usize {
        let Some(c) = self.get(at) else { return at };
        let k = class(c, big);
        while k != 0 && self.get(at).is_some_and(|c| class(c, big) == k) { at += 1 }
        while let Some(c) = self.get(at) {
            if class(c, big) != 0 { break }
            at += 1;
            // An empty line is a word of its own.
            if c == '\n' && self.get(at) == Some('\n') { break }
        }
        at
    }
    fn word_end(&self, mut at: usize, big: bool) -> usize {
        at += 1;
        while self.get(at).is_some_and(|c| class(c, big) == 0) { at += 1 }
        let Some(c) = self.get(at) else { return self.text.len().saturating_sub(1) };
        while self.get(at + 1).is_some_and(|n| class(n, big) == class(c, big)) { at += 1 }
        at
    }
    fn word_back(&self, mut at: usize, big: bool) -> usize {
        while at > 0 && class(self.text[at - 1], big) == 0 { at -= 1 }
        if at == 0 { return 0 }
        let k = class(self.text[at - 1], big);
        while at > 0 && class(self.text[at - 1], big) == k { at -= 1 }
        at
    }
    /// Emacs: the end of this or the next word, and the start of this or the one before.
    fn forward(&self, mut at: usize) -> usize {
        while self.get(at).is_some_and(|c| !is_word(c)) { at += 1 }
        while self.get(at).is_some_and(is_word) { at += 1 }
        at
    }
    fn backward(&self, mut at: usize) -> usize {
        while at > 0 && !is_word(self.text[at - 1]) { at -= 1 }
        while at > 0 && is_word(self.text[at - 1]) { at -= 1 }
        at
    }
    fn paragraph(&self, at: usize, down: bool) -> usize {
        let empty = |start: usize| self.line_end(start) == start;
        let mut start = self.line_start(at);
        loop {
            if down { let end = self.line_end(start); if end == self.text.len() { return end } start = end + 1 }
            else { if start == 0 { return 0 } start = self.line_start(start - 1) }
            if empty(start) { return start }
        }
    }
    /// Whole lines, with the line break after them (or before, at the end of the text).
    fn lines(&self, from: usize, to: usize) -> (usize, usize) { (self.line_start(from), (self.line_end(to) + 1).min(self.text.len())) }

    fn is_list(&self, at: usize) -> bool {
        let line: String = self.text[self.line_start(at)..self.line_end(at)].iter().collect();
        let words = line.trim_start();
        let number = words.trim_start_matches(|c: char| c.is_ascii_digit());
        ["- ", "* ", "+ "].iter().any(|m| words.starts_with(m)) || (number.len() < words.len() && number.starts_with(". "))
    }
    /// Move the lines of a range in or out by two spaces, the cursor with its words.
    fn shift(&mut self, from: usize, to: usize, out: bool) {
        let mut starts = vec![self.line_start(from)];
        while let Some(&last) = starts.last() { let next = self.line_end(last) + 1; if next > to || next > self.text.len() { break } starts.push(next) }
        for start in starts.into_iter().rev() {
            if out {
                let n = if self.get(start) == Some('\t') { 1 } else { (0..2).take_while(|i| self.get(start + i) == Some(' ')).count() };
                self.replace(start, start + n, &[]);
                for p in [&mut self.anchor, &mut self.at] { if *p > start { *p = (*p - n.min(*p - start)).max(start) } }
            } else if self.line_end(start) > start {
                self.replace(start, start, &[' ', ' ']);
                for p in [&mut self.anchor, &mut self.at] { if *p >= start { *p += 2 } }
            }
        }
    }
}

/// Where a Vim motion goes, whether the character there is part of what it covers, and whether that is whole lines.
struct Motion { to: usize, with_last: bool, lines: bool }
/// Part of a Vim command: it needs more keys, it is no command, or it is this.
enum Read<T> { More, No, Is(T) }
enum Step { More, Done(Option<Then>) }

/// Tab on a list item moves it in, Shift+Tab out.  False for any other line or key.
fn lists(p: &mut Page, key: &str) -> bool {
    let (from, to) = (p.anchor.min(p.at), p.anchor.max(p.at));
    if !LISTS.contains(&key) || !p.is_list(from) { return false }
    p.shift(from, to, key == "shift+tab");
    true
}

/// The one stretch that differs: everything before and after it is the same.
fn difference(was: &[char], is: &[char]) -> Option<(usize, usize, String)> {
    if was == is { return None }
    let before = was.iter().zip(is).take_while(|(a, b)| a == b).count();
    let after = was[before..].iter().rev().zip(is[before..].iter().rev()).take_while(|(a, b)| a == b).count();
    Some((before, was.len() - after, is[before..is.len() - after].iter().collect()))
}

/// The count a command starts with, and where the rest of it is.
fn count(keys: &[String]) -> (Option<usize>, usize) {
    let digits: String = keys.iter().take_while(|k| k.len() == 1 && k.as_bytes()[0].is_ascii_digit()).map(String::as_str).collect();
    // A zero by itself goes to the start of the line.
    if digits.is_empty() || digits.starts_with('0') { return (None, 0) }
    (digits.parse::<usize>().ok().map(|n| n.min(9999)), digits.len())
}

impl Editing {
    pub fn new(style: Style) -> Editing {
        Editing { style, mode: if style == Style::Vim { Mode::Normal } else { Mode::Insert }, keys: vec![], kept: (vec![], false), start: 0, caret: 0, column: None, sought: None,
                  change: Change::default(), typing: None, left: (0, 0), mark: false, cutting: false }
    }
    pub fn style(&self) -> Style { self.style }

    /// The keys to ask about, beside those of [`Editing::takes_typing`].
    pub fn wants(&self) -> &'static [&'static str] {
        match self.style {
            Style::Standard => LISTS,
            Style::Vscode => VSCODE,
            Style::Emacs => EMACS,
            Style::Vim if self.mode == Mode::Insert => &["escape", "ctrl+[", "tab", "shift+tab"],
            Style::Vim => VIM,
        }
    }
    /// Whether letters, Enter and Backspace are commands now, not typing.
    pub fn takes_typing(&self) -> bool { self.mode != Mode::Insert }
    /// What to call the mode on screen; nothing when there is only one.
    pub fn mode(&self) -> &'static str {
        match (self.style, self.mode) {
            (Style::Vim, Mode::Insert) => "Insert",
            (Style::Vim, Mode::Normal) => "Normal",
            (Style::Vim, Mode::Visual { .. }) => "Visual",
            _ => "",
        }
    }

    /// The keys to ask about, named as the apps name a key press.
    pub fn wanted(&self, mac: bool) -> Vec<String> { self.wants().iter().filter_map(|k| Key::parse(k, mac)).map(|k| k.to_string()).collect() }

    /// The key of this style that the app names `key`.
    fn own_name<'a>(&self, key: &'a str, mac: bool) -> &'a str {
        if key.chars().count() == 1 { return key }
        let pressed = Key::parse(key, mac);
        self.wants().iter().find(|k| pressed.is_some() && Key::parse(k, mac) == pressed).copied().unwrap_or(key)
    }

    /// [`Editing::press`] for an app that counts in UTF-16 and may end lines
    /// with "\r", as the Mac's and Windows' editors do.
    pub fn press_utf16(&mut self, text: &str, anchor: usize, at: usize, key: &str, mac: bool) -> Option<Did> {
        let text = text.replace('\r', "\n");
        let chars = |units: usize| { let mut n = 0; text.chars().take_while(|c| { n += c.len_utf16(); n <= units }).count() };
        let did = self.press(&text, chars(anchor), chars(at), self.own_name(key, mac))?;
        let units = |s: &str, chars: usize| s.chars().take(chars).map(char::len_utf16).sum::<usize>();
        let mut after = text.clone();
        let change = did.change.map(|(from, to, with)| {
            let place = |chars: usize| text.char_indices().nth(chars).map_or(text.len(), |(i, _)| i);
            after.replace_range(place(from)..place(to), &with);
            (units(&text, from), units(&text, to), with)
        });
        Some(Did { change, anchor: units(&after, did.anchor), at: units(&after, did.at), then: did.then })
    }

    /// A key was pressed with `anchor` to `at` selected.  `key` is the letter
    /// it types, or its name as in the keymap file.  `None`: the editor does
    /// what it always does with that key.
    pub fn press(&mut self, text: &str, anchor: usize, at: usize, key: &str) -> Option<Did> {
        let was: Vec<char> = text.chars().collect();
        let end = was.len();
        let mut page = Page { text: was.clone(), anchor: anchor.min(end), at: at.min(end) };
        let then = match self.style {
            Style::Standard => lists(&mut page, key).then_some(None),
            Style::Vscode => self.vscode(&mut page, key).then_some(None),
            Style::Emacs => self.emacs(&mut page, key),
            Style::Vim => self.vim(&mut page, key),
        }?;
        self.left = (page.anchor, page.at);
        Some(Did { change: difference(&was, &page.text), anchor: page.anchor, at: page.at, then })
    }

    fn vscode(&mut self, p: &mut Page, key: &str) -> bool {
        if lists(p, key) { return true }
        let (from, to) = (p.anchor.min(p.at), p.anchor.max(p.at));
        let (start, end) = (p.line_start(from), p.line_end(to));
        match key {
            "mod+]" => p.shift(from, to, false),
            "mod+[" => p.shift(from, to, true),
            "mod+shift+k" => {
                let (a, b) = p.lines(from, to);
                let a = if b == p.text.len() && end == b { a.saturating_sub(1) } else { a };
                let column = p.at - p.line_start(p.at);
                p.replace(a, b, &[]);
                let line = p.line_start(a.min(p.text.len()));
                p.set((line + column).min(p.line_end(line)));
            }
            "alt+up" if start > 0 => {
                let above = p.line_start(start - 1);
                let moved: Vec<char> = p.text[start..end].iter().chain(&['\n']).chain(&p.text[above..start - 1]).copied().collect();
                p.replace(above, end, &moved);
                let by = start - above;
                p.anchor -= by; p.at -= by;
            }
            "alt+down" if end < p.text.len() => {
                let below = p.line_end(end + 1);
                let moved: Vec<char> = p.text[end + 1..below].iter().chain(&['\n']).chain(&p.text[start..end]).copied().collect();
                p.replace(start, below, &moved);
                let by = below - end;
                p.anchor += by; p.at += by;
            }
            "shift+alt+up" | "shift+alt+down" => {
                let copy: Vec<char> = p.text[start..end].iter().chain(&['\n']).copied().collect();
                p.replace(start, start, &copy);
                if key.ends_with("down") { p.anchor += copy.len(); p.at += copy.len() }
            }
            "alt+up" | "alt+down" => {}
            _ => return false,
        }
        true
    }

    fn emacs(&mut self, p: &mut Page, key: &str) -> Option<Option<Then>> {
        if key == "tab" || key == "shift+tab" { return lists(p, key).then_some(None) }
        // Clicking elsewhere, or typing over it, lets go of the mark.
        if p.anchor == p.at && self.left.0 != self.left.1 { self.mark = false }
        let (from, to) = (p.anchor.min(p.at), p.anchor.max(p.at));
        let cutting = std::mem::take(&mut self.cutting);
        let column = p.at - p.line_start(p.at);
        let aim = if matches!(key, "ctrl+n" | "ctrl+p") { *self.column.get_or_insert(column) } else { self.column = None; 0 };
        let cut = |p: &mut Page, kept: &mut (Vec<char>, bool), from: usize, to: usize, before: bool| {
            let piece = p.text[from..to].to_vec();
            // Cuts after each other are pasted as one.
            if !cutting { kept.0.clear() }
            if before { kept.0.splice(0..0, piece); } else { kept.0.extend(piece) }
            p.replace(from, to, &[]);
            p.set(from);
        };
        let went = match key {
            "ctrl+a" => p.line_start(p.at),
            "ctrl+e" => p.line_end(p.at),
            "ctrl+f" => (p.at + 1).min(p.text.len()),
            "ctrl+b" => p.at.saturating_sub(1),
            "ctrl+n" => p.vertical(p.at, 1, aim),
            "ctrl+p" => p.vertical(p.at, -1, aim),
            "alt+f" => p.forward(p.at),
            "alt+b" => p.backward(p.at),
            "alt+<" => 0,
            "alt+>" => p.text.len(),
            _ => {
                match key {
                    "ctrl+space" => { p.anchor = p.at; self.mark = true; return Some(None) }
                    "ctrl+g" => p.set(p.at),
                    "ctrl+/" => return Some(Some(Then::Undo)),
                    "alt+x" => return Some(Some(Then::Palette)),
                    "ctrl+d" => { let at = p.at; p.replace(at, at + 1, &[]); p.set(at) }
                    "ctrl+o" => { let at = p.at; p.replace(at, at, &['\n']); p.set(at) }
                    "ctrl+t" => {
                        let at = p.at;
                        let right = if at == p.line_end(at) { at.saturating_sub(1) } else { at };
                        if right > p.line_start(at) { p.text.swap(right - 1, right); p.set(right + 1) }
                    }
                    "ctrl+k" => { let (at, end) = (p.at, p.line_end(p.at)); cut(p, &mut self.kept, at, if end == at { (end + 1).min(p.text.len()) } else { end }, false); self.cutting = true }
                    "ctrl+w" => { cut(p, &mut self.kept, from, to, false); self.cutting = true }
                    "alt+d" => { let (at, end) = (p.at, p.forward(p.at)); cut(p, &mut self.kept, at, end, false); self.cutting = true }
                    "alt+backspace" => { let (at, start) = (p.at, p.backward(p.at)); cut(p, &mut self.kept, start, at, true); self.cutting = true }
                    "alt+w" => { self.kept.0 = p.text[from..to].to_vec(); p.set(p.at) }
                    "ctrl+y" => { let words = self.kept.0.clone(); p.replace(from, to, &words); p.set(from + words.len()) }
                    "alt+u" | "alt+l" | "alt+c" => {
                        let end = p.forward(p.at);
                        let start = (p.at..end).find(|&i| is_word(p.text[i])).unwrap_or(end);
                        let at = p.at;
                        let n = recase(p, at, end, |i, _| key == "alt+u" || (key == "alt+c" && i == start));
                        p.set(at + n);
                    }
                    _ => return None,
                }
                self.mark = false;
                return Some(None);
            }
        };
        p.at = went;
        if !self.mark { p.anchor = went }
        Some(None)
    }

    // ---- Vim ----

    fn vim(&mut self, p: &mut Page, key: &str) -> Option<Option<Then>> {
        let key = match key {
            "ctrl+[" => "escape",
            "left" if self.takes_typing() => "h",
            "right" if self.takes_typing() => "l",
            "up" if self.takes_typing() => "k",
            "down" if self.takes_typing() => "j",
            "home" if self.takes_typing() => "0",
            "end" if self.takes_typing() => "$",
            other => other,
        };
        if self.mode == Mode::Insert {
            if key != "escape" { return lists(p, key).then_some(None) }
            if let Some((from, long)) = self.typing.take() {
                let n = p.text.len().saturating_sub(long);
                self.change.typed = p.text.get(from..from + n).unwrap_or_default().to_vec();
            }
            self.mode = Mode::Normal;
            let back = if p.at > p.line_start(p.at) { p.at - 1 } else { p.at };
            p.set(back);
            return Some(None);
        }
        // The mouse was used: what it points at counts.
        if (p.anchor, p.at) != self.left {
            self.keys.clear();
            self.column = None;
            if p.anchor != p.at { self.mode = Mode::Visual { lines: false }; self.start = p.anchor.min(p.at); p.at = p.anchor.max(p.at) - 1; self.caret = p.at } else { self.mode = Mode::Normal }
        } else if let Mode::Visual { .. } = self.mode {
            // What is selected on screen ends after the cursor's character.
            p.at = self.cursor_of(p);
        }
        // Nothing to leave: then the app may have something up that Escape puts away.
        if key == "escape" && self.mode == Mode::Normal && self.keys.is_empty() && p.anchor == p.at { return None }
        if key == "escape" { self.keys.clear(); self.mode = Mode::Normal; self.settle(p); return Some(None) }
        self.keys.push(key.to_string());
        let keys = self.keys.clone();
        let then = match self.command(p, &keys) {
            Step::More => { self.show(p); return Some(None) }
            Step::Done(then) => then,
        };
        self.keys.clear();
        if self.mode == Mode::Insert { self.typing = Some((p.at, p.text.len())); p.set(p.at) } else { self.settle(p) }
        Some(then)
    }

    /// The cursor's own place while something is selected.
    fn cursor_of(&self, p: &Page) -> usize { self.caret.min(p.text.len().saturating_sub(1)) }

    /// After a command: on a character, not after the last one; or with the selection shown.
    fn settle(&mut self, p: &mut Page) {
        if let Mode::Visual { .. } = self.mode { self.caret = p.at; return self.show(p) }
        let (start, end) = (p.line_start(p.at), p.line_end(p.at));
        p.set(if p.at >= end && end > start { end - 1 } else { p.at });
    }
    fn show(&self, p: &mut Page) {
        let Mode::Visual { lines } = self.mode else { return p.set(p.at) };
        let (from, to) = self.selected(p, lines);
        (p.anchor, p.at) = if self.caret >= self.start { (from, to) } else { (to, from) };
    }
    /// What is selected: the characters under both ends too, or the whole lines.
    fn selected(&self, p: &Page, lines: bool) -> (usize, usize) {
        let (a, b) = (self.start.min(self.caret), self.start.max(self.caret).min(p.text.len()));
        if lines { (p.line_start(a), p.line_end(b)) } else { (a, (b + 1).min(p.text.len())) }
    }

    fn command(&mut self, p: &mut Page, keys: &[String]) -> Step {
        if !matches!(keys.last().map(String::as_str), Some("j" | "k" | "ctrl+d" | "ctrl+u")) { self.column = None }
        let (n, i) = count(keys);
        let Some(key) = keys.get(i) else { return Step::More };
        if let Mode::Visual { lines } = self.mode { return self.in_visual(p, &keys[i..], n, lines) }
        let (at, times) = (p.at, n.unwrap_or(1));
        let end = p.line_end(at);
        let changes = match key.as_str() {
            "i" => { self.mode = Mode::Insert; true }
            "a" => { p.set((at + 1).min(end)); self.mode = Mode::Insert; true }
            "I" => { p.set(p.first(at)); self.mode = Mode::Insert; true }
            "A" => { p.set(end); self.mode = Mode::Insert; true }
            "o" => { p.replace(end, end, &['\n']); p.set(end + 1); self.mode = Mode::Insert; true }
            "O" => { let start = p.line_start(at); p.replace(start, start, &['\n']); p.set(start); self.mode = Mode::Insert; true }
            "v" | "V" => { self.mode = Mode::Visual { lines: key == "V" }; self.start = at; false }
            "x" | "delete" => { self.operate(p, "d", at, (at + times).min(end), false); true }
            "X" => { let from = at.saturating_sub(times).max(p.line_start(at)); self.operate(p, "d", from, at, false); true }
            "s" => { self.operate(p, "c", at, (at + times).min(end), false); true }
            "D" | "C" => { self.operate(p, if key == "D" { "d" } else { "c" }, at, end, false); true }
            "S" => { self.operate(p, "c", at, p.vertical(at, times as isize - 1, 0), true); true }
            "Y" => { self.operate(p, "y", at, p.vertical(at, times as isize - 1, 0), true); false }
            "p" | "P" => { self.paste(p, at, key == "p", times); true }
            "r" => {
                let Some(with) = keys.get(i + 1) else { return Step::More };
                let with = match with.as_str() { "enter" => Some('\n'), w => letter(w) };
                if let Some(c) = with.filter(|_| at + times <= end) { p.replace(at, at + times, &vec![c; times]); p.set(at + times - 1) }
                true
            }
            "~" => { let to = (at + times).min(end); recase(p, at, to, |_, c| c.is_lowercase()); p.set(to); true }
            "J" => { for _ in 1..times.max(2) { join(p) } true }
            "u" => return Step::Done(Some(Then::Undo)),
            "ctrl+r" => return Step::Done(Some(Then::Redo)),
            ":" => return Step::Done(Some(Then::Palette)),
            "." => {
                let change = self.change.clone();
                if change.keys.is_empty() { return Step::Done(None) }
                self.command(p, &change.keys);
                if self.mode == Mode::Insert {
                    let at = p.at;
                    p.replace(at, at, &change.typed);
                    p.set((at + change.typed.len()).saturating_sub(1).max(p.line_start(at)));
                    self.mode = Mode::Normal;
                }
                self.change = change;
                return Step::Done(None);
            }
            "d" | "c" | "y" | ">" | "<" => {
                let (m, j) = count(&keys[i + 1..]);
                let rest = &keys[i + 1 + j..];
                let Some(next) = rest.first() else { return Step::More };
                let total = times * m.unwrap_or(1);
                if next == key { self.operate(p, key, at, p.vertical(at, total as isize - 1, 0), true) }
                else if next == "i" || next == "a" {
                    let Some(what) = rest.get(1) else { return Step::More };
                    let Some((from, to, lines)) = object(p, at, next == "a", what) else { return Step::Done(None) };
                    self.operate(p, key, from, to, lines);
                } else {
                    // Changing a word leaves the space after it.
                    let on_word = p.get(at).is_some_and(|c| !c.is_whitespace());
                    let word = match next.as_str() { "w" if key == "c" && on_word => Some("e"), "W" if key == "c" && on_word => Some("E"), _ => None };
                    let motion = match word { Some(e) => self.motion(p, &[e.to_string()], Some(total)), None => self.motion(p, rest, n.or(m).map(|_| total)) };
                    let motion = match motion { Read::More => return Step::More, Read::No => return Step::Done(None), Read::Is(motion) => motion };
                    let (from, mut to) = (at.min(motion.to), at.max(motion.to));
                    if motion.with_last { to = (to + 1).min(p.text.len()) }
                    // A word motion over the end of the line stops there.
                    if matches!(next.as_str(), "w" | "W") && to > end && from < end { to = end }
                    self.operate(p, key, from, to, motion.lines);
                }
                key != "y"
            }
            _ => match self.motion(p, &keys[i..], n) {
                Read::More => return Step::More,
                Read::No => false,
                Read::Is(motion) => { p.set(motion.to); false }
            },
        };
        if changes { self.change = Change { keys: keys.to_vec(), typed: vec![] } }
        Step::Done(None)
    }

    fn in_visual(&mut self, p: &mut Page, keys: &[String], n: Option<usize>, lines: bool) -> Step {
        let (from, to) = self.selected(p, lines);
        match keys[0].as_str() {
            key @ ("v" | "V") => self.mode = if lines == (key == "V") { Mode::Normal } else { Mode::Visual { lines: key == "V" } },
            "o" => { std::mem::swap(&mut self.start, &mut self.caret); p.at = self.caret }
            key @ ("d" | "x" | "c" | "s" | "y" | ">" | "<") => {
                self.mode = Mode::Normal;
                let op = match key { "x" => "d", "s" => "c", other => other };
                self.operate(p, op, from, to, lines);
            }
            key @ ("~" | "u" | "U") => {
                self.mode = Mode::Normal;
                recase(p, from, to, |_, c| if key == "~" { c.is_lowercase() } else { key == "U" });
                p.set(from);
            }
            "J" => { self.mode = Mode::Normal; let breaks = p.text[from..to].iter().filter(|&&c| c == '\n').count(); p.set(from); for _ in 0..breaks.max(1) { join(p) } }
            "p" | "P" => {
                self.mode = Mode::Normal;
                let (kept, whole) = self.kept.clone();
                self.operate(p, "d", from, to, false);
                let words = if whole && !lines { [&['\n'][..], &kept, &['\n']].concat() } else { kept };
                p.replace(from, from, &words);
                p.set((from + words.len()).saturating_sub(1));
            }
            "i" | "a" => {
                let Some(what) = keys.get(1) else { return Step::More };
                if let Some((from, to, _)) = object(p, p.at, keys[0] == "a", what) { self.start = from; p.at = to.saturating_sub(1).max(from) }
            }
            _ => match self.motion(p, keys, n) { Read::More => return Step::More, Read::No => {}, Read::Is(motion) => p.at = motion.to },
        }
        Step::Done(None)
    }

    /// Delete, change, copy or shift a stretch of text, or the lines it touches.
    fn operate(&mut self, p: &mut Page, op: &str, from: usize, to: usize, lines: bool) {
        let (from, to) = (from.min(to), from.max(to));
        if op == ">" || op == "<" {
            p.shift(from, to, op == "<");
            return p.set(p.first(from));
        }
        let (a, b) = if lines { (p.line_start(from), p.line_end(to)) } else { (from, to) };
        if !lines && a == b && op != "c" { return }
        self.kept = (p.text[a..b].to_vec(), lines);
        match op {
            "y" => p.set(if lines { p.at.min(from) } else { a }),
            "c" => { p.replace(a, b, &[]); p.set(a); self.mode = Mode::Insert }
            _ if lines => {
                // The line break goes too: the one after, or the one before at the end of the text.
                if b < p.text.len() { p.replace(a, b + 1, &[]) } else { p.replace(a.saturating_sub(1), b, &[]) }
                p.set(p.first(a.min(p.text.len())));
            }
            _ => { p.replace(a, b, &[]); p.set(a) }
        }
    }

    fn paste(&mut self, p: &mut Page, at: usize, after: bool, times: usize) {
        let (kept, lines) = &self.kept;
        if kept.is_empty() && !lines { return }
        if *lines {
            let place = if after { p.line_end(at) } else { p.line_start(at) };
            let one: Vec<char> = if after { [&['\n'][..], kept].concat() } else { [&kept[..], &['\n']].concat() };
            p.replace(place, place, &one.repeat(times));
            p.set(p.first(if after { place + 1 } else { place }));
        } else {
            let place = if after { (at + 1).min(p.line_end(at)) } else { at };
            let words = kept.repeat(times);
            p.replace(place, place, &words);
            p.set(place + words.len() - 1);
        }
    }

    fn motion(&mut self, p: &Page, keys: &[String], n: Option<usize>) -> Read<Motion> {
        let (at, times) = (p.at, n.unwrap_or(1));
        let repeat = |step: &dyn Fn(usize) -> usize| (0..times).fold(at, |at, _| step(at));
        let to = |to| Read::Is(Motion { to, with_last: false, lines: false });
        let last = |to| Read::Is(Motion { to, with_last: true, lines: false });
        let lines = |to| Read::Is(Motion { to, with_last: false, lines: true });
        let Some(key) = keys.first() else { return Read::More };
        match key.as_str() {
            "h" | "backspace" => to(at.saturating_sub(times).max(p.line_start(at))),
            "l" | " " | "space" => to((at + times).min(p.line_end(at))),
            "j" | "k" | "ctrl+d" | "ctrl+u" => {
                let column = *self.column.get_or_insert(at - p.line_start(at));
                let by = if key.starts_with("ctrl") { 15 } else { times } as isize;
                lines(p.vertical(at, if matches!(key.as_str(), "j" | "ctrl+d") { by } else { -by }, column))
            }
            "enter" | "+" => lines(p.first(p.vertical(at, times as isize, 0))),
            "-" => lines(p.first(p.vertical(at, -(times as isize), 0))),
            "w" | "W" => to(repeat(&|a| p.next_word(a, key == "W"))),
            "b" | "B" => to(repeat(&|a| p.word_back(a, key == "B"))),
            "e" | "E" => last(repeat(&|a| p.word_end(a, key == "E"))),
            "0" => to(p.line_start(at)),
            "^" | "_" => to(p.first(at)),
            "$" => { let line = p.vertical(at, times as isize - 1, 0); let end = p.line_end(line); if end > line { last(end - 1) } else { to(end) } }
            "G" => lines(p.first(match n { Some(n) => p.vertical(0, n as isize - 1, 0), None => p.text.len() })),
            "g" => match keys.get(1).map(String::as_str) { None => Read::More, Some("g") => lines(p.first(p.vertical(0, times as isize - 1, 0))), _ => Read::No },
            "{" => to(repeat(&|a| p.paragraph(a, false))),
            "}" => to(repeat(&|a| p.paragraph(a, true))),
            "f" | "t" | "F" | "T" => {
                let Some(what) = keys.get(1) else { return Read::More };
                let (Some(how), Some(what)) = (letter(key), letter(what)) else { return Read::No };
                self.sought = Some((how, what));
                seek(p, at, how, what, times, false)
            }
            ";" | "," => {
                let Some((how, what)) = self.sought else { return Read::No };
                let how = if key == ";" { how } else if how.is_lowercase() { how.to_ascii_uppercase() } else { how.to_ascii_lowercase() };
                seek(p, at, how, what, times, true)
            }
            _ => Read::No,
        }
    }
}

fn letter(key: &str) -> Option<char> { if key == "space" { return Some(' ') } let mut c = key.chars(); c.next().filter(|_| c.next().is_none()) }

/// Vim's f, t, F and T: to a letter on this line, or just before it.
/// `again`: a t that is just before one already goes on to the next.
fn seek(p: &Page, at: usize, how: char, what: char, times: usize, again: bool) -> Read<Motion> {
    let (start, end) = (p.line_start(at), p.line_end(at));
    let skip = usize::from(again && how.eq_ignore_ascii_case(&'t'));
    let found = if how.is_lowercase() { ((at + 1 + skip).min(end)..end).filter(|&i| p.text[i] == what).nth(times - 1) }
        else { (start..at.saturating_sub(skip).max(start)).rev().filter(|&i| p.text[i] == what).nth(times - 1) };
    let Some(found) = found else { return Read::No };
    let to = match how { 't' => found - 1, 'T' => found + 1, _ => found };
    Read::Is(Motion { to, with_last: how.is_lowercase(), lines: false })
}

/// Vim's text objects: a word, a paragraph, or what is between two marks.
fn object(p: &Page, at: usize, around: bool, what: &str) -> Option<(usize, usize, bool)> {
    let (start, end) = (p.line_start(at), p.line_end(at));
    match what {
        "w" | "W" => {
            let k = class(p.get(at).filter(|_| at < end)?, what == "W");
            let same = |i: usize, k: u8| class(p.text[i], what == "W") == k;
            let mut from = at; while from > start && same(from - 1, k) { from -= 1 }
            let mut to = at; while to < end && same(to, k) { to += 1 }
            if around {
                let word = to;
                while to < end && same(to, 0) { to += 1 }
                // With no space after it, the one before goes with the word.
                if to == word { while from > start && same(from - 1, 0) { from -= 1 } }
            }
            Some((from, to, false))
        }
        "p" => {
            let empty = |line: usize| p.line_end(line) == line;
            let mut from = start; while from > 0 && !empty(p.line_start(from - 1)) { from = p.line_start(from - 1) }
            let mut to = end; while to < p.text.len() && !empty(to + 1) { to = p.line_end(to + 1) }
            if around { while to < p.text.len() && empty(to + 1) { to += 1 } }
            Some((from, to, true))
        }
        "\"" | "'" | "`" | "*" => {
            let mark = letter(what)?;
            let marks: Vec<usize> = (start..end).filter(|&i| p.text[i] == mark).collect();
            let pair = marks.as_chunks::<2>().0.iter().find(|m| m[1] >= at)?;
            Some(if around { (pair[0], pair[1] + 1, false) } else { (pair[0] + 1, pair[1], false) })
        }
        _ => {
            let (open, close) = match what { "(" | ")" | "b" => ('(', ')'), "[" | "]" => ('[', ']'), "{" | "}" | "B" => ('{', '}'), "<" | ">" => ('<', '>'), _ => return None };
            let mut depth = 0;
            let from = (0..=at.min(p.text.len().checked_sub(1)?)).rev().find(|&i| { let c = p.text[i]; if c == close && i != at { depth += 1 } else if c == open { if depth == 0 { return true } depth -= 1 } false })?;
            let mut depth = 0;
            let to = (from + 1..p.text.len()).find(|&i| { let c = p.text[i]; if c == open { depth += 1 } else if c == close { if depth == 0 { return true } depth -= 1 } false })?;
            Some(if around { (from, to + 1, false) } else { (from + 1, to, false) })
        }
    }
}

/// The characters `from..to` in capitals where `upper` says so for that place and letter, the rest in small ones.
/// Returns how many there are now: "ß" in capitals is two.
fn recase(p: &mut Page, from: usize, to: usize, upper: impl Fn(usize, char) -> bool) -> usize {
    let changed: Vec<char> = (from..to).flat_map(|i| { let c = p.text[i]; if upper(i, c) { c.to_uppercase().collect::<Vec<_>>() } else { c.to_lowercase().collect() } }).collect();
    p.replace(from, to, &changed);
    changed.len()
}

/// The next line joins this one, after one space.
fn join(p: &mut Page) {
    let end = p.line_end(p.at);
    if end == p.text.len() { return }
    let next = p.first(end + 1);
    let space: &[char] = if next == p.line_end(next) || end == p.line_start(end) { &[] } else { &[' '] };
    p.replace(end, next, space);
    p.set(end);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Presses keys as an app does: what is asked about goes through the
    /// engine, the rest is typed.  `|` in the text is the cursor, `[` and `]` the two ends of a selection.
    fn keys(style: Style, text: &str, typed: &str) -> String { let mut e = Editing::new(style); run(&mut e, text, typed) }

    fn run(e: &mut Editing, text: &str, typed: &str) -> String {
        let at = text.chars().position(|c| c == '|').expect("a cursor");
        let mut text: Vec<char> = text.chars().filter(|&c| c != '|').collect();
        let (mut anchor, mut at) = (at, at);
        for key in split(typed) {
            let letter = key.chars().count() == 1 || matches!(key.as_str(), "enter" | "backspace");
            let asked = if letter { e.takes_typing() } else { e.wants().contains(&key.as_str()) };
            let said: String = text.iter().collect();
            match if asked { e.press(&said, anchor, at, &key) } else { None } {
                Some(did) => {
                    if let Some((from, to, with)) = did.change { text.splice(from..to, with.chars()); }
                    (anchor, at) = (did.anchor, did.at);
                }
                None if letter => {
                    let c = if key == "enter" { '\n' } else { key.chars().next().unwrap() };
                    text.splice(anchor.min(at)..anchor.max(at), [c]);
                    at = anchor.min(at) + 1; anchor = at;
                }
                None => {}
            }
        }
        if anchor == at { text.insert(at, '|') } else { let (a, b) = (anchor.min(at), anchor.max(at)); text.insert(b, ']'); text.insert(a, '[') }
        text.into_iter().collect()
    }
    /// "dw<escape>" is three keys.
    fn split(typed: &str) -> Vec<String> {
        let (mut out, mut rest) = (vec![], typed);
        while let Some(c) = rest.chars().next() {
            let named = rest.strip_prefix('<').and_then(|r| r.split_once('>')).filter(|(n, _)| n.len() > 1 && n.chars().all(|c| c.is_ascii_graphic()));
            match named { Some((name, after)) => { out.push(match name { "lt" => "<".into(), _ => name.replace("+lt", "+<") }); rest = after } None => { out.push(c.to_string()); rest = &rest[c.len_utf8()..] } }
        }
        out
    }
    fn all(style: Style, cases: &[(&str, &str, &str)]) { for (text, typed, want) in cases { assert_eq!(keys(style, text, typed), *want, "{typed} in {text:?}") } }

    #[test]
    fn escape_is_the_apps_when_vim_has_nothing_to_leave() {
        let mut e = Editing::new(Style::Vim);
        assert!(e.press("one two", 0, 0, "escape").is_none(), "nothing to leave");
        for before in ["i", "d", "v"] {
            let did = e.press("one two", 0, 0, before).unwrap();
            let did = e.press("one two", did.anchor, did.at, "escape").unwrap_or_else(|| panic!("{before} is left"));
            assert_eq!(e.mode(), Editing::new(Style::Vim).mode());
            assert!(e.press("one two", did.anchor, did.at, "ctrl+[").is_none());
        }
        assert!(e.press("one two", 0, 3, "escape").is_some(), "what the mouse selected is let go of");
    }

    #[test]
    fn tab_moves_a_list_item_in_and_out_in_every_style() {
        for (style, ..) in Style::ALL {
            let start = if style == Style::Vim { "i" } else { "" };
            assert_eq!(keys(style, "- [ ] one\n- [ ] tw|o", &format!("{start}<tab>")), "- [ ] one\n  - [ ] tw|o", "{style:?}");
            assert_eq!(keys(style, "  1. tw|o", &format!("{start}<shift+tab>")), "1. tw|o", "{style:?}");
        }
        // Anywhere else it is the editor's own.
        assert!(Editing::new(Style::Standard).press("plain words", 3, 3, "tab").is_none());
        assert_eq!(keys(Style::Standard, "|- one", "<shift+tab>"), "|- one");
    }

    #[test]
    fn vs_code_moves_copies_and_deletes_lines() {
        all(Style::Vscode, &[
            ("one\ntw|o\nthree", "<alt+up>", "tw|o\none\nthree"),
            ("one\ntw|o\nthree", "<alt+down>", "one\nthree\ntw|o"),
            ("on|e\ntwo", "<alt+up>", "on|e\ntwo"),
            ("on|e\ntwo", "<shift+alt+down>", "one\non|e\ntwo"),
            ("on|e\ntwo", "<shift+alt+up>", "on|e\none\ntwo"),
            ("one\ntw|o\nthree", "<mod+shift+k>", "one\nth|ree"),
            ("one\ntw|o", "<mod+shift+k>", "on|e"),
            ("on|e", "<mod+]>", "  on|e"),
            ("  on|e", "<mod+[>", "on|e"),
        ]);
    }

    #[test]
    fn emacs_moves_and_cuts() {
        all(Style::Emacs, &[
            ("one tw|o\nthree", "<ctrl+a>", "|one two\nthree"),
            ("one| two\nthree", "<ctrl+e>", "one two|\nthree"),
            ("one| two\nthree", "<ctrl+n>", "one two\nthr|ee"),
            ("one two\nx\nlonge|r", "<ctrl+p><ctrl+p>", "one t|wo\nx\nlonger"),
            ("|one, two", "<alt+f><alt+f>", "one, two|"),
            ("one, two|", "<alt+b>", "one, |two"),
            ("one| two", "<ctrl+k>", "one|"),
            ("one|\ntwo", "<ctrl+k>", "one|two"),
            ("|one two", "<alt+d><alt+d><ctrl+y>", "one two|"),
            ("one two|", "<alt+backspace><alt+backspace><ctrl+y><ctrl+y>", "one twoone two|"),
            ("|one two", "<ctrl+space><alt+f><ctrl+w><ctrl+e><ctrl+y>", " twoone|"),
            ("|one two", "<ctrl+space><alt+f>", "[one] two"),
            ("|one two", "<ctrl+space><alt+f><ctrl+g><ctrl+f>", "one |two"),
            ("ab|cd", "<ctrl+t>", "acb|d"),
            ("|one two", "<alt+u><alt+c>", "ONE Two|"),
            ("one|", "<alt+lt>x", "x|one"),
        ]);
    }

    #[test]
    fn vim_moves() {
        all(Style::Vim, &[
            ("|one two", "w", "one |two"), ("|one-two", "w", "one|-two"), ("|one-two x", "W", "one-two |x"),
            ("one t|wo", "b", "one |two"), ("|one two", "e", "on|e two"), ("|one two", "2e", "one tw|o"),
            ("  one| two", "0", "|  one two"), ("  one |two", "^", "  |one two"), ("|one two\nx", "$", "one tw|o\nx"),
            ("on|e\nx\nthree", "jj", "one\nx\nth|ree"), ("one\nx\nth|ree", "kk", "on|e\nx\nthree"),
            ("one\ntw|o\nthree", "gg", "|one\ntwo\nthree"), ("|one\ntwo\nthree", "G", "one\ntwo\n|three"), ("|one\ntwo\nthree", "2G", "one\n|two\nthree"),
            ("|one, two, x", "f,;", "one, two|, x"), ("|one, two", "t,", "on|e, two"), ("one, tw|o", "F,", "one|, two"),
            ("|one, two, x", "t,;", "one, tw|o, x"), ("|one, two, x", "f,;,", "one|, two, x"),
            ("|one", "lllll", "on|e"), ("o|ne", "hhhh", "|one"), ("a\n|b\n\nc", "}", "a\nb\n|\nc"), ("a\n\nb\n|c", "{", "a\n|\nb\nc"),
        ]);
    }

    #[test]
    fn vim_changes_text() {
        all(Style::Vim, &[
            ("|one two", "dw", "|two"), ("one |two\nx", "dw", "one| \nx"), ("|one two three", "2dw", "|three"), ("|one two three", "d2w", "|three"),
            ("|one two", "de", "| two"), ("one |two three", "D", "one| "), ("|one two", "cwsix", "six| two"), ("|one two", "cwsix<escape>", "si|x two"),
            ("one\ntw|o\nthree", "dd", "one\n|three"), ("one\ntw|o", "dd", "|one"), ("on|e\ntwo\nthree", "2dd", "|three"), ("on|e\ntwo\nthree", "dj", "|three"),
            ("on|e\ntwo", "ddp", "two\n|one"), ("on|e\ntwo", "yyp", "one\n|one\ntwo"), ("one\n|two", "ddP", "|two\none"), ("on|e\ntwo", "yy2p", "one\n|one\none\ntwo"),
            ("|one two", "yiwwP", "one on|etwo"), ("|abc", "x", "|bc"), ("ab|c", "x", "a|b"), ("|abc", "xp", "b|ac"), ("a|bc", "X", "|bc"),
            ("|abc", "rx", "|xbc"), ("|abc", "3rx", "xx|x"), ("|abc", "~~", "AB|c"), ("on|e\n  two", "J", "one| two"),
            ("on|e", "Ax", "onex|"), ("  on|e", "Ix", "  x|one"), ("on|e", "ax", "onex|"), ("on|e\ntwo", "ox", "one\nx|\ntwo"), ("one\ntw|o", "Ox", "one\nx|\ntwo"),
            ("|one two", "sx", "x|ne two"), ("on|e\ntwo", "ccx", "x|\ntwo"), ("one |two", "C!", "one !|"),
            ("say \"on|e two\" x", "di\"", "say \"|\" x"), ("f(a, |b) x", "ci(y", "f(y|) x"), ("see [[no|te]]", "di[", "see [[|]]"), ("one t|wo three", "daw", "one |three"), ("one t|wo", "daw", "on|e"),
            ("a\n\non|e\ntwo\n\nb", "dip", "a\n\n|\nb"), ("|one", ">>", "  |one"), ("  on|e", "lt<", "  on|e"), ("|one, two", "dt,", "|, two"), ("|one, two", "df,", "| two"),
        ]);
    }

    #[test]
    fn vim_repeats_the_last_change() {
        all(Style::Vim, &[
            ("|one two three", "dw.", "|three"), ("|one two", "cwsix<escape>w.", "six si|x"), ("|a\nb", "A!<escape>j.", "a!\nb|!"), ("|aaaa", "x..", "|a"),
        ]);
    }

    #[test]
    fn vim_selects() {
        all(Style::Vim, &[
            ("|one two", "ve", "[one] two"), ("|one two", "ved", "| two"), ("one tw|o", "vbd", "one| "), ("on|e\ntwo\nthree", "Vj", "[one\ntwo]\nthree"),
            ("on|e\ntwo\nthree", "Vjd", "|three"), ("|one two", "veyP", "on|eone two"), ("|one two", "vecx", "x| two"), ("one t|wo x", "viwU", "one |TWO x"),
            ("|one two", "ve<escape>", "on|e two"), ("|one", "Vy", "|one"), ("on|e\ntwo", "Vj>", "  |one\n  two"),
        ]);
    }

    #[test]
    fn vim_asks_the_app_for_undo_and_for_commands() {
        let mut e = Editing::new(Style::Vim);
        for (key, then) in [("u", Then::Undo), ("ctrl+r", Then::Redo), (":", Then::Palette)] { assert_eq!(e.press("one", 0, 0, key).unwrap().then, Some(then)) }
    }

    #[test]
    fn vim_says_which_mode_it_is_in_and_leaves_typing_alone() {
        let mut e = Editing::new(Style::Vim);
        assert_eq!((e.mode(), e.takes_typing()), ("Normal", true));
        run(&mut e, "|one", "i");
        assert_eq!((e.mode(), e.takes_typing()), ("Insert", false));
        assert_eq!(run(&mut e, "|one", "<escape>v"), "[o]ne");
        assert_eq!(e.mode(), "Visual");
        assert_eq!(Editing::new(Style::Standard).mode(), "");
    }

    #[test]
    fn a_click_in_the_middle_of_a_vim_command_lets_go_of_it() {
        let mut e = Editing::new(Style::Vim);
        run(&mut e, "|one two", "d");
        assert_eq!(run(&mut e, "one |two", "w"), "one tw|o", "not a delete");
        // Selecting with the mouse is a selection.
        assert_eq!(e.press("one two", 0, 3, "d").unwrap().change, Some((0, 3, String::new())));
    }

    #[test]
    fn vim_goes_to_the_words_after_a_checkbox() {
        all(Style::Vim, &[("- [ ] one| two", "^", "- [ ] |one two"), ("- [x] on|e", "Ia ", "- [x] a |one"), ("- on|e", "^", "|- one")]);
    }

    #[test]
    fn an_app_that_counts_in_utf_16_gets_places_it_knows() {
        let mut e = Editing::new(Style::Vim);
        // A moose is two units, and Windows ends lines with "\r".
        let did = e.press_utf16("\u{1FACE} a\r\u{1FACE} b", 5, 5, "x", false).unwrap();
        assert_eq!((did.change, did.at), (Some((5, 7, String::new())), 5));
        // "mod" is Cmd on a Mac, whatever order the app names the held keys in.
        let mut e = Editing::new(Style::Vscode);
        assert!(e.wanted(true).contains(&"shift+cmd+k".to_string()) && e.wanted(false).contains(&"ctrl+shift+k".to_string()));
        assert_eq!(e.press_utf16("one\ntwo", 5, 5, "shift+cmd+k", true).unwrap().change, Some((3, 7, String::new())));
    }

    #[test]
    fn the_settings_file_names_the_style() {
        assert_eq!((Style::named("vim"), Style::named(""), Style::named("nano")), (Style::Vim, Style::Standard, Style::Standard));
    }

    #[test]
    fn only_what_changed_is_replaced() {
        let d = |a: &str, b: &str| difference(&a.chars().collect::<Vec<_>>(), &b.chars().collect::<Vec<_>>());
        assert_eq!(d("one two", "one six two"), Some((4, 4, "six ".into())));
        assert_eq!(d("aaa", "aa"), Some((2, 3, String::new())));
        assert_eq!(d("same", "same"), None);
    }

    /// Any keys in any order, on any text: never outside it, never a panic.
    #[test]
    fn no_keys_break_it() {
        let presses = ["d", "c", "y", "w", "b", "e", "$", "0", "j", "k", "i", "a", "\"", "(", "p", "P", "x", "v", "V", "G", "g", "3", "o", "O", "J", "~", "r", ">", "<", "f", ";", ",", "{", "}", "u", ".", "D", "enter", "escape", "ctrl+d",
            "ctrl+k", "ctrl+y", "ctrl+space", "ctrl+n", "ctrl+w", "ctrl+t", "alt+d", "alt+backspace", "alt+c", "alt+up", "alt+down", "mod+shift+k", "shift+alt+up", "tab", "shift+tab", "mod+]", "mod+["];
        let mut seed = 7u32;
        let mut pick = |n: usize| { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; seed as usize % n };
        for (style, ..) in Style::ALL {
            for start in ["", "\n", "one", "- [ ] one (two)\n\n  æøå \"x\"\n", "a\n\n\nb"] {
                let (mut e, mut text, mut anchor, mut at) = (Editing::new(style), start.chars().collect::<Vec<char>>(), 0, 0);
                for _ in 0..3000 {
                    if pick(20) == 0 { at = pick(text.len() + 1); anchor = if pick(2) == 0 { at } else { pick(text.len() + 1) } }
                    let said: String = text.iter().collect();
                    let Some(did) = e.press(&said, anchor, at, presses[pick(presses.len())]) else { continue };
                    if let Some((from, to, with)) = did.change.clone() { assert!(from <= to && to <= text.len()); text.splice(from..to, with.chars()); }
                    assert!(did.at <= text.len() && did.anchor <= text.len(), "{did:?} {}", text.len());
                    (anchor, at) = (did.anchor, did.at);
                    if text.len() > 2000 { text = start.chars().collect(); (anchor, at) = (0, 0) }
                }
            }
        }
    }
}
