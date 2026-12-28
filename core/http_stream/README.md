# http_stream

Frame HTTP requests and streamed replies. Import with `use std http_stream;`.

[API guide](../../docs/api/http_stream.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Read a request | `http_stream.decoder`, `http_stream.feed`, `http_stream.request` |
| Read a request in blocks | `http_stream.incoming`, `http_stream.receive_request`, `http_stream.end_request` |
| Accept a body | `http_stream.UploadHandler`, `http_stream.UploadSink` |
| Create a resumable upload | `http_stream.tus_method`, `http_stream.tus_create`, `http_stream.tus_encode` |
| Resume an upload | `http_stream.tus_restore`, `http_stream.tus_patch`, `http_stream.tus_write` |
| Read a response | `http_stream.receiver`, `http_stream.receive`, `http_stream.end_response` |
| Write replies | `http_stream.reply`, `http_stream.stream`, `http_stream.events` |
| [Follow a live publisher](../../docs/api/http_stream.md#follow-a-live-publisher) | `http_stream.Subscription`, `http_stream.subscribe` |
| Set connection limits | `http_stream.Limits`, `http_stream.Service`, `http_stream.Summary` |
| Resume a download | `http_stream.download`, `http_stream.field`, `http_stream.begin` |
| Mix response types | `http_stream.fixed`, `http_stream.chunks` |

An empty media type omits the Content-Type header. This allows [typed services](../../docs/api/http.md#connect-a-service) to send an empty response without declaring a representation.

## Source files

[`http_stream.rv`](http_stream.rv) · [content and subscriptions](../http/http_content.rv) · [responses](../http/http_response.rv) · [uploads](../http/http_tus.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.event_feed`](../../tests/contracts/stdlib/event_feed.rv) · [`stdlib.http_stream`](../../tests/contracts/stdlib/http_stream.rv) · [`stdlib.http_tus`](../../tests/contracts/stdlib/http_tus.rv) · [`stdlib.http_content`](../../tests/contracts/stdlib/http_content.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.event_feed stdlib.http_stream stdlib.http_tus stdlib.http_content --stage 2
```
