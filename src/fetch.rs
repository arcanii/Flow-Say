//! Fetching Kokoro's model and voices the first time they're needed, from
//! kokoro-onnx's own GitHub release, each checked against the size and
//! SHA-256 the program carries (the design's "Fetched on first use"). A file
//! is fetched into `<file>.part` and renamed into place only once it
//! matches, so a file in place has been checked; one that doesn't match is
//! deleted. A `.part` left by a fetch that was cut off is taken up again from
//! its end, where the server allows ranges. Redirects are followed by hand,
//! and only to GitHub's own hosts over https, so a release asset moved
//! somewhere else is refused rather than fetched.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::place::Place;
use crate::tokens::Vocabulary;

/// Where both files come from: kokoro-onnx's release `model-files-v1.0`.
pub const RELEASE: &str = "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0/";

/// A file to fetch, as it must be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wanted {
    pub name: &'static str,
    pub size: u64,
    /// Hex, in lower case.
    pub sha256: &'static str,
}

/// Kokoro-82M v1.0 in full precision, as kokoro-onnx exported it. GitHub's
/// API gives no digest for its assets: this one was taken from a download
/// on 2026-11-16.
pub const MODEL: Wanted = Wanted { name: "kokoro-v1.0.onnx", size: 325_532_387, sha256: "7d5df8ecf7d4b1878015a32686053fd0eebe2bc377234608764cc0ef3636a6c5" };

/// Kokoro's 54 voices, a NumPy `.npz` ([`crate::voices`]). Its asset was
/// uploaded again on 2025-02-09, after the release, which is why it's pinned
/// rather than trusted; taken from a download on 2026-11-16.
pub const VOICES: Wanted = Wanted { name: "voices-v1.0.bin", size: 28_214_398, sha256: "bca610b8308e8d99f32e6fe4197e7ec01679264efed0cac9140fe9c29f1fbf7d" };

/// Both, in the order they're fetched.
pub const FILES: [Wanted; 2] = [MODEL, VOICES];

/// A Kokoro model's two files, the model and its voices: where they're
/// fetched from, where they're kept, and the vocabulary the model reads.
/// v1.0's are the program's own ([`Kokoro::v10`]); a pack's are its
/// `pack.json`'s ([`crate::packs::Pack::kokoro`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Kokoro {
    /// Where they're kept.
    pub folder: PathBuf,
    /// The release they're fetched from, ending in `/`.
    pub release: &'static str,
    /// The release as it's said while fetching (`kokoro-onnx's release on
    /// GitHub`).
    pub from: &'static str,
    pub model: Wanted,
    pub voices: Wanted,
    pub vocabulary: Vocabulary,
}

impl Kokoro {
    /// Kokoro-82M v1.0's, kept in `place`'s `kokoro/`.
    pub fn v10(place: &Place) -> Self {
        Self { folder: place.kokoro(), release: RELEASE, from: "kokoro-onnx's release on GitHub", model: MODEL, voices: VOICES, vocabulary: Vocabulary::V10 }
    }

    /// Both, in the order they're fetched.
    pub fn files(&self) -> [Wanted; 2] {
        [self.model, self.voices]
    }

    /// How many bytes are still to be fetched ([`still_to_fetch`]).
    pub fn still_to_fetch(&self) -> u64 {
        still_to_fetch(&self.files(), &self.folder)
    }
}

/// How many redirects are followed before giving up. GitHub sends one,
/// from the release's address to its storage.
const REDIRECTS: usize = 5;

/// Where files are fetched from, and where a fetch may be sent: `release`
/// on GitHub (kokoro-onnx's for Kokoro's files, [`RELEASE`], and lindera's
/// for Japanese's dictionary), or a local server standing in for both
/// where `FLOW_SAY_FETCH_FROM` names one (`http://127.0.0.1:8000/`), for
/// trying the first time without GitHub. The SHA-256s are checked either
/// way.
pub fn source(release: &str) -> Result<(String, Hosts), String> {
    source_from(release, std::env::var("FLOW_SAY_FETCH_FROM").ok().filter(|from| !from.is_empty()).as_deref())
}

/// `bytes` in megabytes, to the nearest, as they're said.
pub fn mb(bytes: u64) -> u64 {
    (bytes + 500_000) / 1_000_000
}

