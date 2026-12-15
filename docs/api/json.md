# Parse, query and serialize JSON

Use a `json.Value` for an unknown shape or declare a `json struct` for a stable schema. The [language guide](../language.md#optional-json-fields) covers absent fields and sparse records.

## Walk a response and check field types

Handle parse failures with `?`. Navigation returns options, so a missing field can use a fallback. Here a JSON null is present at index one while index two is absent.

```rustv playground
use std json;

fn main() -> result<unit> {
    let data = json.parse("{\"ok\":true,\"rows\":[{\"id\":42},null]}")?;
    if let some(flag) = json.get(data, "ok") {
        if json.bool(flag) == some(true) { print("ready"); }
    }
    let id = option_ok_or(json.pointer(data, "/rows/0/id"), "missing id")?;
    print(int_text(option_unwrap_or(json.int(id), 0)));
    let rows = option_ok_or(json.get(data, "rows"), "missing rows")?;
    print(int_text(list_len(json.array(rows)?)));
    if let some(last) = json.at(rows, 1) {
        if json.is_null(last) { print("null"); }
    }
    return ok(());
}
```

```text
ready
42
2
null
```

Change `json.at(rows, 1)` to `json.at(rows, 2)`. The final line disappears. A missing element skips the `if let` block, while a present `null` enters it.

### `json.parse`

Decode JSON text into a dynamic `json.Value`. Malformed input, including non-whitespace after the value, returns a parse error.

### `json.get`

Look up an exact object key. A missing key or a non-object yields `none()`. A field containing JSON null still returns a present value.

### `json.pointer`

Traverse a JSON Pointer such as `/rows/0/id`. An empty pointer selects the root. Missing or invalid paths return `none()`. Escape a slash in a key as a tilde followed by 1.

### `json.bool`

Read a JSON boolean as an option. Quoted strings like `"true"` and integer flags yield `none()`.

### `json.int`

Read a JSON nonnegative integer that fits in an unsigned 64-bit `int`. Negative numbers, fractional representations and quoted digits yield `none()`.

### `json.array`

Convert an array to a list of JSON values in order. Other JSON types return an error. An empty array is valid.

### `json.at`

Read an array element by zero-based index as an option. A non-array or an invalid index yields `none()`.

### `json.is_null`

Test for the JSON null value. Use after a successful lookup to distinguish a present null from a missing field.

## Change a field and print the result

Parse UTF-8 bytes, inspect the current keys and update a copy. The original remains available. Choose compact output for a single line or indented output for a human reader.

```rustv playground
use std json;

fn main() -> result<unit> {
    let doc = json.parse_bytes(b"{\"name\":\"Ada\"}")?;
    if let some(names) = json.keys(doc) { print(text_join(names, ",")); }
    if let some(field) = json.get(doc, "name") {
        print(option_unwrap_or(json.text(field), "unknown"));
    }
    let edited = json.with_field(doc, "score", json.value(9)?)?;
    print(json.encode(edited));
    print(json.encode_pretty(edited)?);
    return ok(());
}
```

```text
name
Ada
{"name":"Ada","score":9}
{
  "name": "Ada",
  "score": 9
}
```

### `json.parse_bytes`

Parse JSON directly from a byte buffer. Invalid UTF-8 or malformed JSON returns an error without an intermediate text conversion.

### `json.keys`

Return the keys of an object as an optional list of text. An empty object has an empty key list. Other types yield `none()`.

### `json.text`

Extract a JSON string as text. Other values yield `none()`. To serialize a value of any kind, use `json.encode`.

### `json.value`

Convert a serializable RustV value to its dynamic JSON representation. Unsupported shapes or map keys can return serialization errors.

### `json.with_field`

Return an object with the given field inserted or replaced. Passing a non-object as the first argument produces an error.

### `json.encode`

Serialize a dynamic JSON value as compact text without a trailing newline. JSON strings include their quotes and escapes.

### `json.encode_pretty`

Convert a serializable value to JSON and pretty-print it with sorted object keys and two-space indentation. The result has no trailing newline. Conversion can fail.

## Encode typed records

A `json struct` supplies field names and their order. The record encoders use that declared layout. Optional values follow the rules of the chosen record declaration.

```rustv playground
use std json;

json struct Place(text name, int visitors);

fn main() -> result<unit> {
    let row = Place("Lake", 12);
    print(json.encode_record(row)?);
    print(json.encode_record_pretty(row)?);
    return ok(());
}
```

```text
{"name":"Lake","visitors":12}
{
  "name": "Lake",
  "visitors": 12
}
```

### `json.encode_record`

Serialize a typed value directly as compact JSON. Records retain declaration order. An unsupported representation returns an error.

### `json.encode_record_pretty`

Serialize a record directly as indented JSON, preserving field order. For sorted object keys use `json.encode_pretty`.

## Decode a known shape

Annotate the receiving binding to specify the target type. Parse directly when starting with text. When the data is already a JSON value, decode from it directly. A missing optional field becomes `none()`. Required fields must be present. A bad field reports the path through the record or list. For example, `$.items[1].quantity: expected int` points to the second item. Decoding text or bytes also gives a line and column when available.

```rustv playground
use std json;

json struct Place(text name, int visitors);

fn main() -> result<unit> {
    let raw = "{\"name\":\"Lake\",\"visitors\":12}";
    let first: Place = json.decode(raw)?;
    let second: Place = json.from_value(json.parse(raw)?)?;
    print(first.name);
    print(int_text(second.visitors));
    return ok(());
}
```

```text
Lake
12
```

### `json.decode`

Deserialize JSON text into the type inferred from the surrounding RustV code or specify it directly with `json.decode::<Config>(raw)`. Bad syntax, missing required fields and incompatible field types return errors.

### `json.from_value`

Deserialize an existing JSON value into the expected typed record or collection. Use `json.from_value::<Config>(value)` to set the type on the call. A shape mismatch yields an error. No text serialization round trip is required.

## Read and change a nested value

Use a JSON Pointer when a key can contain punctuation. The empty pointer names the whole document. A leading slash selects a child. For example, `/items/0` selects the first element of `items`. Replacing or removing a value returns a new document.

```rustv
use std json;

fn main() -> result<unit> {
    let document = json.parse("{\"stock/box\":[4,9]}")?;
    let key = json.pointer_text(["stock/box", "0"]);
    let parts = json.pointer_parts(key)?;
    let original = json.decode_at::<int>(document, key)?;
    let changed = json.replace_at(document, key, json.value(original + 1)?)?;
    let shorter = json.remove_at(changed, "/stock~1box/1")?;
    print(f"{parts[0]} {json.encode(shorter)}");
    ok(())
}
```

This prints `stock/box {"stock/box":[5]}`. The original still contains both numbers.

### `json.pointer_text`

Join a list of unescaped keys and decimal array indexes into a JSON Pointer. Within a key, `~` becomes `~0` and `/` becomes `~1`. An empty list produces the empty pointer.

### `json.pointer_parts`

Split a pointer into unescaped parts. Reject missing initial slashes and invalid escape sequences. A lone slash selects an empty key.

### `json.decode_at`

Decode the selected subtree as a RustV type. Use `json.decode_at::<Line>(doc, "/items/0")` for a single record. Errors keep the full path from the root. Array indexes use decimal digits without a sign or leading zeros.

### `json.replace_at`

Replace an existing item, including the root. A missing target returns an error. Use `json.with_field` to add a key to an object.

### `json.remove_at`

Remove an existing field or array element. Later array items move down one index. Removing the root or an absent item returns an error.

## Read records one at a time

Use `json.stream` for a complete string or `json.stream_bytes` for complete UTF-8 bytes. Each read yields an item and a cursor for the next read. Keep a cursor to retry a record with another type. Use `json.decode_bytes` when exactly one value should be present.

```rustv
use std json;

json struct Reading(int count);

fn main() -> result<unit> {
    let data = b"{\"count\":4}";
    let reading = json.decode_bytes::<Reading>(data)?;
    let stream = json.stream_bytes(data);
    let some((first, rest)) = json.next_record::<Reading>(stream)? else {
        return err("missing reading");
    };
    let mut cursor = json.stream("3\n5\n");
    let mut total = 0;
    while let some((item, after)) = json.next(cursor)? {
        total += json.from_value::<int>(item)?;
        cursor = after;
    }
    print(f"{reading.count} {first.count} {json.offset(rest)} {total}");
    ok(())
}
```

The output is `4 4 11 8`. The byte offset ends just after the first object. The cursor shares the original input and decodes one value per read.

### `json.decode_bytes`

Read exactly one JSON document from bytes. A malformed document, additional non-whitespace input or a type mismatch returns an error.

### `json.stream`

Start a finished stream of successive JSON values from text. Separate adjacent numbers with whitespace. The input may include blank lines.

### `json.stream_bytes`

Start a finished stream from bytes. Parsing and type checks happen when you read each value.

### `json.next`

Read one `json.Value` and return it with the next cursor. The result is `ok(none())` when the stream is exhausted or more input is needed. A malformed value returns an error with the record number and its starting byte.

### `json.next_record`

Read one typed record using the same cursor rules. For example, `json.next_record::<Reading>(cursor)` returns a result containing an optional pair of a `Reading` and the next `json.Stream`.

### `json.offset`

Return the number of bytes consumed through the last successfully read value, starting at zero. Leading whitespace counts when the next record is read.

## Feed a stream in chunks

Pass incoming bytes to `json.feed` and keep the returned stream. Drain complete records after each chunk. Call `json.finish` at the end of the input, then read until `none()`. This lets the parser distinguish a partial record from a truncated document.

```rustv
use std json;

fn main() -> result<unit> {
    let first = json.feed(json.buffer(), b"12")?;
    let second = json.feed(first, b"3 4")?;
    let some((n, rest)) = json.next_record::<int>(second)? else {
        return err("missing first value");
    };
    let some((m, end)) = json.next_record::<int>(json.finish(rest))? else {
        return err("missing last value");
    };
    print(f"{n} {m} {json.buffered(end)}");
    ok(())
}
```

This prints `123 4 0`. A trailing number waits for a delimiter or end of input. A chunk boundary may also fall inside a UTF-8 character.

### `json.buffer`

Create an empty stream that accepts chunks.

### `json.feed`

Append bytes to a stream that is still open. The returned stream retains only unread data and the new bytes. Reject feeds after finishing. Limit the unread bytes when reading untrusted input.

### `json.buffered`

Count bytes still held for reading, including any trailing whitespace.

### `json.finish`

Mark the input complete. A subsequent read reports unfinished JSON as an error. Finishing an already complete stream leaves it unchanged.

## Exchange JSON Lines

Each nonblank line contains one complete JSON value. This format works for record exports and line-oriented logs.

```rustv
use std json;

json struct Entry(text name, int count);

fn main() -> result<unit> {
    let rows = [Entry("tea", 2), Entry("milk", 3)];
    let lines = json.encode_lines(rows)?;
    let records = json.decode_lines::<Entry>(lines)?;
    print(records[1].name);
    ok(())
}
```

The second record prints `milk`.

### `json.encode_lines`

Write each list item as compact JSON followed by a newline. An empty list produces an empty string.

### `json.decode_lines`

Read a typed list from newline-separated JSON. Blank lines are skipped. An error includes the physical line number and the field path within that line.

## Check a measurement

Check that a dynamic value is numeric and within bounds before formatting it. The inclusive range check compares double-precision representations. Very large integers can lose precision in that conversion.

```rustv
use std json;
use std text;

fn main() -> result<unit> {
    let reading = json.parse("2.5")?;
    if json.number_between(reading, json.parse("0")?, json.parse("3")?) {
        print(json.fixed(reading, 2)?); // 2.50
    }
    if let some(n) = json.real(reading) { print(text.decimal(n)); }
    if json.is_i64(json.parse("-3")?) { print("signed integer"); }
    return ok(());
}
```

### `json.number_between`

Test whether a number falls between two inclusive numeric bounds after conversion to `f64`. If any operand lacks a numeric representation the result is false.

### `json.fixed`

Format a JSON number with the requested decimal places, including trailing zeroes. More than 20 places or a non-number produces an error.

### `json.real`

Extract a JSON number as an optional `f64`. Integers can be rounded in this conversion. Non-numeric input gives `none()`.

### `json.is_i64`

Check whether a JSON integer fits the signed 64-bit range. A negative integer can pass even though `json.int` yields no unsigned value.

## Preserve original field spelling

Use the raw operations when the source spelling matters. The exponent in the first element is preserved. The final example removes fields matching a name policy from a separate dynamic value.

```rustv
use std json;

fn main() -> result<unit> {
    let raw = "{\"values\":[1e2,3],\"debug_note\":\"sample\"}";
    let field = json.raw_field(raw, "values")?;
    for item in json.raw_array(field)? { print(item); }
    let public = json.redact_keys(json.parse(raw)?, ["internal"], ["debug"]);
    print(json.encode(public));
    return ok(());
}
```

### `json.raw_field`

Extract the original JSON text of one named object field, preserving the value’s representation. A missing key, malformed JSON or non-object returns an error.

### `json.raw_array`

Split a JSON array into original JSON fragments for each element. Delimiters between elements are excluded. Invalid input and non-arrays return errors.

### `json.redact_keys`

Recursively remove object fields whose ASCII-lowercased names contain a supplied fragment or match a supplied segment between non-alphanumeric separators. Use lowercase patterns. Arrays are traversed and scalar values are preserved.

## Save a bounded snapshot

Choose limits for both compressed file size and decoded JSON size. This writes `sample.json.zst` in the working directory, then decodes the stored record into the original type.

```rustv
use std json;

json struct Progress(int done);

fn main() -> result<unit> {
    let file = path("sample.json.zst");
    json.store_zstd(file, Progress(7), 4096, 16384)?;
    let saved: Progress = json.read_zstd(file, 4096, 16384)?;
    print(int_text(saved.done));
    return ok(());
}
```

### `json.store_zstd`

Serialize JSON through a Zstandard encoder into a temporary file, sync it and publish by rename. The parent directory must exist. Compressed and uncompressed limits are byte counts. Exceeding either produces an error.

### `json.read_zstd`

Read a regular Zstandard-compressed JSON file into the expected RustV type. Both file size and decoded byte count are bounded. I/O, decompression, limit and type errors propagate.
