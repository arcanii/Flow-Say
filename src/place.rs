//! Where `say` finds its parts and keeps its files (the design's "Finding
//! them"). Its parts are its version's folder: ONNX Runtime in `lib/`,
//! espeak-ng in `libexec/` and its data in `share/`. Its files are
//! `apps/flow-say/` in flowapp's folder: the model and voices fetched into
//! `kokoro/`, `people.json`, and the locks held while one speaks and while
//! one fetches ([`hold`]).
//! flowapp copies programs into `apps/bin/`, and Windows' `FLOW_FIRST`
//! folders hold hard links, so the program can't count on its own path: it
//! looks beside itself first (run from its version's folder through a Unix
//! `FLOW_FIRST` link, or from a build's), then in flowapp's folder at the
//! version `installed.json` gives `flow-say`, which works from any
//! terminal, in Flow or not.
//! `FLOW_SAY_HOME` names one folder for both, for the tests and a build
//! being tried.

use std::env::consts::EXE_SUFFIX;
use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

/// The app's name in flowapp's catalog and folder.
pub const APP: &str = "flow-say";

/// ONNX Runtime's library as Microsoft's release names it on each system.
#[cfg(target_os = "macos")]
pub const LIBRARY: &str = "libonnxruntime.dylib";
#[cfg(target_os = "windows")]
pub const LIBRARY: &str = "onnxruntime.dll";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub const LIBRARY: &str = "libonnxruntime.so.1";

/// Where the parts and the files are.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// The version's folder: `lib/`, `libexec/` and `share/`.
    pub parts: PathBuf,
    /// `apps/flow-say/`: `kokoro/` and what's kept of the people.
    pub files: PathBuf,
}

impl Place {
    /// ONNX Runtime, loaded by its full path, never by its name.
    pub fn library(&self) -> PathBuf {
        self.parts.join("lib").join(LIBRARY)
    }

    /// espeak-ng, a program of its own (GPL-3.0), never on the PATH.
    pub fn espeak(&self) -> PathBuf {
        self.parts.join("libexec").join(format!("espeak-ng{EXE_SUFFIX}"))
    }

    /// The folder holding `espeak-ng-data`, which espeak-ng is run in
    /// (`--path=.`, [`crate::phonemes`]).
    pub fn espeak_data(&self) -> PathBuf {
        self.parts.join("share")
    }

    /// Where Kokoro's model and voices are fetched to.
    pub fn kokoro(&self) -> PathBuf {
        self.files.join("kokoro")
    }

    /// The lock a `say` holds while it speaks aloud, so the user's `say`
    /// and the assistant's never talk over each other.
    pub fn lock(&self) -> PathBuf {
        self.files.join("speaking.lock")
    }

    /// The lock a `say` holds while it fetches Kokoro's files, so two
    /// never fetch into the same `.part`.
    pub fn fetching(&self) -> PathBuf {
        self.files.join("fetching.lock")
    }

    /// The people it talks to ([`crate::people`]).
    pub fn people(&self) -> PathBuf {
        self.files.join("people.json")
    }
}

/// Holds the lock at `path` until the file is dropped, waiting while
/// another `say` holds it (`waiting` is told first, once, when one does).
/// The system lets it go however the program ends, Ctrl+C too, so nothing
/// is left behind to clear.
pub fn hold(path: &Path, waiting: impl FnOnce()) -> Result<File, String> {
    let failed = |error: std::io::Error| format!("{}: {error}", path.display());
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(failed)?;
    }
    let file = OpenOptions::new().create(true).write(true).truncate(false).open(path).map_err(failed)?;
    match file.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            waiting();
            file.lock().map_err(failed)?;
        }
        Err(TryLockError::Error(error)) => return Err(failed(error)),
    }
    Ok(file)
}

/// Where this program's parts and files are, from `FLOW_SAY_HOME`, its own
/// path, and flowapp's folder.
pub fn find() -> Result<Place, String> {
    let home = std::env::var_os("FLOW_SAY_HOME").filter(|home| !home.is_empty()).map(PathBuf::from);
    let exe = std::env::current_exe().and_then(|exe| exe.canonicalize()).ok();
    find_from(home.as_deref(), exe.as_deref(), &apps_dir()).ok_or_else(|| {
        format!("can't find its parts: neither beside {} nor installed by flowapp in {} (FLOW_SAY_HOME names a folder to use)", exe.as_deref().unwrap_or(Path::new("it")).display(), apps_dir().display())
    })
}

/// flowapp's folder, as Flow's `apps::dir` finds it.
pub fn apps_dir() -> PathBuf {
    apps_dir_from(std::env::var_os("APPDATA").map(PathBuf::from), dirs::config_dir())
}

