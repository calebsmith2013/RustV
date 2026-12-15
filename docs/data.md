# Data processing

Use `std csv` to read tables, `std stats` to summarize measurements and `std docopt` to express a command line as a usage string. The playground runs the in-memory examples. Open files, shared cursors and parallel tables use the native SDK.

## Read fields as bytes

For fixed columns, [declare a CSV record](api/csv.md#decode-named-columns) and let the reader match fields by name. Use byte rows when the shape varies or cells contain binary data.

A single CSV record can span several lines. Decode records before converting individual fields to text. Try [reading a quoted city name](index.html#play/csv-columns).

```rustv playground id=read-csv
use std csv;
use std encoding;

fn main() -> result<unit> {
    let rows = csv.decode_rows(b"id,place\n1,\"Lima, PE\"\n", csv.dialect())?;
    print(encoding.text(rows[0][1])?);
    return ok(());
}
```

```text
Lima, PE
```

`csv.dialect()` returns a mutable configuration when bound with `let mut`. The default reads a header and checks every record against the initial width. `csv.decode_rows(bytes, format)` returns a list of rows. Each row is a `list<bytes>`. `csv.encode_rows(rows, format)` writes all supplied rows including any header you supply. Set `format.headers = false;` for a round trip that treats every row as data.

| Field | Meaning |
| --- | --- |
| `delimiter` | Field separator byte, normally 44. Use 9 for TSV. |
| `headers` | Exclude the first record on read. Native readers expose it through `csv.headers`. |
| `flexible` | Allow different record widths. Check each selected index before access. |
| `quote`, `quoting` | Use a quote byte, normally 34, or disable quoting. |
| `double_quote`, `escape` | Double each embedded quote by default. Use an optional escape byte for backslash-style input. |
| `quote_style` | Choose `"necessary"`, `"always"`, `"never"` or `"non_numeric"` on output. |
| `record_end`, `crlf` | Read standard line endings and write LF by default. Enable CRLF output or supply a custom record terminator byte. |

Control bytes range from 0 to 255. `encoding.text` reports invalid UTF-8. `bytes.utf8_lossy` substitutes replacement characters. `regex.matches_bytes` lets a byte pattern inspect a field directly. `csv.align_tabs` formats a tab-separated display and limits the result to 64 MiB. Keep the CSV writer for machine-readable output.

## Stream a file

```rustv
use std csv;

fn main() -> result<unit> {
    let format = csv.dialect();
    let source = csv.reader(some(path("in.csv")), format)?;
    let output = csv.writer(some(path("out.csv")), format)?;
    let header = csv.headers(source)?;
    if list_len(header) > 0 { csv.write(output, header)?; }
    while true {
        let rows = csv.read_many(source, 512)?;
        if list_len(rows) == 0 { break; }
        csv.write_many(output, rows)?;
    }
    return csv.finish(output);
}
```

Pass `none()` for stdin or stdout. Copies of a reader share a cursor. `csv.read` returns an optional row and `csv.skip` returns the number of rows consumed. Request between 1 and 65,536 rows per batch. A batch can end early when its data reaches about 4 MiB or an input error follows valid rows. In the latter case the next read reports the error. An empty successful batch means end of input.

File writers stage their content beside the destination. Finish exactly once to publish a complete file. A failed write closes all aliases. A failed conversion before finishing leaves an existing file in place. Bytes sent to stdout cannot be recalled.

## Seek by record number

Call `csv.create_index(data, index, format)?;` to write a csv-index compatible file. Open both paths with `csv.indexed(data, index, format)?` or use `csv.index_memory(data, format)?` for a temporary offset table. Read `csv.index_count(source)?` to get an optional number of data rows. Seek to the first data row with `csv.seek(source, 0)?;`. `csv.lookup(source, [2, 0, 2])?` returns rows in the requested order and leaves the cursor after the last requested row.

Build the index with the same delimiter and quoting settings. Recreate it after changing the source. The reader checks timestamps, index lengths and accessed offsets. Those checks cannot identify every mismatch, such as two different files with the same size and timestamp. A lookup accepts up to 4,096 rows and estimates a limit of 64 MiB. Use independent readers for concurrent ranges.

## Summarize observations

[Compare mean and median](index.html#play/measurements) with an outlier. `stats.summarize` takes a nonempty list of finite `f64` values and returns a report with count, minimum, maximum, mean, population variance and standard deviation. `stats.median` uses the average of the two middle observations for an even count. Inputs that would produce nonfinite statistics return errors.

For a stream, start with `stats.series()` and assign the result of `stats.add(series, sample)?` to a new or mutable variable. `stats.combine` merges two independent series. Copies retain their original values. `stats.summary` returns `none()` until the first observation.

Native column tables share state across handles. `stats.table([2, 0], false, true, true)?` tracks the third column followed by the first. The three flags control counting missing fields as zero in the running moments, retaining numeric values for a median and retaining value frequencies. Add batches of byte rows with `stats.accumulate`. A short row fails the entire batch. `stats.merge` combines tables with matching selections and options into a fresh table. `stats.describe(table, 0)?` lets the SDK select the worker count. It returns columns in selection order, including repeated selections.

Column kinds are `empty`, `integer`, `float`, `text` and `bytes`. Integer sums use a signed 128-bit accumulator and return decimal text. Means, medians and standard deviations use double precision. For frequency counts alone, use `stats.histograms(columns, trim, skip_empty)`. `stats.ranked(table, slot, ascending, limit)` orders equal counts by bytes. Slot zero means the first selected column. A zero limit returns all values.

## Parse a usage string

[Try a repeatable flag](index.html#play/docopt). Call `docopt.parse(usage, arguments, options_first, version)` with a list of text arguments that excludes the program name. Options-first mode stops parsing options at the first positional argument. Set the version with `some("1.0")` to support a declared version option.

Inspect a successful parse with `flag`, `count`, `value`, `values` or `number`. A missing scalar gives `none()`. An invalid unsigned integer gives an error. Help, version and usage failures arrive as diagnostics carrying `status`, `stderr` and `message`. The program chooses where to write them and when to exit. For a typed declaration with native path values, see [command-line tools](cli.md).
