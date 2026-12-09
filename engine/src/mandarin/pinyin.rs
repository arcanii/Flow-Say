//! Pinyin for Mandarin's words (the design's "Mandarin", step 5), as
//! pypinyin 0.55.0's `lazy_pinyin(word, Style.TONE3,
//! neutral_tone_with_five=True)` gives it for misaki: the word cut again,
//! longest first, into the phrases of pypinyin's own `phrases_dict.json`,
//! as its `mmseg` cuts it; a phrase read as the dictionary has it, and any
//! other character by the first of its readings in `pinyin_dict.json`;
//! each syllable written with its tone as a digit at its end, `ü` as `v`,
//! and 5 for the neutral tone. Both dictionaries are pypinyin's, carried
//! byte for byte (`third_party/pypinyin/`, MIT), and read the first time a
//! Mandarin voice speaks. Written from pypinyin's rules; none of its code
//! is taken.
//!
//! flow-say-zh's v1.1 Mandarin reads more (the design's "Packs"):
//! pypinyin-dict's `large_pinyin` phrases over pypinyin's own, misaki's few
//! over those and 地 as `de` ([`Pinyin::for_v11`]), and each syllable as
//! pypinyin's strict `INITIALS` and `FINALS_TONE3` give it ([`initial`],
//! [`final_tone3`]).

use std::collections::HashMap;

use serde_json::Value;

/// pypinyin's phrases: each a list of its characters' readings.
const PHRASES: &str = include_str!("../../../third_party/pypinyin/phrases_dict.json");
/// pypinyin's characters, by their code points: their readings, the first
/// the one said.
const CHARACTERS: &str = include_str!("../../../third_party/pypinyin/pinyin_dict.json");

/// misaki's own phrases, loaded over the others by its v1.1 frontend
/// (`ZHFrontend.phrases_dict`, Apache-2.0), in the notation it gives them,
/// a tone's digit after the vowel it marks, which pypinyin keeps as it is
/// and reads as it reads any.
const MISAKIS: [(&str, &str); 16] = [
    ("开户行", "ka1i hu4 hang2"),
    ("发卡行", "fa4 ka3 hang2"),
    ("放款行", "fa4ng kua3n hang2"),
    ("茧行", "jia3n hang2"),
    ("行号", "hang2 ha4o"),
    ("各地", "ge4 di4"),
    ("借还款", "jie4 hua2n kua3n"),
    ("时间为", "shi2 jia1n we2i"),
    ("为准", "we2i zhu3n"),
    ("色差", "se4 cha1"),
    ("嗲", "dia3"),
    ("呗", "bei5"),
    ("不", "bu4"),
    ("咗", "zuo5"),
    ("嘞", "lei5"),
    ("掺和", "chan1 huo5"),
];

/// pypinyin's dictionaries, read.
pub struct Pinyin {
    /// Each phrase's readings, the first of each character's.
    phrases: Phrases,
    /// Each character's first reading.
    characters: HashMap<char, String>,
}

/// What pypinyin gives one character of a word: a reading, in its
/// dictionary's notation, or the run of what isn't Han as it is.
#[derive(Debug, Clone, PartialEq)]
pub enum Reading {
    Pinyin(String),
    Other(String),
}

impl Pinyin {
    /// The dictionaries carried, read.
    pub fn load() -> Result<Self, String> {
        Self::from(PHRASES, CHARACTERS)
    }

    /// What misaki's v1.1 frontend reads with: pypinyin's own, then
    /// `large`'s phrases (pypinyin-dict's `large_pinyin`, as the pack's
    /// `share/large_pinyin.txt` writes them: `phrase: reading reading`)
    /// over them, then misaki's own over those, and 地 read `de`.
    pub fn for_v11(large: &str) -> Result<Self, String> {
        let mut pinyin = Self::load()?;
        for (number, line) in large.lines().enumerate() {
            let Some((phrase, readings)) = line.split_once(": ") else {
                return Err(format!("large_pinyin.txt, line {}: no `: `", number + 1));
            };
            pinyin.phrases.add(phrase, readings.split(' '));
        }
        for (phrase, readings) in MISAKIS {
            pinyin.phrases.add(phrase, readings.split(' '));
        }
        pinyin.phrases.finish();
        pinyin.characters.insert('地', "de".to_string());
        Ok(pinyin)
    }

