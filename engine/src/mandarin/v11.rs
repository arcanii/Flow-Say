//! Kokoro v1.1-zh's Mandarin (flow-say-zh, the design's "Packs"): what its
//! voices were trained on, misaki 0.9.4's `ZHG2P(version='1.1')` and its
//! `ZHFrontend` (Apache-2.0), written again from what they do. A piece has
//! its numbers read and its marks made Kokoro's as v1.0's has, and is cut
//! into runs of Latin letters, said by espeak-ng's American English, and
//! runs of the rest, which are cut into words with their parts of speech
//! ([`super::posseg`]), merged and given their tones' changes
//! ([`super::sandhi`]), read as initials and finals ([`super::pinyin`])
//! with 儿 merged into the syllable before (erhua), and written as v1.1
//! reads them: bopomofo, or one of misaki's characters standing for a
//! final, each tone a digit, and `/` between two words.

use std::path::Path;

use jieba_rs::Jieba;

use super::pinyin::{final_tone3, initial, Pinyin};
use super::posseg::Posseg;
use super::sandhi::Sandhi;
use crate::phonemes::Espeak;

/// What misaki writes where it has no symbol, which Kokoro's vocabulary
/// leaves out, as it leaves out anything it lacks.
const UNKNOWN: &str = "❓";

/// The marks misaki's frontend keeps as they are.
const MARKS: [char; 13] = [';', ':', ',', '.', '!', '?', '—', '…', '"', '(', ')', '“', '”'];

/// Words that are always said with 儿 merged, misaki's `must_erhua`.
const MUST_ERHUA: [&str; 8] = ["小院儿", "胡同儿", "范儿", "老汉儿", "撒欢儿", "寻老礼儿", "妥妥儿", "媳妇儿"];
/// Words whose 儿 is said on its own, misaki's `not_erhua`.
const NOT_ERHUA: [&str; 43] = [
    "虐儿", "为儿", "护儿", "瞒儿", "救儿", "替儿", "有儿", "一儿", "我儿", "俺儿", "妻儿", "拐儿", "聋儿", "乞儿", "患儿", "幼儿", "孤儿", "婴儿", "婴幼儿", "连体儿", "脑瘫儿", "流浪儿", "体弱儿", "混血儿", "蜜雪儿", "舫儿", "祖儿", "美儿", "应采儿", "可儿", "侄儿", "孙儿", "侄孙儿", "女儿", "男儿", "红孩儿", "花儿", "虫儿", "马儿", "鸟儿", "猪儿", "猫儿", "狗儿",
];

/// What v1.1-zh's Mandarin is read with: jieba's dictionary and posseg's
/// model, pypinyin's dictionaries with large_pinyin's over them, misaki's
/// tone rules, and espeak-ng for the words in Latin letters.
pub struct Mandarin {
    jieba: Jieba,
    posseg: Posseg,
    pinyin: Pinyin,
    sandhi: Sandhi,
    espeak: Espeak,
}

/// A piece's runs as they're made: Mandarin said, or Latin letters still
/// to be said by espeak-ng (their place among them all).
#[derive(Debug, Clone, PartialEq)]
enum Run {
    Said(String),
    English(usize),
}

/// A word as misaki's frontend keeps it: its part of speech, its
/// phonemes (a mark's itself; none for anything else that isn't a word),
/// and what follows it.
struct Token {
    tag: String,
    phonemes: Option<String>,
    after: String,
}

impl Mandarin {
    /// Read from the pack's `share`: `jieba_posseg.txt` and
    /// `large_pinyin.txt`; with `espeak` for the words in Latin letters.
    pub fn load(share: &Path, espeak: Espeak) -> Result<Self, String> {
        let read = |name: &str| std::fs::read_to_string(share.join(name)).map_err(|e| format!("{}: {e}", share.join(name).display()));
        Ok(Self { jieba: Jieba::new(), posseg: Posseg::read(&read("jieba_posseg.txt")?)?, pinyin: Pinyin::for_v11(&read("large_pinyin.txt")?)?, sandhi: Sandhi::default(), espeak })
    }

    /// Each piece's phonemes, its words in Latin letters said by espeak-ng
    /// in one run.
    pub fn phonemes(&self, pieces: &[&str]) -> Result<Vec<String>, String> {
        self.phonemes_saying(pieces, |words| self.espeak.phonemes("en-us", words).map_err(|failed| failed.0))
    }

