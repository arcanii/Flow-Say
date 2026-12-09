//! The packs flowapp installs beside flow-say (the design's "Packs"): apps
//! of data alone, each adding a finetune of Kokoro-82M with voices of its
//! own. A pack's version folder holds `pack.json` (its format, its model's
//! two files with where they're fetched from, their sizes and SHA-256s, the
//! vocabulary the model reads, and its voices, each with what reads its
//! text and a line to try it by) and `share/` (the data that reading
//! needs). Its model is fetched into `kokoro/` beside its versions, so an
//! upgrade keeps it and `flowapp remove` takes it. Packs are found where
//! flowapp's `installed.json` says they are (each app named `flow-say-…`),
//! or with `FLOW_SAY_HOME` in its `packs/`, a folder each with its
//! `kokoro/` inside. A pack in a format newer than this flow-say reads, or
//! one that can't be read, is left alone, and its voices aren't spoken.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde_json::Value;

use crate::fetch::{Hosts, Kokoro, Wanted};
use crate::place;
use crate::tokens::Vocabulary;

/// The `pack.json` format this flow-say reads.
pub const FORMAT: u64 = 1;

/// What reads a pack voice's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speaks {
    /// Kokoro v1.1-zh's Mandarin ([`crate::mandarin::v11`]), its words in
    /// Latin letters in espeak-ng's American English.
    MandarinV11,
    /// espeak-ng, in its language (`en-us` or `en-gb`).
    Espeak(&'static str),
}

impl Speaks {
    /// As `pack.json` names it: `zh-v1.1`, `en-us` or `en-gb`.
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "zh-v1.1" => Self::MandarinV11,
            "en-us" => Self::Espeak("en-us"),
            "en-gb" => Self::Espeak("en-gb"),
            _ => return None,
        })
    }

    /// As a locale, for `-v '?'`.
    pub fn locale(self) -> &'static str {
        match self {
            Self::MandarinV11 => "zh_CN",
            Self::Espeak("en-gb") => "en_GB",
            Self::Espeak(_) => "en_US",
        }
    }
}

/// A pack's voice.
#[derive(Debug, Clone, PartialEq)]
pub struct Voice {
    pub name: String,
    pub speaks: Speaks,
    /// The line it's tried by, in its language.
    pub line: String,
}

/// One of a pack's model's files, as `pack.json` gives it.
#[derive(Debug, Clone, PartialEq)]
struct File {
    name: String,
    size: u64,
    sha256: String,
}

impl File {
    fn wanted(&'static self) -> Wanted {
        Wanted { name: &self.name, size: self.size, sha256: &self.sha256 }
    }
}

/// A pack, as it was found.
#[derive(Debug, Clone, PartialEq)]
pub struct Pack {
    /// Its app's name, `flow-say-zh`.
    pub name: String,
    /// Its data.
    pub share: PathBuf,
    /// Where its model is fetched to.
    pub fetched_to: PathBuf,
    release: String,
    from: String,
    model: File,
    voices_file: File,
    vocabulary: Vocabulary,
    pub voices: Vec<Voice>,
}

impl Pack {
    /// Its model's files, to fetch and to load.
    pub fn kokoro(&'static self) -> Kokoro {
        Kokoro { folder: self.fetched_to.clone(), release: &self.release, from: &self.from, model: self.model.wanted(), voices: self.voices_file.wanted(), vocabulary: self.vocabulary }
    }

    /// Its voice `name`, in any case.
    pub fn voice(&self, name: &str) -> Option<&Voice> {
        self.voices.iter().find(|voice| voice.name.eq_ignore_ascii_case(name.trim()))
    }

    /// Reads `pack.json`'s `text`, for the pack `name` whose version's
    /// folder is `folder`, its model fetched to `fetched_to`. A voice that
    /// speaks what this flow-say can't read is left out.
    pub fn read(text: &str, name: &str, folder: &Path, fetched_to: PathBuf) -> Result<Self, String> {
        let json: Value = serde_json::from_str(text).map_err(|error| format!("not JSON: {error}"))?;
        match json.get("format").and_then(Value::as_u64) {
            Some(FORMAT) => {}
            Some(format) => return Err(format!("format {format}, which this flow-say doesn't read")),
            None => return Err("it has no format".into()),
        }
        if json.get("name").and_then(Value::as_str) != Some(name) {
            return Err(format!("it doesn't name itself {name}"));
        }
        let model = json.get("model").ok_or("it has no model")?;
        let release = model.get("from").and_then(Value::as_str).filter(|from| from.ends_with('/') && Hosts::GitHub.allow(from)).ok_or("its model isn't from GitHub over https")?;
        let vocabulary = model.get("vocabulary").and_then(Value::as_str).and_then(Vocabulary::named).ok_or("its model's vocabulary isn't one this flow-say has")?;
        let voices = json.get("voices").and_then(Value::as_array).ok_or("it has no voices")?;
        let voices = voices
            .iter()
            .filter_map(|voice| {
                let name = voice.get("name")?.as_str()?;
                let named = !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
                named.then_some(())?;
                Some(Voice { name: name.to_string(), speaks: Speaks::named(voice.get("speaks")?.as_str()?)?, line: voice.get("line")?.as_str()?.to_string() })
            })
            .collect();
        Ok(Self {
            name: name.to_string(),
            share: folder.join("share"),
            fetched_to,
            release: release.to_string(),
            from: said_from(release),
            model: file(model, "onnx")?,
            voices_file: file(model, "voices")?,
            vocabulary,
            voices,
        })
    }
}

