# Find and replace patterns

Compile a pattern once and reuse it. Choose a text pattern for Unicode text or a byte pattern for streams that may contain arbitrary bytes. See [replacement in a CLI](../cli.md#replace-text-and-binary-data).

## Capture a field and its position

Parentheses capture the digits in each ticket number. Group zero holds the entire match. The remaining groups are optional, so check for a match and then check the desired group.

```rustv playground
use std regex;

fn main() -> result<unit> {
    let pattern = regex.compile("RV-([0-9]+)")?;
    let line = "fix RV-23 and RV-42";
    if regex.is_match(pattern, line) {
        print(option_unwrap_or(regex.find(pattern, line), ""));
    }
    if let some(groups) = regex.captures(pattern, line) {
        if let some(id) = groups[1] { print(id); }
    }
    for hit in regex.find_all(pattern, line) {
        print(text_join([int_text(hit.start), hit.text], " "));
    }
    return ok(());
}
```

```text
RV-23
23
4 RV-23
14 RV-42
```

Replace `fix` with `雪`. Both prefixes occupy three UTF-8 bytes, so the offsets stay at 4 and 14. Replace it with `x` and the offsets move to 2 and 12.

### `regex.compile`

Compile a Unicode pattern for repeated searches. An invalid pattern returns an error. Use `^` and `$` to anchor an entire value.

### `regex.is_match`

Test whether any part of the input matches a compiled pattern. The result is a boolean, so no capture list is needed.

### `regex.find`

Return the first matching substring as optional text. A zero-length match produces `some("")` and a failed search produces `none()`.

### `regex.captures`

Return the first match as a list of optional groups, including the full match at index zero. An unmatched group is absent, and a matched empty group contains the empty string.

### `regex.find_all`

Collect non-overlapping matches in order. Each record exposes `text`, `start` and exclusive `end` as UTF-8 byte offsets into the original text. A failed search returns an empty list.

## Replace literal text

Escape the search term so the dot matches a literal period. Request one replacement and keep the dollar sign in the new value. The result is `$5 a.b`.

```rustv playground
use std regex;

fn main() -> result<unit> {
    let pattern = regex.compile(regex.escape("a.b"))?;
    print(regex.replace(pattern, "a.b a.b", "$5", 1, true));
    return ok(());
}
```

```text
$5 a.b
```

### `regex.escape`

Escape regex metacharacters in a literal search term. Use the returned string when constructing the pattern, before calling `regex.compile`.

### `regex.replace`

Replace up to `limit` non-overlapping matches in text. Zero replaces all. Set `literal` to keep replacement bytes unchanged or pass `false` to expand captures such as `$1`.

## Test a binary record for a marker

Look for `cat` in a byte sequence that starts with an invalid UTF-8 byte. The first flag makes the test case-insensitive, so the uppercase bytes in the buffer match.

```rustv playground
use std regex;

fn main() -> result<unit> {
    let rule = regex.compile_bytes("cat", true, false, false)?;
    if regex.matches_bytes(rule, hex"ff43415400") { print("Marker found"); }
    return ok(());
}
```

```text
Marker found
```

### `regex.compile_bytes`

Compile a byte regex with flags for case-insensitive matching, line anchors and dot matching newlines, in that order. Pattern syntax errors return an error. Use a local `(?-u:...)` group to match individual non-UTF-8 bytes.

### `regex.matches_bytes`

Test whether a compiled byte pattern occurs anywhere in the buffer. Input bytes need no prior text decoding.

## Rewrite byte records

The first replacement operates on a buffer. The second reads stdin up to each LF byte (10) and writes to stdout. With input `cat CAT` on one line, only the first word on that line changes.

```rustv
use std regex;
use std io;

fn main() -> result<unit> {
    let rule = regex.compile_bytes("cat", true, false, false)?;
    let sample = b"Cat!";
    if regex.matches_bytes(rule, sample) {
        io.write_bytes(regex.replace_bytes(rule, sample, b"dog", 0, true))?;
    }
    let count = regex.replace_records(
        rule, io.stdin(), io.stdout(), 10, b"dog", 1, true
    )?;
    stderr(int_text(count));
    return ok(());
}
```

### `regex.replace_bytes`

Rewrite a byte buffer and preserve unmatched bytes verbatim. A zero limit replaces every match. Pass `true` for literal replacement or `false` for capture expansion.

### `regex.replace_records`

Stream replacements between a reader and writer, resetting the limit for each record. The separator must fit in one byte. Delimiters and an unterminated last record are preserved. The result counts records processed, including those without matches, or reports an I/O error.
