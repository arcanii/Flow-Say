//! Kokoro's vocabularies, and the runs of ids the model is given. A
//! vocabulary (each phoneme, stress and length mark, mark of punctuation
//! and the space a model was trained on, and its id) is carried from the
//! model's own `config.json` (Apache-2.0, `third_party/kokoro/`): v1.0's,
//! the one kokoro-onnx carries too, and v1.1-zh's for flow-say-zh, which
//! shares v1.0's ids and adds bopomofo and misaki's symbols for Mandarin. A
//! character not in it is dropped, as kokoro-onnx drops it. The model's
//! context is 512, and each run is put between two 0s, so a run holds at
//! most 510 ids: as many whole sentences as fit, a sentence cut at its
//! clauses only when it doesn't fit alone, and a clause at its words only
//! when that doesn't.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::text::Ending;

/// The most ids a run may hold.
pub const MOST: usize = 510;

const CONFIG: &str = include_str!("../../third_party/kokoro/config.json");
const CONFIG_V11_ZH: &str = include_str!("../../third_party/kokoro/config-v1.1-zh.json");

/// A model's vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Vocabulary {
    /// Kokoro-82M v1.0's, 114 symbols.
    #[default]
    V10,
    /// Kokoro-82M v1.1-zh's, 171: without v1.0's Mandarin (its tone arrows,
    /// `ɚ`, `ɤ`, `ɥ`, `ɻ` and `ꭧ`), with v1.1's.
    V11Zh,
}

impl Vocabulary {
    /// The vocabulary a pack names (`pack.json`'s `vocabulary`).
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "v1.0" => Some(Self::V10),
            "v1.1-zh" => Some(Self::V11Zh),
            _ => None,
        }
    }

    fn table(self) -> &'static HashMap<char, i64> {
        static V10: OnceLock<HashMap<char, i64>> = OnceLock::new();
        static V11_ZH: OnceLock<HashMap<char, i64>> = OnceLock::new();
        match self {
            Self::V10 => V10.get_or_init(|| read(CONFIG)),
            Self::V11Zh => V11_ZH.get_or_init(|| read(CONFIG_V11_ZH)),
        }
    }

    /// The ids of `phonemes`, those not in the vocabulary dropped. v1.1-zh
    /// has no `ɚ`, which espeak-ng's American English writes, so there
    /// it's `əɹ`, as misaki writes it.
    pub fn ids(self, phonemes: &str) -> Vec<i64> {
        let table = self.table();
        let mut ids = Vec::with_capacity(phonemes.len());
        for c in phonemes.chars() {
            if c == 'ɚ' && self == Self::V11Zh {
                ids.extend(['ə', 'ɹ'].iter().filter_map(|c| table.get(c)));
                continue;
            }
            ids.extend(table.get(&c));
        }
        ids
    }
}

/// A `config.json`'s `vocab`.
fn read(config: &str) -> HashMap<char, i64> {
    let config: serde_json::Value = serde_json::from_str(config).expect("Kokoro's config.json, carried, is JSON");
    let vocab = config["vocab"].as_object().expect("Kokoro's config.json has a vocab");
    vocab.iter().filter_map(|(phoneme, id)| Some((single(phoneme)?, id.as_i64()?))).collect()
}

/// The one character `text` is.
fn single(text: &str) -> Option<char> {
    let mut chars = text.chars();
    chars.next().filter(|_| chars.next().is_none())
}

/// The ids of `phonemes` in v1.0's vocabulary, those not in it dropped.
pub fn ids(phonemes: &str) -> Vec<i64> {
    Vocabulary::V10.ids(phonemes)
}

/// A piece's phonemes with its marks put back after them, and how it ends.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub phonemes: String,
    pub ends: Ending,
}

/// What the model is given at once: at most [`MOST`] ids, and how the text
/// ended where the run was cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub ids: Vec<i64>,
    pub ends: Ending,
}

