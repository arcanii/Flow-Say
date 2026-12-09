# flow-say-zh

Kokoro v1.1-zh's 103 voices for flow-say (DESIGN.md, "Packs"): an app of
data alone, installed by flowapp beside flow-say, which reads it. Its
download is one tarball for every system (`scripts/pack-release.sh
flow-say-zh`), holding:

- `pack.json`: its format (1), name and version, its model's two files
  (the ONNX and the voices, from kokoro-onnx's release
  `model-files-v1.1`, each with its size and SHA-256), the vocabulary the
  model reads (`v1.1-zh`, carried in flow-say), and its voices, each with
  what reads its text and a line to try it by. The 100 Mandarin voices say
  their number (`zf_001`, 你好！我是一号。); `af_maple`, `af_sol` and
  `bf_vale` their name.
- `share/`: the data its Mandarin is read with (below).
- `LICENSE-MIT`, `LICENSE-APACHE` and `THIRD-PARTY-NOTICES.txt`.

The model itself (380 MB) is fetched the first time one of its voices
speaks, or with `flow-say --setup`, into `apps/flow-say-zh/kokoro/`.

## Its data

`share/jieba_posseg.txt` is Python jieba 0.42.1's model for words' parts
of speech (fxsjy/jieba, MIT, its `jieba/posseg/prob_start.py`,
`prob_trans.py`, `prob_emit.py` and `char_state_tab.py`), written as lines
by `scripts/posseg_txt.py`, each probability as Python writes it, so
flow-say's port (`engine/src/mandarin/posseg.rs`) reads the same numbers.

- From jieba 0.42.1 on PyPI, whose wheel's RECORD gives those files'
  SHA-256s (base64) as `tDquvNiyHC1-n2fvrrIsJoNeRwgzVsugwj722aN-uPI`,
  `JDKOi4E4jzsO7WEn9ZfK2O-fVMvUTv4dtIbgwt3Qy7w`,
  `3YKjSTi0BZvmAm_-1iHD9xIQE65YcDgmnuhBm9qq2oE` and
  `nedcbAj8ubctZUb8_HwjpjhRUqVRXHzT-tau3Q8cCmw`.
- SHA-256 `c4b61f8c02bded182ce13ef21ee07486e304ddc49bc2418f43e373354e49fdcc`,
  3,293,069 bytes: 256 states, 89,290 emissions, 6,648 characters.
- jieba-rs carries the same model, but its tags differed from Python's on
  about a sentence in five (tried 2026-12-03), so flow-say has its own
  port, which matches Python's on all 3,152 sentences tried.

`share/large_pinyin.txt` is pypinyin-dict 0.9.0's `large_pinyin` phrases
(mozillazg/pypinyin-dict, MIT; its license is
`third_party/pypinyin-dict/LICENSE`): its `large_pinyin_0.py` to
`large_pinyin_10.py` read as data (never imported) by
`scripts/large_pinyin_txt.py`, merged in the order pypinyin-dict loads
them, each phrase with its first readings, sorted.

- From `pypinyin_dict-0.9.0-py2.py3-none-any.whl` on PyPI, SHA-256
  `10cfbe40af87d704b867533177be8cd72837da9e224755dd275798e88097067a`.
- SHA-256 `cc6922977fd00578055286c398fc205039c08b3ab064926958295941d8588b65`,
  9,140,126 bytes, 411,957 phrases.

## Checked

misaki 0.9.4's `ZHG2P(version='1.1')`, run from PyPI with the user's word
(2026-12-03), and flow-say's v1.1 path (`engine/src/mandarin/v11.rs`) gave the
same phonemes for 3,168 of 3,172 lines: 152 everyday sentences, 20
written for numbers, Latin letters, marks, 儿 and the tone rules, and
3,000 lines drawn at random from jieba's dictionary. misaki raised an
IndexError on the other four, each with 噷 or 呣 (read as an initial
alone, or nothing); flow-say writes the initial, or leaves the syllable
out. On the Mac, `zf_001`, `af_maple` and `bf_vale` spoke through flow-say
to WAVs (2026-12-03), and the user heard `zf_001` aloud ("Sounds
good"); the others aren't judged yet.
