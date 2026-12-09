//! The Mac's own `say`, for what's asked of it that this one doesn't do
//! ([`Macs`]: a flag of its own, a voice Kokoro hasn't, or an `-o` that
//! isn't a `.wav` with no `-v`). On the Mac it's `exec`d in this one's
//! place with exactly the same arguments, so `flowapp first say` breaks no
//! script written for it, and what it does with them (a voice it doesn't
//! know spoken in its default, `-o out` made `out.aiff`) and its exit code
//! are its own. It's always `/usr/bin/say`, never a `say` found on the
//! PATH, where this one could be found again. Windows and Linux have no
//! `say` of their own, so there each is an error.

use std::ffi::OsString;
use std::process::ExitCode;

use crate::args::Macs;

/// Where the Mac's own `say` is: always there.
#[cfg(target_os = "macos")]
pub const SYSTEMS: &str = "/usr/bin/say";

/// The Mac's own `say`, in this one's place, with exactly the same
/// arguments.
#[cfg(target_os = "macos")]
pub fn hand_off(name: &str, _macs: &Macs, given: &[OsString]) -> ExitCode {
    use std::os::unix::process::CommandExt;
    // SAFETY: nothing else runs yet; it's put back so the Mac's say dies
    // of a closed pipe as it would started from a shell.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    let error = command(std::path::Path::new(SYSTEMS), given).exec();
    eprintln!("{name}: {SYSTEMS}: {error}");
    ExitCode::FAILURE
}

/// `program` run by the name `say`, as if the Mac's had been typed, with
/// `given` as they came, words that aren't UTF-8 too.
#[cfg(target_os = "macos")]
fn command(program: &std::path::Path, given: &[OsString]) -> std::process::Command {
    use std::os::unix::process::CommandExt;
    let mut command = std::process::Command::new(program);
    command.arg0("say").args(given);
    command
}

/// Windows and Linux have no `say` of their own to hand it to.
#[cfg(not(target_os = "macos"))]
pub fn hand_off(name: &str, macs: &Macs, _given: &[OsString]) -> ExitCode {
    eprintln!("{name}: {}", refused(macs));
    ExitCode::FAILURE
}

/// Why it isn't done where there's no `say` of the Mac's to do it.
#[cfg(any(not(target_os = "macos"), test))]
fn refused(macs: &Macs) -> String {
    match macs {
        Macs::Flag(flag) => format!("{flag} is the Mac's say's, which this one doesn't do\n{}", crate::USAGE),
        Macs::Voice(voice) if voice.trim().is_empty() => "-v names no voice (say -v '?' lists them)".into(),
        Macs::Voice(voice) => format!("{voice}: not one of the voices it speaks (say -v '?' lists them)"),
        Macs::Out(out) => format!("{}: only a .wav is written", out.display()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_theres_no_macs_say_each_is_refused_with_why() {
        assert_eq!(refused(&Macs::Flag("--progress".into())), format!("--progress is the Mac's say's, which this one doesn't do\n{}", crate::USAGE));
        assert_eq!(refused(&Macs::Voice("Samantha".into())), "Samantha: not one of the voices it speaks (say -v '?' lists them)");
        assert_eq!(refused(&Macs::Voice(" ".into())), "-v names no voice (say -v '?' lists them)");
        assert_eq!(refused(&Macs::Out("out.aiff".into())), "out.aiff: only a .wav is written");
    }

    /// A stand-in in the Mac's `say`'s place, printing each argument it's
    /// given between brackets, a line each.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_macs_say_is_given_exactly_the_same_arguments() {
        use std::os::unix::ffi::OsStringExt;
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("flow-say-handoff-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let stand_in = folder.join("say");
        std::fs::write(&stand_in, "#!/bin/sh\nfor arg in \"$@\"; do printf '[%s]\\n' \"$arg\"; done\n").unwrap();
        std::fs::set_permissions(&stand_in, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut given: Vec<OsString> = ["-v", "Samantha", "two  spaces", "", "-o", "out.aiff", "--", "-r"].map(OsString::from).to_vec();
        given.push(OsString::from_vec(b"caf\xe9".to_vec()));
        let output = command(&stand_in, &given).output().unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout, b"[-v]\n[Samantha]\n[two  spaces]\n[]\n[-o]\n[out.aiff]\n[--]\n[-r]\n[caf\xe9]\n");
        std::fs::remove_dir_all(folder).ok();
    }
}
