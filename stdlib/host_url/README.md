# URLs in embedded hosts

The [native RustV adapter](lib.rv) supplies the `url::Url` interface
used by Rust hosts compiled with the RustV SDK. Its [manifest](Cargo.toml)
keeps the library name `url` so the host linker can load it by the same
name as earlier SDKs. The [shared parser](../../core/url/) handles
normalization, reference resolution and serialization.

Use [the host guide](../../docs/embedded.md) for supported methods.
RustV applications can import [std url](../../docs/api/url.md) directly.
The adapter supports the host methods in the guide. It does not implement
the external crate's filesystem and form APIs.

After `make compiler-lantern`, run
`python3 tests/sdk/lantern_host.py build/lantern-local` for a native
host and `python3 tools/contracts.py stdlib.url_policy` for the shared
URL rules.
