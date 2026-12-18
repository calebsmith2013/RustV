# HTTP clients and local servers

`use std http;` requires the full native SDK or a development build. The one-line installer provides [`sdk local_http`](local_http.md) for local GET and HEAD requests. Check the modules in your installation with `rustv --modules`.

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

Download and decode a URL as text using the client’s normal redirect policy. Transport failures and HTTP client or server errors produce an error result.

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

Request a bounded UTF-8 body and retain the response status and headers. Redirects and HTTP error statuses remain visible to the caller. Invalid headers, transport errors, invalid UTF-8 and bodies over `limit` bytes fail the request. The connection timeout is 15 seconds and the request timeout is 60 seconds.

### `http.header`

Look up one response header by name, ignoring case. Missing values and values that cannot be read as header text give `none()`.

### `http.link`

Find a target by relation in the response’s Link headers. The result can be relative. A missing relation gives `none()`.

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

Retry a bounded text request up to three times for transient failures. Eligible responses include 408, 429, 500, 502, 503, 504 and rate-limited 403. The client can use server timing hints, with a 30-second cap. Inspect the returned status after the last attempt.

### `http.get_retry_all`

Retry transport failures and any HTTP status of 400 or higher with explicit timing. `retries` counts extra attempts. A server retry hint can extend the delay. The final HTTP error response carries an empty body. Unresolved transport errors still propagate.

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

Append a query pair using UTF-8 form encoding. Duplicate keys retain their order. Pass unescaped text.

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

Serialize a value and replace the request body. The default media type is `application/json`.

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

### `http.serve`

Pass a listener, a connection count and a named function taking one `http.Request` and returning `result<http.Reply>`. Each connection serves one request. With a positive count, the server waits for all accepted connections to finish before returning. A count of zero keeps the listener running. At most 32 connections run concurrently. Each has a 30-second deadline covering input, handler and output.

The request exposes `method`, the escaped `path`, the raw `query` without its question mark and `body` as bytes. Use `url.decode_segment` after splitting paths into [individual segments](url.md#build-a-url-from-a-path-segment). A handler returning `err(message)` sends an empty 500 response without exposing the message to the client.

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
