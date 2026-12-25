//! Effortless start: the meeting's title and people come from the calendar.
//!
//! The calendar is an iCalendar (.ics) file, or the private address of one
//! (Google, Outlook and Fastmail calendars all have such an address).  It is
//! only ever read: an address is downloaded, nothing about meetings is sent.
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, TimeZone, Utc, Weekday};
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub title: String,
    pub start: DateTime<Local>,
    pub end: DateTime<Local>,
    /// The other people invited, by name.
    pub people: Vec<String>,
}

/// One VEVENT as written in the file.
#[derive(Default, Clone)]
struct Raw {
    uid: String, title: String, start: Option<When>, end: Option<When>, rule: String,
    except: Vec<DateTime<Local>>, moved_from: Option<DateTime<Local>>, people: Vec<(String, String)>, cancelled: bool,
}

/// A time as written: in a named zone, in UTC, or "floating" (the reader's own zone).
#[derive(Clone)]
struct When { at: NaiveDateTime, zone: Zone }
#[derive(Clone)]
enum Zone { Utc, Named(chrono_tz::Tz), Here }

/// Outlook writes a zone by the name Windows has for it.
const WINDOWS_ZONES: &[(&str, &str)] = &[
    ("Dateline Standard Time", "Etc/GMT+12"), ("Hawaiian Standard Time", "Pacific/Honolulu"), ("Alaskan Standard Time", "America/Anchorage"),
    ("Pacific Standard Time", "America/Los_Angeles"), ("US Mountain Standard Time", "America/Phoenix"), ("Mountain Standard Time", "America/Denver"),
    ("Central Standard Time", "America/Chicago"), ("Central Standard Time (Mexico)", "America/Mexico_City"), ("Canada Central Standard Time", "America/Regina"),
    ("SA Pacific Standard Time", "America/Bogota"), ("Eastern Standard Time", "America/New_York"), ("US Eastern Standard Time", "America/Indianapolis"),
    ("Atlantic Standard Time", "America/Halifax"), ("Pacific SA Standard Time", "America/Santiago"), ("Newfoundland Standard Time", "America/St_Johns"),
    ("E. South America Standard Time", "America/Sao_Paulo"), ("Argentina Standard Time", "America/Buenos_Aires"), ("Azores Standard Time", "Atlantic/Azores"),
    ("UTC", "Etc/UTC"), ("GMT Standard Time", "Europe/London"), ("Greenwich Standard Time", "Atlantic/Reykjavik"),
    ("Morocco Standard Time", "Africa/Casablanca"), ("W. Europe Standard Time", "Europe/Berlin"), ("Central Europe Standard Time", "Europe/Budapest"),
    ("Romance Standard Time", "Europe/Paris"), ("Central European Standard Time", "Europe/Warsaw"), ("W. Central Africa Standard Time", "Africa/Lagos"),
    ("GTB Standard Time", "Europe/Bucharest"), ("E. Europe Standard Time", "Europe/Chisinau"), ("FLE Standard Time", "Europe/Kiev"),
    ("Egypt Standard Time", "Africa/Cairo"), ("South Africa Standard Time", "Africa/Johannesburg"), ("Israel Standard Time", "Asia/Jerusalem"),
    ("Turkey Standard Time", "Europe/Istanbul"), ("Arabic Standard Time", "Asia/Baghdad"), ("Arab Standard Time", "Asia/Riyadh"),
    ("Russian Standard Time", "Europe/Moscow"), ("E. Africa Standard Time", "Africa/Nairobi"), ("Iran Standard Time", "Asia/Tehran"),
    ("Arabian Standard Time", "Asia/Dubai"), ("Pakistan Standard Time", "Asia/Karachi"), ("India Standard Time", "Asia/Kolkata"),
    ("Sri Lanka Standard Time", "Asia/Colombo"), ("Nepal Standard Time", "Asia/Kathmandu"), ("Bangladesh Standard Time", "Asia/Dhaka"),
    ("SE Asia Standard Time", "Asia/Bangkok"), ("China Standard Time", "Asia/Shanghai"), ("Singapore Standard Time", "Asia/Singapore"),
    ("W. Australia Standard Time", "Australia/Perth"), ("Taipei Standard Time", "Asia/Taipei"), ("Tokyo Standard Time", "Asia/Tokyo"),
    ("Korea Standard Time", "Asia/Seoul"), ("Cen. Australia Standard Time", "Australia/Adelaide"), ("AUS Central Standard Time", "Australia/Darwin"),
    ("E. Australia Standard Time", "Australia/Brisbane"), ("AUS Eastern Standard Time", "Australia/Sydney"), ("Tasmania Standard Time", "Australia/Hobart"),
    ("New Zealand Standard Time", "Pacific/Auckland"),
];

