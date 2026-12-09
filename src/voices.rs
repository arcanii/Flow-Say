//! Kokoro's voices: all 54 spoken, each with its language, and the
//! installed packs' ([`crate::packs`]), blends of them
//! (`af_heart+af_nicole`, `af_heart:70+af_nicole:30`, all of one model's),
//! and the reading of the voices a blend names from `voices-v1.0.bin`, or
//! from a pack's own voices file, laid out the same. That file is a NumPy
//! `.npz`, a zip of 54 `.npy` arrays, stored, not deflated, each `<f4`
//! 510 × 1 × 256: a style for each length of run from 1 to 510 tokens.
//! It's read with no crate, the zip's central directory first
//! ([`crate::zip`]), then only the arrays asked for, their headers and
//! their floats. A blend's style is each voice's row times its share,
//! summed, as Kokoro's own `KPipeline` averages voices given with commas.

use std::fmt;
use std::io;
use std::path::Path;

use crate::packs::{self, Pack};
use crate::zip::{u16_at, u32_at, Zip};

/// Styles in a voice, one for each length of run.
pub const ROWS: usize = 510;
/// Floats in a style.
pub const WIDTH: usize = 256;

/// A language Kokoro speaks: seven through espeak-ng's phonemes, and
/// Japanese and Mandarin through Flow-Say's own ([`crate::japanese`],
/// [`crate::mandarin`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    AmericanEnglish,
    BritishEnglish,
    Spanish,
    French,
    Hindi,
    Italian,
    Japanese,
    BrazilianPortuguese,
    Mandarin,
}

impl Language {
    /// The language a voice speaks, by its name's first letter, as Kokoro
    /// names them.
    pub fn of(voice: &str) -> Option<Self> {
        Some(match voice.chars().next()? {
            'a' => Self::AmericanEnglish,
            'b' => Self::BritishEnglish,
            'e' => Self::Spanish,
            'f' => Self::French,
            'h' => Self::Hindi,
            'i' => Self::Italian,
            'j' => Self::Japanese,
            'p' => Self::BrazilianPortuguese,
            'z' => Self::Mandarin,
            _ => return None,
        })
    }

    /// espeak-ng's name for it, as kokoro-onnx gives it; none for
    /// Japanese and Mandarin, whose phonemes are Flow-Say's own.
    pub fn espeak(self) -> Option<&'static str> {
        Some(match self {
            Self::AmericanEnglish => "en-us",
            Self::BritishEnglish => "en-gb",
            Self::Spanish => "es",
            Self::French => "fr-fr",
            Self::Hindi => "hi",
            Self::Italian => "it",
            Self::Japanese | Self::Mandarin => return None,
            Self::BrazilianPortuguese => "pt-br",
        })
    }

    /// As a locale, for `-v '?'`.
    pub fn locale(self) -> &'static str {
        match self {
            Self::AmericanEnglish => "en_US",
            Self::BritishEnglish => "en_GB",
            Self::Spanish => "es_ES",
            Self::French => "fr_FR",
            Self::Hindi => "hi_IN",
            Self::Italian => "it_IT",
            Self::Japanese => "ja_JP",
            Self::BrazilianPortuguese => "pt_BR",
            Self::Mandarin => "zh_CN",
        }
    }

    /// A line to try a voice by, in its language, as the Mac's `say -v '?'`
    /// gives each of its own: `Hello! My name is Heart.`
    pub fn hello(self, called: &str) -> String {
        match self {
            Self::AmericanEnglish | Self::BritishEnglish => format!("Hello! My name is {called}."),
            Self::Spanish => format!("¡Hola! Me llamo {called}."),
            Self::French => format!("Bonjour, je m’appelle {called}."),
            Self::Hindi => format!("नमस्ते, मेरा नाम {called} है।"),
            Self::Italian => format!("Ciao! Mi chiamo {called}."),
            // As the Mac's Kyoko says hers.
            Self::Japanese => format!("こんにちは、私の名前は{called}です。"),
            Self::BrazilianPortuguese => format!("Olá, meu nome é {called}."),
            // As the Mac's Chinese voices say theirs.
            Self::Mandarin => format!("你好！我叫{called}。"),
        }
    }
}

