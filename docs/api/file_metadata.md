# Inspect a local file entry

Check a path's type, size and modification time without reading the file.
Select `--package file_metadata` when
preparing a [portable SDK](../portable-sdk.md), use the release packages
or [extend an installed kit](../portable-sdk.md#extend-an-installed-sdk-offline).

## Distinguish a missing entry from an error

The query runs on a worker. A missing entry returns `ok(none())`.
Other I/O errors propagate through `?`. An existing entry includes its
own type, even for a dangling final symbolic link.

Save the example as `inspect.rv` and run `rustv run inspect.rv -- notes.txt`.
Try it again after renaming the file. With no argument the example inspects
the current directory.

```rustv
use sdk file_metadata;

fn main() -> result<unit> {
    let target = option_unwrap_or(list_get(args(), 0), path("."));
    let entry = await_rust(file_metadata.inspect(target))?;
    if let some(row) = entry {
        print(row.kind);
        if row.kind == "file" { print(int_text(row.size) + " bytes"); }
        if let some(stamp) = row.modified_at { print(stamp); }
        if let some(age) = row.age_seconds { print(int_text(age) + " s old"); }
    } else {
        print("Missing");
    }
    return ok(());
}
```

### `file_metadata.inspect`

Pass a native `path`. The result contains an optional
[entry](../api-types.md#file_metadataentry). Its `kind` is `file`,
`directory`, `symlink` or `other`. The operating system reports `size` in
bytes. Its meaning for directories and other special entries is platform
specific. To inspect a symbolic link itself, pass its name without a trailing
directory separator. Earlier components follow normal OS path resolution.
The entry can change after the query.

`modified_at` is an optional UTC timestamp with the available fractional
precision. Missing timestamps and dates outside four-digit RFC 3339 years
have no formatted value. `age_seconds` counts whole elapsed seconds from
modification to observation. A future or missing modification time has no
age. An age of zero means less than one second has elapsed.
