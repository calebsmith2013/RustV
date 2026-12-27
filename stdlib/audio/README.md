# Audio processing adapter

[The native worker](lib.rv) runs [the playback loop](../../core/audio/README.md)
off the calling thread, opens the WAV decoder and owns a single
[output device](../audio_device/README.md) until the last frame drains.
Its manifest forbids unsafe code. The compiler lowers this file to
`build/rustv_audio.rs` for the full SDK.

See [the playback API](../../docs/api/audio.md) for use from applications.
The [playback trial](../../tests/contracts/stdlib/pcm_output.rv) compares
a staged WAV file with bytes received through partial device writes.
