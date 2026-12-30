# Native record traits

This adapter supports the native records shipped with RustV. The
[signature generator](../../core/runtime/record_signatures.rv) defines
the scalar channels, integer conversions, tuple arities and forwarding
macro. The [build entry](../../tools/record_build.rv) runs on the build
host. [Record limits](../../core/runtime/record_limits.rv) bound initial
allocations from size hints and format diagnostics.

The [Rust host interface](lib.rv) supplies generic traits, borrowed slices
and access to native collections. The device tests cover primitive values,
fixed arrays, tuples through arity 16, options, results, sequences, maps
and shared pointers. [Writer tests](../../tests/contracts/record_channels.rv)
check the channel choices. [Reader tests](../../tests/contracts/record_access.rv)
check the lifetime, numeric and error paths.

Use the SDK's [record imports](../record_api/README.md) with its
[derives](../record_macros/README.md) and [JSON host](../json_host/README.md).
Native projects needing other upstream implementations, private traits
or a separate dependency graph should keep their own matching versions
of Serde and their chosen format.
