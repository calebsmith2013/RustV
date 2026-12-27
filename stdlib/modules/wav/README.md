# Read and encode WAV audio

[The native RustV adapter](adapter.rv) moves blocking file access and PCM conversion to workers. It checks exact read lengths and drains ignored chunks without allocating the size of the chunk. The playback reader supplies interleaved samples to the [audio worker](../../audio/README.md) in blocks.

[The WAV implementation](../../../core/wav/README.md) checks formats and sizes. See [the WAV guide](../../../docs/api/wav.md), [buffer and file tests](../../../tests/contracts/stdlib/wav.rv) and [playback tests](../../../tests/contracts/stdlib/pcm_output.rv).
