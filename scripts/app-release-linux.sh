#!/usr/bin/env bash
# Make Flow-Say's download for flowapp on Linux, as Flow-Phonebook's
# scripts/app-release-linux.sh makes its own: build say and flow-say against
# glibc 2.31 with cargo-zigbuild (as Flow's package.sh builds Flow), build
# espeak-ng from its pinned source with zig's cc for the same glibc
# (scripts/build-espeak-ng.sh), take ONNX Runtime's library from Microsoft's
# own release (scripts/onnxruntime.sh), pack them with the page, the skill
# and the notices as target/apps/flow-say-<version>-linux-<arch>.tar.gz,
# unpack that into a scratch folder and try it. Then, given its signature
# by Flow's update key, write its entry into flowapp's catalog (apps.json)
# with Flow's examples/app_catalog.rs, run from a checkout of Flow. It also
# makes espeak-ng's Corresponding Source, target/apps/espeak-ng-<v>-source.tar.gz,
# the same as the Mac's, which goes up beside every release (GPL-3.0).
#
#   scripts/app-release-linux.sh [--glibc <version> | --native] [--skip-build] [--kokoro <dir>] [--flow <dir>]
#   scripts/app-release-linux.sh (--signature <base64> | --key-file <file>) [--catalog <file>] [--flow <dir>]
#
# The tarball holds bin/say and bin/flow-say (the same program),
# lib/libonnxruntime.so.1, libexec/espeak-ng, share/espeak-ng-data/,
# share/man/man1/flow-say.1 with say.1 pointing at it, skills/say/SKILL.md,
# LICENSE-MIT, LICENSE-APACHE, THIRD-PARTY-NOTICES.txt and flowapp.json, which
# tells flowapp to run flow-say --hello once it's installed.
#
# Its first step was first run on Linux (Ubuntu 26.04, x86-64) on
# 2026-11-17, as written: the tarball made and tried. Its second, the
# entry for a signed tarball, hasn't run yet.
#
# The update key's private half isn't on a Linux computer (Flow's
# linux/RELEASING.md), so this goes in two steps, as Flow's own apps do. The
# first makes the tarball and says what's next: it goes on the release in
# arcanii/Flow-releases and is signed on the Mac from there (Flow's
# windows/scripts/sign-release.sh). The second, given that signature, writes
# the entry for the tarball as the first made it; with --key-file it signs
# here instead (Flow's examples/update_key.rs). Publish only when asked.
#
# Options:
#   --glibc <version>   the glibc to build for (default 2.31)
#   --native            build with plain cargo and cc, for this computer's glibc and newer
#   --skip-build        pack what target/ has already
#   --kokoro <dir>      a folder whose kokoro/ holds Kokoro's model and voices,
#                       to try the download speaking with (default target/home;
#                       they're fetched there, 354 MB, where they aren't yet)
#   --signature <sig>   the tarball's signature, from sign-release.sh on the Mac
#   --key-file <file>   sign here with the key's file instead
#   --catalog <file>    the catalog to write into (default target/apps/apps.json)
#   --flow <dir>        a checkout of Flow, for its tools (default ../Flow-Terminal
#                       beside this repository, or $FLOW_TERMINAL)

set -euo pipefail

RELEASES="arcanii/Flow-releases"
CATALOG_URL="https://raw.githubusercontent.com/$RELEASES/main/apps.json"
APP=flow-say
PROGRAMS=(say flow-say)
SUMMARY="Flow-Say: say in Kokoro's voices, with the Mac's flags, and a skill for the assistant; the voice (354 MB) is fetched the first time it speaks, and it asks how to address you"
die() { echo "error: $*" >&2; exit 1; }
usage="usage: $(basename "$0") [--glibc <version> | --native] [--skip-build] [--kokoro <dir>], then $(basename "$0") (--signature <base64> | --key-file <file>) [--catalog <file>]"

repo="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
flow="${FLOW_TERMINAL:-$repo/../Flow-Terminal}"
glibc=2.31; skip_build=""; sig=""; key_file=""; catalog=""; kokoro=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --glibc) glibc="${2:-}"; [[ "$glibc" =~ ^2\.[0-9]+$ ]] || die "$usage"; shift 2 ;;
    --native) glibc=""; shift ;;
    --skip-build) skip_build=1; shift ;;
    --kokoro) kokoro="${2:-}"; [[ -n "$kokoro" ]] || die "$usage"; shift 2 ;;
    --signature) sig="${2:-}"; [[ -n "$sig" ]] || die "$usage"; shift 2 ;;
    --key-file) key_file="${2:-}"; [[ -n "$key_file" ]] || die "$usage"; shift 2 ;;
    --catalog) catalog="${2:-}"; [[ -n "$catalog" ]] || die "$usage"; shift 2 ;;
    --flow) flow="${2:-}"; shift 2 ;;
    *) die "unknown option $1 (see the top of $0)" ;;
  esac
