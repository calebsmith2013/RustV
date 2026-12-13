# Generate, parse and inspect UUIDs

Keep a `uuid.Value` while processing identifiers, then choose the text or binary representation required by another system. See [identifiers](../identifiers.md) for a comparison of UUID versions and [other IDs](ids.md) for ULIDs and ObjectIds.

## Derive an identifier from a name

Use exactly the same namespace and bytes to reproduce an identifier across programs. For `example.com` in the DNS namespace, the version 5 result is `cfbff0d1-9375-5685-968c-48ce8b15ae17`.

```rustv playground
use std uuid;

fn main() -> result<unit> {
    let dns = uuid.namespace("dns")?;
    let name = b"example.com";
    print(uuid.hyphenated(uuid.v3(dns, name)));
    print(uuid.hyphenated(uuid.v5(dns, name)));
    return ok(());
}
```

```text
9073926b-929f-31c2-abc9-fad77ae3e8eb
cfbff0d1-9375-5685-968c-48ce8b15ae17
```

### `uuid.namespace`

Resolve `dns`, `url`, `oid` or `x500` without regard to ASCII case. Other values must parse as UUIDs. A misspelled name returns an error.

### `uuid.v3`

Derive a deterministic version 3 UUID using MD5 over the namespace and the supplied name bytes. Use this version when a peer expects version 3 identifiers.

### `uuid.v5`

Derive a deterministic version 5 UUID using SHA-1 over the namespace and exact name bytes. Normalize names before calling if your application treats different spellings as equivalent.

### `uuid.hyphenated`

Render the canonical lowercase UUID form with hyphens separating groups of 8, 4, 4, 4 and 12 hexadecimal digits.

## Convert between wire formats

Parse once, serialize to a 16-byte buffer and reconstruct the value. All three printed spellings represent the same UUID. The parser accepts each of them.

```rustv playground
use std uuid;

fn main() -> result<unit> {
    let id = uuid.parse("cfbff0d1-9375-5685-968c-48ce8b15ae17")?;
    let copy = uuid.from_bytes(uuid.bytes(id))?;
    print(uuid.simple(copy));
    print(uuid.braced(copy));
    print(uuid.urn(copy));
    return ok(());
}
```

```text
cfbff0d193755685968c48ce8b15ae17
{cfbff0d1-9375-5685-968c-48ce8b15ae17}
urn:uuid:cfbff0d1-9375-5685-968c-48ce8b15ae17
```

### `uuid.parse`

Parse a simple, hyphenated, braced or UUID URN spelling. Malformed digits or lengths return an error.

### `uuid.bytes`

Return all 16 bytes in UUID order. Use these bytes for a binary field or a lossless round trip.

### `uuid.from_bytes`

Reconstruct a UUID from exactly 16 bytes. Other buffer lengths fail.

### `uuid.simple`

Format 32 lowercase hexadecimal digits without separators.

### `uuid.braced`

Surround the canonical hyphenated UUID with a pair of braces.

### `uuid.urn`

Format the UUID as a URN beginning with `urn:uuid:`.

## Inspect version and variant bits

Print the two boundary values, then examine a known version 3 identifier. Its version number is three, its version name is `Md5` and its variant is `RFC4122`.

```rustv playground
use std uuid;

fn main() -> result<unit> {
    print(uuid.simple(uuid.nil()));
    print(uuid.simple(uuid.max()));
    let id = uuid.parse("9073926b-929f-31c2-abc9-fad77ae3e8eb")?;
    print(int_text(uuid.version(id)));
    if let some(name) = uuid.version_name(id) { print(name); }
    print(uuid.variant(id));
    return ok(());
}
```

```text
00000000000000000000000000000000
ffffffffffffffffffffffffffffffff
3
Md5
RFC4122
```

### `uuid.nil`

Return the all-zero UUID, commonly used as an explicit sentinel.

### `uuid.max`

Return the UUID with all 128 bits set, the upper boundary for UUID values.

### `uuid.version`

Extract the numeric version bits even when the library has no name for the version.

### `uuid.version_name`

Look up a recognized version label such as `Md5`. Unknown versions give `none()`.

### `uuid.variant`

Identify the layout variant from its marker bits. For example, standard version 5 UUIDs report `RFC4122`.

## Decode a timestamp and node

Use a version 1 UUID whose timestamp is exactly the Unix epoch. Both time readings print zero and the six node bytes print as `010203040506`. A random version 4 UUID would have none of these fields.

```rustv playground
use std encoding;
use std uuid;

fn main() -> result<unit> {
    let id = uuid.parse("13814000-1dd2-11b2-8000-010203040506")?;
    if let some(t) = uuid.timestamp(id) {
        print(int_text(t.seconds));
        print(int_text(t.nanos));
    }
    if let some(ms) = uuid.unix_ms(id) { print(int_text(ms)); }
    if let some(node) = uuid.node(id) { print(encoding.hex(node)); }
    return ok(());
}
```

```text
0
0
0
010203040506
```

### `uuid.timestamp`

Extract Unix `seconds` and fractional `nanos` from a time-bearing UUID. A UUID without a timestamp or with a time before the Unix epoch returns `none()`.

### `uuid.unix_ms`

Return the whole Unix milliseconds encoded by a UUID, dropping submillisecond precision. Missing, pre-epoch or unrepresentable times give `none()`.

### `uuid.node`

Extract the six node bytes from a version 1 or 6 UUID. Other versions return `none()`.

## Generate random and time-based UUIDs

Run locally for access to the clock and randomness. Version 4 is random. Versions 1, 6 and 7 encode time, with versions 6 and 7 arranging time near the front of the value.

```rustv
use std uuid;

fn main() {
    for id in [uuid.v1(), uuid.v4(), uuid.v6(), uuid.v7()] {
        print(text_join([int_text(uuid.version(id)), uuid.hyphenated(id)], " "));
    }
}
```

### `uuid.v1`

Generate a current-time version 1 UUID using the process’s shared random node. This uses the traditional Gregorian timestamp layout.

### `uuid.v4`

Generate a fresh random version 4 UUID. It carries neither a timestamp nor a node identifier.

### `uuid.v6`

Generate a version 6 UUID using a reordered Gregorian timestamp and the same process node as `uuid.v1`.

### `uuid.v7`

Generate a version 7 UUID with a leading Unix millisecond timestamp. Use `uuid.unix_ms` to inspect the encoded time.

## Share a node across time layouts

Generate a random node once and pass the same bytes to both time-based constructors. Both UUIDs will contain that node, even if the clock has advanced between calls.

```rustv
use std uuid;

fn main() -> result<unit> {
    let node = uuid.random_node();
    let a = uuid.v1_with_node(node)?;
    let b = uuid.v6_with_node(node)?;
    if uuid.node(a) == uuid.node(b) { print("Shared node"); }
    return ok(());
}
```

### `uuid.random_node`

Generate six random node bytes with the multicast bit set in the first byte. Store the result if multiple calls should share a node.

### `uuid.v1_with_node`

Generate a current-time version 1 UUID using the supplied node. The buffer must contain exactly six bytes.

### `uuid.v6_with_node`

Generate a current-time version 6 UUID with a caller-supplied six-byte node. Other lengths return an error.
