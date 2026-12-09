//! The flags `say` reads: the Mac's `say(1)`'s, as it reads them, and
//! Flow-Say's own for its people and its first time. As with the Mac's, a
//! flag may stand among the words (`say hello -v Fred again` is `say -v Fred
//! hello again`), its value attached or next (`-vFred`, `-v Fred`,
//! `--voice=Fred`, `--voice Fred`), the last of one given twice counting,
//! and `--` ends them. What's asked of the Mac's `say` that this one
//! doesn't do is [`Asked::HandOff`] ([`Macs`]): a flag of its own, a voice
//! Kokoro hasn't, or an `-o` that isn't a `.wav` where no `-v` is given.
//! On the Mac that goes to `/usr/bin/say` with the same arguments
//! ([`crate::handoff`]), so `flowapp first say` breaks no script written
//! for it.

use std::path::PathBuf;

use crate::speechd::Switch;
use crate::{voices, wav};

/// What `say` was asked to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    /// Speak the text, or with `-o` write it to a WAV.
    Speak(Speech),
    /// `-v '?'`: the voices, a line each.
    Voices,
    /// `--person`: who's at the computer now, added if they're new.
    Person(Person),
    /// `--who`: the person now.
    Who,
    /// `--people`: everyone, the person now marked.
    People,
    /// `--forget`: one taken off the list.
    Forget(String),
    /// `--setup`: the first time's fetching and asking, on purpose.
    Setup,
    /// `--ready`: whether the model and voices are here and checked.
    Ready,
    /// `--hello`: it introduces itself, as flowapp asks once it's
    /// installed.
    Hello,
    /// `--speech-dispatcher`, with `on` or `off` or alone: flow-say set up
    /// as speech-dispatcher's voice, taken away, or what's set up.
    SpeechDispatcher(Switch),
    /// `--speech-dispatcher-module`: speech-dispatcher's output module, as
    /// speech-dispatcher runs it, its configuration file after it.
    Module,
    /// `--version`, or `--flow-say-version`, which the release scripts ask.
    Version,
    /// `--help`.
    Help,
    /// What's asked of the Mac's `say` that this one doesn't do.
    HandOff(Macs),
}

/// What's asked of the Mac's `say`, and not of this one.
#[derive(Debug, Clone, PartialEq)]
pub enum Macs {
    /// A flag of the Mac's that this one doesn't take, as it was given.
    Flag(String),
    /// A voice Kokoro hasn't (`Samantha`), or none (`-v ''`, which the
    /// Mac's reads as its own default). Never a blend.
    Voice(String),
    /// An `-o` that isn't a `.wav` (`out.aiff`, or `out`, which the Mac's
    /// makes `out.aiff`), with no `-v`.
    Out(PathBuf),
}

/// Text to speak, and how.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Speech {
    pub voice: Option<String>,
    /// Words a minute.
    pub rate: Option<f32>,
    /// A WAV to write instead of playing.
    pub out: Option<PathBuf>,
    pub text: Text,
}

/// Where the text comes from.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Text {
    /// The words given, joined by spaces.
    Words(String),
    /// `-f`'s file.
    File(PathBuf),
    /// Standard input: no words and no file, or `-f -`.
    #[default]
    Input,
}

/// `--person`'s name, and what's kept as theirs with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Person {
    pub name: String,
    /// How the name sounds: a respelling, or IPA between slashes.
    pub said: Option<String>,
    pub voice: Option<String>,
    pub rate: Option<f32>,
}

/// Why the flags couldn't be read, said before the usage line.
#[derive(Debug, Clone, PartialEq)]
pub struct Wrong(pub String);

/// The Mac's flags that this one doesn't take: an output device, sending
/// over the network, words lit as they're spoken, progress, and the file's
/// formats (AIFF and the rest).
const MACS_SHORT: [char; 3] = ['a', 'i', 'n'];
const MACS_LONG: [&str; 9] = ["audio-device", "network-send", "interactive", "progress", "file-format", "data-format", "channels", "bit-rate", "quality"];

