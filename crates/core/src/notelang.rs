//! The language a saved note is written in: its headings and the other lines the
//! app writes itself.  A note is made in English and then given the app's language;
//! it is read by putting it back into English first, so everything that reads notes
//! knows one set of headings, and a note written before this, or in another language
//! than the app's now, is read all the same.  Only the app's own lines are changed:
//! whole headings, and the first words of the lines that start with them.

/// Whole lines, as English and Norwegian have them.
const LINES: &[(&str, &str)] = &[
    ("## Notes", "## Notater"),
    ("## My notes", "## Mine notater"),
    ("## Summary", "## Sammendrag"),
    ("## Decisions and action items", "## Beslutninger og oppgaver"),
    ("## Questions", "## Spørsmål"),
    ("## Transcript", "## Transkripsjon"),
    ("### Already done", "### Allerede gjort"),
    ("_No notes typed._", "_Ingen notater skrevet._"),
    ("_One line was left out: it named somebody or a figure that wasn't in the meeting._", "_Én linje ble utelatt: den nevnte noen eller et tall som ikke var med i møtet._"),
];
/// The end of the line that says how many lines were left out, after their number.
const LEFT_OUT: (&str, &str) = (" lines were left out: they named somebody or a figure that wasn't in the meeting._", " linjer ble utelatt: de nevnte noen eller tall som ikke var med i møtet._");
/// The first words of the lines above the first heading.
const HEAD: &[(&str, &str)] = &[("People: ", "Deltakere: "), ("Transcript: [[", "Transkripsjon: [["), ("Notes: [[", "Notater: [[")];
/// The first words of the lines under the decisions.
const POINTS: &[(&str, &str)] = &[("- Decision: ", "- Beslutning: "), ("- Action: ", "- Oppgave: ")];
/// The words of the line that says who wrote the notes, in the order they are put right.
const WRITTEN: &[(&str, &str)] = &[
    ("_Written on this computer", "_Skrevet på denne datamaskinen"),
    ("_Written by your assistant", "_Skrevet av assistenten din"),
    ("_Written by your own command", "_Skrevet av din egen kommando"),
    ("_Written by ", "_Skrevet av "),
    (" from your notes and the transcript below._", " fra notatene dine og transkripsjonen nedenfor._"),
    (" from your notes and the transcript._", " fra notatene dine og transkripsjonen._"),
];
/// The lines that say the recording was paused: how they start, and their
/// phrases, the longer before the shorter.
const PAUSED: &[(&str, &str)] = &[("_Paused", "_Satt på pause"), ("_Recording cut off", "_Opptaket ble avbrutt")];
const PAUSE_WORDS: &[(&str, &str)] = &[
    ("_Paused once, from ", "_Satt på pause én gang, fra "),
    ("_Paused twice: from ", "_Satt på pause to ganger: fra "),
    ("_Paused at ", "_Satt på pause klokka "),
    ("_Paused ", "_Satt på pause "),
    (" times: from ", " ganger: fra "),
    ("_Recording cut off at ", "_Opptaket ble avbrutt klokka "),
    (" when Elg closed, and resumed at ", " da Elg ble lukket, og fortsatt klokka "),
    (" when Elg closed", " da Elg ble lukket"),
    (" and resumed at ", " og fortsatt klokka "),
    (". Nothing was heard in between._", ". Ingenting ble hørt i mellomtiden._"),
    (", and from ", " og fra "),
    (", from ", ", fra "),
    // Only before a time of day: "to" is also Norwegian for two.
    (" to 0", " til 0"), (" to 1", " til 1"), (" to 2", " til 2"),
];
/// The end of a transcript file's title.
const TITLE: (&str, &str) = (" – transcript", " – transkripsjon");

/// The languages a note can be written in, besides English.
const LANGUAGES: &[&str] = &["nb"];

/// The note in the app's own words, and the language it was written in.
pub fn english(note: &str) -> (String, &'static str) {
    // Known by its section headings, the lines no user's own notes would have word for word.
    let norwegian = note.lines().any(|l| LINES[..6].iter().any(|(_, nb)| l.trim_end_matches('\r') == *nb));
    let lang = if norwegian { "nb" } else { "en" };
    if lang == "en" { return (note.to_string(), lang) }
    (turned(note, |(en, nb)| (nb, en)), lang)
}

