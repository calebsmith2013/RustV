# service

Manage a Linux user timer. Import with `use std service;`.

[API guide](../../docs/api/service.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Inspect or remove a named timer | `service.status`, `service.remove` |
| Route timer commands in one executable | `service.install`, `service.install_on_login`, `service.start` |

## Source files

[`service.rv`](service.rv)

The [SDK adapter](../../stdlib/modules/service/service.rv) links the implementation to the native runtime.

## Tests

[`stdlib.service`](../../tests/contracts/stdlib/service.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.service --stage 2
```
