//! The module's side of its conversation with speech-dispatcher, on two
//! threads. The reading thread answers each command at once, so a STOP is
//! answered `703 STOP` the moment it's read; the speaking thread makes
//! each message's runs and sends their audio as soon as each is made,
//! writing each event only while its message is still the one being
//! spoken, under the lock the replies are written under, so nothing of a
//! stopped message comes after its STOP. The model's run in flight is
//! ended through its [`Stopper`]. What makes the sound is a [`Maker`]:
//! Kokoro ([`super::kokoro`]), or a stand-in in the tests.

use std::io::{self, BufRead, Write};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;

use super::protocol::{self, Event};
use super::ssml::{self, Part};
use crate::model::{self, Stopper, RATE};
use crate::tokens::Run;
use crate::voices::Language;

/// What makes the sound: Kokoro, or a stand-in.
pub trait Maker: Send + 'static {
    /// Whether it can speak: the line `INIT` answers with, or why not.
    fn ready(&mut self) -> Result<String, String>;
    /// The voices it lists, each with its language as speech-dispatcher
    /// writes them (`en-US`).
    fn voices(&self) -> Vec<(String, String)>;
    /// `text`'s runs, said as `settings` ask.
    fn runs(&mut self, text: &str, settings: &Settings) -> Result<Vec<Run>, String>;
    /// A run's audio at [`RATE`], made as the last [`Maker::runs`] asked,
    /// its silent ends trimmed.
    fn audio(&mut self, run: &Run, settings: &Settings) -> Result<Vec<f32>, String>;
    /// Made ready before the first message, where that's worth its memory;
    /// on the speaking thread, so a message that comes meanwhile waits.
    fn warm(&mut self) {}
}

/// The settings a `SET` gives, for the messages after it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Settings {
    /// −100 to 100, 0 Kokoro's own speed.
    pub rate: i32,
    /// −100 to 100, 0 as made.
    pub volume: i32,
    /// The language asked, as speech-dispatcher writes it (`en-us`).
    pub language: Option<String>,
    /// A voice asked by its name (`synthesis_voice`).
    pub voice: Option<String>,
    /// Whether a message is spelled, a letter at a time.
    pub spelling: bool,
}

impl Settings {
    /// `name` set to `value`; one it doesn't follow (`pitch`, `voice`'s
    /// type and the rest) is left. `NULL` is none.
    fn set(&mut self, name: &str, value: &str) {
        let given = Some(value).filter(|value| !value.is_empty() && !value.eq_ignore_ascii_case("null"));
        let number = || value.parse::<i32>().ok().map(|number| number.clamp(-100, 100));
        match name {
            "rate" => self.rate = number().unwrap_or(self.rate),
            "volume" => self.volume = number().unwrap_or(self.volume),
            "language" => self.language = given.map(str::to_string),
            "synthesis_voice" => self.voice = given.map(str::to_string),
            "spelling_mode" => self.spelling = value.eq_ignore_ascii_case("on"),
            _ => {}
        }
    }

    /// Kokoro's speed for the rate: 2 to the rate over 100, so 0.5 to 2,
    /// as `say -r` takes 88 to 350 words a minute, and 1 at 0.
    pub fn speed(&self) -> f32 {
        2f32.powf(self.rate as f32 / 100.0).clamp(0.5, model::FASTEST)
    }

    /// What the samples are scaled by for the volume: none at −100, 1 at
    /// 0, 2 at 100.
    pub fn gain(&self) -> f32 {
        (1.0 + self.volume as f32 / 100.0).clamp(0.0, 2.0)
    }
}

/// The language `code` (as speech-dispatcher or Orca writes it: `en-us`,
/// `pt_BR`, `zh`) names, where it's one of Kokoro's.
pub fn language_of(code: &str) -> Option<Language> {
    let code = code.trim().to_ascii_lowercase().replace('_', "-");
    let mut tags = code.split('-');
    Some(match tags.next()? {
        "en" if matches!(tags.next(), Some("gb" | "uk")) => Language::BritishEnglish,
        "en" => Language::AmericanEnglish,
        "es" => Language::Spanish,
        "fr" => Language::French,
        "hi" => Language::Hindi,
        "it" => Language::Italian,
        "pt" => Language::BrazilianPortuguese,
        "ja" => Language::Japanese,
        "zh" | "cmn" => Language::Mandarin,
        _ => return None,
    })
}