/// The model's file `key` (`onnx` or `voices`): a plain name, its size,
/// and its SHA-256 in lower-case hex.
fn file(model: &Value, key: &str) -> Result<File, String> {
    let file = model.get(key).ok_or_else(|| format!("its model has no {key}"))?;
    let name = file.get("name").and_then(Value::as_str).filter(|name| place::plain_name(name)).ok_or_else(|| format!("its model's {key} has no plain name"))?;
    let size = file.get("size").and_then(Value::as_u64).ok_or_else(|| format!("{name} has no size"))?;
    let sha256 = file.get("sha256").and_then(Value::as_str).filter(|sha| sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))).ok_or_else(|| format!("{name} has no SHA-256"))?;
    Ok(File { name: name.to_string(), size, sha256: sha256.to_string() })
}

/// A release as it's said while fetching from it: a GitHub release's by
/// its repository's name, as v1.0's is "kokoro-onnx's release on GitHub".
fn said_from(release: &str) -> String {
    let path = release.split_once("://").map_or(release, |(_, rest)| rest);
    match path.split('/').collect::<Vec<_>>().as_slice() {
        ["github.com", _, repository, "releases", ..] => format!("{repository}'s release on GitHub"),
        _ => "GitHub".into(),
    }
}

/// Every pack found, read once. None in the unit tests, which take theirs
/// as they're given.
pub fn all() -> &'static [Pack] {
    static ALL: OnceLock<Vec<Pack>> = OnceLock::new();
    ALL.get_or_init(|| {
        if cfg!(test) {
            return Vec::new();
        }
        match std::env::var_os("FLOW_SAY_HOME").filter(|home| !home.is_empty()) {
            Some(home) => in_home(&PathBuf::from(home).join("packs")),
            None => installed(&place::apps_dir()),
        }
    })
}

/// The pack voice `name` names, in any case, with its pack: the first of
/// `packs` to have it.
pub fn voice(name: &str, packs: &'static [Pack]) -> Option<(&'static Pack, &'static Voice)> {
    packs.iter().find_map(|pack| Some((pack, pack.voice(name)?)))
}

/// Whether `name` is a pack's: `flow-say-` and more, in lower case.
fn is_packs(name: &str) -> bool {
    name.strip_prefix("flow-say-").is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
}

/// The packs in `packs` (`FLOW_SAY_HOME`'s), each a folder of its name
/// holding `pack.json`, `share/` and `kokoro/`, in the order of their names.
pub fn in_home(packs: &Path) -> Vec<Pack> {
    let Ok(entries) = fs::read_dir(packs) else { return Vec::new() };
    let mut names: Vec<String> = entries.filter_map(|entry| entry.ok()?.file_name().into_string().ok()).filter(|name| is_packs(name)).collect();
    names.sort();
    names
        .iter()
        .filter_map(|name| {
            let folder = packs.join(name);
            read_in(name, &folder, folder.join("kokoro")).ok()
        })
        .collect()
}

/// The packs flowapp's `installed.json` in `apps` names, each at the
/// version it says, its model fetched beside its versions, in the order
/// of their names.
pub fn installed(apps: &Path) -> Vec<Pack> {
    let Some(installed) = fs::read_to_string(apps.join("installed.json")).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok()) else { return Vec::new() };
    let Some(listed) = installed.get("apps").and_then(Value::as_object) else { return Vec::new() };
    let mut names: Vec<&String> = listed.keys().filter(|name| is_packs(name)).collect();
    names.sort();
    names
        .into_iter()
        .filter_map(|name| {
            let version = listed[name].get("version")?.as_str()?.trim();
            let ours = apps.join(name);
            place::plain_name(version).then(|| read_in(name, &ours.join(version), ours.join("kokoro")).ok())?
        })
        .collect()
}

