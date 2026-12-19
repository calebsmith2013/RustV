# RustV changelog

## Unreleased — after 0.0.9

### Added

- Use `--sdk-root` and `--target` with native dependency packs to select an [installed prebuilt target](docs/native-projects.md#reuse-compiled-dependencies) or a matching [target export](docs/portable-sdk.md#export-prebuilt-targets). When using an export the receiving kit needs only its host toolchain. The new `build --subset` option lets you compile selected applications using a larger pack. Headless selections can omit unused graphical SDKs. On kits with unit test support, a test consumer can select the same subset.

- Keep native dependency packs across RustV library-only updates.
  A saved target manifest lets the driver check that native compiler,
  standard library and runtime inputs still match. Use a fresh output
  directory with the updated target.

- Windows GNU targets built with `--prebuilt-runtime --embed-cargo` now include a resource compiler. A [native project](docs/native-projects.md) using one of these targets can embed icons, versions and manifests without a separate MinGW installation. Set `RC` for resource scripts that require a system SDK or other compiler options.

- Prebuilt Windows GNU targets now include a fallback for `nanosleep64` in libraries compiled with newer MinGW headers. Rebuild and re-export older Windows targets to use it.

- Native Windows GNU packs can generate import libraries for `raw-dylib`
  links with the embedded linker, including in paths containing spaces.
  Rebuild the platform with `--prebuilt-runtime --embed-cargo` to include
  the import adapter.

- Native pack commands now pick the kit’s matching prebuilt cross runtime
  for `--bundled --target TRIPLE`. A Linux cross-build on macOS used to
  pass GNU linker options to Apple's linker without an explicit `--sdk-root`.
  Use a fresh output directory when switching from a system linker.

### Changed

### Fixed

## [0.0.9](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.9) — 2026-12-18

### Security

- The Unix installer ignores curl's user configuration and inherited tar options when downloading and extracting release files, preserving its HTTPS and TLS checks and preventing extraction options from changing the install.
- Updated the XML parser, Arrow and Parquet libraries, Zstandard bindings, and Gitbox compatibility dependencies to versions addressing published RustSec advisories. The bundled Lantern engine also uses a patched JSON dependency. PNG and EXR updates remove the unmaintained Adler crate. Update your SDK and rebuild affected programs; Parquet files now identify the newer writer version.
- The full Linux SDK refreshes and upgrades its Debian runtime when built, instead of reusing cached packages with available security updates.

### Changed

- Portable SDK builds use Rust and Cargo 1.100.1.

### Fixed

- Optimized portable macOS builds can find the bundled LLVM library when stripping debug information.

## [0.0.8](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.8) — 2026-12-18

### Security

- The identifier generator now uses `cuid` 2.0.4, removing the dependency on [`failure`](https://rustsec.org/advisories/RUSTSEC-2019-0036.html). Existing calls to `ids.cuid1()?` and `ids.cuid2()` keep their return types.
- Native and browser QR readers now use `rqrr` 0.11.0 and [`lru` 0.18.5](https://rustsec.org/advisories/RUSTSEC-2026-0002.html). Update your SDK and rebuild programs that use these libraries. The offline source mirror includes the new versions.

### Added

- Run [`rustv1 project prepare` and `project build --pack`](docs/native-projects.md#reuse-compiled-dependencies) to reuse precompiled libraries, build dependencies and host proc macros with an empty Cargo home. Use a separate preparation cache to share dependencies across multiple packs. Local build scripts retain direct dependency settings, Windows import libraries, archives, headers and JSON file lists when the pack moves. Native system search paths can move with the target's pkg-config sysroot. Repeat builds can reuse verified files on filesystems with precise POSIX change times. The `--bundled` option selects Cargo and Rust by absolute path on all hosts and finds LLVM for debug symbol stripping on macOS.

### Changed

- The [Zig setup adapters](docs/portable-sdk.md) now select a matching archive indexer for target C libraries. This prevents the host's `ranlib` from rewriting a Linux archive in Apple format during cross-compilation. Packs that link with Zig retain the compiler, archiver and indexer adapters when moved.

- [Native project conversion](docs/native-projects.md#import-and-verify) can translate independent modules concurrently, with up to four workers by default. Set `RUSTV_PROJECT_JOBS=1` for serial conversion. Imports reuse parsed syntax for unchanged text during the round-trip check. Failed modules retain path-ordered diagnostics.

### Fixed

- Reading a byte from a list of text values now compiles on Rust 1.94, including when building the RustV scanner from source. The generated read still borrows the selected string.

- Short Cargo diagnostics now point to the original RustV lines when the temporary project directory is reached through a symlink, including the macOS system temporary folder.

## [0.0.7](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.7) — 2026-12-18

This release includes the 0.0.5 and 0.0.6 development snapshots documented below. When upgrading from 0.0.4, review the language changes in all three sections and install a matching Lantern component if you use native windows or compiled WebAssembly.

### Added

- [API guide checks](docs/README.md#maintain-the-guides) can compare generated modules, host callbacks, C headers and slice bindings across all three compiler stages. Use `python3 tests/docs_api.py --from-source --stages` to include full type checks for SDK and Rust imports.

- Cross-target checks now compare fixed-width arithmetic, hashed collection order, bit sets, rings, binary reads and error propagation with an independent model. A streaming decoder feeds fixed-size records through a generic trait into a hash map and checks captured values on both exit paths. A failing program also checks deferred cleanup and how each target reports the error.

- Use `task.pool` to reuse native workers across calls. `task.scope` accepts bounded submissions through `task.fork`, returns values in submission order and stops siblings on failure. New `std parallel` operators map and filter lazy inputs in pool-sized batches, visit fallible items and reduce adjacent pairs in order.

- Native `std streams` exposes RustV `Reader` and `Writer` traits, memory and file adapters, buffering, exact reads and resumable transfers. Implement either trait on a local record. `io.flush` sends pending bytes through while leaving staged files open for an explicit commit.

- [`std algorithms`](docs/api/algorithms.md) adds key-based binary search, overlapping pattern matches, stable radix sorting, rank selection and checked counts. Combinations, permutations, products and subsets can be consumed lazily with `std iter`.

- Shared [UTF-8 views](docs/api/text.md#share-a-slice-of-text) and [text builders](docs/api/text.md#reuse-a-text-builder) support checked subranges and snapshot-preserving edits. `std unicode` adds [UTF-16 conversion](docs/api/unicode.md#convert-utf-16-positions) and shared slices for words, graphemes and column fitting.

- [Typed layouts](docs/api/binary.md#describe-a-fixed-record) in `std binary` compose integers, floats and byte fields into lists, tuples and application records. Incremental decoders accept arbitrary chunk boundaries and preserve completed values and absolute error offsets.

- New [`std numeric`](docs/api/numeric.md) provides double-precision complex arithmetic, polynomial operations and root finding, fixed quadrature rules and adaptive Simpson integration with an evaluation limit. RustV library callbacks declared `mut fn` can record state across samples.

- [Hash maps and sets](docs/api/collections.md#keep-keys-in-insertion-order) in `std collections` preserve insertion order, handle collisions by equality, and automatically reclaim vacant rows. Keys can be generic records or enums with `hash`.

- The [`hash` bound](docs/language.md#hashable-keys) and `hash struct` or `hash enum` enable equality and process-local `hash_code` on structural keys. `hash` is now reserved as a trait name. Rename a custom trait of that name before upgrading.

- Ring buffers and packed bitsets in [`std collections`](docs/api/collections.md#keep-the-newest-samples) support bounded history, resize, eviction, checked flag updates and word-wide set operations. Saved snapshots preserve their previous contents.

- Closure parameters can take explicit or partial types like `|row: Row, cell: Cell<_>|`. Later calls can infer record fields and method receivers inside stored closures and nested generic callbacks. Native and standalone output use the same inferred inputs as the source checker.

- `defer` schedules an expression or block on normal scope exit, including early returns, loop transfers and `?`. Values are captured at registration. Native cleanup can suspend and join spawned tasks.

- Traits can declare [associated types](docs/language.md#associated-types) with bounds. Use `Self::Item` in methods, `T::Item` in generic code and `Source<Item = text>` to constrain a call.

- Generic traits accept type arguments in implementations and bounds. RustV checks method signatures after substitution and infers output types through nested generic calls, including default methods.

- Generic functions, methods, records, enums and implementations accept trailing `where` clauses. Bounds combine with inline declarations and participate in editor method lookup.

- Fixed-size `array<T, N>` values support constant lengths, repeated and explicit literals, iteration, checked indexed writes and nested arrays. Use `array_len`, `array_get` and `array_to_list` for inspection, optional reads and growable copies. Explicit calls and function values accept a constant length or `_` as their second argument, as in `array_len::<u8, 4>`. The [sensor example](examples/sensor_peaks.rv) compares signed and unsigned readings with one generic method.

- [Fixed-width integers](docs/language.md#fixed-width-integers) include `u8`, `u16`, `u32`, `i8`, `i16` and `i32`. Use suffixes such as `255u8` or `-2i16` in constants, ranges and patterns. Shifts and bit formatting use the operand width. Checked conversions such as [`to_u8`](docs/api/core.md#convert-fixed-width-integers) return an option. Generic integer math and C exports support each width.

- The [source checker](docs/toolchain.md#read-source-diagnostics-as-json) recovers from independent statement errors within and across functions. It suggests a missing initializer, a mutable declaration or a statement terminator. The editor and `rustv fix` can insert a missing semicolon before a new statement.

- [Compiler profiling](docs/toolchain.md#profile-translation) and [native program benchmarks](docs/toolchain.md#measure-heap-use-in-native-programs) report allocations, total allocated bytes and peak live bytes. Compare drivers on the same inputs and keep DHAT reports for individual allocation sites. Linux hosts with access to `perf` can also measure user instructions. Both tools reject partial or duplicate counts. Translation benchmarks require fresh output for every sample. `tools/compare_frontend.py` checks input and output hashes across runs and summarizes timing ranges, profiles and editor latency. [Save an editor workload](docs/toolchain.md#replay-editor-changes) with `tools/bench_edits.py --emit-stream` to profile the same requests across compilers.

### Changed

- A trait with a direct or inherited `send` bound guarantees that its native methods can move between threads while suspended. This allows stored closures to call them through a generic receiver. If an implementation holds a non-sendable generic argument across a call, add `send` to that argument's type bound or finish using it before the call.

- The release overview and capabilities guide link to the new language and library features. The [Linux benchmarks](PROJECT-CONTEXT/development.md#measurements-against-006) measured 31.43% less combined frontend time and 50.03% fewer compiler allocations across four workloads against the untagged 0.0.6 snapshot. Editor diagnostics arrived within 41 ms for all 468 measured edits.

- Portable SDK installation tests now run the native cross-target model and cleanup error check from outside the source tree. [All six hosts](https://github.com/ktheindifferent/RustV/actions/runs/49796226891) passed the offline upgrade from 0.0.4 and matched the expected output of 71 programs on native and compiled WebAssembly targets.

- Type checking now shares one table of type arguments between RustV and the compiler driver. Common signatures use stack storage while resolving their children, reducing allocations for generic calls and long chains of inferred variables.

- RustV now emits both single and chained operators into one reusable output buffer. Statement parsing avoids extra token copies. The scanner checks ASCII punctuation directly and stores each token span in two words, reducing temporary memory use.

- The frontend benchmark interleaves all workloads in each round, rotates the driver order per case and checks each translation against its own warmup. This makes repeated comparisons less sensitive to changes in CPU speed.

- Expression parsing borrows names and numeric tokens, reuses local binding lookups and passes the decoded operator to RustV for precedence. This removes temporary text allocations from the checking and translation paths.

- The compiler can reuse an owned collection in updates with `()` arguments and transfer a record field on its final read in a returned call. Repeated reads, captured values and conditional exits keep their snapshots.

- Typed calls avoid a fallible conversion when an integer input’s entire range fits the destination. The prelude returns the same option and evaluates the source once. Narrowing, generic conversion and user-defined functions keep their usual behavior.

- Repeated signatures share parameter labels and rendered declarations within a source file. Generic bounds, method receivers, argument slots and diagnostic locations are still checked for each declaration.

- `text_append` can borrow text directly from a separate list with a simple index. It preserves snapshot semantics for shared destinations and effectful index expressions. The compiler uses this when emitting expressions.

- Native and standalone compilation fold unsigned integer and boolean expressions after checking their types. They preserve operand widths, masked shifts, error cases, evaluation order and calls with side effects. Long infix expressions use an iterative instruction schedule.

- Functions with matching parameter and result declarations share immutable type information. Related diagnostics still point to each called function.

- The compiler shares local names and type information across nested scopes. Flat generic aliases and shallow type checks take a shorter path while recursive and shared types keep their expansion limits.

- Parsing repeated function signatures reuses syntax within one file. The scanner collects tokens in local storage, and comparisons such as `items[i] == name` avoid copying the name when both operands are simple reads.

- The checker and emitter share [typed instructions](PROJECT-CONTEXT/architecture.md#typed-instructions) for operators and writes. Local assignments avoid temporary expression strings and preserve snapshots when values are shared.

- [Incremental checks](docs/toolchain.md#watch-for-changes) in the editor and `rustv watch check --fast` follow direct and indirect references to top-level functions, constant values and type aliases, including fixed array lengths imported across files. Unrelated bodies can stay cached after a rename or a change to a parameter, result, visibility or default argument. The checker indexes identifiers once per file revision and ignores matches in comments and literal text. The editor checks an isolated edit after 8 ms, coalesces bursts and counts time already spent waiting on a previous check.

- The compiler, project tool and one-line installers now use 0.0.7. The [offline installation instructions](README.md#install-rustv-offline) link to the matching SDKs and checksums.

### Fixed

- The [HTTP example](examples/server.rv) uses `sdk local_http`, included in the portable kits. Use the printed loopback URL in place of the prototype's fixed port 8080. The server exits after one GET or HEAD request. The [byte viewer](examples/byte_view.rv) now rejects lengths outside 1–256 with status 2 before opening a file or consuming input.

- Linux SDK builds use a stable source path for the generated Lantern interface. Rebuilding the interface in a new temporary directory preserves its library and metadata checksums in `sdk.version`.

- `rustv check --fast` now reports `mut` in a type position, including nested callback types and explicit type arguments. A leading `mut` still marks a writable parameter or callback.

- The [Linux SDK checker](docs/README.md#run-lessons-from-an-installation) stages each program’s declared assets in a fresh project directory. The station-sign example can read its greeting fixture during `--all-lessons` and the default package check.

- The offline manual tests check exactly which `option` and `result` calls the interpreter can run and exercise explicit generic calls there. The [stored function](docs/language.md#function-values) check runs on native, synchronous and compiled WebAssembly targets, which support saving a generic function for later use.

- `numeric.quadratic` keeps finite roots when an intermediate ratio would overflow. Near a repeated root it distinguishes real and complex pairs even when the products in the discriminant round to the same value.

- The [language guide](docs/language.md) uses a valid function name in the `where` example and type-first parameters in the associated type example. `make check-language` now checks complete guide programs across all stages and compares native output with the guide.

- Checks and editor fixes recognize missing semicolons before `defer`, `spawn`, `loop`, `break` and `continue`. A completed loop or cleanup block no longer hides independent errors after a broken initializer.

- The standalone symbol index check now includes its generic header parser and covers nested function types in a qualified trait implementation, including incomplete headers.

- Constructors such as `streams.Memory(offset: 1, data: bytes)` accept the parameter names from the API reference and evaluate arguments in written order. The generated signature tests cover stream bounds, array lengths and calls with reordered arguments.

- The HTML manual builds with the new collection extensions. Their native examples and signatures remain in the reference while the example runner loads the collection operations it supports.

- Unknown types in record constructors, enum variants and matching patterns now produce `E0412` at the type name. The editor offers a replacement when one declared type of the right kind is the closest match.

- The checker rejects method calls on unrelated receivers even when a trait or another record has a matching name. Calls inside an inferred closure use the receiver's visibility, argument types and result type.

- Calling a trait method on a generic record field reached through `?` now preserves the inferred receiver type even when a concrete implementation overrides the default.

- Malformed array lengths produce matching diagnostic spans in all compiler stages. The differential test suite now mutates declaration headers, trait arguments, bounds and array lengths. `make check-bootstrap` also checks distinct accepted cases with the native backend to catch errors shared by all three stages.

- Named scalar constants carry their type into generic calls and record initializers, including calls to `to_int` and `to_i64`.

- The compiler stages agree on unexpected Unicode characters and stop at the offending token in malformed parameter defaults. [Randomized checks](PROJECT-CONTEXT/verification.md#007-development-checks) compared acceptance, diagnostics and source spans across 200,000 cases. The native checker verified each distinct accepted input. Editor tests alternate generated programs and declarations, comparing text and JSON diagnostics with fresh checks after every revision.

## 0.0.6-dev — development snapshot (unreleased)

This series adds standalone source checks, inherited trait methods and 214 calls to the [API catalog](bootstrap/lsp/catalog.api) since the 0.0.5 development snapshot. See [development status](PROJECT-CONTEXT/development.md) for measurements and SDK checks. This snapshot shipped as part of 0.0.7.

### Added

- [Supertraits](docs/language.md#supertraits) let a trait require other traits and built-in bounds. For example, `trait Scored: Priced + ord` gives a generic `T: Scored` the methods of `Priced` and a total order. RustV checks parent implementations, reports inheritance cycles and follows inherited methods in the editor. Quick fixes drop weaker bounds and avoid proposals that would be impossible to satisfy.

- All 56 [sequence operations](docs/api/seq.md) accept explicit and partially inferred type arguments. Use `seq.unique::<int>([])` to type an empty input or store `seq.map::<int, text>`. The compiler checks ordering and equality bounds at the call or reference.

- [Function values](docs/language.md#function-values) can refer to core and standard library functions. Store `int_text`, give `math.saturating_add` a function type, or pass `math.count_ones::<i64>` as a callback. User functions also accept explicit type arguments without a call. A stored function can pass callbacks through grid, iterator and I/O helpers, use one in a loop or forward it to more than one operation.

- [Integer math](docs/api/math.md#choose-an-overflow-policy) adds 20 operations for `int`, `i64` and `T: integer`. Choose saturation or a wrapping result with an overflow flag, divide safely, measure unsigned distance, check shifts, rotate and count bits. Checked and wrapping addition, subtraction, multiplication and `swap_bytes64` also accept both types. These operations work in freestanding libraries.

- Editor [quick fixes](docs/toolchain.md#editor-support) can add or strengthen missing generic bounds on functions, methods and enclosing implementations. Only the current compiler report can offer an edit. The command-line fixer leaves generic declarations unchanged.

- [`rustv --modules`](docs/cli.md#list-available-imports) lists synchronous imports with `--sync`, compiled WebAssembly imports with `--web` and all three target lists with `--json`. Unsupported embedded imports now name the failing module and point to the list.

- [Numeric generic bounds](docs/language.md#generic-constraints) let one function work with integer masks and ranges (`T: integer`), negation (`T: signed`) or decimal precision (`T: float`). These names are now reserved for built-in bounds. Rename any user trait that used one of them.

- [`std binary`](docs/api/binary.md) reads and writes fixed-width integers in either byte order, unsigned LEB128, signed ZigZag integers and length-prefixed records. Bounded sections share the original buffer. Decode errors identify the failing byte offset.

- [Compound bit assignments](docs/language.md#integer-bits-and-precedence) update mutable integers, fields, list elements and individual bytes with `&=`, `|=`, `^=`, `<<=` and `>>=`. Shifts use the low six bits of the count.

- [`text_byte_at(input, index)`](docs/api/core.md#text_byte_at) reads one UTF-8 byte without creating a separate byte buffer. Out-of-range indices return 256, just like `byte_at`. The compiler now uses the same function to classify tokens.

- [Ordered records and enums](docs/language.md#ordered-records-and-enums) support sorting, comparisons, map keys, sets and graph nodes. Use `ord struct` or `ord enum` to compare fields and variants in declaration order. Add `copy` for copyable values. [Grid cells](docs/api/grid.md), map tiles, spans, coverage bands, Lantern grid points and mesh triangles now work as ordered keys. The compiler also checks equality and ordering on imported RustV records.

- [Typed host functions](docs/embedded.md#typed-host-functions) let embedded RustV modules declare a Rust implementation with `host fn`. Fast library checks validate calls before linking. The compiler checks the Rust implementation when the host builds. The statistics module now passes a standalone source check.

- RustV checks [standard and Lantern type names](docs/language.md#library-types) and their argument counts during fast checks. Editor completion lists type parameters, bounds and defaults. Hovering over a type shows its fields even when the constructor has the same name.

- Ten [rolling statistics](docs/api/stats.md#measure-variation-in-a-moving-window) operations in RustV compute bounds, population summaries, spread, medians and percentiles. Numerical statistics run in synchronous hosts, native programs and compiled WebAssembly. CSV byte tables use the native runtime.

- A [RustV, Rust and C comparison](docs/capabilities.md) lists target limits, groups the standard modules by task and compares native instruction counts across five verified workloads. The measurements include the latest list and counter optimizations.

- [`box<T>`](docs/api/core.md#store-one-recursive-child) supports recursive records and enums with a fixed number of children. `box(value)` shares immutable storage and `unbox(link)` returns the contained value. Typed JSON uses the inner representation.

- [`rustv check --fast --json`](docs/toolchain.md#read-source-diagnostics-as-json) returns source ranges, error codes, help and related declarations. The editor links argument errors to the function definition and highlights numeric literals with their original spelling.

- [`rustv types`](docs/toolchain.md#inspect-inferred-types) reports inferred local types as text or JSON without a native build. Editor inlay hints and hover use the same compiler results, including types inferred from later calls and unsaved files.

- [Native workspaces](docs/toolchain.md#work-with-several-packages) run checks, tests and lock updates across packages. Use `--workspace` with `--package NAME` to select a member. `rustv tree` prints local dependencies in text or JSON.

- The new [ranges module](docs/api/ranges.md) provides 34 operations in RustV for half-open spans. Combine selections, find gaps, measure simultaneous use, schedule requests and look up positions in a sparse selection.

- [Scoped readers and writers](docs/api/io.md#publish-validated-output) close on return, expire aliases and discard staged output when a callback fails. The native `io` module adds 22 calls, including bounded records, [typed JSON Lines](docs/api/io.md#stream-typed-json-lines), byte offsets and streaming folds in RustV.

- Use [named arguments](docs/language.md#named-arguments) in standard module calls, including callbacks and explicit generic calls. The compiler evaluates values in written order. Signature help and completion use the library's parameter names.

- [Graph analysis](docs/api/graph.md#schedule-dependencies) adds 23 RustV operations. Schedule independent tasks together, find a concrete cycle, keep the longest dependency chain, remove redundant links and search from several starting points.

- The [option](docs/api/option.md#locate-gaps-in-a-batch) and [result](docs/api/result.md#report-every-invalid-row) modules gain 31 operations in RustV. Track missing values, validate every row with its index, or use [`result.using`](docs/api/result.md#release-a-resource-on-either-outcome) to clean up a resource and keep both errors if the work and cleanup fail.

- [Explicit type arguments](docs/language.md#explicit-type-arguments) now work on generic RustV library functions and constructors such as `graph.directed::<text>([])`. Mixed placeholders use each declaration’s actual parameter order, including iterators with multiple element types. Built-in functions such as `list_first::<int>([])` and `map_get::<text, _>(scores, name)` accept explicit arguments too.

- [Structured errors](docs/api/error.md#follow-an-error-through-a-program) keep a cause chain, codes and locations. `error.trace` adds the RustV file, line and column to a failure. `error.here()` returns the current location. The same operations work in native applications, synchronous modules and compiled WebAssembly.

- [`make bench-native`](docs/toolchain.md#native-execution-speed) compares five optimized RustV, Rust and C workloads with verified outputs and optional measurements from another RustV compiler.

- The [iterator library](docs/api/iter.md#stop-a-pipeline-at-the-first-error) gains 35 operations in RustV. Build streams from successive values, work with overlapping windows, combine unequal inputs and stop at the first typed error. `split_at` returns the prefix and the remaining stream without reading ahead.

- [User-defined iterables](docs/language.md#iterate-over-your-own-types) work in loops and comprehensions. Give a record, enum or trait an `iter(self)` method that returns a collection, view or lazy iterator.

- [`rustv watch check --fast`](docs/toolchain.md#watch-for-changes) and live editor diagnostics reuse unchanged function bodies across edits. A change to the project’s declarations rechecks all callers. Run `rustv check` for additional native diagnostics.

- [Default trait methods](docs/language.md#default-trait-methods) can call required methods and return `Self`. Implementations can inherit or override them. The editor follows inherited methods to their definitions.

- [Associated functions](docs/language.md#associated-functions-and-constructors) let a record or enum define named constructors such as `Player.new("Kal")`. Use `Self.new` within the implementation. Type parameters, defaults, named arguments and visibility follow the same rules as methods.

- [`rustv check --fast`](docs/toolchain.md#check-rustv-without-a-rust-compiler) checks applications and libraries without starting rustc or Cargo. It supports multiple files, local modules, project discovery and dependency locks. Full checks still verify native code and host-specific types.

- RustV checks [generic bounds](docs/language.md#generic-constraints) on inferred and explicit arguments before calling Rust. Errors point to calls, constructors and enum variants, including through aliases and across local modules.

### Changed

- A fresh list built with `push` can stay in local storage until it leaves its block. List comprehensions also share the result only when complete. Indexed reads still check bounds. A snapshot, callback capture or write through a subscript keeps the usual copy-on-write storage.

- Ordinary calls to `int_text`, `i64_text`, `parse_int` and `parse_i64` avoid creating a future. Parsing can borrow text from a variable or field. Stored versions of the same functions keep their calling convention. A conditional integer update such as `if keep { count += 1; }` can select the increment or zero while preserving checked arithmetic.

- The [asynchronous Rust interface](docs/embedded.md#typed-host-functions) now uses `RvFunction` for stored functions and `RvAction` for mutable callback parameters. Regenerate modules with the matching SDK. Rust callers can pass `RvDirect(async |(n,)| n + 1)` for a one-argument mutable callback. Synchronous hosts keep `FnMut`.

- [Short native commands](docs/toolchain.md#startup-for-short-commands) can start without a pool of scheduler threads. Programs using only the core and synchronous module set write console output directly when there is no `spawn`. Timers and blocking I/O still work. Run `make bench-startup` to measure fresh processes. Linux users with access to `perf` can add `--instructions` to the [native benchmark](docs/toolchain.md#native-execution-speed) for an instruction count. [Measured results](docs/capabilities.md#measure-the-cost)

- Installed SDK verification exercises [structured source diagnostics](docs/toolchain.md#read-source-diagnostics-as-json), inference errors, transfers of local values, indexed reads, integer math, function values, supertraits and standalone commands on each supported host. Linux packagers can set `TMPDIR` to unpack and test an archive on a separate volume.

- [Deques and priority queues](docs/api/collections.md) can reuse unshared storage for insertion, removal and bounded histories. Rotation now moves a single suffix. The split between `left` and `right` can change. Use `collections.values` for the logical order. `make bench-updates` includes both queue workloads. [Measurements and controls](PROJECT-CONTEXT/development.md#queue-measurements-on-2026-12-15)

- Reading `rows[i].field` can copy just the selected field. Simple indexed reads in text, byte, collection and JSON operations can borrow the input. Computed arguments still see their original snapshots. Use the `fields` case in [the native benchmark](docs/toolchain.md#native-execution-speed) to measure direct reads.

- Embedded RustV modules now pick up dependencies directly from their source imports. A shared dependency is emitted once, regardless of import order.

- The compiler avoids temporary lists for expressions with a single operator and for simple pairs inside longer expressions. The three stages check precedence and grouping against 1,694 integer and boolean expressions.

- Missing-bound suggestions preserve unrelated constraints and remove weaker ones. For example, a comparison on `T: eq` suggests `T: ord`. Editor completions omit implied and incompatible bounds, including inside `impl` blocks. RustV now suggests corrections for misspelled bounds and trait names when it finds a single closest match that fits the other bounds.

- Compiler startup does less work for short programs. The first library call looks up only the signatures, argument labels and record fields it needs. Compare five small programs in fresh compiler processes with [the startup benchmark](docs/toolchain.md#compile-speed).

- Type inference balances links between unresolved variables and shares type arguments with the solver. The compiler also builds generic signatures with fewer temporary strings. `tools/bench_frontend.py --links 4000` measures how quickly a late annotation or assignment resolves a group of related types.

- Simple updates such as `rows = append(rows, item);` can reuse storage across helper calls, callbacks and methods. A function returning a call, tuple or constructor can also pass on the last use of each local, including nested enums and sums. Initializers and operations such as `push(buffer, item);` can also take ownership of a local at its last use. Saved snapshots still see their original values. `make bench-updates` measures these patterns.

- Standalone checks now report `E0282` when a value or generic call still needs type information after all uses are known. Annotate empty values such as `let rows: list<int> = [];` or specify an argument such as `none::<text>()`.

- Calls through small, non-suspending scalar functions can run directly while callbacks and `spawn` retain the async interface. [Native benchmark comparisons](docs/toolchain.md#native-execution-speed) report the median change within rounds and how often the current compiler was faster.

- Built-in type names are reserved for record and enum declarations as well as aliases. Rename a conflicting declaration, for example from `struct list` to `struct Items`. The checker also diagnoses invalid field reads on built-in values and enums.

- Rebuilding the compiler preserves generated SDK files when their contents match. Frontend changes that leave library code unchanged now skip the Cargo SDK rebuild. A failed translation leaves the last successful file in place.

- The compiler derives standard callback positions and argument counts from the signature table it shares with the editor. It checks mutable retry callback payloads as well as read-only callbacks.

- Text and byte lengths, prefixes, suffixes and simple text predicates read inputs directly. Matching literal text against a local or field also avoids a copy when there are no guards or captures. A short block that only reads fields of one indexed list entry can borrow it. Mutations, returned records and closures still get independent snapshots.

- Optimized and debug native builds avoid a heap allocation when awaiting small helpers with grouped expressions and short chains of direct calls. Recursive, indirect and large calls retain indirection.

- The source compiler and Cargo project tool identify this development series as 0.0.6-dev. Pre-1.0 language and library interfaces can change between versions.

### Fixed

- [Project API references](docs/toolchain.md#generate-a-project-api-reference) list types that use empty trait implementations, including those that inherit every method. HTML links types, traits and their direct dependents. JSON exposes the same relationships as optional arrays of qualified names.

- [Mutable callbacks](docs/language.md#mutable-callbacks) work through stored functions, nested calls, named arguments and suspended tasks. A callback can advance its caller's counter repeatedly. Two callbacks can read the same counter if neither writes it.

- The [line coverage](docs/toolchain.md#measure-line-coverage) test checks all 32 task results in any completion order. A job finishing early could previously fail the compiler checks.

- RustV points to the semicolon discarding a matching [block result](docs/language.md#return-a-blocks-value) and offers to remove it in the editor. Inference errors name a local when annotating it would resolve the missing type. The compiler suggests `?` for a matching result value and skips that hint for a collection of results.

- The offline manual builds again with ordered grid and map records. The [UTF-8 byte reference](docs/api/core.md#inspect-the-utf-8-bytes-of-text) now includes a checked example.

- Numeric updates such as `total -= none()?` now infer the missing payload type from the destination. Propagating an empty option skips the update.

- Inference now follows `await_rust` into [SDK package results](docs/toolchain.md#precompiled-sdk-packages). This fixes spurious `E0282` errors on directory entries, metrics and database rows. Fast checks, type reports and editor diagnostics work on all twelve documented packages without installing them. Package calls accept named arguments.

- RustV checks [type arguments](docs/language.md#generic-constraints) against declared bounds even without a constructor call. Missing bounds now point to the type argument in signatures, fields, implementations and nested aliases. Add `K: ord` when declaring a generic key for a map, map view or set.
- The compiler and editor resolve both `engine` and `lantern` with `use lantern engine;`. RustV reports a missing import on Lantern type paths and checks the type names of native views in embedded modules.

- Running statistics preserve the variation between adjacent large readings and handle finite variances whose intermediate sums of squares overflow. Count overflow is checked at 64 bits on every target.

- The checker now accepts generic calls with deeply shared aliases and catches mismatches past the first 1,024 comparisons. Long types can no longer suppress errors when they exceed the display limit. Impossible inferred types and excessive alias expansion get explicit diagnostics.

- `check --fast` reports invalid comparisons inside containers and identifies the element that lacks equality or ordering. A comparison against literal `none()` still works for every payload type.

- `sorted_by` and `sorted_with` check the item, callback, optional limit and return types before native compilation. Both accept explicit type arguments. The checker also understands aliased Lantern imports and the default text payload of task channels.

- RustV reports [recursive data](docs/language.md#recursive-data) that would occupy infinite space, including cycles through aliases and generic wrappers. It points to the declaration and prints the cycle. Type parameters used only to refer back to the same type also get a source diagnostic.

- The [source checker](docs/language.md#return-a-blocks-value) now catches blocks that can finish without their promised value, loop bodies that implicitly yield a value, and `let … else` blocks that can continue. A diverging branch can still stand in for any result type.

- The source checker retains the types of opaque library handles inside results, generic arguments and callbacks. It distinguishes file readers from writers and checks channel payloads without a host compiler.

- The HTML reference recognizes nested collection constructors and skips container types inside a generic call. Native examples can now show their verified program output in both HTML manuals.

- A `json sparse struct` now satisfies the `json` bound, including when nested inside a generic record in another source file. The checker still validates the types of generic fields.

- Standalone checks now diagnose misspelled fields and type mismatches in nested library and Lantern records. Calls into RustV library modules preserve their declared generic bounds and parameter order, even through import aliases.

- RustV checks generic function and method bodies against their declared parameters, even when unused. It diagnoses concrete defaults and return values that cannot work for every caller, mixed-up parameters and missing bounds on forwarded calls.

- The offline manual builds again with the stack and multimap reference. The three examples now show their expected output.

- Generic method calls preserve the receiver’s type arguments through callbacks, field reads and methods returning `Self`. RustV checks the types and generic bounds of trait methods at their implementation, including when the trait is declared later.

- RustV follows generic fields through long chains of indexes, tuple fields and other projections. It also checks reads inside a stored callback when a later call determines its input type.

## 0.0.5-dev — development snapshot (unreleased)

### Added

#### Language and type checking

- [Methods](docs/language.md#methods-on-records-and-enums) on records and enums support value receivers, generic types, named arguments and chaining. The language server shows method signatures, completions, references and definitions.
- [Default arguments](docs/language.md#default-arguments) can use earlier parameters and calls in the declaring module. Supply overrides by name or position. Signature help and navigation follow parameter names through default expressions.
- [Function values](docs/language.md#function-values) can be named, passed, returned, stored in records or lists and called later. Closures keep read-only snapshots. Local expressions such as `|n| n + 1` infer the operand type from the addition. The compiler and editor check callback inputs, results and argument counts through aliases, generic calls, fields and list indexes.
- [User-defined bounds](docs/language.md#user-defined-bounds) let generic functions, records and enums require traits. Implement methods with `impl Trait for Type` and refer to the implementing type with `Self`. The editor suggests trait names and their methods.
- [Nested match checks](docs/language.md#missing-combinations) point to a specific uncovered pattern in tuples, records and variants before native code generation. RustV can now prove more matches over list lengths and captured fields complete.
- [Format fields](docs/language.md#signs-prefixes-and-percentages) support signed decimal values (`+05`), base prefixes (`#06x`), percentages (`.1%`) and a custom alignment fill (`·^8`). The compiler checks the format syntax in RustV. The CLI and editor report incompatible field types together before native compilation.
- [Type checks before code generation](docs/language.md#read-a-compiler-error) cover calls, returns, defaults, annotations, assignments, operators, conditions, `if` and `match` branches and collection literals, even in unused code. The CLI, editor, `emit-module` and `emit-sync` share the checks. Diagnostics pinpoint map keys, values, spreads and arguments inside nested record constructors.
- [Type inference](docs/language.md#partial-type-inference) follows aliases, record and tuple fields, nested indexes, slices and `?` through generic calls. Field checks also follow inferred callback parameters and list elements. Standard library checks follow import aliases and changes to collections. Explicit types constrain methods, functions, generic records, iterators and option or result payloads. Named fields, shorthand, `..base` updates and enum payloads use the declared types, including across local modules.
- Destructured bindings keep their types through `let`, conditional bindings, matches, callbacks and loops. The compiler checks comprehension results and follows keys and values through maps and their views, including when a generic call supplies the collection. Range endpoints must agree. The checker also follows [iterator callbacks](docs/api/iter.md), text, Unicode and byte views through module aliases.
- The compiler and editor check `break` values against the enclosing loop and `?` against the nearest [try block](docs/language.md#handle-failure-in-a-block), function or callback. The error type must agree even when a generic call changes the successful value.

#### Standard library

- [Lazy iterators](docs/api/iter.md) work in `for` loops and comprehensions. Map, filter, batch and combine streams, save a tail for later or stop early on an infinite source. The 31 new calls work natively, in embedded modules and in compiled WebAssembly.
- [Graphs](docs/api/graph.md) support ordered traversal, reusable shortest paths, dependency ordering and weak and strong components. [Stacks and ordered multimaps](docs/api/collections.md) preserve earlier versions and repeated values. These APIs are written in RustV and work natively, in embedded modules and in compiled WebAssembly.
- [Vectors and matrices](docs/api/matrix.md) support compensated dot products, matrix arithmetic, linear solves, reusable LU factors, inverses and least-squares fits. All 28 calls are implemented in RustV and available in native, embedded and compiled WebAssembly programs.
- [Sample statistics](docs/api/stats.md#choose-a-typical-value) add weighted and trimmed means, quantiles, histograms, ranks, correlations, trend lines and smoothing. Native and compiled WebAssembly programs share the RustV implementation.
- [Unicode text](docs/api/unicode.md) supports canonical and compatibility normalization, grapheme indexing and edits, word and sentence boundaries, and display-column formatting. Use the same calls in native and compiled WebAssembly programs.
- [Typed JSON and streaming](docs/api/json.md) report nested error paths and RustV types. Decode selected fields, update values by JSON Pointer, read JSON Lines or feed a stream of UTF-8 chunks. These calls work natively and in compiled WebAssembly.
- [CSV records](docs/api/csv.md#decode-named-columns) use `csv struct` to match columns by name or position. Read optional fields, write a header even for an empty typed list and locate bad values by record and column. In-memory conversion works in compiled WebAssembly too. Native streams can read and write typed records one at a time.
- [File operations](docs/api/fs.md#own-a-temporary-directory) support owned temporary directories, staged directory publication, byte-limited file and tree copies, and transactional UTF-8 edits. A failed callback leaves the previous content in place. Concurrent edits through `fs.update_text` in the same process detect conflicts.
- [HTTP clients](docs/api/http.md#reuse-a-client) reuse connections and support typed JSON, form and binary requests. Inspect headers, stream a response with a byte limit or close it early. Each request shares one deadline across the queue, headers and body.
- [Task groups](docs/api/task.md#finish-or-cancel-a-group) support cancellation, gathering and cleanup on failure. Submit read-only closures and run [bounded parallel maps](docs/api/task.md#bound-parallel-work) in input order. Use [child tokens and timeouts](docs/api/task.md#stop-a-branch-of-work) or [cancellable retries](docs/api/task.md#retry-temporary-failures) with a delay cap.
- [Parameterized tests and generated inputs](docs/api/test.md#check-rows-of-data) support named cases, seeded trials and automatic reduction of failing inputs. The failure record preserves the original input and the seed for replay.

#### Projects and tools

- [`rustv lint` and `rustv fix`](docs/toolchain.md#inspect-and-fix-code) find unused code and suspicious control flow. Preview automatic edits or require a clean check in CI. RustV verifies proposed changes together before applying them.
- [Line coverage](docs/toolchain.md#measure-line-coverage) in `rustv test` reports missed RustV lines per file. Use `--filter` to measure selected tests, `--lcov FILE` to save a report and `--min-coverage PERCENT` to enforce a minimum.
- [`rustv bench`](docs/toolchain.md#compare-benchmarks) measures median times over multiple samples. Save named reports, list previous measurements and check per-case changes against a regression limit.
- [`rustv doc`](docs/toolchain.md#generate-a-project-api-reference) generates a searchable, self-contained HTML reference or JSON from checked project signatures and comments. Use `--private` for module helpers and `--check` to detect a stale file.
- [Editor completions](docs/toolchain.md#editor-support) suggest unused named arguments, methods, record fields and enum variants. The language server includes 2,044 call signatures and 671 record fields across the standard library, Lantern and SDK. It can suggest these without an installed manual. Choose a standard call to add its missing import. Go to Definition and Find References follow nested fields and record labels.
- [Search and rename symbols](docs/toolchain.md#editor-support) across project files, tests and unsaved edits in the language server and RustV Language Tools 0.5.0. Rename checks the proposed sources together and follows trait implementations and named arguments.
- [`emit-sync --inline`](docs/embedded.md#existing-rust-or-webassembly-application) emits RustV functions directly into a Rust module you name. It works with source maps.
- [API example checks](docs/README.md#maintain-the-guides) can type-check the current Markdown and attached files before a site build. Pass `--from-source --check` to `tests/docs_api.py` and set `--jobs` to limit parallel compilers.
- [Source compatibility checks](docs/toolchain.md#check-source-compatibility) replay a previous release's RustV files across all three compiler stages. Include `--lint` to compare diagnostics.

### Changed

- The compiler shares one token list while reading declarations and expressions. It checks delimiters in place, indexes inferred expressions by token position and reuses field names when checking reads and assignments. Operator chains reuse precedence checks, recurse only for tighter operators and share the same grouping information between type checking and code generation.
- SDK verification checks offline upgrades from 0.0.4, Windows ZIP permissions and matching outputs for native and compiled WebAssembly programs. Apple Silicon development checks can also run on macOS 26.
- [Incremental builds](docs/toolchain.md#reuse-work-between-edits) accept `rustv build --incremental-dir DIR`. Multi-file projects keep module names stable through source-list edits. Portable SDKs can now reuse backend objects across staged links, including programs built together.
- Portable SDK and Lantern component archives use stronger compression, sorted entries and fixed timestamps. Packaging the same files again with the same tools produces the same checksum.
- Optimized SDK applications built with `rustv build -O` omit debug sections while retaining function symbols. Windows MSVC builds use a content-based linker timestamp in this mode.
- Simple byte, list, map and set lookups read local values and fields directly. A simple comparison such as `names[i] == key` can also borrow the element. If the index or the other operand can modify the list, the comparison keeps the original snapshot. `text_append` reads literals and values from a different binding without copying the suffix. `text_join` borrows simple lists, separators and small groups of literal or local strings. The compiler also avoids cloning known scalar locals and boxing calls to small functions without nested calls.
- [Frontend benchmarks](docs/toolchain.md#compile-speed) can compare the current stages with a previous compiler using the same input files.
- RustV now indexes declaration headers before reading function bodies. The compiler runs its twelve RustV components synchronously, avoiding task allocation in the frontend. The bootstrap report compares each component and the combined output across all three stages. SDK builders discover the same sources automatically.

### Fixed

- An HTTP stream releases its request slot on the final chunk of a known-length body. A client with one slot can make the next request without an extra read.
- Missing imports in type paths now point to the module name in annotations, signatures and explicit type arguments. All compiler stages suggest standard imports and nearby aliases.
- In mixed Cargo projects, type errors in ordinary RustV modules no longer hide errors in native siblings. Short diagnostics point to both original files.
- Translation benchmarks wait directly for compiler exit. Short runs on Unix no longer include up to 50 milliseconds of polling delay.
- Windows updates initialize PowerShell's own module path. The installer verifies SDK downloads with SHA-256 even when `Get-FileHash` is unavailable.
- `rustv --modules` lists `iter` after `io` so tools can continue to rely on alphabetical output.
- Passing a named callback with accidental parentheses reports how to pass it by name. A call that returns a function can still supply a callback, including through a module alias or an indexed collection.
- A compiler source edit made during an active build now triggers a rebuild on the next `make`. A failed bootstrap stage keeps the previous complete file.
- A submitted task can use a captured comparator, sequence callback or retry operation. Cancelling a retry preserves changes already made to local variables.
- Cancelling a function now cancels unfinished `spawn` children, including during the implicit join. An ordinary early return still waits for them.
- A stored function can call its own enclosing function or method, including through a function reference. Closures after an early-return `if` and different closures returned along separate paths keep the declared function type.
- Embedded RustV modules now let user declarations take precedence over value helpers, matching native programs.
- A local binding can share a name with a declared function used as a callback, including after record destructuring. Use parentheses to select the stored local function explicitly.
- The manual links generic calls such as `json.decode_at::<int>(doc, key)` to their API entries, including calls with nested type arguments.
- A tuple or grouped expression can follow a standalone `if`, `match` or `loop` again. This keeps list comprehensions such as `collections.changes` working with first-class functions.

## [0.0.4](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.4) — 2026-12-14

### Added

#### Language and type checking

- Return several typed values with [tuples](docs/language.md#tuples). Read and update fields by position, unpack nested patterns in bindings, loops and matches, and use tuples as ordered keys or typed JSON arrays. The language server follows names introduced by destructuring.
- Give a type a reusable name with [`type` and `pub type`](docs/language.md#type-aliases). Generic aliases support forward references and local modules. Editor suggestions follow aliases through record and tuple fields.
- Choose [type arguments at a call](docs/language.md#explicit-type-arguments), including `json.decode::<Config>(raw)` and `none::<int>()`. Use `_` to infer individual slots. Signature help skips commas inside a type list.
- Infer [parts of a local type](docs/language.md#partial-type-inference) with `_` in annotations, collection constructors, callback results and nested call arguments. RustV now parses generic parameter lists and explicit call arguments in its own compiler sources. Deeply nested types report a source error.
- [Name arguments](docs/language.md#named-arguments) at calls to RustV functions. Pass labels in any order after positional values, with signature help, navigation to parameters and diagnostics for duplicate or missing arguments.
- Destructure tuples and records in [inline callbacks](docs/language.md#inline-callbacks) such as `seq.map(pairs, |(name, count)| count)`. Use `as` to retain the whole value. Editor navigation and field suggestions follow the parameter bindings.
- Build [maps and sets](docs/language.md#map-and-set-literals) with `map[key => value]`, `set[item]`, spreads and comprehensions. Add types directly to list, set and map literals. Signature help accounts for nested type arguments, and playground field suggestions follow collection elements.
- Use [`loop` expressions](docs/language.md#loop-expressions) to produce values with `break value;`. A loop can return a tuple, propagate an error with `?` or supply the last value of a function.
- [Keep failures local](docs/language.md#handle-failure-in-a-block) with `try option` and `try result` blocks. A failed `?` ends the block and preserves the original error.
- Use [ordinary quoted strings inside interpolated fields](docs/language.md#put-values-into-text), including `f"{text_join(names, ", ")}"`, nested formatting and named arguments. The earlier escaped quotes still work.
- [Read a typed pattern](docs/language.md#read-a-level-with-a-typed-pattern), try alternatives in `if let`, `while let` and `let … else`, and share record loaders with the `json` generic bound. Compiler errors and editor suggestions identify the bound.
- Catch misspelled types and incorrect type argument counts in [compiler diagnostics](docs/language.md#read-a-compiler-error), including unused code. `rustv check` and editor diagnostics can show several locations together. Apply unambiguous name fixes in the editor or playground.

#### Standard library

- Combine lists with [`seq.zip` and `seq.zip_exact`](docs/api/seq.md#tuple-operations), split pairs with `seq.unzip` and retain positions with `seq.enumerate`. Convert [ordered maps to pairs and back](docs/api/collections.md#ordered-map-entries) with a choice of replacing or rejecting duplicate keys.
- [Update, transform and merge maps](docs/api/collections.md#transform-map-values), group keys by value and compare snapshots with `collections.changes`. Fallible callbacks stop at the first error in key order.
- Combine [options](docs/api/option.md#pairs-and-lists) and [results](docs/api/result.md#pairs-and-lists) with `zip` and `collect`. Split optional pairs with `option.unzip`, combine successes with `result.zip_with` and keep all errors with `result.partition`.
- Load typed records and collections with [json.decode and json.from_value](docs/api/json.md#decode-a-known-shape) in the playground and compiled web programs. Keep 64-bit IDs, ordered maps, sets, nested records and missing optional fields when sharing data with desktop programs. Compressed file snapshots still need the full native SDK.
- Distinguish NaN from either infinity with [`math.is_nan` and `math.is_infinite`](docs/api/math.md#classify-floating-point-values) and their `f64` variants. The Rust importer translates the matching methods. Generated embedded helpers avoid self-comparisons that trigger Clippy.
- Use [bounded deques](docs/api/collections.md#keep-a-short-history), [stable partitions, reverse search and uneven zips](docs/api/seq.md#split-a-team-and-pair-the-players) to keep move histories and build teams. [Wrap dialogue, remove indentation and stream nonblank lines](docs/api/text.md#lay-out-a-dialogue-box) in native and browser programs.
- [Send and receive complete TCP messages](docs/api/net.md#exchange-complete-messages) or request an exact byte count. A timed-out read leaves partial data available to the next reader. [Limit queue sends and cancellation waits](docs/api/task.md#limit-a-wait) with timeouts.
- Read a [bounded UTF-8 file](docs/api/fs.md#load-a-small-utf-8-file) with `fs.read_text_bounded`.
- [Upgrade a versioned save](docs/api/storage.md#upgrade-a-save) with `storage.load_versioned` and `storage.save_versioned`. A damaged slot or newer version stops an older game from overwriting progress.

#### Projects, SDK and browser tools

- [Export a console program](docs/cli.md#export-a-console-program) as a standalone HTML file from the playground or `rustv web --console --playground`. With the compiled web target, use `rustv web --console` for HTML or a raw WebAssembly module. The console supports arguments, line input, separate output streams and exit codes.
- [Lock local dependencies](docs/toolchain.md#lock-local-dependencies) with `rustv lock`. A `--locked` build checks nested libraries and embedded assets while leaving your application's own code free to change.
- [Trace a later loop iteration](docs/playground.md#trace-a-program) by choosing a source line and visit number. Step out of a call to inspect the next recorded step in its caller.
- Portable release builds include [precompiled data libraries](docs/portable-sdk.md#precompile-data-libraries) for Rust hosts. Use `--sdk-crate` to select timestamp and identifier serialization, time zones, SQLite, Tokio or tracing without rebuilding dependencies. The installed SDK check now runs a typed SQLite round trip.
- A [matching Lantern component](docs/portable-sdk.md#add-lantern-to-a-release-kit) adds native windows, sound, preview rendering and compiled WebAssembly exports to a portable release kit. Use `rustv sdk list` to check availability, `rustv sdk add lantern` to install it and `rustv sdk verify lantern` to check the files offline. The installers and `rustv update` can include the engine in one step. macOS exports locate the bundled LLVM library even when launched outside a Rust shell.
- [RustV Language Tools 0.4.0](.vscode/extensions/rustv) supports the new syntax, completion and navigation through tuple patterns and aliases, and signature help for generic and named calls.

#### Lantern

- Drive [named animation clips](docs/api/lantern.md#queue-a-landing-animation), [pause a slide](docs/api/lantern.md#pause-a-sliding-scene) and [jump from ledges](docs/api/lantern.md#jump-from-a-ledge) in Lantern. The controllers also work in tests without a window.
- Add a [keyboard, gamepad and touch menu](docs/api/lantern.md#choose-from-a-menu), draw progress meters, [turn solid tiles into platforms](docs/api/lantern.md#turn-tiles-into-platforms) and [select a sprite by animation frame](docs/api/lantern.md#draw-the-current-pose).
- [Paint embedded JSON levels](docs/playground.md#edit-an-embedded-level) directly in **Tiles**. Apply several maps together, undo in one step and download the edited files with the game.

### Changed

- [Watch project edits](docs/toolchain.md#watch-for-changes) with `--locked`, test name filters and an optional `--incremental-dir` cache. Use `rustv check --incremental-dir DIR` for a single cached check. Plain checks ignore the build cache setting. The watcher skips timestamp-only saves and detects changes to large RustV sources even when the size and timestamp stay the same.
- Compare plain bindings and fields without cloning their values. Computed operands keep snapshot semantics. The compiler reuses type imports within each file and skips unnecessary callback scans. Run `make bench-frontend` to compare translation across all three stages.
- RustV now parses pattern heads, variant paths and field selectors in [a sixth self-hosted compiler component](compiler/patterns.rv).
- Native calls to collection operations and callback-free sequence, grid, music, history, option and result helpers avoid boxing a future per call.

### Fixed

- Portable release packaging rejects a mismatched offline manual before it can ship with the compiler and break HTML exports.

## [0.0.3](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.3) — 2026-12-14

### Added

#### RustV projects, language and editor

- Create an application with `rustv new`, a library with `rustv new --lib` or a visual project with `rustv new --lantern`. [RustV.toml](docs/toolchain.md#rustv-projects) selects an entry, source files and local dependencies. Use `rustv sources` to inspect the result.
- Split a project into [local modules](docs/language.md#local-modules) with private helpers, `pub` declarations and per-file aliases. Native and browser programs resolve the same names. Existing files without a module keep the shared namespace.
- [Combine generic bounds](docs/language.md#combine-bounds) on functions, records and enums. Use `add` for addition, `number` for arithmetic, `show` for interpolation and `send` for native task values. Compiler errors suggest missing bounds.
- [Keep the whole matched value](docs/language.md#keep-a-matched-value) with `pattern as name` while unpacking lists, records and variants. Use captured values in guards and filtered loops. Editor completions now suggest unused generic bounds.
- [Read binary records in synchronous modules](docs/embedded.md#read-binary-records-from-a-host). `emit-sync` and `--rust-host` accept `use std bytes;` for buffer operations and lazy line iteration without extra host dependencies.
- Format sources and tests with `rustv fmt`. Use `--stdout` for a single-file preview or `--check` in CI. Formatting leaves local dependencies untouched.
- [Run tests](docs/toolchain.md#run-tests-and-benchmarks) with `rustv test`, select cases with `--filter` and time benchmarks with `--bench`. Failed assertions point to the RustV file, line and column, including inside helpers. New library projects include a test. [std test](docs/api/test.md) provides assertions and fixture readers for native and browser programs.
- Repeat checks, builds, tests or runs after project edits with `rustv watch`. The watcher follows manifests, local dependencies and fixture changes.
- [Manage the local SDK](docs/portable-sdk.md#manage-the-sdk) with `rustv doctor`, `rustv docs` and `rustv update`. Check for a newer stable release, install a selected version or verify an offline archive before switching kits.
- Use [`rustv lsp --stdio`](docs/toolchain.md#editor-support) or the [VS Code extension](.vscode/extensions/rustv) for completions, hover, signature help, navigation, references, an outline, diagnostics, quick fixes and formatting. Unsaved project files are checked together. Run project tests or launch a live Lantern preview from the editor toolbar. Build the extension with `make vsix`.
- [Create a Lantern game from VS Code](docs/toolchain.md#editor-support) in a trusted folder. Search the installed compiler's starters, open the new project with sample tests and try **Play with Tests**. Other editors can read the same list with `rustv new --lantern --list --json`.

#### Offline playground and lessons

- Edit multiple RustV files in the [offline playground](docs/playground.md), jump to errors across tabs and download a project that runs with the CLI. Export whole Lantern projects with `rustv web --playground`, including assets relative to each file.
- [See where a project can run](docs/playground.md#run-a-downloaded-project). The playground checks every source tab for native imports and calls, links to their first use and offers terminal commands for your project.
- [Practice with function checks](docs/playground.md#practice-with-function-checks) in six new lessons. Trace a missed case, save your progress in the browser and download the same 38 examples as `rustv test` projects. Use [`rustv new --exercise --list`](docs/toolchain.md#start-a-practice-project) to start from the terminal with the offline manual.
- [Run project tests](docs/playground.md#run-project-tests) in the playground. Follow a failed assertion to its source or trace a single test. Try the station sign lesson with text and binary fixtures. Reopened exercise ZIPs keep your test edits.
- [Trace a program](docs/playground.md#trace-a-program) in the playground. Step through statements, inspect locals and return values, jump between files and see which lines ran most often. Pause a Lantern game and trace one frame at a time.
- [Paint a Lantern tile map](docs/lantern-sketch.md#hide-treasure-on-a-map) in the playground. Draw with sprites, fill regions, undo a brush stroke and save a transparent PNG. Edits update the selected source file and travel with project downloads. Undo also restores the active file and selection after opening a different project.

#### Lantern games

- Run `rustv test` and `rustv watch test` on Lantern games with a core SDK. [Test movement and scoring](docs/lantern-web.md#check-the-harvest-in-pearlight) without a display. A case that needs the native engine identifies the call and fails without interrupting other cases.
- [Play and inspect a Lantern game](docs/lantern-web.md#preview-a-game-while-you-edit) with `rustv play`. Sample colors, inspect frame timing and reload game assets on save. With [`--tests`](docs/lantern-web.md#test-movement-while-the-game-runs), download a movement test and [check Pearlight's harvest](docs/lantern-web.md#check-the-harvest-in-pearlight) without restarting the game. Run `rustv package` to share one offline HTML file.
- Add `--with-tests` to `rustv new --lantern` or choose [Add sample tests](docs/playground.md#run-project-tests) in the offline playground. All 25 starters include RustV tests. Try a wing sheet, a bell octave, a postcard round trip or the growth rules in Tiny Terrarium.
- [Play Pearlight](docs/lantern-sketch.md#bring-the-harvest-home), a three-grove Lantern game with keyboard, touch and controller input. Create a local copy with tests and a perfect run using `rustv new --lantern --template pearlight --with-demo --with-tests orchard`.
- [Dig for treasure in Pocket Cove](docs/api/lantern.md#paint-a-tile-map). Turn rows of sprite IDs into a Lantern map with `tile_map`. Use the same map for drawing, pointer input and paths across the board.
- [Switch scenes during a fade](docs/api/lantern.md#switch-scenes-during-a-fade) and [slide or bounce through a frame](docs/api/lantern.md#slide-or-bounce-through-a-frame) with Lantern. Movement reports floor support, contact normals and unused time after eight impacts.
- [Customize movement and gamepad triggers](docs/api/lantern.md#adapt-movement-to-a-player) in Lantern. Sunskip keeps touch and controller buttons when you change the jump key and adjusts the prompt to fit longer names.
- [Add a continuous stream of particles](docs/api/lantern.md#float-embers-over-a-campfire) with Lantern emitters. Change the wind, spawn area and colors, or sample any time again to draw your own trails in a replay.
- [Light a scene](docs/api/lantern.md#light-a-night-garden) with up to 64 colored point lights per pass. Lantern supports ambient lighting, additive glow, saturation, vignettes and scanlines in native games and both browser players.
- [Recolor a sprite](docs/api/lantern.md#recolor-a-sprite-with-a-fragment-shader) with `lantern.shade`. A RustV fragment callback receives the coordinates and original RGBA value of each pixel and returns a new color.

#### Standard library

- [Send typed messages](docs/api/task.md#listen-to-several-queues), wait on several queues, close and drain a channel or cancel a group of waits with `std task`. Existing text channels keep their original spelling.
- [Draw from either end of a deque or schedule work by priority](docs/api/collections.md) with `std collections`. Jobs of equal priority keep their arrival order. Use `map_first_key` and `map_last_key` to read the ends of an ordered map.
- [Read a file in the background](docs/api/fs.md#stream-a-file-in-the-background) with bounded `fs.lines` and `fs.chunks` queues. `fs.watch_next` reports individual edits, affected paths and when to rescan.
- [Connect with `std net`](docs/api/net.md) for name resolution, TCP, UDP and WebSocket clients and servers. The native examples run on loopback and pick their own ports.
- [Authenticate data with `std crypto`](docs/api/crypto.md) using random bytes, HMAC-SHA256, HKDF-SHA256, AES-256-GCM and Ed25519. Portable builds can now read existing `encoding.open_aes256_gcm` messages.
- Generate tones and [measure audio frequencies](docs/api/pcm.md#find-a-note) with RustV FFTs, inverse transforms, spectra, Hann windows and spectrograms. The same source runs in the playground and synchronous callbacks.
- [Color and layer images](docs/api/raster.md#make-a-two-color-sprite) with grayscale, threshold, tint, blur, pixelation and clipped overlays. Averaging a region ignores colors from fully transparent pixels.
- [Save settings and high scores](docs/api/storage.md) with `std storage` on desktop and in standalone Lantern games. Editing, recording and replaying a game use temporary saves. A web player warns if an existing save is unreadable or another window changed it.
- [Copy and paste text or request desktop notifications](docs/api/system.md) with `std system` on Linux, macOS and Windows. Native applications can handle missing helpers and unavailable desktop sessions as ordinary errors.

#### Portable SDK and packages

- For repeated edits, use [`--cache-dir DIR --incremental`](docs/portable-sdk.md#reuse-unchanged-target-links) with the portable compiler. It restores unchanged executables and keeps per-target compiler work for changed RustV programs. The first build uses extra disk space.
- [Build several programs](docs/portable-sdk.md#build-several-programs) with one portable compiler invocation. A TOML manifest can mix RustV applications and Rust hosts, share sources and name precompiled libraries. Repeat `--program NAME` to build a subset without requiring other programs' SDK packages. A failed build preserves the previous set of executables.
- Link a Rust crate root and synchronous RustV modules with [`build --rust-host`](docs/portable-sdk.md#compile-a-rust-host). Use `sdk-crates` to inspect the portable kit and repeat `--sdk-crate NAME` to select its installed libraries. The listing supports consumers that close their pipe early. Set `RUSTV_INCREMENTAL_DIR` to reuse intermediate compiler work across edits, separated by target, host source and test mode.
- [Share a Rust ordered map with a synchronous module](docs/embedded.md#share-an-ordered-map-with-rust). Use `RvMap::as_map` to borrow the index and `into_map` to recover a uniquely owned tree without copying its entries.
- Prepare [headless portable SDKs](docs/portable-sdk.md#skip-graphics-for-command-line-programs) for command-line applications. `--headless` skips QR, raster, SDL and Lantern dependencies for every selected target.
- Prepare [native linker inputs](docs/portable-sdk.md#prepare-native-linker-inputs-once) with `--prebuilt-runtime` for Linux GNU and macOS on x86-64 and ARM64 and Windows GNU on x86-64. A relocated kit can link applications with its own Rust backend and LLD. The host still supplies a macOS SDK for Apple targets.
- [Export prebuilt targets](docs/portable-sdk.md#export-prebuilt-targets) with `rustv targets --export DIR`. Repeat `--target` to select just the packs you need. A matching native kit can use them with `--sdk-root` even when the local compiler lacks those targets' Rust standard libraries.
- Prepare [precompiled data libraries](docs/portable-sdk.md#precompile-data-libraries) with `--data-libs` for Serde timestamps, time zones, UUIDs and IP networks, SQLite statement caching and backup, async file access and tracing.
- Compress bytes and expand gzip members within an output limit with [the gzip SDK package](docs/api/gzip.md). [Extend an installed SDK](docs/portable-sdk.md#extend-an-installed-sdk-offline) offline using its precompiled dependencies.
- Create [ZIP files](docs/api/zip_writer.md) from named byte buffers with `zip_writer`. The writer uses consistent timestamps and file modes across platforms. Portable kits can precompile this package and the Rust `zip` crate for every selected target.
- Create SQLite files and commit checked batches through [`sqlite_store`](docs/api/sqlite_store.md). This SDK package reuses the bundled engine. The existing `sqlite` reader stays read-only.
- [Read processor details](docs/api/host_metrics.md#describe-the-processor) with `host_metrics.topology()`. Display the model, physical cores and online logical processors independently of the worker count available to a program.
- [Find local volume roots](docs/api/volume_metrics.md) on Linux, macOS and Windows with `volume_metrics.local()`. Use the precompiled SDK package to see which roots to check, then request capacity with a timeout for each path.
- [Read Linux pressure and group limits](docs/api/pressure_metrics.md) using the precompiled `pressure_metrics` package. Choose the current process's cgroup v2 or request individual system pressure files. Other platforms return absent readings.
- [Read Windows performance counters](docs/api/windows_metrics.md) with the precompiled `windows_metrics` package. Sample local CPU, memory and disk counters together and keep partial readings when an individual counter is unavailable.
- [Visit a directory in batches](docs/api/directory_reader.md) with `directory_reader`. Use `next_paths` to filter by name before requesting metadata, or `open_if_present` to distinguish a missing directory from an open error. Read a regular file up to a byte limit and get its age from the same open handle. The package installs offline on compatible 0.0.2 kits.
- [Inspect one local file entry](docs/api/file_metadata.md) on a worker, including a final symlink. The `inspect.rv` example reports a missing path separately from an I/O error and prints size, type, modification time and age when available. The portable `file_metadata` package also installs offline into compatible 0.0.2 kits.
- [Read Linux clock synchronization](docs/api/clock_metrics.md) with the precompiled `clock_metrics` package. Keep reported clock faults separate from unavailable observations.
- [Add Linux pressure and clock readings offline](docs/portable-sdk.md#extend-an-installed-sdk-offline) to a compatible portable kit, including 0.0.2. The extension builds just the selected bindings with the kit's existing libraries.

#### Contributing

- Added a shared [project context index](PROJECT-CONTEXT/README.md) and [contributor instructions](AGENTS.md) for development decisions and verification.

### Changed

- The [Linux x86-64 Lantern SDK](docs/lantern.md#use-the-linux-lantern-sdk) now includes the offline playground alongside native windows and compiled WebAssembly games. The default LanternEngine revision is GPL-3.0-only. The SDK includes the adapted engine sources, license and checksums for each target.
- With [portable incremental builds](docs/portable-sdk.md#reuse-unchanged-target-links), ordinary RustV applications can reuse the executable on each target after comment or spacing edits and reordered imports. The compiler translates the files first and checks the generated code, imports, assets and link inputs. Lantern builds still track the full source.
- [Extend exported target packs](docs/portable-sdk.md#extend-exported-packs) with `tools/extend_portable_sdk.py --sdk-root DIR`. The tool uses each pack’s Rust standard library and writes the extended packs to a new directory. The receiving SDK only needs its native target.
- Adding, moving or removing files in a [portable program](docs/portable-sdk.md#reuse-unchanged-target-links) replaces the previous cached executable for that manifest, program and target. Reordering the list can reuse the existing build. With `--incremental`, unchanged files keep their generated module names across source list edits.
- Native programs construct positional records directly in field order, removing a suspension point per value. When a field has the wrong type, the compiler now points to the argument, even in a nested constructor. Common in-memory text, math, JSON and collection operations use direct awaits. Constructors used as callbacks or spawned tasks retain their asynchronous interfaces. Recursive functions keep their existing indirection.
- [JSON field and pointer reads](docs/api/json.md) on native targets copy only the selected value when the input is a variable or record field and the key is a literal, variable or field. Scalar conversions and type checks can also skip copying the tree. Computed arguments still run in source order.
- [Separate test files](docs/playground.md#run-project-tests) stay in downloaded projects. Regular playground runs and HTML exports skip `tests/*.rv` and top-level `*_test.rv` or `*.test.rv`, matching the CLI. Move any application helpers with these names to regular source files. Earlier playground ZIPs still open.
- The playground's sprite editor recognizes shared RGB constants in the active source file. Recolor a single swatch in [Sprites](docs/lantern-sketch.md#paint-the-kitten) or edit the shared value in Tune. Both dialogs show the active file name.
- Web export tests now check that `rustv web` leaves both `main.rv` and `RustV.toml` unchanged. Replay tests compare the active frame numbers and the final exit status on both browser players.
- Portable builds with [`--cache-dir`](docs/portable-sdk.md) now calculate the SHA-256 digest while copying the executable on both saves and restores. The file format is unchanged. The usual compiler change still invalidates old links.
- `rustv doctor` checks installed target packs and prebuilt runtime digests. Its full check links all selected platforms and runs a test program only when a host target is present. Portable SDK preparation uses the correct target linker for Rust dependencies that produce shared libraries.
- The [one-command installers](README.md#install-rustv-with-one-command) and [offline instructions](README.md#install-rustv-offline) use the same 0.0.3 portable SDKs on Linux, macOS and Windows, including ARM64.
- The SDK exposes `rustv` alongside `rustv1`. The checkout's `./rustv` runs the native compiler after `make compiler`. Use `./rustv-prototype` for the historical Python subset.
- Build a portable kit with the release selection using `--release-packages`. The SDK builder, archive checks and API guides read package metadata from the workspace manifests.
- Check, run and build commands accept the current project. Directory inputs discover sibling sources. [`rustv build --sdk-only`](docs/toolchain.md#requiring-precompiled-dependencies) checks all selected sources for Cargo imports and skips separate tests. Use an explicit file list or set `package.sources` for a smaller selection.
- The compiler now parses statement forms and primary expressions in RustV. [`make bootstrap-report`](docs/toolchain.md#bootstrap) measures the RustV components and checks that three compiler stages generate identical code.

### Fixed

- The portable SDK tests now check [link cache reuse](docs/portable-sdk.md#reuse-unchanged-target-links) even when the CI runner sets a library search path. Builds with a library override still relink.
- Type errors in borrowed JSON reads, list lengths and option or result checks now point to the offending argument, including repeated uses of the same field.
- After `make docs`, the local Lantern SDK finds the manual for `rustv docs`, `rustv play` and `rustv web --playground`. You can build the manual and engine in either order.
- Linux SDK archives now include the nested unit tests that accompany the pressure and Windows metrics source files.
- The playground [sprite editor](docs/lantern-sketch.md#animate-a-pair-of-claws) recognizes sheets such as Butterfly when a separate function returns the artwork. You can edit one pose without changing the others.
- The offline manual workflow now builds the project manifest reader before checking every Lantern starter on a clean runner.
- [`rustv doctor`](docs/portable-sdk.md) and its quick check now name missing Lantern core files needed by `rustv check` and `rustv test`. Headless SDKs still omit Lantern.
- Records named `list_len`, `is_some`, `is_none`, `is_ok` or `is_err` now accept variables and fields in constructor calls, just like literals.
- Commands run inside a project now recognize `src/lib.rv` and keep the package's tests, fixtures and dependencies when started from `src/` or `tests/`. Editor discovery stops at nested Git repositories.
- Compiled web games accept a controller tap without a list of buttons still held, matching the playground.
- Pearlight starts on the first tap or key press after you use the preview tools. Switching away during a round still pauses the game.
- Portable Windows SDK builds no longer warn about the unused vault helper or the Unix directory sync import.
- Windows creates save files and locks with the current user as owner, including when running as an administrator. The installed SDK test checks ownership and permissions after concurrent saves without loading a PowerShell module.
- Fixed the Windows compiler build after the link cache change. Its cache entries keep the four-byte zero permissions field on both x86-64 and ARM64.
- ARM64 Linux GNU kits prepared with `--zig` or `--prebuilt-runtime` keep the Cortex-A53 linker workaround when linking shared dependencies and applications.
- Options can be compared with `none()` for any payload, including records and generic values without an equality bound. Direct checks of variables and fields borrow the option. Two literal `none()` values compare equal. Try [checking for an empty seat](docs/language.md#check-for-an-empty-seat) in the playground. Comparing record and enum values still requires `eq` or `copy`. The playground now enforces this for empty options, results and collections with known types, including values returned by functions.
- The playground resolves nested generic field types in the module where the record was declared. An application can use a record with the same name as a library type.
- Portable SDK preparation can generate Lantern check metadata on stable Rust 1.94.
- The offline source mirror check now accepts a temporary directory reached through a symbolic link, including the default macOS temporary directory.
- The API example checker now selects the Lantern SDK when a program draws a frame, even if the call it teaches works in the core SDK.
- The interactive and printable manuals label [Rust hosts and RustV modules](docs/embedded.md#share-an-ordered-map-with-rust) separately. Only RustV snippets link to RustV calls and playground lessons.

## [0.0.2](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.2) — 2026-12-13

- Shipped portable SDKs for x86-64 and ARM64 Linux, macOS and Windows, with matching Rust and Cargo tools and one-command installers.
- Added the offline manual, interactive playground, 24 Lantern starters and standalone HTML export.
- Extended language and library support with named constants, string interpolation, ordered sets, record updates, nested patterns, SQLite snapshots, loopback HTTP and host metrics.

## [0.0.1](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.1)

- Initial x86-64 GNU/Linux release.
