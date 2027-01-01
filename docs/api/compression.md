# Compress and expand byte buffers

Use `std compression` for a response body, snapshot or data block in a
native or compiled web program. Start from bytes. Convert text with
[encoding.bytes](encoding.md#send-text-through-a-binary-field) and convert back after decoding.

Choose an output limit from the application protocol. All decoders
return an error if the decoded bytes would exceed it. A limit of zero
accepts a valid encoding of empty data. The input to an encoder and the
decoder's output limit can each be at most 64 MiB. A decoder accepts up to
80 MiB of encoded input. The [playground](../playground.md) has a smaller
128 KiB limit on byte buffers and decoder budgets.

## Write and read gzip members

A log can grow by appending gzip members. Pass the combined response
body to one decode call and set the maximum size for the entire response.

```rustv playground
use std bytes;
use std compression;
use std encoding;

fn main() -> result<unit> {
    let first = compression.gzip(b"item,", 6)?;
    let last = compression.gzip(b"count", 6)?;
    let body = bytes.concat(first, last);
    print(encoding.text(compression.gunzip(body, 10)?)?);
    print(f"{is_err(compression.gunzip(body, 9))}");
    ok(())
}
```

```text
item,count
true
```

### `compression.gzip`

Write one gzip member with a deterministic header, CRC32 and uncompressed
length. Choose a level from 0 through 9. Level 0 stores uncompressed blocks.
For the existing worker interface see [the gzip SDK package](gzip.md).

### `compression.gunzip`

Decode consecutive members, checking their headers, trailers and checksums.
Reject truncated input and trailing garbage. An error discards all decoded
bytes, including earlier members.

## Send one raw DEFLATE stream

Choose raw DEFLATE when a protocol supplies its own framing. The caller
must know the encoded length and provide any integrity checks the protocol
requires. Use the gzip functions for a body with a gzip header and trailer.

```rustv playground
use std bytes;
use std compression;
use std encoding;

fn main() -> result<unit> {
    let stream = compression.deflate(b"route=west", 6)?;
    print(encoding.text(compression.inflate(stream, 10)?)?);
    let extra = bytes.concat(stream, hex"00");
    print(f"{is_err(compression.inflate(extra, 10))}");
    ok(())
}
```

```text
route=west
true
```

### `compression.deflate`

Write one stream using stored blocks at level 0 or compression levels
1 through 9. The result omits the gzip and zlib headers and trailers.

### `compression.inflate`

Decode stored, fixed and dynamic blocks up to the final block. Reject
truncated streams, trailing bytes, a second stream and output beyond the
byte limit. An empty message still requires a complete encoded stream.

## Store a raw Snappy block

Use a raw block when the surrounding format already records the compressed
length, as in a [Parquet](parquet.md) page. This format starts with the
uncompressed length and has no stream header or checksum.

```rustv playground
use std compression;
use std encoding;

fn main() -> result<unit> {
    let block = compression.snappy(b"row|row|row")?;
    let declared = compression.snappy_size(block)?;
    print(f"{declared} bytes");
    print(encoding.text(compression.unsnappy(block, 64)?)?);
    ok(())
}
```

```text
11 bytes
row|row|row
```

### `compression.snappy`

Write a length prefix and one raw Snappy block. The encoder can fall back
to a literal when the available matches would make the block larger.

### `compression.snappy_size`

Inspect the first variable-length unsigned 32-bit integer. A valid prefix
can describe a malformed or incomplete payload. Keep the application's
output limit independent of this hint.

### `compression.unsnappy`

Read exactly one raw block. Reject invalid lengths, impossible copy
offsets, output past the byte budget and unused data after the block.

## Join Zstandard frames

A frame can declare a content size or omit it. For a stream of frames,
the first header describes just one frame. The decoder tracks the actual
output across all frames and ignores skippable metadata.

```rustv playground
use std bytes;
use std compression;
use std encoding;

fn main() -> result<unit> {
    let left = compression.zstd(b"red", 1)?;
    let right = compression.zstd(b"wood", 3)?;
    let data = bytes.concat(left, right);
    let size = compression.zstd_frame_size(data)?;
    print(f"{size == some(3)}");
    print(encoding.text(compression.unzstd(data, 7)?)?);
    ok(())
}
```

```text
true
redwood
```

### `compression.zstd`

Write a dictionary-free frame containing the original size. Level 1 uses
the first match. Levels 2 and 3 use the same lookahead to find a better
match at the next byte. Other levels return an error.

### `compression.zstd_frame_size`

Read the header of the first frame. Return `some(size)` for a declared
size, `some(0)` for a skippable frame and `none()` for an omitted size.
The header alone cannot tell whether the payload is complete or decodable.

### `compression.unzstd`

Decode an entire sequence of dictionary-free frames with independent
histories. Verify checksums when present. A skipped frame consumes input
and contributes zero bytes to the output. Reject incomplete data, invalid
blocks and frames requiring an external dictionary.

## Exchange XZ files

A stored or compressed LZMA2 chunk belongs to one block. This example
reads two complete streams together. The output limit covers both.

```rustv playground
use std bytes;
use std compression;
use std encoding;

fn main() -> result<unit> {
    let first = compression.xz(b"red ")?;
    let second = compression.xz(b"green")?;
    let file = bytes.concat(first, second);
    print(encoding.text(compression.unxz(file, 9)?)?);
    print(f"{is_err(compression.unxz(file, 8))}");
    ok(())
}
```

```text
red green
true
```

### `compression.xz`

Write one deterministic XZ stream with a CRC64 data check. The encoder
restarts its 64 KiB dictionary at each chunk and stores a chunk when
compression would increase its size. It accepts empty input.

### `compression.unxz`

Decode complete XZ streams with a single LZMA2 filter per block. The
reader checks headers, index entries, stream footers and block checks
(none, CRC32 or CRC64). Four-byte stream padding and concatenated streams
are supported. A damaged stream, unsupported filter chain or check,
trailing garbage or output beyond the supplied byte limit returns an
error. The result contains no partial output. Raw LZMA and .lzma files
use different framing.
