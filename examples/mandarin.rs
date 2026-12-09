//! A text's Mandarin phonemes, piece by piece, as `say` gives them to a
//! Mandarin voice, for checking by hand: `cargo run --example mandarin --
//! <espeak-ng's home> <text>…` (or the text on standard input), the home
//! a folder holding `libexec/espeak-ng` and `share/espeak-ng-data`, as
//! `FLOW_SAY_HOME`'s does, for the words in Latin letters.

use std::io::Read;
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((home, words)) = args.split_first() else {
        eprintln!("usage: mandarin <espeak-ng's home> [text…]");
        std::process::exit(2);
    };
    let text = if words.is_empty() {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text).ok();
        text
    } else {
        words.join(" ")
    };
    let home = Path::new(home);
    let program = home.join("libexec").join(format!("espeak-ng{}", std::env::consts::EXE_SUFFIX));
    let espeak = flow_say::phonemes::Espeak::new(&program, &home.join("share"));
    let mandarin = match flow_say::mandarin::Mandarin::load(espeak) {
        Ok(mandarin) => mandarin,
        Err(why) => {
            eprintln!("mandarin: {why}");
            std::process::exit(1);
        }
    };
    for piece in flow_say::text::pieces(&text) {
        match mandarin.phonemes(&[piece.words.as_str()]) {
            Ok(said) => println!("{}{}\t{}{}", piece.words, piece.marks, said[0], flow_say::mandarin::marks(&piece.marks)),
            Err(why) => eprintln!("mandarin: {why}"),
        }
    }
}
