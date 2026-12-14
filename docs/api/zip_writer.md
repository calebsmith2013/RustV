# Create a ZIP archive

Import `use sdk zip_writer;` in the standard SDK or a [portable SDK](../portable-sdk.md#select-sdk-packages)
prepared with `--package zip_writer`. The package creates an archive in
memory. It never opens the named files.

## Bundle a report

Create a text file and a binary attachment in order. Compression runs on
the SDK worker pool. The byte limit applies to the total input and to the
finished archive, including its directory.

```rustv
use sdk zip_writer;
use std bytes;
use std encoding;

fn main() -> result<unit> {
    let report = zip_writer.entry("summary.txt", encoding.bytes("Two samples\n"));
    let samples = zip_writer.entry("data/points.bin", hex"0001ff");
    let archive = await_rust(zip_writer.create([report, samples], 65536))?;
    print(int_text(bytes.len(archive)));
    return ok(());
}
```

### `zip_writer.entry`

Pair a UTF-8 name with a byte buffer. Use a relative path with forward
slashes. Validation happens during creation. Names must be unique by
exact spelling, at most 65,535 bytes and free of control characters,
backslashes, colons, empty components, `.` and `..`. Choose names that
also work on the intended destination filesystem.

### `zip_writer.create`

Compress a list of entries with DEFLATE and return the ZIP bytes in
input order. Each member has a fixed 1980 timestamp and the same Unix
file mode (`0644`) on every platform, including Windows. An empty
archive takes 22 bytes. The sum of the UTF-8 name and content lengths
must fit the limit, even for highly compressible data. The writer also
checks the finished ZIP size before returning the bytes. Both the
original buffers and the compressed archive occupy memory during this
operation. An error returns no partial archive.