/// The best graded of Kokoro's voices in `language`.
pub fn default_for(language: Language) -> &'static str {
    match language {
        Language::AmericanEnglish => crate::voices::DEFAULT,
        Language::BritishEnglish => "bf_emma",
        Language::Spanish => "ef_dora",
        Language::French => "ff_siwis",
        Language::Hindi => "hf_alpha",
        Language::Italian => "if_sara",
        Language::Japanese => "jf_alpha",
        Language::BrazilianPortuguese => "pf_dora",
        Language::Mandarin => "zf_xiaobei",
    }
}

/// The voice to speak in: the one asked by its name where it's one of the
/// voices here; else the person now's own (`theirs`, with its language)
/// where it speaks the language asked or none is; else that language's
/// best graded; else the person now's, or `af_heart`. speech-dispatcher's
/// voice types (`male1`) aren't followed: it sends `male1` whatever the
/// user chose.
pub fn chosen(settings: &Settings, theirs: Option<(&str, Option<Language>)>, here: impl Fn(&str) -> Option<String>) -> String {
    if let Some(named) = settings.voice.as_deref().and_then(&here) {
        return named;
    }
    let asked = settings.language.as_deref().map(language_of);
    let theirs = theirs.and_then(|(voice, language)| Some((here(voice)?, language)));
    match (&theirs, asked) {
        (Some((voice, _)), None) => return voice.clone(),
        (Some((voice, language)), Some(asked)) if *language == asked => return voice.clone(),
        _ => {}
    }
    if let Some(language) = asked.flatten() {
        if let Some(voice) = here(default_for(language)) {
            return voice;
        }
    }
    theirs.map_or_else(|| crate::voices::DEFAULT.to_string(), |(voice, _)| voice)
}

/// A message to speak.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// `SPEAK`'s SSML.
    Speak(String),
    /// `CHAR`'s character.
    Char(String),
    /// `KEY`'s key name (`shift_a`).
    Key(String),
    /// `SOUND_ICON`'s name.
    Icon(String),
}

impl Message {
    /// Its parts, to be said in `settings`.
    fn parts(&self, settings: &Settings) -> Vec<Part> {
        let words = |text: String| vec![Part::Words(ssml::Words { text, marks: Vec::new() })];
        let parts = match self {
            Self::Speak(text) => ssml::read(text),
            // A lone character is said by its name: espeak-ng reads a lone
            // `a` as the letter, not the word.
            Self::Char(c) => words(c.trim().to_string()),
            // Each of a key's names on its own: `shift, a`.
            Self::Key(key) => words(key.split('_').map(|part| part.replace('-', " ")).filter(|part| !part.trim().is_empty()).collect::<Vec<_>>().join(", ")),
            Self::Icon(_) => Vec::new(),
        };
        if !settings.spelling {
            return parts;
        }
        parts
            .into_iter()
            .map(|part| match part {
                Part::Words(words) => Part::Words(ssml::Words { text: ssml::spelled(&words.text), marks: words.marks }),
                silence => silence,
            })
            .collect()
    }
}

/// What both threads share: the output, and which message is being spoken.
struct Shared<W> {
    out: W,
    /// The message being spoken, by its number, or none.
    speaking: Option<u64>,
    /// Whether its `701 BEGIN` has been sent.
    begun: bool,
}

impl<W: Write> Shared<W> {
    fn send(&mut self, event: &Event) -> io::Result<()> {
        protocol::write_event(&mut self.out, event)?;
        self.out.flush()
    }

    fn reply(&mut self, lines: &[&str]) -> io::Result<()> {
        for line in lines {
            self.out.write_all(line.as_bytes())?;
            self.out.write_all(b"\n")?;
        }
        self.out.flush()
    }

    /// The message being spoken ended before its end, by `how` (`703
    /// STOP` or `704 PAUSE`), its BEGIN sent first where it hadn't been.
    fn end_early(&mut self, how: &Event) -> io::Result<bool> {
        if self.speaking.take().is_none() {
            return Ok(false);
        }
        if !std::mem::take(&mut self.begun) {
            self.send(&Event::Begin)?;
        }
        self.send(how)?;
        Ok(true)
    }
}

fn locked<W>(shared: &Mutex<Shared<W>>) -> MutexGuard<'_, Shared<W>> {
    shared.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The conversation: commands read from `input` and answered on `out`,
