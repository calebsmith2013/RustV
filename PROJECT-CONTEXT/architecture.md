# Architecture

## Compiler

- `compiler/shapes.rv` parses semantic types before full syntax checking. The syntax parser owns diagnostics. A malformed declaration stays opaque, while `compiler/trait_arguments.rv` preserves a complete prefix of trait arguments. `bootstrap/shape_adapter.rs` supplies view item types and record defaults by token position. RustV resolves each imported shape as it parses it. The inference graph, alias expansion, layout and trait checks borrow the same `TypeShape` tree. `compiler/trait_binding.rv` walks the parsed receiver with the matching graph IDs in source order. `compiler/alias_requirements.rv` follows nested shapes without expanding aliases. Both keep their worklists in RustV. Only the Rust seed has a separate `Shape` enum. Only catalog signatures interpret `Future<T>` as an SDK future. Keep the type catalog independent of the lazy function catalog during lookup.

- `bootstrap/compiler.rs` is the Rust driver and seed. The [compiler recipes](../mk/compiler.mk) build `rustv0`, which translates `compiler/*.rv` to Rust for `rustv1`. Stage one repeats the translation for `rustv2`. The seed must remain buildable before the generated modules exist.
- `build/manifest.rs` shares `crate::scanner`'s text runtime. Keep `MANIFEST_SOURCES` in `mk/inputs.mk` aligned with `generate_frontend` in `tools/build_portable_sdk.py`. Compare the reader at all three stages with `make check-bootstrap`. TOML syntax errors use the standard library's scalar columns. The integer and decimal host callbacks support the reader's general scalar syntax even though package fields accept strings only.
- `compiler/units.rv` wraps multi-file output in a module per source. Re-export public items and crate-private host functions separately, omitting empty groups. The Rust seed in `bootstrap/compiler.rs` must produce identical bytes. Use `python3 tests/stages/host_functions.py` and `python3 tests/stages/inline_modules.py` to check visibility, callbacks and source locations. `tests/stages/module_targets.py` checks embedded dependencies and excludes the console and Lantern entry point `runner` from the web library inventory.
- For decimal tokens, `compiler/scanner.rv` separates unary signs and limits the token grammar before `compiler/floats.rv` checks separators and exponent digits. Round only once at the declared precision. Preserve the seed's exponent thresholds below 1e-4 and from 1e16 upward so every stage emits identical code. Hex digits can resemble a suffix or exponent.
- Qualify numeric table macros with `self::rustv_modules` in `compiler/tables.rv` and the seed in `bootstrap/tables.rs`. Generated source units import the local native ABI by glob. A host can also have a `rustv_modules` crate in its extern prelude, which otherwise makes macro lookup ambiguous. `python3 tests/interop/native_library.py` checks Rust 2018, 2021 and 2024 hosts with that external name.
- Independent hosted runtimes use distinct `RvList<T>` types. The hidden `into_shared` and `from_shared` adapters in `bootstrap/collections.rs` transfer the same `Arc<Vec<T>>` when element types agree. Nested lists still need conversion at each level where the types differ. `python3 tests/sdk/shared_sync.py` checks pointer identity before a write and independent values afterwards.
- `compiler/abi.rv` checks native names, lays out C declarations, annotates helper borrows and emits C and slice wrappers from parsed signatures. Keep the byte return conversion for C booleans and qualify wrappers with borrowed C inputs as `unsafe`. Visit fields in order, emit only reachable records, and count active parents for the 128-record nesting limit. `compiler/native_output.rv` plans the freestanding C and slice modules and filters native record aliases against the selected kernels. Append the program and runtime fragments by reference. Keep C memory helpers outside the safe module. The seed in `bootstrap/abi.rs` stays independent. Compare with `python3 tools/contracts.py compiler.abi --stage 2` and `python3 tests/interop/native_library.py`.
- Native static libraries and `emit-sync --slices` share fixed array storage, iteration and writes through `bootstrap/scalar.rs`. Keep `RvArray`, `RvSequence` and `RvWriteIndex` in the allocation-free part before the hosted math boundary. `array_to_list` depends on owned collections and stays in `bootstrap/collections.rs`. Exercise local and nested arrays with `make check-os` and compare hosted behavior with `python3 tests/stages/arrays.py`.
- `compiler/arrays.rv` locates constant length expressions before signature discovery. `bootstrap/constants.rs` reuses the scalar evaluator and retains source offsets. Inference treats the length as a second type argument. For explicit calls and function values, `call_instantiation` in `bootstrap/collection_literals.rs` checks the resolved name before parsing a length so a local function can shadow a built-in. `length_argument_end` keeps parenthesized shifts intact. Run `python3 tests/stages/boxed_values.py` to cover every generic prelude operation. `bootstrap/layout.rs` follows inline array elements for recursion. `RvArray` in `bootstrap/scalar.rs` is shared by native and synchronous output. Run `python3 tests/stages/arrays.py` for lengths, bounds and nested writes.
- `compiler/parameter_spans.rv` locates the start, argument name and end for each parameter. `bootstrap/signatures.rs` supplies punctuation bytes from borrowed slices and calls `compiler/types.rv` to scan default expressions. `compiler/lengths.rv` reuses those spans for the scope of each length and uses of aliases and records. The seed in `bootstrap/lengths.rs` keeps independent logic. A default such as `array<result<int, text>>[]` must keep the comma inside the type. Check `python3 tests/stages/default_arguments.py` and `python3 tests/stages/const_lengths.py`.
- [Generic array lengths](../docs/language.md#generic-array-lengths) use one `const N` per header. `bootstrap/lengths.rs` indexes lexical ranges after module binding and before discovery. It marks dimension tokens only in types. Keep the original source offsets. Resolve explicit call arguments by the selected declaration in `collection_literals.rs` because different methods with the same name can mix type and length slots. `semantic_types.rs` gives a declared length a distinct parameter identity. A call shares the inferred slot across all inputs and the result. Never ask users for a `send` bound on a length. Compare `python3 tests/stages/const_lengths.py` with the compiled cases in `tests/sdk/language_programs.py --web`.
- `compiler/scanner.rv`, `records.rv`, `types.rv` and `expressions.rv` handle scanning, record syntax, types, signatures and binary expressions. `stream_tokens` lends each byte range and its first byte to one consumer. `scan_tokens` collects ranges for the console and API tools. `compiler_tokens` classifies each range with `lexeme`. Keep `float_candidate` with the scanner so single-component checks see its callback signature. `compiler/escapes.rv` decodes each quoted run. A zero-width range marks the first invalid token. Retain its start for the diagnostic. `core/source/source.rv` keeps original spellings and stops on the first excess token. Run `python3 tools/contracts.py compiler.scanner stdlib.source --stage 2`. Run `python3 tests/stages/literals.py` for lexing errors after multibyte text. `compiler/syntax.rv` parses statement forms and primary expressions. `parse_primary` leaves the opening bar to the closure parser. Look up a local or constant only for a possible collection constructor. Keep `list[` an ordinary subscript. Check `python3 tools/contracts.py compiler.primaries compiler.syntax --stage 2`. `compiler/patterns.rv` parses pattern heads, constructor paths and field selectors. Their enums and cursor positions must match `bootstrap/syntax_seed.rs`. The shared `bootstrap/parser.rs` handles scope, nested blocks and lowering. `bootstrap/diagnostics.rs` maps backend locations to RustV.
- `loop` is a block expression. The parser records the nearest loop kind and resets it for callbacks. Only an explicit `loop` can receive a value, even when a `while true` lowers to Rust `loop`. The browser meters empty iterations, keeps type hints for `break` and unwinds `return` and `?` separately. Run `python3 tests/stages/syntax.py` and `node tests/browser/loop_values.cjs` after rebuilding stages and docs.
- Use `make bootstrap-report` to regenerate every RustV compiler source with all three stages. See `tools/bootstrap_report.py` and `tests/stages/syntax.py`. The build and SDK packagers discover `compiler/*.rv`. They pass the sorted sources together to `emit-sync --inline`. The driver includes that translation once via `RUSTV_SCANNER_RS`. Choose unique top-level names across components. The report compares the actual assembled frontend as well as independent `emit-module` translations. Test both modes with `python3 tests/stages/inline_modules.py` and `python3 tests/compiler/synchronous.py`. Keep a seed implementation that uses no generated modules.
- `compiler/lints.rv` finds local control-flow warnings by token position. Its independent seed is in `bootstrap/lsp/lint.rs`. `compiler/source_lints.rv` checks candidates against the document index, narrows references to the binding scope and proposes byte edits for `lint` and `fix`. Preserve comments and initializers. The adapter supplies binding, namespace and span queries. Compare the independent seed with `python3 tools/contracts.py compiler.source_lints --stage 2`. Run `python3 tests/stages/inspection.py` for 3-stage parity and checked edits.
- `compiler/symbols.rv` and `bootstrap/symbols.rs` identify source headers and their owners by token position. The standalone test in `tests/stages/symbols.py` also needs `compiler/generics.rv` to find the receiver after a parameterized trait name. `bootstrap/declarations.rs` uses this index for forward calls, record construction and aliases. Variant spans run from the name to its payload's closing delimiter. A unit variant ends at its name. An unfinished payload ends at the token count. Both `bootstrap/semantic_types.rs` and `bootstrap/lsp/index.rs` use these spans with `signatures::parameters`. Preserve positions through nested blocks and malformed headers. Run `python3 tests/stages/symbols.py`.
- `compiler/closures.rv` renders stored function references, actions, borrowed closures and job futures. The driver resolves uses and marks send bounds as RustV requests each capture. Stop before the next binding on an invalid loan. Copy owned inputs per invocation, and lend action state for just one call. `compiler/callbacks.rv` and the seed in `bootstrap/parser.rs` borrow a trait object when forwarding a callback between synchronous functions. Reborrowing an opaque parameter directly makes the backend instantiate another reference type at each recursion step. Run `python3 tests/stages/function_values.py` to exercise direct and mutual recursion.
- `compiler/callbacks.rv` renders the public entry by value, the recursive signature, its forwarding call and explicit `Send` return bounds. `bootstrap/function_values.rs` passes parameter data and retains the independent seed. Balance the separate `@{` and `@}` interpolation tokens before scanning another declaration. The iterative component pass in `compiler/callbacks.rv` selects local cycles for a second entry that reborrows mutable parameters and shares read-only callbacks through one `Arc`. A borrowed read-only closure can lose the `Send` guarantee when passed on to a generic operation such as `seq.map`. Test `tests/stages/function_values.py` and `tests/programs/language/nested_callbacks.rv`.
- `compiler/spelling.rv` measures optimal string alignment through one or two edits for ASCII names. A synchronous callback compares bytes directly in the two borrowed strings. RustV checks length limits, resets ties for a closer match and ignores repeated candidates. `spelling_search` handles both an iterator of borrowed parser names and a RustV list. It stops on an exact match. `compiler/constructors.rv` selects the source offset and only requests alternatives for an extra field. `bootstrap/spelling.rs` retains the independent full table algorithm for the seed. Use `python3 tests/stages/spelling.py` for the independent oracle and error locations.

- `compiler/where_clauses.rv` and the independent seed in `bootstrap/clauses.rs` move trailing predicates to the corresponding type parameters before module binding. Both predicate forms then share the same inference and diagnostics. Keep original byte offsets on moved tokens. The language server indexes the unmodified headers. Run `python3 tests/stages/where_clauses.py` and `python3 tests/compiler/lsp.py build/rustv1 --catalog`.
- `compiler/associated_types.rv` checks required definitions and parses projections. `bootstrap/associated_types.rs` tracks a rigid identity for each projected type, then substitutes the implementation on a concrete receiver. Preserve newly deferred projections during solver replay, including a tuple of projections. Test with `python3 tests/stages/associated_types.py`.
- `compiler/generics.rv` and `bootstrap/generics.rs` locate type applications without treating nested arguments as receiver parameters. `bootstrap/trait_types.rs` relates those arguments to the selected implementation or a rigid parameter. A call with a still-unknown receiver uses the same delayed read queue as record fields. Keep named bound lookup and Rust emission aligned. Run `python3 tests/stages/generic_traits.py` and `python3 tests/compiler/compiler_fuzz.py --declarations --seed 0 --cases 4200`.
- Generic bounds are parsed by `compiler/constraints.rv` and the Rust seed in `bootstrap/parser.rs`. `csv` requires a row schema, with `send` for streaming. Check the record itself in `compiler/obligations.rv`. Its type arguments may be scalar fields. Keep `tests/stages/csv_typed.py` and `tests/compiler/generic_bounds.py` passing on all three stages. Keep `bootstrap/scalar.rs`, `bootstrap/pure.rs` and the browser value checks in `playground/values.js` aligned. The browser checks values at runtime. Native `send` requires Send, Sync and an owned lifetime. Test with `python3 tests/compiler/generic_bounds.py` and `node tests/browser/generic_bounds.cjs`.
- Pattern captures use `as` after a complete pattern. `compiler/pattern_items.rv` parses group, tuple, record, variant and list members, option and result payload endings and `as` captures. A repeated field gets no child cursor, so the diagnostic stays on the label even with a colon. Reserve the binding before checking for a second `as`. `pattern_alternatives` checks the name set against the first choice. A match wildcard waits until every child parsed. A conditional binding must report failed coverage before reading the next alternative. `pattern_integer` represents signed and unsigned bounds as offsets from the type minimum, checks exclusive endpoints before subtraction and diagnoses invalid constant negations at the operand. `compiler/pattern_items.rv` builds `MatchTree` once per choice. `match_program` in `compiler/match_history.rv` reads each arm through callbacks, checks coverage before parsing the guard, then emits code and pending enum and product checks. Include only unguarded choices in the 512-row limit. The parser borrows the same cursor for each synchronous event and opens a new borrow for nested matches. Test `python3 tools/contracts.py compiler.match_program --stage 2`. Keep child indices before parents, lexical binding and field events in source order and named projections in key order. Convert integer offsets to decimal bounds before coverage. Keep functions passing borrowed callbacks to `pattern_fields` and `pattern_items` in the same file for standalone `emit-module` verification. The Rust seed retains its recursive `Case` and independent parser in `bootstrap/patterns.rs` and `list_patterns.rs`. Compare `python3 tests/stages/pattern_coverage.py` and `python3 tools/contracts.py compiler.pattern_tree --stage 2`. `binding_condition` separates `&&` terms and rejects duplicate names before rendering the tuple in sorted order. A leading plain guard can absorb `||`, while a boolean or wildcard pattern can take the whole subject. `compiler/match_bindings.rv` lowers callback arguments, loop bindings, local declarations and condition chains. Evaluate each subject once and keep the old scope until the success path. The driver passes the same indexed trees to `compiler/match_coverage.rv` and `compiler/match_arms.rv`. The RustV checker skips aliases and compares canonical integer bounds without narrowing. It checks owners even after a catch-all, reports missing cases and visits nested option and result payloads left to right. The driver supplies the ordered alternatives and queues remaining enum variants for declaration checking. Keep named fields in sorted order for the linear scan. `compiler/match_history.rv` records earlier unconditional arms once. It indexes each single-field payload separately, checks guarded arms without adding coverage and sends pending enum checks to the driver. Keep the independent Rust seed in `bootstrap/patterns.rs` and `bootstrap/list_patterns.rs`. Integer ranges and list lengths use the same RustV interval map in `compiler/match_ranges.rv`. Shift signed bounds by the domain minimum before narrowing to a word. Moving the map into each call avoids copying the earlier arms. For correlated matches, `compiler/match_coverage.rv` classifies pattern families and finds joint constraints under aliases and single-field constructors. `compiler/match_columns.rv` assigns intervals and missing-case examples for literal, integer, list-length and constructor columns. `compiler/match_product.rv` projects tuples and constructors in declaration order with a work stack. Reserve each sibling's cells before expanding any children. Unknown or duplicate tags and unsupported shapes defer to the structural check. Only render a witness after `pattern_gap` finds a gap. `bootstrap/pattern_matrix.rs` keeps the independent seed and supplies declarations to the RustV projection. Canonical integer bounds become unsigned offsets from the domain minimum in RustV. A constrained list item prevents a length-only projection. The final interval ends at the column size so no high endpoint beyond a word is needed. Only quoted text and slices need a second check. Queue those two `MatchProjection` variants in traversal order. Lists require `match_extract` even without a rest binding. `match_checks` emits a false guard if a list reaches the direct path. Keep alternatives in source order, evaluate the subject once and retry a guarded choice before falling through. `python3 tools/contracts.py compiler.match_arms --stage 2` checks the emitted bindings. `python3 tests/stages/pattern_coverage.py` checks execution and diagnostics. The seed in `bootstrap/list_patterns.rs` borrows the subject and clones successful captures to retain the whole and its fields. `if let`, `while let` and `let … else` accept typed subjects and alternatives with the same binding names. The shared borrowed subject lets each alternative retry without evaluating the input again. The playground publishes bindings together after matching. `tests/programs/types/typed_patterns.rv` also checks `T: json` and propagating expected result types through generic calls in `playground/values.js`. Test with `python3 tests/compiler/patterns.py` and `node tests/browser/pattern_captures.cjs`.
- `compiler/package_scope.rv` resolves local imports using package identities, with direct keys for qualified imports and a visited set for unqualified imports. `package_index` counts each declaring package once, even across split modules. Keep direct routes in manifest key order for `package_target` and stable suggestions. The compiler, editor and playground export reuse this index for every lookup within a source snapshot. The first path of dependency keys gives a shared package its stable identity. For standalone projects, apply the token edits returned by `package_exports` in their original order, from the last span back to the first. The generated names must avoid all original identifiers. Check `python3 tests/sdk/playground_export.py` after rebuilding the manual. Keep the Rust seed in `bootstrap/package_scope.rs` independent. Run `python3 tests/sdk/package_namespaces.py` and `python3 tools/contracts.py compiler.package_scope --stage 2` for aliases, sibling isolation, shared dependencies and ambiguous suggestions.
- `compiler/module_names.rv` encodes bound items with a byte count and escapes package paths. A valid end delimiter is also a UTF-8 boundary. Keep interface offsets relative to the full target. `compiler/module_binding.rv` first resolves headers and declarations across all files, then emits `SourcePart` ranges directly. Qualified references point at the member. A shorthand label, colon and bound value all point at the same token. Empty layouts preserve the file. A file reduced to zero tokens uses `Original(size,size)`. The module and constant passes share `with_files` and `apply_layouts` in `bootstrap/constant_bridge.rs` so the input vectors are restored even on failure. Compare `bootstrap/modules.rs` with `python3 tools/contracts.py compiler.module_names compiler.module_binding --stage 2` and `python3 tests/compiler/local_modules.py`.
- Ordinary source files share declarations but keep their imports local. Explicit namespaces begin with `module name;`. `bootstrap/modules.rs` binds file-local imports, checks visibility and preserves source offsets before callback discovery and constant folding. The browser interpreter receives these same tokens. Keep user-facing diagnostics and test case names readable. Exercise both paths with `python3 tests/compiler/local_modules.py build/rustv1` and `node tests/browser/local_modules.cjs` after rebuilding the manual.
- The compiler sorts inputs to keep module identities stable. `tools/rust-import/` also handles Cargo migration. Its existing `RustV.toml` workspace settings are described in [native projects](../docs/native-projects.md).

### Record visibility across crate boundaries

`bootstrap/record_rules.rs` collects private fields before token erasure.
The Rust seed in `bootstrap/parser.rs` and `compiler/records.rv` emit
crate-visible constructors for restricted records. Keep private fields
crate-visible too so separate source units in the same RustV module can
share them. The source checker still enforces module boundaries within
the crate. `tools/docs_api.py` omits positional constructors for opaque SDK
records. `python3 tests/stages/private_fields.py` exercises a separately compiled
Rust consumer as well as RustV callers.

## Ordering user types

The parser collects `copy`, `eq` and `ord` for both records and enums. Pass the exact derive attributes and execution mode to `compiler/records.rv` when rendering a record. The seed constructs the same output independently. Avoid editing generated text to change derives or function mode. The bound checker in `compiler/obligations.rv` distinguishes partial comparisons from total ordering. `bootstrap/type_requirements.rs` checks fixed field types at the declaration and the solver checks generic arguments at each use.

Run `python3 tests/stages/ordered_types.py` for 5,776 pair comparisons against a Python tuple oracle, sorted graphs, recursive keys and related type errors. Run `python3 tests/stages/comparisons.py` for the compiler versus native checking across mixed shapes.

`tools/build_docs.py::helper_tokens` validates the original SDK sources and packs `copy ord` helper declarations as `copy` for the manual's metadata reader. The helper retains equality. Keep comments for accurate source locations. The build uses the project buffer for one SDK module at a time up to 128 KiB. The worker always uses the 32 KiB file limit and 128 KiB project limit for editor programs. Run `printf '[]' | node tests/browser/docs_worker.cjs` after regenerating the worker to check the byte boundaries. Check the packaged reference with `make docs`, `node tests/browser/docs_api.cjs` and `python3 tests/sdk/docs_read.py`.

## Recursive data

`bootstrap/layout_bindings.rs` supplies validated constructor and alias shapes from all files. `compiler/layout.rv` walks those fields with an explicit stack, builds guarded rules and chooses the first diagnostic in declaration order. It and the independent seed in `bootstrap/layout.rs` resolve two properties for each generic parameter. A parameter may be stored inline or used only through a collection. Passing it back to the same recursive declaration alone does neither. Enable a nested dependency only when every enclosing parameter carries it. After the worklist drains, an iterative walk over inline edges finds a cycle and reports the declaration path. The alias parser separately rejects cycles consisting entirely of aliases.

Run `python3 tests/stages/layouts.py` for all 343 three-record layouts with one field per record, 1,024 forwarding parameters, namespace resolution and a native and synchronous tree traversal.

## SDK package checking

`tools/standard_signatures.py` extracts package functions under `sdk/<package>` in `bootstrap/standard.api`. The same rows drive parameter labels, signature help, fast checks and full builds. `Future<T>` in the catalog becomes an internal `sdk.Future<T>` in the solver. The wrapper expression `await_rust` supplies its result to `?`, matches and field projections. Keep the catalog separate from ordinary Cargo imports with identical names. Unknown host signatures can determine otherwise unresolved type arguments, so full checks leave those inference errors to Rust.

Run `python3 tests/stages/sdk_signatures.py` for the standalone driver, `python3 tests/compiler/lsp.py --catalog` for editor behavior and `tests/sdk/portable_sdk.py` on an installed kit. The directory reader exercises nested options, awaited records and field types in a streamed loop.

## Record visibility

`compiler/record_rules.rv` collects private fields, strict records, aliases and default expressions before module binding. Reserve all field spellings before checking an alias. `bootstrap/record_rules.rs` keeps the independent seed and removes the returned token and offset ranges together. Check `python3 tests/stages/schema_migration.py` for old inputs and `python3 tools/contracts.py compiler.record_rules --stage 2` for source indices and errors. Key the metadata by the same canonical symbol as `modules::bind`. A field is visible in other files of the same module. Use the source module of the active unit for inferred and deferred projections, including writes. `Declarations::value` checks construction and updates. Function references check the constructor separately. Patterns only check the fields they bind. Maintain privacy errors when the backend is asked for raw diagnostics. Automatically generated decoders cannot enforce a factory invariant, so private fields are rejected on JSON and CSV records.

Keep inherited methods in completion while omitting private fields, constructor parameters and hidden labels in public documentation. See `bootstrap/lsp/index.rs`, `tests/stages/private_fields.py` and `tests/compiler/lsp.py`. Check the public API with `rustv doc --json` and compare with `--private`.

## Incremental source checks

`bootstrap/frontend.rs` keeps only the last successful source snapshot per session. `compiler/interfaces.rv` and its seed use the declaration scanner's opening braces to identify function bodies and embedded inputs. Retain everything outside function interiors with original offsets. Replay name binding, signatures, defaults and type checking against those headers plus changed bodies. Reuse requires byte-identical body text and an unchanged file set. Keep body elision out of translation, native metadata and verified rewrite paths.

`edit_state` and `edit_session` in `compiler/interfaces.rv` distinguish cold, unchanged, body-only and header edits. A file added or removed forces a full check. Only a changed header in the same file set requests the dependency graph. `edit_omissions` pairs reusable slots, compares original byte ranges and never skips an external input. On a changed interface, `compiler/dependencies.rv` pairs functions by owner and name. `compiler/interfaces.rv` indexes references and header positions once per changed file. `bootstrap/dependencies.rs` borrows exact header slices for comparison, including visibility and defaults. `edit_reuse` computes the full dependency graph and previous body indexes in RustV. When other declarations change, `definition_ranges` in `compiler/dependencies.rv` separates top-level constants, aliases, records, traits and implementations from the remaining structure. Track references between definitions in every file so an imported constant can invalidate an alias, then its users. Link each record or trait with its member names and each implementation with its owner. A change to `iter` can invalidate `for`. Include the old edges because a removed field or default method can still have callers. Only pair methods with identical owner, name and header. Fall back on ambiguous owners, changes to the set of definitions, visibility edits or references from unmodelled declarations. Changes to imports and the file set also invalidate reuse.

When creating each snapshot, group identifier tokens from headers and bodies by spelling. Save the indexes of their enclosing functions once per spelling, including names that a later declaration might shadow. At this point the scanner has expanded interpolated expressions and skipped comments. Default arguments, stored functions and expressions in strings count as uses. Literal text does not. Looking up each spelling once avoids rescanning all unchanged files on an interface edit. A shared spelling across namespaces may recheck extra bodies. `compiler/dependencies.rv` walks the reverse graph to a fixed point, including cycles. Same-interface edits skip graph construction. The language server checks the document generation before publishing.

`compiler/editor_diagnostics.rv` schedules project checks by open-file slot. Native paths, the compiler and the condition variable stay in `bootstrap/lsp/check.rs`. A generation change or shutdown between indexing and checking discards the pending index. Before publishing new reports, clear URIs that left the snapshot, including closed dependencies. The edit queue checks the version and remaining byte budget before cloning any buffers. Exercise the transitions with `compiler.editor_diagnostics`. The first pending edit gets a 2 ms delay. Further edits before the worker takes that snapshot restart an 18 ms quiet period. Keep the deadline with the latest buffers under one lock. If a previous check runs past the deadline, the worker can start immediately. `python3 tests/compiler/lsp.py` sends a burst, an out-of-order update, a repair and a shutdown with a pending edit. It also consumes diagnostics for incomplete calls before reopening the same document with reused version numbers.

Run `python3 tests/compiler/edit_sessions.py` for incremental versus fresh diagnostics and watch mode. Use `--seed 0 --cases 1600` to replay edits to a three-file project with `tests/compiler/edit_variants.py`. The test compares plain text and JSON after every edit and mutates the last successful revision. It then alternates generated programs and declarations in that session. Use `--seed 4000 --mutations 5000` to exercise both generators over seeds 4000 through 6499. Failed revisions must leave the last good snapshot intact. `python3 tools/bench_edits.py --frontend build/rustv1` times the isolated checker without the editor delay. Compare the body and signature cases to measure the effect of invalidation.

## Interpolated text

Each escape consumes exactly the characters inspected, including an invalid final digit. This matters when locating the next field. `compiler/escapes.rv` uses the same digit values as integer and hex byte literals in later stages. If a string span is incomplete, the driver checks its escapes before reporting a missing closing quote.

`compiler/nested_strings.rv` identifies complete nested strings in later stages. Its explicit stack saves the opening quote and the parent brace depth. The Rust seed uses recursive scanning. `bootstrap/interpolation.rs` hides nested quoted values from both outer scanners and the formatter using byte-for-byte padding. `compiler/field_tokens.rv` reads the outer words, decodes each escape, and records the original position for every decoded byte. Keep masked and restored text the same byte length. The token sink can fail at any prefix, literal, cursor, expression or terminator. The `compiler.interpolation` trials reject each write in turn and check that no further token is read or emitted. Split fields using the masked bytes and scan only the restored expression recursively. Remap nested offsets even if scanning fails. This preserves source coordinates, escape layers and compatibility with `\"`. Colons inside calls, subscripts and records belong to the expression. `docs/highlight.js` tracks the same boundaries in UTF-16 for editor selections. Run `python3 tests/compiler/interpolation.py`, `node tests/browser/docs_api.cjs` and `node tests/browser/docs_worker.cjs <<< '[]'` after rebuilding the compiler and manual.

`compiler/formats.rv` checks the first two Unicode scalars for fill and alignment, then validates the static suffix. A second alignment marker makes the first one the fill. The playground parser reads the canonical token in Unicode mode. Keep these rules equivalent to the Rust seed in `bootstrap/interpolation.rs`, including diagnostic priority on malformed input. `interpolation_piece` and `interpolation_field` take the output buffer by value and return it to the parser. Keep the buffer and the field expression on their last use to avoid copying large fragments. Pass only the validated alignment and canonical ASCII suffix to the emitter. `percent_literals` reserves one column inside numeric padding or applies alignment to the whole percentage. Bind each value once before calling `write!`. The Rust driver quotes the final literal, including invisible fill characters. Run `python3 tests/stages/format_fields.py` for stage agreement, compiled examples and Python comparisons.

During declaration discovery, `json sparse struct` has the same JSON capabilities as `json struct`. The extra modifier changes encoding of absent fields only. Check generic payloads through both forms with `python3 tests/stages/obligations.py` and `python3 tests/compiler/value_calls.py`.

## Embedded files

`compiler/embedded_files.rv` checks quoted paths, file counts and byte limits. A cached slot belongs to one canonical parent directory and one spelling. Test the cache before charging the 512-file or 32 MiB limits. Recheck a binary slot when it first becomes a text input. `asset_definition` appends one backing value per slot and only the required accessors. Browser paths take precedence over inline bytes, except for self-contained bundles. Native builds use `asset_filename` both for staging and for the generated include. `bootstrap/assets.rs` owns canonicalization, file reads and the original data for build receipts. Run `python3 tests/compiler/assets.py build/rustv2` and `python3 tools/contracts.py compiler.embedded_files --stage 2`.

`compiler/preview_commands.rv` plans `play` and `package`. It consumes switches before value options, stops at `--` and returns source indices. `bootstrap/play.rs` keeps OS strings, file checks and child process creation. Native play forwards run flags. Native packaging accepts an output but no game arguments. Run `python3 tools/contracts.py compiler.preview_commands --stage 2` and `python3 tests/sdk/play_server.py build/rustv1` with the offline player installed.

`compiler/preview_files.rv` checks the preview request method, host and browser context before the driver takes its snapshot. The returned body tag refers to one of three existing buffers or a short text reply. Keep the header's byte count and the test revision paired with the same snapshot. Run `python3 tests/sdk/play_server.py build/rustv1` for the live loopback checks.

`compiler/preview_files.rv` discovers test fixtures per source file, including aliases, before `bootstrap/preview_tests.rs` resolves paths and rejects symlinks. Count all source bytes, including files already in the player. Only test files and assets count against the attachment limit. `preview_reply` consumes the sorted names and files lazily. Both the browser exporter and test preview call `web_payload`, which uses the synchronous `std encoding` implementation. Keep the standalone Base64 writer confined to stage zero. Run `RUSTV_DOCS=build/site python3 tests/sdk/play_server.py build/rustv2` with the matching offline manual.

`compiler/sdk_doctor.rv` drives `rustv doctor` in report order. Keep the
first manifest for the compiler comparison and select the first host pack
for the sample independently. Use `sdk_runtime` for the same prebuilt and
host markers as the linker. `--quick` omits the sample. A kit with no host
target still links every pack. `bootstrap/sdk.rs` owns filesystem and
process calls. Only successful runs supply output for the exact comparison.
Run `compiler.sdk_doctor` and `tests/sdk/sdk_commands.py build/rustv2`.

`compiler/driver_commands.rv` parses `rustv docs`, checks anchor names and
escapes UTF-8 bytes in local file URLs. `bootstrap/sdk.rs` canonicalizes
the path and opens the browser. Compare `tests/sdk/sdk_commands.py` with
the UNC and drive letter cases in `compiler.driver_commands`.

`compiler/web_options.rv` checks web flags after value switches are removed. `web_target` verifies resolved imports before choosing the text runtime or Lantern Web. A console using `color`, `sdl` or `raster` still needs the graphics component. `web_application` encloses the generated body and assets. `web_backend` emits the fixed WebAssembly flags. For compiled text programs, `web_sources` returns a release flag and file indices so `bootstrap/web.rs` preserves native paths. `-O` adds fat LTO with one codegen unit only for the standalone console built by `direct_worker`. The Lantern package may lack bitcode. Keep the default link path for iteration and retain the browser limits in both builds. Keep source paths native in `bootstrap/web.rs`. The Rust backend parses even its remap flag as UTF-8. For non-UTF-8 output directories, write its inputs to a private system temporary directory and still rename the finished export within its destination. The Linux case in `tests/sdk/console_component.py` checks both paths and cleanup. Exercise `python3 tools/contracts.py compiler.web_options --stage 2` and `tests/sdk/console_component.py`. Browser console and playground arguments include one joining space per gap. Check all sizes before testing UTF-8 so errors match the bootstrap. Preserve `docs/project.js` field order in `web_fields`. `web_attachments` keeps compile order, reserves `main.rv` and uses `bundle_path` and Unicode lowercase keys to check for shadowed paths. Check source lengths both at discovery and after reading the files.
`web_page` checks the matching player before requesting an offline compiler
or encoding a web program. Check both export paths against the seed with
`tests/sdk/playground_export.py` and `compiler.web_options`. The offline
compiler must have a WebAssembly prefix and a Base64 alphabet. This check
guards the script insertion point and does not authenticate the SDK. With `RUSTV_DOCS` set to the matching manual, run `python3 tests/sdk/playground_export.py build`.

Standalone console exports pass the RustV `WebCodegen` record from
`web_sources` to `web_backend`. Keep source selection, validation and flag
order in [web_options.rv](../compiler/web_options.rv). `-O` retains size
optimization, `-O3` requests speed and `--simd` enables SIMD128 independently.
Check the emitted arguments with the `compiler.web_options` contracts and
run `tests/sdk/console_component.py` against an installed console kit.

## Formatting source

`compiler/source_format.rv` consumes the original source and the scan of the masked outer strings. Read spellings from the original text, using both boundaries already reported by `compiler_tokens`. Resolve a following offset before slicing so even a multiline call borrows the source. Keep a type nesting stack separate from the delimiter stack so shifts in parenthesized array lengths still join. Defer empty rows until the next nonempty line. `format_options` retains path indices so native names survive without UTF-8 conversion. `format_files` must prepare every edit before publishing check diagnostics or saving anything. Each save still rechecks the source on disk. `test_format_document` distinguishes an ordinary bitwise or from a parameter list and checks continuation indentation after assignments and before method calls. `bootstrap/format.rs` compares tokens again before writing any file and keeps the seed formatter independent. Run `python3 tests/compiler/format.py build/rustv2` and `python3 tests/stages/bit_updates.py` for formatting and shift coverage.

## Test coverage reports

`compiler/source_sites.rv` builds SDK probe tables and the per-process
location table. `source_positions` maps parser indices to Unicode scalar
columns for ordinary and SDK probes in the same order. Keep the fallback
for end-of-file positions in `bootstrap/test_coverage.rs`. Compare
`RUSTV_CONTRACT_SDK=core/bytes/utf8_text.rv build/rustv2 emit-module core/bytes/utf8_text.rv -o build/measured.rs`
with the same command using `build/rustv0`.

`compiler/test_reports.rv` validates a complete bitmap before counting
any hits. `report_probe` returns the new count, cumulative trial flag and
current test mark. Only the current mark belongs in a per-test trace.
`report_coverage_file` formats coverage one source at a time. Decision
and arm numbers follow the native ordered source map. For LCOV, use a dash
only when every arm of a decision was missed. Keep property trial output
out of LCOV. `report_below` rounds the required hit count up using integer
quotients and remainders so displaying a rounded percentage never changes
a threshold. `bootstrap/test_coverage.rs` keeps the original paths, checks
the output again and renames the completed report. Compare the three
stages with `python3 tests/stages/test_coverage.py`.

## Test and benchmark discovery

`compiler/test_cases.rv` walks scanner tokens for the native runner and preview. It only fetches full spellings around possible declarations and advances a shared byte cursor for one-based lines. Preserve token ownership for preview fixtures. Move the ordered case table into `discover_cases` and back for each file. Check all names for duplicates before `case_selection` applies the filter and lists qualified names in dispatch order. This avoids a second copy of the table on each insert. `case_options` validates test and benchmark modes after shared value switches have been removed. An omitted iteration count selects 100 for `test --bench` and lets `bench` select its own plan. `case_execute` permits empty matches within one workspace member. `case_workspace` in `compiler/workspace_plan.rv` combines matches in manifest order and publishes failed assertions only after a complete collection. `tests/compiler/workspaces.py` checks that a missed filter or invalidated lock preserves the last report. `case_sequence` continues after failed assertions and retains the first collection error. `case_publish` orders complete coverage before a suite failure and benchmark history after success. Keep the operating system status, process launch and elapsed time in `bootstrap/testing.rs`. Check `python3 tests/stages/test_cases.py`, `python3 tests/stages/test_coverage.py` and `python3 tests/stages/benchmark.py`. `case_harness` emits the test application from sorted, validated case names and compiler symbols. Keep paths out of generated dispatch. `compiler/test_clock.rv` parses time traces and controls replay order. `bootstrap/test_time.rs` still owns bounded file reads and fresh processes. Run `python3 tests/stages/task_deadlines.py` to replay real traces. `bootstrap/testing.rs` keeps the independent seed. Check `python3 tests/compiler/test_runner.py build/rustv2` and `python3 tools/contracts.py compiler.test_cases --stage 2`.

## Source locations

`compiler/recovery.rv` and the `bootstrap/recovery.rs` seed isolate a complete failed statement inside a balanced function, insert a missing terminator before a statement keyword, or omit the body with `@elided`. `compile_tokens` retries only for failed native source parses, using fresh declarations and original byte offsets. Carry package ownership and target restrictions into each pass. Otherwise a syntax error can make unrelated dependencies with the same module name collide. See the `east.config` and `west.config` edit checks in `python3 tests/compiler/lsp.py build/rustv1`. It always returns an error and discards recovered code. Up to seven retries are allowed. Use `statement_start` for both diagnostic hints and fixes. `function_sites` in `compiler/interfaces.rv` supplies the same balanced functions to incremental checks and recovery. `recovery_edit` returns the range and optional token with its original byte offset. Match the last token at an offset so a synthetic semicolon cannot hide the next statement. `recovery_messages` retains the first error even if a later parse succeeds. Run `python3 tools/contracts.py compiler.recovery --stage 2`. After a completed block followed by a new statement keyword, preserve the block when recovering a later statement. Check `tests/stages/recovery.py` for Unicode ranges, failed builds, dependency suppression and verified repairs. Keep the editor and CLI on the same exact hint in `bootstrap/lsp/fixes.rs`.

`bootstrap/source_diagnostics.rs` collects original offsets for `check --fast --json` and incremental editor checks. `compiler/type_diagnostics.rv` emits a structured entry per bad argument. A local semicolon edit takes priority over a related declaration. Group adjacent human-readable errors by call offset and declaration identity. Count whole groups towards the 64-message limit. The seed keeps its independent formatter in `bootstrap/diagnostics.rs`. Later stages use `compiler/diagnostic_spans.rv` to recover normalized literals up to the next original token boundary and render structured entries. Keep the byte reader borrowed. Index positions lazily every 1024 bytes per file and report one-based Unicode scalar columns. A checkpoint can bisect a scalar, so count leading bytes. Stage zero provides independent ranges and JSON for comparison. Run `python3 tests/stages/source_diagnostics.py` and `python3 tests/compiler/edit_sessions.py` for cold and incremental comparisons.

The parser records the start of a qualified `error.here()` or `error.trace(...)` call before resolving the module alias. `bootstrap/source_sites.rs` sorts nested calls by source offset and maps their original indices to one-based line and Unicode scalar columns. Each source unit gets a constant array only if it uses these operations. Store only the filename. The host and synchronous implementations both turn a borrowed site into an owned location on demand. Assertion reports reuse the coordinate calculation and keep their full test paths.

## Block exit checks

`bootstrap/parser.rs` and `bootstrap/patterns.rs` record structured events in evaluation order. `compiler/flow.rv` and the independent seed in `bootstrap/flow.rs` track normal completion, breaks and propagation with an explicit stack. Merge alternative arms, keep short-circuit operands optional, consume breaks at their loop and isolate callbacks. Add implicit `unit` constraints at reachable closing braces and reject a `let … else` that can continue. `bootstrap/frontend.rs` marks previously checked bodies with the internal `@elided` token. An empty edited function still needs checking.

`Flow::discard` keeps a possible semicolon separate from the block result. Only a reachable implicit unit mismatch can refer to it. In `bootstrap/inference.rs` compare complete solved types before offering removal or propagation. `Graph::binding_for` follows unresolved slots into the actual initializer type before recommending a local annotation. Run `python3 tests/compiler/diagnostics.py`, `python3 tests/stages/source_diagnostics.py` and `python3 tests/stages/inference_holes.py`.

Run `python3 tests/stages/control_paths.py` for branch combinations and backend comparisons. `python3 tests/compiler/edit_sessions.py` checks deletion and restoration of a function body.

### Deferred actions

`compiler/cleanup.rv` selects the reverse suffix of active actions for each typed exit in `bootstrap/ir.rs`. Token positions identify lexical block, iteration and local propagation boundaries. `bootstrap/cleanup.rs` saves the exit value once and emits one-shot closures or native futures. Each callable resets its enclosing loop, propagation and cleanup boundaries. The stored-function capture rules freeze the registration snapshot. Check with `python3 tests/stages/defer.py`.

## Local propagation

The seed and `compiler/syntax.rv` recognize `try option` and `try result` as expression prefixes. `bootstrap/parser.rs` gives each block a local destination for `RvPropagate::branch` and uses explicit loop targets when necessary. This preserves the surrounding task, return and loop scopes. Reset both targets inside callbacks. In the worker, `Propagated` also exits an ordinary call but is the only signal a try block handles. Cover nested control flow, custom errors, synchronous hosts and typed JSON with `python3 tests/stages/syntax.py` and `node tests/browser/try_blocks.cjs`.

## Named arguments

The Rust seed consumes a leading `mut` before parsing each parameter type. For fresh and cached scanner signatures, `bootstrap/parser.rs::parameter_references` skips that modifier before registering type references. Keep nested `mut` tokens visible to `bootstrap/declarations.rs` so the fast checker rejects them at the same source position as other unknown types. Run `python3 tests/stages/fast_check.py` and `python3 tests/compiler/compiler_fuzz.py --seed 209892 --cases 1 --native` for the callback return type regression.

The signature scan in `compiler/types.rv` and `bootstrap/signatures.rs` collects parameter names and callback positions before parsing bodies. `Declarations::discover_calls` lends the same token list to all headers. Keep the range after any method receiver and before the body. Bound the default expression walk to that range so an incomplete signature cannot consume the next declaration. Compare punctuation directly in the token list after checking the bound. Check the closing delimiter after a loop, including when the last token was a trailing comma. Use `type_token` for values that need an end marker. Run `python3 tests/compiler/type_parser.py` for truncated signatures and trailing commas. `compiler/argument_labels.rv` checks the positional prefix and maps each label to its slot. `bootstrap/named_arguments.rs` retains the names and assigned positions. Preserve source evaluation order, early exits, callback inference and source spans when reordering. A label becomes `@argN` in the browser token stream. The evaluator uses the corresponding parameter type when evaluating each argument in source order. Run `python3 tests/stages/named_arguments.py` and `node tests/browser/named_arguments.cjs` for source functions.

`compiler/arguments.rv` plans and renders temporaries, default wrappers and stored calls once the parser assigns parameter positions. An empty argument list can still require a slot for each default. A stored asynchronous function receives one tuple. Keep inline closures at the call site to retain type inference. Evaluate stored function expressions alongside other values in written order. The Rust seed in `bootstrap/named_arguments.rs` handles the same layouts. Qualified library calls share their labels with the editor via the sorted `args` rows of `bootstrap/lsp/catalog.api`. Match callbacks by resolved position, including mutable retry callbacks and Lantern. Run `python3 tests/stages/standard_labels.py` for reversed names across the module catalog and `python3 tests/compiler/lsp.py` for signature help and completions. The probes supply typed values and callback parameters for generic slots. A diverging placeholder alone leaves these slots unresolved. Standard labels target compiled code.

### Defaults

The native compiler parses default expressions in the declaration scope. The RustV header scan in `compiler/types.rv` and the seed in `bootstrap/signatures.rs` skip nested expressions to find the next parameter. `bootstrap/parser.rs` keeps a full-arity entry point for callbacks and hosts. Calls with omissions use a second entry point that takes `Option<T>` per default and evaluates each missing value after the preceding bindings. Explicit `none()` stays distinct. Verify both output modes, diagnostics and editor navigation with `python3 tests/stages/default_arguments.py`, `python3 tests/compiler/signatures.py` and `python3 tests/compiler/lsp.py`. Playground support is deferred.

## Methods

`iteration_method` and `deferred_method` in `compiler/dispatch.rv` select user-defined iteration and method calls whose receiver becomes known after closure creation. Built-in collections bypass inference. Keep the early `iter` name check in `bootstrap/implementations.rs` before mutating the type graph. The Rust seed retains its own lookup. Run `python3 tests/stages/user_iteration.py` and `python3 tests/stages/closure_types.py`.

`method_dispatch` in `compiler/dispatch.rv` checks callable fields before receiver lookup. A bound parameter overrides an inferred owner. Borrowing an argument layout defers visibility and never selects a scalar method. The parser supplies live type and bound queries and records `E0599` on a failed lookup. Run `python3 tests/stages/method_checks.py` and `python3 tools/contracts.py compiler.method_index --stage 2`.

The symbol index identifies each method's enclosing type before code generation. `bootstrap/methods.rs` indexes method signatures separately from free functions. `bootstrap/implementations.rs` parses `impl` and evaluates the receiver before any named-argument temporaries. `self` is an owned RustV value and `mut self` changes the local copy. Keep generated method names, receiver types, module access checks and LSP keys in sync. Run `python3 tests/stages/methods.py` and `python3 tests/compiler/lsp.py` after rebuilding all stages.

An unresolved method receiver can use a shared argument layout during parsing. `Types::finish_methods` in `bootstrap/semantic_types.rs` follows later constraints before checking visibility, bounds and the specialized signature. It projects inputs and output through a pending function type. A chain may need another pass after an earlier method supplies its result. Preserve each generic parameter's original bounds even after leaving its scope. Run `python3 tests/stages/receiver_types.py` and `python3 tests/stages/closure_types.py`.

Method and trait diagnostics share `declarations::check_arity` with
ordinary type declarations. The seed formats the count independently.
Later stages call `declaration_arity_issue` in `compiler/type_uses.rv`.
In `bootstrap/implementations.rs`, exclude associated bindings from the
positional count. Reject an empty `<>` separately once the count is valid.
Run `python3 tests/stages/receiver_types.py` and
`python3 tests/stages/generic_traits.py` on a fresh three-stage build.

## Associated functions and dispatch

`compiler/method_index.rv` indexes owners, aliases and shared defaults across files. `compiler/dispatch.rv` chooses a visible receiver and distinguishes associated functions from value methods. `bootstrap/methods.rs` keeps the Rust seed and connects parser bindings to the RustV index. The scanner and body parser share `signatures::receiver_width`. For a type call, specialize the enclosing type separately from the function slots and omit the runtime receiver. `Self` inside an `impl` uses the current type, including defaults that forward via `Self::` in generated Rust. A pattern or callback can provide an inferred type even without a named constructor. Run `python3 tests/stages/associated.py`, `python3 tests/stages/receiver_types.py`, `python3 tests/stages/methods.py` and `python3 tests/compiler/lsp.py`.

## User-defined iteration

`compiler/collection_literals.rv` reads list, array, map and set entries. It requests one typed operand at a time from `bootstrap/collection_literals.rs` and resumes at its returned cursor. `literal_step` requires forward progress within the token stream and clamps error positions to its end. A fixed repeat must finish at the closing bracket. Validate exactly one ordinary item in `array_body` before indexing. Exercise these helper preconditions independently with `python3 tools/contracts.py compiler.literal_bounds --stage 2`. Keep a leading spread as the initial ordered tree. The array count can come from a const parameter and needs the original type ID. The standalone escape test includes `compiler/scanner.rv` because integer parsing calls `digit`. Run `python3 tests/stages/literals.py`, `python3 tests/stages/collection_literals.py` and `python3 tools/contracts.py compiler.literals --stage 2`.

`compiler/loops.rv` generates loop headers and jumps. `bootstrap/parser.rs` keeps source typing, lexical scope and flow edges. A lazy source lives outside the labelled loop, so `continue` inside a local `try` always targets the cursor advance. Both statement and comprehension paths must append the matching closing text. `compiler/cleanup.rv` gives a local `try` priority over external error conversions and places deferred actions on the failed branch of `?`. The Rust seed lives in `bootstrap/syntax_seed.rs`. Compare with `python3 tools/contracts.py compiler.control --stage 2` and `python3 tests/stages/iter.py`.

`Parser::iteration_source` in `bootstrap/implementations.rs` chooses a visible `iter(self)` before the usual loop or comprehension binds its patterns. Resolve an inferred source only when the project has an `iter` method. Pending projections remain available for final checking. Apply one conversion, then use the existing index, map, view or lazy stream path. A returned `iter.Iter` needs `Advance` even when the importing module uses no `std iter` alias. Run `python3 tests/stages/user_iteration.py` and `python3 tests/stages/iter.py`.

## User-defined bounds

In a generic declaration, `Types::specialize` creates a distinct rigid type for each parameter and for a trait's `Self`. Local annotations use the same slots. Calls still get fresh inference variables. `compiler/bound_proof.rv` and the seed in `bootstrap/obligations.rs` check bound implications, including the difference between numeric comparisons and total order. Format errors with the parameter's source name. Run `python3 tests/stages/generic_bodies.py` and `python3 tests/compiler/generic_bounds.py`.

`bound_proof` in `compiler/bound_proof.rv` and the seed in `bootstrap/obligations.rs` classify implied, incompatible and missing bounds. The checker and editor share this decision. `integer` supplies total order and arithmetic. `float` implies `signed`, which permits negation. Both `signed` and `integer` imply `number`. Plain interpolation still needs `show`. Keep the operator requirements in `bootstrap/inference.rs` aligned with the traits in `bootstrap/scalar.rs`. `RvInteger` supplies standard range iterators for concrete endpoints so generic loops work on stable Rust without a heap or the unstable `Step` trait. Verify native, synchronous and freestanding code with `python3 tests/stages/numeric_bounds.py`.

For default methods, discovery records whether a trait declaration has a body. After all signatures are known, `Methods::link_defaults` links each inherited name to the original trait signature unless the implementation supplies an override. Keep an empty `impl` in this pass. The seed and `compiler/constraints.rv` require only bodyless methods. Run `python3 tests/stages/trait_defaults.py` to compare native and synchronous execution, across-module visibility and diagnostics.

`compiler/obligations.rv` classifies resolved generic requirements. `bootstrap/obligations.rs` contains the independent seed and the evidence from declarations and implementations. Store bounds with the header slot they constrain. Instantiate obligations with the same fresh variables as the call and visit resolved element types only after the inference graph settles. Skip opaque native terms. Match specialized implementation targets against the solved receiver with `Pattern::bind`. The per-file template uses fresh slots for implementation parameters, including nested, repeated and reordered arguments. Keep matching read-only so a failed obligation cannot affect later calls. Check generic captures in `bootstrap/function_values.rs` and spawned arguments in `bootstrap/parser.rs`. The backend verifies opaque host values and complete future layouts. `python3 tests/stages/obligations.py` compares check, snapshot, sync and module diagnostics with no backend on PATH.

`compiler/constraints.rv` checks declared bounds and method labels. `bootstrap/constraints.rs` retains the seed check and tracks trait definitions, implementations and active type parameters. `bootstrap/semantic_types.rs` compares substituted method signatures, including trait `Self`, parameter and result aliases and generic parameters matched by position. Method call slots are ordered as method parameters, enclosing implementation parameters and finally the receiver type. Connect the receiver before checking the arguments to keep nested field and callback types through chains. Host-only terms remain opaque. Run `python3 tests/stages/receiver_types.py` for all three stages without a backend on PATH. The public trait name controls visibility across modules and each implementation lives in the type's module. Run `python3 tests/stages/traits.py` with all three stages, then `python3 tests/compiler/generic_bounds.py` and `python3 tests/compiler/lsp.py`.

### Supertraits

Discover direct links before checking bodies in any source file. `bootstrap/supertraits.rs` shares one graph between method lookup and generic proofs. The seed and `inherited_bounds` in `compiler/constraints.rv` propagate built-in requirements in dependency order. Only the built-ins use bit positions from `constraints::BOUNDS`. User traits keep their names and lookup visits a shared ancestor once. The layout cycle finder supplies a concrete path for cyclic headers.

`bootstrap/implementations.rs` checks each direct parent on the implementation target with the generic slots of that header. Keep the child declaration as a related source location. An inherited method uses the parent's original signature. Run `python3 tests/stages/supertraits.py` for modules, overrides, conditional implementations, ordering, cycle reports and a chain of 256 diamonds.

## Stored functions

`compiler/types.rv` and the seed distinguish inline callback parameters from owned `fn(...) -> T` values. At a statement boundary, `bootstrap/parser.rs` keeps a following parenthesis separate from an ungrouped branch to preserve tuple tails such as `core/collections/collections.rv`. `bootstrap/function_values.rs` snapshots captures at creation and again per async call. A type alias in parameter position requests an owned function, keeping ordinary `impl AsyncFn` and synchronous borrowing compatible. Keep named calls and bare callback slots bound to declared functions on a collision with a regular local. `tests/compiler/synchronous.py` covers a `before` binding introduced by a destructuring pattern. Forward a stored expression to a callback with a closure and preserve source order when labels move. `RvAdd::rv_plus` in both expression parsers lets an addition constrain an inferred argument. Verify with `python3 tests/stages/function_values.py`, `python3 tests/stages/binary_expressions.py` and `python3 tests/compiler/synchronous.py`.

`Shape::parse` stores a function's inputs followed by its output in one `fn` term. A zero-argument function still has a result slot. `Graph::closure` reserves its expected type before parsing the body so return errors point inside the closure. A generic call or subscript may yield a function that is still unresolved. `Types::callable` and `Types::input` project its result and inputs in source order. Keep the projection cases in `compiler/inference.rv` and the seed in `bootstrap/inference.rs` in sync. Run `python3 tests/stages/inference.py`, `python3 tests/stages/function_values.py` and `python3 tests/compiler/lsp.py` for call sites, argument counts and edits in unsaved buffers.

After the final graph solve, `bootstrap/closure_bindings.rs` lends term names and children to `compiler/closure_hints.rv`. The Rust seed keeps its independent implementation in `bootstrap/closure_types.rs`. Share the 256-node allowance across all inputs of one closure, visit arguments in order and check arity before requesting child IDs. The seed and `compiler/closure_types.rv` retain partial structure around opaque leaves. When replacing NUL-delimited parameter markers, record each original and replacement byte end. `trace_closures` applies the last edit ending at or before each span boundary, including nested calls and reordered named arguments. This supports field access inside a closure even if only a later generic call establishes the receiver type. Run `python3 tests/stages/closure_types.py`.

Stored native closures need a sendable future. For a trait with a direct or inherited `send` bound, `bootstrap/parser.rs` and `bootstrap/function_values.rs` emit that guarantee for both required and default methods. A bound only on the caller's type parameter covers the value alone. Synchronous output has no future.

Read-only async callbacks with local captures receive a snapshot outside the loop. A closure that uses a borrowed callback parameter still borrows it. Sorting and the sequence library accept `AsyncFn` so captures can live in the callback itself. For `task.retry` and `task.retry_until`, `compiler/call_values.rv` sends a declared function item directly to the SDK. A temporary, closure, stored function or forwarded callback can still borrow its caller. For these cases, `__rustv_attempts!` in `stdlib/modules/task/task_jobs.rv` keeps the concrete callback and its borrow in the same future. The backend otherwise fails to establish `Send` for submitted jobs. The callback expression runs once and each attempt can update local state. Run `python3 tests/stages/task_channels.py` and `python3 tests/compiler/synchronous.py` after a compiler and SDK rebuild.

### Mutable callbacks

`compiler/types.rv` and the seed use an input tuple for both `RvFunction`
and `RvAction`. The former hides the erased function and future lifetimes
from the backend's `Send` checks. The latter lets the caller lend state
again after each suspension. Both native and compiled web SDKs export
`stdlib/runtime/callbacks.rv`. Rebuild the SDK with the compiler, including
`core/iter/iter.rv`. The iterator cursor calls its RustV `next` function on
both synchronous and asynchronous hosts.

A nested single-use task wait can return its future directly. The parser
records the exact span after resolving the inner operation. The match
excludes blocks, extra expressions and callback setup such as probes.
Keep the inner call site and owned snapshots. Computed arguments,
retries, mutable callbacks and stored closures still use ordinary async
lowering. Check `compiler.closures` and `tests/stages/task_channels.py`.
On x86-64 Linux run `RUSTV_TEST_HTTP_STACK_KIB=128 python3 tests/stages/http_client.py`
for the 12-wait loopback case. The portable default stays at 256 KiB.

`bootstrap/function_values.rs` records resolved local uses in each closure
and propagates writes through nested blocks. Give `rv_borrow!` a shared
reference for reads and a mutable reference for writes. Keep these
captures separate so the backend can infer independent borrow lifetimes
without a heap allocation per invocation. `Types::callback_inputs` in
`bootstrap/semantic_types.rs` supplies record and function shapes to the
adapter. Resolve any nested generic inputs from one inference snapshot.
Verify with `python3 tests/stages/library_functions.py`, `python3 tests/stages/task_channels.py`,
`python3 tests/stages/host_functions.py` and `python3 tests/stages/iter.py`.

### Recursive closures

For a callback argument, `compiler/callbacks.rv` and the independent seed
in `bootstrap/syntax_seed.rs` distinguish a named callback from a factory
call. Skip nested type arguments, including function result arrows.
`bootstrap/function_values.rs` binds core and module signatures at the
reference site. Capture a source location there for error helpers.
Box the selected asynchronous function's future directly so borrowed
inputs live through the call. Synchronous hosts keep direct calls. In
engine callbacks give `Canvas` and `Input` fresh lifetimes for each call.

A callback can take a function value as one of its inputs. A named
function in this position receives the owned value and must adapt it
to its own callback parameter. `reference_slots` uses the local layout
or library signature. `reference_arguments` in `compiler/closure_types.rv`
generates the adapter for both direct and stored references. Synchronous
calls invoke the shared function, native read-only calls return its
future and native writable slots accept the function value directly.
Plain function references keep the direct path. Check the cases in
`tests/programs/language/nested_callbacks.rv` and the error cases in `tests/stages/function_values.py`.

`callback_once` recognizes single-use, read-only parameters passed to
another callback. Moving them into that call lets the native backend
prove that a suspended grid or sequence operation can run on another
thread. For repeated forwarding or nested captures, the parser shares
a read-only callback with one Arc per parameter per invocation. Clone
the handle at the forwarding site, including inside loops. Plain calls
still borrow directly. Mutable callbacks retain an exclusive borrow. Keep
`semantic_types.rs` conservative for aliases and generic parameters.
A field, index or `?` can extract a function even when the producing
call returns a container. `tests/compiler/aliases.py` checks a later factory and
the by-name diagnostic. `tests/stages/function_values.py` also checks the
synchronous output and qualified calls.

The parser records calls inside stored functions separately from ordinary recursion. `bootstrap/function_values.rs` gives a factory called by its own stored closure an explicit `Future + Send` return bound. This breaks a circular auto-trait proof while retaining the host's safety checks. Coerce the tail and early returns to the declared type so separate closures can share one signature. Keep the synchronous code path direct. Rebuild the stages and run `python3 tests/stages/function_values.py` and `python3 tests/stages/methods.py`.

## Callback patterns

`bootstrap/patterns.rs` parses callback parameters at the same pattern depth as loop items. A parameter must always match. Plain tuples and records lower directly to closure parameters. A capture or list view needs extraction in the body so it can borrow the argument and clone bound values. `playground/runtime.js` uses the existing `bindPattern` for each invocation. Check `tests/programs/language/callback_patterns.rv` with `python3 tests/stages/tuples.py` and `node tests/browser/tuples.cjs`. Both cover nested destructuring and mutable captures. `tests/compiler/lsp.py` checks parameter scope and signature commas, and `tests/browser/completion.cjs` checks field inference.

## Type reference checks

`bootstrap/type_requirements.rs` checks record, enum, library and ordered collection bounds at the type argument. Discover requirements before checking any bodies. Bind declaration parameters for fields and implementation targets just as function signatures do. Follow aliases only when they lead to a constraint. Source arguments have separate inference slots during alias substitution so equal scalar IDs still produce distinct locations. Use `python3 tests/stages/type_requirements.py` for aliases, nested callbacks, forward definitions and the depth tests. The generated type catalog supplies the SDK bounds and channel defaults.

`bootstrap/declarations.rs` saves unqualified names and argument counts from parsed type spans. The two signature parsers record those spans separately in `bootstrap/parser.rs`. Skip parameters of the current item and host-defined paths. Resolve standard, Lantern, engine and native paths against per-file imports. Validate after every input has supplied its declarations, including forward aliases and local modules. `Libraries.complete_types` is set for standalone programs and compiled web exports. Leave it clear when emitting a module that may use a host-provided type. The CLI and LSP collect up to 20 errors. The browser uses the first location for navigation. Check `tests/stages/type_aliases.py`, `tests/browser/type_aliases.cjs` and `tests/compiler/lsp.py` for cursor positions, module boundaries and spelling fixes.

`Types::constructor_owner` in `bootstrap/semantic_types.rs` checks the type before `::` in a constructor or pattern when `complete_types` is set. Keep this location separate from the payload and field locations. Use the collected enum names for variant suggestions and record names for named records. See `tests/stages/source_diagnostics.py` for declaration fuzz seed 31486 and forward declarations, `tests/compiler/lsp.py` for the replacement range and `tests/stages/type_aliases.py` for host-provided types.

## Collection construction

`Types::collection_type` in `bootstrap/type_requirements.rs` attaches
the declared bounds to a literal's inference slots before parsing the
operands. An unannotated key can acquire its type from a spread or a
comprehension. Reuse `Model::requirements` so only the key needs `ord`.
Report a violation at the constructor token. The native checker can
catch this after lowering, so include `check --fast` in regressions.

The seed and `compiler/syntax.rv` keep `map[i]` and `set[i]` as subscripts when the name is bound. `bootstrap/collection_literals.rs` handles typed constructors and spread order. Each comprehension uses the ordinary `for_loop` and a collection-specific insertion. A leading spread shares the source until the first mutation. The browser frontend transfers the resolved literal positions as `@map`, `@set` and `@list` tokens with unchanged offsets. It never parses user source twice for name resolution. Check `python3 tests/stages/collection_literals.py`, `node tests/browser/collection_literals.cjs`, `node tests/browser/completion.cjs` and `python3 tests/compiler/lsp.py`.

## Type inference and generic headers

`compiler/scope_bindings.rv` keeps bindings, type slots and declaration positions in one copy-on-write map. A pattern can establish its type before it binds a name. Redefinition replaces the slot and closure capture changes only permissions in the child. `bootstrap/local_table.rs` borrows keys for parser reads and moves the map into each RustV edit so only shared scopes copy. `record_access` combines first use and later writes. `resolve_captures` visits outer bindings in name order and reports the access and any Send constraint to the parent before deciding whether a callback loan is valid. Stop reporting at the first error. The Rust seed in `bootstrap/locals.rs` uses a short vector or hash table. Compare stages with `python3 tests/stages/inference_graphs.py` and `python3 tests/stages/library_functions.py`.

A parser owns a bounded `HeaderSyntax` cache of the preceding type parameters and signature in the same file. `cached_parameter_end` in `compiler/parameter_slots.rv` compares the complete token slice including the following delimiter. `parse_signature` records the first type token after the binding modifier and the end after the name. `parameter_replay` relocates both positions before checking references, so nested modifiers remain part of the type. After a successful parse share parameter labels, rendered text and layout offsets. Rebind each input to the new declaration’s type slots. Exported or borrowed signatures, defaults and generic names that can hide an enclosing type bypass reuse. Adjacent free functions with equal header tokens after the name can also share the immutable layout and structural type template in `bootstrap/declarations.rs`. Every occurrence still gets a new inference environment and declaration location. Check the latter with `python3 tests/stages/source_diagnostics.py`. Run `python3 tests/compiler/signatures.py` to compare with the uncached seed.

`compiler/inference.rv` and the Rust seed link two variables by rank. The Rust seed uses adjacent end offsets for each slice in `Terms::at`. Later stages build `TermTable` directly in RustV. `append_term` interns spellings, classifies iterator and structural kinds once per name, and stores each start and arity together. Reuse an ID for an atom or fieldless record only. A fresh variable always gets its own ID. `append_term` borrows the name for a direct lookup of common spellings. Keep the symbol's scalar flag with its spelling so repeated move checks do not allocate a type name. `scanner::solve_types` borrows both lists until the solve ends so the next append has a single owner. Run `python3 tools/contracts.py compiler.inference --stage 2` for empty ranges, explicit labels, projections and replay. `edit_constraints` keeps the ordered edge list, source positions, initializer reservations and discarded results in RustV. Apply `Resolve` in place after deferred lookup, retaining the original site and expected type. `settle_reads` in `compiler/deferred_reads.rv` takes an immutable constraint snapshot, then releases it before replay can add terms or edges. Keep blocked reads in their original order and append new reads from associated types. Repeat only when a read produces a known value. The seed keeps an independent loop in `Graph::solve`. Existing ranges stay valid because they are offsets. Use the exact arity for projections so a read cannot cross into an adjacent term. An occurs check distinguishes a recursive constraint from an opaque host value. Compare all child pairs, remembering visited pairs on larger graphs. The display budget in `Graph::show` can skip a hint but must never discard a conflict. `Shape::expand` in `bootstrap/semantic_types.rs` traverses alias bodies iteratively. Repeated arguments share type IDs. Only visits through aliases consume the 65,536-node expansion budget. Keep that distinct from the parser's nesting limit. Verify with `python3 tests/stages/inference_graphs.py` and `python3 tools/bench_frontend.py --links 4000`.

Operators reuse the recursive bound checker after unification. `compiler/obligations.rv` and `compiler/bound_proof.rv` use the internal string `<=` for partial ordering so a user trait named `compare` stays distinct. Keep `ord` stricter for keys and sorting. `python3 tests/stages/comparisons.py` compares the standalone frontend with independent rustc checks on the host embedding path.

For standalone programs, `Graph::check_holes` in `bootstrap/inference.rs` checks unsolved type slots after ordinary constraints, projections and bounds. Register the slot when an empty value, closure parameter or generic call needs a type. Checking every local instead would reject diverging branches and opaque host values. A literal `none()` in a tag check needs no payload. Keep the parser's special sort evaluation order while instantiating the same signatures as the other generic built-ins. Run `python3 tests/stages/inference_holes.py` and `python3 tests/stages/boxed_values.py`.

`compiler/types.rv` parses generic parameter lists, bounds and explicit type arguments. Keep error cursors synchronized with the seed in `bootstrap/parser.rs`. For an unknown qualifier, stop after its name so `Parser::type_result` can use the import table for the same suggestion in annotations, signatures and explicit arguments. Test with `python3 tests/compiler/type_parser.py`. The caller distinguishes declaration types from local annotations, where `_` can appear at any depth up to the shared limit of 96. `playground/parser.js` marks types containing holes. `Scope.resolve` in `playground/values.js` shares a slot for repeated uses of one alias argument and creates fresh slots for every evaluation. Test with `python3 tests/stages/type_arguments.py`, `python3 tests/compiler/generic_bounds.py`, `node tests/browser/type_arguments.cjs`, `node tests/browser/completion.cjs` and `make bootstrap-report`.

## Explicit calls

`bootstrap/parser.rs` recognizes `::<…>` before variant parsing. Keep the original declaration key separate from the generated type arguments. Callback arity, direct record construction and declaration diagnostics use that key. `bootstrap/declarations.rs` checks the number of supplied slots after all files have been parsed. `playground/runtime.js` allocates fresh slots for each call and forwards the expected type to the JSON decoders. Run `python3 tests/stages/type_arguments.py` and `node tests/browser/type_arguments.cjs`.

## Type aliases

`bootstrap/parser.rs` lowers a transparent alias to a public Rust type alias. Export the same symbol from a multi-file unit. `bootstrap/declarations.rs` checks for cycles as each declaration closes a path, ignoring qualified SDK types and the alias's own parameters. `type` is contextual so records can keep a field named `type`.

`bootstrap/type_aliases.rs` finds the outer type of a sparse JSON field before all declarations are parsed. An alias for `option<T>` omits an absent field, including through a forwarded type parameter. A tuple containing an option still has a fixed length.

`compiler/type_catalog.rv` indexes records, enums, variants and aliases across files before the body pass. The host lends field slices from the catalog and moves the tables into each header edit. Count field names across records only, removing old counts when replacing a header. Preserve variant payload order separately. The seed retains its independent tables in `bootstrap/semantic_types.rs`. Resolve each alias with the current file's type arguments. Cache the resulting graph node by alias and argument IDs, so repeated parameters share the same inferred type. Limit nesting and work on malformed headers. Leave cycle and arity diagnostics to `bootstrap/declarations.rs`. A generic record constructor reserves a constraint before reading the fields, so the expected type can reach the inner field. Check `tests/stages/inference.py`, `tests/stages/type_aliases.py`, `tests/compiler/diagnostics.py` and `tests/compiler/local_modules.py`.

The playground defers alias uses until all files have been read. Resolve nested arguments before their parent, preserve generic shadowing and keep the declared target independent of its instantiations. Browser completion has a separate, bounded resolver for incomplete edits. Run `python3 tests/stages/type_aliases.py`, `node tests/browser/type_aliases.cjs` and `node tests/browser/completion.cjs` after rebuilding.

## Shared type checks

`bootstrap/semantic_types.rs` reads function headers including forward and named calls. `bootstrap/parser.rs` records typed source expressions and constraints per file using `bootstrap/inference.rs`. Zero means opaque, including unknown host types. Later stages retain `InferredTypes` until `compiler/type_diagnostics.rv` reads the conflicting edges and `compiler/inference_issues.rv` collects `TypeProblem` values for both renderers. `inference_required` skips a graph with only opaque bindings and no requests. A retained empty literal is still a request. `solved_problems` spends the remaining 64-entry budget on casts, operands and bounds in that order. Look for missing types only when conflicts, explicit checks and earlier notes have left the report empty. Recount notes after solving since deferred reads can add one. Merge notes before sorting by byte offset. Keep the first report at each position and display only the selected titles. Compare the seed with `python3 tests/stages/inference.py`. Each call gets fresh variables. `compiler/inference.rv` unifies structural types and retains the source edge of each conflict. `TypeKind` distinguishes the constructors used by projections. Other nominal types receive a per-file numeric ID in `scanner::solve_types`. Keep names in the original graph for diagnostics. Two different resolved roots can bind directly when the candidate has no children. The independent Rust seed and RustV solver limit link depth, work per edge and diagnostic count together. Retain the backend for remaining obligations and for `RUSTV_RAW_ERRORS=1`.

`bootstrap/standard_types.rs` looks up a resolved call only after checking for a source declaration. The compiler embeds the sorted [signature table](../bootstrap/standard.api) so every stage and the editor can check arguments and results offline. Parse each signature on first use and instantiate fresh type variables on every call, including mutations. `catalog_layout` in `compiler/catalog.rv` collects bounds and offsets. `catalog_types` in `compiler/shapes.rv` resolves fields and derives borrowed and writable callback slots from the same parsed shapes. While a cache entry is being initialized, `bootstrap/shape_adapter.rs` may look up exported names and defaults, never cached signature or field layouts. Index qualified names from the signature table even when their fields are private. Losing an opaque leaf such as `io.Reader` used to erase its enclosing callback. Run `python3 tests/stages/standard_records.py` and `python3 tests/stages/standard_calls.py` for handle and callback coverage. Record and variant constructors share the same input types for positional and named forms. Keep field labels in declaration order and check values in source order. A base expression must match the entire record. A generic constructor reserves an edge before its fields so a later annotation can constrain them. The host still checks opaque types. See [the library notes](library.md#add-or-extend-an-api) for regeneration and `tests/stages/borrowed_reads.py` for shadowing.

Keep generic parameter order independent of where a type first appears in a signature. For example, `seq.map` declares its input type first and returns a list of its second type. `native_parameters` in `tools/standard_signatures.py` reads those declarations from the native sequence implementation, including comparison bounds. Run `python3 tests/stages/standard_calls.py` after changing the signature table.

`field_projection` in `compiler/syntax.rv` checks both reads and assignment targets. Tuple indices use `decimal_length` with an extra leading-zero check. `explicit_type_arguments` looks for `::<` either before consuming the dot and member or immediately after the name. Preserve the next token on failure for interpolation diagnostics. Run `python3 tests/stages/tuples.py` and `python3 tools/contracts.py compiler.syntax`.

`postfix_expression` in `compiler/expressions.rv` consumes fields, methods, callback calls, subscripts and `?` before any binary reduction. The parser callback resolves each receiver at its old end token. Look ahead from a dot only before taking the member. After taking it, a new dot belongs to the next receiver. The parser in `bootstrap/parser.rs` restores the input position on a reader error. Keep that position within the token list, including the end cursor, as in `literal_step`. Check `python3 tests/stages/receiver_types.py` and `python3 tools/contracts.py compiler.expressions`.

Keep expression results indexed by the first token and verify the end token before reusing a type. The graph and its scalar IDs belong to one file. `compiler/expressions.rv` reads the precedence levels already computed by the parser and returns the operand reduction order with each binary expression. Reuse that order for type constraints so the two passes agree about precedence and associativity. `binary_prefix` reads it backwards for the current left operand. Skip nested slots and stop at any prefix already closed by a literal `none()` comparison. Check long chains and mixed operators with `python3 tests/stages/binary_expressions.py`. The seed collects the same constraints during its own precedence walk. In `bootstrap/inference.rs`, assignments to locals check the declared or inferred binding. Delay operator requirements on unresolved arguments until after solving the file.

`binding_types` in `compiler/match_bindings.rv` traverses the checked `MatchTree` with a work list. It assigns child slots before visiting a tuple, maps the renderer’s `u64` spelling to `int`, and visits named fields in constructor order. `bootstrap/pattern_types.rs` lends inference graph operations and retains the independent seed. Run `python3 tools/contracts.py compiler.match_bindings --stage 2` and `python3 tests/stages/pattern_coverage.py`. An `as` binding keeps the entire input. Match alternatives share bindings. Clear a shadowed name from the success scope before checking the pattern. For loops, parse the source in the outer scope and bind the pattern before the guard. `IterIndex` and `IterValue` in `compiler/inference.rv` and the seed in `bootstrap/inference.rs` distinguish map keys, numeric indices, values and view elements. Match the type tags in `bootstrap/compiler.rs`. Test with `python3 tests/stages/inference.py`, `python3 tests/stages/collection_literals.py` and `python3 tests/compiler/patterns.py`.

`Types::begin_file` loads standard module names for both header discovery and body checking. Resolve type aliases in the file that declares them. The catalog already uses canonical paths. Keep the elements of `VIEWS` in `bootstrap/inference.rs` aligned with `RvSequence` implementations in `stdlib/modules/`. `TypeKind::Iterator(0)` represents a lazy iterator. Positive tags identify distinct view types. Only the solver sees the view's element argument. Test with `python3 tests/stages/inference.py`, `python3 tests/stages/iter.py` and `python3 tests/compiler/lsp.py`.

`Graph::branch` reserves a constraint before the arms of an `if` or `match`. A declared return or annotation can then constrain each arm independently, including nested branches. `Scope::tail_type` belongs to the current block. `Scope::return_type` belongs to the callable. Reset the former for ordinary loops and other statement blocks. Exercise both the expression and statement paths with `python3 tests/stages/inference.py` and `python3 tests/compiler/lsp.py`.

`Scope::loop_value` links `break` to the innermost value loop. A local `try` changes only `Scope::try_target`. Reset both on callback entry. `Graph::payload` checks the exit kind after inference and shares only the error argument between results. Keep `Projection::Error` in sync with `compiler/inference.rv`. Outside a local `try`, files using external crates delegate error conversion to Rust. Run `python3 tests/stages/syntax.py` for positive, nested and invalid exits and `python3 tests/stages/inference.py` for diagnostics without a backend.

`Parser::instantiation` keeps the checked source types alongside the emitted type arguments for each call. `compiler/instantiation.rv` walks the parsed `TypeShape` nodes with an explicit stack, substituting parameters in declaration order and sharing each inferred slot within the call. Resolve siblings before creating the parent term. Keep an already resolved sibling when reducing a nested record. `test_instantiate_type` checks the same parameter on both sides of a record with a fresh variable. `instance_head` consumes a parsed node and resolves leaves before allocating the work stack. `instance_row` resolves up to three leaf arguments inline. Inspect every child before requesting a fresh ID or projection so the fallback to the stack cannot duplicate a graph operation. Validate all arguments and body fields before taking the small alias path, so a deferred expansion never allocates the same variables twice. `compiler/alias_expansion.rv` walks the actual declaration tree and resolves alias bodies lazily. Cache expanded results by name and type IDs, guard recursion by name alone and count each substituted node against the outer expansion budget. Use the declared parameter order and bounds for RustV modules in `bootstrap/standard.api`. The [type table](../bootstrap/library_types.api) indexes qualified names and arities for records, callbacks and opaque handles from API signatures and fields. Resolve aliases per source before checking a use. A host or Cargo import can reuse a standard name. Run `python3 tests/stages/library_types.py` for arity, defaults, aliases and byte ranges. The [record table](../bootstrap/records.api) stores fields in source order. Resolve layouts lazily and share slots for repeated parameters in each field access. Run `python3 tests/stages/standard_records.py` for record fields, callback fields and generic API constraints with an empty PATH. The first variable in a return type can be the second or third declared parameter. `tests/stages/inference.py` covers nested tuples, methods, generic record fields, partial inference and result errors. `tests/compiler/lsp.py` checks typed JSON through `?` in an unsaved buffer.

A generic receiver can still be a variable when `Types::field` reads it. `Graph::defer_field` reserves a constraint in source order. After the first solve, `compiler/field_access.rv` resolves both immediate and deferred reads in later stages. A parameter shadows a local record, which in turn shadows the SDK. `bootstrap/standard_types.rs` caches shared public labels and shapes on first use. A known empty SDK record rejects reads while an opaque host type stays open. `Model::record_field` supplies the constructor shape and substitutes the resolved record's type arguments. The seed and RustV solvers return projection edges whose input was still a variable at the time of the read. Merge them with deferred fields by source edge. Resolved reads become direct constraints and supply subsequent reads in the same pass. Repeat while a read resolves, stopping if the remaining inputs are opaque. Test with `python3 tests/stages/inference.py` and `python3 tests/compiler/lsp.py`, including unsaved callback bodies and chained fields.

`Shape::Inferred` in `bootstrap/semantic_types.rs` creates one variable per `_` slot. Keep this separate from an opaque host type. In `bootstrap/collection_literals.rs` track the whole container for spreads, its key or element for each item, and an independent value type for maps. Preserve the start of the entire typed expression for later reads. Run `python3 tests/stages/collection_literals.py` and `python3 tests/stages/type_arguments.py` as well as the inference tests.

Known receivers expose an item, tuple field or `?` payload directly. When the receiver still has an inference variable, `bootstrap/inference.rs` emits a projection in source order. `projected_type` in `compiler/inference.rv` reads earlier bindings before unifying the selected value. The seed uses `Projection::select`. Both paths check index and slice bounds for type `int`. Tuple positions are checked at compile time. Runtime container bounds and byte narrowing are unchanged. Compare `tests/compiler/index_writes.py` and `tests/stages/tuples.py` after editing either path.

Format field requirements come from the same classification used to emit each conversion. Check them against resolved type variables after solving the file. Preserve the source offset of the field expression for `E0277`. Unknown host types still reach backend checking.

Run `python3 tests/stages/inference.py` to compare module, synchronous and CLI diagnostics with an empty executable search path. `python3 tests/compiler/diagnostics.py` and `python3 tests/compiler/lsp.py` cover the excerpt formatter, cross-file argument locations, multiple errors and UTF-16 columns.

### Library lookup

The `streams` SDK interface includes traits. For importing files, `compile_pass` adds the same RustV source used to generate the SDK module to declaration discovery. `bootstrap/modules.rs` reserves a namespace separate from local modules, keeps the original import for target checks and emits aliases to the precompiled definitions. `bootstrap/declarations.rs` records interface arities and fields during discovery because client compilation skips those bodies. `tools/standard_signatures.py` supplies editor signatures, including trait names. For a bound standard constructor, `modules::interface_item` recovers the public module and item so label lookup can use the editor catalog. Keep the temporary assignments from `named_arguments::Order` around the record expression so arguments run once in written order. Test imports, typed fields, aliasing, local modules with the same name, label order and bound diagnostics with `python3 tests/stages/stream_traits.py` and `python3 tests/compiler/lsp.py`.

Resolve a pending projection of a generic receiver in `bootstrap/implementations.rs` before picking an implementation by name. Otherwise a default method call after a generic factory and `?` can get the first concrete override's output. See `tests/programs/types/generic_traits.rv` and run `python3 tests/stages/generic_traits.py`.

`bootstrap/catalog_index.rs` splits each sorted tab-separated table at line boundaries near its byte midpoint. The first two columns form the search key. Each lookup initializes only the rows on that path, parsing a signature, label list or field list when a key matches. An ordered scan for the editor bypasses the lookup cache. Keep the source sorted and keys unique. Run `make check-bootstrap-fixtures` to check every key, UTF-8 boundaries, CRLF and concurrent reads.

## Inferred local types

`rustv types` and editor hints request a map of source offsets to resolved types through `Libraries::local_types`. Mark only binding tokens during pattern parsing. Once the subject is known, assign the scope's IDs to those exact tokens. `Graph::finish` formats resolved types after the final solve. Collect nothing on ordinary checks and builds. Never publish the results of failed checks or unresolved host types. Test the three drivers with `python3 tests/compiler/type_report.py` and verify edits through [the language server](editor.md#native-language-server).

## Tuple values

- `compiler/scanner.rv` and the seed in `bootstrap/compiler.rs` separate decimal projections from fractions and ranges. `compiler/types.rv` and `bootstrap/parser.rs` preserve the trailing comma that distinguishes a one-field tuple from grouping. Keep record layout and forward callback discovery aware of nested parentheses.
- `bootstrap/patterns.rs` handles tuple patterns. A single field reuses payload coverage. For multiple fields, `bootstrap/pattern_matrix.rs` preserves each unguarded row through declaration collection and projects intervals for the RustV search in `compiler/coverage.rv`. The independent seed lives in `bootstrap/coverage.rs`. On unknown shapes or exhausted budgets keep backend checks and the required fallback for projected lists. Run `python3 tests/stages/pattern_coverage.py` to compare the three-bit truth tables and nested witnesses. The playground stores tuples as records with decimal keys and a type name unavailable in source. JSON uses arrays.
- Run `python3 tests/stages/tuples.py` and, after `make docs`, `node tests/browser/tuples.cjs`. `tests/compiler/lsp.py` checks navigation into nested patterns.

## Record values and direct awaits

For a native positional record call, `bootstrap/parser.rs` emits a literal
using the declared field order. Each argument runs once, left to right.
Keep the async constructor available for callbacks and spawned tasks.
Synchronous modules keep direct function calls. Mismatched arity still
goes through declaration checks before the backend runs.

Known SDK value operations use ordinary awaits. This removes the box
and its cleanup from each call site. `bootstrap/operations.rs` classifies the eligible modules. `bootstrap/standard_types.rs` derives callback argument indices and arities from parsed function types on first use. Function fields on constructors are owned and never counted as inline callbacks. Review any new operation that invokes application code through opaque handles. Run `python3 tests/stages/standard_calls.py` for each callback slot, generic arity and mixed inference. Keep I/O,
arbitrary user calls and callbacks boxed. Even a cycle spanning several
source files needs indirection for the backend to size its futures.

`bootstrap/declarations.rs` discovers constructors and user function
signatures across all files after module binding. For record fields,
`bootstrap/signatures.rs` uses `compiler/records.rv` in the self-hosted
stages and mirrors its generic nesting rule in the seed. The parser
checks the ordered names against its typed fields. Match a complete
record header during discovery. The previous function may end in a
field named `struct` without an intervening semicolon. Keep signatures with
no callback slots too, so a function declared later can shadow a builtin.
Check record names before lowering a borrowed `list_len` or variant
inspection. A constructor must accept the same inputs whether the caller
uses a literal, a variable or a field.
For a type mismatch in a positional constructor, point to the offending
argument. Nested records inherit the expected field type. Assigning an
existing record still reports the two full record types. Run
`python3 tests/compiler/diagnostics.py --stage rustv1` to check both cases.

Run `make build/rustv2` and `python3 tests/compiler/value_calls.py` to compare
both input orders and execute the three compilers' output, including
nested records, argument ordering and recursive shadowing. `tests/compiler/synchronous.py` covers direct host calls.

## Borrowed JSON reads

The SDK exposes `core/json/json_value.rv` through `stdlib/modules/json/model.rv`.
Keep `JSON_BINDINGS` in `mk/library.mk` synchronized with the portable
builder and the output checks in `tests/contract_runner.py`. The generated
`json_adapter.rs` includes the scanner with its source buffers and loads
`json_api.rs` from the same build directory. The Playground only needs
`json_model.rs`. The SDK re-exports its record selector as
`__rustv_record`. This lets consumers and the SDK's own HTTP records
use the same path without an absolute call to an expanded macro from
its defining crate. Run `make check-bootstrap` to compare native lowering
and `make check-standalone-sdk` to exercise the direct record path.
Cloning a JSON value shares the list and map allocations. `read_json` in
`compiler/reads.rv` inspects a binding, field or simple list entry directly.
For `list_len` and option or result tests, use only a single resolved
binding or field path. A local vector and an SDK list need different
length calls. Keep subscripts and computed arguments on the usual path.
Mirror these rules in `bootstrap/reads.rs`. A checked, resolved
`encoding.bytes` call can copy UTF-8 straight into shared byte storage.
`read_value` borrows a literal or a stable place and evaluates a computed
argument once. Preserve the fallback for first-class functions. Run
`python3 tests/stages/buffer_reads.py` for all three stages and both
async and synchronous output.
For `error.here` and
`error.trace`, register the position of the call or callback reference
before `compiler/source_sites.rv` emits its body. A callback retains
that slot on every invocation. Check `python3 tools/contracts.py
compiler.borrowed compiler.source_sites language.source_sites` at all stages.
For `json.get` and `json.pointer`, borrow only a literal key or a second
simple field path and clone the selected value. A computed key can
change the input, so preserve the normal call in that case. Keep numeric,
text, boolean and null operations aligned with the conversions in
`core/json/json_value.rv`. Qualifying methods through the SDK value type
preserves argument type checks. Other calls and registered callbacks
continue to use the original async functions.

`compiler/backend_trace.rv` groups child spans in source order, matching each rendered argument after the previous one. `bootstrap/trace_binding.rs` lends the original parent and child strings for the search. Return only the range list and prefix length so matching a child never copies the source buffer. Named calls keep a separate group for initializers and arguments. Keep the completed `TraceChunk` in the driver without rebuilding its range list. `trace_locations` finds unit offsets once for all backends on the first diagnostic or map request. `trace_origin` picks the first enclosing range with valid UTF-8 boundaries. `trace_mapping` uses the source length when a span ends after the last token. `compiler/backend_report.rv` reads the backend JSON, selects the first mapped primary span and collects related locations and fixes. Keep native path matching, source buffers and subprocess I/O in `bootstrap/diagnostics.rs`. Suppress adjacent equal reports only. Unrelated backend text clears the duplicate check. `test_backend_report` checks the original printable fallback for incomplete or mistyped fields and rejects malformed locations on definition and help notes. Run `python3 tests/compiler/diagnostics.py build --stage rustv2`. When a call borrows places directly, use `Trace::borrow_arguments` to match the borrowed expressions to their original argument spans. Apply it only after deciding to borrow the
arguments. The source map must handle identical fields separately
without changing generated code. Run `python3 tests/compiler/diagnostics.py`.

Run `python3 tests/compiler/value_calls.py` after building all three stages to
check alias resolution, escaped keys, trailing commas, the unsigned
integer boundary, independent results and computed argument order.

## Direct reads and small calls

A text slice can borrow a simple receiver while it copies the selected
bytes. In `Parser::subscript`, keep the inferred text type check and
pass both bounds to `read_slice` in `compiler/places.rv`. A call
or block in either bound may change the input and must run after
taking its snapshot. `RvRead::rv_text_slice` in `bootstrap/slices.rs`
uses the owning path's bounds check and error. Run `python3 tests/stages/borrowed_reads.py`
for field access, list elements, scalar boundaries and side effects.

Keep the common bounds check in `bootstrap/pure.rs` at full `int` width.
Narrowing the offset first would wrap on wasm32. Byte reads return 256
out of range and `whitespace_width` returns zero. Exercise inputs at the
end and beyond 4 GiB with `tests/programs/language/borrowed_reads.rv` and
`tests/programs/text/text_bytes.rv`.

For `text_byte_at` with a single quoted token and simple offset, `read_pair` can pass the literal directly to `RvRead`. This keeps repeated prefix checks in `compiler/catalog.rv` allocation free. When lowering `text_byte_at(words[i], position)`, use `Reads::text_piece` to pass the borrowed element through `String::as_str`. Rust 1.94 infers the unsized element type `str` if the generic list read feeds the `&str` argument directly. The scanner uses this pattern during `make build/rustv1`. Check the generated borrow and snapshot fallback with `python3 tests/stages/indexed_reads.py`.

For `rows[i].label.title`, `Parser::subscript` can project through a checked `RvList::element_ref` and copy just the selected field. `Reads::reference` can use that field or a list element directly in a read-only library operation. Keep the type checks and index checks. A method can consume the whole record. A computed index, key, piece or separator can mutate the input. Preserve the snapshot in those cases. Run `python3 tests/stages/indexed_reads.py` and `python3 tests/stages/buffer_reads.py`.

`read_value` in `compiler/reads.rv` lowers simple reads to `RvRead` in the shared runtime. Restrict this to bindings, fields and proven list reads with simple offsets. A computed key must see the receiver's previous snapshot. `read_join` can join a simple list through its slice or borrow up to 64 strings in a literal list. Keep longer lists on the heap. Any computed piece or separator still uses the ordinary call, preserving side effects and value order. Only elide clones on a local with a known copyable scalar type. The synchronous prelude lives in its own module so an application can shadow its helpers. Keep the API extractor focused on top-level core functions. Run `python3 tests/stages/borrowed_reads.py`, `python3 tests/compiler/value_calls.py` and `python3 tests/compiler/synchronous.py`.

For a stable `text.View`, emit `View::byte_len`, `View::read_byte`
or `View::read_scalar` with a reference. A byte or scalar offset
must also pass `read_offset`. A callback could otherwise replace the
receiver before the read. This keeps the UTF-8 loops in
`build/unicode_text.rs` free of reference-count changes for each scalar.
Run `python3 tests/stages/text_storage.py` for saved views, list elements,
mutation order and invalid offsets.

`bootstrap/mutations.rs` appends a string literal or a simple field rooted in a different binding by reference. An overlapping read such as `text_append(s, s)` or a computed argument still takes a snapshot before the final mutable borrow. Preserve the suffix span in the source map. `python3 tests/stages/borrowed_reads.py` checks the generated calls and exercises self-appends, indexed destinations and closures that clear the buffer.

`Reads::buffer_read` borrows literal text and simple text or byte paths. In `Parser::match_body`, borrow a text subject only when every arm has no bindings or guard. A guard that mutates the subject must leave a snapshot for the next arm. Keep the type-specific conversion even when the Rust method can also accept other types. `Parser::field_read_binding` only borrows a list entry for an immutable local whose remaining straight-line block uses the local exclusively through fields and never reuses the input. Captures, computed indices and ambiguous uses keep their snapshots. Run `python3 tests/stages/buffer_reads.py` and `python3 tests/sdk/language_programs.py`.

### Direct text loops

After resolving the standard call, `read_text_loop` in `compiler/reads.rv` can borrow an
immutable place for a whole code point, word or line loop. The parser
keeps the call's inferred element types and tells `for_loop` that the
expression already supplies a Rust iterator. Paired loops enumerate
items from zero. Mutable and lent bindings, larger expressions, stored
results and the lazy `iter` cursor path keep ordinary lowering.
Run `python3 tests/stages/text_loop_reads.py` for both lowering paths.

In `core/unicode/unicode.rv`, the UTF-16 length is the scalar count plus one
unit per supplementary scalar. Counting the four-byte UTF-8 lead bytes
works because RustV text is already valid UTF-8. The scalar count alone
suffices for ASCII. Check unit counts, long mixed input and boundary
positions with `tests/programs/text/utf16.rv` and `python3 tests/stages/text_storage.py`.

### Local lists and integer conversions

`local_list` in `compiler/transfers.rv` and the seed in `bootstrap/syntax_seed.rs` examine up to 384 tokens after a fresh mutable list. Require a push, check every use in the block and allow only direct pushes, length checks, simple indexed reads and an optional final transfer. A possible capture, rebinding of a built-in, uncertain read or earlier escape keeps ordinary shared storage. The lookahead limit bounds work for generated files with many declarations.

For stale token positions, return the ordinary no-transfer sentinel before any index arithmetic. The list binding has to precede the scan and a call needs enough preceding tokens to rule out a qualified name. Empty input previously reached the unchecked binding read in `local_list`. Reproduce the boundary checks with `python3 tools/contracts.py compiler.reads --replay 18446744073709551615` and the seed's `transfer_bounds` test in `bootstrap/syntax_seed.rs`.

`ExpressionSite::MutableInitializer` in `bootstrap/parser.rs` restricts storage selection to the whole initializer. `Binding::LocalList` records the exact final use. `RvList::from_vec` shares the vector once there or after a comprehension. Both representations use `RvList::slice_ref` for the bounds check. For integer conversions the owning functions and `Reads::value_read` both use `RvRead` in `bootstrap/pure.rs`. Test with `python3 tests/stages/indexed_reads.py`, `python3 tests/stages/integer_math.py` and `python3 tests/compiler/value_calls.py`. The first two accept a path to an installed compiler.

`Parser::counter_arm` in `bootstrap/mutations.rs` accepts a single addition or subtraction of a literal on a known local `int` or `i64`. The guard selects the operand before the destination is borrowed. The ordinary assignment still performs the checked update. Exclude indexed targets, `if let`, `else`, non-integers and coverage runs. See `tests/programs/math/conditional_updates.rv` and `python3 tests/stages/test_coverage.py`.

### Task snapshot display

`core/runtime/task_snapshot.rv` writes schema 1. Take one monotonic sample
of all wait ages and copy the bounded table before unlocking. Let workers
resume before formatting or publishing the file. A missing queue differs
from a channel with zero capacity. Keep the final newline for file readers.
Run `python3 tools/contracts.py stdlib.task_snapshot stdlib.task_inspection`
and the runtime's `detached_task_sample` test.

`task_failure` formats native panic diagnostics in the same RustV module.
Keep the thread-local stack and panic hook in `stdlib/runtime/trace.rv`.
Each poll records at most 64 frames. Above that limit report the last
known location and the count of omitted frames. Test with
`python3 tests/stages/runtime_sites.py`, including optimized builds and
the `RUSTV_RAW_ERRORS=1` bypass.

`compiler/task_report.rv` validates the envelope and streams process,
parent and wait rows. `compiler/driver_fields.rv` shares required and
optional field checks with the editor, backend and benchmark readers.
`bootstrap/launch.rs` keeps the standalone seed, bounded file access
and escaping of dynamic labels.
`--json` validates the envelope and returns the original bytes, including
whitespace. Display mode checks each row before writing it. Read the optional
capacity when first checking the wait object, but validate its value only
after the queued count. `test_compiler_task_errors` checks the first error
and the exact number of rows already emitted. Check the
`compiler.task_report` contracts and run `python3 tests/stages/runtime_sites.py
build/rustv0 build/rustv1 build/rustv2` to compare fixed and live samples.

### Native entry point

`standalone_host` in `compiler/entrypoints.rv` distinguishes
`build --native-host` from native game builds and paired Lantern modules.
`native_host_sources` in the same file validates the entry and checks the
output against every file before staging. `native_host_import` selects
`project lower` or `project emit --modules-only` and the translated root.
The host in `bootstrap/game_host.rs` keeps file names as native paths,
runs the installed importer and retains the temporary tree through linking.
The seed keeps its own lowering path. Preserve the test harness flags. A plain host imports `rustv_std` and
`rustv_modules`. The game entry still needs the installed engine and SDL
binding. Run `build/rustv1 run tests/programs/interop/native_host.rv -- build/rustv0 build/rustv1 build/rustv2`
for source collisions, a portable sibling and the native test harness.

`compiler/entrypoints.rv` selects the application prelude, SDK path helper
and executable wrapper. `Libraries::native_headers` in `bootstrap/compiler.rs`
supplies the complete import set and the whole-program `has_spawn` flag.
Keep this flag separate from the per-function join list, which resets after
each body. Include unused functions, nested callbacks and every source file.
Stage zero has independent header and entry emitters. Both header
paths set the native backend recursion limit to 256. A worker callback
with six `task.timeout` and `task.run_until` pairs exceeded the backend's
default while checking `Send`. RustV still bounds trait search and type
expansion separately. Run `python3 tests/stages/inference_graphs.py`
and `python3 tests/stages/http_client.py`. The installed
stage-one and stage-two drivers use `native_source` for `check --lib`
even when there is no main. A library check still emits an empty entry
and requires every selected module. The language server verifies a rename
by running this check against edited buffers in `bootstrap/lsp/check.rs`.
Run `python3 tests/compiler/lsp.py build/standalone-sdk/rustv` after
`make standalone-sdk`. The seed compiler uses the source SDK.
Keep scanning imports for `rv_sdk_path` even when the scheduler choice is known. Run
`python3 tools/contracts.py compiler.entrypoints` and
`python3 tests/stages/runtime_selection.py` on all three stages.
`visual_link` selects Lantern core, the installed engine, check metadata,
or the test interface. Check metadata takes priority over the test rlib.
The portable compiler checks the selected file in each target pack.
`bootstrap/capabilities.rs` indexes `standalone.modules` once per process
for `--modules`, installed capabilities and command checks.
The optional Linux service build adds all providers together. The presence
of `crypto` in that inventory enables the calls in `bootstrap/standalone.api`
and sets `ProgramMode.services`. Keep both checks in sync. If the second
check is missing, a successful installed target check can still select the
full SDK at link time. Both the seed and `native_headers` must choose the
parallel runtime for the provider, vault and three database modules.
`ProgramMode.repositories` requires both Git modules. Keep it separate
so the service kit works on machines without a Git library.
Verify mixed imports in `tests/contracts/compiler/entrypoints.rv` and the
actual relocated compiler with `make check-service-sdk`.
`check_native_kit` still checks the native imports before selecting libraries.
Keep stage zero independent.
Run `python3 tools/contracts.py compiler.entrypoints --stage 2 --from-input 0 --cases 256`
for every flag combination and `python3 tests/sdk/lantern_tests.py build/rustv2`
in a kit with the interface and without the engine.

`shared_sdk` and `native_archives` choose the Linux Parquet shared
library or the ordered SDK archives. Portable HTTP uses the modules
import name and its own dependency directory. The driver joins these
relative names to the SDK as OS paths. `backend_flags` reads `sdk.version`
at most once when a portable host or a parallel frontend needs it.
The Rust seed makes these choices independently. Run the 256 entry
point inputs above to cover library combinations, metadata line endings,
optimization, checked arithmetic and worker counts on either side of the caps.
The command kit now probes `-Zthreads` while assembling `sdk.version`,
like the full SDK. Cap multi-file builds at eight frontend workers, or
four for a fresh incremental slot. Existing application and check slots
use the backend default. In `bootstrap/compiler.rs`, consult the slot
before claiming the stable source file. Its existence is a scheduling
hint only. Keep `-Cincremental`, stable input names and codegen units
independent of that hint. Run `python3 tests/stages/incremental.py`
to verify object reuse and recovery with real backend calls.
`python3 tests/stages/runtime_selection.py` checks the actual backend
arguments and archive paths through a local compiler shim.

`std io` and `std fs` select the parallel driver because file producers and
local streams can need a second task. The standalone and full module
roots share `stdlib/modules/command/files.rv`. Build the direct JSON record path
with snapshot support and include `zstd.rs` and its stream implementation in the module library.
`make check-standalone-sdk` must pass without external data libraries.
Generated command adapters belong in `command_modules.rv`. Keep relative
module paths in `files.rs`, since generated code lives under `build/`.
Exercise argument parsing, literal settings and streaming with
`tests/programs/runtime/command_tools.rv`. The system example validates a
request before any desktop action. Keep `std hash` in the full SDK
while its comparison API uses the native constant-time provider.

Import either `serial` or `parallel` from `stdlib/prelude/prelude.rv` by glob
to preserve shadowing. The parent in both modes stays on the caller.
Standalone imports of `std task`, `std parallel` or `std stats` select the parallel
driver even without `spawn`. `stats.describe` can call `task.map_limit`
with two or more columns at 1,024 rows. Test this through
`tests/programs/concurrency/task_stats.rv` with the stage checks and
`make check-standalone-sdk`. `native_program` checks entry eligibility,
including library tests where the runner supplies the entry point.
Native programs with full SDK services, `use sdk` packages or Lantern use
RustV workers. These imports clear the third `native_headers` result so the
driver can diagnose an unavailable dependency before linking. Keep the stage
zero equivalent in `bootstrap/compiler.rs` in sync. Check the generated
prelude with `tests/stages/runtime_selection.py` and the kit boundary with
`tests/sdk/standalone.py`. Test harnesses and embedded applications use
their host's prelude. Both kits include `stdlib/modules/task/tasks.rv` and record
channel selections.

The serial set includes adapters for environment values, time, identifiers,
color, globbing, XML, syntax trees and logging. Verify labels in two
suspended child tasks with `make check-standalone-sdk`. `stdlib/modules/time/time.rv` reads
elapsed time through the driver clock to preserve controlled clocks in
tests on both kits. Check `tests/programs/concurrency/local_services.rv` on
its own and together with a source that spawns a child. Both cases are
part of `tests/stages/runtime_selection.py`. Keep the parser probe
`standalone_syntax.rv` separate. The portable installer runs the same
utilities but excludes `std syntax` in `bootstrap/targets.rs`. Both probes
execute in `tests/sdk/standalone.py`.

`stdlib/modules/command_modules.rv` shares command, record, filesystem
and media bindings between the full and standalone SDKs. The standalone
root links local operations including the Zstandard stream for snapshots. Keep the type-first field order
of `fs.Directory` in `tools/docs_api.py` when resolving re-exports.
Keep their selection explicit in `compiler/entrypoints.rv` and the
independent bootstrap predicate. For example, a native command can
resolve an internationalized URL even though the synchronous export has
only segment and address operations. The command kit includes networking, encoding and file digests
with the exceptions in `bootstrap/standalone.api`. The file digest implementation is shared.
Only the full native build adds the provider call from `core/hash/hash_equal.rv`.
The desktop and document adapters use the SDK path supplied by the application.
`command_access` in
`compiler/targets.rv` checks both the installed list and those exceptions.
Keep the SDK checks in `tests/sdk/standalone.py` aligned with the ordinary
call paths, import aliases and the installed capability report. Conversion
helpers must remain linkable from `rustv_parquet`.
`tests/programs/runtime/command_data.rv` exercises real calls after the
four base libraries move. `tests/programs/concurrency/command_pool.rv`
checks early termination on a worker pool. `command_records.rv` also
checks a local accept timeout on the serial scheduler. `process` needs
the SDK location helper even in a local command.

`mk/standalone.mk` compiles the audio and Parquet adapters through
`bootstrap/native_library.rs`, including the RustV device, Snappy and
Zstandard libraries. Keep them outside `rustv_modules`. Linking only the
selected targets keeps audio device symbols out of data-only executables.
The serial driver runs a blocking call on the caller. A command with a
child task uses the same adapters with the worker pool.

The RustV loop in `core/runtime/blocking_jobs.rv` polls one future. The
adapter in `stdlib/modules/task/task_serial.rv` keeps a private pending bit
and condition variable. A wake before the wait is retained, duplicate wakes
coalesce, and a spurious return cannot poll the application. A thread-local
guard restores the calling thread on unwind. With no children the single
future sleeps and does blocking work inline, including calls through
stored functions. A program with `spawn` dispatches child polls on
separate workers and uses the SDK clock and a second queue for blocking
calls. Check `python3 tools/contracts.py stdlib.serial_dispatch
stdlib.ready_tasks stdlib.task_policy`.
Keep hosts, packages, tests,
external dependencies, Lantern and modules outside the synchronous set on
the shared scheduler. Check any new synchronous module for work that must
run independently before adding it to that set.

### Native call planning

`index_receiver` and `field_binding` in `compiler/transfers.rv` choose when a list read can borrow. The index scan checks up to 16 tokens and the field scan checks the next 128. The parser verifies types, places and offsets. Keep the bootstrap checks in `bootstrap/syntax_seed.rs` aligned. Run `python3 tests/stages/indexed_reads.py` and the `compiler.transfers` contracts.

`final_match` in `compiler/transfers.rv` checks direct match subjects and simple or tuple initializers. For `let (next, job) = take(queue, id);`, `final_tuple_input` can move `queue` into the call. Only consider bare positional arguments. Reject a second read, projections, nested calls and built-in mutations. `final_unwrap` checks simple `let some(x) = value else`, `ok` and `err` bindings. All three paths use `_final_scope`, including the failure block where the original subject remains visible. It follows balanced braces up to 384 tokens through the end of the surrounding block. Any later mention, even in a guard or an unselected branch, keeps the snapshot. `Parser::statement` confirms that the binding belongs to this block or leaves the function. Skip callbacks and borrowed locals. Compare `bootstrap/syntax_seed.rs` and run `python3 tests/stages/value_transfers.py` for all three stages.

`final_input` in `compiler/transfers.rv` and the seed in `bootstrap/syntax_seed.rs` check simple local initializers and the final argument to a collection mutation. Bound both scans to 64 tokens. A nested block can only consume its own direct locals. Its enclosing scope or the next loop iteration can still use an outer binding. Never consume the destination or a callback capture. `tests/stages/value_transfers.py` checks emitted code and the behavior of `tests/programs/language/write_inputs.rv`.

`compiler/transfers.rv` and `bootstrap/syntax_seed.rs` identify the old local's one use in a complete assignment call. A different argument can contain a flat arithmetic or comparison expression over names and numbers or a single `row[i]` subscript. Both the receiver and the single name or integer in brackets must be independent of the target. Keep receiver and index aliases, nested calls and unfinished brackets in `test_compiler_indexed_arguments`. Check emitted moves and failed local updates with `python3 tests/stages/value_transfers.py`. Keep the destination standalone. A read in any other operand, nested calls and short circuiting disqualify the transfer. `Scope::transfer` is an exact token index valid for that statement only. For a function tail or explicit return, `return_end` recognizes a single input or checks up to 64 tokens inside a tuple or positional call. Nested calls, enum paths, field reads, a final tuple projection and sums are allowed. A unit literal is a simple argument. In assignment calls treat `b"x"` and `hex"00ff"` as single arguments even though each spans two tokens. A prefix is never a read of a local named `b` or `hex`. Cloning a writer on each append of a byte literal would otherwise copy its growing chunk list on every step. The parser resolves bare standard module names and aliases through a callback. Exclude local receivers and projected fields from qualified calls, even when a field shares a module alias. Repeated reads of a receiver still need a snapshot until its last use. Keep named calls with a single colon on their normal argument plan. In `compiler/transfers.rv`, `final_read` compares resolved declaration positions and rejects earlier occurrences of a name before that boundary. A nested tail can consume its own locals and the selected match arm’s payloads. Mark the latter inside `bootstrap/patterns.rs` after the guard. `bootstrap/locals.rs` uses zero for inputs that can only leave on a function exit. It clears both hints after the statement. Never transfer from a borrowed closure, across a local `?` exit, or from a receiver also read as an argument. Check the positive and negative generated cases with `python3 tests/stages/value_transfers.py`.

After module binding and declaration discovery, `plan_awaits` in `compiler/calls.rv` binds local names across all source files. `plan_reentry` in `compiler/callbacks.rv` numbers only the local callback candidates and maps cycles back to their original declaration positions. The stage driver lends token vectors to both passes once and applies their flags. The seed alone uses `bootstrap/calls.rs`. Check file permutations and stale positions with `python3 tools/contracts.py compiler.graphs compiler.callbacks` and emitted calls with `python3 tests/stages/direct_calls.py`.

`compiler/calls.rv` collects direct references from the first 128 tokens of each body. The Rust seed in `bootstrap/calls.rs` does the same. Bodies that extend past the limit remain indirect. `direct_calls` records leaves once, defers only callers waiting on child costs, and publishes each level together. A round without new costs ends the search. `test_compiler_dependency_depth` compares against an independent depth-first expansion. A grouping parenthesis may follow an operator. Unqualified `some`, `none`, `ok` and `err` construct values. Visit their arguments to find nested calls and reject qualified lookalikes before classifying a constructor. Resolve ordinary names across files, including shadowed runtime helpers. Treat unknown calls and callbacks conservatively. `compiler/calls.rv` computes direct awaits in four rounds over the previous round’s costs. Charge every repeated edge and bound the expanded token cost at 256. Cycles never acquire a nonzero cost. A second flag marks scalar-only trees that cannot suspend. `scalar_signature` in `compiler/calls.rv` accepts only primitive scalars, type parameters with numeric bounds and flat tuples of at most eight scalar fields. `bootstrap/semantic_types.rs` lends each shape and mirrors the rules for the Rust seed. Every generic slot needs its own proof, including slots absent from the parameter list. An ordinary call there uses a direct function body. Keep an async wrapper for the host, `spawn` and stored callbacks, with a single copy of the application body so coverage and error locations stay accurate. `scalar_wrapper` in `compiler/calls.rv` emits only the forwarding function. Keep mutable parameters in the body and forward explicit type arguments even if the arguments do not determine them. The synchronous and standalone paths skip this pass. Run `python3 tests/stages/direct_calls.py` and `python3 tests/compiler/value_calls.py` for generated code and execution in both source orders. Use [the native benchmark](verification.md#native-runtime-measurements) to check hot calls.

`compiler/method_calls.rv` also checks the complete parameter list,
defaults and body of a local inherent method in a bounded token range.
Run `python3 tools/contracts.py compiler.calls --stage 2`. Keep the
scalar checks inside `trials` in `test_compiler_leaf_methods` so every
replayed input exercises the 128-token boundary and trace placement.
Only a concrete receiver may use its synchronous scalar entry. The async
entry and default relay call the same body. `ParameterText` keeps each
parameter alongside the rendered list. Reuse both on a signature cache
hit, even when the preceding method belongs to a different type. Run
`python3 tests/compiler/lsp.py build/rustv2` to verify trait renames.
Set the trace site after
evaluating the receiver and arguments. `record_projection` recognizes a
scalar wrapper whose only expression calls such a method on a known
constructor. Keep nested calls, traits, unknown receivers and callbacks
on the ordinary path. Mirror changes in the Rust seed, then run
`python3 tests/stages/direct_calls.py` and `python3 tests/stages/runtime_sites.py`.

## Comparison operands and imports

`compiler/places.rv` receives the shared token list and the half-open
range of the operand. The only callback asks if a binding exists at a
checked index outside that range. This avoids allocating a string per
neighbor. Never widen borrowing to an operand containing a call or
computed index. `tests/contracts/compiler/{reads,borrowed}.rv` checks
both operand orders, truncated paths and malformed ranges.

`Parser::append_field` in `bootstrap/parser.rs` writes one field or tuple index and lends that suffix to the type checker for both reads and assignments. Keep the field token position for diagnostics. Run `python3 tests/compiler/index_writes.py` and `python3 tests/stages/inference.py`.

`read_comparison` in `compiler/places.rv` allows Rust to borrow simple operands directly. Require full expression boundaries. Either operand can use a direct subscript with a bound receiver and a numeric or bound key. Reading an index that runs a callback still requires the original left value. Run `python3 tests/stages/indexed_reads.py` for both orders. `Parser::subscript` can borrow a known list element via `RvList::element_ref` when the receiver is a simple place, `read_offset` identifies a safe index and the other operand is also a simple read. Test both an index and another operand that mutate the list with `python3 tests/stages/borrowed_reads.py`. Keep snapshots for calls and other computed values. Check generated code and mutation order with `python3 tests/stages/binary_expressions.py` and `node tests/browser/tuples.cjs`. The driver also caches the RustV representation of each file's imports after its header and skips callback discovery for headers without `fn`. Verify with `python3 tests/compiler/signatures.py`, `python3 tests/compiler/value_calls.py` and `make bench-frontend`.

`text_append` can share the checked `read_text` path in `compiler/places.rv`. Reject any suffix that mentions the destination root, including its index. For an indexed read, capture the reference before borrowing the destination mutably so bounds failures stay in order. Verify with `python3 tests/stages/borrowed_reads.py` and inspect `rv_binary_expression` in the generated scanner.

## Integer literals and widths

`compiler/integers.rv` recognizes literal suffixes and checks the magnitude one digit at a time against the language limit. The seed in `bootstrap/integers.rs` independently checks separators and parses digits with `from_str_radix`. `Integer` holds sign, width and source spelling for constants, patterns and inference. A negative signed minimum has one extra unit of magnitude. All domains fit in `i128` for adjacent pattern bounds. The same `Integer` value sets the wrap width of a constant shift. Numeric suffixes belong to the whole literal even in nondecimal bases. `int` remains the unsigned 64-bit type and the type of every shift count. See [runtime operations](library.md#integer-arithmetic).

## Typed instructions

`bootstrap/ir.rs` describes binary operations and writes as an opcode, the operator location, operand locations and type slots. A slot stays valid as inference resolves it. Slot zero is reserved for opaque host values. The seed and `compiler/instructions.rv` select the operand constraints and snapshot policy. `Graph::check_operation` applies the constraints and returns a checked instruction with an output slot. `compiler/local_writes.rv` groups adjacent plain local stores, checking each type and source position before writing its snapshot. A reused right-hand slot can still be read-only. Stop before the first non-store or invalid target and emit only one store when probes are active. Keep indexed, borrowed, traced and conditional writes on the full place path. The representation is streamed. Scope exits use the typed cleanup plan. Branch bodies and foreign code retain their own lowering paths.

`compiler/method_calls.rv` carries the receiver, declaration inputs, result and pending projection slots for explicit, associated and implicit iteration calls. Connect the receiver before reading arguments in source order. The checked instruction selects the default wrapper, receiver snapshot and synchronous or asynchronous expression. Keep the independent Rust seed in `bootstrap/ir.rs` and lookup in `compiler/dispatch.rv`. For deferred callbacks keep the send requirement through `Types::finish_methods`. Run `python3 tests/stages/method_checks.py` to compare the LSP stream, fast source checks, full checks and builds. The invalid fixtures run with the compiler search path disabled. Run `python3 tools/bootstrap_report.py` to compare the generated compiler.

`Call` records its result and sends each typed argument to `Graph::argument` in source order. Preserve the formal position for reordered arguments. For ordinary calls, `compiler/invocations.rv` selects and emits plain, scalar, direct or indirect dispatch. The parser registers only the locations needed by the selected entry. Keep the assertion inside the runtime location and put the wait outside both. Only an entire loop source can use a borrowed iterator. Compare the Rust seed in `bootstrap/syntax_seed.rs` with `python3 tools/contracts.py compiler.dispatch compiler.source_sites` and `python3 tools/bootstrap_report.py` after building stage two. A unary conversion in the prelude with known integer input and output can use `Some(From::from(value))` when its entire domain fits. The seed proves this from value ranges. Keep narrow, generic, explicit, shadowed and indirect conversions on their normal paths. Run `python3 tests/stages/invocations.py` and `python3 tests/stages/direct_calls.py`.

Run `python3 tests/stages/instructions.py`, `python3 tests/stages/operator_order.py` and `python3 tests/stages/bit_updates.py` to compare emission, aliasing, evaluation order and failed assignments.

## Compound assignments

In stages one and two, `assignment_at` in `compiler/syntax.rv`, formatting and lint use `bit_update` in `compiler/operators.rv`. Keep the stage-zero `bit_assignment` in `bootstrap/parser.rs` in sync. Recognize `>>=` after a writable place. Scanning it as one token would break `list<list<int>>=...`. The scanner sees `<<=` as `<` followed by `<=`. The formatter must preserve the distinct tokens of a spaced `< < =`.

Evaluate indices and the right operand before taking the destination's mutable borrow. `RvAdd`, `RvNumber` and `RvInteger` in `bootstrap/scalar.rs` supply the operand types for assignments whose payload comes from `?`. Run `python3 tests/stages/bit_updates.py` to check signed and unsigned values, shift masking, evaluation order, early return and editor handling across all stages.

## Operator order

Both constant folding implementations reject a width outside 1 through 64
before constructing a mask or reducing a shift count. Check the left
operand against its width and keep shift counts at full width. Direct
tests in `tests/contracts/compiler/operators.rv` and
`bootstrap/expression_ir.rs` cover malformed internal operands. Run
`python3 tools/contracts.py compiler.operators --replay 18446744073709551615`.

The primary parser in `compiler/syntax.rv` returns only a tag for names and numbers. Read the original spelling at the first token in `bootstrap/parser.rs`. The shared parser in `bootstrap/expression_ir.rs` collects typed operands. Decode each operator once with `Instruction::decode` and use its opcode for precedence, checking and rendering. An assignment or a non-operator ends the expression. `binary_binding` in `compiler/expressions.rv` also stops below the requested minimum. Only `&&` and `||` start conditional flow. Allocate arithmetic trace sites only after folding. `binary_middle` and `binary_close` surround the right operand using that site in both the single-pair and scheduled paths. Keep zero as the untraced sentinel and check `python3 tests/stages/binary_expressions.py`. The browser token view still needs raw levels without a minimum. `compiler/reductions.rv` schedules each pair in dependency order, associating equal levels to the left. Check every operation, including discarded constants, before folding. `compiler/folding.rv` can replace a pair of known unsigned or boolean operands with one value, preserving width and masked shifts. `folded_literal` pairs the value with its result width (one for a comparison). `bootstrap/expression_ir.rs` keeps the original spelling of untouched leaves. A reduced constant needs `literal_expression` only at the root or when an enclosing operation cannot fold. Run `python3 tools/contracts.py compiler.operators compiler.expressions`. A call, a signed or floating operand, an overflow or an invalid divisor retains its original operation. `operand_literal` reads the shared token list without copying the complete source. Parentheses pass a constant only across an exact token range. Use `read_integer` for numeric tokens and reject signed and floating-point operands. `reduce_binary` calls the type checker in reduction order, then asks for a trace site only when an instruction survives. Its inputs share leaf indices until it emits a live instruction. A folded result keeps the width for the next operation. Keep the independent reduction loop in `bootstrap/expression_ir.rs`. `constrain_operation` and `constrain_prefix` in `compiler/instructions.rv` apply the ordered type checks. Each `OperandAction` returns the slot it examined or required. A failed empty-option lookup returns zero. `constrain_constructor` requests fresh payload slots for `none`, `ok` and `err`. Attach a missing result type to the constructor position, and a known `await_rust` input to its argument position. Leave opaque inputs unresolved. `constrain_try_block` reserves the block after inferring its failure slot. `constrain_payload` relates only the error types at `?` and preserves the original source position for checking an unresolved destination. `constrain_range` checks the first known endpoint. `constrain_iteration` projects a value before a paired key, and `constrain_read` preserves slice types and defers array index checks until the collection resolves. `constraint_slot` fills the reserved constraint of a constructor, closure or branch only on its first contextual use at the same token. `constrain_argument` counts inputs in evaluation order, records unary conversions only at parameter zero and ties declarations to emitted constraints. Check both with `python3 tools/contracts.py compiler.expressions`. Compare both markers before imposing any equality bound. `bootstrap/inference.rs` owns the mutable graph and an independent seed implementation. Check `python3 tests/stages/folding.py` and `python3 tools/contracts.py compiler.expressions`.

`compiler/expressions.rv` emits the surviving instructions iteratively. Leaf slots precede operation slots. A pair uses the same checker and optimizer without allocating a schedule. Keep the opcode in a local for calls to `binary_open`, `binary_middle` and `binary_close`. A simple rebind transfers the output buffer, while passing a projected field can copy the growing string. The seed implements reduction, folding and rendering independently. Run `python3 tests/stages/folding.py`, `python3 tests/stages/operator_order.py` and `python3 tests/stages/binary_expressions.py` for constant and mixed programs, precedence, option presence and long expressions.

## Literal option comparisons

The seed in [parser.rs](../bootstrap/parser.rs) and the regenerated
[binary expression parser](../compiler/expressions.rv) lower either
order of `== none()` and `!= none()` to a variant check. Only a literal
is known to carry no payload. Keep normal equality for two variables.
The shared parser can borrow a complete variable or field operand.
Larger expressions must keep their evaluation order and grouping. Two
empty literals fold to a boolean because there is no type to infer.

The playground parser separates literal checks before evaluation.
`playground/runtime.js` evaluates the other operand once. For ordinary
equality, `playground/values.js` checks visible values and declared types.
A per-run weak map keeps the types of empty options, results, lists and
maps across bindings and function returns. Never attach a payload type to
the shared `none` sentinel. Check its tag in JSON and sparse records.

In `playground/runtime.js`, a skipped callback can change the type of
a result. Use available declarations or direct constructors without
invoking the callback. Allocate fresh slots for any generic constructor
arguments. Include imported SDK records in the equality check, even if
the user has declared no records of their own. Rewrap an early return from `?` so the enclosing
function can supply its own success type. The interpreter cannot infer
every unexecuted expression. Use `rustv check` for static checks.

Run `make bootstrap-report`, `python3 tests/stages/binary_expressions.py` and
`python3 tests/compiler/synchronous.py` with the native SDK libraries installed.
After `make docs`, run `node tests/browser/generic_bounds.cjs` for equality errors,
`?`, callback isolation and JSON output. `tests/sdk/docs.py` also compares
`tests/programs/language/empty_payloads.rv` and the [seat example](../docs/language.md#check-for-an-empty-seat)
with the native compiler.

## Typed host functions

`host fn` is a bodyless top-level declaration. Use the ordinary symbol, signature, bound and call passes. `Libraries::host_declarations` enables it for explicitly embedded targets, fast library checks and type inspection. `Parser::function` emits a crate-private forwarding function so Rust validates even unused host signatures. The synchronous wrapper imports its sibling `host` module. Async consumers bring `host` into scope themselves. Keep multi-source reexports crate-private. Check `tests/stages/host_functions.py` for all three stages and mismatched Rust definitions. Keep `use host;` for open-ended synchronous bindings.

## Libraries and targets

### Embedded standard modules

`module_plan` in `compiler/module_output.rv` selects runtime support, host declarations and the body order. Keep body references as registry indices so `bootstrap/synchronous.rs` can copy directly from the embedded SDK. Resolve direct text use before walking dependencies. A shared consumer bypasses the registry entirely. Check `python3 tools/contracts.py compiler.module_output --stage 2` and `python3 tests/compiler/synchronous.py` against all stages.

The bootstrap translates the entire embedded registry once per compiler
stage with `--emit-embedded-sdk -o FILE`. `bootstrap/synchronous.rs`
sorts the rows and direct imports, then encodes the source as string
literals. `mk/compiler.mk` passes this snapshot to the next stage via
`RUSTV_SDK_IMAGE_RS` and `--cfg rv_prebuilt`. Keep that filename distinct
from `compiler/embedded.rv` and the web frontend's component paths.
Rebuild the driver after changes to the registry, its dependencies or
the compiler. Native and portable SDK builders do the same.

`embedded_build` in `compiler/embedded.rv` schedules source translations in
registry order. Earlier slots discovered during a pass wait for the next pass.
The seed keeps its own loop. `companion_sources!` in `bootstrap/synchronous.rs`
declares the ordered paths used for both diagnostics and inclusion.
`python3 tests/stages/module_targets.py` checks each owner's list separately.
For a prebuilt image `embedded_imports` walks the requested imports once per name. Emit
bodies in registry order. Resolve text usage after lowering the program
and Lantern. Math has two variants because fixed-point formatting needs
text. Hosts using an imported runtime keep the original re-export path.
Keep the seed independent and translate from source when regenerating
the image, including in later stages. `make check-bootstrap` compares
all three snapshots. `tests/stages/module_targets.py` compares individual
and combined results against the independent seed.

`bootstrap/synchronous.rs` declares RustV sources and host aliases in `embedded_modules!`. Its `supports` predicate drives both import checking and the CLI. `compiler/module_output.rv` checks direct text references and `math.fixed64` after read lowering. Keep the library for exported runtimes and let transitive imports restore it. Check type-only, borrowed, formatted and shared cases with `python3 tests/stages/decimal_text.py`. Test both the unused import and a `text.View` result with `python3 tests/stages/module_targets.py`. `compile_imports` expands actual imports from the embedded RustV sources, including Lantern helpers. Compile each module once even through a self-import, then emit in registry order to keep output deterministic. Native pack restrictions remain in `bootstrap/targets.rs` and compiled WebAssembly imports in `bootstrap/web.rs`.

A bare module name in `embedded_modules!` requests type aliases from
`bootstrap/library_types.api`. Explicit adapters still supply host types
and special cases. The native build passes `emit-module --sdk-module NAME`
from `mk/library.mk` and `tools/build_portable_sdk.py`. Without this flag
a user translation never receives catalog aliases. The RustV renderer
`render_sdk_alias` in `compiler/records.rv` forwards generic names without
bounds or defaults. The seed in `bootstrap/synchronous.rs` must agree.
`tools/target_matrix.py` reads both bare entries and explicit adapters.
Check `python3 tools/target_matrix.py` after changing the macro syntax,
then run `python3 tests/stages/module_targets.py` to compare the synchronous
labels in the generated inventory against all three compiler stages.
Run `make build/rustv2 build/collections.rs`, then compare the output of
`build/rustv2 emit-module --sdk-module collections core/collections/collections.rv -o build/stage-collections.rs`
with `build/collections.rs`. Refresh all signatures with
`python3 tools/standard_signatures.py --write` after a public type change.

The [data profile](../docs/portable-sdk.md#precompile-data-libraries) uses
`rustv_modules/portable-data` in the same locked Cargo invocation as the
selected packages. `tools/build_portable_sdk.py` marks each target with
`data-libs`. The portable link step in `bootstrap/compiler.rs` selects
`cfg(rustv_data)` from that target's manifest. Keep the profile opt-in.
Put optional features after `target:` and before `portable`. Release checks
compare everything before `target:` to the exact output of `rustc -vV`.
Run `python3 tests/sdk/portable_data.py PATH_TO_KIT` to check the Serde types,
SQLite features, Tokio and tracing together. Drivers supporting explicit
Rust roots link all targets. The direct rustc fallback type checks foreign
targets. Verify the pinned archives and offline dependency resolution with
`python3 tests/sdk/vendor_sources.py`.

The standard module registry lives in `bootstrap/compiler.rs`. See `stdlib/modules/`, `core/`, `tools/build_std.py` and `mk/library.mk` for implementations and generated RustV modules. Check portable support in `bootstrap/targets.rs`. Preserve the pinned dependency mirror when changing Cargo dependencies.

`tools/extend_portable_sdk.py` builds direct bindings with the target
rlibs already in the kit. Only enable `precompiled-deps` for packages
without a build script or target-specific dependency selection. List
earlier compatible SDK versions explicitly after testing them. The
extension tool translates native RustV adapters with `rustv-import`.
Kits without an importer need the checkout's `build/rustv-import`.
The installed driver still translates the synchronous RustV kernels,
so keep those sources compatible with the oldest listed driver. On a kit without gzip run
`python3 tests/sdk/extend_portable_sdk.py "$SDK"` to check both drivers,
the manifest hashes, an incompatible kit and failed publication.

Use `python3 tests/sdk/language_programs.py --playground` after `make docs`. It runs the sensor example and nine existing native and compiled WebAssembly fixtures with matching transcripts, then checks allocation, work, collection and call depth limits. The frontend marks array literals as `@array` to disambiguate a local named `array`. `playground/values.js` preserves the fixed length through copy-on-write updates and checks integer operations at their declared width. Keep receiver evaluation ahead of arguments and defaults after supplied arguments. Stored closures capture snapshots. Mutable inline callbacks share the caller's bindings. Account for any functions retained by games in `playground/game.js`.

The browser compiler uses the shared frontend compiled to WebAssembly. The interpreter in `playground/` executes the resulting tokens. A native type check alone cannot verify browser execution. `tools/build_docs.py` assembles `build/site/` and the offline ZIP from the manual, examples, frontend and runtime.

### SQLite packages

Use [sqlite](../stdlib/packages/sqlite/lib.rv) for a bounded read snapshot.
[sqlite_store](../stdlib/packages/sqlite_store/lib.rv) handles creation and
immediate write transactions in a separate package. It reuses the same
bundled engine and scalar formats, checks both file header values under
the writer lock and returns a receipt only after commit. The application
supplies trusted SQL and a private directory. Keep untrusted input in
parameters. See the [guide](../docs/api/sqlite_store.md) for the limits.

For upgrades, `_sql_plan` in `core/database/sqlite_policy.rv` checks
consecutive unsigned versions and the total statement count before
opening the file. `_sql_transaction` checks both header fields under
`BEGIN IMMEDIATE` and sets the new version between the body and commit.
`_sql_versions` passes the remaining byte allowance and the original
SQLite change counter to each step. `_sql_batch` selects the schema phase
only for steps with definitions. `_sql_apply` installs the schema policy,
charges each definition and switches to data permissions before recording
the per-step counter. Return the absolute SQLite counter from the driver.
Use the difference from the transaction start for the shared limit and
from the step start for receipts. Clear the authorizer before returning.
Check rollback with `test_cascade_receipts` and `test_mixed_migration_receipts` in `tests/programs/packages/sqlite_migrations.rv`. In the upgrade schema phase, allow index
column reads and reject `CREATE TABLE … AS SELECT`. Data copies belong in
row-counted writes. Return per-step effects only after commit.
Keep deferred constraint failures inside this boundary. Run
`build/rustv2 test tests/programs/packages/sqlite_migrations.rv` and
`python3 tools/contracts.py stdlib.sqlite stdlib.sdk_records --stage 2`.
`tests/programs/packages/sqlite_store_tests.rv` also races two writers
against one starting version.

The two packages use the [SQLite driver](../stdlib/sqlite_driver/) for SQLite's C interface.
Only that library owns database and statement handles. Each cursor lends
the current row until its next step. Copy bound text with `SQLITE_TRANSIENT`
and pass its byte length so an embedded NUL remains data. Check the data
count before reading a column. Keep text borrowed until its budget check
and never request a different representation of the same cell. Finalize
statements before closing. The connection retains both callbacks until
they are replaced or unregistered. The package crates forbid unsafe code.

The standalone command and game builds compile the driver with
`rustv_command_sdk` and [system ABI declarations](../stdlib/sqlite_driver/system.rv).
Keep the dependency on the driver so unrelated commands do not require
SQLite. The driver uses 64-bit change counts and needs a thread-safe
SQLite 3.37 or newer. Both packages require the driver after relocation.
Keep the full and portable kits on their bundled engine for reproducibility.
Check `make check-standalone-sdk`, then run
`python3 tests/library/sqlite_snapshot.py build/standalone-sdk/rustv` and
`python3 tests/library/sqlite_store.py build/standalone-sdk/rustv`.
Run the million-row migration check at normal priority. The five-second
writer deadline includes time waiting to be scheduled.

`_sql_open` selects the waits, startup statements and writer budget.
`_sql_authorize` checks the database name and indirect access along
with the action and current phase. Mark a schema creation only after
all checks succeed. The connection stays on its worker, so the callback
and writer can share a local cell. Test with `test_sqlite_callback`
and `test_sqlite_statements`. Keep the codes aligned with the bundled header
when updating the SQLite amalgamation in `stdlib/sqlite_driver/`. Unknown codes are denied.
Run `python3 tools/contracts.py stdlib.sqlite stdlib.sdk_records --stage 2`
for the policy and file-backed operations. The 10,000-row count crosses
the progress callback interval and the next invalid command must roll it back.

`core/database/sqlite_policy.rv` checks scalar bindings, permissions in each
transaction phase, the two header fields and byte and row budgets.
It checks the first statement before requesting a second, rejects duplicate
column names and drives the snapshot cursor. At the row limit, the host
reports only whether the cursor reached EOF. It must not decode more cells.
The first two bytes pay for both brackets. Reserve a comma when reading
a later row and charge it only if the cursor returns one. `_sql_layout`
counts object delimiters and escaped keys once per query. An empty result
pays no object cost. `_sql_record` assembles each row in column order and
subtracts each scalar's compact JSON size before the next read. Check
borrowed text lengths before copying. Exercise `test_sqlite_record_budget`
and `python3 tests/library/sqlite_snapshot.py build/rustv2`.
For creation RustV checks the three recovery suffixes, charges the schema
and passes the balance into the write loop. `_sql_command` records the
statement's UTF-8 length and retains the original package parameter list.
`_sql_prepare` drives both snapshot and write bindings. Inspect each borrowed scalar, validate it and charge a write before copying any text. Only writes have an input budget. Charge the SQL last and return a new balance only after every conversion succeeds. Check `test_sqlite_command` and `budget_is_transactional`. Validate one operation at a
time so a later invalid binding cannot mask an earlier SQLite error. Keep
signed insert IDs and the cumulative total (including cascades) separate
from the direct counts. Only commit after receiving the full receipt.
`stdlib/packages/sqlite/binding.rv` maps callbacks and borrowed scalar views into that policy.
`_sql_cell` checks raw text length before UTF-8 validation. `_sql_quoted` charges quotes and escapes before the first owned copy. Keep its counts aligned with `core/json/json_string.rv` using `quoted_cell_width` in `tests/programs/packages/sqlite_tests.rv` and `tests/library/sqlite_snapshot.py`. `_sql_transaction` controls
the lock, header reads, creation writes, body and commit in that order.
`binding::transaction` owns the connection until commit succeeds. A failed
step drops the connection to roll back the transaction. Use named `_SqlHeader`, `_SqlCell` and `_SqlRecord` types because
0.0.2 cannot parse a tuple inside `result`, even for snapshot functions
unused by the store. Run `rustv0 emit-sync core/database/sqlite_policy.rv
-o build/policy.rs` and repeat with `rustv1`. `_sql_signed` renders signed PRAGMA values for both unsigned
headers. The driver returns the integer bit pattern and `_sql_transaction`
keeps its low 32 bits. Run `build/rustv2 test tests/programs/packages/sqlite_migrations.rv`
to cross the signed boundary on disk. `tests/contracts/stdlib/sqlite.rv` injects failures at each step. Run
`python3 tools/contracts.py stdlib.sqlite --stage 2` to exercise the limits.
The offline extension translates the same file with the installed compiler.

Both packages use `rustv_modules::json::Value`. Keep `sqlite_store`
on the scalar accessors and integer conversion available in 0.0.2 so
package-only upgrades still work. `sqlite` uses `Value::compact_len`
to count encoded row bytes with the same RustV code as `json.encode`.
Test the exact cutoff with escaped strings and multibyte column names
in `tests/library/sqlite_snapshot.py`.

Build a portable kit with `--package sqlite --package sqlite_store`.
Run `python3 tests/library/sqlite_store.py build/rustv0 build/rustv1` and
`python3 tests/library/sqlite_snapshot.py build/rustv0 build/rustv1` with the
two installed drivers. The store suite independently reads the committed
files and checks rollback, row counts, concurrency and file preservation.
New databases use the same RustV identity check and exclusive publication
as other staged files. An existing recovery sidecar still blocks creation.

Current kits with the reader reuse `rustv_sqlite` and `rustv_temp`. For a
0.0.2 kit, the extension first builds the driver against the existing
`libsqlite3_sys` library to keep just one copy of the database engine.
For temporary files,
`tools/extend_portable_sdk.py` translates the three `IDENTITY_SOURCES`
listed in `tools/sdk_packages.py` once with the installed compiler, builds
the helper for each target and records its digest. Linux gets random bytes
and publishes new files via the kernel calls selected by `temporary_unix.rv`.
Windows uses the system random provider and exclusive rename directly,
so the helper no longer searches for a matching `windows_sys` library. A custom kit must supply the matching engine library. Run
`python3 tests/sdk/extend_portable_sdk.py build/host --package sqlite_store`
against a kit with the SQLite reader and without the writer. Both drivers
of the extended 0.0.2 Linux x86-64 kit passed the store and snapshot suites.

## Lantern

Both `mk/library.mk` and `tools/build_portable_sdk.py` compile the output of
`tools/lantern_interface.py` as a crate root with `--emit=metadata,link`.
When no engine is present, `rustv check` uses the metadata. Only the
isolated runner in `bootstrap/testing.rs` may link the corresponding
`.rlib` to test game logic. It enters a case without calling `main`.
Every unavailable engine call names itself and exits the case, including
calls in spawned tasks. Do not return dummy values or allow the test
library in normal builds. Run `python3 tests/sdk/lantern_tests.py` against
a core SDK and `python3 tests/sdk/launch.py build/lantern-local` for the engine.

The included helpers refer to that root with `use crate as lantern`.
The equivalent `use super as lantern` failed with E0432 on rustc 1.94
while the release nightly accepted it. Recheck with
`python3 tools/build_portable_sdk.py --output build/check-interface`.

The portable SDK builds Lantern core from `core/lantern/lantern.rv`, the `lantern_*.rv` helpers and `texture_pixel.rv`. `web --playground` embeds the offline browser interpreter. The separate compiled web and native window backends use LanternEngine. See [the engine guide](../docs/lantern.md), `native/` and `tools/build_lantern.py`.

The Git index pins the public LanternEngine and RustV-SDL submodules under `stdlib/`. The archive locks must agree with both gitlinks. See [source synchronization](lantern.md#engine-and-sdl-revisions). `tests/sdk/lantern_build.py` compares the engine license with the pinned Git object. Keep overrides with different terms local. `tools/lantern_package.py` records the staged engine sources and `tools/check_staged_sdk.py` verifies them after extraction.

Initialize both submodules and run `make sdk-linux-lantern-web` to check the native and WebAssembly targets and package both. The combined archive includes the manual for `play` and `web --playground`. Portable kits use Lantern core and the playground independently. `tools/build_lantern_component.py` stages an optional matching engine and compiled WebAssembly target for each host. `bootstrap/components.rs` authenticates the archive against the installed inventory, then verifies all files before an atomic directory rename. Linux uses RustV-SDL. The macOS and Windows staging step switches the engine to its pinned static upstream SDL source. The web target uses the host SDK’s Rust compiler and rust-lld with a separate wasm32 sysroot.
