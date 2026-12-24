//! The word list the models read text with: 250,000 pieces of words, each
//! with a score.  Text is cut into the pieces that score best together, as
//! the `tokenizers` library does it.  The library keeps the list as a tree
//! that takes 290 MB for the whole meeting; here it is one sorted list of
//! under 10, and the cuts are the same.
use serde::{Deserialize, Deserializer};
use std::{collections::HashMap, ops::Range, path::{Path, PathBuf}};
use tokenizers::{models::unigram::UnigramTrainer, DecoderWrapper, Model, NormalizerWrapper, PostProcessorWrapper, PreTokenizerWrapper, Result, Token, TokenizerImpl};

/// The library's steps before and after the cutting, with this list in the middle.
pub type Reader = TokenizerImpl<Pieces, NormalizerWrapper, PreTokenizerWrapper, PostProcessorWrapper, DecoderWrapper>;

/// How much worse than the worst piece it is to pass over a letter that is in no piece.
const UNKNOWN: f64 = 10.0;

pub struct Pieces {
    /// Every piece, in the order of its bytes, one after the other; `ends` says where each stops.
    text: String,
    ends: Vec<u32>,
    /// The number the models know each piece by, and its score.
    ids: Vec<u32>,
    scores: Vec<f64>,
    unknown: u32,
    worst: f64,
}

impl Pieces {
    fn new(list: Vec<(String, f64)>, unknown: u32) -> Pieces {
        let worst = list.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        let mut order: Vec<u32> = (0..list.len() as u32).collect();
        // Of a piece that is listed twice the last one counts.
        order.sort_by(|&a, &b| list[a as usize].0.cmp(&list[b as usize].0).then(b.cmp(&a)));
        order.dedup_by(|later, first| list[*later as usize].0 == list[*first as usize].0);
        let mut pieces = Pieces { text: String::with_capacity(list.iter().map(|p| p.0.len()).sum()), ends: Vec::with_capacity(order.len()), ids: vec![], scores: Vec::with_capacity(order.len()), unknown, worst };
        for &id in &order {
            let (piece, score) = &list[id as usize];
            pieces.text.push_str(piece);
            pieces.ends.push(pieces.text.len() as u32);
            pieces.scores.push(*score);
        }
        pieces.ids = order;
        pieces
    }

    fn piece(&self, at: usize) -> &str {
        let start = if at == 0 { 0 } else { self.ends[at - 1] as usize };
        &self.text[start..self.ends[at] as usize]
    }

    /// The pieces `text` begins with, the shortest first: how long each is, and its place in the list.
    fn beginning(&self, text: &str) -> impl Iterator<Item = (usize, usize)> + '_ {
        let bytes = text.as_bytes().to_vec();
        // The pieces that begin with the bytes looked at so far stand together.
        let mut same: Range<usize> = 0..self.ends.len();
        (1..=bytes.len()).map_while(move |long| {
            let (byte, place) = (bytes[long - 1], long - 1);
            let first = |after: bool| move |at: usize| self.piece(at).as_bytes().get(place).is_some_and(|&b| b > byte || (!after && b == byte));
            same = split(same.clone(), first(false))..split(same.clone(), first(true));
            if same.is_empty() { return None }
            Some((self.piece(same.start).len() == long).then_some((long, same.start)))
        }).flatten()
    }

    /// Cut `text` into the pieces that score best together: the bytes and the number of each.
    fn cut(&self, text: &str) -> Vec<(Range<usize>, u32)> {
        /// The best way to come to a place in the text: the score so far, where its last piece began, and which that was.
        #[derive(Clone, Copy)]
        struct Way { score: f64, from: usize, id: u32 }
        let mut ways: Vec<Option<Way>> = vec![None; text.len() + 1];
        for (at, letter) in text.char_indices() {
            let so_far = ways[at].map_or(0.0, |w| w.score);
            let mut come = |to: usize, score: f64, id: u32| if ways[to].is_none_or(|w| score > w.score) { ways[to] = Some(Way { score, from: at, id }) };
            let mut known = false;
            for (long, piece) in self.beginning(&text[at..]) {
                come(at + long, self.scores[piece] + so_far, self.ids[piece]);
                known |= long == letter.len_utf8();
            }
            if !known { come(at + letter.len_utf8(), self.worst - UNKNOWN + so_far, self.unknown) }
        }
        let mut cuts: Vec<(Range<usize>, u32)> = vec![];
        let mut end = text.len();
        while let Some(way) = ways[end].filter(|_| end > 0) {
            match cuts.last_mut() {
                // Unknown letters in a row are one unknown piece.
                Some((after, id)) if way.id == self.unknown && *id == self.unknown => after.start = way.from,
                _ => cuts.push((way.from..end, way.id)),
            }
            end = way.from;
        }
        cuts.reverse();
        cuts
    }
}