done
[[ -z "$sig" || -z "$key_file" ]] || die "give --signature or --key-file, not both"
[[ -f "$flow/examples/app_catalog.rs" ]] || die "no checkout of Flow at $flow (pass --flow)"
flow="$(CDPATH= cd -- "$flow" && pwd)"

cd "$repo"
triple="$(rustc -vV | sed -n 's/^host: //p')"
[[ -n "$triple" ]] || die "rustc names no host target"
arch="${triple%%-*}"
# As flowapp names this system and chip (apps::platform: Rust's OS and ARCH).
platform="linux-$arch"
library="libonnxruntime.so.1"
out="$repo/target/apps"
parts="$out/parts-$platform"
mkdir -p "$out"
[[ -n "$catalog" ]] || catalog="$out/apps.json"
[[ -n "$kokoro" ]] || kokoro="$repo/target/home"
version="$(cargo pkgid -p flow-say | sed 's/.*[#@]//')"
# A patch release's number after it (0.1.5.1), from Cargo.toml's
# [workspace.metadata.flow-say], as the programs say it (engine/build.rs).
patch="$(sed -n '/^\[workspace\.metadata\.flow-say\]/,/^\[/{s/^patch *= *\([0-9][0-9]*\).*/\1/p;}' Cargo.toml)"
[[ -z "$patch" || "$patch" = 0 ]] || version="$version.$patch"
espeak_version="$(sed -n 's/^VERSION=//p' scripts/build-espeak-ng.sh)"
espeak_src="$repo/target/espeak-ng/build/espeak-ng-$espeak_version"
release_url="https://github.com/$RELEASES/releases/tag/$APP-v$version"
file="$APP-$version-$platform.tar.gz"
tarball="$out/$file"
url="https://github.com/$RELEASES/releases/download/$APP-v$version/$file"

# The second step: the signed tarball's entry, into the catalog.
if [[ -n "$sig" || -n "$key_file" ]]; then
  [[ -f "$tarball" ]] || die "no $tarball: make it first, without --signature"
  if [[ -n "$key_file" ]]; then
    sig="$(cargo run --quiet --locked --manifest-path "$flow/Cargo.toml" --example update_key -- sign "$tarball" "$key_file")"
  fi
  # Begun from the published catalog: one begun empty would drop the other
  # apps when it's published.
  if [[ ! -f "$catalog" ]]; then
    curl -fsSL "$CATALOG_URL" -o "$catalog" || { rm -f "$catalog"; die "couldn't read the published catalog ($CATALOG_URL); pass --catalog with a copy of it"; }
  fi
  cargo run --quiet --locked --manifest-path "$flow/Cargo.toml" --example app_catalog -- --catalog "$catalog" --app "$APP" --version "$version" \
    --summary "$SUMMARY" --programs "$(IFS=,; echo "${PROGRAMS[*]}")" \
    --platform "$platform" --url "$url" --file "$tarball" --signature "$sig"
  echo
  echo "Next, when asked to publish: gh release upload $APP-v$version --repo $RELEASES $tarball.sig;"
  echo "then in a Flow-releases checkout, pull, copy $catalog to apps.json, check with"
  echo "git diff that only $APP changed, commit and push to main."
  exit 0
fi

# The first step: build, stage, pack and try it. The build's own folders
# out of the programs (panics name their source files): the home folder as
# ~ and the repo as flow-say, parted by 0x1f; for the programs alone.
# build-espeak-ng.sh maps espeak-ng's own source folder away.
remap="--remap-path-prefix=$HOME=~"$'\x1f'"--remap-path-prefix=$repo=flow-say"
if [[ -n "$glibc" ]]; then
  if [[ -z "$skip_build" ]]; then
    command -v zig >/dev/null && cargo zigbuild --help >/dev/null 2>&1 \
      || die "zig and cargo-zigbuild are needed to build for glibc $glibc, or pass --native"
  fi
  build=(cargo zigbuild --release --locked --target "$triple.$glibc")
  dir="$triple/release"
  # espeak-ng for the same glibc. Its build forces C++ linking, which zig's
  # c++ does with LLVM's libc++, statically.
  espeak_env=(CC="zig cc -target $arch-linux-gnu.$glibc" CXX="zig c++ -target $arch-linux-gnu.$glibc")
