# Module checks

[portable.rs](portable.rs) exercises module interfaces in the portable
configuration. Compare [the module registry](../lib.rs) with
[the target matrix generator](../../../tools/target_matrix.py) when
investigating a call that works only in a full SDK.

Keep tests that use private module internals in [unit/](unit/).
The owning module includes each of these files with `#[cfg(test)]`.
Cargo treats every top-level Rust file here as a separate integration
test. Keep [portable.rs](portable.rs) at the top level to exercise the
published interface on macOS and Windows.
