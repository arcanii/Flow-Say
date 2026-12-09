#!/usr/bin/env bash
# Fetch Microsoft's own ONNX Runtime release for this system, check it by
# its pinned SHA-256, and put its library where Flow-Say's download has it:
#
#   scripts/onnxruntime.sh [--out <dir>]
#
# leaves <dir>/lib/libonnxruntime.dylib on the Mac (libonnxruntime.so.1 on
# Linux), and its LICENSE and ThirdPartyNotices.txt in
# <dir>/share/onnxruntime/ for the download's notices (default
# target/onnxruntime/out). The tarball is kept in target/onnxruntime/.
#
# The version is the one the ort crate in Cargo.lock is made for
# (2.0.0-rc.15: ONNX Runtime 1.31.0); third_party/onnxruntime/README.md
# keeps it and how to update it. Windows' (a .zip) is fetched by the
# release script there.
set -euo pipefail

VERSION=1.31.0
case "$(uname -s)-$(uname -m)" in
    Darwin-arm64)
        NAME="onnxruntime-osx-arm64-$VERSION"
        SHA256=1031b36dd3bdaa8d976a6130d9cf2a05e9be320b93ae804f8427b91dc3432afc
        LIBRARY="libonnxruntime.$VERSION.dylib"
        PLACED=libonnxruntime.dylib ;;
    Linux-x86_64)
        NAME="onnxruntime-linux-x64-$VERSION"
        SHA256=cc5c72baf5ae5c8238a6841f0897227be2d02826b9cf98eaf02fdefaeeb03a57
        LIBRARY="libonnxruntime.so.$VERSION"
        PLACED=libonnxruntime.so.1 ;;
    *) echo "onnxruntime.sh: no ONNX Runtime pinned for $(uname -s) on $(uname -m)" >&2; exit 1 ;;
esac
URL="https://github.com/microsoft/onnxruntime/releases/download/v$VERSION/$NAME.tgz"

repo=$(cd "$(dirname "$0")/.." && pwd)
work="$repo/target/onnxruntime"
out="$work/out"
while [ $# -gt 0 ]; do
    case "$1" in
        --out) out="$2"; shift 2 ;;
        -h|--help) sed -n '2,16p' "$0"; exit 0 ;;
        *) echo "onnxruntime.sh: $1: not an option" >&2; exit 2 ;;
    esac
done

sha256() {
    if command -v sha256sum >/dev/null; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

mkdir -p "$work"
tarball="$work/$NAME.tgz"
if [ ! -f "$tarball" ]; then
    echo "Fetching ONNX Runtime $VERSION from $URL"
    curl -fL --proto '=https' -o "$tarball.part" "$URL"
    mv "$tarball.part" "$tarball"
fi
got=$(sha256 "$tarball")
if [ "$got" != "$SHA256" ]; then
    echo "onnxruntime.sh: $tarball has SHA-256 $got, not $SHA256" >&2
    rm -f "$tarball"
    exit 1
fi

unpacked="$work/unpacked"
rm -rf "$unpacked"
mkdir -p "$unpacked"
# Unpacked whole: the Mac's tarball names its members ./onnxruntime-…, the
# Linux one onnxruntime-… with no ./, so naming them fails on one or the
# other.
tar -xzf "$tarball" -C "$unpacked"
mkdir -p "$out/lib" "$out/share/onnxruntime"
# The library by the name Flow-Say loads it by, a file of its own, not a
# link: flowapp's tarballs carry files.
cp "$unpacked/$NAME/lib/$LIBRARY" "$out/lib/$PLACED"
cp "$unpacked/$NAME/LICENSE" "$unpacked/$NAME/ThirdPartyNotices.txt" "$out/share/onnxruntime/"
echo "ONNX Runtime $VERSION in $out/lib/$PLACED"
