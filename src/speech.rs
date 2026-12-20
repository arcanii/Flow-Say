//! A `say`'s speech, made from start to end: its text read and cut into
//! pieces ([`text`]), the names on the list put as they're said
//! ([`People::parts`]), given phonemes by espeak-ng in one run
//! ([`crate::phonemes`]), or for a Japanese or Mandarin voice by Flow-Say's
//! own ([`crate::japanese`], its dictionary fetched the first time, and
//! [`crate::mandarin`], its dictionaries carried, or a pack's, v1.1-zh's
//! in [`crate::mandarin::v11`] from the pack's data), its marks
//! put back, put in runs of ids
//! ([`tokens`], the first sentence alone and each run after it at most
//! three times the one before, so speaking starts soon), each run spoken
//! by the model in the voice or blend asked for, or else the person now's
//! own ([`model`], [`voices`]: v1.0's, or an installed pack's model and
//! vocabulary for its voices, [`crate::packs`]), trimmed, and followed by the pause its
//! text calls for. The silences and beats written among the words
//! (`[[slnc 500]]`, `[[beat 1000]]`, [`commands`]) cut the text into
//! parts first: a silence is its own [`Sound`], and on a beat each piece
//! is a run of its own, spoken faster where it's longer than its beat, and
//! followed by silence to the end of it ([`on_beat`]), its pieces held
//! until the rest can be made in time ([`in_time`]). Each run is played
//! as soon as it's made, while the next is being made ([`crate::play`],
//! one `say` at a time), or with `-o` they're joined and written as a WAV
//! ([`crate::wav`]). Kokoro's files (the blend's model's)
//! are fetched first where they aren't there yet, and the first time in a
//! terminal the user is asked how to address them ([`first`]). `--setup`,
//! `--ready` and `--hello` are here too.

use std::io::Read;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use crate::args::{Speech, Text};
use crate::commands;
use crate::fetch::{self, Kokoro};
use crate::first;
use crate::hello::Hello;
use crate::japanese::{self, dictionary, Japanese};
use crate::mandarin::{self, v11, Mandarin};
use crate::model::{self, Model, RATE};
use crate::packs::{self, Speaks};
use crate::people::{Part, People};
use crate::phonemes::Espeak;
use crate::place::{self, Place};
use crate::play::Player;
use crate::text::{self, Ending, Piece};
use crate::tokens::{self, Run, Said, Vocabulary};
use crate::voices::{self, Blend, Language, Voice};

/// Speaks `speech`, as program `name`.
pub fn run(name: &str, speech: Speech) -> ExitCode {
    finished(name, made(name, &speech))
}

/// `--setup`: Kokoro's files fetched now, v1.0's and each installed
/// pack's, and where the user is there to be asked and nobody is set, how
/// to address them.
pub fn setup(name: &str) -> ExitCode {
    finished(name, set_up(name))
}

/// `--ready`: 0 where Kokoro v1.0's files are here and checked; 1 where
/// they aren't, saying how much is to fetch.
pub fn ready(name: &str) -> ExitCode {
    match place::find() {
        Ok(place) => match Kokoro::v10(&place).still_to_fetch() {
            0 => ExitCode::SUCCESS,
            left => {
                println!("Kokoro's model and voices aren't fetched yet: {} MB to fetch from kokoro-onnx's release on GitHub ({name} --setup fetches them now).", fetch::mb(left));
                ExitCode::FAILURE
            }
        },
        Err(why) => finished(name, Err(why)),
    }
}

/// `--hello`: it introduces itself, as flowapp has it do once it's
/// installed (its download's `flowapp.json`). Where the user is there, a
/// greeting from Flow aloud ([`Hello`]: "Good afternoon, <name>. I am
/// Flow." or another), the voice fetched first if they agree, and the
/// first time's question of how to address them asked meanwhile, its
/// check after; elsewhere (a script, a pipe) nothing.
pub fn hello(name: &str) -> ExitCode {
    finished(name, introduced(name))
}

fn introduced(name: &str) -> Result<(), String> {
    if !first::asked_here() {
        return Ok(());
    }
    let place = place::find()?;
    let path = place.people();
    let mut people = People::read(&path)?;
    // The first time, nobody is set yet, and it's v1.0's default.
    let (blend, rate) = how(None, None, &people)?;
    let kokoro = kokoro(&place, &blend);
    let left = kokoro.still_to_fetch();
    if left > 0 && !first::fetch_to_introduce(&mut std::io::stdin().lock(), &mut std::io::stderr(), fetch::mb(left)) {
        return Ok(());
    }
    let first_time = !people.kept;
    if first_time {
        met(name, &place, &kokoro, &mut people, &path)?;
    } else {
        first::fetched(name, &place, &kokoro)?;
    }
    for_language(name, &place, &blend)?;
    let _speaking = place::hold(&place.lock(), || ())?;
    let player = Player::start()?;
    let mut speaker = Speaker::load(&place, &blend, rate)?;
    // Chosen once, so the check hears the same greeting each time.
    let greeting = Hello::now();
    if first_time && people.now().is_some() {
        greeted(&mut speaker, &player, &mut people, |people| Some(greeting.says(people)))?;
        people.write(&path)?;
    } else {
        speaker.speak(&greeting.says(&people), &people, aloud(&player))?;
    }
    player.finish();
    Ok(())
}

