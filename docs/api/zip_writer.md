# Read and write ZIP archives

Import `use sdk zip_writer;` in the [standalone kit](../toolchain.md#use-packages-in-a-standalone-command), the standard SDK or a [portable SDK](../portable-sdk.md#select-sdk-packages)
prepared with `--package zip_writer`. The package reads and writes archives
in memory. It never opens the named files.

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
archive takes 22 bytes. The writer uses ZIP64 records for large sizes,
offsets or directories with at least 65,535 members. ZIP readers must
support ZIP64 for these archives. The compressed representation may change
between SDK versions.

The sum of the UTF-8 name and content lengths
must fit the limit, even for highly compressible data. The writer also
checks the finished ZIP size before returning the bytes. Both the
original buffers and the compressed archive occupy memory during this
operation. An error returns no partial archive.

## Read files in memory

Use `zip_writer.read` to inspect an attachment before choosing which files
to keep. This example reads one binary file and prints its name.

Pass archive bytes, a file count limit and a byte limit. The returned
`list<(text, bytes)>` contains a name and the exact contents for each
member, in directory order. Both limits are inclusive. The input archive
and the sum of all UTF-8 names and uncompressed contents must each fit
the byte limit. The call runs on a worker and returns an error without
partial results if a limit or an integrity check fails.

```rustv
use sdk zip_writer;

fn main() -> result<unit> {
    let member = zip_writer.entry("point.bin", hex"00ff");
    let archive = await_rust(zip_writer.create([member], 1024))?;
    let files = await_rust(zip_writer.read(archive, 8, 1024))?;
    for (name, _) in files { print(name); }
    return ok(());
}
```

### `zip_writer.read`

The reader accepts single-disk ZIP and ZIP64 archives of regular files
with stored or DEFLATE payloads. It checks local headers, sizes, data
descriptors and CRC-32 values. Names follow the writer rules and must be
ASCII or marked UTF-8. Use archives without explicit directory entries,
alternate path fields, encryption, padding or a self-extracting prefix.

Reading has no filesystem side effects. Check names against your own
destination rules before saving them. For instance, two different names
can identify the same file on a case-insensitive volume. CRC-32 detects
corruption. Verify the source of untrusted downloads separately.
