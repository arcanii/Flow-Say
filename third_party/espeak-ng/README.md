# espeak-ng

Flow-Say gives Kokoro its phonemes with espeak-ng: `espeak-ng -q --ipa`,
the text on its standard input and the IPA on its standard output
(`engine/src/phonemes.rs`). The download carries it as `libexec/espeak-ng`, with
its data in `share/espeak-ng-data/`, out of the tabs' PATH.

- **espeak-ng 1.52.0** (2024-12-12), the newest release on 2026-11-16, from
  <https://github.com/espeak-ng/espeak-ng/releases/tag/1.52.0>. The release
  carries no source tarball of its own, so the source is GitHub's tarball
  of its tag:
  <https://github.com/espeak-ng/espeak-ng/archive/refs/tags/1.52.0.tar.gz>,
  17,739,803 bytes, SHA-256
  `bb4338102ff3b49a81423da8a1a158b420124b055b60fa76cfb4b18677130a23`
  (downloaded 2026-11-16).
- It isn't kept in this repository: `scripts/build-espeak-ng.sh` fetches it
  into `target/espeak-ng/`, checks its SHA-256, and builds it.
- Built with its own autotools (configure's `--without-pcaudiolib`,
  `--without-sonic`, `--without-mbrola`, `--without-klatt`,
  `--without-speechplayer` and `--without-async`; its CMake fetches sonic
  from git even when it isn't used), linked to its own library
  statically, and with the dictionaries of the seven languages spoken
  only: `en`, `es`, `fr`, `hi`, `it` and `pt`, about 1.8 MB of data. On the
  Mac it takes 17 seconds and needs autoconf, automake, libtool and
  pkg-config (Homebrew's). The program links only the system's libSystem
  and libc++. On Linux (Ubuntu 26.04, 2026-11-17) it takes 7 seconds with
  the same tools from apt, and the program asks for libc and libm alone,
  built with gcc or with zig's cc for glibc 2.31 (glibc 2.29 at most,
  then): its forced C++ linking brings in no libstdc++. Its data is
  byte for byte the Mac's.

## The GPL

espeak-ng is GPL-3.0 (its `COPYING`; some of its files are under other
licenses, listed in its README). Flow-Say never links it or builds it into
its own code: it runs it as a separate program, talking to it only through
its arguments and pipes, as Flow runs BusyBox
(`windows/third_party/busybox/README.md` in Flow). Flow-Say's own code stays
MIT or Apache-2.0, and none of espeak-ng's code is copied into it. Every
release that carries `espeak-ng` must:

- **include its license:** GPL-3.0's text in the download's
  `THIRD-PARTY-NOTICES.txt`, with a line saying where its source is;
- **offer its Corresponding Source from the same place as the download:**
  each release `flow-say-v<version>` in arcanii/Flow-releases carries
  `espeak-ng-1.52.0-source.tar.gz` beside the tarballs: upstream's tarball
  above, with `scripts/build-espeak-ng.sh` (and Windows' `.ps1`, and any
  patch), since the scripts that control compiling are part of it. The
  release scripts print the command that uploads it. **Always upload it.**

## Updating

1. See whether espeak-ng has a newer release, and read its ChangeLog for
   what changes in the IPA it writes: Kokoro was trained on espeak-ng's
   IPA, so a change there changes how the voices sound.
2. Download its tag's tarball, take its SHA-256, and update `VERSION` and
   `SHA256` in `scripts/build-espeak-ng.sh` (and Windows' script) and the
   version and hash above.
3. Build it, run `cargo test` with `FLOW_SAY_MODEL` (CLAUDE.md), and
   listen to a sentence in each language.
