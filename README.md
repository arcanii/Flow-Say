# Flow-Say

`say` for Flow, in Kokoro's voices: the Mac's `say` command on the Mac,
Windows and Linux, speaking with Kokoro-82M (Apache-2.0), which the
program runs itself through ONNX Runtime. No Python is needed. It keeps
a short list of the people it talks to, and its download carries a skill
that lets Flow's assistant speak when asked to.

**Partly built, on the Mac.** It reads its flags, on the Mac hands the
system's own `say` what that one does and this one doesn't (its flags,
its voices, `-v Samantha`, and files other than a WAV, `-o out.aiff`),
and speaks:
`say hello` fetches Kokoro's files the first time, then speaks aloud,
each sentence played while the next is made, one `say` at a time. `say
-o out.wav hello` writes a WAV instead (24 kHz, one channel, 16-bit). The
first time in a terminal it asks how to address you, and it keeps the
people it talks to (`--person`, `--who`, `--people`, `--forget`). `say
-v '?'` lists all 54 of Kokoro's voices, as the Mac's `say` lists its
own, each with a line in its language to try it by. The five Japanese
voices read Japanese, and the eight Mandarin ones Mandarin, with
Flow-Say's own phonemes (`say -v jf_alpha こんにちは`, `say -v zf_xiaoxiao
你好`), as misaki's G2P gave them to Kokoro. Its page is `man/flow-say.1`
(`man flow-say` once it's installed). The design is DESIGN.md, and
CONTRIBUTING.md says how to build it, test it and send a change.

## Trying it

```bash
scripts/build-espeak-ng.sh --out target/home   # espeak-ng 1.52.0, 17 s
scripts/onnxruntime.sh --out target/home       # Microsoft's ONNX Runtime 1.31.0
cargo build --release
FLOW_SAY_HOME=$PWD/target/home target/release/say "Hello there."
FLOW_SAY_HOME=$PWD/target/home target/release/say -o hello.wav "Hello there."
```

The first `say` fetches the model (325 MB) and voices (28 MB) into
`target/home/kokoro/`. `-v` picks a voice (`-v bm_george`, `-v ff_siwis`),
and `-r` the words a minute.

## What it will do

```
say [-v voice] [-r rate] [-o out.wav] [-f file | text…]   speak, or write a WAV
say -v '?'                                               the voices
say --person <name> [--said <sound>] [-v voice] [-r rate] who's at the computer now
say --who | --people | --forget <name>
say --setup | --ready
say --hello                                              introduce itself
say --speech-dispatcher [on | off]                       Linux: Orca's voice, and every app's
```

- **It introduces itself as it's installed:** in a tab, `flowapp install
  flow-say` runs `flow-say --hello` (its download's `flowapp.json` says
  so), which asks whether to fetch the voice now, then says "Hello from
  Flow, <name>." aloud. Installed from Flow's Settings → Apps, Flow opens
  a tab for it. No leaves it for `flow-say --hello` later.
- **The voice is fetched the first time it speaks:** Kokoro's model
  (325 MB, full precision) and its voices (28 MB), from kokoro-onnx's
  GitHub release, each checked against the SHA-256 the program carries.
  They live beside the app in Flow's apps folder, so an upgrade keeps
  them and `flowapp remove flow-say` takes them away.
- **It asks how to address you** the first time it speaks in a terminal,
  says hello so you can hear the name, and lets you type how it sounds.
  `say --person` changes who's at the computer, or adds someone. A name
  typed as IPA between slashes is said that way in every voice; a
  respelling only in voices that read its letters (kana in Japanese's,
  Latin letters in all but Japanese's), and the others say the name as
  it's written.
- **Japanese** (`jf_alpha`, `jf_gongitsune`, `jf_nezumi`, `jf_tebukuro`,
  `jm_kumo`): the first time one speaks, it fetches UniDic, the dictionary
  Japanese is read with (46 MB, 199 MB unpacked), from lindera's GitHub
  release, checked as Kokoro's files are. Kanji are read by their words,
  numbers in Japanese, and a word in Latin letters is spelled out.
- **Mandarin** (`zf_xiaobei`, `zf_xiaoni`, `zf_xiaoxiao`, `zf_xiaoyi`,
  `zm_yunjian`, `zm_yunxi`, `zm_yunxia`, `zm_yunyang`): nothing is
  fetched. Words are found with jieba's dictionary and read in pinyin with
  pypinyin's, both built into the program; numbers, dates and percentages
  are read in Chinese, and a word in Latin letters is said in English.
- **Packs add voices:** `flowapp install flow-say-zh` adds Kokoro
  v1.1-zh's 103 voices (`zf_001` to `zm_100` in Mandarin, read as misaki's
  v1.1 reads it, and `af_maple`, `af_sol` and `bf_vale` in English),
  listed by `say -v '?'` after the 54; its model (380 MB) is fetched the
  first time one speaks. A pack is data alone (`packs/`, made by
  `scripts/pack-release.sh`), and does nothing without flow-say.
- **Voices can be blended:** `say -v af_heart:70+af_nicole:30 hello`
  speaks in a voice between the two, and a person can keep a blend as
  their own. A blend is of one model's voices.
- **Speech can be timed:** `[[slnc 10000]]` among the words is a silence
  of ten seconds, as the Mac's own `say` reads it, and `[[beat 1000]]`
  puts each piece after it (cut at commas) a second after the one
  before, until `[[beat 0]]`: `say "[[beat 1000]] 1, 2, 3, 4, 5, 6, 7,
  8, 9, 10"` counts to ten in ten seconds. A piece too long for its beat
  is spoken faster to fit.