/// The first place in `range` where `past` is so; it stays so from there on.
fn split(range: Range<usize>, past: impl Fn(usize) -> bool) -> usize {
    let (mut low, mut high) = (range.start, range.end);
    while low < high {
        let middle = low + (high - low) / 2;
        if past(middle) { high = middle } else { low = middle + 1 }
    }
    low
}

impl<'de> Deserialize<'de> for Pieces {
    fn deserialize<D: Deserializer<'de>>(from: D) -> std::result::Result<Pieces, D::Error> {
        #[derive(Deserialize)]
        struct List { unk_id: u32, vocab: Vec<(String, f64)> }
        let list = List::deserialize(from)?;
        if list.unk_id as usize >= list.vocab.len() { return Err(serde::de::Error::custom("the word list has no piece for what is unknown")) }
        Ok(Pieces::new(list.vocab, list.unk_id))
    }
}

impl Model for Pieces {
    type Trainer = UnigramTrainer;
    fn tokenize(&self, text: &str) -> Result<Vec<Token>> {
        Ok(self.cut(text).into_iter().map(|(at, id)| Token::new(id, text[at.clone()].to_string(), (at.start, at.end))).collect())
    }
    fn token_to_id(&self, piece: &str) -> Option<u32> {
        let at = split(0..self.ends.len(), |at| self.piece(at) >= piece);
        (at < self.ends.len() && self.piece(at) == piece).then(|| self.ids[at])
    }
    fn id_to_token(&self, id: u32) -> Option<String> { self.ids.iter().position(|&i| i == id).map(|at| self.piece(at).to_string()) }
    fn get_vocab(&self) -> HashMap<String, u32> { (0..self.ends.len()).map(|at| (self.piece(at).to_string(), self.ids[at])).collect() }
    fn get_vocab_size(&self) -> usize { self.ends.len() }
    fn save(&self, _: &Path, _: Option<&str>) -> Result<Vec<PathBuf>> { Err("the word list is only read".into()) }
    fn get_trainer(&self) -> UnigramTrainer { UnigramTrainer::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokenizers::{models::unigram::Unigram, Tokenizer};

    fn list() -> Vec<(String, f64)> {
        [("<unk>", 0.0), ("a", -2.0), ("b", -2.5), ("ab", -3.0), ("abc", -7.0), ("bc", -3.1), ("c", -4.0), ("æ", -3.0), ("bæ", -3.5), ("▁", -1.0), ("▁a", -2.2), ("ab", -2.9), ("caba", -5.0)]
            .into_iter().map(|(p, s)| (p.to_string(), s)).collect()
    }

    #[test]
    fn text_is_cut_as_the_library_cuts_it() {
        let (own, library) = (Pieces::new(list(), 0), Unigram::from(list(), Some(0), false).unwrap());
        // Every text of up to six of these letters; x and 語 are in no piece.
        let letters = ['a', 'b', 'c', 'æ', '▁', 'x', '語'];
        let mut texts = vec![String::new()];
        for _ in 0..5 { texts = texts.iter().flat_map(|t| letters.iter().map(move |l| format!("{t}{l}"))).chain(texts.iter().cloned()).collect(); texts.sort(); texts.dedup(); }
        for text in &texts { assert_eq!(own.tokenize(text).unwrap(), library.tokenize(text).unwrap(), "{text}") }
    }

    #[test]
    fn a_piece_is_found_by_its_letters_and_by_its_number() {
        let own = Pieces::new(list(), 0);
        assert_eq!((own.token_to_id("ab"), own.token_to_id("ba"), own.token_to_id("zz")), (Some(11), None, None));
        assert_eq!(own.id_to_token(7).as_deref(), Some("æ"));
    }

    /// With the real list (ELG_CHECKER_MODELS=dir), and as text the file ELG_CHECKER_TEXT, a line at a time.
    #[test]
    fn the_real_list_reads_text_as_the_library_reads_it() {
        let Some(dir) = std::env::var_os("ELG_CHECKER_MODELS").map(PathBuf::from) else { return };
        let (own, library) = (Reader::from_file(dir.join("tokenizer.json")).unwrap(), Tokenizer::from_file(dir.join("tokenizer.json")).unwrap());
        let more = std::env::var_os("ELG_CHECKER_TEXT").map(|f| std::fs::read_to_string(f).unwrap()).unwrap_or_default();
        let some = ["Hei alle sammen, hører dere meg?", "The annual discount is 15 %, isn't it?", "", "  two  spaces\tand a tab ", "語 日本語 emoji 🫎 and <s> a mark </s>", "ＦＵＬＬ ｗｉｄｔｈ ﬁne", "xqzjw\u{0}\u{200b}\u{1F9FF}\u{E000}\u{E001}"];
        for text in some.into_iter().chain(more.lines()) {
            let (a, b) = (own.encode(text, true).unwrap(), library.encode(text, true).unwrap());
            assert_eq!((a.get_ids(), a.get_offsets()), (b.get_ids(), b.get_offsets()), "{text}");
        }
    }
}
