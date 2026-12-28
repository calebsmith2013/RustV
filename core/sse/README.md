# sse

Read and write server-sent events. Import with `use std sse;`.

[API guide](../../docs/api/sse.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Send a sequence | `sse.encode`, `sse.block`, `sse.decoder` |
| [Keep a bounded history](../../docs/api/sse.md#keep-a-bounded-history) | `sse.history`, `sse.publish`, `sse.retention`, `sse.valid_cursor`, `sse.replay` |
| Resume an interrupted connection | `sse.last_id`, `sse.restart`, `sse.comment` |

## Source files

[`sse.rv`](sse.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.sse`](../../tests/contracts/stdlib/sse.rv) and [`stdlib.event_feed`](../../tests/contracts/stdlib/event_feed.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.sse stdlib.event_feed --stage 2
```
