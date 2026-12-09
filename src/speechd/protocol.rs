//! speech-dispatcher's protocol for its output modules, as 0.12.1 speaks it
//! (its manual's "Communication Protocol for Output Modules", and what it
//! was seen to send its espeak-ng module, the design's "Orca's voice"): a
//! command a line, some followed by a block of lines ended by a lone `.`,
//! each answered with a reply that begins with its code; and while a
//! message is spoken, the module's events, which the server reads between
//! its replies: `701 BEGIN`, `705 AUDIO` with the samples, `700 INDEX
//! MARK`, `706 ICON`, then `702 END`, `703 STOP` or `704 PAUSE`.

use std::io::{self, BufRead, Write};

/// A line read, without its line ending; none once there's nothing more.
/// Bytes that aren't UTF-8 are read as near as they go.
pub fn line(input: &mut impl BufRead) -> io::Result<Option<String>> {
    let mut bytes = Vec::new();
    if input.read_until(b'\n', &mut bytes)? == 0 {
        return Ok(None);
    }
    while bytes.last().is_some_and(|byte| matches!(byte, b'\n' | b'\r')) {
        bytes.pop();
    }
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

/// The lines up to a lone `.`, each line of the text that was a lone `.`
/// given back as one (it comes as `..`); none where the input ends first.
pub fn block(input: &mut impl BufRead) -> io::Result<Option<Vec<String>>> {
    let mut lines = Vec::new();
    loop {
        match line(input)? {
            None => return Ok(None),
            Some(line) if line == "." => return Ok(Some(lines)),
            Some(line) if line == ".." => lines.push(".".into()),
            Some(line) => lines.push(line),
        }
    }
}

/// A block of settings' `name=value` lines, each name in lower case; a
/// line without `=` is left out.
pub fn settings(lines: &[String]) -> Vec<(String, String)> {
    lines.iter().filter_map(|line| line.split_once('=')).map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_string())).collect()
}

