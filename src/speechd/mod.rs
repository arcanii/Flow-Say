//! flow-say as a voice for speech-dispatcher, which Orca and other apps on
//! Linux speak through (the design's "Orca's voice"): an output module,
//! run by speech-dispatcher as `flow-say --speech-dispatcher-module
//! <config>`, that keeps Kokoro loaded and speaks each message as it comes
//! ([`module`], its protocol in [`protocol`], its SSML in [`ssml`], Kokoro
//! in [`kokoro`]), and `flow-say --speech-dispatcher on` and `off`, which
//! set it up in the user's home and take it away again ([`setup`]).

pub mod kokoro;
pub mod module;
pub mod protocol;
pub mod setup;
pub mod ssml;

use std::io;
use std::process::ExitCode;

use crate::model::Stopper;
use crate::place;

pub use setup::{switch, Switch};

/// `--speech-dispatcher-module`: the conversation with speech-dispatcher
/// on standard input and output, as program `name`, until it says `QUIT`
/// or goes. Its configuration file is speech-dispatcher's to give, and
/// flow-say has none to read.
pub fn module(name: &str) -> ExitCode {
    if !cfg!(target_os = "linux") {
        eprintln!("{name}: speech-dispatcher is Linux's: there's none here to speak through");
        return ExitCode::FAILURE;
    }
    let stopper = Stopper::default();
    let input = io::stdin().lock();
    let out = io::BufWriter::new(io::stdout());
    let talked = match place::find() {
        Ok(place) => module::converse(input, out, kokoro::Kokoros::new(place, stopper.clone()), stopper),
        Err(why) => module::converse(input, out, kokoro::Unready(why), stopper),
    };
    match talked {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{name}: {error}");
            ExitCode::FAILURE
        }
    }
}
