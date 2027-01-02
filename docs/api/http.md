# HTTP clients and local servers

Import `use std http;` to send requests and serve HTTP on the native SDK.
The [standalone command SDK](../toolchain.md#build-a-standalone-command-sdk)
also supports HTTP clients and servers over plain TCP. It rejects an HTTPS
request before connecting. For encrypted connections use the full SDK
or the [Linux service SDK](../toolchain.md#build-a-linux-service-sdk).
The service SDK uses OpenSSL 3 for TLS and supports client and server operations.

In a matching 0.1.0 portable kit,
[add the HTTP client](../portable-sdk.md#add-the-http-client) to send HTTP and HTTPS
requests. The portable component omits server functions such as
`http.listen` and `http.serve`. The base portable kit provides [`sdk local_http`](local_http.md) for
local GET and HEAD requests. Check your installation with `rustv --modules`.

The full SDK and optional client send HTTP/1.1 requests directly over TCP
or [RustV TLS](../../stdlib/tls_sessions/README.md). Both verify server identities against your platform's trusted
certificates. The client asks Security.framework on macOS and Crypt32 on
Windows to check server names and chains using system trust settings.
A PEM environment variable cannot override those settings.

On Android, register the host's JavaVM before the first full SDK HTTPS
request. The [Android setup](../../stdlib/android/README.md#full-sdk-https)
uses the application's trust manager and an independent DNS or IP check.
The separate SDL JSON client keeps its existing initialization.

On Linux and BSD you can set `SSL_CERT_FILE` to a PEM bundle,
`SSL_CERT_DIR` to a colon-separated list of trusted directories, or both.
The client reads each directory's regular files, following symlinks without
descending into subdirectories. Only use directories you trust.

Set these variables before you start the program. Supplying a file or any
nonempty directory path replaces the system defaults. If those paths yield
no usable certificates, the HTTPS request fails. The client keeps its trust
store for the lifetime of the process.

The client accepts HTTP/1.0 and HTTP/1.1 responses. Response lines can
contain up to 8 KiB, with 100 fields and 32 KiB of metadata per header
block including any informational replies. Conflicting lengths or a
length combined with chunked transfer encoding fail the request.

Choose a request by the response you need. `http.get_text` returns the decoded body, while `http.get` exposes the status, headers and size limit. To handle incoming requests, skip to [Serve a local route](#serve-a-local-route).

To try the first three client examples, make a scratch directory with text files named `hello`, `index` and `job`, a small `logo.png` and a file `v1/items` containing `{"items":[1]}`. Run `python3 -m http.server 8080 --bind 127.0.0.1` in that directory. Run each program in a second terminal and stop the server with Ctrl+C when finished. This simple server returns the body without pagination headers.

## Fetch a message and a small file

Serve a greeting and a small logo at the two paths below. The image stays in a byte buffer. Its limit is in bytes and the download deadline is in milliseconds.

```rustv
use std bytes;
use std http;

fn main() -> result<unit> {
    print(http.get_text("http://127.0.0.1:8080/hello")?);
    let logo = http.get_public_bytes("http://127.0.0.1:8080/logo.png",
                                     "image/png", 1048576, 5000)?;
    print(int_text(bytes.len(logo)));
    return ok(());
}
```

### `http.get_text`

Download up to 16 MiB of a URL as text within 60 seconds, following up to ten redirects.
The client replaces invalid UTF-8 with the replacement character. Use
`http.get` for strict decoding or a caller-selected byte limit. For larger
lossy text downloads, use `http.get_public_bytes` with an explicit limit and
decode the returned bytes. Both calls reject credentials in URLs.
Redirects from HTTPS must stay on HTTPS. Transport failures and HTTP client or server errors produce an error result.

### `http.get_public_bytes`

Download an anonymous HTTP or HTTPS response as bytes within one overall deadline. `accept` sets the desired media type. The client rejects embedded credentials, HTTPS downgrades, more than 50 redirects, HTTP error statuses and oversized bodies.

## Inspect a page before following links

Check the status before parsing the response. A response with `Link: <?page=2>; rel="next"` prints `http://127.0.0.1:8080/v1/items?page=2` before the body. The program resolves the target against the current URL and checks that it stays under the API prefix. See [URL resolution](url.md).

```rustv
use std http;
use std url;

fn main() -> result<unit> {
    let root = "http://127.0.0.1:8080/v1";
    let page = "http://127.0.0.1:8080/v1/items";
    let mut headers = map<text, text>();
    put(headers, "Accept", "application/json");
    let response = http.get(page, headers, 65536)?;
    if response.status != 200 { return err(int_text(response.status)); }
    if let some(tag) = http.header(response, "etag") { print(tag); }
    if let some(next) = http.link(response, "next") {
        print(url.scoped(root, page, next)?);
    }
    print(response.body);
    return ok(());
}
```

### `http.get`

Request a bounded UTF-8 body and retain the response status and headers. Supply authentication in a header. The client sets `Host` and controls message framing for all requests. Redirects and HTTP error statuses remain visible to the caller. Invalid headers, transport errors, invalid UTF-8 and bodies over `limit` bytes fail the request. The connection timeout is 15 seconds and the request timeout is 60 seconds.

### `http.header`

Look up one response header by name, ignoring case. Missing values and values that cannot be read as header text give `none()`.

### `http.link`

Find the first matching target in the response’s Link headers. A quoted `rel` can list several relations separated by spaces. Matching ignores ASCII case. Commas in a target and semicolons in a quoted title stay inside their fields. The result can be relative. A missing relation gives `none()`.

## Limit retries

Use the default retry policy for temporary failures. The second call gives another resource two additional attempts, with a one-second delay and a ten-second request timeout. Check the final status for each request.

```rustv
use std http;

fn main() -> result<unit> {
    let headers = map<text, text>();
    let page = http.get_retry("http://127.0.0.1:8080/index", headers, 4096)?;
    print(int_text(page.status));
    let job = http.get_retry_all("http://127.0.0.1:8080/job", headers,
                                 4096, 2, 1, 10)?;
    print(int_text(job.status));
    return ok(());
}
```

### `http.get_retry`

Retry a bounded text request up to three times for transient failures. Eligible responses include 408, 429, 500, 502, 503, 504 and rate-limited 403. This policy accepts numeric `Retry-After` seconds. It stops retrying when the wait would exceed 30 seconds. Inspect the returned status after the last attempt.

### `http.get_retry_all`

Retry transport failures and any HTTP status of 400 or higher with explicit timing. `retries` counts extra attempts. For transient responses, the last `Retry-After` header can extend the delay. The client understands decimal seconds and HTTP dates. It caps the server hint at six hours and keeps the configured delay as a minimum. The final HTTP error response carries an empty body. Unresolved transport errors still propagate.

## Reuse a client

Pass a service URL as the first argument, for example `rustv run client.rv -- http://127.0.0.1:8080`. The next three examples use an echo service that returns the request path on GET and the body on POST. The static file server above handles GET requests for files only.

```rustv
use std http;

fn main() -> result<unit> {
    let base = path_text(args()[0])?;
    let pool = http.client(4, 5000)?;
    let lookup = http.request("GET", f"{base}/echo")?;
    let call = http.set_header(http.query(lookup, "q", "a b"), "X-Test", "sample")?;
    let found = http.send(pool, call, 4096)?;
    if found.status != 200 { return err(f"lookup failed ({found.status})"); }
    print(found.body);
    let post = http.request("POST", f"{base}/echo")?;
    let form = http.form_body(post, [("x", "a b"), ("x", "2")]);
    print(http.send(pool, form, 4096)?.body);
    let saved = http.send(pool, http.text_body(post, "copy"), 4096)?;
    if saved.body != "copy" { return err("echo changed the text"); }
    ok(())
}
```

### `http.client`

Create a native HTTP and HTTPS client. Copies share idle connections and a limit of `maximum_active` requests. A request may use any available connection to that server. Each request has one deadline in milliseconds covering the wait for capacity, headers and body reads. Both arguments must be positive. The client leaves redirects to the caller.

### `http.request`

Start a reusable request. The method is uppercased and the absolute HTTP or HTTPS URL loses its fragment. Omit credentials from URLs. Each change to a call returns a new value, so you can reuse the original in another task.

### `http.query`

Append a query pair using UTF-8 form encoding. Existing escapes stay intact and duplicate keys retain their order. Pass unescaped text. As in `http.form_body`, a space becomes `+`, a literal plus becomes `%2B`, `*` stays literal and `~` becomes `%7E`.

### `http.set_header`

Replace a header by name, ignoring case. Invalid names, invalid values and transport settings such as `Host` and `Content-Length` fail. An explicit `Content-Type` takes precedence over the body default.

### `http.form_body`

Encode ordered name and value pairs as `application/x-www-form-urlencoded`. This replaces the current body.

### `http.text_body`

Replace the body with UTF-8 text. The default media type is `text/plain; charset=utf-8`.

### `http.send`

Send the request and read a bounded UTF-8 response. Check `status` even on success, including for redirects and HTTP errors. Invalid UTF-8, timeouts, transport errors and bodies larger than `maximum_bytes` return an error. For binary or incremental reads, use `http.open`.

## Exchange typed JSON

Read the status and media type before decoding. Keep a single client across calls in a larger program. This example expects the endpoint to return the same JSON document with status 201.

```rustv
use std http;
use std json;

json struct Item(text label, int quantity);

fn main() -> result<unit> {
    let base = path_text(args()[0])?;
    let pool = http.client(2, 5000)?;
    let post = http.request("POST", f"{base}/echo")?;
    let call = http.json_body(post, Item("milk", 7))?;
    let stream = http.open(pool, call, 16384)?;
    if stream.status != 201 || http.stream_header(stream, "content-type") != some("application/json") {
        let message = http.read_text(stream)?;
        return err(f"unexpected response {stream.status} {message}");
    }
    let saved: Item = http.read_json(stream)?;
    print(f"{saved.label} {saved.quantity}");
    ok(())
}
```

### `http.json_body`

Replace the request body with the compact bytes from [json.encode_record](json.md#encode-typed-records). This keeps the declared field order and the short spelling of `f32` values. The default media type is `application/json`.

### `http.open`

Send a request and return a shared response cursor after the headers arrive. The total byte limit applies across all reads. Known oversized bodies fail immediately and streams of unknown length fail on the read that crosses the limit. The client releases the active slot as soon as it receives the last byte of a known-length body. For an unknown length, read to the end or call `http.close` to release the slot.

### `http.stream_header`

Read the first header value as text by case-insensitive name. Missing or non-text values give `none()`. The headers remain available after a read or close.

### `http.read_text`

Consume the unread body as UTF-8, returning an error on invalid text. Use bytes if the first unread byte may be in the middle of a character.

### `http.read_json`

Consume the unread body and decode it with the same field paths and errors as [json.decode](json.md). Use a type annotation or write `http.read_json::<Item>(stream)`.

## Read a binary response

The first call checks a binary upload. The second expects five bytes at `/chunked` with repeated `X-Part` headers. It counts bytes without collecting the entire download. Chunk boundaries may differ between requests.

```rustv
use std bytes;
use std http;

fn main() -> result<unit> {
    let base = path_text(args()[0])?;
    let pool = http.client(1, 5000)?;
    let post = http.request("POST", f"{base}/echo")?;
    let data = hex"00ff";
    let upload = http.open(pool, http.bytes_body(post, data), 2)?;
    if http.read_bytes(upload)? != data { return err("binary echo differs"); }
    let call = http.request("GET", f"{base}/chunked")?;
    let stream = http.open(pool, call, 1048576)?;
    print(int_text(stream.status));
    let parts = http.header_values(stream, "x-part");
    if list_len(parts) == 0 {
        http.close(stream);
        return err("missing parts");
    }
    print(parts[0]);
    print(int_text(list_len(parts)));
    let mut total = 0;
    while let some(block) = http.read_chunk(stream, 4096)? {
        total += bytes.len(block);
    }
    print(int_text(total));
    ok(())
}
```

### `http.bytes_body`

Replace the request body with bytes. The default media type is `application/octet-stream`.

### `http.header_values`

Get all text values of one header in order. A missing name gives an empty list.

### `http.read_bytes`

Return all remaining bytes, or an empty buffer after the end. Copies of a stream share one position. Cancelling a pending read leaves received bytes available to the next reader.

### `http.read_chunk`

Read up to a positive byte count. A short block can occur before the end. Only `none()` marks the end. Transport, timeout and size errors stop the stream and remain visible on later reads.

### `http.close`

Discard unread data, interrupt pending reads and release the active slot. Closing twice is safe. All copies of the stream report a closed response on subsequent reads.

## Serve a local route

With the portable SDK, run `rustv run examples/server.rv` from a checkout. Use `curl` with the printed URL to receive `Hello from RustV!`. The [source](../../examples/server.rv) uses [`local_http`](local_http.md#answer-one-request) to handle one request on an available loopback port.

The following full SDK example uses `std http` for redirects, POST bodies and custom headers. Run it, then open the printed URL in a second terminal with `curl`. Change the connection limit from one to zero to keep accepting requests.

```rustv
use std http;

fn hello(http.Request request) -> result<http.Reply> {
    if request.path == "/" { return http.redirect(302, "/hello"); }
    if request.method == "GET" && request.path == "/hello" {
        return http.plain(200, "hello world");
    }
    if request.method == "POST" && request.path == "/echo" {
        let data = http.reply(200, "application/octet-stream", request.body)?;
        if let some(label) = http.request_header(request, "X-Label") {
            return http.with_header(data, "X-Label", label);
        }
        return ok(data);
    }
    return http.plain(404, "");
}

fn main() -> result<unit> {
    let site = http.listen("127.0.0.1:0", 4096)?;
    print(text_join(["http://", site.address, "/hello"], ""));
    return http.serve(site, 1, hello);
}
```

The first request prints `hello world` and the server exits. To try the other routes, change the connection limit to zero, restart the program and set `base` to the new printed URL without `/hello`. Run `curl -i "$base/"` to see the redirect. Then try `curl -i -H "X-Label: note" --data-binary "abc" "$base/echo"`. Look for `X-Label: note` in the response headers and `abc` in the body. Stop the server with Ctrl+C.

### `http.listen`

Bind a numeric IP address and port. Use `127.0.0.1:0` or `[::1]:0` to ask the system for an available local port. The returned listener's `address` holds the actual bound address. A non-loopback address can expose the service on a network. This API speaks plain HTTP/1 without TLS.

The second argument limits each incoming body in bytes. Zero accepts empty bodies. Both content-length and chunked requests are checked. A body over the limit gets status 413 before the handler runs.

The server shares the [RustV HTTP decoder](http_stream.md) for request lines,
headers and chunks. Use an origin-form target such as `/items?page=2` and
one `Host` header for HTTP/1.1. A request line or field can contain at most
8 KiB. The header section has a 32 KiB limit including the request line
and accepts at most 100 fields. Send one length or a single chunked
transfer coding. The server rejects duplicate lengths, conflicting framing,
and upgrades. A valid `Expect: 100-continue` can receive an interim reply
once the server accepts the headers and size. HTTP/1.0 requests can omit
`Host` and must use a fixed body length.

### `http.request_header`

Look up one request header by case-insensitive name. A missing value or a value that cannot be read as header text gives `none()`.

### `http.plain`

Build a UTF-8 plain text response from a status and a string. Final status codes range from 200 to 599. Codes 204, 205 and 304 require an empty body.

### `http.reply`

Construct a response from a status, a content type and bytes. For example, `http.reply(200, "application/octet-stream", request.body)` returns a binary upload unchanged.

### `http.with_header`

Return an updated response with a header added or replaced. The library checks the name and value and reserves headers that control connection handling or body framing.

### `http.redirect`

Return an empty response with a Location header. Choose status 301, 302, 303, 307 or 308 and supply a nonempty destination such as `"/hello"`.

## Share data with an inline handler

Prepare data once before listening. Each invocation of an inline handler
sees the values captured when you passed it to `serve`. Captured bindings
are read-only and must be safe to send to a worker. A borrowed callback
parameter can expire while a request is active. Use a named function or
an owned function value in that case.

```rustv
use std http;

fn main() -> result<unit> {
    let site = http.listen("127.0.0.1:0", 0)?;
    let greeting = "Welcome to the workshop";
    print("http://" + site.address + "/");
    http.serve(site, 2, |request| {
        if request.path != "/" { return http.plain(404, "Missing page"); }
        http.plain(200, greeting)
    })
}
```

Run the program and visit the printed address twice with `curl`.
The server waits for both handlers to finish before returning.

### `http.serve`

Pass a listener, a connection count and a handler taking one `http.Request` and returning `result<http.Reply>`. You can pass a named function, an inline handler or a stored function value. Each connection serves one request. With a positive count, the server waits for all accepted connections to finish before returning. A count of zero keeps the listener running. At most 32 connections run concurrently. Each has a 30-second deadline covering input, handler and output.

The request exposes `method`, the escaped `path`, the raw `query` without its question mark and `body` as bytes. Use `url.decode_segment` after splitting paths into [individual segments](url.md#build-a-url-from-a-path-segment). A handler returning `err(message)` sends an empty 500 response without exposing the message to the client.

## Dispatch a request

The full SDK can connect a [routing table](webapp.md) to a RustV HTTP listener. Try [Horizon Press](../../examples/web/horizon_press.rv) for a complete local service with a form, generated artwork and a JSON representation.

```rustv
use std http;
use std webapp as w;
use std html;
use std forms;

fn detail(http.Request request) -> result<http.Reply> {
    let table = w.router([
        w.Route("item","GET","/items/:name"),
        w.Route("save","POST","/save"),
        w.Route("echo","POST","/echo"),
        w.Route("logo","GET","/logo.txt")
    ])?;
    let ok(hit) = http.dispatch(request,table) else {
        return http.plain(400,"Bad path");
    };
    if hit.status != w.Status::Found { return http.route_reply(hit); }
    if hit.name == "logo" {
        return http.asset(request,"text/plain",b"Sunrise","\"sunrise-1\"");
    }
    if hit.name == "save" {
        let model = forms.create([forms.required(forms.input("title","Title","",40))])?;
        let ok(data) = http.form(request,model) else {
            return http.plain(400,"Bad form");
        };
        if !forms.valid(data) {
            return http.html_reply(422,html.form(data,"editor","/save","Save")?);
        }
        return http.plain(200,forms.value(data,"title")?);
    }
    if hit.name == "echo" {
        let ok(value) = http.request_json(request) else {
            return http.plain(400,"Expected JSON");
        };
        return http.json_reply(200,value);
    }
    let ok(pairs) = http.query_pairs(request) else {
        return http.plain(400,"Invalid query");
    };
    let name = w.parameter(hit,"name")? + text_join(w.values(pairs,"suffix"),"");
    let ok(choice) = http.accepts(request,["text/html","text/plain"]) else {
        return http.plain(400,"Invalid Accept");
    };
    let some(kind) = choice else { return http.plain(406,"Unavailable"); };
    let response = if kind == "text/html" {
        http.html_reply(200,html.block("h1",name)?)?
    } else {
        http.plain(200,name)?
    };
    http.with_header(response,"Vary","Accept")
}

fn main() -> result<unit> {
    let server = http.listen("127.0.0.1:0",4096)?;
    print("http://" + server.address + "/items/sunrise");
    http.serve(server,1,detail)
}
```

### `http.dispatch`

Match the request method and path. Handle a malformed path as a client error. For a `Found` match, use `name` to choose the handler and `webapp.parameter` to read a decoded capture.

### `http.route_reply`

Convert an unmatched result into a 404, 405 or automatic 204 OPTIONS response. The last two carry `Allow`. A successful match requires an application response instead.

### `http.query_pairs`

Decode the raw query as ordered [URL-encoded pairs](webapp.md#keep-repeated-query-values), including repeated keys. Use `webapp.single` when the application permits at most one value.

### `http.accepts`

Select a media type from the server's offers with [webapp.negotiate](webapp.md#choose-a-representation). Return `none()` when no offer is acceptable. Handle errors for unsupported syntax. Set `Vary: Accept` on responses that vary by this header.

### `http.form`

Read an `application/x-www-form-urlencoded` body into an existing [form](forms.md). The body must be uncompressed UTF-8, at most 1 MiB and within the listener's limit. Invalid encoding and unexpected fields return an error. Use `forms.valid` to check the resulting draft. Re-render the draft with `html.form` to show validation errors.

### `http.request_json`

Read an uncompressed `application/json` body into a `json.Value`. The form and JSON helpers allow an explicit UTF-8 charset. Convert with `json.from_value` for typed data. Choose an appropriate listener body limit.

### `http.html_reply`

Build an HTML response with UTF-8 encoding from an [html.Markup](html.md) fragment.

### `http.json_reply`

Serialize a `json.Value` to an `application/json` response. Use `json.value` to convert a typed record first.

### `http.asset`

Serve a byte string for GET or HEAD. Supply a media type and a quoted, strong ASCII entity tag such as `"\"logo-v2\""`. Change the tag when the representation changes. A failed `If-Match` produces 412. A matching `If-None-Match` gives 304. A GET with a [single byte range](webapp.md#choose-a-representation) can return 206 with a slice or 416 with the full length. Only an exact strong tag satisfies `If-Range`. Date validators are unsupported. HEAD returns the full representation's headers without a body. The server combines repeated list fields. Repeated `If-Range` conditions and multiple byte ranges select the full representation.

## Serve precompressed content

Prepare a page once and keep it in a handler. The server can reuse the
same buffers for plain and compressed requests. Run the
[workshop schedule](../../examples/web/cached_page.rv) with
`build/rustv1 run examples/web/cached_page.rv` and copy its printed
address into `url`. With the server running, try these commands.

- `curl -sSI -H 'Accept-Encoding: identity' "$url"`
- `curl -sSI -H 'Accept-Encoding: gzip' "$url"`
- `curl -sS --compressed -H 'Accept-Encoding: gzip' "$url"`
- `curl -sS -D - -o /dev/null -H 'Accept-Encoding: gzip' -r 0-9 "$url"`

Compare the two `ETag` and `Content-Length` fields. The last request
returns 206 and describes the first ten bytes of the compressed stream.
To check a cached copy, send its quoted tag in `If-None-Match` with the
same `Accept-Encoding` field. A match returns 304 with an empty body.

```rustv
use std http;
use sdk gzip;

fn main() -> result<unit> {
    let bytes = b"Schedule for the workshop\n";
    let packed = await_rust(gzip.compress(bytes,6))?;
    let page = http.prepare_asset("text/plain",bytes,[("gzip",packed)])?;
    let site = http.listen("127.0.0.1:0",0)?;
    print("http://" + site.address + "/");
    http.serve(site,1,|request| http.cached_reply(request,page))
}
```

### `http.prepare_asset`

Supply a media type, the original bytes and up to 255 pairs of coding
names and encoded bytes in server preference order. Use an empty list to
serve only the original. Each copy must encode the same content. The
server trusts the supplied bytes and does not run a decoder. Prepare fixed
content separate from personalized responses.

The resulting `http.CachedAsset` owns the buffers and a strong quoted tag
for each representation. A tag includes the coding and a digest of the
media type and actual bytes. Rebuild it when the content changes.
Duplicate, wildcard, reserved `identity` and malformed coding names are
errors. Use a nonempty media type up to 1,024 bytes.

### `http.cached_reply`

For GET and HEAD, [select a coding](webapp.md#choose-a-content-coding)
before comparing tags. The server chooses the original bytes when the
request omits `Accept-Encoding`. It joins repeated field lines in order.
An invalid preference returns 400. If the client declines every offer,
the result is 406. Other methods receive 405.

Each reply includes `Vary: Accept-Encoding`. The default policy is
`Cache-Control: private, no-cache` for successful responses and 304,
and `no-store` for errors. Use `http.with_header` to set freshness for
a public asset. Preserve the existing variation key if you vary the
response by another request header.

The [asset conditions](#dispatch-a-request) apply to the selected representation.
GET ranges use the encoded bytes. A tag from a different coding, a weak
tag or a repeated `If-Range` sends the complete selected representation.
HEAD advertises its full length. A range beyond a nonempty representation
gets 416 and its length in `Content-Range`.

## Connect a service

The native SDKs connect [named endpoints](webapp.md#share-a-typed-endpoint-with-a-client) to the existing HTTP client and listener. Try [Room Desk](../../examples/web/room_desk.rv) for a self-contained exchange on loopback. Use [document schemas](webapp.md#send-nested-records-and-lists) to validate nested records and arrays on requests and responses.

```rustv
use std webapp as w;
use std http;

fn catalog() -> result<w.Service> {
    let route = w.Route("item", "GET", "/items/:id");
    let id = w.Param("id", w.Location::Path, w.Format::Unsigned, true, 1, 999);
    let item = w.Param("title", w.Location::Json, w.Format::String, true, 1, 80);
    let service = w.service([w.Endpoint(route, [id], 0)])?;
    w.responses(service, "item", [w.Response(200, "Item", [item], 512)])
}

fn detail(http.Request request) -> result<http.Reply> {
    let api = catalog()?;
    if request.method == "GET" && request.path == "/openapi.json" {
        return http.service_description(api, "Items", "1");
    }
    let ok(route) = http.dispatch(request, w.routes(api)) else {
        return http.plain(400, "Bad path");
    };
    if route.status != w.Status::Found { return http.route_reply(route); }
    let ok(call) = http.bind_service(api, request) else {
        return http.plain(400, "Bad parameters");
    };
    let id = option_ok_or(map_get(call.args.numbers, "id"), "missing id")?;
    let mut fields = w.arguments();
    put(fields.strings, "title", f"Item {id}");
    http.service_reply(api, call.name, 200, fields)
}

fn read_title(http.Response reply) -> result<text> {
    let fields = http.service_result(catalog()?, "item", reply)?;
    option_ok_or(map_get(fields.strings, "title"), "missing title")
}

fn main() -> result<unit> {
    let mut args = w.arguments();
    put(args.numbers, "id", 42);
    let call = http.service_call(catalog()?, "https://example.org", "item", args)?;
    print("ready");
    ok(())
}
```

### `http.service_call`

Prepare a reusable `http.Call` from a checked service, trusted origin, endpoint name and arguments. Supply a canonical lower-case HTTP or HTTPS origin of up to 1,024 ASCII bytes with an optional final slash. Omit credentials, default ports, paths, query strings and fragments. This validates syntax. Choose an allowed destination in the application before sending. Add authentication through the normal client settings and headers.

### `http.bind_service`

Validate a request against the service. Reject repeated or ambiguous content fields, non-identity content encodings, invalid UTF-8, and bodies beyond the declared limit. Also set a byte limit on the listener to bound reads before the handler runs. Dispatch first for automatic OPTIONS, 404 and 405 handling.

### `http.service_reply`

Build a validated HTTP reply from the service, endpoint name, final status
and typed arguments. First [declare the allowed responses](webapp.md#validate-json-requests-and-responses)
with `webapp.responses`. A bodyless response omits the Content-Type header.
[Print Quote](../../examples/web/print_quote.rv) serves a price, a 204
response or a message explaining an order limit.

### `http.service_result`

Decode a buffered client response using the service, endpoint name and
received `http.Response`. Call `http.send` with a read limit large enough
for the declared responses. Inspect `response.status` to interpret the
returned arguments. A declared 422 error can decode successfully. An
unknown status, incompatible body or conflicting representation headers
produce an error. This helper is also available in the portable HTTP
component.

### `http.service_description`

Return an HTTP 200 JSON reply with the service's OpenAPI document. Expose it only to the intended audience. Use a title and version appropriate to the application.

## Submit a file

Use the service or full SDK for the multipart and event helpers in this section. This example sends a file to a one-request server on an ephemeral loopback port.

```rustv
use std http;
use std multipart as mp;
use std bytes;
use std task;

fn view(http.Request request) -> result<http.Reply> {
    let ok(parts) = http.upload(request,2,1024) else { return http.plain(400,"Bad form"); };
    let files = mp.files(parts,"data");
    if list_len(files) != 1 { return http.plain(422,"Select one file"); }
    let size = bytes.len(files[0].data);
    http.plain(200,f"{size} bytes")
}

fn serve(http.Listener listener) -> result<unit> {
    http.serve(listener,1,view)
}

fn main() -> result<unit> {
    let server = http.listen("127.0.0.1:0",4096)?;
    let jobs: task.Group<result<unit>> = task.group();
    task.submit(jobs,server,serve);
    let client = http.client(1,5000)?;
    let post = http.request("POST","http://" + server.address + "/")?;
    let file = mp.file("data","pixel.bin","application/octet-stream",hex"ff0000");
    let call = http.multipart_body(post,"pixel-123",[file])?;
    print(http.send(client,call,1024)?.body);
    if let some(done) = task.next(jobs)? { done?; }
    ok(())
}
```

### `http.multipart_body`

Set a call's bytes and Content-Type using [multipart.encode](multipart.md#round-trip-a-form). Supply the boundary and list of parts. Pick another boundary if encoding reports a collision.

### `http.upload`

Parse a buffered form with limits on the number of parts and the bytes in each part. The request must have a multipart form Content-Type with a boundary and no content coding other than identity. Set a total size limit at `http.listen` as well. Use [multipart.bind](multipart.md#bind-text-controls) to populate a form model and validate the files independently.

## Read an event stream

For a live server, pass [http_stream.subscribe](http_stream.md#follow-a-live-publisher)
to a content handler. The [gauge example](../web-forms.md#follow-a-live-tide-gauge)
serves one publisher to multiple clients. The finite reply below sends
a complete batch.

Read a server-sent event stream in small chunks. A read may consume data without completing an event. Keep reading until `none()` and carry the decoder forward on each successful read.

```rustv
use std http;
use std sse;
use std task;

fn updates(http.Request request) -> result<http.Reply> {
    let previous = http.request_header(request,"Last-Event-ID");
    if previous == some("2") { return http.plain(204,""); }
    let end = sse.Event("progress","done","2");
    if previous == some("1") { return http.event_reply([end]); }
    http.event_reply([sse.Event("progress","ready","1"),end])
}

fn serve(http.Listener listener) -> result<unit> {
    http.serve(listener,1,updates)
}

fn main() -> result<unit> {
    let server = http.listen("127.0.0.1:0",1024)?;
    let jobs: task.Group<result<unit>> = task.group();
    task.submit(jobs,server,serve);
    let client = http.client(1,5000)?;
    let get = http.request("GET","http://" + server.address + "/")?;
    let mut state = sse.decoder(512,"")?;
    let stream = http.event_stream(client,get,state,4096)?;
    while let some(batch) = http.read_events(stream,state,11)? {
        state = batch.next;
        for event in batch.events { print(f"{event.id} {event.data}"); }
    }
    if let some(done) = task.next(jobs)? { done?; }
    ok(())
}
```

### `http.event_reply`

Return a finite batch with `text/event-stream` and `Cache-Control: no-cache`. The server buffers the complete reply. A browser's EventSource can reconnect after receiving it. Check Last-Event-ID to send only new events. Return 204 to end reconnection.

### `http.event_stream`

Open a response with `Accept: text/event-stream` and `Cache-Control: no-cache`. Start with a fresh call. A nonempty decoder ID sets Last-Event-ID. Expect status 200 with one event-stream Content-Type, optionally marked UTF-8, or status 204. Other responses are closed and rejected. The client's deadline covers the entire response. The byte limit covers the whole body.

### `http.read_events`

Read at most 1 byte to 4 MiB at a time and decode a [batch](sse.md#send-a-sequence). End of stream or status 204 returns `none()`. Decoder errors close the stream. Close it explicitly with `http.close` if stopping early. To retry after an interruption, pass `sse.restart(state)` to the next connection and apply a delay in the caller.

## Serve an HTTPS route

Start with the same handler as a plain HTTP server. Supply DER files
for the certificate and key. The [project example](../web-forms.md#run-room-desk-over-https)
reads the paths from `.env` and supports certificate replacement.

```rustv
use std fs;
use std http;
use std io;
use std net;

fn answer(http.Request request) -> result<http.Reply> {
    if request.path != "/" { return http.plain(404,"Not found"); }
    http.plain(200,"Ready")
}

fn main() -> result<unit> {
    let files = args();
    if list_len(files) != 2 { return err("supply certificate and key paths"); }
    let cert = fs.read_regular_bounded(files[0],65536)?;
    let key = fs.read_regular_bounded(files[1],65536)?;
    let identity = net.server_tls([cert],key)?;
    let listener = http.listen_tls("127.0.0.1:0",4096,identity)?;
    io.write_line("https://" + listener.address + "/")?;
    http.serve(listener,1,answer)
}
```

### `http.listen_tls`

Bind a numeric address with a request body limit and a
[server identity](net.md#accept-tls-connections). Pass the listener to
`http.serve`. Each accepted connection uses one worker and one 30-second
deadline for the handshake and HTTP exchange. A failed handshake counts
toward the connection limit and closes the socket before the handler
runs. Use HTTP/1.1 clients.

## Stream over HTTPS

Use `net.tcp_listen` to bind the socket, then pass the identity as the
second argument of a TLS serving function. Use one serving function at a time per
listener. The program serves two greetings. The separate `uploads` helper
shows how to reuse an upload handler and select a rejection policy.

```rustv
use std fs;
use std http;
use std http_stream as wire;
use std io;
use std net;
use std task;

fn uploads(net.Listener room, net.ServerTls identity, wire.UploadHandler sink,
            option<wire.Rejections> errors) -> result<wire.Summary> {
    let limits = wire.Limits(2,1048576,10000,10000,30000);
    let stop = task.cancellation();
    if let some(rejected) = errors {
        return http.serve_uploads_with_tls(room,identity,1,limits,stop,sink,rejected);
    }
    http.serve_uploads_tls(room,identity,1,limits,stop,sink)
}

fn main() -> result<unit> {
    let files = args();
    if list_len(files) != 2 { return err("supply certificate and key paths"); }
    let cert = fs.read_regular_bounded(files[0],65536)?;
    let key = fs.read_regular_bounded(files[1],65536)?;
    let identity = net.server_tls([cert],key)?;
    let room = net.tcp_listen("127.0.0.1:0")?;
    defer net.listener_close(room);
    io.write_line("https://" + room.address + "/")?;
    let limits = wire.Limits(2,4096,10000,10000,30000);
    let stop = task.cancellation();
    let messages = wire.Service(|req| wire.stream(200,"text/plain"),
        |req,i| { if i == 0 { return ok(some(b"Hello\n")); } ok(none()) });
    let first = http.serve_streams_tls(room,identity,1,limits,stop,messages)?;
    if first.completed != 1 { return err("first request failed"); }
    let status = wire.Handler(|req| wire.fixed(wire.reply(200,"text/plain",b"Done")?));
    let last = http.serve_content_tls(room,identity,1,limits,stop,status)?;
    if last.completed != 1 { return err("second request failed"); }
    ok(())
}
```

Make two requests. The first response uses chunked encoding. The second
uses a fixed length. Both use the same listener and identity.

### `http.serve_content_tls`

Use the handler and bounds from [`serve_content`](#serve-a-file).
The handshake runs inside each worker with a timeout of `read_ms` capped
at 300000 milliseconds. The request has its own read budget. The total
deadline covers both phases, sending and shutdown. Handshake failures
increment `failed`. A cancelled worker still counts as cancelled.

### `http.serve_streams_tls`

Supply the callbacks from [`serve_streams`](#stream-a-response). The same
deadlines and handshake rules apply as for `serve_content_tls`. Each
request gets its own producer.

### `http.serve_uploads_tls`

Stream the request into an [upload handler](#stream-an-upload) over
TLS and return the default empty error body for rejected requests.
The server negotiates TLS before reading the headers or starting a sink.

### `http.serve_uploads_with_tls`

Add [custom rejections](#store-resumable-uploads) as the last argument.
The server sends interim replies and any final rejection on the same
encrypted connection. A failed handshake never starts an upload.

## Stream a response

Start a local HTTP/1.1 server with [http_stream](http_stream.md) when the first bytes should reach the client while more are being produced. This example makes one connection and then stops.

```rustv
use std http;
use std http_stream as wire;
use std net;
use std task;

fn main() -> result<unit> {
    let listener = net.tcp_listen("127.0.0.1:0")?;
    let limits = wire.Limits(2,0,5000,5000,15000);
    let stop = task.cancellation();
    let service = wire.Service(|req| wire.stream(200,"text/plain"),|req,index| {
        if index == 0 { return ok(some(b"first\n")); }
        if index == 1 { return ok(some(b"last\n")); }
        ok(none())
    });
    let jobs: task.Group<result<wire.Summary>> = task.group();
    task.submit(jobs,listener,|room| http.serve_streams(room,1,limits,stop,service));
    let get = http.request("GET","http://"+listener.address+"/")?;
    let response = http.send(http.client(1,10000)?,get,128)?;
    print(response.body);
    if let some(done) = task.next(jobs)? {
        let stats = done?;
        print(int_text(stats.completed));
    }
    net.listener_close(listener);
    ok(())
}
```

### `http.serve_streams`

Accept up to the given number of connections on a [TCP listener](net.md), or pass zero to continue until cancelled. The caller owns the listener. The server closes each accepted peer after one exchange. The service can produce fixed and chunked replies on different routes. It runs at most `limits.workers` exchanges concurrently. Set a total deadline that allows the last chunk to reach the client.

A request must pass [the codec's checks](http_stream.md#read-a-request) before `respond` runs. The service sees the original method. Handle `HEAD` like `GET` when choosing the reply. The server omits all content for HEAD. For a streamed GET it writes the headers first and calls `produce` only after the previous write succeeds. An error from `respond` returns an empty 500. An error after headers closes the stream without a completion marker.

Call `task.cancel(stop)` to interrupt acceptance and active exchanges, including pending RustV network or channel waits. The returned [summary](http_stream.md#set-connection-limits) accounts for each connection. Application callbacks must cooperate with cancellation. Use finite operations in foreign code. This local server speaks cleartext HTTP/1.1. It offers no TLS, keep-alive, protocol upgrade or pipelining. See [Weather relay](../web-forms.md#watch-a-recording-arrive) for a page and a resumable event feed.

## Stream an upload

See [Parcel](../web-forms.md#receive-a-delivery-in-parcel) for a complete multi-file upload application.

Use [a request sink](http_stream.md#accept-a-body) to write each block before asking for more. This loopback example accepts one PUT and publishes a staged file after the request ends. The application chooses the file name.

```rustv
use std fs;
use std http;
use std http_stream as wire;
use std io;
use std net;
use std task;

fn main() -> result<unit> {
    let tmp = fs.temporary()?;
    let file = fs.join(tmp.path,"notes");
    let app = wire.UploadHandler(|head| {
        if head.method != "PUT" || head.path != "/notes" { return err(404); }
        let ok(out) = io.stage(file) else { return err(500); };
        ok(wire.UploadSink(|block| {
            if is_err(io.write(out,block)) { return err(500); }
            ok(())
        },|req| {
            io.commit(out)?;
            wire.fixed(wire.reply(201,"text/plain",b"stored")?)
        }))
    });
    let listener = net.tcp_listen("127.0.0.1:0")?;
    let stop = task.cancellation();
    let limits = wire.Limits(1,67108864,10000,5000,30000);
    let jobs: task.Group<result<wire.Summary>> = task.group();
    task.submit(jobs,listener,|room| http.serve_uploads(room,1,limits,stop,app));
    let put = http.request("PUT","http://"+listener.address+"/notes")?;
    let reply = http.send(http.client(1,10000)?,http.text_body(put,"lake"),64)?;
    if let some(done) = task.next(jobs)? { let _ = done?; }
    net.listener_close(listener);
    let value = fs.read_text_bounded(file,16)?;
    print(f"{reply.status} {value}");
    ok(())
}
```

```text
201 lake
```

### `http.serve_uploads`

Serve one request per connection under the [streaming server limits](#stream-a-response). `max_body` is a decoded byte budget and can exceed 16 MiB. The server reads at most 16 KiB at a time. It calls `accept` once per valid header set and waits for each `write` before reading more. A supported `Expect: 100-continue` gets an interim response after acceptance if the body is still pending and no payload has arrived.

Reject early from `accept` or `write` with an HTTP status from 400 to 599. A 4xx counts as a rejection and a 5xx as a failure. Other error numbers become 500. `finish` returns a normal [response](http_stream.md#mix-response-types) after framing and trailers have passed validation. The request body field stays empty.

An interrupted request may leave the sink with only a prefix. Drop provisional output on failure and commit only in `finish`. A peer may disconnect after commit. Use application-specific identifiers if retries must avoid duplicate writes.

## Store resumable uploads

[Waypoint](../web-forms.md#resume-with-waypoint-and-carry) uses this handler to let clients continue after a restart. This loopback server handles one request under a temporary mount. The client omits the protocol version to exercise the error response.

```rustv
use std fs;
use std http;
use std http_stream as wire;
use std net;
use std task;

fn main() -> result<unit> {
    let folder = fs.temporary()?;
    let room = net.tcp_listen("127.0.0.1:0")?;
    let handler = wire.UploadHandler(|head| {
        if wire.headers(head,"host") != [room.address] { return err(400); }
        http.tus_store(head,folder.path,"/files",33554432)
    });
    let errors = wire.Rejections(|_,code| wire.tus_error(code));
    let limits = wire.Limits(1,1048576,10000,5000,20000);
    let stop = task.cancellation();
    let jobs: task.Group<result<wire.Summary>> = task.group();
    task.submit(jobs,room,|listener| {
        http.serve_uploads_with(listener,1,limits,stop,handler,errors)
    });
    let post = http.request("POST","http://"+room.address+"/files")?;
    let response = http.send(http.client(1,10000)?,post,64)?;
    if let some(done) = task.next(jobs)? { let _ = done?; }
    net.listener_close(room);
    print(int_text(response.status));
    print(option_ok_or(http.header(response,"Tus-Version"),"missing versions")?);
    ok(())
}
```

```text
412
1.0.0
```

### `http.serve_uploads_with`

Pass the same listener, connection count, limits, stop token and upload handler as `serve_uploads`, followed by [Rejections](http_stream.md#create-a-resumable-upload). Its callback can attach protocol headers or a small reply body to an `accept` or `write` failure. The status must match the failure and the reply must be fixed. A wrong status, streaming reply or callback error yields 500. The server handles malformed HTTP, read deadlines and framing limits before invoking application code.

### `http.tus_store`

Accept a request head, an existing application-owned directory, a mount path and a maximum total file size in bytes. Return a per-request sink or an HTTP error code. Use `http_stream.Rejections(|_,code| http_stream.tus_error(code))` with `serve_uploads_with` to include version headers on early failures. Set a separate per-request budget in `Limits`.

Use one stable root and size limit for a store. The mount path starts with a slash, contains nonempty segments of ASCII letters, digits, dots, underscores, hyphens or tildes, and has no trailing slash. Dot segments, query strings and paths longer than 1024 bytes are invalid. The handler serves [tus 1.0 creation and deferred length](http_stream.md#resume-an-upload).

| Method and path at `/files` | Result |
| --- | --- |
| `OPTIONS /files` | Discover extensions and maximum size. |
| `POST /files` | Create an empty upload and get its location. |
| `HEAD /files/ID` | Query the committed offset, metadata and length. |
| `PATCH /files/ID` | Append bytes at the current offset. A stale writer gets 409. |
| `GET /files/ID/content` | Read a complete file or [byte ranges](http_stream.md#resume-a-download). An unfinished upload returns 409. |
| `HEAD /files/ID/content` | Inspect the same download without receiving its bytes. |

Each successful change commits an immutable directory using [fs.publish_dir](fs.md#publish-a-complete-directory). No lock spans a network read. The service requires no-replace directory publication, available on supported Linux, macOS and Windows filesystems. A restart ignores abandoned temporary directories. A crash can leave these on disk. Manage space, file count, cleanup, authentication and access control in the application. Protect all routes, including content downloads. Keep the root outside any public file tree and prevent other programs from editing it. Server-assigned IDs and client-supplied metadata have no authority to grant access.

## Serve a file

A content handler can choose a different reader for every request. This example serves the last four bytes of a fixed sample file over loopback. The path comes from the program. Never turn request paths directly into file names.

```rustv
use std fs;
use std http;
use std http_stream as wire;
use std io;
use std net;
use std task;

fn main() -> result<unit> {
    let tmp = fs.temporary()?;
    let file = fs.join(tmp.path,"mix");
    let output = io.stage(file)?;
    io.write(output,b"beatwave")?;
    io.commit(output)?;
    let stamp = fs.file_stamp(file)?;
    let info = wire.Resource("text/plain",stamp.size,"\"v3\"",none(),false);
    let app = wire.Handler(|req| http.file_content(req,info,file,stamp));
    let limits = wire.Limits(2,0,5000,5000,15000);
    let stop = task.cancellation();
    let listener = net.tcp_listen("127.0.0.1:0")?;
    let jobs: task.Group<result<wire.Summary>> = task.group();
    task.submit(jobs,listener,|room| http.serve_content(room,1,limits,stop,app));
    let get = http.request("GET","http://"+listener.address+"/mix")?;
    let tail = http.set_header(get,"Range","bytes=-4")?;
    let response = http.send(http.client(1,10000)?,tail,64)?;
    print(f"{response.status} {response.body}");
    if let some(done) = task.next(jobs)? { let _ = done?; }
    net.listener_close(listener);
    ok(())
}
```

```text
206 wave
```

### `http.file_content`

Prepare [a download](http_stream.md#resume-a-download) from a regular file. Supply the request, resource metadata, application-selected file path and a [file stamp](fs.md). The stamp must match the declared length. A preliminary empty read checks the stamp even for HEAD and conditional requests. Each data read checks it again. A changed or missing file returns an error. Rebuild the metadata and tag before serving a new version.

### `http.serve_content`

Run a [handler](http_stream.md#mix-response-types) under the same connection limits, deadlines and cancellation rules as [http.serve_streams](#stream-a-response). One request can return a fixed reply, a chunk producer or a download. The server writes each frame before requesting the next. Failure before the first frame returns 500. A failed read after headers closes the connection with an incomplete body.

See [the file server](../../examples/web/download.rv) for a catalog with one entry. The example computes an entity tag once and limits access to the loopback interface. Local clients can read the entire selected file.
