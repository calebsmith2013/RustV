# TOML values

[values.rv](values.rv) adapts platform index limits and double-precision
formatting to the [document parser](../../../core/toml/README.md).
The parser and Playground use the [JSON node constructors](../json/nodes.rv)
to preserve integers, arrays and objects without a text round trip.
The [typed binding](../toml_binding.rs) handles record conversions in
the direct SDK.

Read the [TOML guide](../../../docs/api/toml.md) or run
`python3 tools/contracts.py stdlib.toml` from the top of a built checkout.
