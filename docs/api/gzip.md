# Compress and expand gzip data

For in-memory data in native and browser programs, [`std compression`](compression.md) provides gzip, raw Snappy and Zstandard. The following SDK interface remains available for existing applications.

Import `use sdk gzip;` with the [standalone kit](../toolchain.md#use-packages-in-a-standalone-command), the standard SDK or a [portable SDK](../portable-sdk.md#extend-an-installed-sdk-offline)
prepared with `--package gzip`. Compression and decompression run on the
SDK's blocking pool. Use `await_rust` for both operations.

For reusable HTTP responses, [prepare both representations once](http.md#serve-precompressed-content) and let the handler select one for each client.

## Prepare a compressed representation

Compress UTF-8 data and verify that it expands to the original bytes.
Choose a byte limit before reading compressed data from another source.

```rustv
use sdk gzip;
use std bytes;
use std encoding;

fn main() -> result<unit> {
    let original = encoding.bytes("Hello, world!\n");
    let packed = await_rust(gzip.compress(original, 6))?;
    let plain = await_rust(gzip.decompress(packed, bytes.len(original)))?;
    if plain != original { return err("round trip failed"); }
    print(encoding.text(plain)?);
    return ok(());
}
```

### `gzip.compress`

Write one gzip member at level 0 through 9. Level 0 stores the data,
6 is the usual default and 9 spends more time on compression. The header
omits the filename and sets the modification time to zero. With the same
SDK, input and level, repeated calls produce identical output. Encoded
bytes can change between SDK versions. Compare the expanded bytes to
check that two compressed files have the same content.

### `gzip.decompress`

Expand all gzip members within a single inclusive output byte limit.
Each optional filename and comment can contain up to 65,535 bytes before
the terminating zero. The limit applies to each field separately.
Invalid headers, damaged trailers, truncated data, trailing junk and
an expansion over the limit return errors. Zero allows only empty output.
The compressed input and expanded output both reside in memory. Check the
result before using the bytes. An invalid reference to an earlier byte
can fail before the reader reaches the checksum.
