# JSON storage

The [scanner and encoder](../../../core/json/README.md) own the format.
[The module root](adapter.rv) connects the scanner and [API](api.rv) in
the native SDK, standalone commands and compiled web programs. The
Playground shares the [dynamic model](model.rv).

- [Source buffers](source.rv) preserve byte offsets across incoming chunks. [Streams](stream.rv) decode a complete span before advancing.
- [Node constructors](nodes.rv) provide the JSON and [TOML](../toml/README.md) adapters with the same value representation.
- [Page reads](pages.rv) carry incomplete tokens across buffers. [Compressed snapshots](snapshot.rv) apply independent limits to both sides of the codec and publish after a successful sync.
- [Typed reads](typed.rv) bind a source span or subtree. [Value conversion](value.rv) connects the scanner and encoder.
- [Direct records](record_binding.rv) use [collections](record_collections.rv) and [snapshot pages](record_pages.rv) without Serde.
- Host compatibility uses [record fields](record_field.rv), [ordered values](record_values.rv), [tree visits](tree.rv), [value traits](serde.rv) and [error paths](events.rv). [Input](input.rv) and [output](output.rv) stream records.
- [Replay types](replay.rv) carry Lantern input between the SDK and browser.

See [the JSON guide](../../../docs/api/json.md) and the [adapter index](../README.md).
Run `python3 tools/contracts.py stdlib.json stdlib.json_limits stdlib.json_roundtrip stdlib.state_files`
from the top of a built checkout.
