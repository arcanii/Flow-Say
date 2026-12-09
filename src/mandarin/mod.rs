//! Mandarin's phonemes, Flow-Say's own (the design's "Mandarin"): what
//! Kokoro's `z` voices were trained on, misaki's `legacy_call`, read for
//! what it does and written here from scratch. Each piece of the text has
//! its numbers read in Chinese characters ([`numbers`]) and its marks made
//! Kokoro's, is split into runs of Han characters and of anything else, has
//! its Han runs cut into words by jieba, read in pinyin as pypinyin reads
//! them ([`pinyin`]) and said in Kokoro's symbols ([`ipa`]), and its words
//! in Latin letters said by espeak-ng's American English, all of a `say`'s
//! in one run of it.

pub mod ipa;
pub mod numbers;
pub mod pinyin;
pub mod posseg;
pub mod sandhi;
pub mod v11;

use jieba_rs::Jieba;

use crate::phonemes::Espeak;
use pinyin::Pinyin;

/// What Mandarin is read with: jieba's dictionary, pypinyin's, and
/// espeak-ng for the words in Latin letters.
pub struct Mandarin {
    jieba: Jieba,
    pinyin: Pinyin,
    espeak: Espeak,
}

/// A piece's phonemes as they're made: sounds, or a word in Latin letters
/// still to be said by espeak-ng (its place among them all).
#[derive(Debug, Clone, PartialEq)]
enum Part {
    Said(String),
    English(usize),
}

impl Mandarin {
    /// jieba's dictionary, as jieba-rs builds it in, and pypinyin's read,
    /// with `espeak` for the words in Latin letters.
    pub fn load(espeak: Espeak) -> Result<Self, String> {
        Ok(Self { jieba: Jieba::new(), pinyin: Pinyin::load()?, espeak })
    }

    /// Each piece's phonemes.
    pub fn phonemes(&self, pieces: &[&str]) -> Result<Vec<String>, String> {
        let mut english: Vec<String> = Vec::new();
        let parts: Vec<Vec<Part>> = pieces.iter().map(|piece| parts(&self.jieba, &self.pinyin, piece, &mut english)).collect();
        let said = if english.is_empty() {
            Vec::new()
        } else {
            let words: Vec<&str> = english.iter().map(String::as_str).collect();
            self.espeak.phonemes("en-us", &words).map_err(|failed| failed.0)?
        };
        Ok(parts.iter().map(|parts| joined(parts, &said)).collect())
    }
}

/// Whether `c` is a Han character, as misaki's pattern finds them
/// (U+4E00 to U+9FFF, CJK's unified ideographs).
fn is_han(c: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&c)
}

/// `piece`'s parts: its numbers read, its marks made Kokoro's, its Han
/// runs said word by word with a space between words, its words in Latin
/// letters put in `english` to be said, and anything else as it is.
fn parts(jieba: &Jieba, pinyin: &Pinyin, piece: &str, english: &mut Vec<String>) -> Vec<Part> {
    let text = marked(&numbers::read_all(piece));
    let mut parts = Vec::new();
    for (han, run) in runs(&text) {
        if han {
            let words: Vec<String> = jieba.cut(run, true).iter().map(|token| word(pinyin, token.word)).filter(|said| !said.is_empty()).collect();
            parts.push(Part::Said(words.join(" ")));
            continue;
        }
        for (latin, bit) in latin_runs(run) {
            if latin {
                parts.push(Part::English(english.len()));
                english.push(bit.to_string());
            } else {
                parts.push(Part::Said(bit.to_string()));
            }
        }
    }
    parts
}

/// A word's sounds: each syllable of its pinyin said, with nothing
/// between them (你好 is `ni↓xau↓`).
fn word(pinyin: &Pinyin, word: &str) -> String {
    pinyin.of(word).iter().filter_map(|syllable| ipa::sounds(syllable)).collect()
}

/// `text`'s runs, in order: Han characters, or anything else.
fn runs(text: &str) -> Vec<(bool, &str)> {
    split_by(text, is_han)
}

/// `text`'s runs of Latin letters (an apostrophe within a word kept, as
/// in `don't`), and of anything else.
fn latin_runs(text: &str) -> Vec<(bool, &str)> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let letter = |at: usize| {
        let c = chars[at].1;
        c.is_ascii_alphabetic() || (c == '\'' && at > 0 && chars[at - 1].1.is_ascii_alphabetic() && chars.get(at + 1).is_some_and(|(_, after)| after.is_ascii_alphabetic()))
    };
    let mut runs = Vec::new();
    let mut start = 0;
    for at in 1..=chars.len() {
        if at == chars.len() || letter(at) != letter(at - 1) {
            let end = chars.get(at).map_or(text.len(), |&(byte, _)| byte);
            runs.push((letter(at - 1), &text[chars[start].0..end]));
            start = at;
        }
    }
    runs
}

/// `text` cut into runs of what `kind` says yes to, and of what it says no
/// to, in order.
fn split_by(text: &str, kind: impl Fn(char) -> bool) -> Vec<(bool, &str)> {
    let mut runs = Vec::new();
    let mut start = 0;
    let mut current = None;
    for (at, c) in text.char_indices() {
        let this = kind(c);
        if current.is_some_and(|current| current != this) {
            runs.push((current.unwrap_or(false), &text[start..at]));
            start = at;
        }
        current = Some(this);
    }
    if let Some(current) = current {
        runs.push((current, &text[start..]));
    }
    runs
}

