#!/usr/bin/env bash
# Make Flow-Say's download for flowapp on the Mac, as Flow-Phonebook's
# scripts/app-release.sh makes its own: build say and flow-say, build
# espeak-ng from its pinned source (scripts/build-espeak-ng.sh), take ONNX
# Runtime's library from Microsoft's own release (scripts/onnxruntime.sh),
# sign the programs, espeak-ng and the library with the Developer ID (and
# with --notarize have Apple notarize them), pack them with the page, the
# skill and the notices as target/apps/flow-say-<version>-macos-aarch64.tar.gz,
# unpack that into a scratch folder and try it, sign the tarball with Flow's
# update key, and write its entry into flowapp's catalog (apps.json) with
# Flow's examples/app_catalog.rs, run from a checkout of Flow. It also
# makes espeak-ng's Corresponding Source, target/apps/espeak-ng-<v>-source.tar.gz,
# which goes up beside every release (GPL-3.0; DESIGN.md).
#
#   scripts/app-release.sh [options]
#
# The tarball holds bin/say and bin/flow-say (the same program), lib/libonnxruntime.dylib,
# libexec/espeak-ng, share/espeak-ng-data/ (the seven languages'),
# share/man/man1/flow-say.1 (man/flow-say.1, mdoc) with say.1 pointing at it,
# skills/say/SKILL.md, LICENSE-MIT, LICENSE-APACHE, THIRD-PARTY-NOTICES.txt and
# flowapp.json, which tells flowapp to run flow-say --hello once it's installed.
#
# Options:
#   --flow <dir>        a checkout of Flow, for its tools (default ../Flow-Terminal
#                       beside this repository, or $FLOW_TERMINAL)
#   --unsigned          stop once the tarball is made and tried: nothing signed
#                       with an identity or Flow's key, no catalog written
#   --catalog <file>    the catalog to write into (default target/apps/apps.json,
#                       begun from the one published in Flow-releases)
#   --notarize          have Apple notarize the programs (a zip of them)
#   --identity <name>   the codesigning identity (default: the keychain's
#                       "Developer ID Application" certificate)
#   --adhoc             sign ad hoc, for a test on this Mac only
#   --skip-build        pack what target/ has already
#   --kokoro <dir>      a folder whose kokoro/ holds Kokoro's model and voices,
#                       to try the download speaking with (default target/home;
#                       they're fetched there, 354 MB, where they aren't yet)
#
# Environment: NOTARY_PROFILE, as Flow's release.sh takes it; SIGN_UPDATE,
# Sparkle's sign_update (else the one Flow's release.sh fetched).
#
# Then, as it prints: the tarball and espeak-ng's source go on a release
# flow-say-v<version> in arcanii/Flow-releases (--latest=false), and the
# catalog to that repo's main as apps.json. Publish only when asked:
# flowapp update reads it from there, and every Flow then offers it.

set -euo pipefail

NOTARY_PROFILE="${NOTARY_PROFILE:-SQLTerminal-notarize}"
RELEASES="arcanii/Flow-releases"
CATALOG_URL="https://raw.githubusercontent.com/$RELEASES/main/apps.json"
APP=flow-say
PROGRAMS=(say flow-say)
SUMMARY="Flow-Say: say in Kokoro's voices, with the Mac's flags, and a skill for the assistant; the voice (354 MB) is fetched the first time it speaks, and it asks how to address you"
die() { echo "error: $*" >&2; exit 1; }

repo="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
flow="${FLOW_TERMINAL:-$repo/../Flow-Terminal}"
catalog=""; notarize=""; identity=""; adhoc=""; skip_build=""; unsigned=""; kokoro=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --flow) flow="${2:-}"; shift 2 ;;
    --unsigned) unsigned=1; shift ;;
    --catalog) catalog="${2:-}"; shift 2 ;;
    --notarize) notarize=1; shift ;;
    --identity) identity="${2:-}"; shift 2 ;;
    --adhoc) adhoc=1; shift ;;
    --skip-build) skip_build=1; shift ;;
    --kokoro) kokoro="${2:-}"; shift 2 ;;
    *) die "unknown option $1 (see the top of $0)" ;;
  esac
