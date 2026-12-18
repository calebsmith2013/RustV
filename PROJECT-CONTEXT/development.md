# Development status

RustV [0.0.9](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.9) is the release for Linux, macOS and Windows on x86-64 and ARM64. The [changelog](../CHANGELOG.md) records user-facing changes. Use the source and tests for exact behavior. The [contributor instructions](../AGENTS.md) cover context updates and commits.

## 0.0.9 release

The Unix installer and documented download command put `curl -q` first to ignore user curl configuration that could weaken transport verification. The installer also removes `TAR_OPTIONS` in its extraction subprocess. `python3 tests/installer_download.py` checks both without network access.

RustSec checks cover `stdlib/Cargo.lock`, the importer, portable driver, playground, web and Gitbox compatibility lockfiles, plus `stdlib/vendor/graphics.lock`. The XML, Arrow, Parquet, Zstandard and Gitbox locks were updated for the 2026 advisories; `build_lantern.update_pinned_lock` applies the matching `serde_json` fix and replaces yanked dependencies in the pinned engine export. PNG and EXR updates remove the unmaintained Adler crate. Recheck with `cargo audit --file LOCKFILE`. Remaining unmaintained crate warnings do not have upstream fixes.

Gitbox's Parquet writer records its library version, so `tests/gitbox_dataset.py` and `tests/gitbox_binary.py` compare decoded data and metadata across different writer versions, retaining byte comparisons when the recorded writer matches. Supply `GITBOX_REFERENCE_DATASET` to compare against an upstream dataset exporter.

`tests/gitbox_sync.py` identifies its bare backup explicitly with `git --git-dir`; `git -C` is rejected when Git's `safe.bareRepository` is set to `explicit`.

The full Linux SDK's document-engine image pulls a fresh Debian base, bypasses cached layers and upgrades installed packages before adding its tools. This prevents a cached base from shipping known available security updates. Build with `make sdk-linux-full` and check the package inventory under `engines/usr/share/`.

## 0.0.8 release