impl When {
    fn local(&self) -> Option<DateTime<Local>> { self.on(self.at) }
    /// The same clock time on another day, in this time's zone.
    fn on(&self, at: NaiveDateTime) -> Option<DateTime<Local>> {
        match &self.zone {
            Zone::Utc => Some(Utc.from_utc_datetime(&at).with_timezone(&Local)),
            Zone::Named(tz) => tz.from_local_datetime(&at).earliest().map(|t| t.with_timezone(&Local)),
            Zone::Here => Local.from_local_datetime(&at).earliest(),
        }
    }
}

fn zone(name: &str) -> Option<chrono_tz::Tz> {
    name.parse().ok().or_else(|| WINDOWS_ZONES.iter().find(|(windows, _)| *windows == name)?.1.parse().ok())
}

fn when(params: &str, value: &str) -> Option<When> {
    if params.contains("VALUE=DATE") && !params.contains("DATE-TIME") { return None }   // a whole-day entry is not a meeting
    let utc = value.ends_with('Z');
    let at = NaiveDateTime::parse_from_str(value.trim_end_matches('Z'), "%Y%m%dT%H%M%S").ok()?;
    let named = params.split(';').find_map(|p| p.strip_prefix("TZID=")).and_then(|z| zone(z.trim_matches('"')));
    Some(When { at, zone: if utc { Zone::Utc } else { named.map_or(Zone::Here, Zone::Named) } })
}

fn plain(text: &str) -> String {
    text.replace("\\n", " ").replace("\\N", " ").replace("\\,", ",").replace("\\;", ";").replace("\\\\", "\\").trim().to_string()
}

/// "anna.berg@example.com" -> "Anna Berg", for invitations that carry no name.
fn name_from(address: &str) -> String {
    address.split('@').next().unwrap_or("").split(['.', '_', '-']).filter(|w| !w.is_empty())
        .map(|w| { let mut c = w.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }).collect::<Vec<_>>().join(" ")
}

