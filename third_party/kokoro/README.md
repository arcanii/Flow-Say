# Kokoro's vocabularies

`config.json` is Kokoro-82M's own, from hexgrad/Kokoro-82M on Hugging Face
at revision `f3ff3571791e39611d31c381e3a41a3af07b4987` (2025-04-10),
<https://huggingface.co/hexgrad/Kokoro-82M/resolve/f3ff3571791e39611d31c381e3a41a3af07b4987/config.json>.

- SHA-256 `5abb01e2403b072bf03d04fde160443e209d7a0dad49a423be15196b9b43c17f`,
  2,351 bytes, kept byte for byte.
- Its `vocab` (114 phonemes, stress and length marks, punctuation and the
  space, ids 1 to 177) is what Flow-Say reads (`engine/src/tokens.rs`, with
  `include_str!`). It's the same vocabulary kokoro-onnx 0.6.1 carries.
- Kokoro-82M is Apache-2.0 (the license's text is LICENSE-APACHE at the top
  of this repository). The download's THIRD-PARTY-NOTICES.txt names it.

`config-v1.1-zh.json` is Kokoro-82M-v1.1-zh's own, for flow-say-zh's
voices (DESIGN.md, "Packs"), from hexgrad/Kokoro-82M-v1.1-zh on Hugging
Face at revision `01e7505bd6a7a2ac4975463114c3a7650a9f7218` (2025-03-04),
<https://huggingface.co/hexgrad/Kokoro-82M-v1.1-zh/resolve/01e7505bd6a7a2ac4975463114c3a7650a9f7218/config.json>.

- SHA-256 `bc333efa5ce4ceff433c8c8e5d027a1eca0166001e4e4a62bea2d26ff7a46890`,
  3,228 bytes, kept byte for byte.
- Its `vocab` has 171 symbols, every id it shares with v1.0's the same:
  bopomofo, misaki's characters for Mandarin's finals, the tone digits,
  `/` and `R` added, and v1.0's Mandarin symbols (`ɚ ɤ ɥ ɻ ꭧ` and the tone
  arrows) left out (`engine/src/tokens.rs`, `Vocabulary::V11Zh`).
- Kokoro-82M-v1.1-zh is Apache-2.0, as v1.0 is.

The models and voices themselves aren't carried: `say` fetches v1.0's the
first time it speaks, and a pack's the first time one of its voices does
(`engine/src/fetch.rs`, DESIGN.md).

## Updating

Only with a new model whose vocabulary differs: fetch the new revision's
`config.json`, check that its `vocab` is what the model was exported with
(kokoro-onnx carries the one it uses for v1.0, and its v1.1-zh example
takes this `config.json`), and update the revision and SHA-256 above.