fn finished(name: &str, done: Result<(), String>) -> ExitCode {
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{name}: {why}");
            ExitCode::FAILURE
        }
    }
}

fn made(name: &str, speech: &Speech) -> Result<(), String> {
    // Without a voice of Kokoro's asked, the Mac's `say` has had it
    // (`args`); with one, its own say can't speak it.
    if let Some(out) = speech.out.as_deref().filter(|out| !crate::wav::is_named(out)) {
        return Err(format!("{}: only a .wav is written", out.display()));
    }
    let text = read(&speech.text)?;
    if !commands::has_words(&text) {
        return Err("nothing to say".into());
    }
    let place = place::find()?;
    let path = place.people();
    // A list that can't be read is left as it is: the text is spoken
    // without its names, and nobody is asked or added.
    let (mut people, readable) = match People::read(&path) {
        Ok(people) => (people, true),
        Err(why) => {
            eprintln!("{name}: {why}; speaking without the names on it");
            (People { kept: true, ..People::default() }, false)
        }
    };
    let (blend, rate) = how(speech.voice.as_deref(), speech.rate, &people)?;
    let kokoro = kokoro(&place, &blend);
    let first = speech.out.is_none() && readable && !people.kept && first::asked_here();
    if first {
        met(name, &place, &kokoro, &mut people, &path)?;
    } else {
        first::fetched(name, &place, &kokoro)?;
    }
    for_language(name, &place, &blend)?;
    match &speech.out {
        Some(out) => {
            let mut speaker = Speaker::load(&place, &blend, rate)?;
            let mut samples = Vec::new();
            speaker.speak(&text, &people, |sound| match sound {
                Sound::Speech(speech) => samples.extend(speech),
                Sound::Silence(silence) => samples.resize(samples.len() + silence, 0.0),
            })?;
            crate::wav::write(out, &samples, model::RATE).map_err(|error| format!("{}: {error}", out.display()))
        }
        None => {
            // A second say waits here for the first to have spoken, before
            // its model is loaded, so two never take its memory at once.
            let _speaking = place::hold(&place.lock(), || ())?;
            let player = Player::start()?;
            let mut speaker = Speaker::load(&place, &blend, rate)?;
            if first && people.now().is_some() {
                greeted(&mut speaker, &player, &mut people, first::greeting)?;
                people.write(&path)?;
                player.open();
            }
            speaker.speak(&text, &people, aloud(&player))?;
            player.finish();
            Ok(())
        }
    }
}

fn set_up(name: &str) -> Result<(), String> {
    let place = place::find()?;
    let path = place.people();
    let mut people = People::read(&path)?;
    let v10 = Kokoro::v10(&place);
    if !first::asked_here() || people.now().is_some() {
        first::fetched(name, &place, &v10)?;
    } else {
        met(name, &place, &v10, &mut people, &path)?;
        if people.now().is_some() {
            let (blend, rate) = how(None, None, &people)?;
            for_language(name, &place, &blend)?;
            let _speaking = place::hold(&place.lock(), || ())?;
            let player = Player::start()?;
            let mut speaker = Speaker::load(&place, &blend, rate)?;
            greeted(&mut speaker, &player, &mut people, first::greeting)?;
            people.write(&path)?;
            player.finish();
        }
    }
    // Each pack's model too, so its voices are as ready as v1.0's.
    for pack in packs::all() {
        first::fetched(name, &place, &pack.kokoro())?;
    }
    Ok(())
}

/// The files of the model that speaks `blend`: its pack's, or v1.0's.
pub(crate) fn kokoro(place: &Place, blend: &Blend) -> Kokoro {
    blend.pack.map_or_else(|| Kokoro::v10(place), |pack| pack.kokoro())
}

/// What a blend's language needs besides Kokoro's files, fetched where
/// it isn't here yet: UniDic for v1.0's Japanese. A pack carries what it
/// needs.
fn for_language(name: &str, place: &Place, blend: &Blend) -> Result<(), String> {
    match blend.language() {
        Language::Japanese if blend.pack.is_none() => first::dictionary(name, place),
        _ => Ok(()),
    }
}

