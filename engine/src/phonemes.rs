//! Phonemes from espeak-ng, which is GPL-3.0 and so only ever run as a
//! program of its own (`libexec/espeak-ng`), talked to through its
//! arguments and pipes and never linked (the design's "espeak-ng and the
//! GPL"). It's run as `espeak-ng --path=. -q --ipa -b 1 -v <language>` in
//! the folder holding the download's data, the text on its standard input:
//! the IPA with stress marks that kokoro-onnx gets from phonemizer's
//! espeak backend. The path is `.` because espeak-ng keeps the one it's
//! given in 160 bytes (230 on Windows) and, for a longer one, looks in
//! `/usr/local/share` instead, which a home folder's whole path past 76
//! characters would have it do on the Mac.
//!
//! One run takes all of a `say`'s pieces, a line each, with a line of
//! digits, [`APART`], before and after each one. As tried with 1.52.0
//! (2026-11-16), espeak-ng ends a clause at each line and writes a line for
//! each clause, so the digits come back as a line of their own, the same
//! each time, in every language spoken; their sound is the first line
//! out, and the pieces are what's between them. A piece may come back as
//! several lines, where espeak-ng ends a clause of its own inside it (at a
//! dash, `...` or an abbreviation's stop), and with empty ones, where
//! nothing it can say follows such a stop (`word… \``): a blank line can't
//! keep pieces apart, which the first way tried found on a design doc.
//! Where what comes back doesn't fit, as where a piece is those digits
//! itself, each piece gets a run of its own.

use std::fmt;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// espeak-ng, and the folder holding its `espeak-ng-data`.
#[derive(Debug, Clone, PartialEq)]
pub struct Espeak {
    pub program: PathBuf,
    pub data: PathBuf,
}

/// Why there are no phonemes.
#[derive(Debug, Clone, PartialEq)]
pub struct Failed(pub String);

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Espeak {
    /// Both made whole, since espeak-ng runs in `data`, and a program
    /// named from here (`FLOW_SAY_HOME=target/home`) would be looked for
    /// from there.
    pub fn new(program: &Path, data: &Path) -> Self {
        let whole = |path: &Path| std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        Self { program: whole(program), data: whole(data) }
    }

    /// The phonemes of each of `pieces`, in `language` (espeak-ng's name,
    /// `en-us`). A piece with nothing espeak-ng can say has none.
    pub fn phonemes(&self, language: &str, pieces: &[&str]) -> Result<Vec<String>, Failed> {
        if pieces.is_empty() {
            return Ok(Vec::new());
        }
        let lines: Vec<String> = pieces.iter().map(|piece| one_line(piece)).collect();
        let mut input = format!("{APART}\n");
        for line in &lines {
            input.push_str(&format!("{line}\n{APART}\n"));
        }
        if let Some(apart) = apart(&self.run(language, &input)?, pieces.len()) {
            return Ok(apart);
        }
        lines.iter().map(|line| Ok(clean(&self.run(language, &format!("{line}\n"))?.lines().collect::<Vec<_>>().join(" ")))).collect()
    }

    /// What espeak-ng writes for `input`.
    fn run(&self, language: &str, input: &str) -> Result<String, Failed> {
        let mut child = Command::new(&self.program)
            .current_dir(&self.data)
            .args(["--path=.", "-q", "--ipa", "-b", "1", "-v", language])
            // Its data is the download's, whatever a user's own espeak-ng
            // is told to read.
            .env_remove("ESPEAK_DATA_PATH")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| Failed(format!("{} (run in {}): {error}", self.program.display(), self.data.display())))?;
        let mut stdin = child.stdin.take().expect("its standard input is piped");
        let input = input.to_string();
        // Written on a thread of its own, so a long text can't stop both
        // ends of the pipes at once.
        let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
        let mut output = Vec::new();
        child.stdout.take().expect("its standard output is piped").read_to_end(&mut output).map_err(|error| Failed(error.to_string()))?;
        let mut errors = String::new();
        child.stderr.take().expect("its standard error is piped").read_to_string(&mut errors).ok();
        let status = child.wait().map_err(|error| Failed(error.to_string()))?;
        writer.join().ok();
        if !status.success() {
            let why = errors.lines().find(|line| !line.trim().is_empty()).unwrap_or("it says nothing");
            return Err(Failed(format!("espeak-ng ({language}) {status}: {why}")));
        }
        Ok(String::from_utf8_lossy(&output).into_owned())
    }
}

