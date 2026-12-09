//! Japanese's phonemes, Flow-Say's own (the design's "Japanese"): what
//! Kokoro's `j` voices were trained on, misaki's first G2P, read for what
//! it does and written here from scratch. Each piece of the text is
//! normalized, its numbers read in hiragana ([`numbers`]), its words found
//! with their pronunciations in UniDic 2.1.2 through lindera (fetched the
//! first time, [`dictionary`]), grouped where misaki's word list has them
//! as one, said kana by kana ([`kana`]), and spaced as misaki spaces them.
//! Everything but finding the words is done on [`Found`] words, so it's
//! tested without the dictionary.

pub mod dictionary;
pub mod kana;
pub mod numbers;

use std::borrow::Cow;
use std::collections::HashSet;
use std::path::Path;
use std::sync::OnceLock;

use lindera::mode::Mode;
use lindera::segmenter::Segmenter;

/// misaki's word list (Apache-2.0, `third_party/misaki/`): words said as one
/// where they're found side by side.
const WORDS: &str = include_str!("../../../third_party/misaki/ja_words.txt");

fn words_list() -> &'static HashSet<&'static str> {
    static LIST: OnceLock<HashSet<&'static str>> = OnceLock::new();
    LIST.get_or_init(|| WORDS.lines().map(str::trim).filter(|word| !word.is_empty()).collect())
}

/// UniDic loaded, to find a text's words.
pub struct Japanese {
    segmenter: Segmenter,
}

impl Japanese {
    /// UniDic from `folder`, as [`dictionary`] unpacks it, memory-mapped.
    pub fn load(folder: &Path) -> Result<Self, String> {
        let dictionary = lindera::dictionary::load_fs_dictionary_with_options(folder, true).map_err(|error| format!("{}: {error}", folder.display()))?;
        Ok(Self { segmenter: Segmenter::new(Mode::Normal, dictionary, None) })
    }

    /// Each piece's phonemes.
    pub fn phonemes(&self, pieces: &[&str]) -> Result<Vec<String>, String> {
        pieces.iter().map(|piece| Ok(said(&grouped(words(self.found(&normalized(piece))?))))).collect()
    }

    /// The words of `text` as UniDic has them.
    fn found(&self, text: &str) -> Result<Vec<Found>, String> {
        let mut tokens = self.segmenter.segment(Cow::Borrowed(text)).map_err(|error| error.to_string())?;
        Ok(tokens
            .iter_mut()
            .map(|token| {
                let known = !token.word_id.is_unknown();
                let (start, end) = (token.byte_start, token.byte_end);
                let surface = token.surface.to_string();
                let pron = if known { token.get("phonological_surface_form").filter(|pron| !pron.is_empty() && *pron != "*").map(str::to_string) } else { None };
                Found { surface, pron, known, start, end }
            })
            .collect())
    }
}

/// A word as lindera finds it: its surface, UniDic's pronunciation (in
/// katakana), whether UniDic knows it, and where it is in the text.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub surface: String,
    pub pron: Option<String>,
    pub known: bool,
    pub start: usize,
    pub end: usize,
}

/// How a word is said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// By its kana.
    Kana,
    /// Its marks by the marks' table, the rest as they are.
    Symbol,
    /// As it is: ASCII that isn't a letter.
    Ascii,
    /// Not at all: a kanji, or a letter of another script, UniDic doesn't
    /// know.
    Unread,
}

/// A word, said by its kind.
#[derive(Debug, Clone, PartialEq)]
struct Word {
    surface: String,
    /// Its kana, in hiragana.
    kana: String,
    kind: Kind,
    /// A run of ASCII letters, spelled out.
    letters: bool,
    end: usize,
}

