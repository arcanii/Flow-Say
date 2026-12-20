//! `flow-say --speech-dispatcher on` and `off`, and alone, what's set up
//! (the design's "Setting it up"). `on` asks before each step: Kokoro's
//! files fetched where they aren't here; a script in the user's own module
//! folder (`~/.local/libexec/speech-dispatcher-modules/sd_flow-say`) that
//! runs this program as the module, so speech-dispatcher finds it by itself
//! and offers `flow-say` beside espeak-ng; the user's own `speechd.conf`,
//! which includes the system's and sends the languages flow-say speaks to
//! it (`LanguageDefaultModule`), where the user has none of their own; and
//! speech-dispatcher restarted, since it finds modules only when it starts.
//! `off` takes away what `on` wrote, each file only where it's still as
//! written. Nothing outside the user's home is touched.

use std::fs;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::fetch::{self, Kokoro};
use crate::first;
use crate::japanese::dictionary;
use crate::place::{self, Place};

/// What `--speech-dispatcher` was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    /// Whether it's set up, and where.
    Status,
    On,
    Off,
}

/// The first line of what `on` writes after a script's own, by which `off`
/// knows a file as its own.
const MARK: &str = "# Written by `flow-say --speech-dispatcher on`";

/// The module's name to speech-dispatcher, from its program's name.
pub const MODULE: &str = "flow-say";

/// Where it all goes.
#[derive(Debug, Clone, PartialEq)]
pub struct Dirs {
    /// The user's data folder, `~/.local/share`.
    pub data: PathBuf,
    /// The user's own modules, which speech-dispatcher looks in beside the
    /// system's: `libexec/speech-dispatcher-modules` beside the user's data
    /// folder, as it finds it (`~/.local/share/../libexec/…`, so the data
    /// folder must be there for it to be found).
    pub modules: PathBuf,
    /// The user's own settings: `~/.config/speech-dispatcher`.
    pub config: PathBuf,
    /// The system's `speechd.conf`, which the user's includes.
    pub system: PathBuf,
}

impl Dirs {
    /// The user's, as speech-dispatcher finds them.
    pub fn users() -> Result<Self, String> {
        let data = dirs::data_dir().ok_or("there's no home folder")?;
        let local = data.parent().ok_or("there's no home folder")?;
        let config = dirs::config_dir().ok_or("there's no home folder")?;
        Ok(Self { modules: local.join("libexec").join("speech-dispatcher-modules"), data: data.clone(), config: config.join("speech-dispatcher"), system: PathBuf::from("/etc/speech-dispatcher/speechd.conf") })
    }

    /// The script speech-dispatcher runs as the module.
    pub fn script(&self) -> PathBuf {
        self.modules.join(format!("sd_{MODULE}"))
    }

    /// The user's own `speechd.conf`.
    pub fn conf(&self) -> PathBuf {
        self.config.join("speechd.conf")
    }
}

/// `text` quoted for the shell, as one word.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// The script that runs `program` as the module, with `FLOW_SAY_HOME` as
/// `home` where one was given.
pub fn script(program: &Path, home: Option<&Path>) -> String {
    let mut text = format!("#!/bin/sh\n{MARK}, so speech-dispatcher offers\n# flow-say's voice; `flow-say --speech-dispatcher off` removes it.\n");
    if let Some(home) = home {
        text.push_str(&format!("export FLOW_SAY_HOME={}\n", quoted(&home.to_string_lossy())));
    }
    text.push_str(&format!("exec {} --speech-dispatcher-module \"$@\"\n", quoted(&program.to_string_lossy())));
    text
}

/// The user's `speechd.conf`: the system's included, and each of
/// `languages` spoken by flow-say.
pub fn conf(system: &Path, languages: &[&str]) -> String {
    let mut text = format!(
        "{MARK}, so speech-dispatcher\n# speaks these languages in flow-say's voice, and the rest as the system's\n# settings say; `flow-say --speech-dispatcher off` removes it.\nInclude \"{}\"\n",
        system.display()
    );
    for language in languages {
        text.push_str(&format!("LanguageDefaultModule \"{language}\" \"{MODULE}\"\n"));
    }
    text
}

/// Whether `text` is a script `on` wrote.
fn is_our_script(text: &str) -> bool {
    text.lines().nth(1).is_some_and(|line| line.starts_with(MARK))
}

