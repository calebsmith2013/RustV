# Projects and CLI

See [RustV projects](../docs/toolchain.md#rustv-projects) for user-facing syntax.

## Application starters

`compiler/new_project.rv` selects a built-in application and keeps the
destination as a native path. The seed in `bootstrap/launch.rs` and the
self-hosted stages use `bootstrap/starters.rs` to install the original
RustV program and its guide from `examples/starters/`. Publish the entry
point last, using the same manifest, ignore and rollback rules as forms.
Keep embedded files in `COMPILER_SOURCES` in `mk/inputs.mk`.

Run `make check-app-starters` to compare all three stages including
collisions and invalid flags. Exercise selection with
`python3 tools/contracts.py compiler.new_project`. Run the generated
host projects with `rustv test`. The board and kernel projects require
`rustv-arduino` and `rustv-os`, respectively.

## Form Studio projects

For paged layouts, `tools/form_studio/designer/controls.rv` records a
boundary change as one history entry. Keep preview and desktop on
`ui.form_view`. The web template posts `html.form_page` to `forms.bind_page`
and distinguishes malformed input (400), field errors (422) and a
successful step (200). Only completion reaches the callback. Exercise
both versions using `make check-form-studio`.

`rustv new --form [--web] DIRECTORY` goes through
[the project launcher](../bootstrap/launch.rs) and the existing
create-new and rollback logic in [starters.rs](../bootstrap/starters.rs).
The registry embeds [the application templates](../tools/form_studio/README.md)
in the compiler. Keep `mk/inputs.mk` in sync with those assets. The
designer has its own entry point and reads and replaces `layout.form`
in the working directory. The app embeds it at compile time. Keeping
`events.rv` outside the designer makes preview independent of application
side effects. Cooperating saves lock the directory and check the original
contents with `fs.update_text`. External editors can still race a file
check.

Run `make check-form-studio` for both generated projects, the UI model,
stale saves and the actual HTTP handler. The launcher test uses a
temporary directory with spaces and checks rollback on an existing
`main.rv`. See [the form tutorial](../docs/toolchain.md#build-a-form-visually).

## Project settings and assistant tools

[`compiler/project_tools.rv`](../compiler/project_tools.rv) selects a project by original argument position. For `mcp --no-project` skip workspace lookup. A staged worker exit is final even on failure. Only a failed start permits the embedded fallback. Run `python3 tools/contracts.py compiler.project_tools --stage 2` and `python3 tests/sdk/studio_mcp.py build/kit` after staging.

[`bootstrap/project_tools.rs`](../bootstrap/project_tools.rs) resolves a project once and stages only embedded [RustV tools](../tools/project/README.md). Keep the launcher independent of package code. The editor calls `terminal.with_screen` for scoped raw input. Classify its callback alongside file operations in `compiler/operations.rv` and `bootstrap/operations.rs` so a closure can borrow project state until the session returns. `native/terminal/session.rv` owns the restoration guards. The launcher no longer starts a terminal utility. Keep the line fallback for pipes and `TERM=dumb`. `make check-project-tools` exercises the editor on a disposable pseudo-terminal on Linux and macOS. [`core/dotenv/dotenv.rv`](../core/dotenv/dotenv.rv) is the common document parser. The editor stages a private replacement against the observed file stamp and checks Git before publishing. Cooperating writers lock the directory. External writers can still race a filesystem check.

[`rustv db`](../docs/databases.md#migrate-a-project-database) shares root selection. [The driver](../bootstrap/database.rs) checks the size of the selected inventory before reading files and enforces the limits again on actual reads. Each migration compiles as a separate module. Live commands hash the same CRLF-normalized bytes. Status and version skip all migration bodies. The `--from` guard narrows compilation while preserving the complete applied-file check.

[Argument parsing and generator](../compiler/database_commands.rv) use the same name and version rules as discovery. The launcher needs generated scanner types and embeds the worker sources. List both with the staged drivers in `mk/inputs.mk` to avoid rebuilding the seed when editing the launcher or worker. Keep secrets in the worker process. Treat migration code as trusted project input.

`db new` holds `db/.rustv-new.lock` across discovery and publication. Keep that file in place between calls so waiting processes lock the same file. The driver creates `db/.gitignore` only if absent, to exclude the lock and default SQLite files while preserving project rules.

The [worker](../tools/project/db_main.rv) validates the entire selected range before executing a file. [History](../tools/project/db_history.rv) must match a local prefix. PostgreSQL and SQL Server keep one locked session and one transaction per file. MySQL records the statement about to run before DDL because a disconnect cannot prove whether it committed. Never treat a marker as a resume point. SQLite uses a monotonic file generation, including on rollback. Run `make check-project-tools check-database-migrations` for the worker and CLI. `make check-standalone-sdk` checks offline planning before installing the SQLite driver and live migrations afterward. See the [library notes](library.md#databases) for SQL and adapter contracts.

A new Lantern project includes `.gitignore` alongside `main.rv` and `RustV.toml`. Keep its dotenv exclusions intact when exporting to WebAssembly. Check all three starter files before and after export with `python3 tests/sdk/web_target.py`.

`make stage-mcp STUDIO_KIT=build/kit` in `mk/ide.mk` compiles the RustV worker alongside a Linux Studio kit. The receipt has three lines. The first hashes the exact bytes of `VERSION`, `files.rv`, `mcp.rv` and `rpc.rv` in `SERVER` order. The next two hold the worker SHA-256 and byte count. Keep `tools/package_portable_release.py` and `tools/kit/prepare.rv` in sync. Check the executable digest at packaging and installation. Hashing the whole worker with a development compiler on every connection took longer than compiling from source. At startup check regular sibling files, source identity and size. Use the embedded fallback for other kits, mismatches and launch failures. Never retry after a process has started. Always generate a fresh catalog and set project scope in the driver. Run `python3 tests/sdk/studio_mcp.py build/kit` for an isolated launch without libraries or a compiler, both scopes and stale or incomplete pairs.

Only the fixed project files `.env` and `.env.example` feed the MCP settings tool. A reply can contain names and presence states. Keep comments, values, filesystem diagnostics and inherited variables out of every response. For API lookups, `bootstrap/lsp/mod.rs::mcp_catalog` exports installed signatures, types, public fields and package names to the embedded worker. Leave the console catalog and prefix response shape unchanged. `tools/project/mcp.rv` ranks qualified names, handles up to eight exact lookups in one request and supplies runnable web and collections guides. For ranked and batched enum results, `enum_example` renders a typed, exhaustive match using `Type::Choice { … }`. Derive it from the declaration because a variant list alone led clients to guess an invalid pattern. Keep `ApiItem` sparse. `SdkIndex.unavailable` comes from `Catalog::restrictions` for the installed target. Use the member diagnostic or its module fallback in `api_item`. Never include manifest contents or kit paths. Run `python3 tests/sdk/studio_mcp.py <studio-kit>` to check all examples through a relocated worker. Keep the schema, guide list and Studio capability checks in sync. Run `make check-project-tools` for the keyboard, protocol, redaction and cross-stage checks and `python3 tools/contracts.py stdlib.dotenv --stage 2` for the document contract.

## Shared synchronous runtime

[Embedding multiple modules](../docs/embedded.md#share-a-runtime-across-modules)
uses the wrapped `emit-sync` path in [synchronous.rs](../bootstrap/synchronous.rs).
One owner exposes the generated prelude and imported libraries inside
the crate. Import the prelude directly in each consumer so the owner's
own functions and records cannot change name resolution. Sort the
requested module names to stabilize output and rebuild the host
binding locally. Validate path components in `compiler/embedded.rv` and the stage-zero fallback in `bootstrap/synchronous.rs` before emitting Rust source. Leave the normal and inline prelude bytes unchanged.
Both source and portable drivers advertise the flags in `--help`
using the same usage line. A host can check for both flags before
switching away from independent output. A module outside the crate root
can own the same prelude. Pass `--use-runtime crate::group::rustv`
to consumers and use the validated path for both the prelude and
library bindings. Keep the local host path unchanged. The nested
fixture checks source locations after the path length changes, rejects
invalid path components and compares the root shorthand byte for byte.

The `check-bootstrap` target runs both synchronous module suites.
Run `make build/rustv2 && python3 tests/sdk/shared_sync.py` for collection
interchange, local callbacks, missing owner imports, source locations
and identical output across the three stages. Also run
`python3 tests/compiler/synchronous.py` for the self-contained modules.

## Portable Rust hosts

The [portable host path](../bootstrap/rust_host.rs) starts from an explicit
`build --rust-host FILE.rs`. It keeps that file as rustc's crate root.
Any `.rv` files form one synchronous module, exposed through
`include!(env!("RUSTV_MODULE"))` in the host. Ordinary mixed source builds
still send `.rs` files to the importer. Keep this path separate from the
Lantern host entry point and its engine dependencies.

The generated map interface in `bootstrap/maps.rs` is shared with the
native runtime. Hosts can move a `BTreeMap` in via `RvMap::from`, borrow
it through `as_map` and recover it through `into_map`. Keep the borrow
free of `Clone` bounds and use the same unique-owner fast path as
`RvList::into_vec`. After `make build/rustv2`, run
`python3 tests/compiler/synchronous.py` to check pointer stability and shared
snapshot isolation at all three compiler stages.

The driver reuses target selection, backend flags, link staging and alias
checks. It rejects the source cache for arbitrary native inputs.
For `RUSTV_INCREMENTAL_DIR`, `Options::link_rust_host` in `bootstrap/rust_host.rs`
gives rustc a separate directory by target, absolute source path and test
mode. It limits the incremental build to eight codegen units per target.
A different `RUSTV_MODULE` on every edit invalidates compiler work.
Create the generated file exclusively at a stable absolute path inside
the slot and remove it when rustc returns, including error paths. If the
name is busy or left over, use the private job directory and leave the
other file untouched. Without incremental mode, always use that private
directory. The driver still runs rustc so it sees live host modules,
embedded files and environment values. See `tests/sdk/portable_host.py` for
these inputs, busy paths, link failures and target isolation.

[Rust host selection](../docs/portable-sdk.md#compile-a-rust-host) uses
the same catalog for `--sdk-crate` and `sdk-crates` in program manifests.
`tools/build_portable_sdk.py` records each target rlib's basename and
explicit package version in `stdlib-deps/rustv-crates.tsv`. In later stages
`compiler/targets.rv` checks selectors and version records. `sdk_catalog`
only accepts names present in the target directory, asks the driver
whether each candidate is a file and retains ambiguity across all variants.
The Rust seed in `bootstrap/rust_host.rs` performs the same checks.
Exercise malformed records, missing files and multiple variants with
`python3 tools/contracts.py compiler.dispatch --stage 2 --cases 256`. A missing index leaves
bare names and exact Cargo suffixes usable. No paths, package IDs or
guessed versions are needed.

`sdk-crates` lists only unambiguous rlib names by default. Use
`--versions` for exact `name@version` entries that resolve uniquely,
or `--variants` for target-specific `name#hash` entries. Repeat builds
of one version can have different features, so never choose by directory
order. The linker still binds a single bare Rust name. The detached
pack check in `tests/sdk/target_export.py` compares both inventories.
Run `python3 tests/sdk/portable_programs.py PATH_TO_KIT` for manifest
selection and failure handling.

An early pipe close
ends the listing successfully. Other write errors still fail. Crate names do not
guarantee available versions or features. Run
`python3 tests/sdk/portable_host.py PATH_TO_KIT` on the two installed stages.
The suite covers plain, mixed and test hosts, relative modules, reloaded
assets, ambiguous or missing dependencies, output preservation and all
available target headers. Only the exact native binary runs.

## Project selection and commands

### Native workspaces

`compiler/project_manifest.rv` accepts a virtual `[workspace]` with explicit `members` for native RustV commands. Cargo migration retains its separate `siblings` and `mounts` protocol.
`tools/rust-import/workspace.rv` reads the declarations and checks directory
names. `src/project_workspace.rv` in that tool resolves the native paths and
checks existing directories. For Cargo manifests, `stage_manifest` walks
dependency tables, calls the native path resolver and replaces only the
requested source spans. A standalone project gets one workspace boundary
with sorted child exclusions. Metadata stays untouched.
Use `python3 tests/sdk/native_project.py build/rustv1`
to verify workspace staging and preservation of the previous generation. `bootstrap/workspace/group.rs` checks member paths and names before invoking isolated project commands. `--package` selects by name. Keep `workspace::Project` responsible for dependencies and source order. `bootstrap/workspace/tree.rs` reads its edges directly and uses the lockfile path format for relocatable JSON.

Each member owns its lock. `bootstrap/lockfile.rs` stages all selected updates before publishing per-file replacements. Locked suites verify the group first, then resolve and verify each package again in case earlier tests changed an input. Run `python3 tests/compiler/workspaces.py` for three-stage checks, retained source ownership, repeated dependencies, independent fixtures, failed publications, relocation and Git boundaries. See [the command reference](../docs/toolchain.md#work-with-several-packages).

### Standalone checks

`bootstrap/frontend.rs` runs the same project selection, declaration, body and inference passes as a build. Enter it after resolving sources and before allocating a temporary directory or importing native code. Keep `Libraries::frontend_only` independent of raw backend error settings. The standard catalog is complete for applications. An emitted module can still call host functions. `rustv-import` supplies TOML parsing and lock hashes when present. Run `python3 tests/stages/fast_check.py`, `python3 tests/compiler/locks.py` and `python3 tests/sdk/docs_api.py --from-source --fast`. Run the last command with `--check` in place of `--fast` to include the host-specific examples.

### Incremental builds

`bootstrap/workspace.rs` returns the project root to the driver during
source expansion. `bootstrap/incremental.rs` uses that identity, the
output basename and optimization mode for backend directories. Hashes
here only name slots. Always resolve the complete project and check
the current contents. Key modules by relative path to keep unaffected
names stable across source-list edits, including sibling dependencies.
An explicit `--incremental-dir` takes precedence over `RUSTV_INCREMENTAL_DIR`.
Checks require the flag and use a separate directory from executable builds.
`bootstrap/incremental.rs` validates selected cache paths before passing
`-C incremental` to rustc. The backend reads these arguments as Unicode
and panics on an undecodable path. Leave an unused environment value alone.

Run `python3 tests/stages/incremental.py` for the three stages or pass one
portable driver. The Linux case compares objects in successive backend
sessions after same-timestamp source and asset edits and a new first file.
The portable case also checks whole-link validity and replacement.

### Portable program manifests

The [multi-program command](../docs/portable-sdk.md#build-several-programs)
uses a separate TOML file with explicit inputs. Keep ordinary RustV.toml
discovery and the Cargo migration workspace independent. The installed
driver uses `program_manifest` in `compiler/project_manifest.rv` to check
fields, relative paths and portable program names. The seed uses
`tools/rust-import/src/manifest.rv` for I/O and the same RustV schema
via `tools/rust-import/schema.rv`. Both return NUL-delimited records
to `bootstrap/programs.rs`. Only the portable driver dispatches
the native builds. Reuse the existing compile and target paths for all
programs and pass per-program options without changing process variables.

Limit total simultaneous links with one job budget. Protect existing
destinations against source and embedded asset aliases across entries
even though the linker writes into private staging directories.
For `--program NAME` selections, keep validation of every manifest entry,
including paths. Resolve named libraries only for the selected programs
on each requested target. Retain manifest order. For existing destinations,
`protect_omitted` checks unselected source and host paths and uses the
same literal asset lookup as watch mode. This avoids compiling skipped
programs or requiring their packages. A Rust host can reuse backend
intermediates but never a complete output from a source link cache.
Run `python3 tests/sdk/portable_programs.py KIT` on one or several packs. It
checks partial and complete builds with both drivers, missing libraries,
alias handling and failures before publication.

### Discovery

- `compiler/project_graph.rv` walks dependencies in sorted manifest order with an explicit stack. Each canonical target keeps its first route. Count the root in both limits (64 active directories and 256 distinct packages). Diagnose a cycle before either limit. Recheck every spelling of a file dependency, even after its canonical target has been visited. `Graph::visit` in `bootstrap/workspace.rs` retains native path identities and supplies one operation at a time. Keep the Rust seed independent. Run `python3 tools/contracts.py compiler.project_graph` and `python3 tests/compiler/projects.py build/rustv2`.
- `project_package` and `project_members` in `compiler/project_fields.rv` select package defaults and filter discovered files in order. An explicit list can include a test filename. `bootstrap/workspace.rs` keeps native directory spellings and canonical file identities. Run `python3 tests/compiler/projects.py build/rustv2`. Tools that edit a package should use its owned files and leave dependency files alone.
- `workspace::root` asks `project_root` in `compiler/project_fields.rv` to select an ancestor by index. The driver owns the native path components, regular-file probes and Git boundary checks. A nested application can be run directly from its folder. From `src` and `tests` the enclosing manifest takes precedence through the nearest Git boundary. Without a manifest, pair `tests/` and the selected `src/` entry with their parent so relative fixtures work in the terminal and editor. Ordinary standalone projects still work from their own directory. Test with `tests/compiler/projects.py` and `tests/compiler/lsp.py`, including a worktree-style `.git` file.
- Normal stage one and two builds embed the document reader from `core/toml`. `compiler/project_manifest.rv` validates the application and workspace schemas. `compiler/project_fields.rv` reads the NUL-delimited field stream and derives default names. `bootstrap/workspace.rs` owns native paths and the 64 KiB read limit. The Rust seed and scanner-only builds invoke `rustv-import --manifest` with the same document reader and schema. Run `python3 tools/contracts.py compiler.project_manifest compiler.project_fields`, `python3 tests/compiler/projects.py build/rustv1` and `make check-standalone-sdk`. Plain application manifests work in a relocated command kit without the importer.
- `bootstrap/launch.rs` launches builds without a shell. `bootstrap/starters.rs` writes new projects with exclusive file creation and cleans up only files created in the failed attempt.
- The checkout wrapper and the SDK command `rustv` select stage one. Keep `rustv1` working for old scripts. The separate Python prototype uses its original geometry subset.
- Run `python3 tests/compiler/projects.py build/rustv1`, `python3 tests/sdk/launch.py build` and `python3 tests/sdk/native_project.py build/rustv1` for application projects, starter creation and Cargo workspace compatibility.
- `tests/sdk/sdk_only.py` checks both compiler drivers with no explicit sources. Discovery must reject a Cargo import in a selected sibling without replacing the existing executable. A separate test file cannot introduce an application dependency.
- `bootstrap/format.rs` formats raw source spans and compares the expanded token streams before writing. Check idempotence and the boundary between owned sources, tests and dependencies with `python3 tests/compiler/format.py build/rustv1`. `Project::tests` supplements the owned files only for development commands.
- `bootstrap/testing.rs` discovers functions through the shared token scanner. The compiler accepts a generated entry point only through the internal `run_args` call. The harness runs one child per case at the package root. Keep ordinary build caches separate from test executables. Run `python3 tests/compiler/test_runner.py build/rustv1` for examples, process isolation, dependency selection and benchmarks. The installed SDK check also exercises the library starter.
- Only test executables receive assertion locations. `bootstrap/parser.rs` records the original token before resolving an alias. `bootstrap/source_sites.rs` converts token offsets to Unicode columns per file for test assertions and explicit error sites. The installed panic hook in `bootstrap/test_assertions.rs` looks up the current assertion only while its future is polled. Keep the default panic report for other failures and `RUSTV_RAW_ERRORS=1`. Check `tests/compiler/test_runner.py` and `tests/compiler/lesson_checks.py` for cross-file assertions and downloaded exercises.

The core, Gitbox and portable SDKs all generate the compiler's TOML
reader as `manifest.rs`. Keep the core output list in
`tests/compiler/generated_sources.py` aligned with
`tools/build_portable_sdk.py`. Run `python3 tests/compiler/generated_sources.py`
to compare the generated source sets for each profile.

### Native importer bootstrap

The [RustV importer](../tools/rust-import/README.md) uses Cargo for its
native syntax dependencies. The RustV TOML sources are listed in `IMPORT_DOCUMENTS` in `mk/inputs.mk`. Its [seed](../bootstrap/importer/README.md)
lowers the modules listed in `tools/rust-import/build.rv` into a private
`OUT_DIR` before the helper is available. Use the inline `native_builder.rs` emitted from
`tools/native/*.rv` in the host build script. Both `mk/inputs.mk` and
`tools/build_portable_sdk.py` must prepare it before invoking Cargo. Keep
the checked Rust syntax translations for comparison. Only the installed
importer needs `syn` and `proc-macro2`. The generated archive and compression
inputs still come from the independent compiler. Cargo's host build
script needs no target executable when cross-compiling. The script tracks
`RUSTV_CORE_DIR` in addition to individual modules. Switching SDK roots
in a shared Cargo target must rerun translation even if every source
timestamp goes backwards. Test both directions with
`python3 tests/compiler/generated_sources.py`.

Run `make check-import-seed` to compare the four bootstrap files after
building the helper. The `importer_rebuilds_its_sources` test also compares
the seed and installed grammar on all importer modules. When adding a
module, update the explicit list, the count in `src/main.rv` and the
[source map](../tools/rust-import/src/README.md).

For type-first fields, update both `tools/native/headers.rv` and
`tools/rust-import/src/project_headers.rv`. A record can put constraints
between its generics and its body. Enum payloads are type positions.
A discriminant is an expression that can declare a local function, so
keep scanning it without treating its names as type aliases. Exercise
the standalone path with `rustv test tools/native/*.rv tests/programs/interop/native_builder.rv`.
Compare both translators on every in-tree native file with
`rustv run tests/programs/interop/native_projection.rv -- build/rustv-native build/rustv-import`.

### Cargo dependency locks

The explicit `project generate-lockfile` command in `tools/rust-import/src/project.rv` resolves dependencies with the workspace staging guard held. It publishes only the generated root Cargo.lock into the source tree, including for projects without a RustV.toml. Pending files use the reserved `.rustv-Cargo.lock-` prefix in the project root so publication stays on the destination filesystem; Cargo staging excludes them. An initially absent lock is published without replacement using exclusive rename on Linux, macOS and Windows, with hard-link fallback on Unix; an existing lock is rechecked immediately before replacement (external writers are not locked). Temporary builds and reusable staging share manifest path rebasing and workspace boundaries, and all Cargo actions use the source working directory for Cargo configuration. Non-UTF-8 root names use synthetic staging names and relative Cargo paths; a temporary build needs a UTF-8 target directory. Keep the Cargo argument list narrow so callers cannot redirect the resolver to a different manifest. Run `python3 tests/sdk/native_project.py build/rustv1` for successful generation, resolution errors, native siblings and locked rebuilds. Include the lockfile tests in strict lint checks with `cargo clippy --locked --manifest-path tools/rust-import/Cargo.toml --target-dir build/rust-import-target --all-targets -- -D warnings`.

On x86-64 and ARM64 Linux musl, exclusive publication invokes the kernel's
`renameat2` syscall because musl may not export the libc wrapper. Other musl
architectures use the no-replace hard-link fallback. Generate the [importer inputs](#offline-library-zips) first. Run
`RUSTV_CORE_DIR="$PWD/build" cargo test --locked --offline --config build/vendor.toml
--target-dir build/import-tests --manifest-path tools/rust-import/Cargo.toml --target x86_64-unknown-linux-musl
project::lockfile_tests` on an x86-64 host with that Rust target installed.

For standalone packages without `RustV.toml` or a Cargo `[workspace]`, the
generated boundary excludes local path dependencies. This preserves Cargo's
implicit single-package membership, including duplicate package names and
dependency dev-dependency resolution. Explicit Cargo and RustV workspaces
retain their existing membership. `tests/sdk/native_project.py` compares a
native-generated lockfile with standalone generation and locked builds.

### Mixed Cargo diagnostics

Native project import, emission, verification and staging use
[`project_workers.rv`](../tools/rust-import/src/project_workers.rv).
The driver discovers paths and rejects collisions before workers read
and convert files. Each worker owns its syntax trees and each synchronous
translation uses a separate temporary directory. Results are joined in
source order before any files are written. The default limit is four
workers. `RUSTV_PROJECT_JOBS` selects 1–32 independently of Cargo.
The serial and parallel comparisons in `tests/sdk/native_project.py` cover
mixed-module output bytes, error order and preservation of earlier stages.

For reusable projects, [the stage index](../tools/rust-import/src/project_cache.rv)
opens on the first native source. Share a single `OnceLock` across all
workers and sibling projects. Ordinary RustV stages never
read the importer executable or its previous cache. The index
stores a hash of the importer binary followed by sorted hashes of
length-delimited native inputs and their generated bytes. It lives in
`.rustv/generated/.rustv-native-v1`, outside every Cargo package. Publish
it with the same directory swap as the generated files under the workspace
lock. A hit still uses the normal file comparison and timestamp preservation.
Only native lowering is a pure function of one file. Keep running
`emit-sync` for ordinary modules and always run explicit `verify` or
`emit` commands in full. `tests/sdk/native_project.py` covers matching
timestamps after content changes, missing outputs, stale importer hashes,
failed conversions and a truncated cache.

[`project_syntax.rv`](../tools/rust-import/src/project_syntax.rv) checks
an import by lowering the generated module and comparing every byte with
the input. Retain the parsed body on the same worker while restoring
declarations. Reuse its spans only for exactly equal text. Reparse changed
text before visiting it and validate any output distinct from both parsed
inputs. Ordinary lowering has no previous source to trust. The importer
unit tests cover both paths, including changes in byte offsets and syntax
errors after a different declaration. Run `make build/library_archive.rs build/compression.rs build/import_manifest.rs` followed by
`RUSTV_CORE_DIR="$PWD/build" cargo test --offline --locked --config build/vendor.toml
--manifest-path tools/rust-import/Cargo.toml --target-dir build/import-tests`.

Canonicalize the temporary root before conversion and before matching a
generated file to its workspace. This keeps a relative `TMPDIR` valid across
Cargo's working-directory change. On macOS the system may alias `/var` to `/private/var`.
`tests/sdk/native_project.py` covers relative and aliased temporary directories.

`project import SOURCE -o PORT --keep-lowered` retains the checked
`rebuilt` string returned by `project_syntax::import_pair`. After the
whole batch succeeds, `project.rv` writes only those modules under
`PORT/.rustv/lowered`. Do not consult the snapshot on subsequent builds
or use it as a stage index. `tests/sdk/native_project.py` compares the two
representations, checks that editing a snapshot cannot change emission
and verifies that a syntax error leaves no output directory.


The importer sends `emit-sync --for-cargo` only when staging ordinary RustV files for Cargo and rebuilding their source maps. Cargo checks all staged modules together so a type error in one file cannot mask errors in native siblings. Syntax and declaration failures still block staging. Record right operands in `bootstrap/parser.rs` even when skipping the binary operator loop. `tests/compiler/synchronous.py` checks the exact byte spans and verifies that maps leave generated modules unchanged. `project lower`, `verify`, `emit` and direct `emit-sync` keep the RustV inference checks. Run `python3 tests/sdk/native_project.py build/rustv1` for temporary and reusable workspaces, short diagnostics at original UTF-8 columns and raw Cargo output.

### Benchmark measurements

`rustv bench` shares discovery and isolation with `rustv test --bench`. The latter retains its one-batch output. `bootstrap/testing.rs` sends elapsed nanoseconds through a separate file per case so printed output cannot impersonate timings. `bootstrap/benchmark.rs` saves a named JSON report only after all checks pass. The self-hosted stages use `compiler/benchmark_reports.rv` for option parsing, baseline compatibility, measurement, history and report encoding. The seed uses `bootstrap/benchmark_seed.rs`. Compare twice the median using integer arithmetic to avoid rounding threshold results. `python3 tests/stages/benchmark.py` exercises selection, saved settings, an outlier, mismatched hosts and failed runs.

### Test coverage

`rustv test --coverage` instruments statement starts and expression callbacks only in application sources. `bootstrap/parser.rs` registers token positions. `bootstrap/test_coverage.rs` converts these to source lines, groups repeated hits per test, checks the exact threshold and writes LCOV via a staged file. Test processes report atomic flags through `bootstrap/test_hits.rs` even on an unwinding panic. Missing data makes the run incomplete. Run `python3 tests/stages/test_coverage.py` for project scope, filtering, CRLF, failed assertions, methods, concurrent jobs and report protection.

`tests/stages/test_coverage.py` checks the LCOV hits of a callback submitted to 32 jobs. Groups yield [completion order](../docs/api/task.md#choose-input-order-or-completion-order). Check the count and sorted values in the test body so completion order can vary without changing the covered application lines.

### Package imports

`bootstrap/workspace.rs` resolves canonical OS paths and walks dependencies
in sorted order. `compiler/project_graph.rv` uses the first route assigned
to each path to identify matching targets. Manifest keys cannot contain
dots. Preserve short lock aliases unless one key names multiple targets.
Check source ownership before counting unique files. A cycle takes priority
over the depth and package limits. Run `python3 tools/contracts.py compiler.project_graph`
and `python3 tests/compiler/projects.py build/rustv1`. `bootstrap/package_scope.rs`
resolves named modules before record rules and binding. The compiler,
editor and documentation index qualify only collisions. Explicit files
are one package. Files without module headers retain global visibility
for 0.0.9 clients. Keep ownership when passing a project to a child,
test harness or editor snapshot. A new graph invalidates reused bodies.

`python3 tests/sdk/package_namespaces.py` exercises imports, duplicate names,
privacy, shared transitive types and locks after relocation.
`python3 tests/compiler/lsp.py build/rustv1 --catalog` verifies navigation, search
and checked alias edits. `node tests/browser/web_console.cjs build/rustv1` checks
standalone HTML, where validated package imports become ordinary local
imports before attaching the sources. No manifest or host path travels
with the project.

### Local dependency locks

`rustv lock` records resolved dependency paths, manifests, sources and literal asset bytes in `RustV.lock`. `bootstrap/workspace.rs` retains canonical dependency paths during discovery. `compiler/project_lock.rv` selects dependency resources, deduplicates and sorts their relative names, formats v1 rows, normalizes CRLF and selects the first changed path. Use `watch_inputs(words,false)` from `compiler/watch_plan.rv` to scan literals without fixtures, just as library archives, previews and output checks do via `bootstrap/assets.rs`. `bootstrap/lockfile.rs` checks canonical containment but keeps each symlink spelling in the lock and stages updates. Self-hosted drivers stream files through `bootstrap/sdk_digest.rs` and the SDK's RustV SHA-256 implementation. Use the checked stream adapter in the source-tree compiler so it still builds before `rustv-import`. The Rust seed keeps the independent `--hash-files` protocol. `--locked` verifies on project resolution. Explicit source lists and unlocked builds retain their behavior. Run `python3 tests/compiler/locks.py build/rustv1` for relocation, edits and protected outputs.

### Offline library ZIPs

`bootstrap/library.rs` stages one `package/` and one `dep-NNNN/` per
canonical dependency, ordered by dependency route. `compiler/library_plan.rv`
checks versions, recognizes license names, assigns folders, writes the manifest
text and checks the selected files against the checksum inventory.
`library_arguments` keeps native path indices and consumes `--sha256` and
`--as` before `--replace`. Only the export path needs an extension check.
`library_install` and `_library_publish` order the package move, staged lock,
manifest checks and rollback. Re-read the manifest before restoring it or
retiring a new package. A concurrent edit must survive lock publication
failure. Keep the filesystem operations in `bootstrap/library.rs` and test
faults at each step in `test_library_install`.
`library_reusable` walks the verified tree, checking each installed parent
before its children. Keep the entry counts, regular file checks and byte
comparison. `bootstrap/work.rs` shares the same bounded comparison with
portable link reuse. Do not append a separator before checking a vendor
directory for a symlink. Test a return to an older version after editing
the inactive copy in `tests/library/library_archive.py`. Keep the
seed and self-hosted archives byte-identical. `library_labels` sorts by
first dependency route, breaking ties by the position of each canonical
unit. Pass the root as an absent route, distinct from an empty route. Check
`python3 tools/contracts.py compiler.library_plan` and
`python3 tests/library/library_archive.py`. The lock is generated
in the staged layout. The self-hosted driver passes the staged paths directly to the RustV
codec. `bootstrap/library_files.rs` reads and writes bounded files.
`archived_manifest` in `compiler/project_manifest.rv` checks the full schema
and permits only explicit packages and numbered sibling dependencies.
`tools/rust-import/src/archive.rv` supplies the seed reader. `tools/rust-import/dependency.rv` uses the RustV TOML editor
to preserve the receiving project's dependency form and surrounding comments.
The importer embeds `build/import_manifest.rs` without the compiler scanner.
The compiler reuses the same RustV source in `build/manifest.rs`. Verify
import, replacement and a locked build without the helper using
`make check-standalone-sdk`.
`tools/rust-import/pack.rv` converts `--pack-toml` input through the same
RustV document reader. Keep debug float spelling in the native callback so
`2.0` stays a decimal. Run the importer's `pack_toml` tests and check
`tests/sdk/native_pack.py`. `core/compression/library_archive.rv` validates paths,
enforces the remaining byte budget for each read and builds the checksum list.
`library_open` checks all top-level manifests before returning files to extract.
Run `python3 tools/contracts.py stdlib.library_archive` to check both callbacks. It compiles with the SDK ZIP reader, writer
and SHA-256 code in `build/library_archive.rs`. The shared `stdlib/packages/zip_writer/member.rv`
adapter calls RustV DEFLATE and CRC kernels. The same generated digest
state serves the streaming file hash and project cache.
The v1 ZIP comment ends with 64 lowercase hexadecimal characters covering
all preceding bytes, including the format marker. `SHA256SUMS` lists the
payload files in path order. An out-of-band pin covers the entire ZIP.

Before project discovery, validate every manifest and restrict dependency
paths to siblings in the archive. Extraction creates only regular files
in private staging. Compare the selected inputs with the file table and
check sources without running the library. Stage the receiver's manifest
and lock together. Restore its manifest on a lock publication error.
The previous version remains untouched on upgrade. For relocation,
edited inputs, damaged archives and rollback run
`make build/rustv-import` then `python3 tests/library/library_archive.py`. [User guide](../docs/toolchain.md#share-a-library-offline).

### Native project console

`compiler/console_client.rv` selects the console arguments and prepares
the client manifest, source, lock and catalogs in order. The host keeps
the original OS paths, resolves projects, writes the files and runs the
session. The Rust seed in `bootstrap/console.rs` prepares an equivalent
private client with a lock over the library
and its transitive inputs. It stages the same public API snapshot used by
`api diff` and the standard signature list from `bootstrap/lsp/catalog.rs`.
`tools/console.rv` prompts, checks, evaluates and writes tests. It parses
the command with the compiler's RustV scanner, invokes `types --json` on
the temporary client and uses a fresh native child only for `:run`.
Share the ordinary SDK linker and keep Cargo imports disabled.

Store inferred types and typed JSON snapshots for immutable bindings.
Recreate only the referenced values and never replay their original
expressions. Reject known ambiguous nested options and test decoding
before committing a snapshot. An evaluation can change outside files
even on failure. Saved tests deliberately rerun the last expression.
`python3 tests/stages/console.py` covers all compiler stages, the locked library,
a changed validator, file writes, reset and a standalone test. Pass an
installed driver to exercise one portable kit.

### Native application dependencies

`tools/application_image.rv` reads file-backed ELF64 segments, PE32+
ordinary and delayed imports, and thin 64-bit Mach-O load commands.
`tools/application_dependencies.rv` follows selected libraries once per
file, checks architecture and path rules and reports host requirements.
Do not inspect applications with a command that can execute them. The
input plan may contain local paths. Only the resulting report belongs
in the distribution. Unrecognised loader paths and missing libraries
must fail before publication. Run `python3 tests/stages/application_images.py`
for a native image and all three fixture formats on each stage.

`compiler/bundle_paths.rv` checks archive members in the compiler and
the embedded RustV ZIP writer. The playground and the library command
use the same relative-path check. Keep the seed in `bootstrap/bundle.rs`
and the separate archive reader in `core/compression/library_archive.rv`
aligned for Windows devices, including superscript port digits. Run
`python3 tools/contracts.py compiler.bundle_paths stdlib.library_archive`.

`core/compression/zip_layout.rv` writes the ZIP32 fields and fixed timestamp. The SDK shares this code and uses its ZIP64 extensions for larger archives. The
application writer in `tools/application_archive.rv` stores UTF-8 names
and Unix file modes. It hashes one staged file at a time and writes the
same `SHA256SUMS` for the folder and archive. This format is separate
from the pinned library ZIP. The same test verifies independent
ZIP parsing, content, names, permissions and deterministic output.

`bootstrap/bundle.rs` stages regular project assets, notices and native
files in private directories before publishing either format. The helper
reads the plan from a file so build paths never enter argument strings.
`bootstrap/bundle_input.rs` opens explicit files once before checking their
type and size, then copies through the handle. Unix opens reject a final
link and cannot block on a substituted FIFO; Windows opens inspect the final
reparse point. `bootstrap/workspace.rs::Unit` pins its canonical root during
discovery. `bootstrap/bundle_scope.rs` opens each normal resource component
relative to the retained directory handle, rejects Unix links and Windows
reparse points, and requires a regular final file. Bundle project assets and
notices and library archive source files use `Unit::open_resource` rather
than reopening validated pathnames. Its Unix flag table mirrors
`core/fs/unix_open.rv::_scoped_flags` and must change with that ABI table.
The `bundle_scope.rs` unit test replaces nested paths and the bundle and
library Rust tests exercise the caller wiring. `.github/workflows/check.yml`
compiles the seed and runs scoped-open tests on macOS ARM and a junction test
on Windows. Windows in-place
reparse conversion under concurrent writes is not proven race-free on older
hosts by the public NtCreateFile contract; verify that case on a real host
before claiming full containment. `bootstrap/assets.rs` retains a source scope
when reading each selected source and opens adjacent `embed_text`/`embed_bytes`
assets through that directory handle. `bootstrap/workspace.rs` records source
identities during project discovery so project builds read source and assets
from the same Unit root. Explicit source files pin their resolved parent when
the source text is read. An in-package source directory alias keeps its
discovery-time resolved identity; embedded asset path links are rejected.
The deterministic asset test replaces source and
asset ancestors after capture. `bundle_scope.rs::same_file` compares pinned
directory handles on Unix and Windows when sharing asset cache roots; the
Windows implementation uses `GetFileInformationByHandleEx` with the full
128-bit `FileIdInfo` within the native
FFI module so the stage-zero compiler builds with stable Rust 1.100.1. Run
`python3 tests/compiler/assets.py build/rustv0`
and `python3 tests/compiler/assets.py build/rustv1` for both drivers. Asset
paths containing links now fail; see `docs/lantern-assets.md` for migration.
SDK kit notices are still enumerated and reopened by pathname, and
automatically discovered SDK libraries are passed by pathname to
`tools/application_dependencies.rv`; a concurrently mutable SDK tree can
still redirect an ancestor. Caller-selected absolute `--notice`, `--library`
and `--executable` files have final-component handle protection without a
confined root. Rust `.rs` imports still reopen the canonical source pathname
inside `rustv-import`; the retained scope protects any RustV `embed_*` asset
lookup, but not that importer's source read. `bootstrap/testing.rs` and
`bootstrap/preview_tests.rs` also read test and preview inputs by pathname;
their selection and content reads are separate follow-ups.
`bootstrap/lockfile.rs` validates dependency asset containment
before handing names to stage-one/two `file_digest` or stage-zero
`rustv-import --hash-files`; both reopen names, so a changed alias may hash
outside bytes into a lockfile. Those separate reads are outside this bundle
fix; lockfile aliases are intentionally allowed when their targets stay in
scope, so a blanket link rejection would change behavior.
Build the private helper with optimization when supplying the Linux
runtime or when the staged assets and notices already reach 8 MiB.
The extra compiler work saves time on large checksums and can cost
more than it saves for small standalone tools. Keep the application's
own `-O` choice independent. Compare folder and ZIP output with
`python3 tests/stages/application_bundle.py`.
`fs.application_dir()` uses the parent of the native executable, including
when a Linux launcher starts a private loader. Keep the loader and real
entry point in the same directory. For source builds, the bundle target
rejects `sdk_path()`. Imported prebuilt code can still require an SDK.

`compiler/driver_work.rv` selects a fixed-width cache name, then up to
64 private alternatives on collisions. `bootstrap/work.rs` hashes native
paths and attempts exclusive creates with private Unix permissions.
Only the invocation that created a directory cleans it up. Do not
decode its parent as text. Test exhaustion, early I/O failures and
Windows retry limits with `python3 tools/contracts.py compiler.driver_work --stage 2`.
On Windows a child
can finish before all handles close. Hold a directory handle without
delete sharing while clearing its contents so a second build cannot
reuse the path during retries. Unlink directory links without descending.
Report permanent failures to stderr. `python3 tests/stages/application_bundle.py`
runs the cleanup tests and checks for leftovers after each command.

In `bootstrap/compiler.rs`, the distribution flag disables link reuse
and absolute runtime paths for the bundled Linux backend. Keep normal
builds and `RUSTV_RUNTIME_SDK` behavior independent. Use the matched
loader, libraries and CA file from the building kit for distribution.
Exercise both the default driver and an unpacked kit as described in
[verification](verification.md#native-application-bundles).

### Exercise projects

`rustv new --exercise --list` reads the same `compiled/manual.js` as the
language server. `bootstrap/sdk.rs` parses the data as JSON. `compiler/exercises.rv`
checks the version before inspecting any lessons, then validates the
catalog and builds the README. Stop at a named match. Only request files
and sources for that match. `bootstrap/exercises.rs` supplies JSON fields
and uses fixed filenames with the existing starter rollback path. It never
runs the generated program. The tests and prompts come from
`tools/lesson_checks.py` and `docs/tutorials/lessons.json`. After
`make compiler docs`, run `python3 tests/compiler/exercises.py build/rustv1` to
compare every project with its offline ZIP. Test collisions and a missing
or mismatched manual there. See [editor context](editor.md#function-exercises)
for the browser checks.

## Unit test dependencies

Follow the [test pack commands](../docs/native-projects.md#reuse-unit-test-dependencies).
`test` with an explicit `--pack` also uses the installed pack helper.
The selector identifies one binary or the package library. Cargo invokes
the compiler with `--test` and can omit the crate type. The
[test adapter](../tools/native_test.rv) records these units with the
internal type `test` and passes the original arguments to the compiler.
It delegates all other calls, including local build script execution, to
the application adapter. This keeps an application pack's compiler
identity unchanged. Only a test pack records the extra adapter digest
and the selected test target.

With `--test-from-build`, [the pack helper](../tools/native_pack.py)
validates a regular build recipe, then derives one test binding in
the output cache from its binary or library binding. The package
must have no development dependencies in its manifest, including
target tables. The cache identity includes the original unit path,
kind and test adapter digest. Running a test leaves the prepared
pack and ordinary build output intact.

Run `python3 tests/sdk/native_test.py build` on a built SDK. With an
installed target triple as a second argument the fixture inspects both
executables and checks the foreign execution guard. The host test
changes a RustV function after moving the pack and removing the
original dependency. It checks that the selected test sees the edit,
the build step runs no tests and the consumer uses no Cargo registry.

## Native dependency packs

In [the project driver](../tools/rust-import/src/project.rv), route
`prepare` and `build` with an explicit `--pack` through the installed
`native_pack.py` and `native_pack.rv` helpers. Exporting or consuming
workspace libraries also uses `native_libraries.py`. Hold the workspace
lock through the helper's exit. Keep the caller's working directory
for relative options. Arguments after the Cargo separator still pass
to Cargo. A missing helper must stop the command without a Cargo build.

On Python 3.9 and 3.10 the helper passes one UTF-8 manifest or lockfile
on stdin to the kit's [TOML reader](../tools/rust-import/src/pack_toml.rv)
using `rustv-import --pack-toml`. It reuses the importer's TOML parser and
the bootstrap JSON string encoder. Reject TOML values the packed
manifest writer cannot round-trip. Python 3.11+ uses `tomllib`. Neither
path installs Python packages. Sort generated table keys at every level
and retain array order. Switching readers used to change the embedded
bytes of `include_str!("../Cargo.toml")` and force an unnecessary rebuild.
Run `python3 tests/sdk/native_pack_python.py build`
to compare typed values, hashing and record validation, then run
`python3 tests/sdk/native_pack.py build` with each interpreter on PATH.

`tools/native_pack.py` prepares external libraries for a staged workspace.
It uses Cargo's target descriptions to create inert local packages. The
real workspace sources and build scripts stay out of the dependency build.
The [native adapter](../tools/native_pack.rv) records dependency and
search path arguments, local feature selections and direct build script
metadata. Cargo's JSON artifacts identify transitive libraries. Use these
records across Cargo versions with different layouts. Never copy an
entire cache or retain raw compiler commands, environment dumps or
application source in a pack.

Pack builds check the original package list by default. With `--subset`,
`select_subset` accepts only explicitly prepared package names and the
corresponding qualified features. External features remain unified for
the prepared suite. The native adapter rejects different local feature
sets even for transitive dependencies. `selected_units` follows normal
and build dependencies including aliases and inherited workspace entries
before checking platform paths. This conservatively includes conditional
dependencies. A headless selection can omit a graphical SDK when none of
its reachable units use that SDK. Keep output directories separate when
changing system roots. Run `python3 tests/sdk/native_pack_subset.py KIT`
with and without `RUSTV_TEST_BUNDLED=1` to check the feature guards,
system paths and repeat compilation. When a kit offers
`--test-from-build`, the same fixture verifies a filtered host test
from the larger pack without the unselected graphical dependencies.
Only consumers can request a subset. Preparation always records the
full selection.

The optional preparation `--target-dir` owns a separate cache. Reject a
nonempty directory without its marker. Separate source roots, compilers,
targets, platform roots and vendor inputs. Only the external objects
need to persist. The fresh workspace wrapper records the current units
every time. Test a second pack and a smaller package selection. Neither
should rerun the fixture's external build script. The smaller pack must
omit unrelated macros and metadata even when they remain in the cache.
Recreate the inert sources in the same locked directory on each run.
A vendor script can cache its own absolute source path. A random
directory on the second run left Cargo pointing at the first one.

The [compact pack](../docs/native-projects.md#smaller-development-binaries)
records `toolchain.compact` only when enabled. Keep the ordinary pack
identity byte-compatible. Cargo applies the dev wildcard to non-workspace
dependencies in preparation. Packed builds strip symbols and can
optimize explicit workspace exports without changing the edited package
profile. The separate `--strip-symbols` flag changes only the final build.
Run `python3 tests/sdk/native_compact.py build` to exercise both profiles
using one preparation cache, check build-script optimization levels,
reject mismatches and rebuild after a source edit without a registry.

For import libraries shipped by Windows dependencies, intersect the
script's Cargo `linked_paths` with that same package's manifest tree
and the paths passed to a workspace unit. Limit source inputs from
these directories to regular `.a` and `.lib` files. The native pack
fixture also checks an unrelated directory and files in other folders.
Local build scripts see the verified, absolute library directory via
`RUSTV_PACK_LIBS`. The fixture checks this path after relocation.

Format 2 adds scoped Cargo `links` metadata. Prepare with a clean
`DEP_*` environment. Inert build scripts record Cargo's direct inputs
by member. Restrict file reads to the corresponding external crate,
its generated outputs and native search paths under Cargo's output
directory. A wrapper library may forward a provider's archive, library
directory and headers. Reuse its archive in place and reject non-header
files in a declared include tree. JSON path lists refer to packed inputs.
On the consumer, an adapter launches the original local script with
that member's relocated values. Cargo can put the build script hash
on its filename or in a parent directory. Check both the stable and
embedded toolchains. Keep the metadata test's unrelated member,
ambient value and out-of-tree rejection cases.

After local version edits, [prepare with the old pack](../docs/native-projects.md#reuse-a-pack-after-version-changes).
The regular build keeps its exact input checks. `previous_inputs` in
[the adapter](../tools/native_pack.py) substitutes the supplied old
versions in memory. Require one changed direct member version and one
matching local lock entry per name, and check the parsed documents as
well as the original SHA-256 values. An unrelated input change prevents
reuse. Keep workspace archives out of the new external pack. The
[pack fixture](../tests/sdk/native_pack.py) exercises two simultaneous bumps,
a damaged input and a rebuild without a registry or another external
build script invocation.

A pack with `toolchain.target_sdk` may include `target-sdk.version`.
Carry this regular file unchanged during a version refresh, including
from a combined export. Keep legacy exact-target packs without it valid.
Only a later build can check the saved manifest against the active target
libraries. Run `python3 tests/sdk/native_pack.py build` to verify preservation,
rejection of invalid files and operation without a mounted target.
With a kit that supports `--sdk-root`, set `RUSTV_TEST_SDK_ROOT` to
the installed targets directory, set `RUSTV_TEST_BUNDLED=1` and pass a
foreign target after the kit path. This exercises real target manifests.

An external native search path requires an explicitly selected
`PKG_CONFIG_SYSROOT_DIR`. Prefer the target-specific setting. Keep
only paths relative to that root in the binding table. Check containment
and directory existence before every build. Pin the root in the private
output cache to avoid reusing links after a sysroot change. The fixture
moves the root, rejects missing directories and requires a static library
added only to the consumer's relocated SDK.

At build time a separate manifest tree retains local dependencies, assets,
build scripts and features. A private Cargo home and a local-only lockfile
keep external resolution out of this step. The adapter checks each unit
and binds packaged libraries. A full first check pairs the hashes with
file identities in the private output cache. Count a library or a source
copy as unchanged only when all relevant POSIX identities, sizes, modes
and precise change and modification times match. Always recheck the
lockfile, manifest hashes, vendor inputs and directory contents. Rehash
on Windows and when a change time is ambiguous. The cache test exercises
same-size edits with the original mtime and replacement by a symlink.
The [commands and limits](../docs/native-projects.md#reuse-compiled-dependencies)
apply to a single staged root and one backend target at a time.

For parallel checks, [the helper](../tools/native_pack.py) splits the
remaining archives into at most four batches. Hash each file separately
and retain the original inventory order. Check the complete set of names
before trusting a match. Use `python3 tests/sdk/native_pack_verification.py tools`
to cover first use, cached entries, ambiguous signatures, extra files,
corruption and intentional exclusions without a compiler.

Run `python3 tests/sdk/native_pack.py build` with the compiler and importer.
An optional second argument selects a cross target. Set
`RUSTV_TEST_BUNDLED=1` for a kit containing both Rust and Cargo. The fixture
relocates a pack, exercises an external proc macro and a build dependency,
edits an ordinary RustV function and rejects stale inputs. Keep the
pack helpers together in portable and full native SDKs. A kit with the
helpers exercises both project commands as well as the staged workflow.
Set `RUSTV_TEST_HELPER_ONLY=1` when testing the helper files copied
to an older kit without the new project commands.

An explicit `build --export-pack` can add featureless workspace libraries
to a new format 3 archive. [The exporter](../tools/native_libraries.py)
requires a closed set of unconditional local dependencies. Pass it the
pack driver's TOML reader so it sees the same dependency graph when the
host interpreter has no built-in TOML support. Capture only
the rlibs in Cargo's JSON messages from this build. Check all files in
the selected package trees before and after compilation and on use.
Callers identify external build inputs with `--library-key`. The original
format 2 pack and its adapter remain unchanged. On consumption remove the
precompiled edges from the local manifests, bind direct libraries by name
and provide a transitive search directory.

For dependencies and fresh or retained workspace archives, use
`/bin/cp -cR` on macOS or `/bin/cp -R --reflink=auto` on Linux if the
installed command advertises reflink support. These modes allow a
regular copy when the filesystem cannot share blocks. Use Python's
copy functions without a compatible tool. Never hard-link a pack to
producer outputs. The [copy checks](../tests/interop/native_library_copies.py)
cover tool selection, the fallback, duplicate names and independent
writes. The [application fixture](../tests/interop/native_libraries.py) also
edits Cargo outputs and an earlier export after a new pack is created.

Use `--libraries-only` with `--export-pack` to skip application linking.
Keep recipe validation, the closed dependency check and archive
verification identical to an ordinary export. The exporter selects
featureless library packages only in the final Cargo command. The
application feature flags still identify the pack. The
[fixture](../tests/interop/native_libraries.py) fails the application build
script if it runs in this mode, then links the consumer independently.
Check the emitted files without assuming a `debug/deps` directory.
On Intel macOS, Cargo 1.94 used that layout and 1.99 nightly placed
the primary archives directly in `debug` without that directory.
The fixture also passed for a bundled test pack and in cross builds
for Windows GNU x86-64, Linux GNU x86-64 and ARM64, and ARM64 macOS.
Run `python3 tests/interop/native_libraries.py KIT [TRIPLE]` with
`RUSTV_TEST_BUNDLED=1` for a kit with an embedded toolchain.

With `--library-group`, changing a dependent library can preserve the
archives below it. In a format 3 export `workspace_libraries.groups`
maps each additional input key to the retained package names and their
compiler argument lists. Start every group from the original external
units. Otherwise a newly editable local crate could bind an obsolete
copy of itself. Check closure with `edges` before running Cargo. All
groups share the archive inventory. The selected key also participates
in the target directory identity so switching graphs cannot reuse old
Cargo fingerprints. Existing exports with no groups retain their
original identity. The library fixture changes an intermediate package,
checks the result on the host and rejects changes to a retained input.
Set `RUSTV_TEST_SDK_ROOT` to a compatible platform root when cross-testing
that fixture with a kit that supports `--sdk-root`.

For a library-only refresh, `--reuse-library-group` identifies one
existing closed group. `select` chooses its recorded units for the
producer and checks package names and current inputs. Preserve its
consumer cache identity. The Cargo request selects only the remaining
libraries. `retained` checks the original dependency recipe, reconstructs
the bindings and uses the Cargo filenames in `workspace_libraries.archives`.
Older packs can reuse direct, unambiguous bindings. For a transitive
dependency with no direct binding, the entire workspace inventory must
match the primary `lib<crate>.rlib` names from the original manifests,
including custom library names. Never scan for a likely filename. Rebuild every exported set of bindings
from the original external units and verify the copied archives before
publishing. `tests/interop/native_libraries.py` exercises a clean producer, an
independent consumer, an older pack, modified sources and damaged files.

Keeping a separate format 2 pack for library edits duplicates the external
archives on the build machine. Store its exact manifest in
`dependencies.json` with the digest in the format 3 manifest.
When the target helper verifies a previous platform manifest, copy the
verified bytes from `pack_target_manifest` to `target-sdk.version` during
export. The stamp still describes the original dependencies after an
update. The cross-target library fixture checks both generations.
`--rebuild-libraries` uses that recipe and its own output identity.
It verifies the original external inventory, excluding the top-level
`lib/workspace` directory from verification, binding and re-export.
The fixture removes the original pack, tests a changed library, rejects
a damaged recipe and dependency, rebuilds the local graph and exports it
again. See the
[command limits](../docs/native-projects.md#precompile-workspace-libraries)
and `python3 tests/interop/native_libraries.py build`.

With the native unit test adapter installed, the same fixture exports a
test pack and checks the development-only edge to a local library.
In `tools/native_libraries.py` keep those edges separate until adding
bindings to the selected `.test` unit. A filtered test can consume a
matching library key or rebuild local dependencies from the saved
recipe. Exporting stays on the compile-only path so a test runner
cannot be mistaken for Cargo's artifact stream.

Use the absolute SDK paths for every bundled Cargo and rustc invocation.
Windows does not use a child's PATH for Python subprocess selection.
The fixture checks both executable paths during metadata discovery,
toolchain probes, lockfile generation and compilation.

On macOS, the nested host `rust-objcopy` in the 0.0.7 SDK looked for
`libLLVM.dylib` next to the target libraries. It aborted when stripping
debug information, but rustc returned success with a warning. The
`--bundled` environment prepends the host compiler's own `lib` directory
for child processes when the library exists. The bundled test clears
inherited loader paths, requests stripping and checks stderr as well as
the exit status.

`--sdk-root` on a native pack command selects one prebuilt platform
from the driver's installation or a compatible export. Without this
option, `--bundled --target` can [discover an installed cross runtime](portable-linking.md).
Both selections identify the same target cache.
`tools/native_pack.py` captures the caller's compiler flags for the pack
recipe before appending target options. The original recipe stays valid
for ordinary Cargo targets. A prebuilt target used during preparation
binds the pack to its manifest and standard library digests. For an
installed platform, `target_inputs` constructs the exported file names
and manifest in memory. This lets a kit reuse a dependency pack prepared
with the same target in either layout. A native build also accepts a
[verified change to the RustV archives](portable-linking.md#native-pack-compatibility)
when native inputs are identical. Avoid capturing the
runtime's `-L native` directory as a project dependency. The driver
supplies that path again after relocation. Output caches include the
selected platform path to avoid keeping old link inputs. See
[exported targets](portable-linking.md#exported-targets) for the driver
boundary and regression test.

## Browser files

The playground keeps `main.rv` in the editor draft and passes other sources as UTF-8 `.rv` attachments. The frontend accepts an array of filename and source pairs through `compile_project`. Tokens carry a file index for local imports, diagnostics and embeds. Keep the single-file protocol compatible. Project ZIPs add a derived `RustV.toml` with explicit helper names, so nested sources work after extraction.

Keep `isTestSource` in `docs/project.js` in sync with `Project::tests`.
Regular editor runs, target hints and game exports skip separate test files.
The ZIP includes them but omits them from the generated source list.
`docs/files.js` verifies both the current ZIP and the previous all-sources
format byte for byte. A standalone player can receive an explicit source
list from the CLI. Preserve it when saving the project from that player.
Check `tests/browser/targets.cjs`, `tests/browser/source_tabs.cjs` and `tests/browser/challenges_browser.cjs`.

After `make docs`, use `python3 tests/sdk/playground_export.py` for CLI export parity and `node tests/browser/source_tabs.cjs build` with Playwright's Chromium and Firefox to exercise the actual offline player, editor and native compiler. Run `node tests/browser/project_browser.cjs build/lantern-local` for desktop preview with a local engine.

## SDK maintenance

The Unix installer accepts `--lantern` and PowerShell accepts `-Lantern`. Both run the new kit’s own `sdk add lantern` before activating the installation. A local `--from` directory must contain the component too. `rustv update --lantern` forwards the request on upgrades. Keep the version-pinned default installation usable without the extra archive. `tests/sdk/installers.py` checks both paths.

For multi-target builds and the installed packs checked by `doctor`, see [portable linking](portable-linking.md).

`bootstrap/sdk.rs` locates the offline manual for both `docs` and playground export. `doctor` uses a temporary RustV source to verify the compiler, library and linker work together. `compiler/sdk_update.rv` selects a version and constructs the platform installer command. Validate the final redirect against the configured repository and compare three canonical 32-bit components with stable after development. Explicit versions and local kits skip the release lookup. `bootstrap/update.rs` retains native directory arguments, queries through curl and runs only the embedded installer. It also retains the independent seed. Keep the two installers and the updater's version selection consistent. A bare update never downgrades a development SDK.

Run `python3 tests/sdk/sdk_commands.py build/rustv1`. To check actual installation and recovery after a bad checksum in a temporary prefix, pass the distribution directory as the second argument and set `RUSTV_TEST_RELEASE` if its version differs from the checkout.

## Selecting a project starter

`compiler/new_project.rv` selects the action for `new` before creating files.
Keep directory and template operands in their native representation. Only
the exercise name must be UTF-8. The Lantern catalog switch is checked
before extracting the template. Resolve that template before validating
demo and test switches. `starter_index` and `starter_controls` share the three tutorial aliases. Only offer controls after an exact byte match against the embedded source. `starter_catalog` serves editor JSON and CLI listings, both written with `write_info` so an early reader can exit. `starter_files` orders opaque assets, optional recordings and tests before `main.rv`. `bootstrap/starters.rs` owns the embedded bytes, exclusive file creation and rollback. Compare output, file bytes and rejected requests
with `python3 tests/stages/new_project.py`. Run `python3 tools/contracts.py
compiler.new_project compiler.launch_plan --stage 2` for the option rules.

## Watching and playing

`compiler/launch_plan.rv` selects the project, child arguments and artifacts for
`run` and `preview`. Apply `--tasks`, `--replay` and `--record` in that order.
A flag consumes the next word even if it looks like another flag. Forward the
tail after `--` untouched. Keep the original OS strings in `bootstrap/launch.rs`
for path comparisons, diagnostics and execution. `launch_check` tests the
replay before expanded sources and the destination type. `launch_build`
passes the original package selection, including `--locked`. `launch_child`
clears an inherited preview frame when none is selected. `launch_execute`
publishes the temporary artifact only on success. The host stages a copy
next to the destination and uses rename for preview images and an exclusive
hard link for new recordings. Compare the independent seed
with `python3 tests/stages/launch_plan.py` and run
`python3 tools/contracts.py compiler.launch_plan --stage 2`.

`compiler/watch_plan.rv` selects watch arguments, retries checks, finds literal embedded assets and fixtures, and selects files for content hashing. `bootstrap/watch.rs` resolves the graph, holds native paths, runs child commands and sleeps between polls. Compare the seed and later stages with `python3 tests/library/watch.py build/rustv2` and run `python3 tools/contracts.py compiler.watch_plan --stage 2`. Recompute the graph on changes, retaining the last watch list if a manifest is invalid. Use file contents for RustV sources, manifests, locks and small assets. Larger assets use metadata to limit polling cost. Keep `--locked` on the child command so an invalidated project can still observe repairs. `watch test --filter` passes a test name through. `watch --incremental-dir` forwards a flag to `check` and sets `RUSTV_INCREMENTAL_DIR` for builds, tests and runs. Metadata checks use only an explicitly selected cache. Avoid creating directories in a project during editor checks. `tests/sdk/launch.py` verifies the contents of the project before and after both kinds of check. `tests/library/watch.py` swaps a large source atomically with the timestamp preserved, then checks lock recovery. `tests/sdk/installers.py` runs an incremental library check on each portable host.

`bootstrap/play.rs` serves a loopback preview with fixed routes. The preview shell in `web/preview.html` reloads the last successful player on a new build and samples frame presentation intervals. Keep networking out of exported HTML. Preview failures must leave the last good page intact.

With `play --tests`, `bootstrap/preview_tests.rs` reuses CLI discovery and sends only owned case names, separate sources and referenced files on `/tests`. Keep fixture names literal, relative and free of symlinks. The `X-RustV-Tests` header advances independently of the player generation. Publish a new game and suite together. Test-only changes must leave the iframe intact. `web/player.js` creates the second worker inside the player's offline policy. The shell cancels stale runs and applies the playground's duration limit. Exercise the installed driver with `python3 tests/sdk/play_server.py build/rustv1`. The installer tests also run this check.

Run `python3 tests/library/watch.py build/rustv1` and `node tests/browser/play_browser.cjs build/rustv1`. The latter starts and stops its own server and checks desktop Chromium and narrow-screen Firefox. The native window and compiled web options use the corresponding installed engines.