fn read(ics: &str) -> (Vec<Raw>, String) {
    // Long lines are folded: a line starting with a space continues the one before.
    let mut lines: Vec<String> = vec![];
    for l in ics.lines() {
        match l.strip_prefix(' ').or_else(|| l.strip_prefix('\t')) {
            Some(more) if !lines.is_empty() => lines.last_mut().unwrap().push_str(more),
            _ => lines.push(l.trim_end().to_string()),
        }
    }
    let (mut events, mut now, mut owner, mut depth) = (vec![], None::<Raw>, String::new(), 0);
    for l in &lines {
        let Some((key, value)) = l.split_once(':') else { continue };
        // A quoted parameter may itself hold a colon (CN="Berg: Anna"); the name and parameters end at the first one outside quotes.
        let (key, value) = if key.matches('"').count() % 2 == 1 {
            let mut inside = false;
            match l.char_indices().find(|(_, c)| { if *c == '"' { inside = !inside } *c == ':' && !inside }) { Some((i, _)) => (&l[..i], &l[i + 1..]), None => (key, value) }
        } else { (key, value) };
        let (name, params) = key.split_once(';').unwrap_or((key, ""));
        match (name, value) {
            ("BEGIN", "VEVENT") => now = Some(Raw::default()),
            ("END", "VEVENT") => if let Some(e) = now.take() { events.push(e) },
            ("BEGIN", _) => depth += 1,      // an alarm inside an event has its own lines
            ("END", _) => depth -= 1,
            ("X-WR-CALNAME", v) if now.is_none() => owner = v.to_lowercase(),
            _ => {}
        }
        let Some(e) = now.as_mut() else { continue };
        if depth > 1 { continue }
        match name {
            "UID" => e.uid = value.to_string(),
            "SUMMARY" => e.title = plain(value),
            "DTSTART" => e.start = when(params, value),
            "DTEND" => e.end = when(params, value),
            "RRULE" => e.rule = value.to_string(),
            "STATUS" => e.cancelled = value == "CANCELLED",
            "EXDATE" => e.except.extend(value.split(',').filter_map(|v| when(params, v)?.local())),
            "RECURRENCE-ID" => e.moved_from = when(params, value).and_then(|w| w.local()),
            "ATTENDEE" | "ORGANIZER" => {
                let address = value.trim_start_matches("mailto:").trim_start_matches("MAILTO:").to_lowercase();
                if params.contains("CUTYPE=ROOM") || params.contains("CUTYPE=RESOURCE") { continue }
                let cn = params.split(';').find_map(|p| p.strip_prefix("CN=")).map(|n| n.trim_matches('"').to_string()).filter(|n| !n.is_empty() && !n.contains('@'));
                // "Berg, Anna" is Anna Berg.
                let who = match cn { Some(n) => match n.split_once(',') { Some((last, first)) if !first.contains(',') => format!("{} {}", first.trim(), last.trim()), _ => n }, None => name_from(&address) };
                if !who.is_empty() && !e.people.iter().any(|(a, _)| *a == address) { e.people.push((address, who)) }
            }
            _ => {}
        }
    }
    (events, owner)
}

/// Whether a repeating event happens on `day`, and how many times it has happened before it.
fn repeats_on(rule: &str, first: NaiveDate, day: NaiveDate) -> bool {
    let part = |k: &str| rule.split(';').find_map(|p| p.strip_prefix(k).and_then(|p| p.strip_prefix('=')));
    let every = part("INTERVAL").and_then(|n| n.parse::<i64>().ok()).unwrap_or(1).max(1);
    let until = part("UNTIL").and_then(|u| NaiveDate::parse_from_str(&u[..8.min(u.len())], "%Y%m%d").ok());
    let count = part("COUNT").and_then(|n| n.parse::<usize>().ok());
    let days: Vec<(i64, Weekday)> = part("BYDAY").unwrap_or("").split(',').filter_map(|d| {
        if d.len() < 2 { return None }
        let (n, code) = d.split_at(d.len() - 2);
        let w = match code { "MO" => Weekday::Mon, "TU" => Weekday::Tue, "WE" => Weekday::Wed, "TH" => Weekday::Thu, "FR" => Weekday::Fri, "SA" => Weekday::Sat, "SU" => Weekday::Sun, _ => return None };
        Some((n.parse().unwrap_or(0), w))
    }).collect();
    let freq = part("FREQ").unwrap_or("");
    let monday = |d: NaiveDate| d - Duration::days(d.weekday().num_days_from_monday() as i64);
    let months = |d: NaiveDate| d.year() as i64 * 12 + d.month0() as i64;
    let numbers = |k: &str| part(k).unwrap_or("").split(',').filter_map(|n| n.parse::<i64>().ok()).collect::<Vec<_>>();
    let (dates, places) = (numbers("BYMONTHDAY"), numbers("BYSETPOS"));
    let last_day = |d: NaiveDate| (28..=31).rev().find(|&n| d.with_day(n).is_some()).unwrap_or(28);
    // Whether day `n` of a count to `of` is one of these: 2 is the second, -1 the last.
    let one_of = |wanted: &[i64], n: i64, of: i64| wanted.iter().any(|&w| w == n || w == n - of - 1);
    // Whether the rule names this day of its month, by weekday, by date, or by that of the first time.
    let named = |d: NaiveDate| {
        let (day, last) = (d.day() as i64, last_day(d) as i64);
        let (n, of) = ((day - 1) / 7 + 1, (day - 1) / 7 + 1 + (last - day) / 7);
        (dates.is_empty() || one_of(&dates, day, last))
            && (days.is_empty() || days.iter().any(|(k, w)| *w == d.weekday() && (*k == 0 || one_of(&[*k], n, of))))
            && !(dates.is_empty() && days.is_empty() && d.day() != first.day())
    };
    // "The second Tuesday" can also be written as the second of the days named.
    let picked = |d: NaiveDate| places.is_empty() || {
        let all: Vec<u32> = (1..=last_day(d)).filter(|&n| d.with_day(n).is_some_and(named)).collect();
        all.iter().position(|&n| n == d.day()).is_some_and(|i| one_of(&places, i as i64 + 1, all.len() as i64))
    };
    let happens = |d: NaiveDate| -> bool {
        match freq {
            "DAILY" => (d - first).num_days() % every == 0 && (days.is_empty() || days.iter().any(|(_, w)| *w == d.weekday())),
            "WEEKLY" => (monday(d) - monday(first)).num_weeks() % every == 0
                && if days.is_empty() { d.weekday() == first.weekday() } else { days.iter().any(|(_, w)| *w == d.weekday()) },
            "MONTHLY" => (months(d) - months(first)) % every == 0 && named(d) && picked(d),
            "YEARLY" => (d.year() - first.year()) as i64 % every == 0 && d.month() == first.month() && d.day() == first.day(),
            _ => false,
        }
    };
    if day < first || until.is_some_and(|u| day > u) || !happens(day) { return false }
    match count {
        // "Ten times" needs the earlier ones counted.
        Some(n) => first.iter_days().take_while(|d| *d < day).take(20_000).filter(|d| happens(*d)).count() < n,
        None => true,
    }
}

