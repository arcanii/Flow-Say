//! A zip's files, found by its central directory (ZIP64's where it's used),
//! read with no zip crate: `voices-v1.0.bin`'s arrays, which are stored
//! ([`crate::voices`]), and lindera's UniDic, whose files are deflated and
//! are unpacked through miniz_oxide, each one's CRC-32 checked
//! ([`crate::japanese::dictionary`]).

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

use miniz_oxide::inflate::stream::{inflate, InflateState};
use miniz_oxide::{DataFormat, MZError, MZFlush, MZStatus};

/// A zip opened, its directory read.
pub struct Zip {
    file: File,
    pub entries: Vec<Entry>,
}

/// One file in the zip: its name, how it's packed and where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    /// 0 stored, 8 deflated.
    pub method: u16,
    /// Its bytes in the zip.
    pub packed: u64,
    /// Its bytes unpacked.
    pub size: u64,
    pub crc32: u32,
    /// Where its local header begins.
    header: u64,
}

/// The most the central directory is read up to: 54 voices take 3 KB,
/// UniDic's eleven files a kilobyte.
const DIRECTORY_MOST: u64 = 16 << 20;

impl Zip {
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut file = File::open(path).map_err(|error| error.to_string())?;
        let entries = directory(&mut file).map_err(|error| error.0)?;
        Ok(Self { file, entries })
    }

    /// The entry named `name`.
    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.name == name)
    }

    /// A stored entry's bytes, as they are.
    pub fn stored(&mut self, entry: &Entry) -> Result<Vec<u8>, String> {
        if entry.method != 0 {
            return Err(format!("{} is compressed (method {}), not stored", entry.name, entry.method));
        }
        self.seek_to_data(entry)?;
        let mut bytes = Vec::new();
        (&mut self.file).take(entry.packed).read_to_end(&mut bytes).map_err(|error| error.to_string())?;
        if bytes.len() as u64 != entry.packed {
            return Err(format!("{} is cut short", entry.name));
        }
        Ok(bytes)
    }

    /// An entry unpacked into `out`, stored or deflated, its size and
    /// CRC-32 checked against what the directory says.
    pub fn unpack(&mut self, entry: &Entry, out: &mut impl Write) -> Result<(), String> {
        let failed = |error: io::Error| format!("{}: {error}", entry.name);
        self.seek_to_data(entry)?;
        let mut packed = (&mut self.file).take(entry.packed);
        let mut crc = Crc32::new();
        let mut written = 0u64;
        let mut put = |bytes: &[u8]| -> Result<(), String> {
            out.write_all(bytes).map_err(failed)?;
            crc.update(bytes);
            written += bytes.len() as u64;
            Ok(())
        };
        match entry.method {
            0 => {
                let mut buffer = vec![0; 1 << 16];
                loop {
                    match packed.read(&mut buffer).map_err(failed)? {
                        0 => break,
                        read => put(&buffer[..read])?,
                    }
                }
            }
            8 => inflated(&mut packed, &mut put).map_err(|why| format!("{}: {why}", entry.name))?,
            method => return Err(format!("{} is packed in a way it can't unpack (method {method})", entry.name)),
        }
        if written != entry.size {
            return Err(format!("{} unpacked to {written} bytes, not {}", entry.name, entry.size));
        }
        if crc.value() != entry.crc32 {
            return Err(format!("{}'s CRC-32 is {:08x}, not {:08x}", entry.name, crc.value(), entry.crc32));
        }
        Ok(())
    }

    /// The file at the start of `entry`'s bytes, past its local header.
    fn seek_to_data(&mut self, entry: &Entry) -> Result<(), String> {
        let failed = |error: io::Error| format!("{}: {error}", entry.name);
        self.file.seek(SeekFrom::Start(entry.header)).map_err(failed)?;
        let mut header = [0; 30];
        self.file.read_exact(&mut header).map_err(failed)?;
        if !header.starts_with(b"PK\x03\x04") {
            return Err(format!("{}'s local header isn't where the directory says", entry.name));
        }
        let skip = u64::from(u16_at(&header, 26)) + u64::from(u16_at(&header, 28));
        self.file.seek(SeekFrom::Current(skip as i64)).map_err(failed)?;
        Ok(())
    }
}

