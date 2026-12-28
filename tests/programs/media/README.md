# Media programs

Image and color checks, filters, playback devices and host output.

- [Stamp sampling](stamp.rv) compares clipped tiles with a reference canvas. Run `make check-stamp`.
- [PNG decoding](png_decode.rv) and [GLB coordinates](glb_positions.rv) stream decoded data to the fixture checks.
- [Playback](audio_output.rv) simulates a device. [Voice comparisons](voice_parity.rv) use the same source on the host and in WebAssembly.
- [Portable pixmaps](ppm.rv) and [lighting](light_pass.rv) check image boundaries and sampling without opening a window. Run `make check-bootstrap-fixtures`.
- [`color.rv`](color.rv)
- [`filters.rv`](filters.rv)
- [`images.rv`](images.rv)
- [`alsa.conf`](alsa.conf) defines the null sink for [device tests](../../contracts/pcm_drivers.rv).

[Program index](../README.md) · [Test drivers](../../README.md)
