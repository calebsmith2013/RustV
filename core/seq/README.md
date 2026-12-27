# seq

Transform lists in order. Import with `use std seq;`.

[API guide](../../docs/api/seq.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Compare runs of three turns | `seq.generate`, `seq.windows`, `seq.reduce` |
| Rearrange a looping melody | `seq.cycle_at`, `seq.rotated`, `seq.step_by` |
| Find a beat | `seq.binary_search`, `seq.lower_bound`, `seq.upper_bound` |
| Combine two tracks | `seq.merge`, `seq.merge_by`, `seq.partition_point` |
| Parse readings and keep useful values | `seq.map`, `seq.try_map`, `seq.filter` |
| Report the first broken row | `seq.try_map_indexed`, `seq.try_filter_map_indexed` |
| Search as far as necessary | `seq.try_find`, `seq.try_find_map`, `seq.try_filter` |
| Remember which rows need attention | `seq.map_indexed`, `seq.filter_map_indexed` |
| Separate a header from the data | `seq.take_while`, `seq.drop_while`, `seq.find_map` |
| Split a trip into batches and stops | `seq.chunks`, `seq.chunk_by` |
| Track elapsed time between checkpoints | `seq.pairwise`, `seq.scan` |
| Expand and combine rows | `seq.flatten`, `seq.flat_map`, `seq.zip_with` |
| Accumulate a total | `seq.fold`, `seq.try_fold` |
| Stop at the first match | `seq.find`, `seq.position`, `seq.any` |
| Group names by normalized spelling | `seq.unique`, `seq.unique_by`, `seq.group_by` |
| Split a team and pair the players | `seq.partition`, `seq.zip_longest`, `seq.rposition` |
| Tuple operations | `seq.enumerate`, `seq.zip`, `seq.zip_exact` |

## Source files

[`seq.rv`](seq.rv)

The [SDK adapter](../../stdlib/modules/types/seq.rv) links the implementation to the native runtime.

## Tests

[`stdlib.seq`](../../tests/contracts/stdlib/seq.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.seq --stage 2
```