else
  build=(cargo build --release --locked)
  dir="release"
  espeak_env=()
fi
if [[ -z "$skip_build" ]]; then
  CARGO_ENCODED_RUSTFLAGS="$remap" "${build[@]}" --bins
  rm -rf "$parts"
  env "${espeak_env[@]}" scripts/build-espeak-ng.sh --out "$parts"
  scripts/onnxruntime.sh --out "$parts"
fi
[[ -x "$parts/libexec/espeak-ng" && -f "$parts/lib/$library" && -d "$espeak_src" ]] || die "no espeak-ng or ONNX Runtime in $parts: run it without --skip-build"
echo "$APP $version for $platform"

stage="$out/stage/$APP"
rm -rf "$stage"
mkdir -p "$stage/bin" "$stage/lib" "$stage/libexec" "$stage/share/man/man1" "$stage/skills/say"
for p in "${PROGRAMS[@]}"; do install -m 755 "target/$dir/$p" "$stage/bin/"; done
install -m 755 "$parts/libexec/espeak-ng" "$stage/libexec/"
install -m 644 "$parts/lib/$library" "$stage/lib/"
cp -R "$parts/share/espeak-ng-data" "$stage/share/"
install -m 644 man/flow-say.1 "$stage/share/man/man1/"
# man say finds this one where the system has no say of its own.
printf '.so man1/flow-say.1\n' > "$stage/share/man/man1/say.1"
install -m 644 skills/say/SKILL.md "$stage/skills/say/"
install -m 644 LICENSE-MIT LICENSE-APACHE flowapp.json "$stage/"
cargo run --quiet --locked --manifest-path "$flow/Cargo.toml" --example third_party_notices -- \
  --manifest-path "$repo/Cargo.toml" --target "$triple" --package flow-say --binary "say and flow-say" --out "$out/crates-$platform.txt"
scripts/notices.sh --crates "$out/crates-$platform.txt" --espeak "$espeak_src" --onnxruntime "$parts/share/onnxruntime" \
  --library "lib/$library" --source "$release_url" --out "$stage/THIRD-PARTY-NOTICES.txt"

# The download: what's staged, at the tarball's top, owned by 0 with no
# names, in an order that doesn't hang on the disk's.
pack() { tar --sort=name --owner=0 --group=0 --numeric-owner --mode=u+rwX,go+rX,go-w -czf "$@"; }
pack "$tarball" -C "$stage" .

# espeak-ng's Corresponding Source, the same as the Mac's: upstream's
# tarball as build-espeak-ng.sh checked it, with the scripts that build it
# and its README here. It goes up once a release.
source_name="espeak-ng-$espeak_version-source"
source_stage="$out/stage/$source_name"
rm -rf "$source_stage"
mkdir -p "$source_stage"
cp "$repo/target/espeak-ng/espeak-ng-$espeak_version.tar.gz" "$source_stage/"
install -m 755 scripts/build-espeak-ng.sh "$source_stage/"
[[ ! -f scripts/build-espeak-ng.ps1 ]] || install -m 644 scripts/build-espeak-ng.ps1 "$source_stage/"
install -m 644 third_party/espeak-ng/README.md "$source_stage/README.md"
source_tarball="$out/$source_name.tar.gz"
pack "$source_tarball" -C "$out/stage" "$source_name"

# Unpacked as flowapp unpacks it, and tried, before anyone signs it.
tried="$(mktemp -d "${TMPDIR:-/tmp}/flow-say.XXXXXX")"
home="$(mktemp -d "${TMPDIR:-/tmp}/flow-say-home.XXXXXX")"
trap 'rm -rf "$tried" "$home"' EXIT
tar -xzf "$tarball" -C "$tried"
for p in "${PROGRAMS[@]}"; do
  said="$("$tried/bin/$p" --flow-say-version)" || die "bin/$p --flow-say-version failed"
  [[ "$said" = "$p (Flow-Say) $version" ]] || die "bin/$p says '$said', not $version"