    /// Each piece's phonemes, its words in Latin letters said by `english`,
    /// all of them in one call.
    pub fn phonemes_saying(&self, pieces: &[&str], english: impl FnOnce(&[&str]) -> Result<Vec<String>, String>) -> Result<Vec<String>, String> {
        let mut latin: Vec<String> = Vec::new();
        let runs: Vec<Vec<Run>> = pieces.iter().map(|piece| self.runs(piece, &mut latin)).collect();
        let said = if latin.is_empty() {
            Vec::new()
        } else {
            let words: Vec<&str> = latin.iter().map(String::as_str).collect();
            english(&words)?
        };
        Ok(runs.iter().map(|runs| joined(runs, &said)).collect())
    }

    /// `ZHG2P.__call__`: `piece`'s numbers read and marks made Kokoro's,
    /// its runs of Latin letters put in `english` to be said, and the rest
    /// through the frontend.
    fn runs(&self, piece: &str, english: &mut Vec<String>) -> Vec<Run> {
        if piece.trim().is_empty() {
            return Vec::new();
        }
        let text = super::marked(&super::numbers::read_all(piece));
        let mut runs = Vec::new();
        for (latin, run) in latin_runs(&text) {
            let run = run.trim();
            if run.is_empty() {
                continue;
            }
            if latin {
                runs.push(Run::English(english.len()));
                english.push(run.to_string());
            } else {
                runs.push(Run::Said(self.frontend(run)));
            }
        }
        runs
    }

    /// `ZHFrontend.__call__`: `text`, with no Latin letters, as v1.1 reads it.
    pub fn frontend(&self, text: &str) -> String {
        let words = self.posseg.cut(&self.jieba, text);
        let words = self.sandhi.merged(&self.pinyin, words);
        let mut tokens: Vec<Token> = Vec::new();
        for (word, mut tag) in words {
            let mark = one_mark(&word);
            if tag == "x" && word.chars().all(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)) {
                tag = "X".to_string();
            } else if tag != "x" && mark {
                tag = "x".to_string();
            }
            if tag == "x" || tag == "eng" {
                if !word.chars().all(is_python_space) {
                    let phonemes = (tag == "x" && mark).then(|| word.clone());
                    tokens.push(Token { tag, phonemes, after: String::new() });
                } else if let Some(last) = tokens.last_mut() {
                    last.after.push_str(&word);
                }
                continue;
            }
            if let Some(last) = tokens.last_mut().filter(|last| last.tag != "x" && last.tag != "eng" && last.after.is_empty()) {
                last.after = "/".to_string();
            }
            let phonemes = self.word(&word, &tag);
            tokens.push(Token { tag, phonemes: Some(phonemes), after: String::new() });
        }
        tokens.iter().map(|token| format!("{}{}", token.phonemes.as_deref().unwrap_or(UNKNOWN), token.after)).collect()
    }

    /// One word as v1.1 reads it: its initials and finals (i after z, c
    /// and s as ii, after zh, ch, sh and r as iii), their tones changed,
    /// erhua, and each written in misaki's symbols with the tones' digits.
    fn word(&self, word: &str, tag: &str) -> String {
        let readings = self.pinyin.readings(word);
        let initials: Vec<String> = readings.iter().map(initial).collect();
        let mut finals: Vec<String> = readings.iter().map(final_tone3).collect();
        for (at, c) in word.chars().enumerate() {
            if c == '嗯' {
                if let Some(final_) = finals.get_mut(at) {
                    *final_ = "n2".to_string();
                }
            }
        }
        for (initial, final_) in initials.iter().zip(finals.iter_mut()) {
            let mut chars = final_.chars();
            if chars.next() == Some('i') && chars.next().is_some_and(|c| c.is_ascii_digit()) {
                match initial.as_str() {
                    "z" | "c" | "s" => *final_ = final_.replace('i', "ii"),
                    "zh" | "ch" | "sh" | "r" => *final_ = final_.replace('i', "iii"),
                    _ => {}
                }
            }
        }
        let finals = self.sandhi.changed(&self.jieba, word, tag, finals);
        let (initials, finals) = erhua(initials, finals, word, tag);
        let mut phones: Vec<&str> = Vec::new();
        for (initial, final_) in initials.iter().zip(&finals) {
            if !initial.is_empty() {
                phones.push(initial);
            }
            if !final_.is_empty() && (!one_mark(final_) || final_ != initial) {
                phones.push(final_);
            }
        }
        let joined = phones.join("_").replace("_eR", "_er").replace('R', "_R");
        let mut apart = String::with_capacity(joined.len() * 2);
        // A digit's place, as Python's `\d` finds them; the readings' are
        // ASCII.
        for c in joined.chars() {
            if c.is_ascii_digit() {
                apart.push('_');
            }
            apart.push(c);
        }
        apart.split('_').map(|phone| symbol(phone).unwrap_or(UNKNOWN)).collect()
    }
}