/// A person as the app already knows them: "Anna Berg" is "Anna" when only one Anna has been met.
fn known_as(name: &str, known: &[String]) -> String {
    if known.iter().any(|k| k == name) { return name.to_string() }
    let first = name.split_whitespace().next().unwrap_or(name);
    let mut same = known.iter().filter(|k| k.as_str() == first || k.split_whitespace().next() == Some(first));
    match (same.next(), same.next()) { (Some(k), None) => k.clone(), _ => name.to_string() }
}

/// The meetings on `day` and the day after, in the reader's own time, soonest first.
pub fn events(ics: &str, day: NaiveDate, known: &[String]) -> Vec<Event> {
    let (raw, calendar_name) = read(ics);
    // Whose calendar it is: the address the calendar is named after, else the one in most invitations.
    let mut seen: std::collections::HashMap<&str, usize> = Default::default();
    let invited = raw.iter().filter(|e| !e.people.is_empty()).count();
    for e in &raw { for (a, _) in &e.people { *seen.entry(a).or_default() += 1 } }
    let owner = seen.iter().find(|(a, _)| **a == calendar_name).or_else(|| seen.iter().max_by_key(|(_, n)| **n).filter(|(_, n)| invited >= 3 && **n * 10 >= invited * 6))
        .map(|(a, _)| a.to_string()).unwrap_or_default();
    let moved: Vec<(&str, DateTime<Local>)> = raw.iter().filter_map(|e| Some((e.uid.as_str(), e.moved_from?))).collect();
    let mut out = vec![];
    for e in raw.iter().filter(|e| !e.cancelled && !e.title.is_empty()) {
        let Some(start) = &e.start else { continue };
        let length = e.end.as_ref().map_or(Duration::minutes(30), |end| end.at - start.at);
        let people: Vec<String> = e.people.iter().filter(|(a, _)| *a != owner).map(|(_, n)| known_as(n, known)).collect();
        let mut put = |at: NaiveDateTime| if let Some(s) = start.on(at) { out.push(Event { title: e.title.clone(), start: s, end: s + length, people: people.clone() }) };
        if e.rule.is_empty() || e.moved_from.is_some() {
            if start.local().is_some_and(|s| { let d = s.date_naive(); d == day || d == day + Duration::days(1) }) { put(start.at) }
            continue;
        }
        // A repeating event: look at the days around the one asked for, in the event's own zone.
        for d in [day - Duration::days(1), day, day + Duration::days(1), day + Duration::days(2)] {
            let at = d.and_time(start.at.time());
            let Some(s) = start.on(at) else { continue };
            if !repeats_on(&e.rule, start.at.date(), d) || e.except.contains(&s) || moved.contains(&(e.uid.as_str(), s)) { continue }
            let l = s.date_naive();
            if l == day || l == day + Duration::days(1) { put(at) }
        }
    }
    out.sort_by_key(|e| e.start);
    out.dedup();
    out
}

