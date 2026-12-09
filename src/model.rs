//! Kokoro's model, run through ONNX Runtime on the CPU with its own
//! threads. The library is loaded from the download's `lib/` by its full
//! path (`ort`'s `load-dynamic`), never by its name, since Windows 11 has
//! an older `onnxruntime.dll` of its own in System32. Each run's inputs are
//! named by what the model says it takes, as kokoro-onnx reads them:
//! `input_ids` (`tokens` in older exports), `[[0, …ids, 0]]` as int64; the
//! voice's `style` for that many ids, float32 1 × 256; and `speed`, float32,
//! or int32 where the export says so. Out comes the audio, float32 at
//! 24,000 samples a second, which is trimmed of the silence the model puts
//! at its ends, so the pause between runs is the program's own. `say` takes
//! ONNX Runtime's own threads; a program that speaks beside other work, as
//! a game's radio does, can take fewer, and have them sleep between
//! operations rather than spin (`Threads`). ONNX Runtime is loaded once a
//! process ([`Runtime`]), and a model's run can be ended from another
//! thread ([`Stopper`]), as speech-dispatcher's module ends one when it's
//! told to stop.

use std::fmt;
use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::{Arc, Mutex};

use ort::environment::Environment;
use ort::session::builder::GraphOptimizationLevel;
use ort::session::{RunOptions, Session};
use ort::value::{Tensor, TensorElementType};

use crate::text::Ending;

/// Samples a second, Kokoro's own.
pub const RATE: u32 = 24_000;

/// Kokoro's `speed` 1.0, taken as words a minute: about the Mac's own pace,
/// to be checked by ear.
pub const WORDS_A_MINUTE: f32 = 175.0;

/// Why the model can't be loaded or run.
#[derive(Debug, Clone, PartialEq)]
pub struct Failed(pub String);

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn failed(error: impl fmt::Display) -> Failed {
    Failed(error.to_string())
}

/// How ONNX Runtime's threads run the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Threads {
    /// The threads an operation is split across: `None` for ONNX Runtime's
    /// own choice, one a physical core.
    pub within: Option<NonZeroUsize>,
    /// Whether a thread with nothing to do spins a while before it sleeps.
    /// The next operation starts a little sooner, but every thread keeps a
    /// core busy between operations, which work beside it pays for.
    pub spin: bool,
}

impl Threads {
    /// ONNX Runtime's own: a thread a core, spinning. `say` takes these,
    /// since nothing else waits on the computer while it speaks.
    pub const ITS_OWN: Self = Self { within: None, spin: true };
}

/// ONNX Runtime, loaded from the download's library: once a process,
/// since `ort` keeps the one environment ONNX Runtime allows, and refuses
/// another even after the first has gone. Each model opened is a session
/// in it.
#[derive(Clone)]
pub struct Runtime(Environment);

impl Runtime {
    /// Loads ONNX Runtime from `library`.
    pub fn load(library: &Path) -> Result<Self, Failed> {
        #[cfg(windows)]
        look_beside(library);
        let environment = ort::init_from(library)
            .map_err(|error| Failed(format!("{}: {error}", library.display())))?
            .with_name("flow-say")
            .with_telemetry(false)
            .build()
            .map_err(failed)?;
        Ok(Self(environment))
    }
}

/// Ends a model's run from another thread: the run in flight, and any
/// begun after, until it's let go again ([`Stopper::go`]). It ends the run
/// of whichever model was last given it ([`Model::stopped_by`]). Clones
/// are the same stopper.
#[derive(Clone, Default)]
pub struct Stopper(Arc<Mutex<Option<Arc<RunOptions>>>>);

impl Stopper {
    /// The run in flight ended, the model's [`Model::speak`] failing.
    pub fn stop(&self) {
        if let Some(options) = self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).as_ref() {
            options.terminate().ok();
        }
    }

    /// Runs let go again, after a [`Stopper::stop`].
    pub fn go(&self) {
        if let Some(options) = self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).as_ref() {
            options.unterminate().ok();
        }
    }
}

/// Kokoro, loaded.
pub struct Model {
    session: Session,
    /// The name of the ids' input: `input_ids`, or `tokens` in older exports.
    ids: String,
    /// Whether the export takes its speed as int32 rather than float32.
    whole_speed: bool,
    /// What each run is given, so a [`Stopper`] can end it.
    options: Arc<RunOptions>,
    _environment: Environment,
}

impl Model {
    /// Loads ONNX Runtime from `library`, then the model from `model`, on
    /// ONNX Runtime's own threads. Once a process ([`Runtime`]).
    pub fn load(library: &Path, model: &Path) -> Result<Self, Failed> {
        Self::load_with(library, model, Threads::ITS_OWN)
    }

    /// [`Model::load`], its operations run on `threads`.
    pub fn load_with(library: &Path, model: &Path, threads: Threads) -> Result<Self, Failed> {
        Self::open(&Runtime::load(library)?, model, threads)
    }