/// The note given a language's words; English, or a language without them, leaves it as it is.
pub fn localised(note: &str, lang: &str) -> String {
    if !LANGUAGES.contains(&lang) { return note.to_string() }
    turned(note, |pair| pair)
}

/// Each of the app's own lines put from one language into the other.
fn turned(note: &str, way: impl Fn((&'static str, &'static str)) -> (&'static str, &'static str)) -> String {
    let (mut head, mut points, mut first) = (true, false, true);
    let mut out = String::with_capacity(note.len() + 64);
    for piece in note.split_inclusive('\n') {
        let body = piece.trim_end_matches(['\n', '\r']);
        let end = &piece[body.len()..];
        let mut line = body.to_string();
        if let Some((_, to)) = LINES.iter().map(|p| way(*p)).find(|(from, _)| body == *from) {
            line = to.to_string();
        } else if first {
            let (from, to) = way(TITLE);
            if let Some(title) = body.strip_suffix(from).filter(|_| body.starts_with("# ")) { line = format!("{title}{to}") }
        } else if head {
            for (from, to) in HEAD.iter().map(|p| way(*p)) { if let Some(rest) = body.strip_prefix(from) { line = format!("{to}{rest}"); break } }
        } else if points {
            for (from, to) in POINTS.iter().map(|p| way(*p)) { if let Some(rest) = body.strip_prefix(from) { line = format!("{to}{rest}"); break } }
        }
        let (from, to) = way(LEFT_OUT);
        if let Some(n) = body.strip_suffix(from).and_then(|n| n.strip_prefix('_')).filter(|n| n.bytes().all(|b| b.is_ascii_digit())) { line = format!("_{n}{to}") }
        let (start, _) = way(WRITTEN[0]);
        if body.starts_with(&start[..start.find(' ').unwrap_or(start.len())]) && body.ends_with("._") {
            for (from, to) in WRITTEN.iter().map(|p| way(*p)) { line = line.replacen(from, to, 1) }
        }
        if PAUSED.iter().map(|p| way(*p).0).any(|start| body.starts_with(start)) && body.ends_with("._") {
            for (from, to) in PAUSE_WORDS.iter().map(|p| way(*p)) { line = line.replace(from, to) }
        }
        if body.starts_with("## ") {
            head = false;
            points = body == way(LINES[3]).0;
        }
        first = false;
        out.push_str(&line);
        out.push_str(end);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "# Prising\n\n2026-12-19 · 3 min\n\nPeople: [[Anna]], [[Tomas]]\n\nTranscript: [[2026-12-19 Prising transcript]]\n\n## Notes\n\n_Written on this computer from your notes and the transcript._\n\n- Two months free\n\n## My notes\n\n- [ ] Pricing\n\n### Already done\n\n- [x] Email\n\n## Summary\n\n- We go live on 21 December. (**Anna**, 00:12)\n\n## Decisions and action items\n\n- Decision: Two months free. (**Anna**, 00:50)\n- Action: Draft the email. (**Tomas**, 01:53)\n\n## Questions\n\n- Does it keep the minimum? (**Me**, 01:11)\n\n## Transcript\n\n**Anna** (00:12): We go live.\n";

    #[test]
    fn a_note_in_norwegian_has_norwegian_headings_and_reads_back_the_same() {
        let nb = localised(NOTE, "nb");
        for line in ["Deltakere: [[Anna]], [[Tomas]]", "Transkripsjon: [[2026-12-19 Prising transcript]]", "## Notater",
                     "_Skrevet på denne datamaskinen fra notatene dine og transkripsjonen._", "## Mine notater", "### Allerede gjort",
                     "## Sammendrag", "## Beslutninger og oppgaver", "- Beslutning: Two months free. (**Anna**, 00:50)",
                     "- Oppgave: Draft the email. (**Tomas**, 01:53)", "## Spørsmål", "## Transkripsjon"] {
            assert!(nb.lines().any(|l| l == line), "{line} not in:\n{nb}");
        }
        // What the people said, and what the user typed, is left as it is.
        assert!(nb.contains("**Anna** (00:12): We go live.") && nb.contains("- [ ] Pricing") && nb.contains("- Two months free\n"));
        assert_eq!(english(&nb), (NOTE.to_string(), "nb"));
    }

    #[test]
    fn an_english_note_stays_as_it_is() {
        assert_eq!(localised(NOTE, "en"), NOTE);
        assert_eq!(localised(NOTE, "de"), NOTE, "a language without note words keeps English");
        assert_eq!(english(NOTE), (NOTE.to_string(), "en"));
    }

    #[test]
    fn who_wrote_the_notes_is_said_in_the_note_s_language() {
        for (en, nb) in [
            ("_Written by your assistant from your notes and the transcript._", "_Skrevet av assistenten din fra notatene dine og transkripsjonen._"),
            ("_Written by your own command from your notes and the transcript._", "_Skrevet av din egen kommando fra notatene dine og transkripsjonen._"),
            ("_Written by Claude (claude-opus-5-5) from your notes and the transcript._", "_Skrevet av Claude (claude-opus-5-5) fra notatene dine og transkripsjonen._"),
            ("_Written on this computer from your notes and the transcript below._", "_Skrevet på denne datamaskinen fra notatene dine og transkripsjonen nedenfor._"),
        ] {
            let note = format!("# T\n\n## Notes\n\n{en}\n");
            assert_eq!(localised(&note, "nb"), format!("# T\n\n## Notater\n\n{nb}\n"));
            assert_eq!(english(&localised(&note, "nb")).0, note);
        }
    }

    #[test]
    fn lines_left_out_are_said_in_the_note_s_language() {
        for n in ["_One line was left out: it named somebody or a figure that wasn't in the meeting._", "_3 lines were left out: they named somebody or a figure that wasn't in the meeting._"] {
            let note = format!("# T\n\n## Notes\n\n- x\n\n{n}\n");
            let nb = localised(&note, "nb");
            assert!(nb.contains("ble utelatt"), "{nb}");
            assert_eq!(english(&nb).0, note);
        }
    }

    #[test]
    fn the_transcript_file_too() {
        let t = "# Prising – transcript\n\nNotes: [[2026-12-19 Prising]]\n\n## Transcript\n\n**Anna** (00:12): Notes: none.\n";
        let nb = localised(t, "nb");
        assert_eq!(nb, "# Prising – transkripsjon\n\nNotater: [[2026-12-19 Prising]]\n\n## Transkripsjon\n\n**Anna** (00:12): Notes: none.\n");
        assert_eq!(english(&nb), (t.to_string(), "nb"));
    }

    #[test]
    fn line_ends_are_kept() {
        let crlf = NOTE.replace('\n', "\r\n");
        assert_eq!(english(&localised(&crlf, "nb")).0, crlf);
        assert!(localised(&crlf, "nb").contains("## Notater\r\n"));
    }

    #[test]
    fn a_pause_reads_in_norwegian_and_back() {
        let en = "# M\n\n2026-12-19\n\n_Paused twice: from 10:00 to 10:05, and from 10:20 to 10:21 when Elg closed._\n\n## Notes\n\nx\n";
        let no = localised(en, "nb");
        assert!(no.contains("_Satt på pause to ganger: fra 10:00 til 10:05 og fra 10:20 til 10:21 da Elg ble lukket._"), "{no}");
        assert_eq!(english(&no).0, en);
        let mark = "# M – transcript\n\nNotes: [[M]]\n\n## Transcript\n\n_Paused at 10:00 and resumed at 10:05. Nothing was heard in between._\n\n_Recording cut off at 10:20 when Elg closed, and resumed at 10:21. Nothing was heard in between._\n";
        let no = localised(mark, "nb");
        assert!(no.contains("_Satt på pause klokka 10:00 og fortsatt klokka 10:05. Ingenting ble hørt i mellomtiden._"), "{no}");
        assert!(no.contains("_Opptaket ble avbrutt klokka 10:20 da Elg ble lukket, og fortsatt klokka 10:21. Ingenting ble hørt i mellomtiden._"), "{no}");
        assert_eq!(english(&no).0, mark);
    }
}