    /// Dictionaries as pypinyin writes them: `{"银行": [["yín"], ["háng"]]}`
    /// and `{"34892": "xíng,háng"}`.
    pub fn from(phrases: &str, characters: &str) -> Result<Self, String> {
        let read = |what: &str, text: &str| serde_json::from_str::<serde_json::Map<String, Value>>(text).map_err(|error| format!("pypinyin's {what}: {error}"));
        let mut kept = Phrases::default();
        for (phrase, readings) in read("phrases", phrases)? {
            let readings: Option<Vec<&str>> = readings.as_array().map(|readings| readings.iter().filter_map(|reading| reading.get(0).and_then(Value::as_str)).collect());
            let Some(readings) = readings.filter(|readings| readings.len() == phrase.chars().count()) else { continue };
            kept.add(&phrase, readings.into_iter());
        }
        kept.finish();
        let mut each = HashMap::new();
        for (code, readings) in read("characters", characters)? {
            let character = code.parse::<u32>().ok().and_then(char::from_u32);
            let first = readings.as_str().and_then(|readings| readings.split(',').next()).filter(|first| !first.is_empty());
            if let (Some(character), Some(first)) = (character, first) {
                each.insert(character, first.to_string());
            }
        }
        Ok(Self { phrases: kept, characters: each })
    }

    /// The syllables of `word`, in pinyin with their tones as digits
    /// (`yin2`, `hang2`). A character in neither dictionary has none.
    pub fn of(&self, word: &str) -> Vec<String> {
        let mut syllables = Vec::new();
        for part in self.cut(word) {
            match self.phrases.get(part) {
                Some(readings) => syllables.extend(readings.map(tone3)),
                None => syllables.extend(part.chars().filter_map(|c| self.characters.get(&c)).map(|reading| tone3(reading))),
            }
        }
        syllables.retain(|syllable| !syllable.is_empty());
        syllables
    }

    /// What `lazy_pinyin(word)` reads each character of `word` as, before
    /// a style writes it: its runs of Han characters (as pypinyin's
    /// `RE_HANS` finds them) cut into phrases, a phrase's characters as it
    /// has them and any other's by its first reading, or the character
    /// itself where it has none; a run of anything else one item, as it is.
    pub fn readings(&self, word: &str) -> Vec<Reading> {
        let mut readings = Vec::new();
        for (han, run) in runs(word, is_pypinyin_han) {
            if !han {
                readings.push(Reading::Other(run.to_string()));
                continue;
            }
            for part in self.cut(run) {
                match self.phrases.get(part) {
                    Some(each) => readings.extend(each.map(|reading| Reading::Pinyin(reading.to_string()))),
                    None => readings.extend(part.chars().map(|c| Reading::Pinyin(self.characters.get(&c).cloned().unwrap_or_else(|| c.to_string())))),
                }
            }
        }
        readings
    }

