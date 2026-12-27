# test

Check a RustV program. Import with `use std test;`.

[API guide](../../docs/api/test.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Check a score and a timer | `test.equal`, `test.not_equal`, `test.expect` |
| Read a fixture | `test.fixture`, `test.fixture_bytes` |
| Check rows of data | `test.each`, `test.table` |
| Generate repeatable inputs | `test.property`, `test.integers` |
| Reduce a counterexample | `test.check`, `test.shrink_int` |
| Control a scheduler clock | `test.advance`, `test.event` |

## Source files

[`test.rv`](test.rv) [`test_assertions.rv`](test_assertions.rv) [`test_fixtures.rv`](test_fixtures.rv)

The [RustV adapter](../../stdlib/modules/test/adapter.rv) links the implementation to the native runtime.

## Tests

[`stdlib.test`](../../tests/contracts/stdlib/test.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.test --stage 2
```
