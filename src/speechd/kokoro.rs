//! Kokoro, as speech-dispatcher's module speaks it: ONNX Runtime and the
//! model loaded at the first message and kept while the module runs, the
//! voice's rows read when the voice changes, and each language's phonemes
//! loaded the first time they're needed and kept. The voice is chosen for
//! each message ([`chosen`]), and only voices whose files are here are
//! listed or spoken: Japanese's with UniDic, a pack's with its model. The
//! module fetches nothing, since a screen reader mustn't go quiet for a
//! download. A short run's audio is kept once it's made ([`Made`]): a
//! screen reader says the same letters, keys and words over and over, and
//! the model takes a tenth of a second or more for even one. Where
//! flow-say is speech-dispatcher's default for a language, the model is
//! loaded as the module starts, so the first word isn't half a second late.

use std::path::PathBuf;

use super::module::{chosen, Maker, Settings};
use crate::fetch::{self, Kokoro};
use crate::japanese::dictionary;
use crate::model::{self, Model, Runtime, Stopper, Threads};
use crate::packs::{self, Speaks};
use crate::people::People;
use crate::place::Place;
use crate::speech::{self, Phonemizer};
use crate::tokens::{Run, Vocabulary};
use crate::voices::{self, Blend, Language, Voice};

/// ONNX Runtime's threads for the module: eight at most, sleeping between
/// operations, since it runs all session beside other work. On a computer
/// with 32 (2026-12-06), eight made a word's audio as soon as all 32
/// spinning did, and two took half as long again.
fn threads() -> Threads {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    Threads { within: std::num::NonZeroUsize::new(cores.min(8)), spin: false }
}

/// How much is kept after what's heard of a run: 40 ms, the last 10
/// faded out.
const TAIL: usize = model::RATE as usize / 25;

/// `audio` ended soon after what's heard of it ([`model::heard`]), rather
/// than after the quarter of a second of quiet Kokoro leaves after a word,
/// which [`model::trimmed`] keeps: a screen reader's pause is the module's
/// own, after a clause or a sentence, and none after the last.
fn tight(mut audio: Vec<f32>) -> Vec<f32> {
    let end = (model::heard(&audio) + TAIL).min(audio.len());
    audio.truncate(end);
    let fading = (TAIL / 4).min(audio.len());
    let start = audio.len() - fading;
    for (i, sample) in audio[start..].iter_mut().enumerate() {
        *sample *= 1.0 - (i + 1) as f32 / fading as f32;
    }
    audio
}

/// The longest run whose audio is kept: a short line's.
const KEPT_IDS: usize = 80;

/// The most audio kept, in samples: two minutes, 11.5 MB.
const KEPT_SAMPLES: usize = 120 * model::RATE as usize;

/// What a run's audio is kept by: its voice as asked, the speed's bits,
/// and its ids.
type Key = (String, u32, Vec<i64>);

/// Short runs' audio, kept once made, the least lately used let go first.
#[derive(Default)]
struct Made {
    /// Each run's key and its audio, the latest last.
    runs: Vec<(Key, Vec<f32>)>,
    samples: usize,
}

impl Made {
    fn get(&mut self, key: &Key) -> Option<Vec<f32>> {
        let at = self.runs.iter().position(|(kept, _)| kept == key)?;
        let entry = self.runs.remove(at);
        let audio = entry.1.clone();
        self.runs.push(entry);
        Some(audio)
    }

    fn keep(&mut self, key: Key, audio: &[f32]) {
        if key.2.len() > KEPT_IDS {
            return;
        }
        self.samples += audio.len();
        self.runs.push((key, audio.to_vec()));
        while self.samples > KEPT_SAMPLES && !self.runs.is_empty() {
            self.samples -= self.runs.remove(0).1.len();
        }
    }
}

/// Kokoro, loaded as it's needed.
pub struct Kokoros {
    place: Place,
    stopper: Stopper,
    runtime: Option<Runtime>,
    /// The model loaded, by its file.
    model: Option<(PathBuf, Model)>,
    /// The voice's rows, by the voice or blend asked.
    voice: Option<(String, Voice)>,
    /// Each language's phonemes loaded so far.
    phonemizers: Vec<(String, Phonemizer)>,
    /// The phonemes, vocabulary and language of the voice last made ready.
    speaking: Option<(usize, Vocabulary, Language)>,
    made: Made,
}

impl Kokoros {
    /// Kokoro's files from `place`, its runs ended by `stopper`.
    pub fn new(place: Place, stopper: Stopper) -> Self {
        Self { place, stopper, runtime: None, model: None, voice: None, phonemizers: Vec::new(), speaking: None, made: Made::default() }
    }