    /// `text` cut into phrases, longest first, as pypinyin's `mmseg` cuts
    /// it, strict: from each place, the longest run that's a phrase, or
    /// else one character; a run stops growing where nothing begins with it.
    /// Where all that's left begins a phrase but holds none, it's cut into
    /// its characters, all of them, as `mmseg` cuts it.
    pub fn cut<'a>(&self, text: &'a str) -> Vec<&'a str> {
        let mut parts = Vec::new();
        let mut rest = text;
        while !rest.is_empty() {
            let ends: Vec<usize> = rest.char_indices().skip(1).map(|(at, _)| at).chain(std::iter::once(rest.len())).collect();
            let mut longest = 0;
            let mut all_begin = true;
            for &end in &ends {
                let run = &rest[..end];
                if !self.phrases.begins(run) {
                    all_begin = false;
                    break;
                }
                if self.phrases.get(run).is_some() {
                    longest = end;
                }
            }
            if longest == 0 && all_begin {
                let mut start = 0;
                for &end in &ends {
                    parts.push(&rest[start..end]);
                    start = end;
                }
                break;
            }
            let end = if longest > 0 { longest } else { ends[0] };
            parts.push(&rest[..end]);
            rest = &rest[end..];
        }
        parts
    }
}

/// Phrases and their readings, kept as lines of one text and sorted, so
/// that a phrase, and whether any phrase begins with a run (pypinyin's
/// `PrefixSet`), are each found by halving: 460,000 phrases cost a tenth
/// of what a map and a set of every start would.
#[derive(Default)]
struct Phrases {
    /// `phrase\treadings\n`, the readings with spaces between.
    text: String,
    /// Each line's start, its tab, and its end.
    lines: Vec<(u32, u32, u32)>,
}

impl Phrases {
    /// `phrase` read as `readings`, over any reading it had.
    fn add<'a>(&mut self, phrase: &str, readings: impl Iterator<Item = &'a str>) {
        let start = self.text.len() as u32;
        self.text.push_str(phrase);
        let tab = self.text.len() as u32;
        self.text.push('\t');
        for (at, reading) in readings.enumerate() {
            if at > 0 {
                self.text.push(' ');
            }
            self.text.push_str(reading);
        }
        self.lines.push((start, tab, self.text.len() as u32));
        self.text.push('\n');
    }

    /// Sorted by phrase, each phrase's last reading kept, as a later
    /// dictionary loaded over an earlier one keeps it.
    fn finish(&mut self) {
        let text = &self.text;
        self.lines.sort_by(|a, b| text[a.0 as usize..a.1 as usize].cmp(&text[b.0 as usize..b.1 as usize]));
        let mut kept: Vec<(u32, u32, u32)> = Vec::with_capacity(self.lines.len());
        for line in self.lines.drain(..) {
            match kept.last_mut() {
                Some(last) if text[last.0 as usize..last.1 as usize] == text[line.0 as usize..line.1 as usize] => *last = line,
                _ => kept.push(line),
            }
        }
        self.lines = kept;
    }

    fn phrase(&self, line: &(u32, u32, u32)) -> &str {
        &self.text[line.0 as usize..line.1 as usize]
    }

    /// The first line whose phrase isn't before `run`.
    fn from(&self, run: &str) -> usize {
        self.lines.partition_point(|line| self.phrase(line) < run)
    }

    fn get(&self, phrase: &str) -> Option<impl Iterator<Item = &str>> {
        let line = self.lines.get(self.from(phrase)).filter(|line| self.phrase(line) == phrase)?;
        Some(self.text[line.1 as usize + 1..line.2 as usize].split(' '))
    }

    fn begins(&self, run: &str) -> bool {
        self.lines.get(self.from(run)).is_some_and(|line| self.phrase(line).starts_with(run))
    }
}

/// Whether pypinyin counts `c` a Han character it may read (its `RE_HANS`
/// with four-byte characters).
fn is_pypinyin_han(c: char) -> bool {
    matches!(c,
        '\u{3007}' | '\u{E815}'..='\u{E864}' | '\u{FA18}' | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}'
        | '\u{20000}'..='\u{2A6DF}' | '\u{2A703}'..='\u{2B73F}' | '\u{2B740}'..='\u{2B81D}' | '\u{2B825}'..='\u{2BF6E}'
        | '\u{2C029}'..='\u{2CE93}' | '\u{2D016}' | '\u{2D11B}'..='\u{2EBD9}' | '\u{2F80A}'..='\u{2FA1F}' | '\u{30000}'..='\u{3134A}'
        | '\u{31350}'..='\u{32389}')
}

