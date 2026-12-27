# Device playback

[The native RustV output wrapper](lib.rv) validates sample rates, channel
counts, slot indices and complete frames. `submit` returns a sample count.
Zero means the slot is busy. Once `drain` starts the stream accepts no
more writes. Only the driver talks to the operating system.

| Driver | What to look for |
| --- | --- |
| [ALSA](alsa.rv) | Nonblocking interleaved writes, recovery and pending drains |
| [Audio Queue](audio_queue.rv) | Buffer ownership across callbacks and queue shutdown |
| [WaveOut](wave_out.rv) | Header preparation, completion and release |
| [Fallback](unavailable.rv) | A clear error on unsupported targets |

Run `make check-audio-device` to link the host driver and exercise the
[driver tests](../../tests/contracts/pcm_drivers.rv). Linux uses a
[private null sink](../../tests/programs/media/alsa.conf). For a packaged
SDK run `python3 tests/library/audio_device.py build/kit`. To check every
driver against simulated operating system calls and verify the
[playback worker](../audio/README.md), run the
[generated trials](../../docs/contract-tests.md#check-stream-and-filter-bounds).
