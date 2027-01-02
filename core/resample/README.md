# resample

Sample pixels and numeric signals. Import with `use std resample;`.

[API guide](../../docs/api/resample.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Enlarge a row | `resample.sample` |
| [Enlarge an RGBA region](../../docs/api/resample.md#enlarge-an-rgba-region) | `resample.Region`, `resample.zoom`, `resample.zoom_source`, `resample.zoom_pixels` |
| Reuse an axis across channels | `resample.window`, `resample.tap`, `resample.kernel` |

## Source files

[`resample.rv`](resample.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.resample`](../../tests/contracts/stdlib/resample.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.resample --stage 2
```
