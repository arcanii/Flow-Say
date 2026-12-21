//! Flow-Say's engine: text spoken in Kokoro's voices, from the text to its
//! audio, as Flow-Say's `say` speaks it and as Project Vast's voice helper
//! does. The text is cut into pieces ([`text`]), given phonemes by
//! espeak-ng run as a program of its own ([`phonemes`]) or for Japanese and
//! Mandarin by Flow-Say's own ([`japanese`], read from UniDic, and
//! [`mandarin`], from jieba's and pypinyin's dictionaries), put in runs of
//! Kokoro's tokens ([`tokens`]) and spoken by the model through ONNX
//! Runtime ([`model`]) in Kokoro's voices, the packs' or blends of them
//! ([`voices`], [`packs`], read through [`zip`]), and written as a WAV
//! ([`wav`]). Kokoro's files and UniDic are fetched and checked the first
//! time they're needed ([`fetch`], [`first`]), and found where flowapp put
//! them ([`place`]).
//!
//! What's `say`'s own (its flags, the Mac's `say`, the people it talks to,
//! playing aloud and speech-dispatcher) stays in the `flow-say` crate.

pub mod fetch;
pub mod first;
pub mod japanese;
pub mod mandarin;
pub mod model;
pub mod packs;
pub mod phonemes;
pub mod place;
pub mod text;
pub mod tokens;
pub mod voices;
pub mod wav;
pub mod zip;

/// Flow-Say's version, which this engine is released at: `say` and the
/// engine are one workspace at one version, with a patch release's number
/// after it where there is one (0.1.5.1, build.rs). A program carrying the
/// engine can say which Flow-Say's voices it speaks.
pub const VERSION: &str = env!("FLOW_SAY_VERSION");