/// `_merge_erhua`: a word's last 儿 merged into the syllable before it, as
/// `R` before that syllable's tone (`dian3` and `er5` make `dianR3`), but
/// in misaki's words that keep it, and in adjectives (`a`), abbreviations
/// (`j`) and names (`nr`); a last 儿 in the first tone said in the second.
fn erhua(initials: Vec<String>, mut finals: Vec<String>, word: &str, tag: &str) -> (Vec<String>, Vec<String>) {
    let chars: Vec<char> = word.chars().collect();
    let last = finals.len().wrapping_sub(1);
    if chars.get(last) == Some(&'儿') && finals.get(last).is_some_and(|f| f == "er1") {
        finals[last] = "er2".to_string();
    }
    if !MUST_ERHUA.contains(&word) && (NOT_ERHUA.contains(&word) || matches!(tag, "a" | "j" | "nr")) {
        return (initials, finals);
    }
    if finals.len() != chars.len() {
        return (initials, finals);
    }
    let last_two: String = chars[chars.len().saturating_sub(2)..].iter().collect();
    let mut kept_initials: Vec<String> = Vec::with_capacity(initials.len());
    let mut kept_finals: Vec<String> = Vec::with_capacity(finals.len());
    for (at, (initial, final_)) in initials.into_iter().zip(finals).enumerate() {
        let merges = at == last && chars[at] == '儿' && (final_ == "er2" || final_ == "er5") && !NOT_ERHUA.contains(&last_two.as_str()) && kept_finals.last().is_some_and(|f| !f.is_empty());
        if merges {
            if let Some(before) = kept_finals.last_mut() {
                let tone = before.pop().unwrap_or_default();
                before.push('R');
                before.push(tone);
            }
        } else {
            kept_initials.push(initial);
            kept_finals.push(final_);
        }
    }
    (kept_initials, kept_finals)
}

/// misaki's `ZH_MAP`: each initial as bopomofo, each final as bopomofo or
/// one of the characters misaki uses for finals, and the marks, the tones'
/// digits, the space, `/` and `R` as they are.
fn symbol(phone: &str) -> Option<&'static str> {
    Some(match phone {
        "b" => "ㄅ",
        "p" => "ㄆ",
        "m" => "ㄇ",
        "f" => "ㄈ",
        "d" => "ㄉ",
        "t" => "ㄊ",
        "n" => "ㄋ",
        "l" => "ㄌ",
        "g" => "ㄍ",
        "k" => "ㄎ",
        "h" => "ㄏ",
        "j" => "ㄐ",
        "q" => "ㄑ",
        "x" => "ㄒ",
        "zh" => "ㄓ",
        "ch" => "ㄔ",
        "sh" => "ㄕ",
        "r" => "ㄖ",
        "z" => "ㄗ",
        "c" => "ㄘ",
        "s" => "ㄙ",
        "a" => "ㄚ",
        "o" => "ㄛ",
        "e" => "ㄜ",
        "ie" => "ㄝ",
        "ai" => "ㄞ",
        "ei" => "ㄟ",
        "ao" => "ㄠ",
        "ou" => "ㄡ",
        "an" => "ㄢ",
        "en" => "ㄣ",
        "ang" => "ㄤ",
        "eng" => "ㄥ",
        "er" => "ㄦ",
        "i" => "ㄧ",
        "u" => "ㄨ",
        "v" => "ㄩ",
        "ii" => "ㄭ",
        "iii" => "十",
        "ve" => "月",
        "ia" => "压",
        "ian" => "言",
        "iang" => "阳",
        "iao" => "要",
        "in" => "阴",
        "ing" => "应",
        "iong" => "用",
        "iou" => "又",
        "ong" => "中",
        "ua" => "穵",
        "uai" => "外",
        "uan" => "万",
        "uang" => "王",
        "uei" => "为",
        "uen" => "文",
        "ueng" => "瓮",
        "uo" => "我",
        "van" => "元",
        "vn" => "云",
        ";" => ";",
        ":" => ":",
        "," => ",",
        "." => ".",
        "!" => "!",
        "?" => "?",
        "/" => "/",
        "—" => "—",
        "…" => "…",
        "\"" => "\"",
        "(" => "(",
        ")" => ")",
        "“" => "“",
        "”" => "”",
        " " => " ",
        "1" => "1",
        "2" => "2",
        "3" => "3",
        "4" => "4",
        "5" => "5",
        "R" => "R",
        _ => return None,
    })
}

