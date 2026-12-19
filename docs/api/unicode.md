# Keep visible characters together

Use `std unicode` to slice, edit and format user-visible text. An extended grapheme cluster can contain several Unicode scalar values, such as a letter with a combining mark or a sequence of emoji joined into a single picture. [Text search](text.md) and [byte operations](bytes.md) still use UTF-8 byte positions.

## Compare different spellings

The accent in the first value is a separate mark following the letter. The second value stores a single scalar. Normalizing names before insertion gives them the same key in a map.

```rustv
use std unicode as u;
use std text;

fn main() -> result<unit> {
    let typed = "Café";
    let saved = "Café";
    if u.equivalent(typed, saved) { print("same name"); }
    let name = u.normalize(typed, "NFC")?;
    if u.is_normalized(name, "NFC")? { print(f"{name} {text.char_count(name)}"); }
    print(u.normalize("ﬁle ①", "NFKC")?);
    ok(())
}
```

### `unicode.normalize`

Convert to a standard normalization form. `NFC` composes canonically equivalent sequences where possible. `NFD` decomposes them. `NFKC` and `NFKD` also fold compatibility distinctions such as ligatures and circled digits. The name is case-insensitive. Unknown names return an error.

### `unicode.is_normalized`

Test whether the input already has the selected normalization form.

### `unicode.equivalent`

Compare canonical decompositions. Case and compatibility distinctions still matter. Neither input is modified.

## Walk visible characters

The number in an indexed loop counts clusters. Each flag, skin-tone sequence and combined letter below is one step.

```rustv
use std unicode as u;

fn main() {
    let name = "é👍🏽🇮🇪";
    for index, part in u.iter_graphemes(name) { print(f"{index} {part}"); }
    let saved = u.graphemes(name);
    if u.count(name) == list_len(saved) && u.at(name, 1) == some(saved[1]) {
        print(u.reverse(name));
    }
}
```

### `unicode.iter_graphemes`

Create a reusable view. A loop requests one cluster at a time without building a list.

### `unicode.graphemes`

Collect every cluster into a list of text values.

### `unicode.count`

Count clusters. For the number of scalar values, use `text.char_count`.

### `unicode.at`

Return the cluster at a zero-based index or `none()` for an index outside the text.

### `unicode.reverse`

Reverse the order of the original clusters. Keep the scalars within each cluster in their original order.

## Convert positions and edit a range

Search returns a byte offset. Check that it lands on a cluster boundary before using it to edit a name.

```rustv
use std unicode as u;
use std text;

fn main() {
    let name = "A👍🏽B";
    if let some(byte) = text.find(name, "B") {
        if let some(i) = u.index(name, byte) {
            if u.offset(name, i) == some(byte) { print(f"byte {byte} cluster {i}"); }
            if let some(icon) = u.slice(name, 1, i) { print(icon); }
            if let some(edited) = u.replace(name, 1, i, "-") { print(edited); }
        }
    }
}
```

### `unicode.index`

Convert a UTF-8 byte offset to a cluster index. An offset inside a cluster or beyond the text gives `none()`. The end maps to the number of clusters.

### `unicode.offset`

Convert a cluster boundary to a UTF-8 byte offset. The boundary after the last cluster is valid, including position zero in empty text.

### `unicode.slice`

Read the clusters from the start index up to the end index, excluding the end. Reversed or out-of-bounds ranges give `none()`.

### `unicode.replace`

Replace a cluster range. Equal start and end positions insert the replacement. Invalid ranges give `none()`. The edit can create new cluster boundaries.

## Locate words and sentences

Find words containing letters or numbers and use their original byte positions for highlighting. This segmentation uses Unicode boundary rules. It does not consult a dictionary.

```rustv
use std unicode as u;
use std text;

fn main() {
    let input = "Don't stop. Go!";
    let words = u.words(input);
    for i, (start, end) in u.word_spans(input) {
        if text.get_range(input, start, some(end), false) == some(words[i]) {
            print(f"{start} {words[i]}");
        }
    }
    print(text_join(u.sentences(input), " | "));
}
```

### `unicode.words`

Collect word segments with letters or numbers. Interior punctuation can stay in a word, as in `don't` or `3.25`.

### `unicode.word_spans`

Return the same words as pairs of inclusive start and exclusive end byte offsets in the original text.

### `unicode.sentences`

Collect sentence segments containing letters or numbers. Keep punctuation and trim surrounding whitespace from each result.

## Fit text into columns

