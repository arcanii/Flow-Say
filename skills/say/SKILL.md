---
name: say
description: Speaking aloud with flow-say, in Kokoro's voices: only when the user asks for something to be read aloud, or to say that a long task they set going is done. It addresses the person at the computer by name, and asks how to address them the first time.
---

# Speaking aloud with flow-say

flow-say speaks text through this computer's speakers in Kokoro's voices. It's the Flow app `flow-say`, whose program goes by two names: `say` and `flow-say`. **Always run `flow-say`**, never `say`: on the Mac, `say` is the system's own unless the user put this one ahead. Run it with `run_command`. Speaking is low risk. `--person` and `--forget` change only flow-say's own list of people.

## When to speak

Speak only:
- **When the user asks for something to be read aloud:** the words they give, a reply of yours, or a file (`flow-say -f <file>`).
- **When a long task they set going ends:** one that ran for minutes, or one they stepped away from. Say one short sentence that names the person now and says it's done, or what stopped it. For example: `flow-say "Mika, the build is done, and every test passed."`

Never otherwise: don't speak your replies, your steps or your questions, and don't speak to get attention.

## Before the first speech

1. `flow-say --ready`. If it exits 1, the voice isn't fetched yet: tell the user it will download 354 MB (Kokoro's model and voices, from kokoro-onnx's GitHub release), and go ahead only on their yes. The first speech fetches it, or `flow-say --setup` does it now.
2. `flow-say --who`. It prints the person at the computer now. If it prints nothing and exits 1, ask the user how they'd like to be addressed, and how the name is said if Kokoro might get it wrong. Then run `flow-say --person "<name>"`, adding `--said "<as it sounds>"` where it's needed: a respelling, or IPA between slashes.

## People

- `flow-say --people` lists everyone, with the person now marked.
- When the user says someone else is at the computer now, or asks to be called something else, run `flow-say --person "<name>"` (adding them if they're new).
- `flow-say --person "<name>" -v <voice>` keeps a voice as theirs. `flow-say -v '?'` lists the voices.
- A voice speaks its own language, so text in another needs one of that language's voices: `flow-say -v '?'` lists each with its locale (`ja_JP` for Japanese, `zh_CN` for Mandarin), as in `flow-say -v zf_xiaoxiao "构建完成了。"`. The first time a Japanese voice speaks, it fetches a 46 MB dictionary; Mandarin fetches nothing.
- A voice can be a blend, when the user asks for one: `-v af_heart+af_nicole` for equal parts, or `-v af_heart:70+af_nicole:30` for the shares given. It speaks the language of the voice named first. Keep one as the person's own with `--person "<name>" -v <blend>`.
- `flow-say --forget "<name>"` takes someone off the list, only when asked.
- Write the name as `--who` gives it, without the `(said …)` it may have after it. flow-say says it the way the person asked.

## How to speak

- Short sentences, in plain words. Don't read out code, paths, addresses, long numbers or commands: say "the build" or "your file", not its path.
- Never speak a secret, a password, a key or a token.
- `-v` and `-r` (words a minute) only when the user asks for them. The person's own voice is used otherwise.
- When the user asks for speech in time: `[[slnc 2000]]` among the words is a two-second silence (in milliseconds), and `[[beat 1000]]` starts each piece after it (cut at commas) a second after the one before, until `[[beat 0]]`. For example, `flow-say "[[beat 1000]] 3, 2, 1 [[beat 0]] Go!"`.
- One speech at a time: flow-say waits for one speaking already.
