# random

Draw random values. Import with `use std random;`.

[API guide](../../docs/api/random.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Replay any turn | `random.int_at`, `random.unit_at`, `random.below_at` |
| Deal cards without replacement | `random.pick`, `random.shuffled`, `random.sample` |
| Grow seamless terrain | `random.noise`, `random.tile_noise`, `random.fractal_noise` |
| Roll a die and label a sample | `random.int_between`, `random.int`, `random.bytes` |
| Replay a sequence | `random.hc128`, `random.below` |

## Source files

[`random.rv`](random.rv) [`random_draw.rv`](random_draw.rv) [`random_host.rv`](random_host.rv) [`random_native.rv`](random_native.rv) [`random_stream.rv`](random_stream.rv) [View all sources](.)

The [SDK adapter](../../stdlib/modules/random/adapter.rv) links the implementation to the native runtime.

## Tests

[`stdlib.random`](../../tests/contracts/stdlib/random.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.random --stage 2
```