/// Whether `text` is a `speechd.conf` as `on` writes it: its comment, its
/// `Include` and its languages, nothing added.
fn is_our_conf(text: &str) -> bool {
    text.lines().next().is_some_and(|line| line.starts_with(MARK))
        && text.lines().map(str::trim).all(|line| line.is_empty() || line.starts_with('#') || line.starts_with("Include ") || (line.starts_with("LanguageDefaultModule ") && line.ends_with(&format!("\"{MODULE}\""))))
}

/// Whether the user's `speechd.conf` makes flow-say speech-dispatcher's
/// default, for some language or all.
pub fn is_default(dirs: &Dirs) -> bool {
    let Ok(text) = fs::read_to_string(dirs.conf()) else { return false };
    text.lines().map(str::trim).filter(|line| !line.starts_with('#')).any(|line| (line.starts_with("LanguageDefaultModule ") || line.starts_with("DefaultModule ")) && line.trim_end_matches('"').ends_with(MODULE))
}

/// The languages flow-say speaks here, as speech-dispatcher names them,
/// each with its name: Japanese only where UniDic is here.
pub fn languages(place: &Place) -> Vec<(&'static str, &'static str)> {
    let mut all = vec![("en", "English"), ("es", "Spanish"), ("fr", "French"), ("hi", "Hindi"), ("it", "Italian"), ("pt", "Portuguese")];
    if dictionary::is_here(place) {
        all.push(("ja", "Japanese"));
    }
    all.push(("zh", "Mandarin"));
    all
}

