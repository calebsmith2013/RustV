# xml

Read XML elements and events. Import with `use std xml;`.

[API guide](../../docs/api/xml.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| List the opening tags | `xml.elements` |
| Walk a document on disk | `xml.open`, `xml.next` |

## Source files

[`xml.rv`](xml.rv)

The [SDK adapter](../../stdlib/modules/xml/README.md) links the implementation to the native runtime.

## Tests

[`stdlib.xml`](../../tests/contracts/stdlib/xml.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.xml --stage 2
```