/// Reads `args`, the program's name left out.
pub fn read(args: &[String]) -> Result<Asked, Wrong> {
    let mut given = Given::default();
    let mut words: Vec<&str> = Vec::new();
    let mut rest = args.iter().map(String::as_str);
    while let Some(arg) = rest.next() {
        if arg == "--" {
            words.extend(rest.by_ref());
            break;
        }
        if let Some(long) = arg.strip_prefix("--") {
            let (name, attached) = match long.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (long, None),
            };
            if MACS_LONG.contains(&name) {
                return Ok(Asked::HandOff(Macs::Flag(arg.to_string())));
            }
            let Some(flag) = Flag::long(name) else { return Err(Wrong(format!("unrecognized option `--{name}'"))) };
            let value = match (flag.takes_value(), attached) {
                (true, Some(value)) => Some(value.to_string()),
                (true, None) => Some(rest.next().ok_or_else(|| Wrong(format!("option `--{name}' requires an argument")))?.to_string()),
                (false, Some(_)) => return Err(Wrong(format!("option `--{name}' doesn't allow an argument"))),
                (false, None) => None,
            };
            given.put(flag, value)?;
        } else if let Some(letter) = arg.strip_prefix('-').and_then(|short| short.chars().next()) {
            if MACS_SHORT.contains(&letter) {
                return Ok(Asked::HandOff(Macs::Flag(arg.to_string())));
            }
            let Some(flag) = Flag::short(letter) else { return Err(Wrong(format!("invalid option -- {letter}"))) };
            // Every short flag takes a value, which may be the next word
            // even where it begins with a dash, as getopt reads it.
            let attached = &arg[1 + letter.len_utf8()..];
            let value = if attached.is_empty() { rest.next().ok_or_else(|| Wrong(format!("option requires an argument -- {letter}")))? } else { attached };
            given.put(flag, Some(value.to_string()))?;
        } else {
            words.push(arg);
        }
    }
    given.asked(&words)
}

/// A flag this one takes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Flag {
    Voice,
    Rate,
    Out,
    File,
    Said,
    Person,
    Forget,
    Who,
    People,
    Setup,
    Ready,
    Hello,
    SpeechDispatcher,
    Module,
    Version,
    Help,
}

impl Flag {
    fn short(letter: char) -> Option<Self> {
        Some(match letter {
            'v' => Self::Voice,
            'r' => Self::Rate,
            'o' => Self::Out,
            'f' => Self::File,
            _ => return None,
        })
    }

    fn long(name: &str) -> Option<Self> {
        Some(match name {
            "voice" => Self::Voice,
            "rate" => Self::Rate,
            "output-file" => Self::Out,
            "input-file" => Self::File,
            "said" => Self::Said,
            "person" => Self::Person,
            "forget" => Self::Forget,
            "who" => Self::Who,
            "people" => Self::People,
            "setup" => Self::Setup,
            "ready" => Self::Ready,
            "hello" => Self::Hello,
            "speech-dispatcher" => Self::SpeechDispatcher,
            "speech-dispatcher-module" => Self::Module,
            "version" | "flow-say-version" => Self::Version,
            "help" => Self::Help,
            _ => return None,
        })
    }

    fn takes_value(self) -> bool {
        matches!(self, Self::Voice | Self::Rate | Self::Out | Self::File | Self::Said | Self::Person | Self::Forget)
    }
}

/// One of the program's own asks, which stands alone (but `--person`,
/// which takes `--said`, `-v` and `-r` as the person's own).
#[derive(Debug, Clone, PartialEq)]
enum Own {
    Person(String),
    Forget(String),
    Who,
    People,
    Setup,
    Ready,
    Hello,
    SpeechDispatcher,
    Module,
    Version,
    Help,
}

impl Own {
    fn flag(&self) -> &'static str {
        match self {
            Self::Person(_) => "--person",
            Self::Forget(_) => "--forget",
            Self::Who => "--who",
            Self::People => "--people",
            Self::Setup => "--setup",
            Self::Ready => "--ready",
            Self::Hello => "--hello",
            Self::SpeechDispatcher => "--speech-dispatcher",
            Self::Module => "--speech-dispatcher-module",
            Self::Version => "--version",
            Self::Help => "--help",
        }
    }
}

