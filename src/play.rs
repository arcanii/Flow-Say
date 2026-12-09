//! Speaking aloud, through flow-sdk's own sound (its `audio`): CoreAudio on
//! the Mac and WASAPI on Windows through cpal, and ALSA's library, loaded
//! as it runs, on Linux. Each run's samples, its pause after it, go to a
//! thread of the player's own as they're made, which plays each as a
//! `Clip` at Kokoro's 24 kHz once the one before it has played, so the next
//! run is made while one plays. The SDK's `Audio` at v0.1.3 plays clips
//! side by side and can't say when one has finished, so the player keeps
//! the time itself (`Turns`): a clip goes once the one before it has had
//! its length, and one made late goes at once, leaving a gap rather than
//! two runs over each other. The output is opened with silence as soon as
//! the player starts, while the model loads: a clip sent before the output
//! is open would start late, and the next would come over its end. The
//! player waits a [`LATENCY`] after the last clip, for the output's own
//! delay, since the sound stops with the program. The first time, the
//! player waits for a greeting to have played before its question is
//! asked ([`Player::wait`]), and opens the output again once it's
//! answered ([`Player::open`]). A silence asked for (`[[slnc]]`) is
//! played as clips of silence a second long at most, made in their turn
//! ([`Player::rest`]), so the output stays open through it and a long one
//! is never held whole. One `say` speaks at a time (`speaking.lock`,
//! [`crate::place::hold`]).

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use flow_sdk::audio::{Audio, Clip};

use crate::model::RATE;

/// How long the player waits after the last clip has had its length,
/// before the program ends and its sound with it: the output's own delay,
/// which for Bluetooth headphones is a fifth of a second or so.
pub const LATENCY: Duration = Duration::from_millis(300);

/// The silence the output is opened with, in seconds. The SDK closes it
/// after three seconds of quiet, so this keeps it open while the model
/// loads and the first run is made.
const OPENING: usize = 5;

/// The most samples a clip of a silence asked for holds: a second's.
const REST: usize = RATE as usize;

/// Speech playing, a run at a time, on a thread of its own.
pub struct Player {
    asks: Option<Sender<Ask>>,
    thread: Option<JoinHandle<()>>,
}

/// What the player's thread is asked.
enum Ask {
    /// The output opened, with silence.
    Open,
    /// A run's samples, played in its turn.
    Run(Vec<f32>),
    /// So many samples of silence, played in their turn.
    Rest(usize),
    /// Told once everything sent before has played.
    Played(Sender<()>),
}

impl Player {
    /// Opens the output, with silence, ready for the runs to play.
    pub fn start() -> Result<Self, String> {
        let (asks, asked) = mpsc::channel::<Ask>();
        let thread = std::thread::Builder::new().name("say-player".into()).spawn(move || play(asked)).map_err(|error| format!("can't start playing: {error}"))?;
        let player = Self { asks: Some(asks), thread: Some(thread) };
        player.open();
        Ok(player)
    }

    /// Opens the output again, with silence, where it may have closed
    /// after a wait (the SDK closes it after three seconds of quiet), so
    /// it's open when the next run is made.
    pub fn open(&self) {
        self.ask(Ask::Open);
    }

    /// Plays `samples`, at Kokoro's rate, once those before them have
    /// played.
    pub fn play(&self, samples: Vec<f32>) {
        self.ask(Ask::Run(samples));
    }

    /// Plays `samples` of silence once those before them have played, so
    /// what's played after waits as long.
    pub fn rest(&self, samples: usize) {
        self.ask(Ask::Rest(samples));
    }

    /// Returns once everything sent so far has played.
    pub fn wait(&self) {
        let (played, told) = mpsc::channel();
        self.ask(Ask::Played(played));
        told.recv().ok();
    }

    fn ask(&self, ask: Ask) {
        if let Some(asks) = &self.asks {
            let _ = asks.send(ask);
        }
    }

    /// Returns once everything has played.
    pub fn finish(mut self) {
        self.asks = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The player's thread: each run sent in its turn, and a [`LATENCY`]
/// waited after the last has had its length, before telling it's played
/// and before ending.
fn play(asked: Receiver<Ask>) {
    let mut audio = Audio::new();
    let mut turns = Turns::default();
    for ask in asked {
        match ask {
            Ask::Open => audio.play_clip(Clip::new(vec![0.0; RATE as usize * OPENING], RATE as f32)),
            Ask::Run(samples) => in_turn(&mut audio, &mut turns, samples),
            Ask::Rest(mut left) => {
                while left > 0 {
                    let now = left.min(REST);
                    in_turn(&mut audio, &mut turns, vec![0.0; now]);
                    left -= now;
                }
            }
            Ask::Played(told) => {
                if let Some(free) = turns.free.take() {
                    sleep_until(free + LATENCY);
                }
                told.send(()).ok();
            }
        }
    }
    if let Some(free) = turns.free {
        sleep_until(free + LATENCY);
    }
}

/// `samples` played once those before them have had their length.
fn in_turn(audio: &mut Audio, turns: &mut Turns, samples: Vec<f32>) {
    let clip = Clip::new(samples, RATE as f32);
    let length = Duration::from_secs_f32(clip.length());
    sleep_until(turns.next(Instant::now()));
    audio.play_clip(clip);
    turns.went(Instant::now(), length);
}

/// When each clip goes: once the one before it has had its length.
#[derive(Debug, Default)]
struct Turns {
    /// When the clips sent so far will have played.
    free: Option<Instant>,
}

impl Turns {
    /// When a clip ready at `now` may go.
    fn next(&self, now: Instant) -> Instant {
        self.free.map_or(now, |free| free.max(now))
    }

    /// A clip `length` long went at `sent`. Its time is kept from when it
    /// went, not when it was to go, so a thread woken late makes a gap
    /// after it, never an overlap.
    fn went(&mut self, sent: Instant, length: Duration) {
        self.free = Some(sent + length);
    }
}

fn sleep_until(at: Instant) {
    std::thread::sleep(at.saturating_duration_since(Instant::now()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clip_waits_for_the_one_before_it_and_one_made_late_goes_at_once() {
        let start = Instant::now();
        let mut turns = Turns::default();
        assert_eq!(turns.next(start), start);
        turns.went(start, Duration::from_secs(2));
        assert_eq!(turns.next(start + Duration::from_millis(500)), start + Duration::from_secs(2));
        let late = start + Duration::from_secs(3);
        assert_eq!(turns.next(late), late);
    }

    /// Silence, played wherever the system has an output, and none needed.
    #[test]
    fn the_player_returns_once_its_runs_have_played() {
        let start = Instant::now();
        let player = Player::start().unwrap();
        player.play(vec![0.0; RATE as usize / 10]);
        player.wait();
        let waited = start.elapsed();
        assert!(waited >= Duration::from_millis(100) + LATENCY, "{waited:?}");
        player.open();
        player.play(vec![0.0; RATE as usize / 5]);
        player.finish();
        let took = start.elapsed();
        assert!(took >= waited + Duration::from_millis(200) + LATENCY, "{took:?}");
        assert!(took < Duration::from_secs(3), "{took:?}");
    }

    #[test]
    fn a_silence_asked_for_is_waited_as_long_as_its_played() {
        let start = Instant::now();
        let player = Player::start().unwrap();
        player.rest(RATE as usize * 3 / 2);
        player.play(vec![0.0; RATE as usize / 10]);
        player.finish();
        let took = start.elapsed();
        assert!(took >= Duration::from_millis(1600) + LATENCY, "{took:?}");
        assert!(took < Duration::from_secs(3), "{took:?}");
    }
}
