# iter

Read values on demand. Import with `use std iter;`.

[API guide](../../docs/api/iter.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Take the first few matches | `iter.range`, `iter.map`, `iter.filter` |
| Build a source | `iter.from_list`, `iter.from_index`, `iter.once` |
| Generate values from state | `iter.unfold`, `iter.next` |
| Search and stop early | `iter.skip_while`, `iter.take_while`, `iter.first` |
| Transform and batch items | `iter.filter_map`, `iter.flat_map`, `iter.chunks` |
| Accumulate results | `iter.scan`, `iter.count`, `iter.fold` |
| Generate a repeating or evolving sequence | `iter.repeat_n`, `iter.cycle`, `iter.iterate` |
| Choose a stopping point | `iter.split_at`, `iter.step_by`, `iter.enumerate` |
| Compare neighboring values | `iter.pairwise`, `iter.windows`, `iter.dedup` |
| Combine streams of different lengths | `iter.zip_with`, `iter.zip_longest`, `iter.interleave` |
| Search and summarize a finite stream | `iter.position`, `iter.find_map`, `iter.contains` |
| Stop a pipeline at the first error | `iter.try_map`, `iter.try_filter`, `iter.try_filter_map` |
| Visit and reduce items | `iter.inspect`, `iter.for_each`, `iter.try_for_each` |

## Source files

[`iter.rv`](iter.rv)

The [SDK adapter](../../stdlib/modules/types/iter.rv) links the implementation to the native runtime.

## Tests

[`stdlib.iter`](../../tests/contracts/stdlib/iter.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.iter --stage 2
```