/// `text` normalized as misaki normalizes it, then its numbers read: `〜`
/// or `～` before a digit is から (a range), Ainu's small katakana their full
/// size, then NFKC, which also makes full-width letters and digits ASCII
/// and half-width katakana full-width.
pub fn normalized(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut plain = String::new();
    for (at, &c) in chars.iter().enumerate() {
        let digit_after = chars.get(at + 1).is_some_and(|after| after.is_ascii_digit() || ('０'..='９').contains(after));
        match c {
            '〜' | '～' if digit_after => plain.push_str("から"),
            'ㇰ'..='ㇿ' => plain.push("クシストヌハヒフヘホムラリルレロ".chars().nth(c as usize - 'ㇰ' as usize).unwrap_or(c)),
            _ => plain.push(c),
        }
    }
    let plain = icu_normalizer::ComposingNormalizerBorrowed::new_nfkc().normalize(&plain).into_owned();
    numbers::read_all(&plain)
}

/// Whether `c` is kana: hiragana, katakana, and ー.
fn is_kana(c: char) -> bool {
    matches!(c, '\u{3041}'..='\u{309F}' | '\u{30A0}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}')
}

/// Whether `c` is a letter or digit of a script it doesn't read: a kanji
/// UniDic doesn't know, Greek, Cyrillic, Latin with marks.
fn is_unread(c: char) -> bool {
    c.is_alphanumeric() && !c.is_ascii() && !is_kana(c)
}

/// The words `found` as they're said: each by its kind, its kana UniDic's
/// pronunciation (or its surface) in hiragana, and each run of ASCII
/// letters UniDic knows put back together as the one word it was, to be
/// spelled out.
fn words(found: Vec<Found>) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    for found in found {
        let ascii = found.surface.is_ascii();
        let letters = ascii && found.surface.chars().all(|c| c.is_ascii_alphabetic());
        let first = found.surface.chars().next().unwrap_or(' ');
        let (kind, kana) = if found.known && (letters || !ascii) {
            (Kind::Kana, kana::hiragana(found.pron.as_deref().unwrap_or(&found.surface)))
        } else if ascii {
            (Kind::Ascii, String::new())
        } else if is_kana(first) {
            (Kind::Kana, kana::hiragana(&found.surface))
        } else if is_unread(first) {
            (Kind::Unread, String::new())
        } else {
            (Kind::Symbol, String::new())
        };
        let letters = letters && found.known;
        if let Some(before) = words.last_mut().filter(|before| letters && before.letters && before.end == found.start) {
            before.surface.push_str(&found.surface);
            before.kana.push_str(&kana);
            before.end = found.end;
            continue;
        }
        words.push(Word { surface: found.surface, kana, kind, letters, end: found.end });
    }
    words
}

/// Words next to each other made one where misaki's list has what they
/// make, the longest first, within a run of words of one kind, as misaki
/// groups them.
fn grouped(words: Vec<Word>) -> Vec<Word> {
    let list = words_list();
    let mut groups = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let kind = words[at].kind;
        let run_end = (at + 1..words.len()).find(|&i| words[i].kind != kind).unwrap_or(words.len());
        let joined = |end: usize| words[at..end].iter().map(|word| word.surface.as_str()).collect::<String>();
        let end = (at + 2..=run_end).rev().find(|&end| list.contains(joined(end).as_str())).unwrap_or(at + 1);
        let group = &words[at..end];
        groups.push(Word {
            surface: joined(end),
            kana: group.iter().map(|word| word.kana.as_str()).collect(),
            kind,
            letters: group.iter().all(|word| word.letters),
            end: group[group.len() - 1].end,
        });
        at = end;
    }
    groups
}

/// A word's sounds, by its kind.
fn sounds(word: &Word) -> String {
    match word.kind {
        Kind::Ascii => word.surface.clone(),
        Kind::Unread => String::new(),
        Kind::Symbol => word.surface.chars().map(|c| kana::mark(c).map_or_else(|| c.to_string(), str::to_string)).collect(),
        Kind::Kana => kana::sounds(&word.kana),
    }
}

