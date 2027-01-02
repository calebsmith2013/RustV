# Portable linking

The portable compiler has no Cargo manifest. `build_driver` in
`tools/build_portable_sdk.py` builds `bootstrap/compiler.rs` directly
with the host target for all three stages. This keeps the driver runnable
when the default library target differs from the host. Only the seed
and installed driver use `portable_sdk`. The installed driver also needs
`rv_scanner` and `rv_prebuilt`. When incremental builds are enabled, use
separate directories by host and stage. The full source importer and
target libraries still use Cargo.

`build_seed` uses the temporary bootstrap to emit `seed_digests.rs` before building the portable `rustv0`. Keep the generated seed file separate from `digests.rs` so stage 1 can include the rest of the SDK digest functions without replacing the seed input. Run `python3 tests/compiler/generated_sources.py` and `python3 tests/sdk/vendor_sources.py`.

Use `source_emitter` to set `RUSTV_CORE_DIR` before building the importer. `generate_library` emits `import_manifest.rs`, `library_archive.rs` and `compression.rs` with the seed, then builds `rustv-import` before any `project lower` call. Both the portable and Gitbox builders use this order. The native core profile needs no importer. Run `python3 tests/compiler/generated_sources.py`.

Both the RustV option parser in `compiler/portable_options.rv` and the
seed forward standalone host flags, including `--test`, to the build
command. `tests/sdk/multi_target.py` exercises ordinary and native entry
points and test executables on each pack. When `CARGO_BUILD_BUILD_DIR`
moves intermediates outside `--target-dir`, collect target libraries from
both target subdirectories. Keep host build dependencies separate.

A portable kit has native drivers and one or more packs with target
libraries and host proc macros. Matching compiler versions alone do not
make independent kits from different hosts interchangeable. Keep Cargo
host builds separate from the foreign shared libraries some crates also
produce. See `install_zig_wrappers` in `tools/build_portable_sdk.py` and
the export-definition handling in `bootstrap/zig.rs`.

Some C dependencies create archives with `AR` and run `RANLIB`
separately. Use the Zig adapter for both, scoped to the target.
On macOS a host indexer can add a BSD symbol table to a GNU archive,
which rustc then rejects while bundling native objects. Run
`python3 tests/sdk/zig_archives.py x86_64-unknown-linux-gnu` with Zig 0.14.1
and the Rust target installed. This builds two C objects, indexes them
and asks rustc to bundle them into an rlib. Move the kit and remove
the temporary adapter directory first. Non-prebuilt Zig packs need all
three native executables for C inputs after relocation. Runtime-only
packs still discard the setup tools. Check both layouts with
`tests/sdk/runtime_inputs.py`. These checks run no target code.

## Native child processes

`core/process/process.rv` selects the shell, keeps native paths intact and
handles bounded and separate output. `process.executable`, the self-launch helpers and `fs.application_dir` all use `_program_path` from `core/runtime/process_io.rv`. Retry only interrupted lookups. The worker preserves non-Unicode paths. Check with `python3 tools/contracts.py stdlib.process --stage 2`. `core/runtime/process_io.rv` selects stdin,
stdout and stderr for merged diagnostics and two-way pipes. It also decides
line framing, truncation, log rotation and exit handling. `_finish_capture` requests termination and reaping on a rejected read. On success wait for the exit status before decoding UTF-8. A cleanup error must not mask the original output limit. Keep blocking I/O on
workers with one lock per child. `write_message` in `stdlib/modules/io/io_writer.rv` uses the RustV byte loop for child pipes, terminal prompts and the timer acknowledgement. Flush under the same lock, even for an empty prompt. For detached jobs, hold the directory
lock across inspection, optional rotation and launch. Metadata failures other
than a missing entry stop the launch. Check the opened log again before use.
The read limit includes one probe byte, saturating at the largest integer. Rejected children must be killed
and reaped before returning. `python3 tools/contracts.py stdlib.process`
checks the boundary with real children and direct callback tests.

`stdlib/modules/platform/unix_process.rv` and `unix_poll.rv` serve both SDKs.
`unix_host.rv` adds the desktop and service calls only to the full library
so the command SDK needs no unused imports or warning exceptions.
Keep `setsid` and `fcntl` allocation-free after fork. The desktop child
alone clears close-on-exec for its anonymous account file. Test the ABI
with `cc -std=c11 -fsyntax-only tests/programs/runtime/unix_process.c`. The compiler checks `bootstrap/targets.rs`
and the generated `bootstrap/capabilities.api` for support. An application
can run itself or locate another executable on the host. A portable SDK
does not supply a shell. Test command capture, exit codes, bounded reads
and two-way pipes with `tests/programs/runtime/process.rv` in `python3 tests/sdk/portable_sdk.py KIT`.

## Graphics selection

