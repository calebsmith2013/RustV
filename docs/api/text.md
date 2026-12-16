# Search and format Unicode text

RustV text contains UTF-8. Search positions and range bounds count bytes, while character operations count Unicode scalar values. For edits that keep a base character and combining marks together, see [grapheme clusters](unicode.md). For raw input, see [byte buffers](bytes.md). For search patterns, see [regular expressions](regex.md).

## Find a range around a character

Look up the two separators in `a/雪/b`. Their byte offsets are 1 and 5 because the middle character occupies three bytes. Use a checked range when an offset might cut through a character.

```rustv playground
use std text;

fn main() {
    let name = "a/雪/b";
    print(int_text(text.byte_len(name)));
    print(int_text(text.char_count(name)));
    if let some(start) = text.find(name, "/") {
        if let some(end) = text.rfind(name, "/") {
            if let some(part) = text.get_range(name, start + 1, some(end), false) {
                print(part);
            }
        }
    }
}
```

```text
7
5
雪
```

Replace `雪` with `é` in the string. The byte count drops to 6 and the character count stays at 5. Now try `start + 2` in the range. It lands inside `é`, so the third line disappears.

### `text.byte_len`

Return the size of the UTF-8 encoding in bytes. Use this length with byte offsets and storage limits.

### `text.char_count`

Count Unicode scalar values. A composed character and a letter followed by a combining mark can look identical yet produce different counts.

### `text.find`

Return the UTF-8 byte offset of the first exact occurrence. A missing needle yields `none()`. An empty needle matches at zero.

### `text.rfind`

Return the byte offset of the last exact occurrence. An empty needle matches at the byte length, and a missing needle yields `none()`.

### `text.get_range`

Extract text by byte offsets, using an exclusive end unless `inclusive` is true. Use `none()` for an open exclusive end. Invalid bounds, overflow or splitting a UTF-8 character yield `none()`.

## Convert one Unicode scalar

A code point describes one scalar. `"雪"` maps to 38634. Combining sequences contain multiple scalars, even when they appear as a single character.

```rustv playground
use std text;

fn main() {
    if let some(number) = text.codepoint("雪") {
        print(int_text(number));
        print(option_unwrap_or(text.from_codepoint(number), "?"));
    }
}
```

```text
38634
雪
```

### `text.codepoint`

Return the numeric value of a single Unicode scalar. Empty text and strings containing multiple scalars yield `none()`.

### `text.from_codepoint`

Create text containing one Unicode scalar. Surrogate code points and integers above `0x10ffff` yield `none()`.

## Keep letters and digits in a label

Read the first word of a line, dropping punctuation and stopping at whitespace. The program prints `a雪7`. It also prints `4`, the byte offset just after `雪` in the original line. Moving the caret two scalar positions has crossed one ASCII byte and three UTF-8 bytes.

```rustv playground
use std text;

fn main() {
    let line = "a雪-7 notes";
    let mut label = list<int>();
    for point in text.codepoints(line) {
        if text.is_whitespace(point) { break; }
        if text.is_alphanumeric(point) { push(label, point); }
    }
    if let some(value) = text.from_codepoints(label) {
        print(value);
    }
    if let some(offset) = text.char_offset(line, 2) {
        print(int_text(offset));
    }
}
```

```text
a雪7
4
```

### `text.codepoints`

`text.codepoints("a雪")` returns `[97, 38634]`. Each item in the resulting `list<int>` represents one Unicode scalar. Combining marks occupy their own positions.
When this call is the entire input to a `for` loop, RustV reads the scalars
as it goes. Storing the return value in a variable still creates a list.

### `text.from_codepoints`

Convert a `list<int>` to `option<text>`. One invalid scalar makes the whole conversion return `none()`. An empty list produces `some("")`.

### `text.char_offset`

Translate a scalar position into an optional UTF-8 byte offset. In `"a雪"`, the start of the second character is `some(1)`, and the caret after it is `some(4)`. A position beyond the final caret returns `none()`.