Estimate the display width of plain text one cluster at a time. The terminal and font can affect the actual width. Expand tabs and remove terminal control sequences before measuring.

```rustv
use std unicode as u;

fn main() -> result<unit> {
    let item = "茶屋";
    print(f"columns {u.width(item)}");
    let dot = "·";
    print(f"ambiguous {u.width(dot)} {u.width_cjk(dot)}");
    print(u.truncate(item, 3));
    print(u.ellipsize("茶屋menu", 5, "…"));
    let label = u.pad("茶", 5, "right")?;
    print(f"|{label}|");
    print(text_join(u.wrap("茶屋menu", 4)?, " / "));
    ok(())
}
```

### `unicode.width`

Estimate display columns with East Asian ambiguous characters treated as narrow.

### `unicode.width_cjk`

Estimate display columns with ambiguous characters treated as wide.

### `unicode.truncate`

Take the longest prefix that fits the given width without splitting a cluster. Formatting calls use `unicode.width`.

### `unicode.ellipsize`

Return the original when it fits. Otherwise reserve space for a marker and shorten the prefix. If the marker itself is too wide, shorten it to complete clusters first.

### `unicode.pad`

Add spaces to reach a minimum width. Align `left`, `right` or `center`. For centered text the extra space goes on the right. Invalid alignments and more than 16 MiB of added spaces return errors.

### `unicode.wrap`

Start a new line before the next cluster would exceed the width. Keep spaces and empty lines. Preserve an oversized cluster on its own line. CR, LF and CRLF each end a line. Zero width returns an error. For wrapping at whitespace see `text.wrap`.

## Convert UTF-16 positions

[Embedded modules](../embedded.md) can use `utf16`, `from_utf16`,
`utf16_len`, `utf16_offset` and `utf16_index`. The generated host
module includes these conversions without external Unicode libraries.
Other Unicode operations require the native or web runtime.

A position in a UTF-16 document counts code units. RustV text ranges count UTF-8 bytes. The sprout below occupies two UTF-16 units and four UTF-8 bytes. Both conversion functions include the boundary after the final character.

```rustv
use std unicode as u;

fn main() -> result<unit> {
    let s = "A🌱z";
    let units = u.utf16(s);
    if u.from_utf16(units)? != s || u.utf16_offset(s, 2) != none() {
        return err("surrogates");
    }
    let offset = option_ok_or(u.utf16_offset(s, 3), "index")?;
    let index = option_ok_or(u.utf16_index(s, offset), "offset")?;
    print(f"{u.utf16_len(s)} {offset} {index}");
    ok(())
}
```

```text
4 5 3
```

### `unicode.utf16`

Encode a string as a list of `u16` code units. This adds no byte order mark. To choose a byte order for storage, use a [binary layout](binary.md#choose-field-types).

### `unicode.from_utf16`

Decode code units into text. An unpaired high or low surrogate gives an error containing its zero-based unit position.

### `unicode.utf16_len`

Count UTF-16 code units without building the encoded list.

### `unicode.utf16_offset`

Convert a UTF-16 unit index to a UTF-8 byte offset. Positions between two halves of a surrogate pair and positions past the end return `none()`.

### `unicode.utf16_index`

Convert a UTF-8 byte offset to a UTF-16 unit index. An offset inside a scalar or past the end returns `none()`.

## Share words and graphemes

Use [text views](text.md#share-a-slice-of-text) to segment part of a larger string while keeping the original bytes. A [grapheme cluster](#walk-visible-characters) can contain several scalars.

```rustv
use std text as t;
use std unicode as u;

fn main() -> result<unit> {
    let line = t.view("é🌱!");
    let (prefix, rest) = u.split_columns(line, 3);
    if u.grapheme_view(line, 0, 2) != some(prefix) || t.view_text(rest) != "!" {
        return err("columns");
    }
    print(t.view_join(u.grapheme_views(prefix), "|")?);
    print(t.view_join(u.word_views(t.view("New York.")), "/")?);
    ok(())
}
```

```text
é|🌱
New/York
```

### `unicode.grapheme_views`

Return one view for each extended grapheme cluster. The source buffer is shared.

### `unicode.word_views`

Return views for the same words as `unicode.words`, without copying each word's text.

### `unicode.grapheme_view`

Select a half-open range of grapheme cluster indices. An empty range at the end is valid. Reversed and out-of-range bounds return `none()`.

### `unicode.split_columns`

Return the longest prefix that fits in the requested display columns together with the remainder. The split respects whole grapheme clusters. A cluster wider than the available space stays in the remainder.
