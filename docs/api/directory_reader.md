# Visit a directory in batches

Use `directory_reader` to process large directories a few entries at a
time. Select `--package directory_reader` when preparing a
[portable SDK](../portable-sdk.md), or extend a compatible kit offline.

## Inspect the first few files

Save this program as `visit.rv` and run `rustv run visit.rv -- notes`.
It prints the paths and sizes of up to three regular files, skipping
files larger than 4096 bytes. For example, a file named `note` containing
five bytes might appear as `notes/note 5 bytes`. Directory and file I/O
runs on workers.

```rustv
use sdk directory_reader;
use std fs;
use std bytes;

fn main() -> result<unit> {
    let folder = option_unwrap_or(list_get(args(), 0), path("."));
    let reader = await_rust(directory_reader.open(folder))?;
    let mut seen = 0;
    while seen < 3 {
        let batch = await_rust(directory_reader.next(reader, 16))?;
        if batch.skipped > 0 { stderr("Some entries could not be inspected"); }
        for entry in batch.entries {
            if entry.kind == "file" && entry.size <= 4096 {
                let sample = await_rust(directory_reader.read_regular(entry.path, 4096))?;
                print(fs.display(entry.path) + " " + int_text(bytes.len(sample.data)) + " bytes");
                seen = seen + 1;
                if seen == 3 { break; }
            }
        }
        if batch.finished { break; }
    }
    return ok(());
}
```

### `directory_reader.open`

Pass a native directory path. The result holds a [reader](../api-types.md#directory_readerreader).
Copies share one position, even when several workers read from them.
Open a second reader to start again. Releasing all copies closes the
directory. The operating system supplies the order, which can differ
between visits.
The reader does not take a snapshot or descend into subdirectories.

### `directory_reader.next`

Pass the reader and a limit from 1 to 4096. A [batch](../api-types.md#directory_readerbatch)
counts both returned entries and failed observations against the limit.
Check `finished` even if `entries` is empty. When the last entry falls
exactly on a batch boundary, one more call observes the end. Later calls
return empty, finished batches. A failed open returns an error. An
unreadable entry or failed metadata query increments `skipped`.
Pass `entry.path` directly to `read_regular` so filenames that cannot be
represented as UTF-8 still work. Use `fs.display` for printing.

### `directory_reader.read_regular`

Pass a path and an inclusive byte limit. A successful
[sample](../api-types.md#directory_readersample) reports bytes and age
from the same open file. The call rejects a final symlink, a non-regular
file, a size over the limit or a byte count different from the observed
size. Earlier path components follow ordinary platform resolution. A file
may change between listing and reading or during a read. For a read tied
to an earlier observation use [file stamps](fs.md).

## List names in an optional directory

Save this example as `optional.rv`. Run `rustv run optional.rv -- notes`
to print up to eight paths if the directory exists. A missing directory
produces no output. Try passing a regular file to see an open error.

```rustv
use sdk directory_reader;
use std fs;

fn main() -> result<unit> {
    let folder = option_unwrap_or(list_get(args(), 0), path("."));
    if let some(reader) = await_rust(directory_reader.open_if_present(folder))? {
        let batch = await_rust(directory_reader.next_paths(reader, 8))?;
        for name in batch.paths { print(fs.display(name)); }
        if batch.skipped > 0 { stderr("Some names could not be read"); }
    }
    return ok(());
}
```

### `directory_reader.open_if_present`

Use this variant for an optional input directory. A missing directory
returns `ok(none())`. A regular file in place of the directory or a
permission failure returns an error.

### `directory_reader.next_paths`

Pass a reader and a limit from 1 to 4096. This call returns a
[path batch](../api-types.md#directory_readerpaths) without a metadata
query for each child. Use it to filter by name before inspecting a few
matches. Both batch calls advance the same cursor and use the same
end-of-directory rules.
