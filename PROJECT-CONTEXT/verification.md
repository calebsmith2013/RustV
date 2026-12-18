# Build and verification

Run commands from the repository root. See [toolchain prerequisites](../docs/toolchain.md) and the [Makefile](../Makefile). The current native SDK workflow uses the pinned nightly toolchain in [portable-sdk.yml](../.github/workflows/portable-sdk.yml).

| Area | Start with |
| --- | --- |
| Compiler and SDK | `make compiler`, then `build/rustv1 --version` |
| Edit latency | `python3 tools/bench_edits.py --rounds 12 old/build/rustv1 build/rustv1` sends edits over stdio and validates the returned diagnostic version and error. Use the same optimization level for both binaries. Add `--definitions` to edit a constant and an array alias. Repeat with `--frontend` on a current build to exclude editor indexing and delay, and check how many functions were reused. For instruction or heap measurements, [replay identical input](../docs/toolchain.md#replay-editor-changes) with `--emit-stream`. |
| Translation benchmarks | `make bench-frontend` checks equal output across all stages and saves `build/bench-frontend.json`. The medians include process startup and warm output-file checks. Compare on the same host and build profile. Clone and pin counts describe the generated source. For a prior release use `python3 tools/bench_frontend.py --reference previous/build/rustv1 --compiler-sources previous/compiler --repetitions 15 build/rustv1`. Compare the recorded input hashes before comparing runs. |
| Compiler startup | `python3 tools/bench_frontend.py --startup --repetitions 50 --reference previous/build/rustv1 build/rustv1` rotates short checks in new processes. Both compilers need `check --fast`. |
| Randomized frontend checks | `python3 tests/compiler_fuzz.py --native --seed 0 --cases 5500` checks acceptance, messages and UTF-8 spans on all three stages. Repeat with `--declarations` for headers. The optional native check sends each distinct accepted program to the last driver's `check --lib` without executing it. This catches mistakes shared by every frontend, such as calling a trait method on a boolean at declaration seed 3451. Replay a failure with the same flags, its `--seed` and `--cases 1`. Add minimal regressions to focused tests. |
| Compiler heap and instruction counts | [Profile translation](../docs/toolchain.md#profile-translation) with `tools/profile_frontend.py`. Keep the four input hashes and optimization levels identical. Use the total number of DHAT blocks across all four workloads for the allocation goal and median instructions on generic headers for the generic goal. [Compare repeated runs](development.md#reproduce-the-measurements) with `tools/compare_frontend.py`. Run `python3 tests/frontend_profile.py` and `python3 tests/frontend_benchmark.py` for peak accounting, hash mismatches and editor distributions. |
| Seed and regenerated compiler | `make check-bootstrap` and `make check-language` |
| Function values | `python3 tests/library_functions.py` checks native programs, synchronous hosts, explicit callbacks in `no_std` exports and diagnostics. `tests/language_programs.py --web` includes the same program. |
| Library signatures | `python3 tests/library_catalog.py` checks function values across native modules and translates the synchronous engine references. `tests/catalog_types.py` supplies concrete lengths and stream implementations for generated examples. Run `tests/standard_labels.py`, `tests/standard_records.py` and `tests/library_types.py` with Python to exercise reordered calls, fields and type parameters. Add `--engine build/lantern-local/lantern-engine` to compile the engine checks with the pinned library. |
| Library and interop | `make check-standard` and `make check-interop` |
| CLI and Lantern starters | `python3 tests/launch.py build` |
| SDK diagnostics | `python3 tests/sdk_commands.py build/rustv1` |
| Offline Linux kit | `make sdk-linux-playground` runs the staged Sky Parade tests and exports the game with an empty PATH. |
| API guides from source | After `make compiler` and installing the Python documentation dependencies, run `python3 tests/docs_api.py --from-source --check`. This reads the working tree even with a missing or older `build/site`. Add `-j 1` to run one compiler at a time. |
| Manual and browser | `make docs-toolchain` for setup, then `make docs`, `make check-docs` and `make check-docs-api` |
| Native engine and compiled web | `make check-lantern` and `make check-lantern-web` with the engine prerequisites |
| Optional native and web component | After building the single-host release kit with `--release-packages --data-libs --embed-tools --embed-cargo`, run `python3 tools/build_lantern_component.py build/kit HOST --engine ENGINE_CHECKOUT` before packaging the kit. Run `python3 tests/lantern_component.py build/kit build/dist` on a disposable copy. The six-host workflow also tests it after installation. |
| Full Linux acceptance | `make check-sdk-linux-full` |

To compare [API examples](../docs/README.md#maintain-the-guides) across the three stages, build `make compiler build/rustv2` and run `python3 tests/docs_api.py --from-source --stages`. With the `0cef5dd` compiler, 562 programs, 21 host callbacks and 16 sets of C headers and slice bindings matched byte for byte. Standalone emission excludes SDK and Cargo imports, so all three stages ran full type checks on the other 17 programs.

To verify linking too, build `make compiler-lantern` with a matching engine checkout, then run `python3 tests/docs_api.py --from-source -j 2`. The same 616 examples yielded 579 compiled programs, 16 native libraries with slice bindings and 21 type-checked host callbacks. The checks leave programs unexecuted because examples can modify files.

Linux archives ship package sources with their unit tests. Keep the package file patterns in `tools/package_backend.py` and `LINUX_SDK_INPUTS` aligned when adding modules. `tools/check_staged_sdk.py` checks the extracted archive for nested metrics tests.

Run `python3 tools/check_staged_sdk.py build/rustv-linux-lantern-web-sdk.tar.gz --all-lessons` to exercise every bundled program. The checker copies the assets declared in `docs/tutorials/lessons.json` into an isolated working directory per program. The native `test.fixture` reads relative to that directory. Keep `test-a-sign` in the default smoke test and run `python3 tests/sdk_package_list.py` for file isolation and path checks.

Run `make compiler-lantern-web docs` before `python3 tests/web_target.py build/lantern-local --browser --compare-playground` to check exports, native preview frames, audio samples and offline players. The local SDK links `site` to `../site` so the browser export uses the checkout manual even when it was built later. `tests/lantern_build.py` checks the link. Distributable SDKs package the actual files. A new visual project has both `main.rv` and `RustV.toml`. Compare their bytes before and after export. During replay the compiled player sets an exit status only on its last frame. Check `game.number` on earlier frames.

For a long manual comparison during SDK development, set `RUSTV_DOCS_SDK` to a complete, matched native SDK directory and `RUSTV_LANTERN_SDK` to its engine-enabled counterpart. `python3 tests/docs.py` uses those drivers while comparing each example. Replacing libraries in the active build directory during a comparison can mix versions.

Use `rustv` for RustV code fences and `rust` for host code. Only RustV snippets get links to lessons and API entries. The [ordered map example](../docs/embedded.md#share-an-ordered-map-with-rust) contains both languages. After `make docs`, run `python3 tests/docs_read.py` and, with Playwright installed, `node tests/docs_read_browser.cjs` to check the interactive and script-free editions in Chromium and Firefox.

When checking search in `tests/docs_read_browser.cjs`, match a module prefix against the result title. A type description can omit the symbol. Check the destinations for both `seq.Partition` and `seq.partition` to catch a type and a function swapping links.

Run `node tests/web_console.cjs build/lantern-local/rustv1 --compiled --browser` to compare native, playground and compiled web output. The web console counts empty arguments toward its 256-argument limit. Its 32 KiB budget includes UTF-8 argument bytes, separators between arguments and standard input. Test the exact limit and the first rejected byte. Keep CRLF, a final lone carriage return and embedded NUL coverage in standard input.

Run `python3 tests/language_guide.py` for [language guide](../docs/language.md) programs with a `main` function. The test checks the source and compares translations on every stage. A `text` block immediately after the source also checks the native output on the last stage. Keep the argument list, any required assets and the two-file module example in the test inputs. This check is part of `make check-language`.

When adding a [runnable example to a chapter](../docs/README.md#maintain-the-guides), include its `guide-` ID and exact output in `guide_outputs` in `tests/docs.py`. A successful site build and link check alone leave this comparison untested.

In `tests/docs_api.py`, select the SDK from the example's resolved `uses`. The `calls` list only identifies the entries the topic documents. The `lantern.shade` example exercises this distinction by rendering its result with `lantern.frame`. Without a Lantern SDK, the core driver can still type-check the program.

`make check` covers bootstrap, language, standard library, examples, ports and interop. Some full Linux integration tests need the packaged engines. Set `RUSTV_SDK` to an extracted full SDK or provide the Docker build prerequisites described in the README.

For portable releases, build the manual once after changing `VERSION`. Use that archive for Pages and the kits tested on all six native runners. Keep source paths sorted in `tools/docs_api.py` so filesystem order cannot change the record index in `compiled/manual.js`. When comparing independent builds, different zlib versions can produce different PNG bytes for identical pixels. Compare decoded RGBA with `tests/lantern_pixels.py`.

The interpreter implements 14 `option` and 15 `result` calls in `playground/standard.js`. The native and synchronous libraries also include operations from `core/option.rv` and `core/result.rv`. Keep the interpreter lists in `tests/docs.py` aligned with the runtime. Run `node tests/docs_api.cjs` to check the complete operation set against runnable guide examples and `python3 tests/validation.py` for the extended operations.

The packager checks `compiled/playground.json` against the kit so a stale development manual cannot break offline exports. Run `python3 tests/sdk_package_list.py` for the packaging checks. `tests/installers.py` exercises the scripts against a local distribution. Test installed commands from a fresh directory and include paths containing spaces. Check live download links separately after publication.

Windows can report execute bits for `.exe` files even though `chmod` only
controls the read-only attribute. In `tests/release_archives.py` compare
the SDK tar mode to the source mode on Windows. ZIP execute bits depend
on the name and the Lantern archive always uses regular data files.

## 0.0.7 development checks

On 2026-12-16 the three stages built from [`0cef5dd`](https://github.com/ktheindifferent/RustV/commit/0cef5dd) agreed on acceptance, diagnostics and UTF-8 locations for 200,000 generated cases. Of those, 21,391 passed the frontend and 178,609 were rejected. After removing duplicate accepted inputs, the native checker verified 107 declarations and 319 programs without executing them.

```sh
python3 tests/compiler_fuzz.py --native --seed 0 --cases 100000 --jobs 2 --declarations
python3 tests/compiler_fuzz.py --native --seed 0 --cases 100000 --jobs 2
python3 tests/edit_sessions.py --seed 0 --cases 1600 --mutations 5000
python3 tests/edit_sessions.py --seed 4000 --cases 48 --mutations 5000
```

Across these two editor runs each stage matched fresh text and JSON diagnostics on 1,648 three-file project edits and 10,000 generated edits. The editor kept its state through failures and repairs. See [incremental checks](architecture.md#incremental-source-checks) for the invalidation rules and [measurements](development.md#measurements-against-006) for diagnostic latency.

All three stages agreed on 51 complete language guide programs. All 39 documented outputs matched. The local manual passed checks for 375 HTML pages and 26,507 links, plus offline reading, print and keyboard navigation in Chromium and Firefox. The [hosted SDK checks](#language-and-offline-upgrade-checks) ran separately.

All nine Linux targets in `make check` passed in groups at [`2fa9d8b`](https://github.com/ktheindifferent/RustV/commit/2fa9d8b). The 191 Python test invocations matched the list from `make -n check`. All three compiler checksums stayed unchanged. For the Gitbox tests, `make -o build/rustv-linux-full-sdk.tar.gz check-gitbox check-gitbox-mcp` reused only the document engines from an existing Linux archive.

Keep `tests/type_arguments.rv` usable by `node tests/type_arguments.cjs`. The interpreter supports explicit generic calls such as `combine::<int, int>(4, 6)`. Storing `combine::<int, int>` in a local requires the compiled targets. Exercise that case in `tests/function_values.rv` with `python3 tests/function_values.py` and `python3 tests/language_programs.py --web build/lantern-local/rustv1`.

## Check changes against a tagged release

Run `make build/rustv2` and `python3 tools/check_compatibility.py --reference /path/to/0.0.4/rustv1 --lint` from a checkout with the `v0.0.4` tag. Use `--revision` to compare a different local revision with its matching compiler. The [source comparison](../docs/toolchain.md#check-source-compatibility) records the resolved commit, accepted inputs, skips, lint rejections and differences in `build/source-compatibility.json`. `python3 tests/source_compatibility.py` checks that mismatched versions, emission failures, changed output and changed diagnostics are caught. A change in reference acceptance counts warrants investigation.

Against `v0.0.4`, all stages at `edb1c6f` emitted the 413 standalone modules accepted by the reference. They agreed on code and diagnostics. The reference rejected 99 other files. A separate standalone lint pass needs complete declarations. Of 59 lint rejections, 57 passed with their siblings.

- Recheck `core/lantern*.rv`, `native/lantern/*.rv` and `examples/modules/*.rv` as three groups using `rustv lint --json`. Use the reference Makefile's CLI and GUI source lists under `ports/` for the other two groups.
- The two remaining modules use `Checkout` and `SharedText` supplied by the Rust host. Compare all stages' output with `build/gitbox_checkouts.rs` and `build/gitbox_research.rs`. Exercise the host with `python3 tests/gitbox_prune.py build/gitbox` and `python3 tests/gitbox_export_api.py build/gitbox-research-export` after building both applications.

## Language and offline upgrade checks

Run the `Verify native RustV SDKs` workflow on `main` with `targets=all`
and `language_only=true` for development. This skips the shared manual,
the interpreted player and artifact uploads. The default release path
still requires the complete version-matched manual. Both paths use
the same native kit builder, archive writer, checksum handling and
installed compiler checks. `tests/installers.py` runs source diagnostics,
inference, transfers, indexed reads, stream traits, parallel iterators, integer math, library functions,
supertraits, runtime selection, storage, desktop and scene tests from a temporary
working directory with the installed command. Keep those checks
usable with a single compiler argument on Windows, Linux and macOS.

If a hosted Apple Silicon job ends before obtaining a runner, check the job annotations. For a separate development run on macOS 26, use `targets=aarch64-apple-darwin`, `language_only=true` and `macos_26=true`. The default and release runs keep macOS 15. Check the selected target's installation and test output because jobs for unselected targets skip their build steps.

The 0.0.8 release suite includes 72 native and compiled WebAssembly programs in `tests/language_programs.py`. The [sensor program](../examples/sensor_peaks.rv) also runs as a synchronous module in `python3 tests/arrays.py`, which checks the guide output and the diagnostic for a short batch. `make check-examples` and `make check-standard` cover the README samples and byte viewer boundaries.

For the [server example](../examples/server.rv), use `python3 tests/local_http.py build/rustv0 build/rustv1 build/rustv2` and repeat with the installed portable driver. `tests/portable_release.py` checks GET, HEAD, a missing route and shutdown on both drivers in every kit. It also links every top-level `examples/*.rv` with `--sdk-only`. The fast checker knows signatures for `std http` even in a portable kit without that module. `tests/http_server.py` covers the separate full SDK API.

The [six-host run at `0cef5dd`](https://github.com/ktheindifferent/RustV/actions/runs/49796226891) passed on 2026-12-16 on x86-64 and ARM64 Linux, Windows and macOS. It used `targets=all`, `language_only=true` and `macos_26=true` for [Apple Silicon](https://github.com/ktheindifferent/RustV/actions/runs/49796226891/job/153416291322). Each installed SDK passed the offline upgrade from 0.0.4, checksum rejection, reinstall and editor checks. All 71 language and library fixtures matched their expected output on both native and compiled WebAssembly targets. Each host also passed the [Lantern component](../tests/lantern_component.py) replay and 2,048-pixel comparison.

On Windows, `tests/installers.py` clears the inherited `PSModulePath`
for the 0.0.4 update process. Its embedded script needs the Windows
PowerShell `Get-FileHash` cmdlet. The current updater clears the variable
for its own child and the installer streams the ZIP through .NET SHA-256.
Test a corrupt archive with an unusable module path and a fresh prefix.

For one host, build a fresh native kit with `--embed-tools --embed-cargo
--release-packages --data-libs`. After building its optional Lantern
component, run the following command with the appropriate target.

```sh
python3 tests/language_sdk.py build/kit x86_64-unknown-linux-gnu \
  --components build/dist --from-stable /path/to/0.0.4
```

Use `--fetch-stable` to fetch just that host's 0.0.4 archive or omit
`--components` for a core kit. `tests/portable-0.0.4.sha256` pins the
six published SDK digests. Each run generates a disposable project
reference with `rustv doc`, installs the pinned SDK in a temporary prefix,
uses its updater with `--from`, and compares the existing inventory
program before and after. Keep the version and all six digests together
when moving the baseline. Leave the public installer pins on stable.

`tests/language_programs.py DRIVER` exercises the native fixtures.
Use `--web DRIVER` with an installed Lantern component to compare the
same exact outputs using the compiled WebAssembly target. Run
`python3 tests/target_parity.py` with all three drivers to include synchronous
hosts. [The streaming fixture](../tests/target_pipeline.rv) uses an associated
type as a hash key and checks inferred closures, array lengths, ordered
iteration and deferred snapshots across both success and failure.
Pass a single driver to check a native installation without external
Rust tools. `tests/installers.py` does this during the offline upgrade check.
The Python model covers 384 combined integer, collection and binary
transitions. A separate failing program checks nested cleanup and the
returned error. Native and WebAssembly runs also check stderr and exit
status. Keep the oracle independent of generated output. The component
test also compares 2,048 pixels and checks an existing recording.

## Bootstrap freshness

`compile_staged` in `Makefile` writes executables and generated compiler stages to unique staging directories and stamps them with the time the build started. This lets a later `make` see inputs changed while a job was running. Run `python3 tests/staged_build.py` to simulate a late edit, an unchanged repeat and a failed link. Run `make bootstrap-report` after changing compiler inputs.

`emit_source` stages generated library files and skips replacement when their bytes match. A `.checked` file records the last successful comparison, so an unchanged compiler output can retain its older timestamp. The grouped SDK rule dates all installed artifacts from the start of the successful build because Cargo can supply an earlier timestamp for a cached library. Keep `RUNTIME_SOURCES` in sync with the files included from `stdlib/lib.rs`. Run `python3 tests/generated_sources.py` to compare the include list, force a failure and check the next build after a concurrent edit. For a full check, rebuild after a frontend-only change and compare modification times of `build/vendor.toml`, `build/sdk-deps.list` and the SDK libraries.

## Repeated optimized builds

The generated Lantern check library uses a temporary directory so parallel or failed builds cannot replace the published interface prematurely. The Make rule remaps that source path before invoking Rust's code generator. Without remapping, two builds of identical inputs differed in `librustv_visual_check.rmeta`, `librustv_visual_check.rlib` and their entries in `sdk.version`. Run `python3 tests/generated_sources.py` to rebuild the pair with a fresh directory and compare both outputs byte for byte.

`python3 tests/reproducible.py build/rustv1` compares optimized SDK applications from independent source roots using the same compiler and libraries. The fixture includes a local dependency and a text asset. `bootstrap/compiler.rs` retains function names and requests a reproducible timestamp on MSVC. Compare binaries within the same target and SDK installation. A packaged Linux SDK can have installation-specific loader paths.

At `edb1c6f` on x86-64 Linux both the source build and the bundled Linux SDK reproduced the fixture byte for byte across directories. The optimized application built from the checkout measured 1,051,432 bytes, compared with 5,175,528 bytes in development mode. Run `python3 tests/incremental.py` for the separate edit test. Each compiler stage and the bundled driver reused 71, 70 and 53 object files after an asset change, a function edit and an addition to the source list, respectively.

For the standalone Linux SDK, run `make sdk-linux` and unpack `build/rustv-linux-sdk.tar.gz` into an empty directory. Pass that directory to `python3 tests/build_reuse.py` and `python3 tests/linux_sdk.py`. These checks use Bubblewrap to verify concurrent builds and separate build and runtime locations with an empty PATH.

The Linux packager verifies the expanded archive beside the output by
default. Set `TMPDIR` to a writable directory on an executable filesystem
for a separate test volume. Run `python3 tests/sdk_package_list.py` to
check the default and override, including cleanup of the test copy.

## Comparing the 0.0.5 frontend

Use `v0.0.4`'s `compiler/` as the shared input for the benchmark above. `tools/bench_frontend.py` waits for process exit on a worker with a two-minute deadline. Python's timed process wait added a polling delay to short Unix runs. Compare both drivers with the current harness. `python3 tests/frontend_benchmark.py` verifies exit status, timeout and recovery.

At `edb1c6f`, four x86-64 Linux comparisons used optimized stage-one drivers (`-Copt-level=2`). Each comparison pinned both drivers to the same logical CPU and alternated them for 101 samples per workload. The three inputs had 43,611, 41,204 and 51,280 bytes with identical hashes across runs. Sum each driver's three median times before comparing it with the baseline.

| Reduction from v0.0.4 | Run 1 | Run 2 | Run 3 | Run 4 | Median |
| --- | ---: | ---: | ---: | ---: | ---: |
| Elapsed | 35.89% | 41.23% | 22.34% | 28.72% | 32.3% |
| CPU | 23.10% | 41.08% | 25.56% | 38.75% | 32.2% |

The elapsed median exceeded the 25% goal. One run fell below it. Machine load affected timings. On the same inputs, summing `perf stat -e instructions:u,cycles:u -r 5` counts gave 148.2 million user instructions, down from 250.4 million. The compiler workload emitted 347 explicit clones and 144 pins, down from 840 and 171. These figures cover translation. Measure full native builds, including the backend and linker, separately.

## Native runtime measurements

Run `python3 tests/runtime_selection.py` after changing the native entry point. Source-built POSIX drivers expose the selected prelude to a temporary backend. Real programs verify timers, file writes, console streams, exit status and child joins on each stage. `make bench-startup` times fresh processes with fixed inputs. Use `python3 tools/bench_native.py --startup --reference previous/build/rustv1` for paired measurements, including the exact output of each process.

Use `python3 tools/bench_native.py --updates --reference PREVIOUS --rounds 12 --count 16000 --seed 314159` to measure queue insertion alongside list and text updates. PREVIOUS needs its original adjacent libraries. The priority case cycles through 31 keys. Both new cases read every resulting item into a sum. The clone counter in `tests/queue_storage.rs` uses a uniquely owned synchronous input and checks item copies separately from timing.

[Program heap measurements](../docs/toolchain.md#measure-heap-use-in-native-programs) share the DHAT v2 reader and Linux `perf` counter in `tools/profile_counters.py` with compiler profiling. A counted process needs one unscaled user instruction count with full coverage. `tools/bench_frontend.py` and `tools/profile_frontend.py` remove any previous output before each translation. For comparable results, use the same harness for both revisions. Run `python3 tools/bench_native.py --heap --updates --rounds 2 --count 1024 --seed 73 --keep build/updates-heap` to check compiler output against an unprofiled warmup. Also try `--heap --startup` and `--heap --count 1000` for short commands and the RustV, Rust and C kernels. The global peak sums live bytes at the same instant across all sites. `python3 tests/frontend_profile.py` and `python3 tests/native_measurements.py` exercise malformed profiles, zero counts and program output without Valgrind.

Run `make bench-native` for the [native kernels](../docs/toolchain.md#native-execution-speed). The `records` case uses a local binding and the `fields` case uses two direct accesses. Keep `tools/kernels/native.rv`, `.rs` and `.c` aligned with the Python oracle in `tools/bench_native.py`. Use `--reference` to rotate the earlier and current RustV drivers alongside the other languages in the same run. Choose rounds divisible by the number of compilers for balanced ordering. Report the host, iteration count and metric. Avoid timing gates on shared runners.
