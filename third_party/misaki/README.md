# misaki's word lists

`ja_words.txt` is misaki's own (hexgrad/misaki, Apache-2.0),
`misaki/data/ja_words.txt` at commit
`fba1236595f2d2bf21d414ba6e57d25256afada3` (2025-08-11), unchanged since
it was added in `fdc9c5e` (2025-01-13), before Kokoro's Japanese voices
were trained,
<https://raw.githubusercontent.com/hexgrad/misaki/fba1236595f2d2bf21d414ba6e57d25256afada3/misaki/data/ja_words.txt>.

- SHA-256 `a93a8e8aee24db307a32becb8bf01c4c2908ecf37e6c91f7a705fafdfeba67ff`,
  1,921,140 bytes, 147,570 words a line each, kept byte for byte.
- What it's for (`engine/src/japanese/mod.rs`, with `include_str!`): words UniDic
  finds side by side are said as one, with no space between them, where
  what they make is in the list, as misaki's first G2P says them. The
  spaces are part of what Kokoro heard (DESIGN.md, "Japanese").
- misaki is Apache-2.0 (the license's text is LICENSE-APACHE at the top of
  this repository). The download's THIRD-PARTY-NOTICES.txt names it.
  Nothing else of misaki's is carried, and none of its code is copied.

## Mandarin's neutral tones

`zh_neutral_tone_words.txt` (417 words) and `zh_not_neutral_tone_words.txt`
(40) are misaki 0.9.4's `ToneSandhi.must_neural_tone_words` and
`must_not_neural_tone_words` (`misaki/tone_sandhi.py`, from misaki 0.9.4 on
PyPI, Apache-2.0, which has them from PaddleSpeech's, Apache-2.0 too),
written one word a line, sorted, for v1.1-zh's tone rules
(`engine/src/mandarin/sandhi.rs`, with `include_str!`; DESIGN.md, "Packs").

- SHA-256 `3f1e242ec4de7988836bd83751970f6eb7ba84a343288315b12b892d59a3eea0`
  (2,919 bytes) and
  `f7fa9350a31eac8f23a4e32ba6b94036dc8e0a76c0c8fae27bb8750eb9ff5ea5` (295).
- The rules that use them are written again from what misaki's do, not
  copied; the lists are data, kept word for word.

## Updating

Only with a Kokoro whose Japanese voices were trained on a newer list:
fetch that commit's `ja_words.txt`, and update the commit and SHA-256
above. The tone lists change only with misaki's v1.1 path, which
v1.1-zh's voices were trained on.