/// each message spoken by `maker` on a thread of its own, its model's run
/// ended by `stopper` when it's stopped. Returns once `QUIT` is answered
/// or the input ends.
pub fn converse<W: Write + Send + 'static>(mut input: impl BufRead, out: W, mut maker: impl Maker, stopper: Stopper) -> io::Result<()> {
    let ready = maker.ready();
    let voices = maker.voices();
    let shared = Arc::new(Mutex::new(Shared { out, speaking: None, begun: false }));
    let (send, messages) = mpsc::channel::<(u64, Message, Settings)>();
    let speaker = {
        let (shared, stopper) = (Arc::clone(&shared), stopper.clone());
        thread::spawn(move || {
            maker.warm();
            speak_all(&mut maker, &messages, &shared, &stopper);
        })
    };
    let mut settings = Settings::default();
    let mut numbered = 0;
    let finished = loop {
        let Some(command) = protocol::line(&mut input)? else { break Ok(()) };
        let reply = |lines: &[&str]| locked(&shared).reply(lines);
        match command.trim() {
            "INIT" => match &ready {
                Ok(line) => reply(&[&format!("299-{line}"), "299 OK LOADED SUCCESSFULLY"])?,
                Err(why) => reply(&[&format!("399-{why}"), "399 ERR CANT INIT MODULE"])?,
            },
            "AUDIO" => {
                reply(&["207 OK RECEIVING AUDIO SETTINGS"])?;
                let Some(lines) = protocol::block(&mut input)? else { break Ok(()) };
                let method = protocol::settings(&lines).into_iter().find(|(name, _)| name == "audio_output_method").map(|(_, value)| value);
                match method.as_deref() {
                    Some("server") => reply(&["203 OK AUDIO INITIALIZED"])?,
                    _ => reply(&["300-flow-say sends its audio to speech-dispatcher to play (audio_output_method=server)", "300 ERR AUDIO NOT INITIALIZED"])?,
                }
            }
            "LOGLEVEL" => {
                reply(&["207 OK RECEIVING LOGLEVEL SETTINGS"])?;
                if protocol::block(&mut input)?.is_none() {
                    break Ok(());
                }
                reply(&["203 OK LOGLEVEL SET"])?;
            }
            "LIST VOICES" => {
                let lines: Vec<String> = voices.iter().map(|(name, language)| format!("200-{name}\t{language}\tnone")).chain(["200 OK VOICE LIST SENT".to_string()]).collect();
                reply(&lines.iter().map(String::as_str).collect::<Vec<_>>())?;
            }
            "SET" => {
                reply(&["203 OK RECEIVING SETTINGS"])?;
                let Some(lines) = protocol::block(&mut input)? else { break Ok(()) };
                for (name, value) in protocol::settings(&lines) {
                    settings.set(&name, &value);
                }
                reply(&["203 OK SETTINGS RECEIVED"])?;
            }
            kind @ ("SPEAK" | "CHAR" | "KEY" | "SOUND_ICON") => {
                reply(&["202 OK RECEIVING MESSAGE"])?;
                let Some(lines) = protocol::block(&mut input)? else { break Ok(()) };
                let text = lines.join("\n");
                let message = match kind {
                    "SPEAK" => Message::Speak(text),
                    "CHAR" => Message::Char(text),
                    "KEY" => Message::Key(text),
                    _ => Message::Icon(text),
                };
                let mut shared = locked(&shared);
                if shared.speaking.is_some() {
                    shared.reply(&["301 ERROR CANT SPEAK"])?;
                    continue;
                }
                numbered += 1;
                shared.speaking = Some(numbered);
                shared.begun = false;
                shared.reply(&["200 OK SPEAKING"])?;
                send.send((numbered, message, settings.clone())).ok();
            }
            how @ ("STOP" | "PAUSE") => {
                // No reply: the event says it's stopped.
                let event = if how == "STOP" { Event::Stop } else { Event::Pause };
                if locked(&shared).end_early(&event)? {
                    stopper.stop();
                }
            }
            "QUIT" => {
                locked(&shared).speaking = None;
                stopper.stop();
                reply(&["210 OK QUIT"])?;
                break Ok(());
            }
            "DEBUG OFF" => reply(&["200 OK DEBUGGING OFF"])?,
            debug if debug.starts_with("DEBUG") => reply(&["200 OK DEBUGGING ON"])?,
            "" => {}
            _ => reply(&["300 ERR UNKNOWN COMMAND"])?,
        }
    };
    locked(&shared).speaking = None;
    stopper.stop();
    drop(send);
    speaker.join().ok();
    finished
}

/// The longest audio sent in one event: a fifth of a second, so a mark can
/// fall between and the lock is held a moment at a time.
const CHUNK: usize = RATE as usize / 5;

