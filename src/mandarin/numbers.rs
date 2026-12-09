//! Numbers read in Chinese characters before Mandarin's words are found
//! (the design's "Mandarin", step 1), as cn2an's `transform(text, "an2cn")`
//! reads them for misaki, pass by pass in its order: a range before a
//! measure word, a date, a fraction, a percentage, degrees Celsius, then
//! any other number as an amount. Written here from its rules, none of its
//! code taken. Three things differ, where cn2an would read one number as
//! two or give up: thousands marked with commas (`1,234`) are one number, a
//! `-` after a digit or a letter is a dash and not a minus (`2024-11-29`),
//! and a number of more than sixteen digits is read digit by digit.

/// The digits, as cn2an's lower case has them: 2 is 二, never 两.
const DIGITS: [char; 10] = ['零', '一', '二', '三', '四', '五', '六', '七', '八', '九'];

/// The unit after the digit so many places from the end, as cn2an orders
/// them: tens to thousands, then the same again after 万 and 亿.
const UNITS: [&str; 16] = ["", "十", "百", "千", "万", "十", "百", "千", "亿", "十", "百", "千", "万", "十", "百", "千"];

/// What a range must be followed by to be one, as cn2an lists them.
const MEASURES: [&str; 34] = [
    "斤", "克", "千克", "公斤", "吨", "米", "厘米", "毫米", "公里", "升", "毫升", "元", "角", "分", "个", "只", "条", "张", "块", "瓶", "杯", "份", "本", "辆", "台", "匹", "头", "位", "亩", "小时",
    "分钟", "秒", "天", "半",
];

/// `text` with its numbers read: full-width digits and ％ first made ASCII
/// (cn2an's `\d` takes them as digits), thousands' commas taken out, then
/// cn2an's passes.
pub fn read_all(text: &str) -> String {
    let ascii: String = text
        .chars()
        .map(|c| match c {
            '０'..='９' => char::from(b'0' + (c as u32 - '０' as u32) as u8),
            '％' => '%',
            _ => c,
        })
        .collect();
    let mut text: Vec<char> = without_thousands(&ascii).chars().collect();
    for pass in [range as Pass, date, fraction, percent, celsius, number] {
        text = each(&text, pass);
    }
    text.into_iter().collect()
}

/// A pass: at a place in the text, how many characters it reads and what
/// they become, or none.
type Pass = fn(&[char], usize) -> Option<(usize, String)>;

/// `text` with `pass` applied at each place, left to right, a place it
/// reads skipped past, as a regular expression's substitution goes.
fn each(text: &[char], pass: Pass) -> Vec<char> {
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        match pass(text, at) {
            Some((read, said)) if read > 0 => {
                out.extend(said.chars());
                at += read;
            }
            _ => {
                out.push(text[at]);
                at += 1;
            }
        }
    }
    out
}

/// `text` without the commas of thousands marked in a number (`1,234,567`),
/// where each comma is followed by three digits and the number by none.
fn without_thousands(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < chars.len() {
        let run = digits(&chars, at);
        if run == 0 || (at > 0 && chars[at - 1].is_ascii_digit()) {
            out.push(chars[at]);
            at += 1;
            continue;
        }
        let mut end = at + run;
        let mut groups = Vec::new();
        while run <= 3 && chars.get(end) == Some(&',') && digits(&chars, end + 1) == 3 {
            groups.push(end + 1);
            end += 4;
        }
        if groups.is_empty() {
            out.extend(&chars[at..at + run]);
            at += run;
            continue;
        }
        out.extend(&chars[at..at + run]);
        for group in groups {
            out.extend(&chars[group..group + 3]);
        }
        at = end;
    }
    out
}

/// How many ASCII digits begin at `at`.
fn digits(text: &[char], at: usize) -> usize {
    text.get(at..).map_or(0, |rest| rest.iter().take_while(|c| c.is_ascii_digit()).count())
}

/// The number at `at`, as a regular expression's `(\d+\.)?\d+` takes it:
/// its digits, a point and more digits if they follow. Its length.
fn amount(text: &[char], at: usize) -> usize {
    let whole = digits(text, at);
    if whole == 0 {
        return 0;
    }
    match text.get(at + whole) {
        Some('.') if digits(text, at + whole + 1) > 0 => whole + 1 + digits(text, at + whole + 1),
        _ => whole,
    }
}

/// A minus sign at `at`, where one comes before a number: not after a digit
/// or a letter, where it's a dash.
fn minus(text: &[char], at: usize) -> bool {
    text.get(at) == Some(&'-') && !(at > 0 && text[at - 1].is_ascii_alphanumeric())
}

