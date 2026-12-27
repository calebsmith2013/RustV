# Runtime tests

Start in [unit/](unit/) to check how the [executor](../executor.rs)
manages blocking work. The test module lives inside its owner so it can
exercise private queue state. Keep new private test files in the subfolder.
Cargo treats top-level Rust files here as independent test programs.

For module adapters use [the module tests](../../tests/programs/runtime/modules/). For
application-facing behavior use [the RustV contracts](../../tests/contracts/).
