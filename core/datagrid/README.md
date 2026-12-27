# datagrid

Browse a virtual table. Import with `use std datagrid;`.

[API guide](../../docs/api/datagrid.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Format visible rows | `datagrid.create`, `datagrid.columns`, `datagrid.headers` |
| Move a selection | `datagrid.select`, `datagrid.selected`, `datagrid.includes` |
| Drag and scroll | `datagrid.step`, `datagrid.hit`, `datagrid.bounds` |
| Apply an ordering | `datagrid.sort`, `datagrid.sorting`, `datagrid.order` |
| Edit a row across a sort | `datagrid.edits`, `datagrid.revise`, `datagrid.commit_edit` |
| Review, apply and undo several changes | `datagrid.review`, `datagrid.changes`, `datagrid.apply_batch` |
| Compare two writers and undo only local changes | [`datagrid.reconcile`](../../docs/api/datagrid.md#compare-concurrent-edits), `datagrid.conflicts`, `datagrid.resolve_batch` |

## Source files

[`datagrid.rv`](datagrid.rv) [`datagrid_edits.rv`](datagrid_edits.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.datagrid`](../../tests/contracts/stdlib/datagrid.rv) · [`stdlib.datagrid_edits`](../../tests/contracts/stdlib/datagrid_edits.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.datagrid stdlib.datagrid_edits --stage 2
```
