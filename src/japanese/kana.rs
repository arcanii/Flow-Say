//! The sounds of the kana, as Kokoro's Japanese voices heard them: the IPA
//! misaki's first G2P gives each (the design's "Japanese", step 5), and the
//! rules for a pair, a small kana, っ, ー, ん and the marks that repeat.
//! The sounds are facts of the language, written out here; misaki's own
//! table (`HEPBURN`, in its `cutlet.py`) was read to have the same ones.

/// The sound of one kana, or of a pair said as one (`しゃ`), in hiragana;
/// the marks' table besides ([`mark`]).
pub fn sound(kana: &str) -> Option<&'static str> {
    Some(match kana {
        "あ" | "ぁ" => "a",
        "い" | "ぃ" => "i",
        "う" | "ぅ" => "ɯ",
        "え" | "ぇ" => "e",
        "お" | "ぉ" => "o",
        "か" | "ゕ" => "ka",
        "が" => "ɡa",
        "き" => "kʲi",
        "ぎ" => "ɡʲi",
        "く" => "kɯ",
        "ぐ" => "ɡɯ",
        "け" | "ゖ" => "ke",
        "げ" => "ɡe",
        "こ" => "ko",
        "ご" => "ɡo",
        "さ" => "sa",
        "ざ" => "ʣa",
        "し" => "ɕi",
        "じ" | "ぢ" => "ʥi",
        "す" => "sɨ",
        "ず" | "づ" => "zɨ",
        "せ" => "se",
        "ぜ" => "ʣe",
        "そ" => "so",
        "ぞ" => "ʣo",
        "た" => "ta",
        "だ" => "da",
        "ち" => "ʨi",
        "つ" => "ʦɨ",
        "て" => "te",
        "で" => "de",
        "と" => "to",
        "ど" => "do",
        "な" => "na",
        "に" => "ɲi",
        "ぬ" => "nɯ",
        "ね" => "ne",
        "の" => "no",
        "は" => "ha",
        "ば" => "ba",
        "ぱ" => "pa",
        "ひ" => "çi",
        "び" => "bʲi",
        "ぴ" => "pʲi",
        "ふ" => "ɸɯ",
        "ぶ" => "bɯ",
        "ぷ" => "pɯ",
        "へ" => "he",
        "べ" => "be",
        "ぺ" => "pe",
        "ほ" => "ho",
        "ぼ" => "bo",
        "ぽ" => "po",
        "ま" => "ma",
        "み" => "mʲi",
        "む" => "mɯ",
        "め" => "me",
        "も" => "mo",
        "や" | "ゃ" => "ja",
        "ゆ" | "ゅ" => "jɯ",
        "よ" | "ょ" => "jo",
        "ら" => "ɾa",
        "り" => "ɾʲi",
        "る" => "ɾɯ",
        "れ" => "ɾe",
        "ろ" => "ɾo",
        "わ" | "ゎ" => "βa",
        "ゐ" => "i",
        "ゑ" => "e",
        "を" => "o",
        "ゔ" => "vɯ",
        // Katakana with no hiragana of their own, kept as they are.
        "ヷ" => "va",
        "ヸ" => "vʲi",
        "ヹ" => "ve",
        "ヺ" => "vo",
        // Pairs said as one sound.
        "いぇ" => "je",
        "うぃ" => "βi",
        "うぇ" => "βe",
        "うぉ" => "βo",
        "きぇ" => "kʲe",
        "きゃ" => "kʲa",
        "きゅ" => "kʲɨ",
        "きょ" => "kʲo",
        "ぎゃ" => "ɡʲa",
        "ぎゅ" => "ɡʲɨ",
        "ぎょ" => "ɡʲo",
        "くぁ" => "kᵝa",
        "くぃ" => "kᵝi",
        "くぇ" => "kᵝe",
        "くぉ" => "kᵝo",
        "ぐぁ" => "ɡᵝa",
        "ぐぃ" => "ɡᵝi",
        "ぐぇ" => "ɡᵝe",
        "ぐぉ" => "ɡᵝo",
        "しぇ" => "ɕe",
        "しゃ" => "ɕa",
        "しゅ" => "ɕɨ",
        "しょ" => "ɕo",
        "じぇ" => "ʥe",
        "じゃ" | "ぢゃ" => "ʥa",
        "じゅ" | "ぢゅ" => "ʥɨ",
        "じょ" | "ぢょ" => "ʥo",
        "ちぇ" => "ʨe",
        "ちゃ" => "ʨa",
        "ちゅ" => "ʨɨ",
        "ちょ" => "ʨo",
        "つぁ" => "ʦa",
        "つぃ" => "ʦʲi",
        "つぇ" => "ʦe",
        "つぉ" => "ʦo",
        "てぃ" => "tʲi",
        "てゅ" => "tʲɨ",
        "でぃ" => "dʲi",
        "でゅ" => "dʲɨ",
        "とぅ" => "tɯ",
        "どぅ" => "dɯ",
        "にぇ" => "ɲe",
        "にゃ" => "ɲa",
        "にゅ" => "ɲɨ",
        "にょ" => "ɲo",
        "ひぇ" => "çe",
        "ひゃ" => "ça",
        "ひゅ" => "çɨ",
        "ひょ" => "ço",
        "びゃ" => "bʲa",
        "びゅ" => "bʲɨ",
        "びょ" => "bʲo",
        "ぴゃ" => "pʲa",
        "ぴゅ" => "pʲɨ",
        "ぴょ" => "pʲo",
        "ふぁ" => "ɸa",
        "ふぃ" => "ɸʲi",
        "ふぇ" => "ɸe",
        "ふぉ" => "ɸo",
        "ふゅ" => "ɸʲɨ",
        "ふょ" => "ɸʲo",
        "みゃ" => "mʲa",
        "みゅ" => "mʲɨ",
        "みょ" => "mʲo",
        "りゃ" => "ɾʲa",
        "りゅ" => "ɾʲɨ",
        "りょ" => "ɾʲo",
        "ゔぁ" => "va",
        "ゔぃ" => "vʲi",
        "ゔぇ" => "ve",
        "ゔぉ" => "vo",
        "ゔゅ" => "bʲɨ",
        "ゔょ" => "bʲo",
        _ => return None,
    })
}