/// The words said, spaced as misaki spaces them: a space after each word,
/// none before a closing mark and one before an opening one, none on
/// either side of a `ʔ` unless a mark is there, and parentheses made `«`
/// and `»` (which Kokoro's vocabulary doesn't have, so they're dropped).
fn said(words: &[Word]) -> String {
    let mut out: Vec<(String, bool)> = Vec::new();
    for word in words {
        let sounds = sounds(word);
        // As misaki asks, "is it in": a word said as nothing counts as
        // opening, and a run of marks as one.
        let space = if "「『«".contains(word.surface.as_str()) || "([".contains(sounds.as_str()) {
            if let Some(before) = out.last_mut() {
                before.1 = true;
            }
            false
        } else if "」』»".contains(word.surface.as_str()) || "]).,?!:".contains(sounds.as_str()) {
            if let Some(before) = out.last_mut() {
                before.1 = false;
            }
            true
        } else {
            sounds != " "
        };
        out.push((sounds.replace('っ', ""), space));
    }
    let joined: String = out.iter().map(|(sounds, space)| if *space { format!("{sounds} ") } else { sounds.clone() }).collect();
    let spaced = joined.split_whitespace().collect::<Vec<_>>().join(" ").replace('(', "«").replace(')', "»");
    around_stops(&spaced)
}

/// `text` without the spaces beside a `ʔ`: one before it, unless a mark
/// ends what's before; one after it, unless a quote opens what's after.
fn around_stops(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut kept = String::new();
    for (at, &c) in chars.iter().enumerate() {
        if c == ' ' {
            let before = at.checked_sub(1).map(|at| chars[at]);
            let after = chars.get(at + 1).copied();
            let before_stop = after == Some('ʔ') && !before.is_some_and(|before| "!\",.:;?»—…”".contains(before));
            let after_stop = before == Some('ʔ') && !after.is_some_and(|after| "\"«“".contains(after));
            if before_stop || after_stop {
                continue;
            }
        }
        kept.push(c);
    }
    kept
}

