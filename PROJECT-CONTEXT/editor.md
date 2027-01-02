# Editor tools

For the native RustV IDE, its language server client and project review workflow see [RustV Studio](studio.md).

## Check generic receivers

Exercise `editor_arguments` through the receiver callbacks with a complete
`f::<T>()`. A bare `f()` skips that callback. The tests in `editor_calls`,
`editor_types` and `editor_fragments` check library fields, project aliases
and method calls respectively. Run Test Lab's `--verify-checks compiler`
on the measured report to check each reference in its own input trials.
Also run `--verify-compiler`. It checks lines and outcomes during trials.
Assertions outside `trials` contribute only to the whole-test totals.
Use `test_editor_match_arms` for changes to enum-pattern diagnostics.

## Include the review checklist and provider notice

The contract guide links to `tools/test_lab/checks.tsv` and the toolchain
guide links to `stdlib/aws_lc_driver/NOTICE.txt`. `Manual.destination`
in `tools/build_docs.py` allows these specific resolved paths so other TSV
and TXT files stay outside the manual. `make docs` and `python3 tests/sdk/docs.py`
check that both offline links open the files from the same checkout.

## Stage a documentation preview

Keep the most recent release at the site root and stage a development
manual under `preview/` only while its version ends in `-dev`. Start
with a fresh tree under `build/`. Extract the verified release
`rustv-docs.zip` at its root, with `index.html` next to `compiled/`.
Run `make docs check-docs` in the development checkout and copy the contents
of `build/site/` into that tree's `preview/` directory. Run
`build/rustv1 run tools/repository/editions.rv -- build/hosted` if the tree
is `build/hosted/`. Stage the hosted tree on the publishing branch only.

Check that only the two home pages and the two generated `editions.css`
files differ from the two standalone editions. Open both manuals in
Chromium and Firefox, follow the links both ways, and open the API index
and playground from the preview. Check both sides of the menu breakpoint
at 760 px and the search breakpoint at 940 px. Keep the release archive,
its scripts and all offline links unchanged. Publishing a release replaces
the pair with that release's clean site.

## WebAssembly source and tests

The [bindings](../playground/wasm/README.md) use the native RustV profile.
`mk/playground.mk` lowers each file to the same relative path in
`build/playground`. `web/sdk_build.rv --playground` uses the same RustV
byte comparison and wasm32 sysroot as the compiled worker.
`playground/Cargo.lock` and `web/console/Cargo.lock` each contain
only the product they build. Only the importer needs Cargo when starting
from source. Run `python3 tools/build_web_frontend.py` after generation
to relink directly. It replaces the old binary after a successful link
and a second check of the worker dependencies.
The manual builder in `tools/build_docs.py` checks each helper separately.
Keep `core/source/source.rv` and `compiler/scanner.rv` in the same group.
Otherwise the checker cannot see the mutable callback of `stream_tokens`
and rejects assignments to `problem`. Run `python3 tests/sdk/docs.py`
after building the manual to check byte offsets and scalar columns.

The browser ABI and the [SDK client](../playground/sdk.js) must agree on
request limits, buffer lifetimes and packed numeric results. Run
`make docs`, `node tests/browser/docs_api.cjs` and
`python3 tests/sdk/language_programs.py --playground`.

## Playground execution history

