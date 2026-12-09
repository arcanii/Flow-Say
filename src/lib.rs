//! Flow-Say: `say` in Kokoro's voices, run by the program itself through
//! ONNX Runtime, with the Mac's flags, people to address by name, and a
//! skill for Flow's assistant. The design is the repository's DESIGN.md.
//! So far it reads its flags ([`args`]), hands the Mac's own `say` what
//! that one does and this one doesn't ([`handoff`]: its flags, its voices,
//! and files other than a WAV), and speaks ([`speech`]): the silences and
//! beats written among the words taken out ([`commands`]), Kokoro's
//! files fetched and checked the first time ([`fetch`]), found where
//! flowapp put them ([`place`]), the text's phonemes from espeak-ng run as
//! a program of its own ([`phonemes`]) or for Japanese and Mandarin
//! Flow-Say's own ([`japanese`], read from UniDic, and [`mandarin`], from
//! jieba's and pypinyin's dictionaries), the model run through ONNX Runtime
//! ([`model`]), and the speech played aloud ([`play`]) or with `-o`
//! written to a WAV ([`wav`]), in Kokoro's voices or blends of them, which
//! `-v '?'` lists ([`voices`]). It keeps the people it talks to and says
//! their names as they're said ([`people`]), and the first time in a
//! terminal asks how to address the user ([`first`]).
//!
//! Kokoro's side of that, from the text to its audio, is the engine,
//! `flow-say-engine` (`engine/`), which Project Vast's voice helper takes
//! too; its modules are this crate's as well, by the same names, so a path
//! such as `flow_say::voices::Blend` is what it always was.

pub use flow_say_engine::{fetch, japanese, mandarin, model, packs, phonemes, place, text, tokens, voices, wav, zip};

pub mod args;
pub mod commands;
pub mod first;
pub mod handoff;
pub mod hello;
pub mod people;
pub mod play;
pub mod speech;
pub mod speechd;

use std::ffi::OsString;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use args::Asked;

/// The usage line, as the Mac's `say` gives its own after a flag it
/// doesn't know.
pub const USAGE: &str = "usage: say [-v voice] [-r rate] [-o out.wav] [-f file | text…]";

const HELP: &str = "\
say [-v voice] [-r rate] [-o out.wav] [-f file | text…]
                            speak the text (or standard input) in Kokoro's voices
say -v '?'                  the voices
say --person <name> [--said <sound>] [-v voice] [-r rate]
                            who's at the computer now, added if new, with how
                            their name sounds and a voice and rate of their own
say --who                   the person now
say --people                everyone, the person now marked
say --forget <name>         take someone off the list
say --setup                 fetch the voice now (354 MB), and ask how to address you
say --ready                 whether the voice is fetched and checked
say --hello                 introduce itself aloud as Flow, by name and the time of
                            day (asking first where the voice isn't fetched yet),
                            as flowapp has it do once it's installed
say --speech-dispatcher on  on Linux, be the voice of Orca and other apps that speak
                            through speech-dispatcher, asking before each step
say --speech-dispatcher off take that away again; alone, say what's set up

-r is words a minute. flow-say is the same program, by a name the Mac's own
say never has. On the Mac, its own say is handed its voices (-v Samantha),
files other than a .wav (-o out.aiff), and its flags this one doesn't take.";

/// `say` and `flow-say`, the same program by either name.
pub fn main() -> ExitCode {
    let all: Vec<OsString> = std::env::args_os().collect();
    let name = all.first().and_then(|first| Path::new(first).file_stem()).map_or_else(|| "say".to_string(), |stem| stem.to_string_lossy().into_owned());
    let given = all.get(1..).unwrap_or_default();
    // Words that aren't UTF-8 are read as near as they go; the Mac's own
    // say is handed them exactly as they came.
    let words: Vec<String> = given.iter().map(|word| word.to_string_lossy().into_owned()).collect();
    match args::read(&words) {
        Ok(Asked::Version) => {
            println!("{name} (Flow-Say) {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Asked::Help) => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        Ok(Asked::HandOff(macs)) => handoff::hand_off(&name, &macs, given),
        Ok(Asked::Speak(speech)) => speech::run(&name, speech),
        Ok(Asked::Person(person)) => people::person(&name, &person),
        Ok(Asked::Who) => people::who(&name),
        Ok(Asked::People) => people::list(&name),
        Ok(Asked::Forget(who)) => people::forget(&name, &who),
        Ok(Asked::Setup) => speech::setup(&name),
        Ok(Asked::Ready) => speech::ready(&name),
        Ok(Asked::Hello) => speech::hello(&name),
        Ok(Asked::SpeechDispatcher(switch)) => speechd::switch(&name, switch),
        Ok(Asked::Module) => speechd::module(&name),
        Ok(Asked::Voices) => printed(&voices::listed()),
        Err(wrong) => {
            eprintln!("{name}: {}\n{USAGE}", wrong.0);
            ExitCode::FAILURE
        }
    }
}

/// `text` and a newline on standard output, unless it's empty, written at
/// once, so a reader that stops after the first line (`| head -1`) makes
/// no error.
pub(crate) fn printed(text: &str) -> ExitCode {
    if text.is_empty() {
        return ExitCode::SUCCESS;
    }
    let mut out = std::io::stdout().lock();
    match out.write_all(format!("{text}\n").as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