/// The voices spoken: all of `voices-v1.0.bin`'s, in the seven languages
/// espeak-ng gives Kokoro its phonemes for, in Japanese and in Mandarin.
pub const SPOKEN: [&str; 54] = [
    "af_alloy", "af_aoede", "af_bella", "af_heart", "af_jessica", "af_kore", "af_nicole", "af_nova", "af_river", "af_sarah", "af_sky",
    "am_adam", "am_echo", "am_eric", "am_fenrir", "am_liam", "am_michael", "am_onyx", "am_puck", "am_santa",
    "bf_alice", "bf_emma", "bf_isabella", "bf_lily", "bm_daniel", "bm_fable", "bm_george", "bm_lewis",
    "ef_dora", "em_alex", "em_santa",
    "ff_siwis",
    "hf_alpha", "hf_beta", "hm_omega", "hm_psi",
    "if_sara", "im_nicola",
    "jf_alpha", "jf_gongitsune", "jf_nezumi", "jf_tebukuro", "jm_kumo",
    "pf_dora", "pm_alex", "pm_santa",
    "zf_xiaobei", "zf_xiaoni", "zf_xiaoxiao", "zf_xiaoyi", "zm_yunjian", "zm_yunxi", "zm_yunxia", "zm_yunyang",
];

/// Kokoro's own default, and its best graded: spoken until a person picks
/// one of their own.
pub const DEFAULT: &str = "af_heart";

/// The voice `name` names, in any case, if it's one of v1.0's that's
/// spoken.
pub fn spoken(name: &str) -> Option<&'static str> {
    SPOKEN.iter().copied().find(|voice| voice.eq_ignore_ascii_case(name.trim()))
}

/// The voice `name` names, in any case, if it's v1.0's or an installed
/// pack's.
pub fn known(name: &str) -> Option<&'static str> {
    spoken(name).or_else(|| packs::voice(name, packs::all()).map(|(_, voice)| voice.name.as_str()))
}

/// What a voice calls itself in its line: its name after the `_`, with a
/// capital (`Heart`), or for the Hindi ones in Devanagari, since espeak-ng
/// reads a word in Latin letters there as English, for the Japanese ones in
/// katakana, which Japanese is read in, and for the Mandarin ones in the
/// characters of the Azure voices Kokoro's were made after, since Mandarin
/// reads a word in Latin letters as English too.
pub fn called(voice: &str) -> String {
    match voice {
        "zf_xiaobei" => "晓北".into(),
        "zf_xiaoni" => "晓妮".into(),
        "zf_xiaoxiao" => "晓晓".into(),
        "zf_xiaoyi" => "晓伊".into(),
        "zm_yunjian" => "云健".into(),
        "zm_yunxi" => "云希".into(),
        "zm_yunxia" => "云夏".into(),
        "zm_yunyang" => "云扬".into(),
        "hf_alpha" => "अल्फ़ा".into(),
        "hf_beta" => "बीटा".into(),
        "hm_omega" => "ओमेगा".into(),
        "hm_psi" => "साई".into(),
        "jf_alpha" => "アルファ".into(),
        "jf_gongitsune" => "ゴンギツネ".into(),
        "jf_nezumi" => "ネズミ".into(),
        "jf_tebukuro" => "テブクロ".into(),
        "jm_kumo" => "クモ".into(),
        _ => {
            let name = voice.split_once('_').map_or(voice, |(_, name)| name);
            let mut letters = name.chars();
            letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
        }
    }
}

/// `-v '?'`'s lines: each voice spoken, its language as a locale, and a
/// line to try it by, laid out as the Mac's `say` lays its own out, v1.0's
/// first and then each installed pack's. The names are carried in the
/// program and the packs' `pack.json`, so they're listed before any model
/// is fetched.
pub fn listed() -> String {
    listed_with(packs::all())
}

/// [`listed`], with `packs` installed.
pub fn listed_with(packs: &[Pack]) -> String {
    let mut lines = Vec::new();
    for voice in SPOKEN {
        let Some(language) = Language::of(voice) else { continue };
        lines.push(format!("{voice:<19} {:<8} # {}", language.locale(), language.hello(&called(voice))));
    }
    for voice in packs.iter().flat_map(|pack| &pack.voices).filter(|voice| spoken(&voice.name).is_none()) {
        lines.push(format!("{:<19} {:<8} # {}", voice.name, voice.speaks.locale(), voice.line));
    }
    lines.join("\n")
}

