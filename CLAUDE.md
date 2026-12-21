# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Flow-Say (arcanii/Flow-Say, public, on GitHub) is the app `flow-say`,
whose program is `say`, and the same as `flow-say`: text spoken in
Kokoro's voices, run by the program itself through ONNX Runtime, with the
Mac's flags, people to address by name, and a skill for Flow's
assistant. Flow (arcanii/Flow-Terminal, public, `../Flow-Terminal`)
installs it with `flowapp`, from the catalog in arcanii/Flow-releases
(public). The design, planned with the user on 2026-11-16, is DESIGN.md
(Flow's `docs/design/say.md` until 2026-11-17): build from it, and keep it
up to date. README.md is the manual, and HANDOVER.md where it stands and
what's next: notes between sessions, kept on each computer and out of
the repository (`.gitignore`), as Flow's are.

## Commands

```bash
cargo test                       # unit tests
cargo clippy --all-targets       # no warnings
cargo run --bin say -- --help
scripts/build-espeak-ng.sh --out target/home   # espeak-ng 1.52.0 from its pinned source
scripts/onnxruntime.sh --out target/home       # Microsoft's ONNX Runtime 1.31.0, pinned
FLOW_SAY_HOME=$PWD/target/home cargo run --release --bin say -- "Hello there."   # aloud
FLOW_SAY_HOME=$PWD/target/home cargo run --release --bin say -- -o hello.wav "Hello there."
FLOW_SAY_MODEL=$PWD/target/home cargo test     # with the real espeak-ng, model and voices too
FLOW_SAY_UNIDIC=<folder> cargo test            # with real Japanese too: UniDic unpacked
cargo run --example japanese -- <UniDic's folder> 東京へ行きました。   # a text's Japanese phonemes, piece by piece
cargo run --example unpack_unidic -- <zip> <folder>   # lindera's zip unpacked as say unpacks it
scripts/try-first-time.py --home <dir> --files target/home/kokoro 'address you?=Mika\r' 'sounds: =\r' -- target/release/say hi
FLOW_SAY_HOME=$PWD/target/home scripts/time-module.py target/release/flow-say   # the speech-dispatcher module timed, no sound
mandoc -T lint -W warning man/flow-say.1       # the page, lint-clean
scripts/app-release.sh --unsigned              # the Mac's tarball, made and tried, nothing signed
```

On Windows (PowerShell 7, Visual Studio's C++ tools with CMake; with
`RUSTUP_TOOLCHAIN=stable` where the default Rust is older than
`rust-version`, as Flow's 1.92 is):

```powershell
pwsh scripts\build-espeak-ng.ps1 -Out target\home     # espeak-ng.exe and its data
pwsh scripts\app-release.ps1 -Unsigned                # the tarball, made and tried; its parts in target\apps\parts-windows-x86_64
```

The release script's `lib`, `libexec` and `share` copied into
`target\home` make it a home for `FLOW_SAY_HOME` and `FLOW_SAY_MODEL`.

- `FLOW_SAY_HOME` names one folder for the program's parts and its files
  (`lib/`, `libexec/`, `share/` and `kokoro/`, as the download and
  flowapp's folder have them); the first `say` fetches the model and
  voices into its `kokoro/` (holding `fetching.lock`), a `say` speaking
  aloud holds its `speaking.lock`, and `people.json` is beside them.
  `FLOW_SAY_MODEL` names such a folder for the tests that need the real
  files, which do nothing without it. `FLOW_SAY_FETCH_FROM` names a local
  server (http, `127.0.0.1` or `localhost`) to fetch from instead of
  GitHub, for trying the first time (`scripts/try-first-time.py`, which
  plays sound, so it's not a test). A Japanese voice fetches UniDic into
  `lindera-unidic-6.2.0/` beside them the first time it speaks;
  `FLOW_SAY_UNIDIC` names such a folder for the tests that read real
  Japanese.

- Don't run `cargo fmt`: the code isn't rustfmt-formatted (lines often
  pass 100 columns), as in Flow's repositories. Match the style by hand.
- Comments and docs are plain English that say why; each module starts
  with a `//!` summary. Tests are named as sentences.
- Write everything from scratch, MIT or Apache-2.0 at the user's choice.
  kokoro-onnx (MIT) may be read for how the model is fed, and misaki
  (Apache-2.0) for what Japanese's phonemes are; none of either's code is
  copied (misaki's word list is carried as data). espeak-ng is
  GPL-3.0: it's only ever run as a program of its own (`libexec/`), its
  code never copied into this one, and its source goes up beside every
  release (the design's "espeak-ng and the GPL").
- `flow-sdk` comes by the same tag of arcanii/Flow-SDK as Flow and
  Flow-Utils take it (`v0.1.3`), for its `audio` feature; move them
  together.
- No user or host name in what's committed. People's names in tests are
  made up.
- Never sign, publish or push without the user's word: publishing the
  catalog offers the app to every Flow.

## How it's laid out

- A workspace of two crates at one version (`[workspace.package]`): the
  program, `flow-say` (the root, `src/`), and its engine,
  `flow-say-engine` (`engine/src/`): Kokoro's side, from the text to its
  audio, without the program's flags, people, playing or
  speech-dispatcher, so without flow-sdk. `say`'s `lib.rs` hands the
  engine's modules on by their own names (`flow_say::voices` is the
  engine's `voices`). The engine reads `third_party/` and `packs/` from
  the root. Project Vast's voice helper (`apps/vast-voice`,
  arcanii/Project_Vast) depends on the engine alone, pinned by a git rev
  of this repository, and says `flow_say_engine::VERSION` as the
  Flow-Say it carries: a change to the engine's public items is a change
  to its build too.
- `engine/build.rs`: the version said, `flow_say_engine::VERSION`
  (`FLOW_SAY_VERSION`): `[workspace.package]`'s, with a patch release's
  number after it where `[workspace.metadata.flow-say]` gives one
  (0.1.5.1), which `--flow-say-version` and the module say and the
  release scripts name the download by (DESIGN.md, "Releasing").
- `src/bin/say.rs` and `src/bin/flow-say.rs`: each one call into
  `flow_say::main`, so the same program is built under both names
  (flowapp copies programs and makes no links).
- `src/lib.rs`: `main`, `--version`, `--help`, and `printed` (what a
  flag prints, written at once).
- `src/args.rs`: the flags, as the Mac's `say` reads them (a flag may
  stand among the words, `-vFred`, `--voice=Fred`, `--` ending them),
  into an `Asked`. What's the Mac's is `Asked::HandOff` (`Macs`): a flag
  this one doesn't take, a `-v` that's one name and none of Kokoro's
  (`is_the_macs`; a blend never is), or, with no `-v`, an `-o` that
  isn't a `.wav`. With one of Kokoro's voices, such an `-o` is an error.
- `src/handoff.rs`: on the Mac, `exec`s `/usr/bin/say` by the name `say`
  with exactly the same arguments (SIGPIPE put back to its default
  first), never a `say` found on the PATH; elsewhere each is an error
  (`refused`). Tested with a stand-in in its place (`command`).
- `src/speech.rs`: a `say`'s speech from start to end: the text read,
  cut into pieces, its names put as they're said, given phonemes, put in
  runs, each spoken by the model (`Speaker`) in the voice given or the
  person now's own (`how`), trimmed and followed by its pause, then
  played as soon as it's made (`play`), or with `-o` joined and written
  as a WAV; the first time's greeting (`greeted`), `--setup` and
  `--ready`. A text's parts (`commands`) are its `Step`s: runs, a
  silence (`Sound::Silence`), or pieces on a beat, each fitted to it
  (`on_beat`) and held until the rest can be made in time (`in_time`).
- `src/speechd/`: flow-say as speech-dispatcher's output module on
  Linux, for Orca (the design's "Orca's voice"): `protocol` (commands,
  replies, events, the audio escaped as HDLC escapes, `0x7D` and bit 5),
  `ssml` (marks, breaks, say-as, entities), `module` (`converse`: a
  reading thread that answers at once and a speaking thread that writes
  each event only while its message is still current, under one lock;
  `Settings`, `chosen`, the `Maker` trait), `kokoro` (Kokoro as the module
  speaks it: loaded once, or at start where it's a default, `warm`; eight
  sleeping threads; each run's quiet after it cut, `tight`; short runs'
  audio kept, `Made`), and `setup` (`--speech-dispatcher on`/`off`: the
  script in `~/.local/libexec/speech-dispatcher-modules/`, the user's
  `speechd.conf`, restarted through `systemctl --user`). Tested with a
  stand-in `Maker` through pipes, driven as the server drives it.
- `src/commands.rs`: what's between double brackets among the words:
  the Mac's `[[slnc 500]]`, a silence in milliseconds, and Flow-Say's
  `[[beat 1000]]`, each piece after it on a beat of its own until
  `[[beat 0]]` (`Part`); the rest left out unspoken.
- `src/play.rs`: speaking aloud through flow-sdk's `Audio`, a `Clip` a
  run, sent from a thread of its own once the one before has had its
  length (`Turns`), since the SDK's `Audio` at `v0.1.3` plays clips side
  by side and can't say when one has finished; the output opened with
  silence before the model loads, and `LATENCY` waited after the last;
  a silence asked for played as clips of a second at most (`rest`).
  `one_at_a_time`: the lock that makes a second `say` wait.
- `engine/src/text.rs`: the text cut into sentences and clauses at `. ! ? ; :
  ,` followed by a space (or by kana or a kanji), and at `。！？．、，；：`
  whatever follows, each piece keeping its marks (`Piece`, `Ending`) and
  the closing brackets and quotes right after them (`。」`, `.”`,
  `is_closing`); a blank line ends a sentence. On a beat (`on_beat`), a
  comma cuts with nothing after it too, but not between thousands.
- `engine/src/japanese/`: Japanese's phonemes, Flow-Say's own (the design's
  "Japanese"), as misaki's first G2P gave them to Kokoro: `normalized`
  (misaki's normalizing, NFKC), `numbers` (read in hiragana),
  `Japanese::found` (UniDic's words through lindera, memory-mapped),
  `words` (each by its `Kind`, ASCII letters spelled out as one word),
  `grouped` (misaki's `ja_words.txt`, carried in `third_party/misaki/`),
  `kana` (the kana's sounds and rules), `said` (misaki's spacing) and
  `marks`; all but `found` is tested on words given by hand. `dictionary`:
  lindera's UniDic zip (`ZIP`, pinned), unpacked through a `.part` folder.
- `engine/src/mandarin/`: Mandarin's phonemes, Flow-Say's own (the design's
  "Mandarin"), as misaki's `legacy_call` gave them to Kokoro: `numbers`
  (cn2an's `an2cn` passes, `read_all`), `marked` (misaki's
  `map_punctuation`), Han runs cut into words by jieba-rs (its dictionary
  built in, `third_party/jieba/`), `pinyin` (pypinyin's `lazy_pinyin` in
  TONE3 from its two dictionaries, carried in `third_party/pypinyin/`,
  `Pinyin::cut` its `mmseg`), `ipa` (each syllable's initial and final,
  strict, said by pinyin-to-ipa's sounds with misaki's tone arrows), and
  the words in Latin letters said by espeak-ng's American English, all of
  a `say`'s in one run. `cargo run --example mandarin -- target/home
  <text>` prints a text's phonemes piece by piece.
- `engine/src/phonemes.rs`: espeak-ng run as a program (`-q --ipa -b 1 -v
  <lang>`), all of a `say`'s pieces in one run with a line of digits
  (`APART`) before and after each, since espeak-ng writes a line per
  clause and a blank line can't keep pieces apart; where what comes back
  doesn't fit, a run per piece. Its language-switch flags are taken out.
- `engine/src/tokens.rs`: Kokoro's vocabulary, from `third_party/kokoro/config.json`
  (`include_str!`), and runs of at most 510 ids: whole sentences while
  they fit, then clauses, words, and pieces of a word. `growing`, the
  runs a `say` speaks: the first sentence alone, then each run at most
  three times the one before; `clause_first`, the module's, the first
  sentence's first clause alone.
- `engine/src/voices.rs`: all 54 voices spoken and their languages (`SPOKEN`,
  `Language`, by a name's first letter; `Language::espeak` is none for
  Japanese and Mandarin), `-v '?'`'s lines (`listed`, as the Mac's `say`
  lays its own out: `Language::hello` in each language, `called` the
  voice's name, in Devanagari for Hindi's, katakana for Japanese's and
  characters for Mandarin's), blends
  (`Blend::read`: `af_heart+af_nicole`, `af_heart:70+af_nicole:30`,
  shares made parts of their sum, the first voice's language), and the
  `.npz` reader (`Npz`, through `zip`, one `.npy` at a time, only the
  voices a blend names); a `Voice`'s style for n ids is row n − 1, a
  blend's its voices' rows times their shares, summed.
- `engine/src/zip.rs`: a zip's central directory (ZIP64's too), a stored file
  read (`stored`, the voices) or unpacked, deflated through miniz_oxide,
  its CRC-32 checked (`unpack`, UniDic's).
- `engine/src/model.rs`: ONNX Runtime loaded by its full path (`ort::init_from`,
  `load-dynamic`), once a process (`Runtime`, `Model::open` for each model),
  a run ended from another thread by a `Stopper` (run options' terminate), on Windows with `lib\` looked in first for the Visual
  C++ runtime it needs, which the download carries there (`look_beside`,
  `SetDllDirectoryW`; the programs link their own C runtime statically,
  `.cargo/config.toml`), the model's inputs named as it says it takes
  them, and the audio trimmed of its silent ends (`trimmed`) with pauses
  between runs (`pause`).
- `engine/src/fetch.rs`: Kokoro's two files (`MODEL`, `VOICES`: names, sizes and
  SHA-256s; UniDic's zip is `japanese::dictionary::ZIP`), each from its
  release (`source`), fetched with ureq into `.part`, checked, renamed into place,
  taken up again with a range, redirects followed by hand and only to
  GitHub's hosts over https (`Hosts`); tested against a local server.
- `engine/src/place.rs`: where its parts and files are: `FLOW_SAY_HOME`, beside
  its canonical path, or flowapp's folder at `installed.json`'s version;
  the locks (`Place::lock`, `Place::fetching`, held with `hold`) and
  `people.json` are in the files' folder.
- `src/people.rs`: `people.json` (`People`, `Person`), `--person`,
  `--who`, `--people` and `--forget`, and `People::parts`: a name in the
  text put as it's said in the voice's language, a respelling among the
  words where the language reads its letters (`Script`, so kana never
  reaches English's espeak-ng) or IPA as a part of its own.
- `src/first.rs`: the first time and `--setup`: the user asked how to
  address them (`ask_name`) while Kokoro's files are fetched, then their
  name spoken until it sounds right (`sounds_right`).
- `engine/src/first.rs`: Kokoro's files fetched with a line for each and
  a progress line (`fetched`), or on a thread while the user is asked
  something (`Fetching`); and UniDic for a Japanese voice (`dictionary`),
  fetched then unpacked with the fetching lock held. `say`'s `first`
  hands these on by the same names.
- `engine/src/wav.rs`: the WAV's header and 16-bit samples, and `is_named`
  (`.wav` in any case).
- `scripts/try-first-time.py`: the first time in a pty, a local server
  standing in for GitHub, each answer typed once its question shows.
- `scripts/build-espeak-ng.sh`: espeak-ng from its pinned tarball with its
  autotools, without audio, MBROLA, sonic, Klatt or speechPlayer, the
  seven languages' data only; part of espeak-ng's Corresponding Source.
  `scripts/build-espeak-ng.ps1` is Windows' (CMake and MSVC, given
  `SONIC_LIB` and `SONIC_INC` so nothing is fetched, the tarball's one link
  made a copy, a header of its own forced in for MSVC 14.5's
  `__has_include_next`, the data compiled as the autotools compile it, byte
  for byte the Mac's). `scripts/onnxruntime.sh`:
  Microsoft's release, checked, its library laid out as the download has
  it.
- `scripts/app-release.sh` (Mac), `app-release-linux.sh` and
  `app-release.ps1`: the download, as Flow-Phonebook's are made (below);
  `scripts/notices.sh` writes its THIRD-PARTY-NOTICES.txt on the Mac and
  Linux, and the `.ps1` the same on Windows. `app-release.ps1` also holds
  each DLL it carries to Microsoft's own signature
  (`scripts/microsoft-signed.ps1`, `Assert-MicrosoftSigned`: Authenticode
  valid, a Microsoft Corporation signer, and a chain ending at a root
  pinned by thumbprint, Microsoft Root Certificate Authority 2011), with
  `-SkipBuild` too, besides the pinned SHA-256s.
- `man/flow-say.1`: the page, in mdoc, lint-clean; the download carries
  it as `share/man/man1/flow-say.1`, with `say.1` a `.so` of it. A test
  (`args`) checks it names every flag.
- `third_party/`: what's pinned and why, and how to update it, for
  espeak-ng, ONNX Runtime and Kokoro's vocabulary (whose `config.json`
  is carried byte for byte).
- `skills/say/SKILL.md`: the skill the download carries, off until the
  user turns it on in Flow's Settings → Skills (`flow-say:say`).

## Releasing

As Flow-Phonebook's and Flow-Utils' downloads are made (Flow's CLAUDE.md,
"Apps (flowapp)"): one tarball per system and chip, made on that system,
holding `bin/say` and `bin/flow-say` (the same program),
`lib/libonnxruntime.dylib` (`.so.1`, `onnxruntime.dll` with the Visual
C++ runtime's four DLLs, pinned in `app-release.ps1` and
`third_party/onnxruntime/README.md`),
`libexec/espeak-ng`, `share/espeak-ng-data/`, the page, the skill, the
licenses and `THIRD-PARTY-NOTICES.txt` (espeak-ng's four license files
and where its source is, ONNX Runtime's `LICENSE` and
`ThirdPartyNotices.txt`, on Windows the Visual C++ runtime's, Kokoro's
vocabulary, then Flow's
`third_party_notices` for the crates). Each script also makes
`target/apps/espeak-ng-<v>-source.tar.gz`: upstream's tarball, both build
scripts and `third_party/espeak-ng/README.md`, which goes up beside every
release (GPL-3.0). Each unpacks what it made and tries it:
`--flow-say-version`, `-v '?'`, espeak-ng's phonemes, speaking to a WAV
(the library loading and the model), with Kokoro's files from
`target/home` (`--kokoro`), and no build folder named. The Mac's signs the
programs, espeak-ng and the library with the Developer ID (the library
again over Microsoft's signature, for the hardened runtime), Linux's
checks glibc 2.31 over all four, Windows' leaves the programs unsigned as
Flow's are. `--unsigned` (`-Unsigned`) stops once the tarball is made and
tried. Never sign, publish or push without the user's word: publishing
the catalog offers the app to every Flow.
