# Serve a page on loopback

Use the [standalone kit](../toolchain.md#use-packages-in-a-standalone-command), the release SDK or select `--package local_http` in a [portable SDK](../portable-sdk.md). This [local HTTP listener](../local-http.md) accepts GET and HEAD requests from the same machine. Only serve information that other local users may read.

The listener accepts `GET` and `HEAD` without a body, with a local `Host`
matching the bound port. Its request line and headers together have a 16 KiB
limit, with at most 64 fields. The shared [HTTP decoder](http_stream.md)
checks the request before your program receives it.

## Answer one request

Run the program and open the address it prints within 30 seconds. The first request gets a plain text greeting or a 404 response. On timeout the program simply closes the listener.

```rustv
use sdk local_http;
use std io;

fn main() -> result<unit> {
    let site = await_rust(local_http.listen(0))?;
    let welcome = local_http.page(200, "text", "Hello from RustV")?;
    let missing = local_http.page(404, "text", "Unknown path")?;
    io.write_line(text_join(["http://127.0.0.1:", int_text(site.port), "/"], ""))?;
    if let some(request) = await_rust(local_http.next(site, 30000))? {
        let page = if request.path == "/" { welcome } else { missing };
        local_http.reply(request, page)?;
    }
    return await_rust(local_http.shutdown(site));
}
```

### `local_http.listen`

Bind an IPv4 loopback listener and return its handle. Pass zero to request an available port. Read `site.port` for the selected port.

### `local_http.page`

Prepare a reusable response with a status from 200 through 599 and a body of at most 16 MiB. Choose `text`, `html`, `css` or `json`. Use an empty body with status 204, 205 or 304.

### `local_http.next`

Wait for one request. A positive timeout in milliseconds up to one day returns `none()` when it expires. Pass zero to wait indefinitely.

### `local_http.reply`

Hand a prepared page to the connection. Copies of one request share a single opportunity to reply. A duplicate reply or a closed connection returns an error.

### `local_http.shutdown`

Stop accepting connections and allow pending requests up to two seconds to finish. Wait for shutdown with `await_rust`. If the wait is interrupted, call `shutdown` again on a copy of the same listener to finish waiting.

Dropping the last listener also stops new connections and lets pending replies finish while the runtime is running. Use `shutdown` before exiting to wait for those replies and check for errors.
