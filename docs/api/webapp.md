# Route requests and decode form data

Use `std webapp` to handle request data without opening a socket. The same code runs in a native server, a synchronous module and a browser. The [HTTP server](http.md#dispatch-a-request) connects this module to actual connections. [HTML](html.md) renders the same [forms](forms.md) as a Lantern panel.

## Match a path and build a link

A literal segment wins over a named capture, which wins over a tail. Given both `/post/new` and `/post/:id`, a request for `/post/new` always asks for the literal route, even when its method differs. Register routes once and reuse the table.

```rustv playground
use std webapp as w;

fn main() -> result<unit> {
    let routes = w.router([
        w.Route("read","GET","/post/:id"),
        w.Route("write","POST","/post/:id"),
        w.Route("new","GET","/post/new"),
        w.Route("assets","GET","/files/*path")
    ])?;
    let path = "/post/winter%20sun";
    print(text_join(w.segments(path)?," / "));
    let hit = w.dispatch(routes,"HEAD",path)?;
    print(hit.name + " " + w.parameter(hit,"id")?);
    print(w.build_path(routes,hit.name,hit.params)?);
    print(text_join(hit.allowed,", "));
    let files = w.dispatch(routes,"GET","/files/red/fox.png")?;
    print(w.parameter(files,"path")?);
    ok(())
}
```

```text
post / winter sun
read winter sun
/post/winter%20sun
GET, HEAD, OPTIONS, POST
red/fox.png
```

### `webapp.Route`

Declare a name, method and pattern. Names and captures start with an ASCII letter or underscore, followed by letters, digits, underscores or hyphens, up to 128 bytes. A method contains 1 to 32 uppercase ASCII letters, digits or hyphens.

### `webapp.router`

Check up to 4,096 declarations. Start each pattern with `/`. Write `:name` for one segment and a final `*name` for zero or more segments. Percent-encode literal leading colons or stars. Repeated route names, repeated captures and indistinguishable patterns for a method are errors. An exact end takes priority over an empty tail.

### `webapp.segments`

Split an absolute path before decoding each segment once. The root gives an empty list. Reject queries, fragments, empty segments, dot segments, encoded separators, backslashes, ASCII controls, malformed escapes and invalid UTF-8. The encoded path can contain up to 8,192 bytes and 128 segments. A plus sign stays a plus sign.

### `webapp.dispatch`

Look up a method and path without its query string. An invalid path or method is an error. Otherwise inspect `status`. A successful match has `Found`, a route name and decoded parameters. The other outcomes are `NotFound`, `MethodNotAllowed` and `Options`. A GET route supplies a HEAD fallback. Explicit HEAD and OPTIONS routes win over these defaults. The sorted `allowed` list includes the defaults.

### `webapp.parameter`

Return a decoded capture or an error for an unknown name. A tail joins decoded segments with slashes.

### `webapp.build_path`

Generate an escaped path from a name and parameter map. Supply exactly the expected keys. A slash can separate tail segments. Building a path reserved for a different route returns an error.

## Keep repeated query values

Query strings omit the leading question mark. Each pair preserves its position, including repeated keys. The [form encoding rules](https://url.spec.whatwg.org/#urlencoded-parsing) use a plus for a space. This decoder also rejects malformed escapes and invalid UTF-8.

```rustv playground
use std webapp as w;
use std forms as f;

fn main() -> result<unit> {
    let pairs = w.query("tag=sun&tag=sea&title=A+%2B+B")?;
    print(text_join(w.values(pairs,"tag")," / "));
    print(option_unwrap_or(w.single(pairs,"title")?,""));
    print(w.encode_query(pairs)?);
    let order = f.create([f.input("name","Name","",40), f.toggle("rush","Rush",true)])?;
    let sent = w.bind_form(order,"name=Jo+Lee")?;
    print(w.encode_form(sent)?);
    ok(())
}
```

```text
sun / sea
A + B
tag=sun&tag=sea&title=A+%2B+B
name=Jo+Lee
```

### `webapp.query`

Decode up to 1 MiB and 4,096 pairs. Ignore empty entries between ampersands. A key without an equals sign has an empty value.

### `webapp.values`

Collect every value associated with a key in order.

### `webapp.single`

Return `none()` when absent and `some(value)` for one occurrence. A duplicate gives an error.

### `webapp.encode_query`

Encode ordered pairs for a query or a UTF-8 URL-encoded form body. Apply the same size and count limits as `query`.

### `webapp.bind_form`

Decode a body and [bind](forms.md#read-a-complete-submission) the fields. Reject unknown, duplicate or disabled fields. A well-formed submission can still need corrections. Check `forms.valid` before committing.

### `webapp.encode_form`

Encode a valid form in declaration order, omitting disabled fields and unchecked boxes.

## Choose a representation

Use media ranges to choose a format, then check whether a client already has that representation or only needs part of it.

Header readers accept up to 8,192 bytes, including surrounding whitespace. Only spaces and horizontal tabs count as optional whitespace. Remove the line ending before passing a field value. Whitespace inside a quoted media parameter is part of its value.

```rustv playground
use std webapp as w;

fn main() -> result<unit> {
    let offers = ["text/html","application/json"];
    let chosen = w.negotiate("text/*;q=0.3, application/json",offers)?;
    print(option_unwrap_or(chosen,"unavailable"));
    let coding = w.negotiate_encoding(some("gzip, identity;q=0.2"),["identity","gzip"])?;
    print(option_unwrap_or(coding,"unavailable"));
    print(w.content_type("TEXT/plain; charset=UTF-8")?);
    let part = w.byte_range("bytes=-3",10);
    print(f"{part.start}..{part.end}");
    print(if w.etag_matches("W/\"a\"","\"a\"",false) { "cached" } else { "send" });
    ok(())
}
```

```text
application/json
gzip
text/plain
7..10
cached
```

### `webapp.content_type`

Read a concrete media type and subtype, lowercased. The optional charset must be UTF-8. Other parameters are outside this text reader.

### `webapp.negotiate`

Select a server offer using an Accept header. Use concrete types, `type/*` or `*/*` with optional `q` weights from zero to one with at most three fractional digits. Match media parameters such as `format=flowed` on the offer. Quoted values can contain separators. Charset comparisons ignore case. The [most specific matching range](https://www.rfc-editor.org/rfc/rfc9110.html#section-12.5.1) sets an offer's weight. Break ties between offers in server order. An empty header accepts all. Zero weights exclude offers. Return `none()` if none qualify. Accept up to 256 ranges and 256 offers.

### `webapp.byte_range`

Parse a [single byte range](https://www.rfc-editor.org/rfc/rfc9110.html#section-14.1.2) against a representation length. The result uses an exclusive `end`. A valid range outside a nonempty representation is `Unsatisfiable`. Serve the entire representation for empty data, multiple ranges, unknown units or malformed syntax.

### `webapp.etag_matches`

Compare a list of entity tags with a single quoted tag. Set `strong` to reject matches involving weak tags. A wildcard matches an existing representation. Invalid input gives `false`.

## Choose a content coding

Check an absent field, an empty value, a preference and a request that excludes every offer.

```rustv playground
use std webapp as w;

fn main() -> result<unit> {
    let available = ["gzip", "br", "identity"];
    for header in [none(), some(""), some("br, gzip;q=0.2"), some("*;q=0")] {
        let choice = w.negotiate_encoding(header,available)?;
        print(option_unwrap_or(choice,"declined"));
    }
    ok(())
}
```

```text
gzip
identity
br
declined
```

### `webapp.negotiate_encoding`

Choose a representation from an [Accept-Encoding field](https://www.rfc-editor.org/rfc/rfc9110.html#section-12.5.3).
List the available codings in server preference order. Include `identity`
when the original bytes are available. The result preserves the spelling
of the selected offer.

An absent field (`none()`) permits any coding. An empty field permits only
the original bytes. An explicit weight takes precedence over `*`. Zero
excludes an offer. An implicit `identity` is the fallback unless `*;q=0`
excludes it. The highest positive weight wins, with ties in server order.
A valid request with no acceptable offer returns `ok(none())`.

Names are ASCII tokens of up to 128 bytes. Comparisons ignore case and
recognize `x-gzip` and `x-compress` as aliases. The field can contain up
to 8,192 bytes and 256 comma-separated items including empty ones. List
at most 256 distinct offers. An invalid weight, conflicting duplicate,
wildcard offer or malformed name returns an error.

The [HTTP server](http.md#serve-precompressed-content) can select the
bytes and handle conditional requests for you.

## Share a typed endpoint with a client

Describe a request once, build a client request and pass it through the same decoder that the server uses. [The HTTP helpers](http.md#connect-a-service) handle the network boundary in the full SDK.

```rustv playground
use std webapp as w;

fn main() -> result<unit> {
    let route = w.Route("reserve", "POST", "/rooms/:id");
    let api = w.service([w.Endpoint(route, [
        w.Param("id", w.Location::Path, w.Format::Unsigned, true, 1, 100),
        w.Param("notify", w.Location::Query, w.Format::Boolean, false, 0, 1),
        w.Param("name", w.Location::Form, w.Format::String, true, 1, 50)
    ], 512)])?;
    let args = w.Arguments(map["name" => "Lee + Kay"], map["id" => 7],
        map["notify" => true]);
    let sent = w.client(api, "reserve", args)?;
    print(sent.path + "?" + sent.query);
    print(sent.body);
    let found = w.dispatch(w.routes(api), sent.method, sent.path)?;
    let read = w.receive(api, sent)?;
    if read != w.Call(found.name, args) { return err("round trip"); }
    let bad = w.Request("POST", sent.path, "notify=true&notify=false", sent.media, sent.body);
    if is_err(w.receive(api, bad)) && is_err(w.client(api, "reserve", w.arguments())) {
        print("rejected");
    }
    let spec = w.openapi(api, "Rooms", "1")?;
    if text_contains(spec, "/rooms/{id}") { print("documented"); }
    ok(())
}
```

```text
/rooms/7?notify=true
name=Lee+%2B+Kay
rejected
documented
```

### `webapp.Param`

Declare a name, location (`Path`, `Query` or `Form`), format, required flag and inclusive limits. `String` limits count Unicode scalars up to 262,144. Use a positive minimum for a path string. `Unsigned` uses canonical unsigned decimal, including zero when permitted. `Boolean` requires bounds `0` and `1` and accepts only `true` or `false`.

### `webapp.Endpoint`

Pair a named route with up to 64 distinct parameters and a body limit in bytes. Set the limit to zero when there are no form fields. URL-encoded forms accept 1 to 1,048,576 encoded bytes of capacity on POST, PUT and PATCH.

### `webapp.service`

Compile 1 to 256 endpoints with up to 2,048 parameter declarations in total. Each capture needs one required path parameter. Methods sharing a path template must use the same capture names. Use GET, HEAD, POST, PUT, PATCH, DELETE, OPTIONS or TRACE. For wildcard tails or custom methods use `webapp.router` directly.

### `webapp.routes`

Get the checked router for `dispatch`. This preserves automatic HEAD fallback, OPTIONS and the allowed method list for handling unmatched requests.

### `webapp.Arguments`

Supply three maps keyed by parameter name, in the order strings, unsigned numbers and flags. Omit absent optional fields. Each key belongs in one map only.

### `webapp.arguments`

Create three empty maps ready for `put`.

### `webapp.client`

Construct a request by endpoint name without opening a socket. Validate the supplied types, values and encoded lengths. Escape individual path components and encode query and form pairs in declaration order. A path reserved by a literal route is an error.

### `webapp.Request`

Keep the method, absolute path, raw query without `?`, content type and raw UTF-8 body separate. Use empty strings for missing fields.

### `webapp.receive`

Dispatch the request and bind its validated values. Query strings accept up to 8,192 bytes. Reject repeated names after decoding, misplaced or unknown keys, malformed escapes, invalid media types, control characters and out-of-range values. An absent optional body may omit the content type. Reject a media type on a bodyless endpoint.

### `webapp.Call`

Pair the resolved operation name with its typed arguments. Constructing a value directly skips validation. Use `receive` for incoming requests.

### `webapp.openapi`

Generate a compact [OpenAPI 3.1.1](https://spec.openapis.org/oas/v3.1.1.html) JSON description of the declared request shapes. Provide a title and version up to 512 and 128 bytes respectively. The `x-rustv-max-bytes` extension records the form byte budget. The service still enforces wire rules such as canonical decimal spelling and duplicate rejection. Supply response schemas, authentication and deployment information separately.