/// The flags as they're read, the last of each counting.
#[derive(Debug, Default)]
struct Given {
    voice: Option<String>,
    rate: Option<f32>,
    out: Option<PathBuf>,
    file: Option<PathBuf>,
    said: Option<String>,
    own: Option<Own>,
}

impl Given {
    fn put(&mut self, flag: Flag, value: Option<String>) -> Result<(), Wrong> {
        let value = value.unwrap_or_default();
        match flag {
            Flag::Voice => self.voice = Some(value),
            Flag::Rate => self.rate = Some(rate(&value)?),
            Flag::Out => self.out = Some(PathBuf::from(value)),
            Flag::File => self.file = Some(PathBuf::from(value)),
            Flag::Said => self.said = Some(value),
            Flag::Person => self.own(Own::Person(value))?,
            Flag::Forget => self.own(Own::Forget(value))?,
            Flag::Who => self.own(Own::Who)?,
            Flag::People => self.own(Own::People)?,
            Flag::Setup => self.own(Own::Setup)?,
            Flag::Ready => self.own(Own::Ready)?,
            Flag::Hello => self.own(Own::Hello)?,
            Flag::SpeechDispatcher => self.own(Own::SpeechDispatcher)?,
            Flag::Module => self.own(Own::Module)?,
            Flag::Version => self.own(Own::Version)?,
            Flag::Help => self.own(Own::Help)?,
        }
        Ok(())
    }

    fn own(&mut self, own: Own) -> Result<(), Wrong> {
        if let Some(before) = &self.own {
            if before.flag() != own.flag() {
                return Err(Wrong(format!("{} and {} can't be asked together", before.flag(), own.flag())));
            }
        }
        self.own = Some(own);
        Ok(())
    }

    fn asked(self, words: &[&str]) -> Result<Asked, Wrong> {
        let speaks = self.out.is_some() || self.file.is_some() || !words.is_empty();
        if self.said.is_some() && !matches!(self.own, Some(Own::Person(_))) {
            return Err(Wrong("--said goes with --person".into()));
        }
        if let Some(own) = self.own {
            return match own {
                Own::Person(_) if speaks => Err(Wrong("--person speaks nothing: give it no text, -f or -o".into())),
                Own::Person(name) => match name.trim() {
                    "" => Err(Wrong("--person needs a name".into())),
                    name => Ok(Asked::Person(Person { name: name.to_string(), said: self.said, voice: self.voice, rate: self.rate })),
                },
                // Its word after it, `on` or `off`, is no text to speak.
                Own::SpeechDispatcher if self.out.is_none() && self.file.is_none() && self.voice.is_none() && self.rate.is_none() => match words {
                    [] => Ok(Asked::SpeechDispatcher(Switch::Status)),
                    ["on"] => Ok(Asked::SpeechDispatcher(Switch::On)),
                    ["off"] => Ok(Asked::SpeechDispatcher(Switch::Off)),
                    _ => Err(Wrong("--speech-dispatcher takes on, off, or nothing".into())),
                },
                // speech-dispatcher gives it its configuration file, which
                // it has none of its own to read.
                Own::Module if self.out.is_none() && self.file.is_none() && self.voice.is_none() && self.rate.is_none() && words.len() <= 1 => Ok(Asked::Module),
                other if speaks || self.voice.is_some() || self.rate.is_some() => Err(Wrong(format!("{} stands alone", other.flag()))),
                Own::Forget(name) => match name.trim() {
                    "" => Err(Wrong("--forget needs a name".into())),
                    name => Ok(Asked::Forget(name.to_string())),
                },
                Own::Who => Ok(Asked::Who),
                Own::People => Ok(Asked::People),
                Own::Setup => Ok(Asked::Setup),
                Own::Ready => Ok(Asked::Ready),
                Own::Hello => Ok(Asked::Hello),
                own @ (Own::SpeechDispatcher | Own::Module) => Err(Wrong(format!("{} stands alone", own.flag()))),
                Own::Version => Ok(Asked::Version),
                Own::Help => Ok(Asked::Help),
            };
        }
        if self.voice.as_deref() == Some("?") {
            return Ok(Asked::Voices);
        }
        if let Some(voice) = self.voice.as_deref().filter(|voice| is_the_macs(voice)) {
            return Ok(Asked::HandOff(Macs::Voice(voice.to_string())));
        }
        // With a voice of Kokoro's asked, the Mac's `say` couldn't speak it:
        // speaking says only a `.wav` is written.
        if let Some(out) = self.out.as_deref().filter(|out| self.voice.is_none() && !wav::is_named(out)) {
            return Ok(Asked::HandOff(Macs::Out(out.to_path_buf())));
        }
        let text = match self.file {
            Some(_) if !words.is_empty() => return Err(Wrong("give the text as words or with -f, not both".into())),
            Some(file) if file.as_os_str() == "-" => Text::Input,
            Some(file) => Text::File(file),
            None if words.is_empty() => Text::Input,
            None => Text::Words(words.join(" ")),
        };
        Ok(Asked::Speak(Speech { voice: self.voice, rate: self.rate, out: self.out, text }))
    }
}

