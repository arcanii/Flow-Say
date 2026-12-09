//! What's written between double brackets among the words, for timing:
//! the Mac's embedded speech commands as its `say` reads them, and a
//! command of Flow-Say's own. `[[slnc 500]]` is a silence of 500 ms, the
//! Mac's own, so a text written for its `say` pauses as long here; the
//! pause a stop or a comma makes isn't added to it. `[[beat 1000]]`,
//! Flow-Say's own, puts what follows on a beat until `[[beat 0]]`: each
//! piece (cut at its commas and stops, [`crate::text::on_beat`]) starts
//! 1000 ms after the one before, and the last has its beat whole, so
//! `[[beat 1000]] 1, 2, 3, 4, 5, 6, 7, 8, 9, 10` counts to ten in ten
//! seconds. A piece longer than its beat is spoken faster to fit
//! ([`crate::speech`]). Several commands may share the brackets, between
//! semicolons (`[[slnc 200; beat 500]]`), as the Mac's may. A command it
//! doesn't do (the Mac's `rate`, `volm`, `emph` and the rest), or one it
//! can't read, is left out unspoken; brackets that aren't closed are words.
//! The Mac's `say` speaks a command it doesn't know, `beat` among them.

use crate::model::RATE;

/// The longest silence a `slnc` makes, in milliseconds: an hour.
const LONGEST_SILENCE: f64 = 3_600_000.0;

/// The longest beat, in milliseconds: a minute.
const LONGEST_BEAT: f64 = 60_000.0;

/// A part of the text: words, or a silence between them.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    /// Words to speak, each piece on a beat so many samples long, or not.
    Words { text: String, beat: Option<usize> },
    /// A silence, in samples.
    Silence(usize),
}

/// A command it does.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Command {
    /// `slnc`: a silence, in samples.
    Silence(usize),
    /// `beat`: a beat, in samples, or none (`beat 0`).
    Beat(Option<usize>),
}

/// `text` in its parts, in order, the commands taken out of the words.
/// Words with only spaces between commands are left out.
pub fn parts(text: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut words = String::new();
    let mut beat = None;
    let mut rest = text;
    while let Some(open) = rest.find("[[") {
        let Some(close) = rest[open + 2..].find("]]").map(|close| open + 2 + close) else { break };
        words.push_str(&rest[..open]);
        for command in rest[open + 2..close].split(';').filter_map(read) {
            match command {
                Command::Silence(samples) => {
                    ended(&mut parts, &mut words, beat);
                    match parts.last_mut() {
                        Some(Part::Silence(before)) => *before += samples,
                        _ => parts.push(Part::Silence(samples)),
                    }
                }
                Command::Beat(new) if new != beat => {
                    ended(&mut parts, &mut words, beat);
                    beat = new;
                }
                Command::Beat(_) => {}
            }
        }
        rest = &rest[close + 2..];
    }
    words.push_str(rest);
    ended(&mut parts, &mut words, beat);
    parts
}

/// The words so far made a part, on `beat`, where they're more than spaces.
fn ended(parts: &mut Vec<Part>, words: &mut String, beat: Option<usize>) {
    let text = std::mem::take(words);
    if !text.trim().is_empty() {
        parts.push(Part::Words { text, beat });
    }
}

/// One command, `slnc 500` or `beat 1000`, its name in any case; `None` for
/// one it doesn't do or can't read.
fn read(command: &str) -> Option<Command> {
    let mut words = command.split_whitespace();
    let (name, value) = (words.next()?, words.next()?);
    if words.next().is_some() {
        return None;
    }
    let ms = value.parse::<f64>().ok().filter(|ms| ms.is_finite() && *ms >= 0.0)?;
    if name.eq_ignore_ascii_case("slnc") {
        Some(Command::Silence(samples(ms.min(LONGEST_SILENCE))))
    } else if name.eq_ignore_ascii_case("beat") {
        Some(Command::Beat(Some(samples(ms.min(LONGEST_BEAT))).filter(|&beat| beat > 0)))
    } else {
        None
    }
}