/// Each message spoken as it comes, until there are no more.
fn speak_all<W: Write>(maker: &mut impl Maker, messages: &mpsc::Receiver<(u64, Message, Settings)>, shared: &Mutex<Shared<W>>, stopper: &Stopper) {
    for (number, message, settings) in messages {
        {
            let shared = locked(shared);
            if shared.speaking != Some(number) {
                continue;
            }
            // Under the lock, so a STOP for this message comes after.
            stopper.go();
        }
        let mut speaking = Speaking { shared, number, settings: &settings };
        let spoken = speaking.message(maker, &message);
        let mut shared = locked(shared);
        if shared.speaking != Some(number) {
            continue;
        }
        if let Err(why) = &spoken {
            eprintln!("flow-say: {why}");
        }
        let begun = std::mem::take(&mut shared.begun);
        shared.speaking = None;
        let ended = if begun { Ok(()) } else { shared.send(&Event::Begin) };
        if ended.and_then(|()| shared.send(&Event::End)).is_err() {
            return;
        }
    }
}

/// Why a message ended before its end.
enum Cut {
    /// It was stopped, or the output has gone: nothing more is said.
    Stopped,
    /// It couldn't be made.
    Failed(String),
}

impl From<String> for Cut {
    fn from(why: String) -> Self {
        Self::Failed(why)
    }
}

/// A message being spoken.
struct Speaking<'a, W> {
    shared: &'a Mutex<Shared<W>>,
    number: u64,
    settings: &'a Settings,
}

impl<W: Write> Speaking<'_, W> {
    /// `event` sent where the message is still the one being spoken, its
    /// BEGIN first.
    fn send(&self, event: &Event) -> Result<(), Cut> {
        let mut shared = locked(self.shared);
        if shared.speaking != Some(self.number) {
            return Err(Cut::Stopped);
        }
        if !shared.begun {
            shared.begun = true;
            shared.send(&Event::Begin).map_err(|_| Cut::Stopped)?;
        }
        shared.send(event).map_err(|_| Cut::Stopped)
    }

    fn still(&self) -> Result<(), Cut> {
        if locked(self.shared).speaking == Some(self.number) {
            Ok(())
        } else {
            Err(Cut::Stopped)
        }
    }

    /// `samples` sent, a [`CHUNK`] at a time, at the volume asked.
    fn audio(&self, samples: &[f32]) -> Result<(), Cut> {
        let gain = self.settings.gain();
        for chunk in samples.chunks(CHUNK) {
            let pcm: Vec<i16> = chunk.iter().map(|sample| ((sample * gain).clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16).collect();
            self.send(&Event::Audio(&pcm, RATE))?;
        }
        Ok(())
    }

    /// The message spoken; an error where it couldn't be made.
    fn message(&mut self, maker: &mut impl Maker, message: &Message) -> Result<(), String> {
        match self.spoken(maker, message) {
            Ok(()) | Err(Cut::Stopped) => Ok(()),
            Err(Cut::Failed(why)) => Err(why),
        }
    }

    fn spoken(&mut self, maker: &mut impl Maker, message: &Message) -> Result<(), Cut> {
        if let Message::Icon(name) = message {
            return self.send(&Event::Icon(name.trim()));
        }
        // Every part's runs first: phonemes are quick, and the last run
        // must be known to leave its pause off.
        let mut planned = Vec::new();
        for part in message.parts(self.settings) {
            match part {
                Part::Words(words) => {
                    let runs = if words.text.trim().is_empty() { Vec::new() } else { maker.runs(&words.text, self.settings)? };
                    self.still()?;
                    planned.push(Planned::Words { letters: ssml::letters(&words.text), marks: words.marks, runs });
                }
                Part::Silence(ms) => planned.push(Planned::Silence(ms as usize * RATE as usize / 1000)),
            }
        }
        let last = planned.iter().rposition(|planned| matches!(planned, Planned::Words { runs, .. } if !runs.is_empty()));
        for (i, planned) in planned.iter().enumerate() {
            match planned {
                Planned::Silence(samples) => self.audio(&vec![0.0; *samples])?,
                Planned::Words { letters, marks, runs } => self.words(maker, *letters, marks, runs, Some(i) == last)?,
            }
        }
        Ok(())
    }

    /// A part's runs spoken, each mark sent between the audio before and
    /// after its place, which is taken to be as far through the runs'
    /// phonemes as it is through the words' letters (the model gives no
    /// timings). A pause follows each run but the message's last.
    fn words(&self, maker: &mut impl Maker, letters: usize, marks: &[(usize, String)], runs: &[Run], last: bool) -> Result<(), Cut> {
        let ids: usize = runs.iter().map(|run| run.ids.len()).sum();
        let at = |before: usize| if letters == 0 { 0 } else { (before.min(letters) * ids).div_ceil(letters) };
        let mut marks = marks.iter().map(|(before, name)| (at(*before), name.as_str())).peekable();
        let mut start = 0;
        for (j, run) in runs.iter().enumerate() {
            self.still()?;
            let audio = maker.audio(run, self.settings).map_err(|why| if self.still().is_err() { Cut::Stopped } else { Cut::Failed(why) })?;
            let length = run.ids.len().max(1);
            let mut sent = 0;
            // The marks within this run, each where its share of the run's
            // phonemes falls in its audio.
            while let Some((id, name)) = marks.next_if(|(id, _)| *id < start + run.ids.len()) {
                let sample = ((id.saturating_sub(start)) * audio.len() / length).clamp(sent, audio.len());
                self.audio(&audio[sent..sample])?;
                sent = sample;
                self.send(&Event::Mark(name))?;
            }
            self.audio(&audio[sent..])?;
            start += run.ids.len();
            if !(last && j + 1 == runs.len()) {
                self.audio(&vec![0.0; model::pause(run.ends)])?;
            }
        }
        for (_, name) in marks {
            self.send(&Event::Mark(name))?;
        }
        Ok(())
    }
}

