# Record derives

The optional Serde build provides `#[derive(Serialize, Deserialize)]`
through a local procedural macro. [The token bridge](lib.rv) reads
compiler tokens. [The RustV generator](../../core/runtime/record_derive.rv)
writes implementations against Serde's public traits.

The supported forms are named, unit, tuple and newtype structs and
externally tagged enums. The generator recognizes renaming, aliases,
defaults, skipping fields, conditional serialization, unknown-field
checks, borrowed references, crate paths and single-field transparent
records. Generic parameters receive a bound for the derived trait.

Use upstream Serde with your own dependencies if you need flattening,
internal or adjacent tags, untagged enums, custom field codecs, custom
bounds, specialized borrowing for `Cow`, or unusual derive syntax.
The [expansion tests](../../tests/contracts/record_expansion.rv) and
[wire comparison](../../tests/library/json_compat.py) exercise the
supported SDK cases.
