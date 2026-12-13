# Read and write typed Parquet files

Build an Arrow schema, supply one JSON object per row and publish the resulting Parquet file. Each field’s `nullable` flag controls whether it can contain null. See [repository datasets](../standard.md#git-archives-and-repository-datasets) for a nested schema in use.

## Save and read one metadata row

Run in a scratch directory. Both strings are required. Read the columns back in reverse order to print `ready` followed by `sample`.

```rustv
use std parquet;

fn main() -> result<unit> {
    let file = path("out/metadata.parquet");
    let fields = [parquet.utf8("name", false), parquet.utf8("state", false)];
    let rows = ["{\"name\":\"sample\",\"state\":\"ready\"}"];
    parquet.write(file, fields, rows)?;
    for value in parquet.required_text_row(file, ["state", "name"])? {
        print(value);
    }
    return ok(());
}
```

### `parquet.utf8`

Declare a UTF-8 string field with standard offsets. Set `nullable` to false for a required column that `parquet.required_text_row` can project.

### `parquet.write`

Write strict JSON rows to a staged Zstandard-compressed Parquet file with default creation mode `0o600`. Parent directories are created. Each input string must decode to exactly one row matching the schema. A Unix directory sync can fail after replacement.

### `parquet.required_text_row`

Read named columns of a one-row regular Parquet file in request order. Each requested name must resolve uniquely to a required, non-null standard UTF-8 field. Additional rows, missing fields and incompatible columns return errors.

## Inspect and page through a dataset

Run [the metadata example](#save-and-read-one-metadata-row) first in the same directory. This program prints both column names, `name` and `state`, then reads only the `name` column and prints `{"name":"sample"}`. Pass `list<text>()` to read every column. The reader supports regular files with uncompressed, Snappy or Zstandard data.

```rustv
use std parquet;

fn main() -> result<unit> {
    let file = path("out/metadata.parquet");
    let info = parquet.inspect(file)?;
    for column in info.columns { print(column.name); }
    let mut offset = 0;
    while offset < info.rows {
        let page = parquet.read_page(file, offset, 100, ["name"])?;
        for row in page.rows { print(row); }
        let some(next) = page.next else { break; };
        offset = next;
    }
    return ok(());
}
```

### `parquet.inspect`

Read the footer and schema without decoding rows. The result holds a `parquet.FileInfo` with `rows`, `columns` and `groups`. A `parquet.Column` has `name`, `data_type` and `nullable`. Each `parquet.RowGroup` reports the first row index in `start`, its row count in `rows`, and the sizes `compressed_bytes` and `uncompressed_bytes`.

### `parquet.read_page`

`read_page(file, offset, limit, columns)` reads up to `limit` rows starting at the zero-based `offset`. It projects top-level columns before decoding and returns a `parquet.Page`. Its `rows` are JSON objects encoded as text with explicit nulls and fields in file order. The page also has `offset`, `total` and the optional offsets `previous` and `next`. An offset past the end yields an empty page at the end. A zero limit, missing column, repeated name or ambiguous name returns an error.

## Write nested data with an explicit mode

Model a report with signed counts, flags and an optional description inside a record. The tags field holds a list of strings. Run in a scratch directory to publish `out/reports.parquet` with group read permission subject to the Unix umask.

```rustv
use std parquet;

fn main() -> result<unit> {
    let details = parquet.record("details", [
        parquet.int64("count", false), parquet.boolean("active", false),
        parquet.large_utf8("note", true)
    ], false);
    let tags = parquet.large_list("tags", parquet.utf8("item", false), false);
    let row = "{\"details\":{\"count\":7,\"active\":true,\"note\":null},\"tags\":[\"a\",\"b\"]}";
    return parquet.write_with_mode(path("out/reports.parquet"), [details, tags],
                                   [row], 0o640);
}
```

### `parquet.int64`

Declare a signed 64-bit integer column. Supply a JSON integer within the representable range.

### `parquet.boolean`

Declare a Boolean column, populated from JSON `true` or `false` and optionally null.

### `parquet.large_utf8`

Declare a UTF-8 string column with 64-bit offsets for large string buffers. Its Arrow type differs from standard `utf8`.

### `parquet.record`

Group named child fields into a struct column backed by a JSON object. Its nullability is independent of the children’s nullability.

### `parquet.large_list`

Declare a list column with 64-bit offsets and a shared schema for every element. Each JSON array element must match `item`. The list and its elements have separate nullability.

### `parquet.write_with_mode`

Publish a Parquet file using an explicit creation mode from `0o000` through `0o777`. Unix applies the umask. The same strict schema checks, temporary output and sync steps as `parquet.write` apply.
