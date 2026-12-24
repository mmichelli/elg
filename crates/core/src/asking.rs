//! The key that puts what was said on the page, from the press to the quote
//! (spec: Page.tla).  On a line that asks something it brings up a few things
//! people said, to pick from; on any other line the last thing said goes in,
//! and pressed again the thing before that instead.
//!
//! The editor makes the change, as if the user had typed it, so it is theirs
//! to undo: this says what to change.
use crate::{likely::{self, Said}, meeting::{Channel, Meeting, Phase}, page::{self, Edit, Piece}, words::t};
use std::time::{Duration, Instant};

/// How long it waits for somebody who talks on (spec: Enough), and for the piece of speech of
/// somebody who has fallen silent.
pub(crate) const WAITS_FOR_SPEAKER: Duration = Duration::from_secs(20);
pub(crate) const PIECE_FOLLOWS: Duration = Duration::from_secs(2);
/// After this long nothing comes any more (spec: KeyEnds).
const ENDS: Duration = Duration::from_secs(45);
/// A checker that has not answered in this long is not going to.
const CHECKER_ANSWERS: Duration = Duration::from_secs(10);
/// How long a word on why nothing came stays.
const SAYS: Duration = Duration::from_secs(8);
/// How long a list stays up, and how long the key goes further back.
const STAYS: Duration = Duration::from_secs(60);
/// How far back the key goes on a plain line.
const STEPS_BACK: usize = 5;
/// How many things are in the list at most.
const LISTED: usize = 3;
/// How long after it was said something was said just now, in seconds.
const JUST_NOW: f32 = 60.0;

