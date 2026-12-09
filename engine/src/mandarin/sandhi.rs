//! Tone sandhi for v1.1's Mandarin (flow-say-zh, the design's "Packs"):
//! PaddleSpeech's rules as misaki 0.9.4's `ToneSandhi` adapts them
//! (Apache-2.0), written again from what they do. Words are first merged
//! as the rules want them ([`Sandhi::merged`]: 不 and 一 with the word
//! after, a word said twice, runs of third tones, 儿), and then each word's
//! finals have their tones changed ([`Sandhi::changed`]): 不 and 一 by what
//! follows, the neutral tones by misaki's word lists and parts of speech,
//! and third tones before third tones. Its word lists are misaki's, carried
//! in `third_party/misaki/`.

use std::collections::HashSet;

use jieba_rs::Jieba;

use super::pinyin::{final_tone3, Pinyin};
use super::posseg::Tagged;

/// Words whose last syllable is said in the neutral tone, misaki's
/// `must_neural_tone_words`.
const NEUTRAL: &str = include_str!("../../../third_party/misaki/zh_neutral_tone_words.txt");
/// Words that keep their tones though they'd seem to lose one, its
/// `must_not_neural_tone_words`.
const NOT_NEUTRAL: &str = include_str!("../../../third_party/misaki/zh_not_neutral_tone_words.txt");

const BU: char = '不';
const YI: char = '一';
/// The marks after which 一 isn't said in the fourth tone.
const MARKS: &str = "、：，；。？！“”‘’':,;.?!";

/// misaki's word lists, read.
pub struct Sandhi {
    neutral: HashSet<&'static str>,
    not_neutral: HashSet<&'static str>,
}

/// Whether a part of speech is what isn't a Chinese word, a mark (`x`) or
/// a word in Latin letters (`eng`).
fn not_chinese(tag: &str) -> bool {
    tag == "x" || tag == "eng"
}

impl Default for Sandhi {
    fn default() -> Self {
        Self { neutral: NEUTRAL.lines().collect(), not_neutral: NOT_NEUTRAL.lines().collect() }
    }
}

impl Sandhi {
    /// `pre_merge_for_modify`: the words merged as the tone rules want them.
    pub fn merged(&self, pinyin: &Pinyin, words: Vec<Tagged>) -> Vec<Tagged> {
        let words = merge_bu(words);
        let words = merge_yi(words);
        let words = merge_repeated(words);
        let words = merge_third_tones(pinyin, words, |before, after| all_third(before) && all_third(after));
        let words = merge_third_tones(pinyin, words, |before, after| before.last().is_some_and(|f| third(f)) && after.first().is_some_and(|f| third(f)));
        merge_er(words)
    }

    /// `modified_tone`: a word's finals with their tones changed by the
    /// rules for 不, for 一, for the neutral tone and for third tones, in
    /// that order.
    pub fn changed(&self, jieba: &Jieba, word: &str, tag: &str, finals: Vec<String>) -> Vec<String> {
        let chars: Vec<char> = word.chars().collect();
        let finals = bu(&chars, finals);
        let finals = yi(&chars, finals);
        let finals = self.neutral(jieba, word, &chars, tag, finals);
        three(jieba, word, &chars, finals)
    }

    /// Whether `word`, or its last two characters, is one of the words
    /// said with a neutral tone at their end.
    fn ends_neutral(&self, chars: &[char]) -> bool {
        let word: String = chars.iter().collect();
        let last_two: String = chars[chars.len().saturating_sub(2)..].iter().collect();
        self.neutral.contains(word.as_str()) || self.neutral.contains(last_two.as_str())
    }

