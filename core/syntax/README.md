# syntax

Inspect source code with syntax trees. Import with `use std syntax;`.

[API guide](../../docs/api/syntax.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Extract the names of functions | `syntax.parse`, `syntax.nodes`, `syntax.field` |
| Compare children with descendants | `syntax.children`, `syntax.within` |

## Source files

[`syntax_arena.rv`](syntax_arena.rv) [`syntax_cpp.rv`](syntax_cpp.rv) [`syntax_engine.rv`](syntax_engine.rv) [`syntax_external.rv`](syntax_external.rv) [`syntax_languages.rv`](syntax_languages.rv) [View all sources](.)

The [SDK adapter](../../stdlib/modules/syntax/adapter.rv) links the implementation to the native runtime.

## Tests

[`stdlib.syntax`](../../tests/contracts/stdlib/syntax.rv) · [`stdlib.syntax_inputs`](../../tests/contracts/stdlib/syntax_inputs.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.syntax stdlib.syntax_inputs --stage 2
```
