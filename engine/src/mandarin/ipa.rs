//! Pinyin's sounds as Kokoro's Mandarin voices heard them (the design's
//! "Mandarin", step 6): misaki gave them pinyin-to-ipa's sounds, its first
//! choice where it has two, with the tones turned into arrows. A syllable's
//! initial and final are found as the Chinese pinyin scheme has them,
//! strict, as pypinyin finds them (y and w aren't initials, ya is ia, iu is
//! iou, u after j, q or x is ü), then each is said by the tables here, the
//! tone's arrow in its vowel's place. The sounds are facts, written out from
//! the scheme; none of pinyin-to-ipa's code is taken.

/// The initials, as the scheme has them: y and w aren't among them. Each
/// is looked for in this order, so zh, ch and sh come before z, c and s.
const INITIALS: [(&str, &str); 21] = [
    ("b", "p"),
    ("p", "pʰ"),
    ("m", "m"),
    ("f", "f"),
    ("d", "t"),
    ("t", "tʰ"),
    ("n", "n"),
    ("l", "l"),
    ("g", "k"),
    ("k", "kʰ"),
    ("h", "x"),
    ("j", "ʨ"),
    ("q", "ʨʰ"),
    ("x", "ɕ"),
    // ꭧ (U+AB67) stands for ʈʂ in Kokoro's vocabulary, as misaki writes it.
    ("zh", "\u{AB67}"),
    ("ch", "\u{AB67}ʰ"),
    ("sh", "ʂ"),
    ("r", "ɻ"),
    ("z", "ʦ"),
    ("c", "ʦʰ"),
    ("s", "s"),
];

/// The finals' sounds, `0` where the tone goes: after the vowel at the
/// heart of it, before a final n or ŋ. misaki's glides (ai̯, au̯) lose
/// their U+032F, as misaki takes it out.
const FINALS: [(&str, &str); 35] = [
    ("a", "a0"),
    ("ai", "ai0"),
    ("an", "a0n"),
    ("ang", "a0ŋ"),
    ("ao", "au0"),
    ("e", "ɤ0"),
    ("ei", "ei0"),
    ("en", "ə0n"),
    ("eng", "ə0ŋ"),
    ("i", "i0"),
    ("ia", "ja0"),
    ("ian", "jɛ0n"),
    ("iang", "ja0ŋ"),
    ("iao", "jau0"),
    ("ie", "je0"),
    ("in", "i0n"),
    ("iou", "jou0"),
    ("ing", "i0ŋ"),
    ("iong", "jʊ0ŋ"),
    ("ong", "ʊ0ŋ"),
    ("ou", "ou0"),
    ("u", "u0"),
    ("uei", "wei0"),
    ("ua", "wa0"),
    ("uai", "wai0"),
    ("uan", "wa0n"),
    ("uen", "wə0n"),
    ("uang", "wa0ŋ"),
    ("ueng", "wə0ŋ"),
    ("uo", "wo0"),
    // o after b, p, m or f is uo, as the scheme writes it.
    ("o", "wo0"),
    ("ü", "y0"),
    ("üe", "ɥe0"),
    ("üan", "ɥɛ0n"),
    ("ün", "y0n"),
];

/// Syllables said alone, before any initial or final is looked for: the
/// interjections, and the nasals said as syllables of their own (嗯 n,
/// 呣 m, 哼 hng).
const ALONE: [(&str, &str); 9] = [
    ("io", "jɔ0"),
    ("ê", "ɛ0"),
    ("er", "ɚ0"),
    ("o", "ɔ0"),
    ("hm", "hm0"),
    ("hng", "hŋ0"),
    ("m", "m0"),
    ("n", "n0"),
    ("ng", "ŋ0"),
];

/// The finals as the scheme lists them, which the y and w of a syllable
/// with no initial are taken back to only where they make one.
const SCHEME_FINALS: [&str; 37] = [
    "i", "u", "ü", "a", "ia", "ua", "o", "uo", "e", "ie", "üe", "ai", "uai", "ei", "uei", "ao", "iao", "ou", "iou", "an", "ian", "uan", "üan", "en", "in",
    "uen", "ün", "ang", "iang", "uang", "eng", "ing", "ueng", "ong", "iong", "er", "ê",
];

/// A tone's arrow, as misaki turns pinyin-to-ipa's tone letters into
/// Kokoro's: ˥ the first, ˧˥ the second, ˧˩˧ the third, ˥˩ the fourth, and
/// nothing for the neutral tone.
fn arrow(tone: u8) -> &'static str {
    match tone {
        1 => "→",
        2 => "↗",
        3 => "↓",
        4 => "↘",
        _ => "",
    }
}