    /// `_neural_sandhi`: the neutral tones. A noun's, verb's or
    /// adjective's character said again; particles (吧, 的, 了 as a word);
    /// 们 and 子 ending a pronoun or noun, 上 and 下 a place, 来 and 去 a
    /// direction; 个 after a number; else the word lists, for the word and
    /// for each of its two parts.
    fn neutral(&self, jieba: &Jieba, word: &str, chars: &[char], tag: &str, mut finals: Vec<String>) -> Vec<String> {
        if self.not_neutral.contains(word) {
            return finals;
        }
        let n = chars.len();
        let first = tag.chars().next();
        for at in 1..n {
            if chars[at] == chars[at - 1] && matches!(first, Some('n' | 'v' | 'a')) {
                retone(&mut finals, at, '5');
            }
        }
        let ge = chars.iter().position(|&c| c == '个');
        let last = chars.last().copied();
        let in_ = |c: Option<char>, these: &str| c.is_some_and(|c| these.contains(c));
        let at_end = finals.len().wrapping_sub(1);
        // misaki's chain of cases, in its order: a particle, an aspect's
        // 了, 着 or 过, a plural, a place's 上 or 下, or a direction's 来 or
        // 去 at the end; else 个 as a measure; else a word that ends neutral.
        let particle = in_(last, "吧呢啊呐噻嘛吖嗨呐哦哒滴哩哟喽啰耶喔诶") || in_(last, "的地得")
            || (n == 1 && in_(last, "了着过") && matches!(tag, "ul" | "uz" | "ug"))
            || (n > 1 && in_(last, "们子") && matches!(tag, "r" | "n"))
            || (n > 1 && in_(last, "上下") && matches!(tag, "s" | "l" | "f"))
            || (n > 1 && in_(last, "来去") && in_(Some(chars[n - 2]), "上下进出回过起开"));
        if particle {
            retone(&mut finals, at_end, '5');
        } else if let Some(ge) = ge.filter(|&ge| (ge >= 1 && (is_numeric(chars[ge - 1]) || "几有两半多各整每做是".contains(chars[ge - 1]))) || word == "个") {
            retone(&mut finals, ge, '5');
        } else if self.ends_neutral(chars) {
            retone(&mut finals, at_end, '5');
        }
        let parts = split_word(jieba, word);
        let cut = parts[0].chars().count().min(finals.len());
        let mut back = finals.split_off(cut);
        for (part, its) in parts.iter().zip([&mut finals, &mut back]) {
            let part: Vec<char> = part.chars().collect();
            if !part.is_empty() && self.ends_neutral(&part) {
                let end = its.len().wrapping_sub(1);
                retone(its, end, '5');
            }
        }
        finals.extend(back);
        finals
    }
}

/// `final` with its tone, its last character, made `tone`, where `finals`
/// has one at `at`.
fn retone(finals: &mut [String], at: usize, tone: char) {
    if let Some(final_) = finals.get_mut(at) {
        final_.pop();
        final_.push(tone);
    }
}

/// Whether a final is in the third tone.
fn third(final_: &str) -> bool {
    final_.ends_with('3')
}

/// `_all_tone_three`: whether every final is in the third tone (as all of
/// none are).
fn all_third(finals: &[String]) -> bool {
    finals.iter().all(|f| third(f))
}

/// `_split_word`: `word` in two, about the shortest of the words jieba's
/// `cut_for_search` finds in it: that word and what's after it if it
/// begins `word`, else what's before it and it.
fn split_word(jieba: &Jieba, word: &str) -> [String; 2] {
    let mut found: Vec<&str> = jieba.cut_for_search(word, true).iter().map(|token| token.word).collect();
    found.sort_by_key(|found| found.chars().count());
    let Some(shortest) = found.first() else { return [word.to_string(), String::new()] };
    if let Some(after) = word.strip_prefix(shortest) {
        return [shortest.to_string(), after.to_string()];
    }
    let keep = word.chars().count() - shortest.chars().count();
    [word.chars().take(keep).collect(), shortest.to_string()]
}

/// `_bu_sandhi`: 不 in the middle of three characters neutral (看不懂),
/// else second tone before a fourth (不是).
fn bu(chars: &[char], mut finals: Vec<String>) -> Vec<String> {
    if chars.len() == 3 && chars[1] == BU {
        retone(&mut finals, 1, '5');
        return finals;
    }
    for at in 0..chars.len() {
        if chars[at] == BU && at + 1 < chars.len() && finals.get(at + 1).is_some_and(|f| f.ends_with('4')) {
            retone(&mut finals, at, '2');
        }
    }
    finals
}

