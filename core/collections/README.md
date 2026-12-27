# collections

Work with maps, stacks and queues. Import with `use std collections;`.

[API guide](../../docs/api/collections.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Deal from either end | `collections.deque`, `collections.size`, `collections.values` |
| Keep equal priorities in arrival order | `collections.priority_queue`, `collections.enqueue`, `collections.queued` |
| Restore a queue from records | `collections.Deque`, `collections.Popped`, `collections.PriorityQueue` |
| Keep a short history | `collections.remember`, `collections.rotate` |
| Ordered map entries | `collections.entries`, `collections.from_entries`, `collections.try_from_entries` |
| Transform map values | `collections.map_values`, `collections.filter_map_values`, `collections.try_map_values` |
| Combine two maps | `collections.update`, `collections.merge_with`, `collections.try_merge_with` |
| Compare map snapshots | `collections.changes`, `collections.keys_by_value` |
| Save and restore a stack | `collections.stack_size`, `collections.stack_peek`, `collections.stack_push` |
| Keep several values per key | `collections.multimap`, `collections.multi_add`, `collections.multi_extend` |
| Edit and reverse groups | `collections.multi_merge`, `collections.multi_remove`, `collections.multi_take` |
| Keep the newest samples | `collections.ring`, `collections.ring_get`, `collections.ring_push` |
| Pack flags into words | `collections.bitset`, `collections.bitset_from`, `collections.bit_has` |
| Keep keys in insertion order | `collections.hash_map`, `collections.hash_from`, `collections.hash_get` |
| Combine hash sets | `collections.hash_set`, `collections.hash_set_insert`, `collections.hash_set_remove` |

## Source files

[`collections.rv`](collections.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.collections`](../../tests/contracts/stdlib/collections.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.collections --stage 2
```