/// A raw deflate stream from `packed`, each piece of it handed to `put`
/// as it's inflated.
fn inflated(packed: &mut impl Read, put: &mut impl FnMut(&[u8]) -> Result<(), String>) -> Result<(), String> {
    let mut state = InflateState::new_boxed(DataFormat::Raw);
    let mut input = vec![0; 1 << 16];
    let mut output = vec![0; 1 << 16];
    let (mut start, mut end) = (0, 0);
    let mut done_reading = false;
    loop {
        if start == end && !done_reading {
            end = packed.read(&mut input).map_err(|error| error.to_string())?;
            start = 0;
            done_reading = end == 0;
        }
        // Finish is never asked: on a first call it would want the whole
        // file in one buffer.
        let result = inflate(&mut state, &input[start..end], &mut output, MZFlush::None);
        start += result.bytes_consumed;
        put(&output[..result.bytes_written])?;
        match result.status {
            Ok(MZStatus::StreamEnd) => return Ok(()),
            Ok(_) => {}
            Err(MZError::Buf) if result.bytes_consumed == 0 && result.bytes_written == 0 => {
                if done_reading {
                    return Err("its deflated bytes end before its stream does".into());
                }
            }
            Err(error) => return Err(format!("it isn't deflated as it should be ({error:?})")),
        }
    }
}

/// Why a zip's directory couldn't be read.
pub struct Unreadable(pub String);

impl From<io::Error> for Unreadable {
    fn from(error: io::Error) -> Self {
        Self(error.to_string())
    }
}

/// The central directory's entries, found from its end record.
fn directory(file: &mut File) -> Result<Vec<Entry>, Unreadable> {
    let length = file.metadata()?.len();
    let tail_length = length.min(22 + 0xFFFF);
    file.seek(SeekFrom::Start(length - tail_length))?;
    let mut tail = vec![0; tail_length as usize];
    file.read_exact(&mut tail)?;
    let end = (0..=tail.len().saturating_sub(22)).rev().find(|&at| tail[at..].starts_with(b"PK\x05\x06")).ok_or_else(|| Unreadable("not a zip: it has no end of central directory".into()))?;
    let record = &tail[end..];
    let (mut count, mut size, mut offset) = (u64::from(u16_at(record, 10)), u64::from(u32_at(record, 12)), u64::from(u32_at(record, 16)));
    if count == 0xFFFF || size == 0xFFFF_FFFF || offset == 0xFFFF_FFFF {
        // ZIP64: the locator just before the record says where its own
        // end of central directory is.
        let locator = end.checked_sub(20).map(|at| &tail[at..end]).filter(|locator| locator.starts_with(b"PK\x06\x07")).ok_or_else(|| Unreadable("a ZIP64 zip with no locator".into()))?;
        file.seek(SeekFrom::Start(u64_at(locator, 8)))?;
        let mut record = [0; 56];
        file.read_exact(&mut record)?;
        if !record.starts_with(b"PK\x06\x06") {
            return Err(Unreadable("a ZIP64 zip with no end of central directory".into()));
        }
        (count, size, offset) = (u64_at(&record, 32), u64_at(&record, 40), u64_at(&record, 48));
    }
    if size > DIRECTORY_MOST || offset + size > length {
        return Err(Unreadable(format!("its central directory ({size} bytes at {offset}) isn't in it")));
    }
    file.seek(SeekFrom::Start(offset))?;
    let mut directory = vec![0; size as usize];
    file.read_exact(&mut directory)?;
    entries(&directory, count)
}

