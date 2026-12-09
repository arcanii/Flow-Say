//! Kokoro's files and UniDic fetched the first time they're needed (the
//! design's "The first time"): Kokoro's (v1.0's, or a pack's model's,
//! [`Kokoro`]) where they aren't there yet, with the fetching lock held so
//! two programs never fetch into the same `.part`: a line on standard error
//! for each file, and where that's a terminal a progress line after them
//! ([`fetched`]), or on a thread while the user is asked something
//! ([`Fetching`]). A Japanese voice's dictionary is fetched and unpacked the
//! same way, the first time one speaks ([`dictionary`]). What `say` asks the
//! first time is its own (its `first`).

use std::fs::File;
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::fetch::{self, Hosts, Kokoro, Wanted};
use crate::japanese::dictionary as unidic;
use crate::place::{self, Place};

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::tests::{made_up, serve, wanted_as, Answer};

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
