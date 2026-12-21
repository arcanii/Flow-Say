# Flow-Say: `say` in Kokoro's voices

Planned with the user on the Mac, 2026-11-16. Built on the Mac so far:
the flags, the Mac's hand-off, speech in a voice or a blend, spoken
aloud or with `-o` written to a WAV, the people it talks to, the first
time, `-v '?'`, the page and the release scripts. 0.1.1 is out for the
Mac (Apple silicon), Linux (x86-64) and Windows (x64) in flowapp's
catalog, Linux's and Windows' since 2026-11-17 and the Mac's since
2026-11-18 (its 0.1.0 since 2026-11-17). 0.1.2, which introduces itself
(`say --hello`, below), is out on all three since 2026-11-23. 0.1.3,
which speaks Japanese and Mandarin (below), making all 54 of Kokoro's
voices, is out on all three since 2026-11-30. 0.1.4, which brings
pauses and beats among the words (`[[slnc 500]]`, `[[beat 1000]]`,
below), is out on all three since 2026-12-04 (the Mac's since
2026-12-02). 0.1.5, which brings Orca's voice (a speech-dispatcher
module, so that Orca, and anything else speaking through
speech-dispatcher on Linux, speaks in Kokoro's voices, below), is out
on all three since 2026-12-20 (Linux's since 2026-12-06; the Mac's and
Windows' also say a name's respelling only in a voice that reads its
letters, below). 0.1.5.1, Linux's alone, brings Linux what the Mac's and
Windows' 0.1.5 have (the respelling, and the engine as a crate of its
own); it's a patch release, its fourth number from Cargo.toml's
`[workspace.metadata.flow-say]` (below). Three packs, `flow-say-zh` (Kokoro v1.1-zh's 103 voices),
`flow-say-de` (Thorsten-Voice's German) and `flow-say-hi` (Goonj's
Hindi, Indian English and Hinglish), are planned (below).
Flow's BACKLOG.md, "Voices: a `say` app", holds the ask. This doc is the
design as agreed, to be kept up to date as it's built. The app is
built in its own repository, Flow-Say, as Flow-Phonebook and Flow-Utils are, and goes out through flowapp like
them. The doc was Flow's `docs/design/say.md` until 2026-11-17, when it
moved here, beside what it designs; where it names a file or a function
of Flow's, it says so.

## Context

A Flow on the PC had Kokoro set up as a test: `kokoro-onnx` 0.6.1 in a
uv venv, the full-precision model `kokoro-v1.0.onnx`, `voices-v1.0.bin`,
and a `speak.py` that played `af_nicole` through `winsound`. Asked whether
this should become a flowapp skill, the user chose **an app with a `say`
program and a skill** over a skill alone. A skill alone would have the
assistant set up Python, the venv and the model on each computer, command
by command, a little differently each time.

The user's choices (2026-11-16):
- **Where it's built:** a new private repository, arcanii/Flow-Say (made
  public after 0.1.4), built the way Flow-Phonebook is. The catalog calls
  it **`flow-say`**.
- **Precision:** the full-precision model, 325 MB. It's the one heard on
  the PC. With 82M parameters it's quick enough on a CPU.
- **Where the files come from:** kokoro-onnx's own GitHub release
  (`model-files-v1.0`), where the PC's test got them. There's no copy of
  ours in Flow-releases. The SHA-256s the program carries catch any change.
- **How to address the user** ("We need the flowapp to ask the user how
  to address them, since it is now sounding like a real voice … and
  ability for the user to change it (or change a person)"): it keeps
  **several people, switched**: a short list, each with a name and how
  that name is said, one of them the person at the computer now.
- **When it asks:** the first time it speaks. A `say` typed in a terminal
  asks there. With the skill on, the assistant asks in its panel. `flowapp
  install` only says that it will ask.
- **The voice:** `af_heart`, Kokoro's own default and its best-graded
  voice, speaks until a person picks one of their own.
- **Blending voices** ("allow for blending", asked as this doc was being
  committed): a voice can be a blend of Kokoro's, given anywhere a voice
  can be, and a person can keep one as theirs.
- **The repository:** started on the Mac as `../Flow-Say`, beside
  Flow-Utils, with nothing committed or pushed yet.

## What it does

```
say [-v voice] [-r rate] [-o out.wav] [-f file | text…]
say -v '?'
say --person <name> [--said <sound>] [-v voice] [-r rate]
say --who | --people | --forget <name>
say --setup | --ready
say --hello
say --version | --help | --flow-say-version
```

- **The Mac's flags,** as `say(1)` reads them: the text is the words given
  joined by spaces, or a file's with `-f` (`-` is standard input), or
  standard input when there's neither. Each flag comes as `-v Fred`,
  `-vFred`, `--voice=Fred` or `--voice Fred` (`--rate`, `--output-file`,
  `--input-file`). Flags may stand among the words, as with the Mac's
  (`say hello -v Fred again` is `say -v Fred hello again`, tried on
  2026-11-16), and `--` ends them. `-v` picks a voice by Kokoro's name
  (`af_heart`, `bm_george`), in any case. `-r` is words a minute. Kokoro's
  `speed` 1.0 is taken as 175 words a minute (about the Mac's own pace), and
  `-r` scales it within Kokoro's 0.5 to 2 (88 to 350 words a minute). The
  175 is to be checked by ear.
- **`-v '?'`** lists the voices one per line, as the Mac's do: the name,
  its language as a locale (`en_US`, `en_GB`, `es_ES`, `fr_FR`, `hi_IN`,
  `it_IT`, `pt_BR`), and `# ` with a line of its own to try it, in its
  language, in the Mac's columns:
  ```
  af_heart            en_US    # Hello! My name is Heart.
  em_santa            es_ES    # ¡Hola! Me llamo Santa.
  hm_psi              hi_IN    # नमस्ते, मेरा नाम साई है।
  ```
  A voice is called by its name after the `_`. Hindi's four are written
  in Devanagari, since espeak-ng reads Latin letters there as English.
  It lists all 54 voices (below), even before they're
  fetched, since the program carries their names beside the file's
  SHA-256.
- **Blends:** `-v af_heart+af_nicole` speaks in a voice halfway between
  the two. `-v af_heart:3+af_nicole:1` uses the shares given: any numbers
  above nothing, taken as parts of their sum, so `70` and `30` read as
  percentages. Any number of voices can be blended. A blend speaks the
  language of the voice named first, so `bf_emma+af_heart` is British
  English. No Mac voice name has `+` or `:` in it, so a blend is never
  handed to the Mac's `say`, and a blend naming a voice Kokoro doesn't
  have is an error, on the Mac too. `-v '?'` lists Kokoro's own voices,
  not blends.
- **Timing,** among the words: `[[slnc 500]]`, the Mac's own, is a
  silence of 500 ms, and `[[beat 1000]]`, Flow-Say's, puts each piece
  after it a second after the one before, until `[[beat 0]]`, so
  `say "[[beat 1000]] 1, 2, 3, 4, 5, 6, 7, 8, 9, 10"` counts to ten in
  ten seconds (Pauses and beats, below).
- **`-o`** writes a WAV (24 kHz, one channel, 16-bit) and plays nothing.
- **Speaking** begins once the first sentence is made, while the next is
  being made. It returns when the last has played. Ctrl+C stops it at
  once.
- **One at a time:** a second `say` waits for the first to finish (a lock
  in the app's folder, `speaking.lock`, held from before the model loads
  until the last run has played, so two never take its memory at once
  either). Otherwise the user's own `say` and the assistant's would talk
  over each other. The system lets the lock go however the program ends,
  Ctrl+C too, so nothing is left to clear.
- **Two names, one program:** the download's `bin/` holds the same program
  as `say` and `flow-say`, since flowapp copies programs and makes no
  links. On the Mac, `/usr/bin/say` comes first on the PATH unless
  `flowapp first say` puts this one ahead. `flow-say` always means this
  one, so the skill, scripts and the docs use that name.
- **On the Mac, what it can't do goes to the system's `say`:** a flag of
  the Mac's it doesn't take (`-a`, `-i`, `-n`, `--progress`,
  `--file-format`, `--data-format`, `--channels`, `--bit-rate`,
  `--quality`), a `-v` naming a voice Kokoro hasn't (`-v Samantha`, or
  `-v ''`), or, with no `-v`, an `-o` whose name doesn't end in `.wav`
  (`-o out.aiff`; the person now's own voice doesn't count, since a
  script written for the Mac's knows nothing of it). In each case it
  `exec`s `/usr/bin/say` with exactly the same arguments, never a `say`
  found on the PATH, so it can't hand itself back. That makes `flowapp
  first say` safe for scripts written for the Mac's `say`. (The Mac's own
  speaks a voice it doesn't know in its default voice, and exits 0.) A
  blend is never handed off, even one naming a Mac voice, and one of
  Kokoro's voices with an `-o` that isn't a `.wav` is an error, since the
  Mac's couldn't speak it. On Windows and Linux, which have no `say` of
  their own, these are errors.
- **Exit codes:** 0 when it has spoken or written the file, and 1 for an
  error: fetching failed, a voice it doesn't know, nothing to say, or a
  flag it doesn't know, which also prints the usage line, as the Mac's
  `say` does.
- **`--flow-say-version`** is answered however it runs, as Flow-Utils'
  `--flow-utils-version` is, so the release scripts can ask the copy they
  pack. `--version` says the same.

## People: who it's talking to

`apps/flow-say/people.json` (below) keeps them:

```json
{"format": 1, "now": "Mika",
 "people": [{"name": "Mika", "said": "Meeka", "voice": "af_heart:70+af_nicole:30", "rate": 0}]}
```

- **`name`** is how the name is written, as the assistant writes it to the
  user. **`said`** is how it sounds: a respelling (`Meeka`), or IPA between
  slashes (`/mˈiːkə/`), which goes straight to the model as phonemes.
  `voice` (one of Kokoro's, or a blend) and `rate` are that person's
  own. Where they're empty, the
  default voice is `af_heart` and the default rate is 175.
- **`now`** is the person at the computer. There's one for the computer,
  not one for each tab.
- **Speaking a name:** any word in the text that matches the name of a
  person on the list (whole words, in any case, so `Mika's` but never
  `Mikael`, the longest name first) is spoken as their `said`, where
  that differs. So neither the assistant nor a script needs to know how
  to say it. A respelling takes the name's place in what espeak-ng is
  given; IPA goes to the model as it is, among espeak-ng's phonemes for
  the words either side.
- **A respelling in the voice's own letters:** IPA suits every voice,
  but a respelling is used only by a voice whose language reads every
  letter in it, and elsewhere the name is said as it's written: Latin
  letters in every language but Japanese (whose phonemes spell them out
  a letter at a time; Mandarin's say them in English), Devanagari in
  espeak-ng's seven (Hindi's own, the others' through Hindi's data),
  kana in Japanese alone, and Han characters in Japanese and Mandarin,
  each reading them its own way. espeak-ng says any other script by its
  name, letter by letter. A name kept as `ミカ` for a Japanese voice was
  said by an English one as "Japanese letter, Japanese letter" until
  this rule (found 2026-12-20, when Flow's voice mode read a reply that
  named the user in an English voice, the language Flow picks by the
  reply's). Where the longest name on the list has a respelling the
  voice can't read, it's still the one matched, said as written, so a
  shorter name inside it isn't said as that other person's.
- **`say --person <name>`** makes that person the one now, adding them if
  they're new. It speaks nothing. `--said`, `-v` and `-r` given with it
  are kept as theirs (`say --person Mika -v af_nicole`), the voice
  checked as `-v` is, so a Mac voice can't be kept. Someone on the list
  keeps their name as first written, whatever its case later. Text given
  with it is an error.
- **`say --who`** prints the person now: `Mika`, or `Mika (said Meeka)`
  where it's said otherwise. With nobody set, it prints nothing and exits
  1. **`say --people`** lists them all, a line each, the person now marked
  `*`, with their own voice and rate where they have them. **`say
  --forget <name>`** takes one off the list, and exits 1 for someone who
  isn't on it.
- **The file** is written a person a line, whole or not at all. A file
  that isn't a list, or is a newer format, is left as it is: `--person`,
  `--who`, `--people` and `--forget` refuse it, and a `say` speaks
  without its names, saying so.
- **First asked** the first time it speaks, as below. Names are the user's
  own: nothing of them goes anywhere but this file. The tests use made-up
  ones.

## The first time

The model and voices aren't in the signed download, so the first `say`
that needs them fetches them (see Fetched on first use, below).

**In a terminal** (standard input and standard error both terminals,
speaking aloud, not `-o`), where there's no `people.json` yet, in this
order:
1. It says on stderr what it's fetching, where from and how much (a line
   for each file), then fetches on a thread, a progress line (`24% of 354
   MB`, over both files) redrawn as it goes.
2. Meanwhile it asks "How should I address you?" Enter skips the
   question. A name given is added and becomes the person now. Either
   way the list is written, so a question skipped isn't asked again. The
   progress line is left alone while the question is asked, and drawn
   again below the answer.
3. Once the files are fetched and checked, it says "Hello, <name>." in
   the voice that will speak, and asks "Did that sound right? Press Enter
   if so, or type it the way it sounds." It goes again until Enter, each
   respelling spoken.
4. Then it speaks the text it was given.

**Not in a terminal** (the assistant, a script, a pipe): it fetches with
one line on stderr per file and asks nothing. Nobody is added.

**`say --setup`** does the same on purpose: it fetches whatever isn't
there, and asks who's there where nobody is set (after a question
skipped too). **`say --ready`** exits 0 when the files are there and
checked, and 1, saying how many MB would be fetched, when they aren't.
The skill asks it before the first speech.