/// A syllable in pinyin with its tone as a digit at its end (`zhong1`,
/// `lv4`, `de5`; none is the neutral tone), in Kokoro's symbols. None for
/// one that isn't a syllable of Mandarin.
pub fn sounds(syllable: &str) -> Option<String> {
    let (letters, tone) = match syllable.char_indices().last() {
        Some((at, digit @ '0'..='9')) => (&syllable[..at], digit as u8 - b'0'),
        _ => (syllable, 5),
    };
    if letters.is_empty() {
        return None;
    }
    let with_tone = |sounds: &str| sounds.replace('0', arrow(tone));
    if let Some((_, alone)) = ALONE.iter().find(|(said, _)| *said == letters) {
        return Some(with_tone(alone));
    }
    let (initial, final_) = parts(letters)?;
    let initial_sounds = initial.map(|initial| INITIALS.iter().find(|(said, _)| *said == initial).map(|(_, sounds)| *sounds).unwrap_or(""));
    // i after zh, ch, sh and r, and after z, c and s, is the tongue's own
    // vowel, which misaki writes ɨ.
    let after_tongue = matches!(initial, Some("zh" | "ch" | "sh" | "r" | "z" | "c" | "s")) && final_ == "i";
    let final_sounds = if after_tongue { "ɨ0" } else { FINALS.iter().find(|(said, _)| *said == final_)?.1 };
    Some(format!("{}{}", initial_sounds.unwrap_or(""), with_tone(final_sounds)))
}

/// A syllable's initial (none where it has none) and final, strict, as
/// pypinyin's `to_initials` and `to_finals` give them; `v` is ü.
fn parts(letters: &str) -> Option<(Option<&'static str>, String)> {
    let letters = letters.replace('v', "ü");
    let restored = restored(&letters);
    let initial = initial_of(&restored);
    let final_ = restored[initial.map_or(0, str::len)..].to_string();
    if SCHEME_FINALS.contains(&final_.as_str()) && FINALS.iter().any(|(said, _)| *said == final_) {
        return Some((initial, final_));
    }
    // A y or w that makes no final taken back (yo), as pypinyin reads it
    // past the scheme: its initial is then nothing, its final what's left.
    let bare = letters.strip_prefix(['y', 'w']).filter(|_| initial.is_none())?;
    FINALS.iter().any(|(said, _)| *said == bare).then(|| (None, bare.to_string()))
}

/// The initial `letters` begin with, by the scheme's.
fn initial_of(letters: &str) -> Option<&'static str> {
    INITIALS.iter().map(|(said, _)| *said).find(|said| letters.starts_with(said))
}

/// A syllable as the scheme writes its final in full, as pypinyin's
/// `convert_finals` restores it: y and w with no initial taken back to i,
/// u and ü where that makes a final (yi i, ya ia, yu ü, wu u, wa ua), u
/// after j, q or x as ü, and iu, ui and un after an initial as iou, uei
/// and uen.
fn restored(letters: &str) -> String {
    let mut restored = zero_initial(letters);
    if let Some(rest) = ["j", "q", "x"].iter().find_map(|initial| restored.strip_prefix(initial).and_then(|rest| rest.strip_prefix('u')).map(|rest| format!("{initial}ü{rest}"))) {
        restored = rest;
    }
    for (short, full) in [("iu", "iou"), ("ui", "uei"), ("un", "uen")] {
        if let Some(before) = restored.strip_suffix(short).filter(|before| !before.is_empty() && before.chars().all(|c| c.is_ascii_lowercase())) {
            restored = format!("{before}{full}");
        }
    }
    restored
}