The [Trace tab](../docs/playground.md#trace-a-program) requests a history
from the existing worker for one program or game frame. Keep ordinary
runs free of history allocation. `playground/trace.js` snapshots text
previews before user statements and on returns. Never retain objects,
device state or WebAssembly handles. Preserve the original source location
and display module names as in `bootstrap/modules.rs`. Line counts continue
past the snapshot limit. The first frame includes startup steps, with the
work and space counters reset for the frame.

A `traceFrom` request sets the file, one-based line and statement visit.
`ExecutionTrace` still counts work, all line hits and stack frames before
the requested visit. Defer snapshots until that visit. Keep the separate
hit count independent of the profile's line limit, even when no steps
were captured. **Step out** uses the recorded stack depth.

`docs/trace.js` owns selection and display. `docs/editor.js` coordinates
source tabs, stale results and requests. `docs/live.js` pauses the current
game and lets any in-flight tick finish. After `make docs`, use
`node tests/browser/trace.cjs` for the worker and `node tests/browser/trace_browser.cjs`
with Playwright for the offline interface.

## Sprite palettes

The sprite editor recognizes an adjacent pixel binding or a direct
`sheet(sprite(image_helper()?), columns, rows)` return. For the latter
use a zero-argument helper with one caller and a single literal
`pixel_art` return. Keep ambiguous uses and computed dimensions as one
image. `node tests/browser/sprites.cjs` checks both declaration orders.
`node tests/browser/sprites_browser.cjs` paints and exports the Butterfly strip.

`docs/sprites.js` reads literal rows in `pixel_art` calls. For named
palette colors it reuses `tuneSource.read` from `docs/tune.js`. Only
six-digit hex constants in the current file qualify. Keep a reference
when the color stays unchanged, including after an undo. A local color
edit updates only its palette token. Tune owns edits to the declaration.
Run `node tests/browser/sprites.cjs` and the offline browser tests
`tests/browser/sprites_browser.cjs`, `tests/browser/tune_browser.cjs` and
`tests/browser/source_tabs.cjs` after `make docs`.

## Visual tile editing

`docs/tiles.js` reads literal `tile_map` rows in the active file. Resolve
local `sprite(pixel_art(...))` pictures without running the program. Use
numbered brushes for other named sprites. Grid marks reuse the sprite
editor's stroke and fill. Dot is ID 0 and marks 0 through F are IDs 1
through 16. Update just the changed number tokens and append new maps as
functions. `docs/maps.js` owns the dialog and keeps history per map.
Compare the filename, source and attachment snapshot before applying a visual edit.
`docs/tiles.js` recognizes typed `list<list<int>>` bindings to `json.decode(embed_text(...))?` relative to the open source tab. Keep file selection static, validate integer rows, preserve whitespace and replace changed attachments in one undoable operation. `docs/editor.js` passes the same snapshot to the file panel, draft and ZIP exporter.

Run `node tests/browser/tiles.cjs` and, after `make docs`, `node tests/browser/tiles_browser.cjs`.
Use the topic heading for cross-links within an API module. For example,
`#upgrade-tcp-to-verified-tls` in `docs/api/net.md` resolves both on GitHub
and through `api_routes` in `tools/docs_read.py`. A Markdown symbol slug
can differ from its interactive call route. Verify with `make docs`.

`tools/build_docs.py` checks links to tools after all guide and API examples
are available. `tools/docs_read.py` points those links at the interactive
manual, including offline.

## Function exercises

Add a `checks` block in `docs/tutorials/lessons.json` for a non-live
lesson with a named function. Keep the visible cases, hint and function
name together. `tools/lesson_checks.py` validates the literals and prepares
the calls and the `rustv test` source for both ZIP downloads. Reuse these
cases in `tools/docs_read.py`, `docs/challenges.js` and `playground/worker.js`.
The worker runs the parsed function in a fresh runtime for each case.
Compare typed return values. The sample output from `main` is separate.
Trace the chosen case using the ordinary history limits.

Keep working answers in `tests/programs/runtime/lesson_solutions.rv`. After `make docs`,
run `node tests/browser/lesson_checks.cjs`, `python3 tests/compiler/lesson_checks.py`
and `node tests/browser/challenges_browser.cjs`. Check that the starter fails,
the solution passes and the downloaded tests still work after editing.

## Playground project tests

`docs/targets.js` counts potential `test_` declarations to show the panel.
`playground/worker.js` discovers and sorts actual cases after parsing all
source tabs. Match `bootstrap/testing.rs` and `bootstrap/exit_status.rs`.
Start each case in a fresh runtime. Never run `main` or publish saves,
downloads or a live player during tests. Only one selected case gets a
trace. Keep lesson grading separate from editable tests in a project ZIP.

For each Lantern game, `tools/build_docs.py` asks the seed compiler to
create a project with `--with-tests`. Keep `starterTests` separate from
`files` so opening a game preserves its default source, assets and export.
`docs/editor.js` validates the full batch before attaching it to a draft.
Adding files never executes them. Check the generated bytes and exercise
each case with `node tests/browser/lantern_starters.cjs build/rustv0`.

`docs/project-tests.js` displays text previews. Use the original token
location for assertions and the declaration for exit statuses. Convert
Unicode columns with `rustvCalls.offset` and discard results on edits.
After `make docs` run `node tests/browser/playground_tests.cjs`,
`node tests/browser/playground_tests_browser.cjs` and `node tests/browser/challenges_browser.cjs`.

## Console exports

`bootstrap/web.rs` validates `--console` for compiled and playground pages.
Preserve the frame requirement for visual exports. The compiled target passes
`rustv_console` to `web/runtime/entry.rv`. The response has `console: true` with no
frame. `web/runtime/game.rv` holds the input cursor and output count across polls.
`core/runtime/worker_messages.rv` advances it on UTF-8 line boundaries and
checks the shared 64 KiB streams and the last downloadable filename.
`web/worker.js` resets both streams on a fresh call. Check `web/runtime/lib.rv` and
`playground/standard.js` together for the supported `std io` subset.
`web/player.js` handles console controls independently of canvas playback.
`docs/editor.js` enables export on a successful run, excludes test runs and
clears the action on edits. User data belongs in the Base64 payload, text
content or form fields.

Build `make compiler-lantern-web docs`. With Playwright available run
`node tests/browser/web_console.cjs build/lantern-local/rustv1 --compiled --browser`
and `node tests/browser/web_console.cjs build/rustv1 --browser`. Omit `--browser`
for just the Node and native checks. `tests/sdk/installers.py` and
`tests/sdk/lantern_component.py` run `tests/programs/language/portable_language.rv` against the
installed SDK on every host.

## Playground target guidance

`docs/targets.js` scans current source tabs, including unsaved helper edits,
without executing code. The catalog's `browser` flag comes from actual worker
operations. `tools/docs_api.py` reads `bootstrap/capabilities.api` through
`tools/target_matrix.py`. A playground call can exist outside the compiled Web SDK.
Use `rustv lsp --stdio --for MODE` to check unsaved edits against the same
inventory. The VS Code setting is `rustv.server.target`. Leave it empty for
ordinary fast source checks. Check hover text with `python3 tests/compiler/lsp.py --catalog`.

`docs/highlight.js` resolves aliases per file and keeps UTF-16 positions
for jumps. The panel shows recognized calls and imports, including dead
code. Only the compiler and worker validate behavior. Keep terminal command
text independent of all input filenames and arguments. Run `make docs`,
`node tests/browser/targets.cjs` and `node tests/browser/targets_browser.cjs`.

## Lantern project picker

`rustv.newLantern` in the VS Code extension works before any RustV
document is open. Keep the starter list in `bootstrap/starters.rs`.
`new-game.js` reads `rustv new --lantern --list --json` and uses the
same configured compiler for creation. Reserve an unused child directory
inside a trusted workspace. The user chooses whether to preview.
Run `node tests/browser/editor_games.cjs build/rustv1` for the prompts and generated
files. Check both plain and recorded projects for the same environment
ignore rules as `tests/sdk/launch.py`. The VSIX allowlist lives in `tools/package_extension.py`.

## Project inspection

The CLI uses the same source index as the editor. `bootstrap/lsp/project.rs` tracks selected sources separately from dependencies. `lint.rs` adds warnings after checking the frontend. `fixes.rs` applies only exact hints about standard modules and operations, or local edits with no ambiguous source spans. Verify the combined buffers with `check::compiler` before writing. Keep the SDK-only restriction on snapshot checks. The formatter's staged replacement checks for concurrent edits. `tests/stages/inspection.py` covers preview, check-only mode, failed verification, CRLF and local dependencies.

## Project API documentation

`rustv doc` uses `lsp/documentation.rs` and `lsp/reference.rs` to generate HTML or JSON from the same project selection and public signatures as the language server. Keep `rustv docs` for the SDK manual. Use relative source paths and deterministic ordering. Render text from user files as escaped data. Only links to collected declarations belong in the page. `compiler/reference_page.rv` groups declarations and renders the navigation, signatures and descriptions. Resolve local imports before bare names. Never link words in a quoted default. `compiler/reference_index.rv` joins each sorted row to its original document and declaration. It builds both directions of direct trait links, reads one summary per source and uses the source’s local aliases in both formats. `bootstrap/lsp/documentation.rs` supplies editor lookups and native paths. `bootstrap/lsp/reference.rs` retains the shared document frame and independent seed renderer. Test `compiler.reference_page` and `tests/stages/project_docs.py`. `compiler/reference_index.rv` parses `doc` and `api diff` arguments by position so the host retains native paths. It decides whether an output is current, may be created without replacement or needs a checked update. `bootstrap/lsp/documentation.rs` keeps file I/O and passes only regular files with the expected marker for replacement. The same RustV module chooses and orders visible declarations using their parent type, builds trait edges and module summaries, and writes JSON in the v1 field order shared with `rustv api diff`. Keep the alias scan in JSON separate from HTML quoting rules. Exercise both with `tests/stages/api_diff.py`. `--check` and stdout modes leave the project untouched.

Collect trait links from `Document::implementations` and `Document::parents` after selecting visible declarations. Empty implementations can live in a different file from the type. Resolve the alias at the header, then check both endpoints against the reference. HTML and JSON use the same sorted links. `--check` must detect removing an empty public implementation even when no signatures change.

Run `python3 tests/stages/project_docs.py` across all three stages. With Playwright installed, run `node tests/browser/project_docs.cjs build/rustv1` for offline navigation, search, narrow screens and script-free reading in Chromium and Firefox.

### Library comparisons

Keep each source in `build_scanner_tool` in `bootstrap/launch.rs` separate. The native console and API comparison embed the scanner and integer reader. Concatenating these sources puts imports after functions and prevents both commands from starting. Run `python3 tests/stages/api_diff.py`, `python3 tests/stages/console.py` and `python3 tests/stages/station_project.py build/rustv1` to check both commands and an offline library upgrade.

`bootstrap/api.rs` accepts either stored exports or in-memory snapshots from `lsp/documentation.rs`. The `required` flag distinguishes a semicolon from a body on a trait method. Keep this optional for reading older `rustv-doc-v1` files. The driver compiles `tools/api_diff.rv` with `compiler/scanner.rv`, `integers.rv` and `bound_proof.rv` in a temporary directory. Keep the proof independent of spelling and parameter diagnostics. The embedded tool compiles apart from the full compiler. Run `python3 tests/stages/api_diff.py` and `python3 tests/stages/station_project.py` to verify it in the SDK. This keeps classification and both reports in RustV on all compiler stages. Match public items by qualified name and kind. A changed relationship or signature outside the supported comparisons needs a review. Run `python3 tests/stages/api_diff.py` and compare two actual exports with `rustv api diff --json OLD.json NEW.json`.

## Native language server

`compiler/editor_declarations.rv` assigns keys, ranges, documentation,
signature labels and visibility to editor definitions.
`bootstrap/lsp/index.rs` supplies token text and source slices and stores
the resulting `EditorDefinition` entries in order. Named variant fields
use `Enum::Variant` as their owner. Positional arguments have labels only.
A restricted constructor hides all parameter hints while local field
definitions stay available. Stop at the first incomplete variant and cap
parameter scans at the enum boundary.
Run `python3 tools/contracts.py compiler.editor_declarations --stage 2`
and `python3 tests/compiler/lsp.py build/rustv2 --catalog`.

When editing import completions, compare `python3 tests/compiler/lsp.py
build/rustv0 --target-only` with `python3 tests/compiler/lsp.py build/rustv2
--catalog`. The Rust seed uses `fixes::import`. The staged compiler uses
`editor_module_items`. Both must preserve line endings and skip locally
bound names and modules already in scope through an alias. Retain the SDK
owner for enum variants and fields so target warnings use the correct
module even after import renaming.

For a generic receiver, `Index::trait_bounds` in `bootstrap/lsp/index.rs` follows module-qualified supertraits and tracks visited declarations. Editor buffers may contain incomplete headers or cycles. Keep the traversal independent of a successful compile. `bootstrap/lsp/features.rs` uses the inherited bounds for member completion and filters redundant, conflicting or cyclic choices at a bound. Quick fixes compare canonical names from the compiler suggestion against local aliases. Preserve the spelling of unrelated bounds and avoid deleting comments. Run `python3 tests/compiler/lsp.py --catalog`.

For a discarded block result the primary diagnostic stays on the closing brace. The related location identifies the exact semicolon. `fixes::semicolon` matches both positions and the current document URI before offering a one-character deletion. `tests/compiler/lsp.py` exercises UTF-16, CRLF, comments and stale requests.

Generic bound fixes in `bootstrap/lsp/fixes.rs` use source symbols, the type parameter list and the compiler's existing bound implications. Locate a method's own parameter before checking its enclosing implementation. Preserve trait aliases and comments. Leave changes to an API's constraints out of the automatic CLI fixer. Run `python3 tests/compiler/lsp.py build/rustv1` for stale diagnostics, unsaved edits and a round trip through the checker.

Keep the built-in bound names and completion descriptions in `bootstrap/constraints.rs::BOUNDS`. The parser uses this list for trait name reservations and `bound_hint`. For a misspelled bound, filter out duplicates, implied bounds and conflicts on either side, then use the ordinary spelling edit in the editor. `tests/compiler/lsp.py` also checks the edited source.

In a type parameter list, `bootstrap/lsp/features.rs` calls `obligations::adds_bound` to omit bounds already guaranteed or ruled out by a previous one. This includes `impl<T: ...>` blocks. The completion description for `csv` names the required import. `tests/compiler/lsp.py` checks suggestions before importing it and a bound fix through an alias. Run `python3 tests/compiler/lsp.py --catalog` to check completions and inferred diagnostics against the driver.

The incremental worker passes `diagnostics` alongside human errors. `check::collect_source` converts byte offsets to UTF-16 ranges, including links to the declaration in other files. Documented SDK packages run in this same worker. For packages outside the catalog and mixed Cargo projects the fallback reads rendered diagnostics and keeps Cargo disabled. Preserve the spelling suggestions used by `fixes::suggestion`.

The `textDocument/inlayHint` and local hover requests use `bootstrap/lsp/hints.rs`. The worker receives the same bounded project snapshot as rename. It runs `type_report::inspect` with no backend. Cache a single exact set of paths and contents, including unsaved dependencies. Discard hints on errors and release the cache on last close. Keep the editor range half-open and convert offsets to UTF-16 at the protocol boundary. Run `python3 tests/compiler/lsp.py build/rustv1` to check dependency edits, failed checks and restoration from disk.

The native driver starts the stdio server with `rustv lsp`. See [editor support](../docs/toolchain.md#editor-support) for configuration. The manual is optional. The self-hosted driver reads project manifests directly. The seed uses the adjacent `rustv-import`. Keep the backend available for verified renames. On Linux, validate an extracted SDK in isolation with `PATH="" /usr/bin/python3 tests/compiler/lsp.py --catalog /path/to/sdk/rustv1`.

- `bootstrap/lsp/protocol.rs` connects the stdio driver to `compiler/editor_protocol.rv`. `compiler/editor_requests.rv` distinguishes notifications, requests and malformed messages before routing. Pass typed feature requests to `editor_plan` in `compiler/editor_features.rv`. Document operations bypass cursor conversion. Completion and signature help do not need a symbol. Resolve rename targets before checking `newName` so an unknown symbol still returns null. Run `python3 tools/contracts.py compiler.editor_requests compiler.editor_features` and `python3 tests/compiler/lsp.py build/rustv2 --catalog`. A request with an explicit null ID is invalid. `compiler/editor_changes.rv` checks revisions before reading text and applies edit ranges to successive snapshots. Only publish the last buffer after all edits succeed. Test `compiler.editor_changes` and `tests/compiler/edit_sessions.py`. `compiler/editor_scope.rv` indexes partial imports, cursor targets, pattern captures and callback scopes from scanner tokens. Treat an unmatched opener as ending at the token count. Keep the definition selectable before its initializer completes. `compiler/editor_snapshot.rv` handles the standalone and project file lists, writing dependency bindings once per owner. Preserve host path equality for duplicate checks. `compiler/editor_diagnostics.rv` maps structured locations and CLI output to LSP errors. Match known paths before parsing line numbers, attach help lines to the preceding error and retain only related locations in the snapshot.
- `compiler/editor_calls.rv` locates the callee and active argument for signature help and navigation. Skip callback headers and nested type arguments while preserving comparisons. Match named parameters before any default. `compiler.editor_calls` covers incomplete expressions and record fields.
- `compiler/editor_fixes.rv` checks exact compiler suggestions and renders quick fixes. An automatic unknown-value fix can insert an import only. Sort edits stably by start before `editor_apply` and preserve the project until every byte boundary and overlap check succeeds. `editor_commit` verifies the snapshot before reporting any proposed fixes. `editor_write` checks all writable destinations, then every original input. Replace files in order and restore only the successful prefix in reverse order. The adapter in `bootstrap/lsp/fixes.rs` must compare the edited bytes during restoration to keep concurrent changes. Run `python3 tools/contracts.py compiler.editor_fixes --stage 2`, `python3 tests/stages/inspection.py` and `tests/compiler/lsp.py`.
- `compiler/editor_bounds.rv` identifies unfinished generic constraints and proposes explicit bound changes. Preserve local aliases, comments and nonredundant requirements. Consult a method’s enclosing implementation only when its own declaration lacks the parameter.
- `compiler/editor_rename.rv` locates the declaration, selects all implementations of the same method or named parameter, rejects duplicate or read-only definitions, checks editable UTF-8 spans in reverse order, emits source-order workspace edits and validates token counts and bindings. `bootstrap/lsp/rename.rs` supplies the project index, contract identity and final compiler check. Test `compiler.editor_rename` and `tests/compiler/lsp.py`.
- `compiler/editor_search.rv` handles workspace folders, qualified symbol queries and ranked responses. It validates binding reports and filters inlay hints by half-open end positions. The host loads only selected projects and caches types against the complete snapshot. Test `compiler.editor_search` and `tests/compiler/lsp.py`.
- `compiler/editor_features.rv` selects reference hits, document symbols and hovers. Token spelling gates key resolution. Only locals ask for inferred types. Use `compiler.editor_features` and `tests/compiler/edit_sessions.py` to check positions, formatting edits and display order.
- `compiler/editor_actions.rv` matches the source, full message and two positions against the server's published diagnostics. Only those reports can select a live code action. Keep `compiler.editor_actions` and `tests/compiler/lsp.py` in sync when a new code gets a fix.
- `compiler/editor_traits.rv` walks inheritance in declaration order and filters cyclic or incompatible parents. Preserve namespace identity across imports. `compiler.editor_traits` exercises incomplete graphs and inline and trailing bounds. `tests/compiler/lsp.py` checks the resulting completion and navigation.
- `editor_sources` in `compiler/editor_index.rv` selects the files to refresh, compile and edit. Tests remain searchable when closed and join a check when a test is open or selected. A missing project permits single-file edits. A broken project, a file outside its source set, failed test discovery or any failed document read clears edit ownership. `Index::load` in `bootstrap/lsp/index.rs` supplies normalized native paths and the document cache. Check `python3 tools/contracts.py compiler.editor_index --stage 2` and `python3 tests/compiler/lsp.py build/rustv2`.

- Editor feature requests retain one project’s indexed documents in `bootstrap/lsp/mod.rs`. `Index::refresh` rereads the active overlays and files, checks URI and full content and requalifies namespaces each time. For consecutive free functions, `editor_index` records restart positions outside open delimiters. Always lex the new buffer. `editor_restart` in `compiler/editor_index.rv` searches old boundaries by byte offset and skips the portion that has already matched. Compare raw bytes, since an edit can fall inside a former UTF-8 sequence. `editor_reusable` checks token agreement, later imports and scope ends before any old state is moved. Its visibility callback yields bindings in increasing token order. Check `python3 tools/contracts.py compiler.editor_index --stage 2` and `python3 tests/compiler/lsp.py build/rustv2 --catalog`. Rebuild the remainder and requalify all names. Keep the worker’s snapshot separate. Run `python3 tools/bench_edits.py --completions --functions 900 build/rustv1` for edit-to-suggestion timings on changing overlays. The last close clears both the feature documents and type hints. `tests/compiler/lsp.py` changes an import on disk with the same size and timestamp after closing its overlay.
- `rustv/sdkReferences` reuses UTF-16 range conversion, the current indexed document, the SDK catalog and hover keys. In `compiler/editor_features.rv` deduplicate only **after** a successful resolution. The first occurrence may be shadowed. Skip constructor patterns and stop at the ninth distinct hit to report overflow for the MCP batch limit. Test `compiler.editor_features` and `python3 tests/compiler/lsp.py build/rustv1`.
- `rustv/checkEdit` is available when advertised in `capabilities.experimental`. `compiler/editor_requests.rv` dispatches it to `EditChecks` in `bootstrap/lsp/check.rs`. The worker has one queue slot and its own frontend. `compiler/editor_diagnostics.rv` bounds each encoded report, retaining the full count (see `test_editor_edit_reports`). Load the project once for both reports, require the current URI, version and project membership and replace only the target in the private index. Keep this path frontend-only. Refuse custom native packages, unmapped failures and incomplete snapshots. Never publish these diagnostics as live errors. For optional `includeFix`, `editor_proposal_fix` in `compiler/editor_actions.rv` derives one bounded substitution from the isolated diagnostic. Preserve `after` unchanged and include a fix only on a clean third check of the same snapshot. No generic bound changes or import insertions. Run `python3 tests/compiler/lsp.py build/rustv1` for open siblings, stale requests, UTF-16 and isolation.
- `compiler/editor_types.rv` follows declared types, aliases, expressions and return types for completion and navigation. Carry pending projections through calls, fields and bindings so `?`, list and map access and nested pattern captures unwrap only matching containers. A numeric tuple step records the entire slot between `.` and `:` so nested positions cannot merge. A chained field cannot borrow the type of an unrelated local or module with the same name. Resolve the callee before following a core helper's first argument. Count depth across files. Keep `editor_field_receiver` with the borrowed callbacks in `editor_types.rv` so `emit-module` can resolve their signatures when checking a single file. Both receiver paths use `editor_receiver_end` and the document's `type_arguments_start` callback. Verify with `python3 tools/bootstrap_report.py`. `Index::member_receivers` separates project keys from SDK records so a method returning a library type can still offer its fields. Test `compiler.editor_types`, `compiler.editor_calls` and `python3 tests/compiler/lsp.py --catalog build/rustv1`.
- `editor_receiver` follows the installed signature through nested SDK fields. A step `@task.Cache:` can unwrap only that single-parameter type, after resolving aliases where the handle was declared. `editor_explicit_type` uses parameter order from the SDK signature. `editor_branch_values` requires a complete conditional with up to four matching arms, bounded tokens and extra depth charged at each split. Exercise the actual web examples with `python3 tests/compiler/lsp.py --catalog --web build/rustv1` and repeat with stage two. The web scan samples dot and enum accesses outside comments and quoted strings. Keep focused tests for shadowing, incomplete input and interpolation.
- `editor_variant_start` and `editor_variant_subject` in `compiler/editor_names.rv` share enum lookup between explicit `::` and dotted completion. Require a real module qualifier, respect shadowed bindings and resolve visible type aliases. Only completion may rewrite a dot. Keep the canonical SDK owner and the original UTF-16 request range in `editor_variant_completion`.
- A malformed match previously reported just the import alias. `compiler/patterns.rv` uses `pattern_variant_spelling` to supply the corrected selector and arm syntax to the compiler, edit checks and repair drafts. Keep the helper with `editor_variant_fix` in `compiler/editor_fixes.rv` so standalone `emit-module` sees the borrowed token callback signature. Convert only bounded, contiguous simple arms of one owner. Keep user expressions and comments intact. Reject ambiguous separators or a stale diagnostic. Run `python3 tests/compiler/lsp.py --catalog --web build/rustv1`.
- `tools/standard_signatures.py` generates `enum` rows in `bootstrap/lsp/catalog.api` only for exported SDK types with complete fieldless declarations. `Catalog::type_detail` shares those choices with hover and MCP. Keep ordinary type annotations and the legacy call-only search stable. See `tests/stages/project/requests.jsonl` and `make check-project-tools`.
- `compiler/editor_calls.rv` reads positional callback inputs from the installed catalog via `Index::callback_source`. Match the indexed pipe header and arity before following a generic slot back to an earlier argument. Resolve the source at the original argument, outside the callback scope. An SDK record such as `http.Request` can also come directly from the signature. `editor_result_source` follows the same catalog slots through SDK results. Preserve residual steps on the generic type, and never infer a transformed value from a callback input. Avoid guessing at named or destructured parameters. Exercise aliases, shadowing, tuple slots, callback arity and field definitions with `python3 tests/compiler/lsp.py --catalog build/rustv1`.
- A callback header must point to an earlier token. Reject invalid positions before continuing a backward scan. A missing SDK return type cannot identify a receiver. Cover partial call sites, declarations and member lookups with `python3 tools/contracts.py compiler.editor_fragments --stage 2`.
- `editor_member_path` in `compiler/editor_completions.rv` selects a visible import, enum, core type or receiver before requesting candidates. A local binding shadows the import. Only a tight dot in an expression may replace the dot with an enum separator. Use `python3 tools/contracts.py compiler.editor_completions --stage 2` and `python3 tests/compiler/lsp.py build/rustv2 --web --typing`.
- `compiler/editor_completions.rv` checks the scanner token and the unfinished suffix at the caret, keeping interpolation expressions active. Fold ASCII case for the prefix and candidate. `editor_module_names`, `editor_scope_base` and `editor_project_choices` filter labels before requesting warnings, signatures and documentation. The host supplies indexed declarations and keeps a single map. Insert imports, builtins, keywords and types, project items and visible bindings in that order so later declarations shadow earlier ones. `editor_receiver_items` filters visible instance and associated members, preserving direct overrides. `editor_sdk_fields` retains the owner for target warnings. `editor_argument_choices` in `compiler/editor_calls.rv` resolves parameters once per open slot and skips the declaration being typed. The seed retains its own completion code. `editor_qualified_module` also filters SDK labels before requesting details. Keep separate catalog cursors for traits, types, calls and enums. Tests in `tests/compiler/lsp.py` compare value, type, bound and implementation positions, including missing imports. For bare dotted receivers, `editor_recent_members` scans at most 1,024 previous token positions and returns up to seven valid labels for the same binding. Keep the exact match first, leave the remaining labels sorted and emit matching LSP `sortText` keys. No usage store. Run `python3 tests/compiler/lsp.py --web --typing build/rustv1` to replay complete, missing and partially typed names. Review first and top-seven counts separately from correctness, since example changes affect the sample. Use `editor_import_layout` for missing modules and keep symbols already in scope. A bare core conversion uses one LSP `textEdit` covering the type, dot and typed prefix. Test `compiler.editor_completions` and `compiler.editor_fixes`.
- `compiler/editor_names.rv` resolves document keys before project lookup. An explicit import alias wins over a definition at its position. Scan bindings backward and check their visibility before resolving a use. Resolve fields and methods in the same RustV module. A double colon introduces a variant and an explicit override suppresses trait defaults. Resolve named arguments inside the callee’s own parameter list. If the target cannot be found, leave the reference unresolved. Test `compiler.editor_names`. The seed retains its own framing, dispatch and coordinates. Clamp split UTF-16 surrogate pairs to the start of the character. Diagnostic columns count scalar values from one, while LSP columns count UTF-16 units from zero. Check `tests/contracts/compiler/editor_protocol.rv`. The symbol index uses the shared scanner and project resolver. Keep its incomplete-source handling useful during an edit.
- Index every trait implementation, including empty bodies. Complete inherited methods from the trait and resolve an override on the type first. When a method returns `Self`, follow the receiver type for chained completions. Use `python3 tests/compiler/lsp.py build/rustv1` for inherited methods and associated functions.
- `index.rs` maps field uses and record literal labels by module and owner. A variant has its own key, and its named payload fields use `Type::Variant` as the owner. Bindings first become visible after their initializer. `compiler/editor_calls.rv` shares the call-site walk for argument labels, signature help and parameter references. The RustV pass examines the full argument list, ignoring nested calls and records. The host resolves declarations and looks up library signatures. For standard fields the RustV pass follows declared types or initializer calls and requires matching `await_rust` use. Keep the catalog lookup behind project name resolution so a local function can shadow an API name. `compiler/editor_completions.rv` classifies the UTF-8 prefix, imports, bounds, qualified paths and type positions before enumerating candidates. Keep the ordered map until all local overrides have been applied, then filter the final labels by prefix. Bound completion resolves local ancestry separately from alias selection. Prefer an explicit standard import alias and suppress both its spelling and its canonical counterpart when a trait is already active. `editor_declaration` keeps a parameter's name separate from its full span, including any default. Omit a leading method receiver from call labels and hide the whole constructor signature if any field is private. A qualified type starting with `private` still names a public field. Apply `editor_index` steps in order so a pattern can exclude constants already in view. The local step carries the end of its initializer, if any. Destructured loop keys and values share that position. Offer standard argument labels only when the shared compiler catalog supports them. Skip filled positions and labels anywhere in the same call. Offer an import edit from `fixes.rs` only for an unbound standard module name.
- `search.rs` indexes initialized folders and the projects of open buffers using the manifest resolver. `rename.rs` follows trait implementations, compares the declaration behind each affected token before and after edits and verifies the whole source set, including tests. Only complete snapshots have owned files eligible for editing. Return edits to the client without writing files.
- `compiler/catalog.rv` resolves generated `args` rows against the compiler signatures and reads full calls, traits, enumerations and record fields. It formats hover labels including `await_rust` and returns byte ranges for names borrowed from the embedded tables. `bootstrap/lsp/catalog.rs` stores those rows in the editor index. Keep the independent seed reader for stage zero. Run `python3 tools/contracts.py compiler.catalog --stage 2` and `python3 tests/compiler/lsp.py build/rustv2 --catalog`.
- `Catalog::restrictions` in `bootstrap/lsp/catalog.rs` snapshots `Target::check` diagnostics by module and member. A targeted server loads type and module restrictions once, then caches operation-specific advice alongside the matching entry on first use. Checking all calls up front slowed the first completion. Carry advice in documentation so signatures, auto-imports and receiver types stay intact. MCP uses the same routine for the installed target. Keep untargeted LSP sessions independent of local packages. See the playground branch of `tests/compiler/lsp.py` and the synthetic command manifest in `tests/sdk/studio_mcp.py`.
- `catalog.rs` combines `bootstrap/standard.api`, `bootstrap/records.api` and `bootstrap/library_types.api` with `bootstrap/lsp/catalog.api` for native editor requests. Only attach descriptions and support labels from `compiled/manual.js` when the version, parameter names, types and result agree. Keep core constructors visible in expressions and recognize module aliases and core types when completing fields.
- Regenerate [all four API tables](library.md#add-or-extend-an-api) together. `python3 tests/compiler/lsp.py --catalog` compares every exported signature, library type and field with the stdio server without a manual. The regular editor tests also exercise malformed, stale and matching manuals.
- `check.rs` sends unsaved snapshots with real paths to an isolated compiler over stdin. The worker keeps an [incremental frontend](architecture.md#incremental-source-checks) across edits and reuses source and line maps only for exact URI and text matches. Keep the worker’s `Index::for_check` separate from the feature index. Byte ranges from the compiler need no second declaration walk. `editor_package_candidate` only rules out impossible package imports. Check possible imports with the scanner and `editor_separate`, then scan the other files if CLI diagnostic widths need tokens. Close the worker when the last document closes. Custom packages and verified rewrites still use a full SDK-only check. Never start Cargo scripts. Diagnostics are versioned and discarded when superseded. Keep only the last published diagnostics for the current generation. Clear them on every buffer change. A code action matches the source, range and message from the client to the server's own report before planning any replacement. Run `python3 tools/bench_edits.py build/rustv1` for edit-to-diagnostic timing over stdio, including the 2 ms delay for an isolated edit. A burst restarts an 18 ms quiet period. Add `--definitions` to measure changes to constants and aliases used in array types.
- `.vscode/extensions/rustv` is a dependency-free workspace extension. Keep the syntax grammar usable in restricted mode. Only start the server from PATH or a machine-level absolute path and only in trusted workspaces.
- Run project commands only on explicit user actions in a trusted workspace. Use `ProcessExecution` with the same executable check as the server, fixed arguments and the active file's directory. Let the CLI discover the project. The extension host test uses a nested game with spaces and an ampersand in its path. It checks both preview modes, selected tests and server shutdown over loopback.

Run `python3 tests/compiler/lsp.py build/rustv1` for protocol and diagnostic tests. Repeat with stage two. The seed checks module imports and target metadata separately. Its full run currently stops at the dotted `site.Status.nOt` enum completion in `check_receivers`. Keep the full stdio catalog check on stages one and two while bringing the remaining editor logic into RustV. Run `make vsix` with `@vscode/vsce` on PATH, then `python3 tests/compiler/vscode.py build/rustv1 build/rustv-0.5.0.vsix` in a graphical environment. On Linux use `xvfb-run -a` for an isolated display. The test uses a temporary profile and a disposable copy of the modules example. Omit the VSIX to test the checkout. Set `RUSTV_EDITOR_ONLY=1` to exercise the language features without creating a Lantern project or launching a preview. Extension versions advance separately from the compiler version. Packaging does not publish an extension.
