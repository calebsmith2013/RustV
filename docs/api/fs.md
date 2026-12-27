# Work with paths and files

Keep file names as native `path` values until you need text. Use these operations for directory traversal, bounded reads and publishing whole files. For streams see [I/O](io.md). For wildcard searches see [glob patterns](glob.md).

## Print a native path

Read the first command argument as a path and display it. With no arguments, the example prints `reports/june.csv`. This only formats a value, so the file need not exist.

```rustv playground
use std fs;

fn main() {
    let file = option_unwrap_or(list_first(args()), path("reports/june.csv"));
    print(fs.display(file));
}
```

```text
reports/june.csv
```

### `fs.display`

Format a path for display. Invalid UTF-8 on Unix and unpaired surrogates on Windows appear as `�`. Retain the original path for file operations.

## Join names and display paths

Build a path from a directory, a text component and a native file name. The result can be printed even on systems where some file names cannot be represented exactly by UTF-8.

```rustv
use std fs;

fn main() {
    let root = path("reports");
    let year = fs.join(root, "2026");
    let file = fs.join_path(year, path("june.csv"));
    if !fs.empty(file) { print(fs.display(file)); }
    if let some(exact) = fs.to_text(file) { print(exact); }
    if fs.os_equal(root, path("reports")) { print("Same spelling"); }
}
```

### `fs.join`

Append a text component using native path rules. Absolute child paths can replace the base. Use `fs.checked_join` to validate a relative name.

### `fs.join_path`

Join two native paths without converting either to text. A child with a Windows drive or share prefix replaces the base. A rooted child without a prefix retains the base’s drive or share on Windows. A rooted child on Unix replaces the base.

### `fs.empty`

Test whether the native path contains no characters. A dot naming the current directory is nonempty.

### `fs.to_text`

Convert a path to exact UTF-8 text, returning `none()` if conversion would lose information.

### `fs.os_equal`

Compare the underlying native strings exactly. No filesystem lookup, case folding or component normalization occurs.

## Locate an application asset

Build the path to a file next to a native application. The file need not exist.

```rustv
use std fs;

fn main() -> result<unit> {
    let asset = fs.join(fs.application_dir()?, "stations.csv");
    print(fs.display(asset));
    ok(())
}
```

### `fs.application_dir`

Return the directory of the running native executable. Use it to find
[bundled assets](../application-bundles.md) even when the working
directory changes. Operating systems differ in how they resolve a
launcher or a symbolic link. This location can be read-only.

## Split a filename

For `out/report.tar.zst`, the stem is `report.tar` and the final extension is `zst`. Component extraction is lexical, so the file need not exist.

```rustv
use std fs;

fn main() {
    let file = path("out/report.tar.zst");
    if let some(dir) = fs.parent(file) { print(fs.display(dir)); }
    if let some(name) = fs.file_name(file) { print(fs.display(name)); }
    if let some(stem) = fs.file_stem(file) { print(fs.display(stem)); }
    if let some(ext) = fs.extension(file) { print(fs.display(ext)); }
}
```

### `fs.parent`

Remove the last component and return the parent path if present. A single relative name has an empty parent. A filesystem root has no parent. Interior separators keep their original spelling. A trailing separator or redundant `.` does not add a component on ordinary paths.

### `fs.file_name`

Return the final normal component, or `none()` for paths such as a root or a final `..`.

### `fs.file_stem`

Return the file name up to its last extension. A leading dot alone does not make an extension. A missing file name yields `none()`.

### `fs.extension`

Return the part after the file name’s last extension separator, excluding the dot. No extension gives `none()` and a trailing dot gives an empty extension.

## Derive related names

Make a backup and a hidden working name without opening the original. Strip the directory prefix to get a relative path suitable for display in a listing.

