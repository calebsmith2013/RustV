# qr

Create and scan QR codes. Import with `use std qr;`.

[API guide](../../docs/api/qr.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Inspect a symbol before drawing | `qr.encode`, `qr.level`, `qr.version` |
| Render and read text or binary data | `qr.image`, `qr.read`, `qr.read_bytes` |
| Choose vector or terminal output | `qr.svg`, `qr.unicode` |

## Source files

[`qr.rv`](qr.rv) [`qr_data.rv`](qr_data.rv) [`qr_decode.rv`](qr_decode.rv) [`qr_ecc.rv`](qr_ecc.rv) [`qr_finder.rv`](qr_finder.rv) [View all sources](.)

The [SDK adapter](../../stdlib/modules/qr/README.md) links the implementation to the native runtime.

## Tests

[`stdlib.qr`](../../tests/contracts/stdlib/qr.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.qr --stage 2
```