/// The meeting to start notes for at `now`: one that is on (or starts within
/// ten minutes), the most recently started first.
pub fn current(events: &[Event], now: DateTime<Local>) -> Option<&Event> {
    events.iter().filter(|e| e.start - Duration::minutes(10) <= now && now < e.end).max_by_key(|e| e.start)
}

/// A meeting the system's own calendar gave, with times in seconds since 1970.
pub fn given(title: &str, start: i64, end: i64, people: &[String]) -> Option<Event> {
    use chrono::TimeZone;
    let e = Event { title: title.trim().to_string(), start: Local.timestamp_opt(start, 0).single()?, end: Local.timestamp_opt(end, 0).single()?, people: people.to_vec() };
    (!e.title.is_empty() && e.end > e.start).then_some(e)
}

/// The time it is, here.
pub fn now() -> DateTime<Local> { Local::now() }

/// A saved meeting's date ("2026-12-21") as people say it: today, yesterday, the day of
/// the week, or the date.  Anything that is no date is left as it is.
pub fn day_said(date: &str, today: NaiveDate) -> String {
    use crate::words::{fill, t};
    let Ok(day) = date.parse::<NaiveDate>() else { return date.to_string() };
    match (today - day).num_days() {
        0 => return t("Today"),
        1 => return t("Yesterday"),
        2..=6 => return match day.weekday() { Weekday::Mon => t("Monday"), Weekday::Tue => t("Tuesday"), Weekday::Wed => t("Wednesday"), Weekday::Thu => t("Thursday"), Weekday::Fri => t("Friday"), Weekday::Sat => t("Saturday"), Weekday::Sun => t("Sunday") },
        _ => {}
    }
    let months = [t("Jan"), t("Feb"), t("Mar"), t("Apr"), t("May"), t("Jun"), t("Jul"), t("Aug"), t("Sep"), t("Oct"), t("Nov"), t("Dec")];
    let (d, month) = (day.day(), &months[day.month0() as usize]);
    if day.year() == today.year() { fill("{day} {month}", &[("day", &d), ("month", month)]) } else { fill("{day} {month} {year}", &[("day", &d), ("month", month), ("year", &day.year())]) }
}

/// The same day where it stands after other words in a line ("Pricing sync · Friday").
/// Norwegian writes a day small there; English keeps its capital, and a language the
/// user gave Elg keeps what its own file says.
pub fn day_in_line(date: &str, today: NaiveDate, language: &str) -> String {
    let said = day_said(date, today);
    let named = date.parse::<NaiveDate>().is_ok_and(|day| (0..=6).contains(&(today - day).num_days()));
    if language != "nb" || !named { return said }
    let mut letters = said.chars();
    letters.next().map_or(String::new(), |first| first.to_lowercase().chain(letters).collect())
}

/// "14:00–14:30", for showing an event.
pub fn times(e: &Event) -> String { format!("{}–{}", e.start.format("%H:%M"), e.end.format("%H:%M")) }

/// Today's meetings from the calendar in the settings, read afresh.  Slow
/// when the calendar is an address: call it from a thread of its own.
pub fn today(data_dir: &Path, known: &[String]) -> Vec<Event> {
    let source = crate::Transcriber::load(data_dir).calendar;
    fetch(&source, data_dir).map(|ics| events(&ics, Local::now().date_naive(), known)).unwrap_or_default()
}

