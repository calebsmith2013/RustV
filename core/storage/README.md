# storage

Save progress and preferences. Import with `use std storage;`.

[API guide](../../docs/api/storage.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Remember a player | `storage.save`, `storage.load`, `storage.keys` |
| Beat a high score | `storage.best`, `storage.persistent` |
| Inspect a downloaded draft | `storage.backup`, `storage.pack_versioned`, `storage.backup_keys`, `storage.backup_value`, `storage.backup_versioned` |
| Upgrade a save | `storage.load_versioned`, `storage.save_versioned` |
| Save only if the record is current | `storage.load_versioned`, `storage.replace_versioned` |

## Source files

[`storage.rv`](storage.rv)

The [SDK adapter](../../stdlib/modules/storage/README.md) links the implementation to the native runtime.

## Tests

[`stdlib.storage`](../../tests/contracts/stdlib/storage.rv) · [`stdlib.storage_session`](../../tests/contracts/stdlib/storage_session.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.storage stdlib.storage_session --stage 2
```
