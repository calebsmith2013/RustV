# Publish a compressed archive

[The native RustV adapter](adapter.rv) opens a temporary file next to the destination, writes members through a shared handle and finishes the Zstandard stream before replacement. An append failure discards the temporary file for every alias of the writer. A successful finish closes the writer for all aliases.

[The tar implementation](../../../core/archive/README.md) prepares each member before publication. See [the caller guide](../../../docs/api/archive.md) for modes, names and links. The [archive trials](../../../tests/contracts/stdlib/archive.rv) cover existing destinations, failed members and repeated closes.
