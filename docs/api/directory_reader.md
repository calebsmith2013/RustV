# Visit a directory in batches

Use `directory_reader` to process large directories a few entries at a
time. Select `--package directory_reader` when preparing a
[portable SDK](../portable-sdk.md), or extend a compatible kit offline.

## Inspect the first few files

Save this program as `visit.rv` and run `rustv run visit.rv -- notes`.
It stops after three regular files or the end of the directory. All
directory and file I/O runs on workers.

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
Copies share one position. Releasing all copies closes the directory.
The operating system supplies the order, which can differ between visits.
The reader does not take a snapshot or descend into subdirectories.

### `directory_reader.next`

Pass the reader and a limit from 1 to 4096. A [batch](../api-types.md#directory_readerbatch)
counts both returned entries and failed observations against the limit.
Check `finished` even if `entries` is empty. When the last entry falls
exactly on a batch boundary, one more call observes the end. Later calls
return empty, finished batches. A failed open returns an error. An
unreadable entry or failed metadata query increments `skipped`.

### `directory_reader.read_regular`

Pass a path and an inclusive byte limit. A successful
[sample](../api-types.md#directory_readersample) reports bytes and age
from the same open file. The call rejects a final symlink, a non-regular
file, a size over the limit or a byte count different from the observed
size. Earlier path components follow ordinary platform resolution. A file
may change between listing and reading or during a read. For a read tied
to an earlier observation use [file stamps](fs.md).
