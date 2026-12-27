# url

Parse and resolve URLs. Import with `use std url;`.

[API guide](../../docs/api/url.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Build a URL from a path segment | `url.parse`, `url.resolve`, `url.text` |
| Work with one path segment | `url.segment`, `url.decode_segment` |
| Follow a pagination link | `url.scoped` |
| Read a numeric address | `url.ip` |
| Check a CIDR block | `url.network`, `url.contains_ip`, `url.contains_network` |

## Source files

[`url.rv`](url.rv) [`url_address.rv`](url_address.rv) [`url_host.rv`](url_host.rv) [`url_idna.rv`](url_idna.rv) [`url_number.rv`](url_number.rv) [View all sources](.)

The [SDK adapter](../../stdlib/modules/url/adapter.rv) links the implementation to the native runtime.

## Tests

[`stdlib.url`](../../tests/contracts/stdlib/url.rv) · [`stdlib.url_inputs`](../../tests/contracts/stdlib/url_inputs.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.url stdlib.url_inputs --stage 2
```
