# webapp

Route requests and decode form data. Import with `use std webapp;`.

[API guide](../../docs/api/webapp.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Match a path and build a link | `webapp.router`, `webapp.segments`, `webapp.dispatch` |
| Keep repeated query values | `webapp.query`, `webapp.values`, `webapp.single` |
| Choose a representation | `webapp.content_type`, `webapp.negotiate`, `webapp.negotiate_encoding`, `webapp.byte_range` |
| Share a typed endpoint with a client | `webapp.service`, `webapp.client`, `webapp.receive` |

## Source files

[`webapp.rv`](webapp.rv) [`webapp_service.rv`](webapp_service.rv) [`webapp_coding.rv`](webapp_coding.rv) [`json_string.rv`](../json/json_string.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.webapp`](../../tests/contracts/stdlib/webapp.rv) · [`stdlib.webapp_service`](../../tests/contracts/stdlib/webapp_service.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.webapp stdlib.webapp_service --stage 2
```
