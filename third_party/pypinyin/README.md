# pypinyin's dictionaries

`phrases_dict.json` and `pinyin_dict.json` are pypinyin's own
(mozillazg/python-pinyin, MIT), `pypinyin/phrases_dict.json` and
`pypinyin/pinyin_dict.json` at its tag `v0.55.0`, commit
`df101577145af2eb1abe5656e592e34e3bb56d23` (2025-07-20),
<https://raw.githubusercontent.com/mozillazg/python-pinyin/v0.55.0/pypinyin/phrases_dict.json>
and the same for `pinyin_dict.json`.

- `phrases_dict.json`: SHA-256
  `a45ff140a6b631ca9c82127b280a2f414e0aba6bb2824a0e9d1e77fff359c665`,
  2,545,585 bytes, 47,111 phrases, each a list of its characters' readings
  in pinyin with tone marks (`"银行": [["yín"], ["háng"]]`).
- `pinyin_dict.json`: SHA-256
  `5f294c01e6c6c0a1c8e329c79335a3f8e0b27d06bf1de7a99244b765892d1e5b`,
  788,780 bytes, 41,923 characters by their code point, each its readings
  with commas between, the first the one said (`"34892": "xíng,háng,…"`,
  行).
- Both are kept byte for byte.
- What they're for (`engine/src/mandarin/pinyin.rs`, with `include_str!`): each
  of jieba's words is cut into the dictionary's phrases, longest first,
  and read as pypinyin's `lazy_pinyin` reads it, which is what misaki gave
  Kokoro's Mandarin voices (DESIGN.md, "Mandarin"). These are pypinyin's
  default dictionaries, the only ones misaki's path loads.
- pypinyin is MIT (`LICENSE` here, its own). The download's
  THIRD-PARTY-NOTICES.txt names it with its license. None of its code is
  copied.

## Updating

Fetch both files at a newer tag of pypinyin, at least two weeks old, and
update the tag, commit, sizes, counts and SHA-256s above. The tests that
read a phrase's or a character's reading say whether anything they lean on
moved.