/// [`apps_dir`], given `APPDATA` and the system's folder for settings. On
/// Windows Flow's folder is in `APPDATA` where it's set (Flow's
/// `config::config_dir`), which names the system's folder unless it was
/// set to another, as a test copy of Flow sets it: flowapp in its tabs
/// installs there, so `say` looks there too. The Mac's and Linux's
/// `dirs::config_dir` already follow `HOME` and `XDG_CONFIG_HOME`.
fn apps_dir_from(appdata: Option<PathBuf>, system: Option<PathBuf>) -> PathBuf {
    let set = appdata.filter(|dir| cfg!(windows) && dir.is_absolute());
    set.or(system).unwrap_or_else(std::env::temp_dir).join("flow-terminal").join("apps")
}

/// [`find`], given what it reads: `home` from `FLOW_SAY_HOME`, the program's
/// canonical path `exe`, and flowapp's folder `apps`.
pub fn find_from(home: Option<&Path>, exe: Option<&Path>, apps: &Path) -> Option<Place> {
    if let Some(home) = home {
        return Some(Place { parts: home.to_path_buf(), files: home.to_path_buf() });
    }
    let ours = apps.join(APP);
    if let Some(root) = exe.and_then(Path::parent).and_then(Path::parent) {
        let beside = Place { parts: root.to_path_buf(), files: root.to_path_buf() };
        if beside.espeak().is_file() {
            // A version's folder keeps its files beside the versions, so an
            // upgrade keeps them; a build's keeps its own.
            let files = if same_folder(root.parent(), &ours) { ours } else { root.to_path_buf() };
            return Some(Place { files, ..beside });
        }
    }
    let version = installed_version(apps)?;
    Some(Place { parts: ours.join(version), files: ours })
}

/// Whether `folder` is `ours`, as written or as the system resolves them:
/// the program's path is canonical, which Windows writes as `\\?\C:\…`,
/// where flowapp's folder from `APPDATA` is `C:\…`, so flow-say run from
/// its version's `bin\` (as flowapp runs its hello) kept its files in the
/// version's folder, fetching the voice again there.
fn same_folder(folder: Option<&Path>, ours: &Path) -> bool {
    let Some(folder) = folder else { return false };
    folder == ours || matches!((folder.canonicalize(), ours.canonicalize()), (Ok(folder), Ok(ours)) if folder == ours)
}

/// The version of flow-say that flowapp's `installed.json` says it put in.
fn installed_version(apps: &Path) -> Option<String> {
    let text = std::fs::read_to_string(apps.join("installed.json")).ok()?;
    let installed: serde_json::Value = serde_json::from_str(&text).ok()?;
    let version = installed.get("apps")?.get(APP)?.get("version")?.as_str()?.trim();
    plain_name(version).then(|| version.to_string())
}

