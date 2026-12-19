# Projects and CLI

See [RustV projects](../docs/toolchain.md#rustv-projects) for user-facing syntax.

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
`python3 tests/synchronous.py` to check pointer stability and shared
snapshot isolation at all three compiler stages.

The driver reuses target selection, backend flags, link staging and alias
checks. It rejects the source cache for arbitrary native inputs.
For `RUSTV_INCREMENTAL_DIR`, `Config::link` in `bootstrap/rust_host.rs`
gives rustc a separate directory by target, absolute source path and test
mode. It limits the incremental build to eight codegen units per target.
A different `RUSTV_MODULE` on every edit invalidates compiler work.
Create the generated file exclusively at a stable absolute path inside
the slot and remove it when rustc returns, including error paths. If the
name is busy or left over, use the private job directory and leave the
other file untouched. Without incremental mode, always use that private
directory. The driver still runs rustc so it sees live host modules,
embedded files and environment values. See `tests/portable_host.py` for
these inputs, busy paths, link failures and target isolation.

`sdk-crates` lists only unambiguous rlib names. An early pipe close
ends the listing successfully. Other write errors still fail. Crate names do not
guarantee available versions or features. Run
`python3 tests/portable_host.py PATH_TO_KIT` on the two installed stages.
The suite covers plain, mixed and test hosts, relative modules, reloaded
assets, ambiguous or missing dependencies, output preservation and all
available target headers. Only the exact native binary runs.

## Project selection and commands

### Native workspaces

`tools/rust-import/src/manifest.rs` accepts a virtual `[workspace]` with explicit `members` for native RustV commands. Cargo migration retains its separate `siblings` and `mounts` protocol. `bootstrap/workspace/group.rs` checks member paths and names before invoking isolated project commands. `--package` selects by name. Keep `workspace::Project` responsible for dependencies and source order. `bootstrap/workspace/tree.rs` reads its edges directly and uses the lockfile path format for relocatable JSON.

Each member owns its lock. `bootstrap/lockfile.rs` stages all selected updates before publishing per-file replacements. Locked suites verify the group first, then resolve and verify each package again in case earlier tests changed an input. Run `python3 tests/workspaces.py` for three-stage checks, retained source ownership, repeated dependencies, independent fixtures, failed publications, relocation and Git boundaries. See [the command reference](../docs/toolchain.md#work-with-several-packages).

### Standalone checks

`bootstrap/frontend.rs` runs the same project selection, declaration, body and inference passes as a build. Enter it after resolving sources and before allocating a temporary directory or importing native code. Keep `Libraries::frontend_only` independent of raw backend error settings. The standard catalog is complete for applications. An emitted module can still call host functions. `rustv-import` supplies TOML parsing and lock hashes when present. Run `python3 tests/fast_check.py`, `python3 tests/locks.py` and `python3 tests/docs_api.py --from-source --fast`. Run the last command with `--check` in place of `--fast` to include the host-specific examples.

### Incremental builds

`bootstrap/workspace.rs` returns the project root to the driver during
source expansion. `bootstrap/incremental.rs` uses that identity, the
output basename and optimization mode for backend directories. Hashes
here only name slots. Always resolve the complete project and check
the current contents. Key modules by relative path to keep unaffected
names stable across source-list edits, including sibling dependencies.
An explicit `--incremental-dir` takes precedence over `RUSTV_INCREMENTAL_DIR`.
Checks require the flag and use a separate directory from executable builds.

Run `python3 tests/incremental.py` for the three stages or pass one
portable driver. The Linux case compares objects in successive backend
sessions after same-timestamp source and asset edits and a new first file.
The portable case also checks whole-link validity and replacement.

### Portable program manifests

The [multi-program command](../docs/portable-sdk.md#build-several-programs)
uses a separate TOML file with explicit inputs. Keep ordinary RustV.toml
discovery and the Cargo migration workspace independent. The installed
manifest reader in `tools/rust-import/src/manifest.rs` checks fields,
relative paths and portable program names. It returns NUL-delimited
records to `bootstrap/programs.rs`. Only the portable driver dispatches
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
Run `python3 tests/portable_programs.py KIT` on one or several packs. It
checks partial and complete builds with both drivers, missing libraries,
alias handling and failures before publication.

### Discovery

- `bootstrap/workspace.rs` resolves directories, defaults and local dependencies. Explicit file lists keep their historical meaning. Tools that edit a package should use its owned files and leave dependency files alone.
- `workspace::root` looks up the enclosing manifest through the nearest Git boundary. Without a manifest, pair `tests/` and the selected `src/` entry with their parent so relative fixtures work in the terminal and editor. Ordinary standalone projects still work from their own directory. Test with `tests/projects.py` and `tests/lsp.py`, including a worktree-style `.git` file.
- Application manifests reuse the TOML parser already built into the SDK's `rustv-import` executable. The driver reads NUL-delimited pairs from `--manifest`. This keeps the seed build independent of Cargo. The importer is needed beside a compiler that opens a manifest. A plain directory with `main.rv` still works without it.
- `bootstrap/launch.rs` launches builds without a shell. `bootstrap/starters.rs` writes new projects with exclusive file creation and cleans up only files created in the failed attempt.
- The checkout wrapper and the SDK command `rustv` select stage one. Keep `rustv1` working for old scripts. The separate Python prototype uses its original geometry subset.
- Run `python3 tests/projects.py build/rustv1`, `python3 tests/launch.py build` and `python3 tests/native_project.py build/rustv1` for application projects, starter creation and Cargo workspace compatibility.
- `tests/sdk_only.py` checks both compiler drivers with no explicit sources. Discovery must reject a Cargo import in a selected sibling without replacing the existing executable. A separate test file cannot introduce an application dependency.
- `bootstrap/format.rs` formats raw source spans and compares the expanded token streams before writing. Check idempotence and the boundary between owned sources, tests and dependencies with `python3 tests/format.py build/rustv1`. `Project::tests` supplements the owned files only for development commands.
- `bootstrap/testing.rs` discovers functions through the shared token scanner. The compiler accepts a generated entry point only through the internal `run_args` call. The harness runs one child per case at the package root. Keep ordinary build caches separate from test executables. Run `python3 tests/test_runner.py build/rustv1` for examples, process isolation, dependency selection and benchmarks. The installed SDK check also exercises the library starter.
- Only test executables receive assertion locations. `bootstrap/parser.rs` records the original token before resolving an alias. `bootstrap/source_sites.rs` converts token offsets to Unicode columns per file for test assertions and explicit error sites. The installed panic hook in `bootstrap/test_assertions.rs` looks up the current assertion only while its future is polled. Keep the default panic report for other failures and `RUSTV_RAW_ERRORS=1`. Check `tests/test_runner.py` and `tests/lesson_checks.py` for cross-file assertions and downloaded exercises.

### Mixed Cargo diagnostics

Native project import, emission, verification and staging use
[`project_workers.rs`](../tools/rust-import/src/project_workers.rs).
The driver discovers paths and rejects collisions before workers read
and convert files. Each worker owns its syntax trees and each synchronous
translation uses a separate temporary directory. Results are joined in
source order before any files are written. The default limit is four
workers. `RUSTV_PROJECT_JOBS` selects 1–32 independently of Cargo.
The serial and parallel comparisons in `tests/native_project.py` cover
mixed-module output bytes, error order and preservation of earlier stages.

[`project_syntax.rs`](../tools/rust-import/src/project_syntax.rs) checks
an import by lowering the generated module and comparing every byte with
the input. Retain the parsed body on the same worker while restoring
declarations. Reuse its spans only for exactly equal text. Reparse changed
text before visiting it and validate any output distinct from both parsed
inputs. Ordinary lowering has no previous source to trust. The importer
unit tests cover both paths, including changes in byte offsets and syntax
errors after a different declaration. Run `cargo test --locked
--manifest-path tools/rust-import/Cargo.toml`.

Before matching a canonical generated file to its workspace, canonicalize
the temporary root too. Otherwise short diagnostics on macOS can point at
the generated Rust files when the system temporary path starts at `/var`.
The POSIX temporary workspace case uses a directory alias explicitly.

The importer sends `emit-sync --for-cargo` only when staging ordinary RustV files for Cargo and rebuilding their source maps. Cargo checks all staged modules together so a type error in one file cannot mask errors in native siblings. Syntax and declaration failures still block staging. Record right operands in `bootstrap/parser.rs` even when skipping the binary operator loop. `tests/synchronous.py` checks the exact byte spans and verifies that maps leave generated modules unchanged. `project lower`, `verify`, `emit` and direct `emit-sync` keep the RustV inference checks. Run `python3 tests/native_project.py build/rustv1` for temporary and reusable workspaces, short diagnostics at original UTF-8 columns and raw Cargo output.

### Benchmark measurements

`rustv bench` shares discovery and isolation with `rustv test --bench`. The latter retains its one-batch output. `bootstrap/testing.rs` sends elapsed nanoseconds through a separate file per case so printed output cannot impersonate timings. `bootstrap/benchmark.rs` saves a named JSON report only after all checks pass. Compare twice the median using integer arithmetic to avoid rounding threshold results. `python3 tests/benchmark.py` exercises selection, saved settings, an outlier, mismatched hosts and failed runs.

### Test coverage

`rustv test --coverage` instruments statement starts and expression callbacks only in application sources. `bootstrap/parser.rs` registers token positions. `bootstrap/test_coverage.rs` converts these to source lines, groups repeated hits per test, checks the exact threshold and writes LCOV via a staged file. Test processes report atomic flags through `bootstrap/test_hits.rs` even on an unwinding panic. Missing data makes the run incomplete. Run `python3 tests/test_coverage.py` for project scope, filtering, CRLF, failed assertions, methods, concurrent jobs and report protection.

`tests/test_coverage.py` checks the LCOV hits of a callback submitted to 32 jobs. Groups yield [completion order](../docs/api/task.md#choose-input-order-or-completion-order). Check the count and sorted values in the test body so completion order can vary without changing the covered application lines.

### Local dependency locks

`rustv lock` records resolved dependency paths, manifests, sources and literal asset bytes in `RustV.lock`. `bootstrap/workspace.rs` retains canonical dependency paths during discovery. `bootstrap/lockfile.rs` makes them relative and sorted, then sends a NUL-delimited request to `rustv-import --hash-files` so the seed remains dependency-free. `--locked` verifies on project resolution. Explicit source lists and unlocked builds retain their behavior. Run `python3 tests/locks.py build/rustv1` for relocation, edits and protected outputs.

### Exercise projects

`rustv new --exercise --list` reads the same `compiled/manual.js` as the
language server. `bootstrap/sdk.rs` parses the data as JSON. Match the
compiler version before creating an exercise. `bootstrap/exercises.rs`
uses fixed filenames and the existing starter rollback path. It never
runs the generated program. The tests and prompts come from
`tools/lesson_checks.py` and `docs/tutorials/lessons.json`. After
`make compiler docs`, run `python3 tests/exercises.py build/rustv1` to
compare every project with its offline ZIP. Test collisions and a missing
or mismatched manual there. See [editor context](editor.md#function-exercises)
for the browser checks.

## Native dependency packs

In [the project driver](../tools/rust-import/src/project.rs), route
`prepare` and `build` with an explicit `--pack` through the installed
`native_pack.py` and `native_pack.rv` helpers. Exporting or consuming
workspace libraries also uses `native_libraries.py`. Hold the workspace
lock through the helper's exit. Keep the caller's working directory
for relative options. Arguments after the Cargo separator still pass
to Cargo. A missing helper must stop the command without a Cargo build.

`tools/native_pack.py` prepares external libraries for a staged workspace.
It uses Cargo's target descriptions to create inert local packages. The
real workspace sources and build scripts stay out of the dependency build.
The [native adapter](../tools/native_pack.rv) records dependency and
search path arguments, local feature selections and direct build script
metadata. Cargo's JSON artifacts identify transitive libraries. Use these
records across Cargo versions with different layouts. Never copy an
entire cache or retain raw compiler commands, environment dumps or
application source in a pack.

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
before trusting a match. Use `python3 tests/native_pack_verification.py tools`
to cover first use, cached entries, ambiguous signatures, extra files,
corruption and intentional exclusions without a compiler.

Run `python3 tests/native_pack.py build` with the compiler and importer.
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
producer outputs. The [copy checks](../tests/native_library_copies.py)
cover tool selection, the fallback, duplicate names and independent
writes. The [application fixture](../tests/native_libraries.py) also
edits Cargo outputs and an earlier export after a new pack is created.

Use `--libraries-only` with `--export-pack` to skip application linking.
Keep recipe validation, the closed dependency check and archive
verification identical to an ordinary export. The exporter selects
featureless library packages only in the final Cargo command. The
application feature flags still identify the pack. The
[fixture](../tests/native_libraries.py) fails the application build
script if it runs in this mode, then links the consumer independently.
Check the emitted files without assuming a `debug/deps` directory.
On Intel macOS, Cargo 1.94 used that layout and 1.99 nightly placed
the primary archives directly in `debug` without that directory.
The fixture also passed for a bundled test pack and in cross builds
for Windows GNU x86-64, Linux GNU x86-64 and ARM64, and ARM64 macOS.
Run `python3 tests/native_libraries.py KIT [TRIPLE]` with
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
publishing. `tests/native_libraries.py` exercises a clean producer, an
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
and `python3 tests/native_libraries.py build`.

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

## Browser files

The playground keeps `main.rv` in the editor draft and passes other sources as UTF-8 `.rv` attachments. The frontend accepts an array of filename and source pairs through `compile_project`. Tokens carry a file index for local imports, diagnostics and embeds. Keep the single-file protocol compatible. Project ZIPs add a derived `RustV.toml` with explicit helper names, so nested sources work after extraction.

Keep `isTestSource` in `docs/project.js` in sync with `Project::tests`.
Regular editor runs, target hints and game exports skip separate test files.
The ZIP includes them but omits them from the generated source list.
`docs/files.js` verifies both the current ZIP and the previous all-sources
format byte for byte. A standalone player can receive an explicit source
list from the CLI. Preserve it when saving the project from that player.
Check `tests/targets.cjs`, `tests/source_tabs.cjs` and `tests/challenges_browser.cjs`.

After `make docs`, use `python3 tests/playground_export.py` for CLI export parity and `node tests/source_tabs.cjs build` with Playwright's Chromium and Firefox to exercise the actual offline player, editor and native compiler. Run `node tests/project_browser.cjs build/lantern-local` for desktop preview with a local engine.

## SDK maintenance

The Unix installer accepts `--lantern` and PowerShell accepts `-Lantern`. Both run the new kit’s own `sdk add lantern` before activating the installation. A local `--from` directory must contain the component too. `rustv update --lantern` forwards the request on upgrades. Keep the version-pinned default installation usable without the extra archive. `tests/installers.py` checks both paths.

For multi-target builds and the installed packs checked by `doctor`, see [portable linking](portable-linking.md).

`bootstrap/sdk.rs` locates the offline manual for both `docs` and playground export. `doctor` uses a temporary RustV source to verify the compiler, library and linker work together. `bootstrap/update.rs` reads the official release tag, compares numeric versions and runs the platform installer embedded at build time. Keep the two installers and the updater's version selection consistent. A bare update never downgrades a development SDK.

Run `python3 tests/sdk_commands.py build/rustv1`. To check actual installation and recovery after a bad checksum in a temporary prefix, pass the distribution directory as the second argument and set `RUSTV_TEST_RELEASE` if its version differs from the checkout.

## Watching and playing

`bootstrap/watch.rs` watches the resolved project graph and literal embedded asset paths. Recompute the graph on changes, retaining the last watch list if a manifest is invalid. Use file contents for RustV sources, manifests, locks and small assets. Larger assets use metadata to limit polling cost. Keep `--locked` on the child command so an invalidated project can still observe repairs. `watch test --filter` passes a test name through. `watch --incremental-dir` forwards a flag to `check` and sets `RUSTV_INCREMENTAL_DIR` for builds, tests and runs. Metadata checks use only an explicitly selected cache. Avoid creating directories in a project during editor checks. `tests/launch.py` verifies the contents of the project before and after both kinds of check. `tests/watch.py` swaps a large source atomically with the timestamp preserved, then checks lock recovery. `tests/installers.py` runs an incremental library check on each portable host.

`bootstrap/play.rs` serves a loopback preview with fixed routes. The preview shell in `web/preview.html` reloads the last successful player on a new build and samples frame presentation intervals. Keep networking out of exported HTML. Preview failures must leave the last good page intact.

With `play --tests`, `bootstrap/preview_tests.rs` reuses CLI discovery and sends only owned case names, separate sources and referenced files on `/tests`. Keep fixture names literal, relative and free of symlinks. The `X-RustV-Tests` header advances independently of the player generation. Publish a new game and suite together. Test-only changes must leave the iframe intact. `web/player.js` creates the second worker inside the player's offline policy. The shell cancels stale runs and applies the playground's duration limit. Exercise the installed driver with `python3 tests/play_server.py build/rustv1`. The installer tests also run this check.

Run `python3 tests/watch.py build/rustv1` and `node tests/play_browser.cjs build/rustv1`. The latter starts and stops its own server and checks desktop Chromium and narrow-screen Firefox. The native window and compiled web options use the corresponding installed engines.