/// [`source`], given `FLOW_SAY_FETCH_FROM`.
pub fn source_from(release: &str, from: Option<&str>) -> Result<(String, Hosts), String> {
    let Some(from) = from else { return Ok((release.to_string(), Hosts::GitHub)) };
    let base = if from.ends_with('/') { from.to_string() } else { format!("{from}/") };
    ["127.0.0.1", "localhost"]
        .into_iter()
        .map(Hosts::Local)
        .find(|hosts| hosts.allow(&base))
        .map(|hosts| (base.clone(), hosts))
        .ok_or_else(|| format!("FLOW_SAY_FETCH_FROM: {from}: only a local server over http stands in for GitHub"))
}

/// Where a fetch may be sent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hosts {
    /// `github.com` and `*.githubusercontent.com`, over https: the release's
    /// address and where GitHub keeps its assets.
    GitHub,
    /// One host over plain http, for the tests' local server.
    Local(&'static str),
}

impl Hosts {
    /// Whether `url` may be fetched.
    pub fn allow(self, url: &str) -> bool {
        let Ok(uri) = url.parse::<ureq::http::Uri>() else { return false };
        let (Some(scheme), Some(authority)) = (uri.scheme_str(), uri.authority()) else { return false };
        // A name and password before the host would only hide where it goes.
        if authority.as_str().contains('@') {
            return false;
        }
        let host = authority.host().to_ascii_lowercase();
        match self {
            Self::GitHub => scheme == "https" && matches!(authority.port_u16(), None | Some(443)) && (host == "github.com" || host.ends_with(".githubusercontent.com")),
            Self::Local(only) => scheme == "http" && host == only,
        }
    }
}

/// Why a file wasn't fetched.
#[derive(Debug)]
pub enum Failed {
    /// The way to the server, or the server itself.
    Network(String),
    /// An answer other than the file.
    Status(u16),
    /// Sent somewhere it may not go.
    Host(String),
    /// Sent on and on.
    Redirects,
    /// Not the size it must be. Nothing of it is kept.
    Size { got: u64, want: u64 },
    /// Not the file it must be. Nothing of it is kept.
    Sha256 { got: String },
    /// Cut off before its end. The `.part` is kept to go on from.
    Short { got: u64, want: u64 },
    Io(io::Error),
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(why) => write!(f, "{why}"),
            Self::Status(status) => write!(f, "the server answered {status}"),
            Self::Host(url) => write!(f, "sent to {url}, which isn't GitHub's"),
            Self::Redirects => write!(f, "sent on more than {REDIRECTS} times"),
            Self::Size { got, want } => write!(f, "{got} bytes, not {want}: deleted"),
            Self::Sha256 { got } => write!(f, "its SHA-256 is {got}, not the one expected: deleted"),
            Self::Short { got, want } => write!(f, "cut off at {got} of {want} bytes; it goes on from there the next time"),
            Self::Io(error) => write!(f, "{error}"),
        }
    }
}