/// `said` in runs of at most [`MOST`] ids, cut at a sentence where that
/// will do, at a clause where it must, then at a word, and inside a word
/// only for one longer than a run.
pub fn runs(vocabulary: Vocabulary, said: &[Said]) -> Vec<Run> {
    packed(vocabulary, units(vocabulary, said), |_| MOST)
}

/// The fewest ids a run's next is let grow from: a short sentence's run
/// is followed by one of up to three times this.
const SHORTEST: usize = 32;

/// `said` in runs for speaking as they're made: the first is the first
/// sentence alone (its first clause where it's too long for a run), so
/// speaking starts once that much is made, and each after it holds at
/// most three times the ids of the one before (of `SHORTEST` at least),
/// up to [`MOST`]. So each is made while the one before it plays wherever
/// the model speaks three times faster than it's heard (on the Mac, about
/// seven), and a long text doesn't stop after its first sentence while a
/// full run is made.
pub fn growing(vocabulary: Vocabulary, said: &[Said]) -> Vec<Run> {
    packed(vocabulary, units(vocabulary, said), |before| before.map_or(0, |run| (run.ids.len().max(SHORTEST) * 3).min(MOST)))
}

/// [`growing`], but where the first sentence has clauses, its first clause
/// is the first run alone, as speech-dispatcher's module speaks: a screen
/// reader's line (`Orca screen reader, Flow terminal window`) is heard
/// sooner, at the cost of the first clause's being said on its own.
pub fn clause_first(vocabulary: Vocabulary, said: &[Said]) -> Vec<Run> {
    let (head, rest) = match said.split_first() {
        Some((first, rest)) if first.ends == Ending::Clause && !rest.is_empty() => (std::slice::from_ref(first), rest),
        _ => (&said[..0], said),
    };
    let mut all = units(vocabulary, head);
    all.extend(units(vocabulary, rest));
    packed(vocabulary, all, |before| before.map_or(0, |run| (run.ids.len().max(SHORTEST) * 3).min(MOST)))
}

/// `said`'s sentences as the units runs are packed from.
fn units(vocabulary: Vocabulary, said: &[Said]) -> Vec<Run> {
    let mut units: Vec<Run> = Vec::new();
    let mut sentence: Vec<&Said> = Vec::new();
    for piece in said {
        sentence.push(piece);
        if piece.ends == Ending::Sentence {
            units_of(vocabulary, &sentence, &mut units);
            sentence.clear();
        }
    }
    units_of(vocabulary, &sentence, &mut units);
    units
}

/// `units` packed in order into runs, each holding as many whole units as
/// fit in `most(the run before it)` ids, and at least one.
fn packed(vocabulary: Vocabulary, units: Vec<Run>, most: impl Fn(Option<&Run>) -> usize) -> Vec<Run> {
    let space = vocabulary.ids(" ");
    let mut runs: Vec<Run> = Vec::new();
    for unit in units.into_iter().filter(|unit| !unit.ids.is_empty()) {
        let most = most(runs.len().checked_sub(2).map(|before| &runs[before]));
        match runs.last_mut() {
            Some(run) if run.ids.len() + space.len() + unit.ids.len() <= most => {
                run.ids.extend_from_slice(&space);
                run.ids.extend(unit.ids);
                run.ends = unit.ends;
            }
            _ => runs.push(unit),
        }
    }
    runs
}

