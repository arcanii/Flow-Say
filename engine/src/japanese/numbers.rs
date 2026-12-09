//! Numbers read in hiragana before the words are found (the design's
//! "Japanese", step 2), as misaki reads them for Kokoro: いち to きゅう,
//! じゅう, ひゃく, せん, まん and おく, with their sound changes (さんびゃく,
//! ろっぴゃく, はっぴゃく, さんぜん, はっせん, and いっせん for a thousand
//! inside a larger number), and ゼロ for nothing. The rules are Japanese's
//! own, written here. Beyond misaki: 兆, a number past 16 digits read digit
//! by digit, `1,234` as one number, and `3.14` with its point (点, which
//! UniDic reads テン; a bare てん in kana it finds as て and ん).

const DIGITS: [&str; 10] = ["ゼロ", "いち", "に", "さん", "よん", "ご", "ろく", "なな", "はち", "きゅう"];

/// The most digits read as one number: up to 9999兆.
const MOST: usize = 16;

/// A whole number's digits (ASCII) read: leading zeros dropped, as misaki
/// drops them, and a number too long to read whole read a digit at a time.
pub fn read(digits: &str) -> String {
    let digits = digits.trim_start_matches('0');
    if digits.is_empty() {
        return DIGITS[0].to_string();
    }
    if digits.len() > MOST {
        return one_by_one(digits);
    }
    let alone = digits.len() <= 4;
    // Groups of four from the right, each with its unit.
    let groups: Vec<u32> = digits.as_bytes().rchunks(4).map(|chunk| chunk.iter().fold(0, |all, &digit| all * 10 + u32::from(digit - b'0'))).collect();
    let mut said = String::new();
    for (place, &group) in groups.iter().enumerate().rev() {
        if group == 0 {
            continue;
        }
        let read = four(group, alone);
        match place {
            0 => said.push_str(&read),
            1 => said.push_str(&format!("{read}まん")),
            2 => said.push_str(&format!("{read}おく")),
            _ => said.push_str(&format!("{}ちょう", clipped(&read))),
        }
    }
    said
}

/// A number with a point (`3.14`): the whole part, 点 (てん), and each
/// digit after it, the whole part's last sound clipped before it as it's
/// said (いってん, はってん, じゅってん).
pub fn read_point(whole: &str, fraction: &str) -> String {
    format!("{}点{}", clipped(&read(whole)), one_by_one(fraction))
}

/// Each digit read by itself.
fn one_by_one(digits: &str) -> String {
    digits.bytes().filter(u8::is_ascii_digit).map(|digit| DIGITS[usize::from(digit - b'0')]).collect()
}

/// いち, はち and じゅう clipped to いっ, はっ and じゅっ, before a sound
/// they run into (ちょう, てん).
fn clipped(read: &str) -> String {
    for (end, clipped) in [("いち", "いっ"), ("はち", "はっ"), ("じゅう", "じゅっ")] {
        if let Some(before) = read.strip_suffix(end) {
            return format!("{before}{clipped}");
        }
    }
    read.to_string()
}

/// A group of up to four digits, 1 to 9999. `alone` is a number of four
/// digits or fewer, where a thousand is せん; inside a larger one it's
/// いっせん, as misaki reads it.
fn four(group: u32, alone: bool) -> String {
    let (thousands, hundreds, tens, ones) = (group / 1000, group / 100 % 10, group / 10 % 10, group % 10);
    let mut said = String::new();
    match thousands {
        0 => {}
        1 if alone => said.push_str("せん"),
        1 => said.push_str("いっせん"),
        3 => said.push_str("さんぜん"),
        8 => said.push_str("はっせん"),
        digit => {
            said.push_str(DIGITS[digit as usize]);
            said.push_str("せん");
        }
    }
    match hundreds {
        0 => {}
        1 => said.push_str("ひゃく"),
        3 => said.push_str("さんびゃく"),
        6 => said.push_str("ろっぴゃく"),
        8 => said.push_str("はっぴゃく"),
        digit => {
            said.push_str(DIGITS[digit as usize]);
            said.push_str("ひゃく");
        }
    }
    if tens > 1 {
        said.push_str(DIGITS[tens as usize]);
    }
    if tens > 0 {
        said.push_str("じゅう");
    }
    if ones > 0 {
        said.push_str(DIGITS[ones as usize]);
    }
    said
}

