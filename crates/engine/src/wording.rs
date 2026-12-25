//! What the words of a turn say about its language.
//!
//! The main speech model writes down what it hears in the language it hears:
//! English as English, and Norwegian, which it does not know, as Swedish or
//! Danish.  So what it wrote tells whether a turn was Norwegian, and tells
//! it better than the sound does: the detector that listens to the sound
//! (`langid`) hears the accent, and takes English with a Scottish accent for
//! Welsh, or with a Dutch one for Dutch (docs/research/speech.md).
//!
//! The Norwegian model's text tells nothing: given English, it writes a
//! Norwegian translation.

/// The language a turn's words are in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reads { Scandinavian, English }

/// What `text`, as the main model wrote it, reads as.  Nothing when the turn
/// is too short to tell, or its words are of neither kind.
///
/// `only_english` says that the meeting is in Norwegian and English and in
/// nothing else, so that less is enough.  One word that only Scandinavian has
/// tells, in a turn of two: in 1,367 turns of English the main model never
/// wrote one.  One English word does where none is Scandinavian: so it was in
/// 7 of 301 Norwegian turns.  And the everyday words Scandinavian shares with
/// German or Dutch ("der", "en", "du") count too, two of them.
pub fn reads(text: &str, only_english: bool) -> Option<Reads> {
    let lower = text.to_lowercase().replace('’', "'");
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphabetic() && c != '\'').map(|w| w.trim_matches('\'')).filter(|w| !w.is_empty()).collect();
    // Different words are counted: a word said five times is still one.
    let different = |list: &[&str]| { let mut hits: Vec<&str> = words.iter().copied().filter(|w| list.contains(w)).collect(); hits.sort_unstable(); hits.dedup(); hits.len() };
    let (english, own) = (different(ENGLISH), different(SCANDINAVIAN));
    let scandinavian = own + if only_english { different(SHARED) } else { 0 };
    let mostly_scandinavian = scandinavian >= 2 * english;
    if only_english && words.len() >= 2 && own >= 1 && mostly_scandinavian { return Some(Reads::Scandinavian) }
    if words.len() < WORDS { return None }
    let enough = if only_english { 2 } else { 3 };
    if scandinavian >= enough && mostly_scandinavian { Some(Reads::Scandinavian) }
    else if english >= 3 && english >= 2 * scandinavian || only_english && english >= 1 && scandinavian == 0 { Some(Reads::English) }
    else { None }
}

/// A turn of fewer words says nothing: the main model writes "Yeah." for a
/// Norwegian "Ja", and English words for a short Norwegian phrase it cannot place.
const WORDS: usize = 6;

/// Everyday words of Norwegian, Swedish and Danish that are not also
/// everyday words of English, German, Dutch, French, Spanish, Italian or
/// Portuguese.
const SCANDINAVIAN: &[&str] = &["og", "och", "det", "är", "jeg", "jag", "ikke", "inte", "ikkje", "att", "på", "som", "har", "til",
    "med", "av", "skal", "ska", "vil", "så", "også", "också", "eller", "når", "när", "från", "hvis", "hva", "hvad", "vad", "ett",
    "hon", "seg", "sig", "noe", "noen", "nogen", "noget", "något", "någon", "veldig", "litt", "lidt", "nå", "där", "hvor",
    "hvordan", "hvorfor", "varför", "fordi", "eftersom", "nei", "nej", "mye", "meget", "mycket", "være", "vara", "vært", "varit",
    "været", "blir", "ble", "blev", "bli", "få", "får", "går", "gjør", "gør", "gör", "tror", "synes", "tycker", "må", "måste",
    "hadde", "hade", "havde", "enn", "än", "etter", "efter", "mellom", "mellan", "mellem", "uten", "utan", "uden", "ved", "hos",
    "denne", "denna", "oss", "mitt", "ditt", "vår", "vårt", "våre", "vores", "deres", "deras", "hennes", "hendes", "vel", "väl",
    "altså", "alltså", "liksom", "ligesom", "kanskje", "kanske", "måske", "sånn", "sådan", "slik", "selv", "själv", "egentlig",
    "egentligen", "faktisk", "faktiskt", "bara", "här", "kommer", "finns", "ju", "kva", "kor", "korleis", "berre", "nokon",
    "noko", "mykje", "frå"];