**`say --hello`** introduces it, as flowapp runs it once it's installed
(the user's ask of 2026-11-17, built for Flow 0.1.46 as they chose on
2026-11-23, "Ask, then real voice"; Flow's `docs/design/app-hello.md`).
The download says so in a `flowapp.json` at its root, `{"hello":
["flow-say", "--hello"]}`, which flowapp runs by its path after a fresh
install in a terminal, and Flow's Settings in a tab of its own. In a
terminal:
1. Where the voice isn't all here: "flow-say would like to introduce
   itself. Its voice is a 354 MB download. Fetch it now? [Y/n]", the
   size what's left to fetch. Enter or yes goes on; anything else says
   "Type flow-say --hello whenever you'd like to hear it." and ends.
2. Where nobody's been asked yet, the first time as above: fetched on a
   thread while "How should I address you?" is asked.
3. A greeting from Flow aloud, with "Did that sound right?" after it
   where the name was just given. It's one of four (`hello.rs`), picked
   at random once a run so the check hears the same one each time: by
   the local clock, "Good morning, <name>. I am Flow." (afternoon from
   noon, evening from 6, and "Hello, <name>. Up late? I am Flow." from 11
   until 5); "Hello, <name>. I am Flow. Let's terminal together."; "Hi,
   <name>. I am Flow. What shall we make today?"; or "Welcome, <name>. I
   am Flow, and I'm glad you're here.", each without the name where
   nobody's set. It was "Hello from Flow, <name>." until the user heard
   it (2026-11-23): "sounds odd", and "make a few greetings and
   randomize? It could say the period of day".

Not in a terminal it says nothing and exits 0, so flowapp's tries of the
download can run it.

Two `say`s fetching at once would write the same `.part`, so a fetch
holds `fetching.lock` in the app's folder, and looks at what's there
again once it has it. `FLOW_SAY_FETCH_FROM` names a local server (http,
`127.0.0.1` or `localhost`, nothing else) to fetch from instead of
GitHub, for trying the first time; the SHA-256s are checked either way.

## How it speaks

All of it is the program's own, in Rust. There's no Python.

1. **Sentences:** the text is cut into sentences and clauses at `. ! ? ;
   : ,` followed by a space (so `1,234` and `3.5` stay whole). Each piece
   keeps the mark it ended with. Names are put as they're said.
2. **Phonemes from espeak-ng,** run as a program of its own (see
   espeak-ng and the GPL): `espeak-ng --path=. -q --ipa -v <lang>`, run
   in the download's data folder, the pieces on its standard input. (The
   path is `.` because espeak-ng keeps the one it's given in 160 bytes,
   230 on Windows, and looks in `/usr/local/share` for a longer one,
   which a deep home folder's whole path would be.) The output
   is IPA with stress marks. That's what kokoro-onnx gets from
   phonemizer's espeak backend (`preserve_punctuation`, `with_stress`).
   The marks are put back between pieces, as phonemizer does, and
   espeak's language-switch marks (`(fr)`) are taken out. The voice
   picks the language: `a` en-us, `b` en-gb, `e` es, `f` fr-fr, `h` hi,
   `i` it, `p` pt-br. One espeak-ng runs for each `say`, with all its
   pieces, a line each. As tried with 1.52.0 (2026-11-16), espeak-ng ends
   a clause at each line it reads and writes a line for each clause, but a
   piece can come back as several lines (at a dash, `...` or `Dr.`), and
   with an empty one after its words where only something unsayable
   follows a stop (`word… ` and a backquote). So a blank line can't keep
   pieces apart: it held for a README and broke on this doc. Instead, a
   line of digits (`9 0 9 0 9`) goes before and after each piece. Its
   sound comes back as one line, the same each time, in all seven
   languages, so the first line out is its sound and the pieces are what
   comes between. Where the count doesn't fit (a piece that is those
   digits), each piece gets a run of its own.
3. **Tokens:** each phoneme becomes its id in Kokoro's vocabulary (its
   `config.json`, Apache-2.0, carried in the program), and anything not
   in it is dropped. Runs of at most 510 tokens are made, breaking at a
   sentence where it can and at a clause where it must. The first run is
   the first sentence alone, so speaking starts once that much is made,
   and each after it holds at most three times the tokens of the one
   before (of 32 at least). The model speaks about seven times faster
   than it's heard on the Mac, and eight on Linux (an AMD Ryzen AI Max+
   395, 2026-11-17), so each run is made while the one before
   it plays. With the first sentence alone and the rest packed to 510,
   tried first, a long file stopped for about a second after its first
   sentence while a full run was made.
4. **The model** through ONNX Runtime (MIT), with the `ort` crate's
   `load-dynamic`. The library is loaded from the download's `lib/` by
   its full path, never by its name, since Windows 11 has an older
   `onnxruntime.dll` of its own in System32. On Windows, Microsoft's
   library needs the Visual C++ runtime, which the download carries beside
   it (Its files), and `say` has Windows look in `lib/` for it
   (`SetDllDirectoryW`) before loading the library, since `ort` loads it
   with no flags and Windows would look beside the program and in System32
   only. The programs link their own C runtime statically, so they start
   on a PC without Microsoft's redistributable and load no other copy
   first. Each run's inputs are named
   by what the model says it takes, as kokoro-onnx reads them:
   `input_ids` (or `tokens` in older exports), `[[0, …tokens, 0]]`,
   int64; `style`, the voice's row for that many tokens (row n − 1 of its
   510), float32 1 × 256. For a blend, it's each voice's row times its
   share, summed, the way Kokoro's own `KPipeline` averages voices given
   with commas. Then `speed`, float32, or int32 where the export
   says so (v1.0's export takes `input_ids` and a float `speed`). Out
   comes the audio, float32 at 24,000 samples a second. It runs on the
   CPU, with ONNX Runtime's own threads, one a core, spinning between
   operations; a program that speaks beside other work can take fewer,
   which sleep (`Model::load_with`, `Threads`), as a game's radio takes
   four for a quarter of the CPU. `ort` is 2.0.0-rc.15, made for
   ONNX Runtime 1.31.0, and the library is Microsoft's v1.31.0
   (`third_party/onnxruntime/README.md`). Each run's audio is trimmed of
   the silence at its ends (frames 60 dB below its loudest) and the runs
   are joined with 0.25 s after a sentence and 0.1 s after a clause, as
   kokoro-onnx joins its batches by default.
5. **The voices** are `voices-v1.0.bin`, a NumPy `.npz`: a zip of 54
   `.npy` arrays, stored, not deflated, each `<f4` 510 × 1 × 256. They're
   read with no crate: the zip's central directory, then each array's
   header. Only the voices asked for are read.
6. **Playing** through flow-sdk's `audio` feature, as its `Clip` is made
   for: cpal on the Mac (CoreAudio) and Windows (WASAPI), and ALSA's
   library, loaded as it runs, on Linux (its default device, which on
   Ubuntu 26.04 is PipeWire's ALSA plugin, a stream named `say`). Each
   run is a `Clip` at 24 kHz,
   with a short silence between sentences. The SDK's `Audio` at v0.1.3
   can't say when a clip has finished, and plays clips side by side, so
   until it can (an `Audio::busy` at its next tag, moved with Flow and
   Flow-Utils), `say` keeps the time itself: each run, its pause after
   it, goes from a thread of its own once the one before has had its
   length, timed from when that one went, so a late one leaves a gap,
   never two runs over each other. The output is opened with five
   seconds of silence as the model starts to load, so it's open by the
   time the first run is made. `say` returns 0.3 s after the last run's
   length, for the output's own delay (Bluetooth's), since the sound stops
   with the program. Without a way to ask, it can't tell that no output
   opened (no device, or no ALSA library on Linux): it then plays nothing
   and returns as if it had.

Which voices: Kokoro v1.0 has 54. The 41 in the seven languages espeak-ng
gives Kokoro its phonemes for are spoken: American English (20: `af_*`,
`am_*`), British English (8: `bf_*`, `bm_*`), Spanish (3), French (1),
Hindi (4), Italian (2) and Brazilian Portuguese (3). Japanese (`jf_*`,
`jm_kumo`, 5) and Mandarin (`zf_*`, `zm_*`, 8) were trained on phonemes
from misaki's own G2P, not espeak's, so each has one of its own, planned
and built below (Japanese, then Mandarin), making all 54.

## Pauses and beats

A text can be timed with what's written between double brackets among
its words (`src/commands.rs`), asked for on 2026-12-01: a count to ten
that takes ten seconds, and a pause of ten seconds between words.

- **`[[slnc 500]]`** is a silence of 500 ms, the Mac's own embedded
  command: its `say` reads it so too (tried on 2026-12-01, `one [[slnc
  2000]] two` was 2.18 s longer than `one two`), so a text written for
  it pauses as long here. The pause a stop or a comma would make isn't
  added to it. `say "Waiting 10 seconds [[slnc 10000]] and done"` is
  silent for 10.09 s between its words: the 10 s, and the frame kept
  either side of what's heard.
- **`[[beat 1000]]`** is Flow-Say's own: each piece after it starts
  1000 ms after the one before, until `[[beat 0]]`, and the last has its
  beat whole. `say "[[beat 1000]] 1,2,3,4,5,6,7,8,9,10"` counts to ten in
  ten seconds: its WAV is 10.000 s, each number heard 50 to 100 ms after
  its beat, and played it took 11.0 s with the model's loading and the
  output's delay. On a beat, a comma cuts with nothing after it too
  (`1,2,3`), but not between thousands (`1,000`). Each piece is a run of
  its own. The Mac's `say` speaks a command it doesn't know, `beat`
  among them.
- **A piece too long for its beat** is spoken again faster: where what's
  heard of it (to 40 dB below its loudest, `model::heard`) takes more
  than nine tenths of its beat, at the speed that makes it nine tenths,
  as far as Kokoro's fastest (2, as `-r 350`). Where it's still longer,
  it takes the beats it needs, so the next still starts on one: a count
  on beats of 250 ms takes two each. What's heard is measured, not the
  whole run: Kokoro leaves a quarter of a second of quiet after a word,
  which `trimmed` keeps (60 dB down), and counted, half-second beats
  first took two each. That quiet, past the end of a piece's beats, is
  faded out over 10 ms and left off.
- **Played,** a piece on a beat takes about a fifth of a second to make
  on the Mac, and one spoken again twice that, which on half-second
  beats could fall behind them. So the pieces are held until the rest
  can be made before their turns (`speech::in_time`, a quarter more time
  allowed each): at once where a piece is made in less than a beat, else
  once enough are made ahead. The player's turns then keep the beat,
  each timed from when the one before went.
- **A silence played** is clips of silence a second long at most, each
  made in its turn (`Player::rest`), so the output stays open through it
  and a long one is never held whole. A silence is at most an hour and a
  beat a minute. A command it doesn't do (the Mac's `rate`, `volm`,
  `emph` and the rest) or can't read is left out unspoken, brackets that
  aren't closed are words, and several commands may share the brackets
  between semicolons, as the Mac's may.

## Japanese

Asked by the user on 2026-11-29 ("Send it, Japanese first"), with
Mandarin to follow.

**What Kokoro heard.** Kokoro's `j` voices were trained on phonemes from
misaki's first Japanese G2P (hexgrad/misaki, Apache-2.0): `ja.py` as it
was at `fdc9c5e` (2025-01-13), which is `cutlet.py` today, unchanged
in what it does. misaki's README says it came before any Kokoro model
was trained: cutlet, then fugashi, MeCab and unidic-lite, which is
UniDic 2.1.2. Its sounds are IPA, with spaces between words and no pitch
accent. Kokoro's own pipeline uses this path for `j` (`JAG2P()`'s default,
`cutlet`); the second, pyopenjtalk's, came later. Flow-Say's G2P is its
own, written in Rust from scratch by reading misaki's for what it does,
and takes nothing of misaki's code or cutlet's (MIT). The sounds of the
kana are facts, written out here as a table.

**The steps,** for each piece of the text (`engine/src/japanese/`):

