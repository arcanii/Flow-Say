//! The text cut into the pieces it's spoken in: sentences and their clauses,
//! cut at `. ! ? ; : ,` followed by a space or the end, so `1,234` and `3.5`
//! stay whole, and at the full-width marks Japanese and Chinese are written
//! with (`。！？．、，；：`) whatever follows, since nothing comes between
//! their words; an ASCII mark before kana or a kanji (`すごい!本当`) cuts
//! too. Each piece keeps the marks it ended with, which go back
//! after its phonemes (espeak-ng gives none), as phonemizer puts them back
//! for kokoro-onnx: Kokoro was trained with them, and pauses and lifts its
//! voice by them. A blank line ends a sentence too, marked or not, so a
//! list or a heading isn't run into what follows; a single line break is a
//! space, as a wrapped paragraph's are. On a beat (`[[beat 1000]]`,
//! [`crate::commands`]) a comma cuts with nothing after it too, so
//! `1,2,3` is three pieces, three beats, but not one between thousands
//! (`1,000`).

/// How a piece ends, for where runs are cut and the pause after them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// `.`, `!` or `?` (or `。！？．`), a blank line, or the end of the text.
    Sentence,
    /// `,`, `;` or `:` (or `、，；：`).
    Clause,
    /// Within a clause, where a run too long for the model had to be cut.
    Word,
}

/// A piece of the text: its words, and the marks that ended it.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub words: String,
    /// The marks as they were written (`?!`, `...`), or nothing.
    pub marks: String,
    pub ends: Ending,
}

/// The marks a piece is cut at.
fn is_mark(c: char) -> bool {
    matches!(c, '.' | '!' | '?' | ';' | ':' | ',') || is_wide_mark(c)
}

/// The full-width marks of Japanese and Chinese, which cut whatever
/// follows them.
fn is_wide_mark(c: char) -> bool {
    matches!(c, '。' | '！' | '？' | '．' | '、' | '，' | '；' | '：')
}

/// A closing bracket or quote, which goes with the marks just before it:
/// Japanese's and Chinese's corner brackets and full-width ones, the curly
/// quotes, and a parenthesis.
fn is_closing(c: char) -> bool {
    matches!(c, '」' | '』' | '）' | '】' | '》' | '〉' | '”' | '’' | ')')
}

/// Kana or a kanji, which an ASCII mark is cut before.
fn is_cjk(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30FF}' | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{FF66}'..='\u{FF9F}')
}

/// `text` cut into pieces, in order. Pieces with no words are left out,
/// their marks with them.
pub fn pieces(text: &str) -> Vec<Piece> {
    cut(text, false)
}

/// `text` cut into pieces to be spoken on a beat: as [`pieces`] cuts it,
/// and at a comma with no space after it, unless it's between thousands.
pub fn on_beat(text: &str) -> Vec<Piece> {
    cut(text, true)
}

fn cut(text: &str, beat: bool) -> Vec<Piece> {
    let mut pieces = Vec::new();
    for paragraph in paragraphs(text) {
        let words: Vec<&str> = paragraph.split_whitespace().collect();
        let joined = words.join(" ");
        let mut start = 0;
        let chars: Vec<(usize, char)> = joined.char_indices().collect();
        let mut i = 0;
        while i < chars.len() {
            let (at, c) = chars[i];
            if !is_mark(c) {
                i += 1;
                continue;
            }
            // The marks run on, and so do the brackets and quotes that close
            // right after them (`。」`, `.”`), which end the piece with them.
            let mut end = i;
            while end + 1 < chars.len() && (is_mark(chars[end + 1].1) || is_closing(chars[end + 1].1)) {
                end += 1;
            }
            let after = chars.get(end + 1).map(|&(_, c)| c);
            let wide = chars[i..=end].iter().any(|&(_, c)| is_wide_mark(c));
            let listed = beat && c == ',' && !between_thousands(&chars, i);
            if after.is_none() || after == Some(' ') || wide || after.is_some_and(is_cjk) || listed {
                let marks_end = after.map_or(joined.len(), |_| chars[end + 1].0);
                let marks = &joined[at..marks_end];
                let ends = if marks.contains(['.', '!', '?', '。', '！', '？', '．']) { Ending::Sentence } else { Ending::Clause };
                push(&mut pieces, &joined[start..at], marks, ends);
                start = marks_end;
            }
            i = end + 1;
        }
        push(&mut pieces, &joined[start..], "", Ending::Sentence);
        // A paragraph ends a sentence however its last piece was marked.
        if let Some(last) = pieces.last_mut() {
            last.ends = Ending::Sentence;
        }
    }
    pieces
}

/// Whether the comma at `i` is between thousands: a digit before it, and
/// three after it with no fourth.
fn between_thousands(chars: &[(usize, char)], i: usize) -> bool {
    let digit = |at: usize| chars.get(at).is_some_and(|&(_, c)| c.is_ascii_digit());
    i > 0 && digit(i - 1) && (1..=3).all(|n| digit(i + n)) && !digit(i + 4)
}

fn push(pieces: &mut Vec<Piece>, words: &str, marks: &str, ends: Ending) {
    let words = words.trim();
    if words.chars().any(char::is_alphanumeric) {
        pieces.push(Piece { words: words.to_string(), marks: marks.to_string(), ends });
    } else if let Some(last) = pieces.last_mut().filter(|_| !marks.is_empty()) {
        // Marks with no words of their own (`hello , , there`) go with the
        // piece before, and end it the stronger way.
        last.marks.push_str(marks);
        if ends == Ending::Sentence {
            last.ends = Ending::Sentence;
        }
    }
}