```rustv
use std fs;

fn main() -> result<unit> {
    let file = path("notes/today.txt");
    print(fs.display(fs.append_os(file, path(".bak"))));
    print(fs.display(fs.sibling(file, ".", ".tmp")?));
    let next = fs.with_file_name(file, path("tomorrow.txt"));
    if let some(relative) = fs.relative_to(next, path("notes")) {
        print(fs.display(relative));
    }
    return ok(());
}
```

### `fs.append_os`

Concatenate the two native strings directly, inserting no separator. This can add a suffix to a non-Unicode file name.

### `fs.sibling`

Wrap the existing file name in a text prefix and suffix, keeping its directory. A missing file name or either kind of path separator in an affix is an error.

### `fs.with_file_name`

Replace the final file name with a native path, or append it if no file name is present. This computes a path without renaming a file.

### `fs.relative_to`

Strip a matching path component prefix. An exact match gives an empty path, while an unrelated base gives `none()`. No parent traversals are synthesized. For example, stripping `a` from `a//./b//c` gives `b//c`. An empty base still trims trailing separators and redundant dots.

## Distinguish entries from their targets

Inspect a possible `current` link. For a dangling link, the entry exists and its kind is `link`, but its target does not exist. Only inspect the target when it is present.

```rustv
use std fs;

fn main() -> result<unit> {
    let file = path("current");
    if fs.entry_exists(file)? { print(fs.link_kind(file)?); }
    if fs.exists(file)? {
        print(fs.display(fs.canonical(file)?));
        if fs.is_directory(file)? { print("Directory target"); }
    }
    if let some(bits) = fs.permissions(file)? { print(int_text(bits)); }
    return ok(());
}
```

### `fs.entry_exists`

Check for a directory entry without following the final symbolic link. A missing entry gives false. Other inspection failures propagate.

### `fs.link_kind`

Classify the entry as `link`, `directory`, `file`, `other` or `missing`. It inspects the final link itself and propagates errors other than absence.

### `fs.exists`

Test whether the path resolves to an existing target. Missing targets give false, while an inability to check can return an error.

### `fs.canonical`

Resolve an existing path to an absolute path, following symbolic links. Missing or inaccessible components cause an error. As with `fs.exists` and `fs.is_directory`, an interrupted lookup is retried.

### `fs.is_directory`

Test the resolved target’s metadata for a directory. A missing path returns an error. Use `fs.exists` first when absence is expected.

### `fs.permissions`

Read the low nine Unix permission bits without following the final link. Missing paths and non-Unix hosts yield `none()`. The returned value is an integer.

## List a directory

The first loop visits every immediate entry. The second returns only directories. For a directory picker, use the text listing with a canonical location and a parent link.

```rustv
use std fs;

fn main() -> result<unit> {
    let root = path(".");
    for entry in fs.entries(root)? {
        print(text_join([entry.kind, fs.display(entry.path)], " "));
    }
    for child in fs.child_directories(root)? { print(fs.display(child)); }
    let view = fs.directory(root)?;
    print(view.location);
    for name in view.children { print(name); }
    return ok(());
}
```

### `fs.entries`

List immediate entries in sorted native path order. Each record has `path` and `kind` fields. The kind is `file`, `directory`, `link` or `other`. Directory read and metadata errors propagate.

### `fs.child_directories`

Return sorted native paths to immediate subdirectories. Links to directories are skipped. Reading a missing or inaccessible directory fails.

### `fs.directory`

Return the canonical UTF-8 `location`, `parent` text and sorted UTF-8 child directory names in `children`. At a root the parent is empty. The listing skips non-Unicode names and fails beyond 8,192 names or 128 KiB of names.

Use `fs.child_directories` when an operation must include every child directory, even if a name cannot be represented as UTF-8. Use `fs.directory` for a bounded text view.

## Walk a project tree

Run from the repository root. The walk lists regular files down through two levels of subdirectories, omitting selected directory names. The example reads the first file that fits its 64 KiB budget.

