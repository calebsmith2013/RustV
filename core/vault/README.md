# vault

Manage named values in a private vault. Import with `use std vault;`.

[API guide](../../docs/api/vault.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Save and look up a value | `vault.set`, `vault.get` |
| Merge values and clean up the sample | `vault.merge`, `vault.names`, `vault.delete` |

## Source files

[`vault.rv`](vault.rv)

The [SDK adapter](../../stdlib/modules/vault/vault.rv) links the implementation to the native runtime.

## Tests

[`stdlib.vault`](../../tests/contracts/stdlib/vault.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.vault --stage 2
```