    /// The model from `model`, in ONNX Runtime loaded already, its
    /// operations run on `threads`.
    pub fn open(runtime: &Runtime, model: &Path, threads: Threads) -> Result<Self, Failed> {
        let environment = runtime.0.clone();
        let mut builder = Session::builder(&environment).map_err(failed)?.with_optimization_level(GraphOptimizationLevel::Level3).map_err(failed)?;
        if let Some(within) = threads.within {
            builder = builder.with_intra_threads(within.get()).map_err(failed)?;
        }
        let session = builder
            .with_intra_op_spinning(threads.spin)
            .map_err(failed)?
            .commit_from_file(model)
            .map_err(|error| Failed(format!("{}: {error}", model.display())))?;
        let takes = |name: &str| session.inputs().iter().find(|input| input.name() == name).and_then(|input| input.dtype().tensor_type());
        let ids = ["input_ids", "tokens"].into_iter().find(|name| takes(name).is_some()).ok_or_else(|| Failed(format!("{} takes neither input_ids nor tokens", model.display())))?.to_string();
        if takes("style").is_none() {
            return Err(Failed(format!("{} takes no style", model.display())));
        }
        let whole_speed = matches!(takes("speed"), Some(TensorElementType::Int32 | TensorElementType::Int64));
        let options = Arc::new(RunOptions::new().map_err(failed)?);
        Ok(Self { session, ids, whole_speed, options, _environment: environment })
    }

    /// Has `stopper` end this model's runs, rather than another's.
    pub fn stopped_by(&self, stopper: &Stopper) {
        *stopper.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Arc::clone(&self.options));
    }

    /// The audio for one run of `ids` (at most [`crate::tokens::MOST`]) in
    /// `style`, at `speed`.
    pub fn speak(&mut self, ids: &[i64], style: &[f32], speed: f32) -> Result<Vec<f32>, Failed> {
        let mut padded = Vec::with_capacity(ids.len() + 2);
        padded.push(0);
        padded.extend_from_slice(ids);
        padded.push(0);
        let tokens = Tensor::from_array(([1usize, padded.len()], padded)).map_err(failed)?;
        let style = Tensor::from_array(([1usize, style.len()], style.to_vec())).map_err(failed)?;
        let options = Arc::clone(&self.options);
        let outputs = if self.whole_speed {
            let speed = Tensor::from_array(([1usize], vec![speed.round().max(1.0) as i32])).map_err(failed)?;
            self.session.run_with_options(ort::inputs![self.ids.as_str() => tokens, "style" => style, "speed" => speed], &options).map_err(failed)?
        } else {
            let speed = Tensor::from_array(([1usize], vec![speed])).map_err(failed)?;
            self.session.run_with_options(ort::inputs![self.ids.as_str() => tokens, "style" => style, "speed" => speed], &options).map_err(failed)?
        };
        let (_, audio) = outputs[0].try_extract_tensor::<f32>().map_err(failed)?;
        Ok(audio.to_vec())
    }
}

/// Has Windows look in `library`'s folder for the libraries it needs:
/// Microsoft's `onnxruntime.dll` needs the Visual C++ runtime (`msvcp140`,
/// `msvcp140_1`, `vcruntime140`, `vcruntime140_1`), which the download
/// carries beside it, since a PC without Microsoft's redistributable has
/// none. `ort` loads the library by its full path with no flags, so
/// Windows would look for its imports from the program's folder
/// (`apps\bin\`, where flowapp copies the programs alone), then System32's.
/// The folder named here is looked in right after the program's and
/// before System32, so the runtime ONNX Runtime was built against is the
/// one it gets. The programs link their own C runtime statically
/// (`.cargo/config.toml`), so none is loaded before it.
#[cfg(windows)]
fn look_beside(library: &Path) {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn SetDllDirectoryW(path: *const u16) -> i32;
    }
    let Some(folder) = library.parent() else { return };
    let wide: Vec<u16> = folder.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: the path is a NUL-ended UTF-16 string that outlives the call,
    // which copies it.
    unsafe {
        SetDllDirectoryW(wide.as_ptr());
    }
}

/// The fastest `speed` it's given: twice Kokoro's own, 350 words a minute.
pub const FASTEST: f32 = 2.0;

/// Kokoro's `speed` for `-r`'s words a minute, within the 0.5 to 2 it
/// takes (88 to 350 words a minute).
pub fn speed(words_a_minute: Option<f32>) -> f32 {
    words_a_minute.map_or(1.0, |rate| (rate / WORDS_A_MINUTE).clamp(0.5, FASTEST))
}

/// The samples in a frame, when silence is looked for: 1024, about 43 ms.
const FRAME: usize = 1024;

/// `audio` without the silence at its ends: frames quieter than a
/// thousandth of the loudest (60 dB down) are left off, keeping a frame
/// either side of what's heard so no sound's start or end is cut.
pub fn trimmed(audio: &[f32]) -> &[f32] {
    let loudness: Vec<f32> = audio.chunks(FRAME).map(|frame| (frame.iter().map(|sample| sample * sample).sum::<f32>() / frame.len() as f32).sqrt()).collect();
    let loudest = loudness.iter().copied().fold(0.0, f32::max);
    if loudest <= 0.0 {
        return &[];
    }
    let heard = |frame: &&f32| **frame > loudest / 1000.0;
    let first = loudness.iter().position(|frame| heard(&frame)).unwrap_or(0);
    let last = loudness.iter().rposition(|frame| heard(&frame)).unwrap_or(0);
    let start = first.saturating_sub(1) * FRAME;
    let end = ((last + 2) * FRAME).min(audio.len());
    &audio[start..end]
}

