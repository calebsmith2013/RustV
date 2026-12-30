# Pin projections for async libraries

[The field generator](../../core/runtime/pin_fields.rv) turns named fields
and enum variants into borrowed views. A field marked `#[pin]` stays
pinned. An ordinary field can be borrowed directly. [The token bridge](lib.rv)
handles the compiler's groups, attributes and diagnostics.

The SDK supports the named declarations used by Tokio and the web
dependencies. Use the upstream package for other macro syntax. The
generator rejects packed declarations and disallows a custom pinned
destructor with a replacement projection.

Run `python3 tools/contracts.py stdlib.pin_fields stdlib.pin_projections --stage 2`
after building the SDK. The [compiler cases](../../tests/contracts/projection_expansion.rv)
check visibility, pinning, destruction and unwinding.