/// What a module tells the server of a message as it's spoken.
#[derive(Debug, Clone, PartialEq)]
pub enum Event<'a> {
    /// It has begun to be heard.
    Begin,
    /// It has all been sent.
    End,
    /// It was stopped before its end.
    Stop,
    /// It was paused before its end.
    Pause,
    /// The SSML mark of this name has been reached.
    Mark(&'a str),
    /// The sound icon of this name, for the server to play.
    Icon(&'a str),
    /// Samples for the server to play, 16 bits, one channel, at this rate.
    Audio(&'a [i16], u32),
}

/// `event` as the server reads it.
pub fn write_event(out: &mut impl Write, event: &Event) -> io::Result<()> {
    match event {
        Event::Begin => out.write_all(b"701 BEGIN\n"),
        Event::End => out.write_all(b"702 END\n"),
        Event::Stop => out.write_all(b"703 STOP\n"),
        Event::Pause => out.write_all(b"704 PAUSE\n"),
        Event::Mark(name) => write!(out, "700-{}\n700 INDEX MARK\n", one_line(name)),
        Event::Icon(name) => write!(out, "706-{}\n706 ICON\n", one_line(name)),
        Event::Audio(samples, rate) => out.write_all(&audio(samples, *rate)),
    }
}

/// A name kept to one line, since a newline would end it early.
fn one_line(name: &str) -> String {
    name.replace(['\n', '\r'], " ")
}

/// The escape that keeps the samples' bytes from ending a line, as HDLC
/// escapes its own: a newline or this byte is sent as this byte, then the
/// byte with its bit 5 flipped.
pub const ESCAPE: u8 = 0x7D;

/// A `705 AUDIO` event: the samples' format a line each, then `705-AUDIO`,
/// a zero byte and the samples, little-endian and escaped ([`ESCAPE`]),
/// then `705 AUDIO`.
pub fn audio(samples: &[i16], rate: u32) -> Vec<u8> {
    let mut out = format!("705-bits=16\n705-num_channels=1\n705-sample_rate={rate}\n705-num_samples={}\n705-big_endian=0\n705-AUDIO\0", samples.len()).into_bytes();
    out.reserve(samples.len() * 2 + samples.len() / 64 + 16);
    for byte in samples.iter().flat_map(|sample| sample.to_le_bytes()) {
        if byte == b'\n' || byte == ESCAPE {
            out.extend([ESCAPE, byte ^ 0x20]);
        } else {
            out.push(byte);
        }
    }
    out.extend_from_slice(b"\n705 AUDIO\n");
    out
}

/// The samples of a `705-AUDIO` line's bytes after its zero byte, the
/// escapes undone: what the server reads back.
pub fn unescaped(bytes: &[u8]) -> Vec<i16> {
    let mut plain = Vec::with_capacity(bytes.len());
    let mut escaped = false;
    for &byte in bytes {
        if escaped {
            plain.push(byte ^ 0x20);
            escaped = false;
        } else if byte == ESCAPE {
            escaped = true;
        } else {
            plain.push(byte);
        }
    }
    plain.as_chunks::<2>().0.iter().map(|pair| i16::from_le_bytes(*pair)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_comes_without_its_ending_and_none_at_the_end() {
        let mut input = "INIT\r\nSPEAK\nlast".as_bytes();
        assert_eq!(line(&mut input).unwrap().as_deref(), Some("INIT"));
        assert_eq!(line(&mut input).unwrap().as_deref(), Some("SPEAK"));
        assert_eq!(line(&mut input).unwrap().as_deref(), Some("last"));
        assert_eq!(line(&mut input).unwrap(), None);
    }

    #[test]
    fn a_block_ends_at_a_lone_dot_and_a_doubled_one_is_a_dot_of_the_text() {
        let mut input = "<speak>One\n..\n...\n.two</speak>\n.\nSTOP\n".as_bytes();
        assert_eq!(block(&mut input).unwrap(), Some(vec!["<speak>One".into(), ".".into(), "...".into(), ".two</speak>".into()]));
        assert_eq!(line(&mut input).unwrap().as_deref(), Some("STOP"));
        assert_eq!(block(&mut "cut off\n".as_bytes()).unwrap(), None);
    }

    #[test]
    fn settings_are_names_and_values() {
        let lines = ["rate=20", "Voice = male1", "synthesis_voice=NULL", "nonsense"].map(String::from);
        assert_eq!(settings(&lines), [("rate".into(), "20".into()), ("voice".into(), "male1".into()), ("synthesis_voice".into(), "NULL".into())]);
    }

    fn written(event: Event) -> Vec<u8> {
        let mut out = Vec::new();
        write_event(&mut out, &event).unwrap();
        out
    }

    #[test]
    fn events_are_written_as_the_server_reads_them() {
        assert_eq!(written(Event::Begin), b"701 BEGIN\n");
        assert_eq!(written(Event::End), b"702 END\n");
        assert_eq!(written(Event::Stop), b"703 STOP\n");
        assert_eq!(written(Event::Pause), b"704 PAUSE\n");
        assert_eq!(written(Event::Mark("0:4")), b"700-0:4\n700 INDEX MARK\n");
        assert_eq!(written(Event::Icon("bell\nring")), b"706-bell ring\n706 ICON\n");
    }

    #[test]
    fn audio_says_its_format_then_its_samples_escaped() {
        // 0x0A7D is a newline's byte and the escape's, little-endian.
        let samples = [0x0A7D_i16, -1, 0, 0x7D0A];
        let event = audio(&samples, 24_000);
        let head = b"705-bits=16\n705-num_channels=1\n705-sample_rate=24000\n705-num_samples=4\n705-big_endian=0\n705-AUDIO\0";
        assert!(event.starts_with(head));
        let body = &event[head.len()..event.len() - b"\n705 AUDIO\n".len()];
        assert!(event.ends_with(b"\n705 AUDIO\n"));
        assert!(!body.contains(&b'\n'), "no newline among the samples");
        assert_eq!(body[..4], [ESCAPE, 0x7D ^ 0x20, ESCAPE, b'\n' ^ 0x20]);
        assert_eq!(unescaped(body), samples);
    }

    #[test]
    fn every_sample_comes_back_as_it_went() {
        let samples: Vec<i16> = (i16::MIN..=i16::MAX).step_by(7).collect();
        let event = audio(&samples, 24_000);
        let start = event.iter().position(|&byte| byte == 0).unwrap() + 1;
        assert_eq!(unescaped(&event[start..event.len() - b"\n705 AUDIO\n".len()]), samples);
    }
}