/// The voice and rate to speak in: those given, else the person now's
/// own, else `af_heart` at 175 words a minute.
fn how(voice: Option<&str>, rate: Option<f32>, people: &People) -> Result<(Blend, Option<f32>), String> {
    let now = people.now();
    let theirs = now.map(|now| now.voice.as_str()).filter(|voice| !voice.is_empty());
    let blend = Blend::read(voice.or(theirs).unwrap_or(voices::DEFAULT))?;
    Ok((blend, rate.or_else(|| now.map(|now| now.rate).filter(|rate| *rate > 0.0))))
}

/// The first time in a terminal: `kokoro`'s files fetched on a thread
/// while the user is asked how to address them, and the list written
/// either way, so that a question skipped isn't asked again.
fn met(name: &str, place: &Place, kokoro: &Kokoro, people: &mut People, path: &Path) -> Result<(), String> {
    let fetching = first::Fetching::start(name, place, kokoro)?;
    let answer = fetching.while_asking(|| first::ask_name(&mut std::io::stdin().lock(), &mut std::io::stderr()));
    if let Some(answer) = &answer {
        people.choose(answer, None, None, None);
    }
    people.write(path)?;
    fetching.done()
}

/// The person now greeted by name, aloud (`greeting`: the first time's,
/// or `--hello`'s), and asked whether it sounded right until it does, the
/// greeting played whole before each question.
fn greeted(speaker: &mut Speaker, player: &Player, people: &mut People, greeting: impl Fn(&People) -> Option<String>) -> Result<(), String> {
    first::sounds_right(people, &mut std::io::stdin().lock(), &mut std::io::stderr(), |people| {
        let Some(hello) = greeting(people) else { return Ok(()) };
        speaker.speak(&hello, people, aloud(player))?;
        player.wait();
        Ok(())
    })
}

/// What's made, in order, to be played or written.
#[derive(Debug, Clone, PartialEq)]
pub enum Sound {
    /// Speech, with the pause after it.
    Speech(Vec<f32>),
    /// A silence asked for (`[[slnc]]`), so many samples long.
    Silence(usize),
}

/// Each sound played on `player`, in its turn.
fn aloud(player: &Player) -> impl FnMut(Sound) + '_ {
    |sound| match sound {
        Sound::Speech(speech) => player.play(speech),
        Sound::Silence(silence) => player.rest(silence),
    }
}

/// Where a voice's phonemes come from: espeak-ng in its language, or
/// Flow-Say's own for Japanese and Mandarin, and for v1.1-zh's Mandarin.
pub(crate) enum Phonemizer {
    Espeak(Espeak, &'static str),
    // Boxed, since lindera's segmenter is ten times espeak-ng's side, and
    // jieba's and pypinyin's dictionaries are bigger still.
    Japanese(Box<Japanese>),
    Mandarin(Box<Mandarin>),
    MandarinV11(Box<v11::Mandarin>),
}

impl Phonemizer {
    pub(crate) fn load(place: &Place, blend: &Blend) -> Result<Self, String> {
        let espeak = || Espeak::new(&place.espeak(), &place.espeak_data());
        if let (Some(pack), Some(speaks)) = (blend.pack, blend.speaks()) {
            return Ok(match speaks {
                Speaks::MandarinV11 => Self::MandarinV11(Box::new(v11::Mandarin::load(&pack.share, espeak())?)),
                Speaks::Espeak(language) => Self::Espeak(espeak(), language),
            });
        }
        let language = blend.language();
        Ok(match (language, language.espeak()) {
            (_, Some(name)) => Self::Espeak(espeak(), name),
            (Language::Mandarin, None) => Self::Mandarin(Box::new(Mandarin::load(espeak())?)),
            (_, None) => Self::Japanese(Box::new(Japanese::load(&dictionary::folder(place))?)),
        })
    }

    /// Each line of `words`' phonemes.
    fn phonemes(&self, words: &[&str]) -> Result<Vec<String>, String> {
        match self {
            Self::Espeak(espeak, language) => espeak.phonemes(language, words).map_err(|failed| failed.0),
            Self::Japanese(japanese) => japanese.phonemes(words),
            Self::Mandarin(mandarin) => mandarin.phonemes(words),
            Self::MandarinV11(mandarin) => mandarin.phonemes(words),
        }
    }