/// `text`'s paragraphs: the runs of lines between blank ones.
fn paragraphs(text: &str) -> Vec<String> {
    let mut paragraphs = Vec::new();
    let mut lines: Vec<&str> = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !lines.is_empty() {
                paragraphs.push(lines.join(" "));
                lines.clear();
            }
        } else {
            lines.push(line);
        }
    }
    if !lines.is_empty() {
        paragraphs.push(lines.join(" "));
    }
    paragraphs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(text: &str) -> Vec<(String, String, Ending)> {
        pieces(text).into_iter().map(|piece| (piece.words, piece.marks, piece.ends)).collect()
    }

    fn piece(words: &str, marks: &str, ends: Ending) -> (String, String, Ending) {
        (words.to_string(), marks.to_string(), ends)
    }

    #[test]
    fn sentences_and_clauses_are_cut_at_their_marks_and_keep_them() {
        assert_eq!(
            cut("Hello there, Mika. How are you; well? Yes!"),
            [
                piece("Hello there", ",", Ending::Clause),
                piece("Mika", ".", Ending::Sentence),
                piece("How are you", ";", Ending::Clause),
                piece("well", "?", Ending::Sentence),
                piece("Yes", "!", Ending::Sentence),
            ]
        );
    }

    #[test]
    fn a_mark_with_no_space_after_it_stays_inside_the_words() {
        assert_eq!(cut("It cost 1,234 dollars and 3.5 cents at 10:30"), [piece("It cost 1,234 dollars and 3.5 cents at 10:30", "", Ending::Sentence)]);
    }

    #[test]
    fn marks_together_stay_together() {
        assert_eq!(cut("Wait... what?! Fine"), [piece("Wait", "...", Ending::Sentence), piece("what", "?!", Ending::Sentence), piece("Fine", "", Ending::Sentence)]);
    }

    #[test]
    fn a_line_break_is_a_space_and_a_blank_line_ends_a_sentence() {
        assert_eq!(
            cut("A line that\nwraps, and goes on\n\nA heading\n\n  \nThe end,"),
            [
                piece("A line that wraps", ",", Ending::Clause),
                piece("and goes on", "", Ending::Sentence),
                piece("A heading", "", Ending::Sentence),
                piece("The end", ",", Ending::Sentence),
            ]
        );
    }

    #[test]
    fn marks_with_no_words_go_with_the_piece_before() {
        assert_eq!(cut("hello , . there"), [piece("hello", ",.", Ending::Sentence), piece("there", "", Ending::Sentence)]);
        assert_eq!(cut(", . !"), []);
        assert_eq!(cut("   "), []);
    }

    #[test]
    fn japanese_is_cut_at_its_marks_with_nothing_after_them() {
        assert_eq!(
            cut("こんにちは、私はアルファです。元気？はい！"),
            [
                piece("こんにちは", "、", Ending::Clause),
                piece("私はアルファです", "。", Ending::Sentence),
                piece("元気", "？", Ending::Sentence),
                piece("はい", "！", Ending::Sentence),
            ]
        );
        // An ASCII mark before kana cuts; between digits it doesn't.
        assert_eq!(cut("すごい!本当に3.5倍"), [piece("すごい", "!", Ending::Sentence), piece("本当に3.5倍", "", Ending::Sentence)]);
        assert_eq!(cut("はい。 そう、"), [piece("はい", "。", Ending::Sentence), piece("そう", "、", Ending::Sentence)]);
    }

    #[test]
    fn a_closing_bracket_or_quote_after_a_stop_ends_the_piece_with_it() {
        assert_eq!(cut("他说：「好用。」我们走"), [piece("他说", "：", Ending::Clause), piece("「好用", "。」", Ending::Sentence), piece("我们走", "", Ending::Sentence)]);
        assert_eq!(cut("「元気。」と言った"), [piece("「元気", "。」", Ending::Sentence), piece("と言った", "", Ending::Sentence)]);
        assert_eq!(cut("“Hello.” she said"), [piece("“Hello", ".”", Ending::Sentence), piece("she said", "", Ending::Sentence)]);
        // A closing bracket with no mark before it is one of the words.
        assert_eq!(cut("「好」的"), [piece("「好」的", "", Ending::Sentence)]);
    }

    #[test]
    fn on_a_beat_a_comma_cuts_with_nothing_after_it_but_not_between_thousands() {
        let words = |text: &str| on_beat(text).into_iter().map(|piece| piece.words).collect::<Vec<_>>();
        assert_eq!(words("1,2,3,4,5,6,7,8,9,10"), ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"]);
        assert_eq!(words("1,000, 2,000,3,000 and 1,000,000"), ["1,000", "2,000", "3,000 and 1,000,000"]);
        assert_eq!(words("one,two, 3.5,10:30"), ["one", "two", "3.5", "10:30"]);
        assert_eq!(on_beat("1,2.")[1], Piece { words: "2".into(), marks: ".".into(), ends: Ending::Sentence });
        // Off the beat, they stay whole.
        assert_eq!(cut("1,2,3"), [piece("1,2,3", "", Ending::Sentence)]);
    }

    #[test]
    fn words_in_any_script_are_words() {
        assert_eq!(cut("नमस्ते! ¿Cómo estás?"), [piece("नमस्ते", "!", Ending::Sentence), piece("¿Cómo estás", "?", Ending::Sentence)]);
    }
}
