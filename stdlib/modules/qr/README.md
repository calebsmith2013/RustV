# QR images and payloads

[The QR API](../../../docs/api/qr.md) encodes bytes, renders symbols and scans images for one or more codes.

[The native RustV adapter](adapter.rv) passes work to the [portable encoder and scanner](../../../core/qr/README.md). It checks the target's [raster limits](../raster/README.md) before sharing image storage. Use `qr.read_bytes` for binary payloads. `qr.read` requires UTF-8.

The graphics SDK and Playground use this adapter. Regenerate it with `make build/qr_host.rs`. Run `make compiler build/rustv2` and `python3 tests/stages/qr.py` from the repository root.

[Standard library adapters](../README.md)
