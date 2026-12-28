# Convert text, bytes and digests

Choose a representation at the edge of your program. Keep raw data as [bytes](bytes.md) between conversions. For incremental BLAKE3 digests, see [hashing streams](hash.md).

[Synchronous modules](../embedded.md#scope) can use the UTF-8, UTF-16, integer, hexadecimal and Base64 conversions. Digests and authenticated decryption require other targets.

The [standalone command SDK](../toolchain.md#build-a-standalone-command-sdk)
also supports digests. Use the full SDK or the [Linux service SDK](../toolchain.md#build-a-linux-service-sdk)
for `encoding.open_aes256_gcm`.

## Send text through a binary field

Encode text as UTF-8 before turning the bytes into Base64 or hexadecimal. Both paths below round-trip the same non-ASCII value. The printed hex strings differ only in letter case.

```rustv playground
use std encoding;

fn main() -> result<unit> {
    let data = encoding.bytes("café");
    let field = encoding.base64(data);
    print(encoding.text(encoding.decode64(field)?)?);
    let lower = encoding.hex(data);
    print(lower);
    print(encoding.hex_upper(encoding.unhex(lower)?));
    return ok(());
}
```

```text
café
636166c3a9
636166C3A9
```

Replace `café` with `cafe`. The last two lines now agree on `63616665`. A plain `e` occupies one UTF-8 byte (`65` in hexadecimal), while `é` occupies two (`c3 a9`).

### `encoding.bytes`

Encode a text value as a UTF-8 byte buffer. The result has no added terminator.

### `encoding.text`

Decode a buffer as UTF-8. Invalid sequences return an error. Use `bytes.utf8_lossy` to display a best-effort preview instead.

### `encoding.base64`

Encode arbitrary bytes with the standard Base64 alphabet and padding. The result contains no line wrapping.

### `encoding.decode64`

Decode standard Base64 into bytes. Invalid alphabet characters, whitespace or incorrect padding return an error.

### `encoding.hex`

Encode each byte as two lowercase hexadecimal digits. Leading zeroes are preserved, so `hex"00af"` becomes `"00af"`.

### `encoding.hex_upper`

Format a buffer with two uppercase hexadecimal digits per byte, preserving leading zeroes.

### `encoding.unhex`

Decode pairs of case-insensitive hexadecimal digits. An odd length, a prefix like `0x` or any non-hex character produces an error.

## Decode a legacy record

The first two pairs below represent `AB` in little-endian UTF-16. The output budget is counted in UTF-8 bytes. Compare the hex spelling of an integer with its fixed-width encoding on disk.

```rustv playground
use std encoding;

fn main() {
    if let some(name) = encoding.decode_utf16(hex"41004200", true, 2) {
        print(name);
    }
    print(encoding.hex_int(258));
    print(encoding.hex(encoding.u64_le(258)));
}
```

```text
AB
102
0201000000000000
```

Try `encoding.decode_utf16(hex"d83dde42", false, 4)` for `🙂` in
big-endian order. With a limit of three UTF-8 bytes the result is
`none()`. The complete character needs four bytes.

### `encoding.decode_utf16`

Decode complete UTF-16 pairs with `little` set for little-endian order. A byte-order mark stays in the text. Odd byte counts, unpaired surrogates or exceeding the UTF-8 byte limit yield `none()`.

### `encoding.hex_int`

Write an unsigned integer in lowercase hexadecimal without padding or a prefix. Zero becomes `"0"`.

### `encoding.u64_le`

Serialize an unsigned integer as exactly eight bytes, least significant byte first.

## Pack a score and a color

A five-byte badge stores a two-byte score, least significant byte first,
then an RGB color, most significant byte first. Change the score to
`65536` to try writing a number that takes one more byte.

In [Sky Parade](../lantern-sketch.md#send-a-light-show), the same
operations turn a light's position and color into a code you can share.

```rustv playground
use std bytes;
use std encoding as bin;

fn main() -> result<unit> {
    let score = bin.uint_le(1250, 2)?;
    let ink = bin.uint_be(0x5fc8b1, 3)?;
    let badge = bytes.concat(score, ink);
    print(bin.hex(badge));

    let some(points) = bin.read_uint_le(badge, 0, 2) else { return err("missing score"); };
    let some(rgb) = bin.read_uint_be(badge, 2, 3) else { return err("missing color"); };
    print(f"{points} points in #{rgb:06X}");
    ok(())
}
```

```text
e2045fc8b1
1250 points in #5FC8B1
```

Use `math.bits` and `math.from_bits` for four-byte floating-point fields.
For an eight-byte `i64`, pair `math.i64_bits` with `math.i64_from_bits`.
The [math guide](math.md) covers these conversions.

### `encoding.uint_le`

Write an unsigned value in one through eight bytes, least significant byte
first. An invalid width or a value that needs more space returns an error.
For a fixed eight-byte field, `encoding.u64_le` always succeeds.

### `encoding.uint_be`

Write the most significant byte first, padding on the left with zeroes.
The same width and overflow checks apply. A width of three works for RGB.

### `encoding.read_uint_le`

Read an unsigned field at a zero-based byte offset, least significant byte
first. Return `none()` for widths outside 1 through 8 or if the entire field
does not fit in the buffer. The offset can be unaligned.

### `encoding.read_uint_be`

Read the most significant byte first. A successful read returns
`some(value)`. Invalid offsets, short fields and invalid widths return
`none()`, including on 32-bit WebAssembly.

## Compare two digest formats

The same input always produces the same lowercase text in each format. For `abc`, the SHA-1 digest begins with `a9993e` and the SHA-256 digest begins with `ba7816`.

```rustv playground
use std encoding;

fn main() {
    print(encoding.sha1(b"abc"));
    print(encoding.sha256(b"abc"));
}
```

```text
a9993e364706816aba3e25717850c26c9cd0d89d
ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
```

### `encoding.sha1`

Return the 40 lowercase hexadecimal characters of a SHA-1 digest. This format is useful when comparing existing object identifiers.

### `encoding.sha256`

Return the SHA-256 digest of one buffer as 64 lowercase hexadecimal characters.

## Hash separate buffers in order

The parts variants feed buffers into one digest without joining them first. Include your own separator when the boundaries between fields should affect the digest.

```rustv
use std encoding;

fn main() {
    let parts = [b"ab", b"c"];
    print(encoding.sha1_parts(parts));
    print(encoding.sha256_parts(parts));
    print(int_text(encoding.sha1_bucket("abc", 16)));
}
```

### `encoding.sha1_parts`

Compute one SHA-1 digest over the concatenation of all parts in list order. The empty list gives the digest of empty input.

### `encoding.sha256_parts`

Compute one SHA-256 digest over successive byte buffers, adding no length markers or separators. The result is lowercase hex.

### `encoding.sha1_bucket`

Hash the UTF-8 text with SHA-1, read the first two digest bytes as a big-endian integer and reduce it modulo `dimensions`. A zero dimension count returns zero.

## Open an authenticated message

The sealed buffer must end with its 16-byte authentication tag. This known test vector uses an all-zero key and nonce with empty plaintext and empty associated data. The program prints zero. Changing any tag byte produces an authentication error.

```rustv
use std encoding;
use std bytes;

fn main() -> result<unit> {
    let key = hex"0000000000000000000000000000000000000000000000000000000000000000";
    let nonce = hex"000000000000000000000000";
    let sealed = hex"530f8afbc74536b9a963b4f1c4cb738b";
    let plain = encoding.open_aes256_gcm(key, nonce, sealed, b"")?;
    print(int_text(bytes.len(plain)));
    return ok(());
}
```

### `encoding.open_aes256_gcm`

Authenticate and decrypt AES-256-GCM ciphertext using a 32-byte key and 12-byte nonce. Supply the original associated data separately. Invalid lengths or a failed tag check return an error without plaintext. To create a compatible message, use [`crypto.seal`](crypto.md#seal-a-message).
