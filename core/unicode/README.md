# unicode

Keep visible characters together. Import with `use std unicode;`.

[API guide](../../docs/api/unicode.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Compare different spellings | `unicode.normalize`, `unicode.is_normalized`, `unicode.equivalent` |
| Walk visible characters | `unicode.iter_graphemes`, `unicode.graphemes`, `unicode.count` |
| Convert positions and edit a range | `unicode.index`, `unicode.offset`, `unicode.slice` |
| Locate words and sentences | `unicode.words`, `unicode.word_spans`, `unicode.sentences` |
| Fit text into columns | `unicode.width`, `unicode.width_cjk`, `unicode.truncate` |
| Convert UTF-16 positions | `unicode.utf16`, `unicode.from_utf16`, `unicode.utf16_len` |
| Share words and graphemes | `unicode.grapheme_views`, `unicode.word_views`, `unicode.grapheme_view` |

## Source files

[`unicode.rv`](unicode.rv) [`unicode_columns.rv`](unicode_columns.rv) [`unicode_grapheme.rv`](unicode_grapheme.rv) [`unicode_normalize.rv`](unicode_normalize.rv) [`unicode_properties.rv`](unicode_properties.rv) [View all sources](.)

The [SDK adapter](../../stdlib/modules/unicode/README.md) links the implementation to the native runtime.

## Tests

[`stdlib.unicode`](../../tests/contracts/stdlib/unicode.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.unicode --stage 2
```
