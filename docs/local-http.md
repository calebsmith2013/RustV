# Loopback HTTP for local applications

The `local_http` SDK package provides a read-only HTTP/1 listener for a
local viewer. It binds to IPv4 loopback and accepts GET and HEAD. Use it
only for content that clients on that computer may read. It has no user
authentication, remote bind mode or TLS. The package does not serve files
or interpret a URL as a filesystem path.

The full development SDK includes `local_http`. Select `--package local_http`
when preparing a [portable SDK](portable-sdk.md). Application builds link precompiled Hyper and Tokio. See
[the executable fixture](../tests/local_http.rv) for a complete example.

```rustv
use sdk local_http;

fn main() -> result<unit> {
    let site = await_rust(local_http.listen(0))?;
    print(int_text(site.port));
    let greeting = local_http.page(200, "text", "Hello")?;
    let missing = local_http.page(404, "text", "Not found")?;
    if let some(request) = await_rust(local_http.next(site, 30000))? {
        if request.path == "/" { local_http.reply(request, greeting)?; }
        else { local_http.reply(request, missing)?; }
    }
    return await_rust(local_http.shutdown(site));
}
```

- `listen(port)` returns a listener with the actual `port`. Pass zero to
  let the system choose a port. Use the numeric loopback address or
  `localhost` with that port as the HTTP Host.
- `page(status, kind, text)` checks the status and prepares a shared
  response body of up to 16 MiB. Available kinds are `text`, `html`,
  `json` and `css`. Render or escape dynamic content in the application.
  Responses disable caching and client-side scripts.
- `next(site, milliseconds)` waits for one request. A timeout of zero
  waits indefinitely. A positive timeout up to one day returns `none()`
  on expiry. Request fields are `method`, `path` and `query`. The path
  and query preserve percent escapes. No body or private header is passed
  to the program.
- `reply(request, page)` hands the response to the connection task.
  Request copies share the right to reply once. A second reply or a
  closed connection returns an error. HEAD omits the body on the wire.
  Dropping an unanswered request yields 503.
- `shutdown(site)` stops accepting connections and allows up to two
  seconds for pending connections to drain. Dropping every listener
  handle also signals the worker. At most 32 connections run at once.
  Each serves one request with a 15-second total time limit, a 16 KiB
  HTTP buffer and a 64-header limit.

## Tests

Run the package tests and then the end-to-end fixture with a native kit.

```sh
cargo test --locked --manifest-path stdlib/Cargo.toml -p local_http
python3 tests/local_http.py build/kit/rustv0 build/kit/rustv1
```

The fixture makes temporary loopback requests from the same machine.
Use Windows executable suffixes when appropriate.