/// `text` cut into runs of what `kind` says yes to, and of what it says no
/// to, in order.
fn runs(text: &str, kind: impl Fn(char) -> bool) -> Vec<(bool, &str)> {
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

/// A syllable in pinyin with tone marks (`zhōng`, `lǜ`, `ḿ`, `de`) as
/// pypinyin's TONE3 writes it with `neutral_tone_with_five`: the letters
/// without the mark, `ü` as `v`, and the tone's digit at the end, 5 where
/// there's none.
pub fn tone3(marked: &str) -> String {
    let mut letters = String::with_capacity(marked.len());
    let mut tone = None;
    for c in marked.chars() {
        let (base, marked_tone) = match c {
            'ā' => ('a', 1),
            'á' => ('a', 2),
            'ǎ' => ('a', 3),
            'à' => ('a', 4),
            'ē' => ('e', 1),
            'é' => ('e', 2),
            'ě' => ('e', 3),
            'è' => ('e', 4),
            'ī' => ('i', 1),
            'í' => ('i', 2),
            'ǐ' => ('i', 3),
            'ì' => ('i', 4),
            'ō' => ('o', 1),
            'ó' => ('o', 2),
            'ǒ' => ('o', 3),
            'ò' => ('o', 4),
            'ū' => ('u', 1),
            'ú' => ('u', 2),
            'ǔ' => ('u', 3),
            'ù' => ('u', 4),
            'ǖ' => ('v', 1),
            'ǘ' => ('v', 2),
            'ǚ' => ('v', 3),
            'ǜ' => ('v', 4),
            'ü' => ('v', 0),
            'ń' => ('n', 2),
            'ň' => ('n', 3),
            'ǹ' => ('n', 4),
            'ḿ' => ('m', 2),
            'ế' => ('ê', 2),
            'ề' => ('ê', 4),
            // The marks pypinyin writes apart, after m and ê.
            '\u{0304}' => ('\0', 1),
            '\u{0301}' => ('\0', 2),
            '\u{030C}' => ('\0', 3),
            '\u{0300}' => ('\0', 4),
            _ => (c, 0),
        };
        if base != '\0' {
            letters.push(base);
        }
        if marked_tone > 0 {
            tone = Some(marked_tone);
        }
    }
    if letters.is_empty() {
        return letters;
    }
    letters.push(char::from(b'0' + tone.unwrap_or(5)));
    letters
}

/// The initials in the order pypinyin tries them, `zh` before `z`; `y` and
/// `w` only where the reading isn't strict.
const INITIALS: [&str; 23] = ["b", "p", "m", "f", "d", "t", "n", "l", "g", "k", "h", "j", "q", "x", "zh", "ch", "sh", "r", "z", "c", "s", "y", "w"];
/// How many of them a strict reading has.
const STRICT: usize = 21;
/// The finals of the Scheme for the Chinese Phonetic Alphabet, as
/// pypinyin lists them.
const FINALS: [&str; 37] = [
    "i", "u", "ü", "a", "ia", "ua", "o", "uo", "e", "ie", "üe", "ai", "uai", "ei", "uei", "ao", "iao", "ou", "iou", "an", "ian", "uan", "üan", "en", "in", "uen", "ün", "ang", "iang", "uang", "eng", "ing", "ueng", "ong", "iong", "er", "ê",
];

/// A reading's initial as pypinyin's strict `INITIALS` gives it (`zh`, or
/// nothing for `wǒ`); a run that isn't Han is its own.
pub fn initial(reading: &Reading) -> String {
    match reading {
        Reading::Pinyin(pinyin) => initial_of(pinyin, STRICT).to_string(),
        Reading::Other(text) => text.clone(),
    }
}

/// A reading's final as pypinyin's strict `FINALS_TONE3` gives it with
/// `neutral_tone_with_five`: as the Scheme writes it after no initial
/// (`wǒ` is `uo3`, `yún` `vn2`, `guì` `uei4`), `ü` as `v`, its tone's
/// digit at the end, 5 for none, and nothing where it has no final (`ḿ`);
/// a run that isn't Han is its own.
pub fn final_tone3(reading: &Reading) -> String {
    let pinyin = match reading {
        Reading::Pinyin(pinyin) => pinyin.replace('5', ""),
        Reading::Other(text) => return text.clone(),
    };
    let numbered = numbered(&pinyin);
    let toneless: String = numbered.chars().filter(|c| !c.is_numeric()).collect::<String>().replace('v', "ü");
    let mut final_ = final_of(&toneless).replace('ü', "v");
    if final_.is_empty() {
        return final_;
    }
    final_.push(numbered.chars().find(|c| c.is_ascii_digit()).unwrap_or('5'));
    final_
}

/// The first initial `pinyin` begins with, of the first `how_many`.
fn initial_of(pinyin: &str, how_many: usize) -> &'static str {
    INITIALS[..how_many].iter().find(|initial| pinyin.starts_with(*initial)).copied().unwrap_or("")
}

