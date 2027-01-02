# Build and verification

Run commands from the repository root. See [toolchain prerequisites](../docs/toolchain.md) and the [build rule index](../mk/README.md). The current native SDK workflow pins Rust and Cargo 1.100.1 in [portable-sdk.yml](../.github/workflows/portable-sdk.yml).

| Area | Start with |
| --- | --- |
| Compiler and SDK | `make compiler`, then `build/rustv1 --version` |
| Edit latency | `python3 tools/bench_edits.py --rounds 12 old/build/rustv1 build/rustv1` sends edits over stdio and validates the returned diagnostic version and error. Use the same optimization level for both binaries. Add `--definitions` to edit a constant and an array alias. Repeat with `--frontend` on a current build to exclude editor indexing and delay, and check how many functions were reused. For instruction or heap measurements, [replay identical input](../docs/toolchain.md#replay-editor-changes) with `--emit-stream`. |
| Translation benchmarks | `make bench-frontend` checks equal output across all stages and saves `build/bench-frontend.json`. The medians include process startup and warm output-file checks. Compare on the same host and build profile. Clone and pin counts describe the generated source. For a prior release use `python3 tools/bench_frontend.py --reference previous/build/rustv1 --compiler-sources previous/compiler --repetitions 15 build/rustv1`. Compare the recorded input hashes before comparing runs. |
| Embedded translation | `python3 tools/bench_frontend.py --embedded --repetitions 12 --reference previous/build/rustv1 build/rustv1` times six libraries. Compare both `sha256` fields for each case when the library sources are unchanged. Use `python3 tests/stages/module_targets.py` for every import. |
| Compiler startup | `python3 tools/bench_frontend.py --startup --repetitions 50 --reference previous/build/rustv1 build/rustv1` rotates short checks in new processes. Both compilers need `check --fast`. |
| Randomized frontend checks | `python3 tests/compiler/compiler_fuzz.py --native --seed 0 --cases 5500` checks acceptance, messages and UTF-8 spans on all three stages. Repeat with `--declarations` for headers, `--floats` for emitted numeric constants, `--arguments` for explicit type counts and `--records` for JSON and CSV declarations. Each record has an expected diagnostic or must emit identical code on every stage. The native check batches up to 16 records per file. Stage 0 uses native decimal conversions. Later stages use `compiler/floats.rv`. The literal corpus batches up to 64 independent functions per native check. The optional native check sends each distinct accepted program to the last driver's `check --lib` without executing it. This catches mistakes shared by every frontend, such as calling a trait method on a boolean at declaration seed 3451. Replay a failure with the same flags, its `--seed` and `--cases 1`. Add minimal regressions to focused tests. |
| Compiler heap and instruction counts | [Profile translation](../docs/toolchain.md#profile-translation) with `tools/profile_frontend.py`. Keep the four input hashes and optimization levels identical. Use the total number of DHAT blocks across all four workloads for the allocation goal and median instructions on generic headers for the generic goal. [Compare repeated runs](development.md#reproduce-the-measurements) with `tools/compare_frontend.py`. Run `python3 tests/compiler/frontend_profile.py` and `python3 tests/compiler/frontend_benchmark.py` for peak accounting, hash mismatches and editor distributions. |
| Seed and regenerated compiler | `make check-bootstrap` and `make check-language` |
| [RustV contract tests](../docs/contract-tests.md) | `python3 tools/contracts.py --list` for the live inventory, `python3 tools/contracts.py compiler language --stage 2` for direct frontend and core-language cases, `python3 tests/contract_runner.py` for failure and replay behavior. Keep the offline guide in `tools/build_docs.py` and link to individual test sources so the manual can include them. |
| Function values | `python3 tests/stages/library_functions.py` checks native programs, synchronous hosts, explicit callbacks in `no_std` exports and diagnostics. `tests/sdk/language_programs.py --web` includes the same program. |
| Library signatures | `python3 tests/stages/library_catalog.py` checks function values across native modules and translates the synchronous engine references. `tests/stages/catalog_types.py` supplies concrete lengths, stream implementations and the shared `csv struct SampleRow` for generated examples. Use that record for `T:csv` and `T:csv+send` in both named calls and function references. Run `tests/stages/standard_labels.py`, `tests/stages/standard_records.py` and `tests/stages/library_types.py` with Python to exercise reordered calls, fields and type parameters. Add `--engine build/lantern-local/lantern-engine` to compile the engine checks with the pinned library. |
| Synchronous modules | `python3 tests/stages/module_targets.py` checks imports and emitted modules on all stages. Keep `PARTS` and `LEXER` in sync with the files in `compile_imports` in `bootstrap/synchronous.rs`. For example, `tensor_quantized.rv` brings `bytes` into both tensor and autodiff programs. `python3 tests/compiler/synchronous.py` compiles the full callback fixture and uses a short module to test the missing Lantern SDK diagnostic without timing a second translation of the fixture. |
| Library and interop | `make check-standard` and `make check-interop` |
| CLI and Lantern starters | `python3 tests/sdk/launch.py build` checks project creation and argument handling. `python3 tests/stages/capabilities.py` closes the only pipe reader before starting each driver. Keep the listing commands on `write_info` in `bootstrap/compiler.rs` so a closed reader is harmless and other output errors reach the caller. Run `make docs` before `node tests/browser/targets.cjs` to verify URL support against the current manual. |
| SDK diagnostics | `python3 tests/sdk/sdk_commands.py build/rustv1` |
| Offline Linux kit | `make sdk-linux-playground` runs the staged Sky Parade tests and exports the game with an empty PATH. |
| API guides from source | After `make compiler` and installing the Python documentation dependencies, run `python3 tests/sdk/docs_api.py --from-source --check`. This reads the working tree even with a missing or older `build/site`. Add `-j 1` to run one compiler at a time. |
| Manual and browser | `make docs-toolchain` for setup, then `make docs`, `make check-docs` and `make check-docs-api` |
| Native engine and compiled web | `make check-lantern` and `make check-lantern-web` after `git submodule update --init stdlib/lantern stdlib/rustv-sdl`. Linux uses CMake, Ninja and the full direct SDL profile. Check the unmodified engine lock with `python3 tests/sdk/lantern_lock.py stdlib/lantern` and the source snapshot with `python3 tests/sdk/sdl_sources.py`. |
| Optional native and web component | After building the single-host release kit with `--release-packages --data-libs --embed-tools --embed-cargo`, run `python3 tools/build_lantern_component.py build/kit HOST` before packaging the kit. Run `python3 tests/sdk/lantern_component.py build/kit build/dist` on a disposable copy. The six-host workflow also tests it after installation. |
| Full Linux acceptance | `make check-sdk-linux-full` |

The [Gitbox MCP tests](../tests/gitbox/mcp/README.md) that bind Unix
sockets use a relative cache inside a private working directory. Keep
the workspace absolute because it determines the daemon key. To check
a deeply nested temporary directory after `make gitbox`, use
`mkdir -p build/contracts/long-socket-directory` and
`TMPDIR="$PWD/build/contracts/long-socket-directory" python3 tests/gitbox/mcp/gitbox_mcp_cli.py build/gitbox`.
Run `make check-gitbox-mcp` for all four socket clients and the other
MCP checks.

To compare [API examples](../docs/README.md#maintain-the-guides) across the three stages, build `make compiler build/rustv2` and run `python3 tests/sdk/docs_api.py --from-source --stages`. With the `0cef5dd` compiler, 562 programs, 21 host callbacks and 16 sets of C headers and slice bindings matched byte for byte. Standalone emission excludes SDK and Cargo imports, so all three stages ran full type checks on the other 17 programs.

To verify linking too, build `make compiler-lantern` with a matching engine checkout, then run `python3 tests/sdk/docs_api.py --from-source -j 2`. The same 616 examples yielded 579 compiled programs, 16 native libraries with slice bindings and 21 type-checked host callbacks. The checks leave programs unexecuted because examples can modify files.

Linux archives ship package sources with their unit tests. Keep the package file patterns in `tools/package_backend.py` and `LINUX_SDK_INPUTS` aligned when adding modules. `tools/check_staged_sdk.py` checks the extracted archive for nested metrics tests.

Run `python3 tools/check_staged_sdk.py build/rustv-linux-lantern-web-sdk.tar.gz --all-lessons` to exercise every bundled program. The checker copies the assets declared in `docs/tutorials/lessons.json` into an isolated working directory per program. The native `test.fixture` reads relative to that directory. Keep `test-a-sign` in the default smoke test and run `python3 tests/sdk/sdk_package_list.py` for file isolation and path checks.

Run `make compiler-lantern-web docs` before `python3 tests/sdk/web_target.py build/lantern-local --browser --compare-playground` to check exports, native preview frames, audio samples and offline players. The local SDK links `site` to `../site` so the browser export uses the checkout manual even when it was built later. `tests/sdk/lantern_build.py` checks the link. Distributable SDKs package the actual files. A new visual project has both `main.rv` and `RustV.toml`. Compare their bytes before and after export. During replay the compiled player sets an exit status only on its last frame. Check `game.number` on earlier frames.

For a long manual comparison during SDK development, set `RUSTV_DOCS_SDK` to a complete, matched native SDK directory and `RUSTV_LANTERN_SDK` to its engine-enabled counterpart. `python3 tests/sdk/docs.py` uses those drivers while comparing each example. Replacing libraries in the active build directory during a comparison can mix versions.

Use `rustv` for RustV code fences and `rust` for host code. Only RustV snippets get links to lessons and API entries. The [ordered map example](../docs/embedded.md#share-an-ordered-map-with-rust) contains both languages. After `make docs`, run `python3 tests/sdk/docs_read.py` and, with Playwright installed, `node tests/browser/docs_read_browser.cjs` to check the interactive and script-free editions in Chromium and Firefox.

When checking search in `tests/browser/docs_read_browser.cjs`, match a module prefix against the result title. A type description can omit the symbol. Check the destinations for both `seq.Partition` and `seq.partition` to catch a type and a function swapping links. The `tar` case checks that a whole word in the archive guide or call description outranks a partial match in `vision.Target`. Keep full names and qualified prefixes ahead of description matches.

Run `node tests/browser/web_console.cjs build/lantern-local/rustv1 --compiled --browser` to compare native, playground and compiled web output. The web console counts empty arguments toward its 256-argument limit. Its 32 KiB budget includes UTF-8 argument bytes, separators between arguments and standard input. Test the exact limit and the first rejected byte. Keep CRLF, a final lone carriage return and embedded NUL coverage in standard input.

For explicit file input to raw compiled consoles, check the separate 8 MiB
limit, argument budget and fresh input after failure with the same Node
suite and `python3 tools/contracts.py stdlib.state_files --stage 2 --replay 0`.
The contract also rejects duplicate, unrecognized and missing fields.

Run `python3 tests/stages/language_guide.py` for [language guide](../docs/language.md) programs with a `main` function. The test checks each program on every stage. It compares translations for explicit source lists and checks the last stage against any `text` output. Pass the previous module block with the private field and delivery examples. A qualified dependency requires a project, so the runner uses both preceding library blocks and the manifest, then compares native output on all three stages. Keep the example arguments and assets in the test inputs. This check is part of `make check-language`.

When adding a [runnable example to a chapter](../docs/README.md#maintain-the-guides), include its `guide-` ID and exact output in `guide_outputs` in `tests/sdk/docs.py`. A successful site build and link check alone leave this comparison untested.

In `tests/sdk/docs_api.py`, select the SDK from the example's resolved `uses`. The `calls` list only identifies the entries the topic documents. The `lantern.shade` example exercises this distinction by rendering its result with `lantern.frame`. Without a Lantern SDK, the core driver can still type-check the program.

`make check` covers bootstrap, language, standard library, examples, ports and interop. Some full Linux integration tests need the packaged engines. Set `RUSTV_SDK` to an extracted full SDK or provide the Docker build prerequisites described in the README.

For portable releases, build the manual once after changing `VERSION`. Use that archive for Pages and the kits tested on all six native runners. Keep source paths sorted in `tools/docs_api.py` so filesystem order cannot change the record index in `compiled/manual.js`. When comparing independent builds, different zlib versions can produce different PNG bytes for identical pixels. Compare decoded RGBA with `tests/sdk/lantern_pixels.py`.

The interpreter loads `core/option/option.rv` and `core/result/result.rv` through `tools/build_docs.py`. After changing the browser operation set, rebuild the manual, run `python3 tools/target_matrix.py --write --playground build/site/compiled/playground.json`, review `bootstrap/capabilities.api` and rebuild the drivers and manual. Run `node tests/browser/docs_api.cjs` for the runnable API examples, `node tests/browser/generic_bounds.cjs` for empty and typed values and `python3 tests/stages/validation.py` for ordering and resource release.

The packager checks `compiled/playground.json` against the kit so a stale development manual cannot break offline exports. Run `python3 tests/sdk/sdk_package_list.py` for the packaging checks. `tests/sdk/installers.py` exercises the scripts against a local distribution. Test installed commands from a fresh directory and include paths containing spaces. Check live download links separately after publication.

Windows can report execute bits for `.exe` files even though `chmod` only
controls the read-only attribute. In `tests/sdk/release_archives.py` compare
the SDK tar mode to the source mode on Windows. ZIP execute bits depend
on the name and the Lantern archive always uses regular data files.

## Bootstrap fixtures

Run `make check-bootstrap-fixtures` without Cargo. The native RustV
sources under `tests/programs/{runtime,media,formats}/` lower to
`build/tests/` at the same directory depth. Keep the generated tree
separate from the editable fixtures so that relative includes can reach
the seed and generated tables from a clean checkout. Run the catalog
fixture both with and without `rv_scanner`. `check-bootstrap` depends
on this target. See the prerequisites in `mk/check/bootstrap.mk` when
adding a new comparison.

`make check-stamp`, `python3 tests/library/png.py`, `python3 tests/library/glb.py`
and `node tests/browser/voice_parity.cjs` use the same rule. The voice test
compares samples across native and WebAssembly targets. Run
`python3 tests/stages/audio.py` and `python3 tests/stages/integer_math.py`
for host output and arithmetic. `make check-serde-sdk` lowers the native
snapshot and replay sources with the kit being checked. Copy both generated
replay files into its temporary directory. The format module includes
`replay_keys.rs` by name. The optional `--data-libs` check uses the portable
driver to lower `portable_consumer.rv` for the host API.

The same builder prepares filesystem and concurrency probes. Run
`make check-native-paths check-watch-events check-task-host` with a
hosted SDK. The executor test uses the Cargo test entry point in
`bootstrap/native_test.rs` through `bootstrap/native_host_test.rs` so Cargo
sees distinct roots for both test targets. It includes the generated program from
`build/rustv_modules_test_task_pool_host.rs` and shares
`poll_pair.rv` with the TLS client. Run `python3 tests/library/tls_client.py`,
`python3 tests/stages/io_scopes.py` and `python3 tests/stages/queue_storage.py`
independently. Each script lowers its RustV probes into temporary files.

## Runtime and value bindings

Use `python3 tools/contracts.py stdlib.runtime_dispatch stdlib.serial_dispatch --stage 2 --sdk-coverage`
for the installed runtime. Keep `tests/contracts/runtime_fixture.rv` linked to
the SDK's own callbacks and executor. `tools/contract_adapters.py` lists the
runtime sources for test attribution. `tools/contracts.py` points the trace
writer at the fresh test directory before the first application call.

Use `python3 tests/contract_runner.py` to replay both application channels
and the diagnostic at the largest input. `tests/contracts/runtime_fixture.rv`
opens one trace writer per run. A single replay must both start and finish it.
The file worker fixture uses a 16-byte test page so short inputs cross the
handoff boundary. Retain the last byte on the reader when checking a closed
queue. The Git transport, Windows record and socket fixtures supply their own
devices and never require a live remote or an account.

`make check-value-seeds` compares the projections used before the importer
is built. After `make compiler build/rustv2`, run `python3 tests/stages/decimal_text.py`,
`python3 tests/stages/literals.py` and `python3 tests/stages/text_storage.py`.
`make check-bootstrap` also lowers `tests/programs/text/byte_oracles.rv`
and checks matching against slice iterators. `python3 tests/compiler/generated_sources.py`
checks the portable adapter list and rejects each stale projection.

## 0.0.7 development checks

On 2026-12-16 the three stages built from [`0cef5dd`](https://github.com/ktheindifferent/RustV/commit/0cef5dd) agreed on acceptance, diagnostics and UTF-8 locations for 200,000 generated cases. Of those, 21,391 passed the frontend and 178,609 were rejected. After removing duplicate accepted inputs, the native checker verified 107 declarations and 319 programs without executing them.

```sh
python3 tests/compiler/compiler_fuzz.py --native --seed 0 --cases 100000 --jobs 2 --declarations
python3 tests/compiler/compiler_fuzz.py --native --seed 0 --cases 100000 --jobs 2
python3 tests/compiler/compiler_fuzz.py --native --seed 0 --cases 100000 --jobs 2 --floats
python3 tests/compiler/compiler_fuzz.py --native --seed 0 --cases 100000 --jobs 2 --records
python3 tests/compiler/edit_sessions.py --seed 0 --cases 1600 --mutations 5000
python3 tests/compiler/edit_sessions.py --seed 4000 --cases 48 --mutations 5000
```

Across these two editor runs each stage matched fresh text and JSON diagnostics on 1,648 three-file project edits and 10,000 generated edits. The editor kept its state through failures and repairs. See [incremental checks](architecture.md#incremental-source-checks) for the invalidation rules and [measurements](development.md#measurements-against-006) for diagnostic latency.

All three stages agreed on 51 complete language guide programs. All 39 documented outputs matched. The local manual passed checks for 375 HTML pages and 26,507 links, plus offline reading, print and keyboard navigation in Chromium and Firefox. The [hosted SDK checks](#language-and-offline-upgrade-checks) ran separately.

All nine Linux targets in `make check` passed in groups at [`2fa9d8b`](https://github.com/ktheindifferent/RustV/commit/2fa9d8b). The 191 Python test invocations matched the list from `make -n check`. All three compiler checksums stayed unchanged. For the Gitbox tests, `make -o build/rustv-linux-full-sdk.tar.gz check-gitbox check-gitbox-mcp` reused only the document engines from an existing Linux archive.

Keep `tests/programs/types/type_arguments.rv` usable by `node tests/browser/type_arguments.cjs`. The interpreter supports explicit generic calls such as `combine::<int, int>(4, 6)`. Exercise stored specializations such as `let pair = combine::<int, int>;` in `tests/programs/language/function_values.rv` with `python3 tests/stages/function_values.py` and `python3 tests/sdk/language_programs.py --playground`.

## Check changes against a tagged release

Run `make build/rustv2` and `python3 tools/check_compatibility.py --reference /path/to/0.0.4/rustv1 --lint` from a checkout with the `v0.0.4` tag. Use `--revision` to compare a different local revision with its matching compiler. The [source comparison](../docs/toolchain.md#check-source-compatibility) records the resolved commit, accepted inputs, skips, lint rejections and differences in `build/source-compatibility.json`. `python3 tests/stages/source_compatibility.py` checks that mismatched versions, emission failures, changed output and changed diagnostics are caught. Check `translated_changes` and `lint_changes` separately from differences between the three current stages. Add `--strict-reference` to reject changes even when all current stages agree. The first 0.1.0 development comparison against 0.0.9 accepted 552 inputs, skipped 101 and reproduced 74 standalone lint rejections, with no changes to generated Rust or lint results.

Against `v0.0.4`, all stages at `edb1c6f` emitted the 413 standalone modules accepted by the reference. They agreed on code and diagnostics. The reference rejected 99 other files. A separate standalone lint pass needs complete declarations. Of 59 lint rejections, 57 passed with their siblings.

- Recheck `core/lantern/*.rv`, `native/lantern/*.rv` and `examples/modules/*.rv` as three groups using `rustv lint --json`. Use the reference Makefile's CLI and GUI source lists under `ports/` for the other two groups.
- The two remaining modules use `Checkout` and `SharedText` supplied by the Rust host. Compare all stages' output with `build/gitbox_checkouts.rs` and `build/gitbox_research.rs`. Exercise the host with `python3 tests/gitbox/gitbox_prune.py build/gitbox` and `python3 tests/gitbox/gitbox_export_api.py build/gitbox-research-export` after building both applications.

## Language and offline upgrade checks

Run the `Verify native RustV SDKs` workflow on `main` with `targets=all`
and `language_only=true` for development. This skips the shared manual,
the interpreted player and artifact uploads. The default release path
still requires the complete version-matched manual. Both paths use
the same native kit builder, archive writer, checksum handling and
installed compiler checks. `tests/sdk/installers.py` runs source diagnostics,
inference, transfers, indexed reads, file streams and nested watches, JSON
streams, interpolation, stream traits, parallel iterators, integer math, library functions,
supertraits, runtime selection, storage, desktop and scene tests from a temporary
working directory with the installed command. Keep those checks
usable with a single compiler argument on Windows, Linux and macOS.

If a hosted Apple Silicon job ends before obtaining a runner, check the job annotations. For a separate development run on macOS 26, use `targets=aarch64-apple-darwin`, `language_only=true` and `macos_26=true`. The default and release runs keep macOS 15. Check the selected target's installation and test output because jobs for unselected targets skip their build steps.

The 0.0.8 release suite includes 72 native and compiled WebAssembly programs in `tests/sdk/language_programs.py`. The [sensor program](../examples/sensor_peaks.rv) also runs as a synchronous module in `python3 tests/stages/arrays.py`, which checks the guide output and the diagnostic for a short batch. `make check-examples` and `make check-standard` cover the README samples and byte viewer boundaries.

The Windows installer retries the final directory rename for Win32
errors 5, 32 and 33. The [x64 installation failure](https://github.com/ktheindifferent/RustV/actions/runs/52711231664/job/163133704435)
happened after executing the staged tools. Repeating only the rename
keeps the checks and optional component installation single-shot. Run
`python3 tests/sdk/installer_download.py` with PowerShell available to
check transient failures, the 3.1 second retry budget, permanent failures
and a competing destination. The offline upgrade test exercises real kits.

For the [server example](../examples/server.rv), use `python3 tests/library/local_http.py build/rustv0 build/rustv1 build/rustv2` and repeat with the installed portable driver. `tests/sdk/portable_release.py` checks GET, HEAD, a missing route and shutdown on both drivers in every kit. It also links every top-level `examples/*.rv` with `--sdk-only`. The fast checker knows signatures for `std http` even in a portable kit without that module. `tests/library/http_server.py` covers the separate full SDK API.

The [six-host run at `0cef5dd`](https://github.com/ktheindifferent/RustV/actions/runs/49796226891) passed on 2026-12-16 on x86-64 and ARM64 Linux, Windows and macOS. It used `targets=all`, `language_only=true` and `macos_26=true` for [Apple Silicon](https://github.com/ktheindifferent/RustV/actions/runs/49796226891/job/153416291322). Each installed SDK passed the offline upgrade from 0.0.4, checksum rejection, reinstall and editor checks. All 71 language and library fixtures matched their expected output on both native and compiled WebAssembly targets. Each host also passed the [Lantern component](../tests/sdk/lantern_component.py) replay and 2,048-pixel comparison.

On Windows, `tests/sdk/installers.py` clears the inherited `PSModulePath`
for the 0.0.4 update process. Its embedded script needs the Windows
PowerShell `Get-FileHash` cmdlet. The current updater clears the variable
for its own child and the installer streams the ZIP through .NET SHA-256.
Test a corrupt archive with an unusable module path and a fresh prefix.

For one host, build a fresh native kit with `--embed-tools --embed-cargo
--release-packages --data-libs`. After building its optional Lantern
component, run the following command with the appropriate target.

```sh
python3 tests/sdk/language_sdk.py build/kit x86_64-unknown-linux-gnu \
  --components build/dist --from-stable /path/to/0.0.4
```

Repeat `--from-stable` with the 0.0.9 directory, or use `--fetch-stable` to download both pinned host archives. Omit `--components` for a core kit. `tests/sdk/language_sdk.py` builds a disposable reference and `tests/sdk/installers.py` installs each baseline separately. A corrupt update must leave the running version selected. Compare the inventory program across both upgrades and the multi-file scoreboard, its documented signatures and sensor results across 0.0.9. Run `python3 tests/sdk/release_consistency.py --published` to verify all six pins per version against the published checksums. Omit `--published` for the offline metadata check.

`tests/sdk/language_programs.py DRIVER` exercises the native fixtures.
Use `--web DRIVER` with an installed Lantern component to compare the
same exact outputs using the compiled WebAssembly target. Run
`python3 tests/sdk/target_parity.py` with all three drivers to include synchronous
hosts. [The streaming fixture](../tests/programs/runtime/target_pipeline.rv) uses an associated
type as a hash key and checks inferred closures, array lengths, ordered
iteration and deferred snapshots across both success and failure.
Pass a single driver to check a native installation without external
Rust tools. `tests/sdk/installers.py` does this during the offline upgrade check.
The Python model covers 384 combined integer, collection and binary
transitions. A separate failing program checks nested cleanup and the
returned error. Native and WebAssembly runs also check stderr and exit
status. Keep the oracle independent of generated output. The component
test also compares 2,048 pixels and checks an existing recording.

## Bootstrap freshness

`compile_staged` in `mk/compiler.mk` writes executables and generated compiler stages to unique staging directories and stamps them with the time the build started. This lets a later `make` see inputs changed while a job was running. Run `python3 tests/compiler/staged_build.py` to simulate a late edit, an unchanged repeat and a failed link. Run `make bootstrap-report` after changing compiler inputs.

After successful native and direct SDK builds, `tools/build_std.py`
publishes `sdk-deps.list`. `tools/sdk_packages.py` compares it with the
previous manifest for that kit. Remove only retired Cargo libraries with
a hash in their name. Leave linked directories, custom files, notices
and unlisted libraries alone. A loaded Windows macro can remain locked.
Run `python3 tests/sdk/sdk_package_list.py` to exercise incremental cleanup.

`emit_source` stages generated library files and skips replacement when their bytes match. A `.checked` file records the last successful comparison, so an unchanged compiler output can retain its older timestamp. The grouped SDK rule dates all installed artifacts from the start of the successful build because Cargo can supply an earlier timestamp for a cached library. Keep `RUNTIME_SOURCES` in sync with the files included from `bootstrap/native_runtime.rs`. List generated SDK inputs outside `CORE_MODULES` in `SDK_SUPPORT`. The isolated Make fixture clears that variable to exercise the graph module without unrelated sources. Run `python3 tests/compiler/generated_sources.py` to compare the include list, force a failure and check the next build after a concurrent edit. For a full check, rebuild after a frontend-only change and compare modification times of `build/vendor.toml`, `build/sdk-deps.list` and the SDK libraries.

The WebAssembly frontend includes generated encoding, URL and UUID
modules through `playground/wasm/wasm.rv`, `stdlib/modules/url/adapter.rv` and
`stdlib/modules/identifiers/uuid.rv`. Keep both URL outputs and the other generated modules in `WEB_SDK_SOURCES`.
Run `make docs` in a fresh checkout after setting up the documentation
toolchain. An earlier native build can hide a missing prerequisite.

## Check Unicode identifier properties

`make check-serde-sdk` includes `python3 tests/library/identifier_properties.py`.
It compares both properties on every scalar with the pinned bootstrap
importer version. Keep `tools/unicode_tables.py`, the package's Unicode
version constant and the reference version in sync when upgrading.
Run `python3 tools/contracts.py stdlib.identifier_ranges stdlib.identifier --stage 2`
for packing, invalid scalar and native adapter cases.

## Check native record derives

Run `python3 tools/contracts.py stdlib.record_derive stdlib.record_macros --stage 2 --sdk-coverage`
to check declaration parsing and expansion. The host fixture loads the
new proc macro into the compiler and runs its generated visitors against
Serde's value deserializers. Check positive and negative attributes
separately. Run `make check-serde-sdk` to compare JSON output against
the separately pinned upstream derive and JSON implementation.

## Check TLS certificates

Run `python3 tests/library/net.py` for the complete network guide. The
pinning example checks that an empty certificate is rejected and that
the socket cannot be reused to write plaintext.

Run `python3 tools/contracts.py stdlib.session_flow --stage 2` for
full, resumed and mutual authentication, missing or rejected proofs,
dummy and real key switches, alerts, fragmentation and update limits.

Run `python3 tools/contracts.py stdlib.session_wire --stage 2` for
message lengths, repeated extensions, OCSP, certificate lists, requests
and signed key exchanges. Check both protocol versions with truncated
vectors and verify the original parameter bytes before key agreement.
The same suite checks hello parsing, retry and downgrade handling, ALPN
and supported groups. For independent examples, compare the full
[reference messages](https://www.rfc-editor.org/rfc/rfc8448.html). Use
the complete ClientHello payload after the binder is appended.
In the resumed session the prefix for the binder is 477 of 512 bytes.
Check the new ticket's 30-second lifetime and verify that the retry
example keeps the original fields while switching to group 23.
`test_session_choices` reconstructs the offer and replies from the
transmitted messages. Check the negotiated protocol and accepted key
share against the parsed values in both versions.

Run `python3 tools/contracts.py stdlib.cert_policy stdlib.certificate_checks --stage 2 --sdk-coverage`.
The first suite measures RustV policy functions. The second compiles the
borrowed interface with unsafe code forbidden and uses real AWS-LC signatures.
Check role separation, version and curve restrictions and reject mismatched
keys. `tests/contracts/certificate_device.rv` changes the leaf public key
only to exercise signing with temporary test material. Keep it separate
from the unmodified chain used for trust checks.
The public DER files under `tests/contracts/stdlib/certs/` contain no keys
for signing. At Unix time 1767225600, check the server at `example.test`
using `root.der`, `issuer.der` and `peer.der`. `clear.der` allows the leaf.
`revoked.der` revokes it. Both lists expire at 1893456000.

For compatibility, use the [0.103.17 test sources](https://github.com/rustls/webpki/tree/7d4f8d83cc13d3f4169ef774aebb6319a376e000/tests)
as external tests of the local `webpki` library. Run the AWS-LC profiles,
including BetterTLS name constraints and path building. The custom EKU
test for the mdoc example expects the upstream display `1.0.68701.5.1.2`.
RustV decodes base-128 OID components as `1.0.18013.5.1.2`. Confirm with
`openssl x509 -inform der -in tests/misc/mdoc_eku.ee.der -noout -ext extendedKeyUsage`
in the reference checkout. Only the display differs. Matching uses DER.

## Check asynchronous buffers

Run `python3 tools/contracts.py stdlib.pin_fields stdlib.pin_projections --stage 2 --sdk-coverage`
for the declaration parser and projections. The device runs the actual
compiler plugin, tests destructor unwind and rejects packed fields,
unsafe moves, unpin overrides, ordinary drop and pinned drop replacement.

Run `python3 tools/contracts.py stdlib.tls_material stdlib.tls_provider
--stage 2 --sdk-coverage` for the TLS buffer checks and provider operations.
The fixture builds the local interface from the frozen sources with the
SDK's AWS-LC and zeroize libraries. Run `python3 tests/library/tls_provider.py`
for TLS 1.2 and 1.3, full and resumed sessions, and the HPKE suites. Keep
`python3 tests/library/tls_client.py` for independent OpenSSL peers.
Both integration checks need the OpenSSL CLI to create local identities.
Run `python3 tools/contracts.py stdlib.session_wire stdlib.session_flow
stdlib.tls_sessions stdlib.platform_verifier stdlib.net_tls --stage 2`.
The session fixture freezes the live client and server adapters, links
the SDK provider and verifier, then fragments each handshake in memory.
Cover both versions, retry, key updates, resumption and invalid chains.
The platform fixture supplies a separate OS trust callback for each run.
The network test uses a temporary CA for TLS and SQL Server PRELOGIN.

The default provider check includes 2,313 records with SHA-256 results
calculated independently using Python cryptography. To compare against
Rustls, run `python3 tests/library/tls_provider.py --reference-sdk PATH`
with an earlier SDK build containing `sources/crates/rustls-0.23.49.crate`.
Only this optional test uses the pinned upstream archive. It compares
257 HPKE messages in each direction per suite, all eight exchange groups,
hybrid components and 257 records per direction for the six suites
accepting 32-byte keys through Rustls. All nine suites have
independent fixed vectors in `tests/contracts/tls_provider_device.rv`.
The same fixture verifies independently calculated Finished values and
uses both traffic directions. `stdlib.tls_material` also runs the schedules
on markers to check labels, lengths and input order without reading keys.

The projection and record macro devices forward diagnostic markers from
the compiler's expansion process. Count `stdlib/runtime/macro_input.rv`
once across both devices. `python3 tests/contract_runner.py` checks that
both expansions call `collect_words` during trials.

Run `make check-task-host` for the host and task pool integration tests.
Run `python3 tools/contracts.py stdlib.shared_dispatch stdlib.shared_signals stdlib.shared_stream stdlib.shared_runtime --stage 2 --sdk-coverage`
to test queue order, permits, partial transfers and the native executor.
The device builds the adapters independently so the test suite also runs
against a base SDK without host libraries. The full measured SDK also
compiles this host as a dependency of `rustv_std`. Keep its copies of
`ready_tasks` and `timer_queue` free of calls into the dependent crate.
`tools/contract_coverage.py` generates both from the frozen sources.
`tests/contract_runner.py` checks the two corresponding runtime copies
retain their probes.

Run `python3 tools/contracts.py stdlib.async_entry stdlib.async_macros --stage 2 --sdk-coverage`
to check the builder and branch mask, then load the procedural macro
through the host compiler. The device captures compiler stderr for both
accepted and rejected fixtures during a test trial. Check the installed
runtime with `tests/sdk/portable_data.py`.

Run `python3 tools/contracts.py stdlib.buffer_window stdlib.async_bytes --stage 2 --sdk-coverage`
for cursor limits, partial transfers, shared views and both byte orders.
Build a `--data-libs` kit for Tokio I/O, then run
`python3 tests/sdk/portable_data.py KIT`. The web workspace exercises
the parser's distinct spare-capacity interface.

## Check native record profiles

Run `python3 tools/contracts.py stdlib.record_signatures stdlib.record_limits stdlib.record_traits --stage 2 --sdk-coverage`
to verify the generated interfaces and the native visitor callbacks.
The device runs the schema builder again during a trial and compares
the result with the code it used. The unavailable writer channels are
uninhabited and are checked by trait bounds at compile time.

Run `make check-serde-sdk` to exercise the installed record kit and compare
its native JSON host with the independently locked Gitbox reference. The
comparison compiles one [test program](../tests/programs/formats/json_host.rv)
against both package sets, using the offline mirror and a temporary Cargo
workspace. It checks 18,432 records and 17 stream cases byte for byte.
Use `python3 tools/contracts.py stdlib.json_host --stage 2 --sdk-coverage`
for the host adapter, error paths, borrowing and I/O retries.

Use `python3 tools/contracts.py stdlib.json_serde stdlib.state_files --stage 2`
for split writes and the indented token state, including empty tagged
containers. `make check-serde-sdk` checks verbatim raw payloads.

The `stdlib.json_serde` trials check borrowed strings, byte strings,
keys and raw spans against the caller's actual addresses. Check map size
hints through `json::read_record` with both exact and filtered inputs.
The visitor should see the underlying iterator's remaining pairs even
when the destination collection does not request an estimate. Keep the
original whitespace, escapes and number spelling for `RawValue`. Check
the installed host interface with `make check-serde-sdk`.

Run `python3 tools/contracts.py stdlib.integer_digits stdlib.integer_text stdlib.json_serde --stage 2 --sdk-coverage`
to check the decimal kernel, all native integer widths and Serde's
JSON adapter. Run with direct records to exercise the test-only Cargo
build using a frozen copy of the formatter.

Run `python3 tools/contracts.py stdlib.matching_bytes stdlib.byte_matches stdlib.json_serde --stage 2 --sdk-coverage`
to compare forward and reverse positions, iterator offsets and counts
on unaligned inputs. The browser's optional `combine` parser also uses
the three-byte search.

Run `python3 tools/contracts.py stdlib.float_text stdlib.state_files stdlib.json_serde stdlib.csv_records --stage 2 --sdk-coverage`
to check exponent boundaries, signed zeros, precision and nonfinite
values. `make check-serde-sdk` exercises external callers and raw values.

Run `make check-standalone-sdk` for native commands with no third-party
runtime crates. Check shared scanner changes with `make build/standalone-sdk/librustv_modules.rlib`. This build rejects unused callback names in `build/source.rs`. Use `_` for ignored parameters. `tests/sdk/standalone.py` starts with just the compiler,
its two manifests and the four base libraries from `mk/standalone.mk`.
The isolated copy runs nested callbacks and rejects hosted programs.
It then adds Parquet with its two codecs, runs `parquet_browser.rv`,
adds audio with the PCM adapter and runs `tests/contracts/stdlib/audio.rv`.
The complete kit must resolve every public function and link all imports.
The same copy runs `tests/programs/runtime/command_{records,media}.rv`,
saves one synthetic project setting and reads the MCP status through
`tests/stages/project/replies.rv`. Keep storage in the test directory.
The relocated runner must also pass ordinary tests, run a library without
a main, replay its channel selections and reject altered checkpoints. Use
`python3 tests/stages/task_deadlines.py build/standalone-sdk/rustv` for 100
replays per case, cancellation and the ready queue under virtual time.
`python3 tools/contracts.py stdlib.replay_dispatch --stage 2 --cases 512`
compiles the same timer, budget and replay sources without `shared-runtime`.
It varies queue depth and deadline length, checks duplicate and stale wakes,
drops a registered alarm and verifies that nested clocks restore the parent.
The compiler build still uses the importer. See `docs/toolchain.md`.
For Win64, set `STANDALONE` to a separate build directory. Run
`make standalone-libraries` with `--target x86_64-pc-windows-gnu` and
`-Dwarnings` in `STANDALONE_FLAGS`. The `rustv_command_sdk` build includes both
the named pipe backend and the Windows socket watcher. Run the console,
pipe, `tests/programs/network/standalone.rv` and `tests/programs/network/standalone_http.rv` checks on Windows. The latter expects HTTPS and WSS clients to return errors without contacting a loopback listener. Run it only with the standalone compiler. Use `python3 tools/contracts.py stdlib.https stdlib.http_service` for the full SDK.

The relocation check builds `tests/programs/runtime/command_assets.rv` and verifies
reader, memory and file digests and errors for missing engines. To test the
Linux engines, build that command with `build/standalone-sdk/rustv build`
and run `RUSTV_SDK=/path/to/full-sdk build/assets preview` after passing
`-o build/assets`. It checks a PNG signature and text from an RTF document.

Check the [standalone game build](lantern.md#standalone-game-builds) with `make check-lantern-standalone`. Move the resulting directory and repeat `rustv capabilities --json lantern.run` and a rendered replay with the compiler inside it. Verify `build/standalone-sdk/rustv` still reports the engine as absent.

`make compiler` builds RustV records by default. Run
`python3 tests/sdk/direct_records.py build` to check typed records,
compressed snapshots and the installed dependencies. The offline source
mirror includes archives for optional consumers. `make check-direct-sdk`
tests the separately staged `build/direct-sdk/rustv`. Both builds use
`sdk_packages.DIRECT_FEATURES` and reject compiled Serde artifacts.
The first line of its private host manifest is `records direct` so the driver
still rejects missing libraries in an unmarked host kit. The RustV reader in
`compiler/targets.rv` validates the full list before opening any artifact.
Run `python3 tools/contracts.py compiler.dispatch --stage 2 --from-draw 0 --cases 512 --seed 1597137 --measure-stdlib --timeout 1200`.
Keep the four exact targets in `test_compiler_loop_sources` inside
`trials`. Fixed examples previously covered the four iterator arms of
`compiler/invocations.rv` before the first input. Check the loop target
for all six lines and all five match outcomes during trials.

Keep the exact feature names and the missing call in the input loop in
`test_command_capabilities`. Fixed diagnostics run before the first draw.
Run `python3 tools/contracts.py compiler.dispatch --stage 2 --from-input 0 --cases 256`
and check the trial column for `command_access` and `target_problem` in
`compiler/targets.rv`.

Check `python3 tools/contracts.py compiler.dispatch` and compare the
`synchronous::host_tests` seed in `bootstrap/synchronous.rs`. Use `make check-serde-sdk`
for Rust hosts and the compressed JSON visitor tests. This installs a
separate `build/serde-sdk` through `tools/build_std.py --serde-records`.
The two optional kits use the shared `build/cargo` intermediates
through [build.build-dir](https://doc.rust-lang.org/cargo/reference/config.html#buildbuild-dir)
with separate Cargo target directories, final libraries and manifests.
`python3 tests/compiler/generated_sources.py` checks that a caller's
cache survives and that profile settings stay local to the library
recipes. Build `make compiler` then `make check-serde-sdk` to check reuse.

`tools/package_native_sdk.py` also defaults to direct records for target-native
Gitbox builds. Use `--serde-records` for Rust hosts that import Serde. The
prebuilt path reads `packages/host-libraries.txt` and treats older unmarked
Gitbox kits as Serde builds. Check both profiles with
`python3 tests/compiler/generated_sources.py`. Run `tests/sdk/native_sdk.py`
on each target to exercise compiled records and the Gitbox CLI.

When updating `DIRECT_FEATURES`, check the explicit Cargo package
selection in `tools/contract_coverage.py`. The workspace package
`rustv_host_url` builds the library `url`. Install it through
`sdk_packages.HostLibraries` and write `packages/host-libraries.txt` for
the measured SDK. `python3 tests/contract_runner.py` checks selection,
the digest-based filename and isolation from a later build.

## Time the SDK build itself

On a Linux development host, compare trusted commits with the same
Rust toolchain and job count. Use a quiet machine and alternate revisions
for repeated runs. For example, to measure the first dependency changes run

```sh
mkdir -p build
python3 tools/bench_sdk.py --revision 4552597f --jobs 6 > build/before.json
python3 tools/bench_sdk.py --revision c7a97f7f --jobs 6 > build/after.json
```

The script exports each commit under `build/` and times offline
`make compiler` with fresh build outputs, an unchanged rebuild, a
`core/csv/csv.rv` edit and a `core/binary/binary.rv` edit. JSON includes elapsed
and child CPU seconds. The first edit regenerates a library. The second
also changes the driver because synchronous hosts embed that source. Digest
checks verify both effects. The export and digest checks are outside the
timers. OS file caches, machine load and unrelated changes between commits
affect the results. These measurements cover the source SDK, excluding
manual generation, platform packaging and builds of user programs.

To compare native record profiles at the same revision, run once with
`--target compiler` and once with `--target direct-sdk` using equal
`--jobs`. Use a revision that provides both targets. Verify the JSON
`target` field before comparing. The direct run checks for a separate
installed compiler, absence of Serde artifacts and no companion build.

## Repeated optimized builds

The generated Lantern check library uses a temporary directory so parallel or failed builds cannot replace the published interface prematurely. The Make rule remaps that source path before invoking Rust's code generator. Without remapping, two builds of identical inputs differed in `librustv_visual_check.rmeta`, `librustv_visual_check.rlib` and their entries in `sdk.version`. Run `python3 tests/compiler/generated_sources.py` to rebuild the pair with a fresh directory and compare both outputs byte for byte.

`python3 tests/sdk/reproducible.py build/rustv1` compares optimized SDK applications from independent source roots using the same compiler and libraries. The fixture includes a local dependency and a text asset. `bootstrap/compiler.rs` retains function names and requests a reproducible timestamp on MSVC. Compare binaries within the same target and SDK installation. A packaged Linux SDK can have installation-specific loader paths.

At `edb1c6f` on x86-64 Linux both the source build and the bundled Linux SDK reproduced the fixture byte for byte across directories. The optimized application built from the checkout measured 1,051,432 bytes, compared with 5,175,528 bytes in development mode. Run `python3 tests/stages/incremental.py` for the separate edit test. Each compiler stage and the bundled driver reused 71, 70 and 53 object files after an asset change, a function edit and an addition to the source list, respectively.

The [system adapters](../native/system/) lower to `build/rustv_sys*.rs`.
Both the standalone SDK and the bundled compiler build `rustv_sys` directly
from that output. Cargo uses the same files through `bootstrap/native_library.rs`.
Keep `SYSTEM_BINDINGS` in `mk/inputs.mk` and `SYSTEM_HOST` in
`tools/sdk_packages.py` aligned. The 0.0.2 pressure extension needs only
the Linux and relative-open adapters. Check it with `python3 tests/sdk/extend_portable_sdk.py
KIT --package pressure_metrics --package directory_reader`.

Run the [host adapter suites](../docs/contract-tests.md#check-host-adapters)
with `--sdk-coverage`. In `tools/contract_adapters.py`, select alternate
platform bodies by their qualified names after attaching the probes.
The desktop and timer fixtures supply the process and device calls.
Use private directories for the real polling, timer and Git file checks.
Keep foreign declarations disabled when linking the simulated devices
and keep the generated test driver under `-Funsafe-code`. Resolve the
timer fixture's `rustv_temp` from the selected SDK, including its hashed
dependency directory. Run `python3 tests/contract_runner.py` with the
ordinary SDK as well. The runner checks the fixture source lists and
`tests/test_lab.py` checks reviews that span more than one module.

Run `make check-system` for real handles and `python3 tools/contracts.py
stdlib.system_handles --stage 2 --sdk-coverage` for the separately linked
device fixture. `tools/contract_adapters.py` extracts each complete lowered
body after instrumentation. The driver library cannot depend on the probe
recorder in `rustv_std`. [The fixture](../tests/contracts/system_devices.rv)
supplies deterministic types and call results and checks that buffer writes
stay inside the provided slice. Check native layouts separately with
`cc -std=c11 -fsyntax-only tests/programs/runtime/space_layout.c
tests/programs/packages/pressure_linux.c` on Linux.

The Linux compiler reads build receipts with these descriptor attributes
and shares `unix_open.rs` from `core/fs/unix_open.rv` with `rustv_std`. Its executable
reuse tests can run without compiling the SDK libraries. Run `make build/rustv-linux-driver`
and `python3 tools/contracts.py compiler.build_reuse`. The driver hashes
native environment bytes unmodified and lets `compiler/build_reuse.rv`
decide when to inspect a complete receipt. `compiler/driver_receipts.rv`
selects early or deferred capture and orders the SDK and build inputs.
The adapter preserves non-UTF-8 environment and path bytes. Keep the
order stable for `user.rustv.build.v1`. A missing or unusable attribute
must leave the ordinary build path available. The Bubblewrap test
also creates non-UTF-8 output names and directories and exercises
a hard-linked output that cannot be replaced safely. It mounts an
temporary package directory containing non-UTF-8 names and links. File
targets enter the receipt while directory links disable reuse.

For the standalone Linux SDK, run `make sdk-linux` and unpack `build/rustv-linux-sdk.tar.gz` into an empty directory. Pass that directory to `python3 tests/compiler/build_reuse.py` and `python3 tests/sdk/linux_sdk.py`. These checks use Bubblewrap to verify concurrent builds and separate build and runtime locations with an empty PATH.

The Linux packager verifies the expanded archive beside the output by
default. Set `TMPDIR` to a writable directory on an executable filesystem
for a separate test volume. Run `python3 tests/sdk/sdk_package_list.py` to
check the default and override, including cleanup of the test copy.

## Comparing the 0.0.5 frontend

Use `v0.0.4`'s `compiler/` as the shared input for the benchmark above. `tools/bench_frontend.py` waits for process exit on a worker with a two-minute deadline. Python's timed process wait added a polling delay to short Unix runs. Compare both drivers with the current harness. `python3 tests/compiler/frontend_benchmark.py` verifies exit status, timeout and recovery.

At `edb1c6f`, four x86-64 Linux comparisons used optimized stage-one drivers (`-Copt-level=2`). Each comparison pinned both drivers to the same logical CPU and alternated them for 101 samples per workload. The three inputs had 43,611, 41,204 and 51,280 bytes with identical hashes across runs. Sum each driver's three median times before comparing it with the baseline.

| Reduction from v0.0.4 | Run 1 | Run 2 | Run 3 | Run 4 | Median |
| --- | ---: | ---: | ---: | ---: | ---: |
| Elapsed | 35.89% | 41.23% | 22.34% | 28.72% | 32.3% |
| CPU | 23.10% | 41.08% | 25.56% | 38.75% | 32.2% |

The elapsed median exceeded the 25% goal. One run fell below it. Machine load affected timings. On the same inputs, summing `perf stat -e instructions:u,cycles:u -r 5` counts gave 148.2 million user instructions, down from 250.4 million. The compiler workload emitted 347 explicit clones and 144 pins, down from 840 and 171. These figures cover translation. Measure full native builds, including the backend and linker, separately.

## Native runtime measurements

Run `python3 tests/stages/runtime_selection.py` after changing the native entry point. Source-built POSIX drivers expose the selected prelude to a temporary backend. Real programs verify timers, file writes, console streams, exit status and child joins on each stage. `make bench-startup` times fresh processes with fixed inputs. Use `python3 tools/bench_native.py --startup --reference previous/build/rustv1` for paired measurements, including the exact output of each process.

Use `python3 tools/bench_native.py --updates --reference PREVIOUS --rounds 12 --count 16000 --seed 314159` to measure queue insertion alongside list and text updates. PREVIOUS needs its original adjacent libraries. The priority case cycles through 31 keys. Both new cases read every resulting item into a sum. The clone counter in `tests/programs/concurrency/queue_storage.rv` uses a uniquely owned synchronous input and checks item copies separately from timing.

[Program heap measurements](../docs/toolchain.md#measure-heap-use-in-native-programs) share the DHAT v2 reader and Linux `perf` counter in `tools/profile_counters.py` with compiler profiling. A counted process needs one unscaled user instruction count with full coverage. `tools/bench_frontend.py` and `tools/profile_frontend.py` remove any previous output before each translation. For comparable results, use the same harness for both revisions. Run `python3 tools/bench_native.py --heap --updates --rounds 2 --count 1024 --seed 73 --keep build/updates-heap` to check compiler output against an unprofiled warmup. Also try `--heap --startup` and `--heap --count 1000` for short commands and the RustV, Rust and C kernels. The global peak sums live bytes at the same instant across all sites. `python3 tests/compiler/frontend_profile.py` and `python3 tests/sdk/native_measurements.py` exercise malformed profiles, zero counts and program output without Valgrind.

Run `make bench-native` for the [native kernels](../docs/toolchain.md#native-execution-speed). The `records` case uses a local binding and the `fields` case uses two direct accesses. Keep `tools/kernels/native.rv`, `.rs` and `.c` aligned with the Python oracle in `tools/bench_native.py`. Use `--reference` to rotate the earlier and current RustV drivers alongside the other languages in the same run. Choose rounds divisible by the number of compilers for balanced ordering. Report the host, iteration count and metric. Avoid timing gates on shared runners.

## Native coverage

Use `python3 tools/contracts.py stdlib.git stdlib.sdk_records --stage 2 --sdk-coverage --timeout 1800`
for reference recovery and SQLite scalar sizing. A malformed or circular
loose reference reaches `Repository.reference_id` through `git.snapshot_text`.
Text cells use a borrowed string path, so keep non-text values in
`test_package_transactions` to exercise `Value.compact_len`.

- For file adapters run `python3 tests/compiler/generated_sources.py`, `python3 tests/contract_runner.py` and `make check-standard`. The last command exercises the generated event queue and polling watcher with the SDK. For Windows, also run the named pipe tests on a Windows host or in Wine.
- `python3 tests/compiler/generated_sources.py` checks the native module manifest against the build and keeps Rust files out of `stdlib/modules/`. Run `make check-standalone-sdk` for the relocated kit and the [module tests](../tests/programs/runtime/modules/) for the full library.
- Freeze `stdlib/modules/bindings.list` with the sources when capturing contract runs. Production coverage excludes inline test modules and test functions. The independent HTTP fixtures request `include_tests=True` when reading and instrumenting their private support tests. Conditional implementations with matching names have separate source keys, so check each platform's report before drawing conclusions about overall coverage.

In `tools/contract_coverage.py`, qualify native trait defaults and
methods emitted by a forwarding macro with their enclosing name.
Match the enclosing braces in masked code. In particular, the empty
blanket implementation in `stdlib/modules/net/net_websocket.rv` must
leave `read_more` unqualified. Declaration-only methods have no executable body. Use one call name for
platform waits and distinct source names for independent implementations. Run
`python3 tests/contract_runner.py` to check mapping and instrumentation.

The [contract runner](../tools/contracts.py) maps direct calls in
`tests/contracts/stdlib/MODULE.rv` to `contract_coverage.standard_functions()`.
Add assertions for successful results, rejection or safe boundary behavior
and output extents. Use `trials` in `tests/contracts/support.rv` for bounded
generated inputs. Include the support file when running the application
library tests directly, for example
`build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/tensor.rv`.
Keep test names unique across files. Run
`python3 tools/contracts.py stdlib.tensor --stage 2 --cases 2048` for
batched products, attention and padded filters. Empty tensor data lets
the shape test distinguish the 16,777,216-element limit from one row
over it without materializing either shape. The attention test places
a nonfinite product above the diagonal to check masking before evaluation.
Run `python3 tools/contracts.py stdlib.autodiff stdlib.neural stdlib.recurrent stdlib.tensor --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
Build each graph during the trial. Keep the longer finite difference
checks on the first selected input so replays also exercise them.
For a repeated embedding row, accumulate each contribution before
checking the table derivative. The three class derivatives in each
row of the indexed loss must sum to zero within rounding error.

Run `python3 tools/contracts.py stdlib.tensor stdlib.autodiff --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
Keep power-of-two class counts in `test_tensor_nucleus_sampling` so the
boundary draws are exact. In `test_autodiff_dropout` use the same seed
on zeros and ones. A backward pass through zeros must reveal the mask
seen in the forward pass through ones.

In `test_decoder_round_limits` build a new model and fork one prompt
twice on each input. A shared tail must preserve the original scores.
With only two pages, three writers must fail and two must succeed.
Run `python3 tools/contracts.py stdlib.paged_decoder --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.

Run `python3 tools/contracts.py stdlib.vision stdlib.transformer --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
In `test_vision_sampling` the two-pixel area average rounds the single red
sample to `(red+1)/2`. Check the float plane before restoring it.
In `test_transformer_quantized_cache` vary the group width and model
seed together. Compare the packed decoder with the expansion of those
same weights so rounding during packing cannot obscure a cache error.

Run `python3 tools/contracts.py stdlib.tensor stdlib.transformer --stage 2 --cases 256 --seed 1073139 --sdk-coverage --timeout 1200`.
In `test_tensor_probability_limits`, the mean of two losses fits even
when one difference overflows. The one-row control must reject the same
difference. Keep the outer archive valid in
`test_transformer_quantized_bounds` to distinguish failures in
`inspect_quantized` and `decode_quantized`. Check both byte counts
against the embedding dimensions before mutating the payload.
In `test_transformer_quantized_bounds`, keep the dense top-token oracle
independent of the generator. Use the same prefix after rejected requests
and compare both cache lengths after filling the last slot.
Run `python3 tools/contracts.py stdlib.tensor stdlib.transformer --stage 2 --cases 256 --seed 1080129 --sdk-coverage --timeout 1200`.
In `test_transformer_selected_outputs` restart each cache at its own row
offset. Keep the output shape and row order checks separate. The negative
gather test in `test_tensor_invalid_shapes` supplies one valid index
so only the invalid axis can cause rejection.

Run `python3 tools/contracts.py stdlib.neural stdlib.recurrent --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
With zero parameters and inputs, each GRU step halves the previous
state derivative. In an LSTM at zero the output gate multiplies the
cell derivative by another half. Compare both with exact binary values
in `test_recurrent_derivatives` before testing shared weights.

Run `python3 tools/contracts.py stdlib.neural --cases 1024 --seed 827098`
for dense network and optimizer bounds. Keep the `RVN1` and `RVA1`
fixtures independent of `neural.encode` and `neural.checkpoint`.
The 4,096-row batch with 4,096 hidden units must fail the training
size check before the library allocates the activation tensors.
For arithmetic overflow, matrix products fail value validation
and elementwise operations report an arithmetic error.

Run `python3 tools/contracts.py stdlib.lora stdlib.image_models stdlib.matrix stdlib.qr stdlib.stats_columns --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
In `test_minimize_frozen`, the trainable term is added to the square
root of a frozen input. Its derivative stays one when that input goes
from one to zero. Full differentiation at zero must still fail. Compare
the complete updated Adam state across the two runs.
`test_matrix_power_limits` uses a three-row upper triangular matrix.
The two off-diagonal entries have magnitude at most eight. With an
exponent below 2²⁰ all integer products fit the exact range of f64.

Run `python3 tools/contracts.py stdlib.lora --stage 2 --cases 192 --seed 1463137 --sdk-coverage --timeout 1200`
for the adapter tests. Compare a frozen square root at zero with the
same update at one. The trainable derivative stays constant. For the
module check in [the model guide](../docs/contract-tests.md#review-model-and-statistics-checks),
include `stdlib.autodiff_sparse` and `stdlib.lora` in suite selection.
The latter covers functions in `autodiff` and `transformer`. Use those
module names with `--verify-checks`.

Run `python3 tools/contracts.py stdlib.transformer --stage 2 --cases 1024 --seed 908485 --measure-stdlib`.
Sum the matrices from `transformer.shapes` to test the exact parameter cap
without allocating a maximum model. Exchanging a vocabulary item for two
context positions keeps that sum constant. With dropout disabled, compare
training loss against the log probability computed from the selected row.
Check the full byte count in each floating-point format and repeat the
encoding after restoring the weights.

Use the [combined packed record run](../docs/contract-tests.md#check-packed-records)
to verify 84 functions across five modules. The record has room for
129 bytes so declaring a 129th scalar fails on count alone. For the
tokenizer, submit the rejected second byte in a separate call, then give
the valid suffix to the same decoder. Replay input `0` for the one-MiB
training budget across samples. In `test_random_edited_bounds` compare
a weighted choice with a list of explicit slots, including zero weights.

Run `python3 tools/contracts.py stdlib.tokenizer stdlib.tensor stdlib.autodiff --seed 578733 --cases 1024`
for learned byte pairs, embedding rows, class probabilities and gradients.
The vocabulary check fills 16 MiB of pieces and changes one by one byte.
Run `build/rustv1 test tests/programs/text/tokenizer_budget.rv` separately. It takes
several minutes to check 67,108,864 token visits and one extra input
byte. Distinct bytes within each sample keep the reduction per pass
predictable without reproducing the trainer.

Run `python3 tools/contracts.py stdlib.regex_budget --stage 2 --from-input 0 --cases 16 --sdk-coverage --timeout 1200`.
In `test_regex_ascii_fold_ranges` these inputs cover both sides of each
ASCII alphabet and 127/128. Check all 256 octets against each range and
its complement before sampling random endpoints. Fold only letters in
the reference calculation. Keep the Kelvin sign and long s in
`test_regex_unicode_fold_offsets` to distinguish ASCII from Unicode folds
in the direct and SDK copies of `core/regex/regex_unicode.rv`.

Run `python3 tools/contracts.py stdlib.regex stdlib.toml stdlib.json_limits stdlib.csv_records stdlib.xml --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
In `test_regex_template_boundaries`, the invalid byte in the braced
name stays literal. Only the following numbered capture expands.
`test_xml_fragments` opens a new file per input so the initial read,
the five events and both reads after the last tag share one cursor.

Run `python3 tools/contracts.py stdlib.regex --stage 2 --from-input 0 --cases 256 --sdk-coverage --timeout 2400`.
In `test_regex_ascii_shorthands`, keep the non-ASCII whitespace, digit
and invalid byte after the test byte. Check complements against the
byte API and reject them in ASCII-only text mode. Match positions in
`regex.find_all` count bytes. Diagnostics from `core/regex/regex_escape.rv`
count Unicode scalars starting at one.

Run `python3 tools/contracts.py stdlib.regex --stage 1 --cases 1024 --seed 678124 --measure-stdlib`
to compare anchored expressions with reachable prefix lengths in a small
alphabet. Keep its class tables independent of the engine. The offset
tests distinguish one Unicode scalar from one byte on empty matches.
Run `python3 tools/contracts.py stdlib.regex_budget --stage 2 --cases 1024 --seed 678124 --sdk-coverage`
for the browser byte cap and streaming failures. Keep the companion list
in `tools/contracts.py` aligned with `REGEX_TEMPLATE_SOURCES` in
`mk/library.mk`. Only `text_data` needs a local implementation. Direct RustV
calls can supply a byte limit and failing callbacks that the public
native wrapper cannot express. They count separately from SDK probes.

Run `python3 tools/contracts.py stdlib.test stdlib.tracing stdlib.error stdlib.source stdlib.buffer stdlib.regex stdlib.regex_budget --seed 1282137 --cases 256 --sdk-coverage`
for the 79 public entries in these six modules. `test_runner_replay_limits`
checks later draws and the inclusive 4,096-attempt reduction budget.
Run `python3 tools/contracts.py stdlib.source stdlib.syntax --stage 2 --from-input 0 --cases 256`.
Keep CRLF, tabs and combining marks in `test_source_scanner`. They separate
byte offsets from scalar columns. In `test_source_literals`, inputs 0 to 3
straddle the Unicode surrogate range. Use each grammar’s own fields to
check declaration and expression boundaries in `stdlib.syntax`.

`test_source_byte_limits` reserves input zero for full-size token tables
and edits. Keep the extra byte in each retained prefix, gap and suffix
when checking the 16 MiB output limit.

Run `python3 tools/contracts.py stdlib.buffer stdlib.packed --stage 2 --from-input 0 --cases 256`.
Run `python3 tools/contracts.py stdlib.buffer stdlib.packed stdlib.sdl_stream --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
A read-only stream rejects writes in the adapter before the RustV
cursor runs. Keep the writable counterpart in `test_sdl_stream_positions`.
Vary the array length in `test_packed_nested_records` to exercise both
forms of code generation with more than one declaration.

Keep the 128 MiB fixture outside the trial loop. In `test_buffer_exact_limits`,
vary the length removed and insert one extra byte. Preserve the exhaustive
span checks in `test_packed_all_bit_spans` alongside split field trials.
For signed complements, use `-1 - value` even at the minimum 64-bit value.

Run `python3 tools/contracts.py stdlib.buffer compiler.reads --seed 401702 --cases 4096`
and `python3 tests/stages/value_transfers.py`. Buffer tests reach 262,144 chunks
and 128 MiB, then check the next write. Generated sequences compare each
writer snapshot with a flat list. Preserve the emitted call checks for
byte literals, repeated reads and local error propagation.

A one-column grid with multiple rows stays rectangular after removing
the last cell, even though the original dimensions no longer fit. In
`tests/contracts/stdlib/grid.rv` check both constructors. For CSV,
keep the failed 4,097-row lookup before the next cursor read so that
the trial also checks the cursor after rejection.
Run `python3 tools/contracts.py stdlib.bytes stdlib.grid stdlib.iter stdlib.csv --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.

Run `python3 tools/contracts.py stdlib.bytes stdlib.binary stdlib.ranges stdlib.iter stdlib.unicode stdlib.text_decimal --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
Keep the function values for `bytes.len` and `text.byte_len`. Direct
calls may lower to intrinsics and skip the measured RustV body.
The iterator test checks each request against its limit, including
a zero-length take. Binary layout expectations use source slices.

Run `python3 tools/contracts.py stdlib.bytes stdlib.matrix --stage 2 --from-input 0 --cases 70 --sdk-coverage --timeout 1500`.
Keep iterator expectations independent of the slicing helpers under test.
For matrix powers use the parity of the input
as the reference so precision and iteration limits cannot mask an error.

Run `python3 tools/contracts.py stdlib.matrix --seed 123456 --cases 4096`
and `python3 tests/stages/matrix.py`. Replay input `0` uses the smallest subnormal.
Two equal entries previously produced a direction of length √2 and a fit
of 2 for a unit slope. Keep the vector length in scaled units for division
in `core/matrix/matrix.rv`. A mixed target can also include the largest finite
value, so fit normal and subnormal contributions separately in that case.
The storage test checks invalid extents before arithmetic or allocation.

Run `python3 tools/contracts.py stdlib.state_files stdlib.storage --stage 2 --cases 48 --sdk-coverage --timeout 2400`.
The `state_files` suite links the reader, budget and output functions
from `core/storage/storage.rv` alongside the JSON reader. It exercises
the browser's nested snapshot format directly. The native SDK only
restores one namespace per file. In `tools/contracts.py`, link the reader through
`_backup` and include `_save_file` separately. The intervening versioned
backup functions depend on the full SDK. Check parse errors through
`_read_saves` and the generic invalid session message through `_restore`.
Aggregate byte limits still report their specific errors.

In `test_storage_damaged_snapshots` let the host create its private file, then preserve its mode on each
replacement so a permissions error cannot mask a decoding error.
Read the damaged file back after a backup, versioned write and removal.
Check both 129 slots and a decoded 32,769-byte value, then replace the
file with a 32,768-byte value to verify recovery on the same path.

Run `python3 tools/contracts.py stdlib.storage stdlib.storage_session stdlib.service --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
Include the version field and JSON punctuation in the 32 KiB save
budget. Restore the original session keys after each draw so later
attempts also start at capacity. Use invalid timer names with the
service entry points to reject the requests before any installation.

Run `python3 tools/contracts.py stdlib.storage stdlib.storage_session --stage 2 --cases 64 --seed 985101`
and `python3 tests/contract_runner.py`. In `tools/contracts.py` keep both
suites in separate processes. Their save mode depends on process-wide
Lantern settings. Both require a private directory even during replay.
The session tests cover the shared 16-namespace budget and avoid a disk
flush per generated edit. Check `storage.persistent()` again after a write
inside each trial so a session-only run measures all nine entry points.
Check real files with `python3 tests/stages/storage.py`. Thirteen processes
race to create the same versioned slot. Keep both the comparison and
replacement in the same `locked` callback in `core/storage/storage.rv`.
Compare parsed versions and the raw payload fragment to preserve integer
precision, spacing and numeric spelling. A session lock protects one
player. Browser tabs can hold separate copies of the same saved state.

In `test_storage_disk_snapshot_bytes`, preserve the exact bytes of the
payload returned by `backup_versioned`. A writer with the same version
but a different JSON spelling must lose the comparison. The companion
`test_storage_session_snapshot_names` exercises 64 and 65 byte names
and duplicate names in both the requested namespace and a sibling.
Run both storage suites with `--cases 256 --seed 1643137`.

Run `python3 tools/contracts.py stdlib.json stdlib.json_roundtrip --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
Keep owned temporaries in the checks for `json.get`, `json.int` and
`json.is_null`. A borrowed value can go straight to the method on
`Value`, bypassing the module function during trials. In
`test_json_rounding_boundaries`, adjacent binary64 numbers above
2⁵³ are two units apart. The odd integer between them is a tie and
the low bit of the lower magnitude selects the even result.

Run `python3 tools/contracts.py stdlib.structured_text --stage 2 --replay 17212244852232635858 --sdk-coverage`.
Duplicating part of a numeric ID produced `1721227212244852232635858`.
Previously, reading its own JSON output shifted the last bit of the
binary64 value. Keep the independent bit patterns in `stdlib.json_roundtrip`
as well as the byte edits and cursor checks. Run `tests/sdk/language_programs.py`
with a native driver, with `--web` and a web driver, and with `--playground`
after rebuilding the respective runtimes. The JSON fixture checks both
precision and the original spelling of integer and boolean keys.

Run `python3 tools/contracts.py stdlib.structured_text language.mutations --stage 2 --seed 1577137 --cases 512`.
The case `test_mutated_toml_records` checks a valid seed before calling
`fuzz_bytes`. Keep the fixture's numeric tokens small enough for both
TOML readers. Compare values before and after each edit within each
reader because their date representations differ. Include an empty row
after a final LF when bounding the one-based position of a parse error.
In `tools/contracts.py` keep TOML alongside CSV and JSON in the extra
modules for this suite. The runner follows local helpers but only lists
calls from those modules. `python3 tests/contract_runner.py` checks the
TOML case references used by Test Lab.

Run `python3 tools/contracts.py stdlib.private_files --stage 2 --from-input 0 --cases 27 --sdk-coverage`.
The [private file fixture](../tests/contracts/private_device.rv) compiles
`private_state_windows.rv` with the private entry and data home policies
from `core/fs/fs_write.rv`. Use the real prefix and output loops so the
device sees the requested bytes, including the one-byte overrun check.
Reject a wrong file kind or a reparse point before asking for ownership.
The in-memory file changes only on a successful persist after sync.

Run `python3 tools/contracts.py stdlib.windows_files stdlib.windows_poll --stage 2 --from-input 0 --cases 256 --sdk-coverage --timeout 1200`.
The Windows device fixtures in `tests/contracts/` compile the real
private file and poll adapters. Replace only the expected native bindings.
The script in `windows_calls.rv` supplies synthetic identities and checks
resource lifetimes. The poll device checks the control slot separately
from caller slots. Keep the device pointer operations confined to the
synchronous call with the supplied capacities. This records host
simulation evidence only.

Create the retained handle inside each trial of
`test_identity_exclusive_creation`. Open only the name that was
available after the generated collisions. The in-memory host gives
equivalent metadata to ordinary names and reports replacement when
a marker appears. Check that a failed anonymous fallback preserves
the staging error and leaves the destination absent.
Run `python3 tools/contracts.py stdlib.identity --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.

Run `python3 tools/contracts.py stdlib.temporary_handles stdlib.filesystem stdlib.identity --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1200`.
The [temporary handle test](../tests/contracts/stdlib/temporary_handles.rv)
compares a normal anonymous file with one forced through the staged
fallback. Keep the real directory and file operations in
`tests/contracts/temporary_devices.rv`. The
[platform fixture](../tests/contracts/temporary_platform.rv) simulates
off-target metadata and buffer requests. `temporary_variants` in
`tools/contract_adapters.py` extracts complete translated bodies with
probes and disables exactly one foreign declaration block where needed.
Verify those direct hits separately from the installed SDK's hits.
The request checks cover length, chunking and error propagation only.

Run `python3 tools/contracts.py stdlib.filesystem --stage 2 --seed 916357 --cases 128 --sdk-coverage --timeout 1200`.
Keep the directory transitions, scoped reads, copies and staged versions
inside `trials` in `tests/contracts/stdlib/filesystem.rv`. The callback
tests cover failure ordering but cannot exercise the public SDK handles.
Use different lengths for successive file versions to avoid relying on
timestamp resolution. In `test_directory_copy_boundaries`, hash the
published copy with its stamp and compare it with the digest of the
original in-memory bytes. Grow the replacement by one byte to invalidate
both the old stamp and the old read budget. In `test_directory_copy_levels`,
count one to three parent folders, an empty folder and one file. Reject
the copy one entry short before publishing it. Open the missing leaf with
`directory_tree.open` first to check the name on the SDK error path.

Run `python3 tools/contracts.py stdlib.fs stdlib.filesystem --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
In `test_watch_roots`, the empty polls check for stale events. Keep the
real edits on inputs 0 through 2 so both watch readers consume events
after retrying a missing root. In `test_staged_update_conflict`, both
writers use equal byte lengths. Even returning the original text from
the callback must detect the intervening replacement.

Run `python3 tools/contracts.py stdlib.fs stdlib.fs_bounds stdlib.fs_stream stdlib.fs_lexical stdlib.filesystem --seed 1221137 --cases 128 --sdk-coverage --timeout 1200`.
Use all five suites to verify `stdlib.fs` in Test Lab. In `test_resolved_paths`
keep the zero byte after an existing file name so truncation is observable.
Replay `0` in `test_fs_stream_limits` for a 16 MiB block request on a short file.
Vary the limit in bytes, test stale stamps and put repeated markers across
the 64 KiB read boundaries. Run `python3 tools/contracts.py stdlib.fs_policy --stage 2 --seed 72342 --cases 1024 --sdk-coverage`
to exercise the same RustV code with deterministic callbacks. The previous
window formula overflowed at a synthetic width of 2^63 + 1. Check the
callback's returned index against the filled part of the block. Keep real
inotify tests enabled. If watch
registration fails with ENOSPC, check the per-user quota separately from
disk usage and repeat the checks in an isolated guest when needed.

Run `python3 tools/contracts.py stdlib.fs_policy --stage 2 --from-input 0 --cases 272 --sdk-coverage --timeout 1200`.
In `test_publication_states` the low byte selects replacement, content
comparison, expected presence, four metadata replies and three failure
flags. Keep `test_directory_completion` on the public keep, discard and
publish wrappers. `test_removal_states` simulates a failed parent sync
after successful removal. `test_directory_reader_states` injects a
read failure at a generated position and counts the exact calls.
In `test_path_retry_stops`, check creation attempts separately from
prefix calculations. The implementation determines the parent offset
before trying each path. `test_short_host_replies` checks a read error,
a digest reply one byte over budget and an early staging failure.

Run `python3 tools/contracts.py stdlib.tree_walk --stage 2 --from-input 0 --cases 90 --sdk-coverage --timeout 1200`.
The direct suite links `core/fs/tree_walk.rv` to a queue per reader in
`tests/contracts/tree_host.rv`. Clones must share the unread position.
Read errors consume one batch slot even after the eleventh open stream
forces buffering. Input zero also checks the second root observation.
Keep the real directory and identity trials for the host implementation.

Run `python3 tools/contracts.py stdlib.fs_bounds stdlib.clock_read stdlib.process --stage 2 --cases 128 --seed 1134137 --sdk-coverage --timeout 1200`.
Use fixed readings for exact clock conversion and the real monotonic
clock for ordering and minimum sleep duration. Keep the public sleep
call inside the generated input loop so the trial verifies that entry.
Keep lock scopes short so a file can be replaced on Windows. Block the backup name with a directory to check failed rotation
even when the test account can write any file. Keep child launch plans
with arbitrary arguments inside the callback test.

Run `python3 tools/contracts.py stdlib.glob stdlib.glob_collect stdlib.platform --stage 2 --seed 1154137 --cases 512 --sdk-coverage --timeout 1200`.
Keep the byte and scalar models in [glob.rv](../tests/contracts/stdlib/glob.rv)
separate. Link only `paths` from `core/glob/glob.rv` into the scripted cursor
test so a read error after partial progress is repeatable. The real
filesystem tests also check traversal order and recursive deduplication.

Run `python3 tools/contracts.py stdlib.io stdlib.fs_stream stdlib.fs_bounds --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
`test_io_local_frames` uses a short relative path to keep the socket
name within the host limit. Poll the task group after retrieving the
client. A completed group must have no second connection or pending
job. Each trial uses a fresh listener, stream and directory.

Run `python3 tools/contracts.py stdlib.io_policy stdlib.io stdlib.output_steps --stage 2 --cases 256 --seed 843155 --sdk-coverage --timeout 1200`.
The public I/O tests use a private directory per case. For failed callbacks,
check the error, destination and directory listing before publishing again.
Reusing a returned alias must fail after the owner closes it. The larger
budget allows for synchronized writes on busy disks.
The direct tests substitute callbacks for `core/io/io_read.rv` host functions.
A caller of `_record` can bypass `next_line_bounded`, so check the limit
before reserving bytes for CRLF. Keep both the request bounds and the
returned lengths under test. Invalid replies come from test callbacks.
Native reads already bound the buffers they supply.
Keep both calls to `io.open_detailed` in `test_file_open_errors` inside
`trials`. Delete each file after closing the reader so repeated inputs
can start at the same missing path. Run `python3 tools/contracts.py stdlib.io --stage 2 --cases 128 --seed 1092371 --sdk-coverage --timeout 1200`.
For local frames, bind a short relative name in a private directory
under the test working directory. The full path of a nested checkout
or temporary directory can exceed the Unix socket address limit.
In `test_io_relay_eof` keep bind, connect and forwarding inside the trial.
Leave the second bind until after the exchange because ownership detection
can itself connect. `tests/contracts/stdlib/io_frame.rv` separately checks
the stale endpoint callbacks, short writes and retry outcomes. Use a
simulated transfer to check byte counts near the integer limit.
`test_local_output_progress` checks every retry offset against the bytes
already delivered. `test_local_output_limits` leaves 1 to 8,192 bytes in
a virtual `MAX_INT` frame and checks the final count before addition.
Run `python3 tools/contracts.py stdlib.io_frame --stage 2 --from-input 0 --cases 256`.
Verify both paths with
`python3 tools/contracts.py stdlib.io stdlib.io_frame --stage 2 --seed 1065161 --cases 256 --sdk-coverage --timeout 1200`.

Run `python3 tools/contracts.py stdlib.env stdlib.process stdlib.text stdlib.io stdlib.crypto stdlib.encoding --stage 2 --cases 128 --seed 1207137 --sdk-coverage --timeout 1200`.
In `tools/contracts.py`, set `RUSTV_CONTRACT_STDIO` for the isolated
I/O batch only. The EOF tests rely on redirected input. Child processes
regenerate output from a numeric argument so a zero byte never has to
pass through an OS argument. The environment test passes an independent
native argument beside the child's temporary directory assignment.
Keep the 25 whitespace characters in `tests/contracts/stdlib/text.rv`
independent of the SDK's ranges. The provider tests check public API
behavior, including the 16 MiB request boundary and exact result sizes.

Run `python3 tools/contracts.py stdlib.state_files stdlib.json_roundtrip stdlib.system stdlib.regex_budget --stage 2 --cases 128 --seed 153791 --sdk-coverage --timeout 1200`.
`state_files.rv` exercises `core/json/json_pages.rv` with labeled tokens and
`core/json/json_snapshot.rv` with failing callbacks. Its `float_digits` adapter
calls the same RustV CSV formatter as the SDK. Keep the corresponding
decimal fragments in `tools/contracts.py` with the writer tests.
Run `python3 tools/contracts.py stdlib.state_files --stage 2 --cases 256 --seed 1216137`
for the replay reader and writer. Use `--replay 0` for 2 MiB and the
128-name boundary, `--replay 1` for 36,000 entries and `--replay 4294967296`
for the header width. Keep the raw capture tests independent of the
parser so an early rejection by the reader cannot hide a writer error.
`test_replay_field_types` substitutes one wrong value in both formats.
`python3 tools/contracts.py stdlib.state_files --stage 2 --from-input 0 --cases 94 --sdk-coverage --timeout 1200`
visits each field twice. `_input_record` rejects unknown keys and excess
positions before dispatch, so those inputs cannot reach the four fallback
arms in `replay_schema.rv`. `test_replay_sparse_edges`
checks sparse pen motion, pad edges and focus changes in wire order.
Run `python3 tools/contracts.py stdlib.state_files stdlib.toml --stage 2 --cases 256 --seed 1284137 --sdk-coverage --timeout 2400`
and inspect direct source coverage for `core/runtime/replay_ticks.rv`.
Build the name tables inside `test_replay_tick_edges` for each generated
layout. A constant fixture set up before `trials` leaves `_input_index`
and `_key_index` outside measured inputs even when every test passes.

`json_roundtrip.rv` supplies raw Zstandard frames independently of the
writer and checks absolute byte positions across refills. Snapshot
errors can omit the field path included in a text decoder error.

Run `python3 tools/contracts.py stdlib.json_direct --stage 2 --cases 256 --sdk-coverage --timeout 1200`.
The full SDK selects Serde. To measure the direct binding on the same
machine, `tools/contract_adapters.py` builds the record section of
`stdlib/modules/json/api.rv` without `serde-records`. Keep the production
layout, collection and page implementations in the measured set.
`tests/contracts/record_fixture.rv` supplies a two-field layout and a
bounded slice. Check the exact prefix and both guards even on short writes.
The adapter measures the linked bodies separately from SDK calls.

Run `python3 tools/contracts.py stdlib.state_files stdlib.json_serde --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1200`.
In `test_binding_skip_range` place a comma immediately after the field.
The same offset returns 44 in the record and 256 at the field limit.
Keep `_typed_kind` with the other typed helpers in `tools/contracts.py`.
Measure `read_record` in the API fragment selected by
`tools/contract_adapters.py`. Its body lives outside the Serde includes.

Run `python3 tools/contracts.py stdlib.json_serde --stage 2 --cases 256 --sdk-coverage --timeout 1200`
for the other record ABI. Resolve both host libraries from `sdk-deps.list`
when present. With direct records, `tools/contract_adapters.py` builds
only those two targets with the pinned offline workspace and reads the
artifact paths from Cargo. Never mix one dependency from each profile or
add the test dependencies to the SDK. The [native fixture](../tests/contracts/serde_fixture.rv)
links the real reader, serializer and visitor implementations. It also
supplies the explicit option and borrowed byte callbacks of non-JSON
hosts. For 128-bit values use the original decimal token. The dynamic
tree preserves the spelling only for object keys.

In `stdlib.json_roundtrip` exercise both entries of a generated
integer and exponent pair and reject the next array index. Check that
`json.decode_at` reports the exact path on a narrowing overflow.
Compare both stream cursors with the byte length, including when a
generated exponent would overflow and the input must stay untouched.

Run `python3 tools/contracts.py stdlib.state_files stdlib.json_roundtrip --stage 2 --seed 1635137 --cases 128 --sdk-coverage --timeout 1200`.
`test_json_result_pages` covers public text, byte, value and compressed
reads of both result variants. The full SDK can use `serde-records`.
Keep `test_binding_result_limits` for the direct RustV path through
`core/json/json_groups.rv`. A refill failure before the payload must
leave the visit count at zero. After the payload there must be one
visit, even when the enclosing brace cannot be read.

Run `python3 tools/contracts.py stdlib.json stdlib.json_limits stdlib.json_roundtrip stdlib.structured_text stdlib.state_files --stage 2 --cases 256 --seed 1258137 --sdk-coverage --timeout 1200`
for the reviewed JSON checks. In `test_json_integer_widths`, compute
the binary32 bits from the integer using shifts and the discarded bits.
Converting through binary64 first can round a neighbor to the midpoint.
In `test_json_retry_positions`, include the consumed first record when
predicting offsets after compaction. Retry the second record as both a
value and text, then compare the third record's error after sealing.

Run `python3 tools/contracts.py stdlib.json_limits stdlib.json --stage 2 --cases 1536 --seed 18446744073709551615 --measure-stdlib`.
Use both locals and freshly parsed arguments in the JSON limit tests.
`compiler/reads.rv` can replace reads on locals with borrowed access, so
those calls alone can miss the owned RustV entry. Check 127 open containers,
the next rejected level and a split between surrogate escapes. For
`json.pointer_parts`, keep the root, missing slash and invalid digits in
trials. Fixed examples alone leave three outcomes outside the trial trace.

List additional suites with their target modules in
`EXTRA_MODULE_SUITES` in `tools/contracts.py`.
For example, `stdlib.quantized` exercises both tensor
and transformer entries. Exclude incidental imports like the math and
byte helpers from its direct-call count. Check discovery with
`python3 tests/contract_runner.py`.

Run `python3 tools/contracts.py stdlib.filesystem stdlib.color_input stdlib.compression stdlib.url_inputs --sdk-coverage --stage 2 --seed 661243 --cases 384 --timeout 1200`.
These suites target `fs`, `color`, `hash` and `url` under different file
names. Check both the module mapping and the direct calls. A probe may
record a hit even if the suite omits the function from its report.

Run `python3 tools/contracts.py stdlib.color stdlib.color_input stdlib.palette --stage 2 --cases 512 --seed 872120 --sdk-coverage --timeout 1200`.
Run `python3 tools/contracts.py stdlib.color --from-input 0 --cases 256`
for every byte opacity and all 32 combinations of terminal layers and
style flags. `test_color_output_formats` uses the fixed coordinates in
`tests/programs/media/color_core.rv` and integer rounding for alpha.
The terminal test uses the fixed color cube, avoiding configurable slots.

Run `python3 tools/contracts.py stdlib.color --stage 2 --from-input 0 --cases 12`
to check two reference pairs in each interpolation space. In
`test_color_mix_coordinates` the references use HLS and numerical inverses
of the forward D65 matrices. Keep the exact samples away from rounding
ties. The generated checks weight endpoints separately and allow a
one-byte step at a tie. `test_color_gradient_segments` locates stops with
a linear scan and checks the adjacent binary64 positions on either side.

The public palette property recomputes distances over the whole chosen
prefix and allows ties within one thousandth. Run the 300,000-step
search only at input zero. Its unfixed swatch depends on host entropy.
Check scores and checkpoint indices independently of that choice.

In `test_native_url_view` compare an empty file authority with
an absent authority. Keep the trailing space before an empty query
in the opaque path so the parser preserves it as `%20`.
Run `python3 tools/contracts.py stdlib.url_policy --stage 2 --replay 0`.

Run `python3 tools/contracts.py stdlib.time stdlib.time_zones stdlib.url stdlib.url_inputs stdlib.url_policy --stage 2 --cases 256 --seed 449122 --sdk-coverage --timeout 1200`.
Run `python3 tools/contracts.py stdlib.clock_virtual stdlib.clock_read stdlib.time stdlib.time_zones stdlib.test --stage 2 --seed 1339137 --cases 512 --sdk-coverage --timeout 1200`.
Keep `stdlib.clock_virtual` in its own `--virtual-time` batch in
`tools/contracts.py`. The event at the start of each trial prevents
multiweek waits on a real clock. Check full intervals through the SDK's
`time.sleep` in `core/time/clock_read.rv`. The direct companion uses a
fixed elapsed clock. Keep real calls to `sleep_ms` in
`test_wait_intervals` at zero, one or two milliseconds. A longer wait
that enters the interval loop would never reach its deadline with this
clock. For large intervals, compare `_wait_remaining` against known
elapsed times, including a backward clock change. `stdlib.test` expects a real scheduler.

Run `python3 tools/contracts.py stdlib.clock_read stdlib.time stdlib.time_zones stdlib.http_retry stdlib.http_listener --stage 2 --seed 1228137 --cases 512 --sdk-coverage --timeout 1200`.
Link `civil_calendar.rv` and `utc.rv` in `stdlib.time` for pre-epoch
durations. Keep that suite in the HTTP date batch so the counters for
each helper have one owner. The public parser returns unsigned Unix
milliseconds. A local date in 1969 may map to a valid instant after
applying the offset. Keep the exact output suffixes separate for
`format_utc` and `format_rfc3339`.

The time anchors come from the IANA 2025b transitions pinned in
`tools/zone_offsets.py`. Recheck both signed timestamp limits and the
local transition dates when updating that data. Link `core/url/url.rv` in
the policy suite to construct inconsistent IP records and prefix widths.
Keep valid IPv6 bit checks on the public SDK path in `url_inputs.rv`.

Run `python3 tools/contracts.py stdlib.spatial --stage 2 --cases 2048 --seed 821771 --sdk-coverage --timeout 1200`.
The graph and tensor operations need direct calls inside trials.
The fixed examples in `tests/contracts/stdlib/spatial.rv` alone miss
six entries. Keep the graph inputs and probes integral. For pooling,
multiply both by the window area so every quotient is exact.

Run `python3 tools/contracts.py stdlib.quantized stdlib.tensor_quantized stdlib.transformer stdlib.raster stdlib.raster_png stdlib.raster_qoi --stage 2 --cases 256 --seed 44756 --sdk-coverage --timeout 1200`.
The quantized trials cover row selection, code padding, projection order,
archive ranges and cache limits.
Run `python3 tools/contracts.py stdlib.safetensors stdlib.tensor_quantized --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
In `test_safetensors_file_size` send the header alone. Its declared data
size selects either the file limit or the missing payload error without
allocating hundreds of MiB. The last row in `test_tensor_quantized_chunks`
starts below byte 8,192 and ends above it. Compare its codes and scale
with independent values, including the unused high nibble for odd widths.

Run `python3 tools/contracts.py stdlib.tensor_quantized --stage 2 --from-input 0 --cases 24 --sdk-coverage --timeout 1200`.
The 24 inputs sweep both signs, 4-bit and 8-bit weights, odd padding
and three packed lengths around 8,192 bytes. The scale cases use exact
integer multiples of widened binary32 values. Both remaining propagation
branches in `tensor.quantize` require `from_octets` to reject the
generated byte codes. Keep their byte checks independent of decoding.

Default PNG output is 8-bit RGBA. The explicit `png-rgb` writer verifies every alpha byte, stages opaque RGB in the reserved output buffer and filters into disjoint scratch space before reusing the staging area. The RGB path samples pixel residuals across filtered rows at 16 KiB and above, skipping row filter bytes for selection but weighting them when constructing codes. For RGB Paeth rows, keep the left and diagonal components in two three-element arrays. To catch more distant recurring sequences, check up to 2,048 eight-byte windows using a 128-slot table. Skip constant runs. Check that low-amplitude, uncorrelated color variation keeps literal codes and that motifs spanning several pixels use the match finder. The encoder indexes a fixed array of 286 packed codes directly and detects runs against the previous emitted byte. Keep the first symbol literal, and test 84–89 pixel rows around the 258-byte run limit. It can use a bounded dynamic Huffman tree for residuals and distance-one runs, falling back to the shared DEFLATE writer for noise, repeated non-run sequences at distances three, six or one row, excessive depth or expansion. In `test_raster_png`, check the color type, partial alpha rejection, 63–65 rows at 256 bytes per row, mixed and low-noise gradients, repeated RGB patterns, a narrow solid image and noise at the sampling-alignment boundary.
The four-byte repeat sample in `core/raster/raster_png_write.rv` rejects adjacent runs first, reusing the sampled byte for its fast check. This avoids candidate word reads on solid runs at the cost of one adjacent-byte read on noisy nonmatches.
The eight-byte sample stores earlier positions so visiting the same position twice cannot count as a match. Filtered bytes of 0, 1 and 255 often coincide on smooth gradients. For a window containing only these values, confirm a second eight-byte match immediately after the first, checking both bounds. See the 171 × 65 binary-color case, narrow 33 × 164 input and repeated 11 × 11 motif in `tests/contracts/stdlib/raster.rv`. Run `python3 tools/contracts.py stdlib.raster --stage 2 --cases 256`.
Run `python3 tests/stages/raster_filters.py` for independent zlib readback
of both RGB and RGBA, including single-column and single-row RGB images,
a 129 × 103 dynamic gradient, a 1 × 16,384 solid image and a 336 × 480 checkerboard.
Build the indexed, interlaced and 16-bit inputs independently to reach
`_channel`, `_octet` and `_png_pixel` in `core/raster/raster_png_blocks.rv`.
Keep dimensions fixed during QOI payload mutation so the oracle can
require exactly four output bytes for each declared pixel.

Run `python3 tools/contracts.py stdlib.raster stdlib.raster_ico --stage 2 --cases 256 --seed 209036 --sdk-coverage --timeout 1200`.
Run `python3 tools/contracts.py stdlib.texture_planes stdlib.raster_png lantern.textures lantern.models --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
Keep the thin adapter in `tests/contracts/texture_fixture.rv` for the
three installed image methods unavailable to RustV callers. The trial
in `stdlib/texture_planes.rv` computes expected pixels in RustV. Include
transparent edits and edits that restore opacity. Use a child process
for rejected PPM files because the loader terminates on invalid data.

Run `python3 tools/contracts.py stdlib.raster_gif stdlib.raster_pnm stdlib.raster_tiff stdlib.raster_jpeg stdlib.raster_webp stdlib.raster_vp8 --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
In `test_jpeg_scans`, a marker inside a length-delimited comment is
part of its payload. Compare the decoded samples with the reference
shades and reject a short comment. In `test_vp8`, preserve RGB when
substituting a raw alpha plane. Use a separate reference canvas in
`test_vp8_frame` so that duration and loop count cannot affect the
first visible frame.

Run `python3 tools/contracts.py stdlib.raster stdlib.raster_jpeg stdlib.raster_png stdlib.raster_qoi stdlib.raster_svg_input --stage 2 --cases 192 --seed 1292137 --sdk-coverage --timeout 1200`
for the Test Lab raster checks. In `test_raster_nearest_centers`, maintain
both a tie at 26 to 11 and the near miss at 16,383 to 16,384. These
caught opposite rounding errors. Check source bytes after filtering
and reject overlarge intermediate and final images separately.

BMP input and output go through the public raster API. Include both
paths to measure `_bmp_decode` and `_bmp_encode` in `core/sdl/sdl_image.rv`.
Inspect the file bytes before decoding to distinguish errors that
cancel each other on a round trip.

Run `python3 tools/contracts.py stdlib.qr_payload --stage 2 --from-input 0 --cases 4096`.
In `test_qr_mixed_payload`, pack segments by hand so an encoder cannot
hide a decoder error by changing the segment layout. The decoder consumes
ECI designators and preserves the original bytes. Use versions on each
side of 9/10 and 26/27, where the count widths change. In
`test_qr_bit_ranges`, compare reads against a list of individual bits,
including zero-width reads at and past the end.

Run `python3 tools/contracts.py stdlib.qr --stage 1 --cases 128 --seed 923670 --sdk-coverage --timeout 1200`.
Run `python3 tools/contracts.py stdlib.qr --stage 2 --from-input 0 --cases 48 --sdk-coverage --timeout 1200`.
In `test_qr_version_fields`, octets above the Kanji lead ranges select
byte mode. The first 16 inputs use the smallest payload per version and
level, the next 16 use the largest, and the last 16 sample that interval.
Use independent version words for both 3×6 fields, starting at version 7.
Replay `0` for version 32. Its 26-module pitch yields centers at 6, 34,
60, 86, 112 and 138. Skip the three finder corners and check all 25 cells
of every remaining pattern. The trial samples version 32 once per 61 input values
because large symbol placement is expensive.

The [graphics and geometry run](../docs/contract-tests.md#review-graphics-and-geometry-together)
covers all ten modules with a single report. In `test_algorithm_repeated_splits`
put the next maximum at the pivot index and check that low ranks survive
the selection fallback. In `test_atlas_rejects` use a one-pixel sheet
with a 4,096 by 4,096 original frame. A second original pixel exceeds
the extraction budget without requiring a large sheet.

Keep the grid generator in `tests/contracts/stdlib/qr.rv` independent of
`core/qr/qr_project.rv`. It maps pixel centers back to input modules
with integer ratios. Vary both perspective coefficients and compare
the raw bytes, including payloads outside UTF-8.

Run `python3 tools/contracts.py stdlib.raster_farbfeld stdlib.raster_ico stdlib.raster_hdr --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
Keep both `raster.decode` and `raster.decode_as` in each case. The
farbfeld trial builds the 16-bit samples independently, then cuts the
pixel at each byte. Cover the missing final component in Radiance and
a short embedded PNG in the icon reader.

Run `python3 tools/contracts.py stdlib.raster_hdr --stage 2 --from-input 0 --cases 2048 --sdk-coverage --timeout 2400`.
Keep two distinct scanlines in `test_radiance_legacy_axes`. Each low
repeat byte pairs with all eight orientations. Check that a literal
resets the shift and a new row has no previous pixel. In
`test_radiance_plane_packets`, 128 is a literal count and 255 encodes
127 repeats. See `core/raster/raster_hdr.rv`.

Run `python3 tools/contracts.py stdlib.raster_pnm stdlib.raster_tga --stage 1 --cases 256 --seed 857545 --sdk-coverage --timeout 1200`.
Construct black and white samples independently of `_luma`, include
padding bits set on input and require zero padding on output. For TGA,
emit rows by pass to check the inverse row mapping. A palette with two
entries can start at 65534 when indices are 16 bits wide.

Run `python3 tools/contracts.py stdlib.atlas_inputs stdlib.vision_inputs --stage 2 --cases 512 --seed 608441 --sdk-coverage --timeout 1200`.
The [sprite and vision properties](../docs/contract-tests.md#check-sprite-atlases-and-vision-inputs)
check reconstructed pixels and prediction matches. Keep these suites in
the atlas and vision batches so they share the same measured modules.
For tiled inference, use a slot revision to count calls and label output
channels with input and subpixel indices. This catches lost margins and
incorrect offsets even when the final shape is correct.
`test_vision_mixed_scales` uses the entire source grid to check all
three filters without sharing sampling code. Replay `0` for the region,
detection and assignment limits. With 65,536 equal boxes at the pair
limit, each of 512 targets matches early. A 513th target must fail
before ranking. Run `python3 tools/contracts.py stdlib.vision_inputs --stage 2 --cases 256 --seed 1050383 --sdk-coverage --timeout 1200`.

Run `python3 tools/contracts.py stdlib.raster_dds stdlib.raster_gif stdlib.raster_ico stdlib.raster_jpeg stdlib.raster_tiff --stage 2 --cases 512 --seed 740337 --sdk-coverage --timeout 1200`.
The [image trials](../docs/contract-tests.md#check-image-formats) use
known selectors for DDS, exact bin averages for GIF palette reduction
and separate color and mask strides for ICO. In `test_icon_directory_order`,
change the PNG width inside the chosen payload. Changing the directory
width can select a different entry and hide the size mismatch. Run
`python3 tools/contracts.py stdlib.raster_ico --stage 2 --from-input 0 --cases 120 --sdk-coverage --timeout 1200`.
The trials cover the directory, all bitmap lines and delegated bitmap
errors. They do not force an allocation failure in the host encoder.
Compare the same padded
rows under legacy DDS masks and DX10 formats. In GIF, distinguish a
comment that preserves a pending transparency index from a plain text
block that consumes it. Keep the frame smaller than the screen in some
cases so untouched pixels are visible. Run
`python3 tools/contracts.py stdlib.raster_dds stdlib.raster_gif --stage 2 --from-input 0 --cases 128`.
Mutate only the entropy
data in the JPEG restart fixture. Keep the dimensions fixed and check
all accepted edits for the expected grayscale layout. For subsampled
JPEG use the direct RGB fixture in `test_jpeg_sampling_grid`. Constant
DC coefficients give known values across a block edge. Vary the final
row and column without adding a coded unit. The BigTIFF
fixture uses two tiles per plane and a table of 64-bit offsets. A
nonzero high word must never alias an in-range low word.
Run `python3 tools/contracts.py stdlib.raster_jpeg --stage 2 --from-input 0 --cases 256`.
`test_jpeg_predictor_grid` compares all seven predictors against two
tabulated two-by-two squares. Add the same offset to each neighbor and
its prediction. A bias of 512 keeps negative predictions representable
without clipping. In `test_jpeg_predictive_padding` the extra byte after
a one-bit code fits in the decoder's lookahead. After a 16-bit code
it remains in the input. Check both error paths at the restart.
In `test_jpeg_predictive_colors`, build one sample per plane. The
four-bit codes in `jpeg_planes` give the width of the signed difference.
The nine-bit fixture uses a forward transform with nonnegative sums.
Compare ordinary and inverted four-plane ink, use neutral chroma to
isolate black scaling, and check each altered scan header separately.
For an independent check, concatenate the nine-bit four-plane outputs
from `jpeg_planes` and pipe them through
`ffmpeg -f mjpeg -i pipe:0 -f rawvideo -pix_fmt rgba pipe:1`.
All four bytes matched the source samples in a 512-pixel check.

In `test_tiff_partial_blocks`, a grayscale JPEG has four blocks
with zero DC differences. The expected intensity is 128, or 127 with
white at zero. Replay `0` for an 8,192 × 4,097 RGBA16 block that
exceeds the native scratch limit by 64 KiB.
`test_tiff_tile_budgets` uses empty ranges and uncompressed tiles. At
268,435,456 padded pixels the reader should reach block validation. A
one-pixel decrease in tile width adds a column. After both counts are
updated the reader should reject the padding before checking any range.
Run `python3 tools/contracts.py stdlib.raster_tiff --stage 2 --from-input 0 --cases 72 --sdk-coverage --timeout 1200`
to include every field and layout case in both byte orders.
Run `python3 tools/contracts.py stdlib.raster_tiff --stage 2 --cases 512 --seed 1036981 --sdk-coverage --timeout 1200`.

Run `python3 tools/contracts.py stdlib.raster_webp stdlib.raster_vp8 --stage 2 --seed 275891 --cases 256 --sdk-coverage --timeout 1200`.
In `test_webp_predictor_modes`, the 3 × 3 input uses one prediction
block and a constant RGBA residual of (51, 83, 170, 0). The expected
pixels are the raster bytes from `dwebp -pam`. Keep the last column to
exercise top-right substitution. In `test_vp8_partition_edits` preserve
the key frame header so every accepted edit has a known output size.

Run `python3 tools/contracts.py stdlib.raster_exr stdlib.raster_piz stdlib.raster_dwa --stage 2 --seed 567456 --cases 256 --sdk-coverage --timeout 1200`.
The [OpenEXR tests](../tests/contracts/stdlib/raster_exr.rv) compute half
words from the integer ratio to 255. Input `0` also decodes a PIZ plane
with all 65,536 symbols and a final unpaired row. For the four compressed
reference images, compare OpenEXR 3.1.11 samples in RGBA order after
clamping to [0, 1] and rounding to the nearest byte. The checked-in
DWA values retain the lossy differences between adjacent samples.

In `test_avif_reference_frames`, multiples of eight normally select a tiled
reference. Keep its encoded bytes in the case so a generated run can
exercise `_av_measure` without encoding four million pixels on each
visit. The color tiles contain 722 and 654 bytes, the alpha tiles 347
and 319. Exclude the four-byte size field from the tile checksums.
Inputs 2048 and 2049 select 2048 × 2049 opaque and translucent images.
Their color payloads match byte for byte. The second also has alpha
payloads of 351 and 323 bytes. GdkPixbuf decoded every pixel of all
three references to the original RGBA values.

Run `python3 tools/contracts.py stdlib.raster_avif --stage 2 --replay 0 --timeout 1200`
for the 2,049 × 2,048 sizing pass. The [AVIF test](../tests/contracts/stdlib/raster_avif.rv)
compares the encoded size and CRC with files decoded independently.
Before changing a reference, decode the new file with an external reader
such as GdkPixbuf with AVIF support. Compare each row with the input
RGBA bytes, adding opaque alpha for RGB and skipping row padding. An
encoder change can preserve the pixels while changing the checksum.

Run `python3 tools/contracts.py stdlib.raster_svg_geometry --stage 2 --sdk-coverage --cases 96 --seed 1383137 --timeout 2400`.
For `test_svg_object_patterns`, draw the same SVG into a 16 by 8
Chromium canvas and compare `getImageData` with the integer grid.
All 128 combinations of the two patterns, four origins, two shifts and
eight tile shapes agreed. In `test_svg_pattern_limits`, keep all
intermediate tiles at one pixel. At layer 11, 753 by 8,102 exceeds the
remaining share of the 256 MiB surface budget by one pixel.

Run `python3 tools/contracts.py stdlib.raster_svg_geometry --stage 2 --from-input 0 --cases 216 --sdk-coverage --timeout 1200`
for `test_svg_viewbox_grid` and `test_svg_dash_limits`. This reaches
every line and outcome in `_sv_fit` and `_sv_dashes`. The cell and
stroke expectations also agreed with a Chromium canvas on 950 grids
without `defer` and 252 strokes. For the grids use both orientations,
each origin from 0 to 4 on each axis, nine alignments for each of
`meet` and `slice`, and one `none` per origin. Try every offset for
steps 1 to 3. Treat the 1,025-entry fallback as a RustV limit.
The same command exercises `test_svg_arc_scaling` and `test_svg_mask_regions`.
Use a 16 by 8 Chromium canvas to check the expectations. Both flag
values, both sweep directions, radii 2 and 3, each fitting horizontal
center and rows 2 through 6 gave 280 matching half ellipses. For the
masks, each of 45 origins times eight unit and offset choices gave
the expected pixel rectangle, including the unchanged shape with
references to the wrong element types.
In `test_svg_mask_depth`, each mask uses two layers. Six reach the
12-layer allowance and the seventh returns
`SVG surface limit exceeded`. A zero radius and `1e-200` take distinct
fallback paths in `_sv_arc`. Close each path one row below its chord
to check the resulting line against a rectangle.

Run `python3 tools/contracts.py stdlib.raster_svg --stage 2 --seed 1643137 --cases 256 --sdk-coverage` on each stage.
Keep the generated SVG scenes first in each case. Starting the decoder
in a fixed example can move `Driver.run` outside the measured inputs.
Use integer edges and pixel-aligned strokes so every sample is either
inside or outside the shape. For offsets in `test_svg_filter_inputs`,
compare shifted coordinates on the same positive scale to avoid an
unsigned subtraction at the top and left of the viewport.

Run `python3 tools/contracts.py stdlib.raster_svg stdlib.raster_svg_input stdlib.raster_svg_geometry stdlib.raster_svg_filters stdlib.raster_svg_pixels --stage 2 --seed 734515 --cases 256 --sdk-coverage --timeout 1200`.
Run `python3 tools/contracts.py stdlib.raster_svg_filters stdlib.raster_svg_geometry stdlib.raster_jpeg stdlib.raster_webp stdlib.raster_vp8 --stage 2 --seed 1335137 --cases 256 --sdk-coverage --timeout 1200`.
In `test_svg_filter_color_matrix`, compare scaled integer channel values,
allowing either neighbor at an exact half. In `test_jpeg_scan_count`,
eight scans for each of 64 coefficients fill the budget. Omit the final
refinement of a different coefficient before checking the legal case.
The VP8 stripes in `tests/contracts/stdlib/raster_vp8.rv` use libwebp
1.5.0 at quality 60, method 2, low memory, one segment and partition
exponents 1, 2 and 3. Encode RGB rows with all channels equal to
`13+(y/16*83)%230` using integer division. Check the decoded values with
`WebPDecodeRGBA`. Cut the size table one byte short without shortening
the backing bytes.

In `test_svg_named_colors`, input zero draws all 148 entries from
`color.named()` through the SVG byte parser. The next two pixels test an invalid
suffix and an invalid first letter without changing the name length.
Both must inherit the parent fill.
In `test_svg_paint_order_and_alpha`, use solid primary colors so the
alpha channel can be tested independently at the center of a stroke,
fill, gradient or flood. `test_svg_stroke_units_and_markers` checks
scaled and fixed stroke widths. `test_svg_visibility_and_masks` uses a
black mask to distinguish opacity from luminance.
[Input trials](../tests/contracts/stdlib/raster_svg_input.rv) distinguish
IDs ending in a decoded character from IDs ending in whitespace. XML
forbids NUL, so the parser can use it as padding and shorten only the
decoded spans. [Filter trials](../tests/contracts/stdlib/raster_svg_filters.rv)
scan each clipped half-open window directly. Clip its ends independently
or large radii will miss pixels near the opposite edge. Browser kernels
can differ by a pixel at small radii. The pixel suite links unmodified
declarations through `FRAGMENTS` to check control points, premultiplied
bytes and out-of-range channel indices separately from image decoding.
Run `python3 tools/contracts.py stdlib.raster_svg_filters --stage 2 --from-draw 0 --cases 128 --seed 1489137 --sdk-coverage --timeout 1200`.
The reference values in `test_svg_filter_gamma` round the linear channel
to a byte before taking its complement. Compare conversion at the last
pass with conversion before a following offset. `test_svg_filter_local_units`
uses rectangles with even widths and heights so half-unit offsets and
subregions have exact pixel boundaries.

Keep the delimiter offset from `_sv_part` when trimming a transform name
or local URL. A space before the delimiter must not shift the next token.

Run `python3 tools/contracts.py stdlib.arduino stdlib.arduino_math stdlib.arduino_compile --stage 2 --cases 256 --seed 1181137 --sdk-coverage --timeout 1200`.
`stdlib.arduino_compile` in `tools/contracts.py` shares the Arduino
inventory. In `tests/contracts/stdlib/arduino_compile.rv`, vary padding
and compare the full diagnostic. Both missing patterns and overlapping
ranges can report a different column than the value that revealed the
problem. In `arduino_math.rv`, the record fixture permits only calls
to the first helper after the 11-word startup code. Count the live
return addresses in the stack budget and check each byte of SRAM.

Run `python3 tools/contracts.py stdlib.arduino_math --stage 2 --cases 256 --seed 1642137 --sdk-coverage --timeout 1200`.
In `test_avr_compound_assignments` and `test_avr_indexed_update`,
trace the address and value of every byte written by the generated
instructions and distinguish a halt from a return. Keep the expected
word offsets independent of the AVR Z register. In `test_avr_array_slots`,
compare a constant index with a computed one and check the message and
column for each of ten rejected assignments or reads.
The clock trials in `test_board_clock_plan` reserve an increasing prefix
of PWM pins in statements after the conflict. Recompile with the suggested
pin and check the exact remaining list. In `test_board_bus_plan`, SDA and
SCL alias A4 and A5 on the smaller profiles. Keep separate Mega results.
In `test_board_serial_plan`, the first serial call reserves D0 and D1.
A GPIO input conflicts with that reservation. A read does not. Check
the exact source site after a second serial call and the analog alias
of the last digital pin. The clock test also checks error order when a
later pin exceeds the board limit. The planner scans those later calls
to find alternatives before validating their arguments.
Run `python3 tools/contracts.py stdlib.arduino_compile --stage 2 --from-input 0 --cases 60`
for every PWM assignment. The low two bits select a board. The quotient
selects its pin from an independent table. Check both conflicts when a
pull-up and a digital write are followed by PWM.
Run `python3 tools/contracts.py stdlib.arduino_compile --stage 2 --cases 128 --seed 1472137 --sdk-coverage --timeout 1200`.
Use `make check-arduino` for separate QEMU comparisons.

Run `python3 tools/contracts.py stdlib.arduino_settings --from-input 0 --cases 25 --sdk-coverage --timeout 600`
to interrupt every update in `core/arduino/avr_settings.rv`. The native
SDK embeds that file as text. Keep all nine helpers in `TARGET_SOURCES`
for partial runs and preserve their line numbers in `FRAGMENTS`. Only
the three board intrinsics come from the test. The EEPROM image tracks
the byte to damage and the number of attempted updates. Each byte needs
a separate commit, so `eeprom_directory` uses a private directory under
`/dev/shm` on Linux when available and the batch directory otherwise.
Check both attribution and fallback with `python3 tests/contract_runner.py`.

In `tests/contracts/stdlib/arduino.rv`, a full token buffer still
reaches syntax checking. One extra token must hit the size limit
first. Replay 0, 1 and 2 for the expensive boundary checks.
Run `python3 tools/contracts.py stdlib.arduino --stage 2 --seed 1643137 --cases 256 --sdk-coverage --timeout 1800`.
In `test_arduino_reset_and_stack`, count the initial cycle call in
addition to each generated nested call. Mega2560 stores three bytes
per return address. The smaller boards store two. Decode both stack
pointer bytes before comparing the high and low register writes.
The test interpreter in `arduino_math.rv` handles SBRC followed
by LDI for a status bit and COM for a byte complement. Check the
data register read count as well as the returned value.

Run `python3 tools/contracts.py stdlib.arduino_math stdlib.sensors stdlib.modbus stdlib.devices stdlib.firmware --stage 2 --seed 1643137 --cases 256 --sdk-coverage --timeout 1800`.
In `test_sensors_raw_channel_limits`, keep T2 at 16,384 and T3 at zero.
Each step in T1 then shifts the zero point by exactly 16 raw counts.
Vary T1 separately from the pressure and temperature registers. In
`test_avr_pattern_errors` compare a partition of all u16 values with a
one-value gap and an unreachable arm. Keep the four-byte alignment in
`test_firmware_round_trips` so both formats reach address 0xffffffff.

For [the device checks](../docs/contract-tests.md#check-device-signals),
include `sensor_trace`, `mqtt_session`, `arduino_compile`, `arduino_math`
and `arduino_settings`.
In `test_mqtt_backpressure` keep the full queue for comparison after
releasing one identifier. Verify exactly one slot opens. Reject missing
endpoints and duplicate joints. Check that a step beyond a quarter
second leaves the previous physics world unchanged. Compare the emitted
AVR flash length before and after adding serial output while keeping
the stack and RAM budgets fixed.

Run `python3 tools/contracts.py stdlib.modbus stdlib.arduino stdlib.arduino_math --stage 2 --cases 512 --seed 239551 --sdk-coverage --timeout 1200`.
`test_modbus_atomic_writes` compares every table after a masked or combined
operation. Use the bit-by-bit checksum and split silence intervals in
`test_modbus_serial_gaps` to test partial input and recovery. The zero
input combines both TCP read caps, then exceeds each independently.
`test_avr_modbus_checksum` runs the emitted loop through `avr_result`.
`test_arduino_generated_formats` checks the actual USART0 register bytes.

Run `python3 tools/contracts.py stdlib.sensors --stage 2 --replay 8082603314235940354`
for a pressure pair starting at 0x7ffff and replay 91591 for 0x80000.
The latter raw count marks a skipped channel. Compare the nearest
actual readings on each side and check the missing value separately.
Keep the independent linear calibration and recompute the scratchpad
CRC before testing a bad DS18B20 configuration or temperature.

Keep the SHT4x clipping thresholds in integer counts until the final
comparison in `test_sensors_word_limits`. In `test_sensors_wire_limits`,
the complement of an eight-bit alarm represents minus one minus its
signed value. Use `--from-input 0 --cases 256` with `stdlib.sensors`
to cover every code. `test_sensors_bank_limits` varies register 0xa0
and checks that both devices agree on the shared channels.

Run `python3 tools/contracts.py stdlib.csv_columns --stage 2 --from-input 0 --cases 192 --sdk-coverage`.
`instrument_native` keeps const functions in the inventory and leaves
them usable in constant expressions. In `tools/contract_adapters.py`,
`runtime_column` extracts the lowered record and constructor from
`stdlib/modules/csv/csv_typed.rv`. Only the isolated runtime copy loses
the const qualifier and receives an entry probe. Keep the static schema
in the same test to catch regressions during compilation.

Run `python3 tools/contracts.py stdlib.csv_cursor stdlib.csv_records --stage 2 --cases 256 --seed 1395137 --sdk-coverage --timeout 2400`.
The `csv_cursor` suite links the parser, controls and cursor fragments
from `core/csv` to supply failed refills deterministically. Keep the file
adapter and typed layouts in the public tests. Replay 0 charges 32 bytes
per field at the 64 MiB lookup limit. Replay 1 charges one byte per field
at the 4 MiB batch limit. Count callbacks to catch an extra read even
when the returned rows are correct. `test_csv_typed_cursor` checks the
cached record layout through two handles to one file reader.

Run `python3 tools/contracts.py stdlib.csv stdlib.csv_records --stage 2 --seed 48167 --cases 1024 --timeout 1200 --sdk-coverage`.
The second suite checks integer widths, alias and default handling,
invalid UTF-8 and exact field diagnostics. Compare generated escape
sequences byte for byte in memory and on disk. Replays 0, 1 and 2 put
the record end one byte below, at and above a 16 KiB block boundary.
Keep the two-row case in `tests/programs/formats/csv_bytes.rv` for browser coverage.
Replay 0 also writes past the staging buffer before a width error.
Every alias must close without publishing the incomplete file.

Run `python3 tools/contracts.py stdlib.csv_records stdlib.text_decimal --stage 2 --cases 256 --seed 1636137 --sdk-coverage --timeout 1200`.
In `test_csv_buffered_index_output`, derive the second offset from the
prefix plus 15 bytes, independently of the encoder. Compare both offsets
and the row count as three big-endian words. In `test_text_decimal_precision`,
pass `text.byte_len` as a callback too. A direct call can lower to an
intrinsic and leave the SDK function untested.

Run `python3 tools/contracts.py stdlib.mqtt_session stdlib.parquet_nested stdlib.crypto stdlib.vault --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
Keep the fresh send and receive controls in the MQTT queue tests.
They distinguish rejection at the session limit from an invalid packet.
Build the nested Parquet fixtures within the input loop. Check the
provider's returned key length on each draw before the round trip.

Run `python3 tools/contracts.py stdlib.mqtt stdlib.mqtt_session --stage 2 --seed 231772 --cases 512 --sdk-coverage`.
The packet tests build independent length prefixes and use 16 filters
to reach a one-MiB body. The limit on 4,096 completed packets applies
to one call to `feed`, including any packet started on a previous read.
Map the extra suite to `mqtt` in `tools/contracts.py`. Prepare full
queues before the trials. Reuse the immutable client in each trial,
then check that releases change only the requested direction. The 8 MiB
limit counts topic and payload bytes, excluding lengths and identifiers.
Use `test_mqtt_identifier_rollover` to reach the final wire identifier
through public calls. Prepare the first 65,534 requests once and retain
only identifier 1. In `test_mqtt_edited_publication`, keep the input
packet separate from its edited copy. The former implementation would
deliver an edited QoS 3 packet or accept more than 1 MiB of body data.
In `test_mqtt_partial_packets`, a QoS 1 publication with a one-byte
topic has five bytes before the payload in the remaining length.
Keep split points inside the frame. Use a fresh decoder for the
one-byte-short limit. In `test_mqtt_client_lifecycle`, the final
UNSUBSCRIBE sets the time for the next ping. Receiving its reply
one millisecond later must leave that deadline unchanged.
Run `python3 tools/contracts.py stdlib.mqtt stdlib.mqtt_session --stage 2 --cases 256 --seed 1093139 --sdk-coverage --timeout 1200`.

Run `python3 tools/contracts.py stdlib.docopt --stage 2 --seed 673257 --cases 1024 --sdk-coverage`.
Use full edit-distance rows on short Unicode names in the tests so the
oracle is independent of the five-cell band in `core/docopt/docopt.rv`.
The repeated optional group tests rely on duplicate positions being
discarded even when an alternative consumes no input.

Run `python3 tools/contracts.py stdlib.ui stdlib.ui_view --stage 2 --seed 318629 --cases 1024`
for wheel transfer, page movement, capture and clipping. Keep `ui_view`
mapped to `ui`. Replay `255` for a slider that extends left of the
screen. A captured pointer at screen zero can still be inside the
original track. Calculate its local pixel before applying insets.
Run `python3 tools/contracts.py stdlib.ui stdlib.strokes --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
In `test_ui_nested_clip_and_capture` the cropped slider begins six
units left of the screen. Releasing at screen zero gives value six.
In `test_ui_pane_navigation`, moving `strip` to (0, 0) hides `site`.
Type into the focused field, replace the panel and check both windows.
The hit at (84, 132) alone cannot verify the two scroll offsets.
Keep the diagonal stroke’s odd tick span to check half-tick rounding.

Run `python3 tools/contracts.py stdlib.ui --stage 2 --from-input 0 --cases 342 --sdk-coverage --timeout 1200`
for `test_ui_menu_tab_order`. There are 171 anchor heights and the
second pass reverses the direction of Tab at each height. At y=90
both sides fit four 20-pixel rows and the menu opens below. Compare
Escape and both Tab directions with a plain release from the same
capture. The right edge is outside the menu even if it is on screen.

Run `python3 tools/contracts.py stdlib.datagrid stdlib.ui_canvas --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
In `test_canvas_fit_and_resize`, the final pixel can be larger than
the viewport. Check its visible corner and compare End with the
maximum offset separately. Keep the one-pixel header in the rejection
cases in `test_table_geometry`. Valid rows need at least two pixels.
Use `test_table_scrollbar` for counts near the maximum integer so the
test checks the thumb without materializing rows.

Run `python3 tools/contracts.py stdlib.ui_canvas --stage 2 --seed 428651 --cases 2048`.
Keep `fit_canvas`, `canvas_center` and `canvas_resize` in generated trials.
An aspect-preserving fit fills one axis. Subtract one from the projected
dimension that rounded up before cross-multiplying to bound the error.
Use odd windows at unit scale to test center preservation without rounding.
For `canvas_step`, `canvas_zoom` and `split_step` run
`python3 tools/contracts.py stdlib.ui_canvas --stage 2 --seed 1196137 --cases 1024 --sdk-coverage --timeout 1200`.
Check shifted arrows with single-pixel steps and compare both pane
orientations after each key. At scale 1/d only multiples of d remain
visible. Keep the chosen pixel far enough from both edges to avoid
confusing scroll clamping with zoom rounding.

In `test_webapp_json_limits` use distinct status codes for the
sixteen allowed variants and the extra one. A duplicate could mask
the count check. In `test_webapp_coding_weights` the extra coding
is deliberately outside the offer list so malformed weights still
have to be rejected before selecting an encoding.
Run `python3 tools/contracts.py stdlib.webapp stdlib.webapp_service --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.

Run `python3 tools/contracts.py stdlib.webapp_service stdlib.http_service --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
`test_http_service_documents` sends the invalid controls on the first
selected input. Use `trial_inputs()?[0]` so a replay or a run starting
midstream still sends them. Each draw gets a fresh listener and group.

Run `python3 tools/contracts.py stdlib.webapp_service --stage 2 --seed 1441137 --cases 96 --sdk-coverage --timeout 1200`.
`test_webapp_service_binding` compares typed arguments and requests in both
directions. Keep the 8,192-byte query in input zero. Check raw and
encoded number signs on all draws. `test_webapp_service_declarations`
uses the same path across methods and counts UTF-8 bytes before
escaping an OpenAPI title or version. Build the request and response
schemas during trials in `test_webapp_documents`. Constructing them only
in setup can pass every assertion while missing the reviewed calls.
Run `python3 tools/contracts.py stdlib.webapp_service stdlib.http_service --stage 2 --cases 256 --sdk-coverage --timeout 1800 --report build/contracts/service.json`
and `build/contracts/test-lab --verify-suites stdlib.webapp_service stdlib.http_service build/contracts/service.json`.

In `test_ui_candidate` use a new panel for each trial. A changed
draft must invalidate the candidate, while hovering over a different
field must allow the original edit. Keep the press and resize inside
`test_ui_display_reflow` to check capture on the generated inputs.
Run `python3 tools/contracts.py stdlib.ui_input --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.

Run `python3 tools/contracts.py stdlib.ui_input stdlib.https --stage 2 --seed 1393137 --from-draw 0 --cases 96 --sdk-coverage --timeout 1200`.
`test_ui_control_edges` constructs the panel inside each trial so both
the schema and the hit tests use the generated geometry. In
`test_https_rotate`, a failed handshake counts against the server's
connection limit. Reserve the fourth connection only on draws that
request a missing route after the replacement.

Run the [combined web checks](../docs/contract-tests.md#check-pending-edits-and-typed-requests)
to verify `datagrid`, `forms`, `html`, `ui`, `webapp`, `http` and `http_stream`.
Include the HTTP content, store and tus suites for the stream module.
Keep the second editor at the same revision in `test_grid_drafts` so a
revision-only comparison fails. `test_webapp_client_boundaries` exercises
both sides of the 80-byte limit after escaping. The service header case
uses a loopback listener, while rejected origins require no resolution.

Run `python3 tools/contracts.py stdlib.datagrid_edits stdlib.ui_view --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
In `test_grid_drafts` keep one header and four visible rows. Derive the
largest first row from the total minus four before adding the window
height. In `test_ui_view_enable`, shift the two buttons and the viewport
together so the same pointer coordinate targets both controls.

Run `python3 tools/contracts.py stdlib.datagrid stdlib.json --stage 2 --cases 2048 --seed 18446744073709551615`
for virtual rows and table events. Keep row counts independent of
allocation. A one-row view may end at the maximum coordinate. Only its
visible cells accept hits. The 257th column is invalid even if it fits.

Run `python3 tools/contracts.py stdlib.layout --seed 3011534 --cases 16384`
for track allocation, pixel clipping and the exact grid and visible row
limits. Replay `0` includes an 11 by 12 image in a 10 by 10 box. A
truncated height of 10 can still exceed the box before rounding. In
`core/layout/layout.rv`, use the height when the computed height ties the limit.

Run `python3 tools/contracts.py stdlib.tween --seed 4484465 --cases 65536`
for constant lines, polynomial references, keyframe boundaries, motion
and easing curves. Transcendental easing functions evaluate in binary64
and narrow once for consistency with the browser worker. Run
`python3 tools/build_docs.py` and `node tests/browser/docs_api.cjs`
after changing an example or the worker.
Replay input `0` includes the maximum finite extrapolation in either
direction. At that scale even binary64 rounds `1 - t` to `-t`, so
`core/tween/tween.rv` returns the common finite endpoint directly.

For the reviewed model and statistics checks, run the suites in
[the contract guide](../docs/contract-tests.md#review-model-and-statistics-checks).
In `test_autodiff_graph_limits`, repeated inputs count separately toward
both the 256-edge limit and the derivative. Keep the 255-byte name constant
in size while varying the mix of ASCII and two-byte characters. In
`test_autodiff_mask_and_detach`, the duplicated path doubles the output,
but only the attached path contributes to the input gradient. Powers of
two make the expected scales exact even just below probability one.
Run `python3 tools/contracts.py stdlib.spatial stdlib.atlas --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
Construct each autodiff graph inside the trial. Check grouped channels
against the source coefficients and the transpose against pair sums.
Use integer inputs for exact quarter means and gradients. In
`test_atlas_balanced` constrain both packers to a square that fits four
tiles exactly, then remove one column. Compare extracted sprites with
the original bytes even if the packing order changes.

In `test_autodiff_parameter_budget`, reuse a 4,096-element tensor for
all 4,096 names and both moments. The optimizer must count the entries
separately. Increasing the first row by one crosses the total budget.
`python3 tools/contracts.py stdlib.autodiff stdlib.spatial --stage 2 --from-input 0 --cases 64 --sdk-coverage --timeout 1200`
also runs the generated spatial checks for the five image operations
that `stdlib.autodiff` exercises only in fixed examples.

`test_depthwise_filters` in `tests/contracts/stdlib/image_models.rv`
creates two input names and a result name with 254 shared bytes. Retain
the last byte through forward and backward passes. Run `python3 tools/contracts.py stdlib.image_models --stage 2 --from-input 0 --cases 85`
to vary the number of three-byte characters from zero to 84.

For gradients and model files, run
`python3 tools/contracts.py stdlib.autodiff stdlib.safetensors --seed 49204 --cases 1024`.
The clipping reference uses a 3-4-5 triangle. Compute rounding inputs from
binary64 bits so a binary32 conversion cannot erase midpoint neighbors.
Run `python3 tools/contracts.py stdlib.safetensors --stage 2 --seed 844991 --cases 256 --sdk-coverage --timeout 1200`.
The capacity cases use zero-length tensors for the directory and check
the declared 256 MiB data cap with an absent payload. The exact cap must
reach the missing-data check. One extra byte fails the range check first.
Use real metadata strings to check their size after JSON escaping.

Run `python3 tools/contracts.py stdlib.devices --stage 2 --cases 1024 --seed 967973`.
Generate encoder inputs as two Gray code lines and count physical
edges independently in `tests/contracts/stdlib/devices.rv`. Opposite
phases discard an incomplete step. Check the calibration search with
alternating slopes of 3 and −3. Keep each tick interval below half a
cycle when checking the saturation of the total press duration.

Run
`python3 tools/contracts.py stdlib.physics --seed 30981 --cases 512`
for world capacity, contact, clock and query checks. The clock oracle
uses exact multiples of 1/1024 second for integer ticks and remainders.
Run `python3 tools/contracts.py stdlib.physics --stage 2 --cases 256 --seed 1080129 --sdk-coverage --timeout 1200`.
In `test_physics_capacity` reserve bodies 0 and 1 for the original
joints. Remove a different body before attaching the replacement.
After disconnecting one old joint and attaching a new one, removing
the replacement should leave exactly 4,095 joints. Keep the original
world intact across draws. In `test_physics_rejections`, retry the
valid operations on the original state after rejecting a nonfinite
coordinate or material property.
In `test_physics_tick_limits`, keep the large worlds on replays 0 to 2.
The first scene has 1,448 × 1,447 / 2 + 948 horizontal comparisons.
A moving group of 128 sensors meets 64 stations per gate in the other
two scenes. Crossing both gates gives 4 × 8,192 events. The extra pair
meets on the final substep so the event cap can fail independently of
the simultaneous contact cap.
In `test_physics_integrated_limits`, use a 64 Hz clock with gravity 64
so a step changes the velocity by exactly one unit. Reuse the saved
half tick after a failed step. The disc centers differ by 6 and 8 along
the two axes at tangency. Moving one by another 1/8 must clear contact.

In `test_physics_corner_casts`, use a 3-4-5 triangle for both the
surface normal and the travel fraction. A square expansion of the box
would incorrectly hit on the shorter cast. Keep the clipped edges
on a binary grid. The rotated square uses sine 3/5 and cosine 4/5,
so its lowest vertex is 7/5 below the center and 1/5 to one side.
Check the contact in both orders against these coordinates.

Run `python3 tools/contracts.py stdlib.layout stdlib.navigation --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
In `test_navigation_shortest_paths`, add the costs of entering the
cells in a one-row map. Exclude the starting cell and test a budget
one below the sum. In `test_layout_scrolling`, map pixels to rows by
adding the scroll offset before dividing by the row height. Include
the first pixel beyond the viewport.

Run `python3 tools/contracts.py stdlib.navigation --stage 2 --seed 1108117 --cases 512 --sdk-coverage --timeout 1200`.
In `test_navigation_sight_lines`, keep `navigation_touches` independent
of the stepping algorithm in `core/navigation/navigation.rv`. Test overlaps on
both grid axes and project the
unit square onto the ray normal using doubled integer distances. Check
`first_wall`, `line_clear` in both directions and the entire `visible`
mask. Keep the million-cell inputs in `test_navigation_bounds` on replay 0.

Run `python3 tools/contracts.py stdlib.platform stdlib.archive --stage 2 --cases 256 --seed 970312 --sdk-coverage --timeout 1200`.
The `archive` fragment in `tools/contracts.py` includes the GNU tar
record builder from `core/archive/archive.rv`. The platform fixture supplies
only zeroed fields and padding of up to 512 bytes. Test binary sizes
through the header alone to avoid allocating the payload. The regular
archive suite still exercises the host writer and staged publication.
A child path below a regular file must leave the original bytes intact.

Run `python3 tools/contracts.py stdlib.platform stdlib.windows_arguments --seed 9381 --cases 128`
for the Windows wildcard and UTF-16 checks. Supply paths from the fixture
so the same ordered substitutions run on every host.
Run `python3 tools/contracts.py stdlib.windows_arguments --stage 2 --cases 128 --seed 934100 --sdk-coverage`
to check `_shortcut_description` and `_shortcut_args` during input trials.
Each field adds two quotes plus a separator or final NUL. Quoting
may at most double the input units before that overhead.

The compiler suites
pass all frontend files to `rustv test --lcov`. Only lines inside
`compiler/` count toward the reported execution totals. Test the driver
separately with the randomized frontend checks above.

Run `python3 tools/contracts.py stdlib.stats stdlib.stats_inputs stdlib.stats_series stdlib.stats_columns --stage 2 --from-draw 0 --seed 171114 --cases 1024`
for sample, population and table limits. Keep the three extra suites mapped to `stats`
in `tools/contracts.py` so direct references count. Compute variance from
integer offsets before adding a large origin, which can round the mean.
Double equal-key histograms to test the last two row counts in constant
space per snapshot. Keep median tracking off for these large counts.
For small `core/stats/stats_fields.rv` examples, store half units with a bias of
20 and derive population variance from unordered pair distances. Check
both direct updates and merges. A numeric overflow must stop a numerical
summary but must leave the raw byte extrema available for later text.
Run `python3 tools/contracts.py stdlib.stats_columns --stage 2 --cases 256 --seed 1331137 --sdk-coverage --timeout 1200`
on a host with at least two available CPUs to reach the parallel path in
`core/stats/stats_table.rv`. The five selections in `test_stats_worker_batches`
leave a final batch of one at width two. Compare the error with a serial
read of the same table. One CPU exercises the serial fallback.

Run `python3 tools/contracts.py language.ranges language.formatting --stage 2 --seed 3482130 --cases 2048`
for endpoint order, inclusive maxima and formatted output. Reference
sequences use a known span before narrowing. Never advance beyond the last
value. For percentages, the largest numerator is 65535 so its product
with 100 and division by eight stay exact in both float widths. Check
evaluation order with slot revisions even if the field value repeats.

Run `python3 tools/contracts.py compiler.constants --stage 2 --from-input 0 --cases 70`.
Include both the literal and a named value at the depth limit. The
binding uses one level. Check the first rejected token against the
second file's coordinates. Compare floating limits by bits so losing
the sign on underflow fails the trial.

Run `python3 tools/contracts.py compiler.constants language.diagnostics --stage 2 --seed 583512 --cases 128 --timeout 1200`.
`constant_trial` emits forward references to typed constants and compares
the results with runtime arithmetic. Each successful comparison must
short-circuit a division by zero. Keep a live division in the negative
cases and check the exact failing token after the multibyte label.
Reproduce any fixed combination with `--replay` and its index from 0 to 159.

Run `python3 tools/contracts.py compiler.operators compiler.headers compiler.inference compiler.match_coverage --stage 2 --cases 96 --seed 1393137 --from-draw 0`.
In `compiler/expressions.rv`, one step uses `binary_pair`. Keep the second
step in the option trials so the same comparisons reach the loop in
`binary_expression`. Include equal positive and negative range endpoints and an
argument index of `MAX_INT`. The displayed argument number needs one
more than the largest representable index.

Run `python3 tools/contracts.py compiler.syntax compiler.control compiler.operators --stage 2 --from-input 0 --cases 257 --timeout 1800`.
Use unsuffixed RustV integer tokens for full-width unsigned input in
`test_compiler_literal_slice_limits`. The `u64` suffix belongs to
emitted Rust. For `test_compiler_reduction_limits`, compare the final
site index as well as the folded value. An extra live operation would
change the generated coverage even for an equal result.

Run `python3 tools/contracts.py compiler.operators --stage 2 --cases 2048 --seed 1389137 --timeout 2400`.
In `test_compiler_folded_product_limits`, use division to find the last
factor that fits. Check the result and width before trying the next
product and sum. Run `python3 tools/contracts.py language.programs --stage 2 --from-input 0 --cases 49152 --timeout 2400`
for the executable check. Keep the expected rotation in `check_fold_trace`
independent of the generated shifts by moving each set bit separately.
The trace must identify the selected call even when it returns false.

Run `python3 tools/contracts.py compiler.operators compiler.literals language.programs --stage 2 --seed 10021 --cases 1536`
for the expression and interpolation oracles. Run
`python3 tools/contracts.py language.conditions --stage 2 --cases 8192 --seed 4194263`
for short-circuit evaluation, propagation and deferred cleanup. Its fixed
sweep covers 48 condition forms and 16 assignments before generated trials.
Keep the sweep outside `trial_group` and skip it for single-input replay.
Run `python3 tools/contracts.py compiler.parameters language.calls --stage 2 --cases 1024 --seed 871702`
for argument planning and execution. The call sweep crosses 261 orders
with ten fault choices. Keep each generated call in its own function.
One large match containing all the fallible argument expressions took
over two minutes and 3 GiB during native compilation. The small functions
leave only dispatch in that match. Keep fixed sweeps outside the trial
markers so a single failing input replays independently.

Run `python3 tests/compiler/fuzz_runner.py` before long generated runs.
Keep pending work in `compiler_fuzz.py` bounded by the worker count.
Older Python versions eagerly submit every seed to `Executor.map`.
Results still have to arrive in order for the first seed of each
accepted program to represent its group. `--timeout` overrides both
frontend and native command limits. Keep the default deadlines for a
single-case replay and repeat the interrupted block before counting it.

Run `python3 tests/compiler/compiler_fuzz.py --inference --native --seed 900000 --cases 384`
for generated type holes and concrete conflicts. Build the expected
spans from the UTF-8 source before invoking a stage. Keep the 63, 64,
65 and 80 variable cases in the corpus. A literal and its outer call
share one diagnostic. All stages must accept the controls and produce
identical code. `make check-bootstrap` runs a shorter sample.

Run `python3 tests/compiler/compiler_fuzz.py --calls --native --seed 18100000 --cases 190`
to compare call acceptance, emitted code and diagnostics across stages.
`generate_calls` and `generate_constructors` use the same byte marker
helper. Keep a multibyte prefix and check the diagnostic path, code, help,
severity, message and both endpoints against the source.

The generated program suites use `RUSTV_CONTRACT_DRIVER` to build a fixed grammar
with the selected compiler and SDK. Pass only decimal inputs to that child.
`trial_inputs` supplies the same input sequence as `trials`.
Finish each batch with `trial_group` so the runner clears stale replay
markers. Keep the literal `let edges = [...]`
declaration in `tests/contracts/support.rv`. The kernel adapter extracts
those values too. `trial_sequence` in `tools/contracts.py` independently
checks all 22 values and the indexed draws from `core/random/random_draw.rv`.
A change to the input contract needs both implementations updated.
`RustV trials done` closes a batch. The CSV reader test repeats a full
sequence per reader. The kernel host also closes its final batch.
`properties` in a suite lists direct uses of `trials` and `trial_group`
or every kernel case. Test Lab accepts older reports without that list.
Run `python3 tests/contract_runner.py` and `python3 tests/test_lab.py`
after changing the trial protocol.

In Test Lab, `tools/test_lab/evidence.rv` derives each safety check's
input type from the current suite's `properties` list. A missing list
leaves the type unknown. Keep the plan independent of the input count
because a generated test can fail during setup. Run
`python3 tests/test_lab.py --browser` after rebuilding Test Lab to
check the combined filters and the offline report.

The runner records optional `batch_times` in whole milliseconds from the
monotonic clock around each batch. Keep compilation and fixtures with the
group because suites share that work. Test Lab accepts older reports and
checks that timed groups partition the saved suites and fit in the total
run time. Check grouping with `python3 tests/contract_runner.py` and
rerun controls with `python3 tests/test_lab.py --browser`.

Keep `fuzz_limit` independent of the size of its argument. Guard
the subtraction and addition before invoking the callback, including
at zero and `MAX_INT`. The mutation trials check order, uniqueness,
early exit and the diagnostic. The compiler test makes the read
callback enforce the largest requested source offset.
Run `python3 tools/contracts.py language.mutations compiler.source_sites stdlib.adapters stdlib.binary stdlib.ranges --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.

`fuzz_bytes` in `tests/contracts/support.rv` derives each edit from the
current trial input so replay needs no new runner state. Return an
error from its callback to include the edit name and original offset.
`python3 tools/contracts.py language.mutations compiler.scanner stdlib.bytes stdlib.encoding --cases 512`
checks the 4 KiB fixture limit, 16-byte growth cap, failure propagation,
token positions, UTF-8 replacement and Base64 padding.
The UTF-8 model in `tests/contracts/stdlib/bytes.rv` uses scalar intervals
to determine the first invalid prefix or incomplete suffix, including its
byte offset. Keep it independent of the shared decoder. Run
`python3 tools/contracts.py stdlib.adapters stdlib.bytes stdlib.encoding stdlib.regex_budget --stage 2 --seed 1167137 --cases 512 --sdk-coverage --timeout 1200`
to exercise both SDK conversion and the callback windows at `MAX_INT`.

Test Lab builds **Preview inputs** with `random.int_at` and the
catalog's `boundary_inputs` from `tools/contracts.py`. The generated
values stay in the HTML preview, outside the saved JSON. Preserve the
first draw as a decimal string and do interval arithmetic with BigInt
in the browser. Run `python3 tests/test_lab.py --browser` to compare
the RustV output against the runner's trial sequence and replay values
above the JavaScript safe integer limit.

`--from-draw INDEX` sets `RUSTV_FROM_DRAW` in the RustV harness and
`tests/contracts/kernel_host.rv`. Presence skips the fixed inputs, even
at index 0. Keep the seed and first draw as separate decimal strings
through `tools/test_lab`. Check the last draw before adding offsets.
`contract_coverage.trial_environment` clears inherited draw and replay
settings. To reproduce the final index use
`python3 tools/contracts.py stdlib.bytes kernel.fields --from-draw 18446744073709551615 --cases 1 --seed 0`.
The generated input is zero.

`--from-input VALUE` sets `RUSTV_FROM_INPUT` for consecutive values.
`trial_environment` removes all three inherited selectors. Verify both
runners with `python3 tests/contract_runner.py` and
`python3 tools/contracts.py stdlib.bytes kernel.color --from-input 18446744073709551613 --cases 3`.
Check `count - 1 <= MAX_INT - first` before adding an offset. Store
`from_input` as decimal text and keep the mode when loading the next
range. Validate reported failures and first hits against the selected
range. In the preview compute successive values with BigInt. A replay
copied from any range needs only the input value.

Use `python3 tools/contracts.py stdlib.tokenizer --stage 2 --cases 256 --seed 1643137 --sdk-coverage`.
Keep the full vocabulary outside the trial callback and inspect a
generated two-byte token and a 4,096-byte token on each draw. In
`test_tokenizer_training` a run of length k contributes k−1 candidate
pairs but produces at most floor(k/2) merged tokens.

Run `python3 tools/contracts.py stdlib.color stdlib.csv stdlib.datagrid stdlib.disk stdlib.fat stdlib.http_stream stdlib.net stdlib.neural stdlib.physics stdlib.sensor_trace stdlib.strokes stdlib.tensor stdlib.tokenizer stdlib.webapp --stage 2 --seed 1393137 --from-draw 0 --cases 96 --sdk-coverage --timeout 2400`.
These checks used to reach some named functions only in setup or on
small fixed values. Keep the expensive volume, tensor and network limits
on the boundary inputs and exercise smaller cases on arbitrary draws.
Before closing a TCP stream with competing readers, drain a known
message with a one-byte read and an exact read. Readers can then check
for cancellation without racing to consume earlier bytes.
Use `--verify-suites` with the same names and a saved report to check each
case's own trial hits.

For a generated-only coverage check run
`python3 tools/contracts.py --require-all --from-draw 0 --cases 128 --seed 1477271 --timeout 720`.
Use the default run as well so the boundary checks remain covered.
Seed 1720418 with 256 generated draws missed the scanner's Unicode
whitespace path. `tests/contracts/compiler/scanner.rv` writes separators
and comments into a token stream and records the byte ranges before
calling the scanner. Recheck with
`python3 tools/contracts.py compiler --stage 2 --from-draw 0 --seed 1720418 --cases 256 --timeout 720`.
The generated-only run previously missed version reporting, hex color
parsing and FAT32 free-space hints. Keep `stdlib.cli` version messages
bounded and verify the exact text before reporting. `stdlib.fat_info`
links `_fsinfo` from `core/fat/fat.rv` so each draw can test full and nearly
full layouts in 512 bytes. In `test_fat_active_copy`, build the large FAT32
images once and switch the selected table on each draw. Corrupt only
the inactive copy, then select the damaged copy to verify rejection.
`test_disk_recovery` changes corresponding bits in the two GPT
arrays and checks each surviving copy before rejecting both. Run
`python3 tools/contracts.py stdlib.disk stdlib.fat --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
Keep the 40-sector FAT12 image for generated tests.
It has 23 data clusters after the reserved sector, two copies of the
table and 14 root sectors. Exercise FAT32 boot errors on input zero
to avoid building a large volume on every draw. Reproduce with
`python3 tools/contracts.py stdlib.fat --cases 256 --seed 776197`.
For the other properties run
`python3 tools/contracts.py stdlib.cli stdlib.terminal stdlib.fat_info --from-draw 0 --seed 1477271 --cases 128 --measure-stdlib`.
In `tools/contracts.py`, set `CI=false` and clear `NODE` for the
terminal fixture. A recognized label or Node suffix would bypass the
service lookup in `core/terminal/terminal.rv`. Presence of `BUILDKITE`
enables basic colors even at zero. Run `python3 tests/stages/terminal_detection.py`
to exercise all 35 independent markers and similar names with a clean
environment, then check both color flags and stream sizes.

Run `python3 tools/contracts.py stdlib.unicode stdlib.text stdlib.text_decimal --stage 2 --seed 1344137 --cases 512 --sdk-coverage --timeout 1200`.
With `RUSTV_FROM_INPUT=0 RUSTV_CASES=11172`, filter the RustV tests
to `test_unicode_hangul_forms` to visit each modern syllable once.
See [normalization checks](../docs/contract-tests.md#check-unicode-normalization-and-text-limits).
In `tests/contracts/stdlib/unicode.rv`, the expected marks use classes
202, 230 and 232. The four orderings and zero through seven repeats
of each outside mark agree with Python `unicodedata.normalize`.
Keep the explicit UTF-16 unit positions independent of byte offsets.
In `tests/contracts/stdlib/text.rv`, test both sides of the four-item
search threshold in `core/text/text.rv`.

In `test_text_case_mapping`, keep the two expected sigma forms literal.
The whole string can use the cased letters on either side, while the
scalar iterator has no surrounding context. Replay input 0 for 257
ignored characters on each side. The dotted capital I expands to two
scalars even if it ends an acronym. Count a fresh lowercase result
as well as a local value. `compiler/reads.rv` can inline the latter
and thereby omit the `text.char_count` entry probe.

Run `python3 tools/contracts.py stdlib.terminal stdlib.unicode stdlib.csv --stage 2 --cases 128 --seed 909131 --sdk-coverage --timeout 1200`.
In `test_unicode_column_cuts`, build prefixes and lines from cells of
known widths. Keep the selector, overlay, Khmer and Kirat Rai examples
in `test_unicode_presentations` independent of the tables under test.
CSV tab stops count printable scalars and fall back to bytes for one
malformed field. Include the CSV suite to measure `_tab_width` and
`_print_width` in `core/unicode/unicode_width.rv`.

Run `python3 tools/contracts.py stdlib.cli --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
In `test_cli_paths_and_commands`, take the first input from
`trial_inputs()` so a single replay still reads the host arguments
and writes the version report. Keep `{name}` in the short help template
to compare the display name with the one in the generated manual.

For changes to `_take_value` or `_switches` in `core/cli/cli_parse.rv`,
run `python3 tools/contracts.py stdlib.cli --stage 2 --cases 256 --seed 408618`.
Check both `--key --quiet=value` and `--name --quiet` in the detached
argument test. Only the second option permits a leading dash as data.
For `core/cli/cli_usage.rv`, run
`python3 tools/contracts.py stdlib.cli --stage 2 --cases 256 --seed 1010023`.
The suggestion tests in `tests/contracts/stdlib/cli.rv` check usage
with pending values, overrides, required parent arguments and command
aliases. Compare the full error so a duplicate option or an unexpected
attachment cannot pass a substring check.

Run `python3 tools/contracts.py stdlib.cli --stage 2 --cases 384 --seed 1181137 --sdk-coverage --timeout 1200`.
The invalid declaration tests compare the exact error from all three
consumers of `core/cli/cli_validation.rv`. Keep a valid replacement case
so early rejection of a temporary invalid default also fails the test.
Check `--verify-checks stdlib.cli` against the measured report. Compare
file completion with both plain and path-hinted text options. Preserve
their distinct parsed types and check the help width in display columns.
Use `python3 tests/sdk/sdk_cli.py` for the raw argument branches in
`core/cli/cli_parse.rv`. A RustV text literal cannot supply those native
bytes. The fixture in `tests/programs/runtime/sdk_cli.rv` checks the same
bytes as operands and as detached and attached option values.

Run `python3 tools/contracts.py stdlib.disk --stage 2 --cases 128 --seed 1084379 --sdk-coverage --timeout 1200`.
For `test_disk_copy_selection`, the 128-sector image keeps a second
table at sector 95. Recompute the primary CRCs after changing metadata
and disable the second header to test bounds and UTF-16 validation
independently of recovery. Check both diagnostic reasons when neither
copy is usable.

In [the boot and storage run](../docs/contract-tests.md#check-partition-tables),
check the last sector and the last 32-bit firmware address against
one extra sector or byte. Keep a valid control after recomputing GPT
checksums so malformed entries reach the metadata checks. For the
fragmented FAT16 chain, compare each suffix and exact end read with
the original content. Include `stdlib.storage_session` when verifying
the eight modules together.

For FAT directory decoding, compare the [hosted and native readers](kernels.md#freestanding-file-access).
Run `python3 tools/contracts.py kernel.fat stdlib.fat --stage 2 --sdk-coverage --cases 256 --timeout 720`.
Check `_fat_oem` in both reports. The same table is compiled in two contexts.

The native `--coverage-by-test` option prints line ranges before each
case status. `bootstrap/test_coverage.rs` derives them from the same
probe vector as the LCOV counters and discards them after each file.
`tools/contracts.py` maps the lines to compiler and companion functions.
Check each line's test count against the LCOV record before accepting
those hits. In measured builds, `sampled` ranges must be a subset of the
preceding `covered` row for the same test and source. Keep `hits`,
`trial_hits` and `trial_executed` optional in `tools/test_lab/model.rv`
for unmeasured cases and older reports. Rebuild the three drivers and run
`python3 tests/stages/test_coverage.py` and `python3 tests/contract_runner.py`
when changing either output format.

With `RUSTV_CONTRACT_PROBES=1`, the driver also summarizes trial
outcomes in LCOV block and arm order. Each example-only outcome must
have a positive LCOV count and a matching source line. Its absence is
meaningful only with the per-file trial totals. Keep those totals and
locations optional in saved reports. The console reports the trial totals
beside the compiler totals, before checking the case results. Full checks
require `coverage.trial_lines == coverage.lines` and
`coverage.trial_taken == coverage.branches`. A missing measurement fails
even when setup and fixed examples cover all reported locations. Run
`python3 tools/contracts.py compiler --cases 1 --measure-stdlib`
to compare fixed and generated coverage, then `python3 tests/test_lab.py --browser`
for both report formats.

`compiler_sources` in `tools/contracts.py` includes `tools/native/*.rv` in
the compiler test batch. Use the same paths for discovery, compilation,
LCOV attribution and the source inventory. The native builder operates
on UTF-8 byte offsets. In `tests/contracts/compiler/native_builder.rv`,
check each end offset before slicing. A malformed type next to a block
comment exercises re-tokenization after declaration edits. Use the
token count of the unfinished header as the independent body index in
`test_builder_record_body`. In `test_builder_variant_payloads`, compare
the three groups with their original byte slices. The nested enum in
a discriminant needs its own field rewrite but contributes no payload
to the outer enum. Run
`python3 tools/contracts.py compiler.native_builder --stage 2 --cases 256 --seed 1643137 --measure-stdlib`
and `build/contracts/test-lab --verify-catalog`.

Run `python3 tools/contracts.py compiler.driver_json compiler.exercises --stage 2 --cases 256 --measure-stdlib`
when changing driver inputs. In `tests/contracts/compiler/driver_json.rv`,
the reader permits one EOF position and the slice callback requires
ordered byte offsets within the document. The exercise tests distinguish
listing, attachment inspection and source reads. A rejected lesson must
stop before the next callback.

The runner snapshots the RustV tests and all RustV files under `core`,
`compiler` and `stdlib` before discovery. A port can add tests while an
instrumented SDK is compiling. `standard_functions` in `tools/contract_coverage.py`
reads the registered module paths from the copy so public names, probes
and direct calls agree. Compute source paths once per file in the library,
Lantern and kernel indexes. For discovery changes, compare
`python3 tools/contracts.py --list --strict --json` before and after on the
same snapshot. Only `started` should differ for a change in indexing cost.
`source_id` in `tools/contracts.py` identifies the
snapshot by sorted relative paths and file contents. Include the Unicode
and URL tables and the kernel test adapter. Exclude compiled outputs.
The SDK recipes in `mk/library.mk` run `build/rustv-native`. Include
`tools/native/*.rv` and `bootstrap/native_builder.rs` in each snapshot
so `mk/compiler.mk` can rebuild it. `tests/contract_runner.py` checks
the second copy, individual fingerprints and fresh codec and SQLite adapter builds. Include `tools/native_archive.rv`, `tools/sqlite_build.rv`, `bootstrap/native_build.rs` and `stdlib/sqlite_driver/sqlite3.c.xz` in that snapshot. The SQLite adapter runs before the measured runtime exists. Rebuild it with the frozen generator, skip runtime probes for that adapter, and key the Cargo source directory by the verified engine digest as well as the generated modules. Register the build recipe in `TARGET_SOURCES` so the four helpers have direct probes even when the SDK has no runtime copy. Check the order of tool and engine sources with `python3 tests/compiler/generated_sources.py`. Check `stdlib.sqlite --stage 2 --sdk-coverage` and `tests/contract_runner.py`.
Run `python3 tools/contracts.py stdlib.host_values --stage 2 --sdk-coverage`
with a built compiler to exercise the isolated build.
Match `manifest_path` to `tools/contracts.py::snapshot_files` and
its archive, patch and certificate inputs. Keep the additional paths exact.
`python3 tests/test_lab.py` imports the full current file list and
rejects neighboring names outside those inputs.
In `tools/test_lab/model.rv`, `manifest_path` accepts both
`stdlib/modules/bindings.list` and its historical label
`stdlib/modules/command/bindings.list`. Keep that exception exact.
`verify_file_edits` in `tests/test_lab.py` checks both labels, rejects
other list files and verifies that failed imports preserve the page.
Keep `file_ids` optional in `tools/test_lab/model.rv`. `source_manifest`
hashes file contents once and preserves the original combined digest.
`input_files` records declarations and directly linked fixtures.
`tools/test_lab/changes.rv` combines those paths with recorded hits and
offers current suites only. Treat report paths as labels. Never open
a path supplied by the report. Run `python3 tests/contract_runner.py`
and `make build/contracts/test-lab && python3 tests/test_lab.py --browser`
to check body edits, renames, older reports and the selection controls.
Rebuild the SDK before running against a new library revision.
In `tools/contract_coverage.py`, keep the numbered re-exports of the
embedded text module separate from those of its siblings. An old
bootstrap can embed fewer files than the current registry expects.
Run `make compiler build/rustv2` after an embedded source changes.
The stale `unicode_text.rs` fixtures in `tests/contract_runner.py`
must fail before probes can attach to a namesake in the next module.
The embedded text adapter also contains copies of `text_types.rs` and
`text_storage.rs`. Require one exact lowered copy of each in
`unicode_text.rs` before inserting their entry probes. Exercise the
borrowed receivers with `python3 tools/contracts.py stdlib.host_values --stage 2 --cases 256 --sdk-coverage --timeout 1200`.
Probe the copy used by the SDK so calls on views reach the original
source rows.

Keep the cheap suite path check in `tools/contracts.py` before snapshots
and catalog discovery. Recheck names against the frozen catalog during
selection. `python3 tests/contract_runner.py` makes either expensive step
fail if reached for an unknown selector in list or run mode.
Register `contract_adapters.GIT_EXPORTS` under `git` in
`EXTRA_MODULE_SUITES` so `stdlib.git_exports` reports its three direct
calls and follows the same source changes as `stdlib.git`. Reopen
the checkout and repeat the local fetch inside `trials`. A setup call
alone cannot establish that generated inputs reached either function.

`run_directory` resolves the build directory before creating snapshots
and batches. With a symlinked build, driver paths must still match LCOV
and the branch summary. `python3 tests/contract_runner.py` checks these
paths, edits and renames and compares the set of exports with
`tools/stdlib_progress.py`.

For measured runs, `emit_modules` invokes the copied Makefile and its `mk/` rules with a
private `build/rustv0`. An old generated file can have exactly the right
probe names even after a body changes. Generate the measured modules and
Lantern from the snapshot before inserting probes. Only uninstrumented
ports and the SDL adapter reuse normal build outputs. The kernel tests
compile their slice sources separately.

Run `python3 tools/contracts.py stdlib.syntax stdlib.syntax_inputs --stage 2 --cases 512 --seed 413431`.
In `tests/contracts/stdlib/syntax_inputs.rv`, keep the public metadata
edits separate from the saved node. An SDK built before the private
slot can index outside the tree on replay `0`. Rebuild the native SDK
after changing `core/syntax/syntax_tree.rv`. All nine grammars should expose
the same nested call structure with different kind and field names.
After changing the Rust or script scanners, replay `254` for a 255-hash
delimiter and `1` for `instanceof`. Keep these and the TSX expression
inside trials so the external scanner branches are measured.
`test_script_comment_breaks` covers JavaScript comment lookahead with
U+2028, U+2029 and LF. All three terminate comments. Only LF advances
the stored row. In `core/syntax/syntax_script.rv`, template and JSX
text consume line breaks directly. Check `start_line`, `end_line` and
UTF-8 byte limits separately. Replay `4` for a NUL in a template.

Run `python3 tools/contracts.py stdlib.syntax stdlib.syntax_inputs --stage 2 --cases 256 --seed 1186137 --sdk-coverage --timeout 1200`.
In `core/syntax/syntax_strings.rv`, consuming an escaped quote, a raw
backslash or a literal Unicode escape prefix in a byte string must set
`content` before continuing. Otherwise the end token can include all
the bytes just consumed. Use `test_python_escape_boundaries` in
`tests/contracts/stdlib/syntax_inputs.rv` with `--replay 0` to check
the exact body and end tokens separately.

Run `python3 tools/contracts.py stdlib.syntax_inputs --stage 2 --cases 128 --seed 1485137 --sdk-coverage --timeout 1200`.
In `test_python_continued_rows`, LF and CRLF after a backslash move the
row without closing an assignment. Check the dedent against the next
call. In `test_cpp_raw_edges` the scanner counts up to 16 characters,
then matches the closing delimiter by byte length. Test multibyte spans
and a false closing sequence before the real one.

Run `python3 tools/contracts.py stdlib.syntax_inputs --stage 2 --cases 256 --seed 939369 --sdk-coverage`.
The Rust scanner in `core/syntax/syntax_rust.rv` uses the lexer's
current state for a non-ASCII byte after a decimal point. Pass only the
next scalar through the grammar to distinguish an identifier from an
unrelated token. Replays 0 and 1 cover the underscore and CJK cases.
Rebuild the measured SDK before comparing node spans.

For sharding, build `make build/gitbox` and run
`python3 tests/gitbox/gitbox_shard_recovery.py build/gitbox` and
`python3 tests/gitbox/gitbox_retirement.py build/gitbox`. Use
`GITBOX_RUSTV_BIN="$PWD/build/gitbox" cargo test --locked --offline --config build/vendor.toml --manifest-path ports/gitbox/compat/Cargo.toml --target-dir build/gitbox-compat-target`.
The standalone client receives file identities from the worker's checksum
pass. Run `make check-gitbox-storage-sources` to compare its three shared
modules with the native RustV output under `build/gitbox_host_*.rs`.
The standalone client also packages `file_identity.rs`, the temporary
file adapters and their unit tests. Its build script supplies the
generated source directory to Cargo, including in the checkout build.
`tests/exports.rv` starts four clients against an empty cache and checks
that a later same-size replacement blocks execution.
The same check compares the remaining adapters and external tests with
the importer. For the independent package, run `make gitbox-client` with a
fresh destination and repeat the Cargo test using
`--manifest-path build/gitbox-compat/Cargo.toml`. After editing the
consumer seed, run `make build/gitbox_seed.rs` and review the diff before
copying it to `bootstrap/gitbox.rs`. The client bootstrap never runs a
prebuilt worker to generate code. See [regeneration](../ports/gitbox/storage/host/README.md).
Exercise both
replacement and in-place edits before trusting a cached location.

Use `python3 tools/contracts.py stdlib.parquet stdlib.parquet_nested stdlib.parquet_pages --stage 2 --cases 256 --seed 1643137 --timeout 2400`
to exercise the three file-heavy suites. Keep them in separate batches in
`tools/contracts.py` because one slow flush can consume a shared timeout.
`tests/contract_runner.py` also checks the neighboring batch. The
`pq_input` helper in `tests/contracts/stdlib/parquet_pages.rv` writes
synthetic reader inputs with `write_bytes` when the path is text.
Retain the path-native fallback, the `io.with_writer` file bounds case
and the real Parquet writer replacement checks.

For reader changes, `test_parquet_encodings` builds V1 and V2 files
independently of the writer. `test_parquet_timestamp_units` covers UTC
milliseconds with matching and mismatched Arrow units. Use PyArrow to
cross-check external data with `data_page_version="2.0"`, small
`data_page_size`, nested lists, nulls, `use_dictionary=False` and each
of `NONE`, `SNAPPY` and `ZSTD`. Repeat with a small dictionary limit to
exercise fallback pages. Project a window across two row groups.

Use `test_parquet_catalog` to check the header, column paths, row
count and data offsets separately from the page decoder. Compare
`parquet.inspect` with `pyarrow.parquet.ParquetFile(path).metadata`
including group byte sizes and nested fields.

Run `python3 tools/contracts.py stdlib.parquet stdlib.parquet_storage --stage 2 --seed 1293137 --cases 128 --sdk-coverage --timeout 1200`
when changing schema traversal. Replay 0 for records and 1 for lists in
`test_parquet_schema_depth`. The former recursive reader passed ordinary
round trips here but overflowed a worker stack with SDK probes enabled.
`test_parquet_physical_depth` exercises the separate reader limit with
a flat schema, including the first rejected depth and a missing leaf.

The Parquet writer tests distinguish missing, empty and nested lists.
Use `test_parquet_group_boundary` to check an invalid row after a complete
group. For interoperability, write the example in `docs/api/parquet.md`
and compare `pyarrow.parquet.read_table(path).to_pylist()` with the
input rows. Also check the large string and list types on the Arrow schema.

Run `python3 tools/contracts.py stdlib.parquet stdlib.parquet_pages --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
In `test_parquet_group_boundary`, keep the 8,193-row file for window
checks and use a separate destination for rejected writes. Replays 0,
1 and 2 rebuild groups of 8,191, 8,192 and 8,193 rows. For catalog
reads, change a byte in either signature after a successful UInt64
read and require the next inspection to reject the file.

Run `python3 tools/contracts.py stdlib.parquet stdlib.parquet_pages --sdk-coverage --stage 2 --cases 256 --seed 759415`
to exercise the page planner, field validation and numeric renderers.
`tests/contracts/stdlib/parquet_pages.rv` writes raw PLAIN values
with a compact Thrift header and footer. Keep this fixture separate
from `parquet.write` since the reader accepts more types. For a new
column, check the file with an independent reader before adding the
expected text. Construct fields inside the input trial so a focused
run also records the required and nullable schema paths. The page
and schema lengths here must fit one byte after zigzag encoding.
Replay `0` in `stdlib.parquet_pages` to exercise contradictory V2 counts.
For large decimal coefficients, use repeated base-256 division by ten
so the expected digits are independent of the reader's base-10⁹ limbs.
Keep a binary dictionary in the trials. Integer indices alone bypass
`_dictionary_span`, which accounts for the size of projected values.
For `test_parquet_julian_columns`, use Julian day 2,440,588 at the Unix
epoch. For `test_parquet_arrow_time_types`, base64-encode the bytes of
`pa.schema([pa.field("v", kind, nullable=False)]).serialize()` with
PyArrow 26.0.1. Use `pa.date64()`, `pa.duration("ns")` and
`pa.month_day_nano_interval()`. PyArrow restores the duration but can
return physical day, integer and fixed binary columns for the other
fixtures. Check the RustV type and display string separately. Run
`python3 tools/contracts.py stdlib.parquet_pages --stage 2 --seed 1090457 --cases 96 --sdk-coverage --timeout 1200`.

For `_location` in `core/parquet/parquet_catalog.rv`, run
`python3 tools/contracts.py stdlib.parquet_pages --stage 2 --sdk-coverage --cases 24 --from-input 0 --timeout 2400`.
The column location test writes independent compact footers. Vary the
physical type, path, stored length and dictionary offset without changing
the 25-byte page. Each missing required field must identify its key.
For an independent check, give `pq_chunk_file` a
prefix of `start-4` bytes and pass the output to
`pyarrow.parquet.ParquetFile(pyarrow.BufferReader(data))`. PyArrow
matched the UInt64 column, data offset, compressed size and value for
90 files at nine offsets from 4 to 8,192, with both absent and empty
file paths and five values through `MAX_INT`.

`test_parquet_footer_fields` changes only the footer of a one-row file.
Input `23` uses two individually valid 25-byte chunks that exceed the
available space together. `test_parquet_schema_fields` uses a zero-row
file to check a width of 2,147,483,647 without allocating a cell. Encoding
2,147,483,648 as a compact i32 fails in Thrift. Encoding it as an i64
reaches the column width check. Run
`python3 tools/contracts.py stdlib.parquet_pages --stage 2 --from-input 0 --cases 72 --sdk-coverage --timeout 1200`.

Run `python3 tools/contracts.py stdlib.parquet_pages --stage 2 --sdk-coverage --cases 96 --seed 1377137 --timeout 2400`.
For the split and dictionary cases, compare three-row V1 and V2 files
with `pyarrow.parquet.ParquetFile(path).read().column("v").to_pylist()`.
The independent check covered 112 files including signed INT64,
fixed binary widths 1 through 8, plain and RLE Booleans, UTF-8 and
decimal(4, 0). Keep the 65,537-row run on one four-KiB entry. Replay
zero to check the last row and reject a request for the entire run.

Run `python3 tools/contracts.py stdlib.parquet_pages stdlib.parquet_nested --stage 2 --sdk-coverage --cases 256 --seed 559061 --timeout 2400`.
The four-row fixture in `tests/contracts/stdlib/parquet_nested.rv` uses
PyArrow 26.0.1, uncompressed V2 pages and no statistics. Only `at` uses a
dictionary. Encode `step` as DELTA_BINARY_PACKED. Check the map value
offsets (79 and 83) and duration offset (129) against the sentinels in
`test_parquet_external_windows` before replacing the fixture.

Run `python3 tools/contracts.py stdlib.compression --stage 2 --cases 512 --seed 823581 --sdk-coverage`.
`gzip_long_codes` builds complete canonical literal trees from lengths
1 through 15. Keep the separate fixed and stored blocks in the same
stream to test the decoder's output cursor. Compare the refusal strings
in `stdlib/modules/compression/gzip_memory.rv` so a missing footer cannot mask acceptance
of an invalid tree. Replay input zero for the maximum header fields.

Run `python3 tools/contracts.py stdlib.library_archive stdlib.compression stdlib.zip_layout stdlib.digest_bytes stdlib.websocket --stage 2 --sdk-coverage --cases 128 --seed 404143 --timeout 1200`.
The compiler builds `core/compression/library_archive.rv` with the ZIP and digest
sources. Register it in `TARGET_SOURCES` even for partial runs so an
unselected archive remains visible. Keep `zip_layout` and `digest_blocks`
users in one batch to avoid counting shared bodies twice.
Reserve one entry for the checksum list.
`test_library_callback_limits` requests 4,095 files, then 4,096 files.
The first request must reach the file reader and the second must fail
before the first read. The test adapters split stored DEFLATE blocks
at 65,535 bytes and the SDK decodes the same archive with the production
codec. Check both sides of the 64 KiB limit before calling the manifest
parser. In `test_zip_metadata`, read each complete generated archive
before altering its fields. Keep fixed descriptor checks after the input
loop so setup cannot start a worker before the measured trials.
Reuse immutable buffers for the catalog limit and check the table before
hashing or compression.

Run `python3 tools/contracts.py stdlib.service stdlib.service_state stdlib.vault stdlib.state_files stdlib.system stdlib.regex_budget --stage 2 --cases 256 --seed 410779 --sdk-coverage --timeout 1200`.
In `tools/contracts.py`, batch the two `service_policy` users together and
the two `json_string` users together. Each source must have only one set
of direct counters. The regex budget suite measures `utf8_decode`, so
`state_files.rv` uses the SDK text decoder for a scalar and accounts for
the JSON scanner, stored formats and typed colon parser separately.
`service_state.rv` supplies a test host in the runner's temporary directory.
It records numbered files to verify rollback and supervisor ordering.
`vault.rv` isolates transactions in the temporary data home and exercises
v1 envelope bounds separately. Run `python3 tests/contract_runner.py`
after changing the bindings or grouping.

Run `python3 tools/contracts.py stdlib.parquet_metadata --stage 2 --sdk-coverage --seed 719283 --cases 1024`.
`tests/contracts/stdlib/parquet_metadata.rv` links `parquet_compact`,
`parquet_hint` and `parquet_types` directly. The private node budget
makes it possible to test one-node differences without creating a
multi-million-element record. Hand-built vtables cover both signs
of the object offset. Keep the compact number reference based on
division to check the decoder’s shifts independently.

In `test_parquet_annotation_errors`, keep the root table intact while
truncating a linked descriptor. `test_parquet_arrow_vectors` points
each offset at the same final four bytes. Truncate the target or the
last offset independently. To check the scalar dispatch and dictionary
paths, add `--report build/contracts/types.json` to the run above and
use `build/contracts/test-lab --verify-coverage direct core/parquet/parquet_types.rv/_atom core/parquet/parquet_hint.rv/_dict_key build/contracts/types.json`.

Run `python3 tools/contracts.py stdlib.parquet_metadata stdlib.parquet_storage --stage 2 --cases 256 --seed 329538 --sdk-coverage --timeout 1200`.
The shard helpers in `core/parquet/parquet_storage.rv` normally run behind
`stdlib/parquet/storage.rv`. Keep the field constructors and value enums
in `FRAGMENTS` so the shard tests can use them without file handles.
The list and map cases use compact Thrift tables independent of the
writer. In `test_parquet_branch_fields`, check that `_thrift` consumed
the entire table before testing the schema error. For the child vector,
a relative offset of three is invalid and four leads to an empty vector.
Run `python3 tools/contracts.py stdlib.parquet_storage --from-input 0 --cases 150 --stage 2 --sdk-coverage --timeout 1200`.
Group metadata, storage and level tests on `parquet_compact` in
`tools/contracts.py`.
Run `python3 tests/contract_runner.py` to check that each measured
source has one set of counters across the selected programs.

Run `make check-parquet-host` to lower the test-only writer module and
compare interrupted writes and flushes with an uninterrupted byte stream.
Normal SDK builds omit `parquet_writer_tests.rs`. Generate it with
`make build/parquet_writer_tests.rs` before invoking Cargo tests directly.
Run `python3 tools/contracts.py stdlib.parquet_records --stage 2 --cases 256 --sdk-coverage --timeout 1200`.
The native fixture links the actual `rustv_parquet` SDK library. Keep its
separate-source list empty to credit hits to the same copy used by apps.
A stored row group uses offsets from byte zero. Give the typed writer a
new, empty file at position zero, then sync its returned file before publishing.

Run `python3 tools/contracts.py stdlib.parquet_levels --stage 2 --cases 2048 --seed 69038`.
The level decoder in `core/parquet/parquet_levels.rv` uses `_PAGE_VALUES`
from `core/parquet/parquet_pages.rv` before multiplying counts by bit widths.
Replay `0` to check the index page size limit and an offset past the end
of a required column. The tests exercise the declared page
limits with compact headers only.

Run `python3 tools/contracts.py kernel.snappy kernel.zstandard --stage 2 --cases 1024 --seed 917338 --sdk-coverage`.
Zstandard also builds `block_io.rs` from `io_prefix.rv` and `io_send.rv`.
It runs before the SDK can supply probes. Keep this output in
`STANDALONE_OUTPUTS` in `tools/contract_coverage.py`. The measured copies
are in `io_read.rs` and `io_write.rs`. Adding it to `CODEC_MODULES`
would also pull the stream loops into the slice-only kernel tests.
`python3 tests/contract_runner.py` checks both copies and compiles the
standalone package to Rust metadata without the SDK.

The standalone Parquet codec crates cannot call `rustv_std` probes.
Keep the shared byte callbacks in `CODEC_ADAPTERS` too. The
`stdlib.codec_streams` fixture uses the normal uninstrumented core
sources and inserts body counters only into the separately linked
native wrappers. This distinguishes those entries from SDK calls.
Run `make check-codecs` and `python3 tools/contracts.py stdlib.codec_streams --stage 2 --cases 128 --sdk-coverage --timeout 1200`.
A terminal I/O error can leave a partial block in the underlying file.
The failed stream must reject further data so no prefix is replayed.
An interruption without progress remains retryable.

`tools/contract_coverage.py` emits their normal SDK files from the
snapshot. `tools/contract_kernels.py` measures these sources in the
slice build. Keep `CODEC_MODULES` in `mk/library.mk` order. The discovery
test compares both file lists and checks that each export has a direct
test call. Use distinct private names in this combined build, which
also links `core/random/random_draw.rv`. For independent decoder checks see
`tests/contracts/kernel/zstandard.rv` and `tests/library/zstandard.py`.

Run `python3 tools/contracts.py kernel.zstd_literals --stage 2 --from-input 0 --cases 256 --sdk-coverage --timeout 1200`.
Keep the `test_kernel_zstd_` prefix for the larger arena supplied by
`tests/contracts/kernel_host.rv`. Check the declared decoder size before
using internal tables. The single-bit reference in
`tests/contracts/kernel/zstd_literals.rv` constructs the end marker
separately from the payload. Check raw copies and runs on both sides
of 32 and 4,096 bytes. The three treeless forms must select the same
decoded table when the length fields change width. Recheck word order with
`python3 tests/sdk/kernel_byte_order.py kernel.zstd_literals --stage 2 --cases 256`.
In `test_kernel_zstd_sequence_tables`, normalized counts of 16 and 16
give a table of 32 slots. States 0 and 16 select opposite symbols.
The expected bytes come from the final 1, 4 or 8 literals of the block.
Keep these hand-built frames independent of the writer, which uses
predefined tables. Run
`python3 tools/contracts.py kernel.zstandard --stage 2 --cases 512 --seed 1067123 --sdk-coverage`.
Run `python3 tools/contracts.py kernel.zstandard --stage 2 --from-input 0 --cases 48 --sdk-coverage --timeout 1200`.
`test_kernel_zstd_history` fills a 1 KiB window, overwrites one to eight
bytes and follows three zero-literal matches. For the single-symbol
tables the offset value carries the end marker in its high bit.
Compare with a flat byte array to keep the expected result independent
of the circular history. Input 2 decrements distance two to one.
For the two-match control, `00 04` encodes ten zero bits and an end
marker. Replacing it with `80` leaves only the five initial state bits
and two offset bits. The decoder must refuse the missing transition.

In `test_kernel_zstd_invalid_tables` start zero-run inputs with `10 fe`.
The low bit of the second byte still belongs to the first probability.
Test both skipping beyond the alphabet and skipping exactly 35, 31 or
52 entries with no room to assign the remaining states.

Use `python3 tools/contracts.py compiler.cursors stdlib.ui_view --stage 2 --sdk-coverage --cases 128`
and `make check-contracts CONTRACT_FLAGS="--require-all --sdk-coverage"`.
`tools/contract_coverage.py` and `tools/contract_kernels.py` set
`RUSTV_CONTRACT_SDK` for the private SDK and optional slice probes. `bootstrap/test_coverage.rs` labels each line or decision
by source location. `tools/contract_sites.py` unions the generated tables
across embedded module copies before any tests run. This keeps unvisited
outcomes in the total. Keep direct source tests and kernels separate
because they run in other builds. The extra figures are informational.
With `--sdk-coverage`, `read_coverage` also attributes LCOV from directly
linked companions by original file and function. The `direct_coverage`
section counts only linked declarations. Keep each companion in one test
program so repeated builds cannot duplicate counts. In `tools/contracts.py`,
`companion_groups` connects all suites sharing a file in `COMPANIONS`.
Compute this across the inventory before filtering. For example, the
library archive suite connects the digest and ZIP layout tests.
The Git reflog date reader shares `civil_calendar` with HTTP and time. Keep
private function names unique across linked source files. `python3
tests/contract_runner.py` checks these fragments before a full run.
Reproduce with `python3 tools/contracts.py stdlib.git stdlib.http_listener stdlib.http_retry stdlib.time --stage 2`.
`run_batch` links each companion once. The adapter and regular expression
suites both include `core/bytes/utf8_decode.rv`. Building them separately
made detailed coverage count the same decoder twice.
Run `python3 tools/contracts.py stdlib.adapters stdlib.regex_budget --stage 2 --seed 1166137 --cases 128 --sdk-coverage --timeout 1200`.
Run `python3 tests/contract_runner.py` and
`python3 tools/contracts.py stdlib.digest_bytes stdlib.websocket stdlib.http_listener stdlib.http_retry --stage 2 --sdk-coverage --cases 256 --timeout 1200`.
The full run used to report repeated coverage for
`core/hash/digest_blocks.rv/_digest_word` after both programs had passed.

Run `python3 tools/contracts.py stdlib.regex_budget --stage 2 --sdk-coverage --seed 678124`.
Keep the independent byte classifier in the test and compare the public
API with the same engine linked directly. Replay `0` for the full byte
table. Test the shared function dialog by searching for `core/regex/regex_rewrite.rv/_rewrite` in the exported report.
Rebuild stage 0 after changing the emitter. Check ordinary LCOV with
`python3 tests/stages/test_coverage.py` and live, saved and older results with
`python3 tests/test_lab.py --browser`.

When changing the files embedded by `bootstrap/synchronous.rs`, update
the shared input list in `tools/contract_coverage.py` for the text module
inside `build/unicode_text.rs`. The SDK calls those definitions directly.

The two gitlinks in `.gitmodules` contain upstream repositories with their
own RustV programs. In `tools/contracts.py`, `source_files` prunes only
`stdlib/lantern` and `stdlib/rustv-sdl` at the top level. Continue to scan
RustV's `core/lantern/lantern.rv`, `core/lantern/`, `stdlib/sdl/src` and new local subdirectories.
Otherwise a recursive checkout adds duplicate SDL files and external
examples with no corresponding SDK probes. Run `python3 tests/contract_runner.py`
to check both forms of checkout and changes to the compiled sources.
When changing `SDL_SUPPORT` in `mk/library.mk`, keep the prerequisites in
`contracts.snapshot` in sync. The coverage builder runs the SDK recipes
in a second copy, so the runner test executes the offline SDL verifier
there to catch missing lock files, licenses or helper scripts.
Keep the sample-width check in `core/sdl/sdl_audio.rv` ahead of allocation
and the pinned mixer. The slice kernel processes only whole words and
returns early for zero gain. The public API requires complete samples.
Run `make check-standard` for the two partial-sample cases in `tests/programs/media/sdl.rv`.

Run `python3 tools/contracts.py stdlib.sdl --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`
by itself. Check that all 73 calls are made during the referring
case’s trials. The other SDL suites can cover a missing call in a
combined report. Keep the seven adapter cases in `tools/test_lab/checks.tsv`.

Run `stdlib.sdl` and the seven `stdlib.sdl_*` suites listed in
[SDL input and output limits](../docs/contract-tests.md#check-sdl-input-and-output-limits)
with `--stage 2 --cases 512 --seed 732951 --sdk-coverage --timeout 1200`.
The suites split the API by behavior. Keep them mapped to `sdl` in
`EXTRA_MODULE_SUITES`. `tests/contract_runner.py` checks their combined
direct calls against the public module and requires a property in every
case. Verify the combined report with `--verify-checks stdlib.sdl`.
Keep independent checks for the compressed sample order, 24-bit widening
and alpha blending at the diagonal shared by two triangles.

Run `python3 tools/contracts.py stdlib.clock_read stdlib.task stdlib.env stdlib.dotenv stdlib.streams stdlib.tracing --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
Keep a live callback before the cancelled one in `test_immediate_callbacks`.
Consume its mark before testing cancellation so a missing invocation
cannot pass both checks. Decode each open span and check the parent ID
even when the target has a different filter from the default.

Run `python3 tools/contracts.py stdlib.log stdlib.tracing --stage 2 --cases 512 --seed 52961 --sdk-coverage --timeout 1200`.
`test_log_levels` sends batches of up to 128 decimal inputs to a child
running the same test. No arguments means the parent. Capture stderr,
excluding SDK probe records, and keep public calls in the parent trial
so they count in the measured process. The trace checks include disabled
filters, span order, C0 and C1 controls and 64-bit JSON fields.

`source_coverage` in `tools/contracts.py` checks that each body in the
snapshot has both a probe and a recorded hit from an individual test.
Run `python3 tests/contract_runner.py` after changing input markers.
In `tests/contracts/support.rv`, `trial_group` prints the driver's
`RUSTV_TEST_CASE` before the first input of each traced group. If
`invoke` times out, `read_results` can identify the last open property
with a valid input sequence. `record_results` keeps the missing status
and attaches a failed replay row only to that property. Preserve the
distinction between a timeout and an ordinary driver failure. Clear the
active input after a group finishes and leave the interrupted row's
coverage empty.

For `--require-all`, every SDK body must also be reached inside `trial_group`
or a kernel input trial. Only measured SDK builds select `PROBE_FEATURES` in
`tools/contract_coverage.py`. The Git, SQLite and temporary file adapters
then depend on the runtime's probe sink. The full SDK emits the shared
regex engine into `rustv_git`. Keep its body and branch instrumentation,
even though the driver's native bindings need none. Compare both graphs
with `python3 tests/sdk/vendor_sources.py` and run
`python3 tools/contracts.py stdlib.regex --sdk-coverage --stage 2`. Both stderr paths in `stdlib/prelude/prelude.rv`
observe the `RustV trial` and `RustV trials done` markers. A process runs
one test, including its worker threads. SDK entry probes emit again if
setup entered a body before its first trial hit. Kernel probes run only
in trials. The runner sets `RUSTV_CONTRACT_PROBES=1` for native coverage
against this SDK so `bootstrap/test_hits.rs` can use the same phase flag.
Keep the flag and replay state in sync. `examples_only` includes hits in
setup and final assertions that no input trial reached.
Run `python3 tools/contracts.py stdlib.bsd_watch --stage 2 --from-input 0 --cases 49 --sdk-coverage`.
The [BSD fixture](../tests/contracts/bsd_device.rv) runs `kqueue.rv`
and `watch_bsd.rv` with the NetBSD and narrower event fields. Use a
scripted clock to check the final timeout slice and 200 ms fallback.
A partial registration must release the queue before the registered
files. Cancellation must skip both waiting and parking.

Use `python3 tools/contracts.py stdlib.fs stdlib.inotify stdlib.watch_windows stdlib.fsevents stdlib.watch_snapshot --measure-stdlib`
to check watcher roots and notification fixtures. For the shared queue, run
`python3 tools/contracts.py stdlib.watch_queue --stage 2 --cases 1024 --seed 1107139`.
`test_watch_queue_sequences` in `tests/contracts/stdlib/watch_queue.rv`
uses one FIFO to check the two lists in `core/fs/watch_queue.rv`.
Check the pending count after every operation, including the wake flag
when a reader needs to signal another waiter.

Run `python3 tools/contracts.py stdlib.watch_queue stdlib.fsevents stdlib.watch_windows stdlib.inotify stdlib.watch_snapshot stdlib.fs_policy --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
These six suites call implementation functions directly. Compare their
measured bodies with `--verify-stage-calls --focused`. Do not treat
private helpers as public exports. In `test_snapshot_bounded_batches`
count each paired rename once even though both maps contain the file.
Keep the independent file watch live after retiring a directory tree in
`test_inotify_batch_boundaries_and_removal`.

Run `make check-watch-events` for the native queue, snapshot and
platform checks. The standalone crate in `tests/programs/storage/watch_events.rv`
includes the generated task cache and gate because the semaphore's
`enter` and `release` methods are private to their parent module. Keep
`stdlib/modules/fs/watch_poll.rv` on the same `task_clock::timeout`
as the watcher. The cancellation test counts wakeups before polling
the successor. A manual poll alone can hide a lost notification.

Run `python3 tools/contracts.py stdlib.fs_lexical --stage 2 --cases 4096 --seed 1107139`.
`test_fs_component_prefixes` records the byte offsets before appending
components. Compare native spelling with `fs.os_equal` so a normalized
path cannot hide changes. `test_fs_verbatim_components` checks offsets
in `core/fs/fs_lexical.rv` on any host. `test_fs_wide_boundaries`
checks every read against the logical end, including when the backing
list still contains additional code units. `make check-standard` runs
`tests/programs/storage/native_paths.rv` against the host adapter.

Run `python3 tools/contracts.py stdlib.color stdlib.text stdlib.url --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
Keep `measure_text` in the generated cases to call the RustV length
functions even when direct calls lower to intrinsics. In the palette
tests compare exact RGB endpoints and compute the distance between
the two fixed colors independently of the reported minimum. The
optimizer may outlast the blocking worker's idle interval. If traces
differ, inspect `Driver.drop` separately from the palette calls.

The `stdlib.palette` fixture uses individual
deterministic proposals because the complete optimizer draws host entropy
and runs 300,000 rounds. Keep the SDK test of the full optimizer as well.

Run `python3 tools/contracts.py kernel.delivery kernel.work kernel.mailbox --seed 3574611 --cases 1024`
for deadline and message ordering. A late signal stays pending after a
timeout. The 64-slot test gets 5,160 bytes plus a checked 16-byte tail
from `tests/contracts/kernel_host.rv`, even at the maximum clock tick.

Run `python3 tools/contracts.py stdlib.initrd stdlib.elf stdlib.pe stdlib.uefi --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
In `test_uefi_paged_entry`, the flat boot record starts at 0x4010 and
the paged record at 0x5000. With 3,921 through 3,936 resource bytes
they end on the same page. Keep the image base relocation alongside
the entry self-reference in `test_uefi_symbol_addresses`. The trials
inspect in-memory files without executing their contents. Check PE
header offsets and section offsets independently. Reject the first
byte in the virtual section that has no file data. Check UEFI
entry names against the address relative to each generated image.

Keep this scan independent of Make and the public registry. The two
functions in `core/music/notes.rv` have distinct music and kernel probes but
each has only one source identity. The same applies to `core/initrd/cpio.rv`
through `stdlib.initrd` and `kernel.initrd`. Run
`python3 tools/contracts.py stdlib.initrd kernel.initrd --stage 2 --seed 1167137 --cases 384 --sdk-coverage --timeout 1200`.
Keep the hand-built records independent of the archive writer. The
kernel fixture uses a duplicate file to reach exact name comparison.
The hosted test spends 112 bytes on the one-letter file header and 124
on the trailer at the 32 MiB boundary. Keep `native_sources`
aligned with `native_algorithms` in `bootstrap/synchronous.rs`.
Match trait defaults and overrides
by owner in `tools/contract_coverage.py` when changing emitted methods.
Run `python3 tools/contracts.py stdlib.streams --measure-stdlib` to
check the nine stream methods. `test_stream_checked_drain` in
`tests/contracts/stdlib/streams.rv` records destination calls in a shared
slot. A bad flush used to advance its revision twice before returning
an error. Check bypass writes, threshold crossings and explicit flushes
with `python3 tools/contracts.py stdlib.streams --replay 0 --sdk-coverage`.
The runner regression also adds a file
outside the build lists and checks that its bodies appear as unassigned.

The measured `trial_calls` total counts each listed entry once. A trial
must enter that name in a test that also references it. In
`tools/contracts.py`, `case_references` follows names of local helpers
even when passed as values, including the two HTTP handlers. It records
one source line per entry and case, preferring the test itself. Keep
line numbers when masking strings. This is a lexical reference. It does
not identify the call site that produced a measured hit. Test Lab
validates the reference lists and recomputes the intersection with
each case’s trial hits when reading a saved report. Simple
`bytes.len` arguments can be lowered to direct reads in `bootstrap/reads.rs`.
Keep a call on a fresh buffer expression to exercise the SDK wrapper.
Child process hits also stay out of parent traces. In
`tests/contracts/lantern/models.rv`, reload the replacement GLB and PNG
in the parent and check their texture bytes after a child rejects a
damaged file. Keep both loads inside the trial so Test Lab can verify
the two loaders. Run `python3 tools/contracts.py lantern --stage 2 --cases 96 --seed 1294137 --sdk-coverage --timeout 1200 --report build/contracts/lantern-review.json`
then `build/contracts/test-lab --verify-checks lantern build/contracts/lantern-review.json`.
Run `python3 tools/contracts.py stdlib.glb stdlib.hash language.callbacks compiler.calls --stage 2 --cases 32 --timeout 900`
to check callback resolution. The hash companion declares a three-argument
`read`. Use `read_octet` for GLB's one-argument locals so the two suites
compile together. `test_callback_name_resolution` checks the bare name,
parenthesized value and callback parameter. `test_compiler_callback_sources`
checks token offsets and both delimiters of a bare argument.

Run `python3 tools/contracts.py stdlib.glb --stage 2 --cases 256 --seed 1643137`
for the direct GLB tests in `tests/contracts/stdlib/glb.rv`. The generated
file has three vertices with a 20-byte stride, a separate index array
and an embedded image. Keep the byte range reader independent of the
decoded views. Replay `18446744073709551614` for the channel fixture.
Clamp its starting offset before adding eight so the end can reach the
largest integer. The generated payload tests image selection and range
only. Lantern tests exercise image decoding. For direct coverage use
`RUSTV_CASES=256 RUSTV_SEED=1643137 build/rustv2 test tests/contracts/support.rv tests/contracts/stdlib/glb.rv compiler/driver_json.rv core/runtime/glb_*.rv --coverage-by-test --lcov build/contracts/glb.info`.
The three GLB files reached 181 lines and 299 of 307 outcomes. The
remaining eight error returns on optional lookups follow a successful
object check on the same value. Leave those outcomes in the totals.

Run `python3 tools/contracts.py stdlib.bytes compiler.types compiler.literals lantern.models --measure-stdlib`.

Run `python3 tools/contracts.py stdlib.elf --stage 2 --cases 512 --seed 192389 --sdk-coverage --timeout 1200`.
In `tests/contracts/stdlib/elf.rv`, keep the ELF32 fixture independent
of the ELF64 writers. The four-byte string table accepts offset 3 for
an empty name and rejects offset 4. Check symbol and relocation errors
at decode time. The ELF32 program headers put data before code and move
the final byte to 0xffffffff with a load bias. For ELF64, change RELA
to REL while keeping the trailing bytes so the test checks whether
the decoder ignores the old addend. Replay `0` for the BSD inline
and ELF section name limits, a symbolic 64-bit zero-fill section and a
128 MiB file size check that shares its one-MiB input across 128 mappings.

Run `python3 tools/contracts.py stdlib.firmware --stage 2 --cases 256 --seed 1080129 --sdk-coverage --timeout 1200`.
In `test_firmware_page_edits`, keep the sparse expansion and raw payload
limits independent. Use 4 KiB chunks to construct the largest fixtures
so the text repetition loop does not dominate measured runs. In the HEX
tests recompute checksums after changing a field. For UF2 use two blocks
ending at 2³² and edit the optional file size in both headers.

Run `python3 tools/contracts.py stdlib.uefi --stage 2 --cases 256 --seed 967973 --sdk-coverage --timeout 1200`.
In `tests/contracts/stdlib/uefi.rv`, compare references to a single
runtime function with a constant in a separate slot. Check the slot
addresses against the PE base relocation table. The zero-fill input
for the 32 MiB linker bound needs less than 4 KiB on disk. The setup
and entry symbols must each identify an executable byte, even if the
ELF reader accepts a zero-size symbol at the section end. The table
cases also check that a discarded target cannot change any bytes.

Run `python3 tools/contracts.py stdlib.uefi kernel.fault --stage 2 --cases 512 --seed 120119 --sdk-coverage --timeout 1200`.
Keep the three public symbol operations in generated trials. Use
synthetic ELF sections to test the half-open ranges and the packed
`RVSYMS01` records from `core/uefi/uefi_link.rv`. Check overlap removal,
zero-size symbols, record offsets and the payload after alignment.

The `kernel` area uses [checked slice tests](../tests/contracts/kernel/fields.rv).
Keep `tools/contract_kernels.py` aligned with `SDL_KERNELS`, the rendering
and audio sources and the `native_algorithms` prelude. `core/native/native_core.rv`
imports the shared runtime for `emit-sync --export-runtime`. Retain it
in snapshots but omit it from the native algorithm list. Run
`python3 tests/contract_runner.py` to compare the two inventories.
Limit that comparison to the body of `native_algorithms`. Check that
each embedded path has the matching label. The earlier search for
`let items =` ran into unrelated SDK modules after the binding became
mutable. The same test checks that the listener suite carries
`core/http/local_listener.rv` into the frozen tree.
Keep `NATIVE_HELPERS` aligned with the conditional codec sources in
`native_algorithms`. The contract build includes all of them even in a
focused run. Their compression exports belong to the SDK. Attribute the
embedded copy to `kernel.native` as private helpers, keeping both probes
and counting each source body once. In the [image tests](../docs/contract-tests.md#check-image-formats),
use explicit byte order for file fields and RGBA output. Host word
loads are appropriate only for comparing two buffers in the same order.
Probe the native module separately from the outer source modules.
Exclude adapters, random draws and fixtures. Emit slices from the frozen
tree with relative paths. `RUSTV_CONTRACT_KERNEL` asks `bootstrap/synchronous.rs`
to compare each embedded native source with its snapshot. Require the
verification marker even without line coverage, since otherwise a
body-only edit could be credited to an old compiler.

Run `python3 tools/contracts.py kernel --stage 2 --sdk-coverage --cases 256 --seed 1295137 --timeout 1200 --report build/contracts/kernel-review.json`
and `build/contracts/test-lab --verify-checks kernel build/contracts/kernel-review.json`.
Run `python3 tools/contracts.py kernel.png kernel.png_chunks kernel.png_deflate --stage 2 --seed 1300137 --cases 384 --sdk-coverage --timeout 1200`
to check the shared PNG code. The PNG reader uses the window-aware
decoder directly. In `tests/contracts/kernel/png_deflate.rv` also exercise
the native prelude's full and prefix entry points. A short stored block
can supply a prefix even when a full decode must report truncation.
Check status 5, zero offsets and an untouched row for both short headers
and short payloads. The private `_truncated` helper belongs to the gzip
reader, which the PNG kernel does not link.
Use `--from-input 0 --cases 66` to cover every row length.
In `tests/contracts/kernel/png_chunks.rv`,
classify each pixel by coordinate independently of the decoder's pass
strides. Update the CRC after changing chunk content so parsing reaches
the intended check. Query the 64 Mi pixel limit with a header and small
buffers. The test never needs to allocate a full image at that size.

Run `python3 tools/contracts.py kernel.virtio --stage 2 --seed 1316137 --cases 384 --sdk-coverage --timeout 1200`.
In `tests/contracts/kernel/virtio.rv`, check the ring through index wrap
and reuse. The callback reserves 0 through 127 for exits, so the last
readable sector in its reply format is `~0-128`. Compare the entire queue
with a saved copy after an unencodable request, an overflowing physical
address or a second read while the first is pending. Try 511, 512 and
513 bytes to distinguish a length fault from a valid sector. For the
[ring byte order](kernels.md#virtio-block-reads), compare the raw request
and completion on both x64 and PowerPC64.

Run `python3 tools/contracts.py kernel.photo kernel.photo_color kernel.photo_transform kernel.photo_grid kernel.photo_scans --stage 2 --cases 256 --seed 1329137 --sdk-coverage --timeout 1200`.
In `tests/contracts/kernel/photo_scans.rv`, construct predictive JPEG
rows from unit differences and reconstruct single-pixel channel layouts
from the intended output. `test_kernel_photo_ink` uses baseline DC
coefficients with quantizer eight. For each group of three inputs keep
the same colors, dimensions and black level across the three encodings.
Check every output channel against integer division and the remainder.
`test_kernel_photo_scan_limit` sends eight scans for each coefficient
and a ninth for the last one. After verifying that scan 513 fails,
replace the final DC correction with a comment of equal length. The
last AC correction at the same byte offset must now work. Reserve the
first 6,144 bytes of `out` for the encoded JPEG and use the rest for
scratch space. The kernel host gives `work` only 4,096 bytes. Run
`python3 tools/contracts.py kernel.photo_color --stage 2 --from-input 0 --cases 240 --timeout 1200`.
In `test_kernel_photo_ac_refinement`, multiply each signed amplitude by
its first horizontal or vertical cosine term. The table uses a quantizer
of 12 and a scale of 1,000. Every expected sample is more than 0.02 from
a rounding tie. At bit 13, a first coefficient of −4 reaches −32,768.
A further AC correction would increase its magnitude and must fail.
The band fixture uses two to sixteen blocks.
Run `python3 tools/contracts.py kernel.photo_scans --stage 2 --from-input 0 --cases 240` to cross those widths
with 8- and 16-bit tables, both refinement methods and all four edits.
In `photo_transform.rv`, compressed ALPH reads only green. The short
uncompressed plane has a pad byte outside its chunk.
In `photo_grid.rv`, keep the VP8 grid at three columns and two rows.
Vary the visible width and height at offsets 26 and 28. Each table stores
16 little-endian CRCs of libwebp 1.5.0 `WebPDecodeRGBA` results. Read those
and the RGBA bytes using `fixture_le32` on both test architectures.

The manifest uses `kernel.native.` for native entries and `kernel.`
for the other kernels. Link a function to the case that checks its
result. For example, `kernel.fields` checks `put_uint` directly while
other suites use it to prepare fixtures. The packed record and typed
region tests exercise built-ins and have no separate entry to link.
Keep `kernel_coverage` separate from SDK and direct source totals, with
the same missed functions as the kernel entry probes. The standalone
Rust host satisfies the site hook locally. Kernel cases run exclusively
inside trials. Check the SDL search filter and stale report rejection
with `python3 tests/test_lab.py --browser`.
`tools/test_lab/view.rv` ranks gaps from trial counts only if the report
has both line and outcome totals for that phase. For older runs use
the combined counts. `lab.js` keeps the complete function index for
searches and cross-section lookups but displays only 50 rows per page.
Laying out thousands of SDK entries on every filter change made large
reports slow. The browser regression checks the partial final page,
a hidden SDK match from a direct-source lookup, and mobile widths.

`tools/contract_kernels.py` lowers the frozen `tests/contracts/kernel_host.rv`
with the native builder when installed, or the selected driver's project
importer. Keep cross-target flags on the final compilation. Check both
guard regions on byte, word, float, workspace and report slices, and
reject a report length above 256 before indexing. The guard fixture
runs both signatures, including empty output and overlong diagnostics,
through `python3 tests/contract_runner.py`. The slice generator
in `tests/contracts/kernel_support.rv` fills bytes from the same indexed
draws on both byte orders. Check every length with
`python3 tools/contracts.py kernel.fields kernel.typed --stage 2 --from-input 0 --cases 513`.

`tests/contracts/kernel_host.rv` gives each input fresh storage. Export
`test_kernel_*` for byte slices or `test_kernel_typed_*` for typed arrays.
Return zero on success or the byte count from `violation` on failure.
`kernel.serial_editor` compares `core/native/native_input.rv` with two stacks of
scalar IDs. Keep the 4,120-byte capacity test on the larger slice in
`tests/contracts/kernel_host.rv` so the over-limit region is representable.
Run `python3 tools/contracts.py kernel.serial kernel.serial_editor --stage 2 --seed 91288 --cases 1024`.
Run `python3 tools/contracts.py kernel.events kernel.controls --stage 2 --seed 82795 --cases 1024`.
On SDL upgrades compare the category bytes with `SDL_GetEventCategory`
in `src/events/SDL_categories.c`. Check the scancode bitmap and keypad
rows against `SDL_GetDefaultKeyFromScancode` and `SDL_ConvertNumpadKeycode`
in the pinned SDL sources. Reverse lookup prefers the plain hash key to
Shift+3. In `stdlib/sdl/src/gamepad.rv` the fallback for a scaled value
outside the validated endpoints remains unobserved.
Run `python3 tools/contracts.py kernel.console kernel.samples --stage 2 --cases 512 --seed 1473137 --from-draw 0 --sdk-coverage --timeout 1200`.
In `test_kernel_pcm_overlap`, compare the expanded frame with an
independent signed scale and check the remaining bytes after contraction.
Mode 2 takes the high word of a signed result. The two other modes round
ties to even. In `test_kernel_console_cells`, the reference rows include
the blank top and bottom of each cell. A partial UTF-8 sequence must
leave the cursor in place.

Run `python3 tools/contracts.py kernel.channels kernel.samples --stage 2 --seed 317582 --cases 1024`.
When the SDL mixer changes, check its private calls in
`test_kernel_channel_limits` as well as the two public wrappers. The
separate SSE3 and ARM flags are both required by `convert_channels`.
The combined kernel run emits every suite into one module, so an
argument mismatch here also prevents unrelated kernel tests from running.

`tests/contracts/kernel/channels.rv` records which speaker pairs should
connect independently of the conversion code. It derives gain from
isolated impulses, then predicts the generated mix. Keep the separate
PCM rotation and half-gain checks for exact sample values. Run the same
suites under PowerPC64 for the opposite host byte order. Internal sample
failures after format validation remain unobserved.

Run `python3 tools/contracts.py kernel.channels kernel.samples --stage 2 --cases 512 --seed 1651137 --sdk-coverage --timeout 1200`
and `python3 tests/sdk/kernel_byte_order.py kernel.channels kernel.samples --stage 2 --cases 256 --seed 1651137`.
Keep the direct `sdl_convert_audio_arm64` calls in `test_kernel_speaker_matrix`
on all hosts. For the front right channel of 4.1 to quad, the mixer
rounds the right product first in separate buffers except on the last
frame. Use a widened calculation for the other product and the sum.
The two fixed input pairs distinguish the orders by one binary32 step.

Run `python3 tools/contracts.py kernel.color kernel.pointer kernel.frames --stage 2 --seed 1177137 --cases 1024 --sdk-coverage --timeout 1200`.
Keep the 4:2:0 byte model in `tests/contracts/kernel/frames.rv`
independent of the layout helper. A touched chroma group intersects the
luma patch even when only one pixel falls inside. Check the entire frame
and both buffer guards. The color suite reads padded matrices in target
byte order. Repeat with
`python3 tests/sdk/kernel_byte_order.py kernel.color kernel.pointer kernel.frames --stage 2 --seed 1177137 --cases 512`
using the PowerPC64 setup below.

Run `python3 tools/contracts.py kernel.wave --stage 2 --cases 1024 --seed 1128177`.
The directory fixture in `tests/contracts/kernel/wave.rv` ends its last
chunk at byte 73. The preceding odd data chunk must skip its own pad.
Check both the error and the first untouched output byte for compressed
frames. Replay `4` in `test_kernel_wave_seek_limits` for the signed stream
boundary fixed in RustV-SDL `98723ff1`. The eight-byte RIFF header fits,
but the four-byte WAVE tag would cross the limit. Check the request before
calling the next step. With seed `1142137` the x86-64 and emulated big-endian
PowerPC64 runs reached all 446 measured lines and 380 of 382 branch outcomes.
The remaining outcomes are copy failures after input and output validation.

Run `python3 tools/contracts.py kernel.masks kernel.formats kernel.frames --stage 2 --seed 7844581 --cases 1024`.
`tests/contracts/kernel/masks.rv` models packed pixel words from the
channel names. Use a different draw for unpacking so inverse mistakes
cannot cancel. `rgb24`, `bgr24` and the four 32-bit aliases describe
memory order. Check the big-endian cases in `sdl_pixel_masks` and
`sdl_rgb_format` with `python3 tests/sdk/kernel_byte_order.py --stage 2 --cases 128 --seed 1154137`.
The script needs the PowerPC64 musl Rust target and `qemu-ppc64`. Its
compiler and packed record generator use the host SDK. Only the adapter
receives cross-compilation flags. Keep byte-by-byte fixtures independent
of the native load helpers so a reversed fixture and reader cannot agree
on a broken layout. See the [byte order checks](../docs/contract-tests.md#check-byte-order-on-powerpc64).

Run `python3 tools/contracts.py kernel --stage 2 --cases 256` after ABI
changes. `make check-contracts CONTRACT_FLAGS=--require-all` also fails on
helpers, compiler lines or branch outcomes missed by input trials. Keep the native
platform and emulator checks for behavior outside the slice adapter.

Run `python3 tools/contracts.py stdlib.binary stdlib.cli stdlib.color --stage 2 --from-input 0 --cases 256 --sdk-coverage --timeout 2400`.
Use a consecutive sweep to check every final varint byte and all 216
fixed cube colors. The terminal tests deliberately avoid gray ramp
entries tied with a lower cube index. In `test_cli_last_choice`, split
the switches around a choice argument so the count has to accumulate
across both groups and stop at 255.

Run `python3 tools/contracts.py stdlib.binary --stage 2 --cases 512 --seed 1051537 --sdk-coverage`.
In `test_binary_restored_limit`, replay 0 for a one-byte frame restored
with a zero limit. Keep the successful control using the original decoder.
Exercise both a canonical length above the limit and a redundant last
group following the same incomplete prefix. See `core/binary/binary.rv` and
`tests/stages/binary_layouts.py` for the implementation and independent
field vectors.

Run `python3 tools/contracts.py stdlib.source stdlib.packed language.packed kernel.records --stage 2 --cases 4096`.
Both programs use `tests/contracts/packed_fixture.rv`. Keep the byte
calculation in `packed_reference.rv` independent of bit-field helpers.
`tools/contract_kernels.py` runs `packed_kernel.rv` in the temporary
directory with the selected SDK, then includes the generated source
in the slice build. Check the whole destination after rejected writes.
`kernel.packed` separately tests SDL pixel conversion.

Run `python3 tools/contracts.py compiler.type_inputs compiler.types compiler.headers --stage 2 --seed 413688 --cases 1024`
for the generated type, signature and array checks. Preserve absolute
token positions across shifted prefixes and truncated lists. In
`tests/contracts/compiler/type_inputs.rv`, keep valid array sizes within
the 32-bit limit in `decimal_length`. A shift in parentheses inside the
dimension must not close the array type.
Run `python3 tests/compiler/compiler_fuzz.py --arguments --native --seed 0 --cases 1024`.
Keep the expected public counts independent of `bootstrap/standard.api`.
The UTF-8 prefix before a call distinguishes byte offsets from columns.
Only extend the valid seeds after selecting the original sample and alias,
so malformed inputs still reproduce. `typed_arguments` wraps function
values in tuples because a direct `fn` parameter denotes a borrowed callback.
Group native checks by import header to avoid combining unrelated `api`
aliases. Run `python3 tools/contracts.py language.diagnostics --seed 481553 --cases 1024`
for the RustV generator that checks counts against the selected driver.
After changes to `constrain_try_block` or `constrain_payload` in
`compiler/instructions.rv`, run
`python3 tools/contracts.py language.control language.diagnostics --from-input 0 --cases 128 --stage 2 --timeout 1200`.
The diagnostic pairs change only a parameter type. Keep the source
prefix separate from the marked token so a failure on the second
`?` cannot pass with the span of the first. The control tests use a
slot to observe deferred actions across a callback and nested handlers.
Input 16 exercises an empty source. Generate an invalid index directly
in that case to avoid taking a remainder with a zero divisor.

Run `python3 tools/contracts.py language.diagnostics --stage 2 --seed 1056457 --cases 256 --timeout 1200`
after changing `compiler/value_checks.rv`. In `test_language_operand_diagnostics`
the positive program and the invalid program share their body. Keep the
source location independent of the diagnostic text and include multibyte
characters on the same line. Replay 0 covers all 20 forms.

Check `compiler/source_sites.rv` with both offset lists and real modules.
`tests/contracts/compiler/source_sites.rv` records scalar positions while
constructing the input. Include repeated end offsets, reverse order and
an empty label list for errors. `tests/contracts/language/source_sites.rv`
uses the selected driver through the generated suite list in
`tools/contracts.py`. The expected table comes from the source rows,
independent of the compiler's byte scan. Keep paths bounded in long runs.
Run `python3 tools/contracts.py compiler.source_sites language.source_sites --stage 2 --seed 1528137 --cases 256 --sdk-coverage`.
`compiler.types` also exercises `type_argument_issue` with counts too
large to materialize as input files, including the maximum `int`.

Use `python3 tools/contracts.py compiler.shapes compiler.shape_inputs --stage 2 --seed 937154 --cases 1024`
to check `compiler/shapes.rv`, `trait_arguments.rv` and `type_uses.rv`.
The expected trees come from the construction order of the tokens.
Replay `0` for depth 96 and 97. The bootstrap check runs
`python3 tests/compiler/compiler_fuzz.py --shapes --native`. Use `--seed 9 --cases 1`
to check separate UTF-8 spans for two identical type arguments. Keep
the expected spans independent of the compiler's own tokenization.

Run `python3 tools/contracts.py compiler.constructor_inputs language.diagnostics --stage 2 --replay 7`
and `python3 tests/compiler/compiler_fuzz.py --constructors --native --seed 0 --cases 340`.
The former checks field and variant lookup bounds, spelling ties and
the JSON `help` array. The latter uses 34 source templates. Payload
calls highlight the variant, while omitted payloads and missing fields
highlight the owner. Keep both forms with explicit type arguments.
`bootstrap/constructor_checks.rs` excludes supplied keys before calling
the RustV spelling scorer. A second import of the same name is not a tie.

Use `python3 tools/contracts.py language.diagnostics --stage 2 --replay 0`
for the restricted generic constructor. In `bootstrap/parser.rs`,
`read_arguments` receives the first token of the call before consuming
its arguments. Pass that token to `Declarations::value` so the privacy
diagnostic marks the constructor name even after a type argument list.
Run `python3 tests/compiler/compiler_fuzz.py --fields --native --seed 0 --cases 270`
to compare all stages. Keep the method in a second file of the defining
module and the caller outside it. The two files must share private fields.

Run `python3 tools/contracts.py language.diagnostics compiler.record_rules compiler.diagnostic_spans --seed 762010 --cases 96`
to check field modifiers and diagnostic locations together. In
`test_language_record_migrations`, compare offsets against the byte length
of the generated prefix and columns against its last line in scalars.
Keep the first checkpoint inside the preceding UTF-8 character.

Run `python3 tools/contracts.py compiler.snapshots compiler.declarations compiler.headers compiler.graphs --seed 6914378 --cases 1024`,
`python3 tests/compiler/edit_sessions.py` and `python3 tests/stages/incremental.py`.
Return no body spans when an opening brace is stale. An unmatched closing
brace cannot finish a block declaration in `compiler/dependencies.rv`.
Keep `bootstrap/frontend.rs` and `bootstrap/dependencies.rs` aligned.
The spelling matcher supports at most two edits and reports three for
larger distances at that threshold.

Run `python3 tools/contracts.py compiler.dispatch compiler.calls compiler.callbacks compiler.parameters compiler.types --seed 524122 --cases 1024`
plus `python3 tests/stages/method_checks.py`, `python3 tests/stages/invocations.py` and
`python3 tests/stages/capabilities.py`. Match the saved receiver in
`bootstrap/ir.rs` even if setup is empty. Keep `call_width` aligned with
`Integer::named` and the five columns in `compiler/targets.rv` aligned
with `TARGETS` in `bootstrap/capabilities.rs`.

Run `python3 tools/contracts.py compiler.expressions compiler.operators compiler.constants compiler.syntax --stage 2 --cases 512 --seed 1199137`
for operator rendering and token boundaries. Keep literal expected
fragments in `test_compiler_operator_fragments`. `binary_pair` uses the
same three helpers as the general emitter. Comparing those two results
alone would miss a shared spelling error. For the compiler rows in
`tools/test_lab/checks.tsv`, verify each named target in the specific
case's references and trial hits after a measured compiler run.

Run `python3 tools/contracts.py compiler.expressions --stage 2 --sdk-coverage --seed 1382137 --cases 256 --timeout 1200`.
In `test_compiler_postfix_bounds`, record the expected positions while
building the suffixes. A method reader starts after its name, a call or
index reader starts at the opener and propagation advances past `?`.
Keep the failure in the middle of some chains to test early termination.
Run `python3 tests/stages/receiver_types.py` and `python3 tests/stages/tuples.py`
with the rebuilt stages.

Run `python3 tests/compiler/compiler_fuzz.py --collections --native --seed 1400000 --cases 1024`
and `python3 tests/stages/collection_literals.py`. A bare
`let x = map[1.0 => 2];` inside a function used to pass all three fast
checkers. Include a case with no later use of the map so a bound from
a lookup cannot hide a missing constructor constraint. Run
`python3 tools/contracts.py language.diagnostics language.iteration compiler.callbacks --stage 2 --cases 128 --seed 1266137 --timeout 1200`
to check inferred keys, spread order and synchronous callback forwarding.
Run `python3 tools/contracts.py language.iteration compiler.literals compiler.literal_bounds --stage 2 --cases 1024 --seed 1573137`
for the literal parser and assignment checks. In `literal_part` the
slot revision is the exact operand index. Each trial fails every key,
value, spread or element in turn. Independently check which duplicate
wins and that propagation leaves the original collection intact.
For `sync_callback`, build the expected comma list with repetition and
check that both borrowed forms skip the use scan, including 256 arguments.

Run `python3 tools/contracts.py compiler.literal_bounds compiler.literals language.generics --stage 2 --cases 512 --seed 1254137`.
Substitute a reader at each operand position, including the count and
map value. These direct helper tests can violate assumptions that the
source parser normally enforces. For callback resolution keep the
local and declaration names equal in `test_language_callback_precedence`.
Run `python3 tools/contracts.py compiler --stage 2 --cases 512 --seed 1254137 --sdk-coverage --timeout 1200 --report build/contracts/literal-review.json`
then `build/contracts/test-lab --verify-checks compiler build/contracts/literal-review.json`
to verify the loop, record and collection checks against their own trials.

Run `python3 tools/contracts.py compiler.task_report --stage 2 --from-draw 0 --cases 256 --seed 1643137`
to check the four task formatters with escaped names and maximum
counters. The formatters receive text after escaping. Run
`python3 tests/stages/runtime_sites.py` to check escaping and the
8 MiB byte limit through the drivers. The exact-size snapshot includes
multibyte text. Require unchanged JSON bytes, the same formatted lines
as the small snapshot and empty stdout on both rejection paths.

Run `python3 tools/contracts.py compiler.entrypoints compiler.dispatch --stage 2 --from-input 0 --cases 256 --measure-stdlib --timeout 1200`
for the archive and backend policies in `compiler/entrypoints.rv` and
capability rows in `compiler/targets.rv`. Check both callbacks independently
when workers are disabled. Include 0, 8, 9 and `MAX_INT` CPUs and duplicate
or partial SDK feature lines. Exercise target lists with zero through six
bytes. Only five positions may produce names. Unknown columns must use
the fallback diagnostic and plain text must skip JSON quoting. Use the same sweep
for `valid_target` to cover U+0000 through U+00FF in target names.
Reject missing or duplicate identity fields before opening the version file.
The same input window exercises crate selectors in `compiler/targets.rv`.
In `test_compiler_crate_limits`, n distinct files at one version must yield
n suffix keys and two shared labels for n > 0. Both shared labels become
ambiguous at the second file. An empty directory must yield no keys.

Keep `test_compiler_standalone_host` linked to `compiler.standalone_host`
in `tools/test_lab/checks.tsv`. Its first four inputs cover test mode
and output presence. Reject incomplete native and SDL commands while
leaving the alternate Lantern form for its own parser.

Run `python3 tools/contracts.py compiler.portable_cache compiler.portable_export compiler.portable_runtime --stage 2 --from-input 0 --cases 256 --measure-stdlib --timeout 1800`.
Input zero in `test_cache_mode_selection` covers all 256 flag masks. Each
trial also checks the translation-only combination and each single-bit
change because a random batch can miss that combination entirely.
Keep manifest errors inside `test_program_manifest_fields` and check the
values delivered before rejection. In `test_launch_selection`, arguments
after `--` must leave the optional preview frame unset. Exercise the
error ordering and starter argument counts with
`python3 tools/contracts.py compiler.launch_plan compiler.new_project --stage 2 --cases 256`.
Keep a final marker
without a newline in `test_runtime_manifest_limits` so the cache planner
and linker must agree after export. Check the exact callback prefix in
`test_runtime_inventory_limits`, including the failed file. The tests
use synthetic manifests and do not require the selected target toolchains.

Run `python3 tools/contracts.py compiler.project_fields --stage 2 --cases 256 --seed 1643137 --measure-stdlib --timeout 1800`
to check the import protocol and project discovery. The callbacks in
`tests/contracts/compiler/project_fields.rv` stand in for directory I/O.
Keep the visit counts and order assertions. A correct answer alone can
hide reads beyond the first hit or past the search budget. Only the
bounded callback fixture uses `MAX_INT` for the search depth.

Run `python3 tools/contracts.py compiler.project_manifest compiler.project_fields --stage 2 --cases 256 --seed 1643137 --measure-stdlib --timeout 1800`
to measure both halves of the manifest protocol. In
`tests/contracts/compiler/project_manifest.rv` keep the generated
field failures inside `trials`. A malformed field has to pass the
outer table checks before it exercises the error return in its own
reader. Check workspace order and dependency sort order separately.
The tree fixture starts after TOML parsing. Use
`python3 tests/compiler/projects.py` for project files on disk.

Run `python3 tools/contracts.py compiler.project_graph compiler.project_lock compiler.project_manifest --stage 2 --cases 256 --seed 2080137 --measure-stdlib --timeout 1800`
for graph, lock and program validation. Keep the callbacks in
`tests/contracts/compiler/project_graph.rv` lazy. Cycle diagnostics
take priority over the visit budget. In `project_lock.rv`, the recorded
reads must include the failing file and stop there. In
`project_manifest.rv`, ordinary path validation rejects a colon before
the four archive digits are checked. Test both diagnostics.

Run `python3 tools/contracts.py compiler.library_plan --stage 2 --cases 256 --seed 2074137 --measure-stdlib --timeout 1800`
to check `compiler/library_plan.rv` and the shared version recognizer in
`compiler/targets.rv`. The generated invalid versions include empty
components and duplicate build separators. The inventory function
receives validated checksum lines. Test file order and spelling here
and keep ZIP integrity checks in `stdlib.library_archive`.

Keep `test_program_final_field` and `test_program_job_limits` in
`tests/contracts/compiler/portable_packs.rv` alongside the generated
manifest and selection tests. Verify the value delivered at the final
NUL and the number of callbacks before the first error. Check the
budget with zero work, zero reported capacity and maximum counts
without multiplying unbounded dimensions. The CLI still accepts only
one through 64 jobs. The larger values exercise the planner directly.

Run `python3 tools/contracts.py compiler.portable_options compiler.portable_packs --stage 2 --from-input 0 --cases 256 --measure-stdlib --timeout 1200`.
The portable argument tests distinguish an opaque OS argument from a
missing option value. Once forwarding starts, every index must refer
to the original argument vector in order. Check all value-taking flags,
including the error returned by the jobs parser. In `test_pack_limits`
vary the archive count from 0 through 66. Check the full sequence of
requested names, including a missing final archive. Explicit job
counts are capped by the work left, automatic counts by three as well.

Run `python3 tools/contracts.py compiler.entrypoints --stage 2 --from-input 0 --cases 5280 --measure-stdlib --timeout 1200`.
In `test_compiler_import_order`, vary the embedded flags independently
and compare exact prelude imports. Check the SDK helper even after a
partial module has ruled out the small SDK. Full SDK programs with a
RustV entry point can use workers. Hosts still supply their own executor. Include `process` in
the local set because SDK location and runtime choice are independent.
Pair this test of
`compiler/entrypoints.rv` with `python3 tests/stages/runtime_selection.py`
when changing the Rust seed or the set of local adapters.

Run `python3 tools/contracts.py compiler.reads language.storage --stage 2 --sdk-coverage --seed 1386137 --cases 256 --timeout 1200`.
In `test_compiler_read_cutoffs`, compare the emitted join with the
pieces recorded while building the tokens. A computed piece, subscript
or separator must disable borrowing even at the end of the list.
`test_join_snapshots` checks that evaluation order at runtime. Keep the
list and separator mutations in the expression under test so the compiler
has to preserve the old values while evaluating the next argument.

`test_list_edit_trace` and `test_ordered_edits` in
`tests/contracts/language/storage.rv` use independent fixed-size models.
Keep three draws per step so a replay retains the same edits after a
change to one operation. Check snapshots before reusing expected values.
`map_get_before` must distinguish no predecessor from a predecessor whose
value is `none()`. Run `python3 tools/contracts.py language.storage --from-input 0 --cases 256 --stage 2`.
`test_byte_view_edits` starts the slice at a nonzero offset. Keep the
parent and a saved slice alive and create chunk and window views before
the first replacement. Complementing the next byte distinguishes a
snapshot from a traversal that sees later writes.

Run `python3 tools/contracts.py compiler.control compiler.deferred_reads compiler.types compiler.reads --stage 2 --cases 512 --seed 1210137 --sdk-coverage --timeout 1200`.
For repeated pattern rows, `test_compiler_nested_pattern_budget` in
`tests/contracts/compiler/control.rv` needs one visit per row for each
axis and the final gap. Check one visit short as well. The retry
test in `deferred_reads.rv` must distinguish the new slot number
from the original constraint ID. Use an ID ending at `MAX_INT`.
Keep truncation cases in `types.rv` and `reads.rv` inside trials so
the report covers both early refusal and the complete result.

Run `python3 tools/contracts.py compiler.expressions compiler.operators compiler.syntax --seed 582010 --cases 1024`
and `python3 tests/stages/binary_expressions.py`. `binary_expression` returns
empty text for invalid postorder plans. Reject forward references and
repeated operands before rendering. Folding can leave unused leaves,
but every remaining operation except the root must have one parent.
`test_compiler_operator_lookahead` in `tests/contracts/compiler/operators.rv`
uses a table of scanner spellings for updates. Keep the distinction between
`<` followed by `<=` and `>` followed by two separate tokens. Run
`python3 tools/contracts.py compiler.operators compiler.syntax --stage 2 --cases 512 --seed 823581 --sdk-coverage`
to check trial hits in `compiler/operators.rv` and `assignment_at`.
Seed `833762` with 256 draws previously left the last `bit_update` arm
to a fixed example. Keep a generated pair of equal non-angle tokens
followed by `=` in each trial. The `&& let` separator and identifiers
like `let42` run as a pair, even with `--cases 1 --seed 1`. Check that
minimum with `python3 tools/contracts.py compiler --stage 0 --cases 1 --seed 1 --sdk-coverage --timeout 1200`.
Verify the compiler alone with
`python3 tools/contracts.py compiler --stage 2 --cases 256 --seed 833762 --sdk-coverage --timeout 1200`.

Run `python3 tools/contracts.py compiler.literals compiler.interpolation compiler.tables --seed 522128 --cases 1024`
for digit separators, suffix boundaries and decimal overflow. The table
reader derives the integer width from its destination. The RustV readers
share `float_separators` and the seed has the same rule. Exercise these
helpers directly because normal scanning can reject malformed tokens
first. Rebuild the three stages and run `python3 tests/stages/literals.py`,
`python3 tests/stages/integer_math.py` and `python3 tests/interop/native_library.py`.

Run `python3 tools/contracts.py compiler.pattern_items compiler.patterns compiler.match_bindings --stage 2 --cases 768 --seed 1349137 --sdk-coverage --timeout 1200`.
`test_pattern_truncated_fields` passes each proper prefix of the field
sequence to the reader. Keep the absolute offsets, including the
comma before a missing closing parenthesis and the final rest marker
without a brace. The nested callback must only consume its own capture.

Run `python3 tools/contracts.py compiler.match_product compiler.match_columns compiler.match_ranges compiler.match_history compiler.pattern_items compiler.match_bindings compiler.match_coverage compiler.match_arms language.patterns --stage 2 --seed 1276137 --cases 512 --timeout 1200`
after rebuilding the compiler. Repeat with stages 0 and 1 and run
`python3 tests/stages/pattern_coverage.py`. The helper test deliberately
sends a list to the direct renderer to check its false guard. The language
test matches five list shapes through the normal extraction path and
records whether a user guard ran.

The limits cases in `compiler.match_history`, `compiler.match_coverage`
and `compiler.match_product` use independent counts for child levels,
slots, fields and constructor ranges. Keep the full word as the missing
integer, including zero and the maximum. The opaque slot check can use
that entire range. Only pass allocated child indices to a traversal.
Run `python3 tools/contracts.py compiler.match_history compiler.match_coverage compiler.match_product --stage 2 --seed 2020137 --cases 256 --timeout 1500`.

Use `python3 tests/compiler/compiler_fuzz.py --projections --native --seed 1900000 --cases 2112`.
Every 352 seeds cover 16 pairs of valid and invalid programs for
tuple widths 2 to 12. Keep the invalid index and the field outside
the tuple distinct. The index 4,294,967,295 is syntactically valid
and should reach the type checker. The next integer must fail parsing.
For the compiled values run `python3 tools/contracts.py language.updates --stage 2 --seed 1374137 --cases 512`.
Keep the observation slot in `test_language_projection_receivers`
so a failed lookup cannot silently evaluate a method argument.

Run `python3 tests/compiler/compiler_fuzz.py --pattern-bounds --native --seed 1710000 --cases 1536`.
Each set of 96 seeds exercises six accepted and six rejected variants for each
RustV integer type. Keep the older `--patterns` seed mapping stable.
The native check type-checks accepted programs. Use
`python3 tools/contracts.py language.patterns --from-input 0 --cases 65536 --timeout 1500`
to execute every 8- and 16-bit pattern input. Also use the regular
boundary corpus for the high bits of 32- and 64-bit words.

Run `python3 tests/compiler/compiler_fuzz.py --patterns --native --seed 1500000 --cases 1440`
to compare missing-pattern diagnostics and emitted code across stages.
Four consecutive seeds starting at a multiple of four share one
partition. Keep the gap to one cell, even for signed and unsigned
endpoints, so there is only one correct missing pattern. The separate
RustV test `test_match_product_witness` in
`tests/contracts/compiler/match_products.rv` reconstructs that kind of
gap from the projected columns, checks the exact search budget and
requires an inconclusive result for inconsistent row counts.

Run `python3 tools/contracts.py compiler.match_products compiler.match_product --stage 2 --from-input 0 --cases 1024`
for `test_match_nested_products`. Keep all constructors present even
when the byte under test excludes them. This makes the expected
witness precise. Each row in `compiler/match_product.rv` costs eleven
projection cells for this shape, including the outer tuple. A layout
one cell short and a search with zero budget both return `none()`.

In `test_coverage_payload_positions`, keep a positional constructor with
only bindings or wildcards. Unit variants and named fields take different
branches in `compiler/match_coverage.rv`. Checking a literal field alone
misses the successful return after the positional loop. Reproduce with
`python3 tools/contracts.py compiler.match_coverage --stage 2 --seed 1303137 --cases 512`.

Run `python3 tests/compiler/compiler_fuzz.py --callbacks --native --seed 1601600 --cases 3200`
and `python3 tools/contracts.py language.callbacks language.generics compiler.closures compiler.callbacks --stage 2 --cases 1024 --seed 1334137 --sdk-coverage --timeout 1200`.
In `generate_callbacks` each 32 seeds exercise 16 valid and invalid pairs.
Use at least 320 consecutive seeds for calls of every width from zero to
nine. Preserve the type parameters after the sample name when grouping
native checks. The `send` cases include generic functions. Keep the runtime
tests in `tests/contracts/language/callbacks.rv` separate from the pure
renderer checks in `tests/contracts/compiler/closures.rv`.

Run `python3 tools/contracts.py compiler.parameters compiler.callbacks compiler.closures compiler.calls --seed 6136177 --cases 1024`
and the `named_arguments`, `default_arguments`, `closure_types` and
`function_values` scripts under `tests/stages/`. A missing slot is below the
parameter count. `argument_steps` reports the count itself for a stale or
duplicate position. `bootstrap/named_arguments.rs` checks this before
looking up a parameter name. Keep the seed and RustV renderers aligned.

Use `python3 tools/contracts.py compiler.callbacks compiler.bounds --stage 2 --cases 256 --seed 2071137 --measure-stdlib --timeout 1800`
for the callback and trait limits. `test_callback_cycle_limits` adds a
back edge to a path with two tails, then closes the whole chain. The
callback graph permits missing vertices. `inherited_bounds` expects
resolved parent indices and one mask per node. Keep those fixtures
separate and exercise bit 63 with a valid parent.

Run `python3 tools/contracts.py compiler.callbacks compiler.calls compiler.control compiler.graphs --seed 4887125 --cases 1024`
for callback classification, single-use forwarding and direct calls. The
scan in `compiler/calls.rv` includes both braces in its 128 tokens. Keep
repeated edges and pass absolute name positions to the lookup callback.
For `scalar_signature` in the same file, run
`python3 tools/contracts.py compiler.control --stage 2 --cases 256 --seed 1019603`.
The slot callback is immutable. Reject unexpected indexes from inside
it and move an invalid field through each tuple to detect skipped
reads. Cover non-generic functions and early returns inside trials.
`tests/stages/direct_calls.py` emits `tests/contracts/language/generics.rv`
with `tests/contracts/support.rv`. Keep the eight-field tuple on the
scalar path and the nine-field tuple on the asynchronous path. Run the
program checks with `python3 tools/contracts.py language.generics --cases 1024 --seed 1022479`.

Run `python3 tools/contracts.py compiler.inference compiler.type_diagnostics --stage 2 --cases 512 --seed 1193137`
and `python3 tests/stages/inference_holes.py`. For the direct formatter
boundary replay `compiler.inference --replay 18446744073709551615`.
The original `index + 1` overflowed in `compiler/inference.rv` when
a test supplied the largest slot. This is a synthetic helper input.
Source programs use positions in a real argument list. The one-based
spelling still fits in a diagnostic string.

Run `python3 tools/contracts.py compiler.solver compiler.inference compiler.bounds --seed 27824 --cases 1024`
and `python3 tests/stages/inference_graphs.py`. Check `type_parts_fit` before
indexing a term or expanding its descendants in `compiler/inference.rv`.
Test a missing root, a short child table and a valid last argument. The
solver must skip incomplete constraints and preserve independent links.

Run `python3 tools/contracts.py compiler.matrices compiler.control compiler.patterns --seed 621705 --cases 1024`
and `python3 tests/stages/pattern_coverage.py`. Keep the 512 rows and 48 axes in
`compiler/coverage.rv` and `bootstrap/coverage.rs` aligned with the
projection in `bootstrap/pattern_matrix.rs`. Reject bad intervals before
pruning wildcard rows. State 2 means an unknown result. The rectangle
oracle can fill in zero for the unvisited suffix of the first gap.

Run `python3 tools/contracts.py compiler.diagnostics compiler.control compiler.headers --seed 481099 --cases 1024`,
`python3 tests/stages/recovery.py` and `python3 tests/stages/source_diagnostics.py`.
Nested returns and guards must preserve the outer token positions. A
broken binding used later forces body recovery. A safe removal ends
after the semicolon and keeps any preceding completed block.

Run `python3 tools/contracts.py compiler.patterns compiler.control compiler.syntax --seed 4828125 --cases 1024`
and `python3 tests/stages/pattern_coverage.py`. The pattern parser leaves a
single colon for a type annotation. A second colon introduces named
fields. Check that an incomplete payload stops at the original end
position, including after a shifted prefix.

Run `python3 tools/contracts.py compiler.interpolation compiler.literals compiler.scanner --seed 531343 --cases 1024`,
`python3 tests/compiler/interpolation.py` and `python3 tests/stages/format_fields.py`.
Only the outermost nested quotes need masking in
`compiler/nested_strings.rv`. Check byte offsets after non-ASCII
prefixes, especially when the last field is incomplete. The percent sign
consumes one column inside a zero-padded field.

Run `python3 tools/contracts.py compiler.primaries compiler.statements compiler.syntax --seed 112030 --cases 512`
for the statement and primary tags, diagnostics and absolute cursors
returned by `compiler/syntax.rv`. A visible collection binding requires
a complete constructor suffix. Keep incomplete expressions and truncated
assignment operators in the generated cases.

Run `python3 tools/contracts.py compiler.dispatch compiler.record_metadata compiler.reads compiler.transfers --stage 2 --cases 512 --seed 1223137`.
Count dependency lookups as well as emitted names. A repeated lookup
can be hidden by the output set. Pair generic names and bounds only
over the shared prefix for readers and writers. Verify both the name
table and the field count because aliases share a positional slot.
Keep truncated comparisons in `trials` so the out-of-range returns
are exercised with generated inputs.

Compare compiler references against the trial hits of the same case.
A hit from a fixed example or a different test can hide a missing trial.
Run `python3 tools/contracts.py compiler --stage 2 --cases 256 --seed 1643137 --measure-stdlib --timeout 1800 --report build/contracts/compiler-only.json`.
For a smaller replay use `compiler.headers compiler.literals compiler.syntax`.
A function header has length parameter owner zero. The byte escape test
checks the ASCII cutoff at 127 and the pattern tests straddle depth 96.
Use `compiler.entrypoints` to check both orders of a service import and
a module that requires the full SDK, with the provider present or absent.

Run `python3 tools/contracts.py compiler.transfers compiler.reads --seed 961711 --cases 1024`
and `python3 tests/stages/value_transfers.py`. The return and last-input scans
in `compiler/transfers.rv` include a token at distance 64. The local-list
scan starts at the first token after the declaration and stops before
distance 384. Keep closing delimiters on both sides of those limits.
Run `python3 tools/contracts.py compiler.reads --stage 2 --cases 1024 --seed 1131137`.
In `test_compiler_variant_arguments`, a trailing comma can close the
payload loop. Keep unit variants, quoted local names, rejected payload
reads and partial qualifications inside trials so the coverage report
checks both outcomes in `rebind_argument` after a compiler change.

Run `python3 tools/contracts.py compiler.borrowed compiler.reads compiler.view_reads --seed 88311 --cases 512`
and `python3 tests/stages/borrowed_reads.py`, `python3 tests/stages/indexed_reads.py`
and `python3 tests/stages/buffer_reads.py` for borrowed reads. Generated inputs
in `tests/contracts/compiler/borrowed.rv` distinguish a token, its
resolved local and a checked integer. Keep calls in the second argument
on the snapshot path when they could change the receiver. Reproduce
the empty-expression regression with `python3 tools/contracts.py compiler.borrowed --stage 2 --replay 0`.
Both `compiler/reads.rv` and the stage 0 path in `bootstrap/reads.rs`
need a nonempty expression for the temporary byte length fallback.
The argument count comes from the checked call. A comma inside a
nested call does not introduce a second argument.

Run `python3 tools/contracts.py compiler.bounds compiler.calls --seed 265411 --cases 1024`
to check method selection, parameter suggestions and `where` insertion
positions. Keep the concrete type table independent of the implication
rules. A numeric bound permits comparison even when it cannot establish
total ordering.

The declaration fuzzer found a stage disagreement with
`python3 tests/compiler/compiler_fuzz.py --declarations --seed 20344765 --cases 1`.
When a closing angle is missing, the type parser can see an interpolation
token before constant evaluation. In `compiler/types.rv` only the full
`@#` prefix identifies a resolved const length. Keep the malformed
example in `tests/stages/const_lengths.py` and the token checks in
`tests/contracts/compiler/types.rv`. The pattern and inference suites
also call the internal parsers and solvers with stale cursors, missing
fields and invalid links. Those states need not be reachable from source.
`tests/contracts/compiler/cursors.rv` checks ranges from a longer snapshot
against a shorter one and a default scanner that fails to advance. Keep
complete spans and stop at a bad callback. In `compiler/formats.rv`,
convert the digit before adding it and saturate on overflow, even for a
limit of `~0`. The ordinary formatting limits remain 1024 and 20.
Run `python3 tools/contracts.py compiler.cursors compiler.inference compiler.literals --stage 2 --seed 1477271 --from-draw 0 --cases 128`.
Generate positions at both sides of the last valid operator start, tuple
slots inside the arity and decimal tokens beginning with zero. Uniform
64-bit draws alone missed three outcomes in `operator_end`,
`projected_type` and `float_candidate` for this seed.

Run `python3 tools/contracts.py compiler.floats --stage 1 --replay 14107186579627998266`.
The byte reader in `compiler/floats.rv` must agree with `is_float` in
`bootstrap/literals.rs` even on a malformed token supplied directly.
A failed `f32` or `f64` suffix test used to hide a later marker. Replay
`0` to check all 65,536 suffix byte pairs and the two-byte read limit.
This tests the helper separately from tokenization.

The graph contracts in `tests/contracts/compiler/graphs.rv` compare
invalidation and cycle detection against a transitive closure on small
random graphs. A missing declaration ID invalidates the current snapshot.
A missing callee or a cost outside 1 to 256 keeps a call indirect. Missing
layout slots cannot satisfy a condition. Keep the Rust seed and RustV
implementations of `calls`, `dependencies` and `layout` aligned.
Run `python3 tools/contracts.py compiler.graphs --cases 4096`, then
`python3 tests/stages/incremental.py` and `python3 tests/stages/layouts.py`.

Run `python3 tools/contracts.py compiler.catalog compiler.catalog_ranges --stage 2 --cases 512 --seed 1087549`.
The `compiler.catalog_ranges` tests model the field splits used by the
seed in `bootstrap/standard_types.rs`. Check both bounds of every range
before slicing. A comma always starts a fresh slot. A second equals sign
stays in the default. The signature reference walks whole ASCII words
and records the first offset independently of the scanner bit mask.

Run `python3 tools/contracts.py compiler.catalog compiler.catalog_ranges compiler.reads --stage 2 --seed 1152137 --cases 512`.
Keep the prefix mutations and empty catalogs inside trials. The lazy
index in `bootstrap/catalog_index.rs` splits the remaining input at
`before`, `after` and `limit`. Walking both halves and comparing every
returned byte range with the original records catches a skipped or
repeated row even when the pivot itself is valid. Include effectful
offsets alongside the literal reads in `test_compiler_literal_byte_offsets`.

Run `python3 tools/contracts.py compiler.declarations --stage 2 --cases 1024 --seed 1161137`.
Keep `needs_text` inside input trials. Replay zero checks the full
truth table in [declarations.rv](../tests/contracts/compiler/declarations.rv).
Slot revisions detect duplicate or reordered scans even when the final
decision is correct. The emitted code checks live in `tests/stages/decimal_text.py`.

For `compiler/callbacks.rv` and `compiler/catalog.rv`, run
`python3 tools/contracts.py compiler.callbacks compiler.catalog --stage 2 --cases 256 --seed 1113271 --measure-stdlib`.
`test_callback_emission_ranges` checks native tuple punctuation in the
trial body. Always pass the generated name with zero and one argument
as well as the sampled arity. Before this change the empty tuple branch
in `native_callback` ran only in a fixed example with
`python3 tools/contracts.py compiler.callbacks --stage 2 --seed 1528137 --from-draw 0 --cases 128 --measure-stdlib`.
`test_catalog_callback_bounds` keeps the constructor's
field callbacks unreachable and checks subtraction on synthetic slot
counts without building a list of that length. Check the trial line and
branch totals separately from the fixed examples.

In `tests/contracts/language/control.rv`, slot snapshots make order and
cleanup observable across `defer`, `?`, loop exits and default arguments.
`language/generics.rv` checks associated types, empty arrays, callback
captures and early termination. Run `python3 tools/contracts.py language`
on each stage when changing evaluation order.
In `test_language_inherited_reads`, the two parent traits share a
`send` ancestor. One implementation uses both defaults. Another reads
the second index from the far end. Check stored closures after a list
append and replacement, including empty lists and `MAX_INT` offsets.
Run `python3 tools/contracts.py language.generics --stage 2 --from-draw 0 --cases 4096 --seed 1491137`
and `python3 tests/stages/direct_calls.py`.

Run `python3 tools/contracts.py language.read_order --stage 2 --cases 256 --seed 1210137`.
In `tests/contracts/language/read_order.rv`, the index expression
replaces the binding used by the first operand. Compare to the original
bytes and check the final binding and effect count on every access,
including the first invalid byte and `MAX_INT`. The temporary length
case records nested calls, a borrowed view and a skipped operand.
For changes to `compiler/subscripts.rv`, run
`python3 tools/contracts.py compiler.subscripts language.read_order --stage 2 --cases 512 --seed 1554137`
and repeat with stages 0 and 1. Check the order of lower and upper
bound callbacks, the cursor on invalid input and where borrowed
projections stop before a method. Compare all three parsers with
`python3 tests/stages/indexed_reads.py`.
The language tests replace a list with another of the same
size while evaluating the index or slice bounds. A wrong snapshot still
has valid indices, so check the value and the order of side effects.
For UTF-8, compare the direct slice with the original scalar and check
every interior boundary with `text.get_range`.

Run `python3 tools/contracts.py language.iteration --stage 2 --cases 4096 --seed 1086239`.
In `test_language_iterator_lifetime`, compare the slot history with a
separate indexed loop. Include the final poll at EOF and the cleanup for
the item that triggers `?`. The generic test resolves a default `iter`
through an associated type, then compares map and set comprehensions
with the last write to each key in the input list.

`language.updates` compares nested list, tuple, record and byte edits
with a flat buffer and checks that propagation skips the write.
Run `python3 tools/contracts.py compiler.assignments compiler.mutations language.updates --stage 2 --cases 512 --seed 1558137`
to pair the emitter tests with compiled updates. A task slot records
each index and operand in order, including failed lookups before a store.
Keep generated divisors and shift distances in 1 through 7 so those
checks isolate assignment order. Test skipped increments and decrements
at the counter limits without triggering an arithmetic trap. In
`compiler.mutations`, fail every argument position in turn and check
the first error and callback count.
Run `python3 tools/contracts.py language.diagnostics language.integers language.widths --stage 2 --cases 256 --seed 1643137 --timeout 1800`.
Keep the exhaustive loops outside `trials` and check signed right shifts
by rounding division down. For `test_http_handler_ownership`, retain
multibyte text before the callback to distinguish character columns
from byte offsets. Check with the selected driver without starting a listener.

`language.widths` uses i64 as a reference for signed operations through
32 bits, including every signed byte pair. In `language.integers`,
unsigned products through 32 bits fit an int. Keep the 64-bit
multiplication reference independent of `math.mul_high` and wrapping
arithmetic. It accumulates at most four 16-bit products per column.
Run `python3 tools/contracts.py language.integers language.widths language.updates --stage 2 --cases 4096 --seed 1008001`.

Run `python3 tools/contracts.py language.bits language.guards --stage 2 --cases 1024 --seed 748537`
after changing shift lowering or compound updates. In `bits.rv`, drop
the high bit before doubling and add back the sign bit after halving
a negative lane. This reference avoids shifts. An indexed byte uses a
64-bit count modulus. The `byte-shift` child in `guards.rv` chooses
8 through 55 after reduction, so the result fits an int but exceeds 255.

The seed pairs parameter names and bounds with `zip` in `bootstrap/parser.rs`.
Keep the same upper limit in `compiler/records.rv` when a metadata list is
short. Run `python3 tools/contracts.py compiler.record_metadata compiler.syntax language.records`
and `python3 tests/stages/schema_migration.py`. The language tests also check that
JSON, CSV and TOML agree on aliases, defaults and unsigned integer bounds.

Run `python3 tools/contracts.py stdlib.toml --stage 2 --from-input 0 --cases 1440 --sdk-coverage --timeout 2400`
to test every signed minute offset in `core/toml/toml_scalars.rv`.
Check diagnostic locations with scalar counts, including after CRLF.
In `test_toml_implicit_parents`, keep a sibling after the implicit table.
Declaring a first or middle child explicitly changes different links in
`core/toml/toml_document.rv`. A lookup alone cannot check iteration order.

Run `python3 tools/contracts.py stdlib.toml --stage 2 --seed 1108117 --cases 256 --sdk-coverage --timeout 1200`.
For `core/toml/toml_edit.rv`, compare exact output for inserted fields,
then parse nested values afresh. In `test_toml_replace_tables` keep the
indexed edit beside the unindexed one. They differ in whether the other
tables in the array survive. In `test_toml_query_recovery` build the key
from a scalar independently of the escaped query. Try the 129th step as
both a key and an index, then read a valid path again.

Run `python3 tools/contracts.py stdlib.collections --stage 2 --from-input 0 --cases 55`
for the five collection limit tests. In `check_hash_rows`, bound each
one-based link before indexing it and visit each occupied row exactly
once. Compare iteration order separately. A correct lookup alone can
miss stale rows. For ordered maps, slot revisions count callbacks up
to the first error, even when the callback returns no values.

Run `python3 tools/contracts.py stdlib.collections --stage 2 --cases 256 --seed 1217137 --sdk-coverage --timeout 1200`
and `python3 tests/stages/rings.py`. In `test_bitset_word_edges`, check
both the packed words and the logical index list. The Linux child in
`rings.py` limits its address space to 128 MiB before requesting huge
bitsets with invalid indices. The old allocation order aborted the child.

For [sequence limits](../tests/contracts/stdlib/seq.rv), run
`python3 tools/contracts.py stdlib.seq --stage 2 --from-draw 0 --cases 1024 --seed 1833137`.
In `test_sequence_predicate_limits` the slot revision is the expected
visit ordinal. Reading one element beyond a decision must fail even if
the answer stays correct. Keep the zip comparisons nested so that a
stored `none()` differs from padding. In `test_sequence_size_errors` use
counts above the target’s index limit and lengths whose byte count cannot
fit. These checks must fail before a callback. For `test_sequence_merge_limits`
compute the stable order by grouping original positions independently
of the merge implementation.

For changes to lazy iterators and ordered list transforms, run
`python3 tools/contracts.py stdlib.iter stdlib.seq --cases 1024`. Distinct
payloads expose swapped operands. Slots count key evaluations, extra
lookahead and repeated requests after the end of an iterator.
Keep the guarded source separate from the callback counter in
`test_iterator_decisive_value`. In `test_sequence_run_order` a repeated
key must appear in separated runs. Verify both modules with
`--seed 1217137 --sdk-coverage --timeout 1200` and check the report with Test Lab.

Run `python3 tools/contracts.py stdlib.task --stage 2 --from-input 0 --cases 96 --sdk-coverage --timeout 1200`
for task limits. In `test_task_channel_limits`, rotate the queue through
more than two capacities before closing and keep closed receivers in
front of the active one. In `test_task_pool_limits`, cross twice the
worker count and reject a recursive scope from inside a worker. Use long
budgets only on operations that are already ready or cancelled.

Run `python3 tools/contracts.py stdlib.task stdlib.task_policy stdlib.option stdlib.result --stage 2 --cases 256 --seed 1226137 --sdk-coverage --timeout 1200`.
Use `_usable_cpus` in `core/task/task.rv` to inject an absent or zero
host count without changing the running machine. Replay 0 to enumerate
4,096 worker identifiers with a counter. Keep the ancestor read count
in `test_token_lineage` and the busy queue callback guard in
`test_delivery_policy`. Replay 3 to reserve the last scope slot, release
it and reserve it again. In `test_token_lineage`, constructing a child
of a fresh root must skip the deadline comparator. Use `--verify-checks`
on the same report for
`stdlib.task`, `stdlib.option` and `stdlib.result` separately.

Use `python3 tools/contracts.py stdlib.ready_tasks --stage 2 --from-input 0 --cases 1296`
for every four-event order in `core/runtime/ready_tasks.rv`. Three
events suffice to reach any of the seven states. The fourth exercises
each transition, including late wakes while a worker is releasing
captures. Only the release acknowledgement can publish cancellation. Keep the
short traces in `tests/contracts/stdlib/ready_tasks.rv` separate from
the longer sequences, which can restart after completion. Check both
with `python3 tools/contracts.py stdlib.ready_tasks --stage 2 --seed 1645137 --cases 4096`.
The model checks state and release ownership. Exercise actual threads
separately with `stdlib.serial_dispatch`. Each parallel trial also aborts a
permanently pending child through its handle, sometimes after a direct
abort. Check that the captured value drops exactly once before the join
reports cancellation. Compare that outcome with panic and dispatch
failure diagnostics in `tests/contracts/serial_fixture.rv`. No wall
clock delay or assumption about the first poll is needed.

Run `python3 tools/contracts.py stdlib.serial_dispatch --stage 2 --from-input 0 --cases 4 --sdk-coverage`
for all combinations of a running or notified poll and a ready or
pending result. `check_running_abort` passes the child its own abort
handle so the worker must take the `Child.release` path after polling.
The parent checks the destructor count at join and wakes the retained
waker after cancellation. The two abort tests cover different timings.

Use `python3 tools/contracts.py stdlib.task stdlib.task_policy --stage 2 --from-input 0 --cases 49 --sdk-coverage --timeout 1200`
for all pairs of closed queue lengths from zero to six. The public
`test_pair_closed_buffers` interleaves ready reads with cancellation
and zero deadlines. Only the queue polls advance rotation. Every
maximum wait uses already closed inputs so it needs no timed wakeup.
The policy case `test_pair_priority` covers pending polls and checks
the three status flags for each choice.

Run `python3 tools/contracts.py stdlib.option stdlib.result stdlib.error --stage 2 --from-input 0 --cases 140`
for index, span and error limits. An element index must be less than the
length. The end of an empty range can equal it. Count callbacks with slot
revisions and check that a reversed range with two valid endpoints still
runs cleanup. In `test_error_conversion_limits`, align `error.here` and
`error.trace` on neighboring lines to check the reported column. Include
the byte on either side of 4096, and embedded zeros in UTF-8 input.

Run `python3 tools/contracts.py stdlib.option stdlib.result --seed 1223605 --cases 4096`
to check which callbacks run and in what order. Include all five outcomes
of `result.using` when changing cleanup. Acquisition failure skips both
callbacks. If both the body and cleanup fail, the body error comes first.

Run `python3 tools/contracts.py stdlib.env stdlib.error --stage 2 --seed 1187137 --cases 512 --sdk-coverage --timeout 1200`
to check nested call coordinates and environment lookups. Keep `stdlib.env`
in its own batch. Only the child should inherit synthetic variables,
including undecodable path bytes on POSIX. `tests/contract_runner.py`
checks isolation even when the parent defines the same names. The
`stdlib.env_default` batch removes `TMPDIR` from its own child to exercise
`rv_native_temp`. Running it with the normal temporary override misses
the fallback.

Run `python3 tools/contracts.py stdlib.error --cases 4096` for changes to
`core/error/error.rv`, `core/runtime/error_context.rv` and `stdlib/modules/error/error_host.rv`. The generated chains
use the last assigned code at each layer and search from the outermost
layer. Check the preserved OS number against the original failure in a
temporary directory. Keep the 20,001-layer walk in
`tests/programs/runtime/structured_errors.rv` separate from the per-input formatting cases.

`language.patterns` checks guard retries, signed domains and snapshots
of nested rest captures. `language.diagnostics` uses the runner's selected
driver. Keep each diagnostic file a function of one input so the recovery
limit is reproducible. The first error and
seven reparses in `bootstrap/recovery.rs` bound the returned spans.
Reproduce with `python3 tools/contracts.py language.diagnostics --replay 1`.

Run `python3 tools/contracts.py compiler.abi --stage 2 --from-input 0 --cases 9`.
In `test_native_kernel_plan`, keep both image adapter flags inside
`trials`. The fixed names exercise both branches during setup only.
Vary each spelling independently and add exact names to the intrinsic
table one at a time to isolate the two decisions.

Run `python3 tools/contracts.py compiler.abi --stage 2 --cases 512 --seed 918808`.
Use `--from-input 0 --cases 33` for all generated arities. The ABI
checks compare the complete argument sequence and distinguish a static
return from a return tied to the final window. The trial caps its own
parameter list at 32 to keep generated wrappers small.
Keep both sides of the nesting limit in `test_native_layout_depth`
under `trials`. An example alone left the rejecting branch of
`compiler.native_header` outside the full check. A valid chain needs
one lookup on entry and one on exit per record. A 129th lookup on
descent must stop before emitting the declarations.

Run `python3 tests/compiler/compiler_fuzz.py --imports --native --seed 0 --cases 2000`.
The import corpus in `tests/compiler/compiler_fuzz.py` supplies two
files in one module, a third file with its own alias and a generated
client. Mark the offending token with `@` before calculating UTF-8
offsets. Adjacent marks specify an empty range at EOF. Compare each
stage against that range, the expected message and the complete help
list. A misspelling must never suggest a private declaration.

Run `python3 tools/contracts.py compiler.module_names compiler.module_binding --stage 2 --cases 256 --seed 955310`.
The driver uses a checked token provider and appends one file per
standard interface. The direct tests also exercise shorter buffers
and inconsistent counts. In `compiler/module_names.rv` guard reads
against the supplied count. In `compiler/module_binding.rv` validate
the declaration start and interface count before indexing or subtracting.
Keep inclusive edit endpoints inside the token buffer, even when an
omission set extends past EOF. Check the bridge against
`tests/contracts/compiler/module_binding.rv` and `bootstrap/modules.rs`.

Run `python3 tools/contracts.py compiler.package_scope language.diagnostics --stage 2 --cases 128 --seed 886405 --sdk-coverage`.
The package cases compare graph reachability and import spans with local
oracles. Keep `rustv-import` beside the selected driver in
`tools/contract_coverage.py`. Without it the measured SDK fails to read
the temporary manifest before it can report the ambiguous import at
`language.diagnostics --replay 0`. Check the staged files separately with
`python3 tests/contract_runner.py`.

Run `python3 tools/contracts.py compiler.syntax language.variants language.diagnostics --seed 46462 --cases 512`
for changes to `compiler/records.rv`. Compare the order of all variant pairs
with their declaration ranks, including payloads at complementary integer
values. The generated declarations check the location of a repeated
modifier or a modifier that cannot precede `eq`.

Declaration seed `20572935` put `U<U>` in a `where` bound. All stages
accepted it until native checking. In `bootstrap/declarations.rs`, check
the argument list before skipping a reference to a bound parameter.
`python3 tests/stages/generic_bodies.py` covers the original and
`python3 tools/contracts.py language.diagnostics --stage 2 --seed 20572935`
checks `E0109` at the original token, including rewritten clauses.

For [exact decimal arithmetic](../tests/contracts/stdlib/decimal.rv), run
`python3 tools/contracts.py stdlib.decimal --stage 2 --seed 1542137 --from-draw 0 --cases 1024 --sdk-coverage --timeout 1200`.
Count strictly larger remainders and earlier ties to predict extra units
independently of the library's sort. The trial run reached all 178 lines
in `core/decimal/decimal.rv` and 107 of 112 outcomes. The five remaining
propagations are internal to `from_units` and `allocate`. The former parses
a signed integer it just printed. The latter parses unsigned weights,
returns shares bounded by the original coefficient and parses an extra
unit count smaller than the list length. Keep those outcomes visible.

[Decimal contracts](../tests/contracts/stdlib/text_decimal.rv) expand
binary values and both rounding boundaries as base 10^8 groups. Keep
the reference independent of the SDK's floating point conversion and
use the complete coefficient to distinguish exact ties from nonzero tails.
Run `python3 tools/contracts.py stdlib.text_decimal --stage 2 --seed 8735112 --cases 2048 --sdk-coverage`.
For a quick check of the exact decimal path run
`python3 tools/contracts.py stdlib.text --measure-stdlib --cases 1 --seed 18446744073709551615`.
Powers through 10^22 are exact in binary64 and exercise
`core/text/decimal_shortest.rv/_prefix` even with that small sample.

Use `make check-contracts` for the stage 2 gate and offline report, or
`make test-lab` for interactive selection. [Test Lab](../tools/test_lab/main.rv)
reads the catalog at startup, after a job and on `POST /refresh`. Both
operations reserve the session slot before the worker runs. Refresh
advances the catalog revision without changing the history generation,
so a second tab can reload the open report and keep its comparison.
A failed refresh clears the source identifier and retains the previous
suites. Check this path with `python3 tests/test_lab.py --browser`.

The RustV report in `tools/test_lab/view.rv` includes every suite inspector
in a template. `lab.js` indexes that template once per report and attaches
one inspector to the shared details region. Look up cases on `row.panel`
so searches and comparisons include offscreen suites. The browser test
also checks that selecting a previous suite reuses its original panel.

The **Functions** review category filter counts explicit names in each
check. In `tools/test_lab/evidence.rv`, a verified count needs a generated
plan, a passing case and a hit in both probe lists during that case's
input trials. Ignore stale reports. Older exports without category counts
hide the filter. Keep per-target and whole-function totals separate.
Reproduce with `python3 tests/test_lab.py --browser` and the RustV
assertions in `tests/programs/runtime/test_lab_index.rv`.

The [function index](../tools/test_lab/directory.rv) reads the compiler,
editor and target catalogs alongside the suite list. After a successful
refresh, both reflect the current checkout. [Evidence](../tools/test_lab/evidence.rv)
uses case references from the catalog and outcomes from matching source
identities. A probe hit alone cannot satisfy a direct test or assign
a safety property. Keep [checks.tsv](../tools/test_lab/checks.tsv) aligned
with the assertions in each named case. Test Lab reads up to 1 MiB from
the checkout once per command. Embedding a copy left a rebuilt catalog
paired with old rules during source migrations. The live session swaps
the tests and rules together on refresh or after a run. If either fails,
keep the last pair and clear the source match. `python3 tests/test_lab.py`
edits a private copy and checks the live view, download, command line
and recovery after a malformed update.
For trial counts, intersect the rule's names with both hit lists in that
exact case and require a positive input count. Missing probes and fixed
examples have no trial data. Keep pass status independent of hits. The
`verify_safety_trials` fixture covers a hit in an unrelated case.
Verify the join with
`build/rustv1 test tools/test_lab/model.rv tools/test_lab/directory.rv tools/test_lab/evidence.rv tools/test_lab/verify.rv tools/test_lab/domains.rv tools/test_lab/source_totals.rv tests/programs/runtime/test_lab_index.rv`.
Run `build/contracts/test-lab --verify-checks compiler REPORT.json`
after a measured compiler run. In `verify.rv` derive the expected names
from the checkout, including unreferenced functions. Require every
reviewed case, even for a name another case already reached. Keep the
source, property flag, references and both hit lists tied to that case.
For `--verify-checks stdlib.math`, compare the whole library count first,
then select the exact `math.` prefix in every suite. Collect the three
math suites plus `stdlib.metric_adapters` and `stdlib.unix_host` because
both adapters also have named checks for bit counts.
`test_lab_module_verification` checks module boundaries, omitted suites,
duplicate suites and inconsistent counts.
Run `python3 tools/contracts.py stdlib.finite --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1200`.
Use a returned Modbus buffer for the SDK length check. On a local,
`compiler/reads.rv` can lower `bytes.len` to a borrowed read. Build the
request and reply inside the header trials too. Each function reference
should have a measured hit in the case that names it.

The four additional checks use independent models. For rotary motion,
cancel reversed Gray code edges. For flash, compare a dense four-byte
overlay with sparse pages. For tensors, encode the original coordinates
in each value and verify both the view and its update. For UI, rebase
the second row of a real memo near the largest representable offset.
The catalog links sixteen functions across the eight checks.

Keep the eight loop bounds in `tests/contracts/stdlib/finite.rv` and
`tools/test_lab/domains.rv` together. The latter lists the exact reviewed
targets, so a missing checklist row cannot lower the required count.
Each test checks its own iteration total before the usual property.
`build/contracts/test-lab --verify-domains REPORT.json` and full verification
also require matching sources, passing results and measured trials in each
case. The count describes the reviewed loops. Probes establish which
functions ran in the separate trials. Reproduce with the [finite suite](../docs/contract-tests.md#verify-exhaustive-checks).
See `test_lab_finite_domains` in `tests/programs/runtime/test_lab_index.rv`
for stale, incomplete and misattributed evidence.

The suite inspector and `--verify-suites SUITE... REPORT.json` share
`inspect_checks` in `tools/test_lab/verify.rv`. The selected suites need
the same plan, boundary list, file identities and complete input passes
as a full run. Each named target must have a trial hit in its own case.
An unreviewed suite cannot earn a verified result. Keep `--verify-full`
independent of focused selection and preserve its inventory checks.
Run `build/rustv1 test tools/test_lab/model.rv tools/test_lab/directory.rv tools/test_lab/evidence.rv tools/test_lab/verify.rv tools/test_lab/domains.rv tools/test_lab/source_totals.rv tests/programs/runtime/test_lab_index.rv`,
then `python3 tests/test_lab.py --browser` after rebuilding Test Lab.
See [the audio example](../docs/contract-tests.md#verify-selected-suites).

Use `build/contracts/test-lab --suites-for stdlib.fs stdlib.time` to check
the suite list for a focused run. Keep `scoped_targets` common to planning
and verification. Include every matching rule, even for names reviewed
in several suites. Reject stale, unlinked or fixed-only reviews before
printing any names. Verify a synthetic catalog in `verify_review_command`
in `tests/test_lab.py`.

For `--verify-checks AREA... REPORT.json`, index suites and parse the
manifest once. In `verify_scope` keep evidence and totals local to each
area. Run `python3 tests/test_lab.py` to check failures in both orders,
duplicate arguments and a mixed compiler and library report.
Use `--review-progress stdlib [REPORT.json]` to compare the linked and
input-based review counts to the number verified in a single report.
In `verify.rv`, `review_states` retains the least complete review for each
function across all named cases. The Functions summary uses those same
states over the selected tracked area and module, before text and
status filters. Check the mixed fixed and generated cases in
`tests/programs/runtime/test_lab_index.rv` and the live and offline
filters in `tests/browser/test_lab_browser.cjs`.
Run `build/contracts/test-lab --open build/contracts/full-2.json build/contracts/full-1.json build/contracts/full-0.json`
to compare completed stages. In `tools/test_lab/main.rv`, validate all
one to six files before serving them in argument order. Opening history
must leave the latest saved report untouched. In `tests/test_lab.py`
and `tests/browser/test_lab_browser.cjs`, check a six-file history,
incomplete reports and restoring the exact settings and hidden suites
without submitting a job. The full check keeps the manual selection.

`build/contracts/test-lab --verify-catalog` checks the four inventories
against the embedded manifest. Require a direct reference and a generated
input property in each reviewed case, even if another case covers the same
name. Allow additional fixed examples. Use this early check when
`check-contracts` receives `--require-all`. Keep `--verify-full` after the
run to check actual results and trial hits. The RustV fixtures in
`tests/programs/runtime/test_lab_index.rv` exercise both paths.

The optional client SDK has its own body inventory. `make check-service-clients`
tests the installed clients, then runs the same programs with probes in
a temporary SDK. `tools/contract_services.py` measures RustV and native
bodies and rejects stale reports. Run `python3 tools/contracts.py --list
--service-report build/service-clients/coverage.json` to check the report
against the current sources and fixtures. Pass the same option on a full
check to include the result. Keep this opt-in because the test
requires OpenSSL 3 development files and the command-line executable.
The five entry files, four SAML helpers and two provider adapters have
separate probes. Include future helper files in both the client builder
and `tools/contract_services.py`. The source stamp covers the independent
provider fixture, shared OpenSSL sources and package inputs.

#### Native Windows application checks

From a source checkout with the GNU Win64 target, MinGW-w64 including
`windres` and Wine, run the independent application and directory checks.
The [Windows notes](windows.md) explain their different coverage boundaries.

```sh
make check-windows-abi
make check-windows check-windows-examples check-winldap
make check-windows-coverage check-winldap-coverage
python3 tools/contracts.py --list --strict --windows-report build/windows-coverage.json \
  --winldap-report build/winldap-coverage.json --report build/windows-catalog.json
```

`make check-winldap-host` runs just the scripted directory cases on the host.
On Windows run `windows-tests.exe --include-ignored` and
`winldap-tests.exe --ignored --exact winldap::tests::native_session_options`.
These extra tests check APIs unavailable under Wine. They do not establish
live domain behavior. Each proof is valid only for the inputs used to
collect it. Run `python3 tests/contract_runner.py` after changes to the
catalog or report validation.

#### Standalone HTTP inventories

The standalone HTTP kit has two inventories. In `tools/contract_winhttp.py`
`SOURCES` covers the shared builder, client, Win64 transport, example and
checks. `ANDROID_SOURCES` adds the Android client, JNI and JVM fixture.
Exclude only those files from SDK totals. Extra files still need probes.
Both reports identify the packaged sources and the three fixtures in
`tests/contracts/winhttp_*.rv`. Separate fixed and generated processes
keep fixed examples from satisfying client trials. Every helper must run.
The Windows simulator claims only shared client functions. The JVM checks
use actual Java streams with checked JNI. Validate app lifecycle and trust
on Android separately.

`--require-all` collects both results unless the caller supplied matching
`--winhttp-report` and `--android-http-report` files. In
`tools/test_lab/verify.rv`, `--verify-full` checks the kit inventories.
`--verify-release` also checks SDK instrumentation and matching input
plans and platform modes across stages.

The **Release checks** panel uses the same RustV checks on the selected
report as the single-stage CLI. Keep `release_items` in `verify.rv` in
sync with `verify_release` and `verify_full`. `trial_width` guards the
whole panel against mismatched sources. Only the three-file CLI compares
stages. Run `make build/contracts/test-lab` and
`python3 tests/test_lab.py --browser` to check offline pages. The
`check_kit_release` fixtures in `tests/programs/runtime/test_lab_index.rv`
exercise partial ranges, stale files, separate client modes and coverage.
Use `verify_inputs(catalog,report,true)` for **Inputs per test** so a
focused report can identify missing calls in its selection. The
independent full suite check requires every suite for release. A hit
from a different case, even in the same suite, cannot fill the gap.
Check the two review buttons with `python3 tests/test_lab.py --browser`.

Keep `complete_measurement` in `tools/test_lab/model.rv` consistent with
`coverage_gaps` in `tools/contracts.py`. A catalog or failed run can have
a pending kit. A full pass with an inventory needs a validated result
even in a standalone export. Older reports without a kit or with the
original `stdlib/windows/` source paths stay readable. Test all modes
and preservation of the previous review page after a rejected export
with `make build/contracts/test-lab && python3 tests/test_lab.py`.

Reproduce with `make check-winhttp-contracts WINHTTP_MODE=host`,
`make check-android-http-contracts`, `python3 tests/contract_runner.py`
and `make check-release-contracts`.
See [platform checks](../docs/contract-tests.md#check-the-standalone-win64-client).

The `check-contracts` recipe in `mk/check/contracts.mk` exports a completed
report before running the independent RustV check. Keep the runner's
nonzero exit status for failures. On success with `--require-all`, verify
the same temporary file, never a previous `last.json`. Reproduce with
`make check-contracts CONTRACT_FLAGS="--require-all --sdk-coverage"`.
A source edit during the run can invalidate this check even when the
snapshot itself passed.

Use `build/contracts/test-lab --verify-inputs --focused REPORT.json` for a
measured selection. Omit `--focused` to require every suite. Run
`make check-contracts` after changing `inspect_trial_calls`. It checks
every case after `measured_selection` validates the plan and counts.
A test of private helpers may have zero named sites. It still needs a
measured input sequence. Keep this stricter diagnostic separate from
`--verify-full`, which permits fixed examples and checks coverage across
tests. The compiler check shares the same per-case comparison.

Use `build/contracts/test-lab --verify-compiler build/contracts/compiler-only.json`
after `python3 tools/contracts.py compiler --stage 2 --measure-stdlib --timeout 1200 --report build/contracts/compiler-only.json`.
In `tools/test_lab/verify.rv`, check the suite plans as well as the
reviewed calls. A helper test can disappear without losing a named
call. Compare each measured function against its trial totals because
a fixed example can cover a path no generated input reaches. The
compiler fixture in `tests/test_lab.py` checks this distinction.
Use `missed_case_sites` in `evidence.rv` for both the compiler gate
and **Case gaps**. Compare references to the same case’s `trial_hits`.
A missing phase in an older report is unknown. An empty measured list
can have gaps even when the case has no entries to expand. In `lab.js`
keep links to missing functions out of the execution counts. Test with
`python3 tests/test_lab.py --browser`.
In `prepareCaseReview` include the detached detail panels of all
visible suites, including archived cases. The **Copy list** text uses
one `suite/test` per line followed by tab-separated missed functions.
Keep this list independent of the suites selected for execution. Run
`python3 tests/test_lab.py --browser` to check keyboard focus, wrapping
between suites and the narrow layout.
Keep the function headings and **Review trial gaps** in `view.rv`
consistent with the trial filters in `lab.js`.

`prepareCoverage` derives suite links from all matches before paging.
Keep selection and command copying on the same list of runnable suites.
An empty selection runs everything, so clear both actions on a search
with no related suite. In `tests/test_lab.py` the only link on the
101-function page belongs to the last function. Run
`python3 tests/test_lab.py --browser` to check it after filtering.

Use `build/contracts/test-lab --verify-coverage compiler compiler.loop_target build/contracts/compiler-only.json`
for a single implementation. `verify_coverage` and stage comparisons
share `measured_selection` in `tools/test_lab/verify.rv`. Keep SDK,
direct, kernel and compiler totals separate. The same source can run
with different host callbacks. The unit fixture in
`tests/programs/runtime/test_lab_index.rv` and the saved reports in
`tests/test_lab.py` exercise the trial-only requirement.

`view.rv` groups missing entries in **Named functions** by the union of
`suite.calls` in the displayed report. A focused run can miss many SDK
entries outside its scope. Keep those separate from missing calls in
the full catalog and from missing hits in the selected suites. The
entry search and source search use separate controls and page counts.
Run `python3 tests/test_lab.py --browser` to exercise both searches.

Run `build/contracts/test-lab --verify-full build/contracts/full-2.json`
on a current `--require-all` report. Passing three paths also requires
all three stages. In `tools/test_lab/verify.rv`, compare the entire
catalog before verifying named cases. A language suite can be missing
even if every named function ran. Check input counts in catalog order
so report ordering is immaterial. Properties can run the sequence more
than once, as the CSV tests do. Reuse `same_inputs` in `model.rv` to
keep the visual comparison and the command consistent. The RustV test
`test_lab_full_review` checks missing suites, changes to the test plan,
partial sequences, repeated stages and mismatched inputs.
Run `build/contracts/test-lab --verify-stage-calls build/contracts/full-2.json build/contracts/full-0.json build/contracts/full-1.json`.
In `compare_stage_calls`, compare each property's trial hits, including
indirect calls, after the full checks pass. Keep it optional. Timing can
change which helpers run even with identical inputs. The
`test_lab_full_review` fixture checks all six ways a function can occur on
only one or two stages, empty and missing measurements, reordered calls
and the twelve-line diagnostic limit. Apply this limit only when formatting
the terminal error. `publish_stages` passes all pairs to all three pages.
`python3 tests/test_lab.py --browser` checks 53 pairs across two suites,
including a suite found only on page two. Search and copy commands must
use every matching pair. Hide the command when no runnable suite matches
because an empty list of suites would select the entire catalog.
Compare only the sets of functions. After finding a difference, pair
`trial_hits` with `first_inputs` in each contributing report. Copy that
stage's seed, timeout and measurement options into its replay button.
Keep input and seed as decimal strings through the browser. The regression
fixture on the stage 0 page uses different timeouts and input values on
stages 1 and 2, including zero and the largest unsigned integer.
Run the archived, function coverage, path coverage and live browser checks
in separate Playwright contexts under the same deadline. Only the live
check should change the runner's state.

Run `build/contracts/test-lab --export-stages build/contracts/stages build/contracts/full-2.json build/contracts/full-0.json build/contracts/full-1.json`
with a fresh destination. In `tools/test_lab/verify.rv`, keep the three
reports returned by the loader until publication. Opening the files
again could render a later run that never passed verification.
`test_lab_full_review` checks the page names, baselines, mismatched
input settings and refusal to replace a directory. In the exported
index, open **Functions** and **Safety** and switch between stages.
Each page must show its own stage under **Suites**.

For selected reports, use the [focused comparison commands](../docs/contract-tests.md#compare-selected-suites-across-stages).
In `tools/test_lab/verify.rv`, keep full checks on `verified_stages`.
Only an explicit `--focused` accepts subsets. Match suites by name,
compare counts in catalog order and reject even one `full_check` field.
Use `compare_focused_trials` in `tests/programs/runtime/test_lab_index.rv`
for a changed helper and mismatched plans. Run `python3 tests/test_lab.py`
after building Test Lab to exercise the CLI and all three page links.

The **Suites** summary uses the same tracked entries as **Functions**.
On an older source revision it shows the catalog's input checks. See
`reviewSafetyTrials` in `tests/browser/test_lab_browser.cjs` for area
navigation and the four-digit count at narrow widths.

In Functions, `suite.calls` determines which suites match each entry.
In Safety, use only the named suite. Include all pages and filter out
archived suites. An empty selection would run everything at the command
line, so keep both actions disabled for zero matches.
The browser fixtures also exercise a checkout without API tables.
Use `test_kernel_wave_seek_limits` to check a rule with multiple kernel
targets and `test_mssql_table_limits` for one of several checks on
`mssql.reply`. Verify that searching by case name finds the same rule in
**Safety** and its targets in **Functions**.

The **All stages** option sends `all_stages: true` with initial stage 0.
In `tools/test_lab/server.rv` the worker publishes each report and the
next active plan together. This keeps the reservation while advancing
the history generation and resetting progress for the next compiler.
A valid failed report advances the sequence. An invalid or missing report
ends it. Check both paths with `python3 tests/test_lab.py --browser`.
Saved runs use their own counts and may have a different or absent
`source_id`. The RustV view renders `#catalog-edits` for differing source
identifiers. Compare test and call names as sets. Only a recorded
`full_check` establishes that an absent suite was added. Check property
changes only when both lists are known. Keep removed suites reviewable
and filter both rerun actions through the current catalog. The server validates an explicit
suite list, compiler stage and unsigned inputs, then passes arguments
directly to the Python runner. Keep 64-bit input values as decimal
strings across the browser boundary. Run `python3 tests/test_lab.py`
after building `build/contracts/test-lab` to check private session access,
concurrent submissions, export escaping, history and replay. The check
uses a temporary workspace to preserve the developer's last report.

In `tools/test_lab/view.rv`, group functions by source separately for
each coverage section. Derive file totals and individual gaps from the
same trial or overall counts. Match the exact file path across pages in
`tools/test_lab/lab.js`, including recorded hits and direct references.
Run `python3 tests/test_lab.py --browser` to exercise the file list with
overlapping paths, archived results and separate SDK and compiler filters.

Test Lab runs `tools/contracts.py --progress-json --report FILE`. It
receives one JSON line before each batch, then an empty batch with
the final counts. `completed` and `failed` count prior suites. Keep
diagnostics out of these totals. The RustV process API merges stdout
and stderr, so ignore build messages and verify each transition and
the final suite names, result counts and timeout against the saved
report. The per-batch limit defaults to 420 seconds for live runs.
Preserve it when replaying a case or loading the next input range.
Use `python3 tests/contract_runner.py` and
`python3 tests/test_lab.py --browser` for both ends of the stream.

[compare.rv](../tools/test_lab/compare.rv) pairs only recorded results
by suite and case name. Keep omitted outcomes distinct from passes.
Live reports default to the next older entry. The authenticated
`GET /compare?generation.current.baseline` request uses one session
snapshot to resolve both zero-based positions. Reject stale generations
and discard late responses after a selection change. Exercise reversal,
cancellation and stale history with `python3 tests/test_lab.py --browser`.

Keep downloads on the same authenticated snapshot. `/report.json`
takes a generation and a position. `/report.html` also accepts the
displayed baseline position. Neither request names a file. Use the
same `report_page` renderer as the CLI and leave the latest files intact.
The browser saves the response bytes directly so it preserves inputs
above the JavaScript integer precision limit.

`build/contracts/test-lab --export-catalog` renders the current inventory
with an empty report list. Replace only `build/contracts/catalog.html`.
Keep the last saved HTML and JSON intact even when they describe a failed
run. `python3 tests/test_lab.py --browser` checks the saved files, local
navigation, input filters and suite selection from a file URL.

Use `build/contracts/test-lab --export current.json --baseline earlier.json`
for two saved reports. Validate both before saving either output.
The offline page keeps the counts, settings and case links without
embedding the earlier diagnostics. Test replays by input alone and
distinguish an explicit first draw of zero from the default boundary
set. Compare consecutive ranges by starting value and count, even when
the seeds differ. The browser tests cover keyboard navigation from a filtered view.

`trial_locations` in `tools/test_lab/compare.rv` compares the union of
uncovered and example-only locations per function across two runs. Match
by source snapshot, area, name, file, start line and instrumentation totals.
Require positive trial hits on both sides and match outcomes by line, block
and arm, since labels are optional. Equal counts can hide opposite paths.
Keep these run-wide differences separate from per-test rerun commands.
Verify both kinds of changes with `python3 tests/test_lab.py --browser`.

`compared_trials` compares sets of `trial_hits` for passing pairs with
positive input counts. A missing phase or incomplete result cannot
establish a change. A recorded empty set can. Keep changes per test
separate from whole-run requirements. In `lab.js`, restrict selection
and command copying to available suites and hide both actions for an
empty set, since an empty run plan would launch every suite. Exercise
with `python3 tests/test_lab.py --browser`.

Exercise missing operands, nested host failures, selection order, cache collisions and retry limits inside generated driver trials. In `compiler/test_cases.rv` keys and values have the same ascending order. Pair them before filtering and listing.
Run `python3 tools/contracts.py compiler.watch_plan compiler.bundle_plans compiler.portable_export compiler.preview_commands compiler.preview_files compiler.project_graph compiler.project_tools compiler.sdk_update compiler.driver_work compiler.test_cases --stage 2 --cases 64 --report build/contracts/watchproof37.json` and check both `unobserved` and `example_outcomes` per function.

`edit_reuse` in `compiler/dependencies.rv` assigns an ID to each name once per snapshot. Keep separate header positions for methods with the same spelling. Preserve the prior file's names for removed declarations, and decline reuse on stale indexes. Run `python3 tests/stages/incremental.py` too.
Run `python3 tools/contracts.py compiler.graphs --stage 2 --cases 64 --report build/contracts/editgraph37.json` and check both `unobserved` and `example_outcomes` per function.

For `lantern_link` inject a failure after each emitted option, then check that the prefix is exact. Distinguish a missing package profile from an unavailable archive. Exercise embedded imports, exported module selection and private iteration from a second namespace.
Run `python3 tools/contracts.py compiler.dispatch compiler.method_index compiler.module_binding compiler.module_output compiler.import_policy compiler.catalog --stage 2 --cases 64 --report build/contracts/targetproof37.json` and check both `unobserved` and `example_outcomes` per function.

While parsing patterns, keep diagnostic sites in source order and pair `map_keys` and `map_values` from the same unchanged field map when emitting a sorted record. Let `pattern_capture` test for `as` once. Test failures from each binding visitor separately and retain a deferred fallback only for a correlated product.
Run `python3 tools/contracts.py compiler.pattern_tree compiler.match_bindings compiler.match_program --stage 2 --cases 64 --report build/contracts/patternproof37.json` and check both `unobserved` and `example_outcomes` per function.

Exercise incomplete variant defaults, an ignored argument and non-object edit requests. Read optional edit fields before assuming an object, then validate text before the optional boolean. Use a 192-element mismatch to force the type outline even when the conflicting nodes are the outer pair.
Run `python3 tools/contracts.py compiler.editor_declarations compiler.editor_diagnostics compiler.diagnostic_spans compiler.inference_issues compiler.type_diagnostics compiler.graphs --stage 2 --cases 64 --report build/contracts/editproof37.json` and check both `unobserved` and `example_outcomes` per function.

`compiler/reference_index.rv` joins visible declarations with the original document and definition positions. Compare both formats with `python3 tests/stages/project_docs.py` and the public snapshot with `python3 tests/stages/api_diff.py`. Test hidden and repeated edges alongside out-of-order rows.
Run `python3 tools/contracts.py compiler.reference_index compiler.reference_page --stage 2 --cases 64 --report build/contracts/docmodel39.json` and check both `unobserved` and `example_outcomes` per function.

Use `compiler.catalog` for the assembly of SDK shapes and writable callback slots. Compare fields and calls with `python3 tests/stages/library_types.py` and `python3 tests/stages/standard_labels.py`. The catalog uses source lexer tokens and fully qualified SDK types.
Run `python3 tools/contracts.py compiler.catalog --stage 2 --cases 64 --report build/contracts/catalogtypes39.json` and check both `unobserved` and `example_outcomes` per function.

Use `compiler.shapes` for the order of local and enclosing parameters, receiver visibility and applied trait arguments in source signatures. Also run `python3 tests/stages/generic_traits.py` and `python3 tests/stages/receiver_types.py`.
Run `python3 tools/contracts.py compiler.shapes compiler.generics --stage 2 --cases 64 --report build/contracts/sourcesignatures40.json` and check both `unobserved` and `example_outcomes` per function.

Check `compiler.trait_binding` for offset parameter slots, nested receiver arguments, associated bindings and source-order projections. Follow with `python3 tests/stages/associated_types.py` and `python3 tests/stages/generic_traits.py`.
Run `python3 tools/contracts.py compiler.trait_binding compiler.shapes compiler.shape_inputs --stage 2 --cases 64 --report build/contracts/traitinstances41.json` and check both `unobserved` and `example_outcomes` per function.

Use `compiler.editor_names` for duplicate keys and token positions, nested binding visibility and default methods inherited from other files. Run `python3 tests/compiler/lsp.py build/rustv2 --catalog` to exercise edits and package qualification.
Run `python3 tools/contracts.py compiler.editor_names compiler.editor_traits --stage 2 --cases 64 --report build/contracts/editorindex41.json` and check both `unobserved` and `example_outcomes` per function.

Run `python3 tools/contracts.py compiler.call_values --stage 2 --cases 64`
to check callback arities, optional sorting limits, error order and
trailing commas. Compare emitted code from all three compiler stages.

Check target keys, trait and host visibility, synchronous bodies and default wrappers in `compiler.function_headers` and `tests/stages/{trait_defaults,default_arguments,host_functions}.py`.
Run `python3 tools/contracts.py compiler.function_headers --stage 2 --cases 64 --report build/contracts/functionforms42.json` and check both `unobserved` and `example_outcomes` per function.

Run `python3 tools/contracts.py compiler.syntax --stage 2 --cases 1 --report build/contracts/syntax.json`
with a fresh report path to see partial compiler coverage. The
`coverage.functions` rows in `tools/contracts.py` use LCOV for counts, block
and arm numbers. `bootstrap/test_coverage.rs` prints missed labels in LCOV
order. Attach them only for an unambiguous file with the same missed line
sequence. The RustV report reader checks the rows against the aggregate
counts. Older reports omit these rows or the optional trial line counts.

Use the resolved LCOV source path for `CoverageTrace.misses`. Four direct
sources including `core/fs/fs_lexical.rv` have the same basename as a test.
A second summary for the same path, or a different missed line sequence,
must still fall back to block and arm. `python3 tests/contract_runner.py`
checks both cases and requires a generated property that names
`arduino.plan_pins` in the pin, clock and bus tests.

The function view indexes the RustV-rendered names in `tools/test_lab/view.rv`
by exact spelling. Search stays case-insensitive. Keep trial hits separate
from other hits and from unmeasured source references. After changing the
inspector, run `python3 tests/test_lab.py --browser` with Playwright and
Chromium. Set `CHROMIUM_EXECUTABLE_PATH` to use a system browser. The
fixtures exercise both offline exports and a live catalog with a removed
suite. A selection with no runnable matches must never start a full run.
Keep the seven-minute browser deadline inside `runBrowser` so Playwright
can close Chromium and its profile on failure. The browser fixture also
stalls a separate real browser and verifies its disconnection. Allow extra
time in the Python wrapper for launch, shutdown and signal handling.

Test Lab sends `require_all` with an empty suite list for the full check.
A coverage gap can cause exit 1 with all cases passing. Preserve that
report and its `full_check.gaps` for history and export. The shortcuts in
**Unmet requirements** use the displayed report’s measured counters.
Check focus, filter reset, and source links on both live and exported
reports with `python3 tests/test_lab.py --browser`. Check the
combined outcome against the exit status and the measured totals before
showing a full pass. A live full pass needs both
`full_check.require_compiler_trials` and `full_check.require_case_references`.
Earlier reports lack one or both markers. Show their original result
and explain the difference. Keep `full_check` and the per-batch `timeout`
optional in the reader. Run `python3 tests/contract_runner.py` and
`python3 tests/test_lab.py --browser` after changing the report format.

The optional `first_inputs` array parallels `trial_hits` in a passing
case. `tools/contracts.py` keeps the first active trial at SDK and kernel
entry or at a direct source line. `bootstrap/test_hits.rs` emits a live
line only on the first transition to trial coverage in contract mode.
Match these lines with the driver's final `sampled` ranges before saving
a value. Hints alone cannot add coverage. If a helper also runs in
the SDK, compare its two trial positions before choosing the first
value. A null slot supports older drivers. Keep decimal strings intact
through Test Lab to preserve all 64 bits. Compact JSON saves space in
the bounded 32 MiB report reader. A full run with more than 3,000
tests and per-input evidence exceeded 16 MiB even in compact JSON.
Keep the bound on the file read before JSON decoding. Check the exact
limit and the first byte over with `verify_review_command` in
`tests/test_lab.py`. Replay must select the suite beside
the input, even when the inspector was opened from another suite.

When two native RustV traits provide a method on the same type,
`tools/contract_coverage.py` adds the trait path to the probe name
in both source and generated output. Keep unique free function names stable.
When matching native bodies, follow inline modules to the closing brace
and include their path only if the same name and receiver occur in more
than one module. Recognize indented implementations but keep macro
placeholders under their macro name. `python3 tests/contract_runner.py`
checks the color adapter's two formatters, both GLB parsers, sibling
modules and rejection of a repeated method in a single module. Its
one-case kernel probe compiles every slice kernel. Allow each compiler
the CLI's usual 180 seconds and keep the replay limit at 90 seconds.
Keep browser-only `#[cfg(target_family = "wasm")]` directly above
the function, module or implementation to omit it from native counts.

The independent source inventory also scans those items. In
`tools/contract_coverage.py`, `include_browser=True` gives them
`wasm.` names so a native hit cannot satisfy a fallback. Only sources
built by `tools/contract_adapters.py` receive these test probes.
`stdlib.web_auth` exercises both the browser worker and the comparison
callback using the same verified provider and feature as the browser build.
It compares the SDK and browser outputs and checks tag rejection. This
host-side check measures functional behavior only. The frontend build
and browser examples cover actual WebAssembly execution.
`stdlib.web_adapters` lowers the real RustV adapters, selects the
browser conditions on the host and emits fresh, unmeasured cores.
This keeps copied code out of SDK line totals and lets tests reach
the last stream owner's release, the borrowed raster decoder and the
unavailable color entropy path. This check does not run a WebAssembly
engine. Run `python3 tools/contracts.py stdlib.web_adapters stdlib.web_auth stdlib.socket_io --stage 2 --from-draw 0 --cases 512 --seed 1518137 --sdk-coverage --timeout 1200`.

Keep `native_entry` in `tools/test_lab/source_totals.rv` aligned with the
production paths in `contract_coverage.NATIVE_ADAPTER`, including
`native/system/`. These sources have entry probes only. Count public
package aliases only for recorded hits with a listed call and a matching
`stdlib/packages/<module>/lib.rv` input. Prefer explicit source mappings.
`entry_only_sources` combines distinct hits with `sources.missing`
before checking the size of the inventory. A shortfall of unknown origin
must still suppress the bars. `python3 tests/test_lab.py --browser` checks
the separate denominator for the functions with location data.

In `tools/test_lab/source_totals.rv`, combine only a complete set of
measured bodies, using `sources.targets` to group aliases. A location is
missing if every copy missed it, including hits outside trials only.
Block numbers differ by build. For shared gaps require unique line,
column and arm triples and matching labels. Retain just line totals when
an outcome cannot be matched. Run `test_lab_source_totals` with the
Test Lab unit command above. Leave per-target checks independent.

Native record coverage identifies default methods by trait, template
bodies by macro and conversions by receiver and input type. The same
method name occurs in both profiles. Keep the direct stream writer in
`stdlib/modules/json/record_pages.rv` and its Serde counterpart in
`typed.rv`. `tools/contract_coverage.py` checks names after lowering and
rejects ambiguous matches. Reproduce with `python3 tests/contract_runner.py`.

`source_coverage` maps file and function pairs to test probe names in
`sources.targets`. List only translations needed in source review to
keep partial reports small. A direct copy of a public function uses
its source key. The SDK uses its public name. Keep the keys separate in
[the Test Lab view](../tools/test_lab/view.rv) so one copy cannot claim a
trial hit or replay from the other. Check with `python3 tools/contracts.py stdlib.glob stdlib.glob_collect --sdk-coverage --stage 2 --cases 32`
and `python3 tests/test_lab.py --browser`. Older reports omit the map.
Source search uses the complete entry list in each group. Keep a shared
function and all its lookup buttons together when filtering or paging.
The 103-entry browser fixture checks the final page, a name on a hidden
page and clearing the search. Raw HTML retains every entry.

Run `python3 tools/contracts.py stdlib.git stdlib.test --cases 256 --seed 761399`
after editing Git or the assertion library. Keep `git_history` in
`FRAGMENTS` so its RustV argument construction runs against the suite’s
local process callbacks. In `test_clone_retry_reports`, count attempts,
record the 500 and 1,000 ms delays and check the last failure before
allowing the fallback. No network or sleep is needed for this test.
In `tests/contracts/stdlib/git.rv`, compare registration indices,
canonical paths and opened checkouts with separate expected sequences.
The callbacks share task slots because the Git API borrows them as
immutable functions. Run `python3 tools/contracts.py stdlib.git --stage 2 --cases 256 --seed 1643137 --timeout 1800`.
In the two-row conflict fixture, the second row needs a complete 14-byte
report before its index lookup can run.

Keep `git_clean_update_control` in `test_fetch_decisions`,
`test_apply_guards` and `test_git_workspace_refusals`. A dirty checkout returns before the update
functions in `core/git/git_update.rv` run. Inputs divisible by 64
also exercise these functions on an independent clean checkout.
Run `python3 tools/contracts.py stdlib.git --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.

Run `python3 tools/contracts.py stdlib.git_exports kernel.git_zlib stdlib.raster --stage 2 --cases 64`.
A zero-depth ancestor with more than 4096 bytes exercises provider object
ownership. Keep the incomplete gzip header result in `gzip_read.rv`.
The standalone Git zlib kernel checks short and preset dictionary headers
without linking gzip. Include RGB residuals over 16 KiB in generated trials
as well as the fixed compression examples.

Use `rustv_git/contract-probes` for the bundled SDK's native Git
adapters as well as its regex implementation. Only the standalone Git
build recipe, system startup and stream fixtures have separate probes.
`tests/contracts/git_calls.rv` contains the calls shared by the isolated
checkout in `stdlib.git_exports` and `tests/library/git_http.py`. The
fixture is lowered separately and links the SDK's own Git library.
Run `python3 tools/contracts.py stdlib.git_exports --sdk-coverage --stage 2`
and inspect `library.untouched` in the report.

Run `python3 tests/contract_runner.py` to check the probe inventory and
the names shared by suites linked into one program. HTTP stream helpers,
byte search and regex share that namespace. Give private helpers distinct
names and keep the Git revision callback `find_tree_entry` distinct from
the regex function `find`. Check the combined program with
`python3 tools/contracts.py stdlib.adapters stdlib.cert_policy stdlib.git stdlib.git_build stdlib.http_listener stdlib.http_retry stdlib.matching_bytes stdlib.regex_budget stdlib.time --stage 2 --cases 8 --timeout 3600`.

In `test_git_local_fast_forward` copy the fixture for each input. Fetch
changes the remote-tracking reference, so sharing a checkout would lose
the first observation of a missing upstream. In `test_git_unborn_branch`
point the copied HEAD at a new branch and budget eight bytes for framing
in addition to the printed branch label and the untracked path.
Run `python3 tools/contracts.py stdlib.git --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.

Use `python3 tools/contracts.py stdlib.service_providers stdlib.git_system stdlib.sqlite_system --stage 2 --seed 1643137 --cases 256 --sdk-coverage --timeout 1800`
to measure the provider bodies absent from the default SDK. Keep the
adapter sources in `tools/contract_adapters.py` and the direct probe list
in `tools/contracts.py` together. `tests/contract_runner.py` checks that
registration alone still leaves them missing from execution counts.
`tests/contracts/openssl_device.rv` shares the service SDK's socket traits
and uses the local HTTPS fixture. Only its child sees `SSL_CERT_FILE`.
`make check-service-sdk` exercises the installed OpenSSL client against
`tests/sdk/http_component.py`. The service and full SDKs share explicit
path selection and file identity in `core/net/trust_paths.rv`. Keep the
service default on OpenSSL's system file and the directory override
private to HTTPS. Regenerate the trust policy for the provider fixture
and pinned LDAP peer whenever their shared TLS adapter changes.
`tests/contracts/git_system_device.rv` includes the lowered `ready` body in
separate modules to isolate its cached results, including failures. The
optional linked check needs the Linux libgit2 1.9 shared library. Run `python3 tools/contracts.py stdlib.git_build --stage 2 --sdk-coverage` to measure the offline build recipe and `python3 tests/sdk/vendor_sources.py` to check its archive and patched source pins. Run `python3 tests/sdk/git_layout.py` against the actual prepared headers.
Run `python3 tools/contracts.py stdlib.aws_lc stdlib.aws_lc_build stdlib.crypto stdlib.hash stdlib.net_tls stdlib.https --stage 2 --sdk-coverage`
for the AWS-LC adapter, build plan and consumers. The adapter fixture links
the installed provider. Only the instrumented copy of the constant version
accessor becomes a runtime function. `tests/sdk/vendor_sources.py` changes
the source archive, CMake inputs, declarations and merged headers one at
a time. `tests/sdk/direct_records.py build` checks the library and source
bundle. Test both Windows architectures when changing CMake or assembly flags.

Run `python3 tools/contracts.py stdlib.crypto stdlib.hash stdlib.vault stdlib.service_providers --stage 2 --sdk-coverage`
after changing either crypto provider. `tests/contracts/stdlib/service_providers.rv`
and `tests/contracts/openssl_device.rv` exchange sealed messages in both
directions and compare signatures using a new test seed for every input.
Exercise the installed Linux profile with `make check-service-sdk`. Include
`hash/crypto_keys.rv` when building the SAML signing adapter. Run
`python3 tools/contract_services.py` to check all five clients. For on-disk
compatibility run `python3 tests/library/vault_files.py OLD_DRIVER build/rustv2 build/service-sdk/rustv`
on Linux. Each ordered pair reads and edits a separate disposable vault.

For the TLS byte reader run `python3 tools/contracts.py stdlib.input_cursor stdlib.byte_input stdlib.net_tls stdlib.https --stage 2 --sdk-coverage`.
`tests/contracts/byte_input_device.rv` checks borrowed ranges, short reads,
partial callbacks and missing versus empty input. Only the measured copy
of the constant constructor uses runtime probes. `tests/sdk/direct_records.py build`
checks that the SDK contains the local reader. `python3 tests/sdk/vendor_sources.py`
checks the source inventory and package graph.

Check the PKI adapter with `python3 tools/contracts.py stdlib.pki_names stdlib.pki_pem stdlib.pki_types stdlib.aws_lc --stage 2 --sdk-coverage`.
`tests/contracts/pki_device.rv` exercises owned and borrowed bytes, cache
keys, DNS and IP conversions, private key wiping, interrupted readers and
unread suffixes. The constant constructors stay constant in the shipped
adapter. The measured copy uses runtime probes. Include `stdlib.net_tls`
and `stdlib.https` to cover the consumers.

Run `python3 tools/contracts.py stdlib.secret_memory stdlib.pki_types --stage 2 --sdk-coverage`
for explicit and automatic wiping, clone replacement and spare capacity.
After `make build/zeroize.rs` inspect optimized output with
`rustc --edition=2021 --crate-type=lib --emit=llvm-ir -O build/zeroize.rs -o build/wipe.ll`.
Check for volatile zero stores and a compiler fence in the wipe function.

Check `stdlib.tls_compare` and `stdlib.net_tls` with `tools/contracts.py --stage 2 --sdk-coverage`.
`tests/contracts/tls_compare_device.rv` checks empty, unequal and unaligned
inputs and changes every byte in turn. These functional checks do not
measure timing. Keep the actual comparison in the cryptographic provider.

Run `python3 tools/contracts.py stdlib.once_value --stage 2 --sdk-coverage`
to check provider box ownership and single execution of the browser
initializer. The test races eight threads and checks that each losing
thread recovers its own allocation. `python3 tests/sdk/vendor_sources.py`
checks both lockfiles. The worker disables `wasm-bindgen` by default.
To exercise its optional path, build a separate `wasm32-unknown-unknown`
client using the version from `web/Cargo.lock` and the same `once_cell`
patch. Check that repeated reads of `__rt::LazyCell` run the factory once.

The SQLite fixture measures the standalone SQL text copy token even when
there is no system library. Lower the real command SDK driver for the linked
test, overwrite the parameter before stepping and check empty strings and
embedded NULs. Only the binding gets a second build with probes.

In `test_tree_borrowed_ranges` end an exact 20-byte ID at `MAX_INT`.
Replay inputs 0 through 19 for each short ID. The callbacks check the
boundaries of the header, name and ID separately. Keep the byte samples
from `git_fixture` in a detached commit so the checkout and mirror tests
retain their two-file history. `test_git_snapshot_bytes` checks both
paths through the SDK's lossy decoder and the raw blob byte limit.
The shared checkout resolves a relative alternate from its object directory.
Keep its primary object store empty and the second packed name byte-valued.
`test_shared_object_checkout` checks abbreviated IDs, reflogs, missing objects,
branch status and the included origin without network access.
The nested fixture keeps its gitlink at the original commit and adds an
untracked file. The filtered checkout repeats the staged conflict with a
named filter and no external command. In the literal checkout, padding
after the loose branch ID sends `test_git_nested_and_filtered_status`
through the full reference reader. Keep the reports identical to the
unfiltered checkout. The non-UTF-8 packed name in the shared checkout
no longer forces that path. Check `Reference.shorthand`, `status_target`
and `Database.checked_peel` with `python3 tools/contracts.py stdlib.git
--stage 2 --sdk-coverage`.

Run `python3 tools/contracts.py stdlib.git stdlib.http_listener
stdlib.http_retry stdlib.time --stage 2` to reproduce the combined batch.
Declarations for `stream` and `header` in `core/http_stream/http_stream.rv`
take precedence over same-named locals in direct calls and bare callback
arguments. Give checkout callbacks distinct names so the same test works alone and
in that batch. In both views of `git_fixture`, `refs/heads/main` names a
branch and `refs//heads/main` is an invalid revision. A live reference
lookup can normalize separators, but revision parsing rejects empty parts.

Replay `python3 tools/contracts.py stdlib.git --stage 2 --replay 18446744073709551614`.
This unsigned input cannot be used directly as the magnitude of a negative
signed timestamp. Check its rejection and reduce the magnitude only for
the valid commit sample in `test_commit_header_reader`.

The SDK exercises the real tree reader and
rejects malformed revisions before invoking an engine. Keep the public
calls in `test_git_workspace_refusals` and `test_git_local_fast_forward`
inside trials. A dirty checkout alone returns before the RustV fetch and
apply decisions. In Test Lab, check `git.head_commit` against the refused
plan in `test_apply_guards`. Verify `git.apply_update` in the fast-forward
test, which changes the checkout after fetching. In `test_git_tree_limits`
reduce only one of the six budgets so the diagnostic identifies the
intended failure. The clean empty commit needs no index. Its local file
remote supplies two tracked files, and the checkout needs `objects/pack`
to receive them. In `test_mirror_references`, create a fresh obsolete
reference below the bare backup's `refs/heads` on every draw before
calling `git.mirror`. Alternate a plain path and a file URL in
`test_git_clone_local`. On Linux the runner copies the small bare repository
into a private directory on `/dev/shm` when its filesystem differs from the
batch directory. This exercises `copy_clone_file` on real objects. Use a
disk-backed batch directory and writable shared memory for full coverage.
The same-device fallback exercises the path clone without requiring a mount.
In `test_git_local_transport`, configure a fresh
local clone to fetch from the test's loopback HTTP listener. Invalid
origin arguments alone return before the external transfer policy runs.
The listener only returns 404 for Git discovery. Check one attempt,
no partial directory and an unchanged checkout. Keep the SDK path inside
the empty fixture so a regression cannot launch a bundled engine. Check trial hits with
`python3 tools/contracts.py stdlib.git --stage 2 --cases 512 --seed 1027349 --sdk-coverage --timeout 1200`.
Supply files for
`test.fixture` only under the private batch directory. The POSIX link
target there must stay inside the batch. Check setup and companion line
numbers with `python3 tests/contract_runner.py`.

Run `python3 tools/contracts.py stdlib.lfs --stage 2 --cases 256 --seed 1102139 --sdk-coverage --timeout 1200`
to check the five LFS entry points alongside their RustV plans. In
`test_lfs_checkout_validation_order`, keep the temporary directory as
both checkout and SDK root. Its `.git` file stops valid plans in
`stdlib/modules/git/lfs.rv` before any engine lookup or network access.

In the measured SDK, write property and trial markers directly in
`stdlib/prelude/prelude.rv`. Otherwise logging an input can wake a blocking
worker after the trial starts. In `tests/contracts/runtime_probes.rv`,
`observe` identifies the markers and changes the phase only at the
start or end of input trials. Keep ordinary stderr on its normal path.
Run `python3 tools/contracts.py stdlib.mssql stdlib.structured_text stdlib.task_inspection --stage 2 --seed 1524137 --cases 128 --sdk-coverage --timeout 1200 --report build/contracts/workers.json`.
Look at `trial_hits`. The local SQL checks and TOML edits should have
no blocking jobs, while task inspection still measures its workers.

The runner merges the test program's stdout and stderr. In
`tests/contracts/runtime_probes.rv` keep each measured entry and SDK
location on a fresh line. Only the first visit per phase is reported.
A prompt without a newline used to hide that visit. In measured runs
`read_results` skips empty probe separators before keeping the last
4 KiB of a diagnostic. Run `python3 tests/contract_runner.py` for the
merged output, repeated calls, child process and diagnostic checks.

For measured SDK entries, run `make check-contracts CONTRACT_FLAGS=--measure-stdlib`.
`tools/contract_coverage.py` maps Make's native module prerequisites to
RustV functions and instruments copies of the generated code. Check the
mapping whenever output naming, scalar wrappers, async lowering or SDK
dependencies change. Runtime probes and native compiler LCOV cover
different builds. Report unobserved internal bodies separately from
missing public calls. Keep the Cargo target directory and SDK version
separate so a test binary cannot replace the user's normal build.
Hold the probe cache lock through the Cargo build and dependency copies.
Two measured builds may share a target directory. Symlinks into it left
an earlier test SDK unable to load its modules when Cargo rewrote a
dependency. The runner regression replaces and removes artifacts after
copying. The tests themselves can still run concurrently.

Use one beat per second in `test_lantern_beat_clock` so the
increment is exact. Vary the starting counter around the largest
value that still allows the full step. In `test_lantern_palette`
request index 15 with 15, 16 and 17 entries. Only the middle
palette has the entry and stays within the size limit.
Run the generated palette samples before the fixed 512-pixel
examples so the first image worker starts inside a trial.
Run `python3 tools/contracts.py lantern.clock lantern.textures lantern.timelines --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.

In `test_lantern_reflection` keep each starting body strictly between
the two walls. Check an overlapping wall and a zero-width wall in
the second slot so an earlier valid wall cannot hide either error.
Use exact powers of two for small directions and a nonzero subnormal
normal in `test_lantern_rectangles`. Widening before squaring must
preserve the reflection.
Run `python3 tools/contracts.py lantern.movement lantern.collision lantern.terrain lantern.projection lantern.vectors lantern.routes --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.

Run `python3 tools/contracts.py lantern.particles --stage 2 --from-draw 0 --cases 512 --seed 1499137 --sdk-coverage`.
In `test_lantern_emitter_limits`, use adjacent f32 values around 2^64
cycles and check that a rounded phase stays below one. Velocity v and
gravity -4v bring the head back to the edge after 0.5 seconds. The tail
alone exceeds the ±16384 limit in `core/lantern/lantern_sparks.rv`.

The `lantern` suites use the same source list as `docs_api.lantern_sources`.
The measured build instruments `build/lantern.rs` and links a private
`librustv_lantern.rlib` against the measured libraries. Count it separately
from the migration tracker's `std` inventory. Verify with
`python3 tools/contracts.py lantern --stage 2 --measure-stdlib`. Keep
`lantern_exports` and `lantern` optional in Test Lab for older saved reports.

Some private helpers are only called by Windows or real devices. The
runner's `COMPANIONS` links source files directly, using `FRAGMENTS`
for files that also contain embedded host declarations. Keep the body
and source line numbers intact. Test adapters live in
`tests/contracts/stdlib/{platform,playback,xml_input}.rv`. They provide
directory entries and a bounded byte reader without opening a device.
For a qualified host API, prefer `HOST_MODULES`. In
`core/fs/file_identity.rv`, change only the import to `use local host;` in the
temporary copy. The [fixture](../tests/contracts/identity_host.rv)
reports simulated observations and sentinel removal errors. The
[identity suite](../tests/contracts/stdlib/identity.rv) changes an
observation during the exclusive install callback to test revalidation
before the link fallback. The real OS checks stay in
`tests/programs/temporary/handles.rv`. Keep both handle and entropy
fixtures in `tests/programs/temporary/`. The source inventory deliberately
scans every RustV file in `stdlib/` for uncovered production bodies.
Never credit a fixture line as a source hit.

Build `make build/vendor.toml temporary-sources` and run
`RUSTV_CORE_DIR="$PWD/build" cargo test --offline --locked --manifest-path stdlib/Cargo.toml --config build/vendor.toml --target-dir build/cargo -p rustv_temp`.
The package tests named, unnamed and guarded entries. The separate
`entropy` target imports the same public provider as the file and color
modules. It checks slice boundaries, including zero-length buffers.
Use `python3 tools/contracts.py stdlib.identity stdlib.platform stdlib.playback stdlib.xml_input --measure-stdlib`
and inspect `library.source_only` in the JSON report. The SDK entry
requirement for public functions stays independent of source LCOV.

Use `python3 tools/contracts.py stdlib.xml stdlib.xml_input --stage 2 --cases 128 --seed 882093 --sdk-coverage`
to compare the file cursor with the direct byte reader in `core/xml/xml.rv`.
The latter injects short reads and a terminal read failure inside a token.
Keep the SDK and direct counts separate. A callback failure on demand
requires the direct fixture.

Run `python3 tools/contracts.py kernel.sdl_devices kernel.sdl_policy kernel.sdl_paths kernel.sdl_text kernel.sdl_graphics --cases 1024 --seed 892747`.
For `test_kernel_sdl_fold_pages`, use Unicode 15.1 full default folding
(common and full mappings). The 1,530 changed scalars occupy 25 pages.
Recompute `fold_reference` with Python's Unicode 15.1 `chr(code).casefold()`.
Skip identities, pad each result to three code points with zeroes and
sum `(code % 256 + 1) * (a + 257*b + 65537*c)` per page. The test also
checks that every resulting scalar is stable on a second fold.

Test the pinned SDL cursor's four-byte behavior separately from Unicode
conversion. The cursor treats NUL as a terminator and masks a payload bit
in the second byte. The conversion API preserves embedded NULs and must
round-trip complete scalars. Use a checked transfer size for allocations,
since the texture ABI truncates products to 32 bits.

Run `python3 tools/contracts.py kernel.resampling kernel.packed --stage 2 --cases 1024 --seed 1482137 --from-draw 0 --sdk-coverage --timeout 1200`.
For matching rates, plan up to the signed frame limit without allocating
the output. Convert small PCM clips and check each stereo lane against
signed sample values. In `test_kernel_cached_filter` compare a 2× stream
starting at half-frame step `q` with the whole clip from output byte `q`.
Use all 13 legal steps and reject an extra byte or a missing byte in the
filter. `test_kernel_swizzle_lanes` keeps the destination X byte for
scalar XRGB to XBGR and sets it to 255 for the SIMD path.

In `tests/contracts/kernel/packed.rv`, compare the generated and general
ARGB paths to a channel model for copy and all six blend flags. Use
source `0x80010101` over `0x7f020202` to distinguish multiply rounding.
The generated path divides 2 and 254 separately by 255, while the
general path divides 256 once. Each trial also checks rejected 15-byte
rows and padding around both 16-byte destinations. Conflicting
blend bits leave a generated ARGB row unchanged.
Run `python3 tools/contracts.py kernel.packed --stage 2 --from-draw 0 --cases 512 --seed 1530137 --sdk-coverage --timeout 1200`.

Run `python3 tools/contracts.py kernel.frames --stage 2 --seed 1537137 --from-draw 0 --cases 512 --sdk-coverage --timeout 1200`.
`tests/contracts/kernel/frames.rv` checks exact video spans and
interleaves two planes independently for odd dimensions. Equal video
spaces use no scratch. Different spaces need two RGB strips of up to
16 rows plus 1,088 bytes. Neutral chroma preserves full-range gray.
P010 keeps the high ten bits of each word. The measurements reached
39 of 42 lines of `sdl_convert_frame`. The three remaining returns
handle failures inside the per-strip calls after frame validation.

Run `python3 tests/sdk/kernel_byte_order.py kernel.frames --stage 2 --cases 234 --seed 1576137`
with the PowerPC64 tools. The RGB565 check in `tests/contracts/kernel/frames.rv`
reads each packed word in native order, then checks each expanded byte
in RGBA order. Keep the identity copy and HDR alpha cases separate.
The format initialization failure in `sdl_convert_pixels` follows the
format lookup and both fixed 32-byte descriptor allocations. Unknown
names return earlier. These trials leave that internal failure unclaimed.

Run `python3 tools/contracts.py kernel.presentation --stage 2 --cases 256 --seed 1616137 --sdk-coverage --timeout 1200`.
In `test_kernel_nearest_rotation`, the fixed coefficients for 4/5 and
3/5 are 4 and 3 times 13,107. Positive multiples of five land just
below a pixel edge. Negative multiples land just above it. Together
with the quarter turns this reached all 96 lines and 60 outcomes of
`sdl_rotation`, `rotate_quarter` and `sdl_rotate`. Also run
`python3 tests/sdk/kernel_byte_order.py kernel.presentation --stage 2 --seed 1616137 --cases 512`
with the PowerPC64 tools to check byte and word copies on big endian.

`python3 tools/contracts.py kernel.scale --stage 2 --seed 1627137 --cases 512 --sdk-coverage --timeout 1200`
reached the 103 lines and 50 outcomes of all six functions in `scale.rv`.
The independent checks use row strides with three bytes of padding,
a two-pixel source at 189× to 191× zoom and a bilinear grid with
weights in sixteenths. At 190×, the fixed-point step is 344, so
`190 * 344 + 172` still selects pixel zero. Keep the equal-width case
to check row copies, and run `python3 tests/sdk/kernel_byte_order.py kernel.scale --stage 2 --seed 1627137 --cases 512`
to check the same byte sequences on PowerPC64.

Run `python3 tools/contracts.py kernel.png_deflate kernel.zstandard kernel.video --stage 2 --from-input 0 --cases 65 --sdk-coverage --timeout 1500`.
`test_kernel_png_long_codes` uses a dynamic DEFLATE tree with a literal
at every width through 15. Check the raw row independently with zlib.
`test_kernel_png_end_code` flips bit 91 of the raw stream, the sole
one-bit end marker. Keep the following stored block and the grayscale
row identical and recompute the PNG chunk CRC in both cases.
`test_kernel_zstd_tail_lengths` uses the final four bytes of frames made
with `zstd --check` for ascending sequences of zero to 64 bytes. The
checksum covers the payload across the split, including an empty block.
`test_kernel_video_primary_encode` uses fixed Y, U and V values for
solid red, green and blue. Keep these independent of the conversion
functions so changes to coefficients or rounding are visible.

Run `python3 tools/contracts.py kernel.video kernel.packed --stage 2 --cases 512 --seed 1468137 --from-draw 0 --sdk-coverage --timeout 1200`.
In `test_kernel_video_crops`, mark samples by visiting each pixel so
the reference handles shared chroma independently of the row spans
used by `sdl_video_patch`. For `test_kernel_packed_keyed`, end the
buffer after the last pixel. A full trailing pitch would conceal a
one-byte deficit.

Run `python3 tools/contracts.py kernel.video kernel.alpha kernel.bmp --stage 2 --sdk-coverage --cases 1024 --seed 471179`.
In `tests/contracts/kernel/video.rv` fill the source and expected buffer
from the same grid with different padding. Keep the P010 low byte for a
same-format copy. For packed to planar conversion, truncate the average
of two 8-bit chroma samples before shifting to 16 bits.
Run `python3 tools/contracts.py kernel.video --stage 2 --sdk-coverage --cases 4096 --seed 1384137 --timeout 1200`.
In `test_kernel_video_colors`, displace U and V by equal or opposite
steps of 16 for NV12 and 64 for P010. The expected offsets come from
those two directions. Check every luma value and steps from −3 to 3
against `yuvnv12_rgb24_std` and `yuvp010_xbgr2101010_std` in the pinned
SDL source. The 60,928 reference vectors use all five spaces for NV12
and the three full-range spaces for P010. RustV also tests limited-range
P010 with black at 64. Keep low padding bits set in the source samples
and stop the destination at the last active pixel.

In `bmp.rv`, a bad RLE index may change scratch space. It must leave the
RGBA buffer untouched. Use odd deltas to test both halves of a byte.
Raw indexed rows decode in order. Check the output guard from the
first invalid pixel, since earlier pixels can already be visible.

Run `python3 tools/contracts.py kernel.render --stage 2 --cases 4096 --seed 1023157 --sdk-coverage --timeout 1200`.
The ink tests use additive blending to count overlapping rectangles.
Keep the limit large enough for earlier items when testing an invalid
final dimension. Test a one-pixel budget shortfall separately.

In `test_kernel_stamp_windows`, count visible positions on each axis
of a 7×6 frame independently of the SDL intersection routine. A source
crop at (0.5, 1.5) touches the right and bottom after rounding.
`test_kernel_stamp_limits` distinguishes a fully clipped success from
each of six errors and checks for a cleared sampling window in both.
Run `python3 tools/contracts.py kernel.render --stage 2 --cases 1024 --seed 1539137 --from-draw 0 --sdk-coverage --timeout 1200`.

Run `python3 tools/contracts.py kernel.drawing --stage 2 --cases 4096 --seed 1023157 --sdk-coverage --timeout 1200`.
The drawing suite checks separately rounded channels and compares the line
stepper with rational interpolation. Replay zero checks every pair of endpoints
on a 7×7 grid. Additive strokes reveal double writes at strip joints.

Run `python3 tools/contracts.py kernel.rle --stage 2 --cases 4096 --seed 932471 --sdk-coverage --timeout 1200`.
Compare the packed operations in `stdlib/sdl/src/rle.rv` to separate
channel arithmetic in `tests/contracts/kernel/rle.rv`. A short encoding
buffer may contain a partial run. Drawing must validate the entire
requested span before changing a destination pixel. The slice tests
do not exercise the huge-plane overflow guard or a changed row offset
after validation.

Run `python3 tools/contracts.py kernel.blit kernel.blit_bounds kernel.color --stage 2 --cases 1024 --seed 687301 --sdk-coverage --timeout 1200`.
These three suites exercise every recorded outcome in
`stdlib/sdl/src/blit_float.rv`. The blend reference uses eighths for
samples and 255ths for modulation. A half-to-float round trip cannot
test finite overflow, so `kernel.color` also starts with magnitudes of
at least 65,536 and checks both signs of infinity.

Run `python3 tools/contracts.py kernel.blit kernel.synth --stage 2 --from-input 0 --cases 256 --sdk-coverage --timeout 1200`.
The low five bits of `test_kernel_transfer_policy` inputs enable SDL
routes independently. The next three bits supply RLE hints. Keep the
expected integer fallback separate from generated and indexed paths.
The direct `note_number` checks in `tests/contracts/kernel/synth.rv`
use an octave-zero table independent of frequency rounding.

Run `python3 tools/contracts.py kernel.checksum kernel.blocks --stage 2 --sdk-coverage --cases 256`.
The hash module calls `native.adler32` and `native.crc32` directly.
Keep the four `core/compression/checksum.rv` exports in `contract_kernels.sources`
to test the slice entry points. The runner maps actual kernel probes
by full name and source file into `library.source_only` for shared
helpers. A hit in `core/native/native_checksum.rv` cannot cover the wrapper.

`TARGET_SOURCES` in `tools/contracts.py` identifies helpers specific to
other targets. Include them in the helper denominator even on a partial
run. In `tests/contract_runner.py`, count the definitions in every
`stdlib.git_build` target source when checking the untouched helpers.
That suite also has SDK companions, which are measured separately.
`stdlib.adapters` tests `encoding_sync`, `source_playground` and
`disk_playground` in isolation because they define names also used by the
prelude. Check accepted UTF-8 and rejection separately. The embedded
decoder uses a fixed error while the native one reports a byte position.
Run `python3 tools/contracts.py stdlib.adapters --cases 2048`.

Run `python3 tools/contracts.py language.guards --stage 2 --from-input 0 --cases 9`.
In `test_language_arithmetic_guards`, compare each child's ordered operand
markers with the exact prefix for its first arithmetic error. Input 7
would also divide by zero if evaluation continued after multiplication
overflowed. Keep both calculations dynamic. Cases 0 and 8 complete all
seven reads and return the largest and smallest unsigned results.

The [guard cases](../tests/contracts/language/guards.rv) use
`process.start_self` to exercise checked failures. Require both the
diagnostic and exit code, with valid control runs for the same operations.
Keep the signed negation and remainder inputs dynamic. A constant expression
could fail at compile time and skip the runtime guard. The `last-valid`
case also checks the last valid integer result and a whole UTF-8 character.
Run `python3 tools/contracts.py stdlib.text language.guards --stage 2 --cases 256 --seed 983645 --sdk-coverage --timeout 1200`.
Run `python3 tools/contracts.py language.guards --stage 2 --seed 2033137 --cases 256`.
`guard_child` takes the byte width from the low two bits. Clear them in
the parent and vary the slice length and needle independently. An empty
iteration or a false search result must fail the test if the width check
is skipped. Keep the child diagnostic, exit status and `past guard` checks.
In `tests/contracts/stdlib/text.rv`, build the expected string from
whole scalars with known encodings. Keep both a local view and a
computed argument. A local view can use the borrowed path in
`compiler/reads.rv`. A computed argument measures `text.view_len`,
`text.view_byte` and `text.view_scalar` in `core/text/text_storage.rv`.
In `language/guards.rv`, `repeat-width` exceeds the integer product
limit before allocation. Check the diagnostic and child exit status.

Run `python3 tools/contracts.py language.guards --replay 18446744073709551615`
when changing native bounds checks or runtime diagnostics.

Run `python3 tools/contracts.py --strict --stage 2` after each port. The
standard library suites now cover the migration inventory. A new public
RustV name appears as a gap until its own module suite calls it. Prefer
small independent reference models (see `stdlib/graph.rv` for all-pairs
distances and `stdlib/ranges.rv` for scheduling). In `test_graph_dag_paths`
the low ten bits select edges in topological order. Keep the node keys out
of numeric order so that the longest path tie check exercises key ordering.
Run `python3 tools/contracts.py stdlib.graph stdlib.grid stdlib.strokes --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
When a stroke pauses at a corner, a distance sample there must use
the last point at the corner. The time sample can be inside the pause.
Keep both timestamps in the input stroke and check that appending the
last segment leaves the original points unchanged.

Run `python3 tools/contracts.py stdlib.graph --stage 2 --cases 1024 --seed 1240137 --sdk-coverage --timeout 1200`.
Use `--from-input 0 --cases 81` for all size and subset combinations in
`test_graph_dense_limits`. In `test_graph_path_limits` a descending chain
of n keys has a shortest path with n vertices. Closing it visits n+1 keys
including the repeat. Keep the one-node loop in this sweep.
Run `python3 tools/contracts.py stdlib.ids stdlib.uuid stdlib.random stdlib.hash --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
Keep CUID1 and CUID2 separate. The legacy predicate permits ASCII
punctuation after the initial `c`. The newer one rejects punctuation.
For UUIDs, derive the same value with a namespace name and its parsed
UUID. Check output windows against the existing hash fixture, including
the empty slice at its end.

Run `python3 tools/contracts.py stdlib.ids stdlib.ids_sequence --stage 2 --from-input 0 --cases 275 --sdk-coverage --timeout 2400`.
Keep the network bit and parser checks in `stdlib.ids`. The
`ids_sequence` suite links `core/ids/ids.rv` and the `_suffix` function
from `core/ids/object_id.rv` to supply prior values, clock steps and
byte blocks. Preserve the byte cursor across NanoID refills. Restarting
a descending source at 255 can supply only rejected bytes on short reads.
The bounded test source reports this as an error.

Run `python3 tools/contracts.py stdlib.buffer stdlib.grid stdlib.ranges stdlib.text --stage 2 --seed 2037137 --cases 256 --sdk-coverage --timeout 1500`.
Use `--from-input 0 --cases 65` to cover each alignment power, list size
and strip length in the boundary cases. The range histogram spans nearly
the entire integer domain without constructing a list of those positions.
A direct loop over code points, lines or words can bypass the SDK call.
Keep the saved iterators in `test_text_iterator_ends` and check the
same values in direct loops to exercise both paths.
Generate the digit after the unsigned maximum in the target base, carrying
into the prefix if needed.

Run `python3 tools/contracts.py stdlib.grid stdlib.ranges stdlib.binary stdlib.bytes stdlib.color stdlib.color_input stdlib.unicode stdlib.uuid stdlib.ids stdlib.csv stdlib.csv_records stdlib.structured_text --stage 2 --seed 1255137 --cases 256 --sdk-coverage --timeout 1200`.
Keep the edge order in `check_grid_walls` independent of the coordinate
helpers. Distances omit blocked cells, but a walker may leave a newly
blocked start. In `test_range_sparse_limits` compute the expected rank
by subtracting the gap, so the test never forms a sum beyond `MAX_INT`.
For CSV verification include `stdlib.structured_text` for the mutated
records check. Check each module using `--verify-checks stdlib.NAME`.

Run [the history, file and worker checks](../docs/contract-tests.md#check-history-files-and-workers)
with seed `1290137`. In `tests/contracts/stdlib/history.rv` the model
keeps one list in chronological order. Compare both stacks after each
of 32 actions. In `tests/contracts/stdlib/parallel.rv` check the first
failing batch, since workers can finish in any order. After closing a
pool, a filter must yield one error and run no predicate. Use the
archive fixture to verify all shared writer handles close on failure.
The Linux display fixture and headless clipboard tests need the runner's
isolated environment for the entire group to verify.
In `tests/contracts/stdlib/desktop.rv` exercise all three display modes
on the first input and sample subsequent ones to limit process launches.
Choosing the mode only by remainder missed `desktop.resume_virtual` with
`python3 tools/contracts.py stdlib.desktop --from-draw 0 --cases 128 --seed 1496137 --stage 2 --sdk-coverage`.
A single replay must exercise all six public entries.

Run `python3 tools/contracts.py stdlib.task stdlib.git stdlib.mssql --stage 2 --cases 96 --seed 1396137 --sdk-coverage --timeout 2400`
on each stage to compare trial hits. In `test_task_cancel_group_and_reuse`,
have each job signal entry before cancellation. Submitting a job does
not guarantee that it has begun. In `test_git_local_transport`, wait for
the initial discovery response before counting calls. Otherwise the
server may start just inside or outside the first trial.

Run `python3 tools/contracts.py stdlib.task_inspection --stage 2 --replay 16676212159154118799 --sdk-coverage --timeout 1200`.
`stdlib/modules/task/task_channels.rv` registers `task.send` before it
checks for free space. `stdlib/runtime/trace.rv` can sample that wait during
setup. In `tests/contracts/stdlib/task_inspection.rv`, prefill with
`try_send`, check that one more send would block and inspect only the
first trial. Keep the length and capacity assertions for both workers.
Require both wait times to advance before delivery so the test also
checks a later snapshot when the first read already sees both waits.

Run `python3 tools/contracts.py stdlib.task_inspection stdlib.mssql --stage 2 --seed 1524137 --cases 256 --sdk-coverage --timeout 1200`.
On this seed the three-stage call comparison saw `time.sleep` on two
stages and five task cleanup functions on just one in `test_mssql_api`.
Bind the SQL fixture before the local validation trials and submit it
afterwards. Server shutdown can otherwise overlap the trials. Keep the
comparison sensitive to indirect calls.

Run `python3 tools/contracts.py stdlib.task --stage 2 --cases 128 --seed 934100 --sdk-coverage`
for `task.select_pair` and `task.send_timeout`. Start with a new pair
per draw so that the first ready side is deterministic. Use an already
cancelled token and a zero timer for ties. A full channel stays full
until the blocked send has returned, with no scheduling assumptions.

Run `python3 tools/contracts.py stdlib.process --stage 2 --cases 256 --seed 711013 --sdk-coverage --timeout 1200`.
The child in `test_process_generated_child` inherits its test name.
Handle its arguments before starting a trial to prevent recursive
launches. Use the public calls for live capture and pipes. Link
`core/runtime/process_io.rv` directly to test discard errors and observe
close-before-wait ordering without a race.

Run `python3 tools/contracts.py stdlib.process --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
Handle the `edge` argument before entering trials in `test_process_merged`.
The reader counts the delimiter in the limit. After 65,535 ASCII bytes,
only the first byte of lambda fits, so expect one replacement character,
the truncation notice and a clean second line. In `test_process_detached_log`
accept either order of the two writes and verify their full byte count
including the prefix only when it survives rotation.

Replay `python3 tools/contracts.py stdlib.process stdlib.unix_host --stage 2 --sdk-coverage --replay 0`.
On Unix, a probe inside `new_session` wrote a record into the redirected
log before exec and broke `test_process_log_refusal` at its exact byte
limit. A child still has the parent’s arguments at this point.
`sdk_native_probe` in `tools/contract_coverage.py` leaves both pre-exec
callbacks free of logging. Exercise the same bodies in the [Unix fixture](../tests/contracts/unix_device.rv)
with simulated system calls. Review `PRE_EXEC` when adding a new hook.
`tests/contract_runner.py` checks the hook list and both probe modes.
The hosted and standalone kits now share `wait_readable` in
`stdlib/modules/platform/unix_poll.rv`. Link it with `watch` and
`writable` in `tests/contracts/unix_device.rv`. The scripted poller
checks the requested descriptors, event masks and timeout. A stop
hangup signals cancellation even when input arrives at the same time.

Replay `python3 tools/contracts.py stdlib.process --stage 1 --seed 828383 --sdk-coverage --replay 1`.
The driver starts a case without arguments. Its copies inherit
`RUSTV_TEST_CASE` and receive the operation as an argument. Keep
body and site markers out of their stderr in the measured SDK.
`tests/contracts/runtime_probes.rv` supplies both hooks, and
`tests/contract_runner.py` checks the same code with and without
the inherited case. The slice adapter in `tests/contracts/kernel_host.rv`
records its own calls, all inside trials.

For the [audio checks](../docs/contract-tests.md#check-wav-headers)
run `python3 tools/contracts.py stdlib.dsp stdlib.pcm stdlib.wav stdlib.resample stdlib.music --stage 2 --seed 1277137 --cases 256 --sdk-coverage --timeout 2400`.
Change both rate fields in the same WAV file to zero. A nonzero byte
rate would test the existing format consistency check. The independent
fixtures in `tests/stages/wav_read.py` cover PCM, float and extensible
headers. Repeat with stages 0 and 1.

Run `python3 tests/library/audio_device.py build/kit` with the selected
SDK. The Windows ARM64 runner has reported a sharing violation for
`test.exe` after all four tests passed. Retry only removal of that file
for up to three seconds. Keep other cleanup and child failures visible.

Use private temporary files for I/O. The SDK tests in `stdlib.audio`
pass only invalid or empty WAVs to `audio.play_wav`. For nonempty frames
`stdlib.playback` links the playback loop from `core/audio/audio.rv` and all
five bodies from `core/audio/audio_device.rv`. Its in-memory reader and sink
use [local types](../tests/contracts/playback_host.rv) and a simulated
clock. The runner redirects the host import and blanks host function
declarations. `tests/contract_runner.py` checks all other lines against
the originals. Inspect direct source coverage for these calls with
`python3 tools/contracts.py stdlib.playback --stage 2 --cases 512 --seed 293129 --sdk-coverage --timeout 1200`.
Replay `0` for an exact 4,096-sample converted block and an interrupted
full write. Check reader errors at the first read, at refill and while
skipping the tail of a downsampled recording.

Run `python3 tools/contracts.py stdlib.net stdlib.net_lifetime --stage 2 --cases 256 --seed 962745 --sdk-coverage --timeout 1200`.
Keep the peer open in `test_net_pending_close` so a remote EOF cannot
stand in for cancellation. A group must make no progress before the
first close. Vary the closing order and require exactly one result
per task before its operation times out. In `net_lifetime.rv`, close
from inside the accept callback and check the revision after closing
through multiple aliases.

In `test_net_split_retry`, alternate exact and framed reads after a partial
header or body and check a sentinel frame after the retry. Keep the
same-address rebind in `test_net_last_reference`. A canceled TCP or
WebSocket accept can leave a listener in a poll snapshot until the next
refresh in `stdlib/modules/platform/socket_ready.rv`. Only those cases
retry the bind. Keep the immediate checks for idle listeners and UDP,
then use the old aliases while the replacements own the ports.

Run the private channel, socket, codec, PCM, metric, Parquet, replay and browser
fixtures through the RustV parallel entry point. `tools/contract_adapters.py`
selects an embedding runtime for the timer, blocking and serial fixtures
only when it belongs to the SDK. Honor `sdk-deps.list` even if an old
runtime remains on disk. Without it, use the exact measured dependencies.
Run `python3 tools/contracts.py stdlib.timer_dispatch stdlib.blocking_dispatch stdlib.serial_dispatch --stage 2 --cases 64`
on each profile. Both paths check early deadlines, FIFO dispatch and
worker isolation.

`make check-task-host` runs the embedding unit tests and
`tests/programs/concurrency/task_pool.rv` through Cargo with the host
features enabled. This target and `check-local-http-package` run
`tools/prepare_aws_lc.py` before Cargo. A fresh checkout has neither
of the native provider's generated configuration files.
Do not infer the selected runtime from an old library in
`build/stdlib-deps`. `tools/contract_coverage.py` also selects
`rustv_std/shared-runtime` so the measured SDK exercises both paths.
Use `python3 tests/library/tls_client.py` for the fragmented TLS exchange
and its independent 15 second deadline.

Run `python3 tools/contracts.py stdlib.net stdlib.https --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
`net_upgrade_probe` checks the entire exchange on both the original
listener and a replacement. A poll of an empty or closed listener
alone skips the upgrade. Keep the timed wait on the first UDP input,
including a replay, and the immediate poll on every input.

Run `python3 tools/contracts.py stdlib.net --stage 2 --cases 128`.
Pair each generated port with both a literal IPv4 address and that address
followed by a NUL and decimal suffix. The literal takes the RustV fast path.
The other reaches `rv_lookup` without an external DNS request. A success or
timeout cannot stand in for rejection of the malformed name.

Run `python3 tools/contracts.py stdlib.socket_io stdlib.socket_retry stdlib.socket_ready --stage 2 --from-input 0 --cases 289 --sdk-coverage`.
The selected stage's translation of `stdlib/modules/net/socket_io.rv`
exercises private vectored methods even on transports that only write
contiguous buffers. `tests/contracts/socket_fixture.rv` drives joined and
split streams through boxed and borrowed transports using
`parallel::run_app`. Check
the trait defaults and forwarding macro separately. Fill the entire
borrowed suffix before cancellation, failure, a short read and EOF so
a leaked reservation changes the result. The 32 KiB allocation forces
`append` to enforce its 16 KiB cap.
Keep `fallback_wait` in `tcp_stream.rv` distinct from `wait_for` so that
a host readiness notification cannot count for the timed fallback.

`tools/contract_adapters.py` selects the guarded `on_socket` body from the
chosen stage's translation of `stdlib/modules/net/net_host.rv` after
instrumentation. `tests/contracts/socket_retry_fixture.rv` supplies the
operation, including interruption and refusal. Credit the direct adapters in
`source_hits` so `library.source_only` distinguishes their calls from the
SDK's own. Run `python3 tests/contract_runner.py` to check extraction,
separate batches and single-input replay.

`tests/contracts/socket_ready_fixture.rv` supplies the Windows poller
interface to the translated `stdlib/modules/platform/socket_ready.rv`.
The first control pair fails. Retry, reuse and both readiness directions
run through the same queue. Check initialization in direct source hits
and the separate loopback exchange in the SDK's `TcpStream` hits.
Keep `contract_adapters.READY` in `EXTRA_MODULE_SUITES` so the suite
records a source line for its `bytes.concat` comparison. The same test
polls and drops the translated TCP `fallback_wait`, then lets another
wait finish before the loopback transfer.

Run `python3 tools/contracts.py stdlib.pipe_jobs stdlib.socket_ready stdlib.env_default --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1200`.
The [pipe fixture](../tests/contracts/pipe_fixture.rv) links the selected
stage's `stdlib/modules/platform/pipe_jobs.rv` with an in-process queue.
A held completion permits cancellation and waker replacement without
a scheduling race. Require the new waker before polling for the result.
Check direct source hits for the operation and subscription drop paths.

Run `python3 tools/contracts.py stdlib.pipe_queue --stage 2 --from-input 0 --cases 100 --sdk-coverage`.
The [pipe device fixture](../tests/contracts/pipe_device.rv) links the
lowered `stdlib/modules/platform/windows_pipe.rv` in its own library.
`disable_bindings` requires exactly one external declaration block.
The fixture treats addresses as opaque IDs and never dereferences them.
Keep buffers and control blocks registered until completion.
Queue cleanup and ticket identity are checked inside each trial.

Run `python3 tools/contracts.py stdlib.local_frames --stage 2 --from-input 0 --cases 162 --sdk-coverage`.
The [local fixture](../tests/contracts/local_fixture.rv) compiles the
Windows and unavailable implementations alongside the policies in
`core/io/io.rv` and `core/io/io_frame.rv`. Its scripted completions make
a pending accept and a cancelled read reproducible. Keep the input relay
on its own cursor and wait for it to finish before inspecting output.
Only the three adapter files in `stdlib/modules/net` receive these probes.

Run `python3 tools/contracts.py stdlib.net stdlib.websocket --stage 2 --cases 256 --seed 182713 --sdk-coverage --timeout 1200`.
Keep `tcp_connect_detailed` and both directions of `tcp_finish` inside
`trials` so the case trace includes these calls. Use loopback only.
Check the UDP limit against a closed socket to avoid platform-specific
fragmentation of large datagrams.

In [the network and framing checks](../docs/contract-tests.md#check-network-and-message-limits),
keep the listener and client address comparison inside the trial.
Check the multipart decoder again after rejecting header 33. In
`test_wire_recovery`, check the discard count separately from invalid
framing and checksum failures. In `test_sse_bounded_output` the decoder
is built before the trials, so credit only the feed and last ID calls.

When adding a property, vary inputs to the function under test, including
cases that already call it during setup. `stdlib.math` determines signed
overflow from operand signs, magnitudes and available range before
executing the operation. Keep `rem_euclid` and `rem_euclid64` inside
the trial callback in `tests/contracts/stdlib/math.rv`. The reference
uses integers with at most 24 or 53 bits so the scaled values are
exact. The remaining fallback in `math.floor_multiple_i64` follows a
positive-step guard. Integer remainder can fail only for a zero divisor
or the signed minimum divided by minus one.
Run `python3 tools/contracts.py stdlib.math_bytes --stage 2 --from-input 0 --cases 65536`
for all 256 by 256 byte pairs. Keep this suite separate so exhaustive runs
do not repeat unrelated floating-point tests. `test_math_byte_limits` uses
wider arithmetic for signed division and the low byte for wrapping results.
Run `python3 tools/contracts.py stdlib.math --stage 2 --from-input 0 --cases 2098`
for every finite positive binary power, including subnormal exponents.

Run `python3 tools/contracts.py stdlib.math_f32 stdlib.dsp stdlib.pcm stdlib.plot stdlib.stats --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
In `test_f32_rounding_carries`, set the first discarded bit of a
binary64 significand to make an exact tie. Check the low bit of the
retained fraction before carrying into the exponent. Keep the offset
within half a binary32 step. In `test_pcm_level_frames`, one nonzero
sample gives an independent RMS reference for both its own frame and
the whole signal. Include every channel in the denominator.

In `test_math_power_classes`, scale the exponent of the base and
divide the power by the same power of two. The product stays constant
and preserves the error in the binary64 representation of 2/3. Test
the last bit against the neighbor below four. Use `stdlib.host_values`
for the clamp panic and `python3 tests/stages/integer_math.py` to check
the diagnostic from a separate process.
Run `python3 tools/contracts.py stdlib.math stdlib.math_f32 --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.

Run `python3 tools/contracts.py stdlib.math --stage 2 --seed 1017553 --cases 1024 --sdk-coverage --timeout 1200`.
Keep `stdlib.math_f32` in `EXTRA_MODULE_SUITES`. These trials name the
single-precision functions and reach them directly. Testing a double
implementation alone leaves its single-precision wrapper unmeasured.
In `test_f32_scalar_root`, link `_sqrt_single` and its dependencies
from `core/math/elementary.rv` through `COMPANIONS` and `FRAGMENTS`.
`bootstrap/abi.rs` uses that helper for C and slice exports, while the
native test's `sqrt` calls the host. A binary32 midpoint needs at most
25 bits and its square at most 50. Keep the independent bounds as well
as the host comparison. Run `python3 tests/interop/native_library.py` to
verify export selection.
Run `python3 tools/contracts.py stdlib.math stdlib.math_bytes stdlib.math_f32 stdlib.metric_adapters stdlib.unix_host --stage 2 --seed 1212137 --cases 512 --sdk-coverage --timeout 1200`.
In `test_math_signed_bit_positions` compare each destination bit.
Reversing two rotations can hide a shared direction error. For total
order, compare words within each sign instead of using the SDK's key
transform. `test_f32_game_replay_bits` keeps the fixed reference values
and generates distances up to 4,095 encodings around each cutoff.
In `test_math_inverse_series`, reduce the magnitude to at most 1/2
and use the arcsine series instead of the library's arctangent.
Check both sides of the reduction point, cancellation and ±1. The
fixed reference words are rounded once from 90 decimal digits with
the exact binary64 inputs. For example, evaluate
`float(mpmath.asin(float.fromhex("0x1.27e136a038ea5p-1"))).hex()`
with `mpmath.mp.dps = 90`. The tests need no external math package.
Run `python3 tools/contracts.py stdlib.math stdlib.math_f32 --stage 2 --seed 1533137 --from-draw 0 --cases 4096 --sdk-coverage --timeout 1200`.
All 32 reviewed checks reached all 128 named functions between them
on each stage.

Run `python3 tools/contracts.py stdlib.numeric stdlib.sensors --stage 2 --seed 2059137 --cases 256 --sdk-coverage --timeout 1800`
for the combined measurement. The polynomial trials use independent
closed forms through degree 32. Preserve zero coefficients after
multiplication only where the expected degree requires them.

Run `python3 tools/contracts.py stdlib.math stdlib.decimal stdlib.numeric --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
The power tests use even binary exponents so the positive square
roots are exact. Keep the sign check for the fractional power of a
negative base separate. The decimal trials check the exact spelling
of both signs of a half unit before testing rounding.

Run `python3 tools/contracts.py stdlib.numeric --stage 2 --seed 1184137 --cases 1024 --sdk-coverage --timeout 1200`.
In `tests/contracts/stdlib/numeric.rv`, trace callbacks to check sample
reuse and the last affordable pair of evaluations. The extremal
coefficients of `x² ± x − 1` exercise both fallback divisions in
`core/numeric/numeric.rv` without changing the expected roots. On all
three stages the input trials reached 238 of 238 measured lines and
135 of 136 outcomes. The second real root's nonfinite guard remained
unreached. Keep the guard and report this coverage gap.

Run `python3 tools/contracts.py stdlib.math stdlib.math_f32 compiler.literals language.integers --stage 2 --cases 512 --seed 1182137 --sdk-coverage --timeout 1200`.
In `tests/contracts/compiler/literals.rv`, keep the distinction between
the source spelling `int` and the emitted Rust spelling `u64`.
`language.integers` observes side effects during nested casts. The six
`stdlib.math` word conversions need separate bit expectations since both
directions could share a defect. Check NaN payloads before any arithmetic.

Run `python3 tools/contracts.py stdlib.math stdlib.math_f32 --stage 2 --seed 1051537 --cases 512 --sdk-coverage --timeout 1200`
and inspect `trial_calls`. The series comparison allows one representable
step within the small input interval. Accuracy elsewhere can differ.
`stdlib.text` checks exact field widths and a
round trip through scientific notation. Lantern reuses generated pixels
across two PPM encodings. Check these with
`python3 tools/contracts.py stdlib.math stdlib.text lantern --stage 2 --cases 256`.
Use `python3 tools/contracts.py stdlib.packed stdlib.http_request stdlib.http_content --stage 2 --seed 801233 --cases 512 --sdk-coverage`.
In `packed.rv`, check both field orders at a nested record's padding
boundary and count unique emitted definitions independently of input
layouts. Compare signed and unsigned stores with `buffer.patch`.
In `http_request.rv` pass lower-case names as the transport does.
`test_download_generated_files` reuses a local listener and counts one
connection per trial. Keep each reader's expected range independent
of the bytes it returns, including malformed short and long replies.

In `test_feed_limits` measure the complete ID, type and payload with
`sse.block`. Check the exact fit and the one-byte shortage on separate
histories. Retain the full frame test for the first input of each run.
Run `python3 tools/contracts.py stdlib.event_feed --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.

Keep the full four-event fixture inside `test_sse_exact_caps` on the
first selected input so a single replay also checks the 4 MiB stream
limit. Each event has 13 bytes of framing with its empty ID line.
Vary the position of the three-byte character without changing the
total byte count.
Run `python3 tools/contracts.py stdlib.http_content stdlib.sse --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.

Run `python3 tools/contracts.py stdlib.http_content stdlib.http_tus stdlib.http_store --stage 2 --seed 1643137 --cases 256 --sdk-coverage --timeout 1800`.
In the file and store tests, create the temporary directory inside
each input and run the fixed file examples afterwards. This exercises
the blocking worker from startup within the measured phase. Opening
files first can leave `Driver.run` to scheduler timing. In
`test_store_live_race`, wait for both clients to receive 100 before
completing either request, then check the late commit and stale retry.

Run `python3 tools/contracts.py stdlib.webapp stdlib.sse stdlib.multipart stdlib.forms --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
Use `--verify-inputs --focused` to include the cases outside the review
list. In `test_multipart_browser_form` the encoder must refuse a
boundary prefix that the parser treats as payload on a longer line.
Choose a different boundary to check exact fragment recovery. Compare
the SSE identifier limit in bytes with the form input limit in Unicode
scalars. Recreate the form inside the trial so failed validation cannot
change the next draft.

Run `python3 tools/contracts.py stdlib.forms --stage 2 --cases 512 --seed 913658 --sdk-coverage`.
Run `python3 tools/contracts.py stdlib.forms stdlib.forms_design stdlib.forms_pages stdlib.forms_draft stdlib.forms_review --stage 2 --from-input 0 --cases 112 --sdk-coverage --timeout 1200`.
The first 110 inputs put each page in focus in designs of two through
eleven pages. Input 0 crosses the 256-step history and 4,096-rule limits.
Use a three-byte character plus an ASCII remainder for exact byte counts.
Keep large schema and character limits on input 0. Check both the
retained draft and the output of `forms.pairs` for disabled fields,
malformed dates and invalid controls. In `core/forms/forms.rv`, a field can
only enter the private visited set after a successful lookup. A missing
name in `forms.message` returns before the second lookup.

In `test_forms_design_invalid` measure the encoded size of a
one-byte label before filling the remainder of the 1 MiB allowance.
Include framing and the final newline. Use the first selected input
for this large fixture so a single replay exercises the same limit.
Run `python3 tools/contracts.py stdlib.forms_draft stdlib.forms_design stdlib.forms_pages stdlib.forms_review --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.

Run `python3 tools/contracts.py stdlib.forms_draft stdlib.forms_pages stdlib.forms_review --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
`test_draft_recovery` changes an untouched field on the saved form
before recovery. Compare the merged values with the original local
edits and the newer saved field. In `test_forms_relations` keep the
leading zero in the submitted minimum. The comparison is numeric but
the returned values must retain their spelling and field order.

Keep the calls to `forms.page_for` and `ui.form_view` in the generated
trials of `tests/contracts/stdlib/forms_pages.rv`. Navigation checks
the field's page against the returned step. Desktop trials shift both
the panel and pointer, including two outside hits. An indirect call
or one in setup cannot supply evidence for the named review.
Run `python3 tools/contracts.py stdlib.forms_pages --stage 2 --from-draw 0 --cases 512 --seed 1520137 --sdk-coverage`.

The `stdlib.postgres_bytes` companion in `tools/contracts.py` links
`_pg_xor` and its byte import from `core/database/postgres/postgres_auth.rv`.
The normal driver supplies two complete outputs. Check both length guards
and all 32 output positions on synthetic buffers with
`python3 tools/contracts.py stdlib.postgres_bytes --stage 2 --seed 1393137 --from-draw 0 --cases 96 --sdk-coverage`.

Run `python3 tools/contracts.py stdlib.postgres stdlib.mssql stdlib.websocket stdlib.lfs --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
`test_postgres_session` reads a complete one-row reply on multiples
of 32 before trying a truncated response. Keep the SQL Server readiness
request on the first input of any run, including a single replay. Bind
a separate listener per trial and use a private LFS checkout directory.

Run `python3 tools/contracts.py stdlib.db stdlib.db_budget stdlib.postgres stdlib.mysql stdlib.mssql --stage 2 --seed 1168137 --cases 256 --sdk-coverage --timeout 1200`.
Use `python3 tools/contracts.py stdlib.db stdlib.vault stdlib.dotenv --stage 2 --cases 128 --seed 1285137 --sdk-coverage --timeout 2400`
for [configuration tests](../docs/contract-tests.md#check-database-result-limits).
Keep the generated name lengths in bytes. The vault tests use only
the temporary root supplied by the runner and compare the stored file
before and after a rejected change. Test order can vary, so each case
uses its own subdirectory.

Run `python3 tools/contracts.py stdlib.host_counters --stage 2 --seed 1332137 --cases 384 --sdk-coverage --timeout 1200`.
In `tests/contracts/stdlib/host_counters.rv`, `test_host_partial_observations`
checks `core/system/host_counters.rv` with missing swap totals, a CPU
tick sum of exactly `MAX_INT`, one extra tick and malformed core IDs.
The first nonempty model name remains useful even without a core count.

In `test_sqlite_authorizer` give upgrade its own column. A query
allowed during schema creation may be disallowed during an upgrade.
Check the action table separately from the numeric SQLite codes so
the classifier and permission checks cannot hide one another.
Run `python3 tools/contracts.py stdlib.sqlite stdlib.url_policy --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.

Run `python3 tools/contracts.py stdlib.sqlite stdlib.pressure_scope --stage 2 --cases 768 --seed 1325137 --sdk-coverage --timeout 1200`.
Inspect **Direct source coverage** for `core/database/sqlite_policy.rv`
and `core/system/pressure_scope.rv`. In `tests/contracts/stdlib/sqlite.rv`,
the first four boundary inputs cover both access flags in every mode.
Keep the failed comma charge distinct from a failed row-size charge.
In `tests/contracts/stdlib/pressure_scope.rv`, count reads to detect
counter access before membership and a retry after a failed recheck.
Two branches remain outside the input model. Code point 12 is valid,
and retained non-root mounts have already passed the prefix test.

`stdlib.db_budget` links the shared `_db_charge` helper in
`core/database/db_client.rv` to test byte accounting with small limits.
Keep the endpoint and wire tests in the regular database cases as well.
Run `python3 tools/contracts.py stdlib.postgres stdlib.mysql stdlib.mssql stdlib.toml --cases 128 --seed 1287137 --sdk-coverage --timeout 2400`.
Stop the invalid MySQL sequence at the four-byte header and the refused
PostgreSQL login at AuthenticationOk. Additional unread bytes can produce
a reset when the client closes. Check the rejection reason on the client
and EOF on the peer so a timeout or truncated response cannot pass.
The seven-column MySQL fixture has a header and two null-bitmap bytes.
The first signed byte is at offset three. Cut PostgreSQL replies before
ReadyForQuery and compare SQL Server RPC bodies after stripping each
eight-byte header. The close tests drain the payload before checking
peer EOF and both copies of the handle.
`test_mysql_result_markers` queues replies on loopback, checks each
command and requires EOF after invalid metadata or row terminators.
Both `mysql.rs` and `postgres.rs` compile `core/database/db_text_protocol.rv`.
Use the output module to label shared public functions in `tools/contract_coverage.py`.
Retain a single source origin for line counts. Check both client certificate
paths with `python3 tools/contracts.py stdlib.https --stage 2 --sdk-coverage`
and `python3 tests/contract_runner.py`.

In `test_https_mutual`, keep the accepted client alive until the server
finishes its write half. The five reply bytes can arrive before
`net.tcp_finish` returns. Check the following EOF, join the task and
then close the client. Replay the earlier timing failure with
`python3 tools/contracts.py stdlib.https --stage 2 --replay 4294967296 --sdk-coverage --timeout 1200`.

Run `python3 tools/contracts.py stdlib.mysql stdlib.test stdlib.ready_tasks stdlib.platform --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
`test_mysql_lengths` checks both length prefix transitions on the
encoded byte count, including a three-byte character. The loopback
session uses input 0 for a successful query. In `test_fixture_names`
read a valid fixture before checking the corresponding rejected paths.
The same run checks replay queue ordering and Windows glob prefix
positions without starting a native Windows process.

For `core/database/mysql/mysql_rows.rv` run
`python3 tools/contracts.py stdlib.mysql --stage 2 --seed 1190137 --cases 512 --sdk-coverage --timeout 1200`.
The generator advances one bit at a time from bit two. Keep its cursor
independent of the decoder's offset arithmetic. The byte after each
generated cell must still decode as 237. The input trials reached all 92
lines in the decoder. Eleven error returns on guarded reads remained
unreached in this run.
`test_postgres_generated_rows` builds independent descriptions and
values and reserves input 0 for the maximum width.
Run `python3 tools/contracts.py stdlib.mssql --stage 2 --seed 1176137 --cases 256 --sdk-coverage --timeout 1200`.
Keep the TDS response builders independent of the request encoder.
The envelope budget includes packet headers. Table inputs 0 and 1 isolate
the cell and row limits. In `tests/contracts/stdlib/mssql.rv`, send
a successful request before measuring trials. Otherwise scheduling can
put the listener's `http.serve` entry on either side of the trial start.
For the failed HTTPS request in `test_mssql_request_bounds`, use a
separate loopback peer that waits for input and closes. Join the worker
and check the exact public transport error. The previous 50 ms timeout
could expire before the handshake started. Compare `trial_hits` across
stages with `--seed 1376137 --cases 64`.

Run `python3 tools/contracts.py stdlib.wire stdlib.sensor_trace stdlib.pressure_scope --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
Use `--verify-suites stdlib.wire stdlib.sensor_trace` for the public
calls. The private pressure helpers have no public review rows.
Include them in `--verify-stage-calls --focused` to check the 16-path
and 4,096-line limits across stages. In `test_adc_chunks`, the first
two timer values always straddle the 16-bit wrap and the period gives
the expected elapsed time independently of the decoder.

Run `python3 tools/contracts.py stdlib.wire --stage 2 --cases 512 --seed 1345137 --sdk-coverage --timeout 1200`.
In `tests/contracts/stdlib/wire.rv`, `test_wire_discard_boundaries`
checks `core/wire/wire.rv` while discarding an oversized packet. A full
decoder still has pending bytes. One extra byte discards them, and the
next delimiter counts the oversized packet. Keep the original decoder
to check that a later read leaves this checkpoint unchanged.

Run `python3 tests/library/http_server.py build/rustv0 build/rustv1 build/rustv2`
after `make compiler build/rustv2`. The fixture limits server workers to
256 KiB and posts a form back to its own listener. The `stdlib.task` and
`stdlib.http_fetch` contracts cover nested waits and pooled reads across
16 KiB boundaries. Native tests in `tests/programs/runtime/tasks/task_jobs.rv`
and `stdlib/modules/http/http_client.rv` bound pending future sizes.
The `http_connection.rv` tests check the decoder handoff size and resume
a cancelled read in the middle of a chunk header. Run
`python3 tests/stages/http_client.py` for a loopback request with
six nested pairs of `task.timeout` and `task.run_until` on a 256 KiB
worker. Debug stack usage varies by host and compiler version.

Run `python3 tools/contracts.py stdlib.http_listener stdlib.http --stage 2 --cases 256 --seed 834150`.
Use `tests/contracts/stdlib/http_listener.rv` to drive the buffered decoder
with split headers, loopback names and wrong ports. Check the exact page
limit by length in the RustV policy. Use `tests/library/local_http.py` for actual
socket and SDK package behavior.

Run `python3 tools/contracts.py stdlib.http stdlib.http_cursor stdlib.http_request stdlib.http_serve --stage 2 --cases 128 --seed 948181 --sdk-coverage --timeout 1200`.
Keep listener and client construction inside `test_http_bounded_serving`
so the generated trials exercise `core/http/http_serve.rv` and
`core/http/http_request.rv`. Check the byte limit and one extra byte.
Use a zero response budget for both error statuses so even one byte
of handler diagnostics would fail the test.
The direct companions vary chunk sizes and prior progress, then
check error propagation through reap, accept, join and drain.
Run `python3 tools/contracts.py stdlib.http_cursor stdlib.http_serve --stage 2 --seed 948181 --cases 512 --sdk-coverage`.
Keep the close steps and invalid address cases inside trials so
the collector attributes both to the generated inputs.

Run `python3 tools/contracts.py stdlib.http --stage 0 --cases 256 --seed 897482 --sdk-coverage --timeout 1200`.
In `test_http_form_limits` keep the transport budget one byte larger
than the form budget. For replay 2 send just the declared length and
headers. The server can close before a large write finishes. In
`test_http_unfinished_requests` check the rejection count as well as
HTTP 408 for idle sockets and 400 after a partial write and EOF.

Run `python3 tools/contracts.py stdlib.http stdlib.http_fetch --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`
on each stage. In `tests/contracts/stdlib/http.rv` start the shared
server inside the first callback of `trial_group`. Make the initial
GET through `http_ready` before issuing the generated request. This
keeps the worker's startup in the measured phase even on a single
replay. Drain cancelled jobs with
`task.try_gather` before switching phases or ending a case. Check
stream limits before starting the timed worker in
`test_stream_bound_and_deadlines`. In `test_stream_history_fanout`
wait for the first reader to reach the barrier before publishing.
Release it only after the second reader has consumed the new window.

Run `python3 tools/contracts.py stdlib.http_fetch --stage 2 --cases 256 --seed 468654`
after changes to `core/http/http_client.rv`. Use one loopback listener for
the generated trials. Keep retry delays at zero on the error path and
check the exact byte count after a redirect. The invalid UTF-8 fixture
uses separate failures on either side of a NUL. The redirect test counts
down in the query so the terminal response is independent of listener
state. Replay `0` at both hop limits and one hop beyond each. Keep
`http.query` and `http.header_values` inside the generated round trip.
A fixed example of both calls left two entries without trial hits.
`test_fetch_connection_reuse` accepts one connection for two replies.
Use empty, multibyte and multiple-block first bodies. In `fetch_head`, bound each
read by the remaining space and handle `some(b"")` as EOF. An incomplete
header otherwise leaves the test peer reading forever. Replay 0, 1 and 2
in `test_fetch_header_budget` for early EOF, 8,192 bytes and the first
byte over. In `test_http_service_routing`, compare the reply on the wire
with the ordered methods from `dispatch`. Run both suites with
`python3 tools/contracts.py stdlib.http_fetch stdlib.http_service --stage 2 --cases 256 --seed 1643137`.
The raw peer in `fetch_peer` checks each GET target and request field.
Only the final attempt carries `X-Final`. For an excess byte, send a
valid response on the next connection so an accidental retry succeeds
and fails the assertion. Check the peer task result, including the two
connections in the query test. Exercise retry interval conversion on
the status, connection and body paths with the first overflowing second.
Run `python3 tools/contracts.py stdlib.http_fetch --stage 2 --from-input 0 --cases 256`
to exercise all opaque octets and each malformed field shape.

Run `python3 tools/contracts.py stdlib.http stdlib.http_stream --stage 2 --seed 414151 --cases 128`
to check streaming uploads. In `test_generated_upload_sinks`, drain each
response before collecting the worker summary. Reuse the listener and
create new callback state for every trial. Check a prefix when the sink
rejects a write because the transport can split it anywhere. Compare
the complete body for a successful write followed by a failed finish.
`test_incoming_chunk_limits` checks fragment offsets, trailers, the
continue signal and the exact size limit directly on the decoder.

For resumable uploads, run `python3 tools/contracts.py stdlib.http_tus stdlib.http_store stdlib.http --stage 2 --cases 256`.
Cover two sinks admitted at one offset, a declaration without new bytes,
short parts, multipart ranges and a refusal before 100 Continue. In
`test_store_live_race` hold two chunked requests open after both clients
see 100 Continue. A disconnected writer must leave no committed length.
For a live restart use [Waypoint and Carry](../docs/web-forms.md#resume-with-waypoint-and-carry).
Keep the receipt and compare the final download with the source.
Run `python3 tools/contracts.py stdlib.http_tus stdlib.http_store stdlib.http --stage 2 --seed 740091 --cases 64 --sdk-coverage --timeout 1200`.
`test_tus_counter_limits` checks decimal offsets without allocating large
bodies. `test_store_resumed_ranges` always commits two nonempty parts so
the range includes the final byte of one part and the first of the next.
The disk test checks a new HEAD receipt after each refusal.
`test_generated_upload_sinks` alternates default and custom rejections in
groups of eight inputs. Check status, body and callback counts independently.
Input 11 is a declared length rejection before the upload handler.

The HTTP server routes in `tests/contracts/stdlib/http.rv` run in the
listener task while `test_http_generated_boundaries` varies client requests.
Form lengths apply to decoded scalars. Multipart limits count wire and
payload bytes separately. SSE charges inherited IDs on every delivery.
Keep the large line, event and byte limits in fixed cases so generated
trials can vary fragment offsets without allocating megabytes per input.
Run `python3 tools/contracts.py stdlib.http_stream --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
In `test_rx_lengths_and_eof` use identical decimal spellings for the
accepted pair. A single leading zero on just one length must fail.
In `test_incoming_splits` compare the same request on the buffered
decoder and the streaming path. Only the latter supports 100 Continue.

In `test_stream_generated_exchange`, reuse the listener across trials,
wait for the worker summary and check whether the client saw a final
chunk. Compare `http_stream.start` with independent wire bytes including
HEAD and the last supported GMT second. The 32 KiB response header
allowance reserves 256 bytes plus the media type. Test HTML fragments
against escaped values and the assembled page.
For typed JSON the echo handler must return the original bytes. A single
client slot exercises release on a size error before the next request.
Read only the binary prefix before calling `http.read_json` and check the
field path on a type mismatch.
In `test_html_upload_and_chart_caps`, check both SVG point lists.
The polygon closes along the baseline and the polyline contains
only sample coordinates. The two-element input exercises both
endpoints at the minimum height. In `test_html_waveform`, use
opposite over-range values for each stereo frame and check the
entire path. Run `python3 tools/contracts.py stdlib.html --stage 2 --cases 256 --seed 1643137 --sdk-coverage`.
`test_html_numeric_controls` checks the transition from a maximum of
2^53 − 1 to 2^53 in `core/html/html.rv`. Preserve the original decimal bytes
and the escaped invalid draft. Replays 1 and 2 check the two sides.
Run `python3 tools/contracts.py stdlib.html --stage 2 --cases 512 --seed 1051537 --sdk-coverage`.
Run `python3 tools/contracts.py stdlib.http stdlib.http_stream stdlib.http_content stdlib.html stdlib.multipart stdlib.sse --cases 256`.
Run `python3 tools/contracts.py stdlib.multipart --cases 256 --seed 1013511`.
In `tests/contracts/stdlib/multipart.rv`, keep the 64 MiB allocation
on replay zero. Compute the available field length from an independent
UTF-8 prefix and suffix. Check split and whole headers against the same
diagnostic. Check the form after decoding a field with a bad charset.

The content suite uses a virtual reader for offsets above 4 GiB, changes
a stamped file between two reads and checks ten real loopback requests.
For an independent transfer, run
`build/rustv1 run examples/web/download.rv -- build/rustv-sdk.tar.gz`.
Set `URL` to the printed address. Fetch a prefix with
`curl -fsS -r 0-4095 "$URL" -o build/part`, then resume with
`curl -fsS -C - "$URL" -o build/part` and run
`cmp build/part build/rustv-sdk.tar.gz`. Restart the example if you
replace the archive.

Run `python3 tools/contracts.py stdlib.csv stdlib.document --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
In `test_csv_file_reader`, reopen the file for each mode. The short
final record isolates row width from errors in the separate UTF-8
fixture. In `test_document_scan_boundaries`, place the last byte of
each marker on both sides of the search limit. Count bytes even for
the two UTF-16 forms of the FictionBook tag.

Run `python3 tools/contracts.py stdlib.document --stage 2 --cases 128 --seed 934100 --sdk-coverage`
to check `core/document/document.rv`. Restrict the large buffers to
the first four edge cases. Reject excess input before calling the
converter and count the output bytes after conversion. Verify the
four public calls against a missing converter pack. In
`test_document_installation`, record each isolation tool lookup and
count inventory reads. Compare digests of lengths zero through eleven,
exactly twelve and longer. The input trials cover all 79 lines and 65
outcomes in the 14 directly compiled functions of `document.rv` with
`--cases 256 --seed 1643137 --sdk-coverage`.
The `test_document_archive_routes` callback counts converter starts. Check
ZIP signatures at offset zero, a 120,000 ms timeout ceiling and the
separate length check for MOBI and AZW.

Run `python3 tests/stages/engine_calls.py` on Linux after building all
three stages. `tools/contract_engines.py` creates `engines/usr/bin`
with a display stub. Reuse that directory when adding converter stubs so
the initial probe can still check the missing document tools.

Run `python3 tools/contracts.py stdlib.audio stdlib.desktop stdlib.desktop_input stdlib.identity --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
`test_audio_empty_playback` uses an empty PCM payload for every valid
file so a successful decode cannot send audio to a device. The
clipboard helpers in `tests/contracts/stdlib/desktop_input.rv` are
in-memory stand-ins. In `test_identity_publication_failures`, keep
`replacement` as the filename. `tests/contracts/identity_host.rv`
uses that marker to return a different identity on the second check.

Run `python3 tools/contracts.py stdlib.desktop --stage 2 --cases 128 --seed 934100 --sdk-coverage`
for the six public display calls. On Linux `tools/contract_engines.py`
installs a private loader for the runner. Keep the device paths as
arguments to that loader. Assert the final event, EOF, the previous
capture after a failed signature check and the new bytes on success.

Run `python3 tools/contracts.py stdlib.desktop --stage 2 --from-input 0 --cases 272 --sdk-coverage --timeout 1200`.
The direct tests in `tests/contracts/stdlib/desktop.rv` exercise fresh,
resumed and offscreen modes in trials. Check the full argument vector
when either device is absent. In `test_desktop_protocol`, keep the
one-MiB event budget independent of the helper under test and count
the calls to the reason and save callbacks separately.

Keep `stdlib.system` desktop requests on the rejected side of validation. The runner clears both Linux display variables before the no-session clipboard test. The test checks them again when run independently.
`stdlib.desktop_input` links the checks from `core/system/system.rv` directly to
in-memory stand-ins through `COMPANIONS` and `FRAGMENTS` in
`tools/contracts.py`. This checks valid forwarding and host errors without
starting a clipboard or notification helper. Keep the 1 MiB read and
write checks in input 0. A missing executable permits fallback but a
helper that reports a failure ends the operation.

`stdlib.test_schedule` links `core/test/test_schedule.rv`. Reject invalid
events before invoking a callback. The elapsed timestamp can be longer
than a machine word. Parse only the suffix after the matching prefix,
and call the scheduler once with the recorded step after a successful read.
Check the direct sources and the public wrappers together with
`python3 tools/contracts.py stdlib.system stdlib.desktop_input stdlib.test_schedule stdlib.test --stage 2 --seed 1180137 --cases 256 --sdk-coverage --timeout 1200`.

For callback input projections the final type slot holds the output.
Check the arity before subtracting one. Incrementing an unchecked index
overflowed on the largest integer, unlike the seed's checked slice access.
Reproduce with `python3 tools/contracts.py compiler.inference --replay 18446744073709551615`.

`bootstrap/parser.rs`, `bootstrap/patterns.rs` and `bootstrap/cleanup.rs` allocate distinct arm probes for conditional blocks, selected match bodies and both propagation exits. The hit array in `bootstrap/test_hits.rs` counts each path at most once per case. `bootstrap/test_coverage.rs` groups decisions by source token, so multiple decisions on one line retain separate LCOV block numbers. Merge only resolved counters across workspace members. Preserve earlier reports if collection is incomplete. Run `python3 tests/stages/test_coverage.py` and `python3 tests/compiler/workspaces.py` for exact fractions, missed branches, line counts, package filters and output protection.


### Native application bundles

Run `python3 tests/stages/application_images.py` and
`python3 tests/stages/application_bundle.py` after `make build/rustv2`. The
second check moves a folder and an extracted ZIP, removes build inputs
and runs a program with an external asset and a real shared library
on an empty PATH. The installer suite passes an installed driver as an
argument. On x86-64 Linux also run `make sdk-linux`, unpack the archive
in a fresh directory and pass its `rustv1` to the same test. This checks
the bundled loader separately and rejects absolute SDK search paths in
a prebuilt executable.
