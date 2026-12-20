//! The first time `say` speaks, and `--setup` (the design's "The first
//! time"). Kokoro's files are fetched by the engine where they aren't
//! there yet ([`fetched`]). Where the user is there to be asked (standard
//! input and standard error both terminals) and hasn't been yet, the
//! fetching goes on a thread ([`Fetching`]) while they're asked how to
//! address them ([`ask_name`]); once the files are here, their name is
//! spoken and they're asked whether it sounded right, until it does
//! ([`sounds_right`]). Elsewhere (the assistant, a script, a pipe) nothing
//! is asked and nobody is added. A Japanese voice's dictionary is fetched
//! and unpacked the same way, the first time one speaks ([`dictionary`]).

use std::io::{BufRead, IsTerminal, Write};

use crate::people::People;

pub use flow_say_engine::first::{dictionary, fetched, Fetching};

/// Whether the user is there to be asked: standard input and standard
/// error both terminals.
pub fn asked_here() -> bool {
    std::io::stdin().is_terminal() && std::io::stderr().is_terminal()
}

/// Asks on `out` how to address the user, reading the answer from
/// `lines`: their name, or nothing where they press Enter (or there's
/// nothing more to read).
pub fn ask_name(lines: &mut impl BufRead, out: &mut impl Write) -> Option<String> {
    write!(out, "How should I address you? (Enter skips) ").and_then(|()| out.flush()).ok();
    answer(lines)
}

/// The person now's name spoken (`hello`, given the list as it is) and the
/// user asked on `out` whether it sounded right, a respelling (or IPA
/// between slashes) read from `lines` each time and spoken again, until
/// they press Enter.
pub fn sounds_right(people: &mut People, lines: &mut impl BufRead, out: &mut impl Write, mut hello: impl FnMut(&People) -> Result<(), String>) -> Result<(), String> {
    while let Some(name) = people.now().map(|now| now.name.clone()) {
        hello(people)?;
        write!(out, "Did that sound right? Press Enter if so, or type it the way it sounds: ").and_then(|()| out.flush()).ok();
        let Some(said) = answer(lines) else { break };
        people.choose(&name, Some(&said), None, None);
    }
    Ok(())
}

/// What's said to the person now the first time: `Hello, Mika.`
pub fn greeting(people: &People) -> Option<String> {
    people.now().map(|now| format!("Hello, {}.", now.name))
}

/// Asks on `out` whether to fetch the voice, `mb` of it, for `--hello`,
/// reading the answer from `lines`: Enter or yes fetches it, anything else
/// (or nothing more to read) doesn't, and says how to hear it later.
pub fn fetch_to_introduce(lines: &mut impl BufRead, out: &mut impl Write, mb: u64) -> bool {
    write!(out, "flow-say would like to introduce itself. Its voice is a {mb} MB download. Fetch it now? [Y/n] ").and_then(|()| out.flush()).ok();
    let mut line = String::new();
    let yes = matches!(lines.read_line(&mut line), Ok(n) if n > 0) && matches!(line.trim().to_lowercase().as_str(), "" | "y" | "yes");
    if !yes {
        writeln!(out, "Type flow-say --hello whenever you'd like to hear it.").ok();
    }
    yes
}

/// A line read, or nothing for an empty one or the end.
fn answer(lines: &mut impl BufRead) -> Option<String> {
    let mut line = String::new();
    match lines.read_line(&mut line) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(line.trim().to_string()).filter(|line| !line.is_empty()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_given_is_the_answer_and_enter_or_the_end_skips() {
        let mut out = Vec::new();
        assert_eq!(ask_name(&mut "  Mika \n".as_bytes(), &mut out).as_deref(), Some("Mika"));
        assert_eq!(String::from_utf8(out).unwrap(), "How should I address you? (Enter skips) ");
        assert_eq!(ask_name(&mut "\n".as_bytes(), &mut Vec::new()), None);
        assert_eq!(ask_name(&mut "".as_bytes(), &mut Vec::new()), None);
    }

    #[test]
    fn the_voice_is_fetched_to_introduce_itself_on_enter_or_yes_alone() {
        for (answer, yes) in [("\n", true), ("y\n", true), (" Yes \n", true), ("n\n", false), ("no\n", false), ("maybe\n", false), ("", false)] {
            let mut out = Vec::new();
            assert_eq!(fetch_to_introduce(&mut answer.as_bytes(), &mut out, 354), yes, "{answer:?}");
            let said = String::from_utf8(out).unwrap();
            assert!(said.starts_with("flow-say would like to introduce itself. Its voice is a 354 MB download. Fetch it now? [Y/n] "), "{said}");
            assert_eq!(said.contains("flow-say --hello whenever"), !yes, "{answer:?}: {said}");
        }
    }

    #[test]
    fn the_name_is_said_again_with_each_respelling_until_enter() {
        let mut people = People::default();
        people.choose("Mika", None, None, None);
        let mut heard = Vec::new();
        let mut out = Vec::new();
        sounds_right(&mut people, &mut "Meeka\n/mˈiːkə/\n\n".as_bytes(), &mut out, |people| {
            heard.push(people.parts(&greeting(people).unwrap(), crate::voices::Language::AmericanEnglish));
            Ok(())
        })
        .unwrap();
        use crate::people::Part::{Phonemes, Words};
        assert_eq!(heard, [vec![Words("Hello, Mika.".into())], vec![Words("Hello, Meeka.".into())], vec![Words("Hello, ".into()), Phonemes("mˈiːkə".into()), Words(".".into())]]);
        assert_eq!(people.now().unwrap().said, "/mˈiːkə/");
        assert_eq!(String::from_utf8(out).unwrap().matches("Did that sound right?").count(), 3);
    }

    #[test]
    fn nobody_now_hears_nothing() {
        let mut people = People::default();
        sounds_right(&mut people, &mut "Meeka\n".as_bytes(), &mut Vec::new(), |_| panic!("spoke")).unwrap();
        assert_eq!(greeting(&people), None);
    }
}