done
for f in share/man/man1/flow-say.1 share/man/man1/say.1 skills/say/SKILL.md THIRD-PARTY-NOTICES.txt flowapp.json; do
  [[ -s "$tried/$f" ]] || die "no $f"
done
# flowapp runs its hello once it's installed in a terminal; elsewhere it
# says nothing.
grep -qF '"hello": ["flow-say", "--hello"]' "$tried/flowapp.json" || die "flowapp.json's hello isn't flow-say --hello"
[[ -z "$("$tried/bin/flow-say" --hello < /dev/null 2>&1)" ]] || die "bin/flow-say --hello said something outside a terminal"
voices="$("$tried/bin/say" -v '?' | wc -l | tr -d ' ')"
[[ "$voices" = 54 ]] || die "say -v '?' lists $voices voices, not 54"
phonemes="$("$tried/libexec/espeak-ng" --path="$tried/share" -q --ipa -v en-us "Hello there.")"
[[ "$phonemes" = *"həlˈoʊ"* ]] || die "espeak-ng's phonemes for Hello there. are '$phonemes'"
echo "  say and flow-say say they're $version, list the 54 voices, and espeak-ng gives phonemes"
# Speaking, which loads the library and runs the model: in a home of the
# unpacked parts and Kokoro's files, fetched first where they aren't there.
if ! FLOW_SAY_HOME="$kokoro" "$tried/bin/say" --ready >/dev/null 2>&1; then
  echo "  fetching Kokoro's files into $kokoro/kokoro, to try it speaking"
  FLOW_SAY_HOME="$kokoro" "$tried/bin/say" --setup < /dev/null
fi
ln -s "$tried/bin" "$tried/lib" "$tried/libexec" "$tried/share" "$home/"
ln -s "$kokoro/kokoro" "$home/kokoro"
FLOW_SAY_HOME="$home" "$tried/bin/say" -o "$home/hello.wav" "Hello there." || die "bin/say couldn't speak to a WAV"
[[ "$(head -c 4 "$home/hello.wav")" = RIFF && "$(wc -c < "$home/hello.wav")" -gt 20000 ]] || die "bin/say wrote no speech to hello.wav"
echo "  it loads ONNX Runtime and speaks to a WAV"
# Nothing may need a newer glibc than the one built for: the programs,
# espeak-ng, and Microsoft's library.
if [[ -n "$glibc" ]]; then
  for f in "${PROGRAMS[@]/#/bin/}" libexec/espeak-ng "lib/$library"; do
    need="$(objdump -T "$tried/$f" | grep -oE 'GLIBC_2\.[0-9]+' | sort -t. -k2 -n -u | tail -1)"
    [[ "${need#GLIBC_2.}" -le "${glibc#2.}" ]] || die "$f needs $need, newer than glibc $glibc"
  done
  echo "  nothing needs a glibc newer than $glibc"
  echo "  libraries asked for: $(for f in "${PROGRAMS[@]/#/bin/}" libexec/espeak-ng "lib/$library"; do objdump -p "$tried/$f" | awk '/NEEDED/ {print $2}'; done | sort -u | tr '\n' ' ')"
fi
# Nothing in it may name the build's folders.
if grep -rlF --binary-files=text -e "$HOME" -e "$repo" "$tried" >/dev/null; then
  die "$(grep -rlF --binary-files=text -e "$HOME" -e "$repo" "$tried" | sed "s|^$tried/||" | tr '\n' ' ')name the build's folders"
fi
echo "  nothing in it names the build's folders"

sha="$(sha256sum "$tarball" | cut -d' ' -f1)"
echo
echo "Made $tarball ($(stat -c %s "$tarball") bytes, SHA-256 $sha),"
echo "and $source_tarball."
echo "Next, when asked to publish:"
echo "  1. Where the release $APP-v$version is (the Mac's download of it, with espeak-ng's source):"
echo "        gh release upload $APP-v$version --repo $RELEASES $tarball"
echo "     else, espeak-ng's source going up with it (GPL-3.0 asks for it beside the download):"
echo "        gh release create $APP-v$version --repo $RELEASES --title \"Flow-Say $version\" --latest=false --notes \"…\" $tarball $source_tarball"
echo "  2. On the Mac, sign what was published (in Flow's checkout):"
echo "        curl -fLO $url"
echo "        windows/scripts/sign-release.sh $file"
echo "  3. Here: $0 --signature <its signature>"