/// A Japanese mark as Kokoro heard it: 。 a stop, 、 a comma, the quotes
/// curly, the corner brackets as parentheses, and the marks with nothing to
/// say (a voicing mark alone) as nothing.
pub fn mark(c: char) -> Option<&'static str> {
    Some(match c {
        '。' | '．' => ".",
        '、' | '，' => ",",
        '？' => "?",
        '！' => "!",
        '「' | '『' | '«' => "“",
        '」' | '』' | '»' => "”",
        '：' => ":",
        '；' => ";",
        '（' | '《' => "(",
        '）' | '》' => ")",
        '【' => "[",
        '】' => "]",
        '・' => " ",
        '～' | '〜' | '—' => "—",
        '\u{3099}' | '\u{309A}' | '゛' | '゜' => "",
        _ => return None,
    })
}

/// The small kana that take the vowel of the one before.
fn small(c: char) -> bool {
    matches!(c, 'ゃ' | 'ゅ' | 'ょ' | 'ぁ' | 'ぃ' | 'ぅ' | 'ぇ' | 'ぉ')
}

/// One kana's sound by itself, or a mark's.
fn alone(c: char) -> Option<&'static str> {
    let mut buffer = [0; 4];
    sound(c.encode_utf8(&mut buffer)).or_else(|| mark(c))
}

/// The sound of a pair `a` then `b`, if they're said as one.
fn pair(a: char, b: char) -> Option<&'static str> {
    sound(&format!("{a}{b}"))
}

/// The kana `c` with its voicing mark, for ゞ.
fn voiced(c: char) -> Option<char> {
    const PLAIN: &str = "かきくけこさしすせそたちつてとはひふへほ";
    const VOICED: &str = "がぎぐげござじずぜぞだぢづでどばびぶべぼ";
    let at = PLAIN.chars().position(|plain| plain == c)?;
    VOICED.chars().nth(at)
}

/// A word's kana, in hiragana, as its sounds: each kana by the one before
/// and after it, within the word.
pub fn sounds(kana: &str) -> String {
    let kana: Vec<char> = kana.chars().collect();
    let mut said = String::new();
    for (at, &c) in kana.iter().enumerate() {
        let before = at.checked_sub(1).map(|at| kana[at]);
        let after = kana.get(at + 1).copied();
        said.push_str(&sound_in(before, c, after));
    }
    said
}

/// The sound `c` makes between `before` and `after`.
fn sound_in(before: Option<char>, c: char, after: Option<char>) -> String {
    match c {
        // ゝ repeats the kana before it, ゞ with its voicing; 々 and 〃 say
        // nothing here, since how far back they reach can't be told.
        'ゝ' => return before.and_then(alone).unwrap_or_default().to_string(),
        'ゞ' => return before.and_then(voiced).and_then(alone).unwrap_or_default().to_string(),
        '々' | '〃' => return String::new(),
        _ => {}
    }
    // A pair is said once, by its second kana.
    if let Some(both) = before.and_then(|before| pair(before, c)) {
        return both.to_string();
    }
    if after.is_some_and(|after| pair(c, after).is_some()) {
        return String::new();
    }
    if let Some(next) = after.filter(|&after| small(after)) {
        // A kana before a small one that isn't a pair gives it its
        // consonant: ぴぇ is pʲ and e.
        if c == 'っ' {
            return String::new();
        }
        let mut own: String = alone(c).unwrap_or_default().to_string();
        own.pop();
        return own + alone(next).unwrap_or_default();
    }
    if small(c) {
        return String::new();
    }
    match c {
        'ー' => "ː".to_string(),
        'っ' => "ʔ".to_string(),
        'ん' => n_before(after).to_string(),
        _ => alone(c).unwrap_or_default().to_string(),
    }
}

