#!/usr/bin/env bash
# The download's THIRD-PARTY-NOTICES.txt, for app-release.sh and
# app-release-linux.sh (app-release.ps1 writes the same on Windows): what
# the download carries that isn't Flow-Say's own, each with its license's
# text. espeak-ng first, with where its Corresponding Source is (GPL-3.0
# asks for that, DESIGN.md, "espeak-ng and the GPL"), then
# ONNX Runtime, Kokoro's vocabulary, misaki's word list, UniDic, pypinyin's
# and jieba's dictionaries, and the Rust crates in the programs (Flow's
# examples/third_party_notices.rs, given as --crates).
#
#   scripts/notices.sh --crates <file> --espeak <its source folder> \
#       --onnxruntime <folder with LICENSE and ThirdPartyNotices.txt> \
#       --library <lib/…> --source <release URL> --out <file>
set -euo pipefail
die() { echo "notices.sh: $*" >&2; exit 1; }

crates=""; espeak=""; onnxruntime=""; library=""; source=""; out=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --crates) crates="$2"; shift 2 ;;
    --espeak) espeak="$2"; shift 2 ;;
    --onnxruntime) onnxruntime="$2"; shift 2 ;;
    --library) library="$2"; shift 2 ;;
    --source) source="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    *) die "$1: not an option (see the top of $0)" ;;
  esac
done
[[ -n "$crates" && -n "$espeak" && -n "$onnxruntime" && -n "$library" && -n "$source" && -n "$out" ]] || die "each of --crates, --espeak, --onnxruntime, --library, --source and --out is needed"
espeak_version="$(basename "$espeak" | sed 's/^espeak-ng-//')"
ort_version="$(sed -n 's/^VERSION=//p' "$(dirname "$0")/onnxruntime.sh")"
third_party="$(CDPATH= cd -- "$(dirname -- "$0")/../third_party" && pwd)"
for f in "$crates" "$espeak/COPYING" "$espeak/COPYING.APACHE" "$espeak/COPYING.BSD2" "$espeak/COPYING.UCD" "$onnxruntime/LICENSE" "$onnxruntime/ThirdPartyNotices.txt" "$third_party/pypinyin/LICENSE" "$third_party/jieba/LICENSE"; do
  [[ -f "$f" ]] || die "no $f"
done

rule="-------------------------------------------------------------------------------"
text() {
  printf '\n%s\n%s\n%s\n\n' "$rule" "$1" "$rule"
  cat "$2"
}

{
  cat <<EOF
Flow-Say - third-party notices
==============================

Flow-Say's programs, say and flow-say, are built from the open-source Rust
crates listed below. Its download carries espeak-ng, run as a program of
its own for its phonemes, and Microsoft's ONNX Runtime, which runs
Kokoro's model; the model and its voices are fetched the first time it
speaks, and UniDic the first time a Japanese voice does, not carried.
Their copyright notices and licenses follow.

$rule
espeak-ng
$rule

espeak-ng $espeak_version (libexec/espeak-ng and share/espeak-ng-data), built from its
unchanged source
    License: GPL-3.0-or-later
    Source:  https://github.com/espeak-ng/espeak-ng
    Its Corresponding Source, upstream's tarball of $espeak_version with the scripts
    that built it, is espeak-ng-$espeak_version-source.tar.gz beside this
    download, at $source.
    Its license (COPYING) and those of the code it includes (COPYING.APACHE,
    COPYING.BSD2 and COPYING.UCD) follow the other sections.

$rule
ONNX Runtime
$rule

ONNX Runtime $ort_version ($library), Microsoft's own release, unchanged
    License: MIT
    Source:  https://github.com/microsoft/onnxruntime
    Its license (LICENSE) and its ThirdPartyNotices.txt follow the other
    sections.

$rule
Kokoro
$rule

Kokoro-82M's vocabulary (its config.json), carried in say and flow-say
    License: Apache-2.0 (its text is LICENSE-APACHE, beside this file)
    Source:  https://huggingface.co/hexgrad/Kokoro-82M
    Kokoro's model and voices, exported to ONNX and packed by kokoro-onnx
    (https://github.com/thewh1teagle/kokoro-onnx), are Apache-2.0 too, and
    are fetched from kokoro-onnx's release the first time say speaks, not
    carried.

Kokoro-82M-v1.1-zh's vocabulary (its config.json), carried in say and
flow-say for flow-say-zh's voices
    License: Apache-2.0 (its text is LICENSE-APACHE, beside this file)
    Source:  https://huggingface.co/hexgrad/Kokoro-82M-v1.1-zh
    Its model and voices are fetched the first time one of flow-say-zh's
    voices speaks, not carried.

$rule
misaki
$rule

misaki's Japanese word list (misaki/data/ja_words.txt), carried in say and
flow-say, by which Japanese words found side by side are said as one, and
misaki 0.9.4's lists of Mandarin words said with a neutral tone and not
(misaki/tone_sandhi.py, from PaddleSpeech's, Apache-2.0 too), for
flow-say-zh's voices
    License: Apache-2.0 (its text is LICENSE-APACHE, beside this file)
    Source:  https://github.com/hexgrad/misaki
    Nothing else of misaki's is carried: Flow-Say's Japanese and Mandarin
    phonemes are its own, written to give what misaki's gave Kokoro.

$rule
UniDic
$rule

UniDic 2.1.2 (unidic-mecab-2.1.2), which Japanese is read with, as lindera
6.2.0 builds it (lindera-unidic-6.2.0.zip), fetched from lindera's release
(https://github.com/lindera/lindera/releases/tag/v6.2.0) the first time a
Japanese voice speaks, not carried
    License: BSD-3-Clause
    Copyright (c) 2011-2017, The UniDic Consortium. Its notice is the
    NOTICE.txt it's unpacked with.

$rule
pypinyin
$rule

pypinyin 0.55.0's dictionaries (pypinyin/phrases_dict.json and
pypinyin/pinyin_dict.json), carried in say and flow-say, by which Mandarin
is read in pinyin
    License: MIT
    Source:  https://github.com/mozillazg/python-pinyin
    Nothing else of pypinyin's is carried: Flow-Say's Mandarin phonemes are
    its own, written to give what misaki's gave Kokoro. Its license follows
    the other sections.

$rule
jieba
$rule

jieba's dictionary (dict.txt), which jieba-rs builds into say and flow-say,
by which Mandarin's words are found
    License: MIT
    Source:  https://github.com/fxsjy/jieba (built in by jieba-rs,
             https://github.com/messense/jieba-rs)
    Its license follows the other sections.

EOF
  cat "$crates"
  text "espeak-ng $espeak_version: COPYING" "$espeak/COPYING"
  text "espeak-ng $espeak_version: COPYING.APACHE" "$espeak/COPYING.APACHE"
  text "espeak-ng $espeak_version: COPYING.BSD2" "$espeak/COPYING.BSD2"
  text "espeak-ng $espeak_version: COPYING.UCD" "$espeak/COPYING.UCD"
  text "ONNX Runtime $ort_version: LICENSE" "$onnxruntime/LICENSE"
  text "ONNX Runtime $ort_version: ThirdPartyNotices.txt" "$onnxruntime/ThirdPartyNotices.txt"
  text "pypinyin 0.55.0: LICENSE" "$third_party/pypinyin/LICENSE"
  text "jieba: LICENSE" "$third_party/jieba/LICENSE"
} > "$out"
