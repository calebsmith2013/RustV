# Inspect and slice binary data

Use zero-based offsets for individual octets and ranges. Convert text at the boundary with [encoding](encoding.md), or use views to iterate without building a list of every piece.

A mutable buffer supports [indexed writes](../language.md#edit-an-element). Earlier copies and iterators retain the original bytes. If the index or value might be out of range, use `byte_replace(data, index, value)`. It returns `some(old)` on success or `none()` without changing the buffer.

## Build and inspect a buffer

Each octet must be in the range 0 through 255. This example joins two fields with a colon, appends an LF byte and prints the length and first two bytes.

```rustv playground
use std bytes;

fn main() {
    if let some(prefix) = bytes.from_octets([82, 86]) {
        let row = bytes.join([prefix, b"ok"], b":");
        let data = bytes.concat(row, b"\n");
        print(int_text(bytes.len(data)));  // 6
        if bytes.contains(data, 58) {
            print(int_text(option_unwrap_or(bytes.get(data, 0), 0)));
        }
        if let some(head) = bytes.get_range(data, 0, some(2), false) {
            print(bytes.utf8_lossy(head));  // RV
        }
    }
}
```

```text
6
82
RV
```

Try `[82, 256]` as the prefix. The whole conversion fails, so the program skips the `if let` block and prints nothing. Change the second value to `255`. The buffer is valid, but the prefix ends with an invalid UTF-8 byte. The last line now reads `R�`.

### `bytes.from_octets`

Convert a list of unsigned integers into a contiguous buffer. Any value above 255 makes the whole conversion return `none()`.

### `bytes.join`

Concatenate a list of buffers with the given separator between adjacent parts. An empty list or a single empty part yields empty bytes.

### `bytes.concat`

Append the bytes of `b` to those of `a` in a new buffer. Both original inputs remain available.

### `bytes.len`

Return the number of octets in the buffer. UTF-8 characters can occupy several octets each.

### `bytes.contains`

Check for an exact byte value anywhere in a buffer. Empty input or a value above 255 returns false.

### `bytes.get`

Read the byte at a zero-based index as an optional integer. Reading a zero byte yields `some(0)`, while an invalid index yields `none()`.

### `bytes.get_range`

Select a checked byte range with an optional end. Use `none()` with `false` for the rest of the buffer, or `some(last)` with `true` to include the final index. Invalid or overflowing ranges yield `none()`.

## Fill a zeroed buffer

Start a four-byte header with `bytes.zeroed` and set its second byte.
The original buffer stays unchanged.

```rustv playground
use std bytes;
use std encoding;

fn main() {
    let blank = bytes.zeroed(4);
    let mut header = blank;
    header[1] = 42;
    print(encoding.hex(header));
    print(encoding.hex(blank));
}
```

```text
002a0000
00000000
```

### `bytes.zeroed`

Allocate `size` zero bytes. A size of zero gives an empty buffer.

## Decide how to display bytes

An invalid sequence can be displayed with replacement characters. Preserve the original buffer for processing. Use `bytes.plain_utf8` for an additional check on control bytes.

```rustv playground
use std bytes;

fn main() {
    let data = hex"61ff62";
    if !bytes.valid_utf8(data) { print(bytes.utf8_lossy(data)); }
}
```

```text
a�b
```

### `bytes.valid_utf8`

Test the entire buffer for valid UTF-8. Embedded zero bytes and other Unicode control characters are valid for this test.

### `bytes.utf8_lossy`

Decode UTF-8 and substitute the Unicode replacement character for malformed sequences. For example, `61 ff 62` and `61 e2 82 62` both become `a�b`. A partial sequence leaves the following valid character intact. A leading byte order mark is preserved.

## Find the valid UTF-8 prefix

The first buffer ends partway through the euro sign. Keep the suffix
after `bytes.utf8_prefix` and finish that character on the next read.
A malformed byte also stops the scan.

```rustv playground
use std bytes;

fn main() {
    let part = hex"41c3a9e282";
    print(int_text(bytes.utf8_prefix(part)));
    print(int_text(bytes.utf8_prefix(bytes.concat(part, hex"ac"))));
    print(int_text(bytes.utf8_prefix(hex"41ff42")));
}
```

```text
3
6
1
```

### `bytes.utf8_prefix`

Return the number of bytes before the first malformed or incomplete
UTF-8 sequence. A fully valid input returns its length.

## Read text inside a binary record

A record can contain text between two bytes that are invalid UTF-8.
The start offset includes the letter `A`. The end offset stops before
the final `ff` byte.

```rustv playground
use std bytes;

fn main() -> result<unit> {
    let record = hex"ff41e282acff";
    print(bytes.utf8_range(record, 1, 5)?);
    if let err(issue) = bytes.utf8_range(record, 1, 4) {
        print(issue);
    }
    ok(())
}
```

```text
A€
incomplete utf-8 byte sequence from index 1
```

### `bytes.utf8_range`

Decode `value[start..end]` directly. Both offsets count bytes. Empty
ranges through the end of the buffer succeed. Reversed ranges and
offsets beyond the buffer return `UTF-8 range out of bounds`. An invalid
or incomplete sequence reports its byte offset from `start`.

## Split a binary record

A short label and version surround a binary payload. Find the two markers,
then split the record and decode only the pieces that contain text.
The middle field includes an invalid UTF-8 byte. Its hexadecimal spelling
lets us check that it survived the split.

```rustv playground
use std bytes;
use std encoding;

fn main() {
    let marker = hex"ff00";
    let data = bytes.join([b"RVblue", hex"00fe", b"v2\r\n"], marker);
    if let some(start) = bytes.find(data, marker) { print(int_text(start)); }
    if let some(end) = bytes.rfind(data, marker) { print(int_text(end)); }
    let some(head) = bytes.split_once(data, marker) else { return; };
    let some(tail) = bytes.rsplit_once(head.second, marker) else { return; };
    let some(label) = bytes.strip_prefix(head.first, b"RV") else { return; };
    let some(version) = bytes.strip_suffix(tail.second, b"\r\n") else { return; };
    print(bytes.utf8_lossy(label));
    print(encoding.hex(tail.first));
    print(bytes.utf8_lossy(version));
}
```

```text
6
10
blue
00fe
v2
```

Try changing `blue` to `indigo`. Both offsets increase by two bytes.
The payload stays the same.

### `bytes.find`

Return the zero-based offset of the first occurrence of the entire needle.
An empty needle matches at zero. A missing needle returns `none()`.

### `bytes.rfind`

Find the last occurrence, including overlaps. In `b"ababa"` the last
`b"aba"` starts at 2. An empty needle matches at the buffer length.

### `bytes.split_once`

Return `some(bytes.SplitPair)` with the buffers before and after the
first separator. A missing separator returns `none()`. An empty separator
leaves `first` empty and all the data in `second`.

### `bytes.rsplit_once`

Split at the final separator. Fields stay in source order. An empty
separator leaves all the data in `first` and `second` empty.

### `bytes.strip_prefix`

Remove one matching prefix and return the remaining bytes. A mismatch
returns `none()`. An empty prefix matches without changing the data.

### `bytes.strip_suffix`

Remove one matching suffix. Use `b"\r\n"` to require a complete CRLF.
A missing suffix returns `none()` and an empty suffix keeps the input.

## Check a fixed header before indexing

First establish the minimum size and expected boundary markers. The indexed operations can then access the two header bytes directly. The payload check rejects common binary control bytes.

```rustv playground
use std bytes;

fn main() {
    let data = b"RV:hello\n";
    if bytes.len(data) >= 4 && bytes.starts_with(data, b"RV:") &&
        bytes.ends_with(data, b"\n") {
        print(int_text(bytes.index(data, 0)));
        let body = bytes.index_range(data, 3, some(bytes.len(data) - 1), false);
        if bytes.plain_utf8(body) { print(bytes.utf8_lossy(body)); }
    }
}
```

```text
82
hello
```

### `bytes.starts_with`

Test for the exact prefix bytes, including arbitrary binary values. An empty prefix always matches.

### `bytes.ends_with`

Test for an exact suffix at the end of a buffer. An empty suffix matches even an empty buffer.

### `bytes.index`

Read a byte as an integer from 0 through 255. An index at or beyond the length panics. Use `bytes.get` for uncertain offsets.

### `bytes.index_range`

Read a byte slice with the same end rules as `bytes.get_range`. Invalid bounds panic. Selecting the whole buffer reuses storage.

### `bytes.plain_utf8`

Require valid UTF-8 and reject byte values 0 through 8, 14 through 31 and 127. Tabs and line endings pass this check.

## Locate separators and validate a field

Skip leading spaces, find the next comma and check the digits before it. Both searches return absolute offsets. The histogram counts all occurrences of each possible byte.

```rustv playground
use std bytes;

fn main() {
    let data = b"  402,ok";
    let digits = b"0123456789";
    if let some(start) = bytes.find_not(data, 0, 32) {
        if bytes.option_in_set(bytes.get(data, start), digits) {
            if let some(end) = bytes.find_byte(data, start, 44) {
                let field = data[start..end];
                if bytes.all_in_set(field, digits) { print(bytes.utf8_lossy(field)); }
            }
        }
    }
    if bytes.contains_any(data, b",;") {
        let counts = bytes.histogram(data);
        print(int_text(counts[44]));
    }
}
```

```text
402
1
```

### `bytes.find_not`

Find the first byte at or after `start` that differs from the requested octet. Invalid octets, a start beyond the input or no differing byte yield `none()`.

### `bytes.find_byte`

Find the first matching byte at or after `start`. The optional result is an index from the front of the buffer. Invalid octets and missing matches yield `none()`.

### `bytes.option_in_set`

Test an optional byte against a set of allowed bytes. Missing values and integers above 255 return false.

### `bytes.all_in_set`

Check that every input byte occurs in the allowed set. Empty input passes even when the set is empty.

### `bytes.contains_any`

Test whether the input and the supplied set have any byte in common. Repeated bytes in the set have no effect.

### `bytes.histogram`

Count byte frequencies in a list of 256 integers. Index `n` holds the number of occurrences of octet `n`, including zero.

## Compare chunks with sliding windows

On a five-byte buffer, pairs starting at offsets 0 and 2 form the full chunks. A sliding window also visits offsets 1 and 3. Use a positive width for all four operations.

```rustv playground
use std bytes;

fn main() {
    let data = b"abcde";
    for part in bytes.chunks(data, 2) { print(bytes.utf8_lossy(part)); }
    for part in bytes.chunks_exact(data, 2) { print(bytes.utf8_lossy(part)); }
    for pair in bytes.windows(data, 2) { print(bytes.utf8_lossy(pair)); }
    if bytes.contains_window(data, 2, b"bc") { print("found"); }
}
```

```text
ab
cd
e
ab
cd
ab
bc
cd
de
found
```

### `bytes.chunks`

Iterate over consecutive non-overlapping blocks with a possible short block at the end. The view can be traversed more than once. Zero width panics.

### `bytes.chunks_exact`

Iterate over full non-overlapping blocks, omitting any trailing remainder. A width greater than the length yields no blocks. Zero width panics.

### `bytes.windows`

Iterate over every full-width byte window, advancing one byte at a time. Windows can overlap. Zero width panics.

### `bytes.contains_window`

Search for the exact needle in overlapping windows of the specified width. A width different from the needle length returns false. Zero width panics.

## Read lines without decoding the file

The prefix operations preserve original line endings. The range operations use one-based inclusive line numbers and remove LF or CRLF endings. Choose the iterable form when you only need one line at a time.

```rustv playground
use std bytes;

fn main() {
    let data = b"red\r\ngreen\nblue";
    let head = bytes.first_lines(data, 1);
    print(int_text(bytes.len(head[0])));  // 5
    for line in bytes.iter_first_lines(data, 2) {
        print(int_text(bytes.len(line)));
    }
    let middle = bytes.line_range(data, 2, 2);
    print(bytes.utf8_lossy(middle[0]));   // green
    for line in bytes.iter_line_range(data, 2, 3) {
        print(bytes.utf8_lossy(line));
    }
}
```

```text
5
5
6
green
green
blue
```

### `bytes.first_lines`

Collect up to `count` LF-delimited lines, including each original delimiter. The final unterminated line is included and a trailing LF adds no empty line.

### `bytes.iter_first_lines`

Traverse a repeatable view of the first `count` lines, keeping LF and CRLF terminators. Each loop restarts at the beginning.

### `bytes.line_range`

Collect lines numbered `first` through `last`, removing LF and any preceding CR. Numbering starts at one. Zero or reversed starting bounds yield an empty list.

### `bytes.iter_line_range`

Iterate over the inclusive one-based range without collecting a list. The view strips LF and CRLF, preserves a lone CR and stops at the end of input.

## Preview printable runs

Ask for at most two previews of eight characters each, while counting every qualifying run. For wide encodings the search checks both byte alignments. Each entry contains a byte offset, the full byte length and preview text.

```rustv playground
use std bytes;

fn main() -> result<unit> {
    let data = bytes.concat(b"Header", hex"00414243");
    let report = bytes.ascii_runs(data, "ascii", 3, 2, 8, 2, true)?;
    print(int_text(report.total));
    for run in report.entries { print(run.text); }
    return ok(());
}
```

```text
2
Header
ABC
```

### `bytes.ascii_runs`

Find printable ASCII runs, including tabs, in `ascii`, `utf-16le` or `utf-16be` data. Filter by character count and minimum alphanumeric count. The last flag requires a non-whitespace character within the preview. An unknown encoding returns an error.