/// A piece's marks as Kokoro heard them after Japanese: 。 a stop, 、 a
/// comma, and the full-width ones their ASCII.
pub fn marks(marks: &str) -> String {
    marks.chars().map(|c| kana::mark(c).map_or_else(|| c.to_string(), str::to_string)).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Words as lindera would find them, each `surface/pron` or a bare
    /// surface (`!` before it for one UniDic doesn't know), a space between
    /// words side by side and two between words apart.
    fn found(text: &str) -> Vec<Found> {
        let mut at = 0;
        let mut found = Vec::new();
        for (i, word) in text.split(' ').enumerate() {
            at += usize::from(i > 0 && word.is_empty());
            if word.is_empty() {
                continue;
            }
            let (known, word) = match word.strip_prefix('!') {
                Some(word) if !word.is_empty() => (false, word),
                _ => (true, word),
            };
            let (surface, pron) = match word.split_once('/') {
                Some((surface, pron)) => (surface, Some(pron.to_string())),
                None => (word, None),
            };
            found.push(Found { surface: surface.to_string(), pron, known, start: at, end: at + surface.len() });
            at += surface.len();
        }
        found
    }

    fn phonemes(text: &str) -> String {
        said(&grouped(words(found(text))))
    }

    #[test]
    fn words_are_said_by_their_pronunciation_with_a_space_after_each() {
        assert_eq!(phonemes("東京/トーキョー へ/エ 行き/イキ まし/マシ た/タ 。"), "toːkʲoː e ikʲi maɕita.");
        assert_eq!(phonemes("こんにちは/コンニチワ 、 私/ワタクシ の/ノ 名前/ナマエ は/ワ アルファ/アルファ です/デス 。"), "koɲɲiʨiβa, βatakɯɕi no namae βa aɾɯɸa desɨ.");
    }

    #[test]
    fn a_small_tsu_takes_the_spaces_beside_it() {
        assert_eq!(phonemes("待っ/マッ て/テ ！"), "maʔte!");
        assert_eq!(phonemes("あっ/アッ 、 そう/ソー"), "aʔ, soː");
    }

    #[test]
    fn quotes_are_curled_and_held_to_their_words() {
        // 読んだ is in misaki's list, so its ん is said before だ.
        assert_eq!(phonemes("「 ごん/ゴン 」 を/オ 読ん/ヨン だ/ダ"), "“ɡoɴ” o jonda");
    }

    #[test]
    fn words_in_misakis_list_are_said_as_one() {
        // いっ and てらっしゃい, which UniDic finds apart, are one in the list.
        assert!(words_list().contains("いってらっしゃい"));
        assert_eq!(phonemes("いっ/イッ てらっしゃい/テラッシャイ"), "iʔteɾaʔɕai");
        // ニャンコ and 先生 aren't one.
        assert_eq!(phonemes("ニャンコ/ニャンコ 先生/センセー"), "ɲaŋko seɴseː");
    }

    #[test]
    fn letters_are_spelled_out_as_one_word() {
        assert_eq!(phonemes("F/エフ l/エル o/オー w/ダブリュー で/デ"), "eɸɯeɾɯoːdabɯɾʲɨː de");
        assert_eq!(phonemes("ABC/エービーシー"), "eːbʲiːɕiː");
        // Letters apart stay apart, and ASCII that isn't a letter goes as it is.
        assert_eq!(phonemes("A/エー  B/ビー"), "eː bʲiː");
        assert_eq!(phonemes("はい/ハイ !"), "hai!");
    }

    #[test]
    fn what_unidic_doesnt_know_is_read_by_its_kind() {
        // Kana by its surface; an unknown kanji not at all; a symbol as it is.
        assert_eq!(phonemes("!ガッツ"), "ɡaʔʦɨ");
        assert_eq!(phonemes("!魑 と/ト"), "to");
        assert_eq!(phonemes("!★"), "★");
        assert_eq!(phonemes("!Flow"), "Flow");
    }

    #[test]
    fn parentheses_become_misakis_and_spaces_around_marks_are_tidied() {
        assert_eq!(phonemes("（ 注/チュー ）"), "«ʨɨː»");
    }

    #[test]
    fn text_is_normalized_and_its_numbers_read_before_its_words_are_found() {
        assert_eq!(normalized("１０〜２０人"), " じゅうから にじゅう人");
        assert_eq!(normalized("ｶﾞｷﾞ"), "ガギ");
        assert_eq!(normalized("ＡＢＣ"), "ABC");
        assert_eq!(normalized("ㇰ"), "ク");
        assert_eq!(normalized("2024年"), " にせんにじゅうよん年");
    }

    #[test]
    fn a_pieces_marks_become_kokoros() {
        assert_eq!(marks("。"), ".");
        assert_eq!(marks("？！"), "?!");
        assert_eq!(marks("、"), ",");
        assert_eq!(marks("..."), "...");
    }

    /// UniDic as lindera builds it, unpacked, where `FLOW_SAY_UNIDIC` names
    /// its folder: the tests that read real Japanese run only there.
    pub fn real() -> Option<Japanese> {
        let folder = std::env::var_os("FLOW_SAY_UNIDIC").filter(|folder| !folder.is_empty())?;
        Some(Japanese::load(Path::new(&folder)).expect("FLOW_SAY_UNIDIC names UniDic as lindera builds it"))
    }

    #[test]
    fn real_japanese_is_read_as_misaki_reads_it() {
        let Some(japanese) = real() else { return };
        let read = |text: &str| japanese.phonemes(&[text]).unwrap().remove(0);
        // Each checked by hand against misaki's rules: 行き alone and ました
        // one word in its list, は said ワ, ん by what follows it in its word.
        assert_eq!(read("東京へ行きました"), "toːkʲoː e ikʲi maɕita");
        assert_eq!(read("こんにちは、私の名前はアルファです"), "koɲɲiʨiβa, βatakɯɕi no namae βa aɾɯɸa desɨ");
        assert_eq!(read("ちょっと待って"), "ʨoʔto maʔte");
        assert_eq!(read("新聞を読みながら"), "ɕimbɯɴ o jomʲi naɡaɾa");
        assert_eq!(read("Flowで話す"), "eɸɯeɾɯoːdabɯɾʲɨː de hanasɨ");
        assert_eq!(read("円周率は3.14です"), "eɴɕɨːɾʲiʦɨ βa saɴ teɴ iʨi joɴ desɨ");
    }
}
