# Parse and resolve URLs

Keep addresses as `url.Value` while resolving relative references. Encode each path segment separately before joining a path. Send the final string with the [HTTP client](http.md).

## Build a URL from a path segment

A trailing slash makes the base a directory. The slash in `July/August` is part of a single name, so encode it before resolving the relative URL. The sample produces `https://example.org/data/July%2FAugust`.

```rustv
use std url;

fn main() -> result<unit> {
    let base = url.parse("https://example.org/data/")?;
    let name = url.segment("July/August");
    let next = url.resolve(base, name)?;
    print(url.text(next));
    if let some(domain) = url.host(next) { print(domain); }
    print(url.decode_segment(name)?);
    return ok(());
}
```

### `url.parse`

Parse an absolute URL into a reusable value. Relative input needs a base and will produce a parse error here.

### `url.resolve`

Resolve a relative or absolute reference against a parsed base. An absolute target can change the origin. An invalid reference or a base that cannot resolve it returns an error.

### `url.text`

Serialize a parsed URL to its normalized text form, including any query and fragment. Parsing can normalize the original spelling.

### `url.host`

Return the host portion without the port, or `none()` for a URL without a host.

### `url.segment`

Percent-encode the UTF-8 bytes of one path component. ASCII letters, digits and the four characters `-`, `.`, `_` and tilde pass through. Spaces become `%20`.

### `url.decode_segment`

Decode percent escapes into UTF-8 while preserving literal plus signs. Malformed escapes and invalid UTF-8 return errors.

## Follow a pagination link

Resolve a continuation relative to the current page, then check it against the original API prefix. The query changes from `page=1` to `page=2`.

```rustv
use std url;

fn main() -> result<unit> {
    let api = "https://example.org/v1";
    let page = "https://example.org/v1/items?page=1";
    print(url.scoped(api, page, "?page=2")?);
    return ok(());
}
```

### `url.scoped`

Resolve a target and require the result to stay within the HTTP or HTTPS base origin and path prefix. The prefix must end at a path boundary. Credentials, fragments and encoded slash, backslash or percent characters in the resulting path cause an error.

## Read a numeric address

An address literal has a canonical spelling and a sequence of bytes. This example compresses an IPv6 address and prints an IPv4 address in network byte order. It performs no network requests.

[Embedded modules](../embedded.md#scope) can use `url.ip` and `url.Ip` directly. To use the example in a synchronous module, omit the encoding import and print `v4.text` instead of calling `encoding.hex`.

```rustv playground
use std url;
use std encoding;

fn main() {
    if let some(v6) = url.ip("2001:0DB8:0:0:0:0:0:1") { print(v6.text); }
    if let some(v4) = url.ip("192.0.2.10") { print(encoding.hex(v4.octets)); }
}
```

```text
2001:db8::1
c000020a
```

### `url.ip`

Parse a bare IPv4 or IPv6 literal into an optional [`url.Ip`](../api-types.md#urlip). Hostnames, ports, brackets, zone identifiers and surrounding whitespace give `none()`. When sorting numeric addresses, compare the version first and then the octets.
