# Language behavior

[Calls](calls.rv), [control flow](control.rv), [generics](generics.rv),
[callbacks](callbacks.rv) and [guards](guards.rv) exercise the behavior
seen by RustV programs. The [source location test](source_sites.rv) checks
the error tables emitted by the selected compiler for generated modules.
Run `python3 tools/contracts.py language --stage 2` to check the group.
Use [compiler contracts](../compiler/README.md) for pass-level invariants
and [compiler integration tests](../../compiler/README.md) for diagnostics.
