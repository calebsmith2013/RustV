# Identifiers

Choose an identifier by how you need to use it. Keep the typed value while parsing or comparing it. Select a text or byte representation at the boundary of the program.

| Need | Call | Result |
| --- | --- | --- |
| Generate an independent UUID | `uuid.v4()` | `uuid.Value` |
| Order identifiers by creation time | `uuid.v7()` | `uuid.Value` |
| Derive the same UUID from the same namespace and bytes | `uuid.v5(namespace, name)` | `uuid.Value` |
| Read a sortable base32 identifier | `ids.parse_ulid(text)?` | `ids.Ulid` |
| Generate a 24-digit hexadecimal ObjectId | `ids.object_id()` | `ids.ObjectId` |
| Generate a short text label | `ids.nanoid(12)?` | `text` |

## Start with a name

[Run this example in your browser](index.html#play/names). The DNS namespace and the bytes of `example.com` select the same UUID on every run.

```rustv
use std uuid;

fn main() -> result<unit> {
    let namespace = uuid.namespace("DNS")?;
    let value = uuid.v5(namespace, b"example.com");
    let printed = uuid.hyphenated(value);
    if uuid.parse(printed)? != value { return err("round trip failed"); }
    print(printed);
    return ok(());
}
```

The result is `cfbff0d1-9375-5685-968c-48ce8b15ae17`. For a variable of type `text`, import `std encoding` and call `encoding.bytes(name)`. Changing case, normalizing Unicode or adding a newline changes the input. `uuid.namespace` recognizes DNS, URL, OID and X500 in any ASCII case. A custom namespace uses the same syntax as `uuid.parse`.

## UUID generation

| Function | Behavior |
| --- | --- |
| `uuid.nil()`, `uuid.max()` | Return the all-zero or all-one value. |
| `uuid.v1()`, `uuid.v6()` | Combine time with a shared random six-byte node. Version 6 reorders the time fields. |
| `uuid.random_node()` | Return six new bytes with the multicast bit set. |
| `uuid.v1_with_node(bytes)?`, `uuid.v6_with_node(bytes)?` | Require exactly six bytes. The supplied node is visible in the identifier. |
| `uuid.v3(namespace, bytes)`, `uuid.v5(namespace, bytes)` | Use the MD5 or SHA-1 name-based UUID construction for compatibility with other applications. |
| `uuid.v4()` | Generate a random UUID. |
| `uuid.v7()` | Generate a UUID carrying Unix milliseconds. |

The browser supports the deterministic constructors and inspection. Clock and random generation require a native SDK.

## Formatting and inspection

`uuid.hyphenated(value)` writes lowercase hex in five groups. Use `simple` to remove separators, `braced` for braces or `urn` for a `urn:uuid:` prefix. Apply `text.upper` to change the letter case. `uuid.bytes` returns 16 bytes in network order. `uuid.from_bytes(data)?` rejects a buffer of any other size.

`uuid.version` returns the numeric version field. `uuid.version_name` returns an optional descriptive label, such as `Random` for version 4. `uuid.variant` reports the layout, for example `RFC4122`. `uuid.node` returns the optional node bytes for versions 1 and 6.

`uuid.timestamp(value)` returns `option<uuid.Timestamp>` with `seconds` and `nanos` since the Unix epoch. `uuid.unix_ms` combines them and drops the submillisecond part. A value without a timestamp or one earlier than the Unix epoch returns `none()`. A timestamp can stay readable at its original precision with `time.format_utc(seconds, nanos)?`.

```rustv
use std time;
use std uuid;

fn main() -> result<unit> {
    let value = uuid.v7();
    if let some(stamp) = uuid.timestamp(value) {
        print(time.format_utc(stamp.seconds, stamp.nanos)?);
    }
    return ok(());
}
```

## Sortable ULIDs

Use `ids.ulid()` for an independent value. To generate an increasing series, create one `ids.Sequence` and pass it to `ids.next`. Copies share the same sequence. Use the returned order within a process. Other generators have independent state.

```rustv
use std ids;

fn main() -> result<unit> {
    let sequence = ids.sequence();
    for i in 0..5 {
        let value = ids.next(sequence)?;
        print(ids.ulid_text(value));
    }
    return ok(());
}
```

`ids.ulid_text` uses 26 base32 characters. `ids.parse_ulid` accepts either letter case and rejects overflow in the leading digit. `ids.ulid_ms` returns the 48-bit creation time. `ids.ulid_from_parts(unix_ms, entropy)?` needs ten entropy bytes. `ids.ulid_bytes` and `ids.ulid_from_bytes` round-trip 16 bytes.

## ObjectIds and short text

`ids.object_id()` creates a BSON ObjectId. Use `ids.object_text` and `ids.parse_object` for the hexadecimal representation, `ids.object_bytes` and `ids.object_from_bytes` for the 12-byte layout. `ids.object_ms` returns milliseconds with one-second resolution.

`ids.nanoid(length)?` uses a URL-friendly alphabet. `ids.nanoid_with(length, alphabet)?` accepts 2 through 128 distinct ASCII characters. Both functions require a length from 1 through 65,536. Zero and multibyte alphabets could leave the underlying generator waiting for a byte length it will never reach.

`ids.cuid1()?` and `ids.cuid2()` generate text. `ids.is_cuid1` and `ids.is_cuid2` recognize shapes. Several identifier formats can match the same text. If a data source tells you the type, parse that type directly.

See the [identifier API](api/uuid.md) and [executable SDK tests](../tests/identifiers.rv) for conversions, size checks and failure behavior.
