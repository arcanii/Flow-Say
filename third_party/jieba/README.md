# jieba's dictionary

Mandarin's words are found by jieba-rs 0.11.0 (messense/jieba-rs, MIT), a
crate in `Cargo.toml`, with the dictionary it builds in (its
`default-dict`, compressed into the program). That dictionary,
`jieba/src/data/dict.txt` in jieba-rs, is Python jieba's own
(fxsjy/jieba, MIT, `jieba/dict.txt`), line for line but one: jieba-rs
leaves out `B超`, which has a Latin letter in it and so is never asked
for here (DESIGN.md, "Mandarin"; compared on 2026-11-29, both sorted).

- `LICENSE` is Python jieba's, at commit
  `67fa2e36e72f69d9134b8a1037b83fbb070b9775` (2020-02-15),
  <https://raw.githubusercontent.com/fxsjy/jieba/master/LICENSE>, carried
  for the dictionary's sake: jieba-rs's crate has no license file of its
  own, and the download's THIRD-PARTY-NOTICES.txt gives this one's text.
- Nothing of jieba's is carried here but this license; the dictionary
  comes with the crate.

## Updating

With a newer jieba-rs, compare its `dict.txt` with Python jieba's again,
sorted, and say here what differs.