/// A toneless reading's final, strict: what's after its initial once the
/// Scheme's spellings are undone, if that's a final, else what's after `y`
/// or `w`, if that is, else nothing.
fn final_of(toneless: &str) -> String {
    let pinyin = scheme(toneless);
    let after = &pinyin[initial_of(&pinyin, STRICT).len()..];
    if FINALS.contains(&after) {
        return after.to_string();
    }
    let after = &pinyin[initial_of(&pinyin, INITIALS.len()).len()..];
    if FINALS.contains(&after) {
        return after.to_string();
    }
    String::new()
}

/// A toneless reading with the Scheme's shortened spellings undone, as
/// pypinyin's `convert_finals` undoes them: `yi` `i`, `ya` `ia`, `yu` `ü`,
/// `wu` `u`, `wa` `ua` (where that leaves a final); `ju`, `qu` and `xu` with
/// `ü`; and `iu`, `ui` and `un` after an initial as `iou`, `uei` and `uen`.
fn scheme(toneless: &str) -> String {
    let mut pinyin = toneless.to_string();
    if let Some(rest) = toneless.strip_prefix('y') {
        pinyin = match rest.chars().next() {
            Some('u') => format!("ü{}", &rest[1..]),
            Some('i') => rest.to_string(),
            _ => format!("i{rest}"),
        };
    }
    if let Some(rest) = toneless.strip_prefix('w') {
        pinyin = if rest.starts_with('u') { rest.to_string() } else { format!("u{rest}") };
    }
    if !FINALS.contains(&pinyin.as_str()) {
        pinyin = toneless.to_string();
    }
    for initial in ["j", "q", "x"] {
        if let Some(rest) = pinyin.strip_prefix(initial).and_then(|rest| rest.strip_prefix('u')) {
            pinyin = format!("{initial}ü{rest}");
            break;
        }
    }
    let letters = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_lowercase());
    if let Some(before) = pinyin.strip_suffix("iu").filter(|before| letters(before)) {
        pinyin = format!("{before}iou");
    }
    let after_letter = |before: &str| before.chars().last().is_some_and(|c| c.is_ascii_lowercase());
    if let Some(before) = pinyin.strip_suffix("ui").filter(|before| after_letter(before)) {
        pinyin = format!("{before}uei");
    }
    if let Some(before) = pinyin.strip_suffix("un").filter(|before| after_letter(before)) {
        pinyin = format!("{before}uen");
    }
    pinyin
}