/// The next meeting later today.
pub fn next(events: &[Event], now: DateTime<Local>) -> Option<&Event> {
    events.iter().find(|e| e.start > now && e.start.date_naive() == now.date_naive())
}

/// How many meetings today's calendar has, or why it could not be read.
pub fn checked(source: &str, data_dir: &Path) -> Result<usize, Unread> {
    fetched(source, data_dir).map(|ics| events(&ics, Local::now().date_naive(), &[]).len())
}

/// Why a calendar the user pointed at could not be read.
#[derive(Debug, PartialEq)]
pub enum Unread { NoFile, NotCalendar, NoConnection, NoProgram }

impl Unread {
    /// What the user is told, in English: the app says it in theirs.
    pub fn said(&self) -> &'static str {
        match self {
            Unread::NoFile => "There's no calendar file there. Check the path.",
            Unread::NotCalendar => "That isn't a calendar. Use the .ics file, or the calendar's private address.",
            Unread::NoConnection => "That address didn't answer. Check it, and the connection.",
            Unread::NoProgram => "This computer has nothing to download with.",
        }
    }
}

/// Read the calendar the user pointed at: a file, or an address that is
/// downloaded with the system's `curl`, or its `wget`.  A copy is kept in the data folder,
/// so the calendar still works when the network does not.
pub fn fetch(source: &str, data_dir: &Path) -> Option<String> {
    if source.trim().is_empty() { return None }
    fetched(source, data_dir).ok()
}

/// The address a calendar is fetched from, where it is one and not a file on this computer.
pub fn address(source: &str) -> Option<String> {
    let address = source.trim().replacen("webcal://", "https://", 1);
    (address.starts_with("https://") || address.starts_with("http://")).then_some(address)
}