/// A part, made ready to speak.
enum Planned {
    Words { letters: usize, marks: Vec<(usize, String)>, runs: Vec<Run> },
    Silence(usize),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Ending;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    /// A stand-in for Kokoro: a run for each word, an id a letter, and
    /// each id's audio a hundred samples of a half, made after `wait`.
    #[derive(Clone, Default)]
    struct StandIn {
        wait: Duration,
        runs_asked: Arc<Mutex<Vec<(String, Settings)>>>,
        made: Arc<AtomicUsize>,
    }

    impl Maker for StandIn {
        fn ready(&mut self) -> Result<String, String> {
            Ok("a stand-in".into())
        }

        fn voices(&self) -> Vec<(String, String)> {
            vec![("af_heart".into(), "en-US".into()), ("bf_emma".into(), "en-GB".into())]
        }

        fn runs(&mut self, text: &str, settings: &Settings) -> Result<Vec<Run>, String> {
            self.runs_asked.lock().unwrap().push((text.to_string(), settings.clone()));
            Ok(text.split_whitespace().map(|word| Run { ids: vec![1; word.chars().filter(|c| c.is_alphanumeric()).count()], ends: Ending::Word }).filter(|run| !run.ids.is_empty()).collect())
        }

        fn audio(&mut self, run: &Run, _: &Settings) -> Result<Vec<f32>, String> {
            thread::sleep(self.wait);
            self.made.fetch_add(1, Ordering::SeqCst);
            Ok(vec![0.5; run.ids.len() * 100])
        }
    }

    /// An output both the test and the module write to.
    #[derive(Clone, Default)]
    struct Out(Arc<Mutex<Vec<u8>>>);

    impl Write for Out {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Out {
        /// What's been written, each audio event as `AUDIO <samples>`.
        fn lines(&self) -> Vec<String> {
            let bytes = self.0.lock().unwrap().clone();
            let mut lines = Vec::new();
            for line in bytes.split(|&byte| byte == b'\n') {
                if let Some(samples) = line.strip_prefix(b"705-AUDIO\0") {
                    lines.push(format!("AUDIO {}", protocol::unescaped(samples).len()));
                } else if !line.starts_with(b"705-") && line != b"705 AUDIO" && !line.is_empty() {
                    lines.push(String::from_utf8_lossy(line).into_owned());
                }
            }
            lines
        }
    }

    impl Out {
        /// How many messages have ended, by their END, STOP or PAUSE.
        fn ended(&self) -> usize {
            self.lines().iter().filter(|line| matches!(line.as_str(), "702 END" | "703 STOP" | "704 PAUSE")).count()
        }
    }

    /// What the conversation wrote, given all of `input` at once.
    fn talk(input: &str, maker: impl Maker) -> Vec<String> {
        let out = Out::default();
        converse(input.as_bytes(), out.clone(), maker, Stopper::default()).unwrap();
        out.lines()
    }

