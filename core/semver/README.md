# semver

Compare versions and match requirements. Import with `use std semver;`.

[API guide](../../docs/api/semver.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Read and compare versions | `semver.parse`, `semver.compare` |
| Select a matching release | `semver.requirement`, `semver.range`, `semver.max_satisfying` |

## Source files

[`semver.rv`](semver.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.semver`](../../tests/contracts/stdlib/semver.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.semver --stage 2
```
