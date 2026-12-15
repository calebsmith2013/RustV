# Read, write and index CSV records

Choose text records for small UTF-8 inputs or a byte dialect for files with headers, other separators or arbitrary bytes. The [data processing guide](../data.md) explains the dialect fields and how to combine CSV streams with [column statistics](stats.md).

## Decode named columns

Declare one field per column in a [CSV record](../language.md#csv-records). The header can list them in any order. Serializing the values again puts the columns back in declaration order. In-memory CSV functions work in native and compiled WebAssembly programs.

```rustv
use std csv;

csv struct Sale(text item, int count, option<text> region);

fn main() -> result<unit> {
    let rows = csv.decode::<Sale>("count,item\n3,tea\n7,milk\n")?;
    print(text_join(csv.columns::<Sale>(), " "));
    for row in rows { print(f"{row.item} {row.count}"); }
    let exported = csv.encode(rows)?;
    if exported == "item,count,region\ntea,3,\nmilk,7,\n" { print("saved"); }
    ok(())
}
```

### `csv.columns`

Return the field names of a `csv struct` in order. Specify the type as in `csv.columns::<Sale>()`.

### `csv.decode`

Decode UTF-8 text into a list. Match column names exactly and ignore extra columns. The header must contain every required column and no duplicates. An optional field becomes `none()` for a missing column or an empty cell. A present empty string in an optional column therefore reads back as `none()`. Record numbers start at 1 and include the header. A newline inside a quoted cell stays in the same record.

### `csv.encode`

Write a header followed by one line per record, including a final newline. An empty typed list produces just its header. Each absent optional value leaves an empty cell. The usual CSV quoting rules apply.

## Use a different delimiter

Supply a dialect for byte input or output. With headers disabled, every field takes its declared position. Include a cell even when the value is absent.

```rustv
use std csv;

csv struct Size(text name, int width);

fn main() -> result<unit> {
    let mut format = csv.dialect();
    format.delimiter = 59;
    format.headers = false;
    let sizes = csv.decode_with::<Size>(b"small;14\nlarge;30\n", format)?;
    let data = csv.encode_with(sizes, format)?;
    if data == b"small;14\nlarge;30\n" { print(f"{sizes[1].width}"); }
    ok(())
}
```

### `csv.decode_with`

Read typed records from bytes using a dialect. Typed rows must match the header width, or the number of declared fields for headerless input. This applies even when `flexible` is enabled for raw rows.

### `csv.encode_with`

Write typed records to bytes using the chosen delimiter, header, terminator and quote settings.

## Stream typed records

Write a native file with one header, then read one record per call. Use a dedicated output path. Finishing the writer replaces that file.

```rustv
use std csv;

csv struct Sale(text item, int count);

fn main() -> result<unit> {
    let file = path("sales.csv");
    let format = csv.dialect();
    let output = csv.writer(some(file), format)?;
    csv.write_record(output, Sale("tea", 3))?;
    csv.write_record(output, Sale("milk", 7))?;
    csv.finish(output)?;
    let input = csv.reader(some(file), format)?;
    let mut total = 0;
    while let some(sale) = csv.read_record::<Sale>(input)? { total += sale.count; }
    print(f"{total} sold");
    ok(())
}
```

### `csv.read_record`

Read one typed record from a `csv.Input`. Return `ok(none())` at the end. A failed field conversion consumes that record, so the next call can continue. A bad header fails before reading data. Indexed inputs support the same operation.

### `csv.write_record`

Write one typed record to a `csv.Output`. When enabled, the first call writes a header. Keep one record type per output. Mixing types or switching between typed and raw writes closes the output with an error. A failed staged write preserves the original file. Finish a successful output with `csv.finish`.

## Quote a row of text

Print a place name containing a comma, then parse it back into two fields. The encoder leaves line endings to the caller. The parser includes the first record.

```rustv playground
use std csv;

fn main() -> result<unit> {
    let line = csv.row(["Lima, PE", "12"]);
    print(line);
    let rows = csv.parse(line)?;
    print(rows[0][0]);
    return ok(());
}
```

```text
"Lima, PE",12
Lima, PE
```

Replace `Lima, PE` with `Lima`. The first line becomes `Lima,12`. The encoder no longer needs quotes to keep the first field together.

### `csv.row`

Join text fields into a comma-separated record without a trailing newline. Commas, quotes, CR and LF trigger quoting. Embedded quotes are doubled and a single empty field becomes two quotes.

### `csv.parse`

Parse CSV text into a list of text rows, retaining the first record as data. Unequal field counts produce an error. Use the byte dialect for variable widths.

## Round-trip tab-separated bytes

Set the delimiter to a tab and disable header skipping to retain both records. The second row contains a byte that is invalid as UTF-8. It survives encoding and decoding unchanged.

```rustv playground
use std csv;
use std encoding;

fn main() -> result<unit> {
    let mut format = csv.dialect();
    format.headers = false;
    format.delimiter = 9;
    let rows = [[b"name", b"data"], [b"sample", hex"ff"]];
    let data = csv.encode_rows(rows, format)?;
    let decoded = csv.decode_rows(data, format)?;
    print(encoding.hex(decoded[1][1]));
    return ok(());
}
```

```text
ff
```

### `csv.dialect`

Return a default CSV configuration with comma delimiters, double quotes, a header on input, fixed record width and LF output. Bind with `let mut` to change fields. Control bytes must fit in 0 through 255.

### `csv.encode_rows`

Encode the supplied byte rows, including any header you provide. Choose `necessary`, `always`, `never` or `non_numeric` for `quote_style`. Invalid settings or unexpected row widths produce errors.

### `csv.decode_rows`

Parse all records as byte fields and skip the first row when `headers` is true. Use `flexible` to allow varying widths. This preserves non-UTF-8 fields.

## Align a table for display

Use elastic tab stops to align a short table. The second column starts after the longest name plus one space of padding. Decode the result as text only when the input is UTF-8.

```rustv playground
use std csv;
use std encoding;

fn main() -> result<unit> {
    let table = csv.align_tabs(b"Ada\t7\nFrank\t2\n", 2, 1)?;
    print(encoding.text(table)?);
    return ok(());
}
```

```text
Ada   7
Frank 2

```

### `csv.align_tabs`

Expand tab-separated columns using minimum `width` and intercolumn `padding`. Each setting is limited to 65,536 and expanded output to 64 MiB. The result is a byte buffer for display.

## Iterate over a text file

Save a two-column header and at least one row in `people.csv`. The strict reader returns the header first. The flexible reader makes a separate pass that also accepts rows with missing or additional fields.

```rustv
use std csv;

fn main() -> result<unit> {
    let file = path("people.csv");
    let strict = csv.open(file)?;
    if let some(header) = csv.next(strict)? { print(csv.row(header)); }
    let flexible = csv.open_flexible(file)?;
    while let some(row) = csv.next(flexible)? { print(int_text(list_len(row))); }
    return ok(());
}
```

### `csv.open`

Open a UTF-8 CSV file with consistent field counts and no automatic header skipping. Copies share the cursor. Record errors surface while reading.

### `csv.open_flexible`

Open a CSV file for text iteration with variable record widths. The first record is data. Field decoding still requires UTF-8.

### `csv.next`

Advance a text reader by one record. EOF gives `none()`. Invalid UTF-8, read failures or a width mismatch in a strict reader return an error.

## Write a file in batches

Run in a scratch directory. This creates `people.csv` with a header and three data rows for the next examples. Always finish the shared writer to flush pending rows and publish the staged file.

```rustv
use std csv;

fn main() -> result<unit> {
    let output = csv.writer(some(path("people.csv")), csv.dialect())?;
    csv.write(output, [b"name", b"score"])?;
    csv.write_many(output, [[b"Ada", b"7"], [b"Bo", b"5"], [b"Cy", b"9"]])?;
    return csv.finish(output);
}
```

### `csv.writer`

Start a dialect-aware byte writer for a staged file, or pass `none()` for standard output. The destination’s parent directory must exist. Write the header explicitly if desired.

### `csv.write`

Encode a single list of byte fields. A write failure closes all copies of the output and prevents publication of a partial staged file.

### `csv.write_many`

Write a batch of byte records in order. With fixed widths each row must match the existing field count. Failures invalidate the writer.

### `csv.finish`

Flush and close the CSV writer, publishing its staged file or flushing standard output. A second attempt returns an error. Dropping all handles before finishing abandons the staged file.

## Read a header and process batches

Use `people.csv` with the header `name,score` and three data rows. The example prints the header width and the first name, skips the second row and counts the remaining rows. Continue until a batch is empty.

```rustv
use std csv;
use std encoding;

fn main() -> result<unit> {
    let input = csv.reader(some(path("people.csv")), csv.dialect())?;
    print(int_text(list_len(csv.headers(input)?)));
    if let some(first) = csv.read(input)? { print(encoding.text(first[0])?); }
    print(int_text(csv.skip(input, 1)?));
    while true {
        let batch = csv.read_many(input, 512)?;
        if list_len(batch) == 0 { break; }
        print(int_text(list_len(batch)));
    }
    return ok(());
}
```

### `csv.reader`

Open a shared byte cursor with the supplied dialect. Use `some(file)` for a path or `none()` for standard input. Invalid control bytes and file errors propagate.

### `csv.headers`

Read the first record as a list of byte fields. With headers enabled subsequent reads start with the first data row. With headers disabled the first record also remains data.

### `csv.read`

Return the next byte record, or `none()` at EOF. Row width, pending batch errors and I/O failures propagate.

### `csv.skip`

Consume up to `limit` records and return the number skipped. An early EOF gives a smaller count. Parsing errors still surface.

### `csv.read_many`

Read up to the requested row count, which must be between 1 and 65,536. A batch can stop near 4 MiB or before an error, which is then reported on the next read. An empty successful batch means EOF.

## Fetch rows by index

Use `people.csv` with a header and at least three records. An in-memory index supports lookups in any order. A persistent index can be reopened later. Data row zero follows the header. Rebuild the index after changing the data or dialect.

```rustv
use std csv;
use std encoding;

fn main() -> result<unit> {
    let file = path("people.csv");
    let index = path("people.csv.idx");
    let format = csv.dialect();
    let temporary = csv.index_memory(file, format)?;
    if let some(count) = csv.index_count(temporary)? { print(int_text(count)); }
    for row in csv.lookup(temporary, [2, 0, 2])? {
        print(encoding.text(row[0])?);
    }
    csv.create_index(file, index, format)?;
    let saved = csv.indexed(file, index, format)?;
    csv.seek(saved, 1)?;
    if let some(row) = csv.read(saved)? { print(encoding.text(row[0])?); }
    return ok(());
}
```

### `csv.index_memory`

Scan the file once and keep its record offsets in memory. The returned indexed input reuses the rewound file. File and record errors propagate.

### `csv.index_count`

Read the optional number of indexed data records, excluding a configured header. A sequential reader has no index and returns `none()`.

### `csv.lookup`

Return indexed rows in the requested order, including repetitions, and leave the cursor after the last selected row. Invalid positions, over 4,096 requests or a result exceeding the 64 MiB accounting limit fail.

### `csv.create_index`

Write a staged, persistent record index to a separate path. Data and index must be different files. Any record or publication error aborts the operation.

### `csv.indexed`

Open a data file with a previously generated offset index. Use the same dialect as when building it. A newer data file or an invalid index length is rejected.

### `csv.seek`

Move the shared cursor to a zero-based data row so the next read returns it. An absent index, an out-of-range row or an offset outside the file gives an error.
