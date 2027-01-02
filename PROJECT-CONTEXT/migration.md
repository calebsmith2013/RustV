# Moving the standard library and compiler to RustV

The development goal is to replace the standard library's external implementations one dependency at a time and run the compiler in RustV. Keep an independent Rust bootstrap. Preserve the 0.0.9 API, including argument names, errors and target behavior, while each replacement lands.

## Measure the remaining work

After `make build/vendor.toml`, run `python3 tools/stdlib_progress.py`. Use `--json` for each direct dependency's owners and all resolved external versions. The inventory includes optional features and platform dependencies in `stdlib/Cargo.toml` and workspace members. It excludes the compiler tools, separate browser manifests and SDK extension crates outside this workspace. Count the mirror separately with `python3 tools/vendor_sdk.py --prepare`. The initial inventory at `4552597f` had 96 distinct direct external names and 542 external versions in the full graph. A removed direct dependency may remain in a transitive graph. Check every lockfile before removing an archive and follow the [mirror guide](../stdlib/vendor/README.md).

Run `python3 tools/stdlib_progress.py --service-clients --json` to include
the optional host packages under `stdlib/service_clients` in the migration.
The default workspace keeps its own `direct` and `resolved` entries.
`service_clients` verifies the absence of a second Cargo graph and reports
the entry points and provider adapters. The `combined` totals now equal
the main SDK totals. These counts exclude native system libraries.
`python3 tests/sdk/vendor_sources.py` checks the report with an empty cache.

The same tool counts public functions in `use std` modules, excluding
record constructors, prelude built-ins, engine bindings and SDK packages.
`tools/docs_api.py` records each declaration it actually exports from
RustV. The JSON `functions` object lists `rustv` and `other` names by
module. A RustV body can use host operations, and Rust entry points can
delegate internal work to RustV. These counts describe where public
functions are defined. Measure remaining dependencies separately. The
baseline at `4552597f` had 545 RustV function bodies among 1,751 functions
in 70 modules. Check catalog coverage with `python3 tests/compiler/stdlib_sources.py`.

For the compiler run `make build/rustv2 && python3 tools/bootstrap_report.py`. The report checks generated code across stages. Compiler logic in `bootstrap/*.rs` still runs in later stages, so identical output alone does not establish self-hosting. Keep the seed independent of generated code. Place replacements in `compiler/*.rv`, invoke them under `cfg(rv_scanner)` and check failure diagnostics and successful output against the seed. The shared runtime path validator in `compiler/embedded.rv` has a seed in `bootstrap/synchronous.rs` and coverage in `tests/sdk/shared_sync.py`.

`compiler/subscripts.rv` reads scalar indices, slice bounds and borrowed field chains. `subscript_bounds` returns the position after the closing bracket. Register the lower runtime site before parsing the upper expression, even when the lower bound defaults to zero. `subscript_fields` stops before methods and explicit type arguments. The independent seed parses both in `bootstrap/parser.rs`. Ask the scope for a stable receiver only when a borrow is possible. The parser still resolves each field type and checks constant array indices. `index_receiver` in `compiler/transfers.rv` looks ahead at most 16 tokens. It accepts grouped arithmetic at the start or after an unambiguous operator. A shift uses two tokens. A group after `>` or `>>` can be a generic call, so preserve the snapshot. Check the emitted reads and a mutating callback with `python3 tests/stages/indexed_reads.py`. Compare `bootstrap/syntax_seed.rs` with `python3 tools/contracts.py compiler.subscripts --stage 2` and `python3 tests/stages/value_transfers.py`.

`compiler/assignments.rv` emits setup for each index, guards the right side and selects the assignment method by checked opcode. Do not borrow a destination before evaluating the right side. `bootstrap/parser.rs` records bindings and instruction types, and `bootstrap/syntax_seed.rs` mirrors the emission for the independent seed. Run `python3 tools/contracts.py compiler.assignments --stage 2`.

`compiler/mutations.rv` classifies collection updates, delays the mutable borrow and checks candidate counter arms. `bootstrap/mutations.rs` supplies typed operands and records optimized text reads for traces. Do not substitute an indexed source after borrowing a destination, since that can change the first reported bounds error. Run `python3 tools/contracts.py compiler.mutations --stage 2`.

`sort_call` in `compiler/call_values.rv` selects the callback arity
and asks the parser to read optional limits only for key sorts. Its
callback returns the position after each expression. Preserve that
cursor for malformed input and check the limit type after reading the
expression. The seed mirrors this order in `bootstrap/syntax_seed.rs`.

`compiler/call_values.rv` emits typed option and result constructors, sorting calls and record literals. The inference graph still records source types in `bootstrap/parser.rs`. Keep stored callbacks before a limit and inline captures after it to let a limit mutate their inputs. On an arity mismatch retain the full argument list. Run `python3 tools/contracts.py compiler.call_values --stage 2` and `python3 tests/stages/inference_holes.py`.

`compiler/callbacks.rv` checks named, inline and frozen callback inputs. Report the argument count before the mutation requirement on named parameters. The same file emits borrowed, relayed and native callbacks. Scan for a single use only when forwarding a read-only async parameter. The parser records a shared owner when the callback cannot move. Preserve the independent seeds in `bootstrap/parser.rs` and `bootstrap/function_values.rs`. Run `python3 tools/contracts.py compiler.callbacks`.

The compiler checks target support in `compiler/targets.rv` with a Rust seed in `bootstrap/capabilities.rs`. RustV indexes `bootstrap/capabilities.api` by kind and name once per process. `capability_lookup` includes implicit local packages and opaque standalone types. `capability_issue` supplies the command rules for queries, editor hints and source checks. The index validates the sorted rows from `tools/target_matrix.py`, keeps their field offsets and uses binary search for one key per kind. Full reports traverse the file in order and format each distinct set of target labels once. Keep that cache local to the report so text and JSON or different quoting rules never share output. The host reads installed pack metadata, reports file presence and quotes JSON strings. `python3 tests/stages/capabilities.py` compares the complete text and JSON output of all three stages without an SDK. Run `python3 tools/contracts.py compiler.dispatch` for target masks, bundle diagnostics and component hints.

### Tracked source and import tests

`git ls-files '*.rs' ':!bootstrap/**'` should print no paths. Run
`make check-layout` with the changes staged to enforce the boundary.
This checks filenames in the parent Git index. It does not count Rust
syntax in native adapters, generated files, the source mirror, other
languages in build and test tools, or separate repositories.

The [five import fixtures](../tests/programs/interop/README.md) use
native RustV declarations. `make check-interop` builds each original
Rust input in a temporary directory via `project lower`. The SHA-256
pins in [import_source.rv](../tests/programs/interop/import_source.rv)
come from the independent Rust files at `69b21b9b`. Preserve LF checkout
for these inputs. Only change a pin after reviewing the corresponding
Rust reference independently. Run the six `rust_import*.py` commands
in [the suite](../mk/check/suites.mk) for a focused check.

## Identifier properties

The web lockfile resolves `unicode-ident` locally. The standard library
no longer needs this package. The
bootstrap Rust importer retains the registry package to avoid a cycle
through `build/rustv0` and provide an independent compatibility check.
`core/unicode/identifier_ranges.rv` reads Unicode 18 XID bits from
`unicode_identifiers.bin`. Generate it alongside the other Unicode
tables. The bridge passes a byte reader over static storage so each
lookup can run without allocation. The language grammar is unchanged.

## Shared host executor

The standard workspace selects [the local host](../stdlib/shared_runtime/README.md)
through a workspace patch. Keep the version requirements in both runtime
manifests. An external Cargo root must be able to supply the same upstream
Tokio instance to all participants. `tools/stdlib_progress.py` follows the
resolved edges so a patched registry requirement counts the selected source.

Keep the borrowed root on its caller's thread. `shared_dispatch.rv` alternates
it with queued work on a current-thread host. `_host_role` claims the
queue and clock for one local driver, with failure taking precedence
over shutdown. The owner alone can release them. `_host_step` distinguishes
a timed OS wait from a virtual clock advance. `_host_pick` pops work under
the same lock and retries a batch of cancelled jobs before parking.
`_host_admit` and `_host_complete` return rejected or retired work to the
adapter. Never cancel or release it inside the queue lock. A missing
registry means shutdown took the jobs, including detached futures.
Run `make check-task-host` for native worker and wake races. Pass owned queues
to the final call so the compiler can transfer them. Check with
`python3 tests/stages/queue_storage.py` for copies of unrelated job handles.
`shared_engine.rv` must
perform these transitions under the same mutex as notification. Run
`python3 tools/contracts.py stdlib.shared_dispatch stdlib.shared_runtime --stage 2`.
The registry retains detached
tasks until completion, abort or shutdown. Late wakers refer to jobs weakly.
`core/runtime/ready_tasks.rv` selects the first failure for shared and
standalone jobs. Catch polling, future cleanup and discarded output
cleanup separately. Keep the pinned future outside the polling closure
or a second panic during unwinding can abort the process. Publish only
after cleanup. Check `make check-task-host` and `python3 tools/contracts.py
stdlib.ready_tasks stdlib.shared_runtime stdlib.serial_dispatch --stage 2`.

`_HostPool` counts both queued and active blocking jobs before a paused
clock can advance. Cancel a refused job only after unlocking. Continue
draining accepted calls during shutdown. Test both FIFO batches, launch
failures and cancellation with `python3 tools/contracts.py
stdlib.shared_dispatch stdlib.shared_runtime --stage 2`.
`shared_signals.rv` returns cancelled permits to the next waiter.
`shared_stream.rv` bounds the copy before accepting bytes. The OS threads,
native futures, trait implementations, lock operations and wakers still use
the native bridge.

## Async I/O buffers

`core/runtime/macro_tokens.rv` reads record and projection inputs with an explicit group stack. `_macro_drop` checks the receiver token by token before emitting a fixed signature. Keep `mut` separate from `Self` so `mutSelf` cannot be reinterpreted. `tests/contracts/projection_expansion.rv` checks both signatures with the real compiler. Async entry attributes share its path rules and token handles. Keep `name` literals intact, including raw delimiters. `_macro_select_pattern` returns indices into the original group so nested attributes and macro arguments keep their spans. Keep `stdlib/runtime/macro_input.rv` limited
to compiler token handles, rendering and Unicode character predicates.
Read attributes before stringifying types or bodies so a delimiter or an
escaped quote in a literal cannot become a field separator. Run
`python3 tools/contracts.py stdlib.macro_tokens stdlib.async_entry stdlib.async_macros stdlib.pin_projections stdlib.record_macros --stage 2`
for the reader and live expansions. Include the bridge in the shared
runtime and fallback JSON builds as well as all three macro crates.