1. **Normalized** as misaki does it: `〜` or `～` before a digit becomes
   から (a range); the small katakana of Ainu (ㇰ to ㇿ) become their full
   size; then NFKC, which also makes full-width letters and digits
   half-width and half-width katakana full-width (`icu_normalizer`, which
   lindera's `url` already builds in).
2. **Numbers** read in hiragana, before the words are found, as misaki
   reads them: いち, に, さん, よん, ご, ろく, なな, はち, きゅう, じゅう,
   ひゃく, せん, まん and おく, with さんびゃく, ろっぴゃく, はっぴゃく,
   さんぜん, はっせん, いっせん (a thousand inside a larger number), and
   ゼロ for 0. The rules are written here, not taken from misaki's
   `num2kana` (MIT, Greatdane's). Three things differ, where misaki reads
   the digits on either side apart: `1,234` is one number; `3.14` is
   さん点いちよん (the point as 点, which UniDic reads テン, since it finds
   a bare てん as て and ん); and 兆 is read, with a number of more than 16
   digits read digit by digit (misaki stops at nine).
3. **Words** from UniDic 2.1.2 through lindera 6.2.0 (MIT; 7.0 was eight
   days old when this was planned): each word's pronunciation
   (`phonological_surface_form`, UniDic's `pron`, where 東京 is トーキョー
   and は is ワ), else its surface, in hiragana. A word lindera doesn't
   know is read by its surface where it's kana, by the marks' table where
   it's a symbol, and not at all where it's anything else (an unknown
   kanji), as cutlet reads it.
   - **Letters** are one difference from misaki. misaki passes a word in
     ASCII through as it is, and Kokoro's vocabulary then keeps only some
     of its letters, which aren't Japanese sounds. Here each letter is read
     as UniDic reads it (`ABC` as エービーシー), and a run of them is said
     as one word, as a Japanese reader spells an acronym out. ASCII marks
     still go through as they are.
4. **Grouped:** words next to each other are said as one, with no space
   between, where what they make is in misaki's `ja_words.txt` (147,570
   words, Apache-2.0), carried in the program
   (`third_party/misaki/`, with its notice). This is what decides the
   spaces Kokoro heard, so it's carried word for word.
5. **Kana to sounds** by the table (the facts misaki's `HEPBURN` table
   also holds: し `ɕi`, す `sɨ`, つ `ʦɨ`, ふ `ɸɯ`, う `ɯ`, が `ɡa`, き
   `kʲi`, ざ `ʣa`, る `ɾɯ`, わ `βa`, くぁ `kᵝa` and the rest), with its
   rules:
   - a pair (しゃ `ɕa`, きゅ `kʲɨ`) goes first;
   - a kana before a small one (ゃゅょぁぃぅぇぉ) that isn't a pair
     loses its vowel to the small one's;
   - っ is `ʔ` and ー is `ː`;
   - ん is `m` before m, p or b; `ŋ` before k or ɡ; `ɲ` before ɲ, ʨ or
     ʥ; `n` before n, t, d, ɾ or z; and `ɴ` otherwise, or at a word's
     end;
   - ゝ repeats the kana before and ゞ voices it (misaki keeps the kana
     itself there, which Kokoro's vocabulary then drops), while 々 and 〃
     are nothing.
6. **Spaces:** one after each word, none before a closing mark and one
   before an opening one (「 is `“`, 」 is `”`), and none on either side of
   a `ʔ` unless a mark is there. Parentheses become `«` and `»`, as
   misaki makes them, which Kokoro's vocabulary doesn't have, so they're
   dropped like anything else outside it.
7. **Marks:** the text is cut at 。！？． (sentences) and 、，；：
   (clauses) whether or not a space follows, as Japanese and Chinese
   write them, and at an ASCII mark followed by kana or a kanji
   (`すごい!本当`). A piece's marks go back after its phonemes as
   Kokoro's: 。 is `.`, 、 is `,`, and the full-width ones their ASCII.

**The dictionary** is fetched the first time a Japanese voice speaks, as
Kokoro's files are (Its files): `lindera-unidic-6.2.0.zip` from
lindera's release v6.2.0, 46,359,822 bytes, SHA-256
`45dc294a729afefb513f5732aff025bf530e54ae52b2cea22618f44e9acdda81` (the
same as GitHub's digest), made by lindera from unidic-mecab-2.1.2 (BSD,
The UniDic Consortium). It's unpacked into
`apps/flow-say/lindera-unidic-6.2.0/` (199 MB) through a `.part` folder,
each file's CRC-32 checked, and then the zip is deleted. lindera reads it
memory-mapped, so it loads in a few milliseconds. Only a Japanese voice
fetches it; `--setup` and `--ready` stay Kokoro's files.

**`-v '?'`** lists the five, `ja_JP`, each saying こんにちは、私の名前は
アルファです。 as the Mac's Kyoko does, with its name in katakana: アルファ,
ゴンギツネ, ネズミ, テブクロ and クモ.

**Not yet:**
- **Names.** A name is matched as a whole word, so in Japanese, where
  nothing comes between words, a name joined to what follows (ミカさん)
  isn't found. A respelling in kana works where the name stands apart.
- **Greetings.** The first time's "Hello, <name>." and `--hello`'s are in
  English, which a Japanese voice says badly. Japanese ones would be
  written with someone who speaks it.
- **Listening.** Someone who knows Japanese listens before it's released.

## Mandarin

Asked by the user on 2026-11-29 ("Let's do Chinese next"), once Japanese
was built and committed.

**What Kokoro heard.** Kokoro's `z` voices were trained on misaki's
`zh.py`, its `legacy_call`: Kokoro's pipeline gives Kokoro-82M
`ZHG2P(version=None)`, and the bopomofo of misaki's `1.1` is for the
separate v1.1-zh model. That path takes jieba's words, pypinyin's pinyin
and pinyin-to-ipa's sounds, with no tone sandhi. Flow-Say's G2P is its own,
written in Rust from scratch by reading misaki, pypinyin (MIT), cn2an
(MIT) and pinyin-to-ipa (MIT) for what they do, taking none of their code.
The sounds of initials and finals are facts, written out here as tables.

**The steps,** for each piece of the text (`engine/src/mandarin/`):

1. **Numbers** read in Chinese characters before anything else, as
   cn2an's `transform(text, "an2cn")` reads them (`numbers.rs`), in its
   order:
   - a range before a measure word (`5-10公斤`) is 五到十公斤;
   - a date's year digit by digit and its month and day as numbers
     (`2024年11月29日` is 二零二四年十一月二十九日);
   - a fraction (`1/2`) is 二分之一, a percentage (`50%`) 百分之五十, and
     `25℃` is 二十五摄氏度;
   - any other number as an amount: 一百零五, 一千零一, 一万一千, 十 for
     10 (not 一十), 二 for 2 (never 两), 负 for a minus, and a decimal's
     digits one by one after 点.
   Two things differ, where cn2an reads one number as two: `1,234` (its
   thousands marked) is one number, and a `-` after a digit or a letter
   (`2024-11-29`) is a dash, not a minus. Past cn2an's sixteen digits a
   number is read digit by digit, where cn2an gives up.
2. **Marks** inside a piece as misaki's `map_punctuation` makes them:
   «《「【 are `“`, »》」】 are `”`, and （） are `(` and `)`, which Kokoro's
   vocabulary has. A piece's own marks (。！？．、，；：, which cut the
   text whatever follows, as for Japanese) go back after its phonemes as
   `. ! ? . , , ; :`.
3. **Runs:** the text is split into runs of Han characters
   (U+4E00 to U+9FFF, as misaki's pattern has them) and runs of anything
   else.
4. **Words:** each Han run is cut into words by jieba-rs 0.11.0 (MIT),
   with its hidden Markov model for words it doesn't know, as jieba's
   `lcut` does by default. Its built-in dictionary is Python jieba's
   `dict.txt`, line for line, but one entry with a Latin letter in it
   (`B超`), which a Han run never holds (compared 2026-11-29).
5. **Pinyin** for each word, as pypinyin 0.55.0's `lazy_pinyin(word,
   Style.TONE3, neutral_tone_with_five=True)` gives it (`pinyin.rs`):
   - the word is cut again, longest first, into phrases in pypinyin's
     `phrases_dict.json` (47,111 phrases), as its `mmseg` cuts it;
   - a phrase is read as the dictionary has it (银行 is yín háng); any
     other character by the first of its readings in `pinyin_dict.json`
     (41,923 characters; 行 alone is xíng);
   - each syllable is written with its tone as a digit at its end, `ü` as
     `v`, and 5 for a neutral tone, which has no mark (一点儿's er).
   Both dictionaries are carried in the program as pypinyin's files, byte
   for byte (`third_party/pypinyin/`, pinned by SHA-256, with its MIT
   license). A character in neither is said as nothing.
6. **Sounds** for each syllable, as misaki's `transcription.py` (from
   stefantaubert/pinyin-to-ipa) gives them, its first choice where it has
   two (`ipa.rs`):
   - the initial and final as the Chinese pinyin scheme has them, strict:
     y and w aren't initials (ya is ia, wu is u, yu is ü), iu is iou, ui
     is uei, un is uen, and u after j, q or x is ü;
   - initials: b `p`, p `pʰ`, m `m`, f `f`, d `t`, t `tʰ`, n `n`, l `l`,
     g `k`, k `kʰ`, h `x`, j `ʨ`, q `ʨʰ`, x `ɕ`, zh `ꭧ` (U+AB67, standing
     for ʈʂ), ch `ꭧʰ`, sh `ʂ`, r `ɻ`, z `ʦ`, c `ʦʰ`, s `s`;
   - finals, the tone's place marked `0`: a `a0`, ai `ai0`, an `a0n`, ang
     `a0ŋ`, ao `au0`, e `ɤ0`, ei `ei0`, en `ə0n`, eng `ə0ŋ`, i `i0`, ia
     `ja0`, ian `jɛ0n`, iang `ja0ŋ`, iao `jau0`, ie `je0`, in `i0n`, iou
     `jou0`, ing `i0ŋ`, iong `jʊ0ŋ`, ong `ʊ0ŋ`, ou `ou0`, u `u0`, uei
     `wei0`, ua `wa0`, uai `wai0`, uan `wa0n`, uen `wə0n`, uang `wa0ŋ`,
     ueng `wə0ŋ`, uo and o `wo0`, ü `y0`, üe `ɥe0`, üan `ɥɛ0n`, ün `y0n`;
     i after zh, ch, sh or r, and after z, c or s, is `ɨ0`;
   - said alone: er `ɚ0`, o `ɔ0`, ê `ɛ0`, io `jɔ0`; m `m0`, n `n0`, ng
     `ŋ0`, hm `hm0` and hng `hŋ0`;
   - the tone in the `0`'s place, as misaki's arrows: first `→`, second
     `↗`, third `↓`, fourth `↘`, neutral nothing. (misaki writes the
     glides' U+032F and the tones' letters, then takes the first out and
     turns the second into arrows; written here, they're never put in.)
   A word's syllables are said with nothing between them, and its words
   with a space, so 你好 is `ni↓xau↓`.
7. **Letters:** misaki passes a run of Latin letters through as it is,
   and Kokoro's vocabulary keeps only some of them, which aren't sounds
   of Mandarin. Here each such word is said by espeak-ng's American
   English, as misaki's later frontend does with its `en_callable`, all of
   a `say`'s in one run of it. Anything else that isn't Han goes through
   as it is, and what Kokoro's vocabulary lacks is dropped. A space goes
   between runs of different kinds, where misaki joins them with
   nothing.

**The eight voices,** `zh_CN` in `-v '?'`, each saying 你好！我叫晓晓。 as
the Mac's Tingting says hers, with its name in characters: `zf_xiaobei`
晓北, `zf_xiaoni` 晓妮, `zf_xiaoxiao` 晓晓, `zf_xiaoyi` 晓伊, `zm_yunjian`
云健, `zm_yunxi` 云希, `zm_yunxia` 云夏 and `zm_yunyang` 云扬, the names
of the Azure voices Kokoro's were made after. That makes all 54 of
Kokoro's voices spoken.

**Nothing is fetched:** jieba's dictionary is built into jieba-rs
(compressed, through its `default-dict`), and pypinyin's two are 3.3 MB.
They're read the first time a Mandarin voice speaks in a `say`, and not
otherwise.

**Not yet:**
- **Checked against misaki itself.** The phonemes are checked by hand
  against the rules above. Running misaki, jieba, pypinyin and cn2an from
  PyPI to compare sentence for sentence wasn't allowed on this Mac
  (2026-11-29); with the user's word it could be.
- **Names.** As in Japanese, a name is matched as a whole word, and
  Chinese has no spaces between words.
- **Greetings.** The first time's and `--hello`'s are in English.
- **Listening.** Someone who knows Mandarin listens before it's released.

How long it takes to start (loading 325 MB on each `say`) and to speak,
and how much memory it needs, are measured on each system. On the Mac
(Apple Silicon, release build, 2026-11-16), `say -o` took 0.54 s for
"Done." from start to file, 1.5 s for 6.6 seconds of speech, and 19 s for
157 seconds of it, using at most 663 MB of memory. Spoken aloud
(2026-11-17), 4.86 seconds of speech took 5.75 s from start to return,
the first sound about 0.6 s in; a second `say` started with it ended
2.3 s after it; Ctrl+C stopped one in 21 ms with the lock let go. On
Windows (x64, AMD Ryzen 9 9950X3D, release build, 2026-11-17), with its
files on the computer's own disk, "Done." took 0.82 s, and the README's
247.7 seconds of speech (it has grown since the Mac's) 22.9 s, about 11
times faster than it's heard, using at most 1,117 MB of memory; read from
a network share, the model's load made "Done." 4.15 s and the README
26.0 s. Spoken aloud through WASAPI, each of the seven languages' lines
spoke, a second `say` started with another ended 2.9 s after it, and
Ctrl+C (Windows' own exit, `0xC000013A`) let go of the lock. On
Linux (Ubuntu 26.04, an AMD Ryzen AI Max+ 395 with 32 threads, release
build, 2026-11-17), `say -o` took 0.85 s for "Hello there." (0.98 s of
speech), 32 s for the README's 248 seconds of speech and 143 s for
the handover notes' 1,154, using at most 1.1 to 1.3 GB of memory, about twice
the Mac's (not looked into: ONNX Runtime's own threads, one a core, are
the likeliest). Spoken aloud, 3.79 seconds of speech took 4.90 s from
start to return; two started together took turns, the second ending
3.7 s after the first; Ctrl+C stopped one in 35 ms with the lock let go.

## Packs: flow-say-zh, flow-say-de and flow-say-hi

Planned with the user on 2026-12-02: three more apps in flowapp's
catalog, each adding a finetune of Kokoro-82M, with voices of its own, to
flow-say. flow-say-zh was built on 2026-12-03 (below), not yet released;
flow-say-de and flow-say-hi are not built. The asks came from Flow's roadmap:

- `flow-say-zh`, Kokoro v1.1-zh's 103 voices ("adding it as flow-say-zh
  as an extension pack"), since Kokoro's own `VOICES.md` grades all eight
  of v1.0's Mandarin voices D;
- `flow-say-de`, Thorsten-Voice's German voice ("add the German one as
  flow-say-de too"), since v1.0 speaks no German;
- `flow-say-hi`, Goonj's fifteen voices in Hindi, Indian English and
  romanized Hinglish ("add the Hindi one as flow-say-hi too"), beside
  v1.0's four Hindi voices.

**Chosen with the user, 2026-12-02:**

- **Data packs, their code in flow-say.** A pack has no program. Its
  download is a manifest and its data; flow-say reads them, so the
  program, ONNX Runtime, espeak-ng, the people, the lock and the player
  stay one.
- **Each model's own text-to-phonemes, in Rust** (below), as Japanese's
  and Mandarin's were written again: misaki's v1.1 Mandarin for
  `flow-say-zh`; semidark's German (`DEG2P`) for `flow-say-de`, its
  normalization and its word list with it; Goonj's routing for
  `flow-say-hi`, its Hinglish judged a piece at a time.
- **flow-say-zh's three English voices too.**
- **flow-say-de's epoch 5,** taken by its `_ep5` files (below).
- **An ONNX made here, where none exists, and hosted on
  arcanii/Flow-releases** (flow-say-de's and flow-say-hi's, below).
- **espeak-ng's German dictionary in flow-say's own espeak-ng,** not in
  the pack.
- **Goonj shipped as its card's Apache-2.0,** with what's known of its
  training audio on record (below).
- **Goonj's voices by its own names** (`hi_meera`, `en_priya`), and its
  English from espeak-ng, as flow-say's English voices have it.
- **Here:** this repository, this doc, and Flow-Say's release scripts.

**What a pack is,** the same for both (`apps/<pack>/<version>/`):

```
pack.json              what it adds: its format, its name, version and the
                       catalog's summary, its model's two files (the ONNX
                       and the voices) with where they're fetched from, each
                       file's name, size and SHA-256, its vocabulary, and its
                       voices with what reads them and lines to try them
share/                 its data (each pack's, below)
LICENSE-MIT, LICENSE-APACHE, THIRD-PARTY-NOTICES.txt
```

`pack.json`, format 1, as `engine/src/packs.rs` reads it (`packs/flow-say-zh/`
is the first):

```
{"format": 1, "name": "flow-say-zh", "version": "0.1.0", "summary": "…",
 "model": {"from": "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.1/",
           "onnx": {"name": "kokoro-v1.1-zh.onnx", "size": …, "sha256": "…"},
           "voices": {"name": "voices-v1.1-zh.bin", "size": …, "sha256": "…"},
           "vocabulary": "v1.1-zh"},
 "voices": [{"name": "zf_001", "speaks": "zh-v1.1", "line": "你好！我是一号。"}, …]}
```

- **Read strictly:** the pack's name must be its app's; the model's
  address GitHub's over https, as fetching allows; each file a plain name
  with a SHA-256; the vocabulary one flow-say carries (`v1.0` or
  `v1.1-zh`, `tokens::Vocabulary`). A pack that fails any of these is left
  alone. A voice is a name of lower-case letters, digits and `_`; one
  whose `speaks` this flow-say can't read (`zh-v1.1`, `en-us`, `en-gb`)
  is left out, and the rest stay. A pack voice named as one of v1.0's is
  never listed or spoken (v1.0's comes first).
- **Found** (`packs::all`, once a run): each app named `flow-say-…` in
  flowapp's `installed.json`, at `apps/<pack>/<version>/`, its model in
  `apps/<pack>/kokoro/`; or with `FLOW_SAY_HOME`, each folder in its
  `packs/`, with `kokoro/` inside. The unit tests see none, and take the
  ones they're given.
- **Spoken:** a blend's voices are all v1.0's or all one pack's
  (`Blend::read_among`, `Blend.pack`); the model, voices file and
  vocabulary are the pack's (`fetch::Kokoro`), and the text is read by
  what its first voice `speaks`. `say -v zf_001` with no pack installed is
  a voice it doesn't have, so on the Mac it goes to the Mac's `say`, as
  before.
- **Fetched** by the same code as v1.0's (`first::fetched` given the
  pack's `Kokoro`), its lines naming the release (`kokoro-onnx's release
  on GitHub`); `--setup` fetches v1.0's and then each installed pack's;
  `--ready` is v1.0's alone.

- **One tarball for every system,** since nothing in it is built: each
  system's entry in the catalog names the same file, signed once.
- **Its model is fetched the first time one of its voices speaks,** or
  with `flow-say --setup`, into `apps/<pack>/kokoro/` beside its versions
  (so an upgrade keeps it and `flowapp remove` takes it), checked by its
  size and SHA-256 as v1.0's is. Full precision, as the user chose for
  v1.0.
- **Its ONNX takes `input_ids`, `style` and `speed`,** as v1.1-zh's does
  and as `model.rs` reads already (it takes `input_ids` or `tokens`).
- **Where a model has no ONNX,** only PyTorch's `.pth` files
  (flow-say-de's and flow-say-hi's), it's exported here as hexgrad's
  `kokoro` exports v1.0 (`KModel(disable_complex=True)` through
  `torch.onnx.export`), its inputs named as v1.1-zh's, and checked: given
  the same tokens and style, the ONNX through ONNX Runtime and the `.pth`
  through PyTorch must make the same audio, but for differences far
  below hearing (measured then). That runs torch and kokoro from PyPI in
  a scratch environment, which this Mac's permission check refused
  before; the user chose this way (2026-12-02), and the run asks their
  word when it's built. Its voices, PyTorch's `.pt` files of 510 × 1 ×
  256, become one `.npz`, as `voices.rs` reads, carried in the pack, so
  only the model is fetched.
- **An ONNX made here is hosted on arcanii/Flow-releases,** on a release
  of its own, never marked latest, so a pack's upgrade doesn't move it:
  the `.onnx`, its licence (Apache-2.0) and where it came from (the
  model's page, its commit and its `.pth`), named in `pack.json` by its
  size and SHA-256. Publishing it asks the user's word, as every release
  does.
- **espeak-ng's tied sounds** (flow-say-de's and flow-say-hi's): misaki's
  `EspeakG2P` runs espeak-ng with `--tie=^` (1.52.0 takes it, tried
  2026-12-02) and writes each tied pair as one symbol: `a^ɪ` as I, `a^ʊ`
  W, `ɔ^ɪ` Y, `t^s` ʦ, `t^ʃ` ʧ, `d^ʒ` ʤ, `d^z` ʣ, `e^ɪ` A, `o^ʊ` O, `ə^ʊ`
  Q, `s^s` S; the ties and hyphens left over are taken out, and the
  language switch's flags, as `phonemes.rs`'s `clean` takes them out
  already. It has espeak-ng read parentheses as guillemets and puts them
  back after. Both models were trained on what it writes, where v1.0's
  voices in flow-say get espeak-ng's plain `--ipa`, as kokoro-onnx gives
  them.
- **flow-say finds a pack** where flowapp's `installed.json` says it is,
  as `place.rs` finds its own version. `-v '?'` then lists v1.0's 54
  voices and each pack's. A pack's voice loads its model and vocabulary
  in v1.0's place for that `say`; a blend must be all of one model, and
  one that mixes them is an error.
- **A pack format flow-say doesn't know** (a newer one) is left alone,
  and its voices aren't listed. A pack's install note names the flow-say
  it needs. A flow-say too old to know packs doesn't know the voices: on
  the Mac that hands `-v zf_001` to the Mac's `say`, as any voice it
  doesn't have.
- **Without flow-say,** a pack does nothing. flowapp can't make one app
  need another, so the catalog's summary says to install flow-say too
  (`scripts/pack-release.sh` adds the flow-say it needs). flowapp
  installs, upgrades and removes an app of data alone as it does a
  package of themes, nothing in `bin/` (tried 2026-12-03); Flow's
  `app_catalog` writes one, with no programs and `--platform any`, from
  Flow-Terminal's `854304a` (local, not pushed), so no pack needs a
  program of its own.
- **A line to try each voice,** in its language (below).
- **Checked** as Mandarin's v1.0 path was, since running misaki from PyPI
  was refused by this Mac's permission check (running downloaded
  packages; with the user's word it could be): each step by hand against
  the code each model's page names (misaki's, or Goonj's own), and the
  voices heard by the user.

### flow-say-zh: Kokoro v1.1-zh

**What v1.1-zh is** (hexgrad/Kokoro-82M-v1.1-zh, Apache-2.0, a finetune
of Kokoro-82M): the same 82M parameters, 103 voices
(55 `zf_` and 45 `zm_`, named by number, `zf_001` to `zm_100` with gaps,
and three English: `af_maple` and `af_sol`, American women, and
`bf_vale`, an older British woman), and a vocabulary of its own. Its page
calls it "not a strict upgrade" over v1.0, put out early for feedback on
new voices and tokenization, so v1.0's eight Mandarin voices stay as they
are, beside it.

**Its data** (`packs/flow-say-zh/README.md` says how each is made):
`share/large_pinyin.txt`, pypinyin-dict 0.9.0's large_pinyin phrases
(MIT), 9.1 MB, and `share/jieba_posseg.txt`, Python jieba 0.42.1's model
for parts of speech (MIT), 3.3 MB, each pinned by SHA-256. The download
is about 4 MB.

**Its model,** from kokoro-onnx's release `model-files-v1.1`:

| File | Bytes | SHA-256 |
| --- | --- | --- |
| `kokoro-v1.1-zh.onnx` | 325,506,167 | `859f9ded9f53be16c24857cdab3254a45da53c3afd5ba6ef134c7de3f822e326` (GitHub's digest, and a download's, 2026-12-03) |
| `voices-v1.1-zh.bin` | 53,815,880 | `14cb6186c99e4f6016871405f62046c5df863ae27465cbdc4ee08be7dd703acd` (a download's, 2026-12-03; GitHub gives none) |

The release has fp16 and int8 too. The voices file is 103 arrays of 510 ×
1 × 256, the format `voices.rs` reads already. The ONNX takes
`input_ids`, `style` and `speed` as a float, as `model.rs` reads.

**Its lines to try them:** the Mandarin voices say their number in
Chinese (`zf_001  zh_CN  # 你好！我是一号。`), the English ones their name.

**Its Mandarin: misaki's v1.1 path** (`ZHG2P(version='1.1')`, its
`ZHFrontend` and `ToneSandhi`):

1. **As v1.0's:** numbers by cn2an's `an2cn` passes, and misaki's
   marks (both written already); runs of Latin letters go to espeak-ng
   (`en-us`) as English.
2. **Words with their parts of speech,** jieba's `posseg.lcut`. jieba-rs
   0.11.0 carries Python jieba's model for it (`Jieba::tag`), but its tags
   differed from Python's on about one sentence in five (tried on
   2026-12-03). So `engine/src/mandarin/posseg.rs` is Python's posseg
   written again: its blocks, its DAG's route through jieba-rs's
   dictionary (`has_word`, `tag`), runs of single characters to its
   Viterbi over the model in the pack's `share/jieba_posseg.txt`, ties
   broken as Python's tuples compare. It matches Python's on all 3,152
   lines tried.