/// A voice asked for with `-v` (or a person's own): one of Kokoro's, or a
/// blend of several, each with its share of the whole, all of one model's.
/// One voice is a blend of one, with all of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Blend {
    /// Each voice once, in the order first named, its shares summing to 1.
    pub parts: Vec<(&'static str, f32)>,
    /// The pack whose model speaks it, or none for v1.0's.
    pub pack: Option<&'static Pack>,
}

impl Blend {
    /// Reads `-v`'s voice: names joined by `+`, each with `:share` or
    /// without, for equal parts. A share is any number above nothing, taken
    /// as a part of their sum, so `70` and `30` read as percentages. A voice
    /// named twice has the shares of both. A voice is v1.0's or an
    /// installed pack's, and a blend is of one model's voices.
    pub fn read(asked: &str) -> Result<Self, String> {
        Self::read_among(asked, packs::all())
    }

    /// [`read`](Self::read), with `packs` installed.
    pub fn read_among(asked: &str, packs: &'static [Pack]) -> Result<Self, String> {
        let mut parts: Vec<(&'static str, f32)> = Vec::new();
        let mut model: Option<(&'static str, Option<&'static Pack>)> = None;
        for part in asked.split('+') {
            let (name, share) = match part.split_once(':') {
                Some((name, share)) => (name.trim(), Some(share.trim())),
                None => (part.trim(), None),
            };
            if name.is_empty() {
                return Err(format!("{asked}: a blend names a voice on each side of each +"));
            }
            let (voice, pack) = match spoken(name) {
                Some(voice) => (voice, None),
                None => packs::voice(name, packs).map(|(pack, voice)| (voice.name.as_str(), Some(pack))).ok_or_else(|| format!("{name}: not one of the voices it speaks (say -v '?' lists them)"))?,
            };
            match model {
                None => model = Some((voice, pack)),
                Some((first, theirs)) if theirs.map(|pack| &pack.name) != pack.map(|pack| &pack.name) => {
                    let whose = |pack: Option<&Pack>| pack.map_or_else(|| "Kokoro v1.0's".to_string(), |pack| format!("{}'s", pack.name));
                    return Err(format!("{asked}: a blend is of one model's voices, and {first} is {}, {voice} {}", whose(theirs), whose(pack)));
                }
                Some(_) => {}
            }
            let share = match share {
                None => 1.0,
                Some(share) => share.parse::<f32>().ok().filter(|share| share.is_finite() && *share > 0.0).ok_or_else(|| format!("{name}:{share}: a share is a number above nothing"))?,
            };
            match parts.iter_mut().find(|(named, _)| *named == voice) {
                Some((_, before)) => *before += share,
                None => parts.push((voice, share)),
            }
        }
        let sum: f32 = parts.iter().map(|(_, share)| share).sum();
        for (_, share) in &mut parts {
            *share /= sum;
        }
        Ok(Self { parts, pack: model.and_then(|(_, pack)| pack) })
    }

    /// What reads a pack's blend's text: its first voice's. None for
    /// v1.0's.
    pub fn speaks(&self) -> Option<packs::Speaks> {
        Some(self.pack?.voice(self.parts[0].0)?.speaks)
    }

    /// The language a v1.0 blend speaks: the first voice named's.
    pub fn language(&self) -> Language {
        Language::of(self.parts[0].0).expect("every voice spoken has its language")
    }
}

/// A voice's styles, a row for each length of run.
#[derive(Debug, Clone, PartialEq)]
pub struct Voice {
    rows: Vec<f32>,
}

impl Voice {
    /// The style for a run of `tokens` tokens: row n − 1, as Kokoro's own
    /// pipeline and kokoro-onnx take it.
    pub fn style(&self, tokens: usize) -> &[f32] {
        let row = tokens.clamp(1, ROWS) - 1;
        &self.rows[row * WIDTH..(row + 1) * WIDTH]
    }
}

/// Why a voice couldn't be read.
#[derive(Debug, Clone, PartialEq)]
pub struct Unreadable(pub String);

impl fmt::Display for Unreadable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<io::Error> for Unreadable {
    fn from(error: io::Error) -> Self {
        Self(error.to_string())
    }
}

/// Reads the voices `blend` names from the `.npz` at `path`, and only
/// those, as one voice: each row the voices' rows times their shares,
/// summed. One voice is read as it is.
pub fn read(path: &Path, blend: &Blend) -> Result<Voice, Unreadable> {
    let mut npz = Npz::open(path)?;
    let mut rows = vec![0.0; ROWS * WIDTH];
    for &(name, share) in &blend.parts {
        let array = npz.array(name)?;
        if !matches!(array.shape.as_slice(), [ROWS, 1, WIDTH] | [ROWS, WIDTH]) {
            return Err(Unreadable(format!("{name} is {:?}, not {ROWS} × 1 × {WIDTH}", array.shape)));
        }
        if blend.parts.len() == 1 {
            return Ok(Voice { rows: array.values });
        }
        for (row, value) in rows.iter_mut().zip(array.values) {
            *row += value * share;
        }
    }
    Ok(Voice { rows })
}

/// A `.npz`'s arrays, found by its zip's central directory ([`crate::zip`]).
pub struct Npz {
    zip: Zip,
}

/// An `.npy` array of little-endian 32-bit floats in C's order.
#[derive(Debug, Clone, PartialEq)]
pub struct Array {
    pub shape: Vec<usize>,
    pub values: Vec<f32>,
}

impl Npz {
    pub fn open(path: &Path) -> Result<Self, Unreadable> {
        Ok(Self { zip: Zip::open(path).map_err(Unreadable)? })
    }

