# windows_metrics

Read Windows performance counters. Import with `use sdk windows_metrics;`.

[API guide](../../../docs/api/windows_metrics.md) · [module index](../../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Sample CPU and available memory | `windows_metrics.performance` |

Check [Cargo.toml](Cargo.toml) for the package boundary and [lib.rv](lib.rv) for the implementation. See the [SDK package index](../README.md) for the other bundled packages.

Check the package examples from the repository root with `python3 tests/sdk/docs_api.py --check` after building the native SDK.

[RustV sampling](../../../core/system/windows_counters.rv) selects counter
paths, shares the interval and rejects invalid readings. Run
`python3 tools/contracts.py stdlib.windows_counters` on any host.

Run the [live SDK checks](../../../tests/contracts/stdlib/sdk_metrics.rv)
with `python3 tools/contracts.py stdlib.sdk_metrics --stage 2`.
The [native package tests](../../../tests/programs/packages/windows_metrics_tests.rv)
exercise this adapter through the platform-specific build.

[Sampling](sample/README.md) and [performance calls](windows.rv).