/// `_yi_sandhi`: 一 as it's said among numbers left alone; in the middle
/// of a word said twice neutral (看一看); in 第一 first tone; else second
/// tone before a fourth or neutral, and fourth before any other but a mark.
fn yi(chars: &[char], mut finals: Vec<String>) -> Vec<String> {
    if chars.contains(&YI) && chars.iter().filter(|&&c| c != YI).all(|&c| is_numeric(c)) {
        return finals;
    }
    if chars.len() == 3 && chars[1] == YI && chars[0] == chars[2] {
        retone(&mut finals, 1, '5');
    } else if chars.starts_with(&['第', YI]) {
        retone(&mut finals, 1, '1');
    } else {
        for at in 0..chars.len() {
            if chars[at] != YI || at + 1 >= chars.len() {
                continue;
            }
            if finals.get(at + 1).is_some_and(|f| f.ends_with('4') || f.ends_with('5')) {
                retone(&mut finals, at, '2');
            } else if !MARKS.contains(chars[at + 1]) {
                retone(&mut finals, at, '4');
            }
        }
    }
    finals
}

/// `_three_sandhi`: a third tone before a third becomes a second, within
/// a word of two, of three by how it splits, or of four by its halves.
fn three(jieba: &Jieba, word: &str, chars: &[char], mut finals: Vec<String>) -> Vec<String> {
    match chars.len() {
        2 if all_third(&finals) => retone(&mut finals, 0, '2'),
        3 => {
            let [front, _] = split_word(jieba, word);
            let front = front.chars().count();
            if all_third(&finals) {
                if front == 2 {
                    retone(&mut finals, 0, '2');
                    retone(&mut finals, 1, '2');
                } else if front == 1 {
                    retone(&mut finals, 1, '2');
                }
            } else {
                let mut back = finals.split_off(front.min(finals.len()));
                if all_third(&finals) && finals.len() == 2 {
                    retone(&mut finals, 0, '2');
                }
                if all_third(&back) && back.len() == 2 {
                    retone(&mut back, 0, '2');
                } else if !all_third(&back) && back.first().is_some_and(|f| third(f)) && finals.last().is_some_and(|f| third(f)) {
                    let end = finals.len() - 1;
                    retone(&mut finals, end, '2');
                }
                finals.extend(back);
            }
        }
        4 => {
            for half in [0, 2] {
                let end = (half + 2).min(finals.len());
                if half < end && all_third(&finals[half..end]) {
                    retone(&mut finals, half, '2');
                }
            }
        }
        _ => {}
    }
    finals
}

/// `_merge_bu`: 不 joined to the word after it, unless that's a mark or
/// it ends the sentence.
fn merge_bu(words: Vec<Tagged>) -> Vec<Tagged> {
    let mut merged = Vec::with_capacity(words.len());
    for at in 0..words.len() {
        let (mut word, tag) = words[at].clone();
        if !not_chinese(&tag) && at > 0 && words[at - 1].0 == "不" {
            word = format!("不{word}");
        }
        let next = words.get(at + 1).map(|(_, tag)| tag.as_str());
        if word != "不" || next.is_none_or(not_chinese) {
            merged.push((word, tag));
        }
    }
    merged
}

/// `_merge_yi`: a verb, 一 and the verb again as one word (看一看), then 一
/// joined to the word after it.
fn merge_yi(words: Vec<Tagged>) -> Vec<Tagged> {
    let mut merged: Vec<Tagged> = Vec::with_capacity(words.len());
    let mut skip = false;
    for at in 0..words.len() {
        if skip {
            skip = false;
            continue;
        }
        let (word, tag) = &words[at];
        if at >= 1 && word == "一" && at + 1 < words.len() && words[at - 1].0 == words[at + 1].0 && words[at - 1].1 == "v" && !not_chinese(&words[at + 1].1) {
            if let Some(last) = merged.last_mut() {
                last.0 = format!("{}一{}", last.0, words[at + 1].0);
            }
            skip = true;
        } else {
            merged.push((word.clone(), tag.clone()));
        }
    }
    let mut joined: Vec<Tagged> = Vec::with_capacity(merged.len());
    for (word, tag) in merged {
        match joined.last_mut() {
            Some(last) if last.0 == "一" && !not_chinese(&tag) => last.0.push_str(&word),
            _ => joined.push((word, tag)),
        }
    }
    joined
}