```rustv
use std bytes;
use std fs;

fn main() -> result<unit> {
    let root = path("docs");
    for name in fs.walk_regular(root, ["compiled", "assets"], 2)? {
        let info = fs.scoped_file_info(root, name)?;
        if info.size <= 65536 {
            let data = fs.read_scoped_regular(root, name, 65536)?;
            print(text_join([name, int_text(bytes.len(data)), info.stamp], " "));
            break;
        }
    }
    return ok(());
}
```

### `fs.walk_regular`

Return sorted, slash-separated UTF-8 names relative to `root`. Depth zero includes only files at the root. The skip list selects directory names at any depth. Links, special files and non-Unicode names are omitted.

### `fs.scoped_file_info`

Inspect a regular file under a root and return `size`, a text `stamp` and numeric `change_stamp`. Use the stamps to detect changes. They incorporate metadata and can vary even when content is unchanged.

### `fs.read_scoped_regular`

Read a bounded regular file using a relative path beneath the selected root. Absolute paths, parent components, disallowed links and files over `maximum` bytes fail. On Linux each component is opened relative to the preceding directory without following links.

## Compare whole-file reads

From the project root read `README.md` twice and compute a content digest. For a streaming alternative see `io.open`. The byte limit makes unexpected growth an error.

```rustv
use std bytes;
use std fs;

fn main() -> result<unit> {
    let file = path("README.md");
    let first = fs.read_bounded(file, 1048576)?;
    let second = fs.read_regular_bounded(file, 1048576)?;
    if bytes.len(first) != bytes.len(second) { return err("Size changed"); }
    let digest = fs.digest(file)?;
    print(text_join([int_text(digest.size), digest.sha1], " "));
    return ok(());
}
```

### `fs.read_bounded`

Read the complete file as bytes with a maximum length. Opening follows links. A larger file returns an error without returning a truncated buffer.

### `fs.read_regular_bounded`

Read at most `maximum` bytes from a regular file and reject larger input. A final symbolic link, directory or special file is rejected.

### `fs.digest`

Stream a regular file and return its byte count in `size` and lowercase hexadecimal SHA-1 in `sha1`. File and read errors propagate. This operation has no byte limit.

## Create a file only once

Run in a scratch directory. The example creates a directory tree and writes an initial settings file on its first run. Repeating the program leaves any existing file intact.

```rustv
use std fs;

fn main() -> result<unit> {
    let root = path("demo");
    fs.create_dirs(fs.join(root, "config"))?;
    let file = fs.checked_join(root, "config/app.toml")?;
    if fs.create_text(file, "jobs = 2\n")? {
        print("Created");
    } else {
        print("Already present");
    }
    return ok(());
}
```

### `fs.create_dirs`

Create a directory and any missing ancestors. An existing directory succeeds, even if another writer created it during the call. An incompatible entry or permission failure gives an error. Any ancestors already created remain in place.

### `fs.checked_join`

Join a slash-separated relative name, checking existing child components for symlinks. Empty components, dots, parent traversals, backslashes and invalid names are rejected. Missing children are allowed. The check does not reserve the resulting path.

### `fs.create_text`

Write and sync UTF-8 text in a temporary file, then publish only if the destination is absent. The parent must exist. True means created, false means already present, and other failures return errors.

## Choose replacement permissions

Run in a scratch directory. These four writes replace the same two files to illustrate mode selection. Unix applies the process umask to creation modes. Request an exact mode when you intend to set permission bits explicitly.

```rustv
use std fs;

fn main() -> result<unit> {
    let note = path("private-note.txt");
    fs.replace_text(note, "draft\n")?;
    fs.replace_text_preserving_mode(note, "ready\n")?;
    let report = path("shared-report.txt");
    fs.replace_text_with_mode(report, "draft\n", 0o640)?;
    return fs.replace_text_exact(report, "ready\n", some(0o640));
}
```

### `fs.replace_text`

Publish a complete UTF-8 replacement with a default creation mode of `0o600`. The parent must exist. The file is synced before replacement. A later Unix directory sync can report an error after publication.

