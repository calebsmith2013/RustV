# option

Work with optional values. Import with `use std option;`.

[API guide](../../docs/api/option.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Choose a name only when needed | `option.unwrap_or_else`, `option.or_else`, `option.ok_or_else` |
| Check the next stop | `option.filter`, `option.and_then`, `option.map` |
| Read an optional number | `option.flatten`, `option.transpose` |
| Pairs and lists | `option.zip`, `option.unzip`, `option.collect` |
| Use an optional setting | `option.inspect`, `option.fold`, `option.contains` |
| Combine optional sources | `option.xor`, `option.merge_with`, `option.zip3` |
| Keep absence separate from a failed check | `option.try_map`, `option.try_filter`, `option.try_zip_with` |
| Locate gaps in a batch | `option.first_some`, `option.compact`, `option.indexed` |

## Source files

[`option.rv`](option.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.option`](../../tests/contracts/stdlib/option.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.option --stage 2
```
