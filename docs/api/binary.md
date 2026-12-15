# Read and write binary records

Use `std binary` for records with explicit byte order, variable-length integers or an embedded length. A reader has a position and an exclusive end. A successful read returns both the value and the reader for the next field. Keep an earlier reader to retry a different interpretation of the same bytes.

## Read a packet

This packet begins with two literal bytes, a little-endian tag, an unsigned count and a UTF-8 name. The name starts with its length in bytes. The limit of eight bytes applies before the reader copies any text.

```rustv
use std binary as bin;

fn decode(bytes data) -> result<(int, int, text), bin.Error> {
    let input = bin.expect(bin.reader(data), b"RV")?;
    let tag = bin.uint(input, width: 2, little: true)?;
    let count = bin.varint(tag.rest)?;
    let name = bin.string(count.rest, limit: 8)?;
    bin.finish(name.rest)?;
    ok((tag.value, count.value, name.value))
}

fn main() {
    match decode(hex"52563412ac0203e99baa") {
        ok((tag, count, name)) { print(f"{tag}, {count}, {name}"); }
        err(issue) { print(f"{issue.code} at {issue.offset}"); }
    }
}
```

```text
4660, 300, 雪
```

### `binary.reader`

Start at byte zero with the entire input available.

### `binary.expect`

Consume an exact byte prefix. If enough bytes are present, a mismatch identifies the first differing byte. A short prefix reports the input boundary.

### `binary.uint`

Read one to eight bytes as an unsigned integer. Set `little` to true for least significant byte first, or false for most significant byte first.

### `binary.varint`

Read an unsigned 64-bit integer in canonical LEB128 form. Each byte contributes seven bits, starting with the least significant group. Bit seven indicates that another group follows. The last byte of a ten-byte encoding must be 1. Redundant final zero groups are invalid.

### `binary.string`

Read a length-prefixed frame and decode its contents as strict UTF-8. An invalid sequence reports the start of the payload. An empty string has a one-byte zero length prefix.

### `binary.finish`

Check that a valid reader has consumed its last byte. Extra data reports `trailing` at the first unused position.

## Decode a custom field

Read a channel number and a signed change from the two bytes between the outer markers. Returning a `Read` lets the caller continue with the next field. A channel above 15 gets an application-defined error at its starting offset.

```rustv
use std binary as bin;

fn change(bin.Reader input) -> result<bin.Read<(int, i64)>, bin.Error> {
    let channel = bin.byte(input)?;
    if channel.value > 15 { return err(bin.Error(input.offset, "channel")); }
    let delta = bin.signed(channel.rest)?;
    ok(bin.Read((channel.value, delta.value), delta.rest))
}

fn main() {
    let input = bin.Reader(hex"ff0503aa", 1, 3);
    if let ok(field) = change(input) {
        let (channel, delta) = field.value;
        print(f"channel {channel}, change {delta}");
    }
}
```

```text
channel 5, change -2
```

### `binary.Reader`

Construct a reader over `data[offset..end]`. Offsets count bytes from the start of the original buffer. Reads check that `offset <= end` and that `end` is within the buffer.

### `binary.Read`

Pair the decoded `value` with the remaining reader in `rest`. For example, `bin.Read<int>` holds an unsigned integer and a `bin.Reader`.

### `binary.byte`

Read one unsigned value from 0 through 255. An empty reader gives a `short` error.

### `binary.signed`

Read a ZigZag-encoded signed integer from an unsigned LEB128 value. Encoded integers 0, 1, 2 and 3 correspond to 0, −1, 1 and −2. This handles the entire `i64` range.

## Limit a nested record

This record starts with a two-byte header. Use `section` for the fixed header, skip its reserved byte and read the tag. Use `frame` for the length-prefixed body. Neither inner reader can consume bytes from the next field.

```rustv
use std binary as bin;

fn inspect() -> result<unit, bin.Error> {
    let input = bin.reader(hex"002a02aabb03");
    let header = bin.section(input, 2)?;
    let tag = bin.byte(bin.skip(header.value, 1)?)?;
    print(f"tag {tag.value}");
    let frame = bin.frame(header.rest, 16)?;
    let inner = frame.value;
    print(f"{bin.remaining(inner)} bytes at {inner.offset}");
    let body = bin.take(inner, 2)?;
    bin.finish(body.rest)?;
    let next = bin.byte(frame.rest)?;
    print(f"next byte {next.value}");
    bin.finish(next.rest)
}

fn main() {
    if let err(issue) = inspect() { print(issue.code); }
}
```

```text
tag 42
2 bytes at 3
next byte 3
```

### `binary.remaining`

Count the bytes until the exclusive end. An empty or malformed reader reports zero. Use `finish` to distinguish an empty reader from an invalid one.

### `binary.skip`

Advance by a checked byte count without copying the underlying data. A count of zero validates the reader.

### `binary.take`

Copy exactly `size` bytes into a byte value and return it with the next reader.

### `binary.section`

Return a reader limited to the next `size` bytes. Its `data` is shared with the original buffer. The outer `rest` starts at the end of that section.

### `binary.frame`

Read an unsigned LEB128 length, reject lengths above `limit` and return a section of that size. The limit excludes the length prefix. No payload bytes are copied.

## Write fixed and variable integers

Use `pack_uint` to reject values that would lose high bits. The variable-length encoders choose the shortest representation. Use [`bytes.join`](bytes.md#build-and-inspect-a-buffer) with an empty separator to combine several fields.

```rustv
use std binary as bin;
use std bytes as buf;

fn main() {
    let ok(tag) = bin.pack_uint(4660, 2, false) else { return; };
    let fields = [tag, bin.pack_varint(300), bin.pack_signed(-2i64)];
    let packet = bin.pack_frame(buf.join(fields, b""));
    let matches = packet == hex"051234ac0203";
    print(f"{matches}");
}
```

```text
true
```

### `binary.pack_uint`

Encode `value` in `width` bytes using the same byte order as `uint`. Widths outside 1 through 8 and values that do not fit return an error at offset zero.

### `binary.pack_varint`

Encode an unsigned integer in one to ten bytes of canonical LEB128.

### `binary.pack_signed`

Apply ZigZag encoding to an `i64` and pack the result as an unsigned variable-length integer.

### `binary.pack_frame`

Prefix a byte payload with its length in unsigned LEB128. To encode a string, pass the UTF-8 bytes from [`encoding.bytes`](encoding.md#send-text-through-a-binary-field).

## Locate a malformed value

The first byte in this record is a tag. The next two bytes encode 1 with a redundant zero group. The second read starts at byte 1, and the error reports byte 2 in the original input.

```rustv
use std binary as bin;

fn main() {
    let ok(tag) = bin.byte(bin.reader(hex"208100")) else { return; };
    if let err(issue) = bin.varint(tag.rest) {
        if issue == bin.Error(2, "overlong") { print(f"{issue.code} at {issue.offset}"); }
    }
}
```

```text
overlong at 2
```

### `binary.Error`

Inspect the absolute byte `offset` and the `code`. The following codes distinguish malformed input, unsupported widths and caller limits.

| Code | Meaning |
| --- | --- |
| `bounds` | The reader starts after its end or ends beyond the input. |
| `short` | The next field crosses the end of the reader. |
| `mismatch` | A prefix byte differs. |
| `trailing` | Data remains at the end of a record. |
| `width` | The requested width is outside 1 through 8. |
| `overflow` | An integer cannot fit in the requested width or in 64 bits. |
| `overlong` | A variable-length integer used a redundant final group. |
| `limit` | A declared length exceeds the caller's maximum. |
| `utf8` | The payload contains invalid UTF-8. |
