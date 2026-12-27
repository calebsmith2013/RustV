# ids

Work with sortable and short identifiers. Import with `use std ids;`.

[API guide](../../docs/api/ids.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Encode a known ULID | `ids.ulid_from_parts`, `ids.ulid_text`, `ids.parse_ulid` |
| Issue increasing ULIDs | `ids.ulid`, `ids.sequence`, `ids.next` |
| Exchange a BSON ObjectId | `ids.object_id`, `ids.object_text`, `ids.parse_object` |
| Choose a short alphabet | `ids.nanoid`, `ids.nanoid_with` |
| Check CUID formats | `ids.cuid1`, `ids.cuid2`, `ids.is_cuid1` |

## Source files

[`ids.rv`](ids.rv) [`cuid.rv`](cuid.rv) [`cuid_state.rv`](cuid_state.rv) [`object_id.rv`](object_id.rv) [`uuid_clock.rv`](uuid_clock.rv) [View all sources](.)

The [SDK adapter](../../stdlib/modules/identifiers/ids.rv) links the implementation to the native runtime.

## Tests

[`stdlib.ids`](../../tests/contracts/stdlib/ids.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.ids --stage 2
```