### `text.is_whitespace`

Test a numeric code point for Unicode whitespace. Invalid values return `false`.

### `text.is_alphanumeric`

Test a numeric code point for Unicode alphabetic or numeric properties. Invalid values and underscores return `false`.

## Copy code points into a buffer

Keep the original character order and skip spaces. Appending a surrogate
fails, so the finished label contains only the copied characters.

```rustv playground
use std text;

fn main() {
    let input = text.iter_codepoints("雪 a🙂");
    let mut label = "";
    for i, point in input {
        if i > 0 && text.is_whitespace(point) { continue; }
        text_push_codepoint(label, point);
    }
    if !text_push_codepoint(label, 0xd800) { print(label); }
}
```

```text
雪a🙂
```

### `text.iter_codepoints`

Keep a reusable view of the source without collecting a list of integers.
The first loop variable in the example counts scalars, including those that
take several bytes in UTF-8. The second is the scalar itself.

## Stream case conversions

Build a lookup key by keeping letters and numbers as their case changes.
Each input scalar is mapped independently. This preserves expansions such
as `ß` becoming two letters while using constant space for the conversion.

```rustv playground
use std text;

fn main() {
    let mut key = "";
    for point in text.iter_uppercase("Straße 5") {
        if text.is_alphanumeric(point) { text_push_codepoint(key, point); }
    }
    print(key);
    text_clear(key);
    for point in text.iter_lowercase("ΟΣ") { text_push_codepoint(key, point); }
    print(key);
    print(text.lower("ΟΣ"));
}
```

```text
STRASSE5
οσ
ος
```

### `text.iter_lowercase`

Yield the lowercase mapping of each scalar as integer code points. The
last sigma in this example maps to `σ`. Use `text.lower` when a word's
context should determine whether a final sigma becomes `ς`.

### `text.iter_uppercase`

Yield uppercase mappings as integer code points. When one character
expands, the loop visits each output scalar separately. The view can be
read again from the start.

## Edit a name at a cursor

The cursor in a name field counts Unicode scalars from zero. A search
instead gives you a byte offset. Convert the position of a moon, replace
it with a star and split the new name at the cursor.

```rustv playground
use std text;

fn main() -> result<unit> {
    let name = "雪🌙Rin";
    let byte = option_ok_or(text.find(name, "🌙"), "missing moon")?;
    let i = option_ok_or(text.char_index(name, byte), "inside a character")?;
    let ch = option_ok_or(text.char_at(name, i), "past the end")?;
    print(f"{ch} at byte {byte}, scalar {i}");

    let edited = option_ok_or(text.replace_chars(name, i, i + 1, "★"), "bad range")?;
    let parts = option_ok_or(text.split_at_char(edited, i + 1), "bad cursor")?;
    print(f"{parts.first}|{parts.second}");
    print(option_unwrap_or(text.slice_chars(edited, 1, 4), ""));
    print(f"{text.take_chars(edited, 1)} and {text.drop_chars(edited, 2)}");
    print(text.ellipsize(edited, 4, "…"));
    return ok(());
}
```

```text
🌙 at byte 3, scalar 1
雪★|Rin
★Ri
雪 and Rin
雪★R…
```

Try `text.replace_chars(name, i, i, "★")` to insert the star before the
moon. A combining accent counts separately from the letter before it.
Use the [text loop](../language.md) to visit every scalar in one pass.

### `text.char_index`

Convert a UTF-8 byte offset to an optional scalar position. This reverses
`text.char_offset`. Both accept the position just after the last character.
An offset inside a multibyte character or beyond the end yields `none()`.

### `text.char_at`

Read one scalar as a text value. The end position and any larger index
yield `none()`.

### `text.slice_chars`

Copy the scalars from `start` up to but excluding `end`. An empty range
inside the string or at its end returns `some("")`. Reversed or
out-of-bounds ranges return `none()`.

### `text.replace_chars`

