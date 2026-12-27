# host_metrics

Read memory and CPU counters. Import with `use sdk host_metrics;`.

[API guide](../../../docs/api/host_metrics.md) · [module index](../../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Size a worker pool | `host_metrics.parallelism`, `host_metrics.logical_processors`, `host_metrics.memory` |
| Describe the processor | `host_metrics.topology` |
| Inspect a running system | `host_metrics.cpu`, `host_metrics.load`, `host_metrics.uptime` |

Check [Cargo.toml](Cargo.toml) for the package boundary and [lib.rv](lib.rv) for the implementation. See the [SDK package index](../README.md) for the other bundled packages.

Check the package examples from the repository root with `python3 tests/sdk/docs_api.py --check` after building the native SDK.

[The RustV counters](../../../core/system/host_counters.rv) parse Linux
samples, check memory and processor counts, and walk Windows core records.
The native files read the operating system data. Test the calculations with
`python3 tools/contracts.py stdlib.host_counters --stage 2`.

Run the [live SDK checks](../../../tests/contracts/stdlib/sdk_metrics.rv)
with `python3 tools/contracts.py stdlib.sdk_metrics --stage 2`.
The [native package tests](../../../tests/programs/packages/host_metrics_tests.rv)
exercise this adapter through the platform-specific build.

[Linux](linux.rv), [Windows](windows.rv) and [macOS](macos.rv) readers.