/// A signed amount at `at` (`-?(\d+\.)?\d+`), its length.
fn signed(text: &[char], at: usize) -> usize {
    let sign = usize::from(minus(text, at));
    match amount(text, at + sign) {
        0 => 0,
        read => sign + read,
    }
}

/// `5-10公斤`: a range before a measure word, 五到十公斤.
fn range(text: &[char], at: usize) -> Option<(usize, String)> {
    let first = amount(text, at);
    if first == 0 || text.get(at + first) != Some(&'-') {
        return None;
    }
    let second = amount(text, at + first + 1);
    let end = at + first + 1 + second;
    let after: String = text[end..].iter().take(2).collect();
    if second == 0 || !MEASURES.iter().any(|measure| after.starts_with(measure)) {
        return None;
    }
    let said = format!("{}到{}", low(&text[at..at + first]), low(&text[at + first + 1..end]));
    Some((end - at, said))
}

/// `2024年11月29日`: a year read digit by digit, a month and a day as
/// numbers, each there or not, as cn2an's `(\d{2,4}年)?(\d{1,2}月)?(\d{1,2}日)?`
/// takes them.
fn date(text: &[char], at: usize) -> Option<(usize, String)> {
    let mut end = at;
    let mut said = String::new();
    // Digits from here to the mark, between `fewest` and `most` of them.
    let part = |end: usize, mark: char, fewest: usize, most: usize| {
        let run = digits(text, end);
        (fewest..=most).contains(&run).then_some(run).filter(|&run| text.get(end + run) == Some(&mark))
    };
    if let Some(run) = part(end, '年', 2, 4) {
        said.extend(text[end..end + run].iter().map(|c| DIGITS[c.to_digit(10).unwrap_or(0) as usize]));
        said.push('年');
        end += run + 1;
    }
    for mark in ['月', '日'] {
        if let Some(run) = part(end, mark, 1, 2) {
            said.push_str(&low(&text[end..end + run]));
            said.push(mark);
            end += run + 1;
        }
    }
    (end > at).then_some((end - at, said))
}

/// `1/2`: a fraction, 二分之一.
fn fraction(text: &[char], at: usize) -> Option<(usize, String)> {
    let top = digits(text, at);
    if top == 0 || text.get(at + top) != Some(&'/') {
        return None;
    }
    let bottom = digits(text, at + top + 1);
    (bottom > 0).then(|| (top + 1 + bottom, format!("{}分之{}", low(&text[at + top + 1..at + top + 1 + bottom]), low(&text[at..at + top]))))
}

/// `50%`: a percentage, 百分之五十.
fn percent(text: &[char], at: usize) -> Option<(usize, String)> {
    let read = signed(text, at);
    (read > 0 && text.get(at + read) == Some(&'%')).then(|| (read + 1, format!("百分之{}", low(&text[at..at + read]))))
}

/// `25℃`: degrees Celsius, 二十五摄氏度.
fn celsius(text: &[char], at: usize) -> Option<(usize, String)> {
    let read = digits(text, at);
    (read > 0 && text.get(at + read) == Some(&'℃')).then(|| (read + 1, format!("{}摄氏度", low(&text[at..at + read]))))
}

/// Any other number, as an amount.
fn number(text: &[char], at: usize) -> Option<(usize, String)> {
    let read = signed(text, at);
    (read > 0).then(|| (read, low(&text[at..at + read])))
}

/// A number written in digits as an amount in Chinese, as cn2an's lower
/// case reads it: 负 for a minus, its whole part by its units, and a
/// decimal's digits one by one after 点.
pub fn low(number: &[char]) -> String {
    let (sign, number) = match number.split_first() {
        Some(('-', rest)) => ("负", rest),
        _ => ("", number),
    };
    let point = number.iter().position(|&c| c == '.');
    let (whole, decimal) = match point {
        Some(point) => (&number[..point], Some(&number[point + 1..])),
        None => (number, None),
    };
    let mut said = format!("{sign}{}", whole_number(whole));
    if let Some(decimal) = decimal {
        said.push('点');
        said.extend(decimal.iter().map(|c| DIGITS[c.to_digit(10).unwrap_or(0) as usize]));
    }
    said
}