    /// What the conversation wrote, given `commands` as speech-dispatcher
    /// gives them: a message's, and the next command, once the message
    /// before has ended.
    fn conversed(commands: &[&str], maker: StandIn) -> Vec<String> {
        let (mut writer, reader) = pipe();
        let out = Out::default();
        let talking = {
            let out = out.clone();
            thread::spawn(move || converse(io::BufReader::new(reader), out, maker, Stopper::default()))
        };
        for command in commands {
            let ended = out.ended();
            writer.write_all(command.as_bytes()).unwrap();
            if ["SPEAK", "CHAR", "KEY", "SOUND_ICON"].iter().any(|kind| command.starts_with(kind)) {
                wait_for(|| out.ended() > ended || out.lines().iter().any(|line| line.starts_with("301")));
            }
        }
        drop(writer);
        talking.join().unwrap().unwrap();
        out.lines()
    }

    const OPENING: &str = "INIT\nAUDIO\naudio_output_method=server\n.\nLOGLEVEL\nlog_level=0\n.\n";

    #[test]
    fn its_opening_is_answered_as_speech_dispatcher_expects() {
        let lines = talk(&format!("{OPENING}LIST VOICES\nQUIT\n"), StandIn::default());
        assert_eq!(
            lines,
            [
                "299-a stand-in",
                "299 OK LOADED SUCCESSFULLY",
                "207 OK RECEIVING AUDIO SETTINGS",
                "203 OK AUDIO INITIALIZED",
                "207 OK RECEIVING LOGLEVEL SETTINGS",
                "203 OK LOGLEVEL SET",
                "200-af_heart\ten-US\tnone",
                "200-bf_emma\ten-GB\tnone",
                "200 OK VOICE LIST SENT",
                "210 OK QUIT",
            ]
        );
    }

    #[test]
    fn audio_it_cant_send_to_the_server_is_refused() {
        let lines = talk("AUDIO\naudio_output_method=pulse\n.\nQUIT\n", StandIn::default());
        assert_eq!(lines[1], "300-flow-say sends its audio to speech-dispatcher to play (audio_output_method=server)");
        assert!(lines[2].starts_with("300 "));
    }

    #[test]
    fn a_message_is_begun_its_audio_sent_with_its_marks_and_ended() {
        let message = r#"<speak><mark name="0:3"/>One <mark name="4:7"/>two<mark name="__spd_0"/></speak>"#;
        let lines = conversed(&[&format!("SPEAK\n{message}\n.\n"), "QUIT\n"], StandIn::default());
        assert_eq!(
            lines,
            [
                "202 OK RECEIVING MESSAGE",
                "200 OK SPEAKING",
                "701 BEGIN",
                "700-0:3",
                "700 INDEX MARK",
                "AUDIO 300",
                "700-4:7",
                "700 INDEX MARK",
                "AUDIO 300",
                "700-__spd_0",
                "700 INDEX MARK",
                "702 END",
                "210 OK QUIT",
            ],
            "no pause after the last word"
        );
    }

    #[test]
    fn a_long_run_is_sent_a_fifth_of_a_second_at_a_time_and_a_break_is_silence() {
        let word = "a".repeat(60);
        let lines = conversed(&[&format!("SPEAK\n<speak>{word}<break time=\"100ms\"/>b</speak>\n.\n"), "QUIT\n"], StandIn::default());
        assert_eq!(lines[2..7], ["701 BEGIN", "AUDIO 4800", "AUDIO 1200", "AUDIO 2400", "AUDIO 100"]);
    }

    #[test]
    fn the_settings_go_with_each_message() {
        let maker = StandIn::default();
        let asked = Arc::clone(&maker.runs_asked);
        let lines = conversed(&["SET\nrate=50\nvolume=-20\nlanguage=en-gb\nsynthesis_voice=NULL\nvoice=male1\npitch=30\n.\n", "SPEAK\nhello\n.\n", "QUIT\n"], maker);
        assert_eq!(lines[..2], ["203 OK RECEIVING SETTINGS", "203 OK SETTINGS RECEIVED"]);
        let asked = asked.lock().unwrap();
        assert_eq!(asked[0].1, Settings { rate: 50, volume: -20, language: Some("en-gb".into()), voice: None, spelling: false });
    }