/// Waiting for the talk up to the moment a key was pressed to be written out.
pub struct Wait { since: Instant, quiet: Option<Instant>, upto: Upto }
enum Upto {
    /// These were in the middle of a turn when the key was pressed (spec: Waiting).
    Speaker(Vec<Channel>),
    /// This many pieces of speech have to be written out (spec: the point).
    Pieces(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waited { Speaker, Writing, There, TooLong }

impl Wait {
    pub fn start(m: &Meeting) -> Wait {
        let upto = if m.unheard.is_empty() { Upto::Pieces(m.captured) } else { Upto::Speaker(m.unheard.clone()) };
        Wait { since: Instant::now(), quiet: None, upto }
    }

    /// Somebody began or stopped talking.
    pub fn talking(&mut self, chan: Channel, on: bool) {
        if matches!(&self.upto, Upto::Speaker(chans) if chans.contains(&chan)) { self.quiet = (!on).then(Instant::now) }
    }

    pub fn now(&mut self, m: &Meeting) -> Waited {
        if self.since.elapsed() >= ENDS { return Waited::TooLong }
        if let Upto::Speaker(chans) = &mut self.upto {
            chans.retain(|c| m.unheard.contains(c));
            let gave_up = self.since.elapsed() >= WAITS_FOR_SPEAKER || self.quiet.is_some_and(|q| q.elapsed() >= PIECE_FOLLOWS);
            if !chans.is_empty() && !gave_up { return Waited::Speaker }
            self.upto = Upto::Pieces(m.captured);
        }
        match self.upto { Upto::Pieces(n) if m.answered >= n => Waited::There, _ => Waited::Writing }
    }

    #[cfg(test)]
    pub fn age(&mut self, by: Duration) { self.since -= by; self.quiet = self.quiet.map(|q| q - by) }
}

/// The line the key was pressed on: where it was, and what it said, since lines move.
#[derive(Clone)]
struct Place { line: usize, text: String }
impl Place {
    fn at(notes: &str, line: usize) -> Place { Place { line, text: notes.split('\n').nth(line).unwrap_or_default().into() } }
    /// The line now: the nearest one that says the same, or else the nearest that says nearly
    /// the same, as after a slip of the keys or a word put right.  None when it is gone.
    fn find(&self, notes: &str) -> Option<usize> {
        let nearest = |same: &dyn Fn(&str) -> bool| notes.split('\n').enumerate().filter(|(_, l)| same(l)).map(|(n, _)| n).min_by_key(|n| n.abs_diff(self.line));
        nearest(&|l| l == self.text).or_else(|| nearest(&|l| self.nearly(l)))
    }
    /// Most of the line is as it was: its start and its end together make up at least two thirds of both.
    fn nearly(&self, now: &str) -> bool {
        let (was, now): (Vec<char>, Vec<char>) = (self.text.chars().collect(), now.chars().collect());
        let most = was.len().min(now.len());
        let head = was.iter().zip(&now).take_while(|(a, b)| a == b).count();
        let tail = was.iter().rev().zip(now.iter().rev()).take(most - head).take_while(|(a, b)| a == b).count();
        most > 0 && 3 * (head + tail) >= 2 * was.len().max(now.len())
    }
}

/// What the user pressed the key for.
struct Want {
    place: Place,
    /// What the line asks; none on a plain line.
    question: Option<String>,
    wait: Wait,
    waited: Waited,
    /// How many lines of the transcript there were when all of it was written out: nothing later gets in.
    upto: usize,
    /// The quotes under that line already: none is offered twice.
    kept: String,
    /// What the checker was given to choose from, and when.
    asked: Option<(Vec<Piece>, Instant)>,
}
/// The list, while it is up.
struct Rows { place: Place, rows: Vec<Piece>, since: Instant }
/// The last thing said, once it is in: the notes before and after, and which piece it was.
struct Added { before: String, after: String, line: usize, piece: Piece, upto: usize, steps: usize, since: Instant }

/// What the app shows about the key now.
#[derive(Debug, Clone, PartialEq)]
pub enum Shows {
    Nothing, Listening, Writing,
    /// The last thing said can go in: the editor asks what to change.
    Ready,
    Rows(Vec<Piece>), Say(Why),
}

impl Shows {
    /// All of it as one line, for a screen reader: each thing said after the number that picks it.
    pub fn aloud(&self) -> String {
        let rows: &[Piece] = if let Shows::Rows(rows) = self { rows } else { &[] };
        rows.iter().enumerate().fold(self.title(), |all, (n, p)| format!("{all} {}: {} {}", n + 1, p.text, p.byline()))
    }

    /// What stands above the list, or alone; empty when nothing is up.
    pub fn title(&self) -> String {
        match self {
            Shows::Nothing | Shows::Ready => String::new(),
            Shows::Listening => t("Listening\u{2026}"),
            Shows::Writing => t("Writing it down\u{2026}"),
            Shows::Rows(rows) if rows.len() == 1 => t("Is it this?"),
            Shows::Rows(_) => t("Is it one of these?"),
            Shows::Say(why) => why.text(),
        }
    }
}

/// Why there is nothing to add.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why { NothingSaid, NotHeard, Behind, PressStart, AsFarBack, OnAQuestion }

impl Why {
    pub fn text(self) -> String {
        match self {
            Why::NothingSaid => t("Nothing has been said yet."),
            Why::NotHeard => t("I haven't heard an answer to that yet."),
            Why::Behind => t("I'm a bit behind. Try again in a moment."),
            Why::PressStart => t("Press Start, and I can add what people say."),
            Why::OnAQuestion => t("Put the cursor on a question, and I'll look for the answer."),
            Why::AsFarBack => t("That's as far back as I go. The rest is in the transcript."),
        }
    }
}

#[derive(Default)]
pub struct Asking {
    want: Option<Want>,
    rows: Option<Rows>,
    added: Option<Added>,
    /// The key was pressed again: what was said before that is to go in instead.
    back: bool,
    say: Option<(Why, Instant)>,
}

impl Asking {
    /// The key, on line `line` of the notes as the editor has them (spec: Press, Back).
    pub fn press(&mut self, m: &Meeting, notes: &str, line: usize) {
        let line = page::meant(notes, line);
        self.say = None;
        if !matches!(m.phase, Phase::Recording | Phase::Stopped) { return self.tell(Why::PressStart) }
        let here = |place: &Place| place.find(notes) == Some(line);
        if self.up().is_some_and(|r| here(&r.place)) { return self.away() }
        // Pressed twice for the same: it is already on its way.
        if self.want.as_ref().is_some_and(|w| here(&w.place)) { return }
        self.rows = None;
        self.back = self.added.as_ref().is_some_and(|a| a.goes_on(notes, line));
        if self.back {
            self.want = None;
            if self.added.as_ref().is_some_and(|a| a.steps == STEPS_BACK || a.before_it(m).is_none()) { self.back = false; self.tell(Why::AsFarBack) }
            return
        }
        self.added = None;
        let kept = notes.split('\n').skip(line + 1).take_while(|l| l.trim().is_empty() || l.trim_start().starts_with('>')).collect::<Vec<_>>().join("\n");
        let (mut wait, question) = (Wait::start(m), page::asked(notes, line));
        let waited = wait.now(m);
        self.want = Some(Want { place: Place::at(notes, line), question, wait, waited, upto: m.segments.len(), kept, asked: None });
    }

    pub(crate) fn tell(&mut self, why: Why) { (self.want, self.say) = (None, Some((why, Instant::now()))) }

    /// Somebody began or stopped talking.
    pub fn talking(&mut self, chan: Channel, on: bool) { if let Some(w) = &mut self.want { w.wait.talking(chan, on) } }

    /// The meeting has gone on: what is waited for may be there, and a line in the list may be dropped.
    pub fn follow(&mut self, m: &Meeting) {
        if m.phase == Phase::Idle { *self = Asking::default(); return }
        if let Some(r) = &mut self.rows { r.rows.retain(|p| m.segments.get(p.seg).is_some_and(|s| s.keep)) }
        let Some(w) = &mut self.want else { return };
        if w.waited != Waited::There {
            w.waited = w.wait.now(m);
            w.upto = m.segments.len();
        }
        if w.waited == Waited::TooLong { return self.tell(Why::Behind) }
        if w.asked.as_ref().is_some_and(|(_, since)| since.elapsed() >= CHECKER_ANSWERS) { self.no_checker(m) }
    }

    /// The question and what was said, for the checker: once, when all of it is written out (spec: Show).
    pub fn sought(&mut self, m: &Meeting) -> Option<(String, Vec<Piece>)> {
        self.follow(m);
        let w = self.want.as_mut().filter(|w| w.waited == Waited::There && w.asked.is_none())?;
        let question = w.question.clone()?;
        let pieces: Vec<Piece> = page::pieces(&m.segments, w.upto).into_iter().filter(|p| !p.only_asks() && !w.kept.contains(&p.text)).collect();
        if pieces.is_empty() { self.tell(if m.segments.is_empty() { Why::NothingSaid } else { Why::NotHeard }); return None }
        w.asked = Some((pieces.clone(), Instant::now()));
        Some((question, pieces))
    }

    /// The checker's answer to what `sought` handed out, the likeliest first.  One to an earlier press is not shown.
    pub fn found(&mut self, m: &Meeting, asked: &str, found: &[usize]) {
        let same = |w: &Want| w.question.as_ref().zip(w.asked.as_ref()).is_some_and(|(q, (p, _))| page::asked_as(q, p) == asked);
        if !self.want.as_ref().is_some_and(same) { return }
        let pieces = self.want.as_mut().and_then(|w| w.asked.take()).map(|a| a.0).unwrap_or_default();
        self.list(m, &pieces, found);
    }

    /// There is no checker to ask, or it does not answer: the words the question shares with what was said decide.
    pub fn no_checker(&mut self, m: &Meeting) {
        let Some(w) = &mut self.want else { return };
        let Some(((pieces, _), question)) = w.asked.take().zip(w.question.as_ref()) else { return };
        let said: Vec<Said> = pieces.iter().map(|p| Said { who: p.who().into(), text: p.text.clone() }).collect();
        let found = likely::answers(question, &said, m.phase == Phase::Recording, None).unwrap_or_default();
        self.list(m, &pieces, &found);
    }

    /// Bring up the pieces that were `found`, and in a meeting that runs also the last one: the key
    /// is mostly pressed when the answer has just been heard (spec: LastIsThere).
    fn list(&mut self, m: &Meeting, pieces: &[Piece], found: &[usize]) {
        let Some(w) = self.want.take() else { return };
        let mut rows: Vec<Piece> = found.iter().filter_map(|&n| pieces.get(n)).cloned().collect();
        if let Some(last) = pieces.last().filter(|_| m.phase == Phase::Recording) {
            let fresh = m.segments.get(last.seg).is_some_and(|s| m.elapsed - s.at <= JUST_NOW);
            if !rows.contains(last) && (fresh || !rows.is_empty()) { rows.truncate(LISTED - 1); rows.push(last.clone()) }
            if let Some(row) = rows.iter_mut().find(|r| *r == last) { row.now = fresh }
        }
        if rows.is_empty() { return self.tell(Why::NotHeard) }
        self.rows = Some(Rows { place: w.place, rows, since: Instant::now() });
        self.follow(m);
    }

    /// Whether the last thing said is ready to go in: the editor then asks `put` what to change.
    pub fn due(&mut self, m: &Meeting) -> bool {
        self.follow(m);
        if !self.back && self.ready().is_some_and(|w| page::pieces(&m.segments, w.upto).is_empty()) { self.tell(Why::NothingSaid) }
        self.back || self.ready().is_some()
    }

    /// The key on a plain line, once all that was said before it is written out.
    fn ready(&self) -> Option<&Want> { self.want.as_ref().filter(|w| w.question.is_none() && w.waited == Waited::There) }

    /// The change that puts the last thing said on the page, or the thing before it (spec: Add, Back).
    pub fn put(&mut self, m: &Meeting, notes: &str) -> Option<Edit> {
        if !self.due(m) { return None }
        let next = if std::mem::take(&mut self.back) {
            let a = self.added.take().filter(|a| a.after == notes)?;
            Added { piece: a.before_it(m)?, steps: a.steps + 1, ..a }
        } else {
            let w = self.want.take()?;
            let line = w.place.find(notes)?;
            Added { before: notes.into(), after: String::new(), line, piece: page::pieces(&m.segments, w.upto).pop()?, upto: w.upto, steps: 0, since: Instant::now() }
        };
        let after = page::put(&next.piece, &next.before, next.line);
        let edit = page::change(notes, &after);
        self.added = Some(Added { after, since: Instant::now(), ..next });
        Some(edit)
    }

    /// The user picked this row (spec: Pick): the change that puts it under the line it was asked for.
    pub fn pick(&mut self, m: &Meeting, row: usize, notes: &str) -> Option<Edit> { self.pick_as(m, row, notes, |p| p.cited.clone()) }
    /// The same, with who and when written as `cited` has it.
    pub(crate) fn pick_as(&mut self, m: &Meeting, row: usize, notes: &str, cited: impl FnOnce(&Piece) -> String) -> Option<Edit> {
        self.follow(m);
        self.up().filter(|r| row < r.rows.len())?;
        let mut up = self.rows.take()?;
        let line = up.place.find(notes)?;
        let mut piece = up.rows.swap_remove(row);
        piece.cited = cited(&piece);
        Some(page::change(notes, &page::put(&piece, notes, line)))
    }

    /// Put the list away, or stop waiting (spec: Close).
    pub fn away(&mut self) { (self.want, self.rows, self.say, self.back) = (None, None, None, false) }

    fn up(&self) -> Option<&Rows> { self.rows.as_ref().filter(|r| !r.rows.is_empty() && r.since.elapsed() < STAYS) }

    /// Something is up, or on its way: the answers from the folder keep away (spec: OneList).
    pub fn busy(&self) -> bool { self.want.is_some() || self.up().is_some() }

    pub fn shows(&self) -> Shows {
        if self.back || self.ready().is_some() { return Shows::Ready }
        if let Some(w) = &self.want { return if w.waited == Waited::Speaker { Shows::Listening } else { Shows::Writing } }
        if let Some(r) = self.up() { return Shows::Rows(r.rows.clone()) }
        self.say.filter(|(_, since)| since.elapsed() < SAYS).map_or(Shows::Nothing, |(why, _)| Shows::Say(why))
    }
}

impl Added {
    /// The key is pressed where this went in, and the user has written nothing since.
    fn goes_on(&self, notes: &str, line: usize) -> bool {
        let on_it = notes.split('\n').nth(line).is_some_and(|l| l.ends_with(&page::quote(&self.piece, "")));
        self.after == notes && self.since.elapsed() < STAYS && (line == self.line || on_it)
    }

    /// What was said just before it.
    fn before_it(&self, m: &Meeting) -> Option<Piece> {
        page::pieces(&m.segments, self.upto).into_iter().take_while(|p| p.seg <= self.piece.seg && *p != self.piece).last()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meeting::{Kind, Segment};

    #[test]
    fn what_comes_up_can_be_said_aloud_with_the_number_that_picks_it() {
        let piece = |text: &str, cited: &str| Piece { seg: 0, text: text.into(), cited: cited.into(), now: false };
        assert_eq!(Shows::Rows(vec![piece("Lina signs.", "Kari 12:04"), piece("On Friday.", "12:09")]).aloud(), "Is it one of these? 1: Lina signs. Kari 12:04 2: On Friday. 12:09");
        assert_eq!((Shows::Listening.aloud(), Shows::Nothing.aloud()), ("Listening\u{2026}".to_string(), String::new()));
    }

    fn meeting(said: &[&str]) -> Meeting {
        let mut m = Meeting { phase: Phase::Recording, ..Meeting::idle() };
        for (n, text) in said.iter().enumerate() { say(&mut m, "Kari", 60.0 * n as f32, text) }
        m
    }
    fn say(m: &mut Meeting, who: &str, at: f32, text: &str) {
        (m.captured, m.answered) = (m.captured + 1, m.answered + 1);
        m.segments.push(Segment { at, chan: Channel::System, speaker: who.into(), fixed: false, text: text.into(), kind: Kind::Other, keep: true, lang: String::new() });
    }
    const TALK: [&str; 3] = ["We start with the budget.", "Lina signs the contract.", "Then we meet on Friday."];
    /// The checker's answer to what the key handed out.
    fn finds(a: &mut Asking, m: &Meeting, found: &[usize]) -> Vec<String> {
        let (question, pieces) = a.sought(m).expect("something to look for");
        a.found(m, &page::asked_as(&question, &pieces), found);
        match a.shows() { Shows::Rows(rows) => rows.into_iter().map(|r| r.text).collect(), other => panic!("{other:?}") }
    }
    fn listed(a: &Asking) -> Vec<Piece> { match a.shows() { Shows::Rows(rows) => rows, other => panic!("{other:?}") } }

    #[test]
    fn in_a_meeting_that_runs_the_last_thing_said_is_always_in_the_list() {
        let mut m = meeting(&["We start with the budget.", "Lina signs the contract.", "Kari has the keys to it.", "The lawyers read it first.", "Then we meet on Friday."]);
        m.elapsed = 250.0;
        let press = |m: &Meeting, found: &[usize]| { let mut a = Asking::default(); a.press(m, "Who signs?", 0); (finds(&mut a, m, found), a) };
        let (texts, a) = press(&m, &[1, 2, 3]);
        assert_eq!(texts, ["Lina signs the contract.", "Kari has the keys to it.", "Then we meet on Friday."]);
        assert_eq!(listed(&a).iter().map(Piece::byline).collect::<Vec<_>>(), ["Kari 01:00", "Kari 02:00", "Just now \u{b7} Kari 04:00"]);
        let mut a = a;
        assert!(edited("Who signs?", a.pick(&m, 2, "Who signs?")).ends_with("\u{1F4AC} Kari 04:00"), "the page has the time alone");
        // Among the likeliest already, it keeps its place.
        assert_eq!(press(&m, &[4, 1, 2]).0, ["Then we meet on Friday.", "Lina signs the contract.", "Kari has the keys to it."]);
        // Nothing fits: the last thing said may still be it.
        assert_eq!(press(&m, &[]).0, ["Then we meet on Friday."]);
        // Nobody has said anything for a while: it is in the list, and not called new.
        m.elapsed = 400.0;
        assert_eq!(listed(&press(&m, &[1]).1)[1].byline(), "Kari 04:00");
        // Afterwards there is no "now".
        m.phase = Phase::Stopped;
        assert_eq!(press(&m, &[1, 2, 3]).0, ["Lina signs the contract.", "Kari has the keys to it.", "The lawyers read it first."]);
    }

    fn edited(notes: &str, e: Option<Edit>) -> String { let e = e.expect("a change"); format!("{}{}{}", &notes[..e.from], e.text, &notes[e.to..]) }

    #[test]
    fn on_a_question_it_lists_and_a_pick_goes_under_that_line() {
        let (m, notes) = (meeting(&TALK), "Who signs?\nNext");
        let mut a = Asking::default();
        a.press(&m, notes, 0);
        assert_eq!(finds(&mut a, &m, &[1, 2]), ["Lina signs the contract.", "Then we meet on Friday."]);
        assert!(!a.due(&m), "nothing goes in by itself");
        assert_eq!(edited(notes, a.pick(&m, 0, notes)), "Who signs?\n> Lina signs the contract. 💬 Kari 01:00\n\nNext");
        assert_eq!(a.shows(), Shows::Nothing);
    }

    #[test]
    fn on_any_other_line_the_last_thing_said_goes_in_and_again_the_one_before() {
        let m = meeting(&TALK);
        let mut a = Asking::default();
        a.press(&m, "Budget talk", 0);
        assert!(a.due(&m) && a.sought(&m).is_none());
        let one = edited("Budget talk", a.put(&m, "Budget talk"));
        assert_eq!(one, "Budget talk\n> Then we meet on Friday. 💬 Kari 02:00");
        assert!(!a.due(&m), "once");
        a.press(&m, &one, 0);
        let two = edited(&one, a.put(&m, &one));
        assert_eq!(two, "Budget talk\n> Lina signs the contract. 💬 Kari 01:00", "instead of it, not beside it");
        a.press(&m, &two, 0);
        let three = edited(&two, a.put(&m, &two));
        a.press(&m, &three, 0);
        assert!(!a.due(&m));
        assert_eq!(a.shows(), Shows::Say(Why::AsFarBack));
    }

    #[test]
    fn on_an_empty_line_it_goes_back_from_the_quote_itself() {
        let m = meeting(&TALK);
        let mut a = Asking::default();
        a.press(&m, "", 0);
        let one = edited("", a.put(&m, ""));
        a.press(&m, &one, 0);
        assert_eq!(edited(&one, a.put(&m, &one)), "> Lina signs the contract. 💬 Kari 01:00");
    }

    #[test]
    fn after_typing_the_key_starts_afresh() {
        let m = meeting(&TALK);
        let mut a = Asking::default();
        a.press(&m, "A", 0);
        let typed = format!("{}\nmore", edited("A", a.put(&m, "A")));
        a.press(&m, &typed, 2);
        assert!(edited(&typed, a.put(&m, &typed)).ends_with("more\n> Then we meet on Friday. 💬 Kari 02:00"));
    }

    #[test]
    fn it_goes_back_five_times_and_no_more() {
        let said: Vec<String> = (0..9).map(|n| format!("This was said as number {n}.")).collect();
        let m = meeting(&said.iter().map(String::as_str).collect::<Vec<_>>());
        let (mut a, mut notes) = (Asking::default(), String::new());
        for _ in 0..=STEPS_BACK { a.press(&m, &notes, 0); notes = edited(&notes, a.put(&m, &notes)); }
        assert!(notes.contains("number 3."), "{notes}");
        a.press(&m, &notes, 0);
        assert_eq!((a.due(&m), a.shows()), (false, Shows::Say(Why::AsFarBack)));
    }

    #[test]
    fn it_waits_for_the_one_who_is_talking_and_for_the_text() {
        let mut m = meeting(&TALK);
        m.unheard = vec![Channel::System];
        let mut a = Asking::default();
        a.press(&m, "A", 0);
        assert_eq!((a.due(&m), a.shows()), (false, Shows::Listening));
        (m.captured, m.unheard) = (m.captured + 1, vec![]);
        assert_eq!((a.due(&m), a.shows()), (false, Shows::Writing));
        m.captured -= 1; say(&mut m, "Lina", 200.0, "What I said meanwhile.");
        assert!(a.due(&m));
        assert!(edited("A", a.put(&m, "A")).contains("What I said meanwhile."));
    }

    #[test]
    fn what_is_said_after_the_key_stays_out() {
        let mut m = meeting(&TALK);
        let mut a = Asking::default();
        m.captured += 1;
        a.press(&m, "A", 0);
        assert!(!a.due(&m));
        m.captured -= 1; say(&mut m, "Lina", 200.0, "Said before the key.");
        assert!(a.due(&m));
        say(&mut m, "Lina", 210.0, "Said after the key.");
        assert!(edited("A", a.put(&m, "A")).contains("Said before the key."));
    }

    #[test]
    fn when_it_takes_too_long_it_says_so_and_adds_nothing() {
        let mut m = meeting(&TALK);
        m.captured += 1;
        let mut a = Asking::default();
        a.press(&m, "A", 0);
        a.want.as_mut().unwrap().wait.age(ENDS);
        assert_eq!((a.due(&m), a.shows()), (false, Shows::Say(Why::Behind)));
        m.answered += 1;
        assert!(!a.due(&m), "not later either");
    }

    #[test]
    fn a_line_that_moved_is_found_and_one_that_is_gone_gets_nothing() {
        let m = meeting(&TALK);
        let mut a = Asking::default();
        a.press(&m, "Who signs?", 0); finds(&mut a, &m, &[1]);
        assert!(edited("New\nWho signs?", a.pick(&m, 0, "New\nWho signs?")).starts_with("New\nWho signs?\n> Lina"));
        a.press(&m, "Who signs?", 0); finds(&mut a, &m, &[1]);
        assert_eq!(a.pick(&m, 0, "Something else"), None);
    }

    #[test]
    fn on_the_empty_line_under_an_open_question_the_key_is_for_the_question() {
        let (m, notes) = (meeting(&TALK), "Who signs?\n");
        let mut a = Asking::default();
        a.press(&m, notes, 1);
        assert_eq!(finds(&mut a, &m, &[1]), ["Lina signs the contract.", "Then we meet on Friday."]);
        assert_eq!(edited(notes, a.pick(&m, 0, notes)), "Who signs?\n> Lina signs the contract. \u{1F4AC} Kari 01:00\n");
        // Once it has its answer, or with a line between, the empty line is a line like any other.
        for notes in ["Who signs?\n> Lina signs. \u{1F4AC} Kari 01:00\n", "Who signs?\n\n", "Budget is fine.\n"] {
            let mut a = Asking::default();
            a.press(&m, notes, notes.split('\n').count() - 1);
            assert!(a.due(&m), "{notes:?}");
        }
    }

    #[test]
    fn a_pick_finds_the_line_after_a_slip_of_the_keys_on_it() {
        let m = meeting(&TALK);
        for now in ["Who signs?1\nNext", "Who signs it?\nNext", "Above\nWho signs?1\nNext"] {
            let mut a = Asking::default();
            a.press(&m, "Who signs?\nNext", 0);
            finds(&mut a, &m, &[1]);
            let question = now.split('\n').position(|l| l.starts_with("Who")).unwrap();
            let after = edited(now, a.pick(&m, 0, now));
            assert_eq!(after.split('\n').nth(question + 1), Some("> Lina signs the contract. \u{1F4AC} Kari 01:00"), "{now:?}");
        }
        // Another line altogether is not it.
        let mut a = Asking::default();
        a.press(&m, "Who signs?\nNext", 0);
        finds(&mut a, &m, &[1]);
        assert!(a.pick(&m, 0, "Budget\nNext").is_none());
    }

    #[test]
    fn a_line_dropped_while_the_list_is_up_goes_from_it() {
        let mut m = meeting(&TALK);
        let mut a = Asking::default();
        a.press(&m, "Who signs?", 0); finds(&mut a, &m, &[1, 2]);
        m.segments[1].keep = false;
        a.follow(&m);
        assert!(matches!(a.shows(), Shows::Rows(r) if r.len() == 1 && r[0].seg == 2));
    }

    #[test]
    fn the_key_again_on_the_same_line_puts_the_list_away() {
        let m = meeting(&TALK);
        let mut a = Asking::default();
        a.press(&m, "Who signs?\nWho pays?", 0); finds(&mut a, &m, &[1]);
        a.press(&m, "Who signs?\nWho pays?", 0);
        assert_eq!((a.shows(), a.sought(&m)), (Shows::Nothing, None));
        a.press(&m, "Who signs?\nWho pays?", 0); finds(&mut a, &m, &[1]);
        a.press(&m, "Who signs?\nWho pays?", 1);
        assert_eq!(a.sought(&m).unwrap().0, "Who pays?", "on another line it looks for that");
    }

    #[test]
    fn a_quote_under_one_question_can_answer_another() {
        let m = meeting(&TALK);
        let mut a = Asking::default();
        a.press(&m, "Who?\n> Lina signs the contract. 💬 Kari 01:00\n\nWhat does Lina do?", 3);
        assert_eq!(finds(&mut a, &m, &[1])[0], "Lina signs the contract.");
    }

    #[test]
    fn a_question_is_not_offered_as_its_own_answer_and_a_kept_quote_not_twice() {
        let m = meeting(&["Who signs it, then?", "Lina signs the contract.", "Ask the board first."]);
        let mut a = Asking::default();
        a.press(&m, "Who signs?\n> Lina signs the contract. 💬 Kari 01:00", 0);
        assert_eq!(a.sought(&m).unwrap().1.into_iter().map(|p| p.text).collect::<Vec<_>>(), ["Ask the board first."]);
    }

    #[test]
    fn it_says_why_there_is_nothing() {
        let mut a = Asking::default();
        a.press(&meeting(&[]), "Who signs?", 0);
        assert_eq!((a.sought(&meeting(&[])), a.shows()), (None, Shows::Say(Why::NothingSaid)));
        a.press(&meeting(&["Yeah."]), "A", 0);
        assert_eq!((a.due(&meeting(&["Yeah."])), a.shows()), (false, Shows::Say(Why::NothingSaid)));
        let ready = Meeting { phase: Phase::Ready, ..Meeting::idle() };
        a.press(&ready, "Who signs?", 0);
        assert_eq!(a.shows(), Shows::Say(Why::PressStart));
        // Nothing fits, and nobody has spoken for a while.
        let m = Meeting { elapsed: 400.0, ..meeting(&TALK) };
        a.press(&m, "Who signs?", 0);
        let (q, p) = a.sought(&m).unwrap(); a.found(&m, &page::asked_as(&q, &p), &[]);
        assert_eq!(a.shows(), Shows::Say(Why::NotHeard));
    }

    #[test]
    fn an_answer_to_an_earlier_press_is_not_shown() {
        let m = meeting(&TALK);
        let mut a = Asking::default();
        a.press(&m, "Who signs?\nWho pays?", 0);
        let (q, p) = a.sought(&m).unwrap();
        a.away();
        a.press(&m, "Who signs?\nWho pays?", 1); a.sought(&m).unwrap();
        a.found(&m, &page::asked_as(&q, &p), &[0]);
        assert_eq!(a.shows(), Shows::Writing);
    }

    #[test]
    fn without_a_checker_what_shares_a_word_comes_first_and_then_the_last_things_said() {
        let m = meeting(&["One thing was said here.", TALK[0], TALK[1], TALK[2]]);
        let mut a = Asking::default();
        a.press(&m, "Who signs?", 0); a.sought(&m).unwrap(); a.no_checker(&m);
        assert!(matches!(a.shows(), Shows::Rows(r) if r.iter().map(|p| p.seg).collect::<Vec<_>>() == [2, 3, 1]));
    }

    #[test]
    fn the_list_goes_by_itself() {
        let m = meeting(&TALK);
        let mut a = Asking::default();
        a.press(&m, "Who signs?", 0); finds(&mut a, &m, &[1]);
        a.rows.as_mut().unwrap().since -= STAYS;
        assert_eq!((a.shows(), a.pick(&m, 0, "Who signs?")), (Shows::Nothing, None));
    }
}
