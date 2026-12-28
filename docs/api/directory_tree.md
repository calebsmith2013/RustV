# Traverse a directory tree

Use `use sdk directory_tree;` in the [standalone kit](../toolchain.md#use-packages-in-a-standalone-command), a full SDK or a portable SDK built with `--package directory_tree`. Walk nested directories in bounded batches without following symbolic links. The root entry is included at depth zero. The operating system determines traversal order.

## List nested entries

Pass a directory and inspect entries a page at a time. This example prints each path, its depth and kind. It reports unreadable entries on stderr and continues.

```rustv
use sdk directory_tree;
use std fs;

fn main() -> result<unit> {
    let root = option_unwrap_or(list_get(args(), 0), path("."));
    let reader = await_rust(directory_tree.open(root))?;
    let mut finished = false;
    while !finished {
        let batch = await_rust(directory_tree.next(reader, 64))?;
        if batch.skipped > 0 { stderr("Some entries could not be read"); }
        for entry in batch.entries {
            print(fs.display(entry.path) + " depth=" + int_text(entry.depth) + " " + entry.kind);
        }
        finished = batch.finished;
    }
    return ok(());
}
```

### `directory_tree.open`

Open a native directory path on a worker. A missing path, a regular file or a final symbolic link returns an error. Errors encountered during traversal increment `skipped`. Nested symbolic links and Windows reparse points are reported as links and left unexpanded. The reader does not take a snapshot. Concurrent filesystem changes may affect later batches.

### `directory_tree.next`

Pass a limit from 1 to 4096. Entries include the root at depth zero. Each batch counts failed traversal observations in `skipped`. Check `finished` even when `entries` is empty. If the final entry exactly fills a batch, one more call observes the end. Copies of the reader share one cursor, and a new reader starts again. A reader keeps at most ten directory streams open. On deeper paths it saves unread siblings in memory.