/// A sentence's pieces as the units runs are packed from: the whole
/// sentence where it fits in a run, else its clauses, else their words.
fn units_of(vocabulary: Vocabulary, sentence: &[&Said], units: &mut Vec<Run>) {
    let Some(last) = sentence.last() else { return };
    let whole = vocabulary.ids(&sentence.iter().map(|piece| piece.phonemes.as_str()).collect::<Vec<_>>().join(" "));
    if whole.len() <= MOST {
        units.push(Run { ids: whole, ends: last.ends });
        return;
    }
    for piece in sentence {
        let clause = vocabulary.ids(&piece.phonemes);
        if clause.len() <= MOST {
            units.push(Run { ids: clause, ends: piece.ends });
            continue;
        }
        let words: Vec<&str> = piece.phonemes.split(' ').filter(|word| !word.is_empty()).collect();
        for (i, word) in words.iter().enumerate() {
            let ends = if i + 1 == words.len() { piece.ends } else { Ending::Word };
            let word = vocabulary.ids(word);
            let chunks: Vec<&[i64]> = word.chunks(MOST).collect();
            for (j, chunk) in chunks.iter().enumerate() {
                units.push(Run { ids: chunk.to_vec(), ends: if j + 1 == chunks.len() { ends } else { Ending::Word } });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(phonemes: &str, ends: Ending) -> Said {
        Said { phonemes: phonemes.to_string(), ends }
    }

    #[test]
    fn the_vocabulary_is_kokoros_own() {
        assert_eq!(Vocabulary::V10.table().len(), 114);
        // Kokoro-82M's config.json, as kokoro-onnx carries it too.
        assert_eq!(ids(";:,.!?—… "), [1, 2, 3, 4, 5, 6, 9, 10, 16]);
        assert_eq!(ids("həlˈoʊ"), [50, 83, 54, 156, 57, 135]);
        assert_eq!(*Vocabulary::V10.table().values().max().unwrap(), 177);
    }

    #[test]
    fn v11_zhs_vocabulary_shares_v10s_ids_and_writes_er_colored_schwa_as_two() {
        let (v10, v11) = (Vocabulary::V10.table(), Vocabulary::V11Zh.table());
        assert_eq!(v11.len(), 171);
        assert!(v10.iter().filter(|(c, _)| v11.contains_key(c)).all(|(c, id)| v11[c] == *id));
        let only_v10: String = { let mut only: Vec<char> = v10.keys().filter(|c| !v11.contains_key(c)).copied().collect(); only.sort(); only.into_iter().collect() };
        assert_eq!(only_v10, "ɚɤɥɻ→↓↗↘ꭧ");
        assert_eq!(Vocabulary::V11Zh.ids("ㄋㄧ2ㄏㄠ3/我3").len(), 9, "bopomofo, misaki's characters, tones and / are all v1.1's");
        assert_eq!(Vocabulary::V11Zh.ids("wˈɜːkɚ"), Vocabulary::V11Zh.ids("wˈɜːkəɹ"));
        assert!(Vocabulary::V10.ids("ㄋㄧ我").is_empty(), "v1.0 has none of v1.1's symbols");
        assert_eq!(Vocabulary::named("v1.1-zh"), Some(Vocabulary::V11Zh));
        assert_eq!(Vocabulary::named("v2"), None);
    }

    #[test]
    fn what_isnt_in_the_vocabulary_is_dropped() {
        assert_eq!(ids("h\u{2028}ə(fr)g7l"), ids("hə(fr)l"));
        assert!(ids("\n\t#").is_empty());
    }

    #[test]
    fn whole_sentences_go_together_in_a_run_while_they_fit() {
        let runs = runs(Vocabulary::V10, &[said("a,", Ending::Clause), said("b.", Ending::Sentence), said("c!", Ending::Sentence)]);
        assert_eq!(runs, [Run { ids: ids("a, b. c!"), ends: Ending::Sentence }]);
    }

    #[test]
    fn speaking_starts_with_the_first_sentence_alone_and_each_run_after_grows_at_most_threefold() {
        // Sentences of that many ids each, their stops among them.
        let sentence = |length: usize| said(&format!("{}.", "a".repeat(length - 1)), Ending::Sentence);
        let pieces: Vec<Said> = [10, 20, 20, 20, 30, 100, 100, 100, 100, 100, 100].into_iter().map(sentence).collect();
        let cut = growing(Vocabulary::V10, &pieces);
        assert_eq!(cut.iter().map(|run| run.ids.len()).collect::<Vec<_>>(), [10, 93, 201, 403]);
        // Every id kept, and a space between sentences that share a run.
        assert_eq!(cut.iter().map(|run| run.ids.len()).sum::<usize>(), 700 + pieces.len() - cut.len());
        // A first sentence too long for a run starts with its first clause.
        let clause = "a".repeat(300);
        let cut = growing(Vocabulary::V10, &[said(&format!("{clause},"), Ending::Clause), said(&format!("{clause}."), Ending::Sentence), said("b.", Ending::Sentence)]);
        assert_eq!(cut.iter().map(|run| run.ids.len()).collect::<Vec<_>>(), [301, 304]);
    }

    #[test]
    fn for_a_screen_reader_a_first_sentences_first_clause_is_spoken_alone() {
        let menu = [said("fˈaɪl,", Ending::Clause), said("mˈɛnjuː.", Ending::Sentence), said("ðˈɛn.", Ending::Sentence)];
        let runs = clause_first(Vocabulary::V10, &menu);
        assert_eq!(runs.iter().map(|run| run.ends).collect::<Vec<_>>(), [Ending::Clause, Ending::Sentence]);
        assert_eq!(runs[0].ids, ids("fˈaɪl,"));
        assert_eq!(runs[1].ids, ids("mˈɛnjuː. ðˈɛn."));
        // A first sentence of one clause is spoken as growing speaks it.
        let one = [said("həlˈoʊ.", Ending::Sentence), said("ðˈɛn,", Ending::Clause), said("nˈaʊ.", Ending::Sentence)];
        assert_eq!(clause_first(Vocabulary::V10, &one), growing(Vocabulary::V10, &one));
        assert!(clause_first(Vocabulary::V10, &[]).is_empty());
    }

    #[test]
    fn a_run_is_cut_at_a_sentence_where_that_will_do() {
        let long = "a".repeat(300);
        let runs = runs(Vocabulary::V10, &[said(&format!("{long}."), Ending::Sentence), said("b,", Ending::Clause), said(&format!("{long}."), Ending::Sentence)]);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].ids.len(), 301);
        assert_eq!(runs[1].ids, ids(&format!("b, {long}.")));
        assert!(runs.iter().all(|run| run.ends == Ending::Sentence));
    }

    #[test]
    fn a_sentence_too_long_for_a_run_is_cut_at_its_clauses() {
        let clause = "a".repeat(200);
        let pieces: Vec<Said> = (0..4).map(|i| said(&format!("{clause},"), if i == 3 { Ending::Sentence } else { Ending::Clause })).collect();
        let runs = runs(Vocabulary::V10, &pieces);
        assert_eq!(runs.iter().map(|run| run.ids.len()).collect::<Vec<_>>(), [403, 403]);
        assert_eq!(runs.iter().map(|run| run.ends).collect::<Vec<_>>(), [Ending::Clause, Ending::Sentence]);
    }

    #[test]
    fn a_clause_too_long_for_a_run_is_cut_at_its_words_and_a_word_inside_itself() {
        let words = vec!["a".repeat(100); 8].join(" ");
        let cut = runs(Vocabulary::V10, &[said(&format!("{words}."), Ending::Sentence)]);
        assert!(cut.iter().all(|run| run.ids.len() <= MOST));
        // Everything but the space where the run was cut.
        assert_eq!(cut.iter().map(|run| run.ids.len()).collect::<Vec<_>>(), [504, 303]);
        assert_eq!(cut.iter().map(|run| run.ends).collect::<Vec<_>>(), [Ending::Word, Ending::Sentence]);

        let cut = runs(Vocabulary::V10, &[said(&"b".repeat(1200), Ending::Sentence)]);
        assert_eq!(cut.iter().map(|run| run.ids.len()).collect::<Vec<_>>(), [510, 510, 180]);
        assert_eq!(cut.last().unwrap().ends, Ending::Sentence);
    }

    #[test]
    fn pieces_with_nothing_the_model_knows_make_no_run() {
        assert!(runs(Vocabulary::V10, &[said("\n", Ending::Sentence), said("", Ending::Sentence)]).is_empty());
    }
}
