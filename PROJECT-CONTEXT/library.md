# Standard library

## Add or extend an API

- Keep `STANDARD_MODULES` sorted for `rustv --modules`. When adding a synchronous module, include its API link once in the [embedded import table](../docs/embedded.md#scope). Run `python3 tests/stages/module_targets.py` to compare the table and the compiled web exports with all three compilers and check generated imports. Link every module once in the [capabilities guide](../docs/capabilities.md#find-a-library). Run `python3 tests/sdk/sdk_cli.py` to compare the table with both compilers.
- The per-call, feature and import inventory is `bootstrap/capabilities.api`. Run `make build/rustv-frontend.wasm` to refresh the compiler, then `python3 tools/target_matrix.py --write`, inspect the diff and rebuild the manual for target labels. Check `tests/stages/capabilities.py` and `node tests/browser/targets.cjs`. New partial exports need a rule in `tools/target_matrix.py`. Use the worker's actual call set for interpreter support.
- Check the registry in `bootstrap/compiler.rs` and the target checks in `bootstrap/targets.rs`. Native modules live in `stdlib/modules`. RustV implementations under `core/` need host and browser build rules. Preserve the locked offline dependency mirror and test the portable SDK.
- Add user-facing calls to `docs/api/<module>.md`. Each second-level heading has a paragraph and a complete RustV example, followed by a third-level heading per call. Mark browser examples `rustv playground` and include deterministic output where possible. Check `docs/standard.md`, `docs/api.md`, `tools/docs_guides.py` and `tools/docs_api.py` when adding a module.
- After changing an export run `python3 tools/standard_signatures.py --write`. Commit `bootstrap/standard.api`, `bootstrap/records.api`, `bootstrap/library_types.api` and `bootstrap/lsp/catalog.api` with the source. All four use `tools/docs_api.py`. The compiler and editor share generic signatures and field layouts. The editor table adds parameter names and full signatures for native ABI calls. Public SDK package signatures live alongside the standard signatures under `sdk/`. `check-bootstrap` runs `python3 tools/standard_signatures.py` to check all four tables and `python3 tests/compiler/lsp.py --catalog` to verify completions.
- Rebuild the API index and manual with `make docs`. The same metadata feeds the language server. Run `node tests/browser/docs_api.cjs` and `python3 tests/sdk/docs_read.py`. Add native execution checks to `check-standard` and cover browser behavior in the playground tests.

## Classic HDF5

[The numeric HDF5 reader](../core/hdf5/hdf5.rv) is a shared RustV module. The file directory uses version 1 object messages, group B-trees and local name heaps. Keep addresses local to one byte buffer and enforce the per-file metadata budget before processing a chunk. Validate header continuations, full index nodes, heaps and separately stored data in one ordered sweep. Compact data belongs to its layout message. Count a shared global heap collection once. Keep untagged opaque records distinct from numeric data even when a separate attribute describes a numeric type. Only the application knows the producer’s convention. Scalar text attributes can also refer to a global heap collection, so validate those references on lookup. No native HDF5 library or plug-ins are needed.

For chunked datasets, keep the index separate from the public entry. Zero is the offset sentinel for a complete checked grid of version 1 B-tree leaves. Validate the padded byte budget across all datasets before decoding any of them. Check Fletcher32 first, then supply the raw DEFLATE stream to a bounded callback. Verify the exact size and Adler-32 before unshuffling. Passing a callback keeps compression out of the synchronous dependency set. Preserve skip masks and partial rows on each axis.

The [contracts](../tests/contracts/stdlib/hdf5.rv) use independent h5py files with four floating-point formats, both byte orders, a fixed string, a variable UTF-8 string, opaque records and an integer. Each Test Lab checklist case must exercise its listed APIs inside its generated trial. Run `python3 tools/contracts.py stdlib.hdf5 --stage 2 --cases 256 --sdk-coverage`. Keep digits after the first character in the module-name patterns used for standard signatures, documentation and the target matrix.

## Portable modules added for 0.1.0

The 16 modules from PR #63 live in `core/<name>/<name>.rv` and share
`stdlib/modules/shared_modules.rv` across host, standalone and web builds.
They add no Cargo dependencies. `calendar` owns the public module name.
The private `time` helper is `core/time/civil_calendar.rv` because Make
locates source files by basename. Use `emit-module --sdk-module NAME`
for stage comparisons so public type aliases are emitted as in the SDK.

- `calendar` maps years 1 through 9999 to day numbers. `cron` takes UTC
  milliseconds, advances to a strictly later minute and preserves whether
  each day field starts with a wildcard. That detail determines how the
  two day tests combine, including stepped wildcards.
- `case` splits identifiers, `humanize` handles decimal fractions by
  carrying from the least significant digit, and `fuzzy` indexes Unicode
  scalars. Its search retains alternatives with different run bonuses.
  A lower score at one character can win after a continuation.
- `diff` splits lines with their endings and represents changes as
  half-open ranges. Check `tests/stages/merge3.py` for the independent
  three-way comparison. Repeated lines can permit different minimal
  alignments. Compare GNU output only where the changes agree.
- `semver.requirement` and `semver.range` lower Cargo and npm forms to
  alternatives of comparator lists. Prereleases require a comparator
  for the same major, minor and patch in the matching alternative.
- `bigdecimal` uses base 10^9 limbs. `cbor` preserves the full unsigned
  argument of a negative integer. `crc` supports custom models and
  incremental updates. The stage checks compare all three against
  independent arithmetic or byte models.
- `sketch` estimates membership, frequency and cardinality. Keep the
  Count-Min rows separately seeded. `algorithms` builds suffix order
  by doubling prefix ranks. Its cycle budget includes every callback.
  `stats` centers and scales samples for higher moments and checks
  tied rankings against pair counts.
- The [kernel notes](kernels.md#boot-data-and-file-formats) cover
  `devicetree`, `multiboot`, `tar`, `psf`, `packet` and ELF symbolization.
  Verify API examples and the `tween` curves with the [build checks](verification.md).

## Classic AVI

The [AVI module](../core/avi/avi.rv) works on file prefixes, packet headers and payload sizes. Keep file I/O in the caller so a writer can spool encoded chunks once. The four-byte `movi` tag counts towards the list length and index offsets. The pad after odd-sized payloads counts towards the following offset and is excluded from the stored payload length. For fixed-size video streams, accept only one sample per nonempty packet; null packets remain repeats. Reject CorePNG `PNG1`, whose delta frames break the independent image contract. Write legacy PCM only for mono or stereo at 8 or 16 bits without extra precision or speaker fields.

For uncompressed `BI_RGB`, derive the required packet size from the DWORD-aligned stride. FFmpeg can omit the pad bytes in `biSizeImage` while including them in every packet. The signed bitmap height selects row order. The main AVI header always carries the positive height. Emit `00db` in both movie and index for `bitmap` chunks and recognize `00dc` from other writers. BGRX padding never supplies alpha.

Run `python3 tools/contracts.py stdlib.avi --stage 2 --cases 256 --sdk-coverage`. The [contracts](../tests/contracts/stdlib/avi.rv) include a two-frame FFmpeg fixture with audio first and check the index against explicit bytes.

## Application runtime

- Keep the parallel entry point and the default `block_on` on the same `block_on_native` driver. The optional shared runtime uses its own `block_on` and can still enter RustV for a borrowed call. `trace::Site` implements `Display` to write frames straight into the diagnostic. Check both schedulers with `python3 tools/contracts.py stdlib.runtime_dispatch --stage 2 --cases 64`, then repeat with `--sdk-coverage`. Run `python3 tests/stages/runtime_sites.py` for full panic messages.
- [native_runtime.rs](../bootstrap/native_runtime.rs) keeps the crate-wide unsafe-code ban and includes the seed runtime and generated `rustv_std.rs`. The executor, callbacks, trace registry and Unix file operations live in [stdlib/runtime](../stdlib/runtime/). Use `RUSTV_CORE_DIR` so generated files work in portable and isolated builds. Generated web modules need `runtime_callbacks.rs` too.
- `tools/build_portable_sdk.py:generate_runtime` is shared with `tools/package_native_sdk.py`. The core profile needs all the task and clock sources even though it omits the module library. `tests/compiler/generated_sources.py` checks both profiles. Run the [executor tests](../tests/programs/runtime/executor/) after `make compiler`.
- The [probe sink](../tests/contracts/runtime_probes.rv) is test infrastructure. It must stay outside the measured runtime to avoid injecting a coverage call into itself. The serial and parallel entry points use distinct [prelude sources](../stdlib/prelude/) so the coverage keys identify each implementation.

## Native module registries

- [Full](../stdlib/modules/lib.rv) and [standalone](../stdlib/modules/standalone.rv) registries lower to `rustv_modules.rs` and `standalone.rs` under `build/`. Cargo includes the first via `bootstrap/native_library.rs`. Keep the second beside the shared fragments when compiling without Cargo. Avoid relative Rust module lookup in generated files. Use the source path in the manifest and the generated filename in `include!`.
- Keep platform variants of a function in distinct source files, as for the [TCP connector](../stdlib/modules/platform/tcp_open.rv). The coverage map keys bodies by file and function. Combining multiple implementations in one slot would conflate execution on different targets.

## Host operations for command applications

- `make check-standalone-sdk` exercises `sdk_path()` with and without `RUSTV_SDK`. `tests/sdk/standalone.py` selects a separate PDF inventory, then checks the Linux converter and snapshot protocols using `tools/contract_engines.py`. No display session or installed document renderer is needed for these tests. Actual conversion needs matching engines.
- Cross-check the standalone libraries with `-Dwarnings` on FreeBSD and NetBSD as well as the distributed targets. The temporary entry adapter returns `Unsupported` for exclusive publication where no atomic move primitive is wired up. Never substitute a check followed by rename.
- `std service` uses the same per-user state, JSON and process adapters in both SDKs. Keep `wait_readable` in `platform/unix_poll.rv` so a command can wait for startup without the display adapter. `make check-standalone-sdk` checks status in a relocated base kit. Exercise startup, rollback and removal with `python3 tests/library/service_schedule.py build/standalone-sdk/rustv`.
- [Shared adapters](../stdlib/modules/bindings.list) include file I/O, clocks, logging, errors, tasks, digest streams, identifiers and record conversion. The manifest drives both SDKs and the portable builder. A filename maps to one `host_<stem>` regardless of directory. Keep the import graph in `command/files.rv` and platform guards in sync with the manifest. `mk/playground.mk` selects only the browser adapters.
- `tools/docs_api.py` follows native adapter paths and nested record exports. `python3 tests/compiler/stdlib_sources.py` checks attribution including `fs.Change`.

## Command definitions

`core/cli/cli.rv` supplies the 42 argument and command builders. The public
`cli.Argument` and `cli.Command` types keep all fields private. Represent
recursive children with a list so old and derived definitions can share
storage. `core/cli/cli_validation.rv` checks the finished definition at the
point of use so modifiers can replace intermediate choices or ranges.
It checks names before relations and each child before its next sibling.
Run `python3 tests/sdk/sdk_cli.py` and `python3 tests/sdk/docs.py` to compare
diagnostics across consumers in `tests/programs/runtime/cli_builders.rv`.

`cli.Matches` in `core/cli/cli.rv` is an opaque RustV record. Its typed lists
retain source order and native paths. Track explicit presence separately
from defaults. The child list contains at most one canonical name and its
matches. `core/cli/cli_parse.rv` defers validation of detached values until
the next recognized option or end of input to preserve error precedence.
`core/cli/cli_usage.rv`, `core/cli/cli_suggestions.rv` and `core/cli/cli_help.rv`
render the same diagnostics in the SDK and playground. Keep the CLI
sources in the stage comparison and run `tests/programs/runtime/cli_parser.rv` on both
targets after changing value handling or formatting.

Check a live switch's explicit `requires` before suppressing an absent
argument's own implicit requirement for a conflict or override. Otherwise
`--stdin --check` can pass with no `--file` even when `--check` needs it.
Check only switches still present after overrides. Reproduce both argument
orders and a removed requirement with `build/rustv1 run tests/programs/runtime/cli_parser.rv`.

`stdlib/modules/command/cli.rv` adapts process arguments, output, non-Unicode
paths and terminal dimensions. For attached file options, strip the
recognized prefix from the original native argument so a lossy display
string never replaces path data. Run `python3 tests/sdk/sdk_cli.py` to
exercise these paths in `tests/programs/runtime/sdk_cli.rv` and
`python3 tests/stages/terminal_detection.py` to check help wrapping in a
pseudo-terminal and the fixed-width override.

The CLI needs `path` and `path_text` in the playground. These conversions
perform no device I/O, so all runtimes share them in `bootstrap/pure.rs`.
Keep their synchronous coverage in `tests/compiler/synchronous.py` and check the
inventory with `python3 tests/stages/capabilities.py`.

`core/cli/cli_completion.rv` assigns IDs to commands and value menus. The
four renderers for five shells quote data separately from script syntax.
Keep the same order for `cli.rv` then sorted `cli_*.rv` in both SDK builds
and the stage comparison. `python3 tests/sdk/sdk_cli.py` runs the generated
scripts with available shells and `tests/sdk/docs.py` exercises the model in
the playground.

`core/cli/cli_manual.rv` renders section 1 roff in the SDK and
playground. Keep control arguments on a single line and escape leading
dots in text. Include the extra source in `mk/library.mk`, stage comparison
and `tools/build_portable_sdk.py`. The browser dispatch is in
`playground/wasm/bridge.rv` and `playground/sdk.js`.

## Usage patterns

`core/docopt/docopt.rv` compiles each usage line to groups in child-first order.
Expand `[options]` with the repetition rules known at that line. Later
lines can change a key's result shape. Keep the alternatives independent
when determining which keys can occur twice. Bare operands follow the
Unicode 16 uppercase-letter category used by the previous parser.

The matcher uses a stack for nested groups and a queue for repeated groups.
Keep the first path to a given input position and set of remaining and
optional flag counts. It wins ties even when another path captured different
values. Links into one list of spans avoid copying long captures on each
iteration. `stdlib/modules/docopt/adapter.rv` constructs `cli.Diagnostic` for the
native and WebAssembly SDKs. Run `python3 tests/stages/data.py` and
`python3 tests/sdk/docs.py` for `tests/programs/formats/usage_patterns.rv` on both targets.

## Identifier and QR dependencies

Public `std ids` functions live in `core/ids/ids.rv` with helpers in `core/ids/`. The [adapter](../stdlib/modules/identifiers/ids.rv) supplies process and thread state and the OS machine name. RustV code still calls clock, task and random services. Preserve the `result<text>` signature for `ids.cuid1` and the permissive shape checks for saved data. See [the migration notes](migration.md) and run `python3 tests/stages/cuid.py` and `build/rustv1 run tests/programs/text/identifiers.rv` after changes.

`core/qr/qr_data.rv` segments numbers, alphanumeric text, Shift JIS pairs
and arbitrary bytes. Recompute merge costs at the version 10 and 27
boundaries. `core/qr/qr_ecc.rv` interleaves short blocks before long ones.
`core/qr/qr_grid.rv` writes data in two-column strips, then evaluates all
eight masks in order. Equal scores keep the earlier mask. The output
checksums in `tests/programs/formats/qr_encode.rv` use unscaled RGBA with no border.

Build the `QR_SOURCES` in `mk/library.mk` with `emit-sync --inline` so the worker can import the
SDK image type. `stdlib/modules/qr/adapter.rv` supplies the platform raster limit
and constructs the returned image. Render a border in modules before
scaling. The last terminal row has an unused lower half even on a light
background. Run `python3 tests/stages/qr.py` and `python3 tests/sdk/docs.py` to check
the native and browser fixtures.

The [QR adapter](../stdlib/modules/qr/adapter.rv) shares the immutable RGB plane
from `stdlib/runtime/texture_adapter.rv`. `core/qr/qr_threshold.rv` applies a two-way moving
average and stores one bit per pixel. The finder traces four-connected
contours along pixel boundaries. Keep centers on this coordinate system
so a single-pixel module covers the interval from 0 to 1. The spatial
index in `core/qr/qr_groups.rv` limits each arm of a possible symbol to two
neighbors. `core/qr/qr_project.rv` uses timing lines to choose a size, then
alignment marks to refine the projection. Check skew, blur, scan order
and unbordered images with `build/rustv1 run tests/programs/formats/qr_scan.rv`.

`core/qr/qr_decode.rv` reuses the encoder's format bits and data positions.
`core/qr/qr_repair.rv` restores interleaved blocks and verifies every corrected
syndrome. Retry a reflected grid on format or block failure before
interpreting payloads. The version 21 case in `tests/programs/formats/qr_read.rv` needs
an alignment center at 94, as in the encoder, to recover a partially
erased message.

## Integer arithmetic

The `integer` bound and its host traits in `bootstrap/scalar.rs` cover all eight integer types. Shifts reduce the count modulo `T::WIDTH`. Preserve unsigned bit patterns at the source width for base formatting and use signed mathematical values for checked conversions. `core/math/math.rv` adds the high bits with a carry from the low bit. Its low product splits off one bit before multiplying so every signed intermediate fits. The overflow check divides the wrapped product by a nonzero multiplier, handling the signed minimum divided by -1 separately. Keep the low product independent so wrapping arithmetic avoids that division. Run `python3 tests/stages/integer_math.py` to compare both signs at each width, both floating-point precisions and `no_std` slices.

Run `python3 tests/stages/widths.py` for all six narrow widths, C type spellings, constants, checked conversions, rotations and signed arithmetic. Use `python3 tests/stages/integer_math.py` for three-stage equality, every 8-bit pair, boundary cases at 16 and 32 bits, 4,096 pairs on each 64-bit type against a wide-integer reference, shifts up to the largest `int`, and freestanding code. Use `python3 tests/interop/native_library.py` for C99 and C++17 and `tests/sdk/language_programs.py` for native and compiled WebAssembly.

## Text algorithms

`core/text/text.rv` and `core/bytes/byte_search.rv` share the substring matcher
with byte buffers. A byte match on a nonempty UTF-8 needle is necessarily
aligned. Empty needles select the first or last caret. Pass readers to
the synchronous matcher so closures borrow the input. Walk two byte
positions for scalar windows and keep simple slice bounds so
`RvRead::rv_text_slice` copies only the selected bytes.

`bootstrap/synchronous.rs` compiles text once per standalone module.
The SDK reuses that implementation through the Unicode runtime and
`stdlib/modules/text/values.rv`. `core/text/text_storage.rv` computes `byte_len` through a full view, including for callbacks. The backing store supplies both bounds from one string. Direct length reads in `compiler/reads.rv` borrow stable values or evaluate a temporary once. Run `python3 tests/stages/buffer_reads.py` and `python3 tools/contracts.py stdlib.text compiler.reads --stage 2`. Convert lists at the boundary. Keep
the `SplitPair` type and its Rust traits in `text_types.rs` and
expose only its fields to RustV. The playground calls the same code
through `playground/wasm/strings.rv`. Preserve the early-exit loop paths
in `playground/segments.js` and carry parsed 64-bit words as decimal
strings in JSON.

`core/text/text_case.rv` uses the Unicode 18 property trie and translation
pool in `core/text/unicode_case.bin`. Lowercasing a whole string delays
a possible final sigma until the next significant character. Lazy
views map one scalar at a time. `core/text/text_segments.rv` and the browser adapter use
`_case_one` and preserve U+0000 by marking unused positions with
0x110000. Use `bootstrap/assets.rs` to supply bundled data in a
separate namespace for each embedded module. This keeps library
lookups independent of application files and works offline.
`tests/compiler/synchronous.py` includes a same-name project asset.

Run `python3 tools/contracts.py stdlib.text --stage 2` for character
edits, controls, overlapping matches and radix round trips. Check
`tests/programs/text/text_edit.rv` natively and in `tests/browser/docs_worker.cjs`, then
run `python3 tests/compiler/synchronous.py` to test standalone imports.

## Exact amounts

[`std decimal`](../docs/api/decimal.md) keeps the unscaled magnitude in
least-significant-digit order. Zero has no digits and keeps its scale.
[The implementation](../core/decimal/decimal.rv) uses wider temporaries for
alignment, products and division. Keep the entire remainder until the
rounding decision. `sum` checks only the final width to allow cancellation.
`allocate` uses the same division and resolves equal fractions by input
index. Its total weight may exceed a machine word.

The shared binary floating-point reader is `core/text/decimal_parse.rv`.
Keep the two file stems distinct because the synchronous compiler and
coverage tools resolve sources by name. Run
`python3 tools/contracts.py stdlib.decimal stdlib.text_decimal --stage 2`,
`python3 tests/stages/decimal_text.py` and `make check-examples`. The
[contracts](../tests/contracts/stdlib/decimal.rv) check signed boundaries,
scaled integer identities, ties and which recipients get the extra units.
Every reviewed case also uses `trials`. Fixed examples alone cannot show
that generated inputs reached an operation. Run `make build/contracts/test-lab`
and `build/contracts/test-lab --verify-catalog` before editing the review list.

## Shared text storage

`stdlib/modules/types/text_types.rv` defines the shared `text.View` representation.
`core/text/text_storage.rv` owns builder edits and view offsets. `stdlib/modules/text/text_storage.rv` provides allocation, byte loads and copy-on-write primitives. Forward the capacity query in tail position so a temporary clone does not force a copy. `tests/stages/text_storage.py` checks the allocation through 120 appends. Only make a subview after checking both UTF-8 boundaries relative to the current view. Keep the entire backing buffer alive while any view references it. Unique builders update in place. Preserve snapshots by copying on a later edit. Inline the exact same storage implementation in `bootstrap/synchronous.rs`.

`core/unicode/unicode.rv` converts typed UTF-16 units and rejects positions inside scalars and surrogate pairs. `core/unicode/unicode_views.rv` returns grapheme and word subviews. The SDK reexports the embedded view type so it can move whole vectors at the boundary.
In `core/text/text_views.rv`, reuse the prepared byte matcher for every field
and trim from both ends at scalar boundaries. Join views by reserving
the total size before appending. Keep the builder unique after the
reservation so its first append can reuse the allocation. Run `python3 tests/stages/text_storage.py` to check shared addresses through an embedded host, snapshot behavior, overflow and Python UTF-16 comparisons. The Unicode module targets native and compiled web. The text module also supports embedded code.

Synchronous hosts can import the five UTF-16 conversions from `core/unicode/unicode.rv`. Keep the allowlist in `bootstrap/parser.rs` aligned with that source. A regular program importing `unicode` still needs the native executor for segmentation, normalization and width tables. `tests/stages/synchronous_utf16.py` checks emitted code and diagnostics without those dependencies.

## UTF-8 byte reads

`text_byte_at` and `byte_at` in `bootstrap/pure.rs` share a checked index conversion. Keep values beyond `usize::MAX` out of bounds on compiled WebAssembly. The parser borrows a local or field only for a simple offset. A computed offset may change the original binding. `tests/stages/borrowed_reads.py` and `tests/programs/text/text_bytes.rv` cover both paths, callbacks and shadowing. The RustV syntax and type parsers use this public operation in place of a private host function.

## Ordered sequence callbacks

`core/seq/seq.rv` defines 56 operations. Keep generic parameters in declaration
order for explicit calls and stored references. `seq.merge_by` computes every
left key before any right key and takes the left item first on ties.
`seq.group_by` takes a group out of the map during an append to keep the list
uniquely owned. `seq.generate` obtains an empty list from the private
`reserve` host in `stdlib/modules/types/seq_types.rv`. A second live copy would
lose the reservation on the first append. Keep the target index limit even
for zero-sized elements. `seq.Partition` is read-only in `tools/docs_api.py`.

Run `build/rustv1 run tests/programs/collections/seq.rv` for bounds, snapshots and short circuits.
`build/rustv1 run tests/programs/concurrency/seq_async.rv` checks callbacks that suspend in a
spawned task. Use `python3 tests/library/standard.py` for search order and
`python3 tests/stages/library_functions.py` for stored callbacks.

The interpreter runs the same source through `tools/build_docs.py`. Only
bundled SDK fragments can declare a host function. `playground/seq.js`
checks the playground size limit for `reserve`. For at least 64 elements
it also maps ordered keys to ranks after invoking every callback once.
`playground/wasm/bridge.rv` calls the compiled RustV implementations for grouping,
counting and deduplication. Finish callbacks before acquiring the WebAssembly
request buffer because nested SDK calls can overwrite it. Run
`python3 tests/stages/queue_values.py` for `tests/programs/collections/sequence_groups.rv` and
`python3 tests/sdk/docs.py` to compare browser and native output.

## Boxed values

`bootstrap/value_types.rs` defines `RvBox<T>` as a newtype over an immutable `Arc<T>`. Share its definition and the value operations in `bootstrap/pure.rs` across native, synchronous and compiled web output. The dedicated wrapper keeps field access explicit. The scalar-only native ABI has no allocator. Use flat indices for unbounded chains because dropping the final references can recurse.

`tools/standard_signatures.py` reads declared parameter order and maps the relevant Rust bounds on the prelude’s generic free functions. Use `python3 tests/stages/boxed_values.py` to exercise every explicit prelude signature, shadowing, diagnostics, recursive evaluation, ordered sets, copy semantics and typed JSON.

## Binary records

`core/binary/binary.rv` uses absolute byte offsets and an exclusive end. A section shares the input buffer. Check a requested length against the available size before adding it to the offset, including for manually constructed readers. Unsigned LEB128 accepts only the shortest encoding. The tenth byte may only contribute bit 63. Signed values use ZigZag, including the minimum `i64`.

`Layout<T>` owns both conversion functions. Check the declared byte count on read and write. `Decoder<T>` uses width zero for framed bytes and positive widths for typed records. Keep prefix state across chunks and only join fragments at the end of a record. Each `feed` resets `items` but preserves the first failure. Check restored counts in `_pending_valid` before using them. An incomplete length can exceed the limit before its final byte determines the error. Validate fragment lengths in `_parts_valid` only when joining, to keep one-byte feeds linear. Translate loader errors to the stream's absolute offset. Run `python3 tests/stages/binary_layouts.py` for mixed-endian records, split points, malformed prefixes, fixed-width layouts and arbitrary signed widths.

Run `python3 tests/stages/binary.py` for fixed widths in both byte orders, independent integer and frame vectors, all 256 tenth bytes, malformed sections, cursor offsets and the five reference examples. `tests/sdk/language_programs.py` includes `tests/programs/formats/binary_packets.rv` in the native and compiled WebAssembly checks.

## Intervals and selections

`core/ranges/ranges.rv` uses unsigned half-open spans. Set operations discard empty spans and merge touching neighbors. Coverage counts duplicates and scheduling keeps actual requests. The sparse index holds normalized spans with prefix offsets. The public type catalog supplies both native and synchronous aliases.

Run `python3 tests/stages/ranges.py` for boundary cases, native and synchronous examples, all 4,096 pairs of six-position sets and a maximum schedule oracle over 512 request lists.

## Optional and fallible values

`core/option/option.rv` and `core/result/result.rv` define all 60 functions. The native
wrappers, `bootstrap/synchronous.rs` and the browser worker use the same
sources. `playground/runtime.js` keeps the declaring program with a
callback. In the result module, `ok` and `err` construct values while
`result.ok` and `result.err` extract them. Preserve equality checks for
empty inputs even when execution switches to the library.
Regenerate the explicit parameter order with
`python3 tools/standard_signatures.py --write`. Preserve leftmost errors
in `zip`, `zip_with` and `collect`, stable order on both sides of
`partition` and payload types for empty outputs. Run `python3 tests/stages/outcomes.py`
and `node tests/browser/generic_bounds.cjs` for stored functions and callback selection.

`result.using` runs release once after a normal or typed error return from the body, including `?`. It preserves the body error first. A panic or a dropped future can interrupt the protocol. Run `python3 tests/stages/validation.py` for callback order, `examples/channel_cleanup.rv` and all 1,093 rows of up to six entries with one success state and two error states.

## Structured errors

The detailed APIs in `stdlib/modules/{lib,net}.rs` and `stdlib/modules/io/{io_stream,io_writer}.rs` attach the operation to an immutable root that owns the original `std::io::Error`. Keep the legacy conversions at the boundary via `Error::plain`. An OS number can be absent and is never the portable key. `python3 tests/stages/detailed_errors.py` checks system failures, timeouts and EOF. For a reserved loopback port check the underlying refusal code. Some hosts silently drop these packets. Accept RustV's deadline only after the full wait and an independent native connection timeout to that same port. Its lint fixture exercises the expression slots collected by `bootstrap/parser.rs` and resolved after solving in `bootstrap/inference.rs` only for `rustv lint`. Do not infer discarded results from function names.

`core/error/error.rv` builds, walks and formats immutable layers. `stdlib/modules/error/error_host.rv` unlinks unique layers on drop. Only `stdlib/modules/error/error_io.rv` in the native SDK retains the original OS error. Use a zero-sized `NativeCause` for synchronous and WebAssembly programs. The native and WebAssembly adapters in `stdlib/modules/error/error.rv` reuse the synchronous formatter for `Display` and expose the async ABI. `emit-sync --use-runtime crate::error` imports the shared prelude through that module so its `use std error` resolves to the same handle. Build `core/runtime/error_context.rv` as an async module for native callbacks and include its source alongside `core/error/error.rv` in `bootstrap/synchronous.rs`. Attach metadata by copying the outer layer only. Traverse, format and drop long chains iteratively. The compiler supplies the hidden location for `error.here` and `error.trace`, so `tools/docs_api.py` publishes their source signatures before scanning the RustV bodies. Keep success values in the host's `map_err` adapter so a successful trace needs no source allocation or `Clone` bound. RustV stores a located context in one layer. Use `python3 tests/stages/structured_errors.py` for aliases, nested sites, Unicode, shared causes, 20,000 contexts and the exact reference output.

Native API topics can follow the RustV block with a `text` fence. Confirm that output with `tests/stages/library_reference.py` in a focused test. Both HTML manuals label it as program output. Verify nested generic calls and links with `node tests/browser/docs_api.cjs` and the script-free output with `python3 tests/sdk/docs_read.py`.

## Sample statistics

`core/stats/stats.rv` implements finite sample operations and `core/stats/stats_series.rv` computes running population summaries and medians. `stdlib/modules/stats/series.rv` shares list snapshots with the synchronous code. `stats_types.rs` supplies the fused multiply-add to recover the division remainder in a compensated mean. The column worker uses the same median on its private values. Both run on native, synchronous and compiled WebAssembly targets. `core/stats/stats_columns.rv` owns table selections, batch validation, repeated-handle merges, frequency counts, modes and ranking. Keep `Rows` bound to the native CSV rows to avoid copying the outer list. Check the widest requested column against the shortest input row before taking the lock. Each merge first snapshots the source and releases its lock. A ranking holds an immutable count map while the table can accept more rows. A limited result keeps only the best requested keys. Run `python3 tools/contracts.py stdlib.stats --measure-stdlib` and `python3 tests/stages/data.py`.

In `core/stats/stats.rv`, `_totals` uses base 2³² digits for each sign and
the weight sum. Finite samples have at most 2,098 bits in units of
2⁻¹⁰⁷⁴. Doubling the numerator supplies the final rounding bit.
`_divide_sample` divides by an ordinary window length one digit at a
time. `_rounded_total` also handles exact products and large divisors.
Moving windows add the opposite of each outgoing value. A single
floating correction loses the unit in `[1e200, 1e100, 1, -1e200, -1e100]`.
Keep products exact too. With weights `[3, 1, 5]`, normalizing first
loses the small term in `[2⁶⁰, -3 × 2⁶⁰, 1]`. Run
`python3 tools/contracts.py stdlib.stats_inputs --stage 2 --seed 73161 --cases 512`
for cancellation, subnormals and both sides of the overflow tie.

`_Sum` in `core/stats/stats_columns.rv` holds exact signed totals as two words until the first float. A u64 count of i64 inputs cannot overflow a signed 128-bit sum. Preserve a sticky bit for any discarded nonzero digits before converting the high 64 bits to binary64. Rounding the words separately can double-round near a midpoint. `test_stats_column_totals` in `tests/contracts/stdlib/stats.rv` checks both sides of the tie at 2⁶⁵ and repeated doubling near the count limit.

`core/stats/stats_fields.rv` promotes a column from integers to reals, text and bytes. Preserve raw byte extrema when an early prefix looks numeric. `core/stats/table_summary.rv` handles extrema, population moments and batch merging. The worker adapter in `stdlib/modules/stats/table.rv` takes the cell out of its slot while updating it. Cloning on every row would repeatedly detach its frequency map and median list. The two SDK builders emit the shared synchronous runtime from `core/native/native_core.rv`. Empty batches must preserve the populated side. Run `python3 tests/stages/data.py` to check finite and overflowing populations, mixed byte fields and the optional treatment of missing values as zero. The compiler checks table calls and types at the source in synchronous and compiled web builds, including aliases. Keep the `n - 1` sample denominator separate from the existing population API.

The median reads the caller's snapshot without allocating an input-sized copy. After checking finiteness and order it counts buckets of up to eight bits and keeps the extrema of each one. This gives linear worst-case time with three 256-entry arrays. On a busy Linux x86-64 host, 13 interleaved optimized runs on 250,000 values took about 22 ms for random order and 4 ms for sorted order, against 7 ms each for the old host selection. Recheck on the application workload. The time cost of scanning a large unsorted list is a tradeoff for bounded scratch space.

Rolling summaries combine adjacent block suffixes and prefixes, avoiding cancellation when a large outlier departs. Check the private `_partial` update with `build/rustv1 check --fast --lib core/stats/stats_series.rv` and run `python3 tools/contracts.py stdlib.stats --measure-stdlib`. A private partial can temporarily scale an overflowing variance by 2⁻⁶⁴ until the complete window is checked. The public series always checks the final variance. Bounds use monotone queues. Quantiles sort indices once and maintain a Fenwick tree of active ranks.

Run `python3 tests/stages/stats_windows.py` for 5,352 windows compared with Python, extreme magnitudes, input validation, synchronous hosts and executable examples. Run `python3 tests/stages/stats_numeric.py` for the three-stage edge cases, 1,920 distribution checks, 5,073 comparisons with exact rational arithmetic and the reference programs. `tests/sdk/lantern_component.py` checks the same edge cases in compiled WebAssembly.

## Complex arithmetic and integration

`core/numeric/numeric.rv` uses double precision throughout. Normalize a complex divisor before squaring, use a scaled principal square root and recover the smaller real quadratic root from the product. Polynomial coefficients start at degree zero. The empty list denotes zero. Adaptive Simpson quadrature splits an absolute error budget, reuses parent samples and caps the number of callback evaluations. The error estimate assumes a smooth integrand.

For `quadratic`, split the squared scale across both coefficients using their biased exponents. This keeps the product finite when one coefficient is subnormal and the other is near the largest double. Near cancellation, recover the errors in both products before classifying the roots. `tests/programs/math/quadratic_cases.rv` exchanges bit patterns with `tests/stages/numeric.py` so the reference can use an exact rational discriminant. `tests/programs/math/numeric.rv` also exercises these boundaries on native and compiled WebAssembly targets.

Keep the `mut fn` marker on RustV library callbacks in `tools/docs_api.py` and the generated signatures. `bootstrap/standard_types.rs::action_arity` and `bootstrap/declarations.rs::callback_slot` route them through the same lending callback adapter as source functions. Host task retries and Lantern updates keep their own ABI. Run `python3 tests/stages/numeric.py` for callback order, forwarding, function values, limits, signed zero, scaled inputs and independent arithmetic checks.

## Linear algebra

`core/matrix/matrix.rv` uses row-major `f64`, compensated dot products and partial row pivoting. LU reports a zero pivot as `ok(none())`. Least squares applies Givens rotations to the design matrix and target together. Check dimensions before indexing raw records. Embedded modules also need `seq` for allocation and row grouping.

Run `python3 tests/stages/matrix.py` to compare all 512 binary matrices of order three with exact arithmetic and 64 scaled line fits with rational coefficients. It also checks the reference examples, imported record types, malformed shapes and embedded output. `tests/sdk/lantern_component.py` runs the compiled web fixture.

## Unicode boundaries

The native and compiled WebAssembly libraries share Unicode 18.0.0
data. `core/unicode/unicode_grapheme.rv` handles extended clusters using
[UAX #29](https://www.unicode.org/reports/tr29/). Both eager and lazy
traversal call `_read_cluster` on a shared view. The sequence adapter in
`stdlib/modules/unicode/adapter.rv` keeps an independent byte cursor for each
traversal. Keep the suffix state for combining characters, Indic linkers,
emoji and regional indicators. The terminal boundary is always valid.
`core/unicode/unicode_words.rv` and `core/unicode/unicode_sentences.rv` compute byte
ranges before filtering for letters and numbers. Keep the raw and
significant preceding scalars separate so format characters never
hide a paragraph break. The lookahead for abbreviations runs only at
the end of a possible terminator sequence.

`core/unicode/unicode_width.rv` measures presentation sequences inside each
cluster. `core/unicode/unicode_columns.rv` reuses that measurement when fitting
or wrapping text. The native and browser CLI call the same RustV code.
CSV tab stops measure each printable scalar instead. If `_utf8_point`
in `core/bytes/utf8_decode.rv` rejects a sequence, the whole cell counts by
bytes. Run `python3 tests/stages/csv_tabs.py` for that distinction.

`core/unicode/unicode_normalize.rv` implements all four normalization forms
from [UAX #15](https://www.unicode.org/reports/tr15/). Use quick-check
properties and combining order to recognize normalized input. Fall
back to comparison for a possible composition. Expand direct mappings
on a stack and sort each out-of-order run stably before recomposing.
An uncombined mark blocks composition at its own class. Hangul uses
the arithmetic rules. The mapping pool skips composition exclusions
and groups eligible pairs by their first scalar.

`tools/unicode_tables.py` reads a local
[UCD.zip](https://www.unicode.org/Public/18.0.0/ucd/UCD.zip) and checks
the version by digest. Run `python3 tools/unicode_tables.py build/UCD.zip`
to verify the tables and add `--write` for intentional updates. Store
the shared blocks and mapping records in `core/unicode/unicode_*.bin` and the case table in `core/text/unicode_case.bin`. Compile
them into `build/unicode_text.rs` with `embed_bytes` so the SDK has no runtime data path. Keep the data license
in `core/unicode/LICENSE.unicode.txt` with SDK and application notices.
After rebuilding, run `python3 tests/library/unicode_conformance.py build/UCD.zip`
to check casing and alphanumeric membership for every scalar, raw
boundaries, filtered public results and the normalization
invariants for all five columns of each test case.
Pass `--emoji build/emoji-test.txt` with the matching [emoji test data](https://www.unicode.org/Public/18.0.0/emoji/emoji-test.txt)
to check cluster counts and truncation for every entry, plus width in
both modes for fully qualified emoji and components.

Keep existing `text` scalar and byte operations available in freestanding synchronous embeds. A Unicode range is half-open and counts extended grapheme clusters. Byte conversion accepts the final boundary. For column formatting, measure clusters with the same rule used when splitting.

Run `python3 tests/stages/unicode.py` for grapheme boundaries, display width, reference examples and comparisons with Python normalization. `tests/sdk/lantern_component.py` checks the compiled web program. After changing dependency versions, update both lockfiles and the offline archive receipts, then run `python3 tests/sdk/vendor_sources.py`.

## Algorithms

`core/algorithms/algorithms.rv` implements key-based binary searches, Knuth–Morris–Pratt matches, stable radix passes on positions, three-way selection with a sorting fallback and checked combinatorial counts. Reduce each denominator before multiplying in `choose`. Generators use `iter.unfold` to retain only the current state. Distinguish input positions unless generating unique permutations. Empty selections and a product of zero pools yield one empty list.

Run `python3 tests/stages/algorithms.py` for Python bisect, sorting, rank, count and itertools comparisons, key evaluation order and short prefixes from large inputs. `tests/stages/module_targets.py` checks the embedded dependency on the iterator module.

## Lazy iterators

The fallible transformations in `core/iter/iter.rv` return streams of results. Emit the first error once with an empty tail. `try_collect` and `try_for_each` stop at the first error. `split_at` returns a prefix and an unconsumed tail. Keep lazy callback aliases separate from the borrowed terminal callback slots in `bootstrap/operations.rs`. Run `python3 tests/stages/iter_pipelines.py` for pull counts, empty and long inputs, seven reference programs and 1,980 comparisons. The native and compiled WebAssembly fixture is registered in `tests/sdk/language_programs.py`.

`core/iter/iter.rv` implements lazy sources and transformations with stored function values. The item and tail travel together. Do not prefetch past a loop exit. Each traversal starts at the original snapshot and can repeat effects. `fold` and `try_fold` borrow their callbacks. The other callbacks can outlive a call.

When `std iter` is imported, `bootstrap/parser.rs` emits loops over `Advance` from `stdlib/modules/types/iter_types.rv`. Both the ordinary iterator adapter and the lazy cursor preserve labelled exits through `try`. Keep native, synchronous and compiled WebAssembly forms in step. Run `python3 tests/stages/iter.py` for observable pull counts, references, ordinary collections and independent slice comparisons. `tests/sdk/lantern_component.py` runs the same fixture in WebAssembly.

## Bounded collections

Keep native, synchronous and compiled web collection extensions after `// @compiled-only` in `core/collections/collections.rv`. The manual lists the entire file but includes only its shared prefix in the example runner. The interpreter lacks compound bitwise stores and process-local hashing. Verify both sets with `make docs`, `python3 tests/sdk/docs_read.py` and `node tests/browser/docs_api.cjs`.

`core/collections/collections.rv` grows a ring only while new slots are needed. Head is the oldest element. Clear a popped slot to release the old value. Capacity zero returns any pushed item as displaced. Bitsets number the least significant bit of word zero first. Mask padding on complement so count and iteration remain valid. Keep `bitset_from` validation ahead of storage allocation. A bad index can follow a long valid prefix, and an invalid request must return `none()` even when the requested storage would exceed the process limit. Check the native and synchronous aliases against `bootstrap/library_types.api`. `python3 tests/stages/rings.py` checks wraparound, snapshots, 64-bit boundaries and the manual examples against independent models.

## Ordered collections and graphs

The optional fourth column in `bootstrap/library_types.api` records comparison support for exported RustV declarations. `none`, `eq` and `ord` distinguish plain, equality-only and ordered records. A missing column means the native implementation supplies the type. Keep `tools/standard_signatures.py` and `tools/docs_api.py` aligned on the source list. Test all declared comparisons with `python3 tests/stages/library_types.py` and the six built-in integer keys with `python3 tests/stages/ordered_types.py`. The grid storage order is row-major. Cell keys compare in declaration order, with the column first.

The manual derives collection exports from the RustV implementation. Keep the output blocks in `docs/api/collections.md` in sync with the three native stack and multimap examples in `tests/stages/ordered_collections.py`. `tests/stages/library_reference.py` accepts either runnable or native RustV fences and checks any documented output against the native expectation.

`core/collections/collections.rv` defines stacks and ordered multimaps. `core/graph/graph.rv` uses ordered maps and sets with iterative traversal. Raw adjacency maps can omit destinations. Keep public types in `bootstrap/library_types.api`, generated signatures in `bootstrap/standard.api` and generators in `mk/library.mk`, `bootstrap/synchronous.rs` and `tools/build_portable_sdk.py` in step. Register every new guide in `docs/api.md` and `tools/docs_guides.py`.

Run `python3 tests/stages/ordered_collections.py` for 400 generated operations and `python3 tests/stages/graph.py` for independent results on all 512 directed three-node graphs. `python3 tests/stages/graph_analysis.py` enumerates all simple paths, cycles and two-colorings on those graphs, then checks a 4,097-node chain. Each suite runs its native manual examples.

In `core/graph/graph.rv`, `reachable` includes zero steps. Transitive `closure` requires positive length, so self-edges denote cycles. DAG reduction searches only from branched vertices, avoiding quadratic storage on chains. Keep traversal iterative and preserve key order for ties. `tests/sdk/lantern_component.py` checks the installed WebAssembly runtime.

## Streaming file operations

[`io.save_file`](../core/io/io.rv) stages one complete buffer with
`with_writer`. This lets the same application recover from a failed save on
disk or a rejected browser download. Keep the original `write_bytes`
failure behavior for existing programs. In the browser validate the name
and size with `_web_download` before replacing the pending offer. The
compiled worker uses `web/runtime/game.rv`. The playground calls the same
RustV policy through `playground/wasm/bridge.rv` and copies only the chosen
payload in JavaScript. Check `python3 tools/contracts.py stdlib.io --stage 2`,
`node tests/browser/web_console.cjs build/rustv1` and `make check-docs`.

`core/io/io.rv` represents `Reader` and `Writer` as private optional handles. An absent handle denotes the process stream. A closed or expired file must keep its handle to prevent accidental fallback to stdin or stdout. `python3 tests/library/streams.py` checks the three terminal queries with separate redirections.

The module runs native line, JSON Lines and chunk folds. Count lines from one and byte offsets from zero at the current cursor. Stop on an error before requesting another value. Reuse `io_stream.rs::bounded_line` for `fs.lines` and direct reads. A retained reader discards an oversized record through its delimiter to allow recovery. A producer that ends on error can stop immediately.

`stdlib/modules/io/io_handle.rv` separates owners from weak scoped copies. The lifetime token prevents starting more operations during cleanup. Only the owner can close or publish. Keep locks on workers, outside callbacks. See `tests/stages/io_scopes.py` for escaped handles, cancellation from Rust, copy boundaries and the native reference programs. Also run `tests/library/streams.py` and `tests/library/file_streams.py`. File APIs remain native.

## GNU tar output

`core/archive/archive.rv` emits GNU headers with zero owner IDs and timestamps.
Keep the long-name and long-link records in that order. Their payloads
include one NUL and use the original path spelling with native separators
converted to slashes. The short name has a UTF-8-safe fallback. The
checksum counts eight spaces. The stream ends with two zero blocks.
The writer hands the host a list of buffers so the caller's file bytes
can pass directly to the compressor. A failed member must invalidate the
shared output even if validation failed before the first write.
Keep member names portable across extraction hosts: reject drive prefixes
everywhere and reject backslashes on non-Windows hosts. Windows input
backslashes are converted to archive slashes before validation; link targets
retain their existing policy. `core/tar/tar.rv` applies the same member-name
boundary to both parsing and encoding, and rejects NUL in PAX names,
links, users and groups so a native file API cannot truncate returned
text. Check
`tests/contracts/stdlib/platform.rv`, `tests/contracts/stdlib/tar.rv`,
`tests/stages/tar.py` and `tests/stages/archive_writer.py` after changes.
`tests/stages/archive_writer.py` uses the independent zstd executable and
Python tar reader. The full SDK supplies this module.

## XML events

`core/xml/xml.rv` reads UTF-8 fragments and files with one tokenizer. It
accepts open tags at EOF and checks closing names in stack order. A bad
reference leaves the next tag or reference available. Quote and delimiter
state survives input boundaries. Never expand entity declarations or
fetch external resources. The adapter in `stdlib/modules/xml/adapter.rv` runs one
event per worker call and holds a shared lock across every block it reads.
Move the cursor out of its slot during this call to avoid repeatedly
copying the open-tag stack. `tests/stages/xml_stream.py` covers aliases, split
delimiters, malformed input and deep nesting, including installed drivers.

## Typed CSV

Both SDK builders compile the synchronous codec from `core/csv/csv.rv`,
`core/csv/csv_columns.rv`, `core/bytes/byte_integer.rv`, `core/csv/csv_cursor.rv`, `core/text/decimal_parse.rv`, `core/text/decimal_shortest.rv`,
`core/csv/csv_float.rv`, `core/csv/csv_input.rv` and `core/csv/csv_output.rv`.
It runs inside workers without an async runtime.
`stdlib/modules/csv/format.rv` adapts lists and native workers.
Keep the playground's dialect field names in `playground/wasm/data.rv` in
sync with `playground/sdk.js`. `csv.Dialect` fields stay mutable and
`csv.dialect()` remains the way to construct the defaults.

`_scan` in `core/csv/csv_input.rv` returns one record or requests another
block. At EOF, supply a final block even if it is empty. It counts every
LF, including those inside a field with a custom record end. In CRLF
mode the next record starts just past the CR to keep existing index
offsets valid. The browser uses the same parser with a 16,384-field
limit in `playground/wasm/data.rv`. Run
`printf '[]' | node tests/browser/docs_worker.cjs` to check both limits.

Inside quotes, `_unquote` consumes an explicit escape in either quote
mode. In `_put_line`, count these extra bytes even before a delimiter
forces quoting, then include them only for fields that actually wrap.
Keep the implicit backslash prefix for embedded quotes distinct from
an explicit escape. Check trailing escapes and the following record with
`python3 tools/contracts.py stdlib.csv_records --stage 2 --replay 0`.

The scanner consumes one optional UTF-8 signature at stream offset zero.
Both `row` and the default byte writer in `core/csv/csv_output.rv` quote a
leading U+FEFF in the first field, since any record may start a file.
Check the distinction with `build/rustv2 run tests/programs/formats/csv_bytes.rv` and
`python3 tools/contracts.py stdlib.csv --stage 2 --replay 127`.

`tests/programs/formats/csv_bytes.rv` checks byte fields and all four quote policies on
the three targets in `tests/sdk/language_programs.py`. Use `--playground`
for the browser worker and `--web build/lantern-local/rustv1` for
compiled WebAssembly.

`core/csv/csv_cursor.rv` owns raw and typed reads, header replay, batch
limits and deferred errors. Return both the updated cursor and the
operation result, including on failure. A partial batch saves a single
error for the next data read. Header probes and zero skips preserve it.
Only cache a layout after all field names have been checked. Compare
mixed reads and aliases with `python3 tools/contracts.py stdlib.csv`.
Preserve the first row when probing a headerless input. A seek warms
the header cache before resetting the parser so validation keeps the
original width. `core/csv/csv_file.rv` implements the text-only reader as
an opaque record over the shared input. Its argument name `path` must
stay compatible with named calls. `tests/stages/csv_index.py` puts escaped
and doubled quotes across block boundaries and exercises repeated
headers, lookups and reads after errors.

The compiler emits `Record::csv_fields` in declaration order. Each
`Cell::encode` copies text or passes scalar bits to the codec.
`core/text/decimal_shortest.rv` uses exact midpoint bounds to produce the
shortest decimal at the original precision. If two candidates are
equally close, `core/csv/csv_float.rv` prefers the even digit. The plain
`text.decimal` spelling rounds that tie away from zero. Both candidates
read back to the same value. Promoting a single to a double first
would change its spelling. `tests/programs/formats/csv_typed.rv` checks signed zero,
subnormals, exponents and non-finite values on native and compiled web
targets. `core/csv/csv_file.rv` validates before opening a staged writer
and commits after a successful flush. It also stages index creation
through `io.with_writer`. The host keeps the output locked and reports
whether the previous schema matches. `core/csv/csv_output.rv` chooses the
header and checks widths across batches. Even an empty raw batch
selects the raw schema. On any failure the worker retires every alias.
Run `python3 tools/contracts.py stdlib.csv --stage 2` to check these
transitions against the in-memory codec.

`compiler/records.rv` and the seed in `bootstrap/parser.rs` generate
`Record::COLUMNS` and `Record::csv_record` alongside the JSON derives.
`stdlib/modules/csv/csv_typed.rv` restricts each cell to one scalar or optional
scalar and passes bits and text between RustV and generated records.
`core/csv/csv_columns.rv` checks names and values in input order, calls
the constructor in declaration order and collects the results. Transfer
its completed list to the SDK with `into_shared`. A stream caches
`_Layout` by record type. Preserve the one-based record number including
any header. `core/csv/csv_output.rv` fills 16 KiB blocks directly and allocates
an exact-sized line for an oversized row or stream. Pass locals to
`_put_line` so the compiler can move the accumulator. The last block
may have unused bytes. Copy only the prefix marked by `used`. `tools/docs_api.py` uses adapter signatures
for calls whose codecs borrow callbacks. Test with
`python3 tests/stages/csv_typed.py` and `python3 tools/contracts.py stdlib.csv`.
`core/bytes/byte_integer.rv` checks signed and unsigned field ranges, with an
optional hexadecimal prefix only for typed CSV. Statistics accepts decimal
integers, then tries the finite binary64 reader.
`core/text/decimal_parse.rv` reads bytes from a callback for JSON, CSV, statistics and text.
`_decimal` tracks up to 19 significant digits in a word. It validates
the entire exponent even for zero and keeps the last nonzero position.
Only a longer coefficient or an uncertain rounding decision needs a
digit list. Preserve the sticky digit after the 780-digit prefix.
CSV quoting uses the same grammar without rounding.
`core/text/text_decimal.rv` borrows the UTF-8 input and rejects nonfinite
results. `text.decimal32` and `text.decimal` use the binary32 and binary64
rounding intervals respectively. The compiler uses these spellings for
decimal literals. Keep support for nonfinite spellings in CSV. Check both widths
with `python3 tests/stages/decimal_text.py` and `python3 tools/contracts.py stdlib.text`.
The fast path represents every sixteenth power of ten with a 128-bit
significand rounded down. `_power` reconstructs intermediate powers,
losing less than three low units. `_product` drops a final word, so
the exact product differs by less than four units of the middle word.
If a carry could change the answer or a halfway case is ambiguous,
fall back to the exact coefficient. `tests/stages/decimal_text.py` recomputes
all 44 entries and verifies all 704 powers and the range of shifts.

For exact rounding, keep a prefix longer than any binary64 midpoint
and a sticky digit for a nonzero suffix. The largest midpoint numerator
has 54 bits and the largest power of five is 1075, so 780 digits suffice.

`core/text/text_decimal.rv` formats fixed and scientific fields from the
exact coefficient, rounding the final digit to nearest with ties to
even. A carry past the first digit increments the scientific exponent.
`tests/programs/text/decimal_text.rv` checks text against native conversions, including
subnormals, negative zero, each precision from 0 through 20 and a
nonzero digit beyond the retained input prefix.

In-memory operations also build in `web/runtime/lib.rv`. The host in
`stream.rv` supplies byte blocks, file handles and locks.
`core/csv/csv_index.rv` writes big-endian offsets and a trailer count,
validates the length before offset arithmetic and translates logical row
numbers past the optional header. `index_memory` keeps a shared list
of offsets in native order, so seeks need no serialization. Both modes
check the current data file size before jumping. The host retains the
original open data file and supplies metadata and seeks. Exercise both
header modes with `python3 tools/contracts.py stdlib.csv` and check
interoperability and invalid indexes with `python3 tests/stages/csv_index.py`. A change of record type or a
raw write to a typed stream must retire every writer alias before a file
can be committed.

Run `python3 tests/stages/csv_typed.py` for schema and file behavior, the three reference programs and a 512-row Python comparison. `python3 tests/stages/data.py` covers the existing raw streams. `tests/sdk/lantern_component.py` checks compiled WebAssembly output.

### Input migrations

`bootstrap/record_rules.rs` collects migration names before module binding, checks collisions against **all** canonical names, and keeps original offsets for the remaining type tokens. `bootstrap/parser.rs` checks scalar defaults with the constant evaluator and emits a typed missing-field initializer. The readers generated by `compiler/records.rv` for JSON and `Decoded::read_or` for CSV apply it only when the field is absent. `stdlib/modules/json/record_field.rv` forwards host field identifiers and missing-field requests, including for a generic type instantiated as an option. Type-directed reads retain direct numeric conversion and field paths. Keep aliases on the input side and use canonical names in `Record::COLUMNS`. In both file and memory readers, check each header through `_layout` before reading data, including a header with zero rows. `typed.rv` preserves the existing path for an unknown field and its list of accepted names.

Run `python3 tests/stages/schema_migration.py` and compare `tests/programs/storage/schema_migration.rv` under compiled WebAssembly with `tests/sdk/language_programs.py`. The browser frontend sends folded JSON defaults to the interpreter as metadata with the original field offsets. Run `node tests/browser/typed_json.cjs` after `make docs`. See [migration rules](../docs/language.md#migrate-json-and-csv-records).

## Typed JSON and streaming

`core/json/json_path.rv` handles JSON Pointer syntax for typed reads and edits.
Decode escapes left to right so `~01` becomes the literal key `~1`.
The root is empty and `/` addresses an empty key. All readers, including
borrowed `json.pointer` calls, reject malformed escapes and padded indices. `core/json/json.rv` uses `json.real`
for the borrowed numeric view and `text.fixed` for up to 20 places.
Run `python3 tools/contracts.py stdlib.json --stage 2 --cases 2048`
for generated pointer round trips, malformed escapes and numeric limits.
`tests/contracts/stdlib/json.rv` also compares decoded paths with keys
quoted by the JSON encoder, including every ASCII control. Count byte
columns on the failing line. A value decoded through a pointer has a
path but no input line. Replacing a field must preserve the old value.

`compiler/constraints.rv` lowers `T: json` to `rustv_modules::json::Record`. The `serde-records` feature accepts types with both Serde traits. Base portable and browser kits require `Pack` and `Unpack`. Building `rustv_modules` with `--no-default-features --features full` also uses those traits, including for Zstandard snapshots. The Cargo default features include `serde-records` for Rust hosts. The development compiler explicitly selects the native profile. Use `make serde-sdk` to pair the compiler with the Rust host profile. The SDK selects the generated implementation through `__rustv_record!` so Rust hosts need no additional compiler flags. Keep the bound checks in `compiler/types.rv`, `compiler/records.rv` and the seed in sync. Run `python3 tools/contracts.py compiler.type_inputs compiler.record_metadata --stage 2`.

`core/json/json_binding.rv` keeps raw source spans and dynamic values separate for typed reads. `json_groups.rv` binds object keys before colons, validates aliases and skips unrequested values. Use `math.from_int` and `math.from_i64` before widening an integer for an `f32` field. Rounding through `f64` first can lose the low bit. Check `tests/programs/formats/json_numbers.rv` in the compiled console as well as native builds. A raw numeric map key uses the original digits. A parsed key already has its escapes expanded. Keep the scan loop independent of the destination type. The callback borrows a slot until the read finishes, so it needs no allocation. Check `node tests/browser/typed_json.cjs build` with a compiled web SDK. Run `python3 tools/contracts.py stdlib.state_files --stage 2` to compare both inputs.

`stdlib/modules/json/events.rv` observes Serde reads of bytes and values.
Enter a field or index when its seed starts so punctuation errors stay on
the parent. On failure return events innermost first. `core/json/json_path.rv`
renders the path, type names and location synchronously using the shared
Unicode runtime. Keep the visitor on the Rust side while records use
Serde. `core/json/json_typed.rv` drives ordered fields, list boundaries, nesting
limits, byte locations and trailing-input checks. JSONL rows and stream
records share the original bytes. Bound lookahead at `src.end` even when
the next row begins with valid input. `stdlib/modules/json/input.rv`
adapts the scanner to the generated record visitors. Do not construct a map
before the visitor reads field names. A repeated name must still be visible.
`tree.rv` borrows a pre-parsed node for each visit and builds
`json.Value` fields directly. Keep the `serde_json::Value` conversions
for native host callers that still exchange their own JSON trees. The WebAssembly targets under `web/` and `playground/` use the RustV model directly. Keep the positional worker protocol in `playground/wasm/wire.rv`. It adapts SDK return types to the RustV token writer in `playground/reply.rv`. The writer checks remaining space before it returns a fragment. Discard a partial response on overflow. Check the exact 3 MiB boundary and the next request in `tests/browser/docs_worker.cjs` with `make check-docs`. The worker includes `model.rv` directly. Only `value.rv` includes the additional `serde.rv` traits for host and compiled web records. `playground/csv_input.rv` validates CSV settings and the dynamic TOML build uses `TOML_TREE_SOURCES`. Verify the playground dependency graph with `cargo tree --offline --locked --config build/vendor.toml --manifest-path playground/Cargo.toml`. The native host compatibility dependencies stay in the SDK manifest. Check both compact and alternate debug output against native JSON values with `python3 tests/library/json_snapshots.py`.
Run `python3 tools/contracts.py stdlib.json` and `python3 tests/stages/json_stream.py`.

`core/json/json_snapshot.rv` selects streaming buffer sizes up to 64 KiB, bounds
compressed and decoded transfers separately and requires a completed frame
before sync. `stdlib/modules/json/snapshot.rv` adapts native Zstandard and
Serde streams and atomically publishes the temporary file. The extra byte
read at the exact limit distinguishes EOF from a larger decoded payload.
`tests/contracts/stdlib/json.rv` exercises both limits and failed replacement.
`core/json/json_pages.rv` locates whole tokens in decoded pages. `_write_json_string` streams both direct and Serde snapshot strings in UTF-8 pieces up to 8 KiB. It borrows the original bytes to find the split before copying the piece. Check `python3 tools/contracts.py stdlib.state_files` and `python3 tests/library/json_snapshots.py`. Carry the UTF-8
byte column, quote and escape state across refills. The typed visitor in
`stdlib/modules/json/input.rv` reads a page at a time and the RustV scanner
walks unrequested containers iteratively. Retain field bytes only for a
host that requests `RawValue`. Run `python3 tests/library/json_snapshots.py` to
exercise split tokens, deep ignored fields, limits and diagnostics.
`stdlib/modules/json/output.rv` passes record events and bounded UTF-8
slices to the RustV token writer. The same test compares decoded output
with the previous host format. Keep field order and f32 precision.

`core/json/json_scan.rv` copies the opening ASCII run of a decoded string as a span. Stop before any control, escape, quote or non-ASCII byte. A broken escape or missing quote still takes precedence over malformed UTF-8. `core/json/json_string.rv` appends unescaped slices as a unit. Check boundaries around 8192 bytes with `python3 tools/contracts.py stdlib.json`.

The scanner walks a raw value with an explicit stack. Only keys
selected for comparison need to decode UTF-16 escapes. `core/json/json_raw.rv`
keeps source spelling and checks the full container even after a hit.
`core/json/json_stream.rv` waits at a numeric prefix and validates the complete
record's UTF-8 before returning its byte range. Empty scanner errors mean
more data is needed and never reach a user. Cursors share an immutable
byte snapshot. `json.next` passes this span to `core/json/json_parse.rv`.
`core/json/json_records.rv` uses the same span for `json.next_record`
and splits JSON Lines at LF or CRLF. Decode the original byte slice in
`stdlib/modules/json/stream.rv` so duplicate fields and column positions
survive the handoff to Serde. `tests/contracts/stdlib/json.rv` checks byte
offsets, retries, physical line numbers and raw fragments. `tests/browser/docs_worker.cjs` checks
playground limits.

`core/json/json_value.rv` distinguishes nonnegative integers, negative
integers and real numbers. Keep negative zero and signed bounds intact.
After `_number_end` checks the syntax, `core/json/json_numbers.rv` keeps
representable integers exact and calls `_decimal` for the other values.
Pass bytes from the original range to `_json_single` on a typed `f32`
read. Going through binary64 first can round a number onto a tie.
When a tree already holds a real, `_json_narrow` checks the stored
value at binary32 precision. The separate Zstandard stream uses
Serde JSON's `float_roundtrip` feature to read both widths.
`core/json/json_parse.rv`
builds containers with an explicit stack. Its 127-level limit matches
typed reads. Last duplicate keys win on dynamic reads. Preserve all
occurrences when decoding directly into a typed record so duplicates
can still be diagnosed. The RustV scanner and storage module share a
compilation unit. Put `storage.keys` in the `slot_list` local module in
`core/runtime/storage_list.rv` so it coexists with `json.keys`. The host calls
`_list_slots` to stay independent of the compiler's local symbol format.
`tools/docs_api.py` reads the public declarations of named modules.
`tools/contract_coverage.py` uses their qualified names when placing
probes. Run `python3 tools/contracts.py stdlib.storage stdlib.json --measure-stdlib`.

`core/json/json_access.rv` keeps the parent chain for edits and walks a
separate stack for redaction. Account for every use of a shared subtree
in `playground/wasm/bridge.rv` before allowing a handle to expand into text.
`tests/programs/formats/json_stream.rv` checks reads on places and temporary expressions,
typed records carrying dynamic fields and errors in individual records.
`tests/browser/docs_worker.cjs` covers the playground limits.

`core/json/json_compact.rv` walks dynamic values directly. Both `json.encode`
and `Value::compact_len` visit the same tokens and stop at the first
token beyond the supplied budget. Only the writer retains the output.
Keep key order and UTF-8 byte counts consistent with SQLite snapshots.

`json.value` constructs the dynamic tree in RustV. The scanner and the
typed writers use separate runtimes. `stdlib/modules/json/nodes.rv`
adapts their lists, maps and scalar constructors for JSON and TOML. Keep sign handling
and the distinction between a widened single and a decimal round trip
in `core/json/json_encode.rv`. The `test_record_value` trials check these
conversions and nesting without parsing a printed float.

The record writer in `core/json/json_encode.rv` consumes the same ordered
`core/runtime/record_values.rv` tree as TOML. Its explicit stack holds one
cursor per open container. Direct encoding preserves numeric width and
field order. Sorted pretty printing widens singles and collapses repeated
keys at every level, matching the dynamic view. Use the shared RustV
CSV decimal routine and add the positive exponent sign required by
the existing JSON output. Escaping uses `_json_string` from the scanner.
The playground still walks typed JavaScript records in its interpreter.

Run `python3 tools/contracts.py stdlib.json language.records` for
field order, exponents, missing options and escaped text.
Run `python3 tests/stages/json_stream.py` after `make compiler build/rustv2`. `tests/sdk/lantern_component.py` runs the same program with the installed WebAssembly runtime. `tests/stages/library_reference.py` runs examples extracted by heading from the native reference. `docs/highlight.js` resolves the example links, including `::<...>` calls.

## Scalar math

`core/math/math.rv` uses `bit_cast` for IEEE words and signed 64-bit conversions. Keep the explicit low-word mask for `from_bits`. The SDK, C and borrowed-slice backends all need `rv_to_u32` in the scalar imports. Run `python3 tests/stages/integer_math.py` for all three stages.

The module implements scalar algorithms without a heap, including
binary16 and bfloat16, IEEE ordering, classification, signed floor
multiples and integer roots. `mul_high` computes the upper word of a
64-by-64 product. `mul_div` rejects a zero divisor or a high word at
least as large as the divisor before long division. `hypot_int`
checks the carry out of the two-word sum of squares before comparing
candidate squares. Keep float classification bitwise so Clippy accepts
the generated source. Use exact bit patterns for the rounded values of `sqrt(2)` and `log2(e)`. Decimal spellings in emitted code can trip Clippy's `approx_constant`. Check with `python3 tests/interop/native_library.py`.

For integer arithmetic, `_bit_width` shifts a single bit to distinguish
the four operand widths. `_word_bits` complements negative inputs
before widening. `_exchange` masks sign extension on the right shift.
Run `python3 tools/contracts.py stdlib.math --stage 2` for both signs
and all widths, including every byte. Preserve signed shift semantics and mask the sign bits
when rotating. Guard both division and remainder against zero and the
signed minimum divided by minus one. Adjust the Euclidean remainder
without negating the divisor. Split distances at zero so even the full
signed range fits in `int`.

For `from_int` and `from_i64`, binary32 spacing is one on [2²³, 2²⁴).
Use those fraction bits directly or subtract 2²³ for a smaller integer.
For 2²⁴ through 2⁴⁶−1, `_pair32` adds two scaled, exact 23-bit pieces.
For larger values keep the upper 46 bits and set their low bit if any
discarded bit was set. Even at 2⁴⁶ this leaves 29 significant positions,
so this sticky bit is below the rounding bit. The final scale by 2¹⁸ is
exact. Keep the integer intact through `playground/wasm/math_calls.rv`.
Passing a JavaScript Number first can erase a single bit above a midpoint.
Run [the consecutive integer check](../tools/kernels/README.md),
`python3 tools/contracts.py stdlib.math --stage 2 --cases 1024` for all
40 exponent ranges and `make docs && node tests/browser/docs_api.cjs`
for the two signed and unsigned examples in `docs/api/math.md`.
`real` converts two 32-bit halves exactly before one binary64 addition. `_whole_magnitude` shifts only after checking the exponent.
Keep NaN, the signed minimum and the 2^64 boundary in the cast tests.

`narrow` rounds once at binary32 subnormal spacing. The rounded bits
can carry across the normal threshold. Both precision conversions quiet
NaNs and retain their sign and high payload bits.

`_integral` clears fractional bits directly. Retain the sign when
rounding to zero and the payload when the input is NaN. A tie in
`min` or `max` selects the second operand. The browser uses the same
implementation through WebAssembly. The standalone test covers each
exponent at both signs and the adjacent values around exact halves.

`core/math/elementary.rv` normalizes the square root to [1,4) and compares
the exact residual with the squared midpoints after four Newton steps.
Keep operations separate in `_square_tail` so its correction survives.
`hypot64` scales both inputs together before squaring, including subnormals.
`_log_parts` gives an exact power of two and a mantissa near one.
Use `ln_1p` for increments near zero. It accounts for the rounding in
`1 + x` and preserves negative zero. The exponential uses the same split
of `ln(2)` to bound the remainder. Scale at the end to permit subnormal
results. For large `sinh64` arguments, halve by adjusting the exponent.
Compare the host reference across every exponent with
`python3 tests/stages/integer_math.py`. Run `python3 tools/contracts.py stdlib.math --stage 2`
and the browser precision case in `tests/browser/docs_worker.cjs`.

`core/math/angles.rv` reduces inverse tangent to the closest multiple of
`pi/4`. Inspect the sign bits before dividing so `atan2_64` distinguishes
both sides of the negative axis at signed zero. Factor `1-x*x` for
inverse sine and cosine to preserve the small factor near either endpoint.
In `tests/interop/rust_import_numeric.py`, require exact subtraction of
the imported components. At `0x1.27e136a038ea5p-1`, a single step in
the inverse sine moves the difference by two steps. Closer to
`sqrt(1/2)` this effect grows. Compare each component with the host
within four representable steps and bound the absolute error of the
difference by four times binary64 epsilon. Endpoints and signed zero
must still match exactly.
`_angle` uses split multiples of `pi/2` below 2^19. For larger inputs
`_wide_angle` multiplies nine limbs of `2/pi` by the significand and keeps
the quadrant and 156 fractional bits. Recompute the table and compare
each exponent against host math with `python3 tests/stages/integer_math.py`.

Use `sin_cos` and `sin_cos64` when both components are needed. The pairs
share one reduction and preserve the bits of the scalar calls. The f32
sine and cosine use a short polynomial on the reduced interval. The f32
exponential splits powers of two into 32 cells. For cell i the table
stores the 52 fraction bits of 2^(i/32) rounded to binary64. The
coefficients and notice are in `core/math/`. Ship `LICENSE.math.txt`
with SDK, embedded, browser and application outputs.

In `_turn32`, both callers exclude infinities, NaNs and magnitudes below
2^-12 before rebiasing the exponent. Translating by 2^52 rounds the
positive count of quarter turns to a whole number. For every half-unit
in the short reducer, `test_f32_angle_boundaries` verifies that adjacent
binary32 inputs have products strictly on opposite sides. Split the
binary64 quarter turn at 33 significant bits before multiplying by the
count. With counts through 76 both products are exact. Using one rounded
product can change the small component of a rotation by one f32 step.
Use the same binary64 π/2 as the original game for replay compatibility.
The f64 path needs the extra tail for mathematical π/2. The
`test_f32_quarter_turns` case checks four adjacent inputs and both signs
at each multiple, including the replay bits for 37, 41 and 74. Keep the
wide reducer from 120 radians on. In `narrow` the normal range discards 29
bits. Adding one less than half a unit and the retained low bit rounds
ties to even including carries to infinity. Subnormal outputs still need
the variable shift. `test_f32_rounding_carries` covers both signs at
every normal binary32 exponent.

Run `python3 tools/contracts.py stdlib.math_f32 --stage 2 --cases 2000`.
The exact vectors include the first step around a 31-sided ring. The
rounding trials compare against wider results independently of the fixed
reference. These samples do not establish a bound for every input.
Rebuild Lantern and the consuming application with the same compiler
because both embed synchronous math. The manual build checks numeric
examples by topic, including the sign-bit example for `bit_cast`.
`playground/standard.js` passes words to `playground/wasm/math_calls.rv` for
comparisons in total order and both 16-bit storage formats. JavaScript
numbers can lose a NaN sign or payload at the Wasm boundary. Recheck
`tests/browser/docs_worker.cjs` and the geometry case in `tests/sdk/docs.py`.

For `pow64`, handle zero, sign, integer parity and nonfinite inputs
before logarithms. Retain the low part of `y*ln(x)` during reduction.
Even for powers of two, skip the logarithm only when the product of the
binary exponent and `y` is an exact multiple of one half.
Tiny errors in `ln(x)` can otherwise grow to hundreds of output units
near the limits of the exponent range. Keep tests around both neighbors
of one in `tests/programs/math/integer_math_reference.rv`.

The slice and static library generators share `scalar_prelude` in
`bootstrap/abi.rs`. An unqualified `sqrt` pulls in `math_algorithms`
even without a module import. In `core/math/elementary.rv`, keep
`_sqrt_single` in binary32 for normal positive inputs. Halving the biased
bits gives an estimate whose largest relative error occurs near two.
Three averages land within one step. In final-place units the two squared
midpoints are `n*n ± n + 1/4`. Comparing the 48-bit scaled integer avoids
double rounding. Include a carry into the next exponent when recovering
`n`. The remaining inputs use the double-precision implementation.
Run `make check-scalar-roots` for every significand at both exponent
parities and `build/check-square-roots --all` for the full binary32 domain.
Both compare the generated slice library with the native square root.
`tests/contracts/stdlib/math_f32.rv` checks both corrections against
independently squared midpoints.
`python3 tests/interop/native_library.py` links the generated code and
checks the sign, exponent boundaries and NaN behavior in a `no_std` host.

Use ordered bounds in `clamp64` and return the original value on ties,
including opposite signs of zero. The native bridge raises a panic only
on invalid bounds. In the playground reject those bounds before crossing
the WebAssembly boundary so a program receives a source diagnostic.

`stdlib/modules/math/math_values.rv` combines these algorithms with host
primitives from `math.rs`. Standalone, C and borrowed-slice outputs
compile the scalar source using `math_algorithms` in
`bootstrap/synchronous.rs`. Keep that source independent of strings,
collections and hosted math so `bootstrap/abi.rs` can include it in
a `no_std` library. The playground calls the compiled functions directly
through `playground/wasm/math_calls.rv`. A negative width selects a signed
operand. The boolean returned by a checked call indicates presence.
Read the word on success. An overflowing call always sets the word
and returns the overflow flag. Read it before the next call.

Keep `fixed64` in `core/text/math_text.rv` so its string allocation stays
outside both native ABIs. It limits the precision to 18 places and
converts `text.fixed` errors to `none`. A standalone math caller pulls
in text when it refers to this function. A shared runtime exporting
math must also support consumers that format values. Check both paths
with `python3 tests/stages/decimal_text.py`.

Run `python3 tests/stages/integer_math.py` for the wide reference, all short
float encodings and a freestanding compile. Check `tests/compiler/synchronous.py`
with Clippy, `tests/interop/native_library.py` for C and C++ callers and
`python3 tests/interop/rust_import_numeric.py build/rustv-import build/rustv1`
for imported methods. Use
`echo "[]" | node tests/browser/docs_worker.cjs` with a rebuilt playground.

## Embedded byte buffers

[The synchronous backend](../bootstrap/synchronous.rs) compiles
[`core/bytes/bytes.rv`](../core/bytes/bytes.rv), `core/bytes/byte_runs.rv`,
`core/bytes/byte_segments.rv` and the shared `core/bytes/utf8_decode.rv` when a
program or library imports `bytes`. `stdlib/modules/bytes/byte_storage.rv`
supplies buffer allocation, bulk copies, length and panic boundaries.
`stdlib/modules/bytes/byte_segments.rv` adapts each RustV reader to
`RvSequence`. Keep these files and `stdlib/modules/bytes/adapter.rv` in
`COMPILER_SOURCES`. The inline module aliases the generated result
types. `SplitPair` retains value equality. The records remain read-only.

[Native and browser adapters](../stdlib/modules/bytes/byte_search.rv) include
the same RustV operations from `build/bytes.rs`. Keep empty-needle
offsets, overlapping matches and linear work for long delimiters.
See [the migration notes](migration.md#byte-search) for file reads.

Run `make build/rustv2 && python3 tests/compiler/synchronous.py` for Rust 2018,
2021 and 2024 callbacks and `python3 tests/sdk/portable_host.py SDK` for a
portable kit. The latter needs both rebuilt drivers. Installed runtime
libraries can be reused.

## Bounded directory reads

[directory_reader](../stdlib/packages/directory_reader/lib.rv) provides
a worker-backed cursor. Reads advance the shared iterator by a bounded
number of observations in filesystem order. End of stream closes the
iterator. `next_paths` uses that cursor without querying child metadata,
so a name filter only has to inspect selected entries. `open_if_present`
preserves errors other than a missing directory. Regular file reads
derive age and byte count from the open handle, with a one-byte probe
to detect growth. The
[guide](../docs/api/directory_reader.md) describes the limits of these
observations. [RustV](../core/fs/directory_batch.rv) validates the limit
before the cursor lock, counts both successes and failures and requests
one byte beyond the open file length. The host returns no observation
only at EOF. It must keep native handles, link flags and the byte buffer.
Only the missing-path error maps to an absent optional cursor. RustV checks
the initial kind before opening a file. Keep the no-follow flags and second
metadata check on the opened file to handle a replacement between lookups.
`core/fs/unix_open.rv` selects no-follow and nonblocking flags together.
Return an error for an unknown Unix ABI before opening the name. Unix
extensions now require only `rustv_std` from the kit for `directory_reader`.
Run `python3 tools/contracts.py stdlib.directory_batch stdlib.host_counters` and
`make build/directory_batch.rs build/mount_table.rs build/vendor.toml`,
then `RUSTV_CORE_DIR="$PWD/build" cargo test --locked --offline --config build/vendor.toml --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p directory_reader` and
`python3 tests/sdk/extend_portable_sdk.py SDK --package directory_reader`
on a compatible kit without this binding. Both drivers compile
`tests/programs/packages/directory_reader.rv` for each pack. Native probes include future
timestamps and, on Unix, symbolic links and a FIFO. Package tests cover
concurrent callers and native paths with non-UTF-8 bytes. In the
`check-standard` recipe, keep the shell loop variable as `$$stage` so
Make passes it through to each compiler command.

## File metadata

[The native package](../stdlib/packages/file_metadata/lib.rv) inspects a
single path on a worker. Preserve the final symlink, distinguish missing
entries from errors and count whole elapsed seconds only for known
non-future modification times. Keep all timestamp conversions checked.
The directory reader and metadata package share `core/fs/entry_times.rv`.
Pass the sign and both components of each native timestamp through
`stdlib/packages/file_metadata/stamp.rv`. Subtract before truncating, even when both times
precede 1970. Age remains independent of the formatter's year range.
Run `python3 tools/contracts.py stdlib.directory_batch --stage 2` and
compare native ages with `SystemTime` in the tests below.
[The guide](../docs/api/file_metadata.md) includes `inspect.rv`. Run it with
`rustv run inspect.rv -- notes.txt` before and after renaming the file.
With no argument it inspects the current directory.

The [calendar formatter](migration.md#timestamps) is generated before
building the native package. Exercise it and the worker with

```sh
make build/mount_table.rs build/file_time.rs build/vendor.toml
RUSTV_CORE_DIR="$PWD/build" cargo test --locked --offline --config build/vendor.toml --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p file_metadata
```

Use `tests/programs/packages/file_metadata.rv` for compiler integration. The extension
uses the precompiled `rustv_std` and the kit's own driver to translate
the formatter once across targets. Run
`python3 tests/sdk/extend_portable_sdk.py SDK --package file_metadata` with a
kit missing that package to verify offline extension, including 0.0.2.
Both the extension test and `python3 tests/sdk/portable_sdk.py SDK` exercise
all four fields with known and future timestamps, a missing path and,
on POSIX hosts, a dangling symlink.

## Linux clock state

The [clock package](../stdlib/packages/clock_metrics/lib.rv) uses one
zero-initialized `adjtimex` query on Linux GNU and musl. Keep the API
read-only and preserve `TIME_ERROR` as an observed state. A failed or
unsupported query returns no value. [The guide](../docs/api/clock_metrics.md)
explains the limits of this evidence.

[`core/system/clock_state.rv`](../core/system/clock_state.rv) selects the 32-bit
status slot from the width of a Linux adjustment and validates the state
and flags. The buffer is zeroed and only the status is read on success.
Check the target headers with `cc -std=c11 -fsyntax-only tests/programs/packages/clock_layout.c`
on Linux, also run by `make check-standard`. To check other targets, use
`zig cc -target x86_64-linux-musl -std=c11 -c tests/programs/packages/clock_layout.c -o build/clock-layout.o` or select the relevant GNU or musl target. Run `python3 tools/contracts.py stdlib.clock_state` on any host.

With the vendor mirror ready, run `make build/clock_state.rs` then
`RUSTV_CORE_DIR="$PWD/build" cargo test --locked --offline --config build/vendor.toml --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p clock_metrics`.
The status matrix runs on every host. Both portable drivers should
compile `tests/programs/packages/clock_metrics.rv`. A Linux run exercises the kernel.
The binding declares the system query directly. Run
`python3 tests/sdk/extend_portable_sdk.py SDK --package clock_metrics`
on a portable kit without the binding to check hashes, both drivers,
version gates and a second build with no precompiled Rust dependencies.

## Processor topology

Use `host_metrics.topology()` for a local machine summary. Each field is optional.
Keep `parallelism()` separate for scheduling within the process's limits.
Linux reads bounded CPU records and counts distinct socket and core pairs only
when the online processor count agrees. macOS uses sysctl. Windows reads
processor core records and the x86-64 brand string where available. No helper
process is started. Check `stdlib/packages/host_metrics/`, the package's
unit tests and `tests/programs/packages/host_metrics.rv` for the data contract.

[`core/system/host_counters.rv`](../core/system/host_counters.rv) interprets
the bounded Linux text and checks memory and topology across platforms.
On Linux, `_unix_sample_flags` from `core/fs/unix_open.rv` selects both `O_NOFOLLOW` and `O_NONBLOCK`
for the target architecture. Unknown flags disable kernel file reads.
`_host_linux_cpus` sums ordered, disjoint online CPU ranges before asking
the system for `_SC_NPROCESSORS_ONLN`. Keep this independent of process
affinity. Check the constants against GNU and musl headers via
`tests/programs/packages/host_linux.c` in `make check-standard`.
The package uses system symbols directly on Linux and macOS. The SDK and
standalone Gitbox client no longer need the `libc` crate. The Unix load adapter
passes the count and three values to RustV. Reject partial samples, negative
readings and nonfinite values.
On macOS, keep the single host port and the aligned Mach output buffer in
the adapter. The SDK reads the system symbols directly. RustV accepts
the first VM word from a short reply but requires all four CPU counters.
The VM free count includes speculative pages. RustV checks the page product,
decodes the two little-endian swap counters and subtracts the signed boot
seconds. A partial swap record leaves physical memory usable. Check these
sizes, field offsets and selectors on Intel and ARM with `make check-standard`
(`tests/programs/packages/host_layout.c`).
`_host_brand` validates and trims only the bytes before the first NUL.
The macOS sysctl must include a terminator. Windows x86-64 can use all
48 bytes. `_host_cpuid` checks the maximum extended leaf before reading
the three little-endian blocks. Keep the register intrinsic in the adapter.
The Windows adapter binds kernel32 directly. `_host_windows_cpu` skips
`GetSystemTimes` above one group (64 processors) and combines each pair of
32-bit words before checking the sum. `_host_windows_buffer` budgets up to
16 MiB of aligned storage and requires room for the fixed header and one
group mask. The adapter checks the byte capacity before calling Windows
and gives the record walker a byte callback over the initialized allocation.
Verify field offsets with `x86_64-w64-mingw32-gcc -std=c11 -fsyntax-only tests/programs/packages/host_windows.c`
or `cl /std:c11 /Zs tests/programs/packages/host_windows.c`. The package has
no Cargo dependencies.
On Linux, `core/system/metric_text.rv` budgets one extra byte and counts the
first LF when reading one line. Open files with the package's existing
platform checks. Only `stdlib/modules/io/sample_text.rv` can discard a suffix from
these single-use files. A shared cursor needs the buffered stream path.
Unix prompt and size rules live in `core/io/io_read.rv`. The
[terminal adapters](../native/terminal/README.md) share one nonblocking
lease for private input and interactive screens. Hold the stdin lock for
a single prompt. Never hold it across a screen callback, which reads
from stdin itself. A per-platform guard restores the original modes.
`python3 tests/library/streams.py` checks pseudo-terminal flags while
the prompt is visible and after valid and invalid UTF-8. Verify sizes
with `cc -std=c11 -fsyntax-only tests/programs/runtime/tty_layout.c`.

Windows terminal and prompt adapters share `_console_window` and
`_console_hidden` in `core/io/io_read.rv`. Widen both signed coordinates
before measuring an inclusive window. Restore the exact original mode
after a hidden prompt. Check `tests/programs/runtime/console_layout.c`
with `x86_64-w64-mingw32-gcc -std=c11 -fsyntax-only` and exercise
`python3 tools/contracts.py stdlib.io_policy stdlib.terminal`.
Keep `io_read` and `io_prefix` together in `stdlib.io_policy`. The discovery test in `tests/contract_runner.py` checks both source paths and the bounded prefix property.
Build both counter packages with `core/io/io_prefix.rv` and the metric
source. Check `python3 tests/sdk/extend_portable_sdk.py KIT --package pressure_metrics`.
Run `python3 tools/contracts.py stdlib.host_counters` and, with the vendor
mirror ready, `make build/host_counters.rs` then
`RUSTV_CORE_DIR="$PWD/build" cargo test --locked --offline --config build/vendor.toml --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p host_metrics`.

## Windows performance counters

The [Windows package](../stdlib/packages/windows_metrics/lib.rv) returns
optional local measurements for three independently selected groups.
[RustV sampling](../core/system/windows_counters.rv) selects fixed English
paths, registers handles, shares one interval and checks counter status
and range. Preserve disabled and missing slots so later values cannot
shift to another field. `_counter_handles` keeps only integer indices in
RustV. `_counter_readings` skips missing handles before formatting.
The [PDH adapter](../stdlib/packages/windows_metrics/windows.rv) binds
`pdh` directly and owns the query and all native handles. Check the fixed
double format with `x86_64-w64-mingw32-gcc -std=c11 -fsyntax-only tests/programs/packages/performance_layout.c`. The [worker](../stdlib/packages/windows_metrics/sample/counters.rv) keeps
the timeout slot occupied until a stalled native call returns. See the [package guide](../docs/api/windows_metrics.md)
for units and timeout behavior.

Run `python3 tools/contracts.py stdlib.windows_counters --stage 2`.
After preparing the vendor mirror, run `make build/mount_table.rs build/windows_counters.rs` then `RUSTV_CORE_DIR="$PWD/build" cargo test --locked --offline --config build/vendor.toml --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p windows_metrics`
for platform-independent query fixtures and the current host check.
Compile `tests/programs/packages/windows_metrics.rv` with both portable drivers. It covers
all eight group selections and reports how many yielded data. Only a
Windows run exercises the native provider. A host may have every counter
disabled, so the query fixtures check values independently.

## Pressure sources

The [pressure package](../stdlib/packages/pressure_metrics/lib.rv)
keeps system PSI separate from the current process's group and retains
kernel text, including large counters and local `max` limits.
[RustV scope selection](../core/system/pressure_scope.rv) validates one unified
membership, decodes escaped mount paths once and ranks at most sixteen roots
from the first 4,096 rows. Add a large member suffix only to retained paths.
RustV selects the system files and checks both sides of a group sample
for membership changes. The [worker](../stdlib/packages/pressure_metrics/scope/directory.rv)
holds the selected directory until the check finishes. A migration after
the first PID check discards the sample without trying a broader mount. Run `python3 tools/contracts.py stdlib.pressure_scope`
and `make build/pressure_scope.rs build/mount_table.rs` before testing the host package. `pressure_metrics` forbids unsafe code. `core/fs/unix_open.rv` supplies the
Linux flags. RustV validates the full path before walking from the root,
selects each descriptor mode and requires the expected procfs or cgroup2
identifier on both the selected directory and the open file. `native/system/open.rv`
and `native/system/linux.rv` call `openat` and `fstatfs` in `rustv_sys`. Run
`cc -std=c11 -fsyntax-only tests/programs/packages/pressure_linux.c` before
adding an ABI. On a Linux 0.0.2 kit, the extension builds that module alone
and records it alongside the original system library without replacing it. The receipt
reader in `ports/gitbox/storage/host/filter_receipt.rv` also selects nonblocking
opens, since metadata can change after inspection. Run the
`receipt_files` test in the `gitbox_storage` crate on Linux.
See [the guide](../docs/api/pressure_metrics.md) for selection flags.

Run `RUSTV_CORE_DIR="$PWD/build" cargo test --locked --offline --config build/vendor.toml --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p pressure_metrics`
after preparing the vendor mirror. The group and mount fixtures run on
any host. Build `tests/programs/packages/pressure_metrics.rv` with both portable drivers
and run it on the matching host for the SDK contract.
The Linux reader uses `rustv_sys` and `rustv_std` in current and 0.0.2 kits.
Run
`python3 tests/sdk/extend_portable_sdk.py SDK --package pressure_metrics`
with a kit that lacks the binding. Add `--package clock_metrics` to the
same command to check both bindings in one upgrade, including manifest
order and the original kit's digests. No new package features are selected.

## SDK package declarations

### Opt-in host service clients

[Service clients](../stdlib/service_clients/README.md) use the SDK's
existing libraries for TLS and message signatures. `make sdk-service-clients`
compiles the RustV sources and stages just those artifacts alongside a
copy of the driver and base SDK. No independent Cargo lock is needed.
See the [client ports](migration.md#optional-service-clients) for the
source groups, protocol tests and shared library boundary.
The default package inventory and portable releases stay
independent. Run `make check-service-clients` for SDK-only linking, client
contracts and a local SAML exchange. Run `python3 tools/standard_signatures.py`
for compiler and editor metadata. The optional exports are included by
`collect(service_clients=True)` in the signature and target generators.
`python3 tools/target_matrix.py` checks the full-only package masks shared
by the compiler and Test Lab. `check --for installed` also checks for each
local artifact. Keep `collect()` for the default manual and playground.

### Bundled packages

Place workspace packages under `stdlib/packages/NAME`. Keep the directory,
Cargo package and library names identical. The [package list](../tools/sdk_packages.py)
reads each manifest's `[package.metadata.rustv]`. Set `portable = true`
to allow selection with `--package NAME`. Set `release = true` as well
to include a package in native archives and their manifest checks. Use
`guide = "Text and data"` or another category in `tools/docs_guides.py`
for a public API guide. The full SDK collects all workspace packages.
Run `python3 tests/sdk/sdk_package_list.py` and rebuild the manual after
changing the declarations. Check the actual binding on all intended targets.

### Recursive directory traversal

`directory_tree` shares the [RustV tree cursor](migration.md#walking-directory-trees)
with `fs.copy_tree`. Bound each batch, preserve native paths and report
links without following them. On Unix, trim trailing separators
before validating or traversing a root, so a link spelled with a slash is rejected.
Run `make build/mount_table.rs build/tree_walk.rs build/vendor.toml` and
`RUSTV_CORE_DIR="$PWD/build" cargo test --locked
--offline --config build/vendor.toml --manifest-path stdlib/Cargo.toml
--target-dir build/cargo -p directory_tree`, then build the manual and check
the selected portable package. `tests/programs/packages/directory_tree.rv` checks traversal in
single-entry batches. `check-standard` and `tests/sdk/portable_sdk.py` execute it,
while `tests/stages/sdk_signatures.py` checks its SDK signatures.

### Temporary files and directories

The opt-in `temp_space` package and `fs.temporary_in` use the same RustV
temporary entry policy. `stdlib/temporary/lib.rv` exposes an entry guard
for the native bindings. The last handle attempts cleanup. A path copy
does not hold a guard. Verification and removal are separate operations.
Keep paths stable during final drop.

`stdlib/temporary/anonymous.rv` opens a seekable scratch file for child
processes. Linux tries `O_TMPFILE` with `O_EXCL`. Where that is unavailable,
RustV verifies and unlinks a private file before handing out its handle.
Windows denies other opens and arranges deletion on last close. A failed
identity check must leave the name alone and return no writable handle.
The package tests force a named fallback and test a cloned handle.

`tests/programs/temporary/handles.rv` covers collisions, error propagation and
identity. Check raw Unix parent bytes in the exclusive-create callback.
If fixture setup reports `EILSEQ`, use a Unicode parent for the disk
round trip. This lets macOS volumes enforce their filename rules.
`tests/programs/packages/temp_space_tests.rv` checks final drops, Unix
permissions, replacement entries and links back to moved originals.
Replacement writers such as
`fs.replace_text` and `io.stage`/`io.commit` install a new file, so a `File`
handle skips cleanup. Use a path inside a retained `Directory`.
Run `make build/mount_table.rs build/file_identity.rs build/vendor.toml build/pkg_temp_space.rs build/pkg_temp_space_tests.rs` and
`RUSTV_CORE_DIR="$PWD/build" cargo test --locked --offline
--config build/vendor.toml --manifest-path stdlib/Cargo.toml --target-dir
build/cargo -p rustv_temp -p temp_space`, then check the
`temp_space` guide and API catalog. `make check-standard` includes its unit tests
and runs `tests/programs/packages/temp_space.rv` across all three compiler stages.
`tests/sdk/portable_sdk.py` links that fixture when the package is installed and
executes it when the target matches the host.

## Generated tests

`core/test/test.rv` implements row checks, property trials and reduction for `std test`. Trial `i` always receives `random.int_at(seed, i)`. The first failing reduction wins and the candidate budget prevents cycles. Use returned errors for reporting or reduction. Panics still end a runner process. Check the generated module in `mk/library.mk` and `tools/build_portable_sdk.py`, and the callback arities in `bootstrap/operations.rs`. Run `python3 tests/stages/test_cases.py` to compare all three stages, failure messages and the native reference programs.

`core/test/test_assertions.rv` checks equality by reference and only requests
scalar diagnostics after a mismatch. `stdlib/modules/test/adapter.rv` raises the
panic at the instrumented call. Keep test sites out of ordinary emitted
modules. Run `python3 tests/compiler/test_runner.py` for locations and diagnostics.

## Test fixtures

`core/test/test_fixtures.rv` resolves the fixture root and each relative name,
checks containment after canonicalization and distinguishes UTF-8 errors
from file errors. Run the whole operation on one worker.

The native test runner starts each test in its project root. Read
fixtures below `tests/fixtures/` there and in the playground. The browser
uses its attachment map and never requests a path from the host.
Keep UTF-8 failures separate from missing files. The station sign lesson
and the `std test` reference share `docs/tutorials/tests/fixtures/greeting.txt`.
Preserve its five bytes. Keep the complete `test_budget` example outside
the ordinary fixture project so it can run with `--virtual-time`.
Run `python3 tests/compiler/test_runner.py` and, after
`make docs`, `node tests/browser/browser_fixtures.cjs`.

## Local volume candidates

[The package](../stdlib/packages/volume_metrics/lib.rv) returns native paths
for the existing `space_with_timeout` call. Enumeration runs on the SDK worker
pool and never probes capacity. Keep `mount_table.rs` in `bootstrap/system.rs` so coverage probes can
use `rustv_std`. The dependency-free `rustv_sys` returns raw fields to
the generated policy. `native/system/space.rv` reads the
`statvfs` prefix directly. The six counters are 32 bits on macOS and 64
bits on Linux. Use the large-file symbol on 32-bit GNU hosts. Check with
`cc -std=c11 -fsyntax-only tests/programs/runtime/space_layout.c`.
RustV preserves total free and caller-available counts, falls back to
the block size for a missing fragment size and maps Windows byte counts
to unit one. `make check-system` links the SDK copy of `rustv_sys`
using `build/sdk-deps.list` so the probe harness runs the installed binding.
Linux shares the RustV parser in
[`core/system/mount_table.rv`](../core/system/mount_table.rv) with `mounts()`.
`_reserve_probe` retries a failed compare and exchange and caps the
number of active queries at eight. The thread owns the slot even after
the caller times out. Linux, macOS and Windows need `build/mount_table.rs`
to run this policy. The reader in `bootstrap/system.rs` passes each line as bytes and converts
only the decoded path fields into native paths. Optional tags take constant
extra space. Run `python3 tools/contracts.py stdlib.mount_table`. To compile
`rustv_std` or one of its dependents with Cargo on these targets, generate
`make build/mount_table.rs` first and set `RUSTV_CORE_DIR="$PWD/build"`.
The SDK builders already do this, including the small native kit. Test the
native path conversion with `cargo test --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p rustv_std mount_preserves_each_native_path` using that environment.
Use `make check-local-http-package` for the loopback server, which also
needs the generated time and glob modules.

macOS reads cached `getfsstat` rows through a direct system binding. Preserve the 64-bit inode symbol on Intel. `make check-standard` checks the target header layout with `tests/programs/packages/mount_layout.c`. The Rust representation checks the same offsets and stride. `cargo test -p volume_metrics` in the SDK workspace also checks a pair of records on Unix. `_volume_darwin` validates both fields and handles `MNT_LOCAL`. `_volume_table` requests one spare row, rejects growth before decoding and visits only the rows returned by the second query. `_volume_field` finds a nonempty NUL-terminated prefix without converting native path bytes. Run `python3 tools/contracts.py stdlib.volume_roots`. Windows
selects fixed and RAM drives without opening removable media. Keep the
filter flag when excluding paths so callers can distinguish a subset from
the full table. See [the public contract](../docs/api/volume_metrics.md).

[`core/system/volume_roots.rv`](../core/system/volume_roots.rv) tracks native
paths, including non-Unicode names. A duplicate omits every Linux layer
at that path and rejects the whole macOS mount list. Pass the assigned
Windows drive mask to the RustV walker before querying drive types. RustV builds each root once and retains it as a path for fixed and RAM-backed volumes. The host passes the UTF-16 root with its trailing NUL to the system directly. The package only depends on `rustv_std`.
Run `python3 tools/contracts.py stdlib.volume_roots` on any host and
`make build/volume_roots.rs build/mount_table.rs` before the package tests.

Test with `RUSTV_CORE_DIR="$PWD/build" cargo test --locked --offline --config build/vendor.toml --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p volume_metrics`.
Check `tests/programs/packages/volume_metrics.rv` with both installed SDK drivers for each
target, then run the native build. `tests/sdk/portable_sdk.py` includes this
check whenever the package is installed.

## Bounded byte compression

[The public API](../docs/api/compression.md) is `core/compression/compression.rv`.
For raw DEFLATE, pass the whole input to `inflate` with zero starting
offset and history. Check `end` before allocating a retry buffer. An extra
byte or a second stream is an error. Leave final-byte padding to the kernel.
`tests/library/compression.py` exchanges raw and gzip data with zlib.
The private DEFLATE kernel already uses `build/compression.rs` in the
bootstrap importer, so generate the public declarations as `compression_api.rs`.
The SDK, compiled web runtime and playground include one
[worker](../stdlib/modules/compression/adapter.rv). The playground checks
its 128 KiB budget before running a decoder. Return header lengths as
decimal strings for the full 64-bit Zstandard size in JavaScript.

`zstd_unpack_bounded` in `core/compression/zstd_pages.rv` returns zero
on error. Otherwise it returns one plus a valid size or one plus the first
block end beyond the supplied buffer. Discard an incomplete buffer and
retry from the start after checking the budget. `zstd_unpack_page` keeps
the fixed-size Parquet API. Raw Snappy checks its length against both
the output budget and a conservative bound on decoded bytes per tag.

Run `python3 tools/contracts.py stdlib.compression kernel.zstandard kernel.snappy --sdk-coverage --stage 2`
and `node tests/browser/docs_worker.cjs` after building the manual.
For older portable SDKs without project support build `build/rustv-import`
in the matching checkout before extending a kit with gzip.

## gzip

`core/compression/deflate.rv` uses bounded match chains over the last 32 KiB. Level
zero writes stored blocks. Other levels vary the search depth and fall
back to stored blocks if fixed codes would expand the data further.
`core/compression/inflate.rv` accepts stored, fixed and dynamic blocks.
A fixed block beginning with symbol 256 needs no tables. The peek
includes the three header bits. Check bits 3 through 9, including the
physical end of input, and preserve any following block. This avoids
building both trees for every empty member of a large ZIP. Check the
padding and truncation cases with `python3 tests/library/compression.py`.
The two trees
share a scratch buffer with the code lengths. The reader validates a
distance against the current member before expanding an overlapping copy.
`core/compression/gzip_read.rv` and `core/compression/gzip_write.rv` use `core/compression/checksum.rv`
for the header and payload checksums. The reader bounds each filename
and comment at 65,535 bytes before NUL. Keep the status codes in
`core/compression/inflate.rv` and the diagnostics in `stdlib/modules/compression/gzip_memory.rv` in
sync. `tests/programs/formats/compression.rv` checks every prefix of an optional header
and distinguishes short input from overlong fields. The SVGZ path in
`core/raster/svg/raster_svg.rv` deliberately reads only the first member,
as the original single-member decoder did. Check exact and oversized
documents and bad trailers with `python3 tests/stages/raster_filters.py`.

`core/native/native_checksum.rv` is shared across borrowed views,
compression and `std hash`. At 32 bytes the CRC loop switches to groups
of four. Each pair of nibble tables advances the previous pair by one
zero byte with the reflected IEEE polynomial. Assemble bytes in file
order. Borrow each Adler block once and use the length of that view as
the loop bound. Keep the reduction interval at 5552 bytes.
CRC table elements are u32. Keep the `rv_to_int` import in both the
native kernel frame and the bootstrap emitter. A slice build of the
checksum file alone does not cover the embedded compression module.
Use `test_hash_checksums` for independent zlib vectors, fixed split updates
and generated vector/split trials required by the Test Lab checklist.

The host in `stdlib/modules/compression/gzip_memory.rv` starts with at most 64 KiB for
decoding. If the buffer fills, the reader keeps counting, checks all
block lengths against the inclusive limit and returns the exact size.
The second pass verifies every CRC. Never allocate from the trailer's
32-bit size. It wraps for large inputs. Generate the codec with
`make build/compression.rs build/gzip_memory.rs` and run `python3 tests/library/compression.py`.
Also check the older kit as described in [architecture](architecture.md).

## XZ payload validation

`core/compression/lzma2.rv` preserves models, properties and dictionary history
after stored tag `0x02`; tag `0x01` requires a new state-and-properties reset.
`core/compression/xz.rv` validates blocks at scratch offset zero before
`stdlib/modules/compression/adapter.rv` reserves aggregate indexed output.
`core/compression/codec_buffers.rv` checks the scratch requests and
increases the capacity geometrically, up to the indexed size. The worker
clears and reuses this allocation for the final pass. A forged index alone
cannot request a reservation. The same module checks the output bounds
and returned lengths of all five encoders before releasing the bytes.

Run `python3 tools/contracts.py stdlib.codec_buffers stdlib.compression stdlib.lzma2_chunks`.
The independent fixtures cover reset transitions, CRC-correct unsupported
capabilities and the 64 KiB stored fallback boundaries. JPEG default output
is pinned separately in `tests/contracts/stdlib/raster_jpeg.rv`.

## ZIP output

`core/compression/zip_writer.rv` checks every UTF-8 member name and the total input
before compression. A set compares the exact bytes. The output budget
covers local records, compressed bytes, the directory and end records.
The host adapts each buffer to the borrowed-slice kernels in
`core/compression/checksum.rv` and `core/compression/deflate.rv`. `core/compression/zip_layout.rv` is shared
with application bundles. Keep creator system 3, the fixed date and Unix
permissions on every host. ZIP64 offsets appear only in directory records.

Run `python3 tools/contracts.py stdlib.zip_layout stdlib.compression --stage 2 --cases 512 --seed 175253 --sdk-coverage --timeout 1200`.
The [boundary tests](../tests/contracts/stdlib/zip_layout.rv) use synthetic
sizes and offsets to exercise the full unsigned range. The [writer tests](../tests/contracts/stdlib/compression.rv)
walk actual records and decode the DEFLATE bodies. Keep the input and
output budgets independent. A repetitive member can fit after compression
even when its input already exceeds the limit.

Use `make build/mount_table.rs build/zip_writer.rs build/compression.rs` before a standalone
Cargo test. Run `RUSTV_CORE_DIR="$PWD/build" cargo test --offline --locked --config build/vendor.toml --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p zip_writer`
for synthetic 64-bit fields, limits and names. Run
`python3 tests/sdk/zip_writer.py KIT` to verify both drivers, Python
interoperability and the ZIP64 member threshold. The standalone
package needs only `rustv_std`.

`core/compression/zip_reader.rv` checks the directory before inflating any files.
Traversal by increasing local offset detects duplicate and overlapping
records and gaps. A separate index preserves directory order in the result.
The checks bound both compressed and uncompressed bytes. `stdlib/packages/zip_writer/member.rv`
adapts the borrowed RustV kernels. `_zip_expand` in the reader limits the
first pass to 64 KiB. The kernel counts output even after that buffer fills.
Only a matching end position and exact decoded length permit the second
pass. It checks both counts again and propagates allocation errors. Run
`python3 tools/contracts.py stdlib.library_archive --stage 2 --cases 256`
to exercise this rule with simulated lengths up to the maximum integer.
`test_zip_member_offsets` and `tests/sdk/zip_writer.py` cover round trips,
streaming descriptors, ZIP64 fields and invalid archives.

## Collections

In `core/collections/collections.rv` update the owned deque fields directly. Copying one side to a local before a write can force a full list copy. Split an empty end's opposite stack before reversing it, trim a history in bulk and rotate by moving one suffix. Use `python3 tests/stages/queue_storage.py` to count application-level clones with a synchronous host and check every split of deques up to length 24 against vectors. A saved queue must still be independent.

The map operations in `core/collections/collections.rv` use RustV comprehensions, typed callbacks and local propagation. `bootstrap/operations.rs` registers every public constructor and function in this module. Calls with callbacks keep boxed futures so a callback can recurse. Keep the list in sync with the RustV declarations. The browser executes the same code through the helper library. `python3 tests/stages/queue_values.py` checks all stages, synchronous hosts, reference dictionaries and API output. Run `node tests/browser/map_operations.cjs` for callback scope and failure cases. `tests/compiler/value_calls.py` checks the lowering of callback and value-only calls.

`core/collections/collections.rv` also defines `entries`, `from_entries` and `try_from_entries`. Key order follows the map's total ordering. The checked constructor reports the index of the first duplicate. `stdlib/modules/types/seq.rv` and `playground/seq.js` implement the list operations (`zip`, `zip_exact`, `unzip` and `enumerate`). The API index converts native tuple types in `tools/docs_api.py`. Verify nested tuple keys, unequal lengths, empty lists and snapshot isolation with `python3 tests/stages/queue_values.py` and `node tests/browser/tuples.cjs` after `make compiler build/rustv2 docs`.

`core/collections/collections.rv` implements deques and priority queues for native, synchronous and browser programs. The front stack is reversed. Rebalance when a requested end is empty. Priority groups use an ordered map with one deque per priority so ties stay in arrival order. Run `python3 tests/stages/queue_values.py` to compare with Python's deque and stable sort and compile a synchronous Rust host. Keep the map key operations in `bootstrap/maps.rs` and `playground/standard.js` in sync.

The playground parses a bundled library with its own prefix in `playground/worker.js`. Type annotations keep this prefix when a generic record crosses into an application. The same-named records in `tests/programs/collections/collections.rv` exercise the distinction.

`collections.remember` and `rotate` also run in synchronous hosts. `seq.partition` and `zip_longest` take callbacks registered in `bootstrap/operations.rs` and implemented in `core/seq/seq.rv`. Keep `text.iter_trimmed_lines` lazy and reusable in `text_segments.rs` and `playground/segments.js`. Test `tests/programs/collections/sequence_tools.rv` with `python3 tests/stages/queue_values.py` and `tests/browser/docs_worker.cjs`.

## Typed JSON

Native and compiled web builds share [the JSON API](../stdlib/modules/json/api.rv) and the RustV scanner. Web and base portable targets use `stdlib/modules/json/record_binding.rv` and `record_collections.rv` to bind RustV records directly to typed slots. Check a custom kit with `python3 tests/sdk/portable_sdk.py build/base-kit` after `python3 tools/build_portable_sdk.py --headless --output build/base-kit`. `bootstrap/map_serde.rs` handles list, box, set and map newtypes for native hosts. Keep `bootstrap/value_types.rs` independent of host traits so an embedded module needs no dependency. Check `tests/library/json_snapshots.py` and `tests/sdk/shared_sync.py`. In the playground, [json_input.rv](../playground/wasm/json_input.rv) calls the RustV scanner and preserves real digits and exact integers. It sends keys in order with an escape marker so a record sees repeated fields and a typed map can validate literal keys. A tree conversion has only the decoded names. The interpreter passes the expected type from annotated bindings, function returns, arguments and branches to [json.js](../playground/json.js). An untyped decode needs a concrete destination. Run `node tests/browser/typed_json.cjs build/lantern-local` after rebuilding the manual and engine SDK. The plain command checks the playground alone.

## Saves and desktop integration

`core/storage/storage.rv` owns the ordered slot maps, name and size limits, high score comparison, schema checks and save serialization. It builds with the JSON scanner so both native and browser hosts use the same escapes and exact payload spans. `stdlib/modules/storage/adapter.rv` supplies the worker, session mutex, file lock, environment and atomic file publication. On native systems a per-namespace lock covers reading, comparing a score and atomically publishing the result. Use an absolute `RUSTV_STORAGE_DIR` in tests. Frame captures, recordings, replays and the editor have temporary storage. A standalone page publishes changes only after successful frames.

[Backup readers](../docs/api/storage.md#inspect-a-downloaded-draft) share
the session object in `core/runtime/storage_output.rv`. Preserve exact JSON
fragments. Reject duplicate names after unescaping, even in namespaces the
caller didn't request. Keep the 784 KiB encoded limit aligned with
`web/runtime/saves.rv`. Compare decoded application and slot names before insertion. The browser used to keep the last duplicate. `tests/browser/game_storage.cjs` now checks that a malformed refresh leaves the last good state intact and an ambiguous initial save is never overwritten. Only `backup` needs live storage. `pack_versioned`
builds a one-record download from the checked envelope. The editor's
`playground/wasm/bridge.rv` and the compiled worker both use the native
RustV adapter. Both the disk recovery and session limit checks generate
independently replayable duplicate names. Keep the full-size boundaries
outside the trial loop. Run `python3 tools/contracts.py stdlib.storage stdlib.storage_session --stage 2`
and `build/contracts/test-lab --verify-catalog` to check the review links.

Print Studio previews a file before replacing in-memory edits. Reuse its
local recovery token, never a token from the download. Recompute conflicts
against a current edition when saving. Run `make check-lantern` for
`tests/programs/lantern/print_studio_save.rv`.

`tools/docs_licenses.py` verifies each locked Playground archive before reading its license metadata. The worker and its notices build without the full SDK registry. Check with `python3 tests/sdk/worker_build.py`.

Both workers use `web/runtime/saves.rv`. An invalid launch selects temporary storage. A bad mid-game refresh keeps the last good snapshot. Do not insert snapshot data into the replay event. Regenerate the compiled entry with `make check-web-seed` after updating `bootstrap/web_entry.rs` from `web/runtime/entry.rv`. The page observes storage events and re-reads the key after visibility changes. It compares the worker's base bytes to the live record under a per-path Web Lock when available. The fallback has no cross-tab atomicity. Abort pending publications on restart and keep failed publications separate from the main key. Run `node tests/browser/storage_tabs.cjs` for simultaneous saves, recovery, cancellation and quota checks.

Run `python3 tools/contracts.py stdlib.storage` for randomized transactions in a fresh temporary directory. Run `python3 tests/stages/storage.py` for compact file bytes, multiple processes and the three native stages. `tests/browser/game_storage.cjs` exercises the two workers. `tests/browser/storage_player.cjs` checks both export modes in actual browsers as part of `python3 tests/sdk/web_target.py build/lantern-local --browser --compare-playground`.

For versioned JSON, preserve raw numbers, reject duplicate and unknown fields and continue reading legacy two-element arrays. Emit only named envelopes. Recheck the old slot under the namespace lock before replacing it. A higher version, bad envelope or invalid new JSON must leave the old slot intact. The version covers the schema chosen by the application. Ordinary text slots have no version. `tests/programs/storage/versioned_storage.rv` runs through `tests/stages/storage.py` and `tests/browser/typed_json.cjs`.

On Windows, inheriting the directory's permissions alone can leave a file
owned by the Administrators group. Use `with_attributes` at creation in
`private_state_windows.rs` for the directory, lock and temporary data file.
Keep the owner, permissions and reparse checks on existing files.
`core/fs/fs_write.rv` selects the first absolute Windows data directory,
prepares the owner string and checks the entry kind, reparse flag and
grant type. Read a SID only from an ordinary allow entry. Preserve the
owner, Local System and Administrators checks. `windows_private.rv` owns
the descriptors and calls DPAPI with current-user scope. Keep the
declarations in `windows_security.rv` in sync with the SDK headers via
`x86_64-w64-mingw32-gcc -std=c11 -fsyntax-only tests/programs/runtime/private_layout.c`.
Run `python3 tools/contracts.py stdlib.fs_policy` on any host. Other
libraries may still require `windows-sys` transitively. The
installed SDK tests check the resulting owner and protected DACL on each
Windows host after concurrent saves. Use the built-in .NET Framework file
and directory APIs from `powershell.exe`. On the ARM64 runner the `Get-Acl`
module could not load in that shell.

Windows file and pipe ownership checks use `windows_private.rv` in
both SDKs. Only the hosted `full` library includes `vault.rs`. Keep
`protect` and the corresponding declarations in `windows_security.rv`
under the same condition. The local command build sets `rustv_command_sdk`
directly on `rustv_modules`. This avoids a Cargo feature that could be
unified into the hosted build. Windows local messages use named pipes,
so that build has no Winsock polling module. In
`io_writer.rs` only Unix syncs the destination directory after publishing.

`core/system/system.rv` enforces the clipboard and notification input limits before `stdlib/modules/command/system.rv` starts a helper. `core/desktop/desktop_messages.rv` runs with the synchronous JSON scanner for Windows notifications, Linux markup escaping and the SDK display protocol. Compare decoded values for display readiness to accept insignificant spaces and escaped names. `python3 tools/contracts.py stdlib.system --measure-stdlib` checks rejected requests and message formatting without accessing a desktop. `python3 tests/stages/desktop_actions.py` passes invalid input before invoking a desktop helper and tests Linux calls with a temporary PATH. Keep automated tests isolated from the user's clipboard and notifications.

## Sound and images

`core/pcm/pcm.rv` implements an iterative radix-2 transform. The forward FFT keeps all complex bins. `pcm.spectrum` combines the two sides except at DC and Nyquist. The spectrogram uses a periodic Hann window with gain compensation. Run `python3 tests/stages/frequency.py` to check the inverse and compare with the direct Fourier definition on nine input sizes.

The native, compiled web and playground paths share `core/raster/raster.rv`. Borrow RGBA buffers only for the duration of an edit. Convert native words to `0xRRGGBBAA` before channel arithmetic. Clip overlay offsets before negating or adding to them. Crop tests use subtraction after checking each origin. Quarter turns transpose in 32-pixel tiles and preserve the raw channel bytes. Run `python3 tools/contracts.py stdlib.raster` to check transparent pixels, integer limits and aliases. Blur and pixelation sum color times alpha before dividing, so transparent pixels cannot tint a visible neighbor. The RustV blur stores one accumulator per column. Bound the radius by the larger dimension before adding to a coordinate. Identity operations return the immutable source after validating its dimensions. Run `python3 tests/stages/raster_filters.py` for independent reference calculations, including narrow images and radii wider than the image.

In `core/raster/raster_resize.rv`, map nearest pixel centers with `((2 * x + 1) * w) / (2 * width)` on each axis. The side limit of 16,384 keeps the numerator below 2^29. Rounding a float scale can move a center across a cell boundary. Replay `python3 tools/contracts.py stdlib.raster --replay 7` for the 26-to-11 tie and `--replay 0` for the 16,383-to-16,384 strip. Weighted filters compute the vertical pass first. Reuse one RGBA float row, one vertical window and a horizontal weight table. Round after the horizontal pass, using straight color channels even for transparent pixels. Thumbnails never enlarge the source and use 64-bit channel sums. Update `RASTER_SOURCES` and `tools/build_portable_sdk.py` together. `core/raster/raster_format.rv` detects image signatures and selects the codec. Explicit SVG decoding shares the same entry point across targets. Check the decompressed size before parsing a drawing. `core/raster/raster_qoi.rv` checks the header and the minimum stream size before allocating pixels. Reject runs that exceed the remaining output and require the eight-byte marker immediately after the last pixel. Run `python3 tools/contracts.py stdlib.raster` to exercise RGB, RGBA, runs, truncation and format selection.

`core/runtime/texture_ppm.rv` decodes ASCII P3 channels directly into the prefix of the source file. A P6 image consumes one separator or CRLF after the maximum. Treat all subsequent bytes as data, including whitespace and hashes. The web and native runtimes generate `texture_pixels.rs` from this source and `core/runtime/texture_channels.rv`. Keep whole-frame RGBA imports and cropped updates on one checked row layout. Validate ranges and lengths before calling `Arc::make_mut`. Omitted alpha means 255, including untouched pixels when an edit materializes a plane. Run `make check-bootstrap-fixtures`.

Use `native.map_words` and `native.combine_words` in `texture_channels.rv` to convert checked rows. The callbacks receive native-endian words. RGBA always stores red first and alpha last. Initialize an opaque RGBA destination before replacing alpha. Only a full-width rectangle can collapse to a single span, and its offset still includes the top row. Run `python3 tools/contracts.py stdlib.texture_planes --stage 2` and `python3 tests/library/png.py`.

`core/runtime/texture_png.rv` and `texture_write.rv` compile with the shared raster and DEFLATE sources as `texture_png.rs`. `stdlib/runtime/png_adapter.rv` lends disjoint buffers. Textures require a final IEND, use high-byte conversion and omit the alpha plane when all samples are opaque. The private `_InflateStep` in `core/compression/inflate.rv` distinguishes tree, copy and block errors for textures. Export `InflateResult` unchanged to gzip and raw callers. The WebP reader in `core/raster/webp/raster_webp_prefix.rv` shares the canonical table builder and treats any nonzero reason as failure. Check complete files across the 65,535-byte block boundary with `python3 tests/library/png.py`. Run `python3 tests/library/glb.py` for embedded PNGs.

`core/raster/raster_png_blocks.rv` validates lengths and checksums and derives the exact scanline storage for either the whole image or the seven Adam7 passes. `_png_inflate` and Git use `inflate_zlib_payload` to verify the header and enforce its window while counting and decoding. Callers check the stream end and Adler checksum. Raw DEFLATE keeps the 32 KiB default. Check distances 256 and 257 with `python3 tools/contracts.py kernel.png_deflate --stage 2`. The common single IDAT case borrows compressed bytes. For multiple IDAT chunks, concatenate once after checking their order. Both the [freestanding API](kernels.md#png-images-in-caller-owned-memory) and `core/raster/raster_png_write.rv` filter 8-bit RGBA rows before compression. `core/raster/raster_png.rv` turns numeric errors into messages and supplies the shared zlib reader to EXR. `core/raster/raster_ico.rv` can read embedded PNG payloads. `python3 tests/stages/raster_filters.py` includes independent PNG fixtures from `tests/stages/raster_png.py`.

`core/raster/raster_farbfeld.rv` handles farbfeld. Preflight all eight bytes per pixel before allocating RGBA. Run `python3 tools/contracts.py stdlib.raster_farbfeld`.

`core/raster/raster_tga.rv` handles TGA. Subtract the palette origin after checking the index. Accept row interleaving and both axis reversals. Keep encoded packets inside one row. Run `python3 tools/contracts.py stdlib.raster_tga`.

`core/raster/raster_pnm.rv` handles Netpbm. The binary raster begins immediately after the delimiter. Space, newline and hash bytes are valid samples. Comments are permitted between plain samples. P4 padding is per row. Run `python3 tools/contracts.py stdlib.raster_pnm`.

`core/raster/raster_dds.rv` handles DDS. Clip the last block at both dimensions. Read alpha nibbles or three-bit selectors separately from the color indices. Run `python3 tools/contracts.py stdlib.raster_dds`.

`core/raster/raster_hdr.rv` handles Radiance HDR. Resolve axis orientation before decoding. Convert the shared exponent only after all four planes are present. Never carry an old-style repeat into another row. Run `python3 tools/contracts.py stdlib.raster_hdr`.

`core/raster/raster_ico.rv` handles Windows icons. Validate directory spans and dimensions. Restore the BMP header and height on a copy before applying the one-bit mask. PNG entries reuse the ordinary reader and writer. Run `python3 tools/contracts.py stdlib.raster_ico`.

`core/raster/raster_gif.rv` handles GIF. Honor interlacing and codes split across sub-blocks. The writer uses exact colors when they fit. Weighted median cuts use 5-bit bins and full-precision sums. Reset the 12-bit dictionary when full. Run `python3 tools/contracts.py stdlib.raster_gif`.

`core/raster/jpeg/raster_jpeg.rv` handles JPEG. Use [T.81](https://www.w3.org/Graphics/JPEG/itu-t81.pdf) Annexes B, C, F and G for marker and scan order. The first scan of each component snapshots its quantizer. Progressive decoding transforms blocks in ascending address order to reuse coefficient storage. The writer uses Annex K tables. Run `python3 tools/contracts.py stdlib.raster_jpeg`.

An explicit `raster.decode_as(packet,"mjpeg")` can read baseline AVI frames
without DHT. Install the encoder's Annex K definitions from
`raster_jpeg_tables.rv` once at the first scan only if no table appeared.
Keep automatic detection, TIFF, thumbnail and plain JPEG reads strict.
Run `python3 tools/contracts.py stdlib.raster_jpeg --stage 2 --cases 256`
to compare abbreviated packets, complete packets and partial table errors.

`core/raster/tiff/raster_tiff.rv` handles TIFF. The reader checks block arrays before drawing. TIFF shares zlib validation with PNG and LZW expansion with GIF. Pass RGB components directly for JPEG strips marked as RGB. The optional graphics lock still needs `jpeg-decoder` 0.3.2. Run `python3 tools/contracts.py stdlib.raster_tiff`.

`core/raster/webp/raster_webp.rv` handles lossless WebP. Lossless WebP shares canonical prefix tables with DEFLATE. The [bitstream specification](https://www.rfc-editor.org/rfc/rfc9649.html#section-3) uses zero bits for single-symbol trees. The writer subtracts green before left prediction and measures pixel runs twice to bound memory. Run `python3 tools/contracts.py stdlib.raster_webp`.

`core/raster/webp/raster_vp8.rv` handles lossy WebP. The VP8 reader follows [RFC 6386](https://www.rfc-editor.org/rfc/rfc6386.html). Filter reconstructed planes before centered chroma interpolation. Decode the optional ALPH chunk before color, using the RGBA buffer for VP8L scratch. The separate graphics lock still needs `image-webp` 0.2.4. Run `python3 tools/contracts.py stdlib.raster_vp8`.

`core/raster/exr/raster_exr.rv` handles OpenEXR. Use the [OpenEXR file layout](https://openexr.com/en/latest/OpenEXRFileLayout.html). Validate multipart offsets before slicing data, select the highest resolution and map signed data windows onto the display. RLE and ZIP share a predictor. PXR24 uses byte planes. PIZ inverts the wavelet on each 16-bit plane before applying the bitmap. B44 and B44A code groups of 16 half floats. DWA reuses PIZ Huffman codes, the ZIP predictor and JPEG zigzag order. Decode complete RGB groups before independent DCT channels. The writer stores straight RGBA samples. Run `python3 tools/contracts.py stdlib.raster_exr stdlib.raster_piz stdlib.raster_dwa`.

`core/raster/avif/raster_avif.rv` writes AVIF. The [AVIF file format](https://aomediacodec.github.io/av1-avif/) stores RGB in a profile 1 [AV1 still picture](https://aomediacodec.github.io/av1-spec/). Profile 0 carries optional alpha. Lossless 4 by 4 transforms use DC prediction and a tile-local arithmetic coder. Large images use a sizing pass to bound output memory. Run `python3 tools/contracts.py stdlib.raster_avif`.

`core/raster/svg/raster_svg.rv` renders self-contained [SVG](https://www.w3.org/TR/SVG11/) and SVGZ. Keep XML attribute spans tied to the input, decode references only after locating the quotes and never open an image URL. The flat index in `raster_svg_xml.rv` gives each subtree an exclusive end. `raster_svg_draw.rv` walks groups iteratively. Patterns, clips, masks and filters share surface and work limits to bound cyclic or repeated references.

`raster_svg_scan.rv` accumulates horizontal coverage over eight subrows. Compose premultiplied layers once and convert to straight bytes only at the final image boundary. `raster_svg_filter.rv` resolves earlier named inputs and their color spaces before each [filter primitive](https://www.w3.org/TR/filter-effects-1/). Run `python3 tools/contracts.py stdlib.raster_svg`, `python3 tests/stages/raster_filters.py` and `python3 tests/stages/qr.py`. Keep CSS names in `raster_svg_palette.rv` aligned with `core/color/color_names.rv`.

## Hash snapshots

The [BLAKE3 vectors](https://github.com/BLAKE3-team/BLAKE3/blob/master/test_vectors/test_vectors.json)
use a repeating 251-byte pattern. `tests/contracts/stdlib/hash.rv` checks
all three modes, extended output, snapshot forks and files. A full last
block remains pending until more data arrives. The stack has one subtree
per set bit of the committed chunk count. At a 64 KiB boundary,
`core/hash/blake3_files.rv` assigns aligned subtrees to workers. The host
always reserves at least one byte after queued work and joins results
in order. That final byte distinguishes a complete non-root subtree
from a root, which needs its full compression input for output seeking.

In `tests/contracts/stdlib/hash.rv`, `test_hash_reader_offsets` varies
the prefix from 1 to 65,535 bytes and tests total sizes from 131,071
through 131,076 bytes. This covers worker submission and the final
read after an unaligned prefix with ordinary random draws.
Run `python3 tools/contracts.py stdlib.hash --stage 2 --seed 1393137 --from-draw 0 --cases 96 --sdk-coverage --timeout 2400`.

For the additional output windows in `test_hash_output_windows`, feed
1,025 bytes of the reference pattern to Rust's `blake3::Hasher` and use
`OutputReader::set_position` with 65,535 and 2^64 − 64. Read 65 and 64
bytes respectively. `test_hash_reader_offsets` uses the unkeyed 32-byte
digest of 327,691 bytes for input `0`. Run
`python3 tools/contracts.py stdlib.hash --stage 2 --seed 164913 --cases 512`.

## Cryptography

`core/crypto/auth.rv` implements [HMAC](https://www.rfc-editor.org/rfc/rfc2104) and [HKDF](https://www.rfc-editor.org/rfc/rfc5869) over `core/hash/sha256.rv`. `stdlib/modules/hash/auth.rv` passes the constant-time tag comparison to RustV on every target and dispatches native work to a worker. Keep the callback internal to the adapter. Run `python3 tools/contracts.py stdlib.crypto` for RFC 4231 and RFC 5869 vectors.

`stdlib/modules/hash/crypto.rv` calls the AWS-LC provider already used by native TLS for entropy, AES-GCM and Ed25519. `crypto.seal` asks the provider to generate the nonce. The ciphertext with its appended tag works with `crypto.open` and the existing `encoding.open_aes256_gcm` spelling. `python3 tests/library/crypto.py` runs fixed independent test inputs on each compiler stage and optionally checks fresh output with the Python `cryptography` package. Keep secrets out of examples, logs and fixtures.

## Regular expressions

`core/regex/regex_parse.rv` builds a bounded syntax tree. `regex_program.rv`
emits an ordered Thompson program. The first path reaching an instruction
at a given byte has priority. `regex_search.rv` delays multibyte transitions
so Unicode and byte alternatives compete in order. A nullable star enters
as an optional plus to preserve empty captures. `regex_filter.rv` reuses
the two-way byte search and rejects only impossible starts. `regex_runs.rv`
handles one repeated character class. Text offsets count UTF-8 bytes.

`tools/regex_tables.py` reads the pinned Unicode 16 archive to preserve
the existing regex repertoire independently of the text library. Check
the compact names, ranges, word and folding data with
`python3 tools/regex_tables.py UCD.zip`. The SDK embeds
`core/regex/unicode_regex.bin` and works offline.

`regex_template.rv` remembers the closing brace and the last malformed
UTF-8 sequence so repeated invalid `${` prefixes take linear work.
`regex_rewrite.rv` binds names once per stream, resets the limit for each
record and checks the browser byte budget before copying each span.
`regex_text.rs` adapts text storage. `replace.rs` lends the synchronous
RustV loop a reader and writer callback. Hold both locks for the entire
stream. Validate the delimiter under the writer lock before opening the
reader so an invalid delimiter also discards staged output. Keep the
public `io.Reader` and `io.Writer` types in `tools/docs_api.py`.
Run `python3 tests/library/streams.py` and
`python3 tools/contracts.py stdlib.regex --stage 2`.

The [timestamp example](../docs/standard.md#examples) uses the native
clock and the RustV matcher and date formatter. Keep the optional Rust
host data libraries separate from these RustV imports. The portable SDK
test runs `tests/programs/text/regex_time.rv` and checks the clock round trip offline.

Run `build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/regex.rv`,
`build/rustv1 run tests/programs/text/regex_time.rv`, `python3 tests/library/streams.py` and
`echo "[]" | node tests/browser/docs_worker.cjs` after rebuilding the playground.

## Databases

[`core/database`](../core/database/) contains four standard modules.
The source manifest resolves the primary RustV file by its unique stem
through `sdk_packages.core_source`. Keep the helper order in `mk/library.mk`,
`mk/check/bootstrap.mk` and `tools/build_portable_sdk.py` aligned. PostgreSQL
and MySQL each compile `db_client.rv` and `db_text_protocol.rv` privately.
SQL Server shares the socket, deadline and transaction result checks. It
tracks the server's transaction descriptor in `tds_session.rv`. List its sources in
`tools/package_native_sdk.py` too. The REST interface depends on full
`std http`, so `std mssql` is excluded from the portable profiles.
See [the driver limits](../docs/databases.md).

[`db_schema.rv`](../core/database/db_schema.rv) and
[`db_schema_order.rv`](../core/database/db_schema_order.rv) ship with `std db`.
The first renders typed definitions and inverses. The second follows only
facts established by the selected files, including referenced key identities
and persistent constraint names after renames. Render both directions before
a write. Changing generated names, types or whitespace can change a recorded
rollback hash. Check compatibility with applied files before doing so.
The three server drivers share affected-row guards in `db_client.rv`.
The SQLite package uses a separate `_sql_revision` authorizer in
`sqlite_policy.rv` so ordinary `sqlite_store.migrate` stays creation-only.
Check `python3 tools/contracts.py stdlib.db_schema stdlib.sqlite stdlib.sdk_records`
and [the runner tests](../tests/stages/database/README.md).

The HTTPS server uses the same handlers and message limits as plain HTTP.
`net.ServerTls` shares an immutable configuration through one replaceable
reference. `stdlib/modules/net/tls_identity.rv` validates the chain format and
leaf key before taking the write lock. Clone the configuration before I/O.
`net.server_tls` accepts anonymous clients. `net.server_mtls` requires the
configured client CA, which remains fixed on every `net.replace_tls`.
The TLS session verifies proof of possession for both certificate roles. `net.tcp_server_tls` consumes the original
revision of the transport even if negotiation fails. Keep handshakes
inside the worker deadline in `core/http/http.rv` and the buffered server
in `stdlib/modules/http/http_server.rv`. The two paths both use the
SDK transport. Run `python3 tools/contracts.py stdlib.https stdlib.http
stdlib.net_tls --stage 2 --cases 32` and try
[Room Desk over HTTPS](../docs/web-forms.md#run-room-desk-over-https).
`tools/contracts.py` uses temporary certificates from `tests/sdk/http_component.py`
and hosts each test server in RustV. Keep test certificates out of the SDK.

`db.remote` binds one destination to the verified certificate identity.
`net.ClientTls` keeps the original hostname and optional server CA beside
the immutable client config. The private `_DbPeer` in `db_client.rv` checks
both before dialing. The port is independent. `db_text_protocol.rv` adds
`connect_mtls`, `query_mtls` and `transaction_mtls` to PostgreSQL and MySQL.
SQL Server keeps its existing PRELOGIN path. Use the [live fixtures](../tests/stages/database/README.md#verify-client-certificates)
for server-enforced client authentication and renewal. The disposable
PostgreSQL 17.12, MySQL 8.4.13 and MariaDB 11.8.9 runs rejected missing
and unrelated certificates, accepted both trusted client key pairs and
passed the server-only regression checks on a separately allowed login.
The [Linux service kit](../docs/toolchain.md#build-a-linux-service-sdk) also
passed these checks. The SQL Server fixture passed on SQL Server 2022
Developer 16.0.4335.5 over TDS 7.4. Use `build/service-sdk/rustv` in the live
commands. The kit uses system OpenSSL 3. Test `stdlib.net_tls` against
the full SDK's RustV peer for both wire formats.
Run `python3 tests/compiler/stdlib_sources.py` to check the RustV sources
for the TCP upgrade, remote configuration and both drivers' TLS operations.
`net.tcp_start_tls_pinned` authenticates a single DER leaf on an idle
socket. Keep both providers on `_cert_pinned_server` in `core/net/cert_usage.rv`.
The full SDK verifies the leaf in the handshake. The Linux service kit
verifies the OpenSSL peer, then checks its encoded leaf before exposing
the stream. Exercise both with `python3 tools/contracts.py stdlib.net_tls`
and `make check-service-sdk`. Include wrong names and CA substitution.

`net.tcp_start_tls` claims the shared socket at revision one before I/O.
The host adapter requires exclusive ownership and no buffered application
input. The WebSocket client and TCP upgrade share the SDK TLS adapter.
Keep the PostgreSQL SSLRequest and MySQL SSLRequest separate from the
first authenticated message. A MySQL cache miss can send a full password
only after TLS succeeds. MySQL 8.4 returns error 1295 when preparing
`START TRANSACTION`. The two fixed boundaries use COM_QUERY and check the
transaction flag. All application statements keep the prepared protocol.

For TDS 7.4, keep PRELOGIN framing in `core/net/net_tds.rv`. The existing
RustV session validates the name and issuer before `tds_login.rv` can send
credentials. The driver requests one 4096-byte connection without redirection.
Use the descriptor in the SQL Server ENVCHANGE tokens on both boundaries.
SQL Server 2022 can return a successful BEGIN with DONE_INXACT clear.
Unexpected changes in ordinary RPCs close the stream. Never replay COMMIT.

Run `python3 tools/contracts.py --stage 2 stdlib.db stdlib.postgres stdlib.mysql stdlib.mssql stdlib.net_tls stdlib.net_tds stdlib.tds_session`.
Keep both `mssql` and `net` in the suite's `EXTRA_MODULE_SUITES` entry so
Test Lab can connect `test_mssql_tls_policy` to `net.tcp_start_tds_tls`.
`python3 tests/contract_runner.py` checks all four policy references.
The loopback fixtures check binding, login refusals, commit sequencing,
transport closure and redacted diagnostics. Run [the live checks](../tests/stages/database/)
separately. Disposable PostgreSQL 17.12, MariaDB 11.8.9 and MySQL 8.4.13
servers passed verified TLS, wrong-name and untrusted-issuer checks.
MySQL passed cold and warm logins, including a restart with secure transport
required. SQL Server 2022 Developer (16.0.4335.5) accepted verified TDS 7.4
logins, bound requests, a rollback after a duplicate key and successful
transactions. Each stage matched 5,760 server-formatted values in 1,440 rows.
Send each 4096-byte client packet separately. Give UTF-16 result fields a
UTF-8 decoding budget of three bytes per code unit, including CJK text.
Live Data API builder remains unverified. Strict TDS 8.0 is outside the driver.

## Networking

`core/webapp/webapp.rv` separates paths from queries. Select a route shape before
considering methods so an unavailable literal cannot fall through to a
parameter. Reverse links verify the selected route. Parse media parameters
before comparing weights. Chromium can include a versioned media type even
when the user requests HTML. `core/html/html.rv` keeps fragments opaque and
renders the standard form model. Both modules use all five targets.

`core/webapp/webapp_room.rv` keeps one UTF-8 payload per ring slot and one
acknowledged offset per reader. A write returns the exact subscriptions
lost to queue depth or history eviction. Keep the private connection
number monotonic when a name is reused. A page is a value and may be
edited, so `room_ack` checks both the private range and the retained
payloads. A new stream name identifies a restarted document.
Run `python3 tools/contracts.py stdlib.webapp_room --stage 2` and
`build/rustv1 test examples/web/shared_notes.rv` for independent history
and byte accounting, stale acknowledgments and live WebSocket recovery.

`core/webapp/webapp_service.rv` shares one checked operation schema
across all targets. Include `webapp_json.rv`, `webapp_document.rv`,
`core/json/json_string.rv` and `core/json/json_literal.rv` for JSON
bodies and OpenAPI.
The literal reader also decodes SafeTensors names. Decode keys before
duplicate checks. Bind unsigned decimal tokens directly to preserve all
64 bits. JSON fields cannot shadow form, query or path values.
`webapp.responses` attaches final status schemas once per endpoint.
Keep authentication and the bare origin under application control.

`webapp_document.rv` compiles closed objects and arrays into one preorder
list. Offsets are local to each object and the 64-bit presence mask uses
one bit per member. The 16-level limit bounds parser and OpenAPI recursion.
Pass a single remaining value count through every sibling. Preserve the
original body in the declared string argument so a typed JSON decoder
sees exact integers. Check request and status declarations before adding a
document. Keep the web, portable and native source lists in the same order.

`core/http/http.rv` connects service calls, incoming requests and replies.
`core/http/http_client.rv` shares response binding with the portable HTTP
component. Both use `service_media` before decoding a body. Omit a blank
Content-Type when serializing a bodyless reply in `core/http_stream`.
Run `python3 tools/contracts.py stdlib.webapp_service stdlib.http_service stdlib.safetensors --stage 2`,
`build/rustv1 run examples/web/print_quote.rv` and
`build/rustv1 run examples/web/room_desk.rv`. Exercise the browser
form with [Room Desk](../docs/web-forms.md#try-a-typed-booking-form).

`core/webapp/webapp_coding.rv` shares the token, weight and whitespace
rules with media negotiation. Keep absent and empty Accept-Encoding
distinct. The chooser accepts any server preference for an absent field.
`http.cached_reply` chooses identity in that case. `http.prepare_asset` in
`core/http/http.rv` validates the whole offer list before deriving quoted
tags from the coding, media type and exact bytes. Apply `asset` only after
selection, including on HEAD. Preserve Vary on 304, 406 and 416.
`tests/contracts/stdlib/http_cache.rv` opens three loopback connections
per draw to compare validators and replay conditions. Run
`python3 tools/contracts.py stdlib.http_cache stdlib.webapp --stage 2 --cases 128`.
`tools/build_docs.py`, the portable builder and the synchronous SDK each
assemble `webapp_coding.rv` after `webapp_service.rv`.

Use `_ows` at HTTP token boundaries. `text.trim` removed line breaks
and Unicode spaces, so a malformed condition could match an entity tag.
Keep quoted parameter values intact and check byte limits before trimming.
Use `text.codepoints` and `text.slice_chars` here because the Playground
loads this source directly and does not expose `text_byte_at`.
Run `python3 tools/contracts.py stdlib.webapp --stage 2 --seed 318447 --cases 256 --sdk-coverage`.

Use `_local` for media, poster, caption and download addresses. It already
escapes HTML, so writing the result through `_attr` would double escape
query separators. Test `stdlib.html` with generated labels, multi-track
video and a query containing more than one field. `pcm.levels` works on
whole frames before downmixing so opposite-polarity peaks survive.
Its proportional bins share no samples. Use compensated summation of
squared samples and bound the mean square by the smallest and largest
squares before taking the root. With plain addition, 590 copies of the
`f32` bit pattern `0x3eb33333` exceeded the peak by one `f64` step.
`html.waveform` clips only the display. Run
`python3 tools/contracts.py stdlib.pcm stdlib.html --stage 2 --replay 0`
for the rounding regression and both column limits.

Use `_sample_means` in [PCM](../core/pcm/pcm.rv) for mixing and centering.
The expansions retain small samples through nested cancellations.
Keep the remainder of the mean separate until subtraction. For example,
centering `[1.0, 2.0, t]` leaves `-t/3` at the first sample even if the
mean rounds to 1 in double precision. For values near an `f32` midpoint,
compare the total with the scaled midpoint before rounding. Reproduce
with `python3 tools/contracts.py stdlib.pcm --stage 2 --seed 371054 --cases 2048`.
To check a new rounding case independently, write each finite sample as
an integer multiple of 2^-149 and round the exact rational result once.

The [Listening Room example](../examples/web/listening_room.rv) combines
`multipart.parse`, `wav.read_pcm16`, two `dsp` cascades and
`http_stream.download`. Keep the upload bound in sync with the form and
leave space for multipart headers. One immutable comparison is shared on
loopback. Use a fresh UUID per published comparison and the complete take path
as its ETag. This keeps stale players from mixing versions and avoids a
second full scan of three WAVs. Keep a request's reader bound to that
immutable take, even if another upload replaces the current session. Never open the supplied filename.
Run `build/rustv1 test examples/web/listening_room.rv` for host and origin
checks, failed replacement, byte ranges, HEAD and validators. Verify
seeking and saving in both browsers using the [recording guide](../docs/web-forms.md#compare-a-recording-in-listening-room).

`http.serve` accepts named, stored and inline handlers. In
`bootstrap/parser.rs` route inline handlers through `ClosureMode::Job`
so each dispatch can own an immutable capture in its future. The listener
uses the existing connection limit and deadline. Keep borrowed callbacks
out of this path. Exercise `test_http_handler_ownership` in
`tests/contracts/language/diagnostics.rv` and `test_http_bounded_serving`
in `tests/contracts/stdlib/http.rv` using `python3 tools/contracts.py
language.diagnostics stdlib.http --stage 2`.

`core/http/http.rv` runs inside the existing full SDK server. Keep the include in
`stdlib/modules/http/http_server.rv` so the standalone HTTP client and portable
kit have no server dependency. The transport owns connection framing,
including HEAD suppression. Rebuild the SDK and run
`build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/{webapp,html,multipart,sse,http}.rv`. The last
suite opens ephemeral loopback listeners. Run
`build/rustv1 run examples/web/horizon_press.rv` for a browser session.

`core/multipart/multipart.rv` retains only unfinished headers or delimiters across
reads. An empty final piece can close a file. Finish with `eof=true` before
using the result. `core/sse/sse.rv` commits IDs on blank lines. Restart drops
unfinished messages and preserves retry delays. These modules and the
HTML file controls and SVG plots use all five targets. Only the full HTTP
module connects them to a transport. `http.event_reply` sends a finite
batch. One client deadline covers the entire event stream. Run
`build/rustv1 run examples/web/fieldbook.rv` and follow the
[upload and reconnect checks](../docs/web-forms.md).

`core/sse/sse.rv` stores whole encoded frames in circular slots.
Eviction clears the slot even when the byte cap is reached before the
count cap. Always change the publisher name when restarting the sequence.
`core/http/http_content.rv` keeps the cursor inside each returned frame.
Send one reset at the position just before the oldest retained event so
a disconnect during the recovery page can resume. An idle comment leaves
the ID unchanged. Keep the SSE playground sources paired with
`core/runtime/source_playground.rv` in `tools/build_docs.py` for UTF-8
byte offsets. Run `python3 tools/contracts.py stdlib.event_feed
stdlib.sse stdlib.http_stream stdlib.http_content stdlib.http --stage 2`
for the frame model and a held subscriber on a loopback server, then
`build/rustv1 test examples/web/harbor.rv`. Check two clients with
[Harbor Watch](../docs/web-forms.md#follow-a-live-tide-gauge).

The fixed server uses `_decoder` with the listener limit. The public
streaming decoder keeps its 16 MiB maximum. Check decimal length overflow
before multiplying, even at the native maximum. The loopback package
sets a zero body limit and validates its port before dispatch. Keep
the 100-continue handshake after the framing and body checks. A streaming
API caller still receives status 417 for expectations. `tests/library/http_server.py`
uses raw peers to check the two protocol versions, response replacement,
limits, interim replies, trailers and private handler failures.

`core/http_stream/http_stream.rv` implements single-request HTTP/1.1 framing on
all five targets. Keep `core/time/civil_calendar.rv` and `core/time/utc.rv` in the same
module for Date formatting. The decoder buffers bounded bodies. Trailers
stay separate. `core/http/http.rv` runs `serve_streams` over `std net` on the
full SDK. The server writes a chunk before requesting another and ends
a failed response without the final marker so readers see the failure.
The caller owns the listener. Run
`build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/{http_stream,http}.rv`.
The loopback checks include one-byte reads, peer disconnects, a stalled
reader, deadlines, cancellation and a producer gated by the client's
first read. Try [Weather relay](../docs/web-forms.md#watch-a-recording-arrive)
to exercise the same recording as HTML, CSV and events.

The [upload path](../docs/api/http.md#stream-an-upload) shares the
request decoder and connection pool. In streaming mode keep a count
instead of retaining body blocks in the cursor. `receive_request` returns
decoded bytes for one feed. `end_request` supplies the final trailers.
Keep the 16 MiB cap and 417 behavior on the buffered entry points.
`serve_uploads` accepts a sink before sending 100 Continue and waits for
each sink write before reading again. Only publish staged data after the
closing delimiter and trailers have passed validation. Keep the four
types in `tools/docs_api.py` and the source order in the module lists.

Run `python3 tools/contracts.py stdlib.http_stream stdlib.http stdlib.http_content --stage 2 --cases 256`.
The loopback tests gate the next block on sink delivery, reject invalid
trailers and check that cancellation leaves the previous file in place.

[Waypoint and Carry](../docs/web-forms.md#resume-with-waypoint-and-carry)
use `core/http/http_tus.rv` on both sides of an upload. Keep protocol and size
checks in `http_stream` so a browser or a test can exercise the same state
transitions without files or sockets. List the source after `http_response.rv`
in the codec builds. `http.serve_uploads_with` admits a sink before
100 Continue and lets application refusals preserve protocol headers.

The full SDK adds `core/http/http_store.rv` to `http`. Each upload has an
immutable creation record. Publish each nonempty PATCH or length
declaration with its bytes in the next numbered directory. The no-replace
rename decides the winner across processes. Never infer completion from
a staged file or skip a committed number. Find the last directory by
exponential and binary search. Downloads cache one stamped extent and
seek on a new range. Keep external edits and online cleanup out of the
store. A killed process may leave an unnumbered workspace.

Run `python3 tools/contracts.py stdlib.http_tus stdlib.http_store stdlib.http --stage 2 --cases 256`.
Repeat Carry with its receipt after a server restart, then compare
the downloaded bytes. Keep the initial station route when restarting
on a different loopback port.

[Parcel](../docs/web-forms.md#receive-a-delivery-in-parcel) receives one
raw PUT or a browser multipart batch. Keep committed items inside a
temporary directory until final HTTP and form validation. Only the
generated file names reach `fs.join`. Keep the form URL free of a trailing
slash. A `no-referrer` policy caused Chromium to send a null Origin on
form submission. Use `strict-origin` and require an exact origin for POST.
Run `build/rustv1 test examples/web/parcel.rv`. Check multi-file submission
and receipt reloads in a browser after changing request headers.

`core/http/http_response.rv` shares the line scanner, chunk extension grammar
and trailer policy with `core/http_stream/http_stream.rv`. The request side caps a
buffered body. The response side returns each fragment directly. Pass
the original method for HEAD and CONNECT, preserve bytes after the
boundary and signal EOF only after a clean close. Keep the response
types in the docs inventory and the source in all HTTP codec lists.
Run `python3 tools/contracts.py stdlib.http_stream stdlib.http_content`
and `build/rustv1 test examples/web/receive.rv` for fragmented reads,
reply round trips and failed local downloads. See [Receive a file](../docs/web-forms.md#receive-a-file).

The private `_Progress` checkpoint in `core/http/http_response.rv` tracks
counts, head presence and flags. A caller can assign public fields on
a mutable receiver despite its private constructor. Before either
`receive` or `end_response`, compare the progress with the last result
so a smaller count cannot restore a spent budget or a flag hide EOF.
The check does not copy or authenticate metadata contents.
Run `python3 tools/contracts.py stdlib.http_stream --stage 2 --replay 0`
for the count reset and `--replay 1` for the framing budget.

`core/http/http_content.rv` gives a request its own bounded reader or chunk
producer. Stored callbacks live in records because an ordinary borrowed
callback cannot outlive its call. Send `begin` and then call `next` once
after each successful write. Keep the file stamp with the path and tag.
`http.file_content` validates it even for a HEAD request. The server
selects metadata before writing. A later error closes the peer without
a final chunk or a second status line.

The [range guide](../docs/api/http_stream.md#resume-a-download) records
the bounds. Overlapping and adjacent ranges merge. For multiple parts,
buffer at most 4 MiB of data to check for boundary collisions before
committing the headers. Use `core/http/http_date.rv` in both HTTP modules.
Include the date and content sources in embedded, portable and browser
builds when changing their source lists. Run
`python3 tools/contracts.py stdlib.http_content stdlib.http_stream stdlib.http stdlib.http_retry`.

For [retry and link tests](../docs/contract-tests.md#check-retry-dates-and-delays)
run `python3 tools/contracts.py stdlib.http_request stdlib.http_retry --stage 2 --cases 512 --seed 725642 --sdk-coverage`.
Keep the retry year cutoff and legacy separator checks distinct from
conditional requests. The same two digits can select 1970 or 2070 and
the corresponding weekday must change. In the default policy an explicit
`Retry-After` takes precedence over the rate-limit reset timestamp.

`emit-sync` embeds `url.ip`, `url.Ip`, `url.segment` and `url.decode_segment` from `core/url/url.rv` and `core/url/url_address.rv`. The decoder assembles UTF-8 scalars directly. It continues scanning after a bad scalar so malformed escapes keep priority. Keep the restricted calls in `bootstrap/parser.rs`, `tools/target_matrix.py`, `playground/sdk.js`, `playground/wasm/bridge.rv` and the [import table](../docs/embedded.md#scope) in sync. Run `python3 tests/stages/synchronous_ip.py` and compare `tests/programs/network/url_segments.rv` with `python3 tests/sdk/language_programs.py --playground`.

Native, web and browser programs share the URL record and [WHATWG parsing rules](https://url.spec.whatwg.org/#url-parsing) in `core/url/url_value.rv`. `stdlib/modules/url/adapter.rv` links the existing RustV NFC implementation. `tools/idna_tables.py UCD.zip IdnaMappingTable.txt` checks the pinned Unicode 18 tables. Use `python3` to run it and pass `--write` to regenerate. Retain rejection of malformed `xn--` domains even on the ASCII fast path. `core/url/url_transport.rv` supplies HTTP, Git and WebSocket policy. Git checks the raw origin independently in `core/git/git_transport.rv`. Embedded hosts read the `core/url/url_transport.rv` view through [the host adapter](../stdlib/host_url/README.md). Keep `rustv_host_url/std` enabled in both full SDK record profiles, and exercise `tests/sdk/lantern_host.py` plus `python3 tools/contracts.py stdlib.url_policy`.

The Punycode limits in `core/url/url_punycode.rv` apply in both directions.
A label of 961 successive code points starting at U+4E00 fits the scalar
budget but encodes to 2,001 bytes. Reject it before returning a URL that
would fail to parse after serialization. Run
`python3 tools/contracts.py stdlib.url_inputs stdlib.url_policy --replay 0`.
Include `core/url/url_idna.bin` and `core/url/url_mappings.bin` in the contract
snapshot, its source ID and the directory containing the IDNA companion.
The companion uses `unicode.normalize(value,"NFC")` for the adapter hook.

`core/url/url_scope.rv` checks continuations on normalized components. Avoid basing the decision on a string prefix of the whole URL. Keep the path prefix case sensitive, trim trailing slashes only on the base and require a component boundary. Run `build/rustv1 run tests/programs/network/url_scope.rv` and `make build/gitbox && python3 tests/gitbox/gitbox_pagination.py build/gitbox` after a change.

Both native clients compile `core/http/http_client.rv`. Keep this source separate from the full server in `core/http/http.rv`. Send `json.encode_record` output so field order and single-precision numbers survive. `http.read_json` decodes only the unread text. Run `python3 tests/stages/http_client.py` to exercise the wire format and a partially consumed stream.

`http.get_text` uses the same bounded response path as other GET calls with a fixed 16 MiB cap. Keep the cap on `_follow` so declared lengths fail during header admission and chunked or close-delimited bodies fail as they cross it. `tests/contracts/stdlib/http_fetch.rv::test_fetch_text_limit` sends only an oversized Content-Length header; `python3 tools/contracts.py stdlib.http_fetch --stage 2 --cases 1` checks the public call without allocating a large body. Callers needing a larger limit can use `http.get_public_bytes` and decode its result.

In `stdlib/modules/http/http_connection.rv`, move one 16 KiB heap buffer
from the header exchange to the body reader. Copy only the received bytes
into the decoder checkpoint. Return only the socket to the idle pool.
An inline buffer enlarges every future that owns the pending read.

`stdlib/modules/http/http_client.rv` manages stream cursors. `core/http/http_request.rv` chooses the most recently returned matching socket after removing the 90-second expired prefix. The shared pool keeps 32 sockets. A client keeps at most the smaller of its permit limit and 256. `stdlib/modules/http/http_connection.rv` compares scheme, hostname and port under one lock, then probes the socket outside it. Only a pending read allows reuse. EOF, an error or any unread byte disqualifies that connection. If the idle peer closes during the next exchange, `core/http/http_cursor.rv` allows one new connection for a bodyless `GET` or `HEAD` only before the first response byte. The decoder owns every partial status line until the headers are complete. `_response_chunk` drains pending wire bytes before another read. The native adapter keeps each completed decoder transition with its unread suffix across cancellation, including a split chunk header. The returned byte budget is present while framing remains active. `some(0)` still permits trailers. `none()` releases the slot with the final data, even if the reader never calls again. Check with `python3 tests/stages/http_client.py`. Each response holds an active permit until the body ends, fails, closes or drops. Release the permit as soon as the RustV receiver reports a complete message. The caller’s byte limit can reach zero before an unknown-length body ends. Check HTTP/1.1 reuse by counting requests per connection at the peer because a pool can choose any idle connection. Keep bytes in the shared cursor until the read completes so a cancelled reader cannot silently consume part of a body. Wake the reader before locking the cursor in `http.close`. Run `python3 tests/stages/http_client.py` for HTTP/1.1 reuse, bounded reads, delayed bodies, JSON and the three reference examples against loopback.

`python3 tests/library/net.py` checks each example in `docs/api/net.md` by heading. With OpenSSL installed, two trusted loopback clients check the TLS server on either side of its identity reload. Keep this separate from the untrusted WebSocket fixture. `check_tls_client` builds the client certificate example and checks the argument hint and three 65,536-byte file limits. With OpenSSL it also configures a one-day test identity for `sql.example.org` without connecting to the host.

`stdlib/modules/net/net.rv` owns native sockets. Cloned handles share a RustV `task.Slot` holding the live endpoint. The first successful close clears it and signals the cancellation token to wake outstanding waits. Writes on a byte stream close on failure or timeout, since partial writes cannot be rolled back. `core/net/websocket_upgrade.rv` handles the [RFC 6455 handshake](https://www.rfc-editor.org/rfc/rfc6455#section-4) and reuses the RustV SHA-1 and Base64 code. The two accept functions in `core/net/net_socket.rv` select the policy for the shared handshake under one listener deadline. The default `net.ws_accept` rejects every `Origin` header because browser pages can connect to local WebSocket listeners. `net.ws_accept_origin` requires one syntactically valid HTTP(S) Origin matching the caller's exact allowed value. The native adapter passes this policy through `core/net/net_socket.rv` before sending the upgrade reply. See `tests/contracts/stdlib/websocket.rv` for direct and live rejection checks. `core/net/websocket_frame.rv` validates the direction, opcode and lengths before reading the body, enforces a 4 MiB aggregate limit and decodes UTF-8 after reassembly. `core/net/websocket_io.rv` resumes queued writes before a new packet, including a cancelled pong. `net_websocket.rv` stores each write offset before suspending again. On upgrade, `_ws_headers` checks queued bytes before waiting on the transport. `handshake_end` scans from three bytes before the prior length and the reader drains only the completed header. A completed peer close is delivered even if the reply fails. `tests/library/websocket_peer.py` exchanges raw frames with both roles through `tests/library/net.py`. TLS clients use the SDK's TLS provider and WebPKI roots. The plain server example is for loopback. Run `python3 tools/contracts.py stdlib.websocket --stage 2` and `python3 tests/library/net.py` for protocol, local transport and guide coverage.

`tests/contracts/stdlib/websocket.rv` calls the production upgrade,
header and message functions directly. Keep the `native.View` and
`native.Buffer` functions in the SDK. A byte-oriented loopback peer
checks the buffered upgrade, fragmented UTF-8 and control messages
without using the SDK frame encoder. Run
`python3 tools/contracts.py stdlib.websocket stdlib.websocket_io --sdk-coverage --stage 2`
to measure both paths.

`_tcp_output` in `core/net/net_lifetime.rv` drains prefix and payload in order before any flush or shutdown. TCP frames, WebSocket upgrades, HTTP requests, interim replies and final responses share this loop. `stdlib/modules/net/net_output.rv` borrows both slices and keeps the original I/O error. WebSocket data frames use `_ws_output` because they also need to resume pending replies across cancellation. Check `python3 tools/contracts.py stdlib.net_lifetime` and the short writes, overshoot and completion errors in `tests/programs/runtime/adapters/net_output_tests.rv`.

The TCP read half owns a queue of incomplete bytes. `core/net/net_lifetime.rv` requests at most 8 KiB of missing input at a time. `_tcp_message` inspects the prefix before it asks to consume anything. `stdlib/modules/net/net_host.rv` keeps both steps under one lock and deadline. Use named `RvAction` implementations on `Input` and `Fill` for these nested reads. Implicitly captured borrows on two async closures can prevent the backend from proving `Send` when a user calls either reader from `task.submit`. Run `python3 tools/contracts.py stdlib.net_lifetime stdlib.net --stage 2`. A raw read consumes the queue first. `tests/programs/network/net.rv` interrupts headers and payloads and retries the same stream.

## Files

`core/fs/fs_paths.rv` checks path components and affixes, interprets metadata and
bounds the directory display as each entry arrives. `stdlib/modules/fs/fs_paths.rv`
keeps the native names and open directory iterator on one worker. Leave full
paths intact for `child_directories` and only convert leaf names for `directory`.
Use `python3 tools/contracts.py stdlib.fs` to exercise both views.

`core/fs/fs_read.rv` caps reads at one extra byte unless the limit is already
the maximum integer. A worker owns the vector through the size check, then
converts it into a string or shared bytes. `stdlib/modules/fs/stamped_read.rv`
checks identity on both sides of an operation. Keep the short-read check
inside that interval. `find_stamped` reuses a single block and a compiled
byte search, carrying one fewer byte than the needle length. Check the
sum before allocating and the last possible match before adding an offset.
The native slice length cannot represent every synthetic width supplied in
`tests/contracts/stdlib/fs_policy.rv`. Run `python3 tools/contracts.py stdlib.fs_policy stdlib.fs_bounds` to check injected failures alongside real file operations.

[`core/streams/streams.rv`](../core/streams/streams.rv) defines native `Reader` and `Writer` traits and the file, memory and buffered implementations. Readers return the next state with each chunk. A short read leaves the pipeline open. An empty chunk ends it. `pump` preserves prefetched bytes and queued writes across limits. `transfer` flushes to the underlying writer. The caller retains responsibility for `io.commit` or `io.discard`. `BufferedWriter` has a public constructor. Check capacity and count even on flush. Validate the parts against the count once per drain, before joining or touching the destination. Scanning them on each small write would make filling the buffer quadratic. File handles share state even in a memory snapshot. Run `python3 tests/stages/stream_traits.py` for custom implementations, copies, error paths and the [reference](../docs/api/streams.md).

`core/fs/fs_write.rv` stages output before publishing it. Replacement syncs the
parent on Unix, so a sync error can describe a file already visible to readers.
Permission-preserving writes inspect links before accepting an exact mode.
`stdlib/modules/fs/fs_write.rv` holds the native temporary file and non-Unix
permissions in the worker. Run `python3 tools/contracts.py stdlib.fs`.

`stdlib/temporary/named.rv` supplies file handles and the no-overwrite
rename shared by staged writers, directory publication and Git checkout.
On Unix use `symlink_metadata` for the second identity query. Reopening
the file for reading would break publication after restoring mode `000`.
On Windows open reparse points directly and compare the entire file ID.
RustV keeps both halves of the wide identifier. Only errors 1, 50 and 87
permit the legacy query. Keep the width marker when comparing identifiers.
The Unix owner check in `core/fs/fs_write.rv` is shared by private state,
the desktop socket directory and selected identity files. It requires
the effective user and rejects every group and other permission bit.
`core/runtime/service_policy.rv` checks startup ownership and length, and
rounds the remaining monotonic budget up to poll milliseconds. Interrupted
waits still use the original deadline. Run `python3 tools/contracts.py stdlib.fs_policy stdlib.service stdlib.desktop`.
The staging helper checks the nine mode bits and scans native Windows code
units for embedded NULs in RustV. Keep unpaired surrogates intact. The
adapter requests delete-on-close for anonymous files and write-through
without replacement for `MoveFileExW`. `stdlib/modules/random/entropy.rv`
calls the Windows system provider directly. The modules and staging helper
share this adapter through `rustv_temp::entropy::fill`. Keep the slice
test in `tests/programs/temporary/entropy.rv` so Cargo checks visibility
from outside the helper crate with `cargo test -p rustv_temp --test entropy`. Linux and Android keep
the kernel random source with blocking initialization and exact reads.
`stdlib/temporary/unix.rv` passes native path bytes to exclusive rename.
The helper has no external crate dependency. Check the Windows constants with
`x86_64-w64-mingw32-gcc -std=c11 -fsyntax-only tests/programs/packages/temporary_layout.c`.
Run `python3 tools/contracts.py stdlib.identity`.
Run the `rustv_temp` tests for racing writers, substituted files and
fallback publication.

`stdlib/modules/fs/fs_directory.rv` manages directory workspaces. A temporary handle checks directory identity before cleanup. Keep the handle alive for as long as its path is in use. `fs_copy.rs` rejects links, streams regular files with a stamp check and counts every descendant and byte before publishing. Use the original workspace handle when comparing each source directory with the destination. Source trees need to stay stable for a consistent snapshot.

`staged_text.rs` takes an optimistic snapshot before invoking the `fs.update_text` callback. A process-local commit lock covers the final check and publication for staged writes. Use external coordination for other writers. The callback must run outside that lock. `AsyncFnOnce` also permits captured closures inside submitted jobs. The operation checks both the original stamp and its bytes. On Unix a directory sync can fail after publication.

Run `python3 tests/stages/file_ops.py` for competing edits, native names, exchanged temporary directories, bounds, link and special file rejection, and reference examples. `python3 tests/library/standard.py` exercises the original staged publication API.

`fs.read_text_bounded` decodes the owned buffer from a regular file after the same one-byte limit probe as `read_regular_bounded`. `stdlib/modules/fs/file_stream.rv` uses the shared `io.Reader` and a bounded task queue. The producer waits for space outside the blocking worker. Bad input sends a final error before closing.

### File notifications

`core/fs/fs.rv` combines duplicate paths and removes roots already covered
by a recursive ancestor. Native path keys sort by component, so a tree
and its descendants occupy a single run. Use `fs.relative_to` for the
prefix check to preserve non-UTF-8 paths and component boundaries. Keep
both shallow roots when one contains the other. `stdlib/modules/fs/watch_events.rv` shares one notification queue between `watch_change` (coalesced) and `watch_next` (one event). If detail is lost the consumer gets a rescan request. Run `python3 tests/library/file_streams.py` and `python3 tests/library/streams.py`.

On Linux and Android, `core/fs/inotify.rv` registers each directory before
enumerating children, retires moved subtrees and matches rename cookies
across reads. A move out of scope can lack a destination. Always report
the first half. `_inotify_batch` reads the four native-endian words and
checks the complete name span, including its NUL, before delivery. Only
the borrowed path slice crosses to the OS. `_inotify_receive` polls again
after interruptions and gives shutdown priority over a ready descriptor.
`core/fs/unix_open.rv` chooses the inotify creation flags.
`core/fs/inotify.rv` selects a mask for explicit roots or descendants
and classifies missing children. Check masks and field offsets with
`cc -std=c11 -fsyntax-only tests/programs/runtime/inotify_layout.c`.
`stdlib/modules/fs/inotify.rv` owns the three Linux calls. The shared
`unix_poll.rv` preserves both readiness results. `stdlib/modules/fs/watch_linux.rv` polls
a shutdown socket with the inotify descriptor and installs a replacement
only after all its roots register. Mark a lost watch stale so the next
request with the same roots registers again. Run `make check-standard` for the live move, native
filename, queue overflow and failed registration tests. Use
`python3 tools/contracts.py stdlib.inotify --stage 2` on any host for
the event rules. The synthetic source in `tests/contracts/inotify_host.rv`
can split a rename across reads, inject loss and fail a recursive add.

On Windows, `core/fs/watch_windows.rv` reads the counted UTF-16 names from
`ReadDirectoryChangesW`. `_deliver_notices` tests both names against the
file filter and clears a pending rename on overflow. Keep pending rename
halves per directory. The host supplies the ordinal comparison and joins
the original UTF-16 names to the watched directory. Some
implementations pack records on two-byte boundaries. Read the headers
as bytes and reject any offset that overlaps the name. Run
`python3 tools/contracts.py stdlib.watch_windows --stage 2` on any host.
`_notice_size` checks successful lengths and maps `ERROR_NOTIFY_ENUM_DIR`
to an empty batch. `_notice_wake` accepts a shutdown packet or a timeout.
Verify the native `OVERLAPPED` layout and notification flags with
`x86_64-w64-mingw32-gcc -std=c11 -fsyntax-only tests/programs/runtime/watch_layout.c`.
`watch_windows.rs` uses one private completion port per active set and
one outstanding read per directory handle. Cancel and drain all packets
on shutdown and partial registration. Each completion returns one
allocation. Keep the shutdown packet null. Run `python3 tests/library/file_streams.py`
on Windows for recursive edits, replacement and file filtering. Use a
native Windows runner for existing subdirectories. Wine can miss edits
below them.

On macOS, `core/fs/fsevents.rv` checks ancestors against canonical roots.
A shallow root also matches its direct children. Watch the containing
directory for a file and keep the file itself in the filter. Coalesced
flags can describe multiple changes. Report drops and root moves as
rescan events even outside the filter. `_deliver_changes` checks liveness
before borrowing each name and delivers all coalesced flags for that path.
The host checks the index before touching the native arrays. `watch_apple.rs` schedules the
stream on a serial dispatch queue. FSEvents retains the shared context
for its callbacks. Mark delivery inactive before stopping, invalidating
and releasing the stream. Use `python3 tools/contracts.py stdlib.fsevents`
on any host and `python3 tests/library/file_streams.py` on macOS.

Other platforms use `core/fs/watch_snapshot.rv`. Walk each selected root
and compare native metadata, never file contents. Match renames by device
and inode for directories and single-link files. Stop after 256 edits
and request a rescan. A scan error retires the worker. Calling
`fs.watch_paths` again takes a new snapshot. On FreeBSD, NetBSD, OpenBSD
and DragonFly, `core/fs/watch_snapshot.rv` selects vnode registrations,
controls the two-second rescan deadline and rejects error notifications.
`watch_bsd.rs` keeps files live. `kqueue.rs` transfers a single record
per call so different native strides are safe. Verify each BSD header with
`cc -std=gnu11 -fsyntax-only tests/programs/runtime/kqueue_layout.c`. Use the 200 ms polling fallback
for trees over 512 entries, special files and descriptor limits.
`_watch_snapshots` in `core/fs/watch_snapshot.rv` checks cancellation
before waiting and before scanning, replaces the watch only after changes
and reports overflow once. `watch_poll.rs` owns the thread, descriptor
lifetimes and metadata calls. Run
`python3 tools/contracts.py stdlib.watch_snapshot --stage 2` for
synthetic changes. `make check-standard` runs `tests/programs/storage/watch_events.rv`
for the shared queue, snapshot changes, BSD vnode hints and Linux moves.
`python3 tests/library/file_streams.py` exercises recursive roots, replacement
and file filters against the active backend on every host.

## Tasks

Pin callback and transport futures before passing them to nested waits.
`task_clock.rv` returns the poller directly. `_wait_turn` in
`core/runtime/task_schedule.rv` decides whether to yield or probe the
deadline or cancellation input. Debug builds box nested callback futures
to bound stack growth. Builds without debug assertions pin them inline.
The standalone and serial drivers borrow the main future in `wait_main`.
In `task_jobs.rv`, cancellation must still precede callback construction.
In `task_pool.rv`, drop the body before joining children that may need its
resources.

A stored `task.wait_cancelled_timeout` needs a sendable future even for the
zero-time poll. The native wait owns its cancellation handle and the probe
owns a clone. Borrowing one handle across both callbacks breaks translation
of a stored reference. Run `python3 tests/stages/task_channels.py build/rustv2`
for both paths and `python3 tests/stages/library_catalog.py` for all references.

`core/runtime/task_state.rv` keeps one-based links for the least and most
recently used cache entries and a chain of vacant slots. The host
moves the index into each mutation while the mutex is held. Cloning a
shared index for a write would copy every key. `_cache_access` converts
one-based links to payload offsets. Only a new link needs more storage.
Call the owning mutation directly. Passing an index clone through a match
can cause a full link copy. Check `tests/programs/runtime/tasks/task_cache.rv`.
Check `python3 tools/contracts.py stdlib.task_policy` for free-slot reuse,
eviction and disabled caches. Register public adapters in `NATIVE_INTERFACES`
in `tools/docs_api.py` before loading their internal RustV state functions.
Type-first fields supply the record layout too. Run
`python3 tools/standard_signatures.py` and `python3 tests/compiler/stdlib_sources.py`
after moving an adapter. `stdlib/modules/task/task_cache.rv`
drops displaced native values after releasing their guards, which lets
a destructor safely access its owner. `tests/programs/concurrency/task_pool.rv` covers reentry
and `tests/contracts/stdlib/task.rv` compares operations to a list model.

`core/runtime/task_schedule.rv` uses `_sweep` for queue selection and for waiting
on a token and its ancestors. `task_channels.rv` owns the pinned futures. The synchronous RustV `_pair_status` maps the winning branch to the three terminal flags. A successful read leaves every flag clear. Keep the test recorder’s static labels at the host boundary.
Return immediately on the first ready input to preserve losing values.
A closed receiver never gets polled again. `stdlib/modules/task/task_pool.rv` catches unwinds
on the polling thread, including after a suspension. Keep the first error
until all accepted jobs retire, even if it arrives after sealing.
Exercise deep cancellation chains and suspended panics with `tests/programs/concurrency/task_pool.rv`.

`core/runtime/task_schedule.rv` clips retry delays before doubling. The inline
`__rustv_attempts!` macro keeps lending callbacks in the caller's future
so the backend can check whether a spawned task is sendable. Test retry
timing with `tests/programs/concurrency/task_clock.rv`. Run
`python3 tools/contracts.py stdlib.task stdlib.task_policy --cases 512 --seed 511049`
for queue, pool and cancellation trials. The policy companion takes
complete declarations from `_worker_limit` onward in `core/task/task.rv` plus
the state and schedule files. Supply limits and callbacks directly to
check revision exhaustion, saturated delays, cache link ownership and
secondary errors while draining without sleeping or creating giant pools.

`stdlib/modules/task/task_signal.rv` owns one atomic flag per token. Register under the listener lock after checking the flag and detach the list only after setting it. Wakers can re-enter the token, so release replaced wakers and signal detached ones outside the lock. `tests/programs/concurrency/task_pool.rv` checks long lineages and `tests/programs/runtime/tasks/task_signal.rv` covers concurrent registration, publication and abandonment.

`stdlib/modules/task/task_channels.rv` stores the earliest absolute deadline in each cancellation token. Poll the clock before messages, including at the exact boundary, and rotate the first receiver per left inbox for `select_pair`. Awaiting `task.next_until` can be cancelled without consuming the group result. Check cancellation again in `io_writer.rs` immediately before persisting the temporary file. An OS replacement already in progress must report its actual result.

`bootstrap/test_time.rs` splits a bounded trace by case. `core/test/test_schedule.rv` checks names, formats checkpoints, enforces the 1 MiB case limit and selects the exact recorded step without wrapping an unsigned decimal. `core/runtime/clock_session.rv` assigns event numbers, advances the byte offset only after a successful write and rejects leftover replay rows or earlier failures. Keep the failure flag through later successes. Run `python3 tools/contracts.py stdlib.test_schedule stdlib.clock_virtual` and `python3 tests/stages/task_deadlines.py`. `stdlib/modules/task/task_session.rv` owns the file handles and replay rows for each isolated test. Both SDKs use `task_replay.rv` to drive the test on one thread. Worker waits hold the current instant until completion or cancellation. Its `checkpoint` callback runs under one thread-local borrow. Release that borrow before advancing. Keep `test.advance` and `test.event` in `tools/docs_api.py`'s `ADAPTER_SIGNATURES` so compiler metadata and documentation exclude the private callbacks. Check with `python3 tools/standard_signatures.py`. Test the policy and inactive clock with `python3 tools/contracts.py stdlib.test stdlib.test_schedule`. Timeouts, retry backoff and the monotonic timer use the scheduler clock. Keep real network, filesystem and worker tests outside that runtime. Run `python3 tests/stages/task_deadlines.py` for staged publication, ties, wakeups, trace divergence and 100 independent replays on each side of the deadline.

In standalone tests, `stdlib/modules/task/task_replay.rv` queues the main future and child jobs on one thread. Use a weak reference to the original queue when a file worker wakes a child. A thread-local lookup at notification time can send it to the real executor. `task_timers.rv` keeps a private set of registrations, drains ties in order and advances to the next deadline only from idle. Explicit steps can pass several deadlines. Release the registration lock and the thread-local borrow before calling any waker. Exercise cross-task advances, cancellation and simultaneous timers with `build/standalone-sdk/rustv test --virtual-time tests/programs/concurrency/paused_clock.rv`.

`core/runtime/task_queue.rv` assigns a fresh number before spawning, orders completion notifications and drops duplicates. Never reuse a number, even after a job leaves the set. Old wakers can outlive the handle. The poll budget is the number of live jobs on entry. Exhausting this budget requests another pass, whereas a lack of candidates parks the consumer under the inbox lock. `stdlib/modules/task/task_set.rv` retains a join handle until the result is collected. A finish guard signals even when an unpolled job is aborted. If the executor has yet to publish the result, poll the handle with its own waker to register a second notification. Drop the consumer's registration before releasing its exclusive lock. HTTP servers use the same set to reap connections and join outstanding requests during shutdown. Check the notification model with `python3 tools/contracts.py stdlib.task_policy --stage 2` and real jobs in `tests/programs/runtime/tasks/task_set.rv`.

`stdlib/modules/task/task_worker.rv` wraps the worker future. Each poll or cancellation destructor installs an identity for this stack frame and restores the previous identity on exit. Only compare the address of the queue owned by the wrapper. Retaining it in an `Arc` prevents reuse while the stamp is installed. `tests/programs/runtime/tasks/task_worker.rv` exercises migration between threads, nested unwinding, and dropping an unpolled worker.

`core/runtime/task_queue.rv` keeps a worker queue and a free list in one
array of links. Positions identify opaque futures. Hand over the unique
index before every mutation, then put it back before unlocking. On
cancellation the callback moves matching jobs out and the scheduler
relinks the survivors in order. Verify the list model with
`python3 tools/contracts.py stdlib.task_policy` and allocation reuse with
`tests/programs/runtime/tasks/task_queue.rv`.

`core/task/task.rv` seals each scope once in `_scope_join` and waits until
its child count reaches zero. Test a completed scope and repeated wakes
in `tests/contracts/stdlib/task_policy.rv`. In the native adapter keep every
wait outside both locks. `stdlib/modules/task/task_pool.rv` runs a fixed set of scheduler tasks with one pending queue slot per worker. The empty semaphore counts one wake per accepted job up to the queue capacity. Recheck the queue after every wake because cancellation can discard an unstarted job. Shutdown closes both semaphores, so workers drain accepted jobs without waiting for more wakes. File watchers and scope drains use a single stored wake and release it outside their state locks. Under the queue lock check shutdown and the scope seal before committing an index. On failure, signal cancellation and remove waiting siblings. Drop user futures outside the lock. The owner drains child guards before returning an ordinary success or error. Dropping the owner signals cancellation. A worker cannot wait on or submit to the same pool.

`core/parallel/parallel.rv` batches a lazy input with `iter.split_at` and a scope per batch. A failed batch emits one error and ends the stream. Tails capture completed results so abandoned iterations leave no background jobs. Selection can consume more than one batch to find a match. Pairwise reduction needs a finite input. Run `python3 tests/stages/task_channels.py` and `python3 tests/stages/parallel.py` on the SDK. The `tests/programs/concurrency/task_pool.rv` recipe in `mk/check/standard.mk` checks reuse by task ID, bounded submission, drop, concurrent close, panics and sibling cancellation with barriers and notifications.

`stdlib/runtime/trace.rv` scopes source frames to individual future polls. Holding a thread-local guard across an await would corrupt another task's diagnostics. Use `trace::child` when scheduling a RustV job so its original spawn location and parent travel with it. Wait guards record the current operation only in an opted-in registry. Stage the initial JSON beside the destination before installing it with an exclusive rename or hard link. A direct create followed by a write lets a reader observe an empty file. Subsequent samples replace the path by rename. Check `tests/programs/runtime/executor/snapshot.rv` and `python3 tests/stages/station_project.py`. Windows readers can block replacement and opens can race deletion. `bootstrap/snapshot_file.rs` retries only the open or rename for up to 255 ms. Keep file contents and parsing outside that retry. The live snapshot test holds a reader across three update periods. Run `rustc --edition=2021 --test bootstrap/snapshot_file.rs -o build/test-snapshot-file` and `build/test-snapshot-file`. `bootstrap/source_sites.rs` emits basename-only tables in executable builds. Arithmetic sites in `compiler/expressions.rv` and its independent seed in `bootstrap/expression_ir.rs` use zero to keep ordinary module output unchanged. Run `python3 tests/stages/runtime_sites.py` to compare checked overflow, bounds, spawned panics, raw output and a stalled sender. Compare the default runtime with an earlier SDK using `python3 tools/bench_tasks.py --reference previous/rustv1`.

On a shared x86-64 Linux host, 15 interleaved optimized runs of 300,000 send/receive pairs took a median of 669.1 ms on 0.0.9, 480.4 ms on the development build with inspection off and 719.7 ms with snapshots on. The 28.2% reduction with inspection disabled includes the new direct receive path. This comparison measures the whole runtime change and cannot isolate the cost of one hook.

`core/runtime/child_jobs.rv` waits in spawn order. Preserve the final failure and continue joining the remaining siblings before propagating it. `stdlib/modules/task/task_children.rv` owns the current guard and the iterator of remaining guards across suspension. Dropping a bare Tokio handle would detach a child. Exercise both paths with `tests/programs/runtime/executor/children.rv` and `python3 tools/contracts.py stdlib.task_policy stdlib.task`. The independent Rust seed keeps its thread joins in `bootstrap/seed_executor.rs`. `tests/programs/concurrency/task_scope.rv` verifies shutdown by waiting for all senders to drop, both in the parent body and during the implicit join. It also checks that an early return still joins children. The task channel test runs this on every stage with normal and single-CPU scheduling where available.

`stdlib/modules/task/task_jobs.rv` bounds map concurrency and applies the common RustV timer policy to retries, yielding once for a zero delay. It schedules work using a join set and records output indices independently of completion order. A group has one active consumer. Never wait for that consumer before cancelling its jobs. `task.retry` and `retry_until` borrow mutable callbacks sequentially. Spawned callbacks use `ClosureMode::Job` in `bootstrap/parser.rs` and snapshot local state. Update the task arities in `bootstrap/operations.rs` alongside these signatures.

`tests/programs/concurrency/task_jobs.rv` exercises order, failures, cancellation, backoff and closure captures, including a job that depends on a later submission. Run `python3 tests/stages/task_channels.py` for the fixture, invalid calls and reference examples.

Keep `extern crate self as rustv_modules` in `stdlib/modules/lib.rv`. Cargo passes its own compiled library to rustdoc as an external crate. Without a crate-level binding, imports in nested HTTP record macros can resolve to both that crate and a local alias via `use super::*`. Run `cargo test --doc --manifest-path stdlib/Cargo.toml -p rustv_modules` with the SDK environment.

[Module checks](../tests/programs/runtime/modules/) use RustV sources outside the Cargo manifest directory. The portable integration target uses `bootstrap/native_test.rs`. Run `make check-task-host` to check the separate `task_pool_host` target with the optional host runtime. Keep the same output names in `mk/library.mk` and `tools/build_portable_sdk.py`. See [executor checks](../tests/programs/runtime/executor/) for the runtime and run `make check-layout` when adding a test directory.

`stdlib/modules/task/task_clock.rv` shares deadline polling across channels, file watches, local streams, sockets, WebSocket messages and HTTP. A relative wait records the absolute deadline during construction. An HTTP stream reuses its deadline across slot acquisition, connection and reads. Preserve the ready-job tie break and the single timer poll after a job drains the cooperative budget. `tests/programs/runtime/tasks/task_clock.rv` uses a paused clock and non-Send payloads.

`core/runtime/task_queue.rv` decides slot admission, returns and cancellation for `stdlib/modules/task/task_gate.rv`. Removing a parked ticket reserves its slot before waking the owner. Ticket numbers must stay unique even if all waiters have been woken and none have resumed. After closure every outstanding claim fails. A lock uses a single slot and a boxed value so it can suspend without a system mutex or unsafe access. Run `python3 tools/contracts.py stdlib.task_policy --stage 2` and the `task_gate_tests` in `tests/programs/runtime/tasks/task_gate.rv` for cancellation, reentrancy and shutdown.

`stdlib/modules/task/task_error.rv` supplies the native `task::error` types. Format the reason without a `Debug` bound on the payload. `tests/contracts/channel_fixture.rv` links the same definitions with a non-copyable message and checks identity. Run `python3 tools/contracts.py stdlib.channel_errors --stage 2`. The test clock still needs Tokio's `test-util` feature, which enables `sync` indirectly.

`core/runtime/task_queue.rv` governs admission, FIFO handoff and draining. The native RustV adapter `stdlib/modules/task/task_buffer.rv` stores values and wakers. Release the mutex before waking or dropping them. The sender and receiver use Tokio's error types and cooperative budget. A waiting writer keeps its place without consuming space. Only a first writer can use a vacancy. Removing that writer must alert its successor if space is still available. Check `python3 tools/contracts.py stdlib.task_policy stdlib.task_inspection --stage 2`. The inspector creates its snapshot exclusively at program startup, so keep its contract in a separate batch with one test.

`stdlib/modules/task/task_channels.rv` backs the text and typed RustV APIs with one bounded queue implementation. Unparameterized handles default to text for compatibility. Selection polls receives in one task and stops after the first message, since separate consumers could remove messages from losing queues. Closing first signals the task holding the receive lock so an idle reader can finish. Cancellation is sticky and cooperative. Child tokens observe ancestors directly, without background tasks or a list of children. `send_timeout` distinguishes a full queue from a closed one and never retries in the background. Run `python3 tests/stages/task_channels.py` after `make compiler build/rustv2`.

## Hashable keys

`hash` implies equality, independently of `ord`. `integer` implies both. Keep `compiler/{constraints,obligations,parameters}.rv` and their seed paths in sync. `bootstrap/pure.rs` uses one process-local seed so calls on equal values agree. Cross-target tests must compare lookup results or equality, never a literal hash code. Run `python3 tests/stages/hash_keys.py` for nested, generic, recursive and imported keys.

`HashMap` and `HashSet` in `core/collections/collections.rv` use separate chaining with one-based links, zero for the end, and insertion-ordered optional rows. Rebuild from live pairs across processes. The 75% fullness threshold counts vacant rows, rebuilding below half full to amortize churn. Preserve transfers in `table = hash_put(table, key, ())` and final projections when editing the compiler. Run `python3 tests/stages/hash_tables.py` for forced collisions, removal at each link, shrinking, snapshot isolation and an independent dictionary oracle.
