# pressure_metrics

Read Linux pressure and group limits. Import with `use sdk pressure_metrics;`.

[API guide](../../../docs/api/pressure_metrics.md) · [module index](../../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Choose a measurement scope | `pressure_metrics.current_group`, `pressure_metrics.system` |

Check [Cargo.toml](Cargo.toml) for the package boundary and [lib.rv](lib.rv) for the implementation. See the [SDK package index](../README.md) for the other bundled packages.

[RustV scope selection](../../../core/system/pressure_scope.rv) checks the process and mount tables. [The Linux reader](linux.rv) opens the candidate directories and [the sampler](scope/directory.rv) checks membership before and after reading the counters.

Check the package examples from the repository root with `python3 tests/sdk/docs_api.py --check` after building the native SDK.

Test [group selection](scope/README.md) and process migration
with `python3 tools/contracts.py stdlib.pressure_scope`.

Run the [live SDK checks](../../../tests/contracts/stdlib/sdk_metrics.rv)
with `python3 tools/contracts.py stdlib.sdk_metrics --stage 2`.
The [native package tests](../../../tests/programs/packages/pressure_metrics_tests.rv)
exercise this adapter through the platform-specific build.
