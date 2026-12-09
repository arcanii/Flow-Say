//! UniDic, as lindera builds it, fetched the first time a Japanese voice
//! speaks (the design's "Fetched for Japanese"): lindera's own zip of it,
//! pinned by size and SHA-256 as Kokoro's files are, then unpacked into a
//! `.part` folder, each file's CRC-32 checked, and renamed into place, so a
//! folder in place has been checked. The zip is deleted once it's
//! unpacked.

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use crate::fetch::Wanted;
use crate::place::Place;
use crate::zip::Zip;

/// Where it comes from: lindera's release v6.2.0.
pub const RELEASE: &str = "https://github.com/lindera/lindera/releases/download/v6.2.0/";

/// UniDic 2.1.2 (unidic-mecab-2.1.2, BSD-3-Clause) as lindera 6.2.0 builds
/// it; its SHA-256 is the one GitHub's API gives the asset, and was the
/// download's on 2026-11-29.
pub const ZIP: Wanted = Wanted { name: "lindera-unidic-6.2.0.zip", size: 46_359_822, sha256: "45dc294a729afefb513f5732aff025bf530e54ae52b2cea22618f44e9acdda81" };

/// The folder it's unpacked into, in the app's folder beside Kokoro's.
pub const FOLDER: &str = "lindera-unidic-6.2.0";

/// The folder the zip's files are in.
const INSIDE: &str = "lindera-unidic/";

/// Its files' bytes once unpacked, for what's said while it's unpacked.
pub const UNPACKED: u64 = 199_315_072;

/// The unpacked folder, which lindera loads.
pub fn folder(place: &Place) -> PathBuf {
    place.files.join(FOLDER)
}

/// Whether it's here, unpacked and checked: a folder is renamed into place
/// only once its files are.
pub fn is_here(place: &Place) -> bool {
    folder(place).join("metadata.json").is_file()
}

/// The zip at `zip` unpacked into `into`, through `<into>.part`: each of its
/// files, which are all in `lindera-unidic/`, its CRC-32 checked. The zip
/// is deleted once it's done.
pub fn unpack(zip: &Path, into: &Path) -> Result<(), String> {
    let mut name = into.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    let part = into.with_file_name(name);
    let failed = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    if part.exists() {
        fs::remove_dir_all(&part).map_err(|error| failed(&part, error))?;
    }
    fs::create_dir_all(&part).map_err(|error| failed(&part, error))?;
    let mut opened = Zip::open(zip).map_err(|why| format!("{}: {why}", zip.display()))?;
    let entries = opened.entries.clone();
    let mut files = 0;
    for entry in &entries {
        let Some(file) = entry.name.strip_prefix(INSIDE) else { return Err(format!("{}: {} isn't in {INSIDE}", zip.display(), entry.name)) };
        if file.is_empty() {
            continue;
        }
        // Its files sit side by side: nothing that names a folder, or climbs out.
        if file.contains(['/', '\\']) || file == "." || file == ".." {
            return Err(format!("{}: {} isn't one of its files", zip.display(), entry.name));
        }
        let path = part.join(file);
        let mut out = BufWriter::new(File::create(&path).map_err(|error| failed(&path, error))?);
        opened.unpack(entry, &mut out)?;
        out.flush().map_err(|error| failed(&path, error))?;
        out.get_ref().sync_all().map_err(|error| failed(&path, error))?;
        files += 1;
    }
    if files == 0 || !part.join("metadata.json").is_file() {
        return Err(format!("{}: it has no metadata.json, so it isn't lindera's dictionary", zip.display()));
    }
    if into.exists() {
        fs::remove_dir_all(into).map_err(|error| failed(into, error))?;
    }
    fs::rename(&part, into).map_err(|error| failed(into, error))?;
    fs::remove_file(zip).ok();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zip::tests::made;

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("flow-say-unidic-{name}-{}", std::process::id()));
        fs::remove_dir_all(&folder).ok();
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_zip_is_unpacked_into_its_folder_and_deleted() {
        let folder = scratch("unpack");
        let zip = folder.join(ZIP.name);
        fs::write(&zip, made(&[("lindera-unidic/", b"", false), ("lindera-unidic/metadata.json", b"{}", true), ("lindera-unidic/dict.words", &[7; 5000], true)])).unwrap();
        let place = Place { parts: folder.clone(), files: folder.clone() };
        assert!(!is_here(&place));
        unpack(&zip, &self::folder(&place)).unwrap();
        assert!(is_here(&place));
        assert_eq!(fs::read(self::folder(&place).join("dict.words")).unwrap(), [7; 5000]);
        assert!(!zip.exists(), "the zip is deleted once it's unpacked");
        assert!(!folder.join(format!("{FOLDER}.part")).exists());
        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_zip_that_isnt_lindera_s_dictionary_is_refused_and_nothing_is_put_in_place() {
        let folder = scratch("refused");
        let into = folder.join(FOLDER);
        for files in [
            vec![("lindera-unidic/../escape", b"x".as_slice(), false)],
            vec![("elsewhere/metadata.json", b"{}".as_slice(), false)],
            vec![("lindera-unidic/dict.words", b"x".as_slice(), false)],
        ] {
            let zip = folder.join(ZIP.name);
            fs::write(&zip, made(&files)).unwrap();
            assert!(unpack(&zip, &into).is_err(), "{files:?}");
            assert!(!into.exists());
        }
        fs::remove_dir_all(&folder).ok();
    }
}