/// ん by the kana after it: m before m, p and b; ŋ before k and ɡ; ɲ before
/// ɲ, ʨ and ʥ; n before n, t, d, ɾ and z; ɴ otherwise, and at a word's end.
fn n_before(after: Option<char>) -> &'static str {
    let Some(next) = after.and_then(alone) else { return "ɴ" };
    let first = next.chars().next();
    match first {
        Some('m' | 'p' | 'b') => "m",
        Some('k' | 'ɡ') => "ŋ",
        Some('ɲ' | 'ʨ' | 'ʥ') => "ɲ",
        Some('n' | 't' | 'd' | 'ɾ' | 'z') => "n",
        _ => "ɴ",
    }
}

/// Katakana as hiragana, as a word's reading is read: ァ to ヶ, and ヽ ヾ;
/// ヷ ヸ ヹ ヺ (with no hiragana) and ー as they are.
pub fn hiragana(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'ァ'..='ヶ' | 'ヽ' | 'ヾ' => char::from_u32(c as u32 - 0x60).unwrap_or(c),
            _ => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kana_has_its_sound_and_every_hiragana_is_in_the_table() {
        assert_eq!(sounds("こんにちは"), "koɲɲiʨiha");
        assert_eq!(sounds("ふじさん"), "ɸɯʥisaɴ");
        assert_eq!(sounds("つくえ"), "ʦɨkɯe");
        // Every hiragana from ぁ to ゖ is in the table but っ and ん, which
        // have rules of their own.
        for c in 'ぁ'..='ゖ' {
            assert!(c == 'っ' || c == 'ん' || alone(c).is_some(), "{c} has no sound");
        }
    }

    #[test]
    fn a_pair_is_said_as_one_sound() {
        assert_eq!(sounds("しゃしん"), "ɕaɕiɴ");
        assert_eq!(sounds("きょう"), "kʲoɯ");
        assert_eq!(sounds("てぃー"), "tʲiː");
        assert_eq!(sounds("くぁ"), "kᵝa");
    }

    #[test]
    fn a_kana_before_a_small_one_that_isnt_a_pair_gives_it_its_consonant() {
        assert_eq!(sounds("ぴぇ"), "pʲe");
        assert_eq!(sounds("てゃ"), "tja");
        // A small kana alone, or after っ, says nothing more.
        assert_eq!(sounds("ぁ"), "");
        assert_eq!(sounds("っゃ"), "");
    }

    #[test]
    fn small_tsu_is_a_stop_and_the_long_mark_a_length() {
        assert_eq!(sounds("ちょっと"), "ʨoʔto");
        assert_eq!(sounds("とーきょー"), "toːkʲoː");
    }

    #[test]
    fn n_is_said_by_what_follows_it() {
        assert_eq!(sounds("さんま"), "samma");
        assert_eq!(sounds("さんぽ"), "sampo");
        assert_eq!(sounds("りんご"), "ɾʲiŋɡo");
        assert_eq!(sounds("こんにゃく"), "koɲɲakɯ");
        assert_eq!(sounds("かんじ"), "kaɲʥi");
        assert_eq!(sounds("せんせい"), "seɴsei");
        assert_eq!(sounds("ほんだ"), "honda");
        assert_eq!(sounds("ほん"), "hoɴ");
    }

    #[test]
    fn the_repeating_marks_repeat_the_kana_before() {
        assert_eq!(sounds("いすゞ"), "isɨzɨ");
        assert_eq!(sounds("こゝろ"), "kokoɾo");
        assert_eq!(sounds("々"), "");
    }

    #[test]
    fn marks_become_kokoros() {
        assert_eq!(sounds("「はい」。"), "“hai”.");
        assert_eq!(sounds("あ、い"), "a,i");
        assert_eq!(mark('・'), Some(" "));
        assert_eq!(mark('a'), None);
    }

    #[test]
    fn katakana_are_read_as_hiragana() {
        assert_eq!(hiragana("トーキョー"), "とーきょー");
        assert_eq!(hiragana("ヴァイオリン"), "ゔぁいおりん");
        assert_eq!(hiragana("ヷヽ"), "ヷゝ");
        assert_eq!(sounds(&hiragana("ヴァイオリン")), "vaioɾʲiɴ");
    }
}
