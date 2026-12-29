# Encode and decode CBOR

Import `use std cbor;` to read and write the Concise Binary Object Representation of [RFC 8949](https://www.rfc-editor.org/rfc/rfc8949). CBOR stores the same kinds of values as JSON, plus byte strings, tags and the full range of 64-bit integers, in a compact binary form. Sensors, CoAP and MQTT payloads, COSE signatures, WebAuthn attestations and CBOR Web Tokens use it. The [module is written in RustV](../../core/cbor/cbor.rv) and also works in [synchronous modules](../embedded.md#scope) and compiled WebAssembly.

A [`cbor.Value`](../api-types.md#cborvalue) holds one data item. Build values with these functions, check `kind` and read them back with the matching accessor:

| Kind | Build with | Read with | CBOR | Diagnostic notation |
| --- | --- | --- | --- | --- |
| `unsigned` | `unsigned(int n)` | `as_unsigned` | major type 0, the integer `n` | `500` |
| `negative` | `negative(int n)` | `as_negative` | major type 1, the integer `-1 - n` | `-3` for `negative(2)` |
| `unsigned` or `negative` | `integer(i64 value)` | `as_i64` | major type 0 or 1 | `-3` |
| `bytes` | `byte_string(bytes data)` | `as_bytes` | major type 2 | `h'0102'` |
| `text` | `text_string(text value)` | `as_text` | major type 3, UTF-8 | `"porch"` |
| `array` | `list_of(list<cbor.Value> items)` | `items` | major type 4 | `[1, 2]` |
| `map` | `map_of(list<cbor.Entry> entries)` | `entries`, `lookup`, `field` | major type 5, keys of any kind | `{"a": 1}` |
| `tag` | `tag(int number, cbor.Value content)` | `tag_number`, `untag` | major type 6 | `1(1363896240)` |
| `simple` | `simple(int n)` | `as_simple` | major type 7, values 0–19 and 32–255 | `simple(16)` |
| `bool`, `null`, `undefined` | `boolean(bool flag)`, `null()`, `undefined()` | `as_bool` | simple values 20–23 | `true`, `null`, `undefined` |
| `float` | `float(f64 x)` | `as_float` | half, single or double precision | `1.5`, `NaN`, `-Infinity` |

## Encode and decode a value

`encode` writes the preferred serialization: every integer and length in its shortest form, every float in the shortest of half, single and double precision that keeps its value, and definite lengths throughout. `decode` reads one complete item and also accepts longer integer forms, every float width and indefinite-length strings, arrays and maps. `diagnostic` prints a value in the notation of RFC 8949 section 8.

```rustv
use std cbor;
use std bytes;
use std encoding;

fn main() -> result<unit> {
    let reading = cbor.map_of([
        cbor.Entry(cbor.text_string("sensor"), cbor.text_string("porch")),
        cbor.Entry(cbor.text_string("celsius"), cbor.float(21.5f64)),
        cbor.Entry(cbor.text_string("samples"), cbor.list_of([cbor.integer(-3i64), cbor.unsigned(500)])),
    ]);
    let data = cbor.encode(reading)?;
    print(f"{bytes.len(data)} bytes: {encoding.hex(data)}");
    let back = cbor.decode(data)?;
    print(cbor.diagnostic(back));
    print(f"{back == reading} {cbor.kind(back)}");
    print(text_join([for pair in cbor.entries(back) { option_ok_or(cbor.as_text(pair.key), "expected a text key")? }], ", "));
    print(cbor.diagnostic(cbor.decode(hex"9f018202039f0405ffff")?));
    print(cbor.diagnostic(cbor.decode(hex"7f657374726561646d696e67ff")?));
    if let err(problem) = cbor.decode(hex"1801ffff") { print(problem); }
    ok(())
}
```

```text
38 bytes: a36673656e736f7265706f7263686763656c73697573f94d606773616d706c657382221901f4
{"sensor": "porch", "celsius": 21.5, "samples": [-3, 500]}
true map
sensor, celsius, samples
[1, [2, 3], [4, 5]]
"streaming"
2 bytes follow the CBOR item
```

### `cbor.Entry`

A map entry with a `cbor.Value key` and a `cbor.Value value`. A map keeps its entries in order.

### `cbor.unsigned`

`unsigned(int n) -> cbor.Value` returns the unsigned integer `n`.

### `cbor.text_string`

`text_string(text value) -> cbor.Value` returns a text string.

### `cbor.list_of`

`list_of(list<cbor.Value> items) -> cbor.Value` returns an array.

### `cbor.map_of`

`map_of(list<cbor.Entry> entries) -> cbor.Value` returns a map with the entries in order.

### `cbor.float`

`float(f64 x) -> cbor.Value` returns a floating-point number.

### `cbor.kind`

`kind(cbor.Value value) -> text` returns `unsigned`, `negative`, `bytes`, `text`, `array`, `map`, `tag`, `simple`, `bool`, `null`, `undefined` or `float`.

### `cbor.as_text`

`as_text(cbor.Value value) -> option<text>` returns a text string.

### `cbor.entries`

`entries(cbor.Value value) -> list<cbor.Entry>` returns the entries of a map, or an empty list for other kinds.

### `cbor.encode`

`encode(cbor.Value value) -> result<bytes>` writes the preferred serialization of RFC 8949 section 4.1. A NaN keeps its sign and payload, in half precision when the dropped payload bits are zero. It fails for simple values from 20 through 31, which are reserved or written with `boolean`, `null` and `undefined`, for simple values above 255 and for values nested more than 256 levels deep. Map entries keep their order and may repeat a key.

### `cbor.decode`

`decode(bytes data) -> result<cbor.Value>` reads exactly one item. Indefinite-length strings are joined and indefinite-length arrays and maps become ordinary ones, so the decoded value does not record how the input was written. Decoding fails for truncated input, bytes after the item, reserved additional information 28 through 30, an indefinite length on an integer or tag, a string chunk of another type or of indefinite length, a misplaced break, a two-byte simple value below 32, text that is not UTF-8, lengths larger than the remaining input and nesting deeper than 256 levels. Tag contents are not checked against the tag number, and duplicate map keys are kept.

### `cbor.diagnostic`

`diagnostic(cbor.Value value) -> text` writes diagnostic notation as in the examples of RFC 8949 Appendix A. Text uses JSON escapes, with characters outside printable ASCII written as `\u` escapes and astral characters as surrogate pairs. Bytes use `h'…'` with lowercase hexadecimal. Floats use their shortest round-trip digits in the layout of ECMAScript's `Number.prototype.toString`, with `.0` added when the digits have no point, such as `100000.0`, `1.0e+300` and `5.960464477539063e-8`.

## Read a sequence of samples

A CBOR sequence concatenates items without a separator or an outer array. Here a timestamp tagged as epoch seconds precedes an array of measurements. Accessors return `none()` for the wrong kind, so a reader can reject an unexpected field instead of treating it as zero.

```rustv
use std cbor;
use std bytes;
use std encoding;

fn main() -> result<unit> {
    let stamp = cbor.tag(1, cbor.unsigned(1700000000));
    let sample = cbor.list_of([
        cbor.negative(2), cbor.float(21.5f64), cbor.byte_string(hex"00ff"),
        cbor.boolean(true), cbor.simple(16), cbor.null(), cbor.undefined(),
    ]);
    let stream = bytes.concat(cbor.encode(stamp)?, cbor.encode(sample)?);
    let records = cbor.decode_sequence(stream)?;
    if list_len(records) != 2 || cbor.tag_number(records[0]) != some(1) { return err("expected time and sample"); }
    let time = option_ok_or(cbor.untag(records[0]), "missing time")?;
    let seconds = option_ok_or(cbor.as_unsigned(time), "expected seconds")?;
    let fields = cbor.items(records[1]);
    if list_len(fields) != 7 { return err("expected seven fields"); }
    let offset = option_ok_or(cbor.as_negative(fields[0]), "expected a negative offset")?;
    let temperature = option_ok_or(cbor.as_float(fields[1]), "expected a temperature")?;
    let raw = option_ok_or(cbor.as_bytes(fields[2]), "expected raw bytes")?;
    let ready = option_ok_or(cbor.as_bool(fields[3]), "expected a flag")?;
    let code = option_ok_or(cbor.as_simple(fields[4]), "expected a status code")?;
    print(f"{seconds}: offset argument {offset}, temperature {temperature}, data {encoding.hex(raw)}");
    print(f"ready {ready}, status {code}, {cbor.kind(fields[5])}, {cbor.kind(fields[6])}");
    ok(())
}
```

```text
1700000000: offset argument 2, temperature 21.5, data 00ff
ready true, status 16, null, undefined
```

### `cbor.decode_sequence`

`decode_sequence(bytes data) -> result<list<cbor.Value>>` reads a CBOR sequence ([RFC 8742](https://www.rfc-editor.org/rfc/rfc8742)): zero or more items written one after another.

### `cbor.tag`

`tag(int number, cbor.Value content) -> cbor.Value` returns a tagged item, such as tag 1 for an epoch time or tag 32 for a URI.

### `cbor.tag_number`

`tag_number(cbor.Value value) -> option<int>` returns the number of a tag.

### `cbor.untag`

`untag(cbor.Value value) -> option<cbor.Value>` returns the content of a tag.

### `cbor.as_unsigned`

`as_unsigned(cbor.Value value) -> option<int>` returns an unsigned integer.

### `cbor.items`

`items(cbor.Value value) -> list<cbor.Value>` returns the items of an array, or an empty list for other kinds.

### `cbor.negative`

`negative(int n) -> cbor.Value` returns the negative integer `-1 - n`, so `negative(0)` is −1 and `negative(18446744073709551615)` is −2⁶⁴.

### `cbor.as_negative`

`as_negative(cbor.Value value) -> option<int>` returns `n` for the negative integer `-1 - n`.

### `cbor.as_float`

`as_float(cbor.Value value) -> option<f64>` returns a float of any width.

### `cbor.byte_string`

`byte_string(bytes data) -> cbor.Value` returns a byte string.

### `cbor.as_bytes`

`as_bytes(cbor.Value value) -> option<bytes>` returns a byte string.

### `cbor.boolean`

`boolean(bool flag) -> cbor.Value` returns `true` or `false`.

### `cbor.as_bool`

`as_bool(cbor.Value value) -> option<bool>` returns `true` or `false`.

### `cbor.simple`

`simple(int n) -> cbor.Value` returns a simple value. `encode` accepts 0 through 19 and 32 through 255.

### `cbor.as_simple`

`as_simple(cbor.Value value) -> option<int>` returns a simple value other than `true`, `false`, `null` and `undefined`.

### `cbor.null`

`null() -> cbor.Value` returns `null`.

### `cbor.undefined`

`undefined() -> cbor.Value` returns `undefined`.

## Look up fields

Protocols built on CBOR often use maps with small integer or text keys. `lookup` finds the first entry whose key equals a value and `field` finds a text key. `integer` and `as_i64` convert between signed integers and the two integer variants.

```rustv
use std cbor;
use std option;

fn main() -> result<unit> {
    // A COSE key: kty 2 (EC2), crv 1 (P-256), and a text description.
    let key = cbor.decode(hex"a3010220016b6465736372697074696f6e6b6f6666696365206c6f636b")?;
    let kty = option.and_then(cbor.lookup(key, cbor.integer(1i64)), |v| cbor.as_i64(v));
    let curve = option.and_then(cbor.lookup(key, cbor.integer(-1i64)), |v| cbor.as_i64(v));
    print(f"kty {option_unwrap_or(kty, 0i64)}, crv {option_unwrap_or(curve, 0i64)}");
    if let some(label) = option.and_then(cbor.field(key, "description"), |v| cbor.as_text(v)) { print(label); }
    let low = cbor.as_i64(cbor.negative(9223372036854775807));
    let lower = cbor.as_i64(cbor.negative(9223372036854775808));
    print(f"{option_unwrap_or(low, 0i64)} {is_none(lower)}");
    ok(())
}
```

```text
kty 2, crv 1
office lock
-9223372036854775808 true
```

### `cbor.lookup`

`lookup(cbor.Value map, cbor.Value key) -> option<cbor.Value>` returns the value of the first entry whose key equals `key`, or `none()` when there is none or `map` is not a map. Keys compare by kind and contents, so `unsigned(1)` does not find a `float(1.0)` key.

### `cbor.field`

`field(cbor.Value map, text key) -> option<cbor.Value>` looks up a text key.

### `cbor.integer`

`integer(i64 value) -> cbor.Value` returns an `unsigned` value for zero and above and a `negative` value below zero.

### `cbor.as_i64`

`as_i64(cbor.Value value) -> option<i64>` returns an unsigned or negative integer when it fits in an `i64`, and `none()` for other kinds or integers outside that range.

## Sign deterministic bytes

Two encoders can write the same value differently, for example with map keys in another order. Signatures and content hashes need one fixed form. `encode_deterministic` writes the core deterministic encoding of RFC 8949 section 4.2.1: the preferred serialization with map keys sorted by the bytes of their encodings. `is_deterministic` checks whether received bytes are already in that form.

```rustv
use std cbor;

fn main() -> result<unit> {
    let claims = cbor.map_of([
        cbor.Entry(cbor.text_string("sub"), cbor.text_string("lamp-7")),
        cbor.Entry(cbor.integer(-1i64), cbor.boolean(true)),
        cbor.Entry(cbor.unsigned(10), cbor.null()),
        cbor.Entry(cbor.unsigned(1), cbor.tag(1, cbor.unsigned(1700000000))),
    ]);
    let fixed = cbor.encode_deterministic(claims)?;
    print(cbor.diagnostic(cbor.decode(fixed)?));
    print(f"{cbor.is_deterministic(fixed)} {cbor.is_deterministic(cbor.encode(claims)?)}");
    print(f"{cbor.is_deterministic(hex"1800")} {cbor.is_deterministic(hex"f93e00")} {cbor.is_deterministic(hex"fa3fc00000")}");
    let twice = cbor.map_of([cbor.Entry(cbor.text_string("a"), cbor.null()), cbor.Entry(cbor.text_string("a"), cbor.null())]);
    if let err(problem) = cbor.encode_deterministic(twice) { print(problem); }
    ok(())
}
```

```text
{1: 1(1700000000), 10: null, -1: true, "sub": "lamp-7"}
true false
false true false
duplicate map key
```

### `cbor.encode_deterministic`

`encode_deterministic(cbor.Value value) -> result<bytes>` writes the preferred serialization with the entries of every map sorted by the bytewise order of their encoded keys. It fails like `encode` and also for a map with two keys that encode to the same bytes.

### `cbor.is_deterministic`

`is_deterministic(bytes data) -> bool` decodes `data` and reports whether `encode_deterministic` writes the same bytes. It is false for input that does not decode, uses a longer integer or float form than needed, uses an indefinite length or has unsorted or duplicate map keys.