/// `text`'s marks as misaki's `map_punctuation` makes them: the full-width
/// ones their ASCII, followed by a space, and the brackets and quotes curly
/// quotes and parentheses, spaced on their outer side.
fn marked(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '、' | '，' => out.push_str(", "),
            '。' | '．' => out.push_str(". "),
            '！' => out.push_str("! "),
            '：' => out.push_str(": "),
            '；' => out.push_str("; "),
            '？' => out.push_str("? "),
            '«' | '《' | '「' | '【' => out.push_str(" “"),
            '»' | '》' | '」' | '】' => out.push_str("” "),
            '（' => out.push_str(" ("),
            '）' => out.push_str(") "),
            _ => out.push(c),
        }
    }
    out.trim().to_string()
}

/// A piece's parts as one line: the words in Latin letters said as
/// espeak-ng said them (`english`, by their places), with a space either
/// side, where misaki would join runs with nothing; runs of spaces made one.
fn joined(parts: &[Part], english: &[String]) -> String {
    let mut line = String::new();
    for part in parts {
        match part {
            Part::Said(said) => line.push_str(said),
            Part::English(at) => {
                line.push(' ');
                line.push_str(english.get(*at).map_or("", String::as_str));
                line.push(' ');
            }
        }
    }
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A piece's marks as Kokoro heard them after Mandarin: 。 a stop, 、 and
/// ， commas, the full-width ones their ASCII, and the closing brackets
/// that end a piece with them (`。」`) a closing quote or parenthesis, as
/// misaki maps them.
pub fn marks(marks: &str) -> String {
    marks
        .chars()
        .map(|c| match c {
            '。' | '．' => '.',
            '、' | '，' => ',',
            '！' => '!',
            '？' => '?',
            '：' => ':',
            '；' => ';',
            '」' | '』' | '】' | '》' | '〉' | '»' => '”',
            '）' => ')',
            _ => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;

    fn jieba() -> &'static Jieba {
        static JIEBA: OnceLock<Jieba> = OnceLock::new();
        JIEBA.get_or_init(Jieba::new)
    }

    fn pinyin() -> &'static Pinyin {
        static PINYIN: OnceLock<Pinyin> = OnceLock::new();
        PINYIN.get_or_init(|| Pinyin::load().unwrap())
    }

    /// A piece's phonemes, its English words said as `<word>`.
    fn read(piece: &str) -> String {
        let mut english = Vec::new();
        let parts = parts(jieba(), pinyin(), piece, &mut english);
        let said: Vec<String> = english.iter().map(|word| format!("<{word}>")).collect();
        joined(&parts, &said)
    }

    #[test]
    fn words_are_said_syllable_by_syllable_with_a_space_between_words() {
        assert_eq!(read("你好"), "ni↓xau↓");
        // 叫晓晓 is one word: jieba's model joins characters it finds one by
        // one where its dictionary has nothing longer, as Python jieba does.
        assert_eq!(read("我叫晓晓"), "wo↓ ʨjau↘ɕjau↓ɕjau↓");
        // jieba's 我/是/中国/人.
        assert_eq!(read("我是中国人"), "wo↓ ʂɨ↘ \u{AB67}ʊ→ŋkwo↗ ɻə↗n");
    }

    #[test]
    fn a_phrase_decides_how_its_characters_are_said() {
        // 银行 is yín háng; 行 alone is xíng.
        assert_eq!(read("银行"), "i↗nxa↗ŋ");
        assert_eq!(read("行"), "ɕi↗ŋ");
    }

    #[test]
    fn numbers_are_read_before_the_words_are_found() {
        // 三个 is one of jieba's words.
        assert_eq!(read("3个"), "sa→nkɤ↘");
        assert_eq!(read("2024年"), read("二零二四年"));
    }

    #[test]
    fn marks_inside_a_piece_are_made_kokoros() {
        assert_eq!(read("「你好」"), "“ni↓xau↓”");
        assert_eq!(read("（好）"), "(xau↓)");
    }

    #[test]
    fn words_in_latin_letters_go_to_espeak_ng_with_a_space_either_side() {
        assert_eq!(read("我用Flow写"), "wo↓jʊ↘ŋ <Flow> ɕje↓");
        assert_eq!(read("don't 好"), "<don't> xau↓");
    }

    #[test]
    fn what_is_neither_han_nor_a_letter_goes_through_as_it_is() {
        assert_eq!(read("好…"), "xau↓…");
        assert_eq!(read("㐀"), "㐀", "outside misaki's range, so not Han here; Kokoro's vocabulary drops it");
    }

    #[test]
    fn a_pieces_marks_become_kokoros() {
        assert_eq!(marks("。"), ".");
        assert_eq!(marks("，"), ",");
        assert_eq!(marks("、"), ",");
        assert_eq!(marks("？！"), "?!");
        assert_eq!(marks("..."), "...");
        assert_eq!(marks("。」"), ".”");
        assert_eq!(marks("）。"), ").");
    }

    /// With `FLOW_SAY_MODEL` naming a folder laid out as the download is:
    /// the real espeak-ng says the English among the Mandarin, every piece's
    /// in one run.
    #[test]
    fn the_real_espeak_ng_says_the_english_words_among_the_mandarin() {
        let Some(place) = crate::place::tests::real() else { return };
        let mandarin = Mandarin::load(Espeak::new(&place.espeak(), &place.espeak_data())).unwrap();
        let said = mandarin.phonemes(&["我用Flow写代码", "你好", "hello world"]).unwrap();
        assert_eq!(said, ["wo↓jʊ↘ŋ flˈoʊ ɕje↓ tai↘ma↓", "ni↓xau↓", "həlˈoʊ wˈɜːld"]);
    }

    #[test]
    fn runs_part_han_from_the_rest() {
        assert_eq!(runs("我用Flow写"), [(true, "我用"), (false, "Flow"), (true, "写")]);
        assert_eq!(latin_runs("a1 b"), [(true, "a"), (false, "1 "), (true, "b")]);
    }
}
