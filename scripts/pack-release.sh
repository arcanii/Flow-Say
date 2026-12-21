#!/usr/bin/env bash
# Make a pack's download for flowapp (DESIGN.md, "Packs"): packs/<pack>/'s
# pack.json and share/, with LICENSE-MIT, LICENSE-APACHE and its
# THIRD-PARTY-NOTICES.txt, as target/apps/<pack>-<version>.tar.gz, one
# tarball for every system, since nothing in it is built. It's unpacked
# into a scratch folder and tried with this checkout's flow-say (built
# here): every voice in pack.json listed by say -v '?', and the first voice
# of each kind speaking its line to a WAV with the pack's model, fetched
# into --kokoro the first time (380 MB for flow-say-zh). Then it's signed
# with Flow's update key and its entry written into flowapp's catalog
# (apps.json) by Flow's examples/app_catalog.rs, with no programs and
# --platform any, as Flow's catalog takes an app of data alone.
#
#   scripts/pack-release.sh <pack> [options]
#
# Options:
#   --flow <dir>       a checkout of Flow, for its tools (default ../Flow-Terminal
#                      beside this repository, or $FLOW_TERMINAL)
#   --unsigned         stop once the tarball is made and tried: nothing signed,
#                      no catalog written
#   --catalog <file>   the catalog to write into (default target/apps/apps.json,
#                      begun from the one published in Flow-releases)
#   --parts <dir>      flow-say's parts to try it with, a folder holding lib/,
#                      libexec/ and share/ (default target/apps/parts-macos-aarch64,
#                      as app-release.sh leaves them)
#   --kokoro <dir>     the folder the pack's model is kept in to try it (default
#                      target/home/packs/<pack>/kokoro; fetched there where it isn't)
#
# Environment: SIGN_UPDATE, Sparkle's sign_update (else the one Flow's
# release.sh fetched).
#
# The catalog's summary is pack.json's, with the flow-say it needs: this
# checkout's version (Cargo.toml), so release the flow-say that reads packs
# first. Then, as it prints: the tarball and its .sig go on a release
# <pack>-v<version> in arcanii/Flow-releases (--latest=false), and the
# catalog to that repo's main as apps.json. Publish only when asked:
# flowapp update reads it from there, and every Flow then offers it.

set -euo pipefail

RELEASES="arcanii/Flow-releases"
CATALOG_URL="https://raw.githubusercontent.com/$RELEASES/main/apps.json"
die() { echo "error: $*" >&2; exit 1; }

repo="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
flow="${FLOW_TERMINAL:-$repo/../Flow-Terminal}"
pack="${1:-}"
[[ -n "$pack" && "$pack" != -* ]] || die "name the pack: scripts/pack-release.sh flow-say-zh [options]"
shift
catalog=""; unsigned=""; parts=""; kokoro=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --flow) flow="${2:-}"; shift 2 ;;
    --unsigned) unsigned=1; shift ;;
    --catalog) catalog="${2:-}"; shift 2 ;;
    --parts) parts="${2:-}"; shift 2 ;;
    --kokoro) kokoro="${2:-}"; shift 2 ;;
    *) die "unknown option $1 (see the top of $0)" ;;
  esac
done
source="$repo/packs/$pack"
[[ -f "$source/pack.json" && -d "$source/share" ]] || die "no pack.json and share/ in packs/$pack"
[[ -f "$flow/examples/app_catalog.rs" ]] || die "no checkout of Flow at $flow (pass --flow)"
flow="$(CDPATH= cd -- "$flow" && pwd)"

cd "$repo"
out="$repo/target/apps"
mkdir -p "$out"
[[ -n "$catalog" ]] || catalog="$out/apps.json"
[[ -n "$parts" ]] || parts="$out/parts-macos-aarch64"
[[ -n "$kokoro" ]] || kokoro="$repo/target/home/packs/$pack/kokoro"
[[ -x "$parts/libexec/espeak-ng" && -d "$parts/lib" && -d "$parts/share/espeak-ng-data" ]] || die "no flow-say parts in $parts: run scripts/app-release.sh --unsigned once, or pass --parts"
# pack.json's fields, read as JSON, never run.
field() { python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1], encoding="utf-8"))[sys.argv[2]])' "$source/pack.json" "$1"; }
[[ "$(field name)" = "$pack" ]] || die "packs/$pack/pack.json names itself $(field name)"
version="$(field version)"
summary="$(field summary)"
voices="$(python3 -I -c 'import json, sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))["voices"]))' "$source/pack.json")"
flow_say="$(cargo pkgid -p flow-say | sed 's/.*[#@]//')"
# A patch release's number after it (0.1.5.1), as flow-say says it
# (engine/build.rs).
patch="$(sed -n '/^\[workspace\.metadata\.flow-say\]/,/^\[/{s/^patch *= *\([0-9][0-9]*\).*/\1/p;}' Cargo.toml)"
[[ -z "$patch" || "$patch" = 0 ]] || flow_say="$flow_say.$patch"
summary="$summary (it needs flow-say $flow_say or newer, installed too)"
echo "$pack $version, for flow-say $flow_say"

# What each pack carries besides its data, and where that came from.
notices() {
  local rule="-------------------------------------------------------------------------------"
  case "$pack" in
    flow-say-zh)
      cat <<NOTICES
flow-say-zh - third-party notices
=================================

flow-say-zh adds Kokoro v1.1-zh's voices to flow-say, which reads what it
carries: the data below, in share/. The model and its voices are fetched
the first time one of its voices speaks, not carried. Their copyright
notices and licenses follow.

$rule
Kokoro v1.1-zh
$rule