    /// The arrays' names, without `.npy`.
    pub fn names(&self) -> Vec<&str> {
        self.zip.entries.iter().map(|entry| entry.name.strip_suffix(".npy").unwrap_or(&entry.name)).collect()
    }

    /// The array `name` (without `.npy`), which is stored, not deflated.
    pub fn array(&mut self, name: &str) -> Result<Array, Unreadable> {
        let entry = self.zip.entry(&format!("{name}.npy")).cloned().ok_or_else(|| Unreadable(format!("it has no {name}")))?;
        let bytes = self.zip.stored(&entry).map_err(Unreadable)?;
        npy(&bytes).map_err(|why| Unreadable(format!("{name}: {why}")))
    }
}

/// An `.npy`'s array: its header (version 1, 2 or 3) read for its type,
/// order and shape, then its floats.
fn npy(bytes: &[u8]) -> Result<Array, String> {
    if !bytes.starts_with(b"\x93NUMPY") || bytes.len() < 10 {
        return Err("not an .npy".into());
    }
    let (length, start) = match bytes[6] {
        1 => (usize::from(u16_at(bytes, 8)), 10),
        2 | 3 if bytes.len() >= 12 => (u32_at(bytes, 8) as usize, 12),
        version => return Err(format!(".npy version {version}")),
    };
    let header = bytes.get(start..start + length).ok_or("its header runs past it")?;
    let header = String::from_utf8_lossy(header);
    let descr = quoted_after(&header, "descr").ok_or("its header has no type")?;
    if descr != "<f4" {
        return Err(format!("its type is {descr}, not <f4"));
    }
    if value_after(&header, "fortran_order").is_none_or(|order| !order.starts_with("False")) {
        return Err("it isn't in C's order".into());
    }
    let shape = value_after(&header, "shape").and_then(|shape| {
        let inside = shape.strip_prefix('(')?.split(')').next()?;
        inside.split(',').map(str::trim).filter(|dim| !dim.is_empty()).map(|dim| dim.parse::<usize>().ok()).collect::<Option<Vec<usize>>>()
    });
    let shape = shape.ok_or("its header has no shape")?;
    let data = &bytes[start + length..];
    let count = shape.iter().try_fold(1usize, |all, &dim| all.checked_mul(dim)).ok_or("its shape is too big")?;
    if data.len() != count * 4 {
        return Err(format!("{} bytes of floats, not the {} its shape {shape:?} takes", data.len(), count * 4));
    }
    let values = data.as_chunks::<4>().0.iter().map(|float| f32::from_le_bytes(*float)).collect();
    Ok(Array { shape, values })
}

/// What follows `'key':` in an `.npy` header, its spaces skipped.
fn value_after<'a>(header: &'a str, key: &str) -> Option<&'a str> {
    let at = header.find(&format!("'{key}':")).or_else(|| header.find(&format!("\"{key}\":")))?;
    Some(header[at + key.len() + 3..].trim_start())
}