/// A whole number as cn2an reads it: each digit with its unit; a zero said
/// once for a run of them, and none at the end; 万 and 亿 kept where their
/// digits are zeros; 十 alone for ten to nineteen. Past sixteen digits,
/// which cn2an doesn't read, digit by digit.
fn whole_number(digits: &[char]) -> String {
    let digits: Vec<usize> = digits.iter().skip_while(|&&c| c == '0').map(|c| c.to_digit(10).unwrap_or(0) as usize).collect();
    if digits.is_empty() {
        return "零".into();
    }
    if digits.len() > UNITS.len() {
        return digits.iter().map(|&digit| DIGITS[digit]).collect();
    }
    let length = digits.len();
    let mut said = String::new();
    for (i, &digit) in digits.iter().enumerate() {
        let place = length - i - 1;
        if digit != 0 {
            said.push(DIGITS[digit]);
            said.push_str(UNITS[place]);
        } else {
            if place.is_multiple_of(4) {
                said.push('零');
                said.push_str(UNITS[place]);
            }
            if i > 0 && !said.ends_with('零') {
                said.push('零');
            }
        }
    }
    let mut said = said.replace("零零", "零").replace("零万", "万").replace("零亿", "亿").replace("亿万", "亿");
    said = said.trim_matches('零').to_string();
    // 一万零一千 is 一万一千, as cn2an tidies it.
    for unit in ["万", "亿"] {
        for digit in &DIGITS[1..] {
            said = said.replace(&format!("{unit}零{digit}千"), &format!("{unit}{digit}千"));
        }
    }
    if let Some(rest) = said.strip_prefix("一十") {
        said = format!("十{rest}");
    }
    if said.is_empty() {
        "零".into()
    } else {
        said
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn amount_of(number: &str) -> String {
        low(&number.chars().collect::<Vec<_>>())
    }

    #[test]
    fn whole_numbers_are_read_by_their_units_as_cn2an_reads_them() {
        for (number, said) in [
            ("0", "零"),
            ("2", "二"),
            ("10", "十"),
            ("15", "十五"),
            ("20", "二十"),
            ("105", "一百零五"),
            ("110", "一百一十"),
            ("1001", "一千零一"),
            ("2024", "二千零二十四"),
            ("10000", "一万"),
            ("11000", "一万一千"),
            ("10500", "一万零五百"),
            ("100000", "十万"),
            ("100000000", "一亿"),
            ("100010000", "一亿零一万"),
            ("007", "七"),
        ] {
            assert_eq!(amount_of(number), said, "{number}");
        }
    }

    #[test]
    fn signs_and_decimals_are_read_too() {
        assert_eq!(amount_of("-5"), "负五");
        assert_eq!(amount_of("3.14"), "三点一四");
        assert_eq!(amount_of("0.5"), "零点五");
    }

    #[test]
    fn a_number_past_sixteen_digits_is_read_digit_by_digit() {
        assert_eq!(amount_of("12345678901234567"), "一二三四五六七八九零一二三四五六七");
    }

    #[test]
    fn dates_read_their_years_digit_by_digit() {
        assert_eq!(read_all("2024年11月29日"), "二零二四年十一月二十九日");
        assert_eq!(read_all("3月5日"), "三月五日");
        assert_eq!(read_all("98年"), "九八年");
        // Five digits aren't a year: the first is a number of its own.
        assert_eq!(read_all("12345年"), "一二三四五年");
    }

    #[test]
    fn ranges_fractions_percentages_and_degrees_are_read_as_cn2an_reads_them() {
        assert_eq!(read_all("5-10公斤"), "五到十公斤");
        assert_eq!(read_all("1.5-2小时"), "一点五到二小时");
        assert_eq!(read_all("1/2"), "二分之一");
        assert_eq!(read_all("50%"), "百分之五十");
        assert_eq!(read_all("-3.5%"), "百分之负三点五");
        assert_eq!(read_all("25℃"), "二十五摄氏度");
    }

    #[test]
    fn numbers_among_words_are_read_and_the_rest_is_left() {
        assert_eq!(read_all("我有3个苹果"), "我有三个苹果");
        assert_eq!(read_all("第1名"), "第一名");
        assert_eq!(read_all("没有数字"), "没有数字");
    }

    #[test]
    fn full_width_digits_are_digits() {
        assert_eq!(read_all("２０２４年"), "二零二四年");
        assert_eq!(read_all("５０％"), "百分之五十");
    }

    #[test]
    fn thousands_marked_with_commas_are_one_number() {
        assert_eq!(read_all("1,234"), "一千二百三十四");
        assert_eq!(read_all("1,234,567元"), "一百二十三万四千五百六十七元");
        // Not where the groups aren't three digits.
        assert_eq!(read_all("1,23"), "一,二十三");
    }

    #[test]
    fn a_dash_after_a_digit_or_letter_is_no_minus() {
        assert_eq!(read_all("2024-11-29"), "二千零二十四-十一-二十九");
        assert_eq!(read_all("A-5"), "A-五");
        assert_eq!(read_all("零下-5度"), "零下负五度");
    }
}