`core/runtime/pin_fields.rv` generates projections for named fields.
The pinned types determine the owner's `Unpin` implementation. A trait
overlap check excludes ordinary destructors, and a custom pinned drop
body gets only a pinned receiver. Replacement installs its new owner
on normal return and unwind. Only ordinary fields are read out. A tuple
of guards drops every pinned field in place. Check [the pinning rules](https://doc.rust-lang.org/std/pin/index.html#projections-and-structural-pinning)
when changing this code. The macro crate itself builds for the host.
Keep the upstream `pin-project-lite` archive for the independent
`stdlib/vendor/graphics.lock` until its consumer also switches.

The optional Tokio macro crate now uses `core/runtime/async_entry.rv` and
a native compiler token bridge. Preserve the caller's body as a token
group. Parsing a stringified function would discard spans and macro
hygiene. Keep the generated `tokio-macros.rs` spelling with its hyphen,
as `bootstrap/native_library.rs` reads the Cargo package name.
The proc macro compiles for the host even when its caller targets
another platform.

The shared host depends on `stdlib/async_bytes` directly. The web workspace patches `bytes` to the same adapter.
Use the package bootstrap for `pkg_bytes.rs` because `bytes.rs` already
contains the SDK's byte kernel. Keep `core/bytes/buffer_window.rv`
independent of the native host. `_buffer_range` checks relative endpoints
against the current read window. `_buffer_chunks` checks the total before
calling the adapter, then requires progress on every segment. Verify both
with `python3 tools/contracts.py stdlib.buffer_window stdlib.async_bytes
stdlib.shared_runtime --stage 2`. The segmented fixture uses independent
chunk sizes on each side. Retain the older archive
required by the standalone graphics lock.

The exclusive spare-capacity borrow ends before the vector length grows.
Do not reserve or move the allocation between initializing the spare
bytes and committing that prefix. Test both Tokio's `ReadBuf` and the
`combine` reader when changing the interface.

## Streaming zlib

`core/compression/zlib_read.rv` and `zlib_write.rv` use the same RFC 1951
tables and block writers as gzip, ZIP and the image readers. Generate
`build/git_zlib.rs` with the slice ABI. Supply a separate zeroed workspace
per direction and retain it until reset. A read reports bytes consumed
through the Adler-32 trailer so the next pack entry stays in the caller.
Writes accept 0 for more input, 1 for a packet boundary and 2 for the
final block. Drain the pending bytes before reusing the state.
Run `python3 tools/contracts.py kernel.git_zlib --stage 2 --cases 128`.
The kernel harness attributes both the native image helpers and the
direct DEFLATE calls to the same source bodies.

`tools/prepare_libgit2.py` stages the two upstream trees and the
private headers separately. `tools/git_build.rv` puts the headers ahead
of system includes. Keep `stdlib/git_driver/zlib.h` limited to calls in
those pins. Neither the system library nor a bundled upstream zlib is
linked by this provider. `stdlib/git_driver/stream.rv` borrows buffers
for one call. SSH's literal-only mode must never reuse earlier payloads.
`tests/contracts/git_stream_fixture.rv` links the ABI probe separately
to keep the codec host under `-Funsafe-code`. The Linux system provider
still selects its own dependencies.
Run `make check-codecs`, `python3 tests/sdk/vendor_sources.py` and
`python3 tools/contracts.py stdlib.codec_streams stdlib.git_build --stage 2`.

The Git HTTP slice kernel in `core/git/git_http.rv` reports one field,
header boundary, payload or message boundary per call. Its 8 KiB line
and 32 KiB head and trailer limits follow `core/http_stream/http_stream.rv`.
The pinned client accepts a single Content-Length or chunked transfer
coding and reads only explicitly framed bodies. Close-delimited replies
disable reuse. Keep trailers out of the body reader's callback context.
The [include patch](../tools/patches/libgit2-rustv-http.patch) selects
`stdlib/git_driver/rustv_git_http.h`. Omit both `deps/llhttp` and
`transports/httpparser.c`. The original archives remain reproducible.
Run `python3 tests/library/git_http.py` to drive the pinned transport
on Unix, even when ordinary Linux clones use RustV smart HTTP.
The decoder owns no sockets.

`core/git/git_fetchhead.rv` orders, reads and formats `FETCH_HEAD`
records. Keep absent URLs distinct from empty ones and return a
visitor's status before examining the next row. The adapter uses the
client's URL parser, allocator and append lock. The existing target
patch exports `sizeof(git_filebuf)` because its private fields depend
on the platform. Run `python3 tools/contracts.py stdlib.git_build
stdlib.git_exports --sdk-coverage` and `python3 tests/sdk/git_layout.py`
with the bundled SDK.

`core/git/git_refdb.rv` follows symbolic references and chooses which
updates to record. Zero hops returns the original reference. Negative
limits use five hops and explicit limits stop at ten. A missing first
name is an error, while a missing target keeps the last symbolic name.
`stdlib/git_driver/refdb.rv` dispatches to the selected backend. Its
reference count can reach zero while a repository still owns the store.
Check `tests/sdk/git_layout.py` against the pinned headers and run
`stdlib.git_build` and `stdlib.git_exports` for policy and storage.

`core/git/git_reflog.rv` indexes reference logs from the newest update.
Rewrites repair the newer neighbor after vector removal. The adapter
in `stdlib/git_driver/reflog.rv` owns messages and signatures, retains
the database from read until free and delegates storage to the registered
backend. Check its offsets with `python3 tests/sdk/git_layout.py`. Run
`stdlib.git_build` for rewrite boundaries and `stdlib.git_exports` to
write, rename, read and delete a log in the test repository.

`core/git/git_utility.rv` owns the counted number, token, case, byte
search and table hash rules from `util.c`. Only the 64-bit reader
publishes the end on overflow. The adapter in `stdlib/git_driver/utility.rv`
also handles process environment bytes, output and CPU availability.
`stdlib.git_build` checks both byte orders. `stdlib.git_exports` checks
the linked entry points and pointer updates in `tests/contracts/git_calls.rv`.

`core/git/git_divergence.rv` marks both sides of a revision walk, including
revisits when an ancestor becomes shared. The ranking uses generation
only when both nodes have it. The borrowed keys expire with the walk.
Check the node layout against the pinned `commit_list.h` with
`python3 tests/sdk/git_layout.py` on host and MinGW, and run
`stdlib.git_build` and `stdlib.git_exports` for opposite merge orders,
reversed timestamps, identical tips and unrelated roots.

`core/git/git_backend.rv` splits a memory pair at its first equals
sign. A flag has no value and differs from an explicit empty string.
Configuration documents use the same section parser as disk files.
A snapshot accepts `GIT_ITEROVER` only from the next-entry callback.
Open before sharing a backend, then retain each lookup independently
of the backend's lifetime. Use `stdlib.git_exports` to check a snapshot
after closing the source, and `stdlib.git_build` for the error paths.

`core/git/git_values.rv` indexes raw key bytes and retains the position
of the latest value. Duplicate and included keys cannot be updated as
a single file entry. Never share owned strings between list copies.
`stdlib/git_driver/values.rv` retains the source list for each iterator
and releases partial snapshots on allocation failure. Run the
`stdlib.git_build` and `stdlib.git_exports` contracts.

`core/git/git_options.rv` maps configuration keys and selects native
line endings, proxy versions and valid trace callbacks. Numeric widths
take precedence over Boolean abbreviations. Cache only successful reads.
Use the target layout from `tools/patches/libgit2-rustv-options.patch`
to access the slots. Install the trace callback before starting any
worker that reads it. Check `stdlib.git_build` and `stdlib.git_exports`
for the mappings, invalidation, error cases and URL ownership.

`core/git/git_index_map.rv` searches by path bytes and merge stage.
Retain the most recent tombstone while probing past it for a live key.
The index owns the entries. `stdlib/git_driver/index_map.rv` holds only
the two-bit states and borrowed key and value pointers in Git-allocated
arrays. Rehash one displaced pair at a time. Reject rounded capacities
above 2^31 instead of wrapping a 32-bit bucket count. A failed shrink
keeps the larger allocation. Exercise this in `stdlib.git_build` and
the linked `stdlib.git_exports` fixture.

`core/git/git_runtime.rv` keeps the first reference even on partial
startup failure. Balance it with shutdown to run registered cleanup.
The callback table in `stdlib/git_driver/lifetime.rv` must be accessible
during initialization. Only the lifetime lock is held while calling a
hook. Run `stdlib.git_build` for stop order, failure and overflow cases
and `stdlib.git_exports` for a nested client through the linked archive.

`core/git/git_allocation.rv` checks array products and counted copies
before `stdlib/git_driver/allocation.rv` calls the configured allocator.
Startup keeps an existing table. A null setup restores the C runtime.
The initial table refuses new requests. Exercise `stdlib.git_build` and
`python3 tests/library/git_http.py` for overflow and ownership checks.

`core/git/git_pool.rv` bounds the alignment, stride product, string
terminator and page header before allocating. The client embeds the
three-word pool handle. `stdlib/git_driver/pool.rv` owns its linked
pages, uses the configured allocator and asks `git__page_size` for the
platform hint. An oversized page must leave the hint unchanged. Verify
slot stability, ownership after a swap and pooled signature copies with
`python3 tests/library/git_http.py`. Run `python3 tools/contracts.py
stdlib.git_build --stage 2` for bounded arithmetic on small limits.

`core/git/git_mailmap.rv` reads counted byte ranges and finds canonical
identities in the client's sorted vector. Keep an address-only entry
alongside named overrides. Reject a binary source before changing the
map. `stdlib/git_driver/mailmap.rv` releases partial replacements on
allocation failure. Import revision lookup and release from `engine`
so each archive uses the same opaque object type as `git_system.rv`.
`signatures.rv` preserves a negative zero offset.
Run `python3 tools/contracts.py stdlib.git_build --stage 2` and
`python3 tests/library/git_http.py` for file and blob precedence.

`core/git/git_refspec.rv` validates both halves of a mapping on the
original bytes. `git_reference.rv` and `stdlib/git_driver/refspec.rv`
share the fetch/push distinction and destination expansion. A matching
push (colon alone) has two empty names. A fetch with no target keeps a
null pointer. For shorthands prefer branches, then tags, then `refs/`.
Always start the destination independently, even when the last branch
probe failed. Run `python3 tests/library/git_http.py` and
`python3 tools/contracts.py stdlib.git_build stdlib.git --stage 2`.

`core/git/git_settings.rv` is compiled into both Git readers. Keep its
callbacks independent of the SDK. `git_config_events.rv` tracks original
line spans for edits and preserves each key's spelling. The native
adapter in `stdlib/git_driver/lines.rv` only lends terminated strings to
each callback. Verify `stdlib.git_build`, `stdlib.git` and
`python3 tests/library/git_http.py` for both configuration paths.

`core/git/git_signatures.rv` reads byte ranges for Git identities and
resolves individual environment fields before configuration. Only an
absent `user.email` allows `EMAIL`. An approximate date keeps the shared
local offset. `stdlib/git_driver/signatures.rv` owns heap and pool copies
separately. Run `stdlib.git_build`, `python3 tests/sdk/git_layout.py` and
`python3 tests/library/git_http.py` to check parsing, layout and linkage.

`core/git/git_date_parse.rv` uses one time observation per query and
shares `git_date_words.rv` and `civil_calendar.rv` with reflog selection.
An approximate date leaves the caller's offset untouched. Only the clock
and conversion through the platform timezone cross the calendar adapter
in `stdlib/git_driver/calendar.rv`. Test `stdlib.git_build`, `stdlib.git`
and `python3 tests/library/git_http.py` for calendar and linked behavior.

`core/git/git_trailers.rv` selects the last eligible message paragraph
before a patch or old conflicts list. Check generated sign-offs against
the mixed paragraph threshold before parsing the values. The adapter
in `stdlib/git_driver/buffers.rv` frees the block if the second allocation
fails. Verify with `stdlib.git_build`, `tests/sdk/git_layout.py` and
`tests/library/git_http.py`.

`core/git/git_strings.rv` plans growth, joins and splices for the internal
Git buffers. Keep the empty and failed sentinels distinct.
`core/git/git_codecs.rv` handles counted binary patch data, including
the private Base64 convention that decodes padding as zero. Do not use
it for the stricter public encoding API. `core/git/git_escape.rv` covers
quoted bytes, octal sequences and byte order markers. The `strings.rv`
adapter owns pointers. `libgit2-rustv-args.patch` keeps `va_list` in C.
Check `stdlib.git_build` and `python3 tests/library/git_http.py`.

`core/git/git_buffers.rv` checks storage sizes, prefix matching and
copy rollback. Public arrays skip null slots. Counted lists require a
string at each index. Reuse the shared sentinel for an empty `git_buf`
and preserve an allocated buffer on failed growth. Run `stdlib.git_build`
and `python3 tests/library/git_http.py` to check RustV and the linked
ownership transfers together.

`core/git/git_oid.rv` implements object names for the bundled client's
20-byte layout. An odd string prefix implicitly ends in a zero low
nibble. Binary prefix comparison ignores that nibble. Shortening takes
complete 40-digit names and stores its own packed copy. Duplicate IDs
need 41 digits under the client's convention. Use `stdlib.git_build`,
`python3 tests/sdk/git_layout.py` and `python3 tests/library/git_http.py`
to exercise the shared rules and the linked archive.

`_git_filter_ending` reads the pinned client's configuration keys in
autocrlf, safecrlf, eol order. `git_install.rv` and the buffered filter
share `_git_ending_size` and `_git_ending_copy`. Automatic clean preserves
indexed CRs. Check irreversibility even when the input would stay
unchanged. `tests/library/git_http.py` applies the registered filter to a
fresh clone and `stdlib.git_build` checks attributes and mixed endings.

`core/git/git_filters.rv` shares the $Id$ scanner between
`_ident_span` in `git_changes.rv` and the client's buffered stream in
`stdlib/git_driver/filters.rv`. A binary marker at the end still cancels
the edit. Keep the special final `$xx$` form and check both modes with
`stdlib.git_build`, `stdlib.git`, `python3 tests/sdk/git_layout.py` and
`python3 tests/library/git_http.py`.

`core/git/git_lines.rv` handles the bundled client's patch and mail
line boundaries, whitespace, literals, numeric tokens and message cleanup.
`stdlib/git_driver/lines.rv` keeps the original `remain` pointer fixed
as `line` moves and `remain_len` shrinks. Test the shared rules with
`stdlib.git_build` and the linked cursor and reusable message buffer
with `python3 tests/library/git_http.py`.

`core/git/git_vector.rv` supplies the vector operations used by
the bundled Git client, including the queue's backing store. Generate
`stdlib/git_driver/vector.rv` separately as `git_vector.rs` for the
native ABI. The allocator can relocate the slot array on growth.
Binary search reports an insertion point even on a miss. A duplicate
handler cancels insertion only on a negative return. Compaction keeps
the last equal item. Check `stdlib.git_build` and
`python3 tests/library/git_http.py` after changing the layout.

`core/git/git_runs.rv` shares rename samples between staged blobs
and the pinned client's `git_hashsig` callbacks. Include it in both
`GIT_TREE` and `GIT_BYTES`. A working tree file ends a run at each
4 KiB window. Carry the indentation state across windows and never
read beyond the supplied range to skip trailing spaces. Staged blobs
use one window with smart whitespace and allow small files. Test
`stdlib.git_build` and `stdlib.git` with `tools/contracts.py` and
the linked callbacks with `python3 tests/library/git_http.py`.

`core/git/git_delta.rv` decodes sizes and copy ranges in the direct
file reader and the bundled engine. Include it in both `GIT_TREE` and
`GIT_BYTES`. The archive uses `git_delta_write.rv` for its reusable
index and literal or copy selection. It delays a literal so that a
longer match can absorb its suffix. A 64 KiB copy has no length bytes.
The host in `stdlib/git_driver/lib.rv` borrows the base for the lifetime
of the index and allocates caller-owned buffers. Test the two paths with
`python3 tools/contracts.py stdlib.git_build stdlib.git --stage 2`
and `python3 tests/library/git_http.py`.

`core/git/git_zstream.rv` feeds mapped pack windows and complete
objects to the same `rustv_git_zstep` kernel. The host adapter in
`stdlib/git_driver/lib.rv` owns the workspace and borrows the client's
string after each growth. `libgit2-rustv-zstream.patch` keeps `in_len`
visible because `pack.c` uses it to locate the next object. A chunk can
finish with unconsumed input. A whole object must consume it all.
Test with `python3 tools/contracts.py stdlib.git_build kernel.git_zlib
--stage 2` and `python3 tests/library/git_http.py`.

`core/git/git_queue.rv` replaces `src/util/pqueue.c`. The queue aliases
`struct git_vector` in the pinned client. Preserve the field order, use
the client allocator and check the fixed-size flag when changing pins.
A missing comparator requests a stack. A full fixed heap keeps a new
entry only if it outranks the root. The tests in `tests/library/git_http.py`
exercise growth, fixed limits, ranked queues and stacks through the SDK.

The bundled client calls `_git_stable_sort` in `core/git/git_sort.rv`
for pointer vectors, local references and pack candidates. Compare the
entries, never the addresses of their slots. Pass a strict less-than
predicate and delay swaps until comparison is complete. The direct SDK
and Make build must both omit `src/util/tsort.c`. Verify equal keys and
run boundaries with `python3 tools/contracts.py stdlib.git_build --stage 2`
and `python3 tests/library/git_http.py`.

The pinned Git driver and the repository reader share
`core/git/git_varint.rv`. The fixture for `_git_index_field` also checks
the NUL after the suffix. Its byte budget excludes the index checksum.
A zero field width means failure. A one-byte zero keeps the previous
name, which is valid for successive conflict stages. Keep `git_varint`
in both `GIT_TREE` and `GIT_BYTES` and run `python3 tools/contracts.py
stdlib.git stdlib.git_build --stage 2` and `python3 tests/library/git_http.py`.

`core/git/git_text.rv` shares `_utf8_read` with the standard library.
The pinned client also rejects Unicode noncharacters in path comparisons.
`_git_text_span` uses only structural widths, even for overlong encodings.
For a broken sequence, hunk prefixes stop before its first byte and path
measurements count that byte then resume. Emit `git_bytes.rs` for both
the source and packaged SDK and omit `src/util/utf8.c`. Test with
`python3 tools/contracts.py stdlib.git_build --stage 2`.

Compile the pinned client with `wildmatch=rustv_git_wildmatch` and
omit `src/util/wildmatch.c`. Emit `core/git/git_wildmatch.rv` separately
for the driver so it can link without the modules crate. Only bit 0
(case folding) and bit 1 (pathname rules) affect comparison. Return zero
for a match and one for a miss. The old negative codes controlled
recursive backtracking. Run `python3 tests/library/git_http.py` to check
the private ABI and the linked pathspec API.

The [regex patch](../tools/patches/libgit2-rustv-regex.patch) also
keeps `GIT_REGEX_BUILTIN`. Omit `deps/pcre2` from both compiler inputs
and includes. The full SDK imports `rustv_git::regex_engine` in
`stdlib/modules/regex/regex_text.rv` to share one emitted engine.
The command, service and developer kits also set `feature = "full"`
but use `rustv_command_sdk` or `rustv_service_sdk`. They include
`regex_template.rs` directly, as do portable and browser builds.
Run `make check-standalone-sdk` for the relocated regex check in
`tests/programs/runtime/command_data.rv`.
`python3 tests/library/git_http.py` exercises the pinned regex interface
as well as transport framing. The [toolchain guide](../docs/toolchain.md)
lists differences for custom expressions. Compare [HTTP/1.1 framing](https://www.rfc-editor.org/rfc/rfc9112.html#section-6.3)
and run `python3 tools/contracts.py kernel.git_http --stage 2 --cases 256`.

## Byte allocation and validation

`bytes.zeroed` uses the same checked storage allocation as `bytes.join`.
Keep the WAV encoder and archive writer on this path. `bytes.utf8_prefix`
and both UTF-8 predicates share `_prefix` in `core/bytes/bytes.rv`. CSV
uses the byte count for malformed fields. Run `python3 tools/contracts.py stdlib.bytes stdlib.csv stdlib.platform stdlib.wav --stage 2`
to compare prefix offsets, copy behavior, padding and PCM headers.

The first-class `encoding.bytes` path and the embedded implementation
call `_utf8_fill` in `core/bytes/utf8_text.rv` with an exact allocation.
The underlying module supplies `zeroed` directly inside `BYTE_SOURCES`
and through `std bytes` in `encoding_sync.rv`. Keep both covered when
optimizing resolved calls. Check `make check-value-seeds` and run
`python3 tools/contracts.py stdlib.adapters stdlib.encoding --stage 2`.

`bytes.utf8_range` checks both unsigned offsets in `core/bytes/bytes.rv`
before the seed or SDK converts either one to a storage index. The byte
store returns the length of a valid prefix. `_utf8_text` reports errors
relative to the span, including partial scalars at its end. Native
`encoding.text`, QR, fixtures and CSV use this path. Embedded
`encoding.text` keeps its short error. The XML reader can borrow a whole
token from one block and decode only its contents, or join fragments
when a token crosses a refill. Include `stdlib.adapters` for whole-buffer
and range-relative offsets in the private decoder. Run `python3 tools/contracts.py stdlib.adapters stdlib.bytes stdlib.xml_input stdlib.qr stdlib.test --stage 2`
and `python3 tests/stages/xml_stream.py`. Keep the two byte storage
implementations in sync.

## Shared text input

Archive names, CSV fields, JSON input, regular expressions, statistics
and XML use `encoding.bytes` in the RustV sources. Use `bytes.len` for
JSON byte counts, including the timer, vault, replay and worker readers
in `mk/library.mk`'s `JSON_SCAN_SOURCES`. The scanner shares the byte and encoding
modules in `native_core`. Keep its runtime path identical in the stage
checks and the portable SDK. The playground builds the scanner with
its own runtime because it only shares Unicode text operations.
The host still joins streaming
pages with checked allocation and converts scanned fragments to text.
Run `python3 tools/contracts.py stdlib.state_files stdlib.service_host stdlib.regex_budget --stage 2`
and `python3 tests/stages/json_stream.py` to check both scanner builds.

## Optional JSON host

`core/runtime/record_derive.rv` reads record declarations and emits
Serde implementations. `stdlib/record_macros/` is the compiler token
interface. Use Serde's public traits for generated visitors, including
missing values, to avoid binding generated code to a private module
version. Keep the [reference lock](../ports/gitbox/compat/Cargo.lock)
independent. The compatibility client reuses `_unix_sample_flags` through
`rustv_temp::id`. The module alias is crate-private, including when embedded
in that client. Run `make check-gitbox-storage-sources` before the Rust
consumer tests to compare the generated adapters and Unix flag rules.
The standard lock no longer needs the registry derive,
`proc-macro2`, `quote`, `syn` or `unicode-ident`. The [SDK import module](../stdlib/record_api/README.md)
re-exports the local traits and derives. Retain the independent Serde
archives for the wire comparison.

`core/runtime/record_signatures.rv` builds the typed method table, scalar
conversions, forwarding macro and tuple readers and writers. The Cargo
build script in `tools/record_build.rv` writes them into the host's
`OUT_DIR`. `core/runtime/record_limits.rv` handles size hints, initial
capacity and diagnostics. `stdlib/record_traits/` implements the native
generic interfaces, collection access, seeds and lifetimes. These adapters
still require Rust. The standard graph no longer imports Serde crates
from the registry. Keep both code generation steps in the isolated
contract runner for direct kits.

The optional `serde_json` package in `stdlib/json_host/` is a path dependency
of `rustv_modules`. Its native RustV entry point bridges the Rust Serde ABI.
Build `json_host_scan.rs` from the scanner sources without SDK storage or
desktop messages. Both Make and the portable builder must translate the same
ordered list. The separate Gitbox lock still needs the registry archive.
Keep it as an independent reference for `tests/library/json_compat.py`.

The stream cursor delegates primitive boundaries to `_stream_boundary` in
`core/json/json_stream.rv`. For slice reads, keep offsets relative to the
original allocation. For reader input, propagate the original I/O error
across the text diagnostics channel. A short or interrupted write may need
a retry. `to_value` widens a single-precision value to the tree's double
precision while ordinary JSON output retains single-precision spelling.

The streaming token writer in `core/json/json_pages.rv` accepts compact
or indented output. An indent of zero stays compact. Otherwise it counts
the next child's depth, including an optional variant wrapper. The Serde
host's `write_pretty_message` preserves declaration order, raw JSON tokens
and the original numeric precision without collecting an intermediate tree.
`_page_walk` streams a dynamic `json.Value` from borrowed iterators, including
keys and strings that cross the 8 KiB writer boundary. Only one cursor per
open container stays on the stack. Check deep writes on a 256 KiB thread in
`tests/contracts/record_fixture.rv` with `python3 tools/contracts.py stdlib.json_direct stdlib.state_files --stage 2`.

Keep the Serde visitor and direct record reader on the same
`core/json/json_groups.rv` token cursor. `_bind_close` must read through
whitespace after a comma even when the next token starts a new page.
`_bind_walk` supplies raw spans to a copy callback or skips them. Compare
one-byte reads and fixed slices in `tests/contracts/serde_fixture.rv`.
`_page_tokens` in `core/json/json_pages.rv` hands through complete blocks,
retains an incomplete suffix in a growable byte buffer and sends unfinished
input at EOF to the regular scanner. Both readers use this path.

`core/json/json_numbers.rv` parses typed 128-bit integers and numeric
object keys with `_json_wide`. Check the full token before the range,
then combine the two words in `stdlib/modules/json/input.rv` at the
visitor boundary. Run
`python3 tools/contracts.py stdlib.state_files stdlib.json_serde --stage 2`.
The direct tests in `tests/contracts/stdlib/state_files.rv` check both
words, key error precedence and visitor positions. Keep the adapter
tests for a key split across pages. The optional Serde build runs outside
the default SDK probes.

`stdlib/modules/json/input.rv` keeps the caller's slice separate from
the scanner snapshot. The Serde reader may lend the original bytes for an
unescaped string, key or raw token. Escaped fields use the decoded value.
Views cannot borrow from the temporary page buffer. The shared byte
callbacks in `source.rv` also build in isolation. Only `adapter.rv` brings
in the SDK's storage functions.

The optional Serde host uses `core/json/integer_digits.rv` and
`stdlib/integer_text/lib.rv` for decimal integers. Split a 128-bit
magnitude into two RustV words. Carry across the lower word in halves
to bound each dividend. Keep this dependency outside the default
workspace. Direct record kits should contain neither Serde nor `itoa`.
The standalone Gitbox client still pins its own formatter version.

`core/bytes/matching_bytes.rv` reuses the byte search masks for JSON
delimiters, line positions and the optional web parser. Keep the
`memchr` patch in both workspaces. The independent graphics and Gitbox
locks still require the older archive. Do not replace their pins when
updating the SDK.

`core/csv/csv_float.rv` writes the same shortest round-tripping digits
for JSON and CSV. Only JSON requests a plus sign for a positive exponent.
`core/json/json_compact.rv` maps nonfinite values to null before calling
the shared kernel. Diagnostics can still spell infinities and NaN.
`stdlib/float_text/lib.rv` passes the original precision and bits through
the optional `zmij` interface. The Gitbox export still pins the archive.

## TLS sessions

The [session adapter](../stdlib/tls_sessions/README.md) replaces the
last registry package in the standard library. The initial 96 direct
names and 542 external versions have both reached zero. Keep native
dependencies separate from those totals. Check the service inventory
and every filter in `tests/sdk/vendor_sources.py` after a graph change.

`tests/contracts/session_device.rv` opens the same pinned session twice to
check that neither handshake resumes. Compile `openssl_device.rv` with
`rustv_service_sdk` and the certificate policy so the provider also checks
exact pins. Run `python3 tools/contracts.py stdlib.tls_sessions stdlib.certificate_checks stdlib.service_providers stdlib.serial_dispatch --stage 2`. The serial fixture launches a real failing child in the parallel driver
and checks the three panic payload forms without changing the panic hook.

`Config::pinned_server` uses a distinct trust mode with the session
cache disabled. Compare the full leaf DER in `core/net/cert_usage.rv`,
including the signature. Require the usual leaf profile and server name,
[digitalSignature](https://www.rfc-editor.org/rfc/rfc8446.html#section-4.4.2.2)
when key usage is present, the handshake proof and Finished. Run
`python3 tests/library/tls_provider.py` for rotation, wrong names,
CA substitution and repeat handshakes. A trusted leaf cannot issue
other certificates in this mode.

`stdlib/tls_sessions/session_state.rv` owns per-connection state. Only
a successfully verified Finished message opens the read side. Cache
entries belong to one configuration and destination. A replacement
identity gets a new cache. Bound client identities skip resumption.
TLS 1.3 consumes each ticket once and requires fresh key exchange.
The server stores session IDs locally and never accepts early data.
Pass both slices of wrapped ciphertext to the transport in queue order.
The async `Socket` adapter sends a single slice directly and forwards two
slices to the transport's vectored writer. `tests/contracts/session_device.rv`
checks a blocked write, an impossible byte count and a short write across
the wrap. Run `python3 tools/contracts.py stdlib.tls_sessions stdlib.net_tls --stage 2 --sdk-coverage`.
Use the temporary peer in `tests/contracts/tls_peer.rv` to exercise the
framed TLS 1.2 path. Read an application record before a following
close alert even if both share a transport read. Otherwise a TDS
response can be lost when the request writer finishes first.

## Native TLS provider

`stdlib/once_value/lib.rv` supplies the hosted `once_cell` interfaces
for native hosts and the optional Cargo web worker. `OnceBox`
leaves the rejected box with the caller. The WebAssembly bindings
require a const `Lazy::new` without a factory bound, plus `force` and
dereference. Take the factory before invoking it to prevent retries on
panic or re-entry. Keep both lockfiles on the local package.
The independent LanternEngine lock still requires the original `once_cell` archive in the graphics
mirror. Remove it only when the engine pin stops referencing it.

`stdlib/tls_compare/lib.rv` supplies native callers with the byte-slice
`ConstantTimeEq` interface. The TLS caller provides public lengths.
Only empty or differently sized slices bypass AWS-LC `CRYPTO_memcmp`.
The hosted adapter implements the comparison and result conversions
needed here. Keep other uses of constant-time operations separate.

`stdlib/secret_memory/lib.rv` implements the `zeroize` surface used by
the SDK's TLS stack. Keep volatile writes and the compiler fence. A byte
vector must clear its spare capacity before resetting its length. Replacing
a guard must wipe the old value first. The guarantee applies only to the
current allocation. It cannot erase earlier copies or registers.

`stdlib/pki_types` supplies the Rust-facing PKI data types used by
`rustv_tls` and `rustls-webpki`. `core/net/pki_names.rv` decides DNS
boundaries and classifies key container prefixes. The constant DNS
constructor must keep the same decisions and cannot call the runtime
reader. Share the RustV URL address parsers for IP identities.
`core/net/pki_pem.rv` drives the stream and slice readers, including
error recovery and padding. Decode both public and secret sections with
the existing AWS-LC decoder. The additional declaration in
`stdlib/aws_lc_driver/lib.rv` must match the pinned `openssl/base64.h`
and symbol prefix. Preserve key redaction and memory wiping. Use the
local `zeroize` trait shared by all TLS dependencies. Container selection never establishes
trust or replaces provider key validation.

The local `untrusted` adapter in `stdlib/byte_input/lib.rv` provides the
borrowed `Input` and `Reader` interfaces for direct SDK users. Keep advances,
end checks and lookahead in `core/bytes/input_cursor.rv`. A short read
must leave the cursor where it was. A callback that has already read bytes
keeps that progress on error. Standalone `read_all` rejects trailing input.
Keep the constructor constant for static input.

The [certificate adapter](../stdlib/certificate_checks/README.md) supplies
`rustls-webpki` locally. That also removes the optional `ring` branch from
the workspace lock. The SDK still needs native libraries.
`core/net/cert_paths.rv` gives one verification 100 signature checks and
250,000 comparisons across all issuers and revocation lists. Charge before
each attempt. A limit error stops the search even after a higher quality
ordinary failure. Keep the first error at the best rank with its original
timestamps and context. `certificate_errors.rv` maps provider variants to
RustV issue tags. `_crl_choose` selects the first matching direct list.
`_crl_confirm` checks its signature before expiry, signer permissions and
serial lookup. Never try a second list after a failure. Owned indexes
validate every row before publication. Borrowed lookups parse through
the first match. Both preserve DER serial sign bytes. Check ordering and
malformed tails with `python3 tools/contracts.py stdlib.cert_policy
stdlib.certificate_checks --stage 2`.
`core/net/session_flow.rv` accepts an input only in the expected phase.
`_hs_expected` selects one operation for the phase and input. `_hs_advance`
orders the transcript step before TLS 1.2 ServerHelloDone and ClientKeyExchange,
after proof verification and never for post-handshake tickets. Hello and
Finished callbacks maintain their own transcript. The callback borrows
the wire bytes for tracking and only copies bodies needed by an operation.
Test with `python3 tools/contracts.py stdlib.session_flow --stage 2` and
`python3 tests/library/tls_provider.py`. Never allow
trailing bytes after a message which changes the incoming key. Keep the
compatibility CCS budget independent of the TLS 1.2 key switch and forbid
interleaving records while a handshake fragment is pending. `_hs_records`
selects the next slice against fresh state after every callback. `_hs_delivery`
only requests control payloads for alerts and key switches. `_hs_fragments`
stops before an incomplete message, including a partial header. The session
borrows complete messages directly and grows its saved buffer only when
resuming a fragment. `core/net/session_limits.rv` also reserves write space
and chooses the record envelope. `_hs_receive` caps an active TLS 1.2
transport read at the current record so a close alert cannot discard the
preceding application data. `_hs_transmit` distinguishes a TLS 1.3 peer
close from a local close before it queries the sending key.
Run `python3 tools/contracts.py stdlib.session_flow
stdlib.session_wire --stage 2` for split points, queue limits and close alerts.

Use `core/net/session_wire.rv` for complete, size-bounded fields. Parse
only the body of a complete message with `session_credentials.rv`. Feed
the transcript the original bytes, including the four-byte header.
Keep incomplete headers and bodies between socket reads. A handshake
message cannot cross a change of traffic keys. An empty client chain
still needs a decision from the server's authentication policy.
Check `session_hello.rv` against the client's original offer. TLS 1.3
must echo its session ID and an earlier retry locks the selected suite.
`session_extensions.rv` distinguishes missing values from malformed
empty extensions. Parse server names with the DNS parser before use.
Keep local signing and version constraints on the list of eligible
suites before applying the client order in `session_negotiation.rv`.
A TLS 1.3 server staples OCSP on its leaf certificate. TLS 1.2 uses
a separate CertificateStatus message before ServerKeyExchange.
`session_tickets.rv` measures age in milliseconds. The PSK binder covers
the original encoded ClientHello excluding the binders vector and its
two-byte length. Keep the final handshake and extension lengths. After
a retry start with `message_hash` of the first ClientHello and append the
original retry before computing the new binder. Check the matching share
and ticket index in `session_retry.rv` before deriving the traffic keys.

`core/net/cert_handshake.rv` defines the signature policy. Check that a
local key matches the certificate before publishing an identity. Pass
the TLS 1.2 suite family for server signatures and zero for client
authentication and TLS 1.3. Check the peer's chosen scheme against the
actual offer in the session as well.
In `core/net/cert_*.rv` use checked offsets into the original signed bytes.
Only application anchors can terminate a path. Share the path, signature
and name comparison budgets across all branches. Keep DNS, IP and URI
identities separate. Check every applicable issuer constraint and verify
a CRL signature before using a serial lookup. The native files hold the
borrowed views, owned indexes, provider handles and callback interfaces.
Keep the eight exclusions and upstream notice in sync with
`tools/cert_distrust.py` and `CREDITS.md`. Revisit the exclusions before
each verifier update. See [verification](verification.md#check-tls-certificates).

The `stdlib` workspace patches `aws-lc-sys` to `stdlib/aws_lc_driver`.
The [local TLS adapter](../stdlib/tls_provider/README.md) also supplies
`aws-lc-rs` for `rustv_tls` and `rustls-webpki`. Keep their native provider,
handle management and bindings visible in migration reports.
`core/net/tls_material.rv` checks lengths before allocating output, including
the HKDF bound, distinct directional ML-KEM shares and the RSA profile.
`provider_keys.rv` keeps a unique EVP key reference behind a lock. Give
each operation its own context. Release both handles before calling the
agreement consumer. Keep the PKCS#8 type, group and full input checks.
The TLS stack selects algorithms and calls the local certificate adapter.
The RustV base-mode HPKE schedule in `core/net/hpke_schedule.rv` binds
the original encapsulation and recipient encoding in that order. Keep
the KEM and suite prefixes separate. `provider_hpke_schedule.rv` passes
borrowed inputs and shared, wipeable handles to this generic code.
Use the optional reference SDK test for interoperability checks
when changing providers.
The provider's `kx` API delegates the group list, version checks,
component selection, lengths and ordering to `core/net/tls_groups.rv`.
X25519MLKEM768 sends the KEM first. The two NIST hybrids use the
opposite order. Group choice still needs the handshake's advertised
list and retry checks.
The new `records` adapter keeps distinct, non-cloneable opening and
sealing keys. `core/net/tls_frames.rv` sets record ceilings and builds
associated data. A sender must reserve a final record to rekey or close.
The handshake must still reject application data before authentication.
`core/net/tls_keys.rv` selects the labels and order for both versions.
Hash through ServerHello for TLS 1.3 handshake keys, through server
Finished for application keys and through client Finished for resumption.
Keep Finished and binder comparisons inside the provider. Check the
advertised ticket hash and the selected cipher before resumption.
The source pin is in `tools/repack_aws_lc.py`. To reproduce the native
archive see `stdlib/vendor/README.md`. The archive keeps the generated
universal ABI and x64 Windows objects paired with the prefixed C sources.
Only `src/universal_crypto.rs` remains from the upstream Rust source tree.

`core/system/aws_lc_build.rv` chooses targets, runtime flags and the
host assembler wrapper. `tools/aws_lc_build.rv` passes arguments to
CMake and publishes the static library, include directory and metadata.
`tools/prepare_aws_lc.py` verifies the archive, repeated extraction and
merged headers. Preserve the order of the three header directories.
A change to `configuration.txt` must invalidate the probe cache, too.
The compatibility functions in `stdlib/aws_lc_driver/lib.rv` reuse
`core/system/aws_lc_errors.rv` and the provider's initialization entry point.

`stdlib/modules/hash/aws_lc.rv` consumes the local ABI directly. AWS-LC
appends its 12-byte random nonce to the 16-byte tag. Split that nonce
after sealing and restore it before opening so old vault files remain
readable. Keep the full buffer allocated across the in-place provider call.
`stdlib/modules/hash/crypto_keys.rv` shares comparison, key lifetime and
single-message signature operations with the service provider. Each
backend creates its own handle and supplies the matching EVP functions.
`stdlib/vendor/crates.txt` is empty. Keep the mirror for separately locked targets and build tools.

For signed documents, `stdlib/certificate_checks/lib.rv` extracts the
subject key from a configured certificate. This is an explicit public
key pin, with no TLS trust decision. `stdlib/tls_provider/provider_messages.rv`
validates optional DER private keys and checks for an exact public key
match. It reuses `provider_signed.rv` for PKCS#1 v1.5 and ECDSA using
SHA-256, SHA-384 or SHA-512. `_message_width` in `core/net/tls_material.rv`
allows 2048–16384 bit RSA independently of TLS limits and three named
NIST curves. Run `python3 tools/contracts.py stdlib.tls_provider
stdlib.certificate_checks stdlib.tls_material`.

## Bootstrap adapter generation

`mk/compiler.mk` builds `build/rustv-native` with the stage-zero compiler,
[ordinary RustV](../tools/native/README.md) and a bootstrap I/O shim.
`mk/library.mk` and `mk/playground.mk` use it for tracked adapters. This
breaks the dependency from the standalone build to the importer, Cargo
and the vendor mirror. The full SDK still builds the project importer
for arbitrary Rust projects and mapped diagnostics.

The playground target also passes `build/rustv-native` to the build
helper in `tools/build_web_frontend.py`. A clean source tree has no
`build/rustv-import` yet. Keep the full compiler's `project lower` path
for separately installed web kits. With a prepared Wasm sysroot,
run `make build/rustv-frontend.wasm` before `make compiler`. Then run
`make compiler-lantern-web` and `python3 tests/sdk/worker_build.py` to
check the installed libraries and source integrity.

Use `make check-native-builder` for stage agreement, syntax and directory
checks. `make compare-native-builder` compares every tracked native
projection with the independent importer, including the two submodules.
The comparison is important because the builder preserves token spans
without constructing a full Rust syntax tree. Regenerate and compare
again when changing native spelling, input discovery or either pin.

The native builder stores copyable token marks and reads spellings from
UTF-8 spans. Discard the first scan if moving a field changes the source.
A type immediately followed by a comment can form a new token boundary.
Run `python3 tools/contracts.py compiler.native_builder --stage 2` for
keyword, delimiter, raw name, byte position and edit checks.

On x86-64 Linux, compare `2eddee54` with this change using the same
compiler to emit `tools/native/*.rv` and `rustc -Copt-level=2` for both
builders. Run `valgrind --tool=callgrind build/rustv-native
stdlib/lantern/src/native/engine.rv > build/engine.rs` in each checkout
with Lantern at `a5d359f6`. Compare the outputs with `cmp`. The sample
fell from 57,398,887 to 27,165,506 instructions. Median user plus
system time across seven interleaved runs fell from 73 ms to 36 ms.
This measures one translation and excludes backend compilation.

The game helper in `tools/native_project.rv` sends ordinary helpers through
the adjacent compiler's synchronous emitter. For slice ABI selection, use
the tokenizer's marks for `use` and `fn` and compare the original byte
spans for `native` and `export`. Tokens no longer own spellings.
`tests/programs/interop/native_tree.rv` checks raw names and UTF-8 offsets
with `make check-native-builder`. The helper rejects links, duplicate
destinations, existing output trees and modules larger than 16 MiB.
The standalone importer uses `task.map_limit` for verification and module
emission. It creates output parents before dispatch, drops each translation
on its worker and returns diagnostics in source path order. Failed writes
stay in the private staging directory. Use `RUSTV_PROJECT_JOBS=1` and
`=4` on `rustv1 project emit stdlib/lantern/src/native -o NEW --modules-only`
and compare both trees with `diff -r`. Over five interleaved runs on a
busy Linux builder the median fell from 15.00 s to 5.01 s for 140 identical
outputs. Timing varies with load. Verification checks lowering, leaving
native type and linkage checks to the build.
`tests/programs/interop/native_host.rv` compares a mixed project with
both importers. Pass both driver paths to the same run to compare them.

## Optional service clients

`tools/build_service_clients.py` compiles `stdlib/service_clients/*/lib.rv`
into a host SDK. Each package uses `emit-module` with the host libraries.
`HELPERS` supplies additional RustV sources. `ADAPTERS` lists both OpenSSL
interfaces. The builder neither invokes Cargo nor copies registry code.
`tools/docs_api.py` reads their signatures and the builder generates
blocking entry points to preserve existing `use sdk` calls. The current
clients use text, bool and int parameters with a single result and a text
error. Keep `bootstrap/standard.api` identical when porting each client.

`directory_auth` encodes LDAPv3 requests, binds and performs at most one
profile search. Encode the equality assertion directly as BER so special
characters in the supplied login remain data. Use `net.tcp_start_tls_pinned` for
an explicit LDAPS leaf and `net.tcp_start_tls` for issuer trust. Both
paths share a deadline and `net.tcp_read_exact` keeps the unread suffix
of a TLS record. The LDAP client has no native adapter or platform gate.
`tests/sdk/service_clients.py` checks that a wrong pin, rotation with the
same key, expired credentials and invalid certificate purposes never
receive a bind. Run `make check-service-clients` for these checks plus
StartTLS, wrong message IDs and multi-record replies.

`mail_smtp` builds the envelope, MIME text, SMTP conversation and AUTH
exchange in RustV. Only the post-TLS EHLO grants capabilities. Map the
old PEM file setting to the one DER trust anchor accepted by `std net`.
The port, TLS name and trust policy stay under host control. Reproduce
the loopback checks with `make check-service-clients`. The fixture reads
the message through Python's independent MIME parser.

`password_bcrypt` preserves the former client's 72-byte input rule.
It reads a fresh 16-byte salt through `std crypto` and uses `hash.equal`
for the checksum comparison. The Blowfish table is the first 8,336 hex
digits after the radix point in pi. Keep its array subscripts simple to
let the compiler borrow the state on each read. `tests/programs/service_clients/passwords.rv`
checks independent fixed-salt vectors, format errors and salt renewal.

`jwt_hs256` verifies the original compact input with `crypto.verify_hmac_sha256`
before parsing claims. The typed readers reject duplicate algorithm and
time fields. Run `make check-service-clients` for the Python HMAC comparison,
the SDK-only integration and the local SAML exchange, and
`python3 tools/standard_signatures.py` for the compiler and editor signatures.

The SAML service provider uses `saml_sp/xml.rv` for bounded XML events
and exclusive canonicalization, `signature.rv` for reference and signature
checks, `profile.rv` for metadata and login, and `verify.rv` for POST and
logout. The verified assertion and the extracted values share one event
range. Only signing certificates from the configured IdP descriptor
are trusted. `tools/build_service_clients.py` binds `use host` in
`signature.rv` to the staged `webpki::messages` interface. Keep the
protocol profile in RustV and reuse the [SDK signature handles](../stdlib/tls_provider/provider_messages.rv).
No separate client provider is compiled. No private key material belongs
in the snapshot or logs. Keep the client source inventory in
`tools/contract_services.py` and assert the absence of client-native
sources with `python3 tests/sdk/vendor_sources.py`.
`tests/sdk/service_provider.py` uses only the Python standard library and
the OpenSSL command line. Run `make check-service-clients` to exercise
the independent provider, including RSA, EC and key rotation.
The [supported profile](../stdlib/service_clients/README.md#supported-saml-profile)
lists the accepted bindings and deliberate restrictions.

## Linux service SDK

`make service-sdk` selects `rustv_service_sdk` in `mk/standalone.mk` and
emits the same module roots as the command build with five extra modules.
The [provider bindings](../stdlib/modules/openssl/README.md) reuse the
native reactor, TDS framing and public RustV policies. They link system
OpenSSL 3 directly. The full SDK still uses its bundled providers, and
the command and Lantern builds do not link the service libraries.

Service TCP and WebSocket connections share `Config::tcp` in `stdlib/modules/openssl/tls.rv`. `Config::https` uses a separate cache for HTTP/1.1. Keep trust loading off the reactor. `tests/contracts/openssl_device.rv` runs this worker with default and explicit authorities and checks that the HTTPS cache stays separate. Run `python3 tools/contracts.py stdlib.service_providers --stage 2 --sdk-coverage --timeout 1800`.

Use `make check-service-sdk` to verify exported calls, HTTPS, identity
matching, certificate parsing and record transport with an isolated kit.
Run the [live database checks](../tests/stages/database/README.md) with
`build/service-sdk/rustv` for server integration. Keep the certificate
authorities and all server settings outside the source tree. The kit
eliminates Cargo at build time. System shared libraries remain dependencies.

## Linux developer SDK

`make developer-sdk` builds the service libraries with `rustv_system_git`.
`stdlib/modules/git/git_system.rv` declares the common libgit2 1.9 ABI
for the full SDK and the 64-bit Linux developer kit. Verify structure sizes
and field offsets against both the pinned and system headers when changing
the library version. Run `python3 tests/sdk/git_layout.py` after a full SDK
build, or select a header directory with `--include` and a C11 cross-compiler
with `--cc`. Use the driver only after
`initialize()` checks the version and thread support. Preserve the engine's
process-wide lifetime as workers can still hold references at shutdown.
`core/git/git_changes.rv` selects the status version and flags for both providers. The v1 initializer in `git2/status.h` zeros every other field. Keep the version and flag offsets checked by `git_system.rv`. `_inspection_layout` in `core/git/git_worktrees.rv` admits only conventional user-owned Unix checkouts and explicit bare repositories with an ordinary HEAD, configuration, objects and refs. Bare inspection requires an absent `.git` marker and `core.bare=true` or `1`. Check ownership before parsing configuration and leave the checkout unset. `_inspection_pointer` also accepts canonical absolute gitfiles, including a linked checkout with a matching backlink in `worktrees`. Check owners, file types, the shared directory and per-checkout markers before `_inspection_settings`. Keep uncertain layouts on the full opener. Exercise `test_git_inspection_pointer` and the linked fixtures in `tests/library/git_updates.py`. `_inspection_format` accepts version one with `objectFormat=sha1` and the supported Boolean flags when `config.worktree` is absent. Compare supported flags with `builtin_extensions` in the pinned repository reader and run `python3 tests/library/git_updates.py`. Unknown format rules, grafts, shallow history, unsupported links, custom worktrees, other owners, unconfirmed metadata and non-Unix hosts use the full opener. Only short-lived inspections defer the provider. `Repository.engine` in `git_driver.rv` initializes it on demand and owns any handle until the final borrow ends. Keep `git.open` eager so a write handle cannot switch repositories between operations. Compare `python3 tests/library/git_updates.py` with the bundled and system engines. The immutable status list returns null for an out-of-range index. `_status_rows` in `core/git/git_status.rv` uses this sentinel for reports and file listings. Preserve errors on invalid entries before truncating output. Preflight needs only the first pointer. Run `python3 tools/contracts.py stdlib.git stdlib.git_system --stage 2`.
`core/git/git_clone.rv` initializes Linux local and smart HTTP clones. `_clone_parents` searches the whole sorted reference set for file and directory conflicts. `_clone_install` writes the layout, object store, reference directories, references and logs, then the working tree and index. Exercise `test_git_clone_order` and `tests/library/git_updates.py`. The Git and HTTP contracts share a test binary in the full run. Keep the object lookup callback distinct from the `headers` function in `http_stream`. Reproduce the batch with `python3 tools/contracts.py stdlib.cert_policy stdlib.git stdlib.http_listener stdlib.http_retry stdlib.time --stage 2 --replay 23`. For a populated source, snapshot branch and tag targets, then prepare regular files from the selected commit with staged attributes. `_clone_directory` checks the pinned directory owner before opening its listing and limits each group to the remaining object budget. `_clone_groups` keeps the directory pinned until the last transfer and checks its identity before opening the next. `_clone_filesystem` must remove its probe even after an error. Exercise `test_git_clone_directory` and `test_git_clone_filesystem`. `_clone_local_file` checks source owner and type, attempts a hard link on the same filesystem and otherwise copies the exact observed length. Compare the opened source with its name before and after copying. Recheck a link by inode and mtime because adding a link changes ctime. Keep unreachable objects for path clones. Test `test_git_clone_cross_device` and `tests/library/git_updates.py` on Linux with a separate shared memory filesystem. For a detached source `_clone_target` selects the configured initial branch among matching tips, then the first branch in byte order. Without a match, the plan supplies the raw `HEAD` and its log and omits branch configuration. Include an otherwise unreachable checkout commit in `_clone_tips` for `file://`. When the remote default branch has no tip, preserve tracking refs and tags but leave the initial branch unborn without an index or HEAD log. An unnamed commit on its own is a valid `file://` transfer. Test both with `test_git_unborn_clone`. A gitlink is a leaf. In a fresh clone create an empty directory, preserve its stat size and the recorded commit ID without reading the child object or resolving its URL. `_clone_modules` allows ordinary declarations but no external includes. Test `test_git_clone_submodules` and `tests/library/git_updates.py`. Defer special entries, alternate stores and checkouts exceeding the direct budget (16 MiB of file data or 131,072 entries). Check `test_git_clone_references` for the metadata plan. Read destination defaults separately, decline URL rewrites or includes and create fresh metadata exclusively in the private attempt. Check `test_git_local_clone_setup` and `python3 tests/library/git_updates.py`. A missing HEAD target alone does not prove a source is empty.

List `git_exchange` in the developer profile of `mk/standalone.mk`. A clean `make check-developer-sdk` needs this module even with system libgit2. `core/git/git_exchange.rv` owns each asynchronous smart Git exchange. Keep this file separate from the synchronous Git tree. `http.open` returns one response, and the challenge stream must leave scope before the single client slot can be used again. `git_route.rv` is compiled with both the synchronous configuration reader and the async client. `_smart_transfer` opens the discovery request and asks the worker for a plan. An absent plan declines the transport. An absent body finishes without uploading. Treat an incomplete reply after a mirror POST as a hard error to avoid publishing twice. The Linux adapter exposes a login and an origin check to `_smart_authorize`. Check `test_git_smart_session` and `test_git_http_exchange` with `python3 tools/contracts.py stdlib.git --stage 2 --replay 23` and run `python3 tests/library/git_updates.py` for repository operations.

`core/git/git_smart.rv` parses Git protocol v0 smart HTTP discovery and side-band-64k responses. Request a full SHA-1 pack for a clone. On fetch, only accept ACK for an offered object. Local history can supply a typed child but never a requested tip or delta base. Check a symbolic HEAD against its advertised branch. When there is no symref, clone requests the advertised HEAD ID once even if no branch or tag reaches it. If HEAD is absent, parse the first named reference as both a ref and the capability carrier. A zero ID is valid only on a solitary `capabilities^{}` advertisement. Do not send an empty upload request or create an index for an unborn branch. Fetch still selects only its configured refs. Test `test_git_detached_http` and the upload-pack server in `tests/library/git_updates.py`. `core/git/git_receive.rv` accepts complete v2 and v3 packs. Keep the 32 MiB limits on both inflated instructions and final object bytes. Resolve a delta once its four-byte offset or twenty-byte base ID becomes available. Require every typed child and reject extra objects. Compare the result with `git index-pack --strict`. On Linux `git.clone_public` checks both address parsers before using `git_transfer.rv` to send discovery and upload-pack over the SDK HTTP client. Decline configured transport overrides, unsupported advertisements and out-of-budget transfers before staging. Bound the sum of expanded paths as well as the unique pack objects. Keep the pack and checkout private until `publish_http` succeeds. In `core/git/git_smart.rv`, check a Basic realm only on a 401 and verify the exact discovery or upload-pack route. Recheck the HTTPS pair with both readers before setting the header. `smart_exchange` drops the challenge stream before acquiring its single slot again and keeps no credentials for the next request. Run `python3 tests/library/git_updates.py build/rustv2` on Linux with OpenSSL for the process-local TLS peer. Check the default origin with both address readers even for `git.clone` and `git.fetch_update`. Keep ordinary local fetches on their existing worker. When no pin was supplied, check the configured endpoint during the transfer and leave the later application unpinned. For `fetch_update_public`, require an exact configured HTTP origin before discovery. Offer at most the previous tips of changed tracking branches. No local branch, tag or stash is advertised. Inspect the checkout again after each network wait. `_smart_status` decides whether to retry once, decline or read the response. `_smart_plan` checks local object types, prune tables and writable stores. `_smart_finish` compares the negotiated tips, common objects, request bytes and edits before accepting a pack. The publication path rechecks the refs under lock. Exercise `test_git_http_clone_plan` and `test_git_smart_negotiation`. For ordinary local fetches, `_tracking_prefix` derives one remote namespace. Carry the selected remote through pruning, logging and revalidation. Only `origin` may satisfy a pinned request. The HTTP path also revalidates the selected name, mapping and URL after each network wait. Share `_rewritten_origin` with status for repository `insteadOf` entries. Resolve the longest prefix once, break ties by file order and compare pins with the effective URL. Recheck that URL before publication. Keep global rewrites, includes and push rewrites on the provider. Test `test_git_named_http` and `test_git_rewritten_fetch`. Exercise `test_git_named_fetch` and `tests/library/git_updates.py`. `core/git/git_push.rv` sends complete objects to HTTP backups. Compare the local names and tips around discovery and after packing. Request `atomic` when advertised and require a complete `report-status`. Never fall back after sending commands, since the server may already have acted. Use `tests/library/git_updates.py` for an independent loopback receive-pack and upload-pack and `tools/contracts.py stdlib.git` for a fixed pack on every platform. Run the loopback tests with an isolated Git profile so a contributor’s configured HTTP or credential helper does not select the fallback path. Exercise `python3 tools/contracts.py stdlib.git --stage 2` and compare real packets with `git upload-pack --stateless-rpc --advertise-refs`.

For Linux `file:///` clones, `core/git/git_pack_write.rv` follows advertised tips, tags, commit parents and tree entries, skipping gitlinks. Write full-object packs and version-two indexes with the shared DEFLATE, Adler, CRC and SHA-1 implementations. Accept cruft pack `.mtimes` metadata after `git gc`. Do not link the source database or copy unreachable objects. Fall back before any writes for custom upload rules, symbolic refs or transfers beyond 65,536 objects, 32 MiB of raw data, 40 MiB of records or 131,072 pending edges. `test_git_additive_update` in `tests/contracts/stdlib/git.rv` starts from a populated index, unlike the empty-tree fast-forward. Keep its private `growing.git` objects separate from abbreviation fixtures. `test_git_pack_transfer` checks the byte format and `python3 tests/library/git_updates.py` verifies the pack with Git.

For local mirrors on Linux, `core/git/git_backup.rv` plans forced updates and removals from the sender's resolved refs and a separate bare destination. `stdlib/modules/git/git_transfer.rv` defers configured URL rewrites, logged backups and nonstandard stores to the provider. Reuse the pack writer and locked fetch transaction without writing `FETCH_HEAD`. Run `python3 tests/library/git_updates.py build/rustv2` and `python3 tools/contracts.py stdlib.git --stage 2`.

On Linux `core/git/git_fetch.rv` compares a conventional local origin and the complete branch and tag snapshots before publishing `FETCH_HEAD`. For a missing branch object, build a bounded incremental pack from the advertised tips. Skip objects already held. When a loose-only store receives its first pack, create the missing directory through the pinned objects handle. Stage up to 128 reference updates, check old IDs under lock, publish the pack before appending reflogs and commit `FETCH_HEAD` last. Only follow new tags whose objects are present after the transfer. Prune only stale direct `refs/remotes/origin/` branches. Hold their locks while replacing `packed-refs` before removing any loose copies and their logs. `_fetch_publish` rechecks the packed snapshot before any reference install, even if the initial prune only found loose names. Recheck again after installing changed branches. A late conflict cannot undo installed branches, but stops pruning and publication of `FETCH_HEAD`. Reserve a lock slot for each change and a separate append slot for each logged change. Only fetches reserve slot zero for `FETCH_HEAD`. Preserve all other rows byte-for-byte. Missing merge branches, custom mappings and unsupported packed layouts stay with the provider. Recheck the source and destination identities and the selected origin under the exclusive lock. See `test_git_current_fetch` and `python3 tests/library/git_updates.py`.

`git_refs.rv` and `git_transfer.rv` build checkout, clone, fetch and callback options directly. When changing libgit2, compare the nested v1 defaults in `checkout.h`, `clone.h`, `remote.h` and `proxy.h`. Keep the SDK-only per-entry mode out of stock checkouts and set `update_fetchhead` for clone and refresh. Check `python3 tests/library/git_updates.py` against both providers. Keep refusals on the operation's `Attempt` through disconnect. The thread reporting a callback failure can differ from the thread reading the result. `_use_refusal` in `core/git/git_transport.rv` preserves certificate diagnostics. Exercise the precedence rules with `test_git_callback_diagnostic`.
Both providers read the index through `core/git/git_index.rv`. Both
read repository settings through `core/git/git_config.rv`. RustV interprets
`core.ignorecase`, distinguishing a bare key from an empty value and
accepting numeric booleans. No index-entry ABI is needed.
Keep the private DEFLATE re-export available to the two Git providers.
Command and service builds without Git share `feature="full"` and must
also build with `-Dwarnings`.

Run `make check-developer-sdk` for the local repository and relocation
tests, including index preservation, worktree registration, staged and
untracked paths, fetch, update and mirror. Commands taking the SDK root
still need the private engine environment when they shell out. The tests
check that a missing environment cannot select a system Git executable.
Keep the bundled provider in the normal full SDK until the corresponding
cross-platform and packaging tests cover a replacement.

## Native SDK packages

The command kit builds fourteen packages from the same native entry points
with `rustc` and the local runtime. `tools/command-packages.txt` fixes the
order in `mk/standalone.mk` and `tools/command_profile.rv`. The installer
reads no path from the identity file. `local_http`, `sqlite` and
`sqlite_store` require the module library. `pressure_metrics` uses the
system adapter on Linux. `temp_space` and `sqlite_store` use the
temporary-file adapter. Keep these dependencies and
the nested source inputs explicit for incremental and cross-target builds.

An installed package must be in the public catalog and present next to
the command compiler. Check imports, calls and `sdk-packages` with the
same file inventory in `bootstrap/capabilities.rs` and `compiler/targets.rv`.
`compiler/entrypoints.rv` selects workers for package programs. `native_source` checks the source independently of entry points. Exercise it in generated `test_compiler_program_mode` trials as well as the fixed worker table so Test Lab and trial coverage include library checks. Run
`make check-standalone-sdk` for the empty, gzip-only and complete kits,
and `python3 tools/contracts.py compiler.dispatch compiler.entrypoints --stage 2 --from-input 0 --cases 256`
for target and scheduler decisions.

`tools/sdk_packages.py` discovers packages with `lib.rv` in the workspace.
`mk/library.mk` and `tools/build_portable_sdk.py` lower those files to
`pkg_NAME.rs` for `bootstrap/native_package.rs`. The prefix prevents a
collision with core kernels. Native tests live in
`tests/programs/packages/NAME_tests.rv`. Keep package names separate
from standard module names in probe reports. `tools/contracts.py` resolves
`use sdk` imports independently and emits `sdk_exports`. Test Lab reads
older reports as zero package entries. The package table in [the contract guide](../docs/contract-tests.md#measure-bundled-sdk-packages)
lists the reviewed operations. The main, portable and offline builds
also lower shared timestamp, prefix and SQLite bindings from
`tools/sdk_packages.py`'s `PACKAGE_SUPPORT`. Keep the same output names
in `mk/library.mk`. The full and portable SQLite packages share the
`rustv_sqlite` adapter. `core/database/sqlite_build.rv` sets the engine's compile options. `core/system/native_tools.rv` orders compiler and archiver overrides. `tools/native_archive.rv` resolves those commands and their private environment. `tools/sqlite_build.rv` invokes the target C compiler and archiver and Cargo embeds the result in the driver. `tools/sqlite_source.py` verifies both the compressed input and SQLite C source. This replaces the Rust binding crate. SQL execution and the file format remain native.
The standalone build links the [system engine](architecture.md#sqlite-packages).
Generate `sqlite_system.rs` from `stdlib/sqlite_driver/system.rv` alongside
the shared driver in native and portable SDK source sets. `rustv_command_sdk` selects the system library. Only a 0.0.2 extension uses `rustv_legacy_sqlite` to reuse the installed reader's bindings. Run `python3
tests/compiler/generated_sources.py` to compare the package inputs with
the Makefile, including headless generation. `_sql_slot` selects one of eight prepared statements by exact SQL equality
and least recent use. Store only indices in RustV. The driver's `repeat`
resets and clears bindings even on failure. The `rows` callback holds an
immutable connection borrow and drops every handle before `clear` changes
authorization. Keep `tests/programs/packages/sqlite_store_tests.rv`'s
authorizer count and `test_sqlite_prepared_slots` in sync.
`sqlite_store.backup` runs `_sql_backup` from `core/database/sqlite_policy.rv`.
Hold one source transaction from the page count through the final step.
Keep the runnable backup and read-back example in its own section of
`docs/api/sqlite_store.md`. Each section must call its listed APIs.
Check with `python3 tests/sdk/docs_api.py --from-source --stages`.
`stdlib/sqlite_driver/lib.rv` owns the handle. Finish before checking
the destination or publishing its private file. Run `python3
tests/library/sqlite_store.py build/rustv2` to exercise WAL snapshots,
multiple page sizes and failed publication. The optional `portable-data` feature selects the same `rustv_sqlite`
driver for native Rust callers without requiring a SQLite package. This
replaces `rusqlite` and its iterator and cache crates. Validate a kit built with `--data-libs` using
`python3 tests/sdk/portable_data.py SDK` and `python3 tests/sdk/vendor_sources.py`.
Do not unwind a host progress callback through SQLite.
Include the prefix reader for pressure metrics even
when building without directory support. For the clock and host readers
the optional `rustv_std` dependency is enabled only for SDK probes. Shared
platform adapters are exercised once in `stdlib.metric_adapters` against
bounded replies. `tests/contracts/metric_devices.rv` links these as a separate
library with `rustv_metric_fixture` set. Leave the SDK copies of those adapters
unprobed to avoid crediting a simulated call to a live provider.
`stdlib.sdk_metrics` samples the real platform. Track remaining platform and
database dependencies separately. Run `python3 tests/contract_runner.py` and the
[package checks](../docs/contract-tests.md#measure-bundled-sdk-packages).
Add a new package to the measured SDK only after its tests and review
entries are ready.

## Standard library ports

The task inspector and GLB loader compile `compiler/driver_json.rv`,
`core/runtime/task_snapshot.rv` and `core/runtime/glb_{file,mesh,vertex}.rv`
as `runtime_documents.rs` in the full, standalone and portable runtimes. Keep the wire reader independent of the
compiler scanner. `stdlib/runtime/glb_adapter.rv` lends the immutable file
bytes and validates the JSON range as UTF-8. Task traces also call the
same RustV JSON formatter through `json::quote`. Check accessor sizes against
the declared buffer, excluding chunk padding, before calculating indices.
Use `python3 tests/library/glb.py` to compare raw data with the Python
reader and `python3 tools/contracts.py stdlib.glb lantern.models --stage 2` for limits. The Lantern input trials also read position and index counts from the public model handle, including a six-index primitive sharing three vertices. Check the implicit primitive and the selected base texture coordinate set in the same asset.
When moving an exported runtime call, update the shared media inventory in
`tools/docs_api.py`. Run `python3 tools/target_matrix.py` after building
`build/rustv-frontend.wasm` to check all five target columns.

- File, stream, process, typed CSV and local transport adapters now live in [native RustV sources](../stdlib/modules/bindings.list). Both hosted and standalone builds use those files. The Unix connection worker is a distinct source for targets without a native nonblocking address layout. Keep the four private transport fixtures under `tests/programs/runtime/adapters/`. The bootstrap still translates native sources for the backend and the adapters still invoke platform services.

- `core/runtime/service_policy.rv` quotes Windows timer arguments as UTF-16, including unpaired surrogates. Keep trailing backslashes and embedded quotes round-trippable through `core/cli/windows_arguments.rv`. Run `python3 tools/contracts.py stdlib.windows_arguments`. `stdlib/modules/platform/service_shell.rv` uses the Windows SDK layout of [IShellLinkW](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nn-shobjidl_core-ishelllinkw) and [IPersistFile](https://learn.microsoft.com/en-us/windows/win32/api/objidl/nn-objidl-ipersistfile). Release both interfaces before [balancing COM initialization](https://learn.microsoft.com/en-us/windows/win32/api/combaseapi/nf-combaseapi-coinitializeex). Use the SDK GUIDs from `uuid` and the apartment routines from `ole32`. `_shortcut_check` rejects non-files and entries above 64 KiB before invoking the Shell. On Windows run `python tests/library/service_shell.py` without a vendor mirror. It reads and writes a temporary file without installing a shortcut.

- `core/service/service.rv` owns timer management and rollback. `core/runtime/service_policy.rv` compares jobs, computes monotonic deadlines and escapes desktop and LaunchAgent arguments. `core/runtime/service_json.rv` reads and writes the existing UTF-8 schedule format. The worker in `stdlib/modules/service/service.rv` acknowledges startup before taking the control lock. `_worker_handshake` checks the shared newline-terminated message against a single ten-second monotonic budget. Unix supplies polling and Windows supplies a timed channel. Test interrupted waits with a simulated clock in `tests/contracts/stdlib/service.rv`. Keep the check and spawn together under that lock, then release it before waiting. Run `python3 tools/contracts.py stdlib.service --stage 2` and `python3 tests/library/service_schedule.py`.

- `core/vault/vault.rv` validates names and values, applies each transaction and arranges the Unix v1 header, nonce, tag and ciphertext. `core/runtime/vault_json.rv` reads and writes the bounded string map with the synchronous RustV JSON scanner. The worker holds the file lock through authentication and replacement. Keep the master key used for the read until the write completes. Unix shares the AES-GCM provider in `stdlib/modules/hash/crypto.rv` and Windows keeps DPAPI. Use `python3 tests/library/vault_files.py OLD_DRIVER build/rustv2` for two-way file compatibility between full SDKs, including v0.0.9. Run `python3 tools/contracts.py stdlib.vault --stage 2` in the full SDK and `python3 tests/gitbox/gitbox_admin.py PATH_TO_GITBOX` on Linux.

- `core/log/log.rv` formats the four task log levels before calling `stderr`. `stdlib/modules/log/log.rv` looks up the calling task in `stdlib/runtime/trace.rv`. Allocate a label on first use and carry it with the future across polls. Keep this independent of the optional inspector, whose bounded table can omit children. Run the diagnostic number test in `tests/programs/runtime/executor/children.rv` to exercise migration and nested calls. `python3 tests/library/standard.py` checks the labels for the root and a background task separately.

- `core/tracing/tracing.rv` implements filters, events and span snapshots in RustV. The same module runs on native, synchronous and compiled web targets and in the playground. `core/json/json_string.rv` supplies identical escaping to JSON and tracing. Rust hosts that need the former `tracing` binding can list it in Cargo. Run `python3 tools/contracts.py stdlib.tracing --stage 2 --cases 128`, `python3 tests/stages/synchronous_tracing.py` and `python3 tests/sdk/portable_data.py KIT` with the data profile.

- `core/syntax/syntax_tree.rv` owns preorder bounds, queries and UTF-8 truncation. Its name keeps the generated module separate from `compiler/syntax.rv`. `stdlib/modules/syntax/adapter.rv` dispatches to a worker and adapts spans. `core/syntax/syntax_languages.rv` selects embedded data for all nine parsers. `syntax_external.rv` dispatches contextual tokens to the C++, Rust, JavaScript family and Python scanners. Only a shifted token changes the delimiter or indentation stack. Anonymous edges do not count toward the depth. Run `python3 tools/contracts.py stdlib.syntax --stage 2` and `tests/programs/runtime/standard.rv`.

  `core/syntax/syntax_machine.rv` runs a generalized LR parser. `syntax_arena.rv` shares stack prefixes and follows alternative links on a reduction. `syntax_lexer.rv` reads Unicode scalars, `syntax_repair.rv` tests local insertions and groups rejected spans, and `syntax_walk.rv` applies aliases and hidden fields iteratively. Recovery and ambiguity resolution are independent of Tree-sitter's runtime. The SDK uses precomputed tables with the original grammar licenses in `core/syntax/LICENSE.syntax.txt`. To reproduce a table from the exact archive listed in `tools/syntax_tables.py`, run `python3 tools/syntax_tables.py java build/tree-sitter-java-0.23.5.crate --check`. The generator reads only pinned data. Run `python3 tests/sdk/vendor_sources.py` to check the shipped files offline.

- [Gitbox storage](../ports/gitbox/storage/README.md) is an SDK package built from `lib.rv`, the native `host/` sources and five ordinary RustV modules. Both Make and the native packager lower these sources. The Rust consumer shares three storage modules and supplies descriptor sampling through `ports/gitbox/compat/client.rv` without linking the SDK. Its `seed.rv` projection in `bootstrap/gitbox.rs` lets source-tree Cargo callers build from RustV without an installed compiler. The bootstrap builds host generators with `RUSTC` under Cargo’s `OUT_DIR`. Linux SDK assembly and `make gitbox-client` reuse the existing generators and export ordinary Rust files for external callers. Check the projections with `make check-gitbox-storage-sources`. Git and platform libraries are still required.

- `ports/gitbox/storage/metadata.rv` encodes Parquet journals and manifests. Declare fields in sorted order. The checksum covers compact embedded JSON, while journals and sidecars use two-space indentation without a newline. The same RustV file decodes worker requests and writes reports and relative index entries. The wire records are separate from the sorted disk format. `shard.rs` checks file names and supplies both identities. Only the standalone Rust client derives its own Serde codecs. Run `python3 tests/gitbox/gitbox_shard_recovery.py build/gitbox` to compare exact bytes and both transaction phases.

- `ports/gitbox/storage/receipts.rv` renders the normalized v1 receipt in declared order. The self-digest covers the payload without `canonical_sha1` or the final newline. Keep the original finding order for scanner replies. The shared validator in `storage/host/filter_receipt.rv` uses `storage/host/receipt_json.rv` in the SDK and `compat/src/receipt_json.rv` in the standalone Rust client. Run `python3 tests/gitbox/gitbox_receipts.py build/gitbox` and the [consumer tests](verification.md).

- `core/parquet/parquet.rv` constructs schemas, checks JSON rows and plans projections on the same open file. `core/json/json_parse.rv` isolates exact integer zero and duplicate-name checks from the default JSON parser. `core/parquet/parquet_layout.rv` flattens schema paths and `parquet_plain.rv` emits each leaf with its own repetition and definition levels. `parquet_ipc.rv` retains offset widths for Arrow consumers. `_write_group` in `parquet_footer.rv` produces the compact Thrift records and checks offset, uncompressed length and row totals before writing. `stdlib/parquet/writer.rv` retains one compressed page across `Pack` and `Emit`. `_write_batches` starts the next group after 8,192 rows or 8 MiB of UTF-8 input, preserving absolute one-based row numbers. The tests in `tests/contracts/stdlib/parquet.rv` check replacement on a late failure and compare compressed totals with the raw footer position. Keep `write_span` and `flush_stream` visible to the separate Parquet crate. Its writer test injects three-byte writes and interrupted flushes. `core/parquet/parquet_number.rv` shares the exact rounding logic in `core/text/decimal_shortest.rv` and keeps the old fixed and exponential spellings. Run `python3 tests/library/parquet_numbers.py` after generating `build/parquet_number.rs`. Nesting is bounded. Compare decoded rows and schema metadata across writer versions. Run `build/rustv2 build tests/programs/formats/parquet_browser.rv -o build/test-parquet-browser && build/test-parquet-browser`, `python3 tests/sdk/vendor_sources.py` and the Gitbox storage checks. RustV reads compact Thrift metadata in `core/parquet/parquet_compact.rv` and checks column paths, byte ranges and row totals in `parquet_catalog.rv`. `parquet_hint.rv` interprets the optional Arrow IPC schema. Keep physical widths and repetition from the Parquet schema. Gitbox uses `core/parquet/parquet_storage.rv` to carry typed cell values across shard rewrites and compare complete rows during checksum recovery. Compare the regenerated Arrow schema identity instead of the physical IPC bytes. `stdlib/parquet/storage.rv` forwards selected columns and keeps the file open.

- `core/parquet/parquet_schema.rv` walks physical schema elements in preorder. Each pending group retains its child count, leaf range and Arrow hints. Complete groups from the leaves up so worker stack use stays bounded under SDK coverage. A path below the root can include 256 physical nodes. The writer permits 127 JSON containers including the row, and a list can require two physical nodes. See the depth tests in `tests/contracts/stdlib/parquet.rv` and `parquet_storage.rv`.

- `core/parquet/parquet_pages.rv` checks both magic strings, the little-endian footer size and its offset before allocation. `_read_footer` requests the signature and trailer, then the bounded metadata. `stdlib/parquet/browser.rv` uses one open file and the same `io::read_prefix` adapter for footer and page ranges. Keep this adapter visible across crate boundaries. Check `python3 tools/contracts.py stdlib.parquet_levels stdlib.parquet_pages`. `_probe_header` reads at most 128 bytes first, then grows fourfold within the column and 16 MiB cap. Retry only incomplete metadata. Check that the returned body fits before seeking. `_page_payload` keeps V2 level bytes outside the compressed frame and selects plain, Snappy or Zstandard. The adapter lends the remaining slices to the RustV codec kernels. `_page_body` checks the actual decoded length. `parquet_levels.rv` and `parquet_values.rv` decode runs, deltas and plain, dictionary and split values. `_read_leaf` in `parquet_rows.rv` orders dictionaries, index pages and data pages. Skip whole pages by count only for flat columns. Continue through a repeated row that crosses page boundaries. `_read_column` assembles siblings using the definition level at their common parent. Keep the file and reusable decoder on one callback. `parquet_project.rv` reads page windows in schema order and required UTF-8 values in request order. The public `required_text_row` restores duplicates after the per-column read. Run `python3 tools/contracts.py stdlib.parquet_pages stdlib.parquet_nested`. A row group can contain both dictionary and plain pages. `_page_sizes` applies to reading and writing and leaves space for level streams alongside a 256 MiB Gitbox row. `_dictionary_span` checks the requested non-null range before expanding repeated strings. `tests/contracts/stdlib/parquet_pages.rv` covers a final one-row projection, excessive expansion, a wrong first data page offset and inconsistent V2 null counts. `stdlib/parquet/browser.rv` seeks to the requested physical columns and supplies page buffers to the RustV codecs. `parquet_temporal.rv` calls `time.zone_offset` so both APIs use the same transition data.

- The native HTTP server and `local_http` package share `core/http_stream/http_stream.rv` and `stdlib/modules/http/http_listener.rv`. `local_http` uses `rustv_modules::task_buffer` for validated requests, individual replies and the stop signal. The single-use endpoints have one slot and take their only sender before writing. Full listeners still refuse excess requests immediately. Use `cargo test -p local_http` with the generated SDK sources to check delayed replies and disconnected clients. `core/http/http_serve.rv` shares numeric address parsing with `net`, keeps handler errors private and admits at most 32 connections. `stdlib/modules/http/http_server.rv` owns the sockets and joins. Both HTTP adapters use native RustV and lower through the importer. A secure worker negotiates TLS inside its existing admission and time limits. Run `python3 tools/contracts.py stdlib.http_serve stdlib.http --stage 2`. `core/http/http.rv` prepares fixed replies and `core/http/local_page.rv` validates loopback pages, classifies single-use replies and polls shutdown, completions and accepts in that order. `_local_shutdown` signals only once and retires a worker after its join completes, including an error. The package keeps the handle under one lock so a cancelled join can be retried. `core/http/local_listener.rv` governs the queue, admission, per-connection deadline and drain interval. Keep one timeout around the whole receive loop including lock contention and stale requests. Run `python3 tools/contracts.py stdlib.http_listener` and `make check-local-http-package`. The client shares the response decoder and URL parser with the portable kit. Run `python3 tests/library/http_server.py` and `python3 tests/library/local_http.py build/rustv0 build/rustv1`.

- `core/lfs/lfs_checkout.rv` checks phase and transport before opening a checkout. Keep `GIT_SSH_COMMAND` disabled for local phases. Only fetch and pull mount a separate SSH bridge. Recheck the HTTPS grant for each step. The combined API applies the full `behind` token but returns just the status word. `stdlib/modules/git/lfs.rv` owns descriptors and the isolated SDK engine. Run `python3 tools/contracts.py stdlib.lfs` and `python3 tests/gitbox/gitbox_sync.py build/gitbox "$RUSTV_SDK"`.

- `core/git/git_transport.rv` owns the Git diagnostic labels and transfer failure classes. Preserve the libgit2 code and class before testing the message. A certificate failure always forbids fallback. Exercise `test_git_diagnostics` and `test_git_transport_retries` with `python3 tools/contracts.py stdlib.git`.

- `git.open` in `stdlib/modules/git/git.rv` can retain a checked Unix checkout or bare format-zero repository without opening the provider. `core/git/git_worktrees.rv` verifies owner, device and inode at both roots before shared operations. Bind a later engine open to the canonical path. Keep linked and extended layouts on the full opener for persistent handles. `python3 tests/library/git_updates.py` exchanges directories between calls while `git.commit` holds a shared handle.

- The full SDK builds `rustv_git` from the verified native sources in `stdlib/git_driver/`. The RustV recipe in `core/git/git_build.rv` selects sources, flags and links on each platform. `tools/git_build.rv` runs the toolchain. Let `git_libgit2_init` initialize the linked SSH and TLS backends once. Both drivers use the same native RustV declarations in `git_system.rv`. `stdlib/modules/git/git_driver.rv` pairs owned handles with their release functions. `git_objects.rv` shares verified tree and blob bytes, `git_refs.rv` holds ref locks, `git_work.rv` retains raw paths and `git_transfer.rv` keeps each callback payload alive through disconnect. RustV in `core/git/` owns status flags, traversal, update and transfer policy. Keep the patched checkout selector and TLS verification. Linux uses the linked OpenSSL library's default paths and `SSL_CERT_FILE` or `SSL_CERT_DIR` without changing the process environment. Test `python3 tools/contracts.py stdlib.git stdlib.git_exports`, `python3 tests/library/git_updates.py` and `python3 tests/sdk/vendor_sources.py`.

- `core/git/git_transport.rv` checks both URL parses, the credential grant and each authentication request. A missing or inconsistent endpoint fails before staging a clone. Both public operations share `_transfer`. Certificate failures take precedence over retry and fallback. RustV sets the pinned URL and ref arguments. The host owns private staging, sandbox setup, the deadline and process I/O. Keep the transport parser independent while libgit2 uses a separate URL implementation. `git.open` formats paths only on error. Run `python3 tools/contracts.py stdlib.git`.

- `core/git/git_tree.rv` walks HEAD iteratively and orders the result by path. Pass the tree ID to select a cursor and `none()` to advance it. Check object size before opening the cursor. Count directory entries as well as leaves. `python3 tools/contracts.py stdlib.git` writes a fresh two-tree repository without running an external Git executable and checks all six limits.

- `core/git/git_tree.rv` uses the RustV hexadecimal codec exported via `core/native/native_core.rv` for commit IDs and both blob read paths. Keep raw IDs in `_Pending` and `_Child` until a leaf is exported or a diagnostic needs its tree name. `_validate_tree` scans the complete object before the first entry budget check to preserve malformed-object errors. `_tree_record` then requests the current name and ID from the borrowed bytes. Keep `git_odb_object` alive during both passes. For committed `snapshot_text` lookups, `_tree_path` supplies offsets in the normalized path and `_tree_member` checks raw names while validating that tree. Keep the bound on the blob header before reading the file. Only the index uses a stage-zero lookup. `read_blob` checks the raw object type through `_expect_kind` before passing data to `git.blob` or `bytes._lossy_read`. The latter decodes directly from the borrowed object and also handles reference names and engine diagnostics. Compare loose and packed trees with `python3 tests/library/git_updates.py`. `_object_id` validates sizes and reads before opening the database. A short SHA-1 ID is right-padded, even at a half-byte boundary. Keep libgit2's invalid ID diagnostics. For `snapshot_text` resolve the index or tree entry once and reject non-blobs and oversized headers before loading data. Exercise both selectors with `python3 tools/contracts.py stdlib.git`.

- `mirror` in `core/git/git_tree.rv` produces force and deletion refspecs only for actual refs. Resolve local symbolic refs before opening the destination. `tests/library/git_updates.py` compares every ref after two pushes to a disposable bare repository with a stale branch and tag.

- `tools/contracts.py` takes the Git suite's companion files from `tools/docs_api.py`. Register every new `core/git` file there and in `mk/library.mk`. Use unique callback names in this combined program so the transport declaration `open` cannot mask a test callback. Replay `--replay 9223372036854775808` to check loose sizes beyond the former 60-bit cap. Check the inventory with `python3 tests/compiler/stdlib_sources.py`, then build the suite with `python3 tools/contracts.py stdlib.git`.
- `tools/sdk_packages.py` groups `GIT_TREE` and `GIT_HISTORY` in the same order as `mk/library.mk`. The native SDK, documentation and Git contracts all read these groups. Run `python3 tests/compiler/stdlib_sources.py` for file coverage, `python3 tests/compiler/generated_sources.py` for the native generation paths and `python3 tools/contracts.py stdlib.git --stage 2` for header and object checks.
- `core/git/git_worktrees.rv` selects the shared directory at open in `_common_directory`. Cache it in `git_driver.rv` for the repository lifetime. Read a bounded pointer only for a regular `commondir` marker. Reject unreadable or malformed pointers to avoid switching a linked checkout to private storage. `_metadata_paths` inspects `.git` and the supplied path, never their ancestors. Resolve a gitfile once relative to its parent and keep `HEAD` private while checking `objects` and `refs` under the common directory. `git_work.rv` normalizes directory names for Windows configuration matching. `_work_directory` resolves registered worktrees before looking at `core.bare` or `core.worktree`. Cache the resulting checkout at open. Relative settings use the metadata directory and the default root is the original marker’s parent, including a separate gitfile. Ordinary same-owner Unix repositories can open directly. The provider checks ownership for layouts outside that path. The listing checks the three registration files, then reads bounded `commondir` and `gitdir` pointers for listing. Relative pointers start at the registration directory. A stale record still blocks cleanup. `test_linked_checkout_names` uses `tools/contracts.py` to read the listing from both the primary and a detached view, and looks up a file by abbreviated ID and live reference. Preserve raw Unix bytes and directory order. Test with `python3 tests/library/git_updates.py` and `python3 tests/gitbox/git_export.py`.
- `core/git/git_config.rv` reads `extensions.objectformat` before opening a repository. Parse byte values and continued lines, including same-line sections. Resolve ordinary includes in place up to ten levels including the root. Resume with the parent's section intact. As in the provider's standalone file reader, `includeIf` has no repository context. `stdlib/modules/git/git_work.rv` supplies regular file reads, home directory expansion and platform paths. Merge system, XDG, global, common and enabled worktree files in that order for status, the index and upstream selection. Only the common config can enable `config.worktree`. `_repo_settings` compares `origin` only on request and keeps URLs and rewrite values out of returned settings. `git.update_status` may use that answer before the provider opens. Retain live remote checks for fetch, publication and deletion. Exercise `test_git_origin_status` and `python3 tests/library/git_updates.py`. `core/git/git_wildmatch.rv` handles `gitdir`, `gitdir/i` and `onbranch` against the active Git directory and literal branch in HEAD. `core/git/git_locations.rv` selects configuration roots. On Windows, try PATH then the Git for Windows registry entry. `_git_platform` shares the roots for system config and attributes. `_git_registry_units` checks the returned byte count and UTF-16 terminator before native path conversion so unpaired surrogates survive. Exercise `_git_registered` and both platforms with `python3 tools/contracts.py stdlib.git --stage 2`. `stdlib/modules/git/git_work.rv` supplies native environment and filesystem access and reads the installation directory without starting a Git executable. Exercise both paths with `python3 tests/library/git_updates.py`.
- `core/git/git_reference.rv` resolves checkout-local pseudorefs and named refs for read-only snapshots and revision selection. Only uppercase one-level names with interior underscores can be pseudorefs. Check ordinary branch shorthands under `refs/` directly. Recheck worktree versus shared storage at every symbolic hop. `_reference_walk` handles the loose and live reader paths. A directory can be a live prefix. Reject links and non-regular files before opening them. `_reference_prefix` reads the extra byte after a size check to detect growth. Check `test_git_reference_walk` and the overlapping tag and branch in `tests/library/git_updates.py`. `_live_lookup` and `_live_refs` read native name bytes outside the bounded revision cache. Each read under update locks opens a fresh view. Combine common and per-worktree namespaces before export and mirror, skipping lock files. Fail closed on malformed or disappearing rows so incomplete evidence never authorizes cleanup. `_follow_reference` starts at a symbolic target and permits five more links. Keep the lookup error so an unborn branch remains distinguishable from a broken chain. Loose overrides win over the cached packed table. `_packed_refs` keeps names as bytes. Encode the requested text key at lookup. Reject duplicate byte keys and misplaced peel records. The shared checkout in `tools/contracts.py` has a raw sibling and must reach `reflog_wall` for the noon selector. Compare `test_git_packed_reference_bytes` and `test_shared_object_checkout`. Keep the final name and the raw and peeled IDs separate. Worktree labels and revision traversal use the original target. If HEAD names an unavailable tag, a stored peel can still supply the snapshot commit. The optional cache in `git_objects.rv` limits direct files to 8 KiB and packed tables to 2 MiB or 32,768 records. The full reader rejects filesystem links and invalid names. `core/git/git_publish.rv` orders local publication after a fetch. `stdlib/modules/git/git_refs.rv` holds exclusive lock files, prepares the branch override, opens both logs before checkout and installs the new tip by rename. Keep log guards before lock guards to undo a partial append before unlocking. Linux checkout uses `_install_plan` for eligible changes. In a private clone, `_clone_checkout` validates link targets as raw bytes and excludes links from all parent paths before writing files. Never apply text filters to a link. Linux updates pin the original link through `rustv_temp::pin_entry` using `_identity_flags` and publish an independently prepared one with `publish_new`. On rollback, only restore the inode that was moved. Preserve edits to that inode and leave any substitute in the recovery directory. Verify `test_git_checkout_links` and `test_git_additive_update` for link creation, replacement and deletion. Check `test_git_clone_links` and `python3 tests/library/git_updates.py build/rustv2`. `tests/library/git_updates.py` covers packed branches, contention, disabled logs, linked HEAD routing and an obstructed log path. Reproduce with `python3 tests/library/git_updates.py`. Test with `python3 tests/library/git_updates.py`.
- `core/git/git_revision.rv` checks complete IDs, exact and shorthand refs, then unique 4–39 digit prefixes. After a failed peel of a full ID, check for a complete object-store miss before trying the original reference spelling. A damaged object, missing tag target or incomplete inventory stays with the provider. Reflog targets and long describe suffixes are already IDs. `_revision_plan` distinguishes impossible peel orders and invalid suffixes from unresolved selectors or overflowing runs of tildes. Only unresolved input may retry through the provider. Reject impossible ref names before considering a describe suffix. A numeric log selection returns an object, so only the previous-checkout and upstream forms can continue with another selector. Exercise `test_git_exact_names`, `test_git_invalid_selectors`, `test_git_invalid_peels` and `test_git_revision_absence`. Single-object reads reject ranges even if both endpoints exist. Preserve dotted names, path bytes and direct message searches. Compare the `Missing` and `Retry` paths with `python3 tools/contracts.py stdlib.git --stage 2`. `_revision_refs` checks the remote HEAD form first. Empty or illegal components invalidate all candidates, including a describe label. A trailing dot can still occur before `/HEAD`. Never normalize slashes here as `_live_key` does for a single reference. See `test_git_revision_candidates`. Only after reference lookup, `_described_id` accepts a long `git describe` name with a 4–40 digit hexadecimal ID. The decimal distance is syntax, never an ancestry walk. Test loose and packed branch collisions with `tests/library/git_updates.py`. Search the loose bucket and each pack index in the primary and linked stores. Repeated copies of one ID agree. Return `Missing` only after a complete scan without candidates, including for a describe suffix. Conflicting IDs, incomplete inventories or more than 65,536 loose entries across the stores defer to the provider. `_revision_selector` resolves position zero through reference lookup and consults upstream configuration only for a local branch. Retain the resolved name through upstream steps and previous checkouts. A detached ID, number or date ends the chain. Only a whole `@` expands to `HEAD` before parsing. For `@:dir` or `@^` the first lookup tries `HEAD` but later candidates retain the literal `@`. Check an unborn HEAD against loose and packed candidates with `test_git_at_lookup`. Test cycles with `test_git_selector_chain` and `python3 tests/library/git_updates.py`. `_revision_selector` distinguishes verified absence from read errors. A positive explicit HEAD offset and a previous checkout read the worktree log even on an unborn branch. An implicit numeric selector follows the current branch. Exercise `test_git_reflog_results` and the linked checkout in `tests/library/git_updates.py`. `_reflog_query` returns `some(none())` after a complete miss and `none()` for an incomplete read. It reads from the end in 64 KiB windows and retries a split row in the next window. Limit individual rows to 2 MiB. Share `stored_range` with the pack reader. For numeric selectors through 100,000,000, count positions backward. Larger numeric selectors through 2099 denote Unix seconds. `core/git/git_dates.rv` parses ISO calendar instants with explicit zones or local times down to minutes or seconds. `_log_mail_date` normalizes explicit-zone Git log and mail dates for the same parser. Named offsets follow Git's historical fixed table (including CAT and AST), independent of the machine's timezone. `_selector_date` validates a local wall time as UTC before `reflog_local` in `git_refs.rv` consults platform daylight rules. Truncate historical offsets to whole minutes. Compare `TZ=America/New_York python3 tests/library/git_updates.py` with `TZ=UTC python3 tests/library/git_updates.py`. Relative seconds through weeks use a single clock sample. Test dotted and compound forms with `test_git_relative_dates`. Share `core/time/civil_calendar.rv` with the other SDK date readers. Skip colons inside reflog expressions when splitting a tree path. Visit the newest row first and choose the oldest new ID if every row is later. `_commit_ident` returns both the next offset and a signed magnitude for the timestamp. Explicit HEAD uses the checkout log. An omitted name follows the resolved branch. For previous checkouts, count just the checkout moves across HEAD log windows and resolve a recorded branch at its current tip. Check shared branch logs and detached moves with `python3 tests/library/git_updates.py build/rustv2`. `_calendar_position` handles months, years, weekdays, named hours and numeric AM/PM times. Keep the source daylight flag when converting changed fields. Weekdays always go back at least one day in fixed 24-hour steps. A month shift normalizes the original day into the next month if needed. Test `python3 tools/contracts.py stdlib.git --stage 2`. Malformed intervening rows, mixed calendar adjustments and symbolic tracking targets stay with the provider. Store parent number and repetition count together. Parse each numbered parent and consecutive first-parent run through 2,147,483,647. A repeated commit ID during a run lets a cyclic graft skip complete laps. Apply commit or tree peeling to the selected ID. Use the same graft-aware parent reader as branch comparisons. Keep names as UTF-8 and strip only complete ASCII operators. A successful peel changes the original ID only for an annotated tag. Accept repeated `^{tag}` checks before the first peel or parent step and reject a later tag assertion. `core/git/git_messages.rv` parses `:/pattern` and `^{/pattern}`, checks the committer time, strips leading newlines from messages and stops at the first NUL. The bundled history walker passes the original pattern to `_git_revision_pattern` in `core/regex/regex_api.rv` once per search. It uses the same byte parser as the bundled Git driver for quoting, assertions, raw high bytes and capture references. Match failure and a valid miss are distinct. A limit error makes `_message_entry` request a retry through the full revision parser. For the system ABI, use the portable subset because the engine is selected by its distributor. Accept ASCII ranges, portable POSIX classes from `_wild_class`, literal punctuation escapes and global counts up to 255. Defer unknown classes, named range endpoints, other nested brackets and doubled set operators to the provider. See `test_git_message_anchors`. See `test_git_named_message_classes`. A local search stops at the first closing brace. `_message_value` requires a commit for each search start, permits a final tree or blob and propagates a verified missing base without a native retry. See `test_git_message_base`. `_message_walk` returns `Missing` only after exhausting the history. Keep unreadable tips, missing parents, uncertain ties and unsupported patterns on `Retry`, including inside chained searches. The walk orders parents by time, then uses a heap for the final search to honor clock skew. For global searches, `_live_refs` in `core/git/git_reference.rv` sorts loose names as bytes within the common and worktree roots, then appends unshadowed packed names. Push order determines which equal-time match wins. Keep the provider fallback for ties from multiple tips when `core.ignorecase` or `core.precomposeunicode` can change ordering, and for unsupported regex syntax. Test loose, packed and shadowed names with `python3 tests/library/git_updates.py`. `_revision_location` splits the first colon outside a search group for both snapshots and history. `_revision_request` shares the commit requirement and tree selection. `_RevisionRead` keeps a missing member below a known tree, an exhausted reference search, a verified object of the wrong kind and a missing numbered parent distinct from an incomplete read. Retry unconfirmed reads, unsupported names, uncertain abbreviations and unrecognized describe forms. Do not treat errors as evidence of absence. Compare `tests/library/git_updates.py` with the native parser disabled for path suffixes. Walk tree components by byte range in the original revision. Inspect the final object's actual kind, including gitlinks available in the same database. An empty suffix selects the root. Permit one trailing slash on a directory. `_revision_value` preserves object kind across nested tags. Check `^{blob}` and `^{tree}` after applying the requested parent steps. History rejects resolved trees and blobs before invoking its engine. Reject parent operators without a base, index-only paths and unterminated selector groups before opening the parser. `:/pattern` still denotes a global message search. See `test_git_unbound_revisions`. For unsupported expressions and incomplete lookups, `parsed_root` in `stdlib/modules/git/git_objects.rv` requests only the resulting ID. Drop the provider object before calling `_revision_target` and `_revision_object`. An unknown name falls through to the history command. A resolved non-commit fails before starting it. Exercise `python3 tests/library/git_updates.py`.
- `core/git/git_storage.rv` checks zlib framing, the loose object header and the full object ID. For historical binary headers, reject deltas, read the size without inflation and verify the canonical type and length with the decoded body. Use `inflate_zlib_payload` for full reads and sizing. The 32-byte metadata prefix cannot reference more history than the smallest 256-byte window. Reject preset dictionaries. `Database::lookup` supplies only the file, index and alternate callbacks for headers and complete bodies. The adapter no longer calls `git_repository_odb` or `git_odb_*`. Native transport, checkout, status and revision parsing can still use the engine internally. Verify the canonical SHA-1 before returning shared payload bytes and retry a stale pack inventory once. `_alternate_stores` follows absolute and dot-relative links in file order, breaks cycles on canonical paths and stops at depth six. Visit every canonical directory once, skipping absent directories and keeping the open-pair allowance shared. Explicit repository opens use `info/alternates` independent of `GIT_ALTERNATE_OBJECT_DIRECTORIES`. `tests/library/git_updates.py` checks a shared clone and nested relative links. `stdlib/modules/git/git_objects.rv` opens only regular files in the common directory and supplies the existing RustV inflater and digest. The Git re-exports in `stdlib/modules/compression/adapter.rv` serve the full SDK and Linux developer kit. The command and service kits use the full codec without Git. The initial allocation is at most 64 KiB. A second pass uses the measured length. Measure loose and large packed streams before allocating their full decoded buffers. `_pack_payload` scans index offsets in 512-row batches only for entries above 8 MiB or when the small read fails. Empty DEFLATE blocks can push the trailer beyond the ordinary read window. `core/git/git_pack.rv` checks v1 and v2 indexes against the pack header and trailer, then binary searches one fanout bucket and verifies a complete object. V1 interleaves unsigned offsets with IDs. Only v2 reserves the high bit to index the table of 64-bit offsets. `tests/library/git_updates.py` builds both layouts from the same mixed delta chain. `_pack_catalog` keeps at most 15 pack pairs open across all stores and reserves a sixteenth slot for one additional pair at a time. Search all deferred indexes when checking an abbreviation. A failed open invalidates the short lookup but does not hide other full IDs. Follow offset and same-pack reference deltas iteratively. Reuse `_index_strip` for backwards distances. Visit each offset at most once within the pack count. Retain only locations on descent, replay one patch at a time and join every 1,024 fragments. The mixed fixtures include 97 links and a delayed base under both index versions. Check the ID of the final reconstructed value. For size queries, `_loose_size` and `_packed_size` start with 1024 compressed bytes. `_header_window` doubles the input for delayed headers while inflating at most 32 bytes. `_object_lookup` distinguishes complete misses from unreadable stores and verifies all alternate paths before reporting a missing object. Follow base links for the type of a delta and read its result length from the first patch. Header queries do not authenticate payloads. `_store_read` opens indexes only after a loose miss and `_object_retry` reopens a cached inventory once on failure. `_object_absent` needs a complete inventory and `_pack_row` returning `some(none())` from every index. A row with an unusable offset still proves presence. Exercise `test_git_inventory_search` and both damaged offset formats in `tests/library/git_updates.py`. Test normal and packed samples with `python3 tests/library/git_updates.py`.
- `core/git/git_ignore.rv` starts with the tracked set even for deleted files. Walk the checkout using the same byte wildcards as config includes. Retain global, repository and ancestor rules, dropping sibling scopes at each step. Check the root against the empty name and inherit the parent decision if no rule matches. Descend through an ignored directory if it contains tracked paths. `_checkout_patterns` searches each XDG file independently, with system attributes first. File lists read excludes alone. Wrap a missing file in `some(none())` and return `none()` for a failed scan. `_checkout_listing` consumes one native entry at a time, retaining special-file and link flags. Only a single regular `.gitattributes` with the exact spelling can supply directory rules. Exercise `test_git_checkout_patterns` and `test_git_checkout_listing` in `tests/contracts/stdlib/git.rv`. A symlink can match a directory pattern on Unix but remains a leaf. Read gitlink modes from the index and leave submodules opaque. Collapse an untracked nested repository only after finding a visible file. Keep tracked descendants visible under a nested checkout. `_ignore_span` follows quoted newlines but stops comments at their first physical line. Strip trailing whitespace before `_ignore_unquote` removes escapes. Drop empty patterns after unquoting. For a lone backslash at EOF, `git status --porcelain` still lists untracked files even when the provider hides them. Exercise `test_git_ignore_escapes` and `tests/library/git_updates.py`. Files containing NUL and incomplete directory scans still use the status reader. Run `python3 tests/library/git_updates.py`.
- `core/git/git_index.rv` reads a worktree's index for staged snapshots, working files and merge stages. Use the active Git directory, even for a linked checkout. Versions 2 and 3 pad each entry to the next eight-byte boundary. Version 4 strips bytes from the previous name and stores an unpadded suffix. Validate the entire image before exposing a result, including the footer unless all 20 bytes are zero. Preserve non-UTF-8 names throughout comparisons. Run `python3 tests/library/git_updates.py` for real Git versions, case policy and checksum failures and `python3 tools/contracts.py stdlib.git --stage 2` for extension and stage fixtures.

- `core/git/git_ancestry.rv` counts the unshared commits on each side of a branch comparison. Propagate a newly shared mark through cached parents before reading any more commits. Giving the two queues equal priority can chase a common history to the root. Stop at a single shared boundary only when no exclusive path ends at a root. Several shared boundaries can hide an ancestor of a different merge parent. Finish the unresolved shared history in that case. `core/git/git_commit.rv` reads tree and parent IDs from borrowed object bytes. Validate the stored header through the committer before accepting any replacement parents. `stdlib/modules/git/git_objects.rv` reads a direct HEAD commit once and skips building a parent list for snapshots. When native revision parsing already verified a commit, `_commit_root` needs only the first 46 bytes. A tree revision already supplies the root ID. `core/git/git_tag.rv` follows nested tags using one borrowed object at a time. Check each declared kind against the next stored kind. A file lookup can end at a tree, while updates, history and cleanup need commits. Resolve symbolic refs and consult any packed peeled ID before opening the database object. Native revision parsing still handles expressions like `HEAD~1`. `stdlib/modules/git/git_refs.rv` opens one object database per comparison and reads the shallow and graft files once. Match the pinned engine by loading `shallow` under the active Git directory and `info/grafts` under the common directory. An explicit graft wins, even for a shallow root. Compare against `git rev-list --left-right --count` with `python3 tests/library/git_updates.py` and run `python3 tools/contracts.py stdlib.git --stage 2` for generated graphs.

- `core/git/git_changes.rv` compares HEAD and index entries before reading checkout metadata. With `core.symlinks=false`, compare an indexed link to a regular file as the literal target bytes without ident, newline or execute-bit changes. `_install_work_file` selects mode 100644 for creation and rollback on such a checkout. Keep 120000 in the plan for index serialization. `test_git_install_emulated` checks index versions 2–4. `core.trustctime=false` drops just the two ctime fields from stat comparisons. A matching stat block still requires an object ID check for files as new as the index. `_work_change` chooses between a submodule and a file. Resolve attributes inside the digest callback so a cached or deleted file needs no attribute lookup. `_link_matches` distinguishes an unborn HEAD from a failed read before consulting nested content. `_visible_files` keeps a separate flag for non-file entries such as pipes. Ignore them for listing, count a replaced indexed file as deleted and retain the checkout on export. See `test_git_work_content`, `test_git_special_entries`, `tests/library/git_updates.py` and `tests/gitbox/git_export.py`. Order raw byte paths and charge the original byte lengths even for undecodable paths on either side of a rename. Only valid text reaches `git.working_files`. Keep the public snapshot’s component checks separate. `_checkout_inputs` combines HEAD, the index, the listing and attributes before status or cleanup. Only an unborn HEAD can substitute an empty tree. `_checkout_blob` checks the declared type and size before reading and compares the result length for both renames (8 MiB) and staged attributes (2 MiB). Test with `test_git_checkout_inputs` and `tests/library/git_updates.py`. `_checkout_path` validates raw index names and probes the checkout spelling one component at a time. A missing parent or a link in a parent position stops filesystem reads while an invalid suffix still blocks direct inspection. Reject backslashes and colons on Windows before probing. See `test_git_checkout_path` and the replaced directory in `tests/library/git_updates.py`. `_checkout_stream` applies identity edits before newline filtering. Both passes use `_checkout_chunk` and the same source offsets. Reuse the file page in `git_work.rv`. Check for a short read, excess input and a changed normalized length before accepting the final state. Exercise `test_git_checkout_stream` and the multi-page file in `tests/library/git_updates.py`. Carry a pending CR between reads, keep binary files and staged CR intact, and hash the normalized length. Case-insensitive reports read the actual checkout spelling and report the indexed name. `core/git/git_attributes.rv` selects line conversion by attribute, from system and configured or XDG defaults through checkout rules and `info/attributes`. Select global excludes and attributes independently of XDG config discovery in `_global_patterns`. A configured path suppresses XDG fallback even if missing. Read staged rules only when the checkout has no file. Explicit text strips only CRLF pairs, preserving NUL and bare CR across windows. Test `python3 tests/library/git_updates.py`. Expand attribute macros as each definition is read. System, global, info, checkout root and staged root can supply definitions to later files. A nested file can only use them. After a hard reset, use `git update-index --cacheinfo` with the same blob to clear the cached size when comparing filters. A different nonzero index size can skip content checks. For `ident` scan the entire file for binary markers. `_ident_span` discards only the first expansion, before line conversion. `_checkout_span` skips that same range while sizing and hashing. In `_attribute_words` preserve escapes for `_wildmatch`. Invert negated patterns within their own directory scope. The linked provider registers only ident and line conversion, so `filter` and `working-tree-encoding` labels do not suppress adjacent rules or start a driver. `_AttributeValue` distinguishes set, unset and reset from arbitrary literal bytes. In `tools/contracts.py` the literal checkout uses RustV even with `text=+`. An embedded NUL in the filtered checkout's `info/exclude` exercises the same conflict through the status provider. Run `python3 tests/library/git_updates.py`. `_paired_changes` matches edits against the index path before sorting on the visible path. A file exchanging places with a link leaves a rename and a type change with the same visible name. Exercise both lexical directions with `python3 tools/contracts.py stdlib.git --stage 2`. Skip the fast path for unsupported attribute syntax and case collisions. `core/git/git_submodules.rv` compares up to eight levels of indexed gitlinks for status and update preflight. Load each checkout’s own rules, honoring `diff.ignoreSubmodules` and checked-out `.gitmodules` rules. Match the exact index path against the subsection name. Use only index paths to open checkouts. Defer conflicting `path` settings to the provider. Leave deeper trees to the provider for updates. Cleanup checks only that each gitlink resolves to an empty directory. A parent export does not cover nested contents or history. For a regular file replaced by a link, leave the link staged as an addition. If a file moves onto a link, keep both the deletion and rename at that path. The worktree flags belong to the deletion. Use the index case policy for the two input lists, pairing and the final groups so equal display paths retain their original order. Sort the public report by the original path bytes. Compare `test_git_folded_exchange` with the mixed-case fixture in `tests/library/git_updates.py`. `core/git/git_similarity.rv` compares regular staged blobs, retains duplicate samples and resolves competing renames in raw path order. Use `diff.renamelimit` per target. Hand the complete scan back if one blob exceeds 8 MiB, unique reads exceed 32 MiB or candidate work exceeds the bounded search. Exercise edited renames with `python3 tests/library/git_updates.py`. Unmerged rows combine stages 1–3 without probing the file. Skip-worktree suppresses edits but still shows a missing file. Assume-unchanged also hides deletion. Intent-to-add uses the empty blob for the staged column. `_checkout_clean` has no display limit. Update checks skip assumed entries entirely but still check for a missing skip-worktree file or gitlink through the same reader as status. Compare `test_git_clean_preflight` and `python3 tests/library/git_updates.py`. An ignored directory without indexed descendants and a nested repository also block export cleanup. `_preflight_scan` passes the same verified index into the content check. Export cleanup bypasses timestamps and clears `assume-unchanged` and `skip-worktree` in the comparison copy before matching HEAD. Otherwise a staged addition can disappear. Require a complete direct comparison for deletion. See `test_git_export_comparison` and `test_git_masked_cleanup`. Updates keep the provider’s suppression rules. Run `python3 tests/gitbox/git_export.py` for eligibility and history checks. Run `python3 tests/library/git_updates.py` for whole-record byte limits and staged edits.
- `core/git/git_status.rv` distinguishes unconfigured, missing and non-UTF-8 tracking names before requesting graph distances. `_status_branch` retries only the reference whose bounded lookup failed. `_worktree_status` keeps the rename setting across both readers and returns even a truncated direct result without a second scan. Check `test_git_status_dispatch` and the independently padded branch IDs in `tests/library/git_updates.py`. Read HEAD and its tracking ref through the same packed table. A stored peel can supply a comparison tip. For an iterated reference, `_checked_peel` verifies the original name and ID before using a cached commit. `_snapshot_tip` tries the actual object first. Exercise a packed tag without its loose object in `tests/gitbox/git_export.py`. Fall back to the live byte reader on unsupported cache input. Keep unborn branches distinct from malformed or missing refs. `git_reference.rv` validates refspecs for the selected remote and resolves tracking refs from one merged config snapshot. Accumulate fetch and push rules across levels. Record only the presence of `url` or `pushurl` and let the transport handle addresses. An invalid pruning flag differs from an explicit false. A local dot remote uses the merge ref directly. The first matching positive mapping wins unless excluded. Preserve raw captures across slashes, and refresh both settings and fetch rules after a fetch and under the reference locks. `git_reference.rv` classifies ref prefixes in raw bytes so an invalid label cannot turn a local branch into a detached HEAD. `_lock_update` in `core/git/git_update.rv` validates names before acquiring HEAD, local branch and tracking locks in order. Re-read the upstream and use `_update_matches` on both targets while locked. `python3 tests/library/git_updates.py` blocks each lock after the fetch and checks ownership on failure. `core/git/git_status.rv` budgets complete status records in raw bytes, including the old name for a rename. `_ordered_status` selects tracked entries before untracked ones, with raw byte comparisons supplied by `stdlib/modules/git/git_status.rv`. Keep the status list alive during the callbacks. `_worktree_list` inspects the primary checkout before the owned registration paths. Skip stale checkouts without hiding later siblings. `_status_conflicts` validates every borrowed entry before opening the index, including rows beyond the output limit. Propagate read failures from comparisons, sizing and decoding. `_visible_status` requests the three stages only for conflicted paths that fit in the report. The first visible conflict loads the staged paths into one map of three-bit masks. Match exact path bytes, including when staged snapshots ignore case. Exercise all seven masks and each byte boundary with `python3 tests/library/git_updates.py`. Select at most one row number per four bytes after the branch header, then decode only rows that fit. Compare with the complete sort in `test_status_order_and_budget` using `python3 tools/contracts.py stdlib.git`. List `StatusReport`, `StatusPath` and `WorktreeInfo` in `tools/docs_api.py` under `READ_ONLY` so callers see the fields without gaining constructors. Check both `python3 tools/standard_signatures.py` and `python3 tests/compiler/stdlib_sources.py` after moving a public record. The branch header can exceed the limit by itself. Run `python3 tests/library/git_updates.py` for comparisons with Git and `python3 tools/contracts.py stdlib.git` for invalid and boundary lengths.

- `core/git/git_update.rv` derives the branch remote from the merged configuration. Keep case and punctuation in branch subsections. Only missing and empty remote values select origin. `git_status.rv` checks `status.renames` before `diff.renames`. Update preflight checks the expected origin first, then repository state, changed paths and detached HEAD. Read operation markers in the active Git directory. A metadata error stops the check. `core/git/git_reference.rv` distinguishes direct HEAD records without following symbolic targets, including unborn branches. Each probe can fail or block later work. Run `python3 tools/contracts.py stdlib.git` with the generated dirty worktree and a local bare origin.

- `fetch_update_at` rechecks both the selected remote name and address. `fetch_update` reads shorthand only when the status needs it. A missing upstream reports the local branch. A combined anonymous or credentialed fast-forward must carry the exact URL requested by the caller. The combined `git.update` still returns the short legacy status or an error when there is no upstream.

- `core/git/git_update.rv` checks the export origin, checkout state, saved HEAD and reachability before Gitbox cleanup. Keep the checks before and after quarantine in `ports/gitbox/storage/host/checkout.rv`. For ordinary retained Unix checkouts, `_export_origin` accepts only a single canonical local origin block, including its fetch refspec. Includes, rewrites, duplicate remotes and unfamiliar settings still use the transport. Recheck the directory identity after the history walk. `tests/gitbox/git_export.py` covers aliases, repeated URLs and suppressed changes without deleting checkouts. `stdlib/modules/git/git_status.rv` includes ignored files and peels every tip before calling `_has_unpublished` in `core/git/git_ancestry.rv`. Only remote-tracking tips can cover branches or tags. A failed parent read must block cleanup. Run `python3 tools/contracts.py stdlib.git stdlib.git_exports` and `python3 tests/gitbox/git_export.py build/rustv1`.

- `apply_update` uses `_lock_update` to lock local and tracking references through the exclusive lock files in `git_refs.rv` before repeating the preflight. Keep those locks through safe checkout and reference publication. Run `python3 tests/library/git_updates.py` to exercise changes between inspection and application.

- `core/git/git_install.rv` handles clean Unix fast-forwards for worktree index versions 2 through 4. `_install_capacity` budgets up to 256 file images, counting a replacement twice and limiting originals to 128. The 16 MiB payload and directory caps remain independent. `_install_supported` checks host capabilities, new parents and prior files before any writes. `_install_commit` orders backups, directory and file creation, index staging, verification and publication. `_install_pins` separates existing gitlinks from new directories. On Linux, `_install_save` checks the private stage before each move and `_install_verify` checks removed paths separately from replacements. `_install_finish` restores directories before children on failure and discards saved files before empty directories on success. Run `test_git_backup_order` and `test_git_backup_checks` in `stdlib.git` and `python3 tests/library/git_updates.py build/rustv0 build/rustv1 build/rustv2`. `git_refs.rv` retains the original file descriptors and exclusive rename operations. `_install_eligible` checks the Unix type, owner, device and permission bits before capture. `_install_matches` compares the pinned inode with the final directory entry. `_install_contents` requests at most 32 KiB at a time. Only rollback of a new file may accept an unchanged prefix. A second hard link prevents removal. Run `test_git_checkout_contents` and `test_git_checkout_identity` in `stdlib.git` to check these boundaries. `checkout_leaf` pins the parent of each nested file or link through creation and rollback. Never try the provider after starting a write. `test_git_install_commit` stops every step in turn. Keep all 62 fixed bytes of each checked entry unless its check-in filter changed. `_install_update` preserves the entire checked index on a fast-forward with no tree changes, including its tree cache. A deletion-only change has fewer retained rows. Still acquire and recheck the index under lock and initialize a missing empty index. Test `test_git_install_identical` and `tests/library/git_updates.py`. On Linux `_install_gitlink` updates a same-path gitlink without loading a child object. Pin the existing directory through publication and leave nested contents untouched. Remove gitlinks from the index alone, preserving even uninitialized directories. Reject unsafe replacements and guard the provider's HEAD baseline on every platform since its recursive deletion can remove local files. For ordinary indexes, `_install_provider` writes the incoming tree to `index.lock` before provider checkout and sets `GIT_CHECKOUT_DONT_WRITE_INDEX`. Zero stat fields force content comparison on the next scan. Check the baseline and recheck the saved index under the lock. `_install_caches` invalidates the tree, untracked and filesystem monitor caches plus offset metadata (`TREE`, `UNTR`, `FSMN`, `IEOT` and final `EOIE`). `_install_rows` retains `assume-unchanged` and `skip-worktree` only for identical paths, modes and object IDs. Recompute v3 padding from the actual fixed width and v4 compression from the new predecessor. Keep the provider writer for changes to flagged entries, other flags, conflict recovery records, other extensions and indexes beyond the RustV limits. Its preflight rejects occupied locks, including dangling links, but cannot exclude a later writer. Provider failures after worktree writes may still leave local edits. Reproduce with `check_batch_lock` in `tests/library/git_updates.py`. Reserve new gitlink leaves in `_install_directories` along with missing parents. Validate changed declarations with `_clone_modules`. Keep each new directory pinned until publication. Check a single gitlink without `.gitmodules` and reject the zero ID in `test_git_install_plan`. Test `test_git_add_submodules`, `test_git_install_submodule_ids`, `test_git_retire_submodules` and the removal, type change and large checkout in `tests/library/git_updates.py`. In that case `_install_refresh` clears the times and size to force a content comparison. Preserve IDs and flags, discard the stale TREE cache and rewrite each v4 suffix in final byte order because an insertion can change the prior path. Leave other index extensions, linked attribute files and root macro changes to the provider. Use the original `git_attributes.rv` snapshot to verify all old images. Remove deleted rule files before processing updates in byte order. Each replacement takes effect for later paths. Retain inherited macros and the final `info/attributes` override. Exercise `test_git_install_rules` and `tests/library/git_updates.py`. Checkout expands line endings before the first `$Id$`, using the original object ID and the converted stat size. Charge the larger of source and result for each addition against the 16 MiB budget. The adapter in `stdlib/modules/git/git_refs.rv` uses exclusive creation under `index.lock` with a guard for every new file. On Linux with `/proc/self/fd`, `_install_parent` checks a sorted prefix against the original index. `CheckoutParent` opens each component without following symlinks, pins the directory through rollback and checks the current path before index publication. An absent index is valid only with a clean empty HEAD. Use v2 for its first entries. `_install_folders` orders up to 128 missing directories parent first and `CheckoutFolders` holds their handles through publication. On error, remove only the still-matching empty directories in reverse order. Defer pre-existing untracked directories to the provider. For tracked Linux edits and removals, `_InstallMoves` computes new directories against the old index and obsolete directories against the target. Entries to replace precede deletions in the backup list. After publication, try to remove only empty, still-pinned obsolete directories. A tracked leaf can become a directory. `_install_missing` checks only the top of each unoccupied subtree. Never traverse the old leaf. Save originals first, then create the new paths exclusively, so rollback removes new directories before restoring files. In the reverse direction, `_install_retire` counts each folder’s expected immediate children and reserves noncolliding names in the recovery area. Pin and move the emptied directories deepest first, then restore them in reverse order before restoring leaves on rollback. Refuse unexpected entries, including ignored files. See `test_git_file_tree` and `test_git_tree_file`. The `growing.git` source from `tools/contracts.py` drives both transitions in `test_git_additive_update`. Exercise anonymous refusal on both transports with a plain and a double-slash path in `test_git_local_transport`. Keep `test_git_local_fast_forward` on both case settings and `test_mirror_references` on bare and reflog-enabled backups so the provider paths also execute under `--sdk-coverage`. For Linux replacements, `_install_image` budgets old and new worktree bytes together. `CheckoutEdits` holds checked originals under the Git directory until the index rename. Defer files with extended attributes to the in-place writer. For a content-only change, keep the permission bits, owner and group. Drop replacement guards before restoring originals. A collision on restoration leaves a private `.checkout-` directory for recovery, preserving the relative path of each original. Once creation starts, return errors directly to avoid retrying a partial write. Exercise `test_git_install_rows`, `test_git_install_plan` and `test_git_install_compressed` with `python3 tools/contracts.py stdlib.git --stage 2` and run `python3 tests/library/git_updates.py` for index, collision and linked-worktree behavior.

- `worktrees` chooses a branch, a twelve-character detached commit ID or a directory label. `working_files` in `core/git/git_tree.rv` selects the direct checkout scan before reading any status rows. A completed empty scan is conclusive. An embedded NUL in `info/exclude` exercises the fallback in `test_git_nested_and_filtered_status`. Confirm `git.working_files` in SDK trial hits with `python3 tools/contracts.py stdlib.git --stage 2 --sdk-coverage`. The fallback selects untracked files by their raw status flags. It asks the native cursor for a path only when the name will enter the ordered set. Keep `StatusList::row` borrowed from the same immutable list for the entire scan. The host skips invalid UTF-8, retains the index even for missing files and reads object sizes without loading blobs.

- `core/git/git_history.rv` builds the full SDK's read-only Git commands and sets their limits. `core/git/git_records.rv` decodes history, NUL-delimited paths and grep records. Parse both NUL separators before looking for a newline. `_history_query` reads filter names before worktree operations. Reject clipped or non-UTF-8 configuration. Set every required flag to false, clear handlers and keep each option in its own argument. `_history_result` checks timeout before truncation and only decodes diagnostics on failure. `stdlib/modules/git/git_history.rv` mounts the read-only engine, shares one deadline across calls and drains the pipes on the worker. Run `python3 tools/contracts.py stdlib.git --stage 2` for command validation and record tests. `python3 tests/gitbox/git_history.py build/rustv2 FULL_SDK` runs the engine on a two-commit fixture.

- `core/net/net.rv` parses IP literals and numeric scopes, formats `url.ip` results directly, deduplicates DNS results and sets TCP and UDP limits. `net_host.rv` runs `ToSocketAddrs` on a RustV worker for host names. The deadline includes queueing. A timed-out worker owns its input until resolution finishes. Check `python3 tools/contracts.py stdlib.net` for compressed and IPv4-mapped IPv6 forms and invalid host names. `core/net/net_lifetime.rv` shares a `task.Slot` and cancellation token across aliases. Only the first close drops the persistent reference and signals pending operations. `stdlib/modules/net/net_host.rv` owns OS calls. `socket_io.rv` polls one operation on a borrowed buffer. `net_output.rv` retains both slices and the original transport error for `_tcp_output`. Check `make build/host_net_output.rs build/host_net_output_tests.rs` and the module tests under `net::output`. Shared Windows pipes, WebSockets and upgraded streams keep a mutex only for the current poll. A reader waiting for a reply must leave the writer free. TLS upgrades join the retired halves without another connection. The TDS handshake reuses `_tcp_fill` for exact header and payload reads and `_tcp_output` for complete writes. Do not read into the following packet. The optional HTTP client uses `http_listener::read_block` to reach the same primitive. Drop the WebSocket reservation before retrying a cancelled read. Check `stdlib.websocket_io` for upgrade read ordering and `tests/programs/runtime/adapters/net_websocket_tests.rv` for coalesced headers and frames. Check `tests/programs/runtime/modules/socket_io.rv` and `make build/socket_io.rs`. Use one deadline and one lock for both parts of a framed read. Decode the length in RustV before committing the prefix. A failed or timed-out write closes the shared handle. Run `python3 tests/library/net.py` for short reads, mixed raw and framed I/O and loopback peers. `python3 tools/contracts.py stdlib.net_lifetime stdlib.net stdlib.websocket` covers the public RustV socket calls.

- `stdlib/modules/net/net_host.rv`, `tls_client.rv` and `tls_identity.rv` are native RustV. Lower them with `build/rustv0 project lower` into the SDK build directory before compiling the module adapters. Portable and native Gitbox builds need the importer beside the seed at this step. `make check-bootstrap` compares the emitted modules. The Test Lab driver in `tools/contract_coverage.py` attributes body probes by implementation and function name. Native lowering does not emit line or decision sites. Use `python3 tools/contracts.py stdlib.net stdlib.net_tls stdlib.https --stage 2 --sdk-coverage` for direct TLS, client certificates and PRELOGIN.

- `core/net/web_roots.rv` reads the bundled TCP and WSS anchors. Use
  `python3 tools/web_roots.py --check path/to/webpki-roots-1.0.12.crate`
  to reproduce the data and license from the pinned archive. For an update,
  review the new source, pin its name and digest in the tool and run without
  `--check`. Review every field, including name constraints, before changing
  the fingerprints in `tests/sdk/vendor_sources.py` and the counts in
  `tests/contracts/stdlib/tls_io.rv`. The little-endian table starts with a
  16-bit record count. Each record has three 16-bit lengths followed by the
  subject, subject public key info and optional constraints in that order.
  The original CDLA notice ships in SDKs and application bundles. A custom
  CA still replaces the whole table.
- The SDK no longer resolves `rustls-platform-verifier`. Full and portable
  HTTP builds request the same libraries. For wasm32, the connector
  selects the same Mozilla anchors as `tls_client.web_roots`. This is a
  trust selection only and adds no browser HTTP capability. Other unknown
  platforms fail closed. Check all workspace pins with
  `python3 tests/sdk/vendor_sources.py` before removing archives. Some JNI
  and Windows dependencies remain in independent workspace locks.
- For HTTPS on Unix file stores, `core/net/trust_paths.rv` selects the bundle
  and directories, tracks file identities and deduplicates the DER records.
  `stdlib/modules/net/tls_client.rv` supplies native paths and RustV PEM
  decoding. Never mix local overrides with default or embedded roots.
  Check
  `python3 tools/contracts.py stdlib.tls_io --stage 2` and the installed
  component with `tests/sdk/http_component.py`. The offline graph checks
  in `tests/sdk/vendor_sources.py` cover Linux, BSD and the native backends.

- Apple HTTPS uses `core/http/trust_peer.rv` and `http_verifier.rv` to pass
  each ordered chain, name, time and stapled status to `http_apple.rv`.
  Security.framework decides server trust and RustV checks both handshake
  signature versions. `python3 tools/contracts.py stdlib.platform_verifier`
  runs both versions over memory with a one-run identity. Scripted framework
  calls record their arguments, ownership and failure paths. The macOS SDK
  job checks rejection of the local issuer without changing a keychain.
- Windows HTTPS uses the same peer evidence and RustV handshake checks.
  `http_windows.rv` gives Crypt32 a memory store and requests server
  authentication, leaf revocation and the SSL policy with a server name.
  A successful API call must also set the policy error to zero. Drop the
  chain before the leaf and the store. `stdlib.platform_verifier` checks
  ownership on early returns, the FILETIME and the independent status
  fields. `tests/sdk/http_component.py` checks rejection of a local issuer
  when OpenSSL can generate the fixture.
- Android HTTPS keeps [chain policy](../core/http/trust_peer.rv) in RustV.
  [trust.rv](../stdlib/android/trust.rv) passes DER to the default
  X509TrustManager through a bounded JNI frame and Android's per-host
  extension. RustV checks names and signatures. The host registers its VM
  during JNI_OnLoad. Detach only workers attached by the adapter. Run
  `make check-android-http-contracts` for the JVM checks and test a real
  application's configuration on Android separately.
- `core/net/tls_io.rv` orders handshake traffic, reads, writes, flushes and shutdown. `_drive_tls` remembers shutdown across retries. `_tls_transfer` treats blocked plaintext reads as requests for records and blocked socket reads as suspension. Read at most 16 KiB per plaintext transfer. A failed alert write keeps the original record error. A reader polls writes only for a best-effort fatal alert. A reader must leave the write waker alone on a split stream. `stdlib/modules/net/tls_client.rv` connects the socket to [RustV sessions](../stdlib/tls_sessions/README.md). It keeps HTTPS platform trust separate from the bundled roots for WSS. Flush after each complete request or frame, including on a reused connection. Run `python3 tools/contracts.py stdlib.tls_io` and `python3 tests/library/tls_client.py`.

- `core/net/net_socket.rv` controls both WebSocket handshakes, outgoing writes and the shared lifetime on error or close. `core/net/websocket_upgrade.rv` handles headers and `core/net/websocket_frame.rv` chooses how to assemble fragments, reply to control frames and deliver messages. Keep partial headers and incomplete control replies on the socket when a receive times out. `tools/docs_api.py` reads the private codec’s `Decoded` fields as `net.Message` to match the read-only adapter alias. Verify the field list with `python3 tools/standard_signatures.py`. `outgoing` requests a fresh key only for clients. `apply_mask` operates on a single complete frame even in a coalesced read. `dispatch` takes the joined bytes only on the last fragment and validates a close before preparing its reply. The native adapter handles entropy, buffering, deadlines and socket I/O. Keep `python3 tests/library/net.py` passing for both roles.

- HMAC-SHA256 and HKDF-SHA256 share the RustV SHA-256 implementation on native and web targets. Native `hash.equal` and complete HMAC tag checks share `CRYPTO_memcmp` via `stdlib/modules/hash/hash_compare.rv` and `crypto_keys.rv`. WebAssembly uses `_browser_words` in `core/hash/hash_equal.rv`. Compare lengths first, then combine every complete word and tail byte. The adapter passes `std::hint::black_box` as an optimization hint. Neither it nor WebAssembly promises constant-time execution. `stdlib.web_auth` counts the updates at each differing byte and exercises the production entry point. Run `python3 tools/contracts.py stdlib.web_auth --stage 2 --sdk-coverage`. The fixture re-emits `hash.rs`, so `tools/contract_adapters.py` instruments just the two browser helpers there and records them as `source_only`. Check `tests/programs/formats/byte_comparison.rv` through `tests/sdk/language_programs.py`. `core/crypto/crypto.rv` validates request sizes and builds the public results. Its private signing record shares a provider key and the corresponding public bytes. `core/crypto/encoding_aes.rv` supplies the same authenticated open to both modules. Keep the synchronous vault path in `stdlib/modules/hash/crypto.rv` on the lock owner's worker. Run `python3 tools/contracts.py stdlib.crypto --stage 2` and `build/rustv2 run tests/programs/formats/crypto.rv`. See [the library notes](library.md).

- `core/hash/hash.rv`, `core/hash/blake3.rv`, `core/hash/blake3_compress.rv` and `core/hash/blake3_files.rv` handle BLAKE3, including key derivation, output seeking and parallel subtrees. `stdlib/modules/hash/hash_files.rv` hosts file and thread operations. `hash.equal` uses the same backend as HMAC verification. Run `make build/hash.rs` and `python3 tools/contracts.py stdlib.hash --stage 2` after rebuilding the SDK.

When adapting a flat list to a second generated runtime, use
`RvList::from_shared(list.into_shared())` for identical element types.
This keeps reads constant-space even when the caller retains its list.
See `stdlib/modules/bytes/byte_search.rv` and `tests/sdk/shared_sync.py`.

- `core/document/document.rv` verifies signatures and selects a fixed converter argument list inside the sandbox. Probe both isolation tools before the converters. Preserve the profile order and the 12-character inventory prefix so existing cache keys remain usable. Keep the 1,024-byte PDF and 16,384-byte FictionBook probes bounded. `_conversion_wait` checks for a completed exit before the deadline, bounds each delay and distinguishes an already reaped exit from a child that needs cleanup. The worker in `stdlib/modules/document/document.rv` mounts the source read-only, caps resources and reads one extra byte through the RustV collector before UTF-8 decoding. Run `python3 tests/stages/engine_calls.py` with its local test double. Run `python3 tools/contracts.py stdlib.document --stage 2` without external engines.

- `core/desktop/desktop.rv` validates numbered devices and builds the display launch settings before any device is mounted. It also checks event boundaries and authorizes publication of successful PNG captures. Keep the owner-only directory lock, stale socket checks and staged write in `stdlib/modules/desktop/desktop.rv`. Run `python3 tools/contracts.py stdlib.desktop stdlib.system --stage 2` for the protocol and `python3 tests/stages/engine_calls.py` for the Linux worker, using a private substitute for the engine loader.

- `core/env/env.rv` validates variable names before querying the OS, converts the returned native path with `path_text` for `env.get` and widens the native process ID. Keep the platform tag tied to the target, especially during cross compilation. Only Windows accepts hidden drive names. Linux and macOS read `TMPDIR` as a native path before querying the platform default. `tests/programs/storage/native_paths.rv` compares raw, empty and missing overrides in isolated children. Never use a lossy conversion for `env.path`. The native and portable builders must both generate `env.rs`. Run `python3 tests/compiler/generated_sources.py` to check the module lists, `python3 tools/contracts.py stdlib.env` and the child-process cases in `tests/programs/storage/native_paths.rv`.

- `core/system/system.rv` checks clipboard writes and notifications, chooses helpers and validates clipboard bytes with `encoding.text`. Only missing Linux executables permit fallback. Decode on the worker before waiting so a full pipe cannot block failure cleanup. `core/desktop/desktop_messages.rv` encodes display updates, checks readiness and prepares notification text. The host owns process I/O, timeouts and the bounded clipboard read. Run `python3 tests/stages/desktop_actions.py` with the built SDK.

- `core/error/error.rv` owns the portable details of a structured error, source locations, result conversion and chain formatting. `core/runtime/error_context.rv` adds lazy `with_context` for both callback modes. The compiler provides `here` and `trace` locations. The host retains the original system failure and shared handles. Run `python3 tools/contracts.py stdlib.error --measure-stdlib` and `python3 tests/stages/structured_errors.py`.

- `core/text/text.rv` handles scalar edits, windows, text cleanup, number conversion and searches. `_trim` walks only the requested edges with `_read_point` from `text_segments.rv`. Input is valid UTF-8 so walking back over continuation bytes always finds a lead byte. The formatter calls `trim_end` for every output line. Run `python3 tools/contracts.py stdlib.text --stage 2`. `core/text/text_case.rv` handles Unicode 18 classification, default case mappings and identifier words. `core/text/text_storage.rv` manages shared ranges and builder snapshots. `text.byte_len` remains the raw string length primitive. Run `python3 tests/stages/text_storage.py` for backing pointer and UTF-16 checks. `core/text/text_views.rv` searches, trims, splits and joins shared ranges. `core/text/text_decimal.rv` shares the parser in `core/text/decimal_parse.rv` and shortest digits in `core/text/decimal_shortest.rv` with typed CSV. The parser keeps up to 19 significant digits in a single word. Short inputs and output digits use normalized powers of ten with exact fallback at uncertain rounding boundaries. Fixed and scientific fields use exact integer arithmetic. Run `python3 tests/stages/decimal_text.py` to compare both precisions against native conversions. `core/text/text_ranges.rv` validates byte slices, handles prefix and suffix comparisons and formats diagnostic escapes. The host supplies allocation and printability. `core/text/text_segments.rv` owns lazy UTF-8 steps, line endings, whitespace and split positions. `stdlib/modules/text/text_segments.rv` keeps one byte offset per traversal and copies only yielded fields. Check whole-string and per-scalar behavior with `tests/programs/text/text_segments.rv` and `tests/library/unicode_conformance.py`.

- `core/math/math.rv` defines the public scalar functions including bit permutations, bit counts, signed word conversion, integer overflow policies, Euclidean division, shifts, rotations, rounding and extrema. `core/text/math_text.rv` defines `fixed64` through the shared decimal formatter. The native SDK, embedded and web builds share the same arithmetic, including full-width multiply and divide. `core/math/elementary.rv` computes square roots, two-dimensional distances, logarithms, exponentials and hyperbolic sines. `core/math/angles.rv` computes trigonometric functions and their inverses. `_power_log` keeps the residual when multiplying a logarithm by a large exponent. RustV checks `clamp64` and selects the result. RustV expresses integer and floating-point bit reinterpretation with `bit_cast`. The host raises the invalid bounds error. See [scalar math](library.md#scalar-math).

- `core/storage/storage.rv` and `core/runtime/storage_list.rv` implement all nine named storage functions. `tests/compiler/stdlib_sources.py` checks their names, including `storage.replace_versioned`, against the public RustV definitions. Use the same RustV rules on native and web targets. The Rust adapter holds the lock across the operation and publishes only validated replacements. Storage no longer needs the `serde_json` feature `raw_value`. The full SDK keeps that feature for native Rust hosts. `tools/build_std.py` uses it to select the target library from Cargo artifacts. Exercise it with `python3 tests/sdk/lantern_host.py build/lantern-local`. See [save transactions](library.md#saves-and-desktop-integration).
- `core/json/json.rv` implements numeric range checks and decimal formatting. `core/json/json_path.rv` shares the strict pointer parser and builds typed diagnostics. Raw fragments and incremental cursor state live in `core/json/json_scan.rv`, `core/json/json_raw.rv` and `core/json/json_stream.rv`. `core/json/json_typed.rv` shares this scanner with native Serde visitors through `stdlib/modules/json/input.rv`. WebAssembly and base portable records use `core/json/json_binding.rv` and `core/json/json_groups.rv`. Each child returns an offset in the current page. After a nested read the parent resumes on that page before interpreting the offset. `test_binding_pages` in `tests/contracts/stdlib/state_files.rv` exercises split keys, ignored subtrees and trailing input. `stdlib/modules/json/record_pages.rv` connects the worker to this reader and emits bounded output through the same field visitor as ordinary direct records. Check `test_json_snapshot_groups` in `tests/contracts/stdlib/json_roundtrip.rv` in both modes. `make check-direct-sdk` selects `rustv_modules/full` explicitly for Gitbox storage too, so a workspace dependency cannot turn the Serde visitors back on. `compiler/records.rv` emits their field callbacks and immutable layouts. The browser, console and playground lockfiles exclude Serde. Run `python3 tests/library/json_snapshots.py` and `node tests/browser/typed_json.cjs build` to check them. `tree.rv` binds selected subtrees without creating an intermediate Serde JSON tree. `core/json/json_snapshot.rv` covers the last two of 45 public calls. Snapshot compression, streaming Serde conversions and file handles still use native libraries. The SDK no longer depends on `serde_path_to_error`. `core/json/json_encode.rv` converts ordered records to dynamic values and writes direct records, sorted indented records and JSON lines. The RustV value model in `core/json/json_value.rv` supports scalar reads and persistent lists and maps. `core/json/json_parse.rv`, `core/json/json_numbers.rv` and `core/json/json_access.rv` parse complete and streamed values, navigate, edit and redact them. `core/json/json_compact.rv` formats dynamic values directly and measures SQLite snapshot rows without allocating their full output. Neither SQLite package needs `serde_json` directly. `core/json/json_records.rv` handles typed stream retries and JSON Lines. Rust still borrows places for optimized calls, captures record fields and drives Serde decoding for typed records. See [typed JSON](library.md#typed-json-and-streaming).

- `core/fs/fs_read.rv` drives streaming digests with bounded reads. `none()` retries an interruption and `some(0)` ends the stream. Keep the little-endian scoped stamp format compatible with `tests/stages/digests.py`. Run `python3 tests/stages/digests.py` to check both algorithms and the platform-specific metadata layout.

- `core/fs/fs_write.rv` verifies a newly reserved workspace against its live handle before returning it or starting a tree copy. `core/fs/file_identity.rv` owns the exclusive-create loop, random suffix formatting and cleanup decision. The write module also checks the descriptor type before requesting a file or directory lock. The host opens once and both steps refer to that handle. Keep the Linux no-follow flags and non-truncating file open in `stdlib/modules/fs/fs_write.rv`. Run `python3 tools/contracts.py stdlib.fs_policy stdlib.fs` for failure ordering, release and reacquisition.

- `core/fs/watch_queue.rv` owns the bounded notification queue for every watcher backend. Move the two stacks through the synchronous RustV calls under the same mutex so pending edits need no deep copy. `stdlib/modules/fs/watch_events.rv` wakes another waiter only when a single-event read leaves work. Check both consumption modes with `python3 tools/contracts.py stdlib.watch_queue`. `tests/programs/storage/watch_events.rv` also checks the native stream and the portable snapshot backend.

- `core/fs/fs_lexical.rv` reads native units through a bounded callback. Return offsets into the original spelling. Only `display` and `to_text` decode names. Both use the shared byte decoder on Unix and `_wide_point` for Windows wide names. Run `python3 tools/contracts.py stdlib.fs_lexical stdlib.hash --stage 2` together. A bare callback named `read` would resolve to `hash_files.rv`'s declaration in that batch. `relative_to` compares components, whereas `os_equal` compares raw units. An empty prefix leaves even a leading dot unchanged. For joins, distinguish bare drives, rooted children without a drive, replacement prefixes and verbatim Windows paths. `append_os` keeps even an absolute suffix literal. `tests/programs/storage/native_paths.rv` compares the actual native spellings with the platform library, including raw OS names. `stdlib/modules/fs/fs_lexical.rv` supplies Unix bytes or Windows wide units, including isolated surrogates, and recognizes platform prefixes. Exercise the offset rules and the public adapters with `python3 tools/contracts.py stdlib.fs_lexical`. Register new fragments in both `mk/library.mk` and `tools/build_portable_sdk.py`.

- `core/fs/fs_paths.rv` retries interrupted read-only lookups. Map missing targets to `false` only for `exists` and leave Windows sharing checks to the OS adapter. Run deletion once even on an interruption. `create_dirs` walks missing ancestors by offsets from `fs_lexical` and retries them from the top down. Treat a collision as success only after confirming the entry is a directory. `tests/contracts/stdlib/fs_policy.rv` injects these failures and `tests/contracts/stdlib/fs.rv` exercises real entries.

- `core/fs/fs_paths.rv` checks relative paths, builds sibling names, classifies entries, masks Unix modes and sorts both directory views. `walk_regular` keeps one native directory cursor and uses a RustV stack for pending folders. Skip keys apply to folder names only. `core/fs/fs_read.rv` checks bounded, scoped and stamped reads and advances the block search. Native workers open handles, check identities and retain OS errors. `core/fs/fs_paths.rv` keeps native paths when sorting entries and classifies links first. `core/fs/fs_write.rv` orders staging, mode selection, stamped removal, publication and directory sync. For `update_text`, compare the old bytes even when the stamp matches. Keep the publication lock through the final verification and rename, outside user callbacks. Keep its temporary directory checks under the same worker lock through the rename or disposal. `core/fs/fs.rv` checks the destination before running a builder and publishes only on success. Use the same bounded copy and source checks for a single file and each file in a tree. Require both descriptor and pathname to match before setting the mode. Check `python3 tests/stages/file_ops.py` and `python3 tools/contracts.py stdlib.fs_policy stdlib.filesystem`. `core/fs/fs.rv` selects watch roots. On Linux and Android, `core/fs/inotify.rv` tracks recursive directories and classifies kernel events. `stdlib/modules/fs/watch_linux.rv` owns descriptors, directory reads and thread lifetime. On Windows, `core/fs/watch_windows.rv` decodes names and pairs renames. `stdlib/modules/fs/watch_windows.rv` manages the completion port and directory handles. On macOS, `core/fs/fsevents.rv` filters event paths and maps combined changes. `stdlib/modules/fs/watch_apple.rv` owns the FSEvents stream. On other targets, `core/fs/watch_snapshot.rv` walks and compares metadata. `watch_bsd.rs` wakes it on vnode changes. The SDK retired `notify` and 30 other archives. `python3 tests/sdk/vendor_sources.py` checks target-specific resolution before `make compiler` checks the actual artifacts. See [file notifications](library.md#file-notifications).

- `core/regex/regex_*.rv` implements all 11 regex calls. Its private `_git_pattern` mode reads individual bytes, treats bracket operators literally and allows `$` before a final LF. Public UTF-8 and byte modes retain their existing rules. Only private patterns with lookaround, capture references, atomic groups or possessive counts use the bounded stack in `core/regex/regex_git.rv`. Each assertion isolates its alternatives and each nullable loop saves its entry offset. Match limits propagate to `git_regexp_search` as errors. Compare captures with `python3 tests/library/git_http.py` and run `python3 tests/library/git_updates.py` for real revision searches. Check raw input, quoting and capture slots with `python3 tools/contracts.py stdlib.regex_budget --stage 2`. `stdlib/modules/regex/replace.rv` lends the RustV record loop two callbacks under the native stream locks. Call the synchronous I/O helpers on these borrowed buffers. Re-entering the public worker could lock the same handle twice. Check byte delimiters, split matches and unterminated records with `python3 tests/library/streams.py`. The SDK and playground no longer resolve `regex`. Removing the audio build dependencies retired `bindgen` and the remaining regex archives. See [regular expressions](library.md#regular-expressions).

- `core/compression/zip_writer.rv` and `core/compression/zip_reader.rv` share `core/compression/zip_layout.rv`, RustV CRC and DEFLATE kernels and the `stdlib/packages/zip_writer/member.rv` buffer adapter. The SDK and importer no longer select `zip` or `flate2`. In `tests/sdk/zip_writer.py` patch both filename fields after creating malformed paths. Windows Python normalizes backslashes during ZIP creation. The [library importer](projects.md#offline-library-zips) shares the SHA-256 kernel with the SDK for archives, lockfiles and native translations. The independent portable Rust seed retains `sha2`. See [ZIP records](library.md#zip-output).

- `core/compression/inflate.rv` shares Huffman and stored-block decoding with `inflate_prefix`. The prefix operation can end inside a match. Use it only for metadata queries. It cannot certify the payload, checksum or input position. Full reads keep the original limit, validation and sizing behavior. Compare all block forms with `python3 tests/library/compression.py`.
- `stdlib/packages/gzip` uses RustV DEFLATE, gzip framing and CRC through `stdlib/modules/compression/gzip_memory.rv`. Its only Cargo dependency is the SDK runtime. `core/compression/codec_buffers.rv` controls the shared retry and error rules. Keep the initial 64 KiB cap, a single exact retry for DEFLATE, growth from decoded blocks for Zstandard and the prefix-only query for Snappy. Build `codec_buffers.rs` for a gzip-only SDK too. Compare `python3 tools/contracts.py stdlib.codec_buffers stdlib.compression --stage 2` with `python3 tests/library/compression.py`. The raster module reads SVGZ through the same RustV decoder on every target. Invalid distances fail at the first invalid reference, which can precede the old checksum error. The graphics engine lock still selects `flate2`. See [gzip](library.md#gzip) for the reader bounds and compatibility checks.

- `core/archive/archive.rv` replaces `tar` and defines all five archive operations. `stdlib/modules/archive/adapter.rv` owns the file and commits the finished stream. Compare decompressed records and failed writes with `python3 tests/stages/archive_writer.py` and repository snapshots with `python3 tests/gitbox/gitbox.py build/gitbox`.

- `core/compression/zstd_frame.rv` drives the bounded [Zstandard](https://www.rfc-editor.org/rfc/rfc8878.html) reader for JSON snapshots. The `core/compression/zstd_*.rv` kernels own history, sequence tables, compressed literals, checksums and the archive and snapshot writer. `stdlib/zstd/stream.rv` supplies I/O and storage. Build `block_io.rs` from `core/io/io_prefix.rv` separately. The slice interface exports only codec entries and value records. The decoder passes `boundary` to `_fill_input` so a missing next frame ends the stream and a partial frame still fails. Skip payloads by reading a bounded prefix at a time. `core/compression/zstd_pages.rv` adds sized frames for Parquet and lends the output buffer as history. `stdlib/zstd/` supplies a private buffer adapter to Parquet and the full SDK. Both use direct local dependencies. The Rust consumer in `ports/gitbox/compat/` delegates storage to the same worker. Verify the SDK graph with `python3 tests/sdk/vendor_sources.py`. Run `make check-codecs` with the `zstd` command installed for independent exchange tests.

- `core/compression/snappy.rv` handles raw [Snappy blocks](https://github.com/google/snappy/blob/main/format_description.txt) for Parquet. `stdlib/snap/` lends slices to the generated encoder and decoder. Accept four-byte offsets and overlapping copies even though the writer limits its search to 65535 bytes. The encoder falls back to a literal if a match would expand the page. Run `make check-codecs` to build both adapters and the native RustV tests without a complete SDK.

- `core/xml/xml.rv` replaces `quick-xml` for text and file inputs. The private native runtime in `core/native/native_core.rv` exports byte operations to the cursor. Keep the named fill callback in `_step` and the direct reader assignment in `elements` so the compiler transfers the open-tag stack. See [XML events](library.md#xml-events) and run `python3 tests/stages/xml_stream.py`.

- All 30 Unicode functions have RustV bodies in `core/unicode/unicode.rv` and `core/unicode/unicode_*.rv`. The stdlib no longer imports `unicode-normalization`, `unicode-segmentation` or `unicode-width`. The CLI uses the same width code in the browser. CSV counts individual scalars via `core/bytes/utf8_decode.rv` and `core/unicode/unicode_width.rv`. `stdlib/modules/unicode/adapter.rv` passes shared storage to the generated module and adapts the RustV cluster reader to `RvSequence`. See [Unicode boundaries](library.md#unicode-boundaries) for table regeneration and conformance checks.

- `core/cli/cli.rv` and its `core/cli/cli_*.rv` helpers build and validate commands, generate completions and manual pages and read parsed values. The [argument parser](library.md#command-definitions) is also RustV. Native calls handle terminal dimensions, process I/O and non-Unicode arguments.
- `core/raster/raster.rv` implements grayscale, threshold, inversion, tint, clipped source-over compositing, pixelation, sliding box blur, cropping, flips and rotations. `core/raster/raster_resize.rv` implements all five resize filters and thumbnails. `core/raster/raster_format.rv` selects decoders and encoders and bounds SVG input. All 16 raster operations have RustV source. `stdlib/modules/raster/filters.rv` supplies borrowed pixels on the worker. `core/raster/raster_qoi.rv` replaces the QOI crate across all three builds. `core/raster/raster_png*.rv` shares the SDK DEFLATE sources. The web and playground manifests no longer depend on `image`. The shared RustV codecs also handle farbfeld, TGA, Netpbm, DDS, Radiance HDR, Windows icons, GIF, JPEG, TIFF and WebP. OpenEXR is shared across targets. AVIF encoding uses RustV. All supported bitmap formats share their codec across targets. `core/raster/svg/raster_svg*.rv` renders SVG and SVGZ across targets. The SDK no longer needs `resvg`, `usvg`, `tiny-skia` or the remaining `png` decoder. The graphics lock keeps `byteorder-lite` and `quick-error`. Run `python3 tests/stages/raster_filters.py`.
- RustV creates, renders, detects and decodes normal QR symbols at all 40 versions and four correction levels in `core/qr/qr.rv` and `core/qr/qr_*.rv`. The host supplies access to the SDK image planes and UTF-8 text. See [the QR notes](library.md#identifier-and-qr-dependencies).
- `core/docopt/docopt.rv` reads usage text, matches arguments and implements all six lookups and parsing calls. The [parser notes](library.md#usage-patterns) cover alias resolution, ordering and capture storage. The Rust adapter only constructs a read-only `cli.Diagnostic`.
- `core/seq/seq.rv` supplies all 56 list operations for native and synchronous programs, compiled WebAssembly and the playground. The [sequence notes](library.md#ordered-sequence-callbacks) cover the allocation boundary, key order, snapshots and tests.
- Native, synchronous and web targets share all 60 `option` and `result` operations with the browser interpreter. The 29 former host calls gained explicit type parameters. Check [optional and fallible values](library.md#optional-and-fallible-values) for error ordering and tests.

- `core/encoding/encoding.rv` implements hexadecimal text, strict padded Base64, fixed-width unsigned fields and bounded UTF-16 decoding. Validate the offset before subtracting it from the buffer length. Check the UTF-8 byte limit before appending each scalar. The tests cover both byte orders and every Unicode scalar. Decoders index full 256-byte tables by UTF-8 byte and fill a sized byte buffer directly. Only complete groups before the last quartet take the Base64 fast path. Preserve invalid symbol offsets, padding priority and the final unused bits check with `python3 tools/contracts.py stdlib.encoding --stage 2 --cases 512`. The native SDK, compiled WebAssembly and playground use that source. The standalone harness in `tests/stages/encoding_core.py` uses a host oracle and a public RustV client. Removing BSON also retired the `hex` binding. The SDK lockfile no longer contains `base64` or `hex`. `core/bytes/utf8_convert.rv` supplies each byte for `encoding.bytes`. The native and compiled web buffer allocator in `stdlib/modules/bytes/byte_storage.rv` collects the exact-size iterator directly into shared storage. `core/bytes/utf8_text.rv` decodes the entire input on the embedded target. Native and compiled web builds copy directly into checked string storage where possible. On failure RustV resumes at the first rejected byte to distinguish invalid sequences from incomplete tails. Keep the shorter embedded diagnostic. `tests/programs/text/byte_oracles.rv` checks every scalar, every two-byte input and the restricted three- and four-byte prefixes.
- `core/url/url.rv` parses and formats numeric IPv4 and IPv6 addresses, including IPv4-mapped addresses. `stdlib/modules/url/adapter.rv` exports the generated type and parser. `core/url/url_address.rv` also supplies the IP algorithms to full URLs. Keep `url.Ip` and `url.Network` read-only in the signature tables. The playground passes nested records through `playground/sdk.js` and `playground/wasm/bridge.rv`. Run `make docs` and `python3 tests/sdk/docs.py` to check record access and membership. CIDR membership compares the prefix of the original address and preserves the distinction between IPv4 and IPv4-mapped IPv6. `python3 tests/stages/synchronous_ip.py` checks every prefix against native 32-bit and 128-bit arithmetic. `tests/programs/runtime/portable_data.rv` passes CIDR text to the Rust host without `ipnet`.
- All eight `url` calls use RustV. `core/url/url_value.rv` and `core/url/url_scope.rv` run on native, web and browser targets. The synchronous subset includes the segment and literal operations. Git and WebSockets consume the new records. `_wire_remote` in `core/git/git_transport.rv` reads the raw authority separately from `std url`. Only bracketed IPv6 literals use the synchronous URL adapter for numeric normalization. Keep agreement on host, port and scheme, recheck each callback and require an explicit root for credential grants. `stdlib/host_url/lib.rv` provides the SDK host URL interface using the same RustV parser. Its local Cargo package `rustv_host_url` emits `liburl` for existing host manifests. The registry `url` package and its IDNA and ICU graph are retired. Project-owned Cargo dependencies still resolve normally. See [Networking](library.md#networking).
- `core/stats/table_summary.rv` replaces `streaming-stats` in native table summaries. The Rust host retains file and worker handles. Keep the floating-point operation order for row updates and batch merges. The two SDK builders generate a synchronous module. The first removal of an entire vendored archive reduced the mirror to 603 versions and the standard library to 93 direct names and 541 external versions. Test old checkout upgrades and clean offline builds with `python3 tests/sdk/vendor_sources.py`.
- `core/csv/csv.rv` owns dialect defaults, text rows and elastic tab stops. `core/csv/csv_output.rv` implements quoting and width checks for memory and file writers. `stdlib/modules/csv/stream.rv` uses `write_span` and `flush_stream` for both records and index words. `tests/contracts/stdlib/csv_records.rv` checks the resulting big-endian offsets across the buffer boundary. Typed records pass numeric fields to RustV, including the decimal formatter in `core/csv/csv_float.rv`. `core/csv/csv_input.rv` parses binary fields and text for all three targets. The SDK and browser builds no longer link `csv` or `csv-core`. `core/csv/csv_columns.rv` resolves headers and builds typed lists. `core/text/decimal_parse.rv` parses numbers. `core/csv/csv_output.rv` writes raw and typed rows directly into shared output blocks. Run `python3 tools/contracts.py stdlib.csv --stage 2` to exercise block boundaries. The host lends the codec the generated schema, fields and constructor. See [CSV](library.md#typed-csv) for target coverage. Run `python3 tests/stages/csv_tabs.py` for variable row widths, arbitrary bytes and the 64 MiB boundary. A row missing a tab ends that column's run. A trailing tab without a newline has no following cell. The shared `format.rv` adapter supplies space-filled storage and Unicode scalar widths, with byte counts for invalid UTF-8. The playground supplies its smaller output bound to `_align_tabs` before allocation. Check with `tests/browser/docs_worker.cjs`.
- `core/csv/csv_index.rv` validates timestamps, lengths and offsets. File indexes use the csv-index disk format. Memory indexes use shared lists of scanner offsets. `core/csv/csv_cursor.rv` manages buffered reads, schema selection, header replay, batch errors, skipping and lookup sizes. `stream.rv` holds the stream lock and supplies blocks and record type identity. `core/csv/csv_file.rv` selects file or standard input, implements the text reader and stages writers and indexes. All 31 CSV operations have RustV sources. The host still adapts files, streams and record types. `core/csv/csv_output.rv` chooses when to emit headers and applies the schema and width rules under the native output lock. `stream.rv` transfers shared field storage and compares native record types. `stream.rv` supplies the sign and duration of modification times from the Unix epoch. RustV compares them at filesystem precision. Check stale, equal and pre-epoch times with `python3 tests/stages/csv_index.py`. The native SDK embeds one shared synchronous runtime in `crate::native_core::rustv` with `--export-runtime` on the table summaries. New native-only modules use `--use-runtime` in both builders and the stage comparison in `make check-bootstrap`.
- `core/random/random_draw.rv` and `core/random/seeded.rv` implement indexed SplitMix64, bounded draws, partial shuffles and lattice noise. Keep full-width products, retry counters and the 24-bit conversion to preserve 0.0.9 replay. `core/random/random.rv` copies only the selected values from the original generic list. Native and browser builds use `core/random/random_host.rv` for the index list. Embedded programs compile all three implementation files together through `bootstrap/synchronous.rs`. Check the native and standalone programs with `python3 tests/stages/seeded.py`, typed calls with `python3 tests/stages/standard_calls.py` and the browser with `python3 tests/sdk/docs.py`.
- `core/random/random_native.rv` checks native bounds and byte counts, decodes words, rejects incomplete ranges and prepares HC-128 keys. `core/random/random_stream.rv` owns the cursor, table generation, refill timing, rejected draws and next index. `tests/contracts/stdlib/random.rv` injects candidate reads to check the last draw and retries across several blocks. Run `python3 tools/contracts.py stdlib.random --stage 2`. Preserve little-endian seed encoding in `core/binary/binary.rv`, the two-word order and the exact rejection rule. `stdlib/modules/random/random_stream.rv` keeps a single lock through retries. `stdlib/modules/random/entropy.rv` supplies OS bytes for these calls and palette seeds. Run `python3 tests/stages/seeded.py` for 0.0.9 vectors, table transitions and the 16 MiB boundary. Installed SDK tests run it too. The SDK and `stdlib/vendor/graphics.lock` no longer depend on `rand_hc`, `rand` or `byteorder`.
- `make standalone-sdk` links `rustv_std` with `standalone-runtime`, `rustv_modules` from `stdlib/modules/standalone.rv` and the local `rustv_sys` and `rustv_temp` adapters. The shared feature takes precedence if both are requested. `compiler/entrypoints.rv` returns its scheduler decision with the header. `bootstrap/compiler.rs` applies the installed command profile before checking source. Header selection still rejects unsupported host imports. Keep the manifest in `mk/standalone.mk` aligned with both selection paths. `encoding_values.rs` supplies conversions and digest blocks used by file stamps and Windows pipe names. `encoding.rv` also exports digests in the command kit. Its authenticated decryption operation and TLS stay outside the kit. Use the shared OS entropy source for WebSocket opening keys and masks. Reject secure WebSocket URLs in `rv_ws_open` before resolution. The provider list lives in `bootstrap/standalone.api`. The command SDK lowers `http_command.rs` from the shared server, store and scheduler. Only `http.rs` includes `core/http/http_tls.rv`. Reject secure targets in `Incoming::start` before consulting the pool. Recheck the scheme in `Peer::connect` before resolution. This also covers a change of target on a redirect. `tools/project/{files,keys}.rv` validate UTF-8 before decoding so the settings editor and MCP can run in either kit. The local test clock reuses the native queue, timer policy and case recorder. Use `make check-standalone-sdk`, `python3 tests/stages/task_deadlines.py build/standalone-sdk/rustv` and `python3 tools/contracts.py compiler.entrypoints stdlib.blocking_dispatch stdlib.timer_dispatch`.
- `_replay_turn` in `core/runtime/ready_tasks.rv` drains the FIFO before an idle clock advance. `stdlib/modules/task/task_replay.rv` keeps only weak queue references in children and worker reservations. A worker future holds the clock until it returns or is dropped. Run `python3 tools/contracts.py stdlib.ready_tasks stdlib.clock_virtual stdlib.serial_dispatch stdlib.replay_dispatch` and `python3 tests/stages/task_deadlines.py` in both SDKs.
- `rustv_std::block_on_native` selects the RustV scheduler for a borrowed future inside the shared SDK. It preserves the calling thread and routes child notifications and file operations to RustV workers. Use a paused test case for cancellation before the first poll. `cargo test --offline --locked --config build/vendor.toml --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p rustv_modules --lib` runs the module checks after SDK generation with the usual build environment. The optional `portable-data` feature also tests embedding in a foreign single-thread runtime.
- Test `task_clock` and HTTP idle expiry on the RustV clock. `tests/programs/runtime/executor/blocking.rv` and `timers.rv` exercise a paused embedding host and are the only users of Tokio `test-util`. Keep it in `rustv_std` development dependencies. The default SDK, direct-record build, portable base kit and ordinary HTTP component omit Tokio. `rustv_modules/host-runtime` enables `rustv_std/shared-runtime` for Rust hosts including `portable-data`. Use `python3 tests/sdk/vendor_sources.py` to check each target.
- `core/runtime/ready_tasks.rv` owns notification, cancellation and resubmission decisions. Move the future out of `stdlib/modules/task/task_children.rv`'s lock for each poll. A wake during a poll queues exactly one later turn. Its `task_budget.rv` adapter binds `_turn_admit` to the current poll. Always restore the outer allowance on a nested return, unwinding or a pending wait. Hosted tasks keep their cooperative budget and virtual clock. Exercise `tests/programs/runtime/executor/budget.rv` and `python3 tools/contracts.py --cases 660 stdlib.ready_tasks`. Parent cancellation discards queued work immediately and leaves running futures with their worker until the poll returns. The signal references its task weakly. `Job<T>` carries a single result or `JobError` and cancels on drop. Use `launch_service` only for listeners with an independent stop signal and a bounded drain. The final `local_http` handle drops the stop sender. Its service keeps running while accepted connections finish. Check `tests/programs/runtime/executor/children.rv` and `make check-local-http-package`. A cancelling job passes through `Releasing` while destructors run. `task_set.rv` snapshots abort handles before `task_jobs.rv` unlocks the group so cleanup can reenter without affecting later submissions. The executor regressions live in `tests/programs/runtime/tasks/task_jobs.rv` and `tests/programs/runtime/executor/children.rv`. Run `python3 tools/contracts.py stdlib.ready_tasks stdlib.serial_dispatch` and `python3 tests/stages/runtime_selection.py`.
- `core/runtime/timer_queue.rv` orders shared sleeps, cancellation and I/O deadlines by the original instant and registration number. Transfer the queue by value under the native lock. Both clock drivers call `_timer_register`. A missing poll is overflow, a missing id is a stale ticket. Replacing a waker keeps its number even when the queue cannot issue new ones. `python3 tests/stages/queue_storage.py` counts copies during a reverse-order refresh. Drop old handles and wake tasks outside the lock. `stdlib/modules/task/task_timers.rv` keeps foreign and paused runtimes on their own clocks. Check `python3 tools/contracts.py stdlib.timer_queue stdlib.timer_dispatch stdlib.clock_virtual --stage 2` and the timer tests in `tests/programs/runtime/executor/timers.rv`.
- `core/runtime/blocking_jobs.rv` chooses thread limits and hands off queued operations. `stdlib/modules/task/task_blocking.rv` reserves shared slots before launch and retires them under the queue lock. Release that lock before calling a waker or dropping user data. Standalone programs use the caller directly. On the shared executor the SDK starts OS threads as needed. Retain the executor context on each worker. Count a parked thread as available only if there are fewer queued jobs than parked threads. Recheck for work after every timeout. Closing the last pool owner wakes all parked threads and drains accepted work. A foreign runtime or a paused clock keeps its own blocking pool and Tokio poll budget. Keep the standalone Rust seed independent. Check `python3 tools/contracts.py stdlib.task_policy stdlib.blocking_dispatch` and the `rustv_std` unit tests in `tests/programs/runtime/executor/blocking.rv` with the SDK environment.
- `core/runtime/task_state.rv` owns the LRU index, coalescing signals and slot revisions. Revision zero never reads the payload. Read and publish under the mutex, then release any replaced value after unlocking. Keep the Rust host type `ReadSlot<T>` independent of the generated `Clone` bound. `tests/programs/concurrency/task_pool.rv` checks non-cloneable payloads. `core/runtime/task_schedule.rv` defines the shared worker count, worker identity, inbox capacity, initial selection position, scope admission, failure handling and retry steps. Run `python3 tools/contracts.py stdlib.task_policy` for the scheduler decisions. Check `fork` before waiting and again while holding the queue and scope locks. Only the second result updates the pending count.

- `task_schedule.rv` creates each cancellation node with a fresh local bit. A child retains its parent and inherits the earliest representable absolute deadline. Check it before walking the token lineage and publish a stop once even if two callers race. `core/task/task.rv` selects a single poll for zero and a clock timer for positive budgets. Timed waits poll work first. Lift the cooperative budget only for the bounded zero-duration SDK probe. The callback in `task.timeout` can contain arbitrary loops and must remain budgeted. A zero cancellation wait checks the token directly. Cancellable waits poll the token first, leaving ready messages untouched. Only a presence flag crosses into RustV. Keep channel values in the caller so timed reads of a native payload need no `Clone` bound. Empty selections skip registration. `timed` and `until` in `stdlib/modules/task/task_channels.rv` hold both futures in the caller and use those decisions across channel, group, pool, callback, socket and HTTP waits. The optional HTTP client calls the same hidden `until` helper from the kit. Keep `tokio/macros` limited to `portable-data` for Rust hosts. The HTTP component links the kit’s Tokio runtime. Run `python3 tests/sdk/sdk_package_list.py` to check both feature sets. `task_schedule.rv` counts jobs from successful spawn to removal, including queued successes, cancellations and failures. Keep the count and `Jobs` set from `stdlib/modules/task/task_set.rv` behind one lock in `stdlib/modules/task/task_jobs.rv`. A new submission allows another cancellation pass. `task.next` skips aborted completions and suspends on pending work. `core/task/task.rv` passes through worker errors and keeps an interrupted join distinct from an empty group. `tests/programs/concurrency/task_pool.rv` checks the first poll without sleeps.

- `task.close_pool` rejects a worker closing its own pool and drains every join under one lock. For `select_pair`, poll cancellation and the deadline before rotating the queue order. The worker retains that order and disables closed inputs across wakeups. Check `python3 tests/stages/task_deadlines.py`. Worker identity follows each poll in `stdlib/modules/task/task_worker.rv`. The native SDK no longer resolves `futures-util`. `stdlib/modules/task/task_clock.rv` polls work against the host sleep primitive. Use the SDK timeout functions in native adapters and in the separately linked HTTP component.

- `core/task/task.rv` collects completed jobs, drains failed groups and selects immediate or timed sends. The callback owns the message so sending never requires `Clone`. Validate capacity before allocating a queue. Select `Listen`, `Seal` or `Drain` synchronously under the receiver lock. A buffered read awaits one queue future. Notify a blocked receiver before acquiring its lock to close, then drain the buffered tail. Check `python3 tools/bench_tasks.py --reference PATH_TO_PREVIOUS_DRIVER`. Keep `task.try_receive` nonblocking while another receive holds the lock.

- `core/runtime/task_schedule.rv` decides when to finish, cancel or wait for another attempt. `compiler/call_values.rv` sends named functions to the public adapters in `stdlib/modules/task/task_jobs.rv`. Expand borrowing callbacks at the call site so a submitted future can retain the borrow. Inside the defining module call the worker arm of `__rustv_attempts!` directly. An absolute path back to a macro defined in generated code is rejected by the backend. Exercise both forms with `tests/programs/concurrency/task_jobs.rv` and `tests/programs/concurrency/task_pool.rv`. For a parallel map it fills the available slots, waits for any completion and stops admission at the first failure. Keep the original result indices in `stdlib/modules/task/task_jobs.rv` so slow early jobs do not block later submissions. The host synchronizes access, stores values and polls futures. Run `python3 tools/contracts.py stdlib.task --stage 2` after rebuilding the SDK.
- `core/task/task.rv` defines the one-worker fallback for `task.cpu_count` and bounds the worker count for column summaries. The process affinity and quota come from the Rust host's `std::thread::available_parallelism` primitive. The removed `threadpool` crate was the last consumer of `num_cpus` and `hermit-abi`. Exercise missing counts, oversized requests and the real OS result with `tests/programs/concurrency/task_pool.rv` in `make check-bootstrap`.
- `core/stats/stats_series.rv` computes population moments and rolling windows. Check the completed variance after joining private partials. Median selection uses up to 32 local keys for small inputs. Larger lists need one scan for ordered inputs and up to eight further passes over bytes of the ordered binary64 keys using fixed storage. `tests/contracts/stdlib/stats.rv` compares it to sorted samples and checks signed zeros, overflow and shared snapshots.
- `core/stats/stats_columns.rv` and `core/stats/stats_table.rv` complete the public RustV bodies for `stats`. `core/stats/stats_fields.rv` classifies fields, merges column state and computes the reported values. `core/stats/stats_columns.rv` adds and prints exact two-word sums and rounds them when a real value enters a column. `_Data` stores a row count and a copy-on-write RustV list of lazy cells. Validate every row before locking and remove one slot with `list_replace` before updating its samples and counts. `_merge_cells` combines immutable snapshots in order, including repeated handles. `stdlib/modules/stats/table.rv` supplies the lock, worker scheduling and shared buffers across runtimes. `test_stats_shared_batches` covers mutation of both sides of a snapshot. Check field promotion and snapshot isolation with `python3 tools/contracts.py stdlib.stats stdlib.stats_columns --stage 2`.
- `core/stats/stats_table.rv` schedules `stats.describe` batches and checks outcomes in selection order via `task.map_limit`. The host consumes a private snapshot on the existing blocking executor, leaving the live table reusable. A shared permit held inside the blocking closure limits work across concurrent calls even on cancellation. A bounded batch keeps medians from queuing work for 65,536 columns at once. `tests/programs/formats/csv_stream.rv` covers concurrent snapshots at the 1,024-row threshold and a partial final batch. The SDK has retired `crossbeam-channel`.
- `core/ids/ids.rv` generates NanoIDs with bytes from `random.bytes`. Discard the incomplete final cycle before taking a remainder. Preserve length checks before alphabet checks and reject non-ASCII input before duplicates. Compile `core/ids/ids.rv tests/programs/text/nanoid.rv` together to test every alphabet size with a deterministic callback. `tests/programs/text/identifiers.rv` checks the installed API including the maximum output length.
- `core/ids/ids.rv` also implements the two-word ULID and an increasing sequence backed by `task.Slot`. Advance only the low 80 bits when the clock stalls or moves backwards. Retry after a competing publication. Run `python3 tests/stages/ulid.py` for the byte, text and error oracle. Compile `core/ids/ids.rv tests/programs/text/ulid_step.rv` together for carry and overflow. `tests/programs/text/identifiers.rv` shares a sequence across eight tasks. These two private records have rows with zero public fields in `bootstrap/records.api` so the source checker can reject invalid field reads.
- `core/ids/object_id.rv` stores BSON ObjectIds as unsigned seconds and a big-endian suffix. Only the process-wide slot lives in `stdlib/modules/identifiers/ids.rv`. RustV seeds it on first use and process change, and advances just the low 24 bits. Check malformed byte offsets and odd-length error precedence with `python3 tests/stages/object_id.py`. The same client runs against 0.0.9. The eight workers in `tests/programs/text/identifiers.rv` must issue contiguous counters even across wraparound.
- `core/ids/cuid.rv` formats both CUID generations. `core/ids/cuid_state.rv` uses a process-wide counter for CUID1 and a per-thread counter for CUID2. Initialize the state in RustV once per process or worker, then publish through `task.Slot`. `core/hash/sha3.rv` implements SHA3-512 as specified in [FIPS 202](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.202.pdf). `python3 tests/stages/cuid.py` checks saved text, generated IDs and fixed inputs against Python integers and hashlib, including the single-byte padding case.
- `core/uuid/uuid.rv` implements UUID text, bytes, namespaces and timestamps. Compile it with `core/ids/uuid_native.rv` and `core/ids/uuid_clock.rv` for the process-local clock and random generators. Only a shared slot and the call to the synchronous RustV name digest cross the host adapter. The [RFC 9562 layouts](https://www.rfc-editor.org/rfc/rfc9562.html#section-5) use the existing SHA-1 implementation and a private [RFC 1321](https://www.rfc-editor.org/rfc/rfc1321.html#section-3) digest for UUIDv3 in `core/ids/uuid_digest.rv`. Keep the last-group error length including wrappers for compatibility. Check `python3 tests/stages/uuid_values.py` against current stages or pass the 0.0.9 compiler path. Build `core/ids/uuid_clock.rv tests/programs/text/uuid_clock.rv` together for rollback and rollover. `tests/programs/text/identifiers.rv` exercises shared generation across eight workers.
- For generated standard modules keep non-API helpers prefixed with `_` and re-export the public functions explicitly from the enclosing Rust module. The API extractor in `tools/docs_api.py` skips these helpers. Verify the complete signature tables with `python3 tools/standard_signatures.py`. Update the generation lists in both `mk/library.mk` and `tools/build_portable_sdk.py`.

### SDL calls

The native SDK, compiled worker and Playground use [one set of RustV
adapters](../stdlib/modules/sdl/README.md) with unsafe code forbidden
by each host. `SDL_ADAPTERS` in `mk/library.mk` and
`tools/build_portable_sdk.py` generate `sdl_host_*.rs` via the importer.
`make check-bootstrap` compares all adapters with the stage-two compiler.
The contract runner tracks adapter bodies separately from the portable
policy functions. Check `python3 tools/contracts.py stdlib.sdl --stage 2`.

All 73 public functions in `sdl` have bodies in `core/sdl/sdl_*.rv`.
`build/sdl_api.rs` includes them and the pinned RustV-SDL kernels once.
Keep `SDL_API` in sync with `tools/build_portable_sdk.py`. The separate
`build/sdl_slices.rs` only serves slice and bootstrap tests. Keep the
`sample_count` module to distinguish `sdl.audio_frames` from the mixer's
private helper of the same name.

The host owns image buffers, stream locks and the shared filter.
`core/sdl/sdl_stream.rv` checks capacity before fixed writes. Byte writes
commit a prefix and integer writes require the full width. A failed
audio push preserves the phase and tail in `core/sdl/sdl_audio_stream.rv`.
Sprite copies request only the visible rectangles. The same mesh and
palette checks apply to Lantern's ARGB tiles and browser RGBA buffers.
Run `make check-standard` for the SDL tests, `tests/programs/lantern/device/mesh.rv` and the
other standard modules. Compare `tests/programs/media/sdl.rv`, `tests/programs/media/sdl_time.rv`,
`tests/programs/media/sdl_pixels.rv` and `tests/programs/media/sdl_streams.rv` with the web targets.
Keep each program under the 32 KiB playground source limit.
Run `python3 tools/contracts.py stdlib.sdl` for generated checks across all 73 calls.

### Colors

`core/color/color.rv` supplies packed RGB and RGBA, hue and lightness edits,
compositing, brightness and contrast. Compile it together with
`core/color/color_spaces.rv` and `core/color/color_gradient.rv` on native, portable
and web targets. Interpolate RGB before rounding and borrow the other
endpoint's hue for neutral colors. Keep the numeric precision of the
D65 matrices to preserve the byte results of earlier SDKs.
For distance and naming, compile `core/color/color_distance.rv`,
`core/color/color_names.rv` and `core/color/color_terminal.rv` in the same module.
Keep CSS names ordered by thousandths of a CIEDE2000 unit and fixed
terminal entries by whole units. Ship `core/color/LICENSE.color.txt` with
the SDK, exported toolchains, application bundles and web notices.

Use `core/color/color_parse.rv` and `core/color/color_format.rv` for the text
interface. Preserve spacing, hue units, rounding and optional alpha.
Preserve hue when desaturating. Compare 8-bit RGB and the original alpha for equality.
Run `python3 tests/stages/color_core.py` for the shared program and opaque
fields. `tests/browser/docs_worker.cjs` also runs it in the browser worker.
Keep channel saturation separate from hue parsing. Nonfinite angles
would let NaNs escape through `components` and `luminance`. Reduce turns
and gradians before conversion and use sine and cosine for large radian
phases. The test for `1e307rad` uses the principal angle of the nearest
binary64 value, wrapped to [0, 360). Run
`python3 tools/contracts.py stdlib.color_input --cases 512 --seed 453189`.

`core/color/color_palette.rv` implements both native palette operations.
The adapter in `stdlib/modules/color/adapter.rv` supplies one random seed
and schedules optimization on a worker. All-fixed palettes skip
both random generation and search. Use the indexed draws in
`core/random/random_draw.rv` for trials. Keep the fixed prefix during both
phases, skip fixed pairs when scoring and reorder only the final
result. Run `build/rustv1 run tests/programs/media/color.rv` to exercise the two
phases, snapshot scores and fixed duplicates. Retiring `pastel` also
removed `output_vt100` and the three `winapi` archives.

### Transport tests

`tests/programs/runtime/socket_pair_tests.rv` supplies a bounded test peer
for HTTP, WebSocket and generic sockets. Keep its two directions independent
and wake suspended peers after releasing the lock. `mk/library.mk` generates
`build/socket_pair_tests.rs`. Include it only under `cfg(test)` in both the
full library and the separate HTTP component. Use the socket, WebSocket and
connection tests in `stdlib/modules` after changing its behavior. Task tests
signal completions through single-slot `task_buffer` channels. Both sets of
tests use the runtime built for ordinary programs.

### Data module adapters

[CSV](../stdlib/modules/csv/README.md) and [JSON](../stdlib/modules/json/README.md) streams build from native RustV via the `*_host.rs` targets in `mk/library.mk`. The Playground also includes the byte format, scanner and [TOML value adapters](../stdlib/modules/toml/README.md). Use `python3 tools/contracts.py --sdk-coverage stdlib.csv stdlib.json_limits stdlib.json_roundtrip stdlib.state_files stdlib.toml`. Keep the typed CSV and record trait bridges in the remaining native work count. Flush the file returned by the Zstandard encoder after closing its last block. Flushing the encoder earlier changes the frame layout.

The [adapter index](../stdlib/modules/README.md) maps native RustV inputs to their portable implementations. The native library, compiled web apps and Playground need different subsets. Keep `mk/library.mk`, `mk/playground.mk` and `tools/build_portable_sdk.py` aligned. `stats/population.rv` loads the series everywhere and the table only on native hosts. The minimal Playground uses it without the sample statistics module. Copy the exact `types/stats_types.rs` snapshot embedded by `bootstrap/synchronous.rs` beside generated series code so relative SDK paths stay relocatable.

Run `python3 tests/compiler/generated_sources.py`, `make build/rustv-frontend.wasm` and `python3 tools/contracts.py --sdk-coverage stdlib.stats_series stdlib.stats_columns stdlib.stats_inputs stdlib.stats stdlib.archive stdlib.unicode stdlib.xml stdlib.xml_input stdlib.wav stdlib.pcm_output stdlib.docopt stdlib.geo`. Body probes cover the adapters independently of public function counts.

### WAV processing

The native SDK and portable builder emit `core/wav/wav.rv` synchronously
against the shared native runtime. `stdlib/modules/wav/adapter.rv` runs the
reader and writer on the blocking executor. Preserve signed rounding,
44-byte mono and stereo headers and 68-byte extensible headers. The
speaker mask uses at most 18 bits to retain the previous file layout.

Inspect only the header in `wav.info`. Decode PCM16 in blocks of at most
64 KiB so large declared lengths cannot force allocation before reading.
Accept an odd metadata chunk with or without its zero pad. In
`core/wav/wav.rv`, check that the frame size divides evenly by the channel
count before using the integer width. Reject a zero sample rate in
`_format` so metadata, PCM16 decoding and playback agree. Comparing the
byte rate with the product alone allows two zero fields.
Check the extensible valid bits
against the declared container before replacing its precision. Zero
selects the container width. A 24-bit value in 32 bits remains valid.
Run `python3 tools/contracts.py stdlib.wav --stage 2 --cases 256 --seed 711013 --sdk-coverage --timeout 1200`,
`python3 tests/stages/wav_codec.py` and `python3 tests/stages/wav_read.py`. The last two
also accept installed driver paths.

The full SDK combines `core/audio/audio.rv` and `core/audio/audio_device.rv` for
`rustv_audio`. The portable SDK supports `wav` without a device.
`audio.play_wav` reads `wav::Playback` in blocks of 4,096 interleaved
samples. Keep the unsigned offset for 8-bit PCM and truncation for float
playback. Carry the fractional position between blocks and across input
frames wider than a block. Compute differences and products in 64 bits.
`core/audio/audio_device.rv` tries the default output first, prefers a matching
rate and multichannel layout and tries stereo or mono if needed. Reuse a
slot only when its pending block has returned. A busy write or drain
gets 30 seconds without progress. The synchronous host in `stdlib/audio`
owns the decoder and a single non-shared device. `stdlib/audio_device`
keeps OS calls outside the safe playback crate. The interfaces are
[ALSA PCM](https://www.alsa-project.org/alsa-doc/alsa-lib/group___p_c_m.html),
[WinMM](https://learn.microsoft.com/en-us/windows/win32/api/mmeapi/nf-mmeapi-waveoutunprepareheader)
and [Audio Queue Services](https://developer.apple.com/library/archive/documentation/MusicAudio/Conceptual/AudioQueueProgrammingGuide/AQPlayback/PlayingAudio.html).

The native worker in `stdlib/audio/lib.rv` and the drivers in
`stdlib/audio_device/*.rv` use the SDK importer. Both Cargo entries use
`bootstrap/native_library.rs` to include their generated crate roots.
Keep unsafe code forbidden on the worker and confined to device calls.
Run `make check-audio-device` to link the platform driver and simulate
other asynchronous APIs. `python3 tests/library/audio_device.py build/kit`
uses the packaged importer on hosts without Make. Test Lab's
`stdlib.pcm_output` counts entries into the simulated drivers separately
from the SDK. `python3 tests/stages/audio.py` compares
the RustV loop against an independent resampler and simulates partial
writes, timeouts, fallback and delayed completion. Linux also checks
the PCM bytes captured by the ALSA file plugin and uses a null device
for decoder and malformed input tests.

The old native audio graph also supplied web-only archives to the source
mirror. `web/Cargo.lock` now shares the graphics pins for `wasm-bindgen`,
`web-sys` and their dependencies. Include the web lock in
`tools/vendor_sdk.py` even without the staged engine. Verify all locks
with `python3 tests/sdk/vendor_sources.py` before retiring archives.

### TOML documents

`core/toml/toml.rv` owns the query path and key syntax. `toml_input.rv` and
`toml_scalars.rv` read scalars and names. Keep invalid string and key positions in Unicode scalar indices through `_key_at`, `_string` and `_atom`. The query adapter still returns an option. Check multiline, dotted and inline cases with `python3 tools/contracts.py stdlib.toml`. `toml_document.rv` keeps
ordered children and a separate lookup index. Links allow late parent
headers and an iterative JSON walk. `toml_edit.rv` cuts spans in original
Unicode scalar coordinates, then parses each new document. A dotted name
can span several nonadjacent members. The SDK and browser share
`core/time/civil_calendar.rv`, CSV's RustV binary64 printer and the target index
limit. Keep the source lists in `mk/library.mk` and `tools/build_portable_sdk.py`
in sync. `toml_tables.rv` applies field changes together in the original
coordinates. Restoration copies a child's assignments and absolute
headers, adjusting dotted prefixes when the parent changed form. The importer now edits dependency paths with `tools/rust-import/dependency.rv`
and the same string editor. Keep JSON conversion in `toml_tables.rv` so
the importer can compile the text editor independently. The seed helper now embeds `compiler/project_manifest.rv` with
`tools/rust-import/schema.rv` to validate the same input as the driver.
Neither `toml_edit` nor `toml` is needed in any offline SDK lock.
Check `make check-import-seed` and `python3 tests/sdk/vendor_sources.py`.
`toml_value.rv` and `toml_codec.rv` read and write ordered records via
`core/runtime/record_values.rv`. The reader accepts positive unsigned integers
for dynamic and typed values. It keeps dates tagged and non-finite
floats intact until the destination type is known. Arrays use their own
numeric index to avoid constructing and comparing text keys. `toml.parse` and `json.value` use the same iterative
`_dynamic_value` conversion in `core/runtime/record_values.rv`. The host
constructors in `stdlib/modules/json/nodes.rv` share scanner storage.
Typed TOML functions in `core/toml/toml_records.rv` use the generic boundary
in `core/runtime/record_adapter.rv`. Hosts with `serde-records` use
`stdlib/modules/json/record_values.rv` and `events.rv`. In base portable
kits `stdlib/modules/toml/toml_binding.rv` moves the generated record fields between
the two formats. The typed tree keeps infinities and NaNs until
`core/json/json_binding.rv` projects a dynamic field to JSON. `_bind_project` walks the field using a stack. The direct record adapter supplies its wire tags and the TOML view converts nonfinite values to null. Keep object iteration order, the original integer sign and the bits of negative zero. Run `python3 tools/contracts.py stdlib.state_files stdlib.json_direct --stage 2` and
`python3 tests/sdk/portable_sdk.py build/base-kit` for the direct path. The browser exposes
dynamic values, documents and edits. The importer's manifest parser also
uses RustV. Its separate Rust syntax dependencies remain in
`tools/rust-import/Cargo.lock`.
The SDK lock no longer includes `toml_edit`, `nom` or `cexpr`.

Run `python3 tests/stages/toml_queries.py` or pass an SDK driver. Use
`python3 tools/contracts.py stdlib.toml --seed 8024101 --cases 1024`
for signed integer endpoints, 80-level collection and dotted key limits,
128-step queries, calendar boundaries and edits that preserve surrounding
comments, line endings and earlier document snapshots.
`tests/browser/docs_worker.cjs` checks the query client and both sides of
the 32-bit subscript limit in the playground. Run
`python3 tests/gitbox/mcp/gitbox_mcp_registration.py PATH_TO_GITBOX` for rollback
after concurrent configuration changes.

### Buffered readers

`core/io/io_read.rv` checks read sizes and seek distances, retries interrupted
chunks and opens, and chooses when to consume a non-seekable stream.
`_collect_input` in `core/io/io_prefix.rv` drives `read_exact`, `read_up_to`, `read_all`, non-seekable
skips, `read_stdin` and `read_remaining`. The adapter in `stdlib/modules/io/read_prefix.rv`
uses that loop for raw file, private state, process, Git and directory sample
reads. Keep `_InputChunk` named for offline SDK 0.0.2, whose compiler
does not accept a tuple inside the callback result. Check the package with
`python3 tests/sdk/extend_portable_sdk.py KIT --package directory_reader`.
Borrow at most the remaining limit on every OS read. Retain the native
error for detailed file results. `io::write_buffer` keeps the OS error across the RustV write loop for staged files, private state and desktop helpers. Archive and file digest adapters use `write_span` on borrowed blocks and keep ownership of the stream. Native CLI diagnostics use `write_message` while the playground compiles without the I/O module. Treat a zero-byte write as `WriteZero`. Leave sync and persistence to the caller. An extra buffered reader can otherwise
advance a pipe past its limit. Run `python3 tests/stages/file_ops.py`
and `python3 tests/library/git_updates.py`. Only an exact request fails on
early EOF. Subtract delivered bytes before sizing the next request.
`_fill_input` supplies offsets into borrowed buffers for WAV, stamped reads,
staged comparisons and hash workers. `stdlib/modules/io/input_blocks.rv` preserves
the native error and drains WAV metadata or a child diagnostic without
allocating the skipped bytes. Only an optional block may be absent at EOF.
Check `stdlib.io_policy` and the `input_tests` module of `rustv_modules`.
`stdlib/modules/io/io_stream.rv` lends one buffered slice at a time,
optionally copies it and consumes just that prefix under the same lock.
For lines, prompts and delimited records, `_collect_parts` also stops
on a delimiter. `core/bytes/bytes.rv` searches the borrowed prefix with
the same `_locate` routine as `bytes.find_byte`. Recovery scans discard
the oversized suffix without buffering a second copy. Leave the first
byte of the next record in the buffer. `process.next_line` clips a merged
line after 64 KiB, skips the rest through LF and uses lossy text. Duplex
pipes keep the LF and require valid UTF-8. Desktop events use this same
strict reader with their own limit. Check `python3 tools/contracts.py
stdlib.process stdlib.desktop --stage 2`.
Check with `python3 tools/contracts.py stdlib.io_policy stdlib.io stdlib.bytes --stage 2`.
`io.open` and `io.open_text_file` return the same plain OS message.
`io.open_detailed` retains the native cause. Only an interrupted attempt
returns `none()` to the shared retry loop. Check missing paths with
`python3 tests/stages/io_scopes.py`. A file may seek
past EOF. `read_stdin` consumes at most the requested prefix, including
a full unsigned length. Never probe the next byte as `read_all` does.
Keep the cursor locked while `read_byte` decides whether to advance.
`read_remaining` uses the same short-read loop as `read_stdin` without
a prefix limit. Keep one byte buffer until EOF, then validate UTF-8
once. The release of the cursor lock need not wait for decoding.
`seek` rejects offsets above the signed range before any OS call.
Check `python3 tools/contracts.py stdlib.io stdlib.io_policy`. The adapter
in `stdlib/modules/io/io_stream.rv` holds the cursor lock across retries and
seek fallback and keeps native errors intact. RustV uses the last two
bytes to remove LF or CRLF without a second allocation. Passing `none()`
to the record callback discards through the next delimiter. A background
`fs.lines` producer stops immediately on overflow instead. Prompts include
line endings in their 64 KiB budget and trim all trailing CR and LF. The
native adapter retains terminal echo guards across the prompt and read.
`tail_lines` rotates a growing circular list with `list_swap`.

`core/io/io.rv` opens or stages a scoped file, invokes the callback, then
closes, discards or publishes it. Expire the weak handle before cleanup.
The adapters retain the one-shot callback and its result so Rust callers
can return non-Clone types. Check `python3 tests/stages/io_scopes.py`
including callback cancellation.

`core/io/io_write.rv` checks staged destinations, masks modes and orders each
operation through directory sync. `stdlib/modules/io/io_writer.rv` takes the
owner once and holds the temporary handle until the rename. Take it before
the first cancellation check to invalidate every copy. Check again after
file sync. Never report cancellation after publication. Native errors
retain their causes. `core/io/io_send.rv` supplies byte ranges and flush retries for
normal writers and Zstandard. Both use `stdlib/modules/io/output_blocks.rv` to preserve
errors during a partial write. A byte range in `_Send::Part` refers to a borrowed
buffer. Hold the same lock through short writes, retries and the final
flush to standard output. Staged writes stay buffered until flush or commit.
`stdlib.output_steps` injects each operation failure.
Run
`python3 tools/contracts.py stdlib.io stdlib.output_steps` and `python3 tests/library/streams.py`.

`core/io/io_frame.rv` advances a local stream by one buffered slice at a time.
The reader in `stdlib/modules/net/local_frames.rv` lends access to its bytes,
retains data after LF and holds the lock and timeout for one message. `_local_page` commits a complete line only. A timeout or small limit keeps the prefix for another attempt. An invalid UTF-8 line is consumed once. Exercise a split character in `tests/programs/runtime/adapters/local_input.rv`.
The same RustV source drives the stdin relay on Unix and Windows. A
short write advances only the sent prefix. `none()` retries the current
window. Hold the pipe writer across a partial block, then release it
before the next blocking read. Run `python3 tests/library/streams.py`
to send a multiblock line with embedded NULs through a local connection.
`local_bind` rejects non-socket entries before probing. The Unix
adapter compares device and inode before unlinking a refused socket.
On Windows the ownership check precedes reuse and a pipe is never
unlinked. Check collisions with `python3 tests/library/streams.py`.
`core/io/io.rv` sets the reply budget for `local_exchange_line` and
distinguishes absent and refused addresses from a busy pipe or Unix
listener. Use `rustv_std::budget::pause` for the retry delay so both
standalone and hosted callers use their own clock. On the Linux and Android architectures checked in
`tests/programs/runtime/unix_process.c` and on Apple targets, use
`stdlib/modules/platform/unix_dial.rv` for nonblocking opens and live
listener probes. Wait for writability and check the socket error after
an in-progress connect. Other Unix ABIs open a native stream on a RustV worker and set it nonblocking before use. The OS can finish the initial connection after the caller times out. The
adapter wraps one timer around the entire `local_connect` retry
loop, including each sleep. Zero disables that timer. `local_timeout` decodes a stream interval once
on open or update. Read its snapshot before a timed operation, then
release the interval lock before waiting on either half of the stream. `local_accept`
uses a single poll for zero, even when another Windows caller holds
the listener mutex. Put that lock inside the timed future. A timeout
returns `none()` from accept and an error from a message operation.
On Unix, try the nonblocking listener before registering with
`stdlib/modules/platform/socket_ready.rv`. A single thread polls a snapshot
of owned descriptors through `unix_poll.rv`. UDP uses the same queue on
Unix and `windows_poll.rv` on Windows. A connected loopback control pair
interrupts `WSAPoll`. The watcher never reads application packets or
accepts clients. The TCP, WebSocket and HTTP accept paths call `incoming`
in `stdlib/modules/net/net_host.rv`. It registers only when a nonblocking
accept returns `WouldBlock`. Set the accepted socket nonblocking explicitly
before handing it to the stream adapter.
`stdlib/modules/net/tcp_stream.rv` uses independent read and write waits
for TCP, HTTP, WebSockets and the local HTTP package. A wait retains
the socket and a wake handle, never the supplied byte slices. Test
`tests/programs/runtime/modules/tcp_stream.rv`, `tests/library/net.py` and
`tests/library/local_http.py`. `socket_io.rv` defines the poll interfaces. Readers
receive initialized slices and report the number of bytes read. The separate
HTTP component imports these same traits through the installed modules.
Run `python3 tools/contracts.py stdlib.socket_io` and the socket and
HTTP component unit tests. `platform/tcp_open.rs` starts a single nonblocking connect on Windows,
Apple platforms, FreeBSD and common Linux and Android targets. Start the
Windows control pair first to initialize Winsock. In `net/tcp_stream.rv`
check `take_error` and `peer_addr` after write readiness. Dropping a
pending future unregisters that attempt. Unrecognized ABIs use a blocking
worker for the OS connect. This removes the last use of Tokio networking
from the workspace. `tests/library/tls_client.py` wraps the installed
TCP adapter with a fragmented I/O fixture. The local HTTP tests use
RustV jobs and blocking workers. Verify the locked SDK and mirror with
`python3 tests/sdk/vendor_sources.py` before adding network dependencies. Cover address order, refusal and IPv6 in
`tests/programs/runtime/modules/tcp_stream.rv`. Other
targets without a polling adapter retry nonblocking operations on a timer.
Exercise `tests/programs/runtime/adapters/socket_ready.rv` and
`python3 tools/contracts.py stdlib.net stdlib.net_lifetime`. Readiness can race another
caller. Always retry the operation in the task. Dropping a wait unregisters
its ticket and interrupts the watcher, without accepting a peer. The same queue wakes local stream reads and
writes. `socket_ready.rv` charges a turn for each syscall. Append to the
partial frame only while the read itself runs. The RustV `_local_output`
loop in `core/io/io.rv` advances only by the number of bytes written.
Keep a single deadline and writer guard around the entire line. The
isolated stdin relay can wait synchronously for output, even after the
caller has returned.

On Windows, `stdlib/modules/platform/pipe_jobs.rv` keeps the pending
accept on the listener and the pending read on the input. Interrupting a
wait removes its waker. Dropping an operation requests cancellation.
`windows_pipe.rs` keeps the handle, buffer and `OVERLAPPED` block until
the completion packet arrives, including on synchronous success. Only a
failed submission or `ERROR_PIPE_CONNECTED` bypasses the queue. Keep the
per-user descriptor and owner check in `windows_private.rv`. Verify the
ABI with `tests/programs/runtime/private_layout.c` and exercise the
completion and disconnect races in `tests/programs/runtime/adapters/local_pipe.rv`.

Run `python3 tests/stages/io_scopes.py` and `python3 tests/library/streams.py`.
`local_frames.rs` lends the pinned operation to each policy through
`RvAction`. Pass a concrete `Dial` to the RustV connect loop. Two nested `AsyncFn` borrows prevented `task.submit` from establishing `Send`. Exercise a submitted connection with `python3 tools/contracts.py stdlib.io` and `build/rustv2 check ports/gitbox/*.rv`. Check cancellation with `python3 tests/stages/io_scopes.py`.
In `io_local.rs` the explicit `rv_local_accept`, `rv_local_connect` and `rv_local_timeout`
select the public adapters over the pipeline helpers. The accompanying wildcard exports the remaining API. Check both
a connected pair and split frames with
`python3 tools/contracts.py stdlib.io stdlib.io_frame`.

`core/fs/fs_stream.rv` runs the producer loop for `fs.lines` and `fs.chunks`.
Validate size, allocate the channel and open the input before launch so
setup errors reach the caller. Check closure before each read, release
the worker before each send and stop after one terminal error. The host
in `stdlib/modules/fs/file_stream.rv` supplies a bounded line reader and
attaches the scheduled job to the receiver in `task/task_channels.rv`.
Only share the job with reader clones so that dropping the last one
aborts it. Explicit close seals the queue before cancellation to preserve
buffered values and release its lock before a producer can be dropped.
See `tests/programs/runtime/tasks/task_channels.rv` for both schedulers. Run `python3 tools/contracts.py stdlib.fs_stream`
and `python3 tests/library/file_streams.py`.

### Terminal

`core/terminal/terminal.rv` formats ANSI foreground escapes. Keep unpadded channels
for `foreground("#RRGGBB")`, three decimal positions per channel for `rgb`
and the foreground-only reset. Check `python3 tests/stages/terminal_colors.py`
against the stages or give it a 0.0.9 SDK driver. The separate client in
`tests/programs/runtime/terminal.rv` includes malformed Unicode input. The `owo-colors`
archive is retired.

Read the stream and environment afresh for `stdout_colors` and
`stderr_colors`. Positive force levels win over `NO_COLOR`. Zero and
`false` return to automatic detection. Keep `Colors` read-only in
`tools/docs_api.py`. Both `supports-color` and `is_ci` are retired.
`stdlib/modules/terminal/terminal.rv` provides the OS query for one stream.
`terminal.size` tries stdout, stderr and stdin in order and skips zero
dimensions. CLI help reuses that query and the SDK has retired
`terminal_size`. Run
`python3 tests/stages/terminal_detection.py` for isolated environment hints and
independent pseudo-terminals on Unix. The installer also runs this suite.

### Path patterns

`core/glob/glob.rv` implements `matches_segments` for slash-separated names.
Keep empty components and byte wildcards, including in GitBox workspace
filters. The last star in each loop is the only one that needs to retry.
Run `python3 tests/stages/glob_paths.py` for comparison against a set of every
reachable end position and pass a compiler path to check a previous SDK.

`core/fs/glob_walk.rv` runs synchronously on the file worker. It validates
Unicode patterns before splitting components, then sorts each directory
and advances an explicit stack. Preserve the separate directory-only
meaning of a final `**` and resume the cursor after a read failure.
`core/fs/glob_cursor.rv` maps native byte prefixes to Unicode scalar positions,
opens a walk and returns both its next outcome and remaining work. Drop the
pattern when the stack empties. `stdlib/modules/fs/glob.rv` obtains the platform
prefix and moves the walk under the cursor lock, avoiding copies of pending
paths. All four public operations use RustV. The last `glob` build dependency left with `clang-sys`. Generated tests alternate reads across aliases and compare
with `glob.paths`. Run `python3 tools/contracts.py stdlib.glob stdlib.platform`.
The host passes a byte count. In `_root`, use `text.get_range` before
counting scalars. A stale offset past the end or inside a character used
to panic in the direct slice. Return a skip of `~0` so `prepare` leaves the
stack empty, as for any scalar position greater than the pattern length.
Run `python3 tools/contracts.py stdlib.platform --replay 0` to check the
cursor and command-line matcher against an invalid byte boundary.
The installer runs the same fixtures, including an absolute path and
concurrent reads. On Linux include a directory with a non-UTF-8 name.

`core/cli/windows_arguments.rv` replaces `wild` for `cli.parse_args`. Preserve
the raw UTF-16 units until expansion succeeds. Only the search pattern
uses a question mark in place of an unpaired surrogate. The host copies
the original command line and converts native paths. RustV folds ASCII
case only for this use of `core/fs/glob_walk.rv`. Run `python3 tests/stages/windows_arguments.py`
for three-stage quoting tests on any host and installed command-line
behavior on Windows. Keep explicit `cli.parse` paths literal.

### Temporary entry ownership

`core/fs/file_identity.rv` replaces direct uses of `same-file` in `temp_space`,
`fs_directory.rs` and `fs_copy.rs`. Keep open handles for the full guard
lifetime to prevent identifier reuse. `stdlib/temporary/identity.rv` opens the
final component without following links and queries its metadata.
Compare the full volume and file identifier, including the high half on
Windows. A missing entry, a link or a failed lookup never authorizes
cleanup. Enable cleanup only after a successful capture. Checking the
identity and changing the path remain separate filesystem operations.

`temporary` in that RustV source validates the name component, selects a
128-bit suffix and limits retries to 128 collisions. A fresh draw can
fail. Stop before creation in that case. `verify` and `discard` check
the open handle against the current entry. The internal `rustv_temp`
crate in `stdlib/temporary` supplies operating system entropy, exclusive
creation and guard lifetimes for `temp_space` and `fs.temporary_in`.
The [entropy integration test](../tests/programs/temporary/README.md) needs
the output of `make temporary-sources` and an absolute `RUSTV_CORE_DIR`.
The command lowers the native handles and cross-package tests, then
Cargo discovers `bootstrap/native_test.rs` from the manifest. The
entry includes `rustv_temp_test_entropy.rs` from `RUSTV_CORE_DIR` so
`cargo test -p rustv_temp` also works in the portable SDK job where
the sources are in `build/portable-generated/<target>`. Keep this a
separate crate to check the exported provider.
Keep the production targets in `mk/library.mk` and
`tools/sdk_packages.py:TEMPORARY_HOST` together. A 0.0.2 kit needs
these same handles when installing SQLite storage for the first time.
Keep `fs.build_dir` in `ADAPTER_SIGNATURES`. Its public single-use
callback in `stdlib/modules/fs/fs_directory.rv` wraps the stateful
callback in `core/fs/fs.rv`. Check the labels with `python3 tools/standard_signatures.py`
and `python3 tests/stages/standard_labels.py`.
The same guard covers the Git clone, LFS, document and service scratch
directories. Keep the `.gitbox-clone-` prefix and `.partial` suffix so
discovery skips incomplete clones. The prune path keeps its quarantine
before moving an existing checkout. Never enable recursive cleanup there.
`stdlib/runtime/unix.rv` uses `core/fs/unix_open.rv` to reject parent traversal,
configure nonblocking reads and pin directories. The standard runtime
and Linux driver share the same inline output. Keep `open_at` relative
to the live handle and resolve both sides of `rustv_temp::publish_new`
from that parent through `/proc/self/fd`. A failed recovery must leave
the quarantine intact. Check `stdlib.directory_batch` and the Linux
`prune_handles` and `receipt_files` tests in `gitbox_storage`.
Scoped Unix reads in `stdlib/modules/fs/scoped_fs.rv` share `open_at`
with the pressure reader. `open_under` first validates every native
component, then `_scoped_walk` requires intermediate directories and
stops on the first failed open. Check `tests/programs/storage/native_paths.rv`
and `python3 tools/contracts.py stdlib.filesystem stdlib.directory_batch`.
Test with `make build/gitbox` and `python3 tests/gitbox/gitbox_prune.py build/gitbox`.
`publish` in `core/fs/file_identity.rv` selects replacement or exclusive
rename for staged outputs. Use a hard link only when the exclusive
rename operation is unavailable. A collision or an unrelated failure
ends publication. Leave the source guard active after linking.
Before publishing executable files, `repin_file` captures and compares
the new identity while the staged writer is live. `Entry::release_writer`
then drops the old handle before any destination becomes visible, avoiding
a race with executable opens on Linux. Keep the no-replace check after
this handoff. Run `python3 tools/contracts.py stdlib.identity stdlib.temporary_handles`
and the tests in `tests/programs/temporary/handles.rv`.
`native/system/publish.rv` is lowered for `rustv_sys` and `rustv_temp` so snapshot creation also works in the minimal runtime without a dependency cycle. The core build embeds `publish_policy.rs`. The temporary library uses the same definitions in `file_identity.rs`. Keep both generated adapters identical and measure the shared calls through `stdlib.temporary_handles`. Run `make temporary-sources` and `python3 tests/stages/runtime_sites.py`.
SQLite creation uses the same guard. Keep the host calls qualified and
the random pair in a record so the [offline extension](architecture.md#sqlite-packages)
can use the 0.0.2 compiler. Translate `file_identity.rv`, `temporary_unix.rv`
and `unix_open.rv` together in both the portable kit and the offline
extension. Linux uses a path handle even on unreadable files. The RustV
ABI table selects `renameat2` and `getrandom` for the process, including
the narrow pointer ABIs. Keep the syscall choice and all fallback errors
covered by `python3 tools/contracts.py stdlib.identity`. Check the host
headers with `cc -std=c11 -fsyntax-only tests/programs/packages/temporary_unix.c`.

`anonymous` chooses an unnamed file or a guarded fallback for Linux
desktop sessions, document extraction and Git LFS. The standard library
and the [Gitbox Rust client](../ports/gitbox/compat/README.md) share
the same file policy, entropy sources and entry guards. A worker cache
collision still requires byte-for-byte verification. The standalone
client includes those sources in its export, so `tempfile` and seven
unused archives leave the source mirror. Keep module imports relative
to the kit in both locations. Run `make check-gitbox-storage-sources`
and `python3 tests/sdk/vendor_sources.py`.

Run `python3 tests/stages/file_ops.py` after building all three stages and
[check the package guards](library.md#temporary-files-and-directories).
The portable workflow sets `RUSTV_CORE_DIR` to the host's generated
sources for the package tests.

### Linux desktop

`core/desktop/desktop.rv` validates numbered devices. The [session adapter](../stdlib/modules/desktop/)
passes those bindings and the layout to the [RustV display](../tools/document-engines/display/).
Ship the compiled program alongside the engines so each sandbox can start
without mounting the compiler. No Python interpreter or Qt binding handles
desktop forms. Linux still supplies the framebuffer and evdev ABIs, and the
full image supplies X11, TigerVNC, D-Bus, Cairo, Pango, XKB and GIO.
The sandbox has a private bus, owner-only viewer sockets, no TCP display
listener and a local edit clipboard. Keep X11 and framebuffer rendering
on the same logical canvas to preserve pointer and snapshot coordinates.
Keep the [form example](../docs/api/desktop.md#work-with-the-form) with
`desktop.update`. Run `python3 tools/build_docs.py` after changing API
sections. Each section needs a program that uses its documented calls.

Run `make check-desktop-renderer`, `python3 tests/sdk/package_engines.py`
and `python3 tools/contracts.py stdlib.desktop stdlib.desktop_input`.
The framebuffer tests use in-memory buffers and synthetic reports.
Run `make check-sdk-linux-full` for the installed Gitbox sessions.

### Git LFS checkout

`stdlib/modules/git/lfs.rv` supplies the Linux sandbox and runs
`tools/document-engines/checkout.rv` as `/usr/bin/rustv-lfs`. Package
the program with the engines after building the standard SDK. Keeping
the executable in that tree avoids giving Git access to the host's
compiler directory. `core/lfs/lfs_checkout.rv` defines the phase and
status protocol. Keep it in sync with the helper and the full SDK.
Run `make check-lfs-checkout` for local refs, dirty states and stale
fast-forward plans, `python3 tests/sdk/package_engines.py` for archive
placement and `make check-sdk-linux-full` for installed checks. Git,
Git LFS and Bubblewrap remain external programs in the full image.

The [SSH transport](../tools/document-engines/transport/) runs as
`/usr/bin/rustv-lfs-ssh` in the full SDK. The checkout process receives
no SSH identity or agent mount. The server holds the selected origin and
accepts a download code and two streams on a private Unix socket. Keep
the code mapping and command reconstruction together. OpenSSH remains
an external program. Run `make check-lfs-transport` for stream ownership
and process lifetime, then `make check-sdk-linux-full` for the three
disposable SSH and LFS fixtures.

### Walking directory trees

`core/fs/tree_walk.rv` replaces direct uses of `walkdir` in `directory_tree`
and `fs.copy_tree`. Traverse in native order, parent first. Rebind with
`cursor = _advance(cursor)` so the stack can move intact. At ten open
streams, buffer the oldest ancestor's remaining entries and errors before
descending. The package counts a failed observation against the batch
limit and reports completion only after reading past the last entry.
Copies stop on the first error. RustV enforces both copy limits and
counts files, folders and bytes. The host checks each path and transfers
the file data. Both locked versions of `jni` still require
`walkdir`, which uses `same-file`.

Run [the package tests](library.md#recursive-directory-traversal) for
deep traversal, links and exact batch boundaries. `python3 tests/stages/file_ops.py`
also checks rejection of a Unix source link with trailing separators.

### Timestamps

`core/time/time.rv` parses [RFC 3339](https://www.rfc-editor.org/rfc/rfc3339.html#section-5.6)
and uses `core/time/utc.rv` and `core/time/civil_calendar.rv` for formatting. Check the UTC
date after adjusting the offset and truncate fractions to milliseconds.
`stdlib/modules/time/time.rv` supplies seconds and fractional nanoseconds. `core/time/clock_read.rv` converts both clocks to milliseconds and multiplies 32-bit halves for the 16-byte nanosecond timestamp. The reserved unqualified `sleep` is the scheduler primitive. `stdlib/modules/time/time.rv` exports `sleep_ms` as `time.sleep`. Keep `tools/docs_api.py` and SDK probe generation on the same `rustv_name` mapping so the public call and source line share one hit. Cap each interval at a signed 32-bit millisecond count. For longer requests compute the remaining wait from the original monotonic instant, including submillisecond borrow. Run `python3 tools/contracts.py stdlib.clock_read` for overflow and `python3 tests/stages/task_deadlines.py` for virtual time. Keep the formatter compatible
with 0.0.2 `emit-sync` for [file metadata](library.md#file-metadata).
The helper takes a sign and a duration so that a nanosecond before the
Unix epoch lands on the final second of 1969.

Run `python3 tests/stages/calendar_time.py` on the three stages or pass a driver
path to compare another SDK. The formatter tests in the file metadata
package also cover year zero. `time.zone_offset` and `time.format_zoned` use the
IANA 2025b transitions in `core/time/zone_lookup.rv`. Preserve the precise offset
in seconds, even for zones where RFC 3339 cannot encode it. The shared
file metadata helper still needs only `$(UTC_SOURCES)`. Regenerate the
snapshot from the pinned reference with
`python3 tools/zone_offsets.py chrono-tz-0.10.4.crate --write`. Omit
`--write` for a byte comparison. Builds need only `core/time/zone_offsets.bin`.
The `--data-libs` integration runs `tests/programs/runtime/portable_data.rv` to supply an
observation to `tests/programs/runtime/portable_consumer.rv` without either Chrono crate.

### Request retries

`core/http/http_client.rv` prepares complete HTTP/1 requests, follows anonymous redirects and runs retries on both native clients. `core/http/http_cursor.rv` controls each response read while the adapter owns the cursor lock. `_pull_body` checks a saved error before EOF and the deadline. Its callback returns the cancellation, timer and decoder results in that order. Pin the decoder once in `stdlib/modules/http/http_client.rv` and finish the cursor update without suspending again. Preserve pending bytes on cancellation, compact at most once per whole-body read and wake readers before acquiring the close lock. Run `python3 tools/contracts.py stdlib.http_cursor stdlib.http --stage 2`. `core/http/http_response.rv` stops at the final headers before reading the body. A retry may discard an error page regardless of its size. Socket ownership, cancellation and OS trust stay in the native adapter.
Borrow the header callback across `_initial_response`. Keep the completed
decoder in one box in `stdlib/modules/http/http_connection.rv` so the
exchange, deadline and result each move a pointer. Body reads update the
same allocation only after a successful decode. `http_response.rv` returns
just the line and framing decisions from the parser helpers. Preserve
connection closure through interim replies and repeated reads after EOF. Run `python3 tools/contracts.py stdlib.http stdlib.http_fetch --stage 2` for local round trips.

The full and optional clients compile `core/http/http_request.rv`, `core/http/http_link.rv`
and the retry sources together into `http_policy.rs`. Keep permit and timeout checks in `http_request.rv`, including the platform bounds supplied by the adapter. A streaming request checks the declared length immediately. A retrying GET can skip the body before charging frames. The HTTP adapter lends
UTF-8 bytes to the form encoder and visible header bytes to the Link parser.
Both readers return 256 at end of input. Preserve existing escapes when
appending a query. The client can send more fields than the bounded server
decoder accepts. `core/url/url_transport.rv` derives the request target and socket
address from the same parsed record. Keep fields private in the optional
client. Recheck the scheme and credentials on each public redirect.

Run `python3 tools/contracts.py stdlib.http_request --stage 2` for policy and
form parity with `webapp`. Run `python3 tests/stages/http_client.py` for wire bytes,
multiple Link headers and quoted delimiters.

`core/time/civil_calendar.rv` counts Gregorian days starting at year zero.
`core/http/http_date.rv` checks the three [HTTP date forms](https://www.rfc-editor.org/rfc/rfc9110.html#section-5.6.7),
including weekdays. Preserve the 1970–2069 two-digit year window and the
old single-byte separator tolerance in `core/http/http_retry.rv`. Conditional
requests share the calendar but use a rolling window and strict separators.
The bounded
client takes the first numeric header. The all-errors policy takes the last
header and accepts dates or signed-64-bit-range decimal prefixes. Only a
server hint is capped at six hours. `core/http/http_client.rv` selects the header
values and reads the clock. The server date formatter also runs in RustV. The `httpdate` archive has been retired.

Run `python3 tests/stages/http_retry.py` for all compiler stages and the fixed-clock
calendar and policy cases. For real waits against a local peer use
`make build/gitbox && python3 tests/gitbox/gitbox_discovery.py build/gitbox`.
Also exercise the [optional HTTP client](portable-linking.md#optional-http-client)
after changing portable dependencies. Cargo feature unification can change
which Tokio runtime the optional data kit uses even when its source is unchanged.

### Synchronous value adapters

[Byte](../stdlib/modules/bytes/README.md), [text](../stdlib/modules/text/README.md),
[random](../stdlib/modules/random/README.md), [regex](../stdlib/modules/regex/README.md)
and [type adapters](../stdlib/modules/types/README.md) are native RustV.
`VALUE_BINDINGS` in `mk/library.mk` drives the native and browser builds.
Keep `tools/sdk_packages.py` in sync for portable builds. The bootstrap
also needs thirteen fragments before the importer can run, including error
storage, scalar bounds, the ZIP member adapter and the importer's SHA-256 stream. Edit their RustV sources
and follow the [seed checks](../bootstrap/values/README.md). Use
`make build/rustv-import check-value-seeds` to verify the build order.
The SDK always
lowers the original sources. Keep the adapters with public declarations in
`tools/docs_api.py:NATIVE_INTERFACES` to preserve their API signatures.

### Byte search

All 35 byte functions have RustV definitions. The assembly code in
`core/bytes/bytes.rv` calculates the output size before copying spans. Keep
`out = copy_bytes(out, pos, part)` a direct assignment so the compiler
can move the allocation. `core/bytes/byte_runs.rv` counts matches past the
preview limit and checks both UTF-16 alignments. `core/bytes/byte_segments.rv`
provides lazy chunk, window and line steps. Keep each traversal independent.
Use `tests/programs/text/byte_oracles.rv` to compare slices against Rust iterators and
`tests/programs/text/byte_segments.rv` for early exit, repeated reads and wide limits.

`core/bytes/bytes.rv` uses the same scalar decoder as CSV for validation and
lossy conversion. Invalid sequences consume just their valid prefix so
a following ASCII character is still read. Check inclusive bounds before
adding one to an end index. `tests/programs/text/byte_oracles.rv` compares the generated
functions with the host across all scalars and malformed inputs.

`core/bytes/byte_search.rv` supplies two-way substring search to
`core/bytes/bytes.rv` and `core/text/text.rv` with constant extra space.
It checks eight possible end bytes per word and falls back to the linear
matcher for frequent candidates. Keep the high-bit tests independent
across lanes and never load an incomplete word. `stdlib/modules/fs/stamped_read.rv`
prepares a pattern once per file and carries enough bytes across reads.
The reversed readers handle the last match without reversing either buffer.
Transitive dependencies still use the mirrored `memchr` package.

`make check-bootstrap` checks the generated module with
`tests/programs/text/byte_oracles.rv`, including the read bound for repetitive data.
`python3 tests/library/standard.py` covers native programs and stamped searches.
Compare warm files with
`python3 tools/bench_byte_search.py /path/to/0.0.9/rustv build/rustv1 --rounds 7`.
On Linux x86-64 the median times for 32 MiB were 11, 10, 10 and 12 ms
for one byte, two bytes, a split text delimiter and a miss. The matching
0.0.9 measurements were 4, 5, 6 and 5 ms. The probe checks each offset.

### File digests

`core/hash/hash_files.rv` checks the requested pool size before spawning any
threads. The reader retries interruptions and commits only nonempty pages. Test simulated
32-bit and 64-bit limits with `python3 tools/contracts.py stdlib.hash`.
The same suite checks `mapped` at exact batch boundaries and injects failures
at each step. Retire the oldest reply before reusing its buffer. Reserve one
streaming byte after all full batches so truncation fails on an exact read.

`core/hash/sha1.rv` and `core/hash/sha256.rv` share the block and length code in
`core/hash/digest_blocks.rv`. See [FIPS 180-4, sections 5 and 6](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.180-4.pdf).
Run `make build/digests.rs` to compile `DIGEST_SOURCES` together with
`emit-sync`. The `io::Write` adapters in `stdlib/modules/hash/digest_stream.rv`
and `sha256_stream.rs` borrow file chunks without a future per byte.
Keep the little-endian stamp prefix and big-endian bucket prefix.
Check padding, split input, file metadata and UTF-8 with
`python3 tests/stages/digests.py`. Run `python3 tests/gitbox/gitbox_receipts.py build/gitbox`
after rebuilding the CLI.

`bootstrap/sdk_digest.rs` uses the same RustV SHA-256 implementation for
SDK components, runtime checks and cache receipts in both portable drivers.
`make check-bootstrap` compares generated code and tests cloned state,
raw bytes and streaming with `tests/programs/formats/digest_driver.rv`. The portable driver and Rust importer no longer depend on `sha2`.
The standalone Gitbox adapter generates `src/digests.rs` from the shared
RustV source during export. Its build script streams
the executable into the RustV SHA-256 API and the client uses the same RustV
SHA-1 implementation as the worker. Compare the generated file with
`make check-gitbox-storage-sources` and use the [offline client tests](verification.md). WebSocket upgrades now use the same RustV SHA-1 code.

On Linux x86-64, five interleaved SHA-1 reads of a warm 32 MiB file gave a
median of 294 MiB/s with this port and 552 MiB/s with 0.0.9. Recheck
with `python3 tools/bench_digests.py /path/to/0.0.9/rustv build/rustv1`.
This measures `fs.digest` including file reads. Each timed output must
match the byte count and Python's digest.

## Compiler ports

`compiler/source_discovery.rv` threads a single `MethodIndex` through
the files of a compilation. The index in `compiler/method_index.rv` uses
ordered owner sets. A known receiver needs only one membership test.
Move each set out before insertion to avoid a copy.
Record the default's original signature and substitute its implementing
owner for a `Self` result only after all overrides are known.
`bootstrap/methods.rs` retains the independent seed, the local binding
lookup and signature comparison. Run `python3 tools/contracts.py
compiler.method_index compiler.source_discovery compiler.method_resolution
--stage 2` and `python3 tests/stages/method_checks.py`.

`compiler/constant_output.rv` uses the same `Constant` variants as the
evaluator for emitted declarations, record defaults, fixed subscripts
and pattern bounds. Only the seed needs the Rust `Value` enum and
`Integer::wrap`. Sign-bit offsets agree with `compiler/pattern_items.rv`,
including the minimum `i64`. Exercise with `python3 tests/stages/folding.py`
and `python3 tests/stages/pattern_coverage.py`.

`compiler/source_parts.rv` describes the words kept and inserted by
record modifiers, constant folding, array dimensions and `where` clauses.
`modifier_layout` in `compiler/record_rules.rv` drops modifier ranges in declaration order before name
binding. Check field locations and schema errors with
`python3 tests/stages/schema_migration.py` and `python3 tests/stages/private_fields.py`. An empty layout
leaves the file alone. `Source::apply_layout` in `bootstrap/constant_bridge.rs`
moves each retained token only once and takes inserted positions from
the old offset table. Test with `python3 tests/compiler/constants.py`
and `python3 tests/stages/where_clauses.py`.

`compiler/length_plan.rv` indexes const parameters across all files,
folds declared slots before array lengths and shares the 32-bit size
limit with repetitions. `bootstrap/constant_bridge.rs` lends token vectors,
supplies named constants and applies ordered edits at the original source
positions. `bootstrap/lengths.rs` is now seed-only. Run
`python3 tests/stages/const_lengths.py` and `python3 tests/stages/arrays.py`.

`compiler/import_policy.rv` checks import forms before reading another
name, then validates named modules against the target and SDK.
`file_imports` consumes `engine` before reporting a duplicate and checks
canonical identities before aliases. `bootstrap/parser.rs` lends the
token array, updates the cursor on failure and installs the bindings
only after the entire import block succeeds. Keep the seed loop in
`bootstrap/compiler.rs` independent. Check token positions and file
boundaries with `python3 tests/compiler/aliases.py`.
Allow `use host;` for asynchronous embedded sources wherever `host fn`
is valid. `compiler/types.rv` and `compiler/module_access.rv` refer to
the same sibling `host` as typed wrappers. Keep the `rustv_modules`
alias in synchronous builds. Test single and multiple inputs with
`python3 tests/stages/host_functions.py`.
Compare diagnostics on all stages with `python3 tests/stages/fast_check.py`
and `python3 tests/stages/module_targets.py`.

`compiler/where_layout.rv` orders predicates by insertion point and
original ordinal. The staged `bootstrap/clauses.rs` moves each retained
token once, keeping the bound's original colon offset on the inserted
delimiter. Validate diagnostics with `python3 tests/stages/where_clauses.py`.

`compiler/unit_features.rv` reads the unqualified module name, selects
the fixed-length and predicate passes and visits exported traits. Use
`scanner::with_words` to share and restore the token vector. Keep the
three-token lookahead independent of the trailing `where` check. After
binding imports, `unit_declarations` schedules lengths, discovery, trait
linking and ordinary constants. `unit_diagnostics` limits errors across
files and checks layout before inference. Keep the seed in `compile_units`
in `bootstrap/compiler.rs` and compare multi-file messages with
`python3 tests/stages/source_diagnostics.py`. Run
`python3 tests/stages/const_lengths.py` and `python3 tests/stages/traits.py`.

`compiler/adapter_values.rv` adapts the built-in value templates and groups
SDK aliases from `bootstrap/library_types.api`. The staged driver caches
this immutable table on first use. Keep custom module adapters outside
the catalog and check the seed against all stages with
`python3 tests/stages/module_targets.py`.

`compiler/module_runtime.rv` prepares synchronous runtime fragments from
the compiler's own templates. Cache the prelude separately for local and
exported modules. Only change paths inside the iterator templates. Exercise
imports with `python3 tests/stages/synchronous_utf16.py` and
`python3 tests/stages/inline_modules.py`.

`compiler/module_output.rv` emits the synchronous wrapper, shared
runtime imports, embedded module adapters and entry point. The host
appends borrowed bodies on request to avoid copying the full SDK image.
Preserve the seed output in `bootstrap/synchronous.rs`, including newlines
used for source maps. Check all stages with `python3 tests/stages/module_targets.py`
and `python3 tests/stages/decimal_text.py`.

`compiler/module_access.rv` checks import conflicts before aliases and
applies target limits to canonical names. Native statistics take precedence
over target messages, then the synchronous subset. Type and value paths
share this check. `compiler/annotation_checks.rv` checks qualified types before const length names, returning a cursor one past the offending token. Include encoding in the synchronous import check even when no URL, Unicode or statistics types occur. Verify alias locations with `python3 tests/stages/capabilities.py`. For values the parser supplies worker availability and
a lazy spelling lookup. Keep the independent seed in `bootstrap/parser.rs`.
Run `python3 tools/contracts.py compiler.module_access` and
`python3 tests/compiler/aliases.py`.

`compiler/lock_command.rv` selects lock checks and stages all workspace
locks before publishing in order. An absent lock short-circuits digest
collection during verification. `bootstrap/lockfile.rs` owns temporary
files, checks for concurrent edits and publishes each lock atomically.
A failure during publication can leave earlier members updated. Check
`tests/compiler/{locks,workspaces}.py` and `tools/contracts.py compiler.lock_command`.

`compiler/project_tree.rv` formats the dependency tree using canonical
unit indices. The host supplies each ordered edge group and converts
native paths relative to the project or workspace root on demand.
Revisiting a target emits the alias but never repeats its descendants.
Check text, JSON and relocation with `tests/compiler/workspaces.py`.

`compiler/project_inputs.rv` selects explicit files or a single project
after removing a trailing build output pair. Preserve native operands by
index. The host resolves paths and verifies the selected lock. It also
supplies canonical identity for test discovery, so the source limit counts
only distinct files. Check with `tests/compiler/{projects,locks}.py` and
`tools/contracts.py compiler.project_inputs`.

`compiler/workspace_plan.rv` consumes the package operand before
interpreting `--locked` and `--workspace`. Pass indices back to
`bootstrap/workspace/group.rs` to keep OS paths intact. Check every
canonical member path and register every name before verifying locks
for the selected projects. A filter must never hide a duplicate name.
Run `python3 tests/compiler/workspaces.py` with all three stages.

`compiler/driver_commands.rv` separates the outer image and JSON check
requests from normal command selection. Keep the former out of nested
compiler invocations. Resolve portable inventory queries before program
lists and Rust hosts. `bootstrap/compiler.rs` passes only the command
and option facts to RustV, retaining OS strings for paths and forwarded
arguments. The independent seed lives in `bootstrap/driver_seed.rs`.
Check `python3 tools/contracts.py compiler.driver_commands --stage 2`,
`tests/stages/capabilities.py` and `tests/stages/source_diagnostics.py`.

`compiler/driver_build.rv` selects the post-export mode, incremental
directory and native host layout. Read the explicit directory even for
forced builds to diagnose missing, repeated or invalid operands. Check
mode ignores inherited directories. Keep the target lookup lazy and
diagnose malformed standalone host options first. Compare
`tests/stages/incremental.py`, `tests/stages/launch_plan.py` and
`tests/contracts/compiler/driver_build.rv` against the independent seed.

`compiler/driver_sources.rv` selects runtime sites, output path checks,
diagnostic sources, complete type checks and the final translation.
Validate source maps before opening inputs. Check the entry point after
source compilation and reject external imports after translation.
`bootstrap/driver_seed.rs` supplies the independent stage-zero plan.
Run `python3 tools/contracts.py compiler.driver_build compiler.driver_sources`
and `python3 tests/stages/source_diagnostics.py` after changing the order.

`compiler/driver_link.rv` chooses the backend, native library strategy,
shared SDK search paths, package file names and incremental mode after
target selection. Keep paths as OS strings in `bootstrap/compiler.rs`.
Only the installed bundle honors `RUSTV_RUNTIME_SDK`. Test the independent
plan in `bootstrap/driver_seed.rs` against later stages with
`python3 tools/contracts.py compiler.driver_link compiler.entrypoints`
and `python3 tests/stages/incremental.py`.

`compiler/backend_labels.rv` rewrites generated identifiers inside quoted
backend diagnostics. Consume complete result wrappers iteratively. Split
ASCII words only at valid byte boundaries and apply `module_display` after
the generated prefixes are removed. Compare the independent formatter
in `bootstrap/diagnostics.rs` with `python3 tests/compiler/diagnostics.py`
and `python3 tools/contracts.py compiler.backend_labels`.

`compiler/backend_excerpts.rv` selects source tokens and bounded Unicode
windows. `bootstrap/diagnostics.rs` holds per-file position checkpoints
across backend errors. Reuse `diagnostic_position` for text and structured
diagnostics. The reader returns 256 at EOF and slices only at original
scalar boundaries. Run `python3 tools/contracts.py compiler.backend_excerpts`
and `python3 tests/stages/source_diagnostics.py`.

`compiler/backend_messages.rv` selects backend error headlines, related
locations and suggested edits. `bootstrap/diagnostics.rs` extracts JSON,
checks source locations and retains the seed rules. Compare both SDK
modes because generated JSON record traits and private engine fields
can differ. Run `python3 tools/contracts.py compiler.backend_messages`
and `python3 tests/stages/detailed_errors.py`.

`compiler/bundle_paths.rv` selects Linux SDK libraries, emits launchers
and bounds the staged file count and size. Keep path decoding, metadata
and file publication in the host. See the application packaging notes
in `projects.md`.

`compiler/benchmark_reports.rv` checks `rustv-bench-1` fields through the
driver document accessors and keeps original sample order on disk.
The middle pair can total 65 bits. Compare scaled pairs in base 2^32
to keep all products exact through the CLI limit of 1,000,000 percent.
`timing_total` converts both limbs separately and rounds the 65-bit sum
once for display. `timing_record` returns the run even for incomplete
input. The host transfers its case map by value on each call. Keep
`bootstrap/benchmark_seed.rs` independent and share only path, file and
process operations in `bootstrap/benchmark.rs`.
Run `python3 tools/contracts.py compiler.benchmark_reports --stage 2`
and `python3 tests/stages/benchmark.py` for cross-stage report exchange.

`compiler/bundle_plans.rv` reads `bundle` switches by original argument index. Keep `-o` and `--executable` on `_launch_take` so the next token is consumed verbatim. Repeated library and notice options reject switches and empty operands. Only host library names need UTF-8 conversion during planning. The seed in `bootstrap/bundle.rs` retains its own parser. RustV uses the driver JSON writer to encode the
dependency and publication plans. `bundle_project` sorts by dependency key and original slot before assigning labels. `bundle_notices` prefers the installed license tree to the registry fallback. Registry notice prefixes accept suffixes without a separator, unlike `library_notice`. Preserve sorted host maps, user list
order and all control escapes. Decode both `bundled` and `host` before
publishing either output. The RustV plan checks supplied names and
loader presence, selects the launcher, executable and library locations
and chooses the helper build mode. Include the executable and copied
libraries as well as staged assets when comparing to the 8 MiB threshold.
An executable alone can dominate checksum time. The host retains native file handles
and checks staged paths. Run
`python3 tools/contracts.py compiler.bundle_plans --stage 2` and
`python3 tests/stages/application_bundle.py`.

The bundled Linux driver also uses `compiler/driver_receipts.rv` for
reuse exclusions, asset deferral and the versioned input order. Only
the bundled build uses these rules. The adapter in `bootstrap/build_reuse.rs`
reads native values by index, streams their original bytes and adds
the SDK digest. Exercise `tests/contracts/compiler/driver_receipts.rv`
and `tests/compiler/build_reuse.py` when changing this boundary.
`compiler/receipt_target.rv` selects direct or adjacent writes. For
non-UTF-8 output directories, the Linux adapter passes the backend
a UTF-8 alias in a private temporary directory. Keep the actual file
beside its final destination so publication still uses one rename.
`compiler/receipt_tree.rv` selects root libraries and walks the SDK with
an explicit stack. Preserve the version-one order of metadata fields,
per-directory byte ordering and the original spelling of file links.
Failure to inspect any input disables reuse. Exercise
`tests/contracts/compiler/receipt_tree.rv` and `tests/compiler/build_reuse.py`.

`compiler/check_plan.rv` orders `check` options for plain and JSON
diagnostics. A plain check takes `--lib` before `--for`. A JSON check
takes the target first and requires either `--fast` or a target.
`bootstrap/check_options.rs` keeps the original OS strings and looks
up targets, including installed SDK features. The language server calls
`_check_for` with its transport arguments to remove only the target pair. Pass workspace switches on
to `Group::load` before diagnosing unknown project flags. Compare both
interfaces with `python3 tests/stages/fast_check.py` and `python3
tests/stages/source_diagnostics.py`. Run `python3 tools/contracts.py
compiler.check_plan --stage 2` to cover duplicate and missing operands.

`compiler/emit_plan.rv` consumes a prefix of `emit-sync` or `emit-module`
arguments. `compiler/build_options.rv` selects the `build` prefix, validates
the expanded argument list and chooses synchronous, host and ABI modes.
The resolver still receives `--locked` and editor buffers imply `--sdk-only`.
Pass only the option words to RustV. Drain the returned prefix
once and retain the original OS strings for file names. Keep the Rust
seed in `bootstrap/emit_options.rs` independent. Compare accepted options,
remaining paths and diagnostics with `make check-bootstrap-fixtures`. Run `python3
tools/contracts.py compiler.emit_plan compiler.build_options --stage 2` for generated options. Keep missing and
invalid operands in the trial loop. In particular, missing and empty
`--sdk-module` names take different branches with the same diagnostic.

`compiler/editor_names.rv` indexes keys, declaration tokens, local names
and method bodies in one pass. `bootstrap/lsp/index.rs` builds the index
on first use. A new document starts empty even when it reuses a token
prefix. Drop the index on namespace changes. Resolve implementation
imports on each request so an alias can move between packages without
a text edit. Check `compiler.editor_names` and `tests/compiler/lsp.py`.

`compiler/editor_protocol.rv` handles framing and local URI escapes. `compiler/editor_requests.rv` selects the operation and emits result or error envelopes. Preserve numeric ID spelling and use `driver_quote` for text IDs and errors. `compiler/editor_changes.rv` shares cursor and edit position checks. The Rust driver keeps the open-file map and supplies its platform index limit. `compiler/editor_scope.rv` computes token ranges and binding visibility. `bootstrap/lsp/index.rs` supplies source tokens and stores the selected definitions. `compiler/editor_snapshot.rv` validates frontend rows with the manifest name grammar. The host checks filesystem paths and commits complete package maps. `compiler/editor_diagnostics.rv` selects the SDK-only check and builds diagnostics. Keep process management, source lookup and the ordered result set in `bootstrap/lsp/check.rs`. `compiler/editor_calls.rv` builds completion items and signatures, identifies type positions and locates call and record labels. The index still supplies candidate definitions. `compiler/editor_fixes.rv` plans imports, replacements and semicolon edits, screens CLI hints and rebuilds each changed file. `bootstrap/lsp/fixes.rs` owns project checks and file writes. `compiler/editor_bounds.rv` selects completion slots and plans generic bound edits using the host token, symbol and import tables. `compiler/editor_rename.rv` plans and verifies rename edits against the indexed snapshots. Reject the entire workspace edit if a declaration is ambiguous or a dependency would change. `compiler/editor_search.rv` ranks workspace symbols, reads binding reports and formats inlay hints. Keep file discovery and snapshot caching in `bootstrap/lsp/search.rs` and `bootstrap/lsp/hints.rs`. `compiler/editor_features.rv` orders document symbols and references and builds hovers, highlights and formatting replies. The index resolves candidates and the catalog supplies record fields. `compiler/editor_actions.rv` validates requested fixes against the server snapshot and the current token. The host translates positions and supplies the existing edit builders. `compiler/editor_traits.rv` selects the traits behind a receiver, expands parent bounds and excludes conflicting completions. The host maps the resulting names back to open files. `compiler/editor_types.rv` resolves receiver chains and declaration types up to depth 32. The host looks up definitions and switches the source buffer before following an alias or signature. `compiler/editor_names.rv` selects local bindings, imported names and enum owners. The RustV `EditorKey` is the identity in the project index and rename sets. Keep seed variants in the same order, including the binding URI and token index. Only the Rust seed declares its own copy. Resolve parameter references, spelling filters and method contracts in `compiler/editor_names.rv`. A module alias is local to its importing file. Skip spelling checks for modules because aliases can differ across files. Keep `editor_argument_items` and `editor_signature` on the same parameter-name parser so defaults never leak into suggestions. Use `editor_field_receiver` for standard-library fields, with independent callbacks for binding initializers, standard symbols and API outputs. `compiler/editor_completions.rv` decides whether constructors keep their call signatures or give way to type annotations. `editor_completion_result` consumes each sorted suggestion once. `editor_bound_choices` uses the compiler's `suggest_builtin` rule and suppresses already active or conflicting traits before rendering a label. `compiler/editor_declarations.rv` plans the editor's header and body limits, symbol kinds, receiver bindings and private constructors. `bootstrap/lsp/index.rs` maps each role onto source text and the existing method and variant inventories. Check `tests/contracts/compiler/editor_declarations.rv` and `tests/compiler/lsp.py` on complete and truncated signatures. `compiler/editor_index.rv` walks balanced and unfinished token streams for imports, declaration headers, callbacks, match patterns and conditional locals. It consumes the shared method positions once per document. The host applies steps in source order. Only the Rust seed still walks the tokens in `collect_seed`. Exercise `tests/contracts/compiler/editor_index.rv` and `tests/compiler/edit_sessions.py`. Use the same declaration ordering for `editor_rename_family`. The RustV pass fails an entire rename if any affected member is ambiguous or outside the project. `compiler/reference_page.rv` renders project API links and escaped HTML from the same indexed items and ordered trait links as JSON. Both stages use the same static frame, CSS and JavaScript. `compiler/reference_index.rv` assigns IDs in source order, sorts the visible items, connects trait relationships and emits the JSON snapshot. The host supplies symbol identities and source positions. Keep the input borrowed for position lookups and share one row table per open document. The native adapter owns bounded reads, UTF-8 validation and OS path normalization. Use `python3 tests/compiler/lsp.py build/rustv2 --catalog` and `compiler.editor_protocol`.

`compiler/driver_json.rv` reads compiler and editor messages. Preserve
number spellings, reject duplicate decoded keys after reading the value
and count nesting from depth zero. This differs from the public dynamic
JSON API. Keep the active array or object outside the stack of parents
to avoid copying earlier siblings. `bootstrap/json_document.rs` checks
the UTF-8 boundary and lends Rust callers references into the result.
The independent `bootstrap/json.rs` seed is also the reference for
[the driver JSON comparison](../tests/programs/runtime/driver_json.rv)
in `make check-bootstrap-fixtures`.
Run `python3 tools/contracts.py compiler.driver_json --stage 2`.

- `compiler/test_reports.rv` groups statement probes by line and branches
  by starting token and arm. Register each file at the process-wide probe
  offset. Validate the entire hit map before collecting a case. Only
  aggregate counters cross workspace boundaries. `bootstrap/test_coverage.rs`
  keeps path handling and the independent seed counters. Verify all stages
  with `python3 tests/stages/test_coverage.py` and `compiler.test_reports`.

- `compiler/source_sites.rv` resolves runtime, assertion and explicit error sites
  in one byte scan per table. Write scalar columns back in parser registration
  order. `bootstrap/source_sites.rs` lends source and token buffers and supplies
  a basename except for the test harness. `bootstrap/parser.rs` retains the
  stage-zero emitters and registers a site only when locations are enabled.
  Compare `python3 tests/stages/runtime_sites.py` and
  `python3 tools/contracts.py compiler.source_sites --stage 2`.

- `compiler/local_writes.rv` recognizes direct local assignments. Only mutable destinations and ordinary local sources enter the fast path. Bindings stay in the driver, which records access and asks the type graph whether to snapshot. Tracing and counter guards use the full parser. Test `python3 tools/contracts.py compiler.local_writes --stage 2` and `python3 tests/stages/value_transfers.py`.
- `compiler/statement_ends.rv` walks blocks in `statement_block`. Skip flow operations on elided bodies and bound transfers at the first statement only for nested scopes. The parser retains the mutable scope, output and cleanup stack. Preserve the failing statement cursor and check `python3 tests/stages/recovery.py`. The same module distinguishes indexing from a following comprehension, tuple or closure. A standalone branch needs no semicolon. Preserve the distinct newline behavior for a block tail. A discarded final expression can inform both the discarded-result warning and the semicolon diagnostic with one type lookup. Compare `bootstrap/syntax_seed.rs` with `python3 tools/contracts.py compiler.statement_ends --stage 2` and `python3 tests/stages/control_paths.py`.
- `compiler/statement_values.rv` checks reserved names and length conflicts before dispatching a binding to the pattern reader. `exit_target` selects the flow action and operand type before parsing a transfer. Keep the loop break event even on an invalid value break so recovery sees the original control flow. `exit_statement` places cleanup before a bare jump and uses the saved value expression otherwise. Limit closure return hints to the expression span and keep transfer decisions from overriding an active callback or local try. Verify `python3 tools/contracts.py compiler.statement_values --stage 2` and `python3 tests/stages/value_transfers.py`.
- `compiler/record_fields.rv` builds field declarations, constructor arguments and decoder keys. Sort decoded aliases with `escape_step` but keep the original tokens in generated readers. CSV alias pairs retain declaration order. `render_record_definition` consumes the validated slots once for constructor, JSON and CSV output. Check constructor order before rejecting an empty CSV schema. Only the cell bounds are deduplicated and sorted. Keep `bootstrap/syntax_seed.rs` independent. The parser retains type inference, layout IDs and browser metadata. Compare `tests/contracts/compiler/record_fields.rv`, `tests/stages/schema_migration.py` and `tests/stages/csv_typed.py` with the Rust seed.
- `compiler/array_arguments.rv` selects a length slot from the resolved callee and separates types, holes and length expressions. Ask about shadowing only for prelude names. `bootstrap/collection_literals.rs` supplies inference graph IDs, constant evaluation and the cursor on errors. Test `tests/contracts/compiler/array_arguments.rv` and `python3 tests/stages/const_lengths.py` with the three compilers.
- `compiler/collection_types.rv` reads array, list, set and map constructors. `collection_head` checks each explicit type with `literal_step`, consumes the opening bracket or both parentheses and chooses the body reader. Keep failed reads at their reported cursor and consume a wrong delimiter exactly once. `tests/stages/collection_literals.py` checks error locations across all stages. Check for local bindings and user constructors that shadow `push` or `list_len` before calling `local_list` in `compiler/transfers.rv`. `bootstrap/collection_literals.rs` registers type IDs and stores the final read position. Compare `tests/stages/value_transfers.py` and `tests/contracts/compiler/collection_types.rv`.
- `compiler/iteration_blocks.rv` reads `for` and `for let` headers. Advance over each opaque host pattern before checking for a separator or `in` so a tuple's inner comma cannot introduce a second binding. The same module chooses lazy iteration, validates ranges and places the binding setup, guard and collection sink around each body. Keep the block inline so `?` and loop exits still reach the enclosing scope. `bootstrap/parser.rs` owns scope and type IDs. Compare `tests/contracts/compiler/iteration_blocks.rv` and `tests/stages/collection_literals.py` across all stages.
- `compiler/argument_labels.rv` distinguishes a single colon from a qualified path. Check duplicate labels against the positional prefix until the first label allocates an order table. Consume the offending token before reporting a misplaced value. Keep the browser label offset in `bootstrap/named_arguments.rs`. Run `python3 tests/stages/named_arguments.py` and `python3 tests/stages/standard_labels.py`.
- `compiler/runtime_calls.rv` classifies calls and named references together. Check target restrictions before reporting a missing asynchronous runtime. Declared callbacks precede Lantern’s last slot and the selected operation. The native, HTTP and engine defaults apply only without an operation. `callback_plan` rejects loans to jobs and servers before testing for a stored value. Actions take precedence over forwarding. Only matching loans can relay directly. Record trace spans before `callback_boundary` checks trailing tokens. `thread_argument` checks all spawn inputs and non-callback job inputs. Call `runtime_count` before reordering labels and `library_count` after adding the method receiver. Keep the final signature check and its cursor reset in `read_arguments`. Keep `bootstrap/syntax_seed.rs` independent and compare `python3 tools/contracts.py compiler.runtime_calls --stage 2` with `python3 tests/stages/standard_calls.py`.
- `compiler/callable_inputs.rv` separates owned functions from callback parameters and local lists. For direct calls, `compiler/callbacks.rv` selects callbacks before functions, and locals before mutations when no declared function matches. A shared `intrinsic_cast` check respects functions and constructors with that name. Run `python3 tools/contracts.py compiler.named_invocations --stage 2`. `compiler/call_values.rv` checks explicit casts and option/result constructors before consuming their payload. Defer a local name to declaration analysis, check ordered SDK parameters immediately, then resolve associated, variant, stored and direct calls. Test with `python3 tools/contracts.py compiler.typed_invocations --stage 2` and `python3 tests/stages/type_arguments.py`. `compiler/cleanup.rv` selects the local propagation target before foreign conversions and requests probes after recording the payload. A local `try` adds a label without creating a callable boundary. `defer` registers its site only after its body and captures succeed. Check `python3 tools/contracts.py compiler.attempt_values --stage 2` and `python3 tests/stages/defer.py`. `compiler/invocations.rv` selects special call grammars, borrowed reads and the final entry. Check declared directness before library and prelude proofs. Register assertions before runtime sites and only for an entry that uses them. Exercise `python3 tools/contracts.py compiler.call_entries --stage 2` and `python3 tests/stages/direct_calls.py`. `compiler/callbacks.rv` emits the public and hidden entries for recursive callbacks with the same `Send` policy. Only the asynchronous cycle needs the parameter list. `compiler/function_headers.rv` shares receiver recognition with the signature prepass. Trait declarations require `self`, while an inherent method may begin with a mutable ordinary parameter. The same module emits the scalar body and wrapper together. Check `compiler.function_inputs` and `tests/stages/traits.py`. `compiler/scope_bindings.rv` defines the six slot kinds shared by the later parser, captures, assignment and call lookup. The seed keeps the corresponding enum in `bootstrap/parser.rs`. An action borrows ordinary locals. A read-only capture freezes writable callbacks. Verify `compiler.scope_bindings`, `tests/stages/function_values.py` and `tests/stages/value_transfers.py`. `compiler/callbacks.rv` selects borrowed callback arguments, including explicit type arguments and error helper sites. `bootstrap/parser.rs` records the parameter use and semantic types. Check `compiler.callback_operand`. Verify `python3 tools/contracts.py compiler.relay_entries --stage 2` and `python3 tests/stages/function_values.py`. Ask for a factory result only on declared unbound names. Borrow a writable action for one call and reject a borrowed spawn before reading its arguments. Preserve the trailing comma in the stored call tuple and leave the future for the scheduler. Run `python3 tools/contracts.py compiler.callable_inputs --stage 2` and `python3 tests/stages/function_values.py`.
- `compiler/function_references.rv` calls `reference_arguments` in RustV. Keep the normal arity diagnostic for stale callback slots. The parser supplies an optional error site and resolves engine input names only for synchronous stored references. The independent Rust seed lives in `bootstrap/function_values.rs`. Check `python3 tools/contracts.py compiler.function_references --stage 2` and `python3 tests/stages/function_values.py`.
- `compiler/cleanup.rv` renders deferred bodies and consumes the cleanup plan directly. The parser supplies captures and active site numbers. A block tail unwraps the nested result bindings. A value carried by `return` or `break` is evaluated once before the first action. The independent Rust seed in `bootstrap/cleanup.rs` must emit identical synchronous and async code. Check `python3 tools/contracts.py compiler.cleanup_code --stage 2` and `python3 tests/stages/defer.py`.
- `compiler/task_bodies.rv` checks scheduler availability, emits the call before moving a future into its child task, and wraps the body so return and propagation cannot bypass the join. The parser gives each callback a fresh spawn flag. Only the outer function takes shared parameters in declaration-independent sorted order. Run `python3 tools/contracts.py compiler.task_bodies --stage 2` and `python3 tests/stages/function_values.py`.
- `compiler/constructor_paths.rv` separates the declaration key from the emitted generic path. Only positional variants enter ordinary argument evaluation. The driver instantiates field signatures and records the finished span. Keep native enum spelling in synchronous host and engine modules. Run `python3 tools/contracts.py compiler.constructor_paths --stage 2` and `python3 tests/stages/private_fields.py`.
- `compiler/function_headers.rv` checks names, generic entry points, supported return types and declaration visibility. A receiver has its own namespace. Only async outputs may need callable coercions. Emit a private host wrapper even for unused declarations so the host signature is checked. Compare `tests/contracts/compiler/function_headers.rv`, `tests/stages/host_functions.py` and `tests/stages/trait_defaults.py`.
- `compiler/default_relays.rv` forwards type and length arguments and emits default parameter helpers. Keep `mut` on the local that evaluates the body, wrap every supplied defaultable argument in `Some` and pass the receiver exactly once. The driver still parses expressions in declaration order, binds names and emits callback wrappers. Compare `tests/contracts/compiler/default_relays.rv` and `python3 tests/stages/default_arguments.py` at each stage.
- `compiler/parameter_slots.rv` checks defaults and renders both internal and external names. The driver parses a default in the scope of earlier parameters before adding the binding. Keep duplicate diagnostics identical on a signature cache hit. Run `python3 tools/contracts.py compiler.parameter_slots --stage 2` and `python3 tests/stages/default_arguments.py`.
- `compiler/module_items.rv` orders top-level declarations. `Next` reads data modifiers, `Prefix` consumes the keyword before target checks and `DisplayName` uses the decoded name for coverage. Keep the per-item trace and ABI state in `bootstrap/parser.rs`. Run `python3 tools/contracts.py compiler.module_items --stage 2` and `python3 tests/stages/test_coverage.py`.
- `compiler/folding.rv` reads the binary operand sequence, then checks and folds in precedence order. The one-operator case avoids allocating lists. In `bootstrap/expression_ir.rs` the driver supplies typed operands, constraints, flow boundaries and source sites. Run `python3 tools/contracts.py compiler.binary_terms --stage 2` and `python3 tests/stages/operator_order.py`.
- `compiler/pattern_items.rv` shares the pattern reader's delimiters with parenthesized expressions and distinguishes a one-element tuple by its comma. `bootstrap/parser.rs` provides typed child expressions. Later stages also share the RustV name, token diagnostic and tuple printers. Run `python3 tools/contracts.py compiler.group_values --stage 2` and `python3 tests/stages/tuples.py`.
- `compiler/closure_headers.rv` reads callback pattern lists, input and return annotations, checks arity before the return type, and chooses capture, Send and tuple conventions. The driver creates graph nodes and delegates each pattern or type to its reader. Run `python3 tools/contracts.py compiler.closure_headers --stage 2` and `python3 tests/stages/closure_types.py`.
- `compiler/argument_items.rv` separates labels from qualified value paths, looks up the parameter before reading each value and handles trailing commas and error cursors. The driver keeps `Order` for slot lookup, callback tracking and editor positions. Run `python3 tools/contracts.py compiler.argument_items --stage 2` and `python3 tests/stages/named_arguments.py`.
- `compiler/assignment_paths.rv` walks writable fields and indices. The driver supplies binding facts and updates the type graph in source order. Keep the last index separate only for a store. The seed keeps its own `place_path` for comparison. Run `python3 tools/contracts.py compiler.assignment_paths --stage 2` and `python3 tests/stages/indexed_reads.py`.
- `compiler/spawn_calls.rv` checks feature access and the scheduler before consuming the target. Decorate the call with test and trace sites after reading the arguments, then schedule the returned future. Keep `bootstrap/syntax_seed.rs` in step with the error cursors. Check `python3 tools/contracts.py compiler.spawn_calls --stage 2` and `python3 tests/stages/runtime_sites.py`.
- `qualified_value` in `compiler/module_access.rv` reads aliases, native paths and standard items against the same imports as type annotations. Native calls consume every dotted name, while standard items leave the next field for the receiver. Check `python3 tools/contracts.py compiler.qualified_values --stage 2` and `python3 tests/stages/module_targets.py`. Preserve interpolation cursors on malformed paths.
- `store_head` in `compiler/statement_values.rv` joins split mask and shift updates only after reading the place. Set transfer before the RHS but check the operator afterwards. Both the local shortcut and general assignment call `store_check` in `compiler/instructions.rv` to feed the same constraint actions into `bootstrap/inference.rs`. Run `python3 tools/contracts.py compiler.store_statements --stage 2` and `python3 tests/stages/bit_updates.py`.
- `compiler/local_bindings.rv` reads simple local annotations and initializers, preserving the reader cursor on error. Use the expected type for the slot but retain the actual type for the graph edge. Only unannotated mutable initializers borrow a binding slot. Check `python3 tools/contracts.py compiler.local_bindings --stage 2` and `python3 tests/stages/receiver_types.py` against `bootstrap/parser.rs`.
- `compiler/statement_results.rv` emits expression statements and shares one inferred type between discarded-result lints and final-semicolon hints. `bootstrap/syntax_seed.rs` mirrors statement effects. Resolve lint candidates only after inference, and never offer an automatic edit for `unused-result`. Compare `python3 tools/contracts.py compiler.statement_results --stage 2` and `python3 tests/stages/detailed_errors.py`.
- `compiler/flow_checks.rv` joins deferred type checks with reachable close events from `compiler/flow.rv`. Each close consumes its discarded-expression candidate, even without an expected type. Keep the Rust seed in `bootstrap/flow.rs` and compare `python3 tools/contracts.py compiler.flow_checks --stage 2` and `python3 tests/stages/control_paths.py`.
- `compiler/conditionals.rv` emits `if` chains iteratively. Keep failed-arm probes before the next guard and preserve the implicit unit path when no `else` is present. Only the first standalone guard may be folded into a counter update. `bootstrap/parser.rs` keeps expression and block scopes and sends flow and type constraints. Test with `python3 tools/contracts.py compiler.conditionals --stage 2` and `python3 tests/stages/test_coverage.py`.
- `bound_hint` in `compiler/parameters.rv` uses the same implication rules as the type checker and the same spelling distance as other diagnostics. Keep it beside `bound_ancestors` so the per-component build sees the parent callback signature. Include adjacent requirements on both sides and their parents. Keep the ordered built-in catalog from `bootstrap/constraints.rs` and omit unavailable imports, implied bounds, conflicts and cycles. The language server checks the same proof, allowing all built-in imports during completion. Reproduce with `tests/stages/spelling.py`, `tests/stages/supertraits.py` and `python3 tests/compiler/lsp.py build/rustv1`.
- `compiler/usage_rules.rv` checks references after collecting all source files. Prefer a local signature even at arity zero. Check the selected target before the playground fallback, and keep independent type errors within the caller's limit. `bootstrap/constructor_checks.rs` lends the symbol tables and named field offsets to later stages. `bootstrap/declarations.rs` retains the seed. Run `python3 tools/contracts.py compiler.usage_rules compiler.constructors` and `python3 tests/stages/source_diagnostics.py`.
- `compiler/source_discovery.rv` visits source symbols in order using absolute token spans. Preserve enclosing implementation parameters and applied trait ranges for associated types. Require adjacent identical free-function headers before reusing a layout. Keep inference IDs and body sites distinct. The driver in `bootstrap/declarations.rs` installs each entry and returns token ownership before constant folding. Reproduce with `tests/stages/associated_types.py`, `tests/stages/default_arguments.py` and `tests/stages/function_values.py`.
- `compiler/parameter_scope.rv` checks the parsed header before registering ordinary parameters and constant lengths. Keep inherited numeric conflicts ahead of shadowing, and keep the first angle bracket out of the applied-bound check. Retain source names beginning with `rv_` by removing exactly one compiler prefix. Check `tests/stages/const_lengths.py`, `tests/stages/supertraits.py` and `tests/stages/where_clauses.py`.
- `compiler/trait_receivers.rv` walks parents depth first in source order for method resolution and associated type installation. Stop at the second method match and retain both provider names for the diagnostic. Skip repeats in inheritance diamonds, including shared ancestors across roots. Keep the seed walk in `bootstrap/supertraits.rs`. Check `tests/stages/supertraits.py`, `tests/stages/associated_types.py` and `tests/stages/traits.py`.
- `compiler/trait_bodies.rv` drives member parsing for traits, trait implementations and inherent methods. Rebind parameters before each member. Keep distinct source positions for types and methods. Check associated types first, then method labels, then substituted signatures, with missing definitions at the closing brace. `bootstrap/implementations.rs` owns the mutable cursor, type graph and trace. Exercise `tests/contracts/compiler/trait_bodies.rv`, `tests/stages/traits.py` and `tests/stages/trait_defaults.py`.
- `compiler/trait_applications.rv` counts positional arguments separately from associated types and patches only a matching trait in an emitted bound. Let `bootstrap/implementations.rs` read each type with the regular parser to preserve inference and diagnostic positions. Check imports in `bound_import_issue` for parameters, parents and associated types. Run `tests/stages/generic_traits.py` and `tests/stages/associated_types.py`.
- `compiler/alias_option.rv` locates alias declarations and resolves the outer type of sparse JSON fields. Store the formal slot before applying arguments at each use. The explicit pending list handles long chains and a provisional non-option ends cycles during lookahead. Follow `tests/programs/types/alias_json.rv` with `tests/stages/type_aliases.py` and `tests/browser/type_aliases.cjs`.
- `compiler/alias_declarations.rv` checks alias parameters, collects unqualified dependencies and renders the declaration. Treat a marked array length as a parameter use and keep its const declaration. Check for cycles against aliases already recorded in `bootstrap/declarations.rs` before consuming the semicolon. Records and enums stop the search. Exercise `tests/contracts/compiler/alias_declarations.rv`, `tests/stages/type_aliases.py` and `tests/stages/const_lengths.py`.
- `compiler/enum_declarations.rv` reads variant bodies and retains each constructor shape for later checks. Keep unit variants distinct from empty tuples and empty named payloads. `bootstrap/parser.rs` still parses each field type on the shared inference cursor and records `ord` and `hash` constraints. Check `tests/contracts/compiler/enum_declarations.rv`, `tests/stages/pattern_coverage.py` and `tests/stages/ordered_types.py`.
- `compiler/named_fields.rv` indexes the declaration labels once per named literal. `Expect(some(slot),at)` addresses a constructor input. `Expect(none(),at)` addresses the base. An unknown label stays in the supplied names for the declaration checker. Later stages reuse the catalog’s label list in literals, positional calls, record definitions and pattern type checks. Keep the original token positions for shorthand reads and explicit values. `bootstrap/parser.rs` retains the closing brace check and supplies nested expressions, local bindings and type constraints. Reproduce with `python3 tools/contracts.py compiler.named_fields --stage 2` and `python3 tests/stages/named_arguments.py`.
- `compiler/operators.rv` decodes the same fixed-size lookahead for expressions, constant evaluation, statements, formatting and the playground. `bootstrap/ir.rs` passes at most three bytes per token without allocating strings. Reject longer tokens as a whole and preserve the `&& let` boundary. Stage zero retains independent decoding. Check `python3 tools/contracts.py compiler.operators --stage 2` and `python3 tests/stages/bit_updates.py`.

- `compiler/constants.rv` collects constant declarations and resolves forward references on an explicit stack. `compiler/constant_values.rv` stores integers as low bits and tests signed magnitudes before arithmetic. A skipped Boolean branch still checks names and types. The Rust bridge restores the original token vectors before reporting failures or compressing declarations. Keep the independent stage-zero evaluator in `bootstrap/constants.rs`. Compare with `python3 tests/compiler/constants.py` and `python3 tools/contracts.py compiler.constants --stage 2`.

- `compiler/constructors.rv` checks payloads, field names, arities and uncovered variants after collecting declarations. `bootstrap/constructor_checks.rs` lends the sorted field maps one entry at a time. Unknown fields are reported in source order. `compiler/spelling.rv` ranks candidates and suppresses tied suggestions. Run `python3 tests/compiler/declarations.py`, `python3 tests/stages/spelling.py` and `python3 tools/contracts.py compiler.constructors`.

- `compiler/deferred_reads.rv` merges named fields and projections in constraint order. `Graph::defer_read` reserves a new direct edge, and `infer_types` enumerates unresolved projections in increasing order. Neither queue may be reordered. `replay_deferred` owns the links during the pass. Extend them for terms added by the resolver before forwarding a result through the target variable. `linked_type` in `compiler/inference.rv` follows both borrowed graph slices and RustV lists. A missing member retires its edge, while a blocked field keeps its slot for the next pass. The Rust seed sorts the combined input independently. Run `python3 tools/contracts.py compiler.deferred_reads compiler.inference --stage 2` and `python3 tests/stages/inference_graphs.py`.

- `compiler/type_hints.rv` filters unsolved names before module display and assembles plain and JSON binding reports. Byte ranges index the original file, columns count Unicode scalars. Keep the independent Rust reader in `bootstrap/type_report.rs` for stage zero. Check `python3 tests/compiler/type_report.py` across all three stages.
- `compiler/diagnostic_spans.rv` indexes sorted byte ranges for source
  diagnostics. Reuse `trace_split` for lookup and fall back to the original
  bytes between tokens. `diagnostic_members` collects failing packages in
  selection order, including a host requirement from any member. The
  editor uses `diagnostic_rows` without the `rustv-check-v1` envelope.
  Compare the seed in `bootstrap/source_diagnostics.rs` with later stages
  using `python3 tests/stages/source_diagnostics.py` and
  `python3 tools/contracts.py compiler.diagnostic_spans --stage 2`.

- `compiler/type_diagnostics.rv` reads the interned `TermTable` for hints and errors. Compare symbol slots before visiting the shared argument ranges. `Iterator(0)` displays its item while built-in views hide it. Only solved roots and parameter spellings need parser callbacks. Reserve the 192-node display budget before visiting arguments. Type comparison has no display budget. The compiler chooses the outer record or inner types and checks semicolon removal before suggesting propagation. Verify with `python3 tools/contracts.py compiler.conflict_advice --stage 2` and `python3 tests/stages/source_diagnostics.py`. An edit requires all leaves to be known, while declaration checking skips opaque host leaves. Compare all stages with `python3 tests/stages/inference_holes.py` and `python3 tools/contracts.py compiler.type_diagnostics`.

- `apply_operand` in `compiler/inference.rv` consumes the term, constraint
  and inference request tables when applying `OperandAction`. Keep ownership
  across the call to avoid copying growing lists. Reuse `operand_projection`
  for method and callable inputs, and `operand_requirement` for field and
  call checks. `bootstrap/inference.rs` supplies parameter membership and
  retains the independent seed. Verify `compiler.inference` and run
  `python3 tests/stages/inference_graphs.py`.

- `compiler/inference.rv` builds function terms with the output last, projects pending inputs and outputs from the same variable and requires only the inputs of stored async functions to be sendable. `Graph::callable_parts` in `bootstrap/inference.rs` adapts the shared term table. Test with `compiler.callable_slots` and `tests/stages/closure_types.py`. `TypeNeeds` tracks open variables, binding spans and empty option literals. `demand_type` consumes only the literal's current outer token. A read through a later variable can share its ID. `missing_types` checks the solved graph, chooses one error per root and literal, and looks for a binding for each annotation hint. Preserve right-to-left traversal of type arguments and literal priority. `compiler/inference_issues.rv` locates the first token of an over-expanded alias, checks resolved bit casts and keeps the first problem at each of the earliest 64 offsets. Run `python3 tools/contracts.py compiler.inference_issues --stage 2`. Test `python3 tests/stages/inference_holes.py` and `python3 tools/contracts.py compiler.inference`. The same file shares `select_projection` between immediate reads, constraint solving and deferred field replay. `bootstrap/compiler.rs` maps term kinds and projections once per read. Loan the argument slice synchronously to avoid copying a tuple or function signature. Keep the Rust seed in `bootstrap/inference.rs` in sync and run `python3 tests/stages/inference_graphs.py`.

- `compiler/value_checks.rv` validates concrete operands at first use and after inference. `operand_report` checks known array indices, declaration parameters, structural comparisons and propagation destinations in that order. `expression_type` accepts only exact cache spans before trying a local or literal and repeats that lookup after a single minus. `check_operand` retains open or incompatible operands, literal indices and propagation targets. `solved_operands` follows the final links before reading lengths or exit types and preserves token order up to the remaining diagnostic limit. Supply a proof for a parameter only. A view uses the nonzero iterator tag kept by `term_kind`. Check `python3 tools/contracts.py compiler.operand_reports compiler.value_checks --stage 2`. RustV also selects type mismatch, operand and `?` messages. Keep source spans and edit hints on the constraint graph. Test `python3 tools/contracts.py compiler.value_checks` and `python3 tests/stages/inference.py`.

- `compiler/trait_arguments.rv` reads each applied bound at its position in the complete header. `compiler/trait_binding.rv` consumes those same `SourceConstraint` values at declarations and calls. Retain the independent parser and matcher in `bootstrap/trait_types.rs` for stage zero. Compare with `python3 tests/stages/associated_types.py`.
- `compiler/function_headers.rv` derives the lookup key, receiver rule and body form from the declaration. Ask the host about send bounds, leaf methods and direct calls only when needed. `bootstrap/syntax_seed.rs` has the independent stage-zero choice. Exercise missing trait bodies and default relays with `tests/stages/trait_defaults.py` and `tests/stages/default_arguments.py`.
- `source_signature` in `compiler/shapes.rv` uses the same type reader for source parameters, bounds and outputs. Read an implementation target with explicit slots only. Make `Self` visible after that point, and preserve the outer header's offset for an applied bound. The Rust host lends token ranges and looks up imported modules. Compare with the independent `Types::declare` seed in `bootstrap/semantic_types.rs` using `python3 tests/stages/generic_traits.py`.
- `compiler/shapes.rv` pairs qualified names with SDK exports in source order. `shape_scope` skips unknown imports and uses canonical module names in the SDK catalog. Keep `type_views` in seed order because iterator identities use these indices. `bootstrap/shape_adapter.rs` retains static export handles. Verify `python3 tools/contracts.py compiler.shapes compiler.shape_inputs --stage 2`. The same RustV parser reads declaration types for inference, including aliases, type parameters, projections, const lengths, defaults and function signatures. `compiler/trait_arguments.rv` reuses it for trait arguments and bindings. `compiler/contract_types.rv` compares method constraints by slot and builds the two substitution lists with the same receiver last. `compiler/signature_binding.rv` distinguishes fixed parameters inside a declaration from fresh variables at a call. Enclosing arguments precede `Self`. For a trait default, install the trait's arguments on the new `Self` parameter before applying obligations. `compiler/trait_binding.rv` matches nested receiver shapes iteratively in declaration order. At a call, check projected members before generic arguments. In a declaration, install both on the parameter. `compiler/instantiation.rv` substitutes graph IDs, expands iterator callback shapes and builds signature arguments in source order. Keep up to three IDs inline and route non-leaf or large alias substitutions through the budgeted evaluator. Check `python3 tests/stages/type_aliases.py` and `python3 tests/stages/iter.py`. `compiler/alias_expansion.rv` evaluates nontrivial aliases in postorder. Only syntax entered through substitution counts against 65,536 visits. Cache by name and resolved argument IDs, detect recursion by name and report the outermost alias at exhaustion. The Rust bootstrap retains its original worklist. `compiler/alias_requirements.rv` follows reverse alias dependencies once after discovery. Allocate one fresh slot per source argument before checking forwarded bounds. Visit each newly instantiated node once and stop at the caller's slots. `tests/stages/type_requirements.py` checks locations when a type is repeated or arguments move. `compiler/generics.rv` reuses a single `GenericHeader` per declaration or body pass for parameter names, dimensions, bounds and applied trait locations. `compiler/declaration_index.rv` registers source imports for inference, builds record and variant names and ranges, and checks constructor visibility. Test with `python3 tests/stages/private_fields.py` and `python3 tests/stages/symbols.py`. `declaration_scope` assigns local slots before enclosing parameters and keeps the synthetic `Self` out of the receiver shape. `declaration_layout` supplies the argument slices and output form to `bootstrap/semantic_types.rs`. Check `python3 tests/stages/generic_traits.py` and `python3 tests/stages/symbols.py`. Share graph registration and associated member installation with function signatures. `compiler/use_requirements.rv` resolves type owners and assigns bounds to inferred collections and explicit applications. Keep partial graph work on a malformed application but only apply requirements when all arguments are present. Exercise SDK import and arity diagnostics with `python3 tests/stages/library_types.py`. `compiler/member_projection.rv` installs rigid members in inherited order, defers unresolved reads and expands only a unique implementation. Cache zero before instantiation to break recursive projections and keep cached zero distinct from an absent member. `bootstrap/semantic_types.rs`, `bootstrap/associated_types.rs` and `bootstrap/trait_types.rs` supply graph IDs and instantiate shapes. `compiler/field_access.rv` routes tuple and deferred reads, selects local and catalog fields and filters private labels before spelling suggestions. Only strip a local label prefix once. `compiler/dispatch.rv` collects receiver aliases and return types without using arrows inside parameters, checks implementation ownership and duplicate definitions, follows receiver projections outside nested expressions, expands aliases up to the declaration count, applies defaults and checks visibility and ambiguity. `bootstrap/methods.rs` supplies the declaration tables and signature comparisons. `compiler/method_inference.rv` checks implicit iterators and stored trait futures. Its worklist reuses one constraint solution per pass and stops when every remaining call is blocked. Run `python3 tests/stages/receiver_types.py` and `python3 tests/stages/user_iteration.py`. Test with `python3 tests/stages/private_fields.py` and `python3 tests/stages/standard_records.py`. Exercise `python3 tests/stages/generic_traits.py` and `python3 tests/stages/associated_types.py`. `compiler/type_uses.rv` counts arguments, classifies references and keeps the position of each constrained slot. The independent Rust parser remains in `bootstrap/semantic_types.rs` and `bootstrap/trait_types.rs`. Run `python3 tools/contracts.py compiler.shapes` and `python3 tools/bootstrap_report.py`.

- `compiler/types.rv` checks explicit type counts for constructors and standard calls. `bootstrap/syntax_seed.rs` supplies the independent seed. `tools/standard_signatures.py` declares JSON adapter parameters and their bounds in `bootstrap/standard.api` so calls and function values share the same order. Keep `json+send` on both snapshot operations because they transfer the value to or from a worker. Run `python3 tests/stages/type_arguments.py build/rustv0 build/rustv1 build/rustv2`.
- `compiler/constraints.rv` and `compiler/types.rv` lower the `csv` bound for typed record adapters. `compiler/obligations.rv` checks the record schema independently of `json`. Walk each (type, bound) pair once in source order. `compiler/bound_diagnostics.rv` chooses generic error labels and argument positions. Scan only the call table after a failure. Match by call token and expected type, keeping the smallest edge index even when arguments are reordered. Check `python3 tools/contracts.py compiler.bound_diagnostics --stage 2`. Match implementation templates against resolved terms without writing inference edges. Repeated variables compare structurally and the first failing child owns the diagnostic. `compiler/parameters.rv` follows named supertraits, checks inherited numeric guarantees and prunes weaker facts from suggestions. `compiler/trait_graph.rv` indexes direct edges, orders inherited masks with `inherited_bounds` and reports a cycle path or the first incompatible parameter token. The declaration table supplies stable rows, locations and the bit assigned to each built-in. Check `python3 tools/contracts.py compiler.trait_graph compiler.bounds --stage 2`. Run `python3 tools/contracts.py compiler.inherited_proofs compiler.bounds --stage 2` and `python3 tests/stages/supertraits.py`. Use `python3 tools/contracts.py compiler.obligation_graph compiler.bounds --stage 2` and `python3 tests/stages/generic_traits.py`. The Rust seed checks the same declarations. Run `python3 tests/stages/csv_typed.py` and `python3 tools/standard_signatures.py` when moving an adapter into RustV.

- `compiler/catalog.rv` reads generic slots in `bootstrap/library_types.api`, `standard.api` and `records.api`. Declared parameters precede single-capital placeholders inferred in first-use order. Keep record fields and function signatures on the same rule. Visit each distinct placeholder once. `catalog_target` returns byte ranges into core, module, audio, Parquet and Lantern call names. For module-only lookup, skip the entire namespace before looking for the first item delimiter. `catalog_columns` and `catalog_pivot` return byte ranges for the lazy index. `catalog_search` selects the next subtree. Keep parsed rows in the shared `OnceLock` cache. Split on LF even when the midpoint lies within a scalar and carry the shorter limit if a suffix contains only comments. `tests/programs/runtime/catalog_index.rv` checks the Rust seed and RustV stages in `make check-bootstrap`. `catalog_parameters` uses a bit set for declared single capitals so repeated letters cannot reorder a signature. `catalog_fields` scans nested types without splitting on inner spaces. Stop on the first requested record label. Cache each signature's header and both callback layouts together in `CatalogCall`. Read callback mutability from the same field as the type. `catalog_type_item` and `catalog_call_name` supply editor labels. Verify `python3 tools/contracts.py compiler.catalog compiler.catalog_ranges --stage 2`. `compiler/catalog.rv` excludes function fields from borrowed callbacks and reports invalid saved references. Call the name supplier only after an arity mismatch. Keep module-qualified suggestions for types and SDK calls, and bare names for standard functions. Run `python3 tests/stages/standard_calls.py`. Return byte ranges into the original declaration so the type checker can borrow names and static default types. Emit each slot directly to avoid building a temporary list of owned strings. A missing comparison column delegates to the native handle. An explicit `none` rejects comparison. Keep the independent parser in `bootstrap/standard_types.rs`. Run `python3 tests/stages/library_types.py` across all three stages.

- `compiler/operations.rv` distinguishes stored core functions, direct calls and fixed-array calls. `library_operation` also selects the asynchronous call form while identifying callback slots. Store this decision on `ir::Call` so nested calls cannot overwrite it. Retain the lazy lookup for host extensions. Keep the independent seed in `bootstrap/operations.rs` in sync. Exercise the rules with `python3 tools/contracts.py compiler.operations` and `python3 tests/stages/standard_calls.py`.

- `compiler/calls.rv` checks numeric bounds and tuple fields, emits forwarding wrappers, scans bounded function bodies and plans [native calls](architecture.md#native-call-planning). `bootstrap/declarations.rs` shares each file's token vector across its functions and supplies the name lookup. Run `python3 tests/stages/direct_calls.py` and `python3 tools/contracts.py compiler.control --stage 2` to check both the generated calls and the scan limit.

- `compiler/integers.rv` reads suffixes, selects sign-aware bounds and checks the magnitude for stages one and two. It also emits equal-width `bit_cast` expressions. Validate the destination during parsing and check inferred sources after solving in `bootstrap/inference.rs`. Keep the bootstrap mirror in `bootstrap/integers.rs`. Run `python3 tests/stages/integer_math.py` and `python3 tools/contracts.py compiler.literals language.integers`. Return the unsigned magnitude so the driver can widen the signed minimum without overflowing. Native tables share the suffix and bound checks, with a separate rule for unsuffixed signed elements. Keep the seed path in `bootstrap/integers.rs`. Exercise both eight-bit suffixes and uppercase hexadecimal digits inside generated trials. Run `python3 tools/contracts.py compiler.literals compiler.tables --stage 2 --measure-stdlib` to check their branch counts.

- `compiler/floats.rv` recognizes decimal tokens, checks separators and exponents, and emits the rounded spelling. It reads candidate bytes through a callback to keep integer tokens allocation-free. The Rust seed in `bootstrap/literals.rs` still uses native parsing and formatting. Run `python3 tests/stages/literals.py` and `python3 tools/contracts.py compiler.literals`.

- `compiler/nested_strings.rv` finds the ranges of nested strings for both the parser and formatter. It keeps one opening offset and brace depth per level up to the shared limit. Only complete direct children get masked. Compare the recursive Rust seed with `python3 tests/compiler/interpolation.py`.

- `compiler/escapes.rv` decodes escapes as a sequence of source scalars. The iterator in `bootstrap/literals.rs` feeds ordinary strings and interpolation through that decoder in later stages. End of input uses the scalar sentinel `0x110000`. Keep the seed independent. Run `python3 tests/stages/literals.py` to compare diagnostics, all scalar escapes and input consumption against the seed in `tests/programs/text/escape_steps.rv`.

- `reference_arguments` in `compiler/closure_types.rv` builds callback parameters, invocation arguments and stored input types for named functions. The Rust seed stays in `bootstrap/function_values.rs`. Exercise local, generic, writable and standard callbacks with `python3 tests/stages/function_values.py`.

- `name_action` in `compiler/syntax.rv` resolves names before consuming a suffix.
  Query the driver's scope and import tables only when the spelling needs
  them. `name_fields` stops before ordinary or generic methods and leaves
  validation to the same projection reader used for writes. Keep the seed
  in `bootstrap/syntax_seed.rs` and run `python3 tools/contracts.py compiler.syntax`
  and `python3 tests/stages/method_checks.py` after precedence changes.
- `stored_name` in `compiler/function_references.rv` resolves the remaining
  unqualified names. Check private constructors before consulting declarations
  and keep constant expansion lazy. The driver retains the type graph and
  diagnostic sites. Run `python3 tools/contracts.py compiler.function_references`
  and `python3 tests/stages/private_fields.py` with all three stages built.
- `binding_value` in `compiler/transfers.rv` selects the final local vector conversion, moves and snapshots for resolved variables and fields. Pass the root declaration and block boundaries even on a projected read. Query the other comparison operand only when a cheaper rule did not decide the read. Run `python3 tools/contracts.py compiler.transfers compiler.reads --stage 2` and `python3 tests/stages/comparisons.py`.
- `compiler/transfers.rv` recognizes simple returns and selects the last inputs to positional calls, including nested standard module calls. Reassignments can move a single input alongside independent arithmetic, comparisons and enum constructors with simple fields. Reject a second read in the payload or a nested call. `tests/contracts/compiler/reads.rv` checks every truncated argument list and repeated uses. `statement_transfer` chooses the scope limit, expression end and candidate move. A match subject must be an ordinary local defined in the returning block or deeper. An explicit return can use the outer block. Keep callbacks outside this optimization so repeat calls retain their captures. The parser supplies imports, visible bindings and declaration positions. Keep `bootstrap/syntax_seed.rs` in sync and compare emitted calls with `python3 tests/stages/value_transfers.py`. See [native call planning](architecture.md#native-call-planning).

- `compiler/syntax.rv` validates and emits hex and UTF-8 byte literals for later stages. `bootstrap/syntax_seed.rs` keeps an independent implementation. Native modules need static views, standard ones use shared bytes. Compare `python3 tests/stages/syntax.py`, `python3 tests/stages/literals.py` and `python3 tests/interop/native_library.py`.

- `compiler/tables.rv` checks and emits native numeric table literals for the later stages. Check a suffix before the destination width and keep negative zero on floats. The parser advances by the returned count even on errors. Compare the independent `bootstrap/tables.rs` path with `python3 tests/interop/native_library.py` and run `python3 tools/contracts.py compiler.tables` for numeric limits and cursor checks.

- `compiler/records.rv` reads data modifiers and emits enum variants, derived traits, record attributes, aliases, defaults and typed CSV adapters. RustV emits `Serialize` and `Deserialize` implementations for JSON and CSV records. Read aliases into a single logical slot and preserve the difference between an omitted map key and a truncated positional record. Keep the length hint and `skip_field` notifications consistent when a sparse field is absent. Preserve the consumed token count on invalid modifiers and the shape of empty payloads. The parser supplies validated literal tokens, field types, generic bounds and the resolved optional flag. Avoid inferring a second deserialization bound on `T: json`. The Rust seed in `bootstrap/parser.rs` stays independent. Compare with `python3 tests/stages/schema_migration.py` and `python3 tools/contracts.py compiler.syntax`.

- `compiler/generics.rv` finds the outer names, dimension and trait bounds in a single pass over borrowed token indices. The standalone `python3 tests/stages/symbols.py` harness also needs `compiler/parameter_bounds.rv`. Keep these two helpers independent of signature binding so the indexer compiles without type inference. Share `generic_close` between owner lookup and the native cursor in `bootstrap/generics.rs`. `compiler/lengths.rv` indexes declarations and generic arguments using the spans in `compiler/parameter_spans.rv`. Keep the token vector shared during the walk through `scanner::with_words`. The host evaluates scalar lengths and supplies the slot lookup across files. See [the compiler notes](architecture.md#compiler) for the independent seed and tests.

- `compiler/places.rv` and `compiler/reads.rv` decide when to borrow fields, comparisons, list entries, buffers, JSON, joins, text views, text ranges and text loops. Later stages use `bootstrap/reads.rs` to provide binding and type facts. Keep comparison token access lazy since both sides can span the rest of a file. The seed implements the same rules in Rust. Check snapshots and the 64-piece join boundary with `python3 tests/stages/borrowed_reads.py` and run `python3 tests/stages/comparisons.py` for expression boundaries.
- `compiler/names.rv` selects reserved names for aliases, patterns, renames and console bindings. `compiler/fields.rv` locates expression and format boundaries in interpolations. `compiler/formats.rv` recognizes fill, alignment and the numeric suffix. `format_parts` splits the same Unicode prefix during scanning and emission. `interpolated_text` reads literal and field tokens, records each expression’s original location and emits the enclosing buffer in order. The driver supplies translated expressions and type IDs, applies constraints and quotes each final format literal. Test `python3 tools/contracts.py compiler.interpolation --stage 2` and `python3 tests/stages/format_fields.py`. Run `python3 tools/contracts.py compiler.literals --stage 2` for the generated code and widths. Check rendering with `python3 tests/sdk/language_programs.py --playground`. The Rust seed lives in `bootstrap/parser.rs` and `bootstrap/interpolation.rs`. Check the parser and editor with `python3 tests/compiler/interpolation.py`, `python3 tests/compiler/aliases.py` and `python3 tests/compiler/lsp.py`.
