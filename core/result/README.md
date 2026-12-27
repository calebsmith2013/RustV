# result

Handle success and failure. Import with `use std result;`.

[API guide](../../docs/api/result.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Label a bad input | `result.and_then`, `result.map`, `result.map_err` |
| Try another source | `result.is_err_and`, `result.or_else`, `result.is_ok_and` |
| Collect the values that exist | `result.transpose`, `result.ok`, `result.err` |
| Pairs and lists | `result.zip`, `result.zip_with`, `result.collect` |
| Inspect either branch | `result.inspect`, `result.inspect_err`, `result.contains` |
| Validate related values | `result.ensure`, `result.try_zip_with`, `result.zip3` |
| Report every invalid row | `result.validate`, `result.collect_all`, `result.partition_indexed` |
| Release a resource on either outcome | `result.using` |

## Source files

[`result.rv`](result.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.result`](../../tests/contracts/stdlib/result.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.result --stage 2
```
