# toml

Read and edit TOML configuration. Import with `use std toml;`.

[API guide](../../docs/api/toml.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Load typed settings | `toml.decode`, `toml.encode`, `toml.encode_pretty` |
| Read a nested value | `toml.parse`, `toml.document`, `toml.query` |
| Edit a snapshot | `toml.set_text`, `toml.set_json`, `toml.remove` |
| Patch a named table and undo one edit | `toml.is_table_at`, `toml.edit_table`, `toml.restore_entry` |

## Source files

[`toml.rv`](toml.rv) [`toml_codec.rv`](toml_codec.rv) [`toml_document.rv`](toml_document.rv) [`toml_edit.rv`](toml_edit.rv) [`toml_input.rv`](toml_input.rv) [View all sources](.)

The [SDK adapter](../../stdlib/modules/toml/toml.rv) links the implementation to the native runtime.

## Tests

[`stdlib.toml`](../../tests/contracts/stdlib/toml.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.toml --stage 2
```
