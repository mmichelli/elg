//! What leaves this computer, as Settings says before anything else: three plain lines at
//! most, each true of the settings as they stand.  The home screen says the first of them.
//! The three apps say the same from here.

use crate::{engine::Transcriber, words::{fill, t}, writer::By};

/// The lines, in the order they are shown: what of the meetings goes where, the daily
/// question to GitHub while that is on, and the calendar where it is fetched from an address.
pub fn lines(speech: &Transcriber, notes: &By) -> Vec<String> {
    let mut all = vec![of_meetings(speech, notes).unwrap_or_else(|| t("Nothing from your meetings."))];
    if speech.ask_for_updates { all.push(t("Once a day Elg asks GitHub whether there's a newer version.")) }
    if crate::calendar::address(&speech.calendar).is_some() { all.push(t("Elg fetches your calendar from the address you gave, and sends nothing to it.")) }
    all
}

/// The home screen's line where something of the meetings leaves this computer: where they
/// are kept, and what goes to whom.  Where all of it stays, each app says so in its own words.
pub fn at_home(speech: &Transcriber, notes: &By) -> Option<String> {
    of_meetings(speech, notes).map(|sent| format!("{} {sent}", t("Saved in your folder as plain files.")))
}

/// What of the meetings goes to whom; nothing where all of it stays on this computer.
fn of_meetings(speech: &Transcriber, notes: &By) -> Option<String> {
    let hears = (!speech.local()).then(|| who(&speech.service_address())).flatten();
    let writes = match notes.by.as_str() {
        "anthropic" | "openai" => who(&notes.address()).map(|who| fill("Each meeting's notes and transcript go to {who}.", &[("who", &who)])),
        "command" => Some(t("Each meeting's notes and transcript are handed to your own command.")),
        _ => None,
    };
    match (hears, writes) {
        (None, None) => None,
        (None, Some(notes)) => Some(format!("{notes} {}", t("Audio never leaves."))),
        (Some(who), notes) => Some([Some(fill("What is said in your meetings goes to {who} as it is said.", &[("who", &who)])), notes].into_iter().flatten().collect::<Vec<_>>().join(" ")),
    }
}

/// Who is at an address, by name: the provider itself, or else the address's host.  Nobody
/// where that is this computer, which nothing leaves.
pub(crate) fn who(address: &str) -> Option<String> {
    let authority = address.split_once("://").map_or(address, |(_, rest)| rest).split(['/', '?', '#']).next().unwrap_or_default();
    let named = authority.rsplit('@').next().unwrap_or_default();
    let host = match named.strip_prefix('[') { Some(v6) => v6.split(']').next(), None => named.split(':').next() }.unwrap_or_default().to_ascii_lowercase();
    match host.as_str() {
        "localhost" | "::1" => None,
        _ if host.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| ip.is_loopback()) => None,
        "api.openai.com" => Some("OpenAI".into()),
        "api.anthropic.com" => Some("Anthropic".into()),
        _ => Some(host),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTHING: &str = "Nothing from your meetings.";
    const GITHUB: &str = "Once a day Elg asks GitHub whether there's a newer version.";
    const CALENDAR: &str = "Elg fetches your calendar from the address you gave, and sends nothing to it.";

    fn by(by: &str, address: &str) -> By { By { by: by.into(), address: address.into(), ..By::default() } }

    #[test]
    fn each_line_is_true_of_the_settings_as_they_stand() {
        let (as_it_comes, here) = (Transcriber::default(), By::default());
        assert_eq!(lines(&as_it_comes, &here), [NOTHING, GITHUB]);
        let quiet = Transcriber { ask_for_updates: false, ..as_it_comes.clone() };
        assert_eq!(lines(&quiet, &here), [NOTHING]);
        // A calendar is fetched only where it is an address: a file is read here.
        for address in ["https://calendar.google.com/calendar/ical/x/basic.ics", " webcal://outlook.office365.com/owa/calendar/x/calendar.ics"] {
            assert_eq!(lines(&Transcriber { calendar: address.into(), ..as_it_comes.clone() }, &here), [NOTHING, GITHUB, CALENDAR]);
        }
        assert_eq!(lines(&Transcriber { calendar: "/home/lina/work.ics".into(), ..quiet.clone() }, &here), [NOTHING]);
    }

    #[test]
    fn whoever_gets_a_meeting_is_named() {
        let quiet = Transcriber { ask_for_updates: false, ..Transcriber::default() };
        let first = |speech: &Transcriber, notes: &By| lines(speech, notes).remove(0);
        assert_eq!(first(&quiet, &by("anthropic", "")), "Each meeting's notes and transcript go to Anthropic. Audio never leaves.");
        assert_eq!(first(&quiet, &by("openai", "")), "Each meeting's notes and transcript go to OpenAI. Audio never leaves.");
        assert_eq!(first(&quiet, &by("openai", "https://api.mistral.ai/v1/")), "Each meeting's notes and transcript go to api.mistral.ai. Audio never leaves.");
        assert_eq!(first(&quiet, &by("command", "")), "Each meeting's notes and transcript are handed to your own command. Audio never leaves.");
        // A service on this computer is this computer: nothing leaves it.
        for address in ["http://localhost:11434/v1", "http://127.0.0.1:8080", "http://[::1]:1234/v1"] {
            assert_eq!(first(&quiet, &by("openai", address)), NOTHING, "{address}");
        }
        // Another computer of one's own is still another computer.
        assert_eq!(first(&quiet, &by("openai", "http://big-laptop.tail1234.ts.net:11434/v1")), "Each meeting's notes and transcript go to big-laptop.tail1234.ts.net. Audio never leaves.");
        let sent = Transcriber { service: "openai".into(), ..quiet.clone() };
        assert_eq!(first(&sent, &By::default()), "What is said in your meetings goes to OpenAI as it is said.");
        assert_eq!(first(&sent, &by("anthropic", "")), "What is said in your meetings goes to OpenAI as it is said. Each meeting's notes and transcript go to Anthropic.");
        assert_eq!(first(&Transcriber { service_address: "http://127.0.0.1:9000/v1".into(), ..sent.clone() }, &By::default()), NOTHING);
        // The home screen says the same after where the meetings are kept, and leaves it to each app where nothing is sent.
        assert_eq!(at_home(&sent, &by("anthropic", "")).unwrap(), "Saved in your folder as plain files. What is said in your meetings goes to OpenAI as it is said. Each meeting's notes and transcript go to Anthropic.");
        assert_eq!(at_home(&quiet, &by("command", "")).unwrap(), "Saved in your folder as plain files. Each meeting's notes and transcript are handed to your own command. Audio never leaves.");
        for by in [By::default(), by("openai", "http://localhost:11434/v1")] { assert_eq!(at_home(&quiet, &by), None) }
        // However much is sent, it is said in three lines.
        let everything = Transcriber { ask_for_updates: true, calendar: "https://x/y.ics".into(), ..sent };
        assert_eq!(lines(&everything, &by("command", "")).len(), 3);
    }
}