    /// `voice` (one of Kokoro's or a blend) as it's spoken, where its
    /// files are here.
    fn here(&self, voice: &str) -> Option<String> {
        let blend = Blend::read(voice).ok()?;
        let here = match blend.pack {
            Some(pack) => pack.kokoro().still_to_fetch() == 0,
            None => blend.language() != Language::Japanese || dictionary::is_here(&self.place),
        };
        let spoken = if blend.parts.len() == 1 { blend.parts[0].0.to_string() } else { voice.trim().to_string() };
        here.then_some(spoken)
    }

    /// Loads what `asked` is spoken with: the model, its rows and its
    /// language's phonemes.
    fn ready_for(&mut self, asked: &str) -> Result<(), String> {
        let blend = Blend::read(asked)?;
        let kokoro = speech::kokoro(&self.place, &blend);
        let path = kokoro.folder.join(kokoro.model.name);
        if self.model.as_ref().map(|(loaded, _)| loaded) != Some(&path) {
            // The one before goes first, so two are never in memory.
            self.model = None;
            self.voice = None;
            let runtime = match &self.runtime {
                Some(runtime) => runtime.clone(),
                None => self.runtime.insert(Runtime::load(&self.place.library()).map_err(|failed| failed.0)?).clone(),
            };
            let model = Model::open(&runtime, &path, threads()).map_err(|failed| failed.0)?;
            model.stopped_by(&self.stopper);
            self.model = Some((path, model));
        }
        if self.voice.as_ref().map(|(voice, _)| voice.as_str()) != Some(asked) {
            let rows = voices::read(&kokoro.folder.join(kokoro.voices.name), &blend).map_err(|why| format!("{}: {why}", kokoro.voices.name))?;
            self.voice = Some((asked.to_string(), rows));
        }
        let key = match (blend.pack, blend.speaks()) {
            (Some(pack), Some(speaks)) => format!("{} {speaks:?}", pack.name),
            _ => format!("{:?}", blend.language()),
        };
        let at = match self.phonemizers.iter().position(|(loaded, _)| *loaded == key) {
            Some(at) => at,
            None => {
                self.phonemizers.push((key, Phonemizer::load(&self.place, &blend)?));
                self.phonemizers.len() - 1
            }
        };
        self.speaking = Some((at, kokoro.vocabulary, blend.language()));
        Ok(())
    }
}

/// The language `voice` speaks, as far as it's one of Kokoro's.
fn language(voice: &str) -> Option<Language> {
    let blend = Blend::read(voice).ok()?;
    match blend.speaks() {
        Some(Speaks::MandarinV11) => Some(Language::Mandarin),
        Some(Speaks::Espeak("en-gb")) => Some(Language::BritishEnglish),
        Some(Speaks::Espeak(_)) => Some(Language::AmericanEnglish),
        None => Language::of(blend.parts[0].0),
    }
}

impl Maker for Kokoros {
    fn ready(&mut self) -> Result<String, String> {
        match Kokoro::v10(&self.place).still_to_fetch() {
            0 => Ok(format!("flow-say {}: Kokoro's voices", env!("CARGO_PKG_VERSION"))),
            left => Err(format!("Kokoro's model and voices aren't fetched yet ({} MB): flow-say --setup fetches them", fetch::mb(left))),
        }
    }

    fn voices(&self) -> Vec<(String, String)> {
        let v10 = voices::SPOKEN.iter().filter_map(|voice| Some((self.here(voice)?, Language::of(voice)?.locale().replace('_', "-"))));
        let packs = packs::all().iter().flat_map(|pack| &pack.voices).filter(|voice| voices::spoken(&voice.name).is_none()).filter_map(|voice| Some((self.here(&voice.name)?, voice.speaks.locale().replace('_', "-"))));
        v10.chain(packs).collect()
    }

    fn runs(&mut self, text: &str, settings: &Settings) -> Result<Vec<Run>, String> {
        // Read for each message, so a person chosen since is heard; a list
        // that can't be read is nobody.
        let people = People::read(&self.place.people()).unwrap_or_default();
        let theirs = people.now().map(|now| now.voice.as_str()).filter(|voice| !voice.is_empty()).map(|voice| (voice, language(voice)));
        let asked = chosen(settings, theirs, |voice| self.here(voice));
        self.ready_for(&asked)?;
        let (at, vocabulary, language) = self.speaking.expect("made ready");
        speech::runs_of(&self.phonemizers[at].1, vocabulary, language, text, &people)
    }

    fn audio(&mut self, run: &Run, settings: &Settings) -> Result<Vec<f32>, String> {
        let (Some((_, model)), Some((asked, voice))) = (self.model.as_mut(), self.voice.as_ref()) else { return Err("no voice made ready".into()) };
        let key = (asked.clone(), settings.speed().to_bits(), run.ids.clone());
        if let Some(audio) = self.made.get(&key) {
            return Ok(audio);
        }
        let audio = model.speak(&run.ids, voice.style(run.ids.len()), settings.speed()).map_err(|failed| failed.0)?;
        let audio = tight(model::trimmed(&audio).to_vec());
        self.made.keep(key, &audio);
        Ok(audio)
    }

