# Standard library

## Add or extend an API

- Keep `STANDARD_MODULES` sorted for `rustv --modules`. Compare `rustv --modules --json` and `python3 tests/module_targets.py` against the [embedded import table](../docs/embedded.md#scope) and the compiled web exports. Link every module once in the [capabilities guide](../docs/capabilities.md#find-a-library). Run `python3 tests/sdk_cli.py` to compare the table with both compilers.
- Check the registry in `bootstrap/compiler.rs` and the target checks in `bootstrap/targets.rs`. Native modules live in `stdlib/modules`. RustV implementations under `core/` need host and browser build rules. Preserve the locked offline dependency mirror and test the portable SDK.
- Add user-facing calls to `docs/api/<module>.md`. Each second-level heading has a paragraph and a complete RustV example, followed by a third-level heading per call. Mark browser examples `rustv playground` and include deterministic output where possible. Check `docs/standard.md`, `docs/api.md`, `tools/docs_guides.py` and `tools/docs_api.py` when adding a module.
- After changing an export run `python3 tools/standard_signatures.py --write`. Commit `bootstrap/standard.api`, `bootstrap/records.api`, `bootstrap/library_types.api` and `bootstrap/lsp/catalog.api` with the source. All four use `tools/docs_api.py`. The compiler and editor share generic signatures and field layouts. The editor table adds parameter names and full signatures for native ABI calls. Public SDK package signatures live alongside the standard signatures under `sdk/`. `check-bootstrap` runs `python3 tools/standard_signatures.py` to check all four tables and `python3 tests/lsp.py --catalog` to verify completions.
- Rebuild the API index and manual with `make docs`. The same metadata feeds the language server. Run `node tests/docs_api.cjs` and `python3 tests/docs_read.py`. Add native execution checks to `check-standard` and cover browser behavior in the playground tests.

## Identifier and QR dependencies

The native identifier module uses `cuid` 2 to remove the older dependency on `base36` and the unmaintained [`failure` crate](https://rustsec.org/advisories/RUSTSEC-2020-0036.html). The generator returns a string directly. Keep the `result<text>` signature of `ids.cuid1` in [the adapter](../stdlib/modules/ids.rs) and test saved identifiers as well as new values with `build/rustv1 run tests/identifiers.rv`.

The native and browser QR readers share [the decoder](../stdlib/modules/qr.rs). Update `rqrr` in both `stdlib/modules/Cargo.toml` and `playground/Cargo.toml` so their lockfiles both use [a corrected version of `lru`](https://rustsec.org/advisories/RUSTSEC-2026-0002.html). Follow the [mirror update procedure](../stdlib/vendor/README.md#updating-the-mirror), then run `make compiler docs`, `build/rustv1 run tests/qr.rv` and `python3 tests/docs.py`.

## Integer arithmetic

The `integer` bound and its host traits in `bootstrap/scalar.rs` cover all eight integer types. Shifts reduce the count modulo `T::WIDTH`. Preserve unsigned bit patterns at the source width for base formatting and use signed mathematical values for checked conversions. `stdlib/modules/math.rs` delegates overflow decisions to the matching integer primitive. Keep integer operations above the hosted floating-point boundary for `no_std` slices. Both embedded emitters map the trait import into the generated module. Register generic host functions with `native_parameters` in `tools/standard_signatures.py` so both the solver and editor know their bounds.

Run `python3 tests/widths.py` for all six narrow widths, C type spellings, constants, checked conversions, rotations and signed arithmetic. Use `python3 tests/integer_math.py` for three-stage equality, 4,096 pairs on each 64-bit type against a wide-integer reference, shifts up to the largest `int`, and freestanding code. Use `python3 tests/native_library.py` for C99 and C++17 and `tests/language_programs.py` for native and compiled WebAssembly.

## Shared text storage

`stdlib/modules/text_storage.rs` backs `text.View` and `text.Builder` with shared strings. Only make a subview after checking both UTF-8 boundaries relative to the current view. Keep the entire backing buffer alive while any view references it. Unique builders update in place. Preserve snapshots by copying on a later edit. Inline the exact same storage implementation in `bootstrap/synchronous.rs`.

`core/unicode.rv` converts typed UTF-16 units and rejects positions inside scalars and surrogate pairs. `stdlib/modules/unicode.rs` returns views over the pinned grapheme and word boundaries. Run `python3 tests/text_storage.py` to check shared addresses through an embedded host, snapshot behavior, overflow and Python UTF-16 comparisons. The Unicode module targets native and compiled web. The text module also supports embedded code.

Synchronous hosts can import the five UTF-16 conversions from `core/unicode.rv`. Keep the allowlist in `bootstrap/parser.rs` aligned with that source. A regular program importing `unicode` still needs the native executor for segmentation, normalization and width tables. `tests/synchronous_utf16.py` checks emitted code and diagnostics without those dependencies.

## UTF-8 byte reads

`text_byte_at` and `byte_at` in `bootstrap/pure.rs` share a checked index conversion. Keep values beyond `usize::MAX` out of bounds on compiled WebAssembly. The parser borrows a local or field only for a simple offset. A computed offset may change the original binding. `tests/borrowed_reads.py` and `tests/text_bytes.rv` cover both paths, callbacks and shadowing. The RustV syntax and type parsers use this public operation in place of a private host function.

## Ordered sequence callbacks

All 56 `std seq` exports declare type parameters. Use their declaration order for explicit calls and stored references. `seq.merge_by` stores the left and right keys in one vector, keeping one callback alive and evaluating it once per element from left to right. Check the native and synchronous forms with `python3 tests/library_functions.py` and `python3 tests/standard_calls.py`.

## Boxed values

`bootstrap/value_types.rs` defines `RvBox<T>` as a newtype over an immutable `Arc<T>`. Share its definition and the value operations in `bootstrap/pure.rs` across native, synchronous and compiled web output. The dedicated wrapper keeps field access explicit. The scalar-only native ABI has no allocator. Use flat indices for unbounded chains because dropping the final references can recurse.

`tools/standard_signatures.py` reads declared parameter order and maps the relevant Rust bounds on the prelude’s generic free functions. Use `python3 tests/boxed_values.py` to exercise every explicit prelude signature, shadowing, diagnostics, recursive evaluation, ordered sets, copy semantics and typed JSON.

## Binary records

`core/binary.rv` uses absolute byte offsets and an exclusive end. A section shares the input buffer. Check a requested length against the available size before adding it to the offset, including for manually constructed readers. Unsigned LEB128 accepts only the shortest encoding. The tenth byte may only contribute bit 63. Signed values use ZigZag, including the minimum `i64`.

`Layout<T>` owns both conversion functions. Check the declared byte count on read and write. `Decoder<T>` uses width zero for framed bytes and positive widths for typed records. Keep prefix state across chunks and only join fragments at the end of a record. Each `feed` resets `items` but preserves the first failure. Translate loader errors to the stream's absolute offset. Run `python3 tests/binary_layouts.py` for mixed-endian records, split points, malformed prefixes, fixed-width layouts and arbitrary signed widths.

Run `python3 tests/binary.py` for fixed widths in both byte orders, independent integer and frame vectors, all 256 tenth bytes, malformed sections, cursor offsets and the five reference examples. `tests/language_programs.py` includes `tests/binary_packets.rv` in the native and compiled WebAssembly checks.

## Intervals and selections

`core/ranges.rv` uses unsigned half-open spans. Set operations discard empty spans and merge touching neighbors. Coverage counts duplicates and scheduling keeps actual requests. The sparse index holds normalized spans with prefix offsets. `stdlib/modules/ranges_types.rs` supplies host definitions for native and synchronous imports.

Run `python3 tests/ranges.py` for boundary cases, native and synchronous examples, all 4,096 pairs of six-position sets and a maximum schedule oracle over 512 request lists.

## Optional and fallible values

`core/option.rv` and `core/result.rv` supply callback operations and batch validation. Host primitives live in `stdlib/modules/{option,result}_values.rs`. Both the native wrappers and synchronous backend include those primitives and the generated RustV modules. Keep these files in the portable SDK.

`result.using` runs release once after a normal or typed error return from the body, including `?`. It preserves the body error first. A panic or a dropped future can interrupt the protocol. Run `python3 tests/validation.py` for callback order, reference output and all 1,093 rows of up to six entries with one success state and two error states.

## Structured errors

`stdlib/modules/error.rs` keeps causes in immutable shared layers. Attach metadata by copying the outer layer only. Traverse, format and drop long chains iteratively. The compiler supplies the hidden location for `error.here` and `error.trace`, so `tools/docs_api.py` publishes their source signatures. Use `python3 tests/structured_errors.py` for aliases, nested sites, Unicode, shared causes, 20,000 contexts and the exact reference output.

Native API topics can follow the RustV block with a `text` fence. Confirm that output with `tests/library_reference.py` in a focused test. Both HTML manuals label it as program output. Verify nested generic calls and links with `node tests/docs_api.cjs` and the script-free output with `python3 tests/docs_read.py`.

## Sample statistics

`core/stats.rv` implements finite sample operations in RustV. `stdlib/modules/statistics.rs` exposes them beside the existing running population summaries in `stats_series.rs`. Both run on native, synchronous and compiled WebAssembly targets. Byte-table operations in `stats_table.rs` use the native worker pool and streaming-stats crate. Keep the dependency out of the numerical code. The compiler checks table calls and types at the source in synchronous and compiled web builds, including aliases. Keep the `n - 1` sample denominator separate from the existing population API.

Rolling summaries combine adjacent block suffixes and prefixes, avoiding cancellation when a large outlier departs. A [typed host declaration](../docs/embedded.md#typed-host-functions) binds the private `add_partial` operation. Check the source independently with `build/rustv1 check --fast --lib core/stats.rv`. A private partial can temporarily scale an overflowing variance by 2⁻⁶⁴ until the complete window is checked. The public series always checks the final variance. Bounds use monotone queues. Quantiles sort indices once and maintain a Fenwick tree of active ranks.

Run `python3 tests/stats_windows.py` for 5,352 windows compared with Python, extreme magnitudes, input validation, synchronous hosts and executable examples. Run `python3 tests/stats_numeric.py` for the three-stage edge cases, 1,920 comparisons with Python and the reference programs. `tests/lantern_component.py` checks the same edge cases in compiled WebAssembly.

## Complex arithmetic and integration

`core/numeric.rv` uses double precision throughout. Normalize a complex divisor before squaring, use a scaled principal square root and recover the smaller real quadratic root from the product. Polynomial coefficients start at degree zero. The empty list denotes zero. Adaptive Simpson quadrature splits an absolute error budget, reuses parent samples and caps the number of callback evaluations. The error estimate assumes a smooth integrand.

For `quadratic`, split the squared scale across both coefficients using their biased exponents. This keeps the product finite when one coefficient is subnormal and the other is near the largest double. Near cancellation, recover the errors in both products before classifying the roots. `tests/quadratic_cases.rv` exchanges bit patterns with `tests/numeric.py` so the reference can use an exact rational discriminant. `tests/numeric.rv` also exercises these boundaries on native and compiled WebAssembly targets.

Keep the `mut fn` marker on RustV library callbacks in `tools/docs_api.py` and the generated signatures. `bootstrap/standard_types.rs::action_arity` and `bootstrap/declarations.rs::callback_slot` route them through the same lending callback adapter as source functions. Host task retries and Lantern updates keep their own ABI. Run `python3 tests/numeric.py` for callback order, forwarding, function values, limits, signed zero, scaled inputs and independent arithmetic checks.

## Linear algebra

`core/matrix.rv` uses row-major `f64`, compensated dot products and partial row pivoting. LU reports a zero pivot as `ok(none())`. Least squares applies Givens rotations to the design matrix and target together. Check dimensions before indexing raw records. Embedded modules also need `seq` for allocation and row grouping.

Run `python3 tests/matrix.py` to compare all 512 binary matrices of order three with exact arithmetic and 64 scaled line fits with rational coefficients. It also checks the reference examples, imported record types, malformed shapes and embedded output. `tests/lantern_component.py` runs the compiled web fixture.

## Unicode boundaries

`stdlib/modules/unicode.rs` shares pinned normalization, segmentation and width crates between the native and compiled WebAssembly libraries. Keep existing `text` scalar and byte operations available in freestanding synchronous embeds. A Unicode range is half-open and counts extended grapheme clusters. Byte conversion accepts the final boundary. For column formatting, measure clusters with the same rule used when splitting.

Run `python3 tests/unicode.py` for grapheme boundaries, display width, reference examples and comparisons with Python normalization. `tests/lantern_component.py` checks the compiled web program. After changing dependency versions, update both lockfiles and the offline archive receipts, then run `python3 tests/vendor_sources.py`.

## Algorithms

`core/algorithms.rv` implements key-based binary searches, Knuth–Morris–Pratt matches, stable radix passes on positions, three-way selection with a sorting fallback and checked combinatorial counts. Reduce each denominator before multiplying in `choose`. Generators use `iter.unfold` to retain only the current state. Distinguish input positions unless generating unique permutations. Empty selections and a product of zero pools yield one empty list.

Run `python3 tests/algorithms.py` for Python bisect, sorting, rank, count and itertools comparisons, key evaluation order and short prefixes from large inputs. `tests/module_targets.py` checks the embedded dependency on the iterator module.

## Lazy iterators

The fallible transformations in `core/iter.rv` return streams of results. Emit the first error once with an empty tail. `try_collect` and `try_for_each` stop at the first error. `split_at` returns a prefix and an unconsumed tail. Keep lazy callback aliases separate from the borrowed terminal callback slots in `bootstrap/operations.rs`. Run `python3 tests/iter_pipelines.py` for pull counts, empty and long inputs, seven reference programs and 1,980 comparisons. The native and compiled WebAssembly fixture is registered in `tests/language_programs.py`.

`core/iter.rv` implements lazy sources and transformations with stored function values. The item and tail travel together. Do not prefetch past a loop exit. Each traversal starts at the original snapshot and can repeat effects. `fold` and `try_fold` borrow their callbacks. The other callbacks can outlive a call.

When `std iter` is imported, `bootstrap/parser.rs` emits loops over `Advance` from `stdlib/modules/iter_types.rs`. Both the ordinary iterator adapter and the lazy cursor preserve labelled exits through `try`. Keep native, synchronous and compiled WebAssembly forms in step. Run `python3 tests/iter.py` for observable pull counts, references, ordinary collections and independent slice comparisons. `tests/lantern_component.py` runs the same fixture in WebAssembly.

## Bounded collections

Keep native, synchronous and compiled web collection extensions after `// @compiled-only` in `core/collections.rv`. The manual lists the entire file but includes only its shared prefix in the example runner. The interpreter lacks compound bitwise stores and process-local hashing. Verify both sets with `make docs`, `python3 tests/docs_read.py` and `node tests/docs_api.cjs`.

`core/collections.rv` grows a ring only while new slots are needed. Head is the oldest element. Clear a popped slot to release the old value. Capacity zero returns any pushed item as displaced. Bitsets number the least significant bit of word zero first. Mask padding on complement so count and iteration remain valid. Keep `stdlib/modules/collections_types.rs` and the synchronous imports in step. `python3 tests/rings.py` checks wraparound, snapshots, 64-bit boundaries and the manual examples against independent models.

## Ordered collections and graphs

The optional fourth column in `bootstrap/library_types.api` records comparison support for exported RustV declarations. `none`, `eq` and `ord` distinguish plain, equality-only and ordered records. A missing column means the native implementation supplies the type. Keep `tools/standard_signatures.py` and `tools/docs_api.py` aligned on the source list. Test all declared comparisons with `python3 tests/library_types.py` and the six built-in integer keys with `python3 tests/ordered_types.py`. The grid storage order is row-major. Cell keys compare in declaration order, with the column first.

The manual derives collection exports from the RustV implementation. Keep the output blocks in `docs/api/collections.md` in sync with the three native stack and multimap examples in `tests/ordered_collections.py`. `tests/library_reference.py` accepts either runnable or native RustV fences and checks any documented output against the native expectation.

`core/collections.rv` defines stacks and ordered multimaps. `core/graph.rv` uses ordered maps and sets with iterative traversal. Raw adjacency maps can omit destinations. Keep the RustV constructor aliases in `stdlib/modules/*_types.rs`, generated signatures in `bootstrap/standard.api` and generators in the Makefile, `bootstrap/synchronous.rs` and `tools/build_portable_sdk.py` in step. Register every new guide in `docs/api.md` and `tools/docs_guides.py`.

Run `python3 tests/ordered_collections.py` for 400 generated operations and `python3 tests/graph.py` for independent results on all 512 directed three-node graphs. `python3 tests/graph_analysis.py` enumerates all simple paths, cycles and two-colorings on those graphs, then checks a 4,097-node chain. Each suite runs its native manual examples.

In `core/graph.rv`, `reachable` includes zero steps. Transitive `closure` requires positive length, so self-edges denote cycles. DAG reduction searches only from branched vertices, avoiding quadratic storage on chains. Keep traversal iterative and preserve key order for ties. `tests/lantern_component.py` checks the installed WebAssembly runtime.

## Streaming file operations

`core/io.rv` runs native line, JSON Lines and chunk folds. Count lines from one and byte offsets from zero at the current cursor. Stop on an error before requesting another value. Reuse `io_stream.rs::bounded_line` for `fs.lines` and direct reads. A retained reader discards an oversized record through its delimiter to allow recovery. A producer that ends on error can stop immediately.

`stdlib/modules/io_handle.rs` separates owners from weak scoped copies. The lifetime token prevents starting more operations during cleanup. Only the owner can close or publish. Keep locks on workers, outside callbacks. See `tests/io_scopes.py` for escaped handles, cancellation from Rust, copy boundaries and the native reference programs. Also run `tests/streams.py` and `tests/file_streams.py`. File APIs remain native.

## Typed CSV

`csv struct` shares JSON serialization and adds an ordered column schema generated by `bootstrap/parser.rs`. `stdlib/modules/csv_typed.rs` restricts each cell to one scalar or optional scalar, checks the actual header and reports one-based record numbers, including the header. Empty optional strings decode as absent. In-memory operations also build in `web/lib.rs`. Keep file and index operations in `csv_stream.rs`. A change of record type or a raw write to a typed stream must retire every writer alias before a file can be committed.

Run `python3 tests/csv_typed.py` for schema and file behavior, the three reference programs and a 512-row Python comparison. `python3 tests/data.py` covers the existing raw streams. `tests/lantern_component.py` checks compiled WebAssembly output.

## Typed JSON and streaming

`stdlib/modules/json.rs` includes `json_typed.rs` and `json_stream.rs` for both native and compiled WebAssembly. Keep the exact `serde_path_to_error` version in `stdlib/modules/Cargo.toml` and `web/Cargo.toml`, both locks and the source mirror. Always check for trailing text on single-value reads. Open streams must wait when a chunk ends in a number. Cursors share input and retain their own byte offsets.

Run `python3 tests/json_stream.py` after `make compiler build/rustv2`. `tests/lantern_component.py` runs the same program with the installed WebAssembly runtime. `tests/library_reference.py` runs examples extracted by heading from the native reference. `docs/highlight.js` resolves the example links, including `::<...>` calls.

## Option and result aggregation

Keep the call arities and callback slots in `bootstrap/operations.rs` aligned with `stdlib/modules/option.rs`, `stdlib/modules/result.rs` and `playground/standard.js`. The synchronous host rewrites the same Rust sources. `result.zip` and `result.zip_with` choose the leftmost error even with typed errors. `collect` stops at the first missing item or error, while `partition` preserves order on both sides. Empty outputs still carry element types for browser equality checks. Run `python3 tests/outcomes.py` and `node tests/generic_bounds.cjs`.

## Floating-point classification

`math.is_nan`, `math.is_nan64`, `math.is_infinite` and `math.is_infinite64` are scalar operations available to standalone native libraries. Keep them above the hosted math boundary in `stdlib/modules/math.rs`. The importer maps methods in `tools/rust-import/src/numeric.rs`. Check `tests/rust_import_numeric.py` against rustc and `tests/synchronous.py` with Clippy. In shared RustV helpers use the NaN predicate for a bound that may be infinite. Comparing a value with itself triggers `clippy::eq_op` on a direct read.

## Embedded byte buffers

[The synchronous backend](../bootstrap/synchronous.rs) includes
`stdlib/modules/bytes.rs`, its iterator and run modules only on a bytes
import. Embedded hosts need no Cargo dependencies. The compiler uses
[standalone search](../bootstrap/byte_search.rs) for the operations that
call memchr in runtime builds. Preserve empty-needle offsets, overlapping
matches and linear work for long delimiters. Keep compiler inputs in
`Makefile` current when editing the inlined sources.

Run `make build/rustv2 && python3 tests/synchronous.py` for Rust 2018,
2021 and 2024 callbacks and `python3 tests/portable_host.py SDK` for a
portable kit. The latter needs both rebuilt drivers. Installed runtime
libraries can be reused.

## Bounded directory reads

[directory_reader](../stdlib/packages/directory_reader/lib.rs) provides
a worker-backed cursor. Reads advance the shared iterator by a bounded
number of observations in filesystem order. End of stream closes the
iterator. `next_paths` uses that cursor without querying child metadata,
so a name filter only has to inspect selected entries. `open_if_present`
preserves errors other than a missing directory. Regular file reads
derive age and byte count from the open handle, with a one-byte probe
to detect growth. The
[guide](../docs/api/directory_reader.md) describes the limits of these
observations. Run the native package tests and
`python3 tests/extend_portable_sdk.py SDK --package directory_reader`
on a compatible kit without this binding. Both drivers compile
`tests/directory_reader.rv` for each pack. Native probes include future
timestamps and, on Unix, symbolic links and a FIFO. Package tests cover
concurrent callers and native paths with non-UTF-8 bytes. In the
`check-standard` recipe, keep the shell loop variable as `$$stage` so
Make passes it through to each compiler command.

## File metadata

[The native package](../stdlib/packages/file_metadata/lib.rs) inspects a
single path on a worker. Preserve the final symlink, distinguish missing
entries from errors and count whole elapsed seconds only for known
non-future modification times. Keep all timestamp conversions checked.
[The guide](../docs/api/file_metadata.md) includes `inspect.rv`. Run it with
`rustv run inspect.rv -- notes.txt` before and after renaming the file.
With no argument it inspects the current directory.

Use `cargo test --locked --offline --config build/vendor.toml --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p file_metadata` for the
native fixtures and `tests/file_metadata.rv` for compiler integration.
The release package reuses precompiled chrono and rustv_std. Run
`python3 tests/extend_portable_sdk.py SDK --package file_metadata` with a
kit missing that package to verify offline extension, including 0.0.2.
Both the extension test and `python3 tests/portable_sdk.py SDK` exercise
all four fields with known and future timestamps, a missing path and,
on POSIX hosts, a dangling symlink.

## Linux clock state

The [clock package](../stdlib/packages/clock_metrics/lib.rs) uses one
zero-initialized `adjtimex` query on Linux GNU and musl. Keep the API
read-only and preserve `TIME_ERROR` as an observed state. A failed or
unsupported query returns no value. [The guide](../docs/api/clock_metrics.md)
explains the limits of this evidence.

With the vendor mirror ready, run `cargo test --locked --offline --config build/vendor.toml --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p clock_metrics`.
The status matrix runs on every host. Both portable drivers should
compile `tests/clock_metrics.rv`. A Linux run exercises the kernel.
The binding uses a single direct dependency on all platforms so the
[extension tool](../tools/extend_portable_sdk.py) can reuse an existing
libc. Run `python3 tests/extend_portable_sdk.py SDK --package clock_metrics`
on a portable kit without the binding to check the hashes, both drivers,
version checks and missing or ambiguous dependencies.

## Processor topology

Use `host_metrics.topology()` for a local machine summary. Each field is optional.
Keep `parallelism()` separate for scheduling within the process's limits.
Linux reads bounded CPU records and counts distinct socket and core pairs only
when the online processor count agrees. macOS uses sysctl. Windows reads
processor core records and the x86-64 brand string where available. No helper
process is started. Check `stdlib/packages/host_metrics/`, the package's
unit tests and `tests/host_metrics.rv` for the data contract.

## Windows performance counters

The [Windows package](../stdlib/packages/windows_metrics/lib.rs) returns
optional local measurements for three independently selected groups.
[Sampling](../stdlib/packages/windows_metrics/sample.rs) shares one interval,
validates counter statuses and limits overlapping calls. The [PDH adapter](../stdlib/packages/windows_metrics/windows.rs)
owns the query and uses fixed English counter paths. See the [package guide](../docs/api/windows_metrics.md)
for units and timeout behavior.

After preparing the vendor mirror, run `cargo test --locked --offline --config build/vendor.toml --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p windows_metrics`
for platform-independent query fixtures and the current host check.
Compile `tests/windows_metrics.rv` with both portable drivers. It covers
all eight group selections and reports how many yielded data. Only a
Windows run exercises the native provider. A host may have every counter
disabled, so the query fixtures check values independently.

## Pressure sources

The [pressure package](../stdlib/packages/pressure_metrics/lib.rs)
keeps system PSI separate from the current process's group and retains
kernel text, including large counters and local `max` limits.
[Scope selection](../stdlib/packages/pressure_metrics/scope.rs) checks
both sides of a sample for membership changes. The native reader only
uses fixed files and directory-relative reads on verified filesystems.
See [the guide](../docs/api/pressure_metrics.md) for selection flags.

Run `cargo test --locked --offline --config build/vendor.toml --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p pressure_metrics`
after preparing the vendor mirror. The group and mount fixtures run on
any host. Build `tests/pressure_metrics.rv` with both portable drivers
and run it on the matching host for the SDK contract.
The direct libc and `rustv_std` dependencies allow offline extension
of compatible current and 0.0.2 kits. Run
`python3 tests/extend_portable_sdk.py SDK --package pressure_metrics`
with a kit that lacks the binding. Add `--package clock_metrics` to the
same command to check both bindings in one upgrade, including manifest
order and the original kit's digests. No new package features are selected.

## SDK package declarations

Place workspace packages under `stdlib/packages/NAME`. Keep the directory,
Cargo package and library names identical. The [package list](../tools/sdk_packages.py)
reads each manifest's `[package.metadata.rustv]`. Set `portable = true`
to allow selection with `--package NAME`. Set `release = true` as well
to include a package in native archives and their manifest checks. Use
`guide = "Text and data"` or another category in `tools/docs_guides.py`
for a public API guide. The full SDK collects all workspace packages.
Run `python3 tests/sdk_package_list.py` and rebuild the manual after
changing the declarations. Check the actual binding on all intended targets.

## Generated tests

`core/test.rv` implements row checks, property trials and reduction for `std test`. Trial `i` always receives `random.int_at(seed, i)`. The first failing reduction wins and the candidate budget prevents cycles. Use returned errors for reporting or reduction. Panics still end a runner process. Check the generated module in `Makefile` and `tools/build_portable_sdk.py`, and the callback arities in `bootstrap/operations.rs`. Run `python3 tests/test_cases.py` to compare all three stages, failure messages and the native reference programs.

## Test fixtures

The native test runner starts each test in its project root. Read
fixtures below `tests/fixtures/` there and in the playground. The browser
uses its attachment map and never requests a path from the host.
Keep UTF-8 failures separate from missing files. The station sign lesson
and the `std test` reference share `docs/tutorials/tests/fixtures/greeting.txt`.
Preserve its five bytes. Run `python3 tests/test_runner.py` and, after
`make docs`, `node tests/browser_fixtures.cjs`.

## Local volume candidates

[The package](../stdlib/packages/volume_metrics/lib.rs) returns native paths
for the existing `space_with_timeout` call. Enumeration runs on the SDK worker
pool and never probes capacity. Linux reuses the mount table parser in
`bootstrap/system.rs`. macOS uses the cached local mount table. Windows
selects fixed and RAM drives without opening removable media. Keep the
filter flag when excluding paths so callers can distinguish a subset from
the full table. See [the public contract](../docs/api/volume_metrics.md).

Test with `cargo test --locked --offline --config build/vendor.toml --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p volume_metrics`.
Check `tests/volume_metrics.rv` with both installed SDK drivers for each
target, then run the native build. `tests/portable_sdk.py` includes this
check whenever the package is installed.

## ZIP output

[zip_writer](../stdlib/packages/zip_writer/lib.rs) uses zip 9.4.1 with
`deflate-flate2` and the Rust backend shared with gzip. Its
[portable test](../tests/zip_writer.py) checks timestamp, byte contents,
member order, CRC, file mode and compression using Python. Set the ZIP
creator system explicitly. Its default changes the central directory
between Linux and Windows for otherwise identical buffers. The unit tests
exercise inclusive limits, empty entries and invalid paths. Keep its
dependency in the locked mirror. The 0.0.2 SDK has no precompiled zip
crate, so this package requires a new kit.

## Collections

In `core/collections.rv` update the owned deque fields directly. Copying one side to a local before a write can force a full list copy. Split an empty end's opposite stack before reversing it, trim a history in bulk and rotate by moving one suffix. Use `python3 tests/queue_storage.py` to count application-level clones with a synchronous host and check every split of deques up to length 24 against vectors. A saved queue must still be independent.

The map operations in `core/collections.rv` use RustV comprehensions, typed callbacks and local propagation. `bootstrap/operations.rs` registers every public constructor and function in this module. Calls with callbacks keep boxed futures so a callback can recurse. Keep the list in sync with the RustV declarations. The browser executes the same code through the helper library. `python3 tests/queue_values.py` checks all stages, synchronous hosts, reference dictionaries and API output. Run `node tests/map_operations.cjs` for callback scope and failure cases. `tests/value_calls.py` checks the lowering of callback and value-only calls.

`core/collections.rv` also defines `entries`, `from_entries` and `try_from_entries`. Key order follows the map's total ordering. The checked constructor reports the index of the first duplicate. `stdlib/modules/seq.rs` and `playground/seq.js` implement the list operations (`zip`, `zip_exact`, `unzip` and `enumerate`). The API index converts native tuple types in `tools/docs_api.py`. Verify nested tuple keys, unequal lengths, empty lists and snapshot isolation with `python3 tests/queue_values.py` and `node tests/tuples.cjs` after `make compiler build/rustv2 docs`.

`core/collections.rv` implements deques and priority queues for native, synchronous and browser programs. The front stack is reversed. Rebalance when a requested end is empty. Priority groups use an ordered map with one deque per priority so ties stay in arrival order. Run `python3 tests/queue_values.py` to compare with Python's deque and stable sort and compile a synchronous Rust host. Keep the map key operations in `bootstrap/maps.rs` and `playground/standard.js` in sync.

The playground parses a bundled library with its own prefix in `playground/worker.js`. Type annotations keep this prefix when a generic record crosses into an application. The same-named records in `tests/collections.rv` exercise the distinction.

`collections.remember` and `rotate` also run in synchronous hosts. `seq.partition` and `zip_longest` take callbacks registered in `bootstrap/operations.rs` and `playground/seq.js`. Keep `text.iter_trimmed_lines` lazy and reusable in `text_segments.rs` and `playground/segments.js`. Test `tests/sequence_tools.rv` with `python3 tests/queue_values.py` and `tests/docs_worker.cjs`.

## Typed JSON

Native and compiled web builds share [json.rs](../stdlib/modules/json.rs) and the map visitor. The web runtime also exports Serde for derives. In the playground, [json_input.rs](../playground/json_input.rs) keeps integer spellings and duplicate keys across the JavaScript bridge. The interpreter passes the expected type from annotated bindings, function returns, arguments and branches to [json.js](../playground/json.js). An untyped decode needs a concrete destination. Run `node tests/typed_json.cjs build/lantern-local` after rebuilding the manual and engine SDK. The plain command checks the playground alone.

## Saves and desktop integration

`stdlib/modules/storage.rs` serializes named text values. On native systems a per-namespace lock covers reading, comparing a score and atomically publishing the result. Use an absolute `RUSTV_STORAGE_DIR` in tests. Frame captures, recordings, replays and the editor have temporary storage. A standalone page reads just its own snapshot and publishes changes after successful frames. The worker and compiled game share the same validator. Avoid silently replacing damaged data or a newer save from another tab.

Run `python3 tests/storage.py` for the three native stages. `tests/game_storage.cjs` exercises the two workers. `tests/storage_player.cjs` checks both export modes in actual browsers as part of `python3 tests/web_target.py build/lantern-local --browser --compare-playground`.

For versioned JSON, preserve raw numbers. Recheck the old slot under the namespace lock before replacing it. A higher version, bad envelope or invalid new JSON must leave the old slot intact. The version covers the schema chosen by the application. Ordinary text slots have no version. `tests/versioned_storage.rv` runs through `tests/storage.py` and `tests/typed_json.cjs`.

On Windows, inheriting the directory's permissions alone can leave a file
owned by the Administrators group. Use `with_attributes` at creation in
`private_state_windows.rs` for the directory, lock and temporary data file.
Keep the owner, permissions and reparse checks on existing files. The
installed SDK tests check the resulting owner and protected DACL on each
Windows host after concurrent saves. Use the built-in .NET Framework file
and directory APIs from `powershell.exe`. On the ARM64 runner the `Get-Acl`
module could not load in that shell.

Both Windows SDK profiles use `windows_private.rs` for ownership checks.
Only `full` includes `vault.rs` and its `protect` helper. Keep the vault
function and its cryptography imports under the same feature flag. In
`io_writer.rs` only Unix syncs the destination directory after publishing.

`stdlib/modules/system.rs` uses fixed desktop helpers and bounded text. `python3 tests/desktop_actions.py` passes invalid input before invoking a desktop helper and tests Linux calls with a temporary PATH. Keep automated tests isolated from the user's clipboard and notifications.

## Sound and images

`core/pcm.rv` implements an iterative radix-2 transform. The forward FFT keeps all complex bins. `pcm.spectrum` combines the two sides except at DC and Nyquist. The spectrogram uses a periodic Hann window with gain compensation. Run `python3 tests/frequency.py` to check the inverse and compare with the direct Fourier definition on nine input sizes.

The native, compiled web and playground paths share `stdlib/modules/raster_filters.rs`. Blur and pixelation sum color times alpha before dividing, so transparent pixels cannot tint a visible neighbor. The blur stores one accumulator per column. Run `python3 tests/raster_filters.py` for independent reference calculations, including narrow images and radii wider than the image.

## Cryptography

`stdlib/modules/crypto.rs` calls the AWS-LC provider already used by native TLS. `crypto.seal` asks the provider to generate the nonce. The ciphertext with its appended tag works with `crypto.open` and the existing `encoding.open_aes256_gcm` spelling. `python3 tests/crypto.py` runs fixed independent test inputs on each compiler stage and optionally checks fresh output with the Python `cryptography` package. Keep secrets out of examples, logs and fixtures.

## Networking

`emit-sync` embeds only `url.ip` and `url.Ip` from `stdlib/modules/ip.rs`. The same numeric parser and octet representation work in a Rust host without the URL crate. Keep `bootstrap/synchronous.rs`, the restricted calls and type checks in `bootstrap/parser.rs`, the compiler inputs in `Makefile` and the [import table](../docs/embedded.md#scope) in sync. Regular programs still use the full URL module. Run `python3 tests/synchronous_ip.py` and `python3 tests/module_targets.py` with all three stages built.

`stdlib/modules/http_client.rs` adds reusable requests and a native connection pool. Each response holds an active permit until the body ends, fails, closes or drops. After a frame, `response.content_length()` gives the remaining length, when known. Release the permit at zero. The caller’s byte limit can reach zero before an unknown-length body ends. Check HTTP/1.1 reuse by counting requests per connection at the peer because a pool can choose any idle connection. Keep bytes in the shared cursor until the read completes so a cancelled reader cannot silently consume part of a body. Wake the reader before locking the cursor in `http.close`. Run `python3 tests/http_client.py` for HTTP/1.1 reuse, bounded reads, delayed bodies, JSON and the three reference examples against loopback.

`stdlib/modules/net.rs` owns native sockets. Each shared handle stores an optional endpoint in a Tokio watch channel so explicit close wakes outstanding waits. Writes on a byte stream close on failure or timeout, since partial writes cannot be rolled back. `net_websocket.rs` uses the locked tungstenite decoder with a 4 MiB message limit. TLS clients use the SDK's rustls provider and WebPKI roots. The plain server example is for loopback. Run `python3 tests/net.py` for local transport, WebSocket and guide coverage.

The TCP read half owns a queue of incomplete bytes. Drain only when an exact read or a length-prefixed message is complete. A raw read consumes the queue first. `tests/net.rv` interrupts headers and payloads and retries the same stream.

## Files

[`core/streams.rv`](../core/streams.rv) defines native `Reader` and `Writer` traits and the file, memory and buffered implementations. Readers return the next state with each chunk. A short read leaves the pipeline open. An empty chunk ends it. `pump` preserves prefetched bytes and queued writes across limits. `transfer` flushes to the underlying writer. The caller retains responsibility for `io.commit` or `io.discard`. File handles share state even in a memory snapshot. Run `python3 tests/stream_traits.py` for custom implementations, copies, error paths and the [reference](../docs/api/streams.md).

`stdlib/modules/fs_directory.rs` shares the no-overwrite directory rename with Git checkout. A temporary handle checks directory identity before cleanup. Keep the handle alive for as long as its path is in use. `fs_copy.rs` rejects links, streams regular files with a stamp check and counts every descendant and byte before publishing. `same-file` and `walkdir` were already in the locked SDK. Source trees need to stay stable for a consistent snapshot.

`staged_text.rs` takes an optimistic snapshot before invoking the `fs.update_text` callback. A process-local commit lock covers the final check and publication for staged writes. Use external coordination for other writers. The callback must run outside that lock. `AsyncFnOnce` also permits captured closures inside submitted jobs. The operation checks both the original stamp and its bytes. On Unix a directory sync can fail after publication.

Run `python3 tests/file_ops.py` for competing edits, native names, exchanged temporary directories, bounds, link and special file rejection, and reference examples. `python3 tests/standard.py` exercises the original staged publication API.

`fs.read_text_bounded` decodes the owned buffer from a regular file after the same one-byte limit probe as `read_regular_bounded`. `stdlib/modules/file_stream.rs` uses the shared `io.Reader` and a bounded task queue. The producer waits for space outside the blocking worker. Bad input sends a final error before closing. `stdlib/modules/watch.rs` shares one notification queue between `watch_change` (coalesced) and `watch_next` (one event). If detail is lost the consumer gets a rescan request. Run `python3 tests/file_streams.py` and `python3 tests/streams.py`.

## Tasks

`stdlib/modules/task_pool.rs` runs a fixed set of scheduler tasks with one pending queue slot per worker. Register an idle worker's wakeup before looking at the queue and release it before running a job. Under the queue lock check shutdown and the scope seal before committing an index. On failure, signal cancellation and remove waiting siblings. Drop user futures outside the lock. The owner drains child guards before returning an ordinary success or error. Dropping the owner signals cancellation. A worker cannot wait on or submit to the same pool.

`core/parallel.rv` batches a lazy input with `iter.split_at` and a scope per batch. A failed batch emits one error and ends the stream. Tails capture completed results so abandoned iterations leave no background jobs. Selection can consume more than one batch to find a match. Pairwise reduction needs a finite input. Run `python3 tests/task_channels.py` and `python3 tests/parallel.py` on the SDK. The `tests/task_pool.rs` recipe in the Makefile checks reuse by task ID, bounded submission, drop, concurrent close, panics and sibling cancellation with barriers and notifications.

`stdlib/prelude.rs` returns a guarded handle for every `spawn`. Keep the guard through the join in `stdlib/executor.rs`. Dropping a bare Tokio handle would detach the child. `tests/task_scope.rv` verifies shutdown by waiting for all senders to drop, both in the parent body and during the implicit join. It also checks that an early return still joins children. The task channel test runs this on every stage with normal and single-CPU scheduling where available.

`stdlib/modules/task_jobs.rs` bounds map concurrency using a join set and records output indices independently of completion order. A group has one active consumer. Never wait for that consumer before cancelling its jobs. `task.retry` and `retry_until` borrow mutable callbacks sequentially. Spawned callbacks use `ClosureMode::Job` in `bootstrap/parser.rs` and snapshot local state. Update the task arities in `bootstrap/operations.rs` alongside these signatures.

`tests/task_jobs.rv` exercises order, failures, cancellation, backoff and closure captures, including a job that depends on a later submission. Run `python3 tests/task_channels.py` for the fixture, invalid calls and reference examples.

`stdlib/modules/task_channels.rs` backs the text and typed RustV APIs with one bounded queue implementation. Unparameterized handles default to text for compatibility. Selection polls receives in one task and stops after the first message, since separate consumers could remove messages from losing queues. Closing first signals the task holding the receive lock so an idle reader can finish. Cancellation is sticky and cooperative. Child tokens observe ancestors directly, without background tasks or a list of children. `send_timeout` distinguishes a full queue from a closed one and never retries in the background. Run `python3 tests/task_channels.py` after `make compiler build/rustv2`.

## Hashable keys

`hash` implies equality, independently of `ord`. `integer` implies both. Keep `compiler/{constraints,obligations,parameters}.rv` and their seed paths in sync. `bootstrap/pure.rs` uses one process-local seed so calls on equal values agree. Cross-target tests must compare lookup results or equality, never a literal hash code. Run `python3 tests/hash_keys.py` for nested, generic, recursive and imported keys.

`HashMap` and `HashSet` in `core/collections.rv` use separate chaining with one-based links, zero for the end, and insertion-ordered optional rows. Rebuild from live pairs across processes. The 75% fullness threshold counts vacant rows, rebuilding below half full to amortize churn. Preserve transfers in `table = hash_put(table, key, ())` and final projections when editing the compiler. Run `python3 tests/hash_tables.py` for forced collisions, removal at each link, shrinking, snapshot isolation and an independent dictionary oracle.
