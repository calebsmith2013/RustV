# JSON storage

The [scanner and encoder](../../../core/json/README.md) own the format.
The native adapters connect them to the SDK runtime.

- [Source buffers](source.rv) preserve byte offsets across incoming chunks. [Streams](stream.rv) decode a complete span before advancing.
- [Node constructors](nodes.rv) provide the JSON and [TOML](../toml/README.md) adapters with the same value representation.
- [Page reads](pages.rv) carry incomplete tokens across buffers. [Compressed snapshots](snapshot.rv) apply independent limits to both sides of the codec and publish after a successful sync.
- [The value model](json_model.rs), [record binding](record_binding.rs) and the [input](json_input.rs) and [output](json_output.rs) compatibility adapters connect records to their host representations.

See [the JSON guide](../../../docs/api/json.md) and the [adapter index](../README.md).
Run `python3 tools/contracts.py stdlib.json stdlib.json_limits stdlib.json_roundtrip stdlib.state_files`
from the top of a built checkout.