done
[[ -z "$adhoc" || -z "$notarize" ]] || die "an ad hoc build can't be notarized"
[[ -z "$unsigned" || -z "$notarize" ]] || die "an unsigned build can't be notarized"
[[ -f "$flow/examples/app_catalog.rs" ]] || die "no checkout of Flow at $flow (pass --flow)"
flow="$(CDPATH= cd -- "$flow" && pwd)"

cd "$repo"
triple="aarch64-apple-darwin"
platform="macos-aarch64"
library="libonnxruntime.dylib"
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
echo "$APP $version for $platform"

# The build's own folders out of the programs (panics name their source
# files): the home folder as ~ (Cargo's crates are under it) and the repo
# as flow-say, so a download names no one's account. Encoded, parted by
# 0x1f, as a folder may hold spaces; for the programs' build alone.
# build-espeak-ng.sh maps espeak-ng's own source folder away.
remap="--remap-path-prefix=$HOME=~"$'\x1f'"--remap-path-prefix=$repo=flow-say"
if [[ -z "$skip_build" ]]; then
  CARGO_ENCODED_RUSTFLAGS="$remap" cargo build --release --locked --bins --target "$triple"
  rm -rf "$parts"
  scripts/build-espeak-ng.sh --out "$parts"
  scripts/onnxruntime.sh --out "$parts"
fi
[[ -x "$parts/libexec/espeak-ng" && -f "$parts/lib/$library" && -d "$espeak_src" ]] || die "no espeak-ng or ONNX Runtime in $parts: run it without --skip-build"

stage="$out/stage/$APP"
rm -rf "$stage"
mkdir -p "$stage/bin" "$stage/lib" "$stage/libexec" "$stage/share/man/man1" "$stage/skills/say"
for p in "${PROGRAMS[@]}"; do install -m 755 "target/$triple/release/$p" "$stage/bin/"; done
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
chmod -R u+rwX,go+rX,go-w "$stage"

