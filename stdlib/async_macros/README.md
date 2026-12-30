# Tokio entry points for the native SDK

[The token bridge](lib.rv) reads Rust attribute arguments, keeps the
original signature and body tokens, and emits the call that drives the
future. [The RustV policy](../../core/runtime/async_entry.rv) validates
scheduler choices and constructs the output variants and mask for
`select!`. The bridge uses the compiler's token API directly.

Run `python3 tools/contracts.py stdlib.async_entry stdlib.async_macros --stage 2`
from the repository root. [The compiler fixture](../../tests/contracts/async_expansion.rv)
checks accepted and rejected attributes. A kit built with `--data-libs`
exercises [the shared RustV host](../../tests/programs/runtime/portable_consumer.rv).