3. **Merged for the tone rules,** as `pre_merge_for_modify` merges them:
   不 and 一 with the word after, runs of third tones, 儿, and
   reduplication.
4. **Initials and finals** as pypinyin's strict `INITIALS` and
   `FINALS_TONE3` give them, neutral tones as 5, with `large_pinyin`'s
   phrases loaded over pypinyin's own, and misaki's few over those (开户行,
   地 as de); 嗯 is n2, and i after z, c and s is ii, after zh, ch, sh and
   r iii.
5. **Tone sandhi:** PaddleSpeech's rules, as misaki adapts them
   (Apache-2.0, credited in the notices): neutral tones by word lists and
   parts of speech, 不 and 一, and third tones before third tones, with
   jieba's `cut_for_search` to split a word.
6. **Erhua:** a word's last 儿 merged into the syllable before as `R`,
   but for misaki's lists of words that keep it, and for adjectives,
   abbreviations and names.
7. **Written as v1.1 reads it:** each initial and final as bopomofo, or as
   one of the twenty-one characters misaki uses for finals (言 for ian, 月 for
   ve), the tone as its digit, and `/` between words with nothing between
   them.

**Its English,** in `af_maple`, `af_sol` and `bf_vale` and among Mandarin:
espeak-ng's, as v1.0's English voices have it, with `ɚ` written `əɹ`. It's
the one symbol espeak-ng gives English that v1.1's vocabulary lacks
(tried on 2026-12-02); misaki writes `əɹ` there.