/// Everyday Scandinavian words that German, Dutch or a Romance language has too, and English has not.
const SHARED: &[&str] = &["af", "alle", "da", "de", "dem", "den", "der", "dessa", "detta", "dette", "disse", "du", "ei", "en",
    "er", "et", "fra", "han", "hans", "hun", "ja", "jo", "kan", "mange", "mer", "mot", "nog", "nu", "om", "var", "vi"];

/// Everyday English words that are not Scandinavian words too ("for", "to", "i", "at" and "men" are).
const ENGLISH: &[&str] = &["the", "and", "of", "is", "that", "it", "you", "was", "are", "this", "have", "with", "they", "be", "we",
    "what", "not", "but", "there", "can", "your", "which", "would", "their", "will", "about", "if", "do", "how", "when", "them",
    "these", "some", "could", "than", "then", "its", "also", "think", "know", "because", "yeah", "yes", "right", "just", "like",
    "well", "really", "going", "want", "need", "here", "where", "why", "who", "should", "does", "did", "has", "had", "been",
    "from", "or", "an", "as", "by", "he", "she", "his", "my", "one", "on", "up", "out", "get", "got", "see", "say", "said",
    "make", "more", "very", "much", "something", "anything", "things", "thing", "way", "people", "other", "into", "our", "were",
    "being", "those", "only", "any", "though", "actually", "probably", "maybe", "let's", "that's", "it's", "don't", "i'm",
    "we're", "you're", "they're", "there's", "what's", "can't", "didn't", "doesn't", "isn't", "i'll", "we'll", "i've", "we've",
    "gonna", "kind", "sort", "mean"];

/// The languages written in other letters than the Latin ones.
const OTHER_LETTERS: &[&str] = &["am", "ar", "as", "ba", "be", "bg", "bn", "bo", "dv", "el", "fa", "gu", "he", "hi", "hy", "iw", "ja", "ka", "kk",
    "km", "kn", "ko", "lo", "mk", "ml", "mn", "mr", "my", "ne", "pa", "ps", "ru", "sa", "sd", "si", "sr", "ta", "te", "tg", "th", "tt", "ug", "uk",
    "ur", "yi", "yue", "zh"];

