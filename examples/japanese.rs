//! A text's Japanese phonemes, piece by piece, as `say` gives them to a
//! Japanese voice, for checking by hand: `cargo run --example japanese --
//! <UniDic's folder> <text>…` (or the text on standard input).

use std::io::Read;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((folder, words)) = args.split_first() else {
        eprintln!("usage: japanese <UniDic's folder> [text…]");
        std::process::exit(2);
    };
    let text = if words.is_empty() {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text).ok();
        text
    } else {
        words.join(" ")
    };
    let japanese = match flow_say::japanese::Japanese::load(std::path::Path::new(folder)) {
        Ok(japanese) => japanese,
        Err(why) => {
            eprintln!("japanese: {why}");
            std::process::exit(1);
        }
    };
    for piece in flow_say::text::pieces(&text) {
        match japanese.phonemes(&[piece.words.as_str()]) {
            Ok(said) => println!("{}{}\t{}{}", piece.words, piece.marks, said[0], flow_say::japanese::marks(&piece.marks)),
            Err(why) => eprintln!("japanese: {why}"),
        }
    }
}