    fn warm(&mut self) {
        let Ok(dirs) = super::setup::Dirs::users() else { return };
        if !super::setup::is_default(&dirs) || self.ready().is_err() {
            return;
        }
        let settings = Settings::default();
        let warmed = self.runs("Ready.", &settings).and_then(|runs| runs.first().map_or(Ok(Vec::new()), |run| self.audio(run, &settings)));
        if let Err(why) = warmed {
            eprintln!("flow-say: {why}");
        }
    }
}

/// A module that can't speak, saying why when it's started.
pub struct Unready(pub String);

impl Maker for Unready {
    fn ready(&mut self) -> Result<String, String> {
        Err(self.0.clone())
    }

    fn voices(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    fn runs(&mut self, _: &str, _: &Settings) -> Result<Vec<Run>, String> {
        Err(self.0.clone())
    }

    fn audio(&mut self, _: &Run, _: &Settings) -> Result<Vec<f32>, String> {
        Err(self.0.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Ending;

    /// A folder laid out as the download and its files are, with the real
    /// espeak-ng, ONNX Runtime, model and voices, named by `FLOW_SAY_MODEL`,
    /// as the engine's tests find it: the tests that use them run only
    /// where it's given.
    fn real() -> Option<Place> {
        let folder = std::path::PathBuf::from(std::env::var_os("FLOW_SAY_MODEL").filter(|folder| !folder.is_empty())?);
        Some(Place { parts: folder.clone(), files: folder })
    }

    #[test]
    fn a_runs_audio_ends_soon_after_whats_heard_of_it_faded_out() {
        // Heard for 2,400 samples, then quiet for a quarter of a second.
        let mut audio = vec![0.5; 2_400];
        audio.extend(vec![0.001; 6_000]);
        let ended = tight(audio);
        assert_eq!(ended.len(), 2_400 + TAIL);
        assert_eq!(ended[2_400 + TAIL - TAIL / 4 - 1], 0.001);
        assert_eq!(*ended.last().unwrap(), 0.0);
        assert!(tight(Vec::new()).is_empty());
    }

    #[test]
    fn short_runs_audio_is_kept_and_the_least_lately_used_let_go_first() {
        let key = |voice: &str, ids: usize| (voice.to_string(), 1f32.to_bits(), vec![1; ids]);
        let mut made = Made::default();
        made.keep(key("af_heart", 3), &[0.5; 10]);
        assert_eq!(made.get(&key("af_heart", 3)), Some(vec![0.5; 10]));
        assert_eq!(made.get(&key("bf_emma", 3)), None, "another voice's");
        made.keep(key("af_heart", KEPT_IDS + 1), &[0.5; 10]);
        assert_eq!(made.get(&key("af_heart", KEPT_IDS + 1)), None, "a long run isn't kept");
        // Filled past what's kept, the first (used again since) stays.
        made.keep(key("af_heart", 4), &vec![0.0; KEPT_SAMPLES / 2]);
        made.get(&key("af_heart", 3));
        made.keep(key("af_heart", 5), &vec![0.0; KEPT_SAMPLES / 2]);
        assert!(made.get(&key("af_heart", 4)).is_none() && made.get(&key("af_heart", 3)).is_some() && made.get(&key("af_heart", 5)).is_some());
        assert!(made.samples <= KEPT_SAMPLES);
    }

    #[test]
    fn the_real_model_speaks_a_message_in_the_voice_chosen_and_is_stopped_mid_run() {
        let Some(place) = real() else { return };
        let stopper = Stopper::default();
        let mut kokoro = Kokoros::new(place, stopper.clone());
        assert!(kokoro.ready().is_ok());
        assert!(kokoro.voices().iter().any(|(voice, language)| voice == "bf_emma" && language == "en-GB"));
        let settings = Settings { voice: Some("bf_emma".into()), ..Settings::default() };
        let runs = kokoro.runs("Hello there. This is flow-say, speaking for speech-dispatcher.", &settings).unwrap();
        assert_eq!(runs.len(), 2, "the first sentence alone");
        assert_eq!(kokoro.voice.as_ref().unwrap().0, "bf_emma");
        let audio = kokoro.audio(&runs[0], &settings).unwrap();
        assert!(audio.len() > model::RATE as usize / 4, "{} samples", audio.len());
        // Ended from another thread while it runs, then let go again.
        let long = Run { ids: runs.iter().flat_map(|run| run.ids.iter().copied()).cycle().take(500).collect(), ends: Ending::Sentence };
        let stopping = {
            let stopper = stopper.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(20));
                stopper.stop();
            })
        };
        assert!(kokoro.audio(&long, &settings).is_err(), "ended");
        stopping.join().unwrap();
        stopper.go();
        assert!(!kokoro.audio(&runs[1], &settings).unwrap().is_empty());
    }
}
