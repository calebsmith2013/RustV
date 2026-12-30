# Digest adapters

Stream hashing and file input connect
[the RustV hash sources](../../../core/hash/README.md) to the native SDK.

The standalone SDK includes file input and the hash state. `hash.equal` requires the provider in the full native SDK.

- [Native comparison](hash_compare.rv) calls the SDK's AWS-LC provider. Both `hash.equal` and [HMAC verification](auth.rv) use this entry on native targets. The [web comparison loop](../../../core/hash/hash_equal.rv) visits all words and tail bytes of equal-length inputs. Treat lengths as public.
- [hash.rv](hash.rv) exposes checksums and immutable BLAKE3 state.
- [crypto.rv](crypto.rv) passes random, encryption and signature operations to the native provider.
- [auth.rv](auth.rv) connects both native and browser builds to the same RustV HMAC and HKDF functions.
- [digest_stream.rv](digest_stream.rv) and [sha256_stream.rv](sha256_stream.rv) accept incremental writes. The importer also needs a [checked bootstrap copy](../../../bootstrap/values/).
- [hash_files.rv](hash_files.rv) runs file hashing on a worker pool and commits completed chunks in file order.

See [the hash API](../../../docs/api/hash.md) for caller-visible
behavior and [the adapter index](../README.md) for shared build inputs.
