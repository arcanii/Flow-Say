//! A message's SSML, as speech-dispatcher sends it, read into what's to be
//! said: its words, with the `<mark/>`s among them where they fall, and
//! its `<break/>`s as silences. speech-dispatcher wraps a client's plain
//! text in `<speak>`, and Orca marks every word (`<mark name="0:4"/>`, the
//! word's place in its text), which its Say All follows. `<s>` and `<p>`
//! end a sentence, `<say-as interpret-as="characters">` is spelled, and
//! `<sub alias="…">` says its alias; any other tag is left out and its
//! words kept. A message with no `<speak>` is plain text, read as it is.

/// What a message is made of, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    /// Words, and the marks among them.
    Words(Words),
    /// A silence, so many milliseconds long.
    Silence(u32),
}

/// Words, each mark with how many letters (anything but white space) of
/// the words come before it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Words {
    pub text: String,
    pub marks: Vec<(usize, String)>,
}

impl Words {
    fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && self.marks.is_empty()
    }
}

/// How many letters `text` has: anything but white space.
pub fn letters(text: &str) -> usize {
    text.chars().filter(|c| !c.is_whitespace()).count()
}

/// The longest silence a `<break/>` makes: ten seconds, as SSML's own
/// limit is.
const LONGEST: u32 = 10_000;

/// `message`'s parts, read as SSML where it's wrapped in `<speak>`.
pub fn read(message: &str) -> Vec<Part> {
    if !message.trim_start().starts_with('<') || !message.contains("<speak") {
        return vec![Part::Words(Words { text: message.to_string(), marks: Vec::new() })];
    }
    let mut reader = Reader::default();
    let mut rest = message;
    while let Some(start) = rest.find('<') {
        reader.text(&rest[..start]);
        let after = &rest[start..];
        // A tag begins with a letter, `/`, `?` or `!`; any other `<` is words.
        if !after[1..].starts_with(|c: char| c.is_alphabetic() || matches!(c, '/' | '?' | '!')) {
            reader.text("<");
            rest = &after[1..];
            continue;
        }
        if let Some(comment) = after.strip_prefix("<!--") {
            rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            continue;
        }
        let Some(end) = after.find('>') else {
            // A `<` with no `>` after it is words.
            reader.text(after);
            rest = "";
            break;
        };
        reader.tag(&after[1..end]);
        rest = &after[end + 1..];
    }
    reader.text(rest);
    reader.finished()
}

/// Reads a message's SSML, a piece at a time.
#[derive(Default)]
struct Reader {
    parts: Vec<Part>,
    words: Words,
    /// For each `<say-as>` open, whether it spells.
    say_as: Vec<bool>,
    /// For each `<sub>` open, whether it has an alias said in place of its
    /// words.
    sub: Vec<bool>,
}

impl Reader {
    fn text(&mut self, text: &str) {
        if self.sub.iter().any(|&aliased| aliased) {
            return;
        }
        let text = decoded(text);
        if self.say_as.iter().any(|&spells| spells) {
            self.spell(&text);
        } else {
            self.words.text.push_str(&text);
        }
    }

    /// Each letter of `text` said on its own.
    fn spell(&mut self, text: &str) {
        let spelled = spelled(text);
        if !spelled.is_empty() {
            self.words.text.push_str(&format!(" {spelled}, "));
        }
    }

    fn tag(&mut self, tag: &str) {
        let closing = tag.starts_with('/');
        let tag = tag.trim_start_matches('/');
        let self_closing = tag.ends_with('/');
        let tag = tag.trim_end_matches('/');
        let name = tag.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
        let attribute = |wanted: &str| attribute(tag, wanted);
        match name.as_str() {
            "mark" if !closing => {
                if let Some(mark) = attribute("name") {
                    let before = letters(&self.words.text);
                    self.words.marks.push((before, decoded(&mark)));
                }
            }
            "break" if !closing => {
                let silence = attribute("time").and_then(|time| milliseconds(&time)).or_else(|| attribute("strength").map(|strength| strength_of(&strength))).unwrap_or(0);
                if silence > 0 {
                    self.cut();
                    self.parts.push(Part::Silence(silence.min(LONGEST)));
                }
            }
            "s" | "p" => self.words.text.push_str("\n\n"),
            "say-as" if closing => {
                self.say_as.pop();
            }
            "say-as" if !self_closing => {
                let spells = attribute("interpret-as").is_some_and(|how| matches!(how.to_ascii_lowercase().as_str(), "characters" | "spell-out" | "letters" | "tts:char"));
                self.say_as.push(spells);
            }
            "sub" if closing => {
                self.sub.pop();
            }
            "sub" if !self_closing => {
                let alias = attribute("alias");
                if let Some(alias) = &alias {
                    let alias = decoded(alias);
                    self.text_now(&alias);
                }
                self.sub.push(alias.is_some());
            }
            _ => {}
        }
    }

    /// `text` among the words, even inside a `<sub>` being left out.
    fn text_now(&mut self, text: &str) {
        if self.say_as.iter().any(|&spells| spells) {
            self.spell(text);
        } else {
            self.words.text.push_str(text);
        }
    }

    /// The words so far made a part, where there are any.
    fn cut(&mut self) {
        let words = std::mem::take(&mut self.words);
        if !words.is_empty() {
            self.parts.push(Part::Words(words));
        }
    }

