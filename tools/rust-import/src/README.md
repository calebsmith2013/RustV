# Importer source map

[main.rv](main.rv) dispatches commands and checks that the native
translator can rebuild these modules. [The build list](../build.rv) and
[seed](../../../bootstrap/importer/README.md) describe the initial build.

| Task | RustV sources |
| --- | --- |
| Import function signatures, types, constants and names | [Types](types.rv), [imports](imports.rv), [constants](constants.rv) |
| Translate expressions and statements | [Control flow](control.rv), [iteration](iteration.rv), [ranges](ranges.rv), [numbers](numeric.rv) |
| Translate data structures and paths | [Bytes](bytes.rv), [maps](maps.rv), [paths](paths.rv), [records](records.rv), [strings](strings.rv), [vectors](vectors.rv) |
| Read a manifest or package a library | [Manifest I/O](manifest.rv), [manifest schema](../schema.rv), [pack TOML](pack_toml.rv), [pack JSON conversion](../pack.rv), [archive](archive.rv) |
| Convert a workspace | [Project driver](project.rv), [workspace](project_workspace.rv), [workspace settings](../workspace.rv), [workers](project_workers.rv), [cache](project_cache.rv) |
| Lower native syntax and preserve locations | [Headers](project_headers.rv), [syntax](project_syntax.rv), [diagnostics](project_diagnostics.rv) |

Use [the control flow checks](../../../tests/interop/rust_import_control.py)
to compare translated functions with independently compiled source.
