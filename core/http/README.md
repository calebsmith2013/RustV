# http

HTTP clients and local servers. Import with `use std http;`.

[API guide](../../docs/api/http.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Fetch a message and a small file | `http.get_text`, `http.get_public_bytes` |
| Inspect a page before following links | `http.get`, `http.header`, `http.link` |
| Limit retries | `http.get_retry`, `http.get_retry_all` |
| Reuse a client | `http.client`, `http.request`, `http.query` |
| Exchange typed JSON | `http.json_body`, `http.open`, `http.stream_header` |
| Read a binary response | `http.bytes_body`, `http.header_values`, `http.read_bytes` |
| Serve a local route | `http.listen`, `http.serve`, `http.request_header` |
| [Serve HTTPS](../../docs/api/http.md#serve-an-https-route) | `http.listen_tls`, `http.serve_content_tls`, `http.serve_streams_tls`, `http.serve_uploads_tls`, `http.serve_uploads_with_tls` |
| [Connect a typed JSON service](../../docs/api/http.md#connect-a-service) | `http.service_call`, `http.bind_service`, `http.service_reply`, `http.service_result` |
| Dispatch a request | `http.dispatch`, `http.route_reply`, `http.query_pairs` |
| Submit a file | `http.multipart_body`, `http.upload` |
| Read an event stream | `http.event_reply`, `http.event_stream`, `http.read_events` |
| Stream a response | `http.serve_streams` |
| Stream an upload | `http.serve_uploads` |
| Store resumable uploads | `http.serve_uploads_with`, `http.tus_store` |
| [Negotiate encoded pages](../../docs/api/http.md#serve-precompressed-content) | `http.prepare_asset`, `http.cached_reply` |
| Serve a file | `http.file_content`, `http.serve_content` |
| Connect a service | `http.service_call`, `http.bind_service`, `http.service_description` |

## Source files

[`http.rv`](http.rv) [`http_client.rv`](http_client.rv) [`http_content.rv`](http_content.rv) [`http_cursor.rv`](http_cursor.rv) [`http_date.rv`](http_date.rv) [`http_serve.rv`](http_serve.rv) [`http_store.rv`](http_store.rv) [`http_tls.rv`](http_tls.rv) [View all sources](.)

The [SDK adapter](../../stdlib/modules/http/http.rv) links the implementation to the native runtime.
The full SDK adds encrypted listeners from `http_tls.rv`. Both the full
and command SDKs use the same HTTP parser, client and streaming helpers.

## Tests

[`stdlib.http`](../../tests/contracts/stdlib/http.rv) · [`stdlib.http_cache`](../../tests/contracts/stdlib/http_cache.rv) · [`stdlib.http_fetch`](../../tests/contracts/stdlib/http_fetch.rv) · [`stdlib.http_content`](../../tests/contracts/stdlib/http_content.rv) · [`stdlib.http_service`](../../tests/contracts/stdlib/http_service.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.http stdlib.http_service stdlib.http_fetch stdlib.http_content --stage 2
```
