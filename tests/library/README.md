# Library integration fixtures

These drivers exercise library behavior requiring an external fixture
or a specialized host. Examples include [file streams](file_streams.py),
[Git updates](git_updates.py), [an HTTP server](http_server.py) and
[the audio backend](audio_device.py). Run `make check-audio-device` or pass
the packaged SDK path to the audio driver. Use
[the standard contracts](../contracts/stdlib/README.md) for smaller
function-level checks that run inside Test Lab.
