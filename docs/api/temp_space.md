# Create temporary files and directories

Import `use sdk temp_space;` in the [standalone kit](../toolchain.md#use-packages-in-a-standalone-command), a full SDK or a portable SDK built with `--package temp_space`. Each returned handle owns cleanup. Keep it alive while using its path. RustV attempts to remove the file or directory when the last handle is dropped.

The system supplies fresh randomness for each name. An existing entry
causes a retry, up to 128 attempts. Failure to obtain randomness or another
creation error stops immediately. On Unix, new files request mode `0600`
and directories `0700`, subject to the process umask.

Before cleanup, RustV checks that the original entry still occupies the path and
that the path is not a symbolic link or Windows reparse point. If verification
fails, cleanup is skipped. A renamed original must be removed separately.
If creation cannot capture an identity, it returns an error and may leave the
new entry behind.
This check is not atomic with deletion. Do not concurrently rename or replace
entries while their last handle is being dropped.

## Work in a temporary directory

Create a private scratch directory and an empty temporary file. The paths are available for standard filesystem operations, while the handles keep both entries alive.

```rustv
use sdk temp_space;

fn main() -> result<unit> {
    let directory = await_rust(temp_space.directory())?;
    let file = await_rust(temp_space.file())?;
    print(path_text(temp_space.directory_path(directory))?);
    print(path_text(temp_space.file_path(file))?);
    return ok(());
}
```

### `temp_space.directory`

Create a uniquely named directory under the operating system's temporary directory. The handle removes it and its contents when the last copy is dropped. Keep the handle alive for as long as any path inside the directory is needed.

### `temp_space.directory_path`

Return a copy of the directory path. This does not transfer cleanup ownership. Retain the `Directory` handle while using the path.

### `temp_space.file`

Create a unique, empty temporary file. Its handle removes the original file when the last copy is dropped, provided it still occupies the path.

Replacement-based writers such as `fs.replace_text` and `io.stage` followed by
`io.commit` publish a different file at that path. The identity check then skips
cleanup, leaving the replacement behind even if the handle is retained. For
these writers, create the destination inside a retained temporary directory
instead. The directory handle removes its contents when it is dropped.

### `temp_space.file_path`

Return a copy of the file path. This does not transfer cleanup ownership. Retain the `File` handle while using the path.