# Signed: the programs, espeak-ng, and the library, signed again over
# Microsoft's signature, since the hardened runtime loads only libraries
# of the program's own team.
if [[ -z "$unsigned" ]]; then
  if [[ -n "$adhoc" ]]; then
    sign=(codesign --force --sign -)
  else
    if [[ -z "$identity" ]]; then
      identity="$(security find-identity -v -p codesigning | sed -n 's/.*"\(Developer ID Application: [^"]*\)".*/\1/p' | head -1)"
      [[ -n "$identity" ]] || die "no Developer ID Application certificate in the keychain. Pass --identity, or --adhoc for a test."
    fi
    sign=(codesign --force --sign "$identity" --options runtime --timestamp)
  fi
  for p in "${PROGRAMS[@]}"; do "${sign[@]}" --identifier "com.arcanii.FlowSay.$p" "$stage/bin/$p"; done
  "${sign[@]}" --identifier "com.arcanii.FlowSay.espeak-ng" "$stage/libexec/espeak-ng"
  "${sign[@]}" --identifier "com.arcanii.FlowSay.onnxruntime" "$stage/lib/$library"
  for f in "${PROGRAMS[@]/#/bin/}" libexec/espeak-ng "lib/$library"; do codesign --verify --strict "$stage/$f"; done
fi

if [[ -n "$notarize" ]]; then
  zip="$out/$APP-notarize.zip"
  rm -f "$zip"
  ditto -c -k --keepParent "$stage" "$zip"
  log="$out/$APP-notarize.log"
  echo "Notarizing (profile $NOTARY_PROFILE)"
  xcrun notarytool submit "$zip" --keychain-profile "$NOTARY_PROFILE" --wait | tee "$log"
  grep -q "status: Accepted" "$log" || die "notarization didn't succeed: see $log"
  rm -f "$zip"
fi

# The download: what's staged, at the tarball's top, no macOS metadata. The
# system's tar (bsdtar), not a GNU one first on the PATH, its entries owned
# by 0 and no name, or each would carry the builder's account and group.
pack() { COPYFILE_DISABLE=1 /usr/bin/tar --no-mac-metadata --uid 0 --gid 0 --uname "" --gname "" -czf "$@"; }
file="$APP-$version-$platform.tar.gz"
tarball="$out/$file"
pack "$tarball" -C "$stage" .

# espeak-ng's Corresponding Source: upstream's tarball as build-espeak-ng.sh
# checked it, with the scripts that build it and its README here. The
# same from each system; it goes up once a release.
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
/usr/bin/tar -xzf "$tarball" -C "$tried"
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
# Nothing in it may name the build's folders.
if grep -rlF --binary-files=text -e "$HOME" -e "$repo" "$tried" >/dev/null; then
  die "$(grep -rlF --binary-files=text -e "$HOME" -e "$repo" "$tried" | sed "s|^$tried/||" | tr '\n' ' ')name the build's folders"
fi
echo "  nothing in it names the build's folders"
for t in "$tarball" "$source_tarball"; do
  owners="$(/usr/bin/tar -tvzf "$t" | awk '{print $3, $4}' | sort -u)"
  [[ "$owners" = "0 0" || "$owners" = "root wheel" ]] || echo "warning: $(basename "$t")'s entries are owned by: $owners" >&2
done

if [[ -n "$unsigned" ]]; then
  echo
  echo "Made $tarball ($(du -h "$tarball" | cut -f1 | tr -d ' ')), unsigned: nothing more done,"
  echo "and $source_tarball ($(du -h "$source_tarball" | cut -f1 | tr -d ' '))."
  /usr/bin/tar -tzf "$tarball" | sed 's|^\./||' | grep -v '^$' | grep -v '^share/espeak-ng-data/lang/.' | sort | sed 's/^/  /'
  exit 0
fi

# Signed with Flow's key, as the appcasts' downloads are.
tool="${SIGN_UPDATE:-}"
if [[ -z "$tool" ]]; then
  for c in "$flow"/target/sparkle-*/bin/sign_update; do [[ -x "$c" ]] && { tool="$c"; break; }; done
fi
[[ -n "$tool" ]] || die "sign_update not found. Run Flow's macos/scripts/release.sh once (it fetches Sparkle), or set SIGN_UPDATE."
signed="$("$tool" --account Flow "$tarball")"
sig="$(printf '%s\n' "$signed" | sed -n 's/.*sparkle:edSignature="\([^"]*\)".*/\1/p')"
[[ -n "$sig" ]] || die "could not read the signature from sign_update: $signed"

# Its entry, into the catalog, begun from the published one: a catalog
# begun empty would drop the other apps when it's published.
if [[ ! -f "$catalog" ]]; then
  curl -fsSL "$CATALOG_URL" -o "$catalog" || { rm -f "$catalog"; die "couldn't read the published catalog ($CATALOG_URL); pass --catalog with a copy of it"; }
fi
url="https://github.com/$RELEASES/releases/download/$APP-v$version/$file"
cargo run --quiet --locked --manifest-path "$flow/Cargo.toml" --example app_catalog -- --catalog "$catalog" --app "$APP" --version "$version" \
  --summary "$SUMMARY" --programs "$(IFS=,; echo "${PROGRAMS[*]}")" \
  --platform "$platform" --url "$url" --file "$tarball" --signature "$sig"

echo
echo "Made $tarball ($(du -h "$tarball" | cut -f1 | tr -d ' '))."
echo "Next, when asked to publish:"
echo "  1. gh release create $APP-v$version --repo $RELEASES --title \"Flow-Say $version\" --latest=false \\"
echo "        --notes \"…\" $tarball $tarball.sig $source_tarball"
echo "     espeak-ng's source always goes up with it: GPL-3.0 asks for it beside the download."
echo "  2. Commit $catalog as apps.json on main in $RELEASES."
