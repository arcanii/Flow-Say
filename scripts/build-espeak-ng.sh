#!/usr/bin/env bash
# Build espeak-ng from its pinned source for Flow-Say's download: the
# program alone, without audio, MBROLA, sonic or Klatt (only its phonemes
# are used), linked to its own library statically, and the data of the
# seven languages Kokoro's voices speak. espeak-ng is GPL-3.0 and Flow-Say
# only ever runs it as a program of its own, so this script is part of its
# Corresponding Source and goes up beside every release with upstream's
# tarball (Flow-Say's DESIGN.md, "espeak-ng and the GPL";
# third_party/espeak-ng/README.md).
#
#   scripts/build-espeak-ng.sh [--out <dir>]
#
# It fetches upstream's tarball into target/espeak-ng/ (once, checked by
# its SHA-256), builds in target/espeak-ng/build/, and leaves the download's
# layout in <out> (default target/espeak-ng/out):
#
#   libexec/espeak-ng
#   share/espeak-ng-data/   phontab, phonindex, phondata, intonations,
#                           lang/, and en_dict, es_dict, fr_dict, hi_dict,
#                           it_dict and pt_dict
#
# so FLOW_SAY_HOME=<out> tries it. On the Mac and Linux it's built with its
# own autotools (autoconf, automake and libtool, with pkg-config): their
# configure has a --without for each part left out, where CMake's fetches
# sonic from git even when it isn't used. CC and CFLAGS are taken from the
# environment (zig's cc against glibc 2.31 on Linux).
set -euo pipefail

VERSION=1.52.0
SHA256=bb4338102ff3b49a81423da8a1a158b420124b055b60fa76cfb4b18677130a23
URL="https://github.com/espeak-ng/espeak-ng/archive/refs/tags/$VERSION.tar.gz"
# The languages of the voices Flow-Say speaks: American and British English
# (en), Spanish, French, Hindi, Italian and Brazilian Portuguese (pt).
LANGS="en es fr hi it pt"

repo=$(cd "$(dirname "$0")/.." && pwd)
work="$repo/target/espeak-ng"
out="$work/out"
while [ $# -gt 0 ]; do
    case "$1" in
        --out) out="$2"; shift 2 ;;
        -h|--help) sed -n '2,26p' "$0"; exit 0 ;;
        *) echo "build-espeak-ng.sh: $1: not an option" >&2; exit 2 ;;
    esac
done
# The build runs in its own folder, so <out> is made whole first.
mkdir -p "$out"
out=$(cd "$out" && pwd)

sha256() {
    if command -v sha256sum >/dev/null; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

mkdir -p "$work"
tarball="$work/espeak-ng-$VERSION.tar.gz"
if [ ! -f "$tarball" ]; then
    echo "Fetching espeak-ng $VERSION from $URL"
    curl -fL --proto '=https' -o "$tarball.part" "$URL"
    mv "$tarball.part" "$tarball"
fi
got=$(sha256 "$tarball")
if [ "$got" != "$SHA256" ]; then
    echo "build-espeak-ng.sh: $tarball has SHA-256 $got, not $SHA256" >&2
    rm -f "$tarball"
    exit 1
fi

build="$work/build"
rm -rf "$build"
mkdir -p "$build"
tar -xzf "$tarball" -C "$build"
src="$build/espeak-ng-$VERSION"
cd "$src"

# Nothing of this computer's folders in the program: its source files are
# named from the tarball's own top folder.
export CFLAGS="${CFLAGS:--O2} -ffile-prefix-map=$src=espeak-ng-$VERSION"
if [ "$(uname -s)" = Darwin ]; then
    # The Mac Flow-Say's other parts are built for.
    export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
fi
# The build runs the espeak-ng it has just made to compile the data; a
# path of the user's own must not send it to other data.
unset ESPEAK_DATA_PATH

# What the build says goes to a log, shown only where a step fails.
log="$work/build.log"
: >"$log"
step() {
    if ! "$@" >>"$log" 2>&1; then
        tail -40 "$log" >&2
        echo "build-espeak-ng.sh: $* failed; all of it is in $log" >&2
        exit 1
    fi
}

step ./autogen.sh
# The prefix is only where an espeak-ng run without --path would look for
# its data; Flow-Say always gives it --path.
step ./configure --prefix=/usr/local --disable-shared --enable-static --disable-rpath \
    --without-pcaudiolib --without-sonic --without-mbrola --without-klatt --without-speechplayer --without-async \
    --without-extdict-ru --without-extdict-cmn --without-extdict-yue

jobs=$(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 4)
step make -j"$jobs" src/espeak-ng
step make phsource/phonemes.stamp
# shellcheck disable=SC2086
step make $LANGS

rm -rf "$out/libexec/espeak-ng" "$out/share/espeak-ng-data"
mkdir -p "$out/libexec" "$out/share/espeak-ng-data"
cp src/espeak-ng "$out/libexec/espeak-ng"
strip "$out/libexec/espeak-ng" 2>/dev/null || true
data="$out/share/espeak-ng-data"
cp espeak-ng-data/phontab espeak-ng-data/phonindex espeak-ng-data/phondata espeak-ng-data/intonations "$data/"
cp -R espeak-ng-data/lang "$data/lang"
for lang in $LANGS; do
    cp "espeak-ng-data/${lang}_dict" "$data/"
done

echo "espeak-ng $VERSION in $out"
"$out/libexec/espeak-ng" --path="$out/share" -q --ipa -v en-us "Flow says hello."