impl From<io::Error> for Failed {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Whether `wanted` is in `folder`. A file there was checked as it was put
/// there, so its size is enough.
pub fn is_here(wanted: &Wanted, folder: &Path) -> bool {
    fs::metadata(folder.join(wanted.name)).is_ok_and(|meta| meta.is_file() && meta.len() == wanted.size)
}

/// How many bytes of `files` are still to be fetched into `folder`, a
/// `.part`'s counted as fetched.
pub fn still_to_fetch(files: &[Wanted], folder: &Path) -> u64 {
    files
        .iter()
        .filter(|wanted| !is_here(wanted, folder))
        .map(|wanted| {
            let part = fs::metadata(part_of(&folder.join(wanted.name))).map_or(0, |meta| meta.len());
            wanted.size.saturating_sub(if part <= wanted.size { part } else { 0 })
        })
        .sum()
}

/// Fetches `wanted` from `url` into `folder`, unless it's there already, and
/// gives its path. `progress` is told how many of its bytes are here as they
/// come, and how many there are in all.
pub fn fetch(wanted: &Wanted, url: &str, folder: &Path, hosts: Hosts, progress: &mut dyn FnMut(u64, u64)) -> Result<PathBuf, Failed> {
    let path = folder.join(wanted.name);
    if is_here(wanted, folder) {
        return Ok(path);
    }
    fs::create_dir_all(folder)?;
    let part = part_of(&path);
    let mut hash = Sha256::new();
    let mut have = take_up(&part, wanted, &mut hash)?;
    progress(have, wanted.size);
    if have < wanted.size {
        let agent = agent();
        let mut response = get(&agent, url, have, hosts)?;
        if have > 0 && !continues_from(&response, have, wanted.size) {
            // The server sent the whole file, or a part it wasn't asked for:
            // whatever it sent, the whole file is fetched again.
            if response.status().as_u16() != 200 {
                drop(response);
                response = get(&agent, url, 0, hosts)?;
            }
            have = 0;
            hash = Sha256::new();
        }
        let status = response.status().as_u16();
        if !matches!(status, 200 | 206) {
            return Err(Failed::Status(status));
        }
        let length = response.headers().get("content-length").and_then(|value| value.to_str().ok()?.trim().parse::<u64>().ok());
        if let Some(length) = length.filter(|length| have + length != wanted.size) {
            fs::remove_file(&part).ok();
            return Err(Failed::Size { got: have + length, want: wanted.size });
        }
        let mut file = if have == 0 { File::create(&part)? } else { OpenOptions::new().append(true).open(&part)? };
        let mut body = response.into_body().into_reader();
        let mut buffer = vec![0; 1 << 16];
        let cut = loop {
            let read = match body.read(&mut buffer) {
                Ok(0) => break None,
                Ok(read) => read,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => break Some(error),
            };
            if have + read as u64 > wanted.size {
                drop(file);
                fs::remove_file(&part).ok();
                return Err(Failed::Size { got: have + read as u64, want: wanted.size });
            }
            file.write_all(&buffer[..read])?;
            hash.update(&buffer[..read]);
            have += read as u64;
            progress(have, wanted.size);
        };
        file.sync_all()?;
        if have < wanted.size {
            return Err(match cut {
                Some(error) if have == 0 => Failed::Network(error.to_string()),
                _ => Failed::Short { got: have, want: wanted.size },
            });
        }
    }
    let got = hex(&hash.finalize());
    if got != wanted.sha256 {
        fs::remove_file(&part).ok();
        return Err(Failed::Sha256 { got });
    }
    fs::rename(&part, &path)?;
    Ok(path)
}

/// `path.part`, where a file is fetched before it's checked.
fn part_of(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    path.with_file_name(name)
}

/// How much of `wanted` a `.part` left by an earlier fetch holds, run
/// through `hash`. One longer than the file can't be it, and is deleted.
fn take_up(part: &Path, wanted: &Wanted, hash: &mut Sha256) -> Result<u64, Failed> {
    let mut file = match File::open(part) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error.into()),
    };
    if file.metadata()?.len() > wanted.size {
        drop(file);
        fs::remove_file(part)?;
        return Ok(0);
    }
    let mut have = 0;
    let mut buffer = vec![0; 1 << 16];
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(have),
            read => {
                hash.update(&buffer[..read]);
                have += read as u64;
            }
        }
    }
}

/// Whether a response to a range from `have` is the rest of a file of
/// `size` bytes, as `Content-Range: bytes <have>-<size − 1>/<size>` says.
fn continues_from(response: &ureq::http::Response<ureq::Body>, have: u64, size: u64) -> bool {
    response.status().as_u16() == 206
        && response.headers().get("content-range").and_then(|value| value.to_str().ok()).is_some_and(|range| range.trim() == format!("bytes {have}-{}/{size}", size - 1))
}

fn agent() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .user_agent(concat!("flow-say/", env!("CARGO_PKG_VERSION")))
        .build();
    ureq::Agent::new_with_config(config)
}

/// The answer to a GET of `url` from byte `from`, its redirects followed
/// only where `hosts` allows.
fn get(agent: &ureq::Agent, url: &str, from: u64, hosts: Hosts) -> Result<ureq::http::Response<ureq::Body>, Failed> {
    let mut url = url.to_string();
    for _ in 0..=REDIRECTS {
        if !hosts.allow(&url) {
            return Err(Failed::Host(url));
        }
        let mut request = agent.get(&url);
        if from > 0 {
            request = request.header("Range", format!("bytes={from}-"));
        }
        let response = request.call().map_err(|error| Failed::Network(error.to_string()))?;
        if !response.status().is_redirection() {
            return Ok(response);
        }
        let Some(location) = response.headers().get("location").and_then(|value| value.to_str().ok()) else { return Err(Failed::Status(response.status().as_u16())) };
        url = joined(&url, location.trim());
    }
    Err(Failed::Redirects)
}