- **`flow-say`** is the same program, by a name the Mac's own `say` never
  has. On the Mac, the system's `say` stays first on the PATH unless
  `flowapp first say` puts this one ahead. When this one is ahead, what
  it can't do (`-i`, `-a`, AIFF files, a Mac voice such as Samantha)
  still goes to the system's.
- **The skill** (`flow-say:say` in Flow's Settings → Skills, off until
  you turn it on): the assistant speaks only when you ask it to read
  something aloud, or to tell you a long task is done.
- **Orca's voice, on Linux:** `flow-say --speech-dispatcher on` makes
  flow-say a voice of speech-dispatcher, which Orca and other apps speak
  through, in place of espeak-ng. It asks before each step: fetching the
  voice where it isn't here, writing
  `~/.local/libexec/speech-dispatcher-modules/sd_flow-say` (so
  speech-dispatcher offers `flow-say`, in Orca's Preferences under Speech,
  or as `spd-say -o flow-say`), speaking English, Spanish, French, Hindi,
  Italian, Portuguese, Japanese and Mandarin through it in every app
  (`~/.config/speech-dispatcher/speechd.conf`, which includes the system's,
  other languages left with espeak-ng), and restarting speech-dispatcher so
  it finds it. `--speech-dispatcher off` takes it away again. It keeps
  Kokoro loaded and stops at once when Orca interrupts it; new words take
  about a quarter of a second to be heard, words said before about a
  tenth. There's no pitch, and nothing between `[[ ]]` is a command there.

## Licenses

Flow-Say is MIT or Apache-2.0, at your choice (LICENSE-MIT,
LICENSE-APACHE). Its download carries espeak-ng (GPL-3.0) as a program of
its own, with its source offered beside each release, and ONNX Runtime
(MIT). Kokoro's model and voices (Apache-2.0) are fetched, not carried.
For Japanese, the programs carry misaki's word list (Apache-2.0), and
UniDic (BSD-3-Clause) is fetched. For Mandarin, they carry jieba's
dictionary (MIT, through jieba-rs) and pypinyin's (MIT), and for
flow-say-zh's voices Kokoro v1.1-zh's vocabulary and misaki's tone lists
(Apache-2.0). flow-say-zh carries jieba's model for parts of speech and
pypinyin-dict's phrases (both MIT); its model is fetched.