Use [`--headless`](../docs/portable-sdk.md#skip-graphics-for-command-line-programs)
for programs without QR, raster, SDL or Lantern imports. The full feature
and ordinary portable builder select `rustv_modules/graphics`. Keep this
feature explicit in portable builds using `--no-default-features`.
`tools/build_portable_sdk.py` also skips the generated graphics modules
and Lantern check and test libraries on headless builds. Each pack records its own
choice. `bootstrap/targets.rs` checks the selected packs, including
external roots, before starting a link. The installed module list is the
intersection of the packs beside the driver.

Run `python3 tests/sdk/portable_sdk.py KIT` for each profile. Both driver
stages must link each installed target. Execute host binaries and check
foreign headers. Test every headless pack through `--sdk-root` and make
sure a rejected graphics import leaves the previous output untouched.
Also run `tests/sdk/prebuilt_runtime.py` for embedded linker inputs. Ordinary
release archives still require the graphics libraries.

## ARM64 Linux setup

Zig 0.14.1's C driver rejects the Cortex-A53 linker flag from rustc.
Both Zig modes stage Linux GNU runtime files for ARM64. During setup
a `rust-lld` adapter in `bootstrap/zig.rs` gives Cargo the runtime search
path for target shared libraries. Application links use LLD directly
with the same workaround. A pack marked `host-toolchain` looks up the
installed Rust sysroot when the driver has no embedded tools.
Verify both modes with `--target aarch64-unknown-linux-gnu` and run the
result on an ARM64 Linux system or in a matching emulator.

## Prebuilt runtimes

The [setup guide](../docs/portable-sdk.md#prepare-native-linker-inputs-once)
documents the five supported targets. Setup still uses the locked Cargo
mirror, rustup components and Zig. `tools/platform_runtime.py` runs one
probe for each Linux GNU and Windows GNU target. It selects named files
from the final LLD command in Zig 0.14.1's verbose output. A different
Zig trace or an incomplete runtime stops setup. Review component notices
before distribution. The Apple SDK stays external.

The Windows probe requests `api-ms-win-core-synch-l1-2-0.lib` and installs
it as `synchronization.lib` for Rust's address-based waits. The bundled
`kernel32.lib` in Zig 0.14.1 lacks these exports. Rust 1.100.1 failed
to link `examples/word_count.rv` on the old pack. Reproduce with
`python3 tools/build_portable_sdk.py --target x86_64-unknown-linux-gnu --target x86_64-pc-windows-gnu --prebuilt-runtime --headless --data-libs --output build/kit` on Linux.

- `bootstrap/platform_runtime.rs` uses the native toolchain's LLD and
  the pack's startup files and runtime libraries. Windows GNU has a
  native argument adapter in `bootstrap/windows_lld.rs`. An explicit
  target linker takes precedence and disables cache reuse for that link.
- Native libraries built against newer MinGW headers can require
  `nanosleep64`. The Zig 0.14.1 winpthreads runtime supplies `nanosleep`.
  On Windows x86-64, `bootstrap/windows_time.c` checks the two time
  layouts at setup and emits an LLD fallback directive. A real definition
  still takes priority. Verify the exported runtime with
  `python3 tests/sdk/native_pack_export.py KIT x86_64-pc-windows-gnu`.
- Windows resource build scripts could still fail on a host without
  `windres` despite having a prebuilt linker. For embedded Cargo builds,
  `tools/platform_runtime.py` compiles the host's resinator from Zig's
  installation once and ships the executable with
  `bootstrap/windows_windres.rs`. Both tools are in the runtime inventory.
  `tools/native_pack.py` selects them for an exported Windows GNU target
  unless the caller specifies a resource compiler. The export test above
  checks a header, a macro, the linked payload and rejection of a changed
  resource compiler. Run `rustc --edition=2021 --test bootstrap/windows_windres.rs -o build/resource-tests`
  and `build/resource-tests` for the argument translations.
- In one Windows GNU project preparation the system GNU dlltool split
  the assembler's path at a space. The embedded Cargo runtime now
  includes [a host adapter](../bootstrap/windows_dlltool.rs) for the
  small set of dlltool options rustc emits for x86-64. It writes a
  separate definition containing the DLL name and passes both paths
  directly to LLD's library driver. The temporary definition is removed
  after linking. In `tools/native_pack.py`, `windows_imports` selects
  this adapter only when the verified inventory records it and no
  explicit DLL tool was selected. The final linker override is independent.
  Run `rustc --edition=2021 --test bootstrap/windows_dlltool.rs -o build/dll-tests`,
  `build/dll-tests` and `python3 tests/sdk/runtime_inputs.py`. The Windows
  export test checks imports from an external library and the project
  binary and rejects changes to either host tool on warm builds.
- `compiler/portable_runtime.rv` reads the prebuilt and target-std markers,
  checks runtime inventory rows in order and selects the target arguments.
  `bootstrap/platform_runtime.rs` resolves OS paths, streams file checks,
  invokes the backend and keeps the seed policy. Test via
  `python3 tools/contracts.py compiler.portable_runtime --stage 2` and
  `python3 tests/sdk/prebuilt_runtime.py KIT`.
- `compiler/portable_cache.rv` selects source or translation inputs, filters
  environment variables and orders pack files around the sorted library
  candidates. `bootstrap/portable_reuse.rs` keeps the stage 0 decisions,
  raw OS strings, file metadata, v1 digests and atomic publication.
  Keep LLD and runtime files in the same stamp order for existing entries.
  Run `python3 tools/contracts.py compiler.portable_cache --stage 2` and
  `python3 tests/sdk/portable_programs.py KIT` for real hits and misses.
  `rustv doctor` checks recorded runtime digests,
  links every installed pack and only runs an exact host target.
  `doctor --quick` skips the sample links. Neither needs Cargo for
  a prebuilt runtime kit.

Run `python3 tests/sdk/runtime_inputs.py`, then use
`python3 tests/sdk/prebuilt_runtime.py KIT` on a relocated kit. For two
or more targets, also run `python3 tests/sdk/multi_target.py KIT` and
`python3 tests/sdk/portable_reuse.py KIT`. File headers and successful links
do not prove that an executable runs on another system. Cross-check on
the destination platform before shipping.

## Standalone console WebAssembly

Register `http_listener` in `stdlib/modules/lib.rv`. Keep the shared
`http_stream.rs` independent of the socket adapter. Both WebAssembly
targets include that codec directly through `web/runtime/lib.rv` without Tokio.

`tools/build_web_frontend.py` stages the generated bindings under
`build/web` for both component builders. `web/runtime/entry.rv` also
has a checked bootstrap projection because a standalone seed cannot lower
native profiles yet. Run `make check-web-seed` before `make check-lantern-web`.
Use `python3 tools/contracts.py stdlib.state_files` for the stream limits.

After preparing a native portable release kit, run
`python3 tools/build_console_component.py build/kit HOST --output build/dist`
before staging Lantern. The independent `web/console/Cargo.toml` and lock
reuse `web/runtime/lib.rv` and the same argument, stream and status handling in
`web/runtime/game.rv`. Keep the text build free of LanternEngine and graphics
dependencies. The compiler selects the component after resolving imports
in every file. A Lantern, color, raster or SDL import selects the full web
target. Standalone HTML and raw Wasm use the same module.

`python3 tests/sdk/console_component.py build/kit build/dist` installs the
console on a clean disposable kit and compares the word counter against
native execution. Run `node tests/browser/web_console.cjs build/kit/rustv1
--compiled --browser` with the offline manual built to exercise both
browsers. On Linux x86-64 with Rust 1.100.1 the component download was
45,857,432 bytes and the word counter yielded 156,924 bytes of Wasm,
376,236 bytes of HTML including arguments and 5,339,160 bytes for the
native executable. Compare sizes per build. The installer suite exercises
graphical exports and the complete language fixtures after adding Lantern.

## Windows directory contacts

Keep thumbnails separate from paged text reads. Bind each binary snapshot
to its scope, identity and version. Use length-delimited WinLDAP values
for the conditional update and verify the bytes on the same controller.

See [Native Windows](windows.md) for scoped bookmarks, drafts, contact
exchange, local domain profiles and the shared Windows source inventory.

`mk/winldap.mk` builds a standalone Win64 source library. The RustV
native translator accepts the sources in `stdlib/windows/directory`.
Keep controller and profile policy in `lib.rv` and Wldap32 handles and
allocation lifetimes in `winldap.rv`. Container discovery stays within the
chosen base. Separate affiliation reads preserve the original contact
projection. Reject ranged memberships before interpreting a missing attribute.
Only a first-page control failure permits a fresh, limited search. Never
combine a partial page with this result. The optional `review_users`,
`review_profiles` and `review_affiliations` reads in `lib.rv` retain
eligibility issues in a separate list only after validating the complete
response. `Entry::checked_user` checks GUIDs and case-insensitive names on
every review row, including filtered accounts. Keep the identity sets for
the whole scan or lookup, and validate a batch before reading policy
evidence. Keep ordinary reads and `replace` strict. The opt-in
`Directory::set_status_recheck_limit` budgets one base-object read per
account with missing status per review. Check any supplied expiration
before deferring a missing control. Check principal decoding for both
kinds of missing status. A malformed expiration or unreadable principal
must not consume the next account's retry. An unreadable principal on a
second reply yields `StatusCheck::Invalid` after identity and scope checks.
`read_again` uses the same session, group,
GUID and projection, accepts only a complete matching record and reports
outcomes through `status_recheck`. The tests in `checks.rv` enforce
cancellation, scope and the shared budget. `Session::returned_fields`
matches returned labels case-insensitively and rejects partial or duplicate
attributes. `end_of_values` checks the native session error before treating
a null result as absence. `make check-winldap-host` substitutes
an in-memory session. `make check-winldap` links a read-only example and
runs the target tests in Wine. `tools/contract_winldap.py` instruments
the kit separately. `make check-winldap-coverage` runs both sets of
offline tests and checks that a bad controller stops before connection.
Keep the measured targets separate and include `--winldap-report
build/winldap-coverage.json` in `tools/contracts.py` to attach the proof.
Only registered kit sources leave the default SDK denominator. New files
must be registered explicitly. See the [guide](../stdlib/windows/directory/README.md)
for the separate native Windows option checks. The opt-in `policy.rv`
reader uses same-controller base reads for group descriptions and user
links. Its Userenv boundary intersects known extension history with the
selected SID and GPO ID. Keep applied evidence separate from link status.
The fixtures in `checks.rv` cover ignored, blocked and enforced links and
do not contact a directory or use real Windows policy history.
Neither suite verifies a
domain sign-in or live permissions. The optional host authentication client
has a separate simple bind interface.

## Standalone Windows HTTP

Run `make check-winhttp-host` and `make check-winhttp` on Linux with
the GNU Win64 target, MinGW and Wine. The [native client](../stdlib/windows/README.md)
uses the same generated URL and Unicode modules as the SDK, plus a small
synchronous system binding. Keep WinHTTP handles on one worker and the
body allocation live until its request handle closes. Set timeouts on
the host operation and retain the separate caller deadline. Reusing a
reply channel across requests could give a late result to a later caller.
The Windows loopback tests cover byte budgets, challenges, redirects and
UTF-8 transfers. They do not establish that a remote certificate is trusted.
The release HTTP component has its own dependency and target requirements.

`make check-winhttp-contracts` uses the same staged files. The host
fallback validates the offline builder's arguments and substitutes a
loopback transport in its temporary output. Keep the native
`winhttp.rv` functions out of simulated hits. To require the Windows
binary, use `make check-winhttp-contracts WINHTTP_MODE=win64`.

`tools/lantern_package.py` uses `stdlib/platform_http/inputs.txt` to stage and verify
`sources/winhttp` for both desktop record profiles. [Rebuild after moving
the kit](../docs/portable-sdk.md#build-from-an-installed-lantern-sdk) with Cargo
off PATH. Compare the generated `unicode_text.rs` and `url_scope.rs` with
those from `mk/library.mk` whenever their module lists or tables change.

## Optional HTTP client

The release kit builds `local_http` against the shared `rustv_modules`
decoder. Include `local_page.rs` for page policy. The optional client
uses the same RustV receiver, URL parser and request code as the full SDK.
It links as a separate crate. Send requests via the shared
`http_listener::write_request` adapter, which always flushes after the
body. The lower-level `net` write modes are private to the base crate.
Keep the separate client build independent of the full server.
The client aliases `task` as `task_channels`. Keep the `Until` action
and its constructor visible through this alias so both builds can borrow
a single pinned read. It remains hidden from the RustV API. `python3 tests/stages/http_client.py`
also compiles the client as a separate crate to catch visibility errors.

Use `python3 tools/build_http_component.py build/kit HOST --output build/dist`
after the native portable release build. Run `python3 tests/sdk/http_component.py
build/kit build/dist` on a disposable copy. The test installs the component.
Package a clean kit before installing anything. Each kit pins its optional
archives and each file within them. See `tools/sdk_component.py` and
`bootstrap/components.rs`. The six-host workflow passes the archives to
both installer suites. Linux also checks a local HTTPS server with a
process-local CA and verifies rejection without that CA.

`stdlib/http_component.rs` re-exports the kit's modules and compiles only
the client side of `stdlib/modules/http/http.rv`. This keeps task and JSON type
identity and the kit's scheduler. Build the kit and the component
from the same sources. The separate rustc invocation needs `RUSTV_CORE_DIR`
for [request checks, encoding, Link parsing and retry policy](migration.md#request-retries)
in `http_policy.rs` and the request and response operations in `http_client.rs`.
These use the kit's public URL, JSON and HTTP stream modules. The full
and optional clients share `rustv_tls`. Linux reuses the kit's session library
with the file store selected by `core/net/trust_paths.rv`. Apple builds
link Security.framework and Windows builds link Crypt32. No native
component uses a separate Rust certificate verifier. The legacy Cargo
feature `portable-http` remains empty so older component builders work.
Use `data-libs` in `sdk.version` to
select the host integration. The data kit exports the RustV
[shared runtime](../stdlib/shared_runtime/README.md) as `tokio`.
A base client must reject any additional
Tokio artifact. Reject a different Tokio artifact in data kits. Run
`python3 tests/sdk/vendor_sources.py` to compare the runtime graphs
on all six hosts and `python3 tests/sdk/sdk_package_list.py` to check
the base and component archives.
Test the two builds with `python3 tests/stages/http_client.py` and
`python3 tests/sdk/http_component.py build/kit build/dist`, including the local
HTTPS fixture on Linux. `tools/build_http_component.py`
collects Cargo's additional target artifacts by exact filename. Never
replace a base library to install a component. The driver adds the extra
search path and tracks it in the link cache only for HTTP imports.
Keep the shared `library_options` in `tools/build_portable_sdk.py`. The base
and extension must select the same runtime features. An earlier mismatch
changed the macOS `libc` feature set and linked a second Tokio whose reactor
was never entered. The RustV ZIP package needs no extra host feature. Check the
target Tokio filename against the data kit before packaging. Run
`python3 tests/sdk/sdk_package_list.py` for a mismatched runtime fixture.
Run `python3 tests/sdk/sdk_package_list.py` to check the package manifests, including the absence of a direct Tokio dependency in `local_http`. Run `python3 tests/sdk/vendor_sources.py` to check for a native dependency tree without Tokio and matching data kit dependency trees offline. Base and native builds rely on `net/socket_io.rv` for borrowed reads, writes and duplex streams. The HTTP component and its test peers use the installed traits from `net::socket_io`. Rebuild the base and HTTP libraries together after changing these interfaces. Native networking uses RustV socket waits. Keep `net` disabled on Tokio in the runtime, modules and loopback package, including the data kit. No `mio` or `socket2` artifacts should appear in the SDK. Only `portable-data` selects Tokio `io-util`. Compare the runtime and unit test dependency trees since the lockfile includes both. In-memory peers live in `tests/programs/runtime/socket_pair_tests.rv`. Other platforms can still resolve `bytes` through `combine`.
The optional client no longer pulls in ICU. The base kit needs no extra
`syn` build features to match the transport.
`tools/target_matrix.py` extracts the client subset. The server remains
full-only. Check `tests/stages/capabilities.py` for target behavior and
`tests/stages/http_client.py` for streaming, cancellation, deadlines and limits.
Run `python3 tests/stages/http_client.py` with the three local stages to
type-check `build/http_component.rs` against the full build's public
libraries. The installer calls the same test with one installed driver.
That path runs the client and reference examples against its installed
component. Its source was compiled under `build/portable-generated/<host>`
by `tools/build_http_component.py` and needs no local stage artifacts.

`lantern_link` in `compiler/targets.rv` selects the exact SDL library and
orders host arguments. `bootstrap/synchronous.rs` keeps the native paths
and an independent seed. Portable games stop after the engine and SDL.
Command and full kits also link `rustv_std` and `rustv_modules`. Only the
full SDK reads the manifest for `url` and, unless marked `records direct`,
`serde` and `serde_json`. Check `compiler.dispatch` and run
`python3 tests/sdk/lantern_host.py build` with an installed engine.

## Portable archives

`tools/sdk_archive.py` streams sorted regular files into ZIP and gzip-compressed tar archives. Keep executable modes on Unix, include full payloads for hard-linked inputs and normalize timestamps in both the container and members. Each optional component inventory pins the final compressed bytes. Test the full distribution step, including its private staging directory and pin installation. Run `python3 tests/sdk/release_archives.py` to compare different source roots and file times with the same compressor. Two independently compiled SDKs can have different inputs.

## Data libraries in portable releases

The workflow in `.github/workflows/portable-sdk.yml` passes `--data-libs`
alongside `--release-packages`. The host uses SQLite, Tokio and Serde.
`tests/programs/runtime/portable_data.rv` supplies timestamps and network strings and uses
`std tracing` to report the result returned by the host.
The release packager checks the manifest flag. Custom builders can
still choose packages and the data profile independently. `stdlib/modules/Cargo.toml` enables `serde-records` for `portable-data` and the default Rust host. Only that feature selects `serde_json` and the native value conversions in `stdlib/modules/json/value.rv`. Ordinary portable programs use RustV for JSON without that dependency. Check `python3 tests/sdk/portable_sdk.py KIT` with both profiles.

Run `python3 tests/sdk/portable_data.py KIT` to check that the driver
exposes `rustv_data`, resolves the selected libraries and runs a typed
in-memory SQLite round trip on the host. `tests/sdk/portable_release.py`
includes this check after installation. The 0.0.3 release archives
predate this change. Rebuild their packs with the profile when needed.

## Exported targets

An external SDK root originally supplied RustV libraries while rustc
still expected the target's Rust standard library in the host installation.
The development command [`targets --export`](../docs/portable-sdk.md#export-prebuilt-targets)
copies installed prebuilt packs and their target libraries into a new
directory. `compiler/portable_export.rv` selects target inputs and notices.
It filters only the pack root and queues each nested directory. The host keeps just one
directory stream open and carries native source and destination paths
through `sdk_export_tree`. Never reconstruct a filename from the display
text. Both stages reject symlinks. Test traversal and error order with `python3 tools/contracts.py compiler.portable_export --stage 2`.
`bootstrap/target_export.rs` copies the standard library under
`target-std/lib/rustlib/<target>/lib` and stages the export for publication.
Add `target-std` only on first export. Preserve detached manifests byte for
byte so `tools/native_pack.py` computes the same target identity after
re-export. Test both drivers with `python3 tests/sdk/target_export.py KIT`. Keep the full target directory, including self-contained
runtime objects. The compiler, LLD and input importer stay in the host kit.

`compiler/project_manifest.rv` parses the `[[program]]` schema using
the same RustV TOML reader as local projects. `rustv-import --programs`
remains the independent seed reader. `compiler/portable_packs.rv`
consumes fields from either implementation in order. It selects programs, checks named libraries in each
target pack and shares the job limit across programs and targets.
`bootstrap/programs.rs` keeps native path checks, omitted input protection,
workers and publication, plus the seed implementation. Run
`python3 tools/contracts.py compiler.portable_packs --stage 2` and compare
the portable seed and self-hosted drivers with the same project.

`compiler/portable_packs.rv` preserves the order of explicit targets and
sorts discovered packs. It validates HTTP, graphics, Lantern and package
requirements in order before staging a link. Preserve original OS names
when adding a Windows suffix. Later drivers use `bootstrap/capabilities.api`
for installed module listings. `tools/target_matrix.py` still reads the
independent seed lists in `bootstrap/targets.rs`. Check `compiler.portable_packs`
with `python3 tools/contracts.py compiler.portable_packs --stage 2`.

`compiler/portable_options.rv` parses portable build, target and crate
options after the seed. Keep paths and forwarded arguments as indices
into the original OS strings. Only target, program and crate names need
UTF-8. The driver keeps callbacks for diagnostic quoting and Rust host
configuration. Compare `python3 tools/contracts.py compiler.portable_options
--stage 2 --cases 256` with the portable driver tests in `tests/sdk/`.

`compiler/targets.rv` checks target spellings and validates the target,
host, compiler and SDK identities before selecting a sysroot. The seed
in `bootstrap/targets.rs` checks the same manifest independently. Keep
the VERSION read lazy so earlier field errors take precedence. Compare
`python3 tools/contracts.py compiler.dispatch --from-input 0 --cases 256`
and the invalid pack cases in `tests/sdk/multi_target.py`. Use that same
path for library stamps in `bootstrap/portable_reuse.rs`. Continue to
resolve the linker and compiler from the host toolchain. Existing packs
without the marker keep the host sysroot.

Run `python3 tests/sdk/target_export.py KIT` on a multi-target prebuilt kit.
The test excludes foreign standard libraries from a separate host copy.
Both stages build mixed programs against the export with PATH empty.
It checks destination collisions, missing libraries, cache invalidation
and re-export with an incomplete neighbor. Selection must happen before
opening unrelated packs. `tests/sdk/portable_release.py` checks the setup hint
on ordinary host kits. Also run `tests/sdk/prebuilt_runtime.py` and
`tests/sdk/portable_programs.py` on the original prebuilt kit.

The native pack helper uses the portable driver's private
`project --pack-target ROOT TRIPLE` interface. It checks the selected pack
and prebuilt runtime before emitting the Windows LLD setting and compiler
options as NUL-separated fields. Forward these through Cargo's encoded
target flags only when an explicit target is selected. Applying the target
sysroot to host tools breaks build scripts and procedural macros.

The first implementation required an export even when the same kit
already had the target standard library and runtime. For a prebuilt
pack without `target-std`, `bootstrap/targets.rs` now checks that the
pack directory matches the selected target in the running driver's
installation. Validate the bundled standard library before returning
its root. A pack from a different kit still requires a proper export.
Only the selected target's library directory enters the installed
fingerprint. See `tools/native_pack.py` and `bootstrap/target_export.rs`.

When a user selected a bundled Linux target on macOS, Cargo passed
GNU flags to the host linker unless the caller repeated the kit path.
`installed_platform` in `tools/native_pack.py` now discovers a foreign
prebuilt runtime in the running kit for `--bundled --target`. An
explicit `--sdk-root` wins. Use the same directory overlap, compiler,
standard library and runtime checks in both paths. Keep host targets,
kits marked `host-toolchain` and ordinary backend installations on
the normal Cargo path. The target linker override still applies.
This selection does not supply a C compiler for dependency build scripts.

Run `python3 tests/sdk/native_pack_export.py KIT x86_64-unknown-linux-gnu` on
a different host with a prebuilt kit that embeds Cargo. Pass additional
foreign target names to exercise the other backends. The test removes
the selected standard libraries from a separate copy and checks a host
build script, flag precedence, relocation, warm reuse and stale inputs.
It also prepares against the original kit and checks both directions of
reuse between the installed and exported layouts.

The `project --pack-target` interface writes one NUL-terminated field
for the optional linker path, even when that field is empty. Each
backend argument follows as a separate field. `compiler/portable_runtime.rv`
chooses the sysroot, checks runtime eligibility, builds Cargo's linker
variable name and rejects the first invalid argument. Preserve OS paths in
`bootstrap/targets.rs` until serialization. Run `python3 tools/contracts.py compiler.portable_runtime --stage 2`
and `python3 tests/sdk/target_export.py KIT` against a prebuilt pack.

### Native pack compatibility

Rebuilding only the RustV libraries can change `sdk.version` and prevent
a native project from reusing the same external dependency archives.
The portable driver's `project_target` selects the engine's Rust sysroot
and prebuilt runtime. It does not link the standalone RustV archives.

In [native_pack.py](../tools/native_pack.py), `prepare` saves the exported
form of the original platform manifest as `target-sdk.version`. On an
exact match the existing fast path still works without this file.
Otherwise, `checked_target_manifest` reconstructs the recorded target stamp
from that manifest and the full active Rust standard library inventory.
It compares headers and every file name and digest, ignoring only file
order and changed contents of `librustv_std.rlib`, `librustv_modules.rlib`
and `packages/libNAME.rlib`. Unknown entries and runtime tools stay pinned.
The driver still verifies the active runtime and target version. Output
directories use the active stamp and runtime path.

The [export fixture](../tests/sdk/native_pack_export.py) checks installed
and detached proofs, reordered entries, an isolated output, stale inputs,
and rejection of changed compiler, target, flags, library lists, sysroot
and runtime. Keep the captured reference separate from the active target.

### Adding packages after export

`tools/extend_portable_sdk.py` uses the pack's sysroot for `target-std`
libraries. Point `--sdk` at the host SDK and `--sdk-root` at a trusted
export. Validate the packs with the host driver and preserve the notices
next to them. Use the new pack root with the same driver. Keeping the
toolchain separate avoids copying a compiler for each extension.

For offline upgrades, read target properties from the kit compiler's
`--print cfg --target TRIPLE`. Only the exact precompiled filesystem
dependency tables in `directory_reader` (Unix) and `pressure_metrics`
(Linux) are accepted. Windows packs need neither filesystem library.
Avoid inferring pack features from the host. Run
`python3 tests/sdk/extend_portable_sdk.py SDK --package pressure_metrics --package directory_reader`
on 0.0.2 kits.

Run `python3 tests/sdk/extend_portable_sdk.py HOST --sdk-root PACKS --package directory_reader`
with an export that lacks that package. Include a target absent from
the host's rustlib directory. Without the pack sysroot, rustc fails with
E0463 even though the original application links. Keep the existing
tests for whole SDKs, including 0.0.2.

## Link cache

For ordinary applications, `--cache-dir DIR --incremental` enables
backend reuse on cache misses. `bootstrap/targets.rs` validates the flag.
`bootstrap/programs.rs` gives each program a separate root. Keep explicit
`RUSTV_INCREMENTAL_DIR` behavior separate and continue to bypass the
link cache for arbitrary Rust hosts.

For a plain `--programs` entry, `bootstrap/programs.rs` passes the
canonical manifest through the child options. Ordinary incremental projects
supply their canonical package root. In `bootstrap/portable_reuse.rs`
the slot uses that identity and the output name. The validity check
includes every source path. The incremental directory
also uses the manifest so a different first source keeps the same directory.
For these incremental builds, `bootstrap/incremental.rs` gives each module in
a multi-file program an ID from its project-relative path. Directory
components distinguish equal basenames, and collisions advance to the
next free ID. Other builds retain source order numbering.

For ordinary incremental applications, `translation_inputs` hashes the
sorted standard module and SDK package sets and the partition flag.
An unused import can change the libraries passed to the backend even
when no call occurs in the generated code. The driver translates before
looking up a link. The complete generated source and embedded assets
remain inputs, so a formatting edit can hit and a changed string with
a comment marker must miss. Runtime frames also use the original
function and operation positions. Moving these must miss to preserve
correct failure locations. If a new source-derived setting influences
`link` in `bootstrap/compiler.rs`, include it here or exclude that mode
from translation reuse. Other modes, including Lantern and ordinary
non-incremental builds, keep the source contents in the key.
Run `tests/sdk/portable_reuse.py` with two graphics-enabled packs to exercise
the Lantern exception. Both profiles check reordered imports, failed
translations and recovery of the previous link.

With a changing stdin payload, one small edit can invalidate backend work
throughout a multi-file application. `bootstrap/incremental.rs` gives
the generated source a stable name in a target and application directory.
The compiler remaps this name to `rustv/app.rs` and passes the same name
to the diagnostic translator so errors point at the original source.
The exclusive file guard is shared with Rust hosts. Only remove the
current job's file. A busy application path falls back to stdin.

The backend also tracks the entire output path. A random parent directory
invalidated every object on the portable SDK even when the translation
was identical. `launch::Work::stage` exclusively creates a repeatable
staging directory for incremental jobs, including the enclosing program
set. If occupied, use a fresh private path. Keep the final rename after
all links succeed. Run `python3 tests/stages/incremental.py KIT/rustv1` to check
object reuse as well as executable correctness.

Run `python3 tests/sdk/portable_reuse.py KIT` with at least two targets for
cache mode changes, asset edits, output restoration, file collisions,
diagnostics and cleanup. `tests/sdk/portable_programs.py KIT` covers selection
within a mixed manifest and adding, reordering, renaming and removing
files across two manifests. It also switches off `--incremental`, rejects
a broken new source and restores the previous link after the list reverts.

Use `cache_environment(*targets)` from `tests/sdk/portable_sdk.py` for child
processes that must produce a cache hit. Hosted Python can set
`LD_LIBRARY_PATH`, which deliberately disables link reuse. To reproduce
this case, run `LD_LIBRARY_PATH=/nonexistent python3 tests/sdk/portable_programs.py KIT`
on Linux. Both drivers should pass. Keep explicit bypass checks in
`tests/sdk/portable_reuse.py` after filtering the inherited environment.
Compare an initial build, a repeat and multiple single-source edits with
a separate private cache for each mode.

`bootstrap/portable_reuse.rs` hashes each chunk during the copy. A v1
entry contains the 32-byte input key, 32-byte SHA-256 digest, little-endian
four-byte mode and executable bytes. The digest covers the mode and bytes.
Non-Unix hosts write an explicit `0_u32`. A Windows target linked by
a Unix host still uses the Unix branch, so check the driver itself on
Windows. `tests/sdk/portable_release.py` verifies the header and restores
an executable with both drivers on each native host.
Only the private temporary file gets a placeholder digest. Seek back and
finish the header before renaming. A missing or empty payload, failed
read or mismatched digest causes a relink. Run
`python3 tests/sdk/portable_reuse.py KIT` with two or more targets to check
both stages, the byte layout, corrupted entries and failed-link staging.

Both `bootstrap/targets.rs` and the outer `--programs` stage publish
through `portable_reuse::publish`. When a cache is requested, compare the
staged executable with the destination after all links succeed. Compare
the contents in chunks even if size and mtime agree. Skip replacement
only for matching regular files with matching permissions. Unix hosts
also check ownership and reject multiple hard links to the destination.
An error comparing files falls through to the usual rename. Force builds
always publish. Run `python3 tests/sdk/portable_reuse.py KIT` for repairs,
mode changes, forced replacement and time preservation.

The Windows GNU prebuilt adapter in `bootstrap/platform_runtime.rs`
passes `--no-insert-timestamp` to MinGW LLD. A mixed Rust host still
relinks to pick up include changes, but the clock alone no longer makes
the PE image differ. Run `python3 tests/sdk/portable_programs.py KIT` with
a prebuilt Windows GNU target to check both PE headers and final output
times for a multi-program build.

## Compiled web exports on macOS

In `bootstrap/web.rs` the WebAssembly target supplies `--sysroot` while
the host toolchain provides `rustc` and `rust-lld`. The macOS linker needs
`libLLVM.dylib` under the host `lib`. Set `DYLD_LIBRARY_PATH` for that
compiler process. Avoid depending on a path inherited from rustup.
`tests/sdk/lantern_component.py` clears loader paths and PATH for the
installed export checks on both Apple architectures.
`bootstrap/targets.rs` similarly prepends the embedded host `lib` for native
compiler processes: rustc's `rust-objcopy` needs it when stripping optimized
builds. `tests/sdk/reproducible.py` checks this with loader paths cleared.

## Android applications

`stdlib/android/app` builds ordinary `android_event(text, text)`
controllers with `emit-sync --inline` and lowers the native JNI adapter
separately. The adapter reuses `stdlib/android/frame.rv` and promotes the
reply exactly once with `PopLocalFrame`. Keep the Java byte-array declaration,
native limits and control escaping in sync. The Java activity is independent
of SDL so applications can use platform views without a graphics runtime.

`tools/lantern_package.py` enumerates the source kit for staging and
release verification. Keep `tools/contracts.py` snapshot support in sync
when adding inputs outside the RustV source list. Run
`python3 tests/sdk/android_app.py` with `RUSTV1` and `RUSTC` set to test the
relocated bundle, malformed calls, Unicode, concurrent callbacks and
JNI local frames on a checked JVM. Add `--apk` with the [Android tools](../stdlib/android/app/README.md)
installed to check both ABIs and the ELF and ZIP offsets for 16 KB pages. The
kit ships the runtime terms and credits. The builder includes identical
bytes under `assets/rustv-notices/` before alignment and signing.
`tests/sdk/android_app.py` checks a relocated kit, the source checkout
and collisions with existing assets.

The optional `stdlib/android/app/test.py` driver compiles a RustV script
on the host and packages only the controller in a test-only application.
Keep its instrumentation and manifest outside the production Java and
resource paths. Run the [sample script](../stdlib/android/app/README.md#check-screens-on-android)
on a selected emulator. Host tests check identity isolation and cleanup
after failures without invoking ADB. The driver checks UTF-8, command names,
reserved fields and size bounds before assembling the test package.

## Direct Android HTTP

The [shared client](../stdlib/platform_http/lib.rv) owns the URL, field
and length policies, deadline and queue. Keep `sources/winhttp` in the
distributed kit for existing applications. `tools/lantern_package.py`
checks each installed source against the checkout. The same [builder](../stdlib/platform_http/build.rv)
accepts `--android-arm64` or `--android-x86_64` for an Android library.
Use `--test-jvm` with a Linux JDK to produce the host `jvm-tests` binary
in a new output directory. Run this before instrumenting the same files.

[Android](../stdlib/android/android.rv) uses the calling worker's SDL
environment. [JNI](../stdlib/android/jni.rv) uses [frame.rv](../stdlib/android/frame.rv) for one bounded local
reference frame per transfer, checks exceptions on each call, and uses
byte arrays for bodies so UTF-8 never passes through modified UTF-8.
Keep the platform TLS defaults and redirect policy when changing headers.
The shared frame also serves [full SDK HTTPS](../stdlib/android/README.md#full-sdk-https).
Its Android trust adapter is compiled separately from the SDL source kit.
`tools/contract_winhttp.py` fingerprints both Java API fixtures, builds
an ephemeral trust store with the JDK and checks fresh and attached
threads under `-Xcheck:jni`. The host manager checks real chains. The
fixture only supplies Android overloads and the simulated API level.
Run `make check-android-http-host JAVA_HOME=/path/to/jdk` to check JNI
slots and exchange real local HTTP replies. Test the SDL environment
and application lifecycle separately on a device. Run `make check-winhttp`
after changing the request queue or shared fixtures.