/// `_merge_reduplication`: a word said again joined to itself (看看).
fn merge_repeated(words: Vec<Tagged>) -> Vec<Tagged> {
    let mut merged: Vec<Tagged> = Vec::with_capacity(words.len());
    for (word, tag) in words {
        match merged.last_mut() {
            Some(last) if last.0 == word && !not_chinese(&tag) => last.0.push_str(&word),
            _ => merged.push((word, tag)),
        }
    }
    merged
}

/// `_merge_continuous_three_tones` and its `_2`: a word joined to the one
/// before where `joins` says their finals call for it, as long as the one
/// before wasn't joined itself, isn't a character said twice, and the two
/// make three characters at most.
fn merge_third_tones(pinyin: &Pinyin, words: Vec<Tagged>, joins: impl Fn(&[String], &[String]) -> bool) -> Vec<Tagged> {
    let finals: Vec<Vec<String>> = words.iter().map(|(word, tag)| if not_chinese(tag) { vec!["0".to_string()] } else { finals_of(pinyin, word) }).collect();
    let mut merged: Vec<Tagged> = Vec::with_capacity(words.len());
    let mut joined_last = false;
    for at in 0..words.len() {
        let (word, tag) = &words[at];
        let mut joined = false;
        if !not_chinese(tag) && at >= 1 && joins(&finals[at - 1], &finals[at]) && !joined_last {
            let before = &words[at - 1].0;
            if !is_repeated(before) && before.chars().count() + word.chars().count() <= 3 {
                if let Some(last) = merged.last_mut() {
                    last.0.push_str(word);
                    joined = true;
                }
            }
        }
        if !joined {
            merged.push((word.clone(), tag.clone()));
        }
        joined_last = joined;
    }
    merged
}

/// `_merge_er`: 儿 joined to the word before it.
fn merge_er(words: Vec<Tagged>) -> Vec<Tagged> {
    let mut merged: Vec<Tagged> = Vec::with_capacity(words.len());
    for (word, tag) in words {
        match merged.last_mut() {
            Some(last) if word == "儿" && !not_chinese(&last.1) => last.0.push_str(&word),
            _ => merged.push((word, tag)),
        }
    }
    merged
}

/// `_is_reduplication`: two of the same character.
fn is_repeated(word: &str) -> bool {
    let chars: Vec<char> = word.chars().collect();
    chars.len() == 2 && chars[0] == chars[1]
}

/// A word's finals as `lazy_pinyin(word, Style.FINALS_TONE3,
/// neutral_tone_with_five=True)` gives them, 嗯 as n2, as misaki reads
/// them.
pub fn finals_of(pinyin: &Pinyin, word: &str) -> Vec<String> {
    let mut finals: Vec<String> = pinyin.readings(word).iter().map(final_tone3).collect();
    for (at, c) in word.chars().enumerate() {
        if c == '嗯' {
            if let Some(final_) = finals.get_mut(at) {
                *final_ = "n2".to_string();
            }
        }
    }
    finals
}

/// Python's `str.isnumeric` for one character (Unicode 15.1's numeric
/// types Digit, Decimal and Numeric, Han numerals among them), its ranges
/// as Python 3.13 gives them.
pub fn is_numeric(c: char) -> bool {
    let c = c as u32;
    let at = NUMERIC.partition_point(|&(_, last)| last < c);
    NUMERIC.get(at).is_some_and(|&(first, _)| first <= c)
}