/// y and w, written where a syllable has no initial, taken back to the
/// final they stand for, where that's one of the scheme's.
fn zero_initial(letters: &str) -> String {
    let restored = if let Some(rest) = letters.strip_prefix('y') {
        match rest.chars().next() {
            Some('u') => format!("ü{}", &rest[1..]),
            Some('i') => rest.to_string(),
            _ => format!("i{rest}"),
        }
    } else if let Some(rest) = letters.strip_prefix('w') {
        if rest.starts_with('u') {
            rest.to_string()
        } else {
            format!("u{rest}")
        }
    } else {
        return letters.to_string();
    };
    if SCHEME_FINALS.contains(&restored.as_str()) {
        restored
    } else {
        letters.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(syllables: &str) -> String {
        syllables.split(' ').map(|syllable| sounds(syllable).unwrap_or_else(|| panic!("{syllable}: not a syllable"))).collect()
    }

    #[test]
    fn each_tone_is_its_arrow_after_the_vowel_at_the_syllables_heart() {
        assert_eq!(said("ma1"), "ma→");
        assert_eq!(said("ma2"), "ma↗");
        assert_eq!(said("ma3"), "ma↓");
        assert_eq!(said("ma4"), "ma↘");
        assert_eq!(said("ma5"), "ma");
        assert_eq!(said("ma"), "ma", "no digit is the neutral tone");
        // Before a final n or ŋ, after a glide.
        assert_eq!(said("zhong1 guo2"), "\u{AB67}ʊ→ŋkwo↗");
        assert_eq!(said("tian1 an1 men2"), "tʰjɛ→na→nmə↗n");
    }

    #[test]
    fn a_greeting_is_said_as_misakis_tables_say_it() {
        // 你好 and 我叫晓晓.
        assert_eq!(said("ni3 hao3"), "ni↓xau↓");
        assert_eq!(said("wo3"), "wo↓");
        assert_eq!(said("jiao4"), "ʨjau↘");
        assert_eq!(said("xiao3 xiao3"), "ɕjau↓ɕjau↓");
    }

    #[test]
    fn y_and_w_are_no_initials_but_the_finals_they_stand_for() {
        assert_eq!(said("yi1"), "i→");
        assert_eq!(said("ya1"), "ja→");
        assert_eq!(said("you3"), "jou↓");
        assert_eq!(said("yong4"), "jʊ↘ŋ");
        assert_eq!(said("yu2"), "y↗");
        assert_eq!(said("yue4"), "ɥe↘");
        assert_eq!(said("yuan2"), "ɥɛ↗n");
        assert_eq!(said("yun2"), "y↗n");
        assert_eq!(said("wu3"), "u↓");
        assert_eq!(said("wei4"), "wei↘");
        assert_eq!(said("wen4"), "wə↘n");
        assert_eq!(said("weng1"), "wə→ŋ");
    }

    #[test]
    fn short_finals_after_an_initial_are_said_in_full() {
        assert_eq!(said("niu2"), "njou↗");
        assert_eq!(said("gui4"), "kwei↘");
        assert_eq!(said("lun4"), "lwə↘n");
    }

    #[test]
    fn u_after_j_q_or_x_is_u_umlaut_and_v_is_u_umlaut_anywhere() {
        assert_eq!(said("ju1"), "ʨy→");
        assert_eq!(said("que4"), "ʨʰɥe↘");
        assert_eq!(said("xuan3"), "ɕɥɛ↓n");
        assert_eq!(said("jun1"), "ʨy→n");
        assert_eq!(said("lv4"), "ly↘");
        assert_eq!(said("nve4"), "nɥe↘");
        // u after any other initial is u.
        assert_eq!(said("lu4"), "lu↘");
    }

    #[test]
    fn i_after_the_tongues_initials_is_its_own_vowel() {
        assert_eq!(said("shi4"), "ʂɨ↘");
        assert_eq!(said("zhi1"), "\u{AB67}ɨ→");
        assert_eq!(said("chi1"), "\u{AB67}ʰɨ→");
        assert_eq!(said("ri4"), "ɻɨ↘");
        assert_eq!(said("zi4"), "ʦɨ↘");
        assert_eq!(said("ci2"), "ʦʰɨ↗");
        assert_eq!(said("si1"), "sɨ→");
        // Not after the others.
        assert_eq!(said("ji1"), "ʨi→");
    }

    #[test]
    fn the_initials_are_said_by_their_sounds() {
        assert_eq!(said("ba1 pa1 da1 ta1 ga1 ka1 ha1"), "pa→pʰa→ta→tʰa→ka→kʰa→xa→");
        assert_eq!(said("ca1 cha1 qi1 xi1"), "ʦʰa→\u{AB67}ʰa→ʨʰi→ɕi→");
        assert_eq!(said("bo1 po1 mo1 fo2"), "pwo→pʰwo→mwo→fwo↗", "o after b, p, m and f is uo");
    }

    #[test]
    fn syllables_said_alone_are_their_own_sounds() {
        assert_eq!(said("er4"), "ɚ↘");
        assert_eq!(said("er5"), "ɚ");
        assert_eq!(said("o4"), "ɔ↘");
        assert_eq!(said("n2"), "n↗");
        assert_eq!(said("m2"), "m↗");
        assert_eq!(said("ng2"), "ŋ↗");
        assert_eq!(said("hng5"), "hŋ");
        assert_eq!(said("ê2"), "ɛ↗");
    }

    #[test]
    fn yo_is_read_past_the_scheme_as_pypinyin_reads_it() {
        assert_eq!(said("yo1"), "wo→");
    }

    #[test]
    fn what_isnt_a_syllable_is_none() {
        assert_eq!(sounds("xyz1"), None);
        assert_eq!(sounds("5"), None);
        assert_eq!(sounds(""), None);
        assert_eq!(sounds("行"), None);
    }

    #[test]
    fn every_sound_is_in_kokoros_vocabulary() {
        for (_, sounds) in INITIALS.iter().chain(FINALS.iter()).chain(ALONE.iter()) {
            for tone in 1..=5 {
                let said = sounds.replace('0', arrow(tone));
                assert_eq!(crate::tokens::ids(&said).len(), said.chars().count(), "{said}");
            }
        }
    }
}
