# Shared record types

These adapters provide host traits, extra methods or representations
shared by the native and synchronous runtimes. See [iterators](iter_types.rv),
[sequences](seq_types.rv), [statistics](stats_types.rv), [streams](streams_types.rv)
and [text views](text_types.rv).

The [iterator](iter.rv), [sequence](seq.rv) and [stream](streams.rv)
adapters load the generated RustV functions alongside their types.
The [bootstrap guide](../../../bootstrap/values/README.md) lists the checks
for definitions that also run in synchronous programs.

For an ordinary RustV record, keep its fields in [core](../../../core/README.md).
The [compiler](../../../bootstrap/synchronous.rs) derives aliases for modules
without a special adapter from the [type catalog](../../../bootstrap/library_types.api).
The [build notes](../../../PROJECT-CONTEXT/architecture.md#embedded-standard-modules)
describe how to register a new module.

Run `python3 tools/standard_signatures.py` and
`python3 tests/stages/module_targets.py` after a type change.
