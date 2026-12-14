# Inspect a local file entry

Use `use sdk file_metadata;` to check a path's type, size and modification
time without reading the contents. Select `--package file_metadata` when
preparing a [portable SDK](../portable-sdk.md), use the release packages
or [extend an installed kit](../portable-sdk.md#extend-an-installed-sdk-offline).

## Distinguish a missing entry from an error

The query runs on a worker. A missing entry returns `ok(none())`.
Other I/O errors propagate through `?`. An existing entry includes its
own type, even for a dangling final symbolic link.

```rustv
use sdk file_metadata;

fn main() -> result<unit> {
    let entry = await_rust(file_metadata.inspect(path(".")))?;
    if let some(row) = entry {
        print(row.kind);
        if let some(age) = row.age_seconds { print(int_text(age)); }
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
specific. The final symbolic link is inspected directly. Normal OS path
resolution applies to earlier components. The observation cannot guarantee
that a path remains unchanged.

`modified_at` is an optional UTC timestamp with the available fractional
precision. Missing timestamps and dates outside four-digit RFC 3339 years
have no formatted value. `age_seconds` counts whole elapsed seconds from
modification to observation. A future or missing modification time has no
age. An age of zero means less than one second has elapsed.
