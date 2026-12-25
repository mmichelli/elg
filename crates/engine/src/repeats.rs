//! A Whisper that loses its way says one thing over and over until it is
//! stopped: a sentence fourteen times, where the speaker said something else
//! once.  What comes again and again is kept once.

/// The longest run of words that is looked for coming again.
const LONGEST: usize = 24;
/// A run counts as going round when it is said three times on end,
const TIMES: usize = 3;
/// and at least nine words are a repeat: people do say "nei, nei, nei".
const WORDS: usize = 9;

/// The text with whatever in it is said over and over kept once.
pub fn said_once(text: &str) -> String {
    let mut words: Vec<&str> = text.split_whitespace().collect();
    let (mut from, mut went_round) = (0, false);
    while let Some((kept, on)) = round(&words, from) {
        words.drain(kept..on);
        (from, went_round) = (kept, true);
    }
    if went_round { words.join(" ") } else { text.to_string() }
}

/// The first run of words, from `from` on, that goes round: where the copy
/// that is kept ends, and where the text goes on to something else.
fn round(words: &[&str], from: usize) -> Option<(usize, usize)> {
    let bare: Vec<String> = words.iter().map(|w| w.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()).collect();
    for start in from..words.len() {
        for run in 1..=LONGEST {
            let first = start + run;
            let again = (first..words.len()).take_while(|&i| bare[i] == bare[i - run]).count();
            if again < (run * (TIMES - 1)).max(WORDS) { continue }
            // The copy that is kept ends where a sentence does, when one ends in the run.
            let kept = (first..first + run).find(|&k| ends_a_sentence(words[k - 1])).unwrap_or(first);
            let mut on = first + again;
            // A last word the model was stopped in the middle of goes with the round.
            if on + 1 == words.len() && !bare[on].is_empty() && bare[on - run].starts_with(&bare[on]) { on += 1 }
            return Some((kept, on));
        }
    }
    None
}

fn ends_a_sentence(word: &str) -> bool { word.trim_end_matches(['"', '\'', ')', '”', '»']).ends_with(['.', '!', '?', '…']) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_said_over_and_over_is_kept_once() {
        // What the Norwegian model made of eighteen seconds of a speaker from the west coast.
        let lost = "Det var viktig för att vara riktigt för att göra kvällning i fem år. Det är en viktig för att vara riktigt för att göra kvällning i fem år. \
            Det är en viktig för att göra kvällning i fem år. Det är en viktig för att göra kvällning i fem år. Det är en viktig för att göra kvällning i fem år. \
            Det är en viktig för att göra kvällning i fem år. Det är en viktig för att göra kväll";
        assert_eq!(said_once(lost), "Det var viktig för att vara riktigt för att göra kvällning i fem år. Det är en viktig för att vara riktigt för att göra kvällning i fem år. \
            Det är en viktig för att göra kvällning i fem år.");
    }

    #[test]
    fn what_people_say_twice_or_three_times_is_left_as_they_said_it() {
        for said in ["Ja, ja, ja, det stemmer.", "Nei nei nei nei nei, ikke i dag.", "Takk for i dag. Takk for i dag. Takk for i dag.",
            "We said we would, and we said we would, and then we did not.", "Very, very, very good.", ""] {
            assert_eq!(said_once(said), said);
        }
    }

    #[test]
    fn a_word_that_goes_round_and_round_is_kept_once() {
        assert_eq!(said_once(&["Ja,"; 12].join(" ")), "Ja,");
        assert_eq!(said_once(&format!("Da begynner vi. {} Så tar vi neste punkt.", ["og så"; 8].join(" "))), "Da begynner vi. og så Så tar vi neste punkt.");
    }

    #[test]
    fn what_is_said_after_the_round_is_kept() {
        let round = ["Vi må se på tallene for januar."; 4].join(" ");
        assert_eq!(said_once(&format!("Hei alle sammen. {round} Og så var det budsjettet.")), "Hei alle sammen. Vi må se på tallene for januar. Og så var det budsjettet.");
    }

    #[test]
    fn two_rounds_in_one_turn_are_each_kept_once() {
        let (first, second) = (["Det er helt riktig som du sier."; 3].join(" "), ["Vi kommer tilbake til det senere."; 3].join(" "));
        assert_eq!(said_once(&format!("{first} Men {second}")), "Det er helt riktig som du sier. Men Vi kommer tilbake til det senere.");
    }

    #[test]
    fn the_longest_turn_a_model_can_write_is_looked_through_at_once() {
        // 224 tokens is the most a Whisper writes; no two neighbours alike, so every place is tried.
        let long = (0..230).map(|n| format!("ord{n}")).collect::<Vec<_>>().join(" ");
        let started = std::time::Instant::now();
        assert_eq!(said_once(&long), long);
        assert!(started.elapsed() < std::time::Duration::from_millis(50), "{:?}", started.elapsed());
    }
}