/// `names` as they're said in a sentence: `a, b and c`.
fn listed(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// How speech-dispatcher is restarted, so it finds the module.
pub trait Restart {
    /// Whether it's running.
    fn running(&self) -> bool;
    /// It's restarted, or why not.
    fn restart(&mut self) -> Result<(), String>;
}

/// The user's speech-dispatcher: a systemd user service where it's one
/// (Ubuntu's, started by its socket), else the one its pid file names,
/// ended, for the next to speak to start it again.
pub struct Users;

impl Users {
    fn service() -> bool {
        Command::new("systemctl").args(["--user", "--quiet", "is-active", "speech-dispatcher.service"]).stderr(std::process::Stdio::null()).status().is_ok_and(|status| status.success())
    }

    fn pid() -> Option<i32> {
        let runtime = dirs::runtime_dir()?;
        let pid: i32 = fs::read_to_string(runtime.join("speech-dispatcher").join("pid").join("speech-dispatcher.pid")).ok()?.trim().parse().ok()?;
        let name = fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
        (name.trim() == "speech-dispatch" || name.trim() == "speech-dispatcher").then_some(pid)
    }
}

impl Restart for Users {
    fn running(&self) -> bool {
        Self::service() || Self::pid().is_some()
    }

    fn restart(&mut self) -> Result<(), String> {
        if Self::service() {
            let status = Command::new("systemctl").args(["--user", "restart", "speech-dispatcher.service"]).status().map_err(|error| format!("systemctl: {error}"))?;
            return if status.success() { Ok(()) } else { Err(format!("systemctl --user restart speech-dispatcher.service: {status}")) };
        }
        let Some(pid) = Self::pid() else { return Ok(()) };
        #[cfg(unix)]
        {
            // SAFETY: a signal to a process of the user's own, found by its
            // pid file and its name.
            if unsafe { libc::kill(pid, libc::SIGTERM) } != 0 {
                return Err(format!("speech-dispatcher ({pid}): {}", std::io::Error::last_os_error()));
            }
        }
        #[cfg(not(unix))]
        let _ = pid;
        Ok(())
    }
}

/// `--speech-dispatcher`, as program `name`.
pub fn switch(name: &str, switch: Switch) -> ExitCode {
    let done = (|| {
        if !cfg!(target_os = "linux") {
            return Err("speech-dispatcher is Linux's: there's none here to speak through".to_string());
        }
        let dirs = Dirs::users()?;
        match switch {
            Switch::Status => Ok(status(&dirs, &mut std::io::stdout())),
            Switch::On | Switch::Off if !first::asked_here() => Err(format!("--speech-dispatcher {} asks before each step: run it in a terminal", if switch == Switch::On { "on" } else { "off" })),
            Switch::On => {
                let place = place::find()?;
                let (program, home) = program()?;
                let fetching = |place: &Place| first::fetched(name, place, &Kokoro::v10(place));
                on(&dirs, &place, &script(&program, home.as_deref()), &mut std::io::stdin().lock(), &mut std::io::stderr(), &mut Users, fetching).map(|()| true)
            }
            Switch::Off => off(&dirs, &mut std::io::stdin().lock(), &mut std::io::stderr(), &mut Users).map(|()| true),
        }
    })();
    match done {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(why) => {
            eprintln!("{name}: {why}");
            ExitCode::FAILURE
        }
    }
}

/// The program the module runs, and `FLOW_SAY_HOME` where it's set:
/// flowapp's copy in `apps/bin/`, which stays where it is through upgrades,
/// where this is flowapp's install; else this program, as it's run.
fn program() -> Result<(PathBuf, Option<PathBuf>), String> {
    let exe = std::env::current_exe().map_err(|error| format!("can't find itself: {error}"))?;
    if let Some(home) = std::env::var_os("FLOW_SAY_HOME").filter(|home| !home.is_empty()) {
        let home = std::path::absolute(PathBuf::from(home)).map_err(|error| format!("FLOW_SAY_HOME: {error}"))?;
        return Ok((exe, Some(home)));
    }
    let apps = place::apps_dir();
    let copy = apps.join("bin").join(MODULE);
    let installed = exe.canonicalize().ok().zip(apps.canonicalize().ok()).is_some_and(|(exe, apps)| exe.starts_with(apps));
    Ok((if installed && copy.is_file() { copy } else { exe }, None))
}

/// Whether it's set up, said on `out`: true where speech-dispatcher can
/// find it.
fn status(dirs: &Dirs, out: &mut impl Write) -> bool {
    let script = fs::read_to_string(dirs.script()).ok().filter(|text| is_our_script(text));
    let conf = fs::read_to_string(dirs.conf()).ok();
    let languages: Vec<String> = conf.iter().flat_map(|conf| conf.lines()).filter_map(|line| line.trim().strip_prefix("LanguageDefaultModule ")).filter(|line| line.ends_with(&format!("\"{MODULE}\""))).filter_map(|line| line.split('"').nth(1).map(str::to_string)).collect();
    let said = match (&script, languages.is_empty()) {
        (None, _) => "flow-say isn't set up for speech-dispatcher: `flow-say --speech-dispatcher on` sets it up.\n".to_string(),
        (Some(_), true) => format!("speech-dispatcher offers flow-say's voice ({}), to choose in Orca's Preferences (Speech) or with spd-say -o {MODULE}.\n", dirs.script().display()),
        (Some(_), false) => format!("speech-dispatcher speaks {} in flow-say's voice ({}, {}).\n", languages.join(", "), dirs.script().display(), dirs.conf().display()),
    };
    write!(out, "{said}").ok();
    script.is_some()
}

/// `question` asked on `out`, the answer read from `answers`: Enter or yes
/// is yes, anything else (or nothing more to read) no.
fn asked(question: &str, answers: &mut impl BufRead, out: &mut impl Write) -> bool {
    write!(out, "{question} [Y/n] ").and_then(|()| out.flush()).ok();
    let mut line = String::new();
    matches!(answers.read_line(&mut line), Ok(n) if n > 0) && matches!(line.trim().to_lowercase().as_str(), "" | "y" | "yes")
}

/// A file written whole: through a `.part`, renamed into place.
fn written(path: &Path, text: &str, executable: bool) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("{}: {error}", path.display());
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(failed)?;
    }
    let part = path.with_extension("part");
    fs::write(&part, text).map_err(failed)?;
    #[cfg(unix)]
    if executable {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&part, fs::Permissions::from_mode(0o755)).map_err(failed)?;
    }
    // Windows has no mode to make a file runnable by.
    #[cfg(not(unix))]
    let _ = executable;
    fs::rename(&part, path).map_err(failed)
}

