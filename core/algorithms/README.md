# algorithms

Search, sort and enumerate choices. Import with `use std algorithms;`.

[API guide](../../docs/api/algorithms.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Search a sorted list by key | `algorithms.equal_range_by`, `algorithms.binary_search_by` |
| Find overlapping matches | `algorithms.occurrences`, `algorithms.find_slice`, `algorithms.prefix_table` |
| Order and select values | `algorithms.radix_order`, `algorithms.radix_sort`, `algorithms.radix_sort_by` |
| Count choices before enumerating | `algorithms.choose`, `algorithms.arrangements`, `algorithms.factorial` |
| Take a prefix of the choices | `algorithms.combinations`, `algorithms.permutations`, `algorithms.unique_permutations` |
| Index and compare suffixes | `algorithms.suffix_array`, `algorithms.lcp_array`, `algorithms.z_array` |
| Select a subsequence or detect a cycle | `algorithms.longest_increasing`, `algorithms.find_cycle` |

## Source files

[`algorithms.rv`](algorithms.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.algorithms`](../../tests/contracts/stdlib/algorithms.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.algorithms --stage 2
```