/// A reading with each tone mark a digit after its letter, as pypinyin's
/// `replace_symbol_to_number` writes it: `ā` `a1`, `ü` `v`, `ế` `ê2`, `m̄`
/// `m1`.
fn numbered(pinyin: &str) -> String {
    let mut out = String::with_capacity(pinyin.len() + 2);
    for c in pinyin.chars() {
        let (letter, tone) = match c {
            'ā' => ("a", "1"),
            'á' => ("a", "2"),
            'ǎ' => ("a", "3"),
            'à' => ("a", "4"),
            'ē' => ("e", "1"),
            'é' => ("e", "2"),
            'ě' => ("e", "3"),
            'è' => ("e", "4"),
            'ō' => ("o", "1"),
            'ó' => ("o", "2"),
            'ǒ' => ("o", "3"),
            'ò' => ("o", "4"),
            'ī' => ("i", "1"),
            'í' => ("i", "2"),
            'ǐ' => ("i", "3"),
            'ì' => ("i", "4"),
            'ū' => ("u", "1"),
            'ú' => ("u", "2"),
            'ǔ' => ("u", "3"),
            'ù' => ("u", "4"),
            'ü' => ("v", ""),
            'ǖ' => ("v", "1"),
            'ǘ' => ("v", "2"),
            'ǚ' => ("v", "3"),
            'ǜ' => ("v", "4"),
            'ń' => ("n", "2"),
            'ň' => ("n", "3"),
            'ǹ' => ("n", "4"),
            'ḿ' => ("m", "2"),
            'ế' => ("ê", "2"),
            'ề' => ("ê", "4"),
            _ => {
                out.push(c);
                continue;
            }
        };
        out.push_str(letter);
        out.push_str(tone);
    }
    out.replace("m\u{0304}", "m1").replace("m\u{0300}", "m4").replace("ê\u{0304}", "ê1").replace("ê\u{030C}", "ê3")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> Pinyin {
        let phrases = r#"{"银行": [["yín"], ["háng"]], "中国": [["zhōng"], ["guó"]], "中国人": [["zhōng"], ["guó"], ["rén"]], "人民": [["rén"], ["mín"]], "一点儿": [["yī"], ["diǎn"], ["er"]]}"#;
        let characters = r#"{"34892": "xíng,háng,héng", "20013": "zhōng,zhòng", "22269": "guó", "20154": "rén", "27665": "mín", "38134": "yín", "30340": "de,dí,dì", "32511": "lǜ,lù"}"#;
        Pinyin::from(phrases, characters).unwrap()
    }

    #[test]
    fn tone_marks_become_a_digit_at_the_end_and_none_is_five() {
        assert_eq!(tone3("zhōng"), "zhong1");
        assert_eq!(tone3("guó"), "guo2");
        assert_eq!(tone3("hǎo"), "hao3");
        assert_eq!(tone3("shì"), "shi4");
        assert_eq!(tone3("de"), "de5");
        assert_eq!(tone3("lǜ"), "lv4");
        assert_eq!(tone3("lüe"), "lve5");
        assert_eq!(tone3("ń"), "n2");
        assert_eq!(tone3("m\u{0304}"), "m1");
        assert_eq!(tone3("ê\u{030C}"), "ê3");
        assert_eq!(tone3(""), "");
    }

    #[test]
    fn a_word_is_cut_into_phrases_longest_first() {
        let pinyin = small();
        assert_eq!(pinyin.cut("中国人民"), ["中国人", "民"]);
        assert_eq!(pinyin.cut("人民银行"), ["人民", "银行"]);
        assert_eq!(pinyin.cut("的中国"), ["的", "中国"]);
        assert_eq!(pinyin.cut("行"), ["行"]);
    }

    #[test]
    fn a_phrase_is_read_as_the_dictionary_has_it_and_a_character_by_its_first_reading() {
        let pinyin = small();
        assert_eq!(pinyin.of("银行"), ["yin2", "hang2"]);
        assert_eq!(pinyin.of("行"), ["xing2"]);
        assert_eq!(pinyin.of("中国人民"), ["zhong1", "guo2", "ren2", "min2"]);
        assert_eq!(pinyin.of("一点儿"), ["yi1", "dian3", "er5"]);
        assert_eq!(pinyin.of("绿"), ["lv4"]);
        // A character in neither has no syllable.
        assert_eq!(pinyin.of("中㐀"), ["zhong1"]);
    }

    #[test]
    fn pypinyins_own_dictionaries_read() {
        let pinyin = Pinyin::load().unwrap();
        assert_eq!(pinyin.phrases.lines.len(), 47_111);
        assert_eq!(pinyin.characters.len(), 41_923);
        assert_eq!(pinyin.of("银行"), ["yin2", "hang2"]);
        assert_eq!(pinyin.of("行"), ["xing2"]);
        assert_eq!(pinyin.of("你好"), ["ni3", "hao3"]);
        // 东西 isn't one of its phrases, so 西 has its own tone, as misaki's path reads it.
        assert_eq!(pinyin.of("东西"), ["dong1", "xi1"]);
    }

    /// Each of `word`'s readings as strict initials and finals, as
    /// `lazy_pinyin` gives them in `Style.INITIALS` and `Style.FINALS_TONE3`.
    fn strict(pinyin: &Pinyin, word: &str) -> (Vec<String>, Vec<String>) {
        let readings = pinyin.readings(word);
        (readings.iter().map(initial).collect(), readings.iter().map(final_tone3).collect())
    }

    #[test]
    fn strict_initials_and_finals_undo_the_schemes_spellings() {
        let pinyin = small();
        let of = |word: &str| strict(&pinyin, word);
        // As pypinyin 0.55.0 gives each.
        assert_eq!(of("中国"), (vec!["zh".into(), "g".into()], vec!["ong1".into(), "uo2".into()]));
        assert_eq!(of("绿"), (vec!["l".into()], vec!["v4".into()]));
        assert_eq!(of("中a3"), (vec!["zh".into(), "a3".into()], vec!["ong1".into(), "a3".into()]));
        let each = |reading: &str| (initial(&Reading::Pinyin(reading.into())), final_tone3(&Reading::Pinyin(reading.into())));
        assert_eq!(each("wǒ"), ("".into(), "uo3".into()));
        assert_eq!(each("yún"), ("".into(), "vn2".into()));
        assert_eq!(each("yuè"), ("".into(), "ve4".into()));
        assert_eq!(each("yòng"), ("".into(), "iong4".into()));
        assert_eq!(each("wèi"), ("".into(), "uei4".into()));
        assert_eq!(each("guì"), ("g".into(), "uei4".into()));
        assert_eq!(each("liú"), ("l".into(), "iou2".into()));
        assert_eq!(each("lùn"), ("l".into(), "uen4".into()));
        assert_eq!(each("jūn"), ("j".into(), "vn1".into()));
        assert_eq!(each("yī"), ("".into(), "i1".into()));
        assert_eq!(each("shí"), ("sh".into(), "i2".into()));
        assert_eq!(each("ér"), ("".into(), "er2".into()));
        assert_eq!(each("de"), ("d".into(), "e5".into()));
        assert_eq!(each("ḿ"), ("".into(), "".into()));
        assert_eq!(each("hm"), ("h".into(), "".into()));
        assert_eq!(each("ka1i"), ("k".into(), "ai1".into()), "misaki's notation, read as pypinyin reads it");
    }

    #[test]
    fn v11_reads_large_pinyins_phrases_over_pypinyins_and_misakis_over_both() {
        let pinyin = Pinyin::for_v11("开户行: kāi hù xíng\n银行: yín hang").unwrap();
        assert_eq!(pinyin.of("银行"), ["yin2", "hang5"]);
        assert_eq!(strict(&pinyin, "开户行").1, ["ai1", "u4", "ang2"]);
        assert_eq!(strict(&pinyin, "地").1, ["e5"]);
    }
}
