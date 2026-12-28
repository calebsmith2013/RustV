# Web applications

[Shared Notes](shared_notes.rv) connects two real loopback WebSocket
clients to a [bounded room](../../docs/api/webapp.md#resume-a-shared-document).
Run `rustv run examples/web/shared_notes.rv` to disconnect a slow tablet,
replay missed edits and check that both copies match.

[Harbor Watch](harbor.rv) shares a live tide gauge with HTML dashboards
and resumable server-sent event subscribers. Run
`rustv run examples/web/harbor.rv` and follow the
[reconnect exercise](../../docs/web-forms.md#follow-a-live-tide-gauge).

[Print Quote](print_quote.rv) tries a price, an empty order and a batch
limit against a local JSON service. Run `rustv run examples/web/print_quote.rv`
for the round trip or add `-- serve` for a live OpenAPI document. See
[typed JSON replies](../../docs/api/webapp.md#validate-json-requests-and-responses).

[Room Desk](room_desk.rv) shares a request description between an HTML
form, a typed client and a local server. Run without arguments to check
two date ranges or pass `serve` to open the interactive example. Use
[`https`](../../docs/web-forms.md#run-room-desk-over-https) with a local
certificate to try the same form over TLS. Type `reload` to replace the
certificate or `stop` to close the HTTPS server.
[Fieldbook](fieldbook.rv) combines CSV, form validation and HTML.
[Workshop schedule](cached_page.rv) serves a single schedule with plain and gzip representations. [Compare validators and resume a download](../../docs/api/http.md#serve-precompressed-content) with `curl`.
[Download](download.rv) and [receive](receive.rv) cover data transfers.
Use [the HTTP service guide](../../docs/api/http.md) and
[web application helpers](../../docs/api/webapp.md) for routing,
request limits and response handling. See [forms](../../docs/api/forms.md)
for validation shared with desktop views.