Replace the same half-open range and return the edited text in `some`.
Use an empty range to insert and an empty replacement to delete. Invalid
ranges return `none()`. The original text keeps its value.

### `text.split_at_char`

Split before the scalar at `index`. The [two pieces](../api-types.md#textsplitpair)
retain all characters. The final caret gives an empty second piece. A
larger position returns `none()`.

### `text.take_chars`

Keep at most `count` scalars from the beginning. A larger count keeps
the entire input.

### `text.drop_chars`

Skip the first `count` scalars. A count at least as large as the input's
scalar count returns empty text.

### `text.ellipsize`

Keep labels that already fit. Otherwise reserve room for `marker` and
append it after a shortened prefix. The whole result fits in `width`
scalars, even when that requires shortening the marker itself. For a
pixel width, use [Lantern's text measurements](lantern.md).

## Fit a preview into a byte budget

A byte cap may leave space unused when the next character is too wide. Character windows instead move one scalar at a time. The first two windows below are `a雪` and `雪b`.

```rustv playground
use std text;

fn main() {
    let sample = "a雪bc";
    print(text.truncate_utf8(sample, 3));  // a
    for pair in text.char_windows(sample, 2, 2) { print(pair); }
    if text.contains_any(sample, [38634]) { print("snow"); }
}
```

```text
a
a雪
雪b
snow
```

Try budgets of 3 and 4. The second budget leaves exactly enough room for the three bytes of `雪`. Each window spans two characters in either case.

### `text.truncate_utf8`

Keep the longest prefix that fits the requested byte budget. The boundary moves backward as needed to preserve valid UTF-8.

### `text.char_windows`

Collect up to `limit` overlapping windows of `width` Unicode scalars each. A zero width, zero limit or insufficient input returns an empty list.

### `text.contains_any`

Test whether the text contains any of the supplied Unicode code points. Invalid scalar values in the list are ignored.

## Normalize a label

Remove whitespace and select a case transformation. Unicode mappings may change the number of characters. ASCII-only lowercasing leaves accented letters unchanged.

```rustv playground
use std text;

fn main() {
    let label = "  ÉTÉ  2026 \n";
    print(text.lower(text.trim(label)));
    print(text.upper("été"));
    print(text.ascii_lower(text.trim_end(label)));
    print(text.repeat("-", text.nonspace_count(label)));
}
```

```text
été  2026
ÉTÉ
  ÉtÉ  2026
-------
```

### `text.trim`

Remove Unicode whitespace from both ends. Whitespace between non-whitespace characters remains unchanged.

### `text.trim_end`

Remove trailing Unicode whitespace while preserving indentation at the beginning of the value.

### `text.lower`

Apply Unicode lowercase mappings to every character. One input scalar can expand into multiple output scalars.

### `text.upper`

Apply Unicode uppercase mappings to the whole string. For example, the German sharp s expands to `SS`.

### `text.ascii_lower`

Change ASCII letters A through Z to lowercase and leave all other characters unchanged.

### `text.nonspace_count`

Count Unicode scalar values that are not whitespace. Punctuation and digits contribute to the count.

### `text.repeat`

Concatenate `count` copies of the entire string. Empty input and zero repetitions yield empty text. Exceeding platform string capacity panics.

## Validate a filename or identifier

Extract a short name from display text, then check its allowed characters. The portable-name test is a lexical check only. Use [filesystem operations](fs.md) for paths with directories.

```rustv playground
use std text;

fn main() {
    let name = text.trim_ascii_identifier(" (HTTPServer_2.txt) ", "_");
    if text.portable_name(name) {
        let stem = text.strip_extension(name);
        print(text_join(text.identifier_words(stem), " "));
        print(text.alphanumeric(stem));
        print(int_text(text.alnum_count(stem)));
    }
    print(text.trim_end_slashes("reports///"));
}
```

```text
http server 2
HTTPServer2
11
reports
```

Change `HTTPServer` to `XMLFileName`. The first line shows where an acronym ends and each new word begins.

### `text.trim_ascii_identifier`

Trim both ends until reaching an ASCII letter, digit or a character listed in `extra`. Interior characters are preserved.

### `text.portable_name`

Check for a nonempty name containing only Unicode letters and numbers, hyphen, underscore or period. The single and double dot names are rejected.

### `text.strip_extension`

Drop the last period and everything after it. Without a period the input is unchanged. A leading period counts, so `.env` becomes empty.

### `text.identifier_words`

Split on non-alphanumeric characters and camel-case boundaries, respecting acronym endings. Each word is lowercased, so `HTTPServer` becomes `http` and `server`.

### `text.alphanumeric`

Keep only Unicode letters and numbers in their original order. Spaces and punctuation are removed.

### `text.alnum_count`

Count Unicode letters and numbers, using the same predicate as `text.alphanumeric` without constructing the filtered string.

### `text.trim_end_slashes`

Remove every trailing forward slash. A string containing only slashes becomes empty.

## Remove matching boundaries

Inspect an optional prefix or suffix before extracting the remaining value. Use the checked two-sided operation when both delimiters must be present.

```rustv playground
use std text;

fn main() {
    let name = "draft.txt";
    if text.starts_with(name, "dr") && text.ends_with(name, ".txt") {
        print(option_unwrap_or(text.strip_suffix(name, ".txt"), name));
    }
    if let some(tag) = text.strip_prefix("#blue", "#") { print(tag); }
}
```

```text
draft
blue
```

### `text.starts_with`

Test for an exact, case-sensitive prefix. The empty string matches every value.

### `text.ends_with`

Test for an exact, case-sensitive suffix. An empty suffix always matches.

### `text.strip_prefix`

Remove one matching prefix and return the rest as optional text. A missing prefix yields `none()`.

### `text.strip_suffix`

Remove one matching suffix and return the prefix left behind. A missing suffix yields `none()`.

## Split at the first and last separators

Separate a key from its value at the first equals sign, then split the value at its last dot. This preserves the dot in `notes.v2` and reports `txt` as the extension.

```rustv playground
use std text;

fn main() -> result<unit> {
    let field = text.split_once("file=notes.v2.txt", "=")?;
    print(field[0]);
    if let some(pair) = text.rsplit_once(field[1], ".") {
        print(pair.first);
        print(pair.second);
    }
    return ok(());
}
```

```text
file
notes.v2
txt
```

### `text.split_once`

Split on the first exact separator and return a two-element list. Either side can be empty. A missing separator returns an error.

### `text.rsplit_once`

Split on the last exact separator. A match yields a record with `first` and `second` fields, either of which may be empty. No match yields `none()`.

## Parse a delimited field

Check both brackets, split at the first equals sign and pick the outer segments of the value. Use the last separator when extracting a filename or extension.

```rustv playground
use std text;

fn main() -> result<unit> {
    let field = text.strip_edges("[file=src/app/main.rv]", "[", "]")?;
    let parts = text.split_once(field, "=")?;
    print(text.first_segment(parts[1], "/"));
    print(text.last_segment(parts[1], "/"));
    if let some(pair) = text.rsplit_once(parts[1], ".") {
        print(pair.first);
        print(pair.second);
    }
    return ok(());
}
```

```text
src
main.rv
src/app/main
rv
```

### `text.strip_edges`

Strip the prefix first and then the suffix from what remains. If either boundary fails, the result is an error.

### `text.first_segment`

Return the part before the first separator, or the entire value if absent. An empty separator gives an empty prefix.

### `text.last_segment`

Return the part after the final separator. A missing separator preserves the original value. A trailing separator gives empty text.

## Scan records and words

Collect lines for indexed access or loop over a repeatable view. The empty field between the two commas survives splitting. The final newline adds no extra line.

```rustv playground
use std text;

fn main() {
    let data = "a,,c\r\nred blue\n";
    let rows = text.lines(data);
    print(int_text(list_len(rows))); // 2
    for line in text.iter_lines(data) { print(line); }
    for field in text.iter_split(rows[0], ",") { print(field); }
    for word in text.iter_words(rows[1]) { print(word); }
}
```

```text
2
a,,c
red blue
a

c
red
blue
```

### `text.lines`

Collect lines into a list, stripping LF and CRLF terminators. A lone CR is preserved. Empty input yields no lines.

### `text.iter_lines`

Traverse a snapshot as LF or CRLF lines, materializing each line on demand. A second loop restarts from the beginning.

### `text.iter_split`

Traverse fields separated by a literal, non-overlapping delimiter. Leading, trailing and adjacent delimiters produce empty fields. An empty separator surrounds individual scalars with empty fields.

### `text.iter_words`

Iterate over nonempty runs separated by Unicode whitespace. Consecutive whitespace produces no empty words.

## Check control characters

Screen a string for a single-line field, or allow a few specified
separators when reading a table.

```rustv playground
use std text;

fn main() {
    let line = "Moss\t42";
    print(f"Has controls {text.has_control(line)}");
    let unexpected = text.has_control_except(line, "\t\n");
    print(f"Unexpected controls {unexpected}");
}
```

```text
Has controls true
Unexpected controls false
```

### `text.has_control`

Test whether any Unicode control character appears in the value. Newlines and tabs count as controls.

### `text.has_control_except`

Detect a control character outside the characters listed in `allowed`. For line-oriented input, explicitly allow the expected line endings.

## Clean line endings and inspect tokens

Inspect control characters before normalizing imported text. Preserve the separators when showing the exact token boundaries. The debug representation makes tabs and newlines visible.

```rustv playground
use std text;

fn main() {
    let raw = " a,b\r\n\r\n\r\nc\t d ";
    if text.has_control(raw) && !text.has_control_except(raw, "\r\n\t") {
        let cleaned = text.clean_lines(raw, 1);
        for token in text.split_delimiters(cleaned, ",") {
            print(text.debug_literal(token));
        }
    }
}
```

```text
"a"
","
"b"
"\n"
"\n"
"c"
"\t"
" "
"d"
```

Try changing the second argument of `text.clean_lines` to zero. One newline remains between the two rows.

### `text.clean_lines`

Normalize CRLF, CR and form feed to LF, preserve tabs, and turn other controls into spaces. Trim line ends and outer whitespace, retaining at most `max_blank` consecutive blank lines.

### `text.split_delimiters`

Split on Unicode whitespace or any supplied delimiter character. Keep each separator as its own token in the returned list.

### `text.debug_literal`

Return a quoted representation with escapes for characters such as quotes, tabs and line breaks. This is useful for inspecting invisible differences between strings.

## Parse integers and change bases

Check the character set before converting a field. The two ASCII predicates also accept empty strings, so use the optional parser to verify a number is present. Formatting 255 in base 16 with width four produces `00FF`.

```rustv playground
use std text;

fn main() -> result<unit> {
    if text.ascii_digits("255") && text.ascii_hex("ff") {
        let n = option_ok_or(text.parse_u64("255"), "invalid decimal")?;
        let other = option_ok_or(text.parse_radix("ff", 16), "invalid hex")?;
        if n == other { print(text.radix(n, 16, 4, true)?); }
    }
    return ok(());
}
```

```text
00FF
```

### `text.ascii_digits`

Return true if every byte is an ASCII decimal digit. Empty text passes the test, and signs and spaces fail it.

### `text.ascii_hex`

Test whether every byte is an ASCII digit or a letter A through F in either case. The empty string passes and the prefix `0x` fails.

### `text.parse_u64`

Parse a decimal unsigned integer, allowing a leading plus and leading zeroes. Empty, negative, whitespace-padded or overflowing values yield `none()`.

### `text.parse_radix`

Parse an unsigned integer in a base from 2 through 36. Supply the digits without a base prefix. An invalid base, invalid digit or overflow yields `none()`.

### `text.radix`

Format an unsigned integer in base 2 through 36, padding with leading zeroes up to the minimum width. Set `upper` for uppercase letters. Widths above 4096 and invalid bases return errors.

## Control decimal precision

Parse a finite floating-point measurement. Use the default decimal spelling for compact output or request a specific number of decimal places for display.

```rustv playground
use std text;

fn main() -> result<unit> {
    if let some(n) = text.parse_f64("1.25e1") {
        print(text.decimal(n));   // 12.5
        print(text.fixed(n, 3)?); // 12.500
        print(text.scientific(n, 3)?); // 1.250e1
    }
    return ok(());
}
```

```text
12.5
12.500
1.250e1
```

### `text.parse_f64`

Parse a finite double, including scientific notation. Surrounding whitespace, nonfinite names and overflow to infinity yield `none()`.

### `text.decimal`

Format an `f64` using its default decimal representation, without forcing trailing zeroes. Use `text.fixed` for aligned decimal places.

### `text.fixed`

Round a finite double to the specified number of decimal places and retain trailing zeroes. Precision above 20 or a nonfinite input returns an error.

### `text.scientific`

Format a finite double in scientific notation. The second argument specifies how many digits follow the decimal point in the mantissa. The exponent uses a lowercase `e` without leading zeroes. Precision above 20 and nonfinite inputs return errors.

## Prepare a label for an HTML report

Parse a decimal measurement at single precision and escape the plain text in a caption before placing it between HTML tags. Run this with a very large exponent such as `"1e60"` to see the error path.

```rustv playground
use std text;

fn main() -> result<unit> {
    let amount = option_ok_or(text.parse_f32("1.125e0"), "invalid reading")?;
    let caption = text.escape_html("Rain & snow <mm>");
    print(text_join(["<p>", caption, " ", f32_text(amount), "</p>"], ""));
    return ok(());
}
```

```text
<p>Rain &amp; snow &lt;mm&gt; 1.125</p>
```

### `text.parse_f32`

Parse decimal text directly to a finite `f32`, including optional sign and exponent. Whitespace, malformed input, infinity, NaN and overflow to infinity give `none()`. Use [`text.parse_f64`](#control-decimal-precision) for double precision.

### `text.escape_html`

Escape ampersands, angle brackets and both quote characters for HTML text and quoted attributes. Pass plain text once. This function also escapes the ampersand of an existing entity. Use separate handling for script, style and URL contexts.

## Lay out a dialogue box

Strip common indentation from a short script, then fit it into an eight-character column. Width counts Unicode scalar values. For a proportional font, measure the rendered label in Lantern too.

```rustv playground
use std text;

fn main() -> result<unit> {
    let script = text.dedent("  Walk to the lake\n    Take a boat");
    for line in text.wrap(script, 8)? { print(line); }
    print(text.trim_start("  Bon voyage!"));
    for stop in text.iter_trimmed_lines("  Pier\n\n  Island  ") { print(stop); }
    return ok(());
}
```

```text
Walk to
the lake
Take a
boat
Bon voyage!
Pier
Island
```

### `text.dedent`

Remove the longest common prefix of spaces and tabs shared by nonblank lines. Blank lines do not set the prefix. Line endings and any remaining indentation stay intact.

### `text.wrap`

Split at hard line breaks and wrap words within each line. Separate words with one space. Split a long word only if it cannot fit on an empty line. Preserve blank lines, including a final empty line. A zero width is an error.

### `text.trim_start`

Remove leading Unicode whitespace and keep the rest of the text, including trailing spaces.

### `text.iter_trimmed_lines`

Iterate over nonempty lines after trimming Unicode whitespace. LF and CRLF end a line. Break early to skip the rest. Reuse the same view in another loop to start again.

## Share a slice of text

A [view](../api-types.md#textview) keeps its source alive. Subviews share the bytes. All offsets are relative to the current view, so a split field starts at zero even when it came from the middle of a line.

```rustv
use std text as t;

fn main() -> result<unit> {
    let line = t.view_trim(t.view("  café:雪  "));
    let colon = option_ok_or(t.view_find(line, ":"), "separator")?;
    let name = option_ok_or(t.subview(line, 0, colon), "name")?;
    if t.view_len(name) != 5 || t.view_byte(name, 3) != some(195u8) ||
        t.view_scalar(name, 3) != some(233u32) || t.view_text(name) != "café" {
        return err("name");
    }
    print(t.view_join(t.view_split(line, ":"), "|")?);
    ok(())
}
```

```text
café|雪
```

### `text.view`

Create an immutable view over a text value. Keeping even a short view keeps the full source buffer alive. Use `view_text` to retain only a small selection.

### `text.view_len`

Read the UTF-8 byte length in constant time.

### `text.subview`

Share the range starting at `start` and ending just before `end`. Both byte positions must be UTF-8 boundaries. A reversed range, invalid boundary or out-of-range index gives `none()`.

### `text.view_byte`

Read a single `u8` at a byte index, including continuation bytes. An out-of-range index returns `none()`.

### `text.view_scalar`

Read the `u32` Unicode scalar starting at the byte offset. An invalid boundary or the end of the view gives `none()`.

### `text.view_find`

Find the first byte offset of a literal substring. An empty needle matches at zero.

### `text.view_trim`

Share the part left after removing leading and trailing Unicode whitespace.

### `text.view_split`

Return views between literal separators, preserving empty fields. An empty separator yields one view per Unicode scalar with empty views at both ends.

### `text.view_join`

Join a list of views with a separator, reserving space for the complete result before copying. An unrepresentable or unavailable capacity gives an error.

### `text.view_text`

Materialize the selected bytes as ordinary text. When the only owner holds a view of the entire buffer, the result can reuse that allocation.

## Reuse a text builder

Use a [builder](../api-types.md#textbuilder) when you want to append many pieces or keep intermediate snapshots. Assign each update back to the builder. Taking a view shares the current contents. A later edit leaves that view unchanged.

```rustv
use std text as t;

fn main() -> result<unit> {
    let mut out = t.builder_reserve(t.builder(), 64)?;
    out = t.builder_append(out, "rain");
    let early = t.builder_view(out);
    let space = t.view(" ");
    out = t.builder_append_view(out, space);
    out = option_ok_or(t.builder_push(out, 0x1f331), "scalar")?;
    let short = option_ok_or(t.builder_truncate(out, 4), "boundary")?;
    if t.builder_view(short) != early || t.builder_len(t.builder_clear(short)) != 0 {
        return err("snapshot");
    }
    print(t.view_text(early));
    print(t.builder_finish(out));
    ok(())
}
```

```text
rain
rain 🌱
```

### `text.builder`

Start an empty UTF-8 builder.

### `text.builder_reserve`

Request space for at least the given number of additional bytes. An impossible capacity or a failed reservation returns an error. Saving another snapshot can require a new allocation on the next write.

### `text.builder_append`

Append ordinary text and return the updated builder. An empty suffix leaves the buffer unchanged.

### `text.builder_append_view`

Append a view directly without creating an intermediate string.

### `text.builder_push`

Append one Unicode scalar. Surrogates and values above U+10FFFF return `none()`.

### `text.builder_truncate`

Keep the requested byte prefix. Return `none()` if the position is outside the text or splits a scalar.

### `text.builder_clear`

Remove all text. A uniquely owned builder retains its allocation for reuse.

### `text.builder_len`

Get the current length in UTF-8 bytes.

### `text.builder_view`

Share an immutable snapshot of the buffer. A later update can reuse the allocation once no other owner needs it.

### `text.builder_finish`

Return the finished text. A unique builder transfers its allocation to the result. If a snapshot still shares the buffer, the result gets its own copy.