/// Whether `name` is one file's or folder's name, nothing that climbs out
/// of the folder it's in: a version's in `installed.json`, a model's file
/// in a pack's `pack.json`.
pub fn plain_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(['/', '\\']) && name != "." && name != ".."
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::fs;

    /// A folder laid out as the download and its files are, with the real
    /// espeak-ng, ONNX Runtime, model and voices, named by `FLOW_SAY_MODEL`:
    /// the tests that use them run only where it's given.
    pub fn real() -> Option<Place> {
        let folder = PathBuf::from(std::env::var_os("FLOW_SAY_MODEL").filter(|folder| !folder.is_empty())?);
        Some(Place { parts: folder.clone(), files: folder })
    }

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("flow-say-place-{name}-{}", std::process::id()));
        fs::remove_dir_all(&folder).ok();
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// A version's folder as the download lays it out, with `bin/say`.
    fn version_folder(root: &Path) -> PathBuf {
        let place = Place { parts: root.to_path_buf(), files: root.to_path_buf() };
        fs::create_dir_all(place.espeak().parent().unwrap()).unwrap();
        fs::write(place.espeak(), "").unwrap();
        fs::create_dir_all(root.join("bin")).unwrap();
        root.join("bin").join("say")
    }

    fn installed(apps: &Path, json: &str) {
        fs::create_dir_all(apps).unwrap();
        fs::write(apps.join("installed.json"), json).unwrap();
    }

    #[test]
    fn a_second_say_waits_for_the_first_to_let_go() {
        let folder = std::env::temp_dir().join(format!("flow-say-place-lock-{}", std::process::id()));
        let path = folder.join("speaking.lock");
        let mut waited = false;
        let held = hold(&path, || waited = true).unwrap();
        assert!(!waited);
        let second = {
            let path = path.clone();
            std::thread::spawn(move || {
                let mut waited = false;
                let at = std::time::Instant::now();
                drop(hold(&path, || waited = true).unwrap());
                (waited, at.elapsed())
            })
        };
        std::thread::sleep(std::time::Duration::from_millis(200));
        drop(held);
        let (waited, took) = second.join().unwrap();
        assert!(waited && took >= std::time::Duration::from_millis(150), "{took:?}");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn flow_say_home_names_the_folder_for_both() {
        let home = Path::new("/tmp/home");
        let place = find_from(Some(home), Some(Path::new("/elsewhere/bin/say")), Path::new("/apps")).unwrap();
        assert_eq!(place, Place { parts: home.into(), files: home.into() });
        assert_eq!(place.kokoro(), home.join("kokoro"));
        assert_eq!(place.espeak_data(), home.join("share"));
    }

    #[test]
    fn a_version_folder_run_through_a_link_finds_its_parts_and_keeps_its_files_beside_the_versions() {
        let apps = scratch("link").join("apps");
        let version = apps.join(APP).join("0.1.0");
        let exe = version_folder(&version);
        let place = find_from(None, Some(&exe), &apps).unwrap();
        assert_eq!(place, Place { parts: version.clone(), files: apps.join(APP) });
        assert_eq!(place.library(), version.join("lib").join(LIBRARY));
        fs::remove_dir_all(apps.parent().unwrap()).ok();
    }

    #[test]
    fn a_version_folder_run_by_its_canonical_path_keeps_its_files_beside_the_versions() {
        // As `find` hands it the program's path: on Windows `\\?\C:\…`.
        let apps = scratch("canonical").join("apps");
        let version = apps.join(APP).join("0.1.0");
        let exe = version_folder(&version);
        let exe = exe.parent().unwrap().canonicalize().unwrap().join("say");
        let place = find_from(None, Some(&exe), &apps).unwrap();
        assert_eq!(place, Place { parts: version.canonicalize().unwrap(), files: apps.join(APP) });
        fs::remove_dir_all(apps.parent().unwrap()).ok();
    }

    #[test]
    fn a_copy_in_apps_bin_finds_the_version_installed_json_gives() {
        let apps = scratch("copy").join("apps");
        installed(&apps, r#"{"apps": {"flow-utils": {"version": "0.5.2", "programs": ["ls"]}, "flow-say": {"version": "0.1.0", "programs": ["say", "flow-say"]}}}"#);
        let exe = apps.join("bin").join("say");
        let place = find_from(None, Some(&exe), &apps).unwrap();
        assert_eq!(place, Place { parts: apps.join(APP).join("0.1.0"), files: apps.join(APP) });
        fs::remove_dir_all(apps.parent().unwrap()).ok();
    }

    #[test]
    fn a_build_tried_beside_its_parts_keeps_its_files_there() {
        let root = scratch("build").join("flow-say");
        let exe = version_folder(&root);
        assert_eq!(find_from(None, Some(&exe), Path::new("/no/apps")), Some(Place { parts: root.clone(), files: root.clone() }));
        fs::remove_dir_all(root.parent().unwrap()).ok();
    }

    #[test]
    fn nothing_is_found_where_flowapp_hasnt_put_flow_say() {
        let apps = scratch("none").join("apps");
        assert_eq!(find_from(None, Some(Path::new("/usr/local/bin/say")), &apps), None);
        installed(&apps, r#"{"apps": {"flow-utils": {"version": "0.5.2"}}}"#);
        assert_eq!(find_from(None, None, &apps), None);
        installed(&apps, "not json");
        assert_eq!(find_from(None, None, &apps), None);
        installed(&apps, r#"{"apps": {"flow-say": {"version": "../../elsewhere"}}}"#);
        assert_eq!(find_from(None, None, &apps), None);
        fs::remove_dir_all(apps.parent().unwrap()).ok();
    }

    #[test]
    fn flowapps_folder_follows_appdata_on_windows_as_flows_does() {
        let (system, set) = if cfg!(windows) { (r"C:\Users\someone\AppData\Roaming", r"D:\scratch") } else { ("/home/someone/.config", "/tmp/scratch") };
        let (system, set) = (PathBuf::from(system), PathBuf::from(set));
        let apps = |folder: &Path| folder.join("flow-terminal").join("apps");
        let expected = if cfg!(windows) { apps(&set) } else { apps(&system) };
        assert_eq!(apps_dir_from(Some(set), Some(system.clone())), expected);
        // Unset, or not a full path, it's the system's folder, as for Flow.
        assert_eq!(apps_dir_from(None, Some(system.clone())), apps(&system));
        assert_eq!(apps_dir_from(Some(PathBuf::from("scratch")), Some(system.clone())), apps(&system));
    }
}