/// A piece as one line, since a line break ends a clause for espeak-ng.
fn one_line(piece: &str) -> String {
    piece.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The line between pieces: digits, which espeak-ng says in every
/// language, and which a piece is hardly ever on its own.
pub const APART: &str = "9 0 9 0 9";

/// espeak-ng's `output` for `count` pieces, each with [`APART`] before and
/// after it, as each piece's phonemes; none if it doesn't come back as the
/// pieces went.
pub fn apart(output: &str, count: usize) -> Option<Vec<String>> {
    let lines: Vec<&str> = output.lines().map(str::trim).collect();
    // The digits' own sound, as the first line says it.
    let between = *lines.first().filter(|line| !line.is_empty())?;
    let mut said = Vec::with_capacity(count);
    let mut piece: Vec<&str> = Vec::new();
    for line in &lines[1..] {
        if *line == between {
            said.push(clean(&piece.join(" ")));
            piece.clear();
        } else {
            piece.push(line);
        }
    }
    // After the digits that close the last piece, nothing but empty lines.
    (said.len() == count && piece.iter().all(|line| line.is_empty())).then_some(said)
}

/// Phonemes as Kokoro takes them: espeak-ng's language-switch flags
/// (`(fr)`, `(en-us)`) taken out, and its spaces made one.
fn clean(phonemes: &str) -> String {
    let mut kept = String::with_capacity(phonemes.len());
    let mut rest = phonemes;
    while let Some(open) = rest.find('(') {
        let after = &rest[open + 1..];
        match after.find(')') {
            Some(close) if close > 0 && after[..close].chars().all(|c| c.is_ascii_lowercase() || c == '-') => {
                kept.push_str(&rest[..open]);
                rest = &after[close + 1..];
            }
            _ => {
                kept.push_str(&rest[..=open]);
                rest = after;
            }
        }
    }
    kept.push_str(rest);
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How espeak-ng 1.52.0 says [`APART`] in American English.
    const NINES: &str = "nˈaɪn zˈiəɹoʊ nˈaɪn zˈiəɹoʊ nˈaɪn";

    #[test]
    fn each_piece_comes_back_with_its_clauses_joined() {
        let output = format!("{NINES}\nhəlˈoʊ ðˈɛɹ\n{NINES}\nwˈeɪt\nwˈʌt\n{NINES}\naɪ æm fˈaɪn\n{NINES}\n");
        assert_eq!(apart(&output, 3), Some(vec!["həlˈoʊ ðˈɛɹ".into(), "wˈeɪt wˈʌt".into(), "aɪ æm fˈaɪn".into()]));
    }

    #[test]
    fn empty_lines_inside_a_piece_and_a_piece_with_nothing_to_say_are_kept_apart() {
        // As espeak-ng 1.52.0 wrote "word… `", "—" and "hello".
        let output = format!("{NINES}\nwˈɜːd\n\n{NINES}\n\n{NINES}\nhəlˈoʊ\n{NINES}\n");
        assert_eq!(apart(&output, 3), Some(vec!["wˈɜːd".into(), String::new(), "həlˈoʊ".into()]));
    }

    #[test]
    fn output_that_doesnt_fit_the_pieces_is_none() {
        assert_eq!(apart(&format!("{NINES}\nwˈʌn\n{NINES}\n"), 2), None, "too few");
        assert_eq!(apart(&format!("{NINES}\nwˈʌn\n{NINES}\ntˈuː\n{NINES}\n{NINES}\n"), 2), None, "too many");
        assert_eq!(apart(&format!("{NINES}\nwˈʌn\n{NINES}\ntˈuː\n"), 2), None, "the last isn't closed");
        assert_eq!(apart("\nwˈʌn\n", 1), None, "the digits said nothing");
        assert_eq!(apart("", 1), None);
    }

    #[test]
    fn language_switch_flags_are_taken_out_and_parentheses_left() {
        assert_eq!(clean("aɪ lˈʌv (fr)kʁwasɑ̃(en-us) tˈuː"), "aɪ lˈʌv kʁwasɑ̃ tˈuː");
        assert_eq!(clean("(ðɪs) ɪz  (A) fˈaɪn ("), "(ðɪs) ɪz (A) fˈaɪn (");
    }

    /// A stand-in for espeak-ng that prints fixed IPA, a line for each line
    /// it's given, as the real one does for these pieces; and what it was
    /// run with, in `args`, and where, in `in`.
    #[cfg(unix)]
    fn stand_in(name: &str, script: &str) -> (Espeak, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("flow-say-phonemes-{name}-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("share")).unwrap();
        let program = folder.join("espeak-ng");
        std::fs::write(&program, format!("#!/bin/sh\necho \"$@\" > \"{}\"\npwd -P > \"{}\"\n{script}", folder.join("args").display(), folder.join("in").display())).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        (Espeak::new(&program, &folder.join("share")), folder)
    }

    #[cfg(unix)]
    #[test]
    fn one_run_gives_every_piece_and_is_run_with_the_downloads_data() {
        let script = r#"while IFS= read -r line; do
  case "$line" in
    "9 0 9 0 9") echo "nˈaɪn zˈiəɹoʊ nˈaɪn zˈiəɹoʊ nˈaɪn" ;;
    "hello there") echo "həlˈoʊ ðˈɛɹ" ;;
    "how are you") echo "hˈaʊ ɑːɹ jˈuː" ;;
    *) echo "?" ;;
  esac