const NUMERIC: [(u32, u32); 219] = [
    (0x30, 0x39), (0xB2, 0xB3), (0xB9, 0xB9), (0xBC, 0xBE), (0x660, 0x669), (0x6F0, 0x6F9), 
    (0x7C0, 0x7C9), (0x966, 0x96F), (0x9E6, 0x9EF), (0x9F4, 0x9F9), (0xA66, 0xA6F), (0xAE6, 0xAEF), 
    (0xB66, 0xB6F), (0xB72, 0xB77), (0xBE6, 0xBF2), (0xC66, 0xC6F), (0xC78, 0xC7E), (0xCE6, 0xCEF), 
    (0xD58, 0xD5E), (0xD66, 0xD78), (0xDE6, 0xDEF), (0xE50, 0xE59), (0xED0, 0xED9), (0xF20, 0xF33), 
    (0x1040, 0x1049), (0x1090, 0x1099), (0x1369, 0x137C), (0x16EE, 0x16F0), (0x17E0, 0x17E9), (0x17F0, 0x17F9), 
    (0x1810, 0x1819), (0x1946, 0x194F), (0x19D0, 0x19DA), (0x1A80, 0x1A89), (0x1A90, 0x1A99), (0x1B50, 0x1B59), 
    (0x1BB0, 0x1BB9), (0x1C40, 0x1C49), (0x1C50, 0x1C59), (0x2070, 0x2070), (0x2074, 0x2079), (0x2080, 0x2089), 
    (0x2150, 0x2182), (0x2185, 0x2189), (0x2460, 0x249B), (0x24EA, 0x24FF), (0x2776, 0x2793), (0x2CFD, 0x2CFD), 
    (0x3007, 0x3007), (0x3021, 0x3029), (0x3038, 0x303A), (0x3192, 0x3195), (0x3220, 0x3229), (0x3248, 0x324F), 
    (0x3251, 0x325F), (0x3280, 0x3289), (0x32B1, 0x32BF), (0x3405, 0x3405), (0x3483, 0x3483), (0x382A, 0x382A), 
    (0x3B4D, 0x3B4D), (0x4E00, 0x4E00), (0x4E03, 0x4E03), (0x4E07, 0x4E07), (0x4E09, 0x4E09), (0x4E24, 0x4E24), 
    (0x4E5D, 0x4E5D), (0x4E8C, 0x4E8C), (0x4E94, 0x4E94), (0x4E96, 0x4E96), (0x4EAC, 0x4EAC), (0x4EBF, 0x4EC0), 
    (0x4EDF, 0x4EDF), (0x4EE8, 0x4EE8), (0x4F0D, 0x4F0D), (0x4F70, 0x4F70), (0x4FE9, 0x4FE9), (0x5006, 0x5006), 
    (0x5104, 0x5104), (0x5146, 0x5146), (0x5169, 0x5169), (0x516B, 0x516B), (0x516D, 0x516D), (0x5341, 0x5341), 
    (0x5343, 0x5345), (0x534C, 0x534C), (0x53C1, 0x53C4), (0x56DB, 0x56DB), (0x58F1, 0x58F1), (0x58F9, 0x58F9), 
    (0x5E7A, 0x5E7A), (0x5EFE, 0x5EFF), (0x5F0C, 0x5F0E), (0x5F10, 0x5F10), (0x62D0, 0x62D0), (0x62FE, 0x62FE), 
    (0x634C, 0x634C), (0x67D2, 0x67D2), (0x6D1E, 0x6D1E), (0x6F06, 0x6F06), (0x7396, 0x7396), (0x767E, 0x767E), 
    (0x7695, 0x7695), (0x79ED, 0x79ED), (0x8086, 0x8086), (0x842C, 0x842C), (0x8CAE, 0x8CAE), (0x8CB3, 0x8CB3), 
    (0x8D30, 0x8D30), (0x920E, 0x920E), (0x94A9, 0x94A9), (0x9621, 0x9621), (0x9646, 0x9646), (0x964C, 0x964C), 
    (0x9678, 0x9678), (0x96F6, 0x96F6), (0xA620, 0xA629), (0xA6E6, 0xA6EF), (0xA830, 0xA835), (0xA8D0, 0xA8D9), 
    (0xA900, 0xA909), (0xA9D0, 0xA9D9), (0xA9F0, 0xA9F9), (0xAA50, 0xAA59), (0xABF0, 0xABF9), (0xF96B, 0xF96B), 
    (0xF973, 0xF973), (0xF978, 0xF978), (0xF9B2, 0xF9B2), (0xF9D1, 0xF9D1), (0xF9D3, 0xF9D3), (0xF9FD, 0xF9FD), 
    (0xFF10, 0xFF19), (0x10107, 0x10133), (0x10140, 0x10178), (0x1018A, 0x1018B), (0x102E1, 0x102FB), (0x10320, 0x10323), 
    (0x10341, 0x10341), (0x1034A, 0x1034A), (0x103D1, 0x103D5), (0x104A0, 0x104A9), (0x10858, 0x1085F), (0x10879, 0x1087F), 
    (0x108A7, 0x108AF), (0x108FB, 0x108FF), (0x10916, 0x1091B), (0x109BC, 0x109BD), (0x109C0, 0x109CF), (0x109D2, 0x109FF), 
    (0x10A40, 0x10A48), (0x10A7D, 0x10A7E), (0x10A9D, 0x10A9F), (0x10AEB, 0x10AEF), (0x10B58, 0x10B5F), (0x10B78, 0x10B7F), 
    (0x10BA9, 0x10BAF), (0x10CFA, 0x10CFF), (0x10D30, 0x10D39), (0x10E60, 0x10E7E), (0x10F1D, 0x10F26), (0x10F51, 0x10F54), 
    (0x10FC5, 0x10FCB), (0x11052, 0x1106F), (0x110F0, 0x110F9), (0x11136, 0x1113F), (0x111D0, 0x111D9), (0x111E1, 0x111F4), 
    (0x112F0, 0x112F9), (0x11450, 0x11459), (0x114D0, 0x114D9), (0x11650, 0x11659), (0x116C0, 0x116C9), (0x11730, 0x1173B), 
    (0x118E0, 0x118F2), (0x11950, 0x11959), (0x11C50, 0x11C6C), (0x11D50, 0x11D59), (0x11DA0, 0x11DA9), (0x11F50, 0x11F59), 
    (0x11FC0, 0x11FD4), (0x12400, 0x1246E), (0x16A60, 0x16A69), (0x16AC0, 0x16AC9), (0x16B50, 0x16B59), (0x16B5B, 0x16B61), 
    (0x16E80, 0x16E96), (0x1D2C0, 0x1D2D3), (0x1D2E0, 0x1D2F3), (0x1D360, 0x1D378), (0x1D7CE, 0x1D7FF), (0x1E140, 0x1E149), 
    (0x1E2F0, 0x1E2F9), (0x1E4F0, 0x1E4F9), (0x1E8C7, 0x1E8CF), (0x1E950, 0x1E959), (0x1EC71, 0x1ECAB), (0x1ECAD, 0x1ECAF), 
    (0x1ECB1, 0x1ECB4), (0x1ED01, 0x1ED2D), (0x1ED2F, 0x1ED3D), (0x1F100, 0x1F10C), (0x1FBF0, 0x1FBF9), (0x20001, 0x20001), 
    (0x20064, 0x20064), (0x200E2, 0x200E2), (0x20121, 0x20121), (0x2092A, 0x2092A), (0x20983, 0x20983), (0x2098C, 0x2098C), 
    (0x2099C, 0x2099C), (0x20AEA, 0x20AEA), (0x20AFD, 0x20AFD), (0x20B19, 0x20B19), (0x22390, 0x22390), (0x22998, 0x22998), 
    (0x23B1B, 0x23B1B), (0x2626D, 0x2626D), (0x2F890, 0x2F890), ];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn han_numerals_are_numbers_as_python_counts_them() {
        for c in ['一', '二', '十', '百', '千', '万', '亿', '零', '〇', '3', '٣', '½', '壹', '两'] {
            assert!(is_numeric(c), "{c}");
        }
        assert!(!is_numeric('个'));
        assert!(!is_numeric('a'));
    }
}