    #[test]
    fn a_stop_is_answered_at_once_and_nothing_of_its_message_comes_after() {
        let maker = StandIn { wait: Duration::from_millis(200), ..StandIn::default() };
        let made = Arc::clone(&maker.made);
        let (mut writer, reader) = pipe();
        let out = Out::default();
        let talking = {
            let out = out.clone();
            thread::spawn(move || converse(io::BufReader::new(reader), out, maker, Stopper::default()))
        };
        writer.write_all(b"SPEAK\none two three four five\n.\n").unwrap();
        // The first word made and sent, the second being made.
        wait_for(|| out.lines().iter().any(|line| line.starts_with("AUDIO")));
        writer.write_all(b"STOP\n").unwrap();
        wait_for(|| out.lines().contains(&"703 STOP".to_string()));
        let stopped_at = out.lines().len();
        // A message after it is spoken whole.
        writer.write_all(b"SPEAK\nsix\n.\n").unwrap();
        wait_for(|| out.lines().iter().filter(|line| *line == "702 END").count() == 1);
        writer.write_all(b"QUIT\n").unwrap();
        drop(writer);
        talking.join().unwrap().unwrap();
        let lines = out.lines();
        assert_eq!(lines[stopped_at - 1], "703 STOP");
        assert_eq!(lines[stopped_at..], ["202 OK RECEIVING MESSAGE", "200 OK SPEAKING", "701 BEGIN", "AUDIO 300", "702 END", "210 OK QUIT"]);
        assert!(made.load(Ordering::SeqCst) < 5, "the rest wasn't made");
    }

    #[test]
    fn a_stop_with_nothing_spoken_is_answered_with_nothing_and_one_before_begin_begins_first() {
        let lines = talk("STOP\nQUIT\n", StandIn::default());
        assert_eq!(lines, ["210 OK QUIT"]);
        // Stopped before anything was made: BEGIN, then STOP, and no END.
        let maker = StandIn { wait: Duration::from_millis(300), ..StandIn::default() };
        let lines = talk("SPEAK\nhello\n.\nPAUSE\nQUIT\n", maker);
        assert_eq!(lines, ["202 OK RECEIVING MESSAGE", "200 OK SPEAKING", "701 BEGIN", "704 PAUSE", "210 OK QUIT"]);
    }

    #[test]
    fn a_message_while_one_is_spoken_is_refused() {
        let maker = StandIn { wait: Duration::from_millis(300), ..StandIn::default() };
        let lines = talk("SPEAK\nhello\n.\nSPEAK\nagain\n.\nQUIT\n", maker);
        assert_eq!(lines[..4], ["202 OK RECEIVING MESSAGE", "200 OK SPEAKING", "202 OK RECEIVING MESSAGE", "301 ERROR CANT SPEAK"]);
    }

    #[test]
    fn a_character_a_key_and_an_icon() {
        let maker = StandIn::default();
        let asked = Arc::clone(&maker.runs_asked);
        let lines = conversed(&["CHAR\na\n.\n", "KEY\nshift_kp-enter\n.\n", "SOUND_ICON\nbell\n.\n", "QUIT\n"], maker);
        let asked: Vec<String> = asked.lock().unwrap().iter().map(|(text, _)| text.clone()).collect();
        assert_eq!(asked, ["a", "shift, kp enter"]);
        let icon = lines.iter().position(|line| line == "700-bell" || line == "706-bell").unwrap();
        assert_eq!(lines[icon - 1..icon + 3], ["701 BEGIN", "706-bell", "706 ICON", "702 END"]);
    }

    #[test]
    fn spelling_says_each_letter_and_an_empty_message_still_begins_and_ends() {
        let maker = StandIn::default();
        let asked = Arc::clone(&maker.runs_asked);
        let lines = conversed(&["SET\nspelling_mode=on\n.\n", "SPEAK\nls -l\n.\n", "SET\nspelling_mode=off\n.\n", "SPEAK\n<speak> </speak>\n.\n", "QUIT\n"], maker);
        assert_eq!(asked.lock().unwrap()[0].0, "l, s, -, l");
        assert_eq!(lines[lines.len() - 3..], ["701 BEGIN", "702 END", "210 OK QUIT"]);
    }

    #[test]
    fn unknown_commands_and_debugging_are_answered() {
        assert_eq!(talk("HELLO\nDEBUG ON /tmp/x\nDEBUG OFF\nQUIT\n", StandIn::default()), ["300 ERR UNKNOWN COMMAND", "200 OK DEBUGGING ON", "200 OK DEBUGGING OFF", "210 OK QUIT"]);
    }