**The vocabulary:** v1.1-zh's `config.json` has 171 symbols to v1.0's
114, every id they share the same. It adds bopomofo, the twenty-one
characters, the tone digits, `/` and `R`, and drops the symbols v1.0's
Mandarin is written in (`ꭧ ɚ ɥ ɻ ɤ` and the tone arrows), so v1.0's
Mandarin can't be spoken by v1.1-zh, nor its bopomofo by v1.0. It's
carried in the program beside v1.0's, under Apache-2.0.

**Checked** against misaki 0.9.4 itself, run from PyPI in a scratch
environment with the user's word (2026-12-03): the same phonemes for
3,168 of 3,172 lines (152 everyday sentences, 20 for numbers, Latin
letters, marks, 儿 and the tone rules, and 3,000 lines drawn from
jieba's dictionary). misaki raised an IndexError on the other four, each
with 噷 or 呣. `engine/src/mandarin/v11.rs`'s tests keep six of the lines. On
the Mac, `zf_001`, `af_maple` and `bf_vale` spoke through flow-say to
WAVs, and the pack's model was fetched from kokoro-onnx's release into a
pack's `kokoro/` by `--setup`. The user heard `zf_001` aloud ("Sounds
good"); the others aren't judged yet.

### flow-say-de: Thorsten-Voice's German

**What it is** (Thorsten-Voice/Kokoro on Hugging Face, Apache-2.0, at
commit `734e593d`): a finetune of Kokoro-82M on the Thorsten-Voice
dataset (CC0), a German man's recordings, by semidark's kikiri-tts recipe
(Apache-2.0). One voice, named here `dm_thorsten`: `d` for German, as
its recipe's `lang_code` has it (Kokoro's own letters have none for it),
`m` for a man. Its `config.json` is v1.0's, the same 114 symbols, so it
needs no vocabulary of its own: only its model and its voice differ.

**Epoch 5, by its own files.** Its page calls `model.pth` and
`voices/thorsten.pt` "the default (epoch 5)", and its author, listening
to both on the same sentences, judged epoch 5 more natural than epoch
10, less clipped. But by the SHA-256s Hugging Face gives (2026-12-02),
those two files are epoch 10's (`model_ep10.pth`,
`voices/thorsten_ep10.pt`). So the pack takes epoch 5 by its own names
and hashes, never by the default ones:

| File | Bytes | SHA-256 |
| --- | --- | --- |
| `model_ep5.pth` | 327,231,582 | `0bbe3f8d6a97b74352aae58f344531eb291bb8b4738bf3c9476e97ec63d68ded` |
| `voices/thorsten_ep5.pt` | 523,445 | `63ead702015953db38cf5640bb19b1d32fed6a5e9e597372388cc17498f0eccd` (`voices/thorsten-epoch5.pt` is the same file) |

**Its ONNX, made here and hosted on arcanii/Flow-releases** (above),
from `model_ep5.pth` at `734e593d`. Its voice is `share/voices-de.bin`,
one array, half a megabyte.

**Its data:** `share/voices-de.bin`, and `share/de_overrides.json`, the
word list below (Apache-2.0).

**Its line to try it:** `dm_thorsten  de_DE  # Hallo, ich bin Thorsten.`

**Its German: semidark's `DEG2P`** (semidark/misaki at `6d252a2e`,
`misaki/de.py` and `misaki/espeak.py`, Apache-2.0, credited in the
notices), since the voice was trained on what it writes:

1. **Normalized,** as `normalize_text_de` does it: German's quotes made
   plain; abbreviations written out (`Dr.`, `z. B.`, `usw.`, `GmbH`, the
   months' and some twenty more); money (`€`, `$`, `£`, `¥`, before or
   after the amount); times (`14:30` as vierzehn Uhr dreißig); dates
   (`3.10.2026`); ordinals; years from 1100 to 2099 read as years;
   numbers grouped with stops and with decimal commas; then the rest of
   the numbers, in words.
2. **The word list** (`data/de_overrides.json`, from kikiri-tts): 90
   words whose phonemes are given, skipping espeak-ng: 30 brands, 48
   English words and 12 German words of foreign origin. A word is looked
   up as `normalize_for_lookup` makes it (casefolded, its accents taken
   off, `+` as plus, `&` as and, `@` as at, letters and digits kept), a
   brand first, then English, then German. What's between the words found
   goes to espeak-ng in pieces of its own.
3. **espeak-ng's German** for the rest: `-v de`, run as for the other
   languages, its tied sounds written as misaki writes them (above).
4. **ʏ written y.** espeak-ng writes German's short ü as ʏ (Brücke),
   which v1.0's vocabulary lacks; the voice's training data had y there,
   and its own `inference.py` makes the same change.

**espeak-ng's German dictionary** (`de_dict`, made from 1.52.0's
`dictsource/de_*`) goes in flow-say's own espeak-ng beside its seven
others (`build-espeak-ng.sh`'s `LANGS`), so the pack carries nothing
under the GPL; espeak-ng's source goes with each flow-say release
already. Without it, espeak-ng says it can't read `de_dict` (tried
2026-12-02).

**Checked besides:** the normalization on German sentences of each kind
above, and the voice heard by the user beside its page's own samples
(`test_audio_epoch5/`).

### flow-say-hi: Goonj, in Hindi, Indian English and Hinglish

**What it is** (BH-Builds/goonj-1-82M on Hugging Face, at commit
`7056ccc1`, put up 2026-08-24; Apache-2.0 by its card, "inherited from
Kokoro-82M"): a finetune of Kokoro-82M v1.0 by the kikiri-tts recipe, as
flow-say-de's is, on synthetic speech in Hindi (Devanagari), Indian
English and romanized Hinglish. Its `config.json` is v1.0's, the same
114 symbols. Fifteen voices, by its own names (chosen with the user; its
page gives no genders, which Kokoro's names would need): `hi_atul`,
`hi_meera`, `hi_ravi` and `hi_shivani`, Hindi; `en_aman`, `en_ananya`,
`en_arjun`, `en_dev`, `en_divya`, `en_kabir`, `en_nisha`, `en_priya`,
`en_sameer` and `en_tara`, Indian English; and `bed_hindi`, its
"language bed", long Hindi prose. None clashes with Kokoro's names.

**Its licence, settled with the user (2026-12-02):** shipped as its
card's Apache-2.0. On record for whoever looks at it again: its training
audio is all synthetic (BH-Builds/indic-audio, which the card names by
an older name, BH-Builds/mac-audio: 5,160 clips, 7.13 hours, where the
card says about 5,000 and 10). Its fifteen reference voices were
designed on ElevenLabs, and the clips made from them with Fish Audio S2
Pro. The dataset's card gives its licence as "other" and says the audio
is subject to those services' terms for what they make, to be reviewed
before commercial use. S2 Pro's published weights carry the Fish Audio
Research License: non-commercial only, a model fine-tuned on a model's
output counted as its derivative work, and output not to be used to
build a foundational generative model. An older version of ElevenLabs'
terms bars using its output to build competing models. Neither card
says whether S2 Pro ran from its weights or as Fish's paid service. The
pack's notices credit Goonj under Apache-2.0 and say where its training
audio came from.

**Its files** (at `7056ccc1`): `kokoro_hindi_final.pth`, 327,224,971
bytes, SHA-256 `beb3b2c31a2339a150bcb7faeb456c2861e0a738906cd816a28c0a448960d154`,
and `voices/*.pt`, fifteen of about 524 KB, each pinned by the SHA-256
Hugging Face gives when it's built. Its ONNX is made here and hosted on
arcanii/Flow-releases (above); its voices are `share/voices-hi.bin`,
fifteen arrays, 7.8 MB.

**Its data:** `share/voices-hi.bin`, and `share/hinglish.txt`, Goonj's
`hinglish_lexicon.py` as a list: 335 romanized Hindi words, written
casually (`mujhe`, `kyunki`, `nahi` and `nahin`), each with its
Devanagari (302 of them), under Apache-2.0 with the model.

**Its lines to try them:** the Hindi ones and `bed_hindi` say their name
in Devanagari (`hi_meera  hi_IN  # नमस्ते, मैं मीरा हूँ।`, `bed_hindi  hi_IN
# नमस्ते, आज का दिन अच्छा है।`), the Indian English ones in English
(`en_priya  en_IN  # Hello, I'm Priya.`).

**Its text-to-phonemes,** as its page and `kokoro_generate.py` give it,
in Rust, a piece at a time where Goonj judges the whole text:

1. **A piece with Devanagari in it is Hindi,** whole, as Goonj's
   `detect_lang` has it: espeak-ng's Hindi (`-v hi`, whose dictionary
   flow-say carries already, for v1.0's `hf_` and `hm_` voices), its tied
   sounds written as misaki writes them (above). espeak-ng 1.52.0's Hindi
   seldom ties: none of a dozen words tried came back tied (2026-12-02).
   A Latin word among Devanagari is read as espeak-ng's Hindi reads it.
2. **A Latin piece is Hinglish** when more than 15% of its words are in
   the list, Goonj's own rule; then each listed word goes to Hindi in its
   Devanagari, and the rest to English. Judged a piece at a time (chosen
   with the user), since the list holds English look-alikes (`the` as थे,
   `main`, `hi`, `par`): a sentence of English with several of them is
   taken for Hinglish, but the English around it isn't.
3. **Otherwise it's English,** espeak-ng's (`en-us`), as flow-say's
   English voices have it (chosen with the user), though Goonj was trained
   on misaki's own US English, from its lexicons; the Indian accent is in
   the voices, not the phonemes, its page says. misaki's English in Rust
   is a later step that v1.0's English voices could share.

`kokoro_generate.py` takes `clean`, `phonemize_hi`, `phonemize_en` and
`phonemize_hing` from a `training/prep_lists.py` that isn't on the page,
so what `clean` does to the phonemes, and how a Hinglish piece's Hindi
and English are joined, are taken from its page's words and checked by
ear.

**Its own limits,** from its page: artifacts and quirks of its synthetic
audio; rare romanized Hindi words, not in the list, sounding English; and
less natural than larger models. It has one sample (`en_priya`) and no
measured scores. Its card says every voice speaks all three; its
dataset's says none was trained on all three (the `hi_` voices on Hindi
and Hinglish, the `en_` ones on English and Hinglish, `bed_hindi` on
Hindi).

**Checked besides:** the routing on Hindi, English and Hinglish
sentences, and the voices heard by the user and, for Hindi and Hinglish,
by someone who speaks them.

**Not yet decided:** each pack's version numbering (its own, from
0.1.0), when they're built against flow-say's next version, and the tags
of the releases holding flow-say-de's and flow-say-hi's models.

## Orca's voice: a speech-dispatcher module (Linux)

Asked on 2026-12-04, after the user tried Flow 0.1.51's windows on Linux
with Orca: Orca read them right, but in espeak-ng's voice, through
speech-dispatcher, and the user found it poor. Could flow-say speak
instead? Flow hands its text to Orca through AccessKit and AT-SPI and
chooses no voice, so the work is all flow-say's, and it gives Kokoro's
voices to every app Orca reads, and to anything else that speaks through
speech-dispatcher. Planned on Linux (Ubuntu with GNOME 50, Orca 50.3,
speech-dispatcher 0.12.1), the plan agreed with the user ("Build it",
2026-12-06), and built there that day: tried through speech-dispatcher with
`spd-say`, then by the user with Orca ("worked perfectly"); out for
Linux in 0.1.5 since 2026-12-06.

**What was found** (2026-12-04, with a speech-dispatcher of its own, its
own socket and config, and a stand-in module that logged both directions;
the user's own was left alone):

- **A module is a program** speech-dispatcher starts as `<program>
  <config file>`, talking a line protocol on its standard input and
  output, its standard error the module's log (speech-dispatcher's manual,
  "Communication Protocol for Output Modules"). It starts every module it
  finds when it starts, used or not, and keeps them running.
