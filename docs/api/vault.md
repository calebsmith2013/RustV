# Manage named values in a private vault

Build vault applications with the full SDK or the
[Linux service SDK](../toolchain.md#build-a-linux-service-sdk).
Use an owner-only directory for each Linux vault. RustV stores the encrypted entries in that directory and a separate master key in `rustv/vault` under the user’s data home. Keep both available across runs. The examples use disposable values in a dedicated directory and never print their contents.

Names must be 1 to 1,024 UTF-8 bytes and contain no control characters.
A value can use up to 65,536 bytes. The entire JSON object, including
escapes, must fit in 8 MiB. Failed writes leave the previous entries
in place. A merge with no changes keeps the existing encrypted file.

## Save and look up a value

Run in a scratch directory with a disposable data home. The first write can create both the store and its master key. Check presence separately from access or authentication failure.

```rustv
use std vault;

fn main() -> result<unit> {
    let dir = path("example-vault");
    vault.set(dir, "demo", "sample only")?;
    if let some(value) = vault.get(dir, "demo")? {
        if value == "sample only" { print("Found the example"); }
    }
    return ok(());
}
```

### `vault.set`

Insert or replace one name and text value in a locked vault transaction. Names must contain 1 through 1,024 bytes without control characters. Values may contain up to 65,536 bytes. Invalid entries and private storage errors propagate.

### `vault.get`

Retrieve a named value as optional text. A missing name gives `none()`. Invalid storage permissions, an unreadable key or failed authentication returns an error.

## Merge values and clean up the sample

Use a disposable vault. The first merge adds two names to an empty store. Repeating the merge with those names already present adds zero, even if their values change. List the names and remove only the sample entries.

```rustv
use std vault;

fn main() -> result<unit> {
    let dir = path("example-vault");
    let mut values = map<text, text>();
    put(values, "demo-a", "first example");
    put(values, "demo-b", "second example");
    print(int_text(vault.merge(dir, values)?));
    for name in vault.names(dir)? { print(name); }
    for name in ["demo-a", "demo-b"] {
        if vault.delete(dir, name)? { print(name); }
    }
    return ok(());
}
```

### `vault.merge`

Insert or update a map in one transaction and return the number of newly added names. Updates do not increase the count. Every entry is validated and the serialized store is limited to 8 MiB.

### `vault.names`

Return the stored names in sorted order without returning their values. A new, empty vault gives an empty list. Access and authentication errors propagate.

### `vault.delete`

Remove one named entry and return whether it existed. Deleting a missing name returns false. The vault directory and shared master key remain in place.
