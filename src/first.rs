//! The first time `say` speaks, and `--setup` (the design's "The first
//! time"). Kokoro's files (v1.0's, or a pack's model's, [`Kokoro`]) are
//! fetched where they aren't there yet, with
//! the fetching lock held so two `say`s never fetch into the same `.part`:
//! a line on standard error for each file, and where that's a terminal a
//! progress line after them ([`fetched`]). Where the user is there to be
//! asked (standard input and standard error both terminals) and hasn't
//! been yet, the fetching goes on a thread ([`Fetching`]) while they're
//! asked how to address them ([`ask_name`]); once the files are here,
//! their name is spoken and they're asked whether it sounded right, until
//! it does ([`sounds_right`]). Elsewhere (the assistant, a script, a pipe)
//! nothing is asked and nobody is added. A Japanese voice's dictionary is
//! fetched and unpacked the same way, the first time one speaks
//! ([`dictionary`]).

use std::fs::File;
use std::io::{BufRead, IsTerminal, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::fetch::{self, Hosts, Kokoro, Wanted};
use crate::japanese::dictionary as unidic;
use crate::people::People;
use crate::place::{self, Place};

/// Whether the user is there to be asked: standard input and standard
/// error both terminals.
pub fn asked_here() -> bool {
    std::io::stdin().is_terminal() && std::io::stderr().is_terminal()
}

/// Standard error's last line while files are fetched.
#[derive(Debug, Default)]
struct Line {
    /// Whether progress is drawn: standard error is a terminal, and no
    /// question is being asked.
    drawing: bool,
    /// A percentage is on the line now.
    drawn: bool,
}

impl Line {
    /// The percentage taken off the line.
    fn clear(&mut self) {
        if self.drawn {
            eprint!("\r\x1b[K");
            std::io::stderr().flush().ok();
            self.drawn = false;
        }
    }
}

/// `kokoro`'s files fetched where they aren't there yet, on this thread.
pub fn fetched(name: &str, place: &Place, kokoro: &Kokoro) -> Result<(), String> {
    let line = Mutex::new(Line { drawing: std::io::stderr().is_terminal(), drawn: false });
    match begin(name, place, kokoro)? {
        Some(begun) => begun.fetch(&line),
        None => Ok(()),
    }
}

/// A fetch begun: the lock held, a line said for each file to fetch.
struct Begun {
    _lock: File,
    missing: Vec<Wanted>,
    folder: PathBuf,
    base: String,
    hosts: Hosts,
}

/// What of `kokoro`'s files is still to fetch, said a line each, with the
/// lock held; nothing where they're all here. Another `say` fetching them
/// is waited for, and what's here looked at again once it's done.
fn begin(name: &str, place: &Place, kokoro: &Kokoro) -> Result<Option<Begun>, String> {
    let files = kokoro.files();
    let missing = || files.iter().filter(|wanted| !fetch::is_here(wanted, &kokoro.folder)).copied().collect::<Vec<_>>();
    if missing().is_empty() {
        return Ok(None);
    }
    let (base, hosts) = fetch::source(kokoro.release)?;
    let lock = place::hold(&place.fetching(), || eprintln!("{name}: waiting for another say fetching Kokoro's files"))?;
    let missing = missing();
    if missing.is_empty() {
        return Ok(None);
    }
    let from = match hosts {
        Hosts::GitHub => kokoro.from,
        Hosts::Local(_) => "FLOW_SAY_FETCH_FROM's server",
    };
    for wanted in &missing {
        eprintln!("{name}: fetching {} ({} MB) from {from}", wanted.name, fetch::mb(wanted.size));
    }
    Ok(Some(Begun { _lock: lock, missing, folder: kokoro.folder.clone(), base, hosts }))
}

impl Begun {
    /// Fetches each file, then does `after` with the lock still held.
    fn fetch_then(self, line: &Mutex<Line>, after: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        self.fetched(line)?;
        after()
    }

    /// Fetches each file, letting go of the lock once they're here.
    fn fetch(self, line: &Mutex<Line>) -> Result<(), String> {
        self.fetched(line)
    }

    /// Fetches each file, drawing how far it's got over them all where
    /// `line` is drawing.
    fn fetched(&self, line: &Mutex<Line>) -> Result<(), String> {
        let all: u64 = self.missing.iter().map(|wanted| wanted.size).sum();
        let mut before = 0;
        for wanted in &self.missing {
            let mut shown = u64::MAX;
            let mut progress = |have: u64, _: u64| {
                let percent = (before + have) * 100 / all.max(1);
                let Ok(mut line) = line.lock() else { return };
                if line.drawing && (percent != shown || !line.drawn) {
                    shown = percent;
                    eprint!("\r  {percent}% of {} MB", fetch::mb(all));
                    std::io::stderr().flush().ok();
                    line.drawn = true;
                }
            };
            let fetched = fetch::fetch(wanted, &format!("{}{}", self.base, wanted.name), &self.folder, self.hosts, &mut progress);
            if let Ok(mut line) = line.lock() {
                line.clear();
            }
            fetched.map_err(|failed| format!("{}: {failed}", wanted.name))?;
            before += wanted.size;
        }
        Ok(())
    }
}

/// UniDic fetched and unpacked where it isn't yet, for a Japanese voice,
/// on this thread, with the fetching lock held: a line on standard error
/// for the fetch, a progress line where that's a terminal, and a line for
/// the unpacking. Another `say` doing it is waited for.
pub fn dictionary(name: &str, place: &Place) -> Result<(), String> {
    if unidic::is_here(place) {
        return Ok(());
    }
    let (base, hosts) = fetch::source(unidic::RELEASE)?;
    let lock = place::hold(&place.fetching(), || eprintln!("{name}: waiting for another say fetching"))?;
    if unidic::is_here(place) {
        return Ok(());
    }
    let zip = unidic::ZIP;
    if !fetch::is_here(&zip, &place.files) {
        let from = match hosts {
            Hosts::GitHub => "lindera's release on GitHub",
            Hosts::Local(_) => "FLOW_SAY_FETCH_FROM's server",
        };
        eprintln!("{name}: fetching {} ({} MB) from {from}, the dictionary Japanese is read with", zip.name, fetch::mb(zip.size));
    }
    let line = Mutex::new(Line { drawing: std::io::stderr().is_terminal(), drawn: false });
    let begun = Begun { _lock: lock, missing: vec![zip], folder: place.files.clone(), base, hosts };
    let files = place.files.clone();
    begun.fetch_then(&line, || {
        eprintln!("{name}: unpacking it ({} MB)", fetch::mb(unidic::UNPACKED));
        unidic::unpack(&files.join(zip.name), &unidic::folder(place))
    })
}

/// Kokoro's files being fetched on a thread of their own, while the user
/// is asked something.
pub struct Fetching {
    line: Arc<Mutex<Line>>,
    thread: Option<JoinHandle<Result<(), String>>>,
}

impl Fetching {
    /// Starts fetching what of `kokoro`'s files isn't here yet, its lines
    /// said first, here, so they never come in the middle of a question.
    pub fn start(name: &str, place: &Place, kokoro: &Kokoro) -> Result<Self, String> {
        let line = Arc::new(Mutex::new(Line { drawing: std::io::stderr().is_terminal(), drawn: false }));
        let thread = match begin(name, place, kokoro)? {
            Some(begun) => {
                let shared = Arc::clone(&line);
                Some(std::thread::Builder::new().name("say-fetch".into()).spawn(move || begun.fetch(&shared)).map_err(|error| format!("can't start fetching: {error}"))?)
            }
            None => None,
        };
        Ok(Self { line, thread })
    }

    /// `ask`'s answer, the progress line left where it was while it's
    /// asked, and drawn again below it once it's answered.
    pub fn while_asking<T>(&self, ask: impl FnOnce() -> T) -> T {
        let drawing = match self.line.lock() {
            Ok(mut line) => {
                if line.drawn {
                    eprintln!();
                    line.drawn = false;
                }
                std::mem::replace(&mut line.drawing, false)
            }
            Err(_) => false,
        };
        let answer = ask();
        if let Ok(mut line) = self.line.lock() {
            line.drawing = drawing;
        }
        answer
    }

    /// Waits for the files to be fetched and checked.
    pub fn done(self) -> Result<(), String> {
        match self.thread {
            Some(thread) => thread.join().unwrap_or_else(|_| Err("fetching stopped".into())),
            None => Ok(()),
        }
    }
}

/// Asks on `out` how to address the user, reading the answer from
/// `lines`: their name, or nothing where they press Enter (or there's
/// nothing more to read).
pub fn ask_name(lines: &mut impl BufRead, out: &mut impl Write) -> Option<String> {
    write!(out, "How should I address you? (Enter skips) ").and_then(|()| out.flush()).ok();
    answer(lines)
}

/// The person now's name spoken (`hello`, given the list as it is) and the
/// user asked on `out` whether it sounded right, a respelling (or IPA
/// between slashes) read from `lines` each time and spoken again, until
/// they press Enter.
pub fn sounds_right(people: &mut People, lines: &mut impl BufRead, out: &mut impl Write, mut hello: impl FnMut(&People) -> Result<(), String>) -> Result<(), String> {
    while let Some(name) = people.now().map(|now| now.name.clone()) {
        hello(people)?;
        write!(out, "Did that sound right? Press Enter if so, or type it the way it sounds: ").and_then(|()| out.flush()).ok();
        let Some(said) = answer(lines) else { break };
        people.choose(&name, Some(&said), None, None);
    }
    Ok(())
}

/// What's said to the person now the first time: `Hello, Mika.`
pub fn greeting(people: &People) -> Option<String> {
    people.now().map(|now| format!("Hello, {}.", now.name))
}

/// Asks on `out` whether to fetch the voice, `mb` of it, for `--hello`,
/// reading the answer from `lines`: Enter or yes fetches it, anything else
/// (or nothing more to read) doesn't, and says how to hear it later.
pub fn fetch_to_introduce(lines: &mut impl BufRead, out: &mut impl Write, mb: u64) -> bool {
    write!(out, "flow-say would like to introduce itself. Its voice is a {mb} MB download. Fetch it now? [Y/n] ").and_then(|()| out.flush()).ok();
    let mut line = String::new();
    let yes = matches!(lines.read_line(&mut line), Ok(n) if n > 0) && matches!(line.trim().to_lowercase().as_str(), "" | "y" | "yes");
    if !yes {
        writeln!(out, "Type flow-say --hello whenever you'd like to hear it.").ok();
    }
    yes
}

/// A line read, or nothing for an empty one or the end.
fn answer(lines: &mut impl BufRead) -> Option<String> {
    let mut line = String::new();
    match lines.read_line(&mut line) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(line.trim().to_string()).filter(|line| !line.is_empty()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::tests::{made_up, serve, wanted_as, Answer};

    #[test]
    fn a_name_given_is_the_answer_and_enter_or_the_end_skips() {
        let mut out = Vec::new();
        assert_eq!(ask_name(&mut "  Mika \n".as_bytes(), &mut out).as_deref(), Some("Mika"));
        assert_eq!(String::from_utf8(out).unwrap(), "How should I address you? (Enter skips) ");
        assert_eq!(ask_name(&mut "\n".as_bytes(), &mut Vec::new()), None);
        assert_eq!(ask_name(&mut "".as_bytes(), &mut Vec::new()), None);
    }

    #[test]
    fn the_voice_is_fetched_to_introduce_itself_on_enter_or_yes_alone() {
        for (answer, yes) in [("\n", true), ("y\n", true), (" Yes \n", true), ("n\n", false), ("no\n", false), ("maybe\n", false), ("", false)] {
            let mut out = Vec::new();
            assert_eq!(fetch_to_introduce(&mut answer.as_bytes(), &mut out, 354), yes, "{answer:?}");
            let said = String::from_utf8(out).unwrap();
            assert!(said.starts_with("flow-say would like to introduce itself. Its voice is a 354 MB download. Fetch it now? [Y/n] "), "{said}");
            assert_eq!(said.contains("flow-say --hello whenever"), !yes, "{answer:?}: {said}");
        }
    }

    #[test]
    fn the_name_is_said_again_with_each_respelling_until_enter() {
        let mut people = People::default();
        people.choose("Mika", None, None, None);
        let mut heard = Vec::new();
        let mut out = Vec::new();
        sounds_right(&mut people, &mut "Meeka\n/mˈiːkə/\n\n".as_bytes(), &mut out, |people| {
            heard.push(people.parts(&greeting(people).unwrap()));
            Ok(())
        })
        .unwrap();
        use crate::people::Part::{Phonemes, Words};
        assert_eq!(heard, [vec![Words("Hello, Mika.".into())], vec![Words("Hello, Meeka.".into())], vec![Words("Hello, ".into()), Phonemes("mˈiːkə".into()), Words(".".into())]]);
        assert_eq!(people.now().unwrap().said, "/mˈiːkə/");
        assert_eq!(String::from_utf8(out).unwrap().matches("Did that sound right?").count(), 3);
    }

    #[test]
    fn nobody_now_hears_nothing() {
        let mut people = People::default();
        sounds_right(&mut people, &mut "Meeka\n".as_bytes(), &mut Vec::new(), |_| panic!("spoke")).unwrap();
        assert_eq!(greeting(&people), None);
    }

    fn place(name: &str) -> Place {
        let folder = std::env::temp_dir().join(format!("flow-say-first-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&folder).ok();
        Place { parts: folder.clone(), files: folder }
    }

    #[test]
    fn whats_missing_is_fetched_and_whats_here_is_left() {
        let (one, two) = (made_up(50_000), made_up(70_000));
        let files = [Wanted { name: "one.bin", ..wanted_as(&one) }, Wanted { name: "two.bin", ..wanted_as(&two) }];
        let served = [one.clone(), two.clone()];
        let (base, asked) = serve(move |asked| Answer::Whole(200, Vec::new(), if asked.path.ends_with("one.bin") { served[0].clone() } else { served[1].clone() }));
        let place = place("missing");
        let kokoro = Kokoro { model: files[0], voices: files[1], ..Kokoro::v10(&place) };
        std::fs::create_dir_all(place.kokoro()).unwrap();
        std::fs::write(place.kokoro().join("one.bin"), &one).unwrap();
        let begun = begin("say", &place, &kokoro).unwrap().unwrap();
        assert_eq!(begun.missing, [files[1]]);
        Begun { base: format!("{base}/"), hosts: Hosts::Local("127.0.0.1"), ..begun }.fetch(&Mutex::new(Line::default())).unwrap();
        assert_eq!(std::fs::read(place.kokoro().join("two.bin")).unwrap(), two);
        assert_eq!(asked.lock().unwrap().iter().map(|asked| asked.path.as_str()).collect::<Vec<_>>(), ["/two.bin"]);
        assert!(begin("say", &place, &kokoro).unwrap().is_none());
        std::fs::remove_dir_all(&place.files).unwrap();
    }
}
