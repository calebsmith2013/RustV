# hash

Compute BLAKE3 hashes and file checksums. Import with `use std hash;`.

[API guide](../../docs/api/hash.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Hash a message in pieces | `hash.blake3`, `hash.update`, `hash.digest` |
| Separate derived and keyed states | `hash.derive_key`, `hash.keyed` |
| Compare a reader with a file hashed in parallel | `hash.read`, `hash.pool`, `hash.mapped` |
| Check a compressed stream | `hash.crc32`, `hash.crc32_append`, `hash.adler32` |

## Source files

[`hash.rv`](hash.rv) [`blake3.rv`](blake3.rv) [`blake3_compress.rv`](blake3_compress.rv) [`blake3_files.rv`](blake3_files.rv) [`digest_blocks.rv`](digest_blocks.rv) [`hash_files.rv`](hash_files.rv) [`hash_equal.rv`](hash_equal.rv) [View all sources](.)

Both command and full builds use the same file hashing routines. The full build adds the provider comparison in `hash_equal.rv`.

The [SDK adapter](../../stdlib/modules/hash/hash.rv) links the implementation to the native runtime.

## Tests

[`stdlib.hash`](../../tests/contracts/stdlib/hash.rv) · [`stdlib.compression`](../../tests/contracts/stdlib/compression.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.hash stdlib.compression --stage 2
```