    fn finished(mut self) -> Vec<Part> {
        self.cut();
        self.parts
    }
}

/// Each letter of `text` (anything but white space) on its own, between
/// commas, so each is said by its name.
pub fn spelled(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).map(String::from).collect::<Vec<_>>().join(", ")
}

/// The value of `wanted` among a tag's attributes, quoted with `"` or `'`.
fn attribute(tag: &str, wanted: &str) -> Option<String> {
    let mut rest = tag.split_once(char::is_whitespace)?.1;
    loop {
        rest = rest.trim_start();
        let (name, after) = rest.split_once('=')?;
        let after = after.trim_start();
        let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let (value, next) = after[1..].split_once(quote)?;
        if name.trim().eq_ignore_ascii_case(wanted) {
            return Some(value.to_string());
        }
        rest = next;
    }
}

/// A `<break time>`'s milliseconds: `500ms`, `1.5s` or `2s`.
fn milliseconds(time: &str) -> Option<u32> {
    let time = time.trim().to_ascii_lowercase();
    let (number, scale) = match time.strip_suffix("ms") {
        Some(number) => (number, 1.0),
        None => (time.strip_suffix('s')?, 1000.0),
    };
    let value: f64 = number.trim().parse().ok().filter(|value: &f64| value.is_finite() && *value >= 0.0)?;
    Some((value * scale).round().min(f64::from(u32::MAX)) as u32)
}

/// A `<break strength>`'s milliseconds, as SSML's strengths go.
fn strength_of(strength: &str) -> u32 {
    match strength.trim().to_ascii_lowercase().as_str() {
        "none" => 0,
        "x-weak" => 100,
        "weak" => 200,
        "strong" => 750,
        "x-strong" => 1200,
        _ => 400,
    }
}

/// `text` with its entities read: XML's five, and numeric ones. One that
/// isn't read is left as it is.
pub fn decoded(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        let read = after[1..].find(';').filter(|end| *end <= 10).and_then(|end| Some((entity(&after[1..end + 1])?, end + 2)));
        match read {
            Some((c, length)) => {
                out.push(c);
                rest = &after[length..];
            }
            None => {
                out.push('&');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(code)?
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str, marks: &[(usize, &str)]) -> Part {
        Part::Words(Words { text: text.into(), marks: marks.iter().map(|(at, name)| (*at, name.to_string())).collect() })
    }

    #[test]
    fn plain_text_is_read_as_it_is() {
        assert_eq!(read("Fish & chips <3"), [words("Fish & chips <3", &[])]);
    }

    #[test]
    fn speech_dispatchers_wrapping_is_left_out() {
        assert_eq!(read("<speak>Hello there.</speak>"), [words("Hello there.", &[])]);
    }

    #[test]
    fn orcas_marks_fall_before_the_letters_of_their_words() {
        let message = r#"<speak><mark name="0:4"/>File <mark name="5:9"/>menu<mark name="__spd_0"/></speak>"#;
        assert_eq!(read(message), [words("File menu", &[(0, "0:4"), (4, "5:9"), (8, "__spd_0")])]);
    }

    #[test]
    fn entities_are_read() {
        assert_eq!(read("<speak>Fish &amp; chips &lt;3 &#233;t&#xE9; &bogus; &</speak>"), [words("Fish & chips <3 été &bogus; &", &[])]);
    }

    #[test]
    fn a_break_is_a_silence_between_the_words() {
        let message = r#"<speak>Wait <break time="1.5s"/>then <break time="250ms"/><break strength="strong"/>go<break time="0ms"/></speak>"#;
        assert_eq!(read(message), [words("Wait ", &[]), Part::Silence(1500), words("then ", &[]), Part::Silence(250), Part::Silence(750), words("go", &[])]);
        assert_eq!(read(r#"<speak><break time="90s"/></speak>"#), [Part::Silence(LONGEST)]);
    }

    #[test]
    fn sentences_and_paragraphs_end_where_their_tags_are() {
        assert_eq!(read("<speak><p><s>One</s><s>Two</s></p></speak>"), [words("\n\n\n\nOne\n\n\n\nTwo\n\n\n\n", &[])]);
    }

    #[test]
    fn say_as_characters_is_spelled_and_sub_says_its_alias() {
        assert_eq!(read(r#"<speak>Type <say-as interpret-as="characters">ls</say-as> now</speak>"#), [words("Type  l, s,  now", &[])]);
        assert_eq!(read(r#"<speak><sub alias="World Wide Web">WWW</sub> site</speak>"#), [words("World Wide Web site", &[])]);
        assert_eq!(read(r#"<speak><say-as interpret-as="date">1/2</say-as></speak>"#), [words("1/2", &[])]);
    }

    #[test]
    fn other_tags_comments_and_an_open_bracket_are_handled() {
        assert_eq!(read(r#"<?xml version="1.0"?><speak><!-- a note --><emphasis level="strong">Now</emphasis> <prosody rate="fast">go</prosody> 1 <2</speak>"#), [words("Now go 1 <2", &[])]);
    }

    #[test]
    fn attributes_are_read_in_either_quotes() {
        assert_eq!(attribute(r#"mark name='a b' other="c""#, "other").as_deref(), Some("c"));
        assert_eq!(attribute(r#"mark name='a b' other="c""#, "NAME").as_deref(), Some("a b"));
        assert_eq!(attribute("mark", "name"), None);
    }
}