done"#;
        let (espeak, folder) = stand_in("one-run", script);
        assert_eq!(espeak.phonemes("en-us", &["hello  there", "how are\nyou"]).unwrap(), ["həlˈoʊ ðˈɛɹ", "hˈaʊ ɑːɹ jˈuː"]);
        let args = std::fs::read_to_string(folder.join("args")).unwrap();
        assert_eq!(args.trim(), "--path=. -q --ipa -b 1 -v en-us");
        let ran_in = std::fs::read_to_string(folder.join("in")).unwrap();
        assert_eq!(Path::new(ran_in.trim()), folder.join("share").canonicalize().unwrap());
        std::fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn a_program_and_data_named_from_here_are_made_whole() {
        let espeak = Espeak::new(Path::new("home/libexec/espeak-ng"), Path::new("home/share"));
        let here = std::env::current_dir().unwrap();
        assert_eq!(espeak, Espeak { program: here.join("home/libexec/espeak-ng"), data: here.join("home/share") });
    }

    #[cfg(unix)]
    #[test]
    fn where_one_run_doesnt_fit_each_piece_gets_its_own() {
        // A stand-in that says nothing for the digits between pieces.
        let script = r#"while IFS= read -r line; do if [ "$line" != "9 0 9 0 9" ]; then echo "[$line]"; fi; done"#;
        let (espeak, folder) = stand_in("own-runs", script);
        assert_eq!(espeak.phonemes("en-gb", &["a", "b"]).unwrap(), ["[a]", "[b]"]);
        std::fs::remove_dir_all(folder).ok();
        // And a piece that is the digits itself.
        let script = r#"while IFS= read -r line; do echo "[$line]"; done"#;
        let (espeak, folder) = stand_in("the-digits", script);
        assert_eq!(espeak.phonemes("en-gb", &["a", APART, "b"]).unwrap(), ["[a]", "[9 0 9 0 9]", "[b]"]);
        std::fs::remove_dir_all(folder).ok();
    }

    #[cfg(unix)]
    #[test]
    fn a_failing_espeak_says_why() {
        let (espeak, folder) = stand_in("fails", "echo 'Error processing file' >&2\nexit 1");
        let failed = espeak.phonemes("en-us", &["a"]).unwrap_err();
        assert!(failed.0.contains("Error processing file"), "{failed}");
        std::fs::remove_dir_all(folder).ok();
        let missing = Espeak::new(Path::new("/no/such/espeak-ng"), Path::new("/no"));
        assert!(missing.phonemes("en-us", &["a"]).is_err());
    }

    /// With `FLOW_SAY_MODEL` naming a folder laid out as the download is.
    #[test]
    fn the_real_espeak_ng_keeps_each_piece_apart_in_each_language() {
        let Some(place) = crate::place::tests::real() else { return };
        let espeak = Espeak::new(&place.espeak(), &place.espeak_data());
        let pieces = ["hello there", "he said — then left", "—", "wait... what", "Dr. Smith", "word… `", "it cost 1,234 dollars"];
        let said = espeak.phonemes("en-us", &pieces).unwrap();
        assert_eq!(said.len(), pieces.len());
        assert_eq!(said[0], "həlˈoʊ ðˈɛɹ");
        assert_eq!(said[2], "");
        assert!(said[3].contains(' ') && said[4].contains(' '), "{said:?}");
        assert_eq!(said[5], "wˈɜːd");
        for (language, pieces) in [("en-gb", ["tomato", "hello"]), ("es", ["hola amigo", "cómo estás"]), ("fr-fr", ["bonjour", "je m'appelle Siwis"]), ("hi", ["नमस्ते", "मेरा नाम"]), ("it", ["ciao", "mi chiamo Sara"]), ("pt-br", ["olá", "meu nome é Dora"])] {
            let said = espeak.phonemes(language, &pieces).unwrap();
            assert!(said.len() == 2 && said.iter().all(|phonemes| !phonemes.is_empty()), "{language}: {said:?}");
        }
    }

    /// With `FLOW_SAY_MODEL` naming a folder laid out as the download is:
    /// each voice whose phonemes are espeak-ng's.
    #[test]
    fn the_real_espeak_ng_says_each_voices_line_to_try_it_by() {
        use crate::voices::{self, Language};
        let Some(place) = crate::place::tests::real() else { return };
        let espeak = Espeak::new(&place.espeak(), &place.espeak_data());
        for voice in voices::SPOKEN {
            let language = Language::of(voice).unwrap();
            let Some(espeaks) = language.espeak() else { continue };
            let line = language.hello(&voices::called(voice));
            let pieces = crate::text::pieces(&line);
            let words: Vec<&str> = pieces.iter().map(|piece| piece.words.as_str()).collect();
            let said = espeak.phonemes(espeaks, &words).unwrap();
            assert!(said.len() == words.len() && said.iter().all(|phonemes| !phonemes.is_empty()), "{voice}: {line} is {said:?}");
        }
    }

    /// With `FLOW_SAY_MODEL` naming a folder laid out as the download is:
    /// its data linked into a folder whose path espeak-ng couldn't keep,
    /// as a deep home folder's `Library/Application Support/…` would be.
    #[cfg(unix)]
    #[test]
    fn the_real_espeak_ng_finds_its_data_in_a_folder_past_the_length_it_keeps() {
        let Some(place) = crate::place::tests::real() else { return };
        let top = std::env::temp_dir().join(format!("flow-say-phonemes-deep-{}", std::process::id()));
        let deep = top.join("a".repeat(60)).join("b".repeat(60)).join("c".repeat(60));
        std::fs::create_dir_all(&deep).unwrap();
        std::os::unix::fs::symlink(place.espeak_data().join("espeak-ng-data").canonicalize().unwrap(), deep.join("espeak-ng-data")).unwrap();
        assert!(deep.join("espeak-ng-data").as_os_str().len() > 160, "deep enough to be cut");
        let said = Espeak::new(&place.espeak(), &deep).phonemes("en-us", &["hello there"]);
        std::fs::remove_dir_all(&top).ok();
        assert_eq!(said.unwrap(), ["həlˈoʊ ðˈɛɹ"]);
    }
}