/// The same, saying why when it cannot: shown once the user gives a calendar.
pub fn fetched(source: &str, data_dir: &Path) -> Result<String, Unread> {
    let source = source.trim();
    let kept = data_dir.join("calendar.ics");
    let Some(address) = address(source) else {
        let text = std::fs::read_to_string(source).map_err(|_| Unread::NoFile)?;
        return if text.trim_start_matches('\u{feff}').trim_start().starts_with("BEGIN:VCALENDAR") { Ok(text) } else { Err(Unread::NotCalendar) };
    };
    let Some(fetcher) = crate::tools::fetcher() else { return std::fs::read_to_string(kept).map_err(|_| Unread::NoProgram) };
    match fetcher.command(&address, 20, true, None, None).output() {
        Ok(out) if out.status.success() && out.stdout.starts_with(b"BEGIN:VCALENDAR") => {
            let _ = crate::write_atomic(&kept, &out.stdout);
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        }
        // An answer that is not a calendar: often a page asking to sign in.
        Ok(out) if out.status.success() => Err(Unread::NotCalendar),
        _ => std::fs::read_to_string(kept).map_err(|_| Unread::NoConnection),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> DateTime<Local> { Local.with_ymd_and_hms(y, mo, d, h, mi, 0).unwrap() }

    const ICS: &str = "BEGIN:VCALENDAR\r\nX-WR-CALNAME:me@example.com\r\nBEGIN:VEVENT\r\nUID:1\r\nSUMMARY:Pricing sync\\, weekly\r\nDTSTART:20261201T140000\r\nDTEND:20261201T143000\r\nRRULE:FREQ=WEEKLY;BYDAY=TU\r\nEXDATE:20261222T140000\r\nORGANIZER;CN=Me Myself:mailto:me@example.com\r\nATTENDEE;CN=\"Berg: Anna\";ROLE=REQ-PARTICIPANT:mailto:anna@example.com\r\nATTENDEE;CUTYPE=INDIVIDUAL:mailto:tomas.\r\n lind@example.com\r\nATTENDEE;CUTYPE=ROOM;CN=Room 4:mailto:room4@example.com\r\nBEGIN:VALARM\r\nSUMMARY:Reminder\r\nEND:VALARM\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:2\r\nSUMMARY:Holiday\r\nDTSTART;VALUE=DATE:20261215\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:3\r\nSUMMARY:Board\r\nDTSTART:20261215T160000\r\nDTEND:20261215T170000\r\nSTATUS:CANCELLED\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:4\r\nSUMMARY:One to one\r\nDTSTART:20261215T153000\r\nDTEND:20261215T160000\r\nATTENDEE;CN=Anna Berg:mailto:anna@example.com\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn a_calendar_that_cannot_be_read_says_why() {
        let t = tempfile::tempdir().unwrap();
        let file = t.path().join("me.ics");
        assert_eq!(fetched(file.to_str().unwrap(), t.path()), Err(Unread::NoFile));
        std::fs::write(&file, "<html>Sign in</html>").unwrap();
        assert_eq!(fetched(file.to_str().unwrap(), t.path()), Err(Unread::NotCalendar));
        std::fs::write(&file, ICS).unwrap();
        assert_eq!(fetched(&format!("  {}  ", file.display()), t.path()).unwrap(), ICS);
        assert!(checked(file.to_str().unwrap(), t.path()).is_ok());
        // An address that does not answer, with no copy kept from before.
        assert_eq!(fetched("http://127.0.0.1:9/cal.ics", t.path()), Err(Unread::NoConnection));
    }

    #[test]
    fn a_date_is_said_as_people_say_it() {
        let today = "2026-12-22".parse().unwrap();
        let said = |d: &str| day_said(d, today);
        assert_eq!([said("2026-12-22"), said("2026-12-21"), said("2026-12-18"), said("2026-12-16"), said("2026-12-15"), said("2025-01-08")], ["Today", "Yesterday", "Friday", "Wednesday", "15 Dec", "8 Jan 2025"]);
        // One from tomorrow, or no date at all, is not made into something else.
        assert_eq!([said("2026-12-23"), said("")], ["23 Dec", ""]);
    }

    #[test]
    fn a_day_after_other_words_is_small_in_norwegian() {
        let today = "2026-12-22".parse().unwrap();
        // The words here are English, as the tests speak it: what is told apart is the capital.
        let (en, nb) = (|d: &str| day_in_line(d, today, "en"), |d: &str| day_in_line(d, today, "nb"));
        assert_eq!([en("2026-12-22"), en("2026-12-18"), en("2026-12-15")], ["Today", "Friday", "15 Dec"]);
        assert_eq!([nb("2026-12-22"), nb("2026-12-21"), nb("2026-12-18"), nb("2026-12-15"), nb("2025-01-08")], ["today", "yesterday", "friday", "15 Dec", "8 Jan 2025"]);
        // What is no date is somebody's own words, and a language Elg was given keeps its own.
        assert_eq!([nb("Friday"), nb(""), day_in_line("2026-12-18", today, "de")], ["Friday", "", "Friday"]);
    }

    #[test]
    fn todays_meetings_come_with_their_people_and_without_me() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let known = vec!["Anna".to_string()];
        let list = events(ICS, day, &known);
        assert_eq!(list.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), vec!["Pricing sync, weekly", "One to one"]);
        assert_eq!(list[0].start, at(2026, 12, 15, 14, 0));
        assert_eq!(list[0].end, at(2026, 12, 15, 14, 30));
        assert_eq!(list[0].people, vec!["Berg: Anna", "Tomas Lind"], "the room and the calendar's owner are left out");
        assert_eq!(list[1].people, vec!["Anna"], "someone already known keeps the name they have in the app");
        assert_eq!(current(&list, at(2026, 12, 15, 13, 55)).map(|e| e.title.as_str()), Some("Pricing sync, weekly"));
        assert_eq!(current(&list, at(2026, 12, 15, 13, 40)), None);
        assert_eq!(current(&list, at(2026, 12, 15, 15, 45)).map(|e| e.title.as_str()), Some("One to one"));
        assert_eq!(next(&list, at(2026, 12, 15, 14, 10)).map(|e| e.title.as_str()), Some("One to one"));
        // The week that was taken out of the series has no meeting.
        assert!(events(ICS, NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(), &known).is_empty());
        assert_eq!(events(ICS, NaiveDate::from_ymd_opt(2026, 12, 29).unwrap(), &known).len(), 1);
    }

    #[test]
    fn repeating_rules() {
        let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day).unwrap();
        assert!(repeats_on("FREQ=DAILY;INTERVAL=2", d(2026, 12, 1), d(2026, 12, 15)));
        assert!(!repeats_on("FREQ=DAILY;INTERVAL=2", d(2026, 12, 1), d(2026, 12, 16)));
        assert!(repeats_on("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH", d(2026, 12, 3), d(2026, 12, 17)));
        assert!(!repeats_on("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH", d(2026, 12, 3), d(2026, 12, 10)));
        assert!(repeats_on("FREQ=MONTHLY;BYDAY=3TU", d(2026, 11, 17), d(2026, 12, 15)));
        assert!(repeats_on("FREQ=MONTHLY;BYDAY=-1TH", d(2026, 11, 26), d(2026, 12, 31)));
        assert!(!repeats_on("FREQ=WEEKLY;UNTIL=20261210T000000Z", d(2026, 12, 1), d(2026, 12, 15)));
        assert!(repeats_on("FREQ=WEEKLY;COUNT=3", d(2026, 12, 1), d(2026, 12, 15)));
        assert!(!repeats_on("FREQ=WEEKLY;COUNT=2", d(2026, 12, 1), d(2026, 12, 15)));
    }

    fn ics(lines: &str) -> String { format!("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:9\r\nSUMMARY:Sync\r\n{lines}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n") }

    #[test]
    fn outlook_names_its_zones_as_windows_does() {
        // Nine in the morning on the American west coast, not here.
        let e = events(&ics("DTSTART;TZID=Pacific Standard Time:20261215T090000\r\nDTEND;TZID=Pacific Standard Time:20261215T093000"), NaiveDate::from_ymd_opt(2026, 12, 15).unwrap(), &[]);
        assert_eq!(e[0].start.with_timezone(&Utc), Utc.with_ymd_and_hms(2026, 12, 15, 17, 0, 0).unwrap());
        for (_, tz) in WINDOWS_ZONES { assert!(tz.parse::<chrono_tz::Tz>().is_ok(), "{tz}") }
    }

    #[test]
    fn a_rule_can_pick_which_of_a_months_days() {
        let d = |day| NaiveDate::from_ymd_opt(2026, 12, day).unwrap();
        let first = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let on = |rule: &str| (1..=31).filter(|&day| repeats_on(rule, first, d(day))).collect::<Vec<_>>();
        assert_eq!(on("FREQ=MONTHLY;BYDAY=TU;BYSETPOS=2"), [8]);
        assert_eq!(on("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1"), [31]);
        assert_eq!(on("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=1"), [1]);
        assert_eq!(on("FREQ=MONTHLY;BYDAY=-2FR"), [18]);
        assert_eq!(on("FREQ=MONTHLY;BYMONTHDAY=15,-1"), [15, 31]);
    }

    #[test]
    fn a_meeting_taken_off_the_series_is_off_however_its_time_is_written() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let series = "DTSTART;TZID=Europe/Oslo:20261201T140000\r\nDTEND;TZID=Europe/Oslo:20261201T143000\r\nRRULE:FREQ=WEEKLY";
        assert_eq!(events(&ics(series), day, &[]).len(), 1);
        assert_eq!(events(&ics(&format!("{series}\r\nEXDATE:20261215T130000Z")), day, &[]).len(), 0);
    }

    #[test]
    fn times_in_another_zone_are_shown_in_mine() {
        let ics = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:9\nSUMMARY:Call\nDTSTART:20261215T130000Z\nDTEND:20261215T140000Z\nEND:VEVENT\nEND:VCALENDAR\n";
        let e = &events(ics, Utc.with_ymd_and_hms(2026, 12, 15, 13, 0, 0).unwrap().with_timezone(&Local).date_naive(), &[])[0];
        assert_eq!(e.start.with_timezone(&Utc), Utc.with_ymd_and_hms(2026, 12, 15, 13, 0, 0).unwrap());
    }
}
