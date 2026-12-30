# Native record imports

The [Serde import module](lib.rv) gives each native SDK consumer a
common set of [serialization traits](../record_traits/README.md) and [record derives](../record_macros/README.md).
The default RustV SDK uses its own direct record interface. Build the
optional native libraries with `make check-serde-sdk`.

Use `serde::Serialize` and `serde::Deserialize` in Rust hosts. The kit
exposes public traits and supports the SDK derive syntax. It does not
expose the internal modules used by other versions of Serde's macros.