- **It finds them by itself:** where `speechd.conf` has no `AddModule`
  line (the system's has none), each `sd_<name>` in
  `/usr/lib/speech-dispatcher-modules/` and in the user's
  `~/.local/libexec/speech-dispatcher-modules/` is a module called
  `<name>`. One that can't start is left out of the list and speech goes
  on through espeak-ng (tried: a module that runs a program that isn't
  there, chosen as the default).
- **The conversation,** as speech-dispatcher had it with its own
  espeak-ng module, a reply on the right:
  ```
  INIT                          299-<a line>  299 OK LOADED SUCCESSFULLY
  AUDIO                         207 OK RECEIVING AUDIO SETTINGS
  audio_output_method=server
  .                             203 OK AUDIO INITIALIZED
  LOGLEVEL, log_level=0, .      207 …, 203 OK LOGLEVEL SET
  LIST VOICES                   200-af_heart<tab>en-us<tab>none, a line each
                                200 OK VOICE LIST SENT
  SET                           203 OK RECEIVING SETTINGS
  pitch=0                       (a line each: pitch_range, rate, volume,
  …                              punctuation_mode, spelling_mode,
                                 cap_let_recogn, voice=male1,
                                 language=en-us, synthesis_voice=NULL)
  .                             203 OK SETTINGS RECEIVED
  SPEAK                         202 OK RECEIVING MESSAGE
  <speak>Hello there.</speak>
  .                             200 OK SPEAKING
                                701 BEGIN, 705 AUDIO…, 700 INDEX MARK…, 702 END
  STOP                          (no reply) 703 STOP
  QUIT                          210 OK QUIT
  ```
  `CHAR` and `KEY` are as `SPEAK`, with one line (`x`, `shift_a`). A
  `SET` with every setting comes before each message. A line of the text
  that is a lone `.` comes as `..`.
- **The server plays the audio.** It offers `server` as the audio
  method, and the module sends its samples back as `705 AUDIO` events:
  `705-bits=16`, `705-num_channels=1`, `705-sample_rate=…`,
  `705-num_samples=…` and `705-big_endian=0`, then `705-AUDIO`, a zero
  byte and the samples, each newline and `0x7D` among them sent as `0x7D`
  and the byte with its bit 5 flipped, then `705 AUDIO`. The server plays
  them through PipeWire's Pulse as they come, tells its client of each
  mark as the sound reaches it, and holds the client's END until the
  sound has played. espeak-ng's module made each message in a millisecond
  or two and sent it all at once, its END straight after.
- **A STOP is answered at once:** espeak-ng's module sent `703 STOP` 10
  ms after the STOP, a few chunks still sent between. The server sends
  nothing new until a message has had its END, STOP or PAUSE.
- **Orca** (its `speechdispatcherfactory.py`) sends SSML with a `<mark
  name="start:end"/>` before every word, the word's place in its text,
  which Say All follows as it reads. It sets the rate (its 0 to 99 as −98
  to 100), pitch and volume, the language from the locale, and a voice by
  name (`synthesis_voice`) where one is chosen in its preferences, but
  never a voice type, so speech-dispatcher's default, `male1`, always
  comes. It reconnects by itself when speech-dispatcher has gone,
  starting it again. The user's Orca has no synthesizer saved, so it
  speaks through speech-dispatcher's default.
- **One `speechd.conf` is read:** the user's
  `~/.config/speech-dispatcher/speechd.conf` where there is one, in
  place of the system's. Tried: a file of two lines, `Include
  "/etc/speech-dispatcher/speechd.conf"` and `LanguageDefaultModule "en"
  "<module>"`, read the system's (with its `clients/*.conf`) and sent
  English to the module, a message with no language too (its default is
  en-US), and German still to espeak-ng.
- **A `flow-say` for each message is too slow** for a screen reader:
  through `sd_generic`, whose `GenericExecuteSynth` runs a command for
  each message, every message would start the program and load the model.
  The user's installed `flow-say` (0.1.2) took 0.76 to 1.19 s from start to
  a WAV for `a`, `Home`, `File, menu`, `Hello there.` and a line as Orca
  says a window, before anything was played, at 440 to 490 MB each. With
  the model loaded, a short piece takes about 0.17 s to make here (as
  measured for 0.1.4's beats).

**The module, as built** (where it differs from the plan, it says so):

1. **A mode of flow-say:** `flow-say --speech-dispatcher-module <config>`
   is the module, the same program, so flowapp installs it as it is. A
   script that `--speech-dispatcher on` writes (below) has
   speech-dispatcher run it, giving it a configuration file it doesn't
   read. On the Mac and Windows it's an error: speech-dispatcher is
   Linux's.
2. **Loaded once.** speech-dispatcher starts every module it finds whether
   it's used, so `INIT` only checks that Kokoro's files are there, by their
   sizes (their SHA-256s were checked when they were fetched), and the
   module is 3 MB until something is said through it. The model then loads,
   about half a second, once, and stays while speech-dispatcher runs: 489
   MB here, on eight threads, against `say`'s 1.1 to 1.3 GB on all of
   them. Where the user's `speechd.conf` makes flow-say a default (what
   `on` writes), the model is loaded as the module starts instead, and a
   word made, so the first message isn't half a second late
   (`Maker::warm`). Where the files aren't there, `INIT` fails, saying to
   run `flow-say --setup`, and speech-dispatcher leaves the module out.
3. **Spoken as `say` speaks,** without what's only `say`'s: each message
   read from its SSML, cut into pieces, its names said as the people list
   says them, given phonemes and put in runs, each run sent to the server
   as soon as it's made, `701 BEGIN` before the first and `702 END` after
   the last. Nothing between `[[ ]]` is a command: a screen reader reads
   what's on the screen, and a `[[slnc 60000]]` on a page mustn't silence
   it for a minute. Three things differ from `say`, for a screen reader's
   pace, each found by measuring (below):
   - **The first clause alone:** where a first sentence has clauses, its
     first clause is the first run (`tokens::clause_first`), so Orca's
     `Orca screen reader, Flow terminal window.` starts in 0.22 s, not
     0.36. The plan had the first sentence alone, as `say` has.
   - **No quiet after a run:** each run's audio ends 40 ms after what's
     heard of it (`model::heard`, faded over its last 10 ms), not after the
     quarter of a second of quiet Kokoro leaves, so the pauses are the
     module's own: 0.1 s after a clause, 0.25 s after a sentence, none
     after the last run. Cut at its first clause, `File, menu` had come
     out 0.57 s longer than whole.
   - **What's made is kept:** a run of at most 80 ids keeps its audio, by
     its voice, speed and ids, the least lately used let go past two
     minutes of audio (11.5 MB). A screen reader says the same letters,
     keys and words again and again, and the model takes 0.11 s and more
     for even one word; kept, a message's first audio is sent 4 to 16 ms
     after it comes, espeak-ng's run for its phonemes most of that.
4. **Stopped at once:** a STOP is answered `703 STOP` as soon as it's
   read, and nothing more of that message is written: the speaking thread
   writes each event under the lock that writes the replies, and only
   while its message is still the one being spoken. The model's run in
   flight is ended through ONNX Runtime's run options (`terminate`,
   `model::Stopper`), and let go again as the next message begins, so the
   next waits for no more than its own making. A PAUSE is the same,
   answered `704 PAUSE`; the server begins again from the last `__spd_`
   mark it played (it puts one after each sentence). A STOP before any
   audio is sent is answered `701 BEGIN`, then `703 STOP`.
5. **Marks** go between the audio before and after their places in the
   text. The model gives no timings (its one output is `audio`), so a
   mark's place is taken to be as far through the runs' phonemes as it is
   through the words' letters, near enough for Say All to follow a
   sentence. Audio is sent a fifth of a second at a time, so a mark can
   fall between and the lock is held a moment at a time.
6. **The settings:**
   - **`rate`,** −100 to 100, is Kokoro's speed 2^(rate/100): 0.5 to 2,
     the same as `-r` 88 to 350 and Kokoro's whole range, and 1 at 0, as
     `say` speaks by default.
   - **`volume`** scales the samples: −100 silent, 0 as made, 100 twice
     as loud, never past full scale.
   - **`pitch` and `pitch_range`** do nothing: Kokoro has no pitch. Orca
     gives capitals and links voices of their own by pitch, which then
     sound the same.
   - **`voice`** (`male1`, `female2` and the rest) is not followed, since
     speech-dispatcher sends `male1` whatever the user chose.
   - **The voice** (`module::chosen`): `synthesis_voice` where it's one of
     the voices here (in any case); else the person now's own voice where
     it speaks the `language` asked or none is asked; else that language's
     best graded: `af_heart` (English), `bf_emma` (British English, for
     `en-gb`), `ef_dora`, `ff_siwis`, `hf_alpha`, `if_sara`, `pf_dora` (for
     any `pt`), `jf_alpha` and `zf_xiaobei` (`zh` or `cmn`); for a language
     Kokoro doesn't speak, the person now's or `af_heart`, as a module
     speaks a language it hasn't in its default voice. `people.json` is
     read for each message, so a person chosen since is heard.
   - **`punctuation_mode` and `cap_let_recogn`** are left to the server,
     which reads punctuation into words itself (the system's
     `SymbolsPreproc "char"`). **`spelling_mode=on`** spells the message,
     a character at a time.
7. **`CHAR` and `KEY`:** a character is said by its name, as espeak-ng
   says a lone one, not as a word (`a` as the letter, not the article); a
   key by its names, `_` between them read as a comma and `-` as a space
   (`shift, kp enter`). **`SOUND_ICON`** sends `706 ICON` back, for the
   server to play its own sound for it.
8. **SSML,** read by a small reader of flow-say's own (`ssml.rs`):
   `<mark/>`, `<break time="…"/>` (or `strength`) as a silence of up to ten
   seconds, `<s>` and `<p>` ending a sentence, `<say-as
   interpret-as="characters">` spelled, `<sub alias="…">` said as its
   alias, comments left out, and the five named entities and numeric ones;
   any other tag left out and its words kept, and a `<` that begins no tag
   kept as a word. A message with no `<speak>` is read as plain text.
9. **`LIST VOICES`:** Kokoro's 54 and each installed pack's, a line each
   (`200-af_heart<tab>en-US<tab>none`), each language as `-v '?'`'s locale
   with a hyphen (`en-US`, `en-GB`, `es-ES`, `fr-FR`, `hi-IN`, `it-IT`,
   `ja-JP`, `pt-BR`, `zh-CN`), as espeak-ng's module writes its own. Only
   voices whose files are here are listed: Japanese's with UniDic, a
   pack's with its model. The module fetches nothing, since a screen
   reader mustn't go quiet for a download; `flow-say -v jf_alpha hello`
   fetches what a voice needs, and speech-dispatcher lists it once it
   starts again.
10. **Apart from `say`:** the module doesn't take `speaking.lock`, or a
    screen reader would wait, silent, on a long `say`. The two may speak
    at once, as two apps' sounds may, each with its model in memory.
11. **Threads:** eight at most, sleeping between operations, since a
    module runs all session beside other work. Measured here (32 threads,
    2026-12-06), a word's first audio took 121 to 148 ms on ONNX Runtime's
    own threads (32, spinning), on 16 or 8 spinning, and on 8 sleeping;
    147 on 4 and 217 on 2. Past eight threads the model is no quicker for
    a short run.

**Setting it up: `flow-say --speech-dispatcher on`,** run by the user in
a terminal (without one it says so and stops). flowapp doesn't do it: an
install's only hook is `--hello`, a removal has none, and which voice a
screen reader speaks in is the user's to change. It asks before each
step, and a no changes nothing more:

1. Where Kokoro's files aren't here, whether to fetch them (354 MB), as
   `--hello` asks.
2. Whether to write `~/.local/libexec/speech-dispatcher-modules/sd_flow-say`,
   a shell script: a comment saying `flow-say --speech-dispatcher off`
   removes it, and `exec '<path>' --speech-dispatcher-module "$@"`, the
   path flowapp's `apps/bin/flow-say` where this is flowapp's install,
   which stays where it is through upgrades (a version's folder doesn't),
   else the program as it was run, with `FLOW_SAY_HOME` exported where it's
   set. speech-dispatcher finds it as `~/.local/share/../libexec/…`, so
   `on` makes sure `~/.local/share` is there too. speech-dispatcher then
   offers `flow-say` beside espeak-ng: in Orca's Preferences (Speech,
   "Speech synthesizer"), to `spd-say -o flow-say`, and to any app that
   lets its user choose. A script of that name that isn't flow-say's stops
   `on` before it writes anything.
3. "Speak English, Spanish, French, Hindi, Italian, Portuguese, Japanese
   and Mandarin through flow-say in every app that speaks through
   speech-dispatcher? Other languages stay as they are. [Y/n]": yes writes
   `~/.config/speech-dispatcher/speechd.conf`, the comment, an `Include`
   of the system's, and a `LanguageDefaultModule "<language>" "flow-say"`
   for each language flow-say speaks here: `en`, `es`, `fr`, `hi`, `it`,
   `pt`, `ja` where UniDic is here, and `zh`. speech-dispatcher matches a
   language by its first part where the whole isn't named (tried:
   `pt-BR`, `zh-CN` and `en-US` came to flow-say, `de` went to espeak-ng),
   so the plan's `pt-br` is `pt`. Where the user has a `speechd.conf` of
   their own already, it's left as it is, and the lines to add are
   printed; where there's no system one to include, nothing is written.
   No takes out one `on` wrote before. Nothing in `/etc` is touched.
4. "Restart speech-dispatcher now, so it finds flow-say? Orca starts it
   again by itself. [Y/n]", where it's running: it finds new modules only
   when it starts (a SIGHUP reloads its settings, not its modules). On
   Ubuntu it's a systemd user service started by its socket, so yes is
   `systemctl --user restart speech-dispatcher.service`; one started
   otherwise is ended (`SIGTERM`, found by its pid file and its name), and
   the next to speak starts it again.

`flow-say --speech-dispatcher off` takes away what `on` wrote, each file
only where it's still as `on` wrote it, else saying which lines to take
out, then asks to restart speech-dispatcher. `flow-say
--speech-dispatcher` alone says what's set up, and where, and exits 1
where nothing is. Removed without `off`, flow-say leaves the script running
a program that isn't there: speech-dispatcher leaves the module out and
speaks through espeak-ng, as tried above.

**Where it lives:** `src/speechd/`: `protocol.rs` (commands read,
replies and events written, the audio escaped), `ssml.rs`, `module.rs`
(the reading and speaking threads, the settings, the voice chosen, the
`Maker` the sound comes from), `kokoro.rs` (Kokoro as the module speaks
it: loaded once, its runs' audio kept), and `setup.rs` (`on`, `off` and
what's set up). `model.rs` gains a `Runtime` (ONNX Runtime, once a
process, so a pack's model can be opened after v1.0's) and the `Stopper`;
`speech.rs` lends its phonemes (`Phonemizer`, `runs_of`).
`scripts/time-module.py` times the module as speech-dispatcher drives it.

**Tested** without the model or sound, the conversation through pipes
with a stand-in that makes fixed samples, driven as speech-dispatcher
drives it: `INIT`, `AUDIO` (anything but `server` refused), `LOGLEVEL`,
`LIST VOICES`, `SET`; a `SPEAK`'s replies, then `BEGIN`, the audio a fifth
of a second at a time, the marks in their order between it, and `END`; a
STOP mid-message answered `703 STOP` with nothing after it and the next
message spoken whole, a STOP with nothing spoken answered with nothing, a
PAUSE before any audio answered `701 BEGIN` and `704 PAUSE`; a second
message while one is spoken refused; `CHAR`, `KEY` and `SOUND_ICON`;
spelling; an empty message begun and ended; `QUIT`, `DEBUG` and an
unknown command; a failed `INIT`; dots in the text; the audio's escaping,
read back; SSML; the rate, volume, language and voice chosen; the first
clause alone; the quiet after a run; the audio kept; and `on`, `off` and
what's set up in a scratch home, the user's own `speechd.conf` and a
script not flow-say's left alone. With the real model (`FLOW_SAY_MODEL`):
a message's runs and audio in the voice asked, and a run ended from
another thread mid-way, the next made after it. 245 tests, clippy clean.

**Tried** (2026-12-06), with a speech-dispatcher of its own reading a
scratch home (`XDG_CONFIG_HOME`, `XDG_DATA_HOME`, its own socket), the
user's own untouched: `--speech-dispatcher on` in a pty wrote the script
and the settings; that speech-dispatcher listed `flow-say` beside
espeak-ng by itself, and its 54 voices; `spd-say` spoke through it (its
manual's tries: `-L`, `-l en-US`, `-l fr-FR`, `-y bf_emma`, `-y
bleaaaarg`, which spoke in `af_heart`, and `-l pt-BR`, `-l ja`, `-l
zh-CN`), every message ending `702 END`, and `-l de` went to espeak-ng; a
stand-in logging both ways showed what it was sent (`language=fr-fr`,
`synthesis_voice=bf_emma`). speech-dispatcher's own source (`output.c`)
undoes the audio's escape as the module makes it. `off` took both files
away. Then the user ran `on` themselves on their own computer, this
checkout's build as the module, said yes to every step, and turned Orca on
(Super+Alt+S): it spoke in flow-say's voice, through speech-dispatcher's
default, and the user's word was "ran it, worked perfectly". Their
module, loaded at the start as their default, was 650 MB.

**Measured** (2026-12-06, release build, the AMD Ryzen AI Max+ 395, 32
threads):

- **To its first audio sent** (`scripts/time-module.py`, the module driven
  directly): the first message, loading the model, 0.59 to 0.67 s; then
  for text not said before, a letter (`CHAR a`) or a word 150 to 165 ms,
  `File, menu` 155 ms, `Hello there.` 164 to 177 ms, Orca's 2.6-second
  line 221 to 226 ms, a two-sentence paragraph 237 to 240 ms; said before,
  4 to 16 ms. A STOP answered at once (under a millisecond), and the next
  message's first audio 131 to 143 ms after it.
- **To its first sound** (the default output, HDMI here, recorded from its
  monitor with `pw-record`, timed from `spd-say`'s start, each beside
  espeak-ng's module through the same speech-dispatcher): text not said
  before, 245 to 275 ms (espeak-ng 14 to 77 ms); said before, 77 to 111 ms.
  The first message in Japanese took 214 ms to its first audio and in
  Mandarin 311 ms, their dictionaries loading.
- **Memory and CPU:** 3 MB until something is said, 489 MB with Kokoro
  loaded; 0.03 s of CPU in ten quiet seconds.
- **Per message, without the module:** `flow-say` run for each message, as
  `sd_generic` would run it, took 0.76 to 1.19 s to a WAV (above).

**Not in it:** pitch; rates past 350 words a minute, which practised
screen reader users go beyond (it would take stretching the audio);
fetching from the module; and the other systems' screen readers,
VoiceOver on the Mac (a voice is an Audio Unit extension in an app) and
Narrator on Windows (a SAPI voice).

**Reading without Orca,** not planned: asked on 2026-12-06 whether they
meant flow-say as Orca's voice, Flow read aloud by flow-say with Orca
off, or the whole desktop read by flow-say, the user had no preference,
so Orca keeps reading and flow-say is its voice. Orca already reads
Flow's windows right, and reading the desktop through AT-SPI would be
much of Orca made again. Flow read without Orca would be mostly Flow's
work (Flow-Terminal, from its AccessKit tree, `core/src/access.rs`):
deciding what to say as the focus, selection and text change, and
interrupting itself as Orca does. Flow-Say's part would be what the module
already has: Kokoro loaded once, a message spoken as soon as it comes,
and the one before stopped at once. Flow would reach it through
speech-dispatcher like any client (`spd-say -o flow-say`, or the SSIP
socket), so nothing more would need building here.

## Its files

**The download** (`apps/flow-say/<version>/`, as flowapp unpacks it):

```
bin/say, bin/flow-say                the program, twice
lib/libonnxruntime.dylib             (.so.1 on Linux, onnxruntime.dll on Windows)
lib/msvcp140.dll, msvcp140_1.dll,    on Windows, the Visual C++ runtime the library needs
    vcruntime140.dll, vcruntime140_1.dll
libexec/espeak-ng                    (.exe on Windows), not on the PATH
share/espeak-ng-data/                its data: phontab, phonindex, phondata,
                                     intonations, lang/, and the seven languages' dicts
share/man/man1/flow-say.1, say.1     the page, and say.1 as `.so man1/flow-say.1`
skills/say/SKILL.md                  the skill, off until turned on
LICENSE-MIT, LICENSE-APACHE, THIRD-PARTY-NOTICES.txt
```

- On Windows, the Visual C++ runtime is in `lib/` beside the library,
  not beside the programs: flowapp copies only the programs into
  `apps/bin/`, and Windows' `FLOW_FIRST` folders hold hard links to them,
  so the folder a `say` runs from has no DLLs, and one with them would be
  on every tab's PATH. They're Microsoft's files from Visual Studio's
  redistributable folder, pinned by SHA-256 (14.52.37029, chosen with the
  user on 2026-11-17 over sending people to Microsoft's installer, which
  needs an administrator); Windows Update doesn't update these copies,
  only an installed redistributable.
- espeak-ng is in `libexec/`, not `bin/` and not among the catalog's
  `programs`, so it isn't put on the tabs' PATH and never takes the place
  of a system's espeak-ng.
- On the Mac, `MANPATH` has the system's pages first, so `man say` is the
  Mac's own and `man flow-say` is this one. Where there's no `say` of the
  system's, `man say` finds this one too.

**Fetched on first use** (`apps/flow-say/kokoro/`), from kokoro-onnx's
release `model-files-v1.0`:

| File | Bytes | SHA-256 |
| --- | --- | --- |
| `kokoro-v1.0.onnx` | 325,532,387 | `7d5df8ecf7d4b1878015a32686053fd0eebe2bc377234608764cc0ef3636a6c5` |
| `voices-v1.0.bin` | 28,214,398 | `bca610b8308e8d99f32e6fe4197e7ec01679264efed0cac9140fe9c29f1fbf7d` |

- Both come from
  `https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0/<file>`.
  The addresses, sizes and SHA-256s are constants in the program.
  GitHub's API gives no digest for these files. Both SHA-256s were taken
  from downloads on 2026-11-16. The voices file's asset was uploaded again
  on 2025-02-09, after the release, which is why they're pinned and not
  trusted. GitHub redirects each to `release-assets.githubusercontent.com`.
- Each file is fetched into `<file>.part`, its size and SHA-256 checked,
  then renamed into place. A file that doesn't match is deleted and
  reported, and nothing is spoken. A `.part` that's still there is fetched
  again from its end, where GitHub's servers allow ranges. Redirects are
  followed only to `github.com` and `*.githubusercontent.com`.
- They sit beside the versions, not in one, so an upgrade keeps them
  (Flow's `apps::install_bytes` deletes only the version before), and `flowapp
  remove flow-say` takes them with the rest of `apps/flow-say/`.
- Kokoro's weights and voices are Apache-2.0 (hexgrad/Kokoro-82M).
  kokoro-onnx (MIT) exported them to ONNX and packed the voices into one
  file. Neither file is carried, so the download's notices only name
  them. Kokoro's vocabulary is carried, under its Apache-2.0 notice.

**Fetched for Japanese** (`apps/flow-say/lindera-unidic-6.2.0/`), the
first time a Japanese voice speaks: UniDic, as lindera builds it (see
Japanese). It's fetched as Kokoro's files are, into the app's folder as
`lindera-unidic-6.2.0.zip.part`, checked, unpacked into
`lindera-unidic-6.2.0.part/`, each file's CRC-32 checked, renamed into
place, and the zip deleted, so a folder in place has been checked. It
sits beside the versions too. UniDic is BSD-3-Clause and isn't carried,
so the notices name it with lindera's crates.

**`apps/flow-say/people.json`** and the lock (`speaking.lock`) are beside
them.

**Finding them:** flowapp copies programs into `apps/bin/`, and Windows'
`FLOW_FIRST` folders hold hard links, so `say` can't count on its own
path. It looks:
1. beside itself (`../lib`, `../libexec` and `../share` from its
   canonical path), which is the case when it's run from its version's
   folder through a Unix `FLOW_FIRST` link, or from a build's folder;
2. in flowapp's folder, found as Flow's `apps::dir` finds it
   (`dirs::config_dir()/flow-terminal/apps`, on Windows in `APPDATA`
   where it's set, as Flow's `config::config_dir` has it, so a test copy
   of Flow with a scratch `APPDATA` and the `say` installed in it agree),
   at the version `installed.json` gives `flow-say`. This works from any
   terminal, in Flow or not.

`FLOW_SAY_HOME` names another folder for both, for the tests and a build
being tried.

## espeak-ng and the GPL

espeak-ng is GPL-3.0. The program never links it, and never builds it
into its own code. It runs `libexec/espeak-ng` as a separate program,
talking to it only through arguments and pipes, as Flow does with
BusyBox (Flow's `windows/third_party/busybox/README.md`, GPLv2). So Flow-Say's
own code stays MIT or Apache-2.0. What the GPL asks for:

- **Built from a pinned release:** espeak-ng 1.52.0 (2024-12-12, still
  the newest on 2026-11-16). Its release carries no source tarball, so
  the source is GitHub's tarball of its tag (SHA-256 `bb433810…7130a23`,
  in `third_party/espeak-ng/README.md`), fetched by the build
  into `target/`, not kept in the repository. It's built without audio,
  MBROLA, sonic, Klatt or speechPlayer, since only its phonemes are used,
  and with the seven languages' dictionaries only (1.8 MB of data). On
  the Mac and Linux (zig's cc, against glibc 2.31) it's built with its
  own autotools, since its CMake fetches sonic from git even when it isn't
  used: on the Mac, 17 seconds, a 412 KB program linking only libSystem
  and libc++; on Linux, 7 seconds, a program of about 410 KB asking only
  for libc and libm, whether gcc or zig's cc built it (its forced C++
  linking brings in no libstdc++ there), its data byte for byte the
  Mac's. On Windows it's CMake and MSVC, given `SONIC_LIB` and
  `SONIC_INC` so that it fetches nothing (its `cmake/deps.cmake` fetches
  sonic only where they aren't found), with the C runtime linked
  statically: a 666 KB `espeak-ng.exe` linking only `KERNEL32` and
  `ADVAPI32`, and data byte for byte the Mac's (2026-11-17). Two things
  only Windows meets, handled by the script and not by changing
  espeak-ng's source: the tarball's one symbolic link
  (`src/include/espeak/speak_lib.h`), which Windows won't make without an
  administrator, is made a copy; and MSVC 14.5 refuses the
  `__has_include_next` its compat headers ask, so a header of the
  script's own defining it as 0 is forced into each file, and each takes
  its Windows branch, as upstream's CI on Visual Studio 2022 did.
- **Its source offered from the same place as the download:** each
  release `flow-say-v<version>` in Flow-releases carries
  `espeak-ng-<v>-source.tar.gz` beside the tarballs: upstream's tarball,
  plus Flow-Say's scripts that build it (`scripts/build-espeak-ng.sh`,
  `.ps1`) and any patch. GPL-3.0's Corresponding Source includes the
  scripts that control compiling, so they go with it, not just upstream's
  code. The release scripts print the command that uploads it, as Flow's
  `release.ps1` does for BusyBox. **Always upload it.**
- **Its license in the download:** GPL-3.0's text in
  `THIRD-PARTY-NOTICES.txt`, with a line saying where its source is.
- `third_party/espeak-ng/README.md` in Flow-Say keeps the version, the
  SHA-256, where it came from, and how to update it, as BusyBox's README
  does.

## The skill

`skills/say/SKILL.md` in the download. Flow lists it as `flow-say:say` in
Settings' Skills, off until the user turns it on (`ai.skills_on`), as
every package's skill is (Flow's `docs/design/skills-from-packages.md`). With it
on, the assistant:

- **Speaks only when asked:** when the user asks for something to be
  read aloud (`flow-say -f` for a file), or when a long task the user set
  going (one of minutes, or one they stepped away from) is done or has
  stopped. Then it says one short sentence, naming the person now. It
  doesn't speak its replies or its steps, and doesn't speak otherwise.
- **Uses `flow-say`,** never `say`, which on the Mac may be the system's.
- **Before its first speech:** `flow-say --ready`. If the files aren't
  there, it tells the user it will fetch 354 MB, and goes ahead only on
  their yes. Then `flow-say --who`. If nobody is set, it asks the user in
  its panel how they'd like to be addressed (and how the name is said,
  where it's unusual), then runs `flow-say --person "<name>" --said
  "<sound>"`. If the user says someone else is at the computer now, or
  asks to be called something else, it runs `flow-say --person`.
- **Blends only when asked:** `flow-say -v af_heart:70+af_nicole:30`,
  kept as the person's own with `flow-say --person "<name>" -v …`.
- **Says it plainly:** short lines in plain words, no code, paths or
  addresses read out, and never a secret.

In guide mode each `flow-say` asks first, as any command of the
assistant's does. Nothing changes that.

## In Flow

- **The catalog:** `flow-say`, programs `say` and `flow-say`, written by
  `app_catalog` as any app's entry is. Its summary: "Flow-Say: say in
  Kokoro's voices, with the Mac's flags, and a skill for the assistant;
  the voice (354 MB) is fetched the first time it speaks." It works in
  any Flow with flowapp, so it needs no `--flow`. The skill needs 0.1.42,
  and an older Flow just doesn't read it.
- **A note after an install** (new, small): an app's optional `note` in
  the catalog (`App::note`, which an older flowapp reads past). flowapp
  prints it after installing the app, and Settings' Apps adds it to the
  toast. For flow-say: "It fetches its voice (354 MB) the first time it
  speaks, and asks how to address you. `flow-say --setup` does both now."
  It goes in a Flow after 0.1.43. Until then the summary says the same.
- **`flowapp first say`** on the Mac works as it is. No shell has a `say`
  builtin, so Flow's `first::ahead` finds nothing ahead of it, and
  `apps::system_command` finds `/usr/bin/say` for flowapp's words.

## Flow-Say, the repository

Laid out as Flow-Phonebook is:
- `src/bin/say.rs` and `src/bin/flow-say.rs`, each one call into
  `flow_say::main`.
- `src/`: `args` (the Mac's flags and its own), `text` (sentences and
  names), `phonemes` (espeak-ng as a program), `tokens` (Kokoro's
  vocabulary), `model` (ONNX Runtime), `voices` (the `.npz`), `fetch`,
  `speech` (a `say` from its text to its samples), `people`, `wav`,
  `play`, `place` (finding its folders), `first` (the first time),
  `handoff` (the Mac's `/usr/bin/say`), and `japanese/` and `mandarin/`
  (their phonemes, Flow-Say's own).
- `skills/say/SKILL.md`, `man/flow-say.1` (roff, mandoc's lint clean),
  `third_party/` (espeak-ng's, ONNX Runtime's, Kokoro's vocabulary's,
  misaki's word list's, pypinyin's dictionaries' and jieba's license's
  versions, hashes and how to update them; `config.json`, `ja_words.txt`
  and pypinyin's two dictionaries carried), and in
  `scripts/` `build-espeak-ng.sh`, `onnxruntime.sh` (Microsoft's release,
  checked) and the release scripts.
- `flow-sdk` at the same tag as Flow and Flow-Utils (`v0.1.3`) with its
  `audio` feature; `ort` (MIT or Apache-2.0); ureq, sha2, serde and
  serde_json; lindera and icu_normalizer for Japanese, and jieba-rs for
  Mandarin.
- Its CLAUDE.md, README.md (the manual) and HANDOVER.md (notes between
  sessions, kept out of the repository), as Flow's other apps keep them, and this DESIGN.md. The code is written from scratch, MIT or Apache-2.0 at
  the user's choice. kokoro-onnx (MIT) may be read for how the model is
  fed, and espeak-ng's code is never copied into it.

## Releasing

As Flow-Utils' and Flow-Phonebook's downloads are made (Flow's CLAUDE.md,
"Apps (flowapp)"), one tarball per system and chip, made on that system:
- `scripts/app-release.sh` (Mac, `macos-aarch64`): builds `say`, builds
  espeak-ng from its pinned source, and takes ONNX Runtime's library from
  Microsoft's own release (`onnxruntime-osx-arm64-<v>.tgz`, at the version
  the `ort` in the lock is made for, pinned by SHA-256). It writes the
  page and the notices (Flow's `third_party_notices --manifest-path`, plus
  ONNX Runtime's license and its ThirdPartyNotices, espeak-ng's GPL-3.0,
  and Kokoro's Apache-2.0). It signs the programs, espeak-ng and the
  dylib with the Developer ID (the dylib signed again with it, since the
  hardened runtime loads only libraries of the program's team), and with
  `--notarize` has Apple notarize them. It packs the tarball owned by 0
  with no names, then unpacks it to try it: `--flow-say-version`, `-v
  '?'`, espeak-ng's phonemes for a sentence, a sentence spoken to a WAV
  (the library loading and the model running, with Kokoro's files from
  `target/home`, fetched there first where they aren't), and no build
  folder named in any file. It also makes espeak-ng's source,
  `espeak-ng-<v>-source.tar.gz`: upstream's tarball, `build-espeak-ng.sh`
  and `.ps1`, and `third_party/espeak-ng/README.md`, the same from each
  system. Then it signs the tarball with Sparkle's
  `sign_update --account Flow` and writes the entry with `app_catalog`.
  `--unsigned` stops once the tarball is made and tried.
- `scripts/app-release-linux.sh` (`linux-x86_64`, glibc 2.31 with
  cargo-zigbuild, GNU tar, the glibc check over the program, espeak-ng
  and `libonnxruntime.so.1`): signed from the Mac (`--signature`), as
  Flow-Utils' Linux download is.
- `scripts/app-release.ps1` (`windows-x86_64`, MSVC, System32's
  `tar.exe`, signed with Flow's `update_key`), with
  `scripts/build-espeak-ng.ps1` (espeak-ng's CMake, its data compiled as
  the autotools compile it, so the phonemes are the same everywhere).
  Windows' was first run with `-Unsigned` on 2026-11-17: a 10.3 MB
  tarball, made and tried. Its `onnxruntime.dll` needs the Visual C++
  runtime (`msvcp140`, `msvcp140_1`, `vcruntime140`, `vcruntime140_1`),
  which it takes from Visual Studio's redistributable folder, checked by
  SHA-256, into `lib\`, with a section of the notices; it builds the
  programs with `+crt-static` too (as `.cargo/config.toml` does), and the
  unpacked download is checked to carry the four and to have programs
  importing none of them. Linux's first step ran on 2026-11-17 as written
  (a 15 MB tarball, made and tried, the programs needing glibc 2.30,
  espeak-ng 2.29 and ONNX Runtime 2.28 with libstdc++, the one part that
  asks for it).
- **A patch release** (from 0.1.5.1, 2026-12-21, as Flow has them): a
  fix that goes out between versions, on one system or more, adds a
  fourth number to the version people see, `patch` under
  `[workspace.metadata.flow-say]` in the root Cargo.toml, since Cargo's
  own version holds three numbers alone. `engine/build.rs` stamps it into
  `flow_say_engine::VERSION`, which `--flow-say-version`, the
  speech-dispatcher module and the fetch's user agent say, and every
  release script names the download and its release by it
  (`flow-say-0.1.5.1-linux-x86_64.tar.gz` on `flow-say-v0.1.5.1`). It goes
  back to 0 when `version` goes up.
- Each release, `flow-say-v<version>` in arcanii/Flow-releases
  (`--latest=false`), carries the tarballs and espeak-ng's source. Never
  sign, publish or push without the user's word: publishing the catalog
  offers the app to every Flow.

## Tests

- Unit, without the model:
  - the flags: each of the Mac's, `-v '?'`, the Mac's that hand off, and
    the program's own;
  - blends: equal parts, the shares given, shares that sum to one, a
    voice it doesn't have refused, and the first voice's language;
  - cutting sentences and clauses, and putting names as they're said,
    each respelling only in a language that reads its letters;
  - espeak-ng's output put back together with its marks, from a stand-in
    program that prints fixed IPA (a shell script, so on the Mac and
    Linux; on Windows the real espeak-ng's tests behind `FLOW_SAY_MODEL`
    run it);
  - tokens against Kokoro's vocabulary, and runs of at most 510 cut where
    they should be;
  - the `.npz` reader, on a small made-up one;
  - `people.json`: adding, switching, forgetting, a bad file;
  - the WAV header and samples;
  - fetching from a local server: a good file, a wrong size, a wrong
    SHA-256, a `.part` picked up again, a redirect to another host
    refused;
  - finding its folders, with an `apps/` laid out as flowapp's.
- The first time in a pty, a local server standing in for GitHub: the
  question, a name, a respelling, Enter. It plays sound, so it's
  `scripts/try-first-time.py`, tried by hand on each Unix,
  and the dialogue and the fetching are unit tests without it.
- The hand-off on the Mac, to a stand-in at `/usr/bin/say`'s place: the
  same arguments.
- With the real model, by hand and behind `FLOW_SAY_MODEL` (a folder
  laid out as the download and its files are), on each system: a
  sentence in each of the seven languages, a long file, `-o`,
  Ctrl+C, two at once, and the skill in a live Flow.
- Japanese, without the dictionary: numbers, the kana's sounds and their
  rules, grouping, spaces and marks, each on words given as lindera
  would give them; cutting at Japanese marks; the zip unpacked, a file
  whose CRC-32 is wrong refused. With the dictionary, behind
  `FLOW_SAY_UNIDIC` (the unpacked folder): sentences read as misaki reads
  them, checked by hand against its rules, and a sentence spoken with
  the real model.
- Mandarin: numbers by each of cn2an's passes and the three things that
  differ, the pinyin-to-sounds tables (each tone, y and w, iu, ui and un,
  ü after j, q and x, i after the tongue's initials, syllables said
  alone, every sound in Kokoro's vocabulary), pypinyin's cutting and
  readings on a small dictionary and on its own, words through jieba,
  marks, and closing brackets kept with the stop before them. Behind
  `FLOW_SAY_MODEL`: the English among Mandarin said by the real espeak-ng.
- Pauses and beats, without the model: the commands read from the
  words, each part's steps, the pause after a run (none before a
  silence), a piece fitted to its beat by a stand-in that speaks faster
  as it's asked, the quiet after it faded, when pieces held may start,
  and a silence played as long as it's asked. With the real model, by
  hand: the counts' WAVs timed and each number's start found.

## Not in the first version

- The Mac's `-i` (words lit as they're spoken, from Kokoro's timings),
  `--progress`, `-a` (an output device), and AIFF and its data formats.
  On the Mac those go to the system's `say`.
- A `say` that stays loaded between calls, if loading the model each time
  proves too slow.
- Half or 8-bit precision, and the GPU (CoreML, DirectML).
- Speaking on this computer for a command run over ssh, and the
  assistant's replies spoken as it writes them.
