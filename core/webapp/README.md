# webapp

Route requests, validate form or JSON data and deliver ordered updates to connected clients. Import with `use std webapp;`.

[API guide](../../docs/api/webapp.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Match a path and build a link | `webapp.router`, `webapp.segments`, `webapp.dispatch` |
| [Resume a live document](../../docs/api/webapp.md#resume-a-shared-document) | `webapp.room`, `webapp.room_join`, `webapp.room_publish`, `webapp.room_read`, `webapp.room_ack`, `webapp.room_replay` |
| Keep repeated query values | `webapp.query`, `webapp.values`, `webapp.single` |
| Choose a representation | `webapp.content_type`, `webapp.negotiate`, `webapp.negotiate_encoding`, `webapp.byte_range` |
| Share a typed endpoint with a client | `webapp.service`, `webapp.client`, `webapp.receive` |
| [Check JSON requests and replies](../../docs/api/webapp.md#validate-json-requests-and-responses) | `webapp.responses`, `webapp.reply`, `webapp.decode_reply` |
| [Send nested records and lists](../../docs/api/webapp.md#send-nested-records-and-lists) | `webapp.json_object`, `webapp.json_array`, `webapp.request_document`, `webapp.response_document` |

## Source files

[`webapp.rv`](webapp.rv) [`webapp_service.rv`](webapp_service.rv) [`webapp_coding.rv`](webapp_coding.rv) [`webapp_json.rv`](webapp_json.rv) [`webapp_document.rv`](webapp_document.rv) [`webapp_room.rv`](webapp_room.rv) [`json_string.rv`](../json/json_string.rv) [`json_literal.rv`](../json/json_literal.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.webapp`](../../tests/contracts/stdlib/webapp.rv) · [`stdlib.webapp_service`](../../tests/contracts/stdlib/webapp_service.rv) · [`stdlib.webapp_room`](../../tests/contracts/stdlib/webapp_room.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.webapp stdlib.webapp_service stdlib.webapp_room --stage 2
build/rustv1 test examples/web/shared_notes.rv
```