/// `on`: each step asked on `out`, answered from `answers`. `script` is
/// the module's script; `fetching` fetches Kokoro's files.
pub fn on(dirs: &Dirs, place: &Place, script: &str, answers: &mut impl BufRead, out: &mut impl Write, restart: &mut impl Restart, fetching: impl FnOnce(&Place) -> Result<(), String>) -> Result<(), String> {
    let left = Kokoro::v10(place).still_to_fetch();
    if left > 0 {
        if !asked(&format!("flow-say's voice is a {} MB download, from kokoro-onnx's release on GitHub. Fetch it now?", fetch::mb(left)), answers, out) {
            writeln!(out, "Nothing was changed.").ok();
            return Ok(());
        }
        fetching(place)?;
    }
    let path = dirs.script();
    match fs::read_to_string(&path) {
        Ok(text) if !is_our_script(&text) => return Err(format!("{} is there already, and not flow-say's: it's left as it is, and nothing was changed", path.display())),
        Ok(text) if text == script => writeln!(out, "speech-dispatcher's module for flow-say is there already ({}).", path.display()).map_err(|error| error.to_string())?,
        _ => {
            if !asked(&format!("Write {}, so speech-dispatcher offers flow-say's voice beside espeak-ng?", path.display()), answers, out) {
                writeln!(out, "Nothing was changed.").ok();
                return Ok(());
            }
            written(&path, script, true)?;
        }
    }
    // speech-dispatcher finds the module through the data folder.
    fs::create_dir_all(&dirs.data).map_err(|error| format!("{}: {error}", dirs.data.display()))?;
    let conf_path = dirs.conf();
    let languages = languages(place);
    let codes: Vec<&str> = languages.iter().map(|(code, _)| *code).collect();
    let names: Vec<&str> = languages.iter().map(|(_, name)| *name).collect();
    let ours = conf(&dirs.system, &codes);
    let theirs = fs::read_to_string(&conf_path).ok().filter(|text| !is_our_conf(text));
    if let Some(_their_own) = theirs {
        let lines: String = ours.lines().filter(|line| line.starts_with("LanguageDefaultModule")).map(|line| format!("  {line}\n")).collect();
        writeln!(out, "{} is your own, so it's left as it is. To speak {} through flow-say in every app, add:\n{lines}", conf_path.display(), listed(&names)).ok();
    } else if !dirs.system.is_file() {
        writeln!(out, "There's no {} to include, so no settings of yours were written: choose flow-say in each app (Orca: Preferences, Speech).", dirs.system.display()).ok();
    } else if asked(&format!("Speak {} through flow-say in every app that speaks through speech-dispatcher? Other languages stay as they are.", listed(&names)), answers, out) {
        written(&conf_path, &ours, false)?;
    } else if fs::read_to_string(&conf_path).is_ok() {
        fs::remove_file(&conf_path).map_err(|error| format!("{}: {error}", conf_path.display()))?;
        writeln!(out, "Took out {}: choose flow-say in Orca's Preferences (Speech) to hear it there.", conf_path.display()).ok();
    } else {
        writeln!(out, "Choose flow-say in Orca's Preferences (Speech) to hear it there.").ok();
    }
    restarted(restart, answers, out, "so it finds flow-say")
}

/// `off`: what `on` wrote taken away, where it's still as written.
pub fn off(dirs: &Dirs, answers: &mut impl BufRead, out: &mut impl Write, restart: &mut impl Restart) -> Result<(), String> {
    let mut changed = false;
    for (path, ours) in [(dirs.conf(), is_our_conf as fn(&str) -> bool), (dirs.script(), is_our_script)] {
        match fs::read_to_string(&path) {
            Ok(text) if ours(&text) => {
                fs::remove_file(&path).map_err(|error| format!("{}: {error}", path.display()))?;
                writeln!(out, "Took out {}.", path.display()).ok();
                changed = true;
            }
            Ok(text) => {
                let lines: Vec<&str> = text.lines().filter(|line| line.contains(MODULE) && !line.trim_start().starts_with('#')).collect();
                if lines.is_empty() {
                    continue;
                }
                writeln!(out, "{} has been changed since flow-say wrote it, so it's left as it is. Take out these lines:\n{}", path.display(), lines.iter().map(|line| format!("  {line}\n")).collect::<String>()).ok();
            }
            Err(_) => {}
        }
    }
    if !changed {
        writeln!(out, "flow-say wasn't set up for speech-dispatcher: nothing was changed.").ok();
        return Ok(());
    }
    restarted(restart, answers, out, "so it speaks as before")
}

