# Random input

Operating system entropy, deterministic generators and stream state connect
[the RustV random sources](../../../core/random/README.md) to the native SDK.

- [Worker-backed input and stream creation](adapter.rv)
- [System input](entropy.rv) and [the Darwin reader](getentropy.rv)
- [`seeded.rv`](seeded.rv)
- [`random_stream.rv`](random_stream.rv)

See [the random API](../../../docs/api/random.md) for caller-visible
behavior and [the adapter index](../README.md) for shared build inputs.