/// The quoted string following `'key':`.
fn quoted_after(header: &str, key: &str) -> Option<String> {
    let value = value_after(header, key)?;
    let quote = value.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    Some(value[1..].split(quote).next()?.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// An `.npy` of `values` in `shape`, as NumPy writes version 1.
    fn npy_of(shape: &[usize], values: &[f32], descr: &str) -> Vec<u8> {
        let dims: Vec<String> = shape.iter().map(usize::to_string).collect();
        let shape = if dims.len() == 1 { format!("({},)", dims[0]) } else { format!("({})", dims.join(", ")) };
        let mut header = format!("{{'descr': '{descr}', 'fortran_order': False, 'shape': {shape}, }}");
        while (10 + header.len() + 1) % 64 != 0 {
            header.push(' ');
        }
        header.push('\n');
        let mut bytes = b"\x93NUMPY\x01\x00".to_vec();
        bytes.extend((header.len() as u16).to_le_bytes());
        bytes.extend(header.as_bytes());
        for value in values {
            bytes.extend(value.to_le_bytes());
        }
        bytes
    }

    /// A zip of `files`, stored, as NumPy's `savez` writes one: each local
    /// header with ZIP64's sizes (all ones, and the real ones in its extra
    /// field), the central directory with the real ones. With `method`, each
    /// says it's compressed that way, though it isn't.
    fn zip_of(files: &[(&str, Vec<u8>)], method: u16) -> Vec<u8> {
        let mut zip = Vec::new();
        let mut directory = Vec::new();
        for (name, data) in files {
            let offset = zip.len() as u32;
            let size = data.len() as u32;
            zip.extend(b"PK\x03\x04");
            zip.extend(45u16.to_le_bytes());
            zip.extend(0u16.to_le_bytes());
            zip.extend(method.to_le_bytes());
            zip.extend([0; 4]);
            zip.extend(0u32.to_le_bytes());
            zip.extend(0xFFFF_FFFFu32.to_le_bytes());
            zip.extend(0xFFFF_FFFFu32.to_le_bytes());
            zip.extend((name.len() as u16).to_le_bytes());
            zip.extend(20u16.to_le_bytes());
            zip.extend(name.as_bytes());
            zip.extend(1u16.to_le_bytes());
            zip.extend(16u16.to_le_bytes());
            zip.extend(u64::from(size).to_le_bytes());
            zip.extend(u64::from(size).to_le_bytes());
            zip.extend(data);

            directory.extend(b"PK\x01\x02");
            directory.extend(45u16.to_le_bytes());
            directory.extend(45u16.to_le_bytes());
            directory.extend(0u16.to_le_bytes());
            directory.extend(method.to_le_bytes());
            directory.extend([0; 4]);
            directory.extend(0u32.to_le_bytes());
            directory.extend(size.to_le_bytes());
            directory.extend(size.to_le_bytes());
            directory.extend((name.len() as u16).to_le_bytes());
            directory.extend([0; 4]);
            directory.extend([0; 8]);
            directory.extend(offset.to_le_bytes());
            directory.extend(name.as_bytes());
        }
        let offset = zip.len() as u32;
        zip.extend(&directory);
        zip.extend(b"PK\x05\x06");
        zip.extend([0; 4]);
        zip.extend((files.len() as u16).to_le_bytes());
        zip.extend((files.len() as u16).to_le_bytes());
        zip.extend((directory.len() as u32).to_le_bytes());
        zip.extend(offset.to_le_bytes());
        zip.extend(0u16.to_le_bytes());
        zip
    }

    fn written(name: &str, bytes: &[u8]) -> PathBuf {
        let path = std::env::temp_dir().join(format!("flow-say-voices-{name}-{}.npz", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        path
    }

    /// One voice, whole, by any name, for the made-up files.
    fn one(name: &'static str) -> Blend {
        Blend { parts: vec![(name, 1.0)], pack: None }
    }

    /// A made-up voice whose every style begins with its row's number.
    fn made_up_voice() -> Vec<f32> {
        (0..ROWS * WIDTH).map(|i| if i % WIDTH == 0 { (i / WIDTH) as f32 } else { 0.5 }).collect()
    }

    #[test]
    fn a_voice_is_read_from_a_stored_npz_and_its_style_is_row_n_less_one() {
        let path = written("voice", &zip_of(&[("am_adam.npy", npy_of(&[2], &[1.0, 2.0], "<f4")), ("af_heart.npy", npy_of(&[ROWS, 1, WIDTH], &made_up_voice(), "<f4"))], 0));
        let voice = read(&path, &one("af_heart")).unwrap();
        assert_eq!(voice.style(1)[0], 0.0);
        assert_eq!(voice.style(30)[..2], [29.0, 0.5]);
        assert_eq!(voice.style(510)[0], 509.0);
        assert_eq!(voice.style(0), voice.style(1), "a run is never empty, but if it were it'd be the first");
        assert_eq!(voice.style(9999), voice.style(510));
        assert_eq!(voice.style(7).len(), WIDTH);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn an_npz_names_its_arrays_and_reads_any_of_them() {
        let path = written("names", &zip_of(&[("a.npy", npy_of(&[3], &[1.0, -2.5, 3.25], "<f4")), ("b.npy", npy_of(&[1, 2], &[0.0, 7.0], "<f4"))], 0));
        let mut npz = Npz::open(&path).unwrap();
        assert_eq!(npz.names(), ["a", "b"]);
        assert_eq!(npz.array("b").unwrap(), Array { shape: vec![1, 2], values: vec![0.0, 7.0] });
        assert_eq!(npz.array("a").unwrap(), Array { shape: vec![3], values: vec![1.0, -2.5, 3.25] });
        assert_eq!(npz.array("c"), Err(Unreadable("it has no c".into())));
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn what_isnt_a_voice_is_refused_with_why() {
        let path = written("refused", &zip_of(&[("short.npy", npy_of(&[2, 1, WIDTH], &vec![0.0; 2 * WIDTH], "<f4")), ("doubles.npy", npy_of(&[1], &[0.0, 0.0], "<f8"))], 0));
        assert!(read(&path, &one("short")).unwrap_err().0.contains("not 510 × 1 × 256"));
        assert!(read(&path, &one("doubles")).unwrap_err().0.contains("<f8, not <f4"));
        std::fs::remove_file(&path).ok();
        let path = written("deflated", &zip_of(&[("a.npy", npy_of(&[1], &[1.0], "<f4"))], 8));
        assert!(read(&path, &one("a")).unwrap_err().0.contains("compressed (method 8)"));
        std::fs::remove_file(&path).ok();
        let path = written("not-a-zip", b"just some bytes, nothing more, and not a zip at all");
        assert!(Npz::open(&path).is_err());
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn the_voices_spoken_are_named_in_any_case_and_each_has_its_language() {
        assert_eq!(spoken("AF_Heart"), Some("af_heart"));
        assert_eq!(spoken("Samantha"), None);
        assert_eq!(spoken("JF_Alpha"), Some("jf_alpha"));
        assert_eq!(spoken("ZF_Xiaobei"), Some("zf_xiaobei"));
        assert!(SPOKEN.iter().all(|voice| Language::of(voice).is_some()));
        assert_eq!(SPOKEN.iter().filter(|voice| Language::of(voice) == Some(Language::Mandarin)).count(), 8);
        assert_eq!(Language::of("zm_yunxi").map(Language::espeak), Some(None), "Mandarin's phonemes are Flow-Say's own");
        assert_eq!(SPOKEN.iter().filter(|voice| Language::of(voice) == Some(Language::AmericanEnglish)).count(), 20);
        assert_eq!(Language::of("bm_george").and_then(Language::espeak), Some("en-gb"));
        assert_eq!(SPOKEN.iter().filter(|voice| Language::of(voice) == Some(Language::Japanese)).count(), 5);
        assert_eq!(Language::of("jm_kumo").map(Language::espeak), Some(None), "Japanese's phonemes are Flow-Say's own");
        assert_eq!(Language::of("pf_dora").map(Language::locale), Some("pt_BR"));
        assert_eq!(spoken(DEFAULT), Some(DEFAULT));
    }

    #[test]
    fn the_voices_are_listed_a_line_each_as_the_macs_say_lists_its_own() {
        let listed = listed();
        let lines: Vec<&str> = listed.lines().collect();
        assert_eq!(lines.len(), 54);
        assert_eq!(lines[0], "af_alloy            en_US    # Hello! My name is Alloy.");
        assert!(lines.contains(&"af_heart            en_US    # Hello! My name is Heart."), "the design's own example");
        for line in ["bm_george           en_GB    # Hello! My name is George.", "em_santa            es_ES    # ¡Hola! Me llamo Santa.", "ff_siwis            fr_FR    # Bonjour, je m’appelle Siwis.", "hm_psi              hi_IN    # नमस्ते, मेरा नाम साई है।", "im_nicola           it_IT    # Ciao! Mi chiamo Nicola.", "jf_alpha            ja_JP    # こんにちは、私の名前はアルファです。", "jm_kumo             ja_JP    # こんにちは、私の名前はクモです。", "pf_dora             pt_BR    # Olá, meu nome é Dora.", "zf_xiaoxiao         zh_CN    # 你好！我叫晓晓。", "zm_yunyang          zh_CN    # 你好！我叫云扬。"] {
            assert!(lines.contains(&line), "{line}");
        }
        assert!(lines.iter().all(|line| line.chars().position(|c| c == '#') == Some(29)), "the Mac's columns, counted in characters");
    }

    #[test]
    fn a_voice_calls_itself_by_its_name_in_its_languages_own_script_where_it_has_one() {
        assert_eq!(called("af_heart"), "Heart");
        assert_eq!(called("am_fenrir"), "Fenrir");
        assert_eq!(called("hf_alpha"), "अल्फ़ा");
        for voice in SPOKEN {
            let called = called(voice);
            assert!(!called.is_empty(), "{voice}");
            if matches!(Language::of(voice), Some(Language::Hindi | Language::Japanese | Language::Mandarin)) {
                assert!(!called.chars().any(|c| c.is_ascii_alphabetic()), "{voice}: {called} isn't in its language's own script");
            }
        }
    }

    fn shares(asked: &str) -> Vec<(&'static str, f32)> {
        Blend::read(asked).unwrap().parts.into_iter().map(|(voice, share)| (voice, (share * 1000.0).round() / 1000.0)).collect()
    }

    #[test]
    fn a_blend_without_shares_is_equal_parts() {
        assert_eq!(shares("af_heart+af_nicole"), [("af_heart", 0.5), ("af_nicole", 0.5)]);
        assert_eq!(shares("af_heart + AM_Adam + bf_emma"), [("af_heart", 0.333), ("am_adam", 0.333), ("bf_emma", 0.333)]);
        assert_eq!(shares("af_heart"), [("af_heart", 1.0)], "one voice is a blend of one");
    }

    #[test]
    fn a_blends_shares_are_parts_of_their_sum() {
        assert_eq!(shares("af_heart:70+af_nicole:30"), [("af_heart", 0.7), ("af_nicole", 0.3)]);
        assert_eq!(shares("af_heart:3+af_nicole:1"), [("af_heart", 0.75), ("af_nicole", 0.25)]);
        assert_eq!(shares("af_heart:0.25+af_nicole:0.75"), [("af_heart", 0.25), ("af_nicole", 0.75)], "shares that sum to one stay as they are");
        assert_eq!(shares("af_heart:2+af_nicole"), [("af_heart", 0.667), ("af_nicole", 0.333)], "a voice without a share has 1");
        assert_eq!(shares("af_heart+af_nicole+af_heart"), [("af_heart", 0.667), ("af_nicole", 0.333)], "a voice named twice has both shares");
    }

    #[test]
    fn a_blend_naming_a_voice_it_doesnt_have_or_a_wrong_share_is_refused() {
        assert_eq!(Blend::read("af_heart+Samantha"), Err("Samantha: not one of the voices it speaks (say -v '?' lists them)".into()));
        assert_eq!(Blend::read("af_heart+zf_xiaobeii"), Err("zf_xiaobeii: not one of the voices it speaks (say -v '?' lists them)".into()));
        for asked in ["af_heart:0", "af_heart:-1", "af_heart:x", "af_heart:", "af_heart:inf+af_nicole", "af_heart:NaN"] {
            assert!(Blend::read(asked).unwrap_err().contains("a share is a number above nothing"), "{asked}");
        }
        for asked in ["af_heart+", "+af_heart", "+", "", ":50"] {
            assert!(Blend::read(asked).is_err(), "{asked}");
        }
    }

    #[test]
    fn a_packs_voices_are_listed_after_v10s_and_a_blend_of_them_is_its_models() {
        let packs = crate::packs::tests::zh(Path::new("/apps/flow-say-zh/0.1.0"));
        let listed = listed_with(packs);
        let lines: Vec<&str> = listed.lines().collect();
        assert_eq!(lines.len(), 54 + 103);
        assert_eq!(lines[54], "af_maple            en_US    # Hello! My name is Maple.");
        assert!(lines.contains(&"zf_001              zh_CN    # 你好！我是一号。"));
        assert!(lines.contains(&"bf_vale             en_GB    # Hello! My name is Vale."));
        let blend = Blend::read_among("ZF_001:3+zm_010", packs).unwrap();
        assert_eq!(blend.parts, [("zf_001", 0.75), ("zm_010", 0.25)]);
        assert_eq!(blend.pack.map(|pack| pack.name.as_str()), Some("flow-say-zh"));
        assert_eq!(blend.speaks(), Some(crate::packs::Speaks::MandarinV11));
        assert_eq!(Blend::read_among("bf_vale", packs).unwrap().speaks(), Some(crate::packs::Speaks::Espeak("en-gb")));
        let v10 = Blend::read_among("af_heart", packs).unwrap();
        assert_eq!((v10.pack, v10.speaks()), (None, None));
        assert_eq!(Blend::read_among("af_heart+zf_001", packs), Err("af_heart+zf_001: a blend is of one model's voices, and af_heart is Kokoro v1.0's, zf_001 flow-say-zh's".into()));
        assert!(Blend::read_among("zf_001", &[]).is_err(), "without the pack, its voices aren't spoken");
    }

    #[test]
    fn a_blend_speaks_the_language_of_the_voice_named_first() {
        assert_eq!(Blend::read("bf_emma+af_heart").unwrap().language(), Language::BritishEnglish);
        assert_eq!(Blend::read("af_heart:10+bf_emma:90").unwrap().language(), Language::AmericanEnglish);
        assert_eq!(Blend::read("ff_siwis").unwrap().language(), Language::French);
    }

    #[test]
    fn a_blends_rows_are_its_voices_rows_times_their_shares_and_only_those_voices_are_read() {
        let heart = made_up_voice();
        let nicole = vec![2.0; ROWS * WIDTH];
        // No am_adam in it, which the blend doesn't name.
        let path = written("blend", &zip_of(&[("af_heart.npy", npy_of(&[ROWS, 1, WIDTH], &heart, "<f4")), ("af_nicole.npy", npy_of(&[ROWS, 1, WIDTH], &nicole, "<f4"))], 0));
        let voice = read(&path, &Blend::read("af_heart:3+af_nicole:1").unwrap()).unwrap();
        assert_eq!(voice.style(1)[..2], [0.5, 0.875]);
        assert_eq!(voice.style(41)[0], 40.0 * 0.75 + 0.5);
        assert_eq!(read(&path, &Blend::read("af_heart").unwrap()).unwrap().style(41)[0], 40.0, "one voice is read as it is");
        assert_eq!(read(&path, &Blend::read("af_heart+am_adam").unwrap()), Err(Unreadable("it has no am_adam".into())));
        std::fs::remove_file(path).ok();
    }

    /// With `FLOW_SAY_MODEL` naming a folder with Kokoro's real files.
    #[test]
    fn the_real_voices_file_holds_every_voice_spoken() {
        let Some(place) = crate::place::tests::real() else { return };
        let path = place.kokoro().join(crate::fetch::VOICES.name);
        let mut npz = Npz::open(&path).unwrap();
        assert_eq!(npz.names().len(), 54);
        for voice in SPOKEN {
            assert!(npz.names().contains(&voice), "{voice}");
        }
        let heart = npz.array(DEFAULT).unwrap();
        assert_eq!(heart.shape, [ROWS, 1, WIDTH]);
        assert!(heart.values.iter().all(|value| value.is_finite()));
        let nicole = npz.array("af_nicole").unwrap();
        let blend = read(&path, &Blend::read("af_heart+af_nicole").unwrap()).unwrap();
        let row = 99 * WIDTH;
        for i in 0..WIDTH {
            assert!((blend.style(100)[i] - (heart.values[row + i] + nicole.values[row + i]) / 2.0).abs() < 1e-6);
        }
    }
}