/// The central directory's `count` entries.
fn entries(directory: &[u8], count: u64) -> Result<Vec<Entry>, Unreadable> {
    let mut entries = Vec::new();
    let mut at = 0;
    while entries.len() as u64 != count {
        let fixed = directory.get(at..at + 46).filter(|fixed| fixed.starts_with(b"PK\x01\x02")).ok_or_else(|| Unreadable("its central directory ends before its entries do".into()))?;
        let (name_length, extra_length, comment_length) = (usize::from(u16_at(fixed, 28)), usize::from(u16_at(fixed, 30)), usize::from(u16_at(fixed, 32)));
        let rest = directory.get(at + 46..at + 46 + name_length + extra_length).ok_or_else(|| Unreadable("an entry runs past its central directory".into()))?;
        let (name, extra) = rest.split_at(name_length);
        let (mut packed, mut size, mut header) = (u64::from(u32_at(fixed, 20)), u64::from(u32_at(fixed, 24)), u64::from(u32_at(fixed, 42)));
        // ZIP64's extra field holds, in this order, each of the sizes and
        // the offset whose own field is all ones.
        let mut field = 0;
        while field + 4 <= extra.len() {
            let (id, length) = (u16_at(extra, field), usize::from(u16_at(extra, field + 2)));
            let body = extra.get(field + 4..field + 4 + length).unwrap_or_default();
            if id == 1 {
                let mut values = body.as_chunks::<8>().0.iter().map(|value| u64::from_le_bytes(*value));
                if size == 0xFFFF_FFFF {
                    size = values.next().unwrap_or(size);
                }
                if packed == 0xFFFF_FFFF {
                    packed = values.next().unwrap_or(packed);
                }
                if header == 0xFFFF_FFFF {
                    header = values.next().unwrap_or(header);
                }
            }
            field += 4 + length;
        }
        entries.push(Entry { name: String::from_utf8_lossy(name).into_owned(), method: u16_at(fixed, 10), packed, size, crc32: u32_at(fixed, 16), header });
        at += 46 + name_length + extra_length + comment_length;
    }
    Ok(entries)
}

/// The CRC-32 a zip keeps of each file (the reflected polynomial
/// 0xEDB88320), a byte at a time from a table made once.
pub struct Crc32 {
    value: u32,
}

impl Crc32 {
    pub fn new() -> Self {
        Self { value: !0 }
    }

    pub fn update(&mut self, bytes: &[u8]) {
        let table = crc_table();
        for &byte in bytes {
            self.value = table[((self.value ^ u32::from(byte)) & 0xFF) as usize] ^ (self.value >> 8);
        }
    }

    pub fn value(&self) -> u32 {
        !self.value
    }
}

impl Default for Crc32 {
    fn default() -> Self {
        Self::new()
    }
}

fn crc_table() -> &'static [u32; 256] {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = [0; 256];
        for (n, entry) in table.iter_mut().enumerate() {
            let mut value = n as u32;
            for _ in 0..8 {
                value = if value & 1 == 1 { 0xEDB8_8320 ^ (value >> 1) } else { value >> 1 };
            }
            *entry = value;
        }
        table
    })
}

pub fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

pub fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