/// Whether `-v`'s voice is the Mac's: one name, none of Kokoro's or a pack's (in
/// case). A blend never is, even one naming a voice Kokoro hasn't, since
/// no Mac voice has `+` or `:` in its name.
fn is_the_macs(voice: &str) -> bool {
    !voice.contains(['+', ':']) && voices::known(voice).is_none()
}

/// `-r`'s words a minute: a number above nothing.
fn rate(value: &str) -> Result<f32, Wrong> {
    match value.trim().parse::<f32>() {
        Ok(rate) if rate.is_finite() && rate > 0.0 => Ok(rate),
        _ => Err(Wrong(format!("{value}: not a rate (words a minute)"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_line(line: &str) -> Result<Asked, Wrong> {
        read(&line.split_whitespace().map(String::from).collect::<Vec<_>>())
    }

    fn speech(line: &str) -> Speech {
        match read_line(line) {
            Ok(Asked::Speak(speech)) => speech,
            other => panic!("{line}: not speech but {other:?}"),
        }
    }

    #[test]
    fn the_words_are_the_text_joined_by_spaces() {
        assert_eq!(speech("hello there world").text, Text::Words("hello there world".into()));
    }

    #[test]
    fn flags_among_the_words_are_read_as_the_macs_say_reads_them() {
        // The Mac's `say -o j.aiff hello world -v Fred again` wrote the
        // same file as `say -o k.aiff -v Fred "hello world again"`.
        let speech = speech("hello world -v bm_george again");
        assert_eq!(speech.voice.as_deref(), Some("bm_george"));
        assert_eq!(speech.text, Text::Words("hello world again".into()));
    }

    #[test]
    fn a_flags_value_comes_attached_after_an_equals_sign_or_next() {
        for line in ["-vbm_george hi", "-v bm_george hi", "--voice=bm_george hi", "--voice bm_george hi"] {
            assert_eq!(speech(line).voice.as_deref(), Some("bm_george"), "{line}");
        }
        let speech = speech("-r 300 --output-file=out.wav --input-file text.txt");
        assert_eq!((speech.rate, speech.out, speech.text), (Some(300.0), Some(PathBuf::from("out.wav")), Text::File(PathBuf::from("text.txt"))));
    }

    #[test]
    fn two_dashes_end_the_flags() {
        assert_eq!(speech("-- -v is a flag").text, Text::Words("-v is a flag".into()));
        assert_eq!(speech("-v af_heart -- --who").text, Text::Words("--who".into()));
    }

    #[test]
    fn the_last_of_a_flag_given_twice_counts() {
        assert_eq!(speech("-v am_adam -v bm_george hi").voice.as_deref(), Some("bm_george"));
    }

    #[test]
    fn a_question_mark_for_the_voice_lists_the_voices() {
        assert_eq!(read_line("-v ?"), Ok(Asked::Voices));
        assert_eq!(read_line("--voice=?"), Ok(Asked::Voices));
    }

    #[test]
    fn standard_input_is_read_with_no_words_or_from_a_file_named_dash() {
        assert_eq!(speech("").text, Text::Input);
        assert_eq!(speech("-v af_heart").text, Text::Input);
        assert_eq!(speech("-f -").text, Text::Input);
    }

    #[test]
    fn words_and_a_file_together_are_wrong() {
        assert!(read_line("-f text.txt hello").is_err());
    }

    #[test]
    fn the_macs_flags_this_one_doesnt_take_are_handed_off() {
        for line in ["-i hello", "-a 51 hi", "-n host:1234 hi", "--progress hi", "hi --data-format=LEF32@22050", "--interactive=bold hi", "--quality 127 hi"] {
            assert!(matches!(read_line(line), Ok(Asked::HandOff(Macs::Flag(_)))), "{line}");
        }
        assert_eq!(read_line("-v af_heart --progress hi"), Ok(Asked::HandOff(Macs::Flag("--progress".into()))), "whatever voice is asked");
    }

    fn read_all(args: &[&str]) -> Result<Asked, Wrong> {
        read(&args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn a_voice_kokoro_hasnt_is_the_macs_but_a_blend_never_is() {
        assert_eq!(read_line("-v Samantha hi"), Ok(Asked::HandOff(Macs::Voice("Samantha".into()))));
        assert_eq!(read_line("hello -v Fred again"), Ok(Asked::HandOff(Macs::Voice("Fred".into()))), "among the words too");
        assert_eq!(read_all(&["-v", "Aaron (Enhanced)", "hi"]), Ok(Asked::HandOff(Macs::Voice("Aaron (Enhanced)".into()))));
        assert_eq!(read_all(&["-v", "", "hi"]), Ok(Asked::HandOff(Macs::Voice(String::new()))), "the Mac's speaks in its default voice");
        assert_eq!(read_line("-v Samantha -o out.wav hi"), Ok(Asked::HandOff(Macs::Voice("Samantha".into()))), "the Mac's voice writes the Mac's file");
        assert_eq!(speech("-v AF_Heart hi").voice.as_deref(), Some("AF_Heart"), "Kokoro's, in any case");
        for line in ["-v af_heart+Samantha hi", "-v Samantha:2 hi", "-v af_heart:70+af_nicole:30 hi"] {
            assert!(matches!(read_line(line), Ok(Asked::Speak(_))), "{line}: speaking says what's wrong with a blend");
        }
    }

    #[test]
    fn an_out_that_isnt_a_wav_is_the_macs_unless_one_of_kokoros_voices_is_asked() {
        assert_eq!(read_line("-o out.aiff hi"), Ok(Asked::HandOff(Macs::Out("out.aiff".into()))));
        assert_eq!(read_line("hi -o out"), Ok(Asked::HandOff(Macs::Out("out".into()))), "the Mac's makes it out.aiff");
        assert_eq!(speech("-o OUT.WAV hi").out, Some(PathBuf::from("OUT.WAV")));
        assert_eq!(speech("-v bm_george -o out.aiff hi").out, Some(PathBuf::from("out.aiff")), "speaking says only a .wav is written");
        assert_eq!(speech("-v af_heart+af_nicole -o out.aiff hi").out, Some(PathBuf::from("out.aiff")));
        assert_eq!(read_line("-v ? -o out.aiff"), Ok(Asked::Voices));
    }

    #[test]
    fn an_unknown_flag_or_a_missing_value_is_wrong_in_the_macs_words() {
        assert_eq!(read_line("-z hi"), Err(Wrong("invalid option -- z".into())));
        assert_eq!(read_line("--loud hi"), Err(Wrong("unrecognized option `--loud'".into())));
        assert_eq!(read_line("hi -v"), Err(Wrong("option requires an argument -- v".into())));
        assert_eq!(read_line("hi --voice"), Err(Wrong("option `--voice' requires an argument".into())));
        assert_eq!(read_line("--who=me"), Err(Wrong("option `--who' doesn't allow an argument".into())));
    }

    #[test]
    fn a_rate_is_words_a_minute_above_none() {
        assert_eq!(speech("-r 90.5 hi").rate, Some(90.5));
        for line in ["-r fast hi", "-r 0 hi", "-r -5 hi", "-r inf hi"] {
            assert!(read_line(line).is_err(), "{line}");
        }
    }

    #[test]
    fn a_person_keeps_what_comes_with_them_and_nothing_is_spoken() {
        let args: Vec<String> = ["--person", " Mika ", "--said", "Meeka", "-v", "af_nicole", "-r", "160"].map(String::from).to_vec();
        let mika = Person { name: "Mika".into(), said: Some("Meeka".into()), voice: Some("af_nicole".into()), rate: Some(160.0) };
        assert_eq!(read(&args), Ok(Asked::Person(mika)));
        for line in ["--person Mika hello", "--person Mika -o out.wav", "--person Mika -f text.txt"] {
            assert!(read_line(line).is_err(), "{line}");
        }
        assert_eq!(read(&["--person".to_string(), " ".to_string()]), Err(Wrong("--person needs a name".into())));
    }

    #[test]
    fn how_a_name_is_said_goes_only_with_a_person() {
        assert_eq!(read_line("--said Meeka hello"), Err(Wrong("--said goes with --person".into())));
    }

    #[test]
    fn the_programs_own_asks_stand_alone() {
        assert_eq!(read_line("--who"), Ok(Asked::Who));
        assert_eq!(read_line("--people"), Ok(Asked::People));
        assert_eq!(read_line("--forget Mika"), Ok(Asked::Forget("Mika".into())));
        assert_eq!(read_line("--setup"), Ok(Asked::Setup));
        assert_eq!(read_line("--ready"), Ok(Asked::Ready));
        assert_eq!(read_line("--hello"), Ok(Asked::Hello));
        assert_eq!(read_line("--flow-say-version"), Ok(Asked::Version));
        assert_eq!(read_line("--help"), Ok(Asked::Help));
        for line in ["--who hello", "--setup -v af_heart", "--ready -o out.wav", "--people -r 200", "--hello there", "--hello --setup"] {
            assert!(read_line(line).is_err(), "{line}");
        }
        assert_eq!(read_line("--who --people"), Err(Wrong("--who and --people can't be asked together".into())));
    }

    #[test]
    fn speech_dispatcher_is_switched_on_or_off_and_its_module_takes_its_configuration_file() {
        assert_eq!(read_line("--speech-dispatcher"), Ok(Asked::SpeechDispatcher(Switch::Status)));
        assert_eq!(read_line("--speech-dispatcher on"), Ok(Asked::SpeechDispatcher(Switch::On)));
        assert_eq!(read_line("off --speech-dispatcher"), Ok(Asked::SpeechDispatcher(Switch::Off)));
        assert_eq!(read_line("--speech-dispatcher-module"), Ok(Asked::Module));
        assert_eq!(read_line("--speech-dispatcher-module /etc/speech-dispatcher/modules/flow-say.conf"), Ok(Asked::Module));
        for line in ["--speech-dispatcher maybe", "--speech-dispatcher on off", "--speech-dispatcher on -v af_heart", "--speech-dispatcher-module a b", "--speech-dispatcher-module -o x.wav", "--speech-dispatcher --who"] {
            assert!(read_line(line).is_err(), "{line}");
        }
    }

    /// The page the download carries, as roff writes a dash in a flag.
    #[test]
    fn the_page_names_every_flag_taken_and_every_one_handed_to_the_macs_say() {
        let page = include_str!("../man/flow-say.1");
        let longs = ["voice", "rate", "output-file", "input-file", "said", "person", "forget", "who", "people", "setup", "ready", "speech-dispatcher", "speech-dispatcher-module", "version", "flow-say-version", "help"];
        for long in longs.iter().chain(&MACS_LONG).filter(|long| !matches!(**long, "audio-device" | "network-send" | "interactive")) {
            assert!(Flag::long(long).is_some() || MACS_LONG.contains(long), "{long} isn't a flag");
            assert!(page.contains(&format!("\\-{}", long.replace('-', "\\-"))), "the page doesn't name --{long}");
        }
        for short in ['v', 'r', 'o', 'f'] {
            assert!(Flag::short(short).is_some() && page.contains(&format!("Fl {short}")), "-{short}");
        }
        for short in MACS_SHORT {
            assert!(page.contains(&format!(".Fl {short} ,")), "the page doesn't name -{short} as the Mac's");
        }
    }
}