/// `text` with each number in it read: a run of digits, with commas
/// between groups of three (`1,234`) and a point (`3.14`), becomes its
/// reading with a space before it, as misaki puts it.
pub fn read_all(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut said = String::new();
    let mut at = 0;
    while at < chars.len() {
        if !chars[at].is_ascii_digit() {
            said.push(chars[at]);
            at += 1;
            continue;
        }
        let mut whole = String::new();
        while at < chars.len() {
            if chars[at].is_ascii_digit() {
                whole.push(chars[at]);
                at += 1;
            } else if chars[at] == ',' && thousands_after(&chars, at) {
                at += 1;
            } else {
                break;
            }
        }
        said.push(' ');
        if chars.get(at) == Some(&'.') && chars.get(at + 1).is_some_and(char::is_ascii_digit) {
            let start = at + 1;
            let end = (start..chars.len()).find(|&i| !chars[i].is_ascii_digit()).unwrap_or(chars.len());
            let fraction: String = chars[start..end].iter().collect();
            said.push_str(&read_point(&whole, &fraction));
            at = end;
        } else {
            said.push_str(&read(&whole));
        }
    }
    said
}

/// Whether the comma at `at` is one between groups of three digits: three
/// digits follow it, and then no fourth.
fn thousands_after(chars: &[char], at: usize) -> bool {
    let after = &chars[at + 1..];
    after.len() >= 3 && after[..3].iter().all(char::is_ascii_digit) && !after.get(3).is_some_and(char::is_ascii_digit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_digits_and_the_tens_are_read() {
        assert_eq!(read("0"), "ゼロ");
        assert_eq!(read("7"), "なな");
        assert_eq!(read("10"), "じゅう");
        assert_eq!(read("11"), "じゅういち");
        assert_eq!(read("20"), "にじゅう");
        assert_eq!(read("99"), "きゅうじゅうきゅう");
        assert_eq!(read("007"), "なな", "leading zeros dropped, as misaki drops them");
    }

    #[test]
    fn hundreds_and_thousands_change_their_sound() {
        assert_eq!(read("100"), "ひゃく");
        assert_eq!(read("300"), "さんびゃく");
        assert_eq!(read("600"), "ろっぴゃく");
        assert_eq!(read("800"), "はっぴゃく");
        assert_eq!(read("205"), "にひゃくご");
        assert_eq!(read("1000"), "せん");
        assert_eq!(read("3000"), "さんぜん");
        assert_eq!(read("8000"), "はっせん");
        assert_eq!(read("2024"), "にせんにじゅうよん");
        assert_eq!(read("1234"), "せんにひゃくさんじゅうよん");
    }

    #[test]
    fn man_oku_and_chou_are_read_in_groups_of_four() {
        assert_eq!(read("10000"), "いちまん");
        assert_eq!(read("11000"), "いちまんいっせん", "a thousand inside a larger number, as misaki reads it");
        assert_eq!(read("10000000"), "いっせんまん");
        assert_eq!(read("100000000"), "いちおく");
        assert_eq!(read("123456789"), "いちおくにせんさんびゃくよんじゅうごまんろくせんななひゃくはちじゅうきゅう");
        assert_eq!(read("100000001"), "いちおくいち");
        assert_eq!(read("1000000000000"), "いっちょう");
        assert_eq!(read("8000000000000"), "はっちょう");
        assert_eq!(read("10000000000000"), "じゅっちょう");
    }

    #[test]
    fn a_number_too_long_is_read_a_digit_at_a_time() {
        assert_eq!(read("12345678901234567"), "いちにさんよんごろくななはちきゅうゼロいちにさんよんごろくなな");
    }

    #[test]
    fn numbers_in_text_are_read_with_their_commas_and_points() {
        assert_eq!(read_all("今日は2024年"), "今日は にせんにじゅうよん年");
        assert_eq!(read_all("1,234円"), " せんにひゃくさんじゅうよん円");
        assert_eq!(read_all("3.14"), " さん点いちよん");
        assert_eq!(read_all("1.5と10.5"), " いっ点ごと じゅっ点ご");
        // A comma not between groups of three is a comma.
        assert_eq!(read_all("1,23"), " いち, にじゅうさん");
        assert_eq!(read_all("1,2345"), " いち, にせんさんびゃくよんじゅうご");
        assert_eq!(read_all("なし"), "なし");
    }
}
