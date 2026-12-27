# text

Search and format Unicode text. Import with `use std text;`.

[API guide](../../docs/api/text.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Find a range around a character | `text.byte_len`, `text.char_count`, `text.find` |
| Convert one Unicode scalar | `text.codepoint`, `text.from_codepoint` |
| Keep letters and digits in a label | `text.codepoints`, `text.from_codepoints`, `text.char_offset` |
| Copy code points into a buffer | `text.iter_codepoints` |
| Stream case conversions | `text.iter_lowercase`, `text.iter_uppercase` |
| Edit a name at a cursor | `text.char_index`, `text.char_at`, `text.slice_chars` |
| Fit a preview into a byte budget | `text.truncate_utf8`, `text.char_windows`, `text.contains_any` |
| Normalize a label | `text.trim`, `text.trim_end`, `text.lower` |
| Validate a filename or identifier | `text.trim_ascii_identifier`, `text.portable_name`, `text.strip_extension` |
| Remove matching boundaries | `text.starts_with`, `text.ends_with`, `text.strip_prefix` |
| Split at the first and last separators | `text.split_once`, `text.rsplit_once` |
| Parse a delimited field | `text.strip_edges`, `text.first_segment`, `text.last_segment` |
| Scan records and words | `text.lines`, `text.iter_lines`, `text.iter_split` |
| Check control characters | `text.has_control`, `text.has_control_except` |
| Clean line endings and inspect tokens | `text.clean_lines`, `text.split_delimiters`, `text.debug_literal` |
| Parse integers and change bases | `text.ascii_digits`, `text.ascii_hex`, `text.parse_u64` |
| Control decimal precision | `text.parse_f64`, `text.decimal`, `text.fixed` |
| Prepare a label for an HTML report | `text.parse_f32`, `text.decimal32`, `text.escape_html` |
| Lay out a dialogue box | `text.dedent`, `text.wrap`, `text.trim_start` |
| Share a slice of text | `text.view`, `text.view_len`, `text.subview` |
| Reuse a text builder | `text.builder`, `text.builder_reserve`, `text.builder_append` |

## Source files

[`text.rv`](text.rv) [`decimal_parse.rv`](decimal_parse.rv) [`decimal_shortest.rv`](decimal_shortest.rv) [`math_text.rv`](math_text.rv) [`text_case.rv`](text_case.rv) [View all sources](.)

The [SDK adapter](../../stdlib/modules/text/values.rv) links the implementation to the native runtime.

## Tests

[`stdlib.text`](../../tests/contracts/stdlib/text.rv) · [`stdlib.text_decimal`](../../tests/contracts/stdlib/text_decimal.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.text stdlib.text_decimal --stage 2
```
