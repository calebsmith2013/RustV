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

## Choose field types

Use a [layout](../api-types.md#binarylayout) to share a fixed representation between a reader and a writer. Multibyte fields take `true` for little-endian order and `false` for big-endian order. There is no implicit padding.

```rustv
use std binary as b;

fn check() -> result<unit, b.Error> {
    let fields = [
        b.write_layout(b.u8_layout(), 255u8)?,
        b.write_layout(b.i8_layout(), -1i8)?,
        b.write_layout(b.u16_layout(true), 258u16)?,
        b.write_layout(b.i16_layout(false), -2i16)?,
        b.write_layout(b.u32_layout(false), 1u32)?,
        b.write_layout(b.i32_layout(true), -1i32)?,
        b.write_layout(b.int_layout(true), 1)?,
        b.write_layout(b.i64_layout(false), -2i64)?,
        b.write_layout(b.f32_layout(true), 1f32)?,
        b.write_layout(b.f64_layout(false), 2f64)?
    ];
    let signed = b.pack_twos(-7i64, 3, true)?;
    let part = b.twos(b.reader(signed), 3, true)?;
    if fields[2] != hex"0201" || part.value != -7i64 { return err(b.Error(0, "fields")); }
    ok(())
}

fn main() -> result<unit> {
    if let err(problem) = check() { return err(problem.code); }
    print("fields ok");
    ok(())
}
```

```text
fields ok
```

### `binary.u8_layout`

One byte with type `u8`.

### `binary.i8_layout`

One byte with type `i8`. Signed fields use two's complement.

### `binary.u16_layout`

Two bytes with type `u16` in the selected order.

### `binary.i16_layout`

Two bytes with type `i16` in the selected order.

### `binary.u32_layout`

Four bytes with type `u32` in the selected order.

### `binary.i32_layout`

Four bytes with type `i32` in the selected order.

### `binary.int_layout`

Eight unsigned bytes with RustV type `int`, including on 32-bit targets.

### `binary.i64_layout`

Eight signed bytes with type `i64`.

### `binary.f32_layout`

Four bytes representing the IEEE 754 binary32 bits of an `f32`. Read and write operations preserve signed zero and the payload of a NaN.

### `binary.f64_layout`

Eight bytes representing the IEEE 754 binary64 bits of an `f64`.

### `binary.twos`

Read a two's complement field of one to eight bytes and extend its sign into an `i64`. This also works for widths such as three or six bytes.

### `binary.pack_twos`

Write an `i64` using the chosen number of bytes. The result reports `width` outside one to eight bytes and `overflow` when the value does not fit the signed field.

## Describe a fixed record

Combine field layouts in wire order. Convert a pair to a record using a mapping in both directions. Read a list of these records with a single layout.

```rustv
use std binary as b;

struct Reading(u16 sensor, i32 value);

fn packet() -> result<Reading, b.Error> {
    let fields = b.pair_layout(b.u16_layout(false), b.i32_layout(true))?;
    let convert = b.Mapping(|p: (u16, i32)| Reading(p.0, p.1), |r: Reading| (r.sensor, r.value));
    let row = b.map_layout(fields, convert);
    let batch = b.list_layout(row, 2)?;
    let prefix = b.bytes_layout(2);
    let header = b.Layout(prefix.width, prefix.load, prefix.store);
    let message = b.pair_layout(header, batch)?;
    let data = b.write_layout(message, (b"RV", [Reading(258u16, -2i32), Reading(3u16, 4i32)]))?;
    let part = b.read_layout(b.reader(data), message)?;
    b.finish(part.rest)?;
    ok(part.value.1[0])
}

fn main() -> result<unit> {
    let ok(item) = packet() else { return err("packet"); };
    print(f"{item.sensor} {item.value}");
    ok(())
}
```

```text
258 -2
```

### `binary.Layout`

Describe a fixed byte width with owned load and store functions. A loader receives a bounded reader and must consume the entire region. A store function returns exactly the declared number of bytes. Prefer a field layout or a combination of layouts for ordinary records.

### `binary.bytes_layout`

Represent exactly the requested number of bytes. Use this for fixed tags, reserved areas and explicitly sized padding.

### `binary.pair_layout`

Place the left field immediately before the right field and work with a tuple of their values. A combined width that exceeds `int` reports `overflow`.

### `binary.list_layout`

Repeat a layout a fixed number of times without a length prefix. An overflowing width or a nonempty list of zero-width items is invalid. Writing a different number of items reports `count`.

### `binary.Mapping`

Provide two inverse functions between wire values and application values. The first unpacks a wire value and the second packs an application value.

### `binary.map_layout`

Apply a [mapping](../api-types.md#binarymapping) to a layout without changing its width, field order or encoding.

### `binary.read_layout`

Read one value at the reader's current position. The returned `rest` keeps the outer reader's original limit. An incomplete region reports `short`. A loader that leaves bytes in its region reports `layout`.

### `binary.write_layout`

Encode one value. A store function returning the wrong number of bytes reports `layout`.

## Feed chunks to a decoder

A [decoder](../api-types.md#binarydecoder) accepts one chunk at a time. Read `items` after every call to `feed`. Each call replaces that list with the values just completed. Give `finish_stream` the final decoder at end of input to catch a partial prefix or payload.

```rustv
use std binary as b;
use std bytes;

fn main() -> result<unit> {
    let ok(initial) = b.decoder(b.u16_layout(true)) else { return err("width"); };
    let first = b.feed(initial, hex"01");
    let part = first.pending;
    let saved = b.Pending(part.offset, part.shift, part.size, part.filled, part.parts, part.error);
    let resume = b.Decoder(first.width, first.limit, first.load, saved, first.items);
    let last = b.feed(resume, hex"000200");
    if is_err(b.finish_stream(last)) { return err("records"); }
    print(f"{last.items[0]} {last.items[1]}");
    let mut frames = b.frame_decoder(12);
    frames = b.feed(frames, hex"0372");
    frames = b.feed(frames, b"ed");
    if is_err(b.finish_stream(frames)) { return err("frames"); }
    print(bytes.utf8_lossy(frames.items[0]));
    ok(())
}
```

```text
1 2
red
```

### `binary.decoder`

Start a stream of fixed-width values with a given layout. A width of zero returns `width` because each value must consume input.

### `binary.frame_decoder`

Start a stream of length-prefixed byte buffers compatible with `pack_frame`. The limit applies to each payload. Empty frames are valid. Prefixes must be canonical unsigned LEB128.

### `binary.feed`

Consume a chunk and return the updated decoder. Partial data stays in [pending state](../api-types.md#binarypending). Completed items before an error remain available in that call's output. Inspect `pending.error` before continuing. A failed decoder keeps the first error and stops accepting input. Start a new decoder to process a different stream.

### `binary.finish_stream`

Report the first stream error or `short` at the first missing byte if a record, frame or prefix is incomplete. Error offsets count bytes from the start of the stream across all chunks.

### `binary.Pending`

Restore an unchanged pending state. Keep the absolute offset, prefix shift, size, filled count, fragments and first error together. Ordinary code can save the decoder itself.

### `binary.Decoder`

Restore a complete decoder from a snapshot, keeping its pending state with its original width, limit and loader. Use `decoder` or `frame_decoder` to start a new stream.