    #[test]
    fn a_failed_init_says_why() {
        struct Missing;
        impl Maker for Missing {
            fn ready(&mut self) -> Result<String, String> {
                Err("Kokoro's files aren't here".into())
            }
            fn voices(&self) -> Vec<(String, String)> {
                Vec::new()
            }
            fn runs(&mut self, _: &str, _: &Settings) -> Result<Vec<Run>, String> {
                Err("no".into())
            }
            fn audio(&mut self, _: &Run, _: &Settings) -> Result<Vec<f32>, String> {
                Err("no".into())
            }
        }
        assert_eq!(talk("INIT\nQUIT\n", Missing), ["399-Kokoro's files aren't here", "399 ERR CANT INIT MODULE", "210 OK QUIT"]);
    }

    #[test]
    fn the_rate_is_kokoros_speed_and_the_volume_scales_the_samples() {
        let at = |rate, volume| Settings { rate, volume, ..Settings::default() };
        assert_eq!((at(0, 0).speed(), at(100, 0).speed(), at(-100, 0).speed()), (1.0, 2.0, 0.5));
        assert!((at(50, 0).speed() - 2f32.sqrt()).abs() < 1e-6);
        assert_eq!((at(0, -100).gain(), at(0, 0).gain(), at(0, 100).gain(), at(0, -50).gain()), (0.0, 1.0, 2.0, 0.5));
        let mut settings = Settings::default();
        settings.set("rate", "250");
        settings.set("language", "NULL");
        assert_eq!((settings.rate, settings.language), (100, None));
    }

    #[test]
    fn languages_are_read_as_speech_dispatcher_and_orca_write_them() {
        assert_eq!(language_of("en-us"), Some(Language::AmericanEnglish));
        assert_eq!(language_of("en"), Some(Language::AmericanEnglish));
        assert_eq!(language_of("en_GB"), Some(Language::BritishEnglish));
        assert_eq!(language_of("pt-PT"), Some(Language::BrazilianPortuguese));
        assert_eq!(language_of("zh-CN"), Some(Language::Mandarin));
        assert_eq!(language_of("cmn"), Some(Language::Mandarin));
        assert_eq!(language_of("de"), None);
    }

    #[test]
    fn the_voice_is_the_one_named_else_the_persons_in_its_language_else_the_languages_best() {
        let here = |voice: &str| crate::voices::spoken(voice).filter(|voice| !voice.starts_with('j')).map(str::to_string);
        let asked = |voice: Option<&str>, language: Option<&str>| Settings { voice: voice.map(str::to_string), language: language.map(str::to_string), ..Settings::default() };
        let mika = Some(("bf_isabella", Some(Language::BritishEnglish)));
        assert_eq!(chosen(&asked(Some("AM_Adam"), Some("fr")), mika, here), "am_adam");
        assert_eq!(chosen(&asked(Some("Samantha"), None), mika, here), "bf_isabella", "a voice that isn't one of these");
        assert_eq!(chosen(&asked(Some("jf_alpha"), Some("ja")), None, here), "af_heart", "one that isn't here, in a language whose voices aren't");
        assert_eq!(chosen(&asked(None, Some("en-gb")), mika, here), "bf_isabella");
        assert_eq!(chosen(&asked(None, None), mika, here), "bf_isabella");
        assert_eq!(chosen(&asked(None, Some("en-us")), mika, here), "af_heart");
        assert_eq!(chosen(&asked(None, Some("fr-fr")), None, here), "ff_siwis");
        assert_eq!(chosen(&asked(None, Some("de")), mika, here), "bf_isabella", "a language Kokoro hasn't, in theirs");
        assert_eq!(chosen(&asked(None, Some("de")), None, here), "af_heart");
    }

    /// A pipe: what's written to its writer is read from its reader.
    fn pipe() -> (PipeWriter, PipeReader) {
        let (send, receive) = mpsc::channel();
        (PipeWriter(send), PipeReader { receive, held: Vec::new() })
    }

    struct PipeWriter(mpsc::Sender<Vec<u8>>);

    impl Write for PipeWriter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.send(bytes.to_vec()).ok();
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    struct PipeReader {
        receive: mpsc::Receiver<Vec<u8>>,
        held: Vec<u8>,
    }

    impl io::Read for PipeReader {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if self.held.is_empty() {
                match self.receive.recv() {
                    Ok(bytes) => self.held = bytes,
                    Err(_) => return Ok(0),
                }
            }
            let n = buffer.len().min(self.held.len());
            buffer[..n].copy_from_slice(&self.held[..n]);
            self.held.drain(..n);
            Ok(n)
        }
    }

    fn wait_for(done: impl Fn() -> bool) {
        for _ in 0..500 {
            if done() {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("it never happened");
    }
}