    /// A piece's marks as Kokoro heard them in this language.
    fn marks(&self, marks: &str) -> String {
        match self {
            Self::Espeak(..) => marks.to_string(),
            Self::Japanese(_) => japanese::marks(marks),
            Self::Mandarin(_) | Self::MandarinV11(_) => mandarin::marks(marks),
        }
    }
}

/// Kokoro loaded in a voice or a blend, at a speed, with the phonemes of
/// the voice's language and the model's vocabulary.
struct Speaker {
    phonemizer: Phonemizer,
    /// The blend's language, which the names' respellings are read in.
    language: Language,
    style: Voice,
    model: Model,
    vocabulary: Vocabulary,
    speed: f32,
}

impl Speaker {
    fn load(place: &Place, blend: &Blend, rate: Option<f32>) -> Result<Self, String> {
        let kokoro = kokoro(place, blend);
        let phonemizer = Phonemizer::load(place, blend)?;
        let style = voices::read(&kokoro.folder.join(kokoro.voices.name), blend).map_err(|why| format!("{}: {why}", kokoro.voices.name))?;
        let model = Model::load(&place.library(), &kokoro.folder.join(kokoro.model.name)).map_err(|failed| failed.0)?;
        Ok(Self { phonemizer, language: blend.language(), style, model, vocabulary: kokoro.vocabulary, speed: model::speed(rate) })
    }

