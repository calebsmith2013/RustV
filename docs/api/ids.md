# Work with sortable and short identifiers

Use ULIDs for millisecond timestamps, ObjectIds for BSON records, or NanoIDs and CUIDs for text fields. These calls use the native SDK. See [the identifier guide](../identifiers.md) and [UUIDs](uuid.md) for related formats.

## Encode a known ULID

Use a timestamp of one millisecond and ten zero bytes as a reproducible fixture. The printed text is `00000000010000000000000000`. Decode both forms to check the same timestamp survives.

```rustv
use std ids;

fn main() -> result<unit> {
    let id = ids.ulid_from_parts(1, hex"00000000000000000000")?;
    let printed = ids.ulid_text(id);
    print(printed);
    let parsed = ids.parse_ulid(printed)?;
    let copy = ids.ulid_from_bytes(ids.ulid_bytes(parsed))?;
    print(int_text(ids.ulid_ms(copy)));
    return ok(());
}
```

### `ids.ulid_from_parts`

Build a ULID from a 48-bit Unix millisecond value and exactly ten bytes of entropy. Larger timestamps or other buffer lengths fail.

### `ids.ulid_text`

Format a ULID as 26 uppercase Crockford Base32 digits. Canonical spellings sort by timestamp and then by entropy.

### `ids.parse_ulid`

Decode a 26-character ULID, accepting lowercase letters. The first digit must be between zero and seven so the value fits in 128 bits.

### `ids.ulid_bytes`

Return the 16-byte representation with the six timestamp bytes first in big-endian order.

### `ids.ulid_from_bytes`

Construct a ULID from its 16-byte representation. A short or oversized buffer returns an error.

### `ids.ulid_ms`

Extract the encoded Unix timestamp in whole milliseconds.

## Issue increasing ULIDs

Generate one independent ID, then obtain two successive values from the same generator. Only the pair from the shared sequence has a guaranteed generation order.

```rustv
use std ids;

fn main() -> result<unit> {
    print(ids.ulid_text(ids.ulid()));
    let source = ids.sequence();
    let a = ids.ulid_text(ids.next(source)?);
    let b = ids.ulid_text(ids.next(source)?);
    if a < b { print("In order"); }
    return ok(());
}
```

### `ids.ulid`

Generate a ULID using the current time and fresh random bits. Independent calls in the same millisecond can sort in either order.

### `ids.sequence`

Create a monotonic ULID generator. Copies share the same generation state. Separate generators advance independently.

### `ids.next`

Advance a shared sequence and return the next increasing ULID. An unavailable generator or exhausted monotonic range returns an error.

## Exchange a BSON ObjectId

Round-trip a generated ObjectId through both text and bytes. The timestamp is expressed in milliseconds with one-second resolution, so the last three digits are zero.

```rustv
use std ids;

fn main() -> result<unit> {
    let id = ids.object_id();
    let label = ids.object_text(id);
    print(label);
    let parsed = ids.parse_object(label)?;
    let copy = ids.object_from_bytes(ids.object_bytes(parsed))?;
    print(int_text(ids.object_ms(copy)));
    return ok(());
}
```

### `ids.object_id`

Create a BSON ObjectId containing a timestamp, a process-specific random value and a counter.

### `ids.object_text`

Format the 12-byte ObjectId as 24 lowercase hexadecimal characters.

### `ids.parse_object`

Parse a hexadecimal ObjectId using either letter case. Invalid digits or a length other than 24 characters return an error.

### `ids.object_bytes`

Extract the original 12 bytes, including the timestamp prefix.

### `ids.object_from_bytes`

Rebuild an ObjectId from exactly 12 bytes. Any other buffer length fails.

### `ids.object_ms`

Convert the embedded Unix seconds to milliseconds. The encoded timestamp has no subsecond component.

## Choose a short alphabet

The first name uses the default URL-friendly alphabet. The second contains eight symbols drawn only from a custom selection that avoids similar-looking letters and digits.

```rustv
use std ids;

fn main() -> result<unit> {
    print(ids.nanoid(21)?);
    print(ids.nanoid_with(8, "23456789ABCDEFGHJKLMNPQRSTUVWXYZ")?);
    return ok(());
}
```

### `ids.nanoid`

Generate a random NanoID with the requested character count from the default alphabet. Valid lengths range from 1 through 65,536.

### `ids.nanoid_with`

Generate a NanoID from 2 through 128 distinct ASCII characters. Duplicate or non-ASCII characters and lengths outside 1 through 65,536 return errors.

## Check CUID formats

Generate one identifier of each generation and test it with the matching format check. These predicates recognize spelling only. A successful match says nothing about who issued the value.

```rustv
use std ids;

fn main() -> result<unit> {
    let first = ids.cuid1()?;
    let second = ids.cuid2();
    if ids.is_cuid1(first) { print(first); }
    if ids.is_cuid2(second) { print(second); }
    return ok(());
}
```

### `ids.cuid1`

Generate a first-generation CUID string for compatibility with existing data. Use `ids.cuid1()?` to unwrap the `result<text>`.

### `ids.cuid2`

Generate a new second-generation CUID string with the library’s default length.

### `ids.is_cuid1`

Test whether ASCII text matches the first-generation CUID format. Non-ASCII input returns false.

### `ids.is_cuid2`

Test a text value against the second-generation CUID format. Use the predicate corresponding to the stored generation.
