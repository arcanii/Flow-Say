# Contributing to Flow-Say

Thank you for helping. This page says how to build Flow-Say and test it,
the house style its code and words keep, where a design goes, and how to
file an issue or open a pull request. GitHub links this page from every
new issue and pull request.

Everyone here keeps Flow-Say's [code of conduct](CODE_OF_CONDUCT.md).

[CLAUDE.md](CLAUDE.md) holds the architecture notes: what each module
does, how the text becomes phonemes, runs and speech, and how a release is
made. It's written for Claude Code, but it reads as a guide for anyone.
[DESIGN.md](DESIGN.md) is the design, and [README.md](README.md) the
manual.

## Building and testing

Flow-Say is one Cargo package, `flow-say`, whose program is built under two
names, `say` and `flow-say`. It runs Kokoro's model through Microsoft's ONNX
Runtime, loaded as a library, and espeak-ng as a program of its own, so
trying it for real needs both of them in a folder `FLOW_SAY_HOME` names.

**What each system needs:**

- **Every system:** stable Rust, at least the `rust-version` in
  [Cargo.toml](Cargo.toml) (`rustup`). Flow-Say takes Flow's SDK from the
  public [arcanii/Flow-SDK](https://github.com/arcanii/Flow-SDK) by a git
  tag, so the first build needs the network.
- **macOS:** Xcode's command line tools (`xcode-select --install`), and
  autoconf, automake, libtool and pkg-config for espeak-ng (Homebrew has
  them).
- **Linux:** a C compiler, and autoconf, automake, libtool and pkg-config
  for espeak-ng.
- **Windows:** PowerShell 7, and Visual Studio's C++ tools with CMake.

**Build, run and test:**

```bash
cargo test
```

```bash
cargo clippy --all-targets
```

```bash
scripts/build-espeak-ng.sh --out target/home
```

```bash
scripts/onnxruntime.sh --out target/home
```

```bash
FLOW_SAY_HOME=$PWD/target/home cargo run --release --bin say -- "Hello there."
```

- The first `say` fetches Kokoro's model (325 MB) and voices (28 MB) into
  `target/home/kokoro/`, each checked against the SHA-256 the program
  carries. On Windows, `pwsh scripts\build-espeak-ng.ps1 -Out target\home`
  builds espeak-ng, and CLAUDE.md's Commands section says how to get ONNX
  Runtime's library there.
- `cargo test` alone runs everything that needs no files from outside. The
  tests that use the real espeak-ng, model and voices run only where
  `FLOW_SAY_MODEL` names such a folder, and the ones that read real
  Japanese only where `FLOW_SAY_UNIDIC` names UniDic unpacked:

  ```bash
  FLOW_SAY_MODEL=$PWD/target/home cargo test
  ```

- `cargo clippy --all-targets` reports no warnings, and new code should
  add none.
- `mandoc -T lint -W warning man/flow-say.1` keeps the page lint-clean, and
  a test checks that it names every flag.
- CLAUDE.md's Commands section lists the rest: the examples that print a
  text's phonemes piece by piece, and `scripts/try-first-time.py`, which
  plays the first time through in a pty against a local server.

Say in your pull request which systems you built and tested on, since the
playing, the locks and the library loading differ on each.

## House style

- **Don't run `cargo fmt`.** The code isn't rustfmt-formatted (lines often
  pass 100 columns), as in Flow's repositories. Match the surrounding style
  by hand.
- **Comments and docs are plain English that say why**, not what the code
  already says. Each module starts with a `//!` summary.
- **Tests are named as sentences**, saying what holds.
- **Code is written from scratch**, MIT or Apache-2.0 at the user's choice.
  Another project may be read for how it works, as CLAUDE.md says of
  kokoro-onnx and misaki, but none of its code is copied. espeak-ng is
  GPL-3.0: it's only ever run as a program of its own, and its code never
  copied in. Data carried from another project goes in `third_party/`,
  pinned, with its license and how to update it.
- **No user or host name** in what's committed, in code, tests, docs or
  pictures. People's names in tests are made up.
- **Commit messages** have an imperative subject ("Read Mandarin's
  numbers in Chinese") and a body that explains the change. They end with
  what was checked, on which system, and what wasn't built there.
- **The manual follows the code.** A change to a flag or to what `say`
  does updates README.md and `man/flow-say.1` in the same pull request,
  and DESIGN.md where the design changes.

## Designs

The design, agreed before a part is built, is [DESIGN.md](DESIGN.md), kept
up to date as it changes. For anything larger than a fix, open an issue
first and agree the design there.

## Filing an issue

Use the issue forms: **Bug report** or **Feature request**.

- Search the open issues first, in case it's there already.
- For a bug, give Flow-Say's version (`say --flow-say-version`), your system
  and its version, how you installed it, the voice, and the words that show
  it.
- Leave out anything secret, and check that what you paste shows no user
  name, computer name or folder you'd rather keep to yourself. `say
  --people` lists the names Flow-Say keeps: leave those out too, unless
  they're what goes wrong.
- **Don't report a security hole in a public issue.** Report it privately
  through the repository's **Security** tab (**Report a vulnerability**), as
  [SECURITY.md](SECURITY.md) says.

## Opening a pull request

1. Fork the repository and branch from `master`.
2. Keep each pull request to one change, with its tests, and its page of
   the manual.
3. Run `cargo test` and `cargo clippy --all-targets` on every system you
   can, with `FLOW_SAY_MODEL` where the change touches speech, and say
   which in the pull request.
4. Fill in the pull request's template, which asks for the same.

Flow-Say is licensed under the [MIT License](LICENSE-MIT) or the [Apache
License, Version 2.0](LICENSE-APACHE), at your choice, and a contribution
is taken under both: opening a pull request says you have the right to
offer it so. There's nothing to sign, no contributor agreement and no
sign-off on each commit, as for Flow.

Flow-Say's releases, their signing and their entries in flowapp's catalog
are made by the maintainer with `scripts/app-release*`; a pull request
never needs to touch them.

## Forks

A fork is welcome, under the MIT License or Apache-2.0, but Flow's name
isn't covered by either: it's arcanii's mark, and [Flow's brand
license](https://github.com/arcanii/Flow-Terminal/blob/master/docs/brand/LICENSE-brand.txt)
says how it may be used. A fork that's built and handed to anyone,
published or released takes a name of its own and doesn't present itself
as Flow-Say, as arcanii's, or as an official release. It may say in plain
text that it's based on Flow-Say by arcanii, with a link to this
repository.