    /// `text` spoken, its sounds handed to `each` one at a time as they're
    /// made, the names on `people`'s list put as they're said.
    fn speak(&mut self, text: &str, people: &People, each: impl FnMut(Sound)) -> Result<(), String> {
        let parts = commands::parts(text);
        let mut cut: Vec<Vec<Piece>> = parts
            .iter()
            .map(|part| match part {
                commands::Part::Words { text, beat: None } => text::pieces(text),
                commands::Part::Words { text, beat: Some(_) } => text::on_beat(text),
                commands::Part::Silence(_) => Vec::new(),
            })
            .collect();
        for piece in cut.iter_mut().flatten() {
            piece.marks = self.phonemizer.marks(&piece.marks);
        }
        // Every part's pieces go to espeak-ng in the one run.
        let phonemizer = &self.phonemizer;
        let all: Vec<Piece> = cut.iter().flatten().cloned().collect();
        let phonemes = phonemes_of(&all, people, self.language, |words| phonemizer.phonemes(words))?;
        let steps = steps(self.vocabulary, &parts, &cut, phonemes);
        if !steps.iter().any(Step::speaks) {
            return Err("nothing to say".into());
        }
        let (model, style) = (&mut self.model, &self.style);
        let speak = |run: &Run, speed: f32| model.speak(&run.ids, style.style(run.ids.len()), speed).map(|audio| model::trimmed(&audio).to_vec()).map_err(|failed| failed.0);
        spoken(&steps, self.speed, speak, each)
    }
}

/// `text`'s runs, its phonemes `phonemizer`'s in `vocabulary`'s ids: cut
/// into pieces, the names on `people`'s list said as they're said in
/// `language` (the blend's), and put in runs as they grow, the first
/// clause alone ([`tokens::clause_first`]), as speech-dispatcher's module
/// speaks ([`crate::speechd`]). Nothing
/// between `[[ ]]` is a command here, as a screen reader reads what's on a
/// screen.
pub(crate) fn runs_of(phonemizer: &Phonemizer, vocabulary: Vocabulary, language: Language, text: &str, people: &People) -> Result<Vec<Run>, String> {
    let mut pieces = text::pieces(text);
    for piece in &mut pieces {
        piece.marks = phonemizer.marks(&piece.marks);
    }
    let phonemes = phonemes_of(&pieces, people, language, |words| phonemizer.phonemes(words))?;
    Ok(tokens::clause_first(vocabulary, &said(&pieces, &phonemes)))
}

/// What's made of a part of the text.
#[derive(Debug, Clone, PartialEq)]
enum Step {
    /// Runs of words, each followed by the pause its text calls for.
    Runs(Vec<Run>),
    /// Pieces on a beat so many samples long, each in the runs it takes.
    Beat(Vec<Vec<Run>>, usize),
    /// A silence, so many samples long.
    Silence(usize),
}

impl Step {
    fn speaks(&self) -> bool {
        !matches!(self, Self::Silence(_))
    }
}

/// Each part's steps, `phonemes` being every part's pieces' in order: its
/// runs as they grow, or on a beat each piece's alone, in `vocabulary`'s
/// ids. A part with nothing to say is left out.
fn steps(vocabulary: Vocabulary, parts: &[commands::Part], cut: &[Vec<Piece>], phonemes: Vec<String>) -> Vec<Step> {
    let mut phonemes = phonemes.into_iter();
    let mut steps = Vec::new();
    for (part, pieces) in parts.iter().zip(cut) {
        let phonemes: Vec<String> = phonemes.by_ref().take(pieces.len()).collect();
        let said = said(pieces, &phonemes);
        let step = match part {
            commands::Part::Silence(silence) => Step::Silence(*silence),
            commands::Part::Words { beat: None, .. } => Step::Runs(tokens::growing(vocabulary, &said)),
            commands::Part::Words { beat: Some(beat), .. } => Step::Beat(said.iter().map(|said| tokens::runs(vocabulary, std::slice::from_ref(said))).collect(), *beat),
        };
        let empty = match &step {
            Step::Runs(runs) => runs.is_empty(),
            Step::Beat(pieces, _) => pieces.is_empty(),
            Step::Silence(_) => false,
        };
        if !empty {
            steps.push(step);
        }
    }
    steps
}

/// Each piece's phonemes, the names on the list put as they're said in
/// `language`: the pieces' words go to `espeak` all at once, a line each,
/// and a name's IPA goes in among them as it is.
fn phonemes_of(pieces: &[Piece], people: &People, language: Language, espeak: impl FnOnce(&[&str]) -> Result<Vec<String>, String>) -> Result<Vec<String>, String> {
    let parts: Vec<Vec<Part>> = pieces.iter().map(|piece| people.parts(&piece.words, language)).collect();
    let words: Vec<&str> = parts
        .iter()
        .flatten()
        .filter_map(|part| match part {
            Part::Words(words) => Some(words.as_str()),
            Part::Phonemes(_) => None,
        })
        .collect();
    let mut from_espeak = if words.is_empty() { Vec::new() } else { espeak(&words)? }.into_iter();
    Ok(parts
        .iter()
        .map(|parts| {
            let said: Vec<String> = parts
                .iter()
                .map(|part| match part {
                    Part::Words(_) => from_espeak.next().unwrap_or_default(),
                    Part::Phonemes(phonemes) => phonemes.clone(),
                })
                .filter(|said| !said.is_empty())
                .collect();
            said.join(" ")
        })
        .collect())
}

/// Each step's sounds, handed to `each` as soon as they're made, its runs
/// spoken at `speed` by `speak` (the model, trimmed of the silence at the
/// audio's ends). Each run is followed by the pause its text calls for,
/// but none comes before a silence asked for or at the end, and on a beat
/// the beat is the pause.
fn spoken(steps: &[Step], speed: f32, mut speak: impl FnMut(&Run, f32) -> Result<Vec<f32>, String>, mut each: impl FnMut(Sound)) -> Result<(), String> {
    for (i, step) in steps.iter().enumerate() {
        let words_next = steps.get(i + 1).is_some_and(Step::speaks);
        match step {
            Step::Runs(runs) => {
                for (j, run) in runs.iter().enumerate() {
                    let mut samples = speak(run, speed)?;
                    if j + 1 < runs.len() || words_next {
                        samples.resize(samples.len() + model::pause(run.ends), 0.0);
                    }
                    each(Sound::Speech(samples));
                }
            }
            Step::Beat(pieces, beat) => {
                let started = Instant::now();
                let mut held: Vec<Vec<f32>> = Vec::new();
                let mut going = false;
                for (made, runs) in pieces.iter().enumerate().map(|(i, runs)| (i + 1, runs)) {
                    held.push(on_beat(*beat, speed, |speed| runs.iter().map(|run| speak(run, speed)).collect::<Result<Vec<_>, _>>().map(|said| said.concat()))?);
                    let seconds = |samples: usize| samples as f32 / RATE as f32;
                    let each_takes = started.elapsed().as_secs_f32() / made as f32;
                    going = going || in_time(seconds(held.iter().map(Vec::len).sum()), each_takes, seconds(*beat), pieces.len() - made);
                    if going {
                        held.drain(..).for_each(|samples| each(Sound::Speech(samples)));
                    }
                }
            }
            Step::Silence(silence) => each(Sound::Silence(*silence)),
        }
    }
    Ok(())
}

/// How much of its beat a piece is let take before it's spoken faster, and
/// how much it's spoken to take then, so a little silence still comes
/// before the next.
const FITS: f32 = 0.9;

/// The samples over which the quiet after a piece fades out where its beat
/// ends before it does: ten milliseconds.
const FADE: usize = RATE as usize / 100;

/// How much longer than it has so far making a piece is taken to take,
/// when the pieces are held until the rest can be made in time.
const MARGIN: f32 = 1.25;

/// A piece on a beat `beat` samples long, spoken at `speed` by `speak`.
/// Where what's heard of it ([`model::heard`]) takes more than [`FITS`] of
/// its beat, it's spoken again faster to take that much, as far as
/// Kokoro's fastest ([`model::FASTEST`]); where it's still longer than its
/// beat, it takes the beats it needs. The quiet after the last sound that
/// runs past them is faded out and left off, and a piece shorter is
/// followed by silence, so the next starts on a beat.
fn on_beat(beat: usize, speed: f32, mut speak: impl FnMut(f32) -> Result<Vec<f32>, String>) -> Result<Vec<f32>, String> {
    let mut samples = speak(speed)?;
    let room = (beat as f32 * FITS) as usize;
    if model::heard(&samples) > room && speed < model::FASTEST {
        let faster = (speed * model::heard(&samples) as f32 / room as f32).min(model::FASTEST);
        samples = speak(faster)?;
    }
    let length = model::heard(&samples).div_ceil(beat).max(1) * beat;
    if samples.len() > length {
        samples.truncate(length);
        let fading = FADE.min(length);
        for (i, sample) in samples[length - fading..].iter_mut().enumerate() {
            *sample *= 1.0 - (i + 1) as f32 / fading as f32;
        }
    }
    samples.resize(length, 0.0);
    Ok(samples)
}

/// Whether the pieces on a beat made so far, `held` seconds of them, can
/// start, the `left` still to make taking `each_takes` seconds each (with
/// a [`MARGIN`]) and a `beat` at least each: so each is made before its
/// turn, and the beat is kept. Where a piece is made in less than a beat,
/// that's once the first is made; where it takes longer, the first wait
/// until enough are made ahead.
fn in_time(held: f32, each_takes: f32, beat: f32, left: usize) -> bool {
    let each_takes = each_takes * MARGIN;
    let left = left as f32;
    left == 0.0 || held >= each_takes.max(left * each_takes - (left - 1.0) * beat)
}

/// The text to speak: the words given, a file's, or standard input's.
/// Bytes that aren't UTF-8 are read as near as they go.
fn read(text: &Text) -> Result<String, String> {
    let bytes = match text {
        Text::Words(words) => return Ok(words.clone()),
        Text::File(path) => std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?,
        Text::Input => {
            let mut bytes = Vec::new();
            std::io::stdin().read_to_end(&mut bytes).map_err(|error| format!("standard input: {error}"))?;
            bytes
        }
    };
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Each piece's phonemes with its marks put back after them, as
/// phonemizer puts them back for kokoro-onnx. A piece espeak-ng had
/// nothing for is left out, and the one before it ends as it did.
fn said(pieces: &[Piece], phonemes: &[String]) -> Vec<Said> {
    let mut said: Vec<Said> = Vec::new();
    for (piece, phonemes) in pieces.iter().zip(phonemes) {
        if phonemes.is_empty() {
            if let Some(before) = said.last_mut().filter(|_| piece.ends != Ending::Word) {
                if before.ends == Ending::Word || piece.ends == Ending::Sentence {
                    before.ends = piece.ends;
                }
            }
            continue;
        }
        said.push(Said { phonemes: format!("{phonemes}{}", piece.marks), ends: piece.ends });
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::pieces;

    #[test]
    fn marks_go_back_after_each_pieces_phonemes() {
        let pieces = pieces("Hello there, Mika. Fine?");
        let phonemes = ["həlˈoʊ ðˈɛɹ", "mˈiːkə", "fˈaɪn"].map(String::from);
        assert_eq!(
            said(&pieces, &phonemes),
            [
                Said { phonemes: "həlˈoʊ ðˈɛɹ,".into(), ends: Ending::Clause },
                Said { phonemes: "mˈiːkə.".into(), ends: Ending::Sentence },
                Said { phonemes: "fˈaɪn?".into(), ends: Ending::Sentence },
            ]
        );
    }

    #[test]
    fn a_piece_with_no_phonemes_is_left_out_and_its_sentence_still_ends() {
        let piece = |words: &str, marks: &str, ends| text::Piece { words: words.into(), marks: marks.into(), ends };
        // A piece of words espeak-ng can't say, as a script it doesn't know.
        let pieces = [piece("Hello", ",", Ending::Clause), piece("ʘʘ", ".", Ending::Sentence), piece("Then", "", Ending::Sentence)];
        let phonemes = ["həlˈoʊ", "", "ðˈɛn"].map(String::from);
        let said = said(&pieces, &phonemes);
        assert_eq!(said.iter().map(|said| (said.phonemes.as_str(), said.ends)).collect::<Vec<_>>(), [("həlˈoʊ,", Ending::Sentence), ("ðˈɛn", Ending::Sentence)]);
    }

    /// espeak-ng's stand-in: each line's words, in capitals.
    fn shouted(words: &[&str]) -> Result<Vec<String>, String> {
        Ok(words.iter().map(|words| words.trim().to_uppercase()).collect())
    }

    #[test]
    fn names_go_to_espeak_as_theyre_said_and_ipa_goes_in_as_it_is() {
        let mut people = People::default();
        people.choose("Mika", Some("Meeka"), None, None);
        people.choose("Ann", Some("/ˈæn/"), None, None);
        let pieces = pieces("Thanks, Mika. Ann is here, Ann.");
        let mut asked = Vec::new();
        let phonemes = phonemes_of(&pieces, &people, Language::AmericanEnglish, |words| {
            asked = words.iter().map(|words| words.to_string()).collect();
            shouted(words)
        })
        .unwrap();
        assert_eq!(asked, ["Thanks", "Meeka", " is here"]);
        assert_eq!(phonemes, ["THANKS", "MEEKA", "ˈæn IS HERE", "ˈæn"]);
    }

    #[test]
    fn a_name_respelled_in_kana_goes_to_englishs_espeak_as_its_written() {
        let mut people = People::default();
        people.choose("Mika", Some("ミカ"), None, None);
        let pieces = pieces("Thanks, Mika.");
        let mut asked = Vec::new();
        phonemes_of(&pieces, &people, Language::AmericanEnglish, |words| {
            asked = words.iter().map(|words| words.to_string()).collect();
            shouted(words)
        })
        .unwrap();
        assert_eq!(asked, ["Thanks", "Mika"]);
        phonemes_of(&pieces, &people, Language::Japanese, |words| {
            asked = words.iter().map(|words| words.to_string()).collect();
            shouted(words)
        })
        .unwrap();
        assert_eq!(asked, ["Thanks", "ミカ"]);
    }

    #[test]
    fn without_names_each_piece_goes_to_espeak_whole() {
        let pieces = pieces("Hello there, world.");
        let phonemes = phonemes_of(&pieces, &People::default(), Language::AmericanEnglish, shouted).unwrap();
        assert_eq!(phonemes, ["HELLO THERE", "WORLD"]);
        assert!(phonemes_of(&[], &People::default(), Language::AmericanEnglish, |_| panic!("ran espeak-ng")).unwrap().is_empty());
    }

    /// The parts' steps, each piece's phonemes its words, as said.
    fn steps_of(text: &str) -> Vec<Step> {
        let parts = commands::parts(text);
        let cut: Vec<Vec<Piece>> = parts
            .iter()
            .map(|part| match part {
                commands::Part::Words { text, beat: None } => pieces(text),
                commands::Part::Words { text, beat: Some(_) } => text::on_beat(text),
                commands::Part::Silence(_) => Vec::new(),
            })
            .collect();
        let phonemes = cut.iter().flatten().map(|piece| piece.words.to_lowercase()).collect();
        steps(Vocabulary::V10, &parts, &cut, phonemes)
    }

    fn run(phonemes: &str, ends: Ending) -> Run {
        Run { ids: tokens::ids(phonemes), ends }
    }

    #[test]
    fn a_silence_is_a_step_between_the_words_runs() {
        assert_eq!(
            steps_of("Waiting ten seconds. [[slnc 10000]] And done."),
            [Step::Runs(vec![run("waiting ten seconds.", Ending::Sentence)]), Step::Silence(240_000), Step::Runs(vec![run("and done.", Ending::Sentence)])]
        );
    }

    #[test]
    fn on_a_beat_each_piece_is_a_step_of_its_own() {
        let ones = |phonemes: &str| vec![run(phonemes, Ending::Clause)];
        assert_eq!(
            steps_of("Ready? [[beat 1000]] one,two,three [[beat 0]] go"),
            [
                Step::Runs(vec![run("ready?", Ending::Sentence)]),
                Step::Beat(vec![ones("one,"), ones("two,"), vec![run("three", Ending::Sentence)]], 24_000),
                Step::Runs(vec![run("go", Ending::Sentence)]),
            ]
        );
        // A part with nothing to say is no step.
        assert_eq!(steps_of("[[beat 1000]] , [[beat 0]] go"), [Step::Runs(vec![run("go", Ending::Sentence)])]);
    }

    /// The sounds made of `text`'s steps, each run spoken as a second's
    /// worth of samples for each id, at speed 1.
    fn sounds(text: &str) -> Vec<Sound> {
        let mut sounds = Vec::new();
        spoken(&steps_of(text), 1.0, |run, _| Ok(vec![0.5; run.ids.len()]), |sound| sounds.push(sound)).unwrap();
        sounds
    }

    #[test]
    fn runs_pause_after_them_but_not_before_a_silence_or_at_the_end() {
        let said = |ids: usize, pause: usize| {
            let mut samples = vec![0.5; ids];
            samples.resize(ids + pause, 0.0);
            Sound::Speech(samples)
        };
        let ids = |phonemes: &str| tokens::ids(phonemes).len();
        assert_eq!(sounds("One. Two [[slnc 100]] three"), [said(ids("one."), 6_000), said(ids("two"), 0), Sound::Silence(2_400), said(ids("three"), 0)]);
        assert_eq!(sounds("One [[beat 10]] two"), [said(ids("one"), 6_000), said(ids("two"), 240 - ids("two"))]);
    }

    #[test]
    fn a_piece_shorter_than_its_beat_is_followed_by_silence_to_its_end() {
        let piece = on_beat(1_000, 1.0, |_| Ok(vec![0.5; 300])).unwrap();
        assert_eq!(piece.len(), 1_000);
        assert!(piece[..300].iter().all(|&sample| sample == 0.5) && piece[300..].iter().all(|&sample| sample == 0.0));
        assert_eq!(on_beat(1_000, 1.0, |_| Ok(Vec::new())).unwrap(), vec![0.0; 1_000]);
    }

    #[test]
    fn a_piece_longer_than_its_beat_is_spoken_faster_to_fit() {
        // A stand-in whose speech is 1,500 samples at speed 1, shorter as
        // it's faster.
        let mut asked = Vec::new();
        let piece = on_beat(1_000, 1.0, |speed| {
            asked.push(speed);
            Ok(vec![0.5; (1_500.0 / speed) as usize])
        })
        .unwrap();
        assert_eq!(asked, [1.0, 1.0 * 1_500.0 / (1_000.0 * FITS) as usize as f32]);
        assert_eq!(piece.len(), 1_000);
        assert_eq!(piece.iter().filter(|&&sample| sample == 0.5).count(), 900);
    }

    #[test]
    fn the_quiet_after_a_piece_doesnt_count_and_is_faded_out_at_its_beats_end() {
        // Heard for 600 samples, then quiet for 800 more: it fits in its
        // beat as it is, and its quiet ends with the beat.
        let mut asked = 0;
        let piece = on_beat(1_000, 1.0, |_| {
            asked += 1;
            let mut speech = vec![0.5; 600];
            speech.extend(vec![0.001; 800]);
            Ok(speech)
        })
        .unwrap();
        assert_eq!((asked, piece.len()), (1, 1_000));
        assert_eq!(piece[1_000 - FADE - 1], 0.001);
        assert!(piece[1_000 - FADE..].windows(2).all(|pair| pair[1] < pair[0]) && piece[999] == 0.0);
        // Heard past nine tenths of its beat, it's spoken faster.
        let mut speeds = Vec::new();
        on_beat(1_000, 1.0, |speed| {
            speeds.push(speed);
            Ok(vec![0.5; (950.0 / speed) as usize])
        })
        .unwrap();
        assert_eq!(speeds.len(), 2);
    }

    #[test]
    fn pieces_on_a_beat_start_once_the_rest_can_be_made_in_time() {
        // Made faster than a beat, the first goes once it's made.
        assert!(in_time(1.0, 0.25, 1.0, 9));
        // Made in a second a piece on half-second beats, with nine to make,
        // it waits until enough are made ahead.
        assert!(!in_time(0.5, 1.0, 0.5, 9));
        assert!(!in_time(4.0, 1.0, 0.5, 9));
        assert!(in_time(7.5, 1.0, 0.5, 9));
        // The last made, the rest go.
        assert!(in_time(0.5, 10.0, 0.5, 0));
    }

    #[test]
    fn a_piece_too_long_even_at_the_fastest_takes_the_beats_it_needs() {
        let mut asked = Vec::new();
        let piece = on_beat(1_000, 1.0, |speed| {
            asked.push(speed);
            Ok(vec![0.5; (5_000.0 / speed) as usize])
        })
        .unwrap();
        assert_eq!(asked, [1.0, model::FASTEST]);
        assert_eq!(piece.len(), 3_000);
        // At the fastest already, it isn't spoken again.
        let mut again = 0;
        assert_eq!(on_beat(1_000, model::FASTEST, |_| { again += 1; Ok(vec![0.5; 1_200]) }).unwrap().len(), 2_000);
        assert_eq!(again, 1);
    }

    #[test]
    fn the_voice_and_rate_are_those_given_else_the_person_nows_else_the_default() {
        let mut people = People::default();
        assert_eq!(how(None, None, &people).unwrap(), (Blend::read("af_heart").unwrap(), None));
        people.choose("Mika", None, Some("bf_emma"), Some(200.0));
        assert_eq!(how(None, None, &people).unwrap(), (Blend::read("bf_emma").unwrap(), Some(200.0)));
        assert_eq!(how(Some("am_adam"), Some(120.0), &people).unwrap(), (Blend::read("am_adam").unwrap(), Some(120.0)));
        assert!(how(Some("Samantha"), None, &people).is_err());
    }
}
