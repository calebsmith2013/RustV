# document

Extract text from documents. Import with `use std document;`.

[API guide](../../docs/api/document.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Identify installed converters | `document.capabilities`, `document.profile` |
| Read a report with a deadline | `document.extract`, `document.extract_for` |

## Source files

[`document.rv`](document.rv)

The [SDK adapter](../../stdlib/modules/document/document.rv) links the implementation to the native runtime.

## Tests

[`stdlib.document`](../../tests/contracts/stdlib/document.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.document --stage 2
```
