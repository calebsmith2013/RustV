# SDL integration

Use `use std sdl;` for pixel transforms, input, audio and byte buffers. This directory contains RustV adapters and shared rendering routines. The [SDL source mirror](../../stdlib/sdl/README.md) and [pinned project](../../stdlib/rustv-sdl/) have separate ownership.

[API guide](../../docs/api/sdl.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Split an axis and label a button | `sdl.gamepad_label`, `sdl.gamepad_value` |
| Reduce a sprite to a palette | `sdl.closest`, `sdl.quantize`, `sdl.flip` |
| Convert packed pixel layouts | `sdl.pack`, `sdl.unpack` |
| Transfer a strip of pixels | `sdl.pixel_spec`, `sdl.pixel_bytes`, `sdl.encode_pixels` |
| Patch a row | `sdl.pixel_pitch`, `sdl.pack_rows`, `sdl.update_pixels` |
| Convert color channels and brightness | `sdl.srgb_to_linear`, `sdl.srgb_from_linear`, `sdl.pq_from_nits` |
| Replay a sequence of die rolls | `sdl.roll` |
| Check byte buffers | `sdl.crc16`, `sdl.crc32`, `sdl.murmur3` |
| Pack a game checkpoint | `sdl.writer`, `sdl.memory`, `sdl.stream_size` |
| Save and inspect a WAV | `sdl.load_wav`, `sdl.save_wav` |
| Convert an audio clip | `sdl.audio_spec`, `sdl.convert_audio`, `sdl.audio_frames` |
| Convert a recording as it arrives | `sdl.audio_stream`, `sdl.push_audio`, `sdl.finish_audio` |
| Mix two buffers | `sdl.mix` |
| Rotate image pixels | `sdl.rotate` |
| Draw a corner once | `sdl.surface`, `sdl.point`, `sdl.rect` |
| Paint a triangle from three colors | `sdl.vertex`, `sdl.geometry` |
| Tint a cropped copy | `sdl.blit`, `sdl.blit_region` |
| Swap a palette | `sdl.index_spec`, `sdl.index_bytes`, `sdl.pack_indices` |
| Measure a recording across midnight | `sdl.date`, `sdl.day_info`, `sdl.timestamp` |

## Source files

[`ink.rv`](ink.rv) [`mesh.rv`](mesh.rv) [`sdl_audio.rv`](sdl_audio.rv) [`sdl_audio_frames.rv`](sdl_audio_frames.rv) [`sdl_audio_stream.rv`](sdl_audio_stream.rv) [View all sources](.)

The [RustV adapters](../../stdlib/modules/sdl/README.md) link the same implementation to native programs, compiled games and the Playground.

## Tests

[`stdlib.sdl`](../../tests/contracts/stdlib/sdl.rv) · [`stdlib.sdl_drawing`](../../tests/contracts/stdlib/sdl_drawing.rv) · [`stdlib.sdl_stream`](../../tests/contracts/stdlib/sdl_stream.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.sdl stdlib.sdl_drawing stdlib.sdl_stream --stage 2
```