/// Whether `word` is one of the marks misaki keeps, alone.
fn one_mark(word: &str) -> bool {
    let mut chars = word.chars();
    chars.next().is_some_and(|c| MARKS.contains(&c)) && chars.next().is_none()
}

/// Python's `str.isspace` for one character: Unicode's whitespace, and the
/// four separators below the space.
fn is_python_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1C}'..='\u{1F}').contains(&c)
}

/// `text`'s runs as misaki's pattern finds them,
/// `([A-Za-z '-]*[A-Za-z][A-Za-z '-]*)|([^A-Za-z]+)`: from each place, a
/// run of letters, spaces, apostrophes and hyphens with a letter in it,
/// whole, else everything up to the next letter.
fn latin_runs(text: &str) -> Vec<(bool, &str)> {
    let in_latin = |c: char| c.is_ascii_alphabetic() || matches!(c, ' ' | '\'' | '-');
    let mut runs = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let latin_end = rest.find(|c: char| !in_latin(c)).unwrap_or(rest.len());
        if rest[..latin_end].contains(|c: char| c.is_ascii_alphabetic()) {
            runs.push((true, &rest[..latin_end]));
            rest = &rest[latin_end..];
        } else {
            let end = rest.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(rest.len());
            runs.push((false, &rest[..end]));
            rest = &rest[end..];
        }
    }
    runs
}

/// A piece's runs as one line, a space between each, the words in Latin
/// letters as espeak-ng said them (`english`, by their places).
fn joined(runs: &[Run], english: &[String]) -> String {
    let said: Vec<&str> = runs
        .iter()
        .map(|run| match run {
            Run::Said(said) => said.as_str(),
            Run::English(at) => english.get(*at).map_or("", String::as_str),
        })
        .collect();
    said.join(" ")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::OnceLock;

    /// v1.1's Mandarin read from the pack's data in the source, its
    /// English words said as `<word>`.
    pub(crate) fn read(piece: &str) -> String {
        static MANDARIN: OnceLock<Mandarin> = OnceLock::new();
        let mandarin = MANDARIN.get_or_init(|| {
            let share = Path::new(env!("CARGO_MANIFEST_DIR")).join("../packs/flow-say-zh/share");
            Mandarin::load(&share, Espeak::new(Path::new("espeak-ng"), Path::new("."))).unwrap()
        });
        let mut english = Vec::new();
        let runs = mandarin.runs(piece, &mut english);
        let said: Vec<String> = english.iter().map(|word| format!("<{word}>")).collect();
        joined(&runs, &said)
    }

    #[test]
    fn mandarin_is_written_as_v11_reads_it() {
        // Each as misaki 0.9.4's ZHG2P(version='1.1') writes it.
        assert_eq!(read("你好！我是一号。"), "ㄋㄧ2ㄏㄠ3! 我3/ㄕ十4/ㄧ2ㄏㄠ4.");
        assert_eq!(read("我是中国人"), "我3/ㄕ十4/ㄓ中1ㄍ我2/ㄖㄣ2");
        assert_eq!(read("他们走了。"), "ㄊㄚ1ㄇㄣ5/ㄗㄡ3/ㄌㄜ5.");
    }

    #[test]
    fn a_last_er_merges_into_the_syllable_before() {
        assert_eq!(read("一点儿也不好看"), "ㄧ4ㄉ言R3/ㄝ3/ㄅㄨ4ㄏㄠ3ㄎㄢ4");
        assert_eq!(read("小孩儿在胡同儿里玩儿"), "ㄒ要3ㄏㄞR2/ㄗㄞ4/ㄏㄨ2ㄊ中R5/ㄌㄧ3/万R2");
    }

    #[test]
    fn latin_letters_are_said_in_english_with_a_space_either_side() {
        assert_eq!(read("我用Flow写代码"), "我3/用4 <Flow> ㄒㄝ3/ㄉㄞ4ㄇㄚ3");
        assert_eq!(latin_runs("你好 world - 好"), [(false, "你好 "), (true, "world - "), (false, "好")]);
    }
}