fn u64_at(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use miniz_oxide::deflate::compress_to_vec;

    /// A zip of `files`, each stored or deflated, written as a zip tool
    /// writes one (no ZIP64), for the tests.
    pub fn made(files: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let mut zip = Vec::new();
        let mut directory = Vec::new();
        for (name, bytes, deflate) in files {
            let packed = if *deflate { compress_to_vec(bytes, 6) } else { bytes.to_vec() };
            let mut crc = Crc32::new();
            crc.update(bytes);
            let method: u16 = if *deflate { 8 } else { 0 };
            let header = zip.len() as u32;
            let common = |out: &mut Vec<u8>| {
                out.extend(method.to_le_bytes());
                out.extend([0; 4]);
                out.extend(crc.value().to_le_bytes());
                out.extend((packed.len() as u32).to_le_bytes());
                out.extend((bytes.len() as u32).to_le_bytes());
                out.extend((name.len() as u16).to_le_bytes());
                out.extend([0; 2]);
            };
            zip.extend(b"PK\x03\x04\x14\x00\x00\x00");
            common(&mut zip);
            zip.extend(name.as_bytes());
            zip.extend(&packed);
            directory.extend(b"PK\x01\x02\x14\x00\x14\x00\x00\x00");
            common(&mut directory);
            // The comment's length, the disk, and the attributes.
            directory.extend([0; 10]);
            directory.extend(header.to_le_bytes());
            directory.extend(name.as_bytes());
        }
        let offset = zip.len() as u32;
        zip.extend(&directory);
        zip.extend(b"PK\x05\x06\x00\x00\x00\x00");
        zip.extend((files.len() as u16).to_le_bytes());
        zip.extend((files.len() as u16).to_le_bytes());
        zip.extend((directory.len() as u32).to_le_bytes());
        zip.extend(offset.to_le_bytes());
        zip.extend([0; 2]);
        zip
    }

    fn written(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("flow-say-zip-{name}-{}.zip", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn the_crc_is_a_zips() {
        let mut crc = Crc32::new();
        crc.update(b"123456789");
        assert_eq!(crc.value(), 0xCBF4_3926);
    }

    #[test]
    fn stored_and_deflated_files_unpack_as_they_were() {
        let long: Vec<u8> = (0..300_000u32).flat_map(|n| (n % 251).to_le_bytes()).collect();
        let path = written("both", &made(&[("a.txt", b"stored as it is", false), ("big.bin", &long, true)]));
        let mut zip = Zip::open(&path).unwrap();
        assert_eq!(zip.entries.iter().map(|entry| entry.name.as_str()).collect::<Vec<_>>(), ["a.txt", "big.bin"]);
        let a = zip.entry("a.txt").unwrap().clone();
        assert_eq!(zip.stored(&a).unwrap(), b"stored as it is");
        let big = zip.entry("big.bin").unwrap().clone();
        assert!(big.packed < big.size);
        let mut out = Vec::new();
        zip.unpack(&big, &mut out).unwrap();
        assert_eq!(out, long);
        assert!(zip.stored(&big).is_err(), "a deflated file isn't read as stored");
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn a_file_whose_crc_is_wrong_is_refused() {
        let mut bytes = made(&[("a.txt", b"hello there", true)]);
        // The directory's CRC-32 of the one file, changed.
        let at = bytes.windows(4).position(|window| window == b"PK\x01\x02").unwrap() + 16;
        bytes[at] ^= 1;
        let path = written("crc", &bytes);
        let mut zip = Zip::open(&path).unwrap();
        let entry = zip.entries[0].clone();
        let mut out = Vec::new();
        assert!(zip.unpack(&entry, &mut out).unwrap_err().contains("CRC-32"));
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn a_file_cut_short_is_refused() {
        let long: Vec<u8> = (0..50_000u32).flat_map(|n| n.to_le_bytes()).collect();
        let mut bytes = made(&[("big.bin", &long, true)]);
        // The directory says it's packed in fewer bytes than it is.
        let at = bytes.windows(4).position(|window| window == b"PK\x01\x02").unwrap() + 20;
        let packed = u32_at(&bytes, at);
        bytes[at..at + 4].copy_from_slice(&(packed / 2).to_le_bytes());
        let path = written("short", &bytes);
        let mut zip = Zip::open(&path).unwrap();
        let entry = zip.entries[0].clone();
        assert!(zip.unpack(&entry, &mut Vec::new()).is_err());
        std::fs::remove_file(path).ok();
        assert!(Zip::open(Path::new("/no/such.zip")).is_err());
    }
}