/// `ms` milliseconds in samples at Kokoro's rate.
fn samples(ms: f64) -> usize {
    (ms * f64::from(RATE) / 1000.0).round() as usize
}

/// Whether `text` has words to speak, its commands left out.
pub fn has_words(text: &str) -> bool {
    parts(text).iter().any(|part| matches!(part, Part::Words { text, .. } if !crate::text::pieces(text).is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str, beat: Option<usize>) -> Part {
        Part::Words { text: text.into(), beat }
    }

    #[test]
    fn a_silence_comes_between_the_words_it_stands_among() {
        assert_eq!(parts("Waiting 10 seconds [[slnc 10000]] and done"), [words("Waiting 10 seconds ", None), Part::Silence(240_000), words(" and done", None)]);
        assert_eq!(parts("[[slnc 500]]Go"), [Part::Silence(12_000), words("Go", None)]);
        assert_eq!(parts("plain words"), [words("plain words", None)]);
    }

    #[test]
    fn a_beat_holds_until_its_changed_or_ended() {
        assert_eq!(
            parts("Counting down [[beat 1000]] 3, 2, 1, [[beat 0]] go!"),
            [words("Counting down ", None), words(" 3, 2, 1, ", Some(24_000)), words(" go!", None)]
        );
        assert_eq!(parts("[[beat 500]] 1, 2 [[beat 500]] 3 [[beat 250]] 4"), [words(" 1, 2  3 ", Some(12_000)), words(" 4", Some(6_000))]);
        // A silence on a beat leaves it on.
        assert_eq!(parts("[[beat 1000]] 1, [[slnc 2000]] 2"), [words(" 1, ", Some(24_000)), Part::Silence(48_000), words(" 2", Some(24_000))]);
    }

    #[test]
    fn commands_may_share_the_brackets_and_silences_together_are_one() {
        assert_eq!(parts("a [[slnc 100; beat 1000]] b"), [words("a ", None), Part::Silence(2_400), words(" b", Some(24_000))]);
        assert_eq!(parts("a [[slnc 100]] [[slnc 200]] b"), [words("a ", None), Part::Silence(7_200), words(" b", None)]);
        assert_eq!(parts("a [[SLNC 1000]] b"), [words("a ", None), Part::Silence(24_000), words(" b", None)]);
    }

    #[test]
    fn a_command_it_doesnt_do_or_cant_read_is_left_out_unspoken() {
        assert_eq!(parts("one [[rate 100]] two [[emph +]]three"), [words("one  two three", None)]);
        for unread in ["slnc", "slnc -5", "slnc soon", "slnc 5 5", "slnc inf", "slnc NaN", ""] {
            assert_eq!(parts(&format!("a [[{unread}]] b")), [words("a  b", None)], "{unread}");
        }
    }

    #[test]
    fn brackets_that_arent_closed_are_words() {
        assert_eq!(parts("a [[slnc 500 b"), [words("a [[slnc 500 b", None)]);
        assert_eq!(parts("a [[slnc 500]] b [[ c"), [words("a ", None), Part::Silence(12_000), words(" b [[ c", None)]);
    }

    #[test]
    fn a_silence_is_at_most_an_hour_and_a_beat_a_minute() {
        assert_eq!(parts("[[slnc 99999999999]] a"), [Part::Silence(24_000 * 3600), words(" a", None)]);
        assert_eq!(parts("[[beat 99999999999]] a"), [words(" a", Some(24_000 * 60))]);
        assert_eq!(parts("[[slnc 0.5]] a"), [Part::Silence(12), words(" a", None)]);
    }

    #[test]
    fn only_words_are_something_to_say() {
        assert!(has_words("a [[slnc 100]]"));
        assert!(!has_words("[[slnc 1000]]"));
        assert!(!has_words("[[beat 1000]] , . [[slnc 100]]"));
    }
}
