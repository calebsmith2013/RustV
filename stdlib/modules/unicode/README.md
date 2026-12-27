# Iterate Unicode text

[The native RustV adapter](adapter.rv) supplies the SDK list, view and sequence interfaces for the [Unicode algorithms](../../../core/unicode/README.md). Each iterator starts at byte zero and advances independently, even when two loops use the same sequence. Views share the original allocation.

The [text guide](../../../docs/api/unicode.md) distinguishes UTF-8 offsets, grapheme indices and terminal columns. [Unicode trials](../../../tests/contracts/stdlib/unicode.rv) cover normalization, cluster boundaries and display formatting.
