# Compute BLAKE3 hashes and file checksums

A BLAKE3 state is an immutable snapshot. Bind the returned state after every update. Branch from a shared prefix to hash related inputs, or hash a reader or a stable file. See the [checksum CLI](../cli.md#hash-a-stream). For formats that specify CRC-32 or Adler-32, [check a stream in chunks](#check-a-compressed-stream). Use [`std crc`](crc.md) for other CRC widths and parameters.

In-memory operations work on native targets, compiled WebAssembly and the playground. Readers, file access and worker pools require a native target.

The [standalone command SDK](../toolchain.md#build-a-standalone-command-sdk) includes the digest, checksum, reader and file APIs. Use the full native SDK or the [Linux service SDK](../toolchain.md#build-a-linux-service-sdk) for `hash.equal`, which calls the comparison provider.

## Hash a message in pieces

Feeding `ab` and `c` in sequence produces the same digest as hashing `abc` at once. Read four bytes of extended output for a short display label, then compare the complete digests.

```rustv playground
use std hash;
use std encoding;

fn main() -> result<unit> {
    let prefix = hash.update(hash.blake3(), b"ab");
    let state = hash.update(prefix, b"c");
    let single = hash.update(hash.blake3(), b"abc");
    print(encoding.hex(hash.output(state, 0, 4)?)); // 6437b3ac
    if hash.equal(hash.digest(state), hash.digest(single)) {
        print("same digest");
    }
    return ok(());
}
```

```text
6437b3ac
same digest
```

Read just the last two bytes of the displayed prefix with `hash.output(state, 2, 2)`. The label becomes `b3ac`. The full digest comparison still succeeds because reading a slice leaves the state intact.

### `hash.blake3`

Initialize a fresh unkeyed BLAKE3 state. Finalizing this state immediately gives the digest of the empty message.

### `hash.update`

Feed the next bytes into the hash and return the updated state. An earlier state can be reused to hash a different suffix.

### `hash.digest`

Finalize a state as a 32-byte BLAKE3 digest. Encode the result with `encoding.hex` for a 64-character display value.

### `hash.output`

Read `length` bytes of BLAKE3 extended output starting at byte `offset`. A single request above 16 MiB returns an error. Offset zero and length 32 give the standard digest.

### `hash.equal`

Compare two complete byte buffers for equality. Equal-length contents are compared in constant time. Buffers of different lengths compare unequal.

## Separate derived and keyed states

Give each purpose its own stable context string. This demonstration derives 32 bytes from sample material and passes them into a fresh keyed state. The material here is public test data.

```rustv playground
use std hash;
use std encoding;

fn main() -> result<unit> {
    let seed = hash.derive_key("RustV manual 2026 demo");
    let key = hash.digest(hash.update(seed, b"example material"));
    let state = hash.keyed(key)?;
    print(encoding.hex(hash.digest(hash.update(state, b"message"))));
    return ok(());
}
```

```text
49be3f7e9e71daa4533eb3b25399ff4181fc8c595ff1ab816addf820c743f281
```

### `hash.derive_key`

Start BLAKE3 in key-derivation mode with a context string. Feed the input material with `hash.update` and extract the derived bytes with `hash.digest` or `hash.output`.

### `hash.keyed`

Start a keyed BLAKE3 state from exactly 32 bytes. Any other key length returns an error.

## Compare a reader with a file hashed in parallel

Use an existing `input.dat` file that will stay unchanged during both reads. Reuse a pool across files. Streaming is also suitable for an input whose length is unknown.

```rustv
use std hash;
use std io;

fn main() -> result<unit> {
    let file = path("input.dat");
    let streamed = hash.read(hash.blake3(), io.open(file)?)?;
    let workers = hash.pool(2)?;
    let mapped = hash.mapped(hash.blake3(), file, workers)?;
    if hash.equal(hash.digest(streamed), hash.digest(mapped)) { print("match"); }
    return ok(());
}
```

### `hash.read`

Consume a binary reader from its current position to EOF and return the updated hash state. An interrupted read retries on the same page. Other errors propagate and the reader position advances.

### `hash.pool`

Create a reusable parallel hashing pool. Zero requests the available CPU count or one worker if the count is unknown. Unsupported thread counts and pool creation failures return errors.

### `hash.mapped`

Hash a file using the supplied worker pool and return the updated state. `mapped` now reads bounded blocks. Workers hash independent 64 KiB batches. Each call keeps at most one batch per worker in flight and joins them in file order. Keep the source unchanged while it is being read. File access errors propagate.

## Check a compressed stream

Check the bytes of `123456789` with CRC-32 and `Wikipedia` with Adler-32. Feed each message in two chunks, passing the first result into the next call. Each checksum fits in 32 bits and comes back as an `int`.

```rustv playground
use std hash;

fn main() {
    let prefix = hash.crc32(b"1234");
    let full = hash.crc32_append(prefix, b"56789");
    if full == 0xcbf43926 { print("CRC-32 matched"); }
    if hash.adler32_append(hash.adler32(b"Wiki"), b"pedia") == 0x11e60398 {
        print("Adler-32 matched");
    }
}
```

```text
CRC-32 matched
Adler-32 matched
```

Move the split by changing `b"1234"` and `b"56789"` to `b"12"` and `b"3456789"`. Both lines still print because the bytes arrive in the same order. Now change the last digit to `0`. Only the Adler-32 line should remain.

### `hash.crc32`

Calculate the IEEE CRC-32 of a byte buffer, as used by gzip, PNG and ZIP. An empty buffer gives zero.

### `hash.crc32_append`

Continue an IEEE CRC-32 from its previous result and a new byte buffer. Pass zero for the first chunk.

### `hash.adler32`

Calculate the Adler-32 used in zlib streams. An empty buffer gives one.

### `hash.adler32_append`

Continue an Adler-32 from its previous result and a new byte buffer. Pass one for the first chunk.
