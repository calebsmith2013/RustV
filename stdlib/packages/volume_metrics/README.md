# volume_metrics

Find local volumes. Import with `use sdk volume_metrics;`.

[API guide](../../../docs/api/volume_metrics.md) · [module index](../../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Check available space | `volume_metrics.local` |

Check [Cargo.toml](Cargo.toml) for the package boundary and [lib.rv](lib.rv) for the implementation. See the [SDK package index](../README.md) for the other bundled packages.

Check the package examples from the repository root with `python3 tests/sdk/docs_api.py --check` after building the native SDK.

[The RustV selector](../../../core/system/volume_roots.rv) keeps native paths
and chooses local roots without a capacity probe. Test the three policies with
`python3 tools/contracts.py stdlib.volume_roots --stage 2`.

Run the [live SDK checks](../../../tests/contracts/stdlib/sdk_metrics.rv)
with `python3 tools/contracts.py stdlib.sdk_metrics --stage 2`.
The [native package tests](../../../tests/programs/packages/volume_metrics_tests.rv)
exercise this adapter through the platform-specific build.

[Linux](linux.rv), [Windows](windows.rv) and [macOS](macos.rv) volume records.
