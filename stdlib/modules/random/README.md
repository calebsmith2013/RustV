# Random input

Operating system entropy, deterministic generators and stream state connect
[the RustV random sources](../../../core/random/README.md) to the native SDK.

- [System input](entropy.rv) and [the Darwin reader](getentropy.rv)
- [`seeded.rs`](seeded.rs)
- [`random_stream.rs`](random_stream.rs)

See [the random API](../../../docs/api/random.md) for caller-visible
behavior and [the adapter index](../README.md) for shared build inputs.
