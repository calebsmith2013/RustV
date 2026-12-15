# Standard library

## Add or extend an API

- Check the registry in `bootstrap/compiler.rs` and the target checks in `bootstrap/targets.rs`. Native modules live in `stdlib/modules`. RustV implementations under `core/` need host and browser build rules. Preserve the locked offline dependency mirror and test the portable SDK.
- Add user-facing calls to `docs/api/<module>.md`. Each second-level heading has a paragraph and a complete RustV example, followed by a third-level heading per call. Mark browser examples `rustv playground` and include deterministic output where possible. Check `docs/standard.md`, `docs/api.md`, `tools/docs_guides.py` and `tools/docs_api.py` when adding a module.
- Rebuild the API index and manual with `make docs`. The same metadata feeds the language server. Run `node tests/docs_api.cjs` and `python3 tests/docs_read.py`. Add native execution checks to `check-standard` and cover browser behavior in the playground tests.

## Lazy iterators

`core/iter.rv` implements lazy sources and transformations with stored function values. The item and tail travel together. Do not prefetch past a loop exit. Each traversal starts at the original snapshot and can repeat effects. `fold` and `try_fold` borrow their callbacks. The other callbacks can outlive a call.

When `std iter` is imported, `bootstrap/parser.rs` emits loops over `Advance` from `stdlib/modules/iter_types.rs`. Both the ordinary iterator adapter and the lazy cursor preserve labelled exits through `try`. Keep native, synchronous and compiled WebAssembly forms in step. Run `python3 tests/iter.py` for observable pull counts, references, ordinary collections and independent slice comparisons. `tests/lantern_component.py` runs the same fixture in WebAssembly.

## Ordered collections and graphs

`core/collections.rv` defines stacks and ordered multimaps. `core/graph.rv` uses ordered maps and sets with iterative traversal. Raw adjacency maps can omit destinations. Keep the RustV constructor aliases in `stdlib/modules/*_types.rs`, callback and arity tables in `bootstrap/operations.rs` and generators in the Makefile, `bootstrap/synchronous.rs` and `tools/build_portable_sdk.py` in step. Register every new guide in `docs/api.md` and `tools/docs_guides.py`.

Run `python3 tests/ordered_collections.py` for 400 generated operations and `python3 tests/graph.py` for independent results on all 512 directed three-node graphs. Each also runs native manual examples. `tests/lantern_component.py` checks the installed WebAssembly runtime.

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

`stdlib/modules/net.rs` owns native sockets. Each shared handle stores an optional endpoint in a Tokio watch channel so explicit close wakes outstanding waits. Writes on a byte stream close on failure or timeout, since partial writes cannot be rolled back. `net_websocket.rs` uses the locked tungstenite decoder with a 4 MiB message limit. TLS clients use the SDK's rustls provider and WebPKI roots. The plain server example is for loopback. Run `python3 tests/net.py` for local transport, WebSocket and guide coverage.

The TCP read half owns a queue of incomplete bytes. Drain only when an exact read or a length-prefixed message is complete. A raw read consumes the queue first. `tests/net.rv` interrupts headers and payloads and retries the same stream.

## Files

`fs.read_text_bounded` decodes the owned buffer from a regular file after the same one-byte limit probe as `read_regular_bounded`. `stdlib/modules/file_stream.rs` uses the shared `io.Reader` and a bounded task queue. The producer waits for space outside the blocking worker. Bad input sends a final error before closing. `stdlib/modules/watch.rs` shares one notification queue between `watch_change` (coalesced) and `watch_next` (one event). If detail is lost the consumer gets a rescan request. Run `python3 tests/file_streams.py` and `python3 tests/streams.py`.

## Tasks

`stdlib/modules/task_channels.rs` backs the text and typed RustV APIs with one bounded queue implementation. Unparameterized handles default to text for compatibility. Selection polls receives in one task and stops after the first message, since separate consumers could remove messages from losing queues. Closing first signals the task holding the receive lock so an idle reader can finish. Cancellation is sticky and cooperative. `send_timeout` distinguishes a full queue from a closed one and never retries in the background. Run `python3 tests/task_channels.py` after `make compiler build/rustv2`.
