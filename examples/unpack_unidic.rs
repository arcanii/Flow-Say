//! Unpacks lindera's UniDic zip as `say` does the first time a Japanese
//! voice speaks, for trying it by hand: `cargo run --example unpack_unidic
//! -- <zip> <folder>` (the zip is deleted once it's unpacked).

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [zip, into] = args.as_slice() else {
        eprintln!("usage: unpack_unidic <zip> <folder>");
        std::process::exit(2);
    };
    let at = std::time::Instant::now();
    if let Err(why) = flow_say::japanese::dictionary::unpack(std::path::Path::new(zip), std::path::Path::new(into)) {
        eprintln!("unpack_unidic: {why}");
        std::process::exit(1);
    }
    eprintln!("unpacked in {:.2?}", at.elapsed());
}
