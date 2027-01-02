# Write compressed tar archives

Build a deterministic tar stream with Zstandard compression. Choose a destination on disk, add members in a stable order, then publish the finished file. RustV compresses the stream in blocks of up to 128 KiB without a dictionary. Compare the unpacked records when checking exports across SDK versions. The compressed bytes and file size can change. See [repository datasets](../standard.md#git-archives-and-repository-datasets) for a larger export workflow. To read a tar archive or build one in memory, use [`std tar`](tar.md).

## Publish an archive with a file and a link

Run this example in a scratch directory. It creates `out/` if needed and publishes `out/notes.tar.zst`. Inside the archive, `latest` points to `notes/hello.txt`. Each `?` stops the export on error.

```rustv
use std archive;

fn main() -> result<unit> {
    let bundle = archive.create(path("out/notes.tar.zst"))?;
    archive.file(bundle, "notes/hello.txt", b"Hello, RustV!\n", 0o644)?;
    archive.link(bundle, "latest", "notes/hello.txt")?;
    archive.finish(bundle)?;
    print("Published notes.tar.zst");
    return ok(());
}
```

Once you see `Published notes.tar.zst`, [check both members and try a failed export](../api.md#verify-a-compressed-archive). The original archive should still be readable.

### `archive.create`

Open a temporary tar.zst writer beside the destination. The path must name a file. Missing parent directories are created. The default mode is `0o600` subject to the Unix umask. Use `archive.create_with_mode` for other permissions. The destination stays unchanged until `archive.finish`. Dropping the last unfinished writer discards the temporary file.

### `archive.file`

Append a regular file containing the supplied bytes. Use a nonempty relative member name without `..` or a drive prefix. On Windows, backslashes in member names become `/`; on other hosts, backslashes are rejected so the archive cannot gain a different path when extracted on Windows. Member names and link targets cannot contain a NUL byte. Long UTF-8 names and targets use GNU tar extension records. Only the low nine permission bits of `mode` enter the tar header. An invalid name or write error closes the shared writer. Use forward slashes in portable member names.

### `archive.link`

Append a symbolic link whose target is stored as text in the archive. The member name follows the same rules as `archive.file`. Choose a target relative to the link’s directory and keep it within the archive tree. A failed append closes the writer.

### `archive.finish`

Close the tar and Zstandard streams, sync the file and replace the destination. Copies share one closing attempt. A second finish returns an error. On Unix a final directory sync can report an error after the file has been published.

## Choose permissions for the output file

Use `create_with_mode` to let a group read the archive. The member’s mode is independent of the archive file’s permissions. Here the owner alone can execute the archived script.

```rustv
use std archive;

fn main() -> result<unit> {
    let bundle = archive.create_with_mode(path("scripts.tar.zst"), 0o640)?;
    archive.file(bundle, "hello.sh", b"#!/bin/sh\necho hello\n", 0o700)?;
    return archive.finish(bundle);
}
```

### `archive.create_with_mode`

Start a staged tar.zst archive with an explicit output permission mask. Modes above `0o777` return an error. Unix applies the current umask. Other targets use their default temporary file permissions. Use `archive.create` for the default mode.