The same ordering applies to the other replacement functions. If you need to detect a concurrent writer, use [staged output](#detect-changes-before-publishing).

### `fs.replace_text_with_mode`

Replace text using a creation mode from `0o000` through `0o777`. Unix applies the umask. Other systems use their default temporary file permissions.

### `fs.replace_text_preserving_mode`

Replace text while retaining the existing file’s basic permissions. A missing destination uses `0o666` subject to the umask. A symbolic link is rejected.

### `fs.replace_text_exact`

Replace text and apply the optional Unix permission bits exactly. `none()` selects mode preservation. Bits above `0o777` on Unix and symbolic link destinations cause errors.

## Detect changes before publishing

Use a fresh scratch directory. Keep the lock handle in scope across the read and write. The file stamp checks for changes to the destination while a new version is prepared. All writers must agree on the same lock for mutual exclusion.

```rustv
use std fs;

fn main() -> result<unit> {
    let root = path("revision-demo");
    fs.create_dirs(root)?;
    let guard = fs.lock_dir(root)?;
    let file = fs.join(root, "state.txt");
    fs.create_text(file, "first\n")?;
    let before = fs.file_stamp(file)?;
    let data = fs.read_stamped(file, before, 4096)?;
    if data == b"first\n" {
        let pending = fs.stage_text(file, "second\n", some(before))?;
        fs.publish_staged(pending)?;
    }
    return ok(());
}
```

### `fs.lock_dir`

Acquire an exclusive OS lock on a directory without creating a sidecar file. The call waits for the lock. The last handle releases it. On Linux a final symlink is rejected.

### `fs.file_stamp`

Capture a regular file’s size and identity or modification metadata for later comparisons. The `size` field counts bytes. Missing paths and non-regular entries are errors.

### `fs.read_stamped`

Read up to `maximum` bytes only if the regular file matches the supplied stamp. The check runs when opening and again after reading. A mismatch or oversized file yields an error.

### `fs.stage_text`

Prepare and sync a private replacement in the destination’s directory. Pass `some(stamp)` to require that file version, or `none()` to require absence. Dropping all unpublished handles discards the pending file.

### `fs.publish_staged`

Consume a staged replacement and publish it after checking the staged file and destination. A new file cannot overwrite an existing entry. An existing file’s stamp is an optimistic check. Coordinate concurrent writers with a lock. A failed attempt also consumes the handle.

## Remove only files created by the example

In a scratch directory, take a lock file shared by cooperating writers. Create two temporary files and remove each only when creation succeeded. The lock file remains available for later runs.

```rustv
use std fs;

fn main() -> result<unit> {
    let guard = fs.lock(path("cleanup.lock"))?;
    let first = path("demo-one.tmp");
    if fs.create_text(first, "a")? { fs.remove_file(first)?; }
    let second = path("demo-two.tmp");
    if fs.create_text(second, "b")? {
        let stamp = fs.file_stamp(second)?;
        fs.remove_stamped(second, stamp)?;
    }
    return ok(());
}
```

### `fs.lock`

Create or open a regular file without truncation and wait for an exclusive lock. Keep at least one handle alive while accessing shared data. The last handle releases the lock and leaves the file in place. On Linux, opening a final symbolic link fails and a new file requests owner-only permissions.

### `fs.remove_file`

Remove the named file entry. A missing file, directory or permission failure gives an error. Removing a symlink removes the link itself. An interrupted removal reports its error immediately. Retrying could delete a new entry at that name.

### `fs.remove_stamped`

Check a regular file against a stamp before removing it. A mismatch returns an error. Other writers can still race this check. On Unix a directory sync follows removal.

## Stream a file in the background

Pass a UTF-8 file name to this program. It prints the lines, then counts all the original bytes, including line endings. Each reader sends through a bounded [task queue](task.md), so a slow consumer can process a large file without loading it all at once.

```rustv
use std bytes;
use std fs;
use std task;

fn main() -> result<unit> {
    if list_len(args()) == 0 { return err("Pass a text file"); }
    let file = args()[0];
    let rows = fs.lines(file, 4096, 4)?;
    while let some(row) = task.receive(rows) { print(row?); }

    let blocks = fs.chunks(file, 8192, 2)?;
    let mut total = 0;
    while let some(block) = task.receive(blocks) {
        total += bytes.len(block?);
    }
    print(f"{total} bytes");
    return ok(());
}
```

Opening the file can fail before you receive the queue. A read error arrives as the last `err` message. The producer stops on the first oversized line without waiting for another delimiter. End of file closes the queue. Use these helpers for regular files.

Call `task.close` on any copy of the receiver to stop reading early. All copies can still drain the messages already in the queue. Dropping just one copy keeps the producer running for the others. Closing the queue or dropping the last receiver cancels the producer, though a file operation already in progress may finish.

### `fs.lines`

Read UTF-8 lines with a byte limit per line and a positive queue capacity. The reader strips LF and CRLF. Empty lines are preserved, as is the final line without a terminator. The limit counts bytes before the terminator and must be between 1 byte and 16 MiB, inclusive. Invalid UTF-8 or an oversized line ends the stream with an error.

### `fs.chunks`

Read blocks of the requested byte size into a queue with the specified capacity. Choose 1 byte through 16 MiB and a positive capacity. Only the final block can be shorter. An empty file produces no blocks.

## Watch for edits

Make a change in the current directory within five seconds of starting this example. Saving a document can create a temporary file before renaming it to the final path. Keep reading until the edits settle. Use the signal to refresh your listing.

```rustv
use std fs;

fn main() -> result<unit> {
    let watcher = fs.watcher()?;
    if fs.watch_paths(watcher, list<path>(), [path(".")])? {
        let mut wait = 5000;
        while let some(change) = fs.watch_next(watcher, wait) {
            if change.kind == "rescan" { print(change.message); }
            for file in change.paths { print(f"{change.kind} {fs.display(file)}"); }
            wait = 100;
        }
        if fs.watch_change(watcher, 100) { print("More edits arrived"); }
    }
    return ok(());
}
```

### `fs.watcher`

Create a native change watcher with no paths registered. Failure to initialize the operating system’s notification backend returns an error.

### `fs.watch_paths`

Replace the watched roots with recursive and shallow lists. A recursive root covers its descendants. To watch two nested directories without monitoring an entire tree, include both in the shallow list. Either order works. The result is true if any paths are watched. Registration failures propagate.

A failed replacement leaves the current watches in place. A move within the tree can report the original path first, then both paths together. Linux and Android skip symbolic links inside recursive watches. Windows keeps native UTF-16 names and can watch an individual file through its parent directory. On macOS, events use absolute paths. A single edit can report several kinds of change.

BSD systems use kqueue when available and compare directory entries and file metadata. Other systems without a native stream poll for changes every 200 ms. A file created and removed between scans can go unseen. Call `fs.watch_paths` again after a scan error to restart monitoring.

### `fs.watch_change`

Wait for a change notification for up to `milliseconds`. A true result consumes all currently queued notifications. A false result means the wait expired. Access-only events are ignored.

### `fs.watch_next`

Wait up to `milliseconds` for one [`fs.Change`](../api-types.md#fschange) from the same queue. A timeout returns `none()`. The operating system may combine events or report several for a single edit. Refresh the watched roots when the kind is `"rescan"`. If 256 notifications are already pending, the next one replaces the backlog with a single `rescan`. Later notifications follow it in order.

## Inspect a large binary file

Pass a regular file as the first argument. Each operation checks the same metadata stamp before returning. A changed file produces an error. Writers still need coordination if the data must remain stable between calls.

```rustv
use std fs;
use std encoding;

fn main() -> result<unit> {
    let file = option_ok_or(list_first(args()), "expected a file")?;
    let stamp = fs.file_stamp(file)?;
    if stamp.size >= 4 {
        let header = fs.read_range_stamped(file, stamp, 0, 4)?;
        print(encoding.hex(header));
    }
    if let some(offset) = fs.find_stamped(file, stamp, b"data")? {
        print(int_text(offset));
    }
    print(fs.sha256_stamped(file, stamp)?);
    return ok(());
}
```

### `fs.read_range_stamped`

Read exactly `length` bytes at the supplied byte offset. A zero-length read at the end is valid. Overflow, ranges past the end, short reads and stamp changes return errors. Choose a length that fits in memory.

### `fs.find_stamped`

A match can span two input blocks. An empty pattern matches at byte zero after the file passes its stamp checks.

Return the first matching byte offset, including matches across read boundaries. An empty search matches at zero. A missing sequence gives `ok(none())`. Memory use grows with the search sequence plus a fixed block.

### `fs.sha256_stamped`

Stream a stamped regular file through SHA-256 on a blocking worker. The result is a lowercase hexadecimal digest. The reader feeds blocks of up to 64 KiB and checks for both early EOF and a byte beyond the stamped size. The file can be larger than the available memory.

## Load a small UTF-8 file

Read a configuration file with an explicit byte budget. This example expects `settings.txt` in the working directory.

```rustv
use std fs;

fn main() -> result<unit> {
    let settings = fs.read_text_bounded(path("settings.txt"), 4096)?;
    print(settings);
    return ok(());
}
```

### `fs.read_text_bounded`

Read a regular file up to `maximum` bytes and decode UTF-8. Invalid UTF-8, a larger file, a directory or a final symbolic link returns an error. The byte limit applies before decoding and includes line endings.

## Own a temporary directory

Keep the handle for as long as you use the directory. Here the retained subdirectory belongs to a larger temporary workspace. Removing the workspace cleans up both.

```rustv
use std fs;

fn main() -> result<unit> {
    let root = fs.temporary()?;
    let job = fs.temporary_in(root.path)?;
    let output = fs.keep_dir(job)?;
    print(f"kept {fs.is_directory(output)?}");
    fs.discard_dir(root)?;
    print(f"removed {!fs.entry_exists(output)?}");
    ok(())
}
```

### `fs.temporary`

Create a uniquely named directory under the system temporary directory and return a [shared handle](../api-types.md#fstempdir). The last handle attempts to remove the directory and its contents. Copying `handle.path` alone does not keep the directory alive.

### `fs.temporary_in`

Create a temporary directory in an existing parent. Use a parent you control, particularly when preparing a result for publication. On Unix the directory requests owner-only permissions.

Both constructors record the directory’s identity and verify it again before returning the path. If that fails, creation returns an error and the unverified directory may remain. Before keeping, publishing or removing the directory, RustV checks the original handle against the current entry. A changed or unverifiable path is left alone. Keep the parent stable during these operations because the check and the filesystem change happen separately.

### `fs.keep_dir`

Stop automatic cleanup and return the permanent path. Success consumes ownership across all copies of the handle.

### `fs.discard_dir`

Remove the temporary directory and its contents explicitly. This reports cleanup errors that an automatic drop cannot report. Close any open files first. A consumed handle cannot remove the directory a second time.

## Publish a complete directory

Prepare several related files before making their directory visible. This example publishes one prepared directory manually and uses a callback to build another. Both destinations must be new names on the same filesystem as their respective workspaces.

```rustv
use std fs;

fn main() -> result<unit> {
    let root = fs.temporary()?;
    let pending = fs.temporary_in(root.path)?;
    fs.create_text(fs.join(pending.path, "notes"), "one")?;
    fs.publish_dir(pending, fs.join(root.path, "archive"))?;
    let output = fs.join(root.path, "report");
    fs.build_dir(output, |folder| -> result<unit> {
        fs.create_text(fs.join(folder, "title"), "June")?;
        fs.create_text(fs.join(folder, "count"), "3")?;
        ok(())
    })?;
    print(f"ready {list_len(fs.entries(output)?)}");
    ok(())
}
```

### `fs.publish_dir`

Move a temporary directory into place in one rename. An existing destination, including an empty directory, prevents publication. Success consumes the handle. A failed rename leaves the workspace available for another attempt.

### `fs.build_dir`

Create a temporary sibling of the destination, pass the temporary path to the callback and publish on success. Returning an error discards the staged directory. Keep all work inside that directory and finish writing before returning. The operation cannot roll back side effects elsewhere.

## Copy files and trees

Supply byte limits and a maximum number of entries below the source root. An existing destination is left alone. The source and destination parents should remain stable during the copy.

```rustv
use std fs;

fn main() -> result<unit> {
    let work = fs.temporary()?;
    let source = fs.join(work.path, "source");
    fs.create_dirs(fs.join(source, "empty"))?;
    let note = fs.join(source, "note");
    fs.create_text(note, "June")?;
    let size = fs.copy_file(note, fs.join(work.path, "backup"), 64)?;
    let report = fs.copy_tree(source, fs.join(work.path, "snapshot"), 20, 1024)?;
    print(f"{size} bytes");
    print(f"{report.files} file in {report.directories} directory");
    ok(())
}
```

### `fs.copy_file`

Copy a regular file to a new name, returning its size in bytes. A link, a special file, a detected change during the copy or a size above `maximum_bytes` returns an error. RustV writes a temporary file first. On Unix the copy is private and retains the owner's execute bit.

### `fs.copy_tree`

Recursively copy regular files and directories, including empty directories. Return a [copy report](../api-types.md#fscopyreport) after publishing the finished tree. The entry limit counts files and directories below the root. The byte limit covers all file contents combined. Reject links, special files and a destination inside the source. On Unix, trailing slashes on the source leave the final link check in effect. The copy checks individual files as it reads them. Pause writers for a consistent snapshot of the whole tree.

## Edit a text file transactionally

The callback receives `none()` for a missing file and `some("")` for an empty file. It can reject an edit by returning an error. Only the completed replacement becomes visible at the destination.

```rustv
use std fs;

fn main() -> result<unit> {
    let work = fs.temporary()?;
    let file = fs.join(work.path, "color");
    let changed = fs.update_text(file, 32, |old| -> result<text> {
        if old == some("locked") { return err("settings are locked"); }
        ok("blue")
    })?;
    print(f"changed {changed}");
    print(fs.read_text_bounded(file, 32)?);
    ok(())
}
```

### `fs.update_text`

Read a regular UTF-8 file or start with a missing name, call the transformation once and verify the original revision and contents again before replacing it. The same byte limit applies to input and output. Return `true` on publication and `false` for an unchanged file. On Unix existing ordinary permission bits are preserved. New files request owner-only access.

A callback error, invalid text, an exceeded limit or a detected competing edit stops publication. Concurrent updates through this API in one process serialize the final check and rename. Coordinate separate processes and other writers with a shared lock. An error syncing the parent directory after the rename can mean the replacement is already visible.

## Read bytes with a structured error

Use `fs.read_bounded_detailed` when you need to distinguish an absent input, a permission failure and an oversized file. This example converts the error to text only at the application boundary.

```rustv
use std error;
use std fs;

fn main() -> result<unit> {
    let work = fs.temporary()?;
    let file = fs.join(work.path, "reading");
    fs.create_text(file, "42")?;
    let data = error.into_text(fs.read_bounded_detailed(file, 2))?;
    if data == b"42" { print("two bytes"); }
    ok(())
}
```

```text
two bytes
```

### `fs.read_bounded_detailed`

Read at most the requested number of bytes and check for a further byte. Excess input returns `err` with [kind](error.md#identify-a-system-failure) `limit_exceeded`. On an open or read error the chain retains the system cause.
