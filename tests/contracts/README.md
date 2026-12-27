# Function contracts

Run `python3 tools/contracts.py --list` for the inventory or `make test-lab`
to search by function. Each suite uses the runner's seed and replay
conventions. See [the contract guide](../../docs/contract-tests.md)
for examples, property trials and interpretation of incomplete coverage.

The [replay fixture](replay_fixture.rv) runs the standalone scheduler with
its own virtual clock under the [replay contract](stdlib/replay_dispatch.rv).
It checks queue order, duplicate wakes, cancelled timers and nested clocks.

The [socket fixture](socket_fixture.rv) checks partial writes and read
cancellation through split and joined streams. [Generated inputs](stdlib/socket_io.rv)
include empty slices and capacities smaller than the offered data.

The [PCM output suite](stdlib/pcm_output.rv) uses a
[playback worker](pcm_fixture.rv), [capture device](pcm_device.rv) and
[stream selection](pcm_stream.rv). The [driver checks](pcm_drivers.rv)
simulate Windows and Apple completion callbacks. The [ALSA fixture](pcm_alsa.rv)
supplies partial writes, errors and recovery. Only the separate device
test library can call these native interfaces.

The [local TLS peer](tls_peer.rv) runs only with `stdlib.net_tls`. It uses
the SDK's TLS library, a disposable certificate from the OpenSSL command
and a loopback listener. It exits when the test runner closes its input.

The [Parquet fixture](parquet_fixture.rv) checks typed record copies through
the SDK. [Writer tests](parquet_partial.rv) run separately with
`make check-parquet-host` to interrupt writes to an in-memory stream.

| Group | What it checks |
| --- | --- |
| [Compiler](compiler/README.md) | Named passes and their decision paths |
| [Language](language/README.md) | Executable language semantics |
| [Standard library](stdlib/README.md) | Public calls and shared library helpers |
| [Kernel](kernel/README.md) | Native, device, media and SDL routines |
| [Lantern](lantern/README.md) | Game state and engine calculations |

The [codec fixture](codec_fixture.rv) links the same native adapters
as Parquet. Its [generated input suite](stdlib/codec_streams.rv)
checks page and stream behavior separately from the kernel tests.

The [runner tests](../contract_runner.py) exercise attribution, snapshots
and coverage. Keep the [reviewed checks](../../tools/test_lab/checks.tsv)
aligned with the specific assertions they describe.
