# lfs

Update a Git LFS checkout. Import with `use std lfs;`.

[API guide](../../docs/api/lfs.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Check a checkout before updating | `lfs.checkout_step`, `lfs.sync` |
| Reuse an HTTPS authorization | `lfs.checkout_step_https`, `lfs.sync_https` |
| Inspect an SSH checkout | `lfs.checkout_step_ssh` |

## Source files

[`lfs_checkout.rv`](lfs_checkout.rv)

The [SDK adapter](../../stdlib/modules/git/lfs.rv) links the implementation to the native runtime.

## Tests

[`stdlib.lfs`](../../tests/contracts/stdlib/lfs.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.lfs --stage 2
```