/// speech-dispatcher restarted where it's running and the user agrees.
fn restarted(restart: &mut impl Restart, answers: &mut impl BufRead, out: &mut impl Write, why: &str) -> Result<(), String> {
    if !restart.running() {
        writeln!(out, "speech-dispatcher will see it when it next starts.").ok();
        return Ok(());
    }
    if asked(&format!("Restart speech-dispatcher now, {why}? Orca starts it again by itself."), answers, out) {
        restart.restart()?;
        writeln!(out, "speech-dispatcher was restarted.").ok();
    } else {
        writeln!(out, "speech-dispatcher will see it when it next starts (logging out and in again starts it).").ok();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch home: its folders, a system `speechd.conf`, and a place
    /// whose Kokoro files are there (sparse, the right sizes).
    fn home(name: &str) -> (Dirs, Place) {
        let root = std::env::temp_dir().join(format!("flow-say-speechd-{name}-{}", std::process::id()));
        fs::remove_dir_all(&root).ok();
        let dirs = Dirs { data: root.join("local/share"), modules: root.join("local/libexec/speech-dispatcher-modules"), config: root.join("config/speech-dispatcher"), system: root.join("etc/speechd.conf") };
        written(&dirs.system, "AudioOutputMethod \"pulse\"\n", false).unwrap();
        let place = Place { parts: root.join("parts"), files: root.join("files") };
        let kokoro = Kokoro::v10(&place);
        fs::create_dir_all(&kokoro.folder).unwrap();
        for wanted in kokoro.files() {
            fs::File::create(kokoro.folder.join(wanted.name)).unwrap().set_len(wanted.size).unwrap();
        }
        (dirs, place)
    }

    #[derive(Default)]
    struct Restarts {
        running: bool,
        done: usize,
    }

    impl Restart for Restarts {
        fn running(&self) -> bool {
            self.running
        }

        fn restart(&mut self) -> Result<(), String> {
            self.done += 1;
            Ok(())
        }
    }

    fn turned_on(dirs: &Dirs, place: &Place, answers: &str, restarts: &mut Restarts) -> String {
        let mut out = Vec::new();
        on(dirs, place, &script(Path::new("/apps/bin/flow-say"), None), &mut answers.as_bytes(), &mut out, restarts, |_| panic!("fetched")).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn the_script_runs_the_program_as_the_module_quoted() {
        let text = script(Path::new("/home/a b/it's/flow-say"), Some(Path::new("/tmp/home")));
        assert_eq!(
            text,
            "#!/bin/sh\n# Written by `flow-say --speech-dispatcher on`, so speech-dispatcher offers\n# flow-say's voice; `flow-say --speech-dispatcher off` removes it.\nexport FLOW_SAY_HOME='/tmp/home'\nexec '/home/a b/it'\\''s/flow-say' --speech-dispatcher-module \"$@\"\n"
        );
        assert!(is_our_script(&text));
        assert!(!is_our_script("#!/bin/sh\nexec something\n"));
    }

    #[test]
    fn the_settings_include_the_systems_and_send_its_languages_to_flow_say() {
        let text = conf(Path::new("/etc/speech-dispatcher/speechd.conf"), &["en", "zh"]);
        assert!(text.contains("\nInclude \"/etc/speech-dispatcher/speechd.conf\"\nLanguageDefaultModule \"en\" \"flow-say\"\nLanguageDefaultModule \"zh\" \"flow-say\"\n"));
        assert!(is_our_conf(&text));
        assert!(!is_our_conf(&format!("{text}DefaultRate 40\n")), "a line the user added");
        assert!(!is_our_conf("Include \"/etc/speech-dispatcher/speechd.conf\"\n"));
    }

    #[test]
    fn on_writes_both_and_restarts_and_off_takes_them_away() {
        let (dirs, place) = home("on-off");
        let mut restarts = Restarts { running: true, ..Restarts::default() };
        let said = turned_on(&dirs, &place, "\ny\n\n", &mut restarts);
        assert!(said.contains("Speak English, Spanish, French, Hindi, Italian, Portuguese and Mandarin through flow-say"), "{said}");
        let script = fs::read_to_string(dirs.script()).unwrap();
        assert!(script.contains("exec '/apps/bin/flow-say' --speech-dispatcher-module"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(dirs.script()).unwrap().permissions().mode() & 0o777, 0o755);
        }
        assert_eq!(fs::read_to_string(dirs.conf()).unwrap(), conf(&dirs.system, &["en", "es", "fr", "hi", "it", "pt", "zh"]));
        assert_eq!(restarts.done, 1);
        assert!(is_default(&dirs));
        assert!(dirs.data.is_dir(), "the module is found through it");
        let mut status_said = Vec::new();
        assert!(status(&dirs, &mut status_said));
        assert!(String::from_utf8(status_said).unwrap().starts_with("speech-dispatcher speaks en, es, fr, hi, it, pt, zh in flow-say's voice"));
        // Again, nothing to write but the question of every app.
        let said = turned_on(&dirs, &place, "y\nn\n", &mut restarts);
        assert!(said.contains("is there already"), "{said}");
        let mut out = Vec::new();
        off(&dirs, &mut "\n".as_bytes(), &mut out, &mut restarts).unwrap();
        assert!(!dirs.script().exists() && !dirs.conf().exists());
        assert_eq!(restarts.done, 2);
        assert!(!status(&dirs, &mut Vec::new()));
    }

    #[test]
    fn no_to_a_step_changes_nothing_more() {
        let (dirs, place) = home("no");
        let said = turned_on(&dirs, &place, "n\n", &mut Restarts::default());
        assert!(said.ends_with("Nothing was changed.\n"));
        assert!(!dirs.script().exists());
        // The module, but not every app's default.
        let said = turned_on(&dirs, &place, "y\nn\n", &mut Restarts::default());
        assert!(dirs.script().exists() && !dirs.conf().exists());
        assert!(said.contains("Choose flow-say in Orca's Preferences"), "{said}");
        assert!(!is_default(&dirs));
        written(&dirs.conf(), "DefaultModule flow-say\n", false).unwrap();
        assert!(is_default(&dirs), "the user's own, naming it");
    }

    #[test]
    fn the_users_own_files_are_left_as_they_are() {
        let (dirs, place) = home("theirs");
        written(&dirs.conf(), "DefaultRate 30\n", false).unwrap();
        let said = turned_on(&dirs, &place, "y\n", &mut Restarts::default());
        assert!(said.contains("is your own, so it's left as it is"), "{said}");
        assert!(said.contains("  LanguageDefaultModule \"en\" \"flow-say\"\n"));
        assert_eq!(fs::read_to_string(dirs.conf()).unwrap(), "DefaultRate 30\n");
        // A changed file of ours isn't taken out; the script is.
        written(&dirs.conf(), &format!("{}DefaultRate 30\n", conf(&dirs.system, &["en"])), false).unwrap();
        let mut out = Vec::new();
        off(&dirs, &mut "n\n".as_bytes(), &mut out, &mut Restarts::default()).unwrap();
        let said = String::from_utf8(out).unwrap();
        assert!(said.contains("has been changed since flow-say wrote it") && said.contains("  LanguageDefaultModule \"en\" \"flow-say\""), "{said}");
        assert!(dirs.conf().exists() && !dirs.script().exists());
        // A script of someone else's by its name stops `on` before it writes.
        written(&dirs.script(), "#!/bin/sh\nexec other\n", true).unwrap();
        let mut out = Vec::new();
        assert!(on(&dirs, &place, "x", &mut "y\n".as_bytes(), &mut out, &mut Restarts::default(), |_| Ok(())).is_err());
        assert_eq!(fs::read_to_string(dirs.script()).unwrap(), "#!/bin/sh\nexec other\n");
    }

    #[test]
    fn the_voice_is_fetched_first_where_it_isnt_here_and_asked_about() {
        let (dirs, place) = home("fetch");
        fs::remove_file(Kokoro::v10(&place).folder.join(fetch::MODEL.name)).unwrap();
        let mut out = Vec::new();
        on(&dirs, &place, "x", &mut "n\n".as_bytes(), &mut out, &mut Restarts::default(), |_| panic!("fetched")).unwrap();
        assert!(String::from_utf8(out).unwrap().starts_with("flow-say's voice is a 326 MB download"));
        let mut fetched = false;
        on(&dirs, &place, &script(Path::new("/x"), None), &mut "y\nn\n".as_bytes(), &mut Vec::new(), &mut Restarts::default(), |_| {
            fetched = true;
            Ok(())
        })
        .unwrap();
        assert!(fetched);
    }
}
