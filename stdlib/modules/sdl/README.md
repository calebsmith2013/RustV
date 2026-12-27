# SDL data adapters

The native SDK, Playground and compiled Lantern games use the same RustV
native modules. The [portable functions](../../../core/sdl/README.md)
provide the [public SDL API](../../../docs/api/sdl.md) and share the
pinned RustV-SDL code for pixel, stream and audio operations.

| Source | Responsibility |
| --- | --- |
| [adapter.rv](adapter.rv) | Lend pixels and buffers, dispatch background work and expose public calls |
| [stream.rv](stream.rv) | Keep cursor updates and storage together across copies of an in-memory file |
| [bitmap.rv](bitmap.rv) | Read and write bitmap image data |
| [index.rv](index.rv) | Expand palette indices to RGBA bytes or packed ARGB pixels |
| [mesh.rv](mesh.rv) | Validate vertex data, draw triangles and convert pixel order |
| [stamp.rv](stamp.rv) | Apply clipping and copy the visible sprite region |
| [audio_stream.rv](audio_stream.rv) | Commit sample conversions to the stream while holding the writer lock |
| [wave.rv](wave.rv) | Limit allocations and exchange WAVE files with the slice codec |

`make compiler` generates `build/sdl_host_*.rs`. Edit the RustV files in
this folder. Run `make check-bootstrap` to compare the generated adapters
between stages. The [standard module guide](../README.md) covers native
build inputs and the [SDL guide](../../../docs/sdl.md) covers the SDK.