/// The samples in a frame, when the end of what's heard is looked for:
/// 240, ten milliseconds.
const TEN_MS: usize = RATE as usize / 100;

/// Where what's heard of `audio` ends: the end of its last ten
/// milliseconds louder than a hundredth of its loudest (40 dB down). After
/// it is only the quiet Kokoro leaves after a word, a quarter of a second
/// or so, which [`trimmed`] keeps. 0 for silence.
pub fn heard(audio: &[f32]) -> usize {
    let loudness: Vec<f32> = audio.chunks(TEN_MS).map(|frame| (frame.iter().map(|sample| sample * sample).sum::<f32>() / frame.len() as f32).sqrt()).collect();
    let loudest = loudness.iter().copied().fold(0.0, f32::max);
    if loudest <= 0.0 {
        return 0;
    }
    loudness.iter().rposition(|frame| *frame > loudest / 100.0).map_or(0, |last| ((last + 1) * TEN_MS).min(audio.len()))
}

/// The silence after a run, in samples, by how the text was cut there: a
/// quarter of a second after a sentence, a tenth after a clause, and none
/// inside one.
pub fn pause(ends: Ending) -> usize {
    match ends {
        Ending::Sentence => RATE as usize / 4,
        Ending::Clause => RATE as usize / 10,
        Ending::Word => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rate_is_words_a_minute_within_kokoros_speeds() {
        assert_eq!(speed(None), 1.0);
        assert_eq!(speed(Some(175.0)), 1.0);
        assert_eq!(speed(Some(262.5)), 1.5);
        assert_eq!(speed(Some(40.0)), 0.5);
        assert_eq!(speed(Some(900.0)), 2.0);
    }

    #[test]
    fn silence_at_the_ends_is_trimmed_and_a_frame_kept_either_side() {
        let mut audio = vec![0.0; FRAME * 10];
        audio.extend((0..FRAME * 4).map(|i| if i % 2 == 0 { 0.5 } else { -0.5 }));
        audio.extend(vec![0.0001; FRAME * 10]);
        let kept = trimmed(&audio);
        assert_eq!(kept.len(), FRAME * 6);
        assert_eq!(kept.as_ptr(), audio[FRAME * 9..].as_ptr());
        assert!(trimmed(&[0.0; 5000]).is_empty());
        assert_eq!(trimmed(&[0.3; 10]).len(), 10);
    }

    #[test]
    fn whats_heard_ends_where_the_sound_falls_forty_db_below_its_loudest() {
        let mut audio = vec![0.0; TEN_MS * 3];
        audio.extend((0..TEN_MS * 5).map(|i| if i % 2 == 0 { 0.5 } else { -0.5 }));
        audio.extend(vec![0.004; TEN_MS * 20]);
        assert_eq!(heard(&audio), TEN_MS * 8);
        assert_eq!(heard(&[0.0; 1000]), 0);
        assert_eq!(heard(&[0.3; 100]), 100);
    }

    #[test]
    fn a_sentence_pauses_longer_than_a_clause() {
        assert_eq!(pause(Ending::Sentence), 6000);
        assert_eq!(pause(Ending::Clause), 2400);
        assert_eq!(pause(Ending::Word), 0);
    }

    #[test]
    fn say_takes_onnx_runtimes_own_threads() {
        assert_eq!(Threads::ITS_OWN, Threads { within: None, spin: true });
    }

    /// With `FLOW_SAY_MODEL` naming a folder laid out as the download is,
    /// with Kokoro's files in its `kokoro/`. The only test that loads the
    /// model, since a process may load it once ([`Model::load`]); `load` is
    /// `load_with` on [`Threads::ITS_OWN`], so the fewer threads are what's
    /// tried.
    #[test]
    fn the_real_model_on_two_threads_that_sleep_speaks_a_run() {
        let Some(place) = crate::place::tests::real() else { return };
        let two = Threads { within: NonZeroUsize::new(2), spin: false };
        let mut model = Model::load_with(&place.library(), &place.kokoro().join(crate::fetch::MODEL.name), two).unwrap();
        let voice = crate::voices::read(&place.kokoro().join(crate::fetch::VOICES.name), &crate::voices::Blend::read(crate::voices::DEFAULT).unwrap()).unwrap();
        let ids = crate::tokens::ids("həlˈoʊ wˈɜːld.");
        let audio = model.speak(&ids, voice.style(ids.len()), 1.0).unwrap();
        // About a second of speech, and none of it out of range.
        assert!((RATE as usize / 2..RATE as usize * 3).contains(&audio.len()), "{} samples", audio.len());
        assert!(audio.iter().all(|sample| sample.is_finite() && sample.abs() <= 1.5));
        assert!(audio.iter().any(|sample| sample.abs() > 0.05));
    }
}
