# Advance a shared XML cursor

[The native RustV adapter](adapter.rv) keeps one file and parser position per stream. Each call advances a single event on a worker. Aliases take turns under the same lock, including when a delimiter crosses a 32 KiB block boundary. The in-memory helper uses the same [RustV parser](../../../core/xml/README.md).

See [the event guide](../../../docs/api/xml.md). The [stream tests](../../../tests/stages/xml_stream.py) check split delimiters and deep nesting. Run the [XML trials](../../../tests/contracts/stdlib/xml.rv) with `python3 tools/contracts.py stdlib.xml stdlib.xml_input`.
