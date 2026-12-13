# Projects and CLI

See [RustV projects](../docs/toolchain.md#rustv-projects) for user-facing syntax.

- `bootstrap/workspace.rs` resolves directories, defaults and local dependencies. Explicit file lists keep their historical meaning. Tools that edit a package should use its owned files and leave dependency files alone.
- Application manifests reuse the TOML parser already built into the SDK's `rustv-import` executable. The driver reads NUL-delimited pairs from `--manifest`. This keeps the seed build independent of Cargo. The importer is needed beside a compiler that opens a manifest. A plain directory with `main.rv` still works without it.
- `bootstrap/launch.rs` launches builds without a shell. `bootstrap/starters.rs` writes new projects with exclusive file creation and cleans up only files created in the failed attempt.
- The checkout wrapper and the SDK command `rustv` select stage one. Keep `rustv1` working for old scripts. The separate Python prototype uses its original geometry subset.
- Run `python3 tests/projects.py build/rustv1`, `python3 tests/launch.py build` and `python3 tests/native_project.py build/rustv1` for application projects, starter creation and Cargo workspace compatibility.