/// Whether `words` are, for the most part, in the alphabet `lang` is written in.  A few words,
/// or a cough, a model now and then takes for another language altogether: a line of Cyrillic
/// in an English meeting.  An unknown language fits anything.
pub fn in_its_alphabet(lang: &str, words: &str) -> bool {
    let latin = |c: &char| matches!(c, '\0'..='\u{02FF}' | '\u{1E00}'..='\u{1EFF}');
    let letters = words.chars().filter(|c| c.is_alphabetic());
    lang.is_empty() || OTHER_LETTERS.contains(&lang) || letters.clone().filter(latin).count() * 2 >= letters.count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use Reads::*;

    #[test]
    fn words_in_another_alphabet_than_a_languages_own_are_told() {
        assert!(in_its_alphabet("en", "Ask not what your country can do for you."));
        assert!(in_its_alphabet("no", "Blåbærsyltetøy på brødskiva."));
        assert!(!in_its_alphabet("en", "Венелис."));
        assert!(in_its_alphabet("uk", "Доброго ранку."));
        assert!(in_its_alphabet("", "Венелис."));
    }

    // The lines are what the main model wrote for open recordings of Norwegian
    // (NB Samtale) and English (AMI) conversation.

    #[test]
    fn norwegian_speech_reads_as_scandinavian() {
        for only_english in [false, true] {
            assert_eq!(reads("Det kan nog vara med att det är nödvändigtvis en riktig värdering, men det handlar om att patientens sin rättighet blir gott.", only_english), Some(Scandinavian));
            assert_eq!(reads("I Sverige så blir det infört böte för mycket hicker vill vaccinera sig.", only_english), Some(Scandinavian));
        }
    }

    #[test]
    fn english_speech_reads_as_english() {
        for only_english in [false, true] {
            assert_eq!(reads("And so I think it's hard to design a remote control for multiple devices.", only_english), Some(English));
            assert_eq!(reads("What are you clicking on? You say a blank or?", only_english), Some(English));
        }
    }

    #[test]
    fn a_few_words_say_nothing() {
        // The main model writes "Yeah." for a Norwegian "Ja" as readily as for an English one.
        for text in ["Yeah.", "Yeah, I'm not even too.", "That's it.", "And maybe a snack", "Ja, OK.", "Och.", "Okay.", ""] {
            assert_eq!(reads(text, true), None, "{text}");
            assert_eq!(reads(text, false), None, "{text}");
        }
    }

    #[test]
    fn between_norwegian_and_english_one_word_that_only_scandinavian_has_tells() {
        for text in ["Och viss stråningar.", "Det låg alltid gå.", "Jag har lite avstånd.", "Nej, jag tror"] {
            assert_eq!(reads(text, true), Some(Scandinavian), "{text}");
            assert_eq!(reads(text, false), None, "too little among more languages: {text}");
        }
        assert_eq!(reads("You broke it, you fix it, så ni tar på Norsk.", true), None, "words of both kinds");
    }

    #[test]
    fn between_norwegian_and_english_one_english_word_tells_where_none_is_scandinavian() {
        for text in ["And maybe a snack for her brother Bob.", "Our selling price goal is twenty five euro.", "Six spoons of fresh snow peas, five thick slabs of blue cheese,"] {
            assert_eq!(reads(text, true), Some(English), "{text}");
            assert_eq!(reads(text, false), None, "too little among more languages: {text}");
        }
        assert_eq!(reads("I höstegrad gjorde senast offentlig i luften Luften Declaration.", true), None, "words of neither kind");
    }

    #[test]
    fn words_of_neither_kind_say_nothing() {
        for text in ["Find the transcripts for a certain meeting.", "Um users operating remote controls, rechargeable.", "Куму спешморалцеми опредза на те, а яких."] {
            assert_eq!(reads(text, false), None, "{text}");
        }
    }

    #[test]
    fn with_english_the_only_other_language_everyday_words_count() {
        let text = "Och så kan du komma in i samfund igen.";
        assert_eq!(reads(text, true), Some(Scandinavian));
        let text = "Skulnusdom mest risk, du kan göra.";
        assert_eq!(reads(text, true), Some(Scandinavian));
        assert_eq!(reads(text, false), None);
    }

    #[test]
    fn german_is_not_taken_for_norwegian() {
        // "der", "den", "er", "da" and "du" are everyday words of both.
        assert_eq!(reads("Er hat den Mann da gesehen, der mit dir gesprochen hat.", false), None);
        assert_eq!(reads("Das ist der Fremd, aber das ist der hier.", false), None);
        assert_eq!(reads("Das ist der Fremd, aber das ist der hier.", true), None);
    }

    #[test]
    fn two_shared_words_are_not_enough_among_other_languages() {
        // Slovak: "som" and "ju" are words of its own.
        assert_eq!(reads("Ja som ju videl včera v meste a bolo to dobré.", false), None);
    }

    #[test]
    fn a_shortened_word_is_one_word_however_its_apostrophe_is_typed() {
        assert_eq!(reads("I’m sure we’re late, they’re gone, didn’t call.", false), Some(English));
        assert_eq!(reads("'I'm sure we're late, they're gone, didn't call.'", false), Some(English));
    }

    #[test]
    fn a_word_said_many_times_counts_once() {
        assert_eq!(reads("The the the the the the the.", false), None);
        // "Er" is a word in Norwegian, and in English somebody looking for one.
        assert_eq!(reads("Er, er, er, er, er, er, er.", true), None);
    }

    #[test]
    fn english_with_a_norwegian_name_in_it_is_english() {
        assert_eq!(reads("So we will meet in Bergen on Monday and then go to Ålesund.", true), Some(English));
    }
}