This patch release combines the four native tooling changes from [#41](https://github.com/ktheindifferent/RustV/pull/41), [#42](https://github.com/ktheindifferent/RustV/pull/42), [#43](https://github.com/ktheindifferent/RustV/pull/43) and [#44](https://github.com/ktheindifferent/RustV/pull/44) with the [identifier and QR dependency updates](library.md#identifier-and-qr-dependencies). See [native projects](projects.md) for pack preparation and worker limits. Run `python3 tests/runtime_inputs.py` and `python3 tests/zig_archives.py x86_64-unknown-linux-gnu` with Zig installed to exercise the archive adapters.

## 0.0.7 release

The release includes the untagged 0.0.5 and 0.0.6 snapshots. Use [`8c4c731`](https://github.com/ktheindifferent/RustV/commit/8c4c731) as the 0.0.6 baseline for the measurements below. Keep [installer links](../README.md#install-rustv-with-one-command) and offline defaults on the released SDK during subsequent development. Source compatibility becomes a goal at 1.0.

The [published examples](../README.md#try-another-example) use the native compiler. [Sensor peaks](../examples/sensor_peaks.rv) combines generic methods, bounds, arrays and two integer widths. The [HTTP server](../examples/server.rv) uses `sdk local_http` on an OS-assigned loopback port so it also works with a portable installation. `std http` requires the full profile. Keep the [browser target notes](../docs/playground.md#understand-the-browser-target) aligned with the interpreter when changing examples.

### Changes since the 0.0.6 snapshot

1. The [language guide](../docs/language.md) covers associated types, generic traits, `where` clauses, six small integer types, fixed-size arrays, closure and nested generic inference, and `defer`.
2. [Typed instructions](architecture.md#typed-instructions) drive checks, folding and emission for operators, calls and exits. The [incremental frontend](architecture.md#incremental-source-checks) rechecks affected functions after edits to function interfaces, constants and type aliases. The Rust seed is independent. Rust still provides the driver, parts of the checker and the native backend.
3. The [library](library.md) adds rings, bitsets, hash collections, complex numbers, polynomial operations, integration, binary layouts and streaming decoders, text storage and Unicode operations, search, sorting and combinatorics. Native programs also have reader and writer traits, buffered pipelines, parallel iterators, pools and scopes. The [manual](../docs/api.md) grew from 2,258 to 2,442 calls, adding 174 standard library calls and ten core calls. `rustv --modules --json` lists 70 native modules, 25 synchronous and 35 compiled web modules.
4. See the measured results below. The [bootstrap report](../tools/bootstrap_report.py) counted 36 RustV components and 103 functions across the three stages, up from 23 and 75. The target was at least 35 components.
5. Multi-error reports include suggestions and verified fixes. The [verification guide](verification.md) covers randomized programs, typed diagnostics, cross-target behavior and profiling. [One cross-target test](../tests/target_pipeline.rv) decodes records from two byte chunks, counts typed keys and checks deferred cleanup on success and failure.

### Measurements against 0.0.6

Compare [`0cef5dd`](https://github.com/ktheindifferent/RustV/commit/0cef5dd) with [`8c4c731`](https://github.com/ktheindifferent/RustV/commit/8c4c731). Both stage-one drivers used `-Copt-level=2` and rustc 1.99.0-nightly (`8ab9fdff5`) on a shared x86-64 Linux host on 2026-12-16. Both translated the same 23 baseline compiler files and the same generated inputs. Input hashes matched. Every timed and profiled translation reproduced that driver's warmup output.

| Translation workload | Allocations before → after | Peak live bytes before → after | Instructions saved | Time saved across five runs |
| --- | ---: | ---: | ---: | ---: |
| Compiler sources | 113,262 → 86,289 | 1,263,591 → 1,260,737 | 17.3% | 12.18% to 17.61% |
| Generic headers | 107,580 → 63,697 | 2,778,090 → 2,212,605 | 26.8% | 26.80% to 32.26% |
| Comparisons | 74,470 → 46,880 | 1,811,417 → 1,561,532 | 22.4% | −8.54% to 19.56% |
| 4,000 linked variables | 243,241 → 72,275 | 5,716,684 → 5,495,993 | 53.4% | 46.99% to 74.90% |

- **Frontend time** fell by a median **31.43%** against a 25% goal. Each run compared the sums of the four workload medians over 61 interleaved rounds after warmup. The five reductions were 31.43%, 52.63%, 31.05%, 35.41% and 31.43%. These measurements exclude native compilation and linking.
- **Generic translation** used **26.79% fewer instructions** against a 20% goal. The medians of seven full user-space counts were 64,165,639 and 46,978,275 instructions. All four workloads together used 36.04% fewer instructions.
- **Heap allocations** fell by **50.03%** against a 20% goal, from 538,553 to 269,141 across four translations. Total bytes allocated fell by 17.40%, from 42,557,464 to 35,150,346. Compare live peaks separately per process.
- **Editor diagnostics** arrived within the 50 ms goal on all 468 edits. The median was 15.5 ms, the 95th percentile 18.8 ms and the maximum 41.0 ms. The four initial document opens took 17.3–42.2 ms and are counted separately. The timing includes the editor delay, transport and indexing in a 12-file project with 176 library functions.

| Editor change | 0.0.6 median | 0.0.7 median | 0.0.7 p95 |
| --- | ---: | ---: | ---: |
| Valid function body | 67.6 ms | 15.4 ms | 17.9 ms |
| Argument type error | 68.7 ms | 16.0 ms | 18.9 ms |
| Repair | 68.2 ms | 15.5 ms | 18.2 ms |
| Added function | 82.9 ms | 16.4 ms | 18.5 ms |
| Array length constant | — | 10.9 ms | 18.3 ms |
| Array element alias | — | 11.1 ms | 19.3 ms |

Each row combines two runs of 39 changes. Reverse the driver order on the second run. The array tests require 0.0.7. The current checker alone took a median 5.3 ms for a valid body edit.

Shared-host results vary. In the second run the linked-variable case saved 74.90% while the comparison case took 8.54% longer. Both extremes are included. An earlier development run saved only 19.38% overall. Keep the complete range when repeating the measurements.

### Cost of indexing editor references

Before the index, [`ced37bb`](https://github.com/ktheindifferent/RustV/commit/ced37bb) took 50.2 ms on one constant edit. Compare that driver with [`0cef5dd`](https://github.com/ktheindifferent/RustV/commit/0cef5dd) to isolate the change. The [request stream](../docs/toolchain.md#replay-editor-changes) for each workload contained one opening and 70 edits. Each pair of drivers returned identical diagnostics and reuse counts.

The median of seven `perf` counts fell by **38.88%** for a constant, **38.91%** for an alias and **39.98%** for adding a function. Creating the index cost 6.81% more instructions for an opening alone. The run of ordinary body edits used 0.61% more instructions including the opening. On the constant workload, DHAT reported a peak of 700,510 live bytes, up from 681,905.

Use the current `tools/bench_edits.py --emit-stream` with each of `constant`, `alias`, `signature` and `edit` and pass `--rounds 70`. Use `--emit-stream constant --rounds 0` for the opening alone. Alternate driver order and redirect the saved input again for each process.

### Reproduce the measurements

Use two source directories at the revisions above. In each, build a stage-one driver with the same toolchain.

```sh
make build/scanner.rs
RUSTV_SCANNER_RS="$PWD/build/scanner.rs" rustc --edition=2021 -Copt-level=2 \
  --cfg rv_scanner bootstrap/compiler.rs -o build/optimized
```

From the newer directory, set `base` to the earlier directory and use the newer [benchmark tools](../docs/toolchain.md#profile-translation) for both drivers. Choose an available CPU for `taskset`. On Linux the profile uses Valgrind DHAT and `perf`.

```sh
old="$base/build/optimized"
new=build/optimized
for run in 1 2 3 4 5
do
  taskset -c 5 python3 tools/bench_frontend.py --compiler-sources "$base/compiler" \
    --links 4000 --repetitions 61 --reference "$old" --output "build/round-$run.json" "$new"
done
python3 tools/profile_frontend.py --compiler-sources "$base/compiler" \
  --links 4000 --instructions 7 --reference "$old" "$new"
python3 tools/bench_edits.py --json --rounds 39 "$old" "$new" > build/edits.jsonl
python3 tools/bench_edits.py --json --rounds 39 "$new" "$old" >> build/edits.jsonl
for run in 1 2
do
  python3 tools/bench_edits.py --definitions --json --rounds 39 "$new" >> build/edits.jsonl
done
python3 tools/bench_edits.py --frontend --rounds 39 "$new"
python3 tools/compare_frontend.py build/round-[1-5].json \
  --profile build/profile-frontend.json --edits build/edits.jsonl
```

## 0.0.6 development

Use the untagged [0.0.5 development snapshot](https://github.com/ktheindifferent/RustV/commit/511e65c) as the baseline. Prioritize language semantics, the compiler architecture, library design and speed. Backward compatibility becomes a goal at 1.0. Record incompatible changes in the changelog. Leave playground changes, new games and tutorials on hold.

| Area | Changes since the snapshot |
| --- | --- |
| Language | [Supertraits](../docs/language.md#supertraits) let generic code use inherited methods and bounds. RustV also supports default methods, associated functions, function values, user-defined iteration, recursive boxes and ordered records. |
| Compiler | [Fast checks](../docs/toolchain.md#check-rustv-without-a-rust-compiler) work without rustc or Cargo. The part of the [compiler](architecture.md#compiler) written in RustV grew from 12 components and 56 functions to 23 components and 75 functions. Native code generation still uses Rust. |
| Library | The [API catalog](../bootstrap/lsp/catalog.api) grew from 2,044 to 2,258 calls. The 211 standard library additions cover iterators, binary records, intervals, graphs, errors, streaming I/O, integer math and rolling statistics. The three new core calls are `box`, `unbox` and `text_byte_at`. |
| Tools | [Workspaces](projects.md#native-workspaces) group packages for checks, tests and lock updates. The editor shows inferred types and suggests missing bounds. [Project references](editor.md#project-api-documentation) link traits and their implementations. |
| Runtime | Short commands can skip the scheduler pool. Direct calls, borrowed reads and local list construction reduce work in [native benchmarks](../docs/capabilities.md#measure-the-cost). Regenerate [asynchronous Rust modules](../docs/embedded.md#typed-host-functions) with the matching SDK. |

Run `make bootstrap-report` to compare the three compiler stages. To compare the call lists, collect the second tab-separated field of the `args` and `call` rows in `bootstrap/lsp/catalog.api` at each revision. The [API guides](../docs/api.md) cover all 214 new calls. Use [`rustv --modules --json`](../docs/cli.md#list-available-imports) for the target lists. At `2a3fe8b` native programs have 66 standard modules, synchronous hosts 23 and compiled WebAssembly 33.

### Edit latency

Run `python3 tools/bench_edits.py --rounds 12 OLD NEW` and repeat in reverse order. Both stage-one compilers used `-Copt-level=2` on a shared Linux host. For a project with 12 files and 176 library functions, the two runs on 2026-12-16 gave median times of 674–681 ms at `511e65c` and 68–69 ms at `2a3fe8b` from a valid body edit to editor diagnostics. An invalid edit took about 184 ms and 69 ms respectively.

The result includes the switch to [incremental source checks](architecture.md#incremental-source-checks) and a reduction in the editor delay from 140 to 60 ms. A run on 2026-12-15 measured 1,414 ms and 73 ms for valid edits. To exclude editor overhead, use `python3 tools/bench_edits.py --frontend --rounds 20 NEW`. The median for a valid body edit at `2a3fe8b` was 9.3 ms. Native compilation is separate.

### Local lists and counters on 2026-12-16

Compare `66bac37` to `94ccf77` with `python3 tools/bench_native.py --count 5000000 --seed 314159 --rounds 5 --instructions --reference previous/build/rustv1`. Run again without `--instructions` for 20 rounds. On shared x86-64 Linux the newer version produced these median paired reductions. The timing run used two fixed logical CPUs.

| Workload | User instructions | Process CPU time | Elapsed time | CPU wins |
| --- | ---: | ---: | ---: | ---: |
| Indexed integers | 17.9% | 13.4% | 12.1% | 19/20 |
| Records with text | 20.5% | 24.3% | 24.4% | 20/20 |
| Direct field reads | 5.8% | 45.1% | 45.2% | 20/20 |

Median paired CPU time differed by under 1.4% on the arithmetic and helper controls. The [language comparison](../docs/capabilities.md#measure-the-cost) gives the instruction counts for RustV, Rust and C. All runs validated results against the other implementations. These are workload measurements. The temporary version with local vectors alone retired fewer instructions on field reads but took more cycles. Allowing a simple conditional counter to add zero reduced missed branches from 1.32 million to about 7,000. To inspect this separately, compile `tools/kernels/native.rv` with `build -O` and run `perf stat -e cycles:u,instructions:u,branches:u,branch-misses:u -- ./native fields 5000000 314159`.

### Type solver performance on 2026-12-15

Run `python3 tools/bench_frontend.py --links 4000 --repetitions 6 --reference PREVIOUS build/rustv1` to exercise linked variables resolved by one final assignment. Ranking the variable groups during the solver rewrite took the median from 4,815 to 670 ms for that input. This compares unoptimized stage-one builds immediately before and after ranking. The generated code matched byte for byte.

For a broader comparison, compile both drivers with `-Copt-level=2` and use `--compiler-sources` with the compiler directory from `511e65c`. On this x86-64 Linux host, `perf stat -r 4 -e instructions:u` counted the following millions of instructions per `emit-module` process.

| Compiler | RustV sources | Generic headers | Comparisons | 4,000 links |
| --- | ---: | ---: | ---: | ---: |
| `511e65c` | 52.8 | 61.6 | 50.5 | 153.3 |
| `cbfea6d` | 53.5 | 67.0 | 51.8 | 155.6 |
| Shared argument lists and parser updates | 50.8 | 61.3 | 48.9 | 149.3 |

The last row uses the public UTF-8 byte read, fewer temporary strings in `compiler/types.rv`, final-use transfers and shared argument lists in the solver. Valgrind DHAT counted 98,101 allocations on the generic headers, down from 126,282 before the SDK signature and parser work. Wall-clock and CPU timings varied on this shared machine. Use the instruction counts for a repeatable comparison of these inputs.

### Translation costs on 2026-12-16

Run `python3 tools/bench_frontend.py --compiler-sources OLD/compiler --links 4000 --repetitions 12 --reference OLD_DRIVER NEW_DRIVER` with the same optimized drivers as the edit test. On the shared host the sum of the four median elapsed times increased by 1.3%. For the table, measure each `emit-module` call with `perf stat -e instructions:u`. Each cell gives median user instructions in millions over two runs of eight rounds each, with the starting order reversed in the second run.

| Compiler | RustV sources | Generic headers | Comparisons | 4,000 links |
| --- | ---: | ---: | ---: | ---: |
| `511e65c` | 52.8 | 61.7 | 50.5 | 153.4 |
| `2a3fe8b` | 50.3 | 64.2 | 47.4 | 149.4 |

The generic header case exercises 256 functions with bounds, aliases and callbacks. It took about 4% more instructions. Valgrind DHAT counted fewer allocations (121,795 to 107,585) but more total allocated bytes (9.0 to 9.8 MB). Keep this case separate when investigating the cost of generic checks.

### Queue measurements on 2026-12-15

Compare `7151f97` to `334a053` with `python3 tools/bench_native.py --updates --rounds 12 --count 16000 --seed 314159 --reference previous/build/rustv1`. Two runs on a shared x86-64 Linux host produced matching checksums. Both queues used less process CPU in all 24 pairs. Deque appends saved 98.8% and 98.9% at the median, priority queues saved 82.4% and 80.3%. The six list, text and callback cases ranged from 5.5% slower to 3.1% faster.

Times varied with machine load. The reference priority queue took 169 ms in one run and 36 ms in the other. For a second measure build [updates.rv](../tools/kernels/updates.rv) with each compiler using `build -O`. Run `perf stat -r 3 -e instructions:u -- ./updates deque 16000 314159` on one CPU and repeat for `priority`. User instructions fell from 24.25 to 1.52 million for deque appends and from 115.62 to 18.76 million for the priority queue. The six other cases changed by less than 0.1%. [Storage tests](../tests/queue_storage.rs) count element copies independently.

### Indexed reads on 2026-12-15

Compare to `334a053` with `python3 tools/bench_native.py --rounds 12 --count 5000000 --seed 314159 --reference previous/build/rustv1`. On this shared x86-64 Linux host the new `fields` case took less CPU time in all 12 pairs, with an 89% median reduction. A repeat at `7151f97` gave 88.9% across 12 pairs. The `records` case with a local binding measured 7% and 11% slower in the combined program. Building that case alone produced identical binaries with the two compilers. For the isolated `fields` loop, Valgrind DHAT counted 64,334 and 4,334 allocations at 20,000 iterations. This change avoids copying unselected record fields and borrowing a string for a test no longer requires an owned copy.

### Single operators on 2026-12-15

With the same compiler sources and workloads, direct lowering of a single operator reduced user instructions from 50.8 to 48.7 million on the compiler and from 48.9 to 47.2 million on comparisons. The header and linked-variable workloads changed by less than 0.2%. Run `valgrind --tool=dhat DRIVER emit-module PREVIOUS/compiler/*.rv -o output.rs` with the sources at `511e65c`. Allocations fell from 86,253 to 76,211 on the compiler and from 84,833 to 75,617 on comparisons. Overall elapsed time showed no consistent improvement on the shared host. The two builds agreed on generated modules and diagnostics across 483 inputs.

### Standalone application startup on 2026-12-15

Compare `d39741f` with `7151f97` using `python3 tools/bench_native.py --startup --rounds 48 --reference previous/build/rustv1`. On shared x86-64 Linux, the paired median process CPU time fell 61% for an empty command, 63% for a single print, 79% for 200 lines and 60% for the timer. All 48 pairs per case improved. A 32-round run gave 56%, 63%, 78% and 60%. Clock speeds varied widely. These percentages describe short processes including startup. The 5 ms timer delay still contributes to elapsed time.

Repeat with `--instructions --rounds 5` for user-space counts. The same four reductions were 26%, 30%, 52% and 29%. [The language comparison](../docs/capabilities.md#measure-the-cost) uses the five longer kernels. Match seeds, iteration counts and checksums across languages.

### Compiler startup on 2026-12-15

On the same Linux host, `python3 tools/bench_frontend.py --startup --repetitions 50 --reference PREVIOUS CURRENT` compared optimized stage-one compilers at `885426d` and after lazy library lookup. The sum of median elapsed times for five short programs fell from 59.36 to 41.68 ms. The corresponding CPU total fell from 40.57 to 25.18 ms. Both figures include starting five processes. The change saved about a million instructions on the compiler and generic header translation benchmarks. Comparison and linked-variable instruction counts were essentially unchanged. The final version builds the search tree on demand because indexing the whole catalog at compile time increased the cost of building each driver.

### Native performance on 2026-12-15

On a shared x86-64 Linux host, [the native benchmark](verification.md#native-runtime-measurements) ran 12 rounds of five million iterations per workload. The reference driver was built at `b081fbe`. Both RustV applications used `-O`, Rust used rustc 1.99.0-nightly at optimization level 3 with overflow checks, and C used GCC 14.2 at `-O3`. All checksums agreed. Median process CPU time in milliseconds includes startup and input construction.

| Workload | Earlier RustV | Direct calls and borrowed reads | Rust | C |
| --- | ---: | ---: | ---: | ---: |
| Inline arithmetic | 48.4 | 47.5 | 42.4 | 54.3 |
| Arithmetic in a helper | 400.2 | 53.9 | 26.4 | 33.7 |
| Indexed integer reads | 832.4 | 152.5 | 82.4 | 96.6 |
| Records with text | 1919.9 | 140.5 | 51.6 | 75.6 |

The host was also building other software. Clock rates and absolute times varied considerably across samples. Compare drivers within a run and repeat on an idle host before drawing conclusions about other applications.

A later run compared direct scalar calls against the compiler at `88214b5` with the same SDK. With five million iterations and 20 rounds on two fixed logical CPUs, median within-round CPU time reductions were 11.8% for helper calls, 34.0% for indexed reads and 23.9% for records. The new programs won 20, 20 and 18 pairs, respectively. The unchanged arithmetic case was 0.1% slower with 10 wins. A separate 12-round run without affinity gave 10.9%, 31.5% and 26.8% improvements. Machine speed changed enough to make the ratio of independent medians misleading for record reads. Use `python3 tools/bench_native.py --reference PREVIOUS --rounds 20` to see paired reductions, quartiles and raw samples.

For list and text updates, compare against `7d08a66` with `python3 tools/bench_native.py --updates --count 24000 --seed 73 --rounds 12 --reference previous/build/rustv1`. In all 12 rounds the transfer pass reduced CPU time for the helper, callback and text workloads. Median process CPU time for 24,000 list insertions through a helper fell from 2,211 to 14 ms, callback insertions from 1,938 to 13 ms and text appends from 332 to 18 ms. Direct `push` stayed near 12 ms. All outputs matched the independent formulas. Transferring the sole list reference avoids copying a growing vector on every iteration. These measurements include startup on a shared Linux host.

To measure an extra layer of forwarding, use the same command with `cbfea6d` as the reference. For 24,000 updates, median process CPU time fell from 2,183 to 17 ms for `forward` and from 213 to 19 ms for `forward_text`. The forwarding cases were faster in all 12 pairs. The four controls had mixed results. Test the two forms with `python3 tests/value_transfers.py`, which also checks snapshots for duplicate arguments, early exits and repeated callbacks.

### Verification on 2026-12-16

- Both the [supertrait run at `0f4035f`](https://github.com/ktheindifferent/RustV/actions/runs/49702421149) and the [project reference run at `2a3fe8b`](https://github.com/ktheindifferent/RustV/actions/runs/49706218555) passed on x86-64 and ARM64 Linux, macOS and Windows. Each installed SDK passed the offline upgrade from 0.0.4, supertrait and project reference checks, and all [51 programs](../tests/language_programs.py) on native and compiled WebAssembly. These [development runs](verification.md#language-and-offline-upgrade-checks) used `language_only=true` and `macos_26=true` for macOS 26 on Apple Silicon. They skipped the shared manual and SDK uploads.
- At `2a3fe8b`, all Linux `make check` targets passed. The three stages emitted identical code for every RustV compiler component. The Gitbox integration tests reused the document engines from an existing archive. With those engines available, repeat with `make -o build/rustv-linux-full-sdk.tar.gz check`. Use plain `make check` to include the archive build when needed.
- With the pinned engine available, `python3 tests/docs_api.py --from-source -j 2` compiled 547 programs, type-checked 21 host callbacks and checked 16 native libraries and their slice modules. This test does not execute the native examples. After `make docs`, `python3 tests/docs_read.py` checked 25,248 links on 369 offline pages. The [manual](../tests/docs_read_browser.cjs) and [project reference](../tests/project_docs.cjs) passed in Chromium and Firefox.

## 0.0.5 development

- The compiler and language server share checks for function results, calls, branches, nested patterns and propagation through loops, callbacks and local `try` blocks. [Methods, traits, function values and default arguments](../docs/language.md) work on the native and compiled WebAssembly targets. Native code generation still uses Rust.
- The [bootstrap](architecture.md) runs twelve RustV components with 56 functions synchronously. Keep the seed independent and compare all three stages with `make bootstrap-report`.
- The [standard library](library.md) and SDK reference grew from 1,829 to 2,044 calls. Compiler and editor signatures come from the same exports. The language server can complete all calls and 671 fields across 179 record types without a manual.
- [Project tools](../docs/toolchain.md) support linting, verified fixes, line coverage with LCOV, named benchmark comparisons, checked project-wide rename and an offline API reference. See [verification](verification.md) for source compatibility, upgrade tests and frontend measurements.
- Keep the focus on language stability. Playground integration, new games and tutorials remain on hold. Use existing Lantern programs for native and compiled WebAssembly integration checks.

### Verification on 2026-12-15

[All six native SDKs](https://github.com/ktheindifferent/RustV/actions/runs/49529769036) passed on Linux, macOS and Windows for x86-64 and ARM64. The [additional macOS 26 check](https://github.com/ktheindifferent/RustV/actions/runs/49538463146/job/152521007942) exercised the same compiler on Apple Silicon. See [what the runs covered](verification.md#language-and-offline-upgrade-checks). These development checks leave the stable installers and published manual on 0.0.4.

## 0.0.4 verification

- [v0.0.4](https://github.com/ktheindifferent/RustV/tree/v0.0.4) points to `3131df7`. The [six-host build](https://github.com/ktheindifferent/RustV/actions/runs/49411740116) tested the portable SDKs and their matching Lantern components. The [Pages deployment](https://github.com/ktheindifferent/RustV/actions/runs/49442934705) used the same 1,118 files as the release manual.
- The language work covers tuples, generic aliases, partial type inference, explicit and named arguments, collection literals, value-producing loops, local `try` blocks and interpolation. Keep the language and standard library at the center of further work. New games and tutorials are on hold.
- [The inventory fixture](../tests/portable_language.rv) combines these features with typed JSON, ordered maps and callback patterns. [The installer tests](../tests/installers.py) run it natively and export HTML. [The component tests](../tests/lantern_component.py) compile it to WebAssembly. All targets should print `milk 00->04, tea 02->05`.
- [The verification guide](verification.md) covers cross-stage, browser and SDK checks. The release used six RustV compiler components. Native code generation still uses Rust.

## What works on main

| Area | Starting point | Implementation notes |
| --- | --- | --- |
| Projects | `rustv new`, `sources`, `fmt`, `test`, `watch`, `doctor`, `docs` and `update` | [Project selection, fixtures and installed tools](projects.md) |
| Language | Generic aliases, inferred and explicit type arguments, tuples and nested patterns. RustV parses types, statement forms and primary expressions. | [Compiler stages, seed and browser frontend](architecture.md) |
| Editors | `rustv lsp --stdio`, VS Code project tasks, a multi-file playground, traces, runnable exercises and a tile editor | [Editor and playground checks](editor.md) |
| Standard library | Collections, task channels, file streams, networking, cryptography, audio analysis, images, desktop integration and storage | [API registration, examples and tests](library.md) |
| Lantern | `rustv play --tests`, `rustv package`, scenes, gamepad profiles, collision response, lighting, particles and game saves | [Game APIs, Pearlight and replay comparisons](lantern.md) |
| Portable SDK | Package selection, offline extensions, mixed Rust and RustV programs, target packs and headless builds | [Portable linking and target verification](portable-linking.md) |

## Check the development workflow

Run the following from a source checkout for the compiler, editor and guide examples. The [API guide checks](../docs/README.md#maintain-the-guides) require the documentation dependencies.

```sh
make compiler build/rustv2
build/rustv1 doctor --quick
python3 tests/language_programs.py build/rustv1
python3 tests/lsp.py --catalog
python3 tests/docs_api.py --from-source --check
```

For the compiled target, set `LANTERN_ENGINE_DIR` to the [matching engine checkout](../docs/lantern.md) and run `make compiler-lantern-web`. Compare the same programs with `python3 tests/language_programs.py --web build/lantern-local/rustv1`. Use `node tests/web_console.cjs build/lantern-local/rustv1 --compiled --browser` for offline console checks with Playwright, Chromium and Firefox installed.

## Release boundaries

- [0.0.7](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.7) and the [GitHub Pages manual](https://ktheindifferent.github.io/RustV/) are the stable baseline for Linux, macOS and Windows on x86-64 and ARM64.
- Pin the [offline installer links](../README.md#install-rustv-offline), checksum list and online commands to the same release. At release time, `VERSION`, the importer manifest and lock, and both installers’ online and offline defaults must agree. Test the three stable downloads together using a temporary `HOME` on Unix or `-InstallRoot` and `-NoPath` on Windows. Check the installed `rustv1 --version` against the tag.
- The [native SDK workflow](../.github/workflows/portable-sdk.yml) checks the installer on six hosts. Use `language_only=true` during development to skip the full manual and uploads. Release kits require a matching complete manual. Verification leaves the release and Pages unchanged.
- Portable kits include the data libraries, Lantern core and the offline playground. `rustv sdk add lantern` installs matching native and compiled web targets on all six hosts. The [combined Linux SDK](../docs/lantern.md#use-the-linux-lantern-sdk) adds native and compiled web targets. Check [the engine pin and source inventories](architecture.md) when packaging them.
- `make vsix` produces a standalone extension with its own version number. Marketplace publication, version tags, release archives and Pages updates are separate release actions.