Kokoro-82M-v1.1-zh, exported to ONNX and packed by kokoro-onnx
(https://github.com/thewh1teagle/kokoro-onnx, its release
model-files-v1.1), fetched the first time one of its voices speaks, not
carried
    License: Apache-2.0 (its text is LICENSE-APACHE, beside this file)
    Source:  https://huggingface.co/hexgrad/Kokoro-82M-v1.1-zh

$rule
jieba
$rule

jieba 0.42.1's model for words' parts of speech (jieba/posseg), written as
lines in share/jieba_posseg.txt
    License: MIT
    Source:  https://github.com/fxsjy/jieba
    Its license follows the other sections.

$rule
pypinyin-dict
$rule

pypinyin-dict 0.9.0's large_pinyin phrases, written as lines in
share/large_pinyin.txt
    License: MIT
    Source:  https://github.com/mozillazg/pypinyin-dict
    Its license follows the other sections.

$rule
jieba: LICENSE
$rule

$(cat third_party/jieba/LICENSE)

$rule
pypinyin-dict 0.9.0: LICENSE
$rule

$(cat third_party/pypinyin-dict/LICENSE)
NOTICES
      ;;
    *) die "no notices written for $pack: add them to $0" ;;
  esac
}

stage="$out/stage/$pack"
rm -rf "$stage"
mkdir -p "$stage"
install -m 644 "$source/pack.json" LICENSE-MIT LICENSE-APACHE "$stage/"
cp -R "$source/share" "$stage/share"
notices > "$stage/THIRD-PARTY-NOTICES.txt"
chmod -R u+rwX,go+rX,go-w "$stage"

# The download: what's staged, at the tarball's top, no macOS metadata, its
# entries owned by 0 with no names (the system's bsdtar).
file="$pack-$version.tar.gz"
tarball="$out/$file"
COPYFILE_DISABLE=1 /usr/bin/tar --no-mac-metadata --uid 0 --gid 0 --uname "" --gname "" -czf "$tarball" -C "$stage" .

# Unpacked as flowapp unpacks it, and tried with this checkout's flow-say
# in a home of flow-say's parts, the pack in its packs/.
cargo build --release --locked --bin flow-say
say="$repo/target/release/flow-say"
tried="$(mktemp -d "${TMPDIR:-/tmp}/$pack.XXXXXX")"
home="$(mktemp -d "${TMPDIR:-/tmp}/$pack-home.XXXXXX")"
trap 'rm -rf "$tried" "$home"' EXIT
/usr/bin/tar -xzf "$tarball" -C "$tried"
for f in pack.json LICENSE-MIT LICENSE-APACHE THIRD-PARTY-NOTICES.txt; do
  [[ -s "$tried/$f" ]] || die "no $f"
done
mkdir -p "$kokoro" "$home/packs"
kokoro="$(CDPATH= cd -- "$kokoro" && pwd)"
parts="$(CDPATH= cd -- "$parts" && pwd)"
ln -s "$parts/lib" "$parts/libexec" "$parts/share" "$home/"
ln -s "$tried" "$home/packs/$pack"
ln -s "$kokoro" "$tried/kokoro"
listed="$(FLOW_SAY_HOME="$home" "$say" -v '?')"
[[ "$(printf '%s\n' "$listed" | wc -l | tr -d ' ')" = "$((54 + voices))" ]] || die "say -v '?' lists $(printf '%s\n' "$listed" | wc -l | tr -d ' ') voices, not 54 and the pack's $voices"
echo "  say -v '?' lists its $voices voices after flow-say's 54"
# The first voice of each locale, saying its own line.
while read -r voice line; do
  FLOW_SAY_HOME="$home" "$say" -v "$voice" -o "$home/$voice.wav" "$line" < /dev/null || die "$voice couldn't speak to a WAV"
  [[ "$(head -c 4 "$home/$voice.wav")" = RIFF && "$(wc -c < "$home/$voice.wav")" -gt 20000 ]] || die "$voice wrote no speech"
  echo "  $voice spoke its line: $line"
done < <(printf '%s\n' "$listed" | tail -n "$voices" | awk '!seen[$2]++ { voice = $1; sub(/^[^#]*# /, ""); print voice, $0 }')
rm -f "$tried/kokoro"
# Nothing in it may name the build's folders.
if grep -rlF --binary-files=text -e "$HOME" -e "$repo" "$tried" >/dev/null; then
  die "$(grep -rlF --binary-files=text -e "$HOME" -e "$repo" "$tried" | sed "s|^$tried/||" | tr '\n' ' ')name the build's folders"
fi
owners="$(/usr/bin/tar -tvzf "$tarball" | awk '{print $3, $4}' | sort -u)"
[[ "$owners" = "0 0" || "$owners" = "root wheel" ]] || echo "warning: $file's entries are owned by: $owners" >&2

if [[ -n "$unsigned" ]]; then
  echo
  echo "Made $tarball ($(du -h "$tarball" | cut -f1 | tr -d ' ')), unsigned: nothing more done."
  /usr/bin/tar -tzf "$tarball" | sed 's|^\./||' | grep -v '^$' | sort | sed 's/^/  /'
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
url="https://github.com/$RELEASES/releases/download/$pack-v$version/$file"
cargo run --quiet --locked --manifest-path "$flow/Cargo.toml" --example app_catalog -- --catalog "$catalog" --app "$pack" --version "$version" \
  --summary "$summary" --platform any --url "$url" --file "$tarball" --signature "$sig"

echo
echo "Made $tarball ($(du -h "$tarball" | cut -f1 | tr -d ' ')), one download for every system."
echo "Next, when asked to publish (after the flow-say $flow_say that reads it):"
echo "  1. gh release create $pack-v$version --repo $RELEASES --title \"$pack $version\" --latest=false \\"
echo "        --notes \"…\" $tarball $tarball.sig"
echo "  2. Commit $catalog as apps.json on main in $RELEASES."