/// A redirect's `location` as a whole URL, read against `base`.
fn joined(base: &str, location: &str) -> String {
    if location.contains("://") {
        return location.to_string();
    }
    let (scheme, rest) = base.split_once("://").unwrap_or(("https", base));
    if let Some(elsewhere) = location.strip_prefix("//") {
        return format!("{scheme}://{elsewhere}");
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if location.starts_with('/') {
        return format!("{scheme}://{authority}{location}");
    }
    let path = rest.split(['?', '#']).next().unwrap_or_default();
    let folder = path.rfind('/').map_or(authority, |slash| &path[..slash]);
    format!("{scheme}://{folder}/{location}")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};

    /// A request the test server was sent: its path and its Range, if any.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Asked {
        pub path: String,
        pub range: Option<String>,
    }

    /// What the test server answers with.
    pub enum Answer {
        /// The status, headers and body, written whole.
        Whole(u16, Vec<(String, String)>, Vec<u8>),
        /// A body cut off after so many bytes, its length said as the whole.
        Cut(Vec<u8>, usize),
    }

    /// An HTTP/1.1 server on 127.0.0.1, answering each request with
    /// `answer` until the test ends, and keeping what it was asked.
    pub fn serve(answer: impl Fn(&Asked) -> Answer + Send + 'static) -> (String, Arc<Mutex<Vec<Asked>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&asked);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let request = read_request(&stream);
                kept.lock().unwrap().push(request.clone());
                write_answer(stream, answer(&request));
            }
        });
        (base, asked)
    }

    fn read_request(stream: &TcpStream) -> Asked {
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let path = line.split_whitespace().nth(1).unwrap_or_default().to_string();
        let mut range = None;
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header).unwrap_or(0) == 0 || header.trim().is_empty() {
                break;
            }
            if let Some((name, value)) = header.split_once(':') {
                if name.trim().eq_ignore_ascii_case("range") {
                    range = Some(value.trim().to_string());
                }
            }
        }
        Asked { path, range }
    }

    fn write_answer(mut stream: TcpStream, answer: Answer) {
        let (status, headers, body, length) = match answer {
            Answer::Whole(status, headers, body) => {
                let length = body.len();
                (status, headers, body, length)
            }
            Answer::Cut(body, after) => {
                let length = body.len();
                (200, Vec::new(), body[..after].to_vec(), length)
            }
        };
        let mut head = format!("HTTP/1.1 {status} Whatever\r\nContent-Length: {length}\r\nConnection: close\r\n");
        for (name, value) in headers {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        head.push_str("\r\n");
        stream.write_all(head.as_bytes()).ok();
        stream.write_all(&body).ok();
    }

    /// A made-up file of `size` bytes.
    pub fn made_up(size: usize) -> Vec<u8> {
        (0..size).map(|i| (i * 7 % 251) as u8).collect()
    }

    /// `bytes` as a file to fetch.
    pub fn wanted_as(bytes: &[u8]) -> Wanted {
        Wanted { name: "voices.bin", size: bytes.len() as u64, sha256: Box::leak(hex(&Sha256::digest(bytes)).into_boxed_str()) }
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("flow-say-fetch-{name}-{}", std::process::id()));
        fs::remove_dir_all(&folder).ok();
        folder
    }

    fn whole(body: &[u8]) -> Answer {
        Answer::Whole(200, Vec::new(), body.to_vec())
    }

    /// The rest of `body` from a `Range: bytes=<from>-`, as a 206.
    fn ranged(body: &[u8], range: Option<&str>) -> Answer {
        let Some(from) = range.and_then(|range| range.strip_prefix("bytes=")?.strip_suffix('-')?.parse::<usize>().ok()) else { return whole(body) };
        let headers = vec![("Content-Range".to_string(), format!("bytes {from}-{}/{}", body.len() - 1, body.len()))];
        Answer::Whole(206, headers, body[from..].to_vec())
    }

    #[test]
    fn files_come_from_githubs_release_or_a_local_server_standing_in() {
        assert_eq!(source_from(RELEASE, None).unwrap(), (RELEASE.to_string(), Hosts::GitHub));
        assert_eq!(source_from(RELEASE, Some("http://127.0.0.1:8000")).unwrap(), ("http://127.0.0.1:8000/".to_string(), Hosts::Local("127.0.0.1")));
        assert_eq!(source_from(RELEASE, Some("http://localhost:9/files/")).unwrap().1, Hosts::Local("localhost"));
        assert!(source_from(RELEASE, Some("http://example.com/")).is_err());
        assert!(source_from(RELEASE, Some("https://127.0.0.1/")).is_err());
        let lindera = crate::japanese::dictionary::RELEASE;
        assert_eq!(source_from(lindera, None).unwrap(), (lindera.to_string(), Hosts::GitHub));
        assert!(Hosts::GitHub.allow(&format!("{lindera}{}", crate::japanese::dictionary::ZIP.name)));
        assert_eq!((mb(MODEL.size), mb(VOICES.size), mb(MODEL.size + VOICES.size)), (326, 28, 354));
    }

    #[test]
    fn a_good_file_is_fetched_checked_and_put_in_place() {
        let body = made_up(200_000);
        let wanted = wanted_as(&body);
        let served = body.clone();
        let (base, _) = serve(move |_| whole(&served));
        let folder = folder("good");
        let mut last = (0, 0);
        let path = fetch(&wanted, &format!("{base}/voices.bin"), &folder, Hosts::Local("127.0.0.1"), &mut |have, all| last = (have, all)).unwrap();
        assert_eq!(fs::read(&path).unwrap(), body);
        assert_eq!(last, (200_000, 200_000));
        assert!(!part_of(&path).exists());
        assert!(is_here(&wanted, &folder));
        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_file_already_in_place_isnt_fetched_again() {
        let body = made_up(1000);
        let wanted = wanted_as(&body);
        let (base, asked) = serve(|_| Answer::Whole(500, Vec::new(), Vec::new()));
        let folder = folder("here");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(wanted.name), &body).unwrap();
        fetch(&wanted, &format!("{base}/voices.bin"), &folder, Hosts::Local("127.0.0.1"), &mut |_, _| {}).unwrap();
        assert!(asked.lock().unwrap().is_empty());
        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_file_of_the_wrong_size_is_deleted_and_reported() {
        let body = made_up(5000);
        let wanted = wanted_as(&body);
        let (base, _) = serve(|_| whole(&made_up(4000)));
        let folder = folder("size");
        let failed = fetch(&wanted, &format!("{base}/voices.bin"), &folder, Hosts::Local("127.0.0.1"), &mut |_, _| {}).unwrap_err();
        assert!(matches!(failed, Failed::Size { got: 4000, want: 5000 }), "{failed:?}");
        assert!(!folder.join("voices.bin").exists() && !folder.join("voices.bin.part").exists());
        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_file_whose_sha256_differs_is_deleted_and_reported() {
        let body = made_up(5000);
        let wanted = wanted_as(&body);
        let mut other = body.clone();
        other[2500] ^= 1;
        let (base, _) = serve(move |_| whole(&other));
        let folder = folder("sha");
        let failed = fetch(&wanted, &format!("{base}/voices.bin"), &folder, Hosts::Local("127.0.0.1"), &mut |_, _| {}).unwrap_err();
        assert!(matches!(failed, Failed::Sha256 { .. }), "{failed:?}");
        assert!(!folder.join("voices.bin").exists() && !folder.join("voices.bin.part").exists());
        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_part_left_behind_is_taken_up_from_its_end() {
        let body = made_up(300_000);
        let wanted = wanted_as(&body);
        let served = body.clone();
        let (base, asked) = serve(move |asked| ranged(&served, asked.range.as_deref()));
        let folder = folder("part");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("voices.bin.part"), &body[..123_456]).unwrap();
        let path = fetch(&wanted, &format!("{base}/voices.bin"), &folder, Hosts::Local("127.0.0.1"), &mut |_, _| {}).unwrap();
        assert_eq!(fs::read(path).unwrap(), body);
        assert_eq!(asked.lock().unwrap().as_slice(), [Asked { path: "/voices.bin".into(), range: Some("bytes=123456-".into()) }]);
        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn what_is_still_to_fetch_counts_a_part_as_fetched_and_a_file_in_place_as_done() {
        let folder = folder("still");
        fs::create_dir_all(&folder).unwrap();
        assert_eq!(still_to_fetch(&FILES, &folder), MODEL.size + VOICES.size);
        File::create(folder.join("voices-v1.0.bin.part")).unwrap().set_len(1000).unwrap();
        assert_eq!(still_to_fetch(&FILES, &folder), MODEL.size + VOICES.size - 1000);
        File::create(folder.join("kokoro-v1.0.onnx")).unwrap().set_len(MODEL.size).unwrap();
        assert!(is_here(&MODEL, &folder));
        assert_eq!(still_to_fetch(&FILES, &folder), VOICES.size - 1000);
        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_server_that_ignores_the_range_gives_the_whole_file_again() {
        let body = made_up(50_000);
        let wanted = wanted_as(&body);
        let served = body.clone();
        let (base, _) = serve(move |_| whole(&served));
        let folder = folder("ignored");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("voices.bin.part"), &body[..20_000]).unwrap();
        let path = fetch(&wanted, &format!("{base}/voices.bin"), &folder, Hosts::Local("127.0.0.1"), &mut |_, _| {}).unwrap();
        assert_eq!(fs::read(path).unwrap(), body);
        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_fetch_cut_off_keeps_its_part_to_go_on_from() {
        let body = made_up(100_000);
        let wanted = wanted_as(&body);
        let served = body.clone();
        let (base, _) = serve(move |asked| if asked.range.is_some() { ranged(&served, asked.range.as_deref()) } else { Answer::Cut(served.clone(), 40_000) });
        let folder = folder("cut");
        let url = format!("{base}/voices.bin");
        let failed = fetch(&wanted, &url, &folder, Hosts::Local("127.0.0.1"), &mut |_, _| {}).unwrap_err();
        assert!(matches!(failed, Failed::Short { got: 40_000, want: 100_000 }), "{failed:?}");
        assert_eq!(fs::metadata(folder.join("voices.bin.part")).unwrap().len(), 40_000);
        let path = fetch(&wanted, &url, &folder, Hosts::Local("127.0.0.1"), &mut |_, _| {}).unwrap();
        assert_eq!(fs::read(path).unwrap(), body);
        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_redirect_is_followed_on_the_same_host() {
        let body = made_up(10_000);
        let wanted = wanted_as(&body);
        let served = body.clone();
        let (base, asked) = serve(move |asked| match asked.path.as_str() {
            "/release/voices.bin" => Answer::Whole(302, vec![("Location".into(), "/storage/voices.bin?signed=1".into())], Vec::new()),
            _ => whole(&served),
        });
        let folder = folder("redirect");
        fetch(&wanted, &format!("{base}/release/voices.bin"), &folder, Hosts::Local("127.0.0.1"), &mut |_, _| {}).unwrap();
        assert_eq!(asked.lock().unwrap().last().unwrap().path, "/storage/voices.bin?signed=1");
        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_redirect_to_another_host_is_refused() {
        let wanted = wanted_as(&made_up(10));
        let (base, asked) = serve(|_| Answer::Whole(302, vec![("Location".into(), "http://example.com/voices.bin".into())], Vec::new()));
        let folder = folder("elsewhere");
        let failed = fetch(&wanted, &format!("{base}/voices.bin"), &folder, Hosts::Local("127.0.0.1"), &mut |_, _| {}).unwrap_err();
        assert!(matches!(&failed, Failed::Host(url) if url == "http://example.com/voices.bin"), "{failed:?}");
        assert_eq!(asked.lock().unwrap().len(), 1);
        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn only_githubs_own_hosts_over_https_are_allowed() {
        for url in ["https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0/voices-v1.0.bin", "https://release-assets.githubusercontent.com/github-production-release-asset/1?sig=x", "https://objects.GitHubUserContent.com/x", "https://github.com:443/x"] {
            assert!(Hosts::GitHub.allow(url), "{url}");
        }
        for url in ["http://github.com/x", "https://github.com.example.com/x", "https://examplegithubusercontent.com/x", "https://githubusercontent.com.example/x", "https://user@github.com/x", "https://github.com:8443/x", "ftp://github.com/x", "/x", ""] {
            assert!(!Hosts::GitHub.allow(url), "{url}");
        }
    }

    #[test]
    fn a_redirects_location_is_read_against_where_it_came_from() {
        let base = "https://github.com/a/b/c?x=1";
        assert_eq!(joined(base, "https://objects.githubusercontent.com/z"), "https://objects.githubusercontent.com/z");
        assert_eq!(joined(base, "//objects.githubusercontent.com/z"), "https://objects.githubusercontent.com/z");
        assert_eq!(joined(base, "/z?y=2"), "https://github.com/z?y=2");
        assert_eq!(joined(base, "d"), "https://github.com/a/b/d");
    }
}