/// The pack `name` in `folder`, from its `pack.json`.
fn read_in(name: &str, folder: &Path, fetched_to: PathBuf) -> Result<Pack, String> {
    let path = folder.join("pack.json");
    let text = fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    Pack::read(&text, name, folder, fetched_to).map_err(|why| format!("{}: {why}", path.display()))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// flow-say-zh's own `pack.json`, as carried in the repository.
    pub const ZH: &str = include_str!("../../packs/flow-say-zh/pack.json");

    /// flow-say-zh as found in `folder`, kept for the rest of the run.
    pub fn zh(folder: &Path) -> &'static [Pack] {
        let pack = Pack::read(ZH, "flow-say-zh", folder, folder.join("kokoro")).unwrap();
        Box::leak(vec![pack].into_boxed_slice())
    }

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("flow-say-packs-{name}-{}", std::process::id()));
        fs::remove_dir_all(&folder).ok();
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn flow_say_zhs_pack_has_v11s_model_and_its_103_voices() {
        let packs = zh(Path::new("/apps/flow-say-zh/0.1.0"));
        let pack = &packs[0];
        assert_eq!(pack.voices.len(), 103);
        assert_eq!(pack.voices.iter().filter(|voice| voice.speaks == Speaks::MandarinV11).count(), 100);
        assert_eq!(pack.voice("ZF_001").unwrap().line, "你好！我是一号。");
        assert_eq!(pack.voice("zm_100").unwrap().line, "你好！我是一百号。");
        assert_eq!(pack.voice("bf_vale").unwrap().speaks, Speaks::Espeak("en-gb"));
        assert_eq!(pack.voice("af_heart"), None);
        let kokoro = pack.kokoro();
        assert_eq!(kokoro.folder, Path::new("/apps/flow-say-zh/0.1.0/kokoro"));
        assert_eq!(kokoro.release, "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.1/");
        assert_eq!(kokoro.from, "kokoro-onnx's release on GitHub");
        assert_eq!((kokoro.model.name, kokoro.model.size), ("kokoro-v1.1-zh.onnx", 325_506_167));
        assert_eq!((kokoro.voices.name, kokoro.voices.size), ("voices-v1.1-zh.bin", 53_815_880));
        assert_eq!(kokoro.vocabulary, Vocabulary::V11Zh);
        assert_eq!(pack.share, Path::new("/apps/flow-say-zh/0.1.0/share"));
    }

    #[test]
    fn a_newer_format_or_a_model_from_elsewhere_isnt_read() {
        let folder = Path::new("/p");
        let read = |text: &str| Pack::read(text, "flow-say-zh", folder, folder.join("kokoro"));
        assert!(read(&ZH.replace("\"format\": 1", "\"format\": 2")).unwrap_err().contains("format 2"));
        assert!(read(&ZH.replace("https://github.com/", "https://example.com/")).is_err());
        assert!(read(&ZH.replace("https://github.com/", "http://github.com/")).is_err());
        assert!(read(&ZH.replace("\"kokoro-v1.1-zh.onnx\"", "\"../kokoro-v1.1-zh.onnx\"")).is_err());
        assert!(read(&ZH.replace("\"v1.1-zh\"", "\"v9\"")).is_err());
        assert!(Pack::read(ZH, "flow-say-de", folder, folder.join("kokoro")).is_err());
        // A voice speaking what it can't read is left out; the rest stay.
        let fewer = read(&ZH.replace("\"speaks\": \"en-gb\"", "\"speaks\": \"de\"")).unwrap();
        assert_eq!(fewer.voices.len(), 102);
        assert_eq!(said_from("https://objects.githubusercontent.com/assets/"), "GitHub");
    }

    #[test]
    fn packs_are_found_where_installed_json_says_or_in_flow_say_homes_packs() {
        let apps = scratch("installed");
        let version = apps.join("flow-say-zh").join("0.1.0");
        fs::create_dir_all(&version).unwrap();
        fs::write(version.join("pack.json"), ZH).unwrap();
        let json = r#"{"apps": {"flow-say": {"version": "0.2.0"}, "flow-say-zh": {"version": "0.1.0"}, "flow-say-xx": {"version": "1.0"}, "flow-utils": {"version": "0.5.2"}}}"#;
        fs::write(apps.join("installed.json"), json).unwrap();
        let found = installed(&apps);
        assert_eq!(found.iter().map(|pack| pack.name.as_str()).collect::<Vec<_>>(), ["flow-say-zh"], "a pack that isn't there is left out");
        assert_eq!(found[0].share, version.join("share"));
        assert_eq!(found[0].fetched_to, apps.join("flow-say-zh").join("kokoro"));
        fs::write(apps.join("installed.json"), json.replace("\"0.1.0\"", "\"..\"")).unwrap();
        assert!(installed(&apps).is_empty(), "a version that climbs out isn't followed");

        let home = scratch("home");
        let pack = home.join("packs").join("flow-say-zh");
        fs::create_dir_all(&pack).unwrap();
        fs::write(pack.join("pack.json"), ZH).unwrap();
        fs::create_dir_all(home.join("packs").join("not-a-pack")).unwrap();
        let found = in_home(&home.join("packs"));
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].share.clone(), found[0].fetched_to.clone()), (pack.join("share"), pack.join("kokoro")));
        fs::remove_dir_all(&apps).ok();
        fs::remove_dir_all(&home).ok();
    }
}
