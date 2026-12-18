# Architecture

## Compiler

- `bootstrap/compiler.rs` is the Rust driver and seed. The Makefile builds `rustv0`, which translates `compiler/*.rv` to Rust for `rustv1`. Stage one repeats the translation for `rustv2`. The seed must remain buildable before the generated modules exist.
- `compiler/arrays.rv` locates constant length expressions before signature discovery. `bootstrap/constants.rs` reuses the scalar evaluator and retains source offsets. Inference treats the length as a second type argument. For explicit calls and function values, `call_instantiation` in `bootstrap/collection_literals.rs` checks the resolved name before parsing a length so a local function can shadow a built-in. `length_argument_end` keeps parenthesized shifts intact. Run `python3 tests/boxed_values.py` to cover every generic prelude operation. `bootstrap/layout.rs` follows inline array elements for recursion. `RvArray` in `bootstrap/collections.rs` is shared by native and synchronous output. Run `python3 tests/arrays.py` for lengths, bounds and nested writes.
- `compiler/scanner.rv`, `records.rv`, `types.rv` and `expressions.rv` handle scanning, record syntax, types, signatures and binary expressions. The scanner returns pairs of byte offsets. Only the first invalid token has equal offsets. Keep its starting byte for the driver diagnostic and stop scanning there. Run `python3 tests/literals.py` for lexing errors after multibyte text. `compiler/syntax.rv` parses statement forms and primary expressions. `compiler/patterns.rv` parses pattern heads, constructor paths and field selectors. Their enums and cursor positions must match `bootstrap/syntax_seed.rs`. The shared `bootstrap/parser.rs` handles scope, nested blocks and lowering. `bootstrap/diagnostics.rs` maps backend locations to RustV.
- `loop` is a block expression. The parser records the nearest loop kind and resets it for callbacks. Only an explicit `loop` can receive a value, even when a `while true` lowers to Rust `loop`. The browser meters empty iterations, keeps type hints for `break` and unwinds `return` and `?` separately. Run `python3 tests/syntax.py` and `node tests/loop_values.cjs` after rebuilding stages and docs.
- Use `make bootstrap-report` to regenerate every RustV compiler source with all three stages. See `tools/bootstrap_report.py` and `tests/syntax.py`. The build and SDK packagers discover `compiler/*.rv`. They pass the sorted sources together to `emit-sync --inline`. The driver includes that translation once via `RUSTV_SCANNER_RS`. Choose unique top-level names across components. The report compares the actual assembled frontend as well as independent `emit-module` translations. Test both modes with `python3 tests/inline_modules.py` and `python3 tests/synchronous.py`. Keep a seed implementation that uses no generated modules.
- `compiler/lints.rv` finds local control-flow warnings by token position. Its independent seed is in `bootstrap/lsp/lint.rs`. The driver filters candidates against source bindings and shares compiler suggestions with editor code actions. Run `python3 tests/inspection.py` for 3-stage parity and checked edits.
- `compiler/symbols.rv` and `bootstrap/symbols.rs` identify source headers and their owners by token position. The standalone test in `tests/symbols.py` also needs `compiler/generics.rv` to find the receiver after a parameterized trait name. `bootstrap/declarations.rs` uses this index for forward calls, record construction and aliases. Variant spans run from the name to its payload's closing delimiter. A unit variant ends at its name. An unfinished payload ends at the token count. Both `bootstrap/semantic_types.rs` and `bootstrap/lsp/index.rs` use these spans with `signatures::parameters`. Preserve positions through nested blocks and malformed headers. Run `python3 tests/symbols.py`.
- `compiler/spelling.rv` measures optimal string alignment through one or two edits for ASCII names. A synchronous callback compares bytes directly in the two borrowed strings. `bootstrap/spelling.rs` keeps the independent full table algorithm in the seed, the name length limit and tie handling. Use `python3 tests/spelling.py` for the independent oracle and error locations.

- `compiler/where_clauses.rv` and the independent seed in `bootstrap/clauses.rs` move trailing predicates to the corresponding type parameters before module binding. Both predicate forms then share the same inference and diagnostics. Keep original byte offsets on moved tokens. The language server indexes the unmodified headers. Run `python3 tests/where_clauses.py` and `python3 tests/lsp.py build/rustv1 --catalog`.
- `compiler/associated_types.rv` checks required definitions and parses projections. `bootstrap/associated_types.rs` tracks a rigid identity for each projected type, then substitutes the implementation on a concrete receiver. Preserve newly deferred projections during solver replay, including a tuple of projections. Test with `python3 tests/associated_types.py`.
- `compiler/generics.rv` and `bootstrap/generics.rs` locate type applications without treating nested arguments as receiver parameters. `bootstrap/trait_types.rs` relates those arguments to the selected implementation or a rigid parameter. A call with a still-unknown receiver uses the same delayed read queue as record fields. Keep named bound lookup and Rust emission aligned. Run `python3 tests/generic_traits.py` and `python3 tests/compiler_fuzz.py --declarations --seed 0 --cases 4200`.
- Generic bounds are parsed by `compiler/constraints.rv` and the Rust seed in `bootstrap/parser.rs`. Keep `bootstrap/scalar.rs`, `bootstrap/pure.rs` and the browser value checks in `playground/values.js` aligned. The browser checks values at runtime. Native `send` requires Send, Sync and an owned lifetime. Test with `python3 tests/generic_bounds.py` and `node tests/generic_bounds.cjs`.
- Pattern captures use `as` after a complete pattern. `bootstrap/patterns.rs` checks coverage without the alias. `bootstrap/list_patterns.rs` borrows the subject and clones successful captures to retain the whole and its fields. `if let`, `while let` and `let … else` accept typed subjects and alternatives with the same binding names. The shared borrowed subject lets each alternative retry without evaluating the input again. The playground publishes bindings together after matching. `tests/typed_patterns.rv` also checks `T: json` and propagating expected result types through generic calls in `playground/values.js`. Test with `python3 tests/patterns.py` and `node tests/pattern_captures.cjs`.
- Ordinary source files share declarations but keep their imports local. Explicit namespaces begin with `module name;`. `bootstrap/modules.rs` binds file-local imports, checks visibility and preserves source offsets before callback discovery and constant folding. The browser interpreter receives these same tokens. Keep user-facing diagnostics and test case names readable. Exercise both paths with `python3 tests/local_modules.py build/rustv1` and `node tests/local_modules.cjs` after rebuilding the manual.
- The compiler sorts inputs to keep module identities stable. `tools/rust-import/` also handles Cargo migration. Its existing `RustV.toml` workspace settings are described in [native projects](../docs/native-projects.md).

## Ordering user types

The parser collects `copy`, `eq` and `ord` for both records and enums. Pass the exact derive attributes and execution mode to `compiler/records.rv` when rendering a record. The seed constructs the same output independently. Avoid editing generated text to change derives or function mode. The bound checker in `compiler/obligations.rv` distinguishes partial comparisons from total ordering. `bootstrap/type_requirements.rs` checks fixed field types at the declaration and the solver checks generic arguments at each use.

Run `python3 tests/ordered_types.py` for 5,776 pair comparisons against a Python tuple oracle, sorted graphs, recursive keys and related type errors. Run `python3 tests/comparisons.py` for the compiler versus native checking across mixed shapes.

`tools/build_docs.py::helper_tokens` validates the original SDK sources and packs `copy ord` helper declarations as `copy` for the manual's metadata reader. The helper retains equality. Preserve the original source locations and leave user programs unchanged. Check the packaged reference with `make docs`, `node tests/docs_api.cjs` and `python3 tests/docs_read.py`.

## Recursive data

`bootstrap/layout.rs` reads validated constructor and alias shapes from all files. `compiler/layout.rv` and the independent seed resolve two properties for each generic parameter. A parameter may be stored inline or used only through a collection. Passing it back to the same recursive declaration alone does neither. Enable a nested dependency only when every enclosing parameter carries it. After the worklist drains, an iterative walk over inline edges finds a cycle and reports the declaration path. The alias parser separately rejects cycles consisting entirely of aliases.

Run `python3 tests/layouts.py` for all 343 three-record layouts with one field per record, 1,024 forwarding parameters, namespace resolution and a native and synchronous tree traversal.

## SDK package checking

`tools/standard_signatures.py` extracts package functions under `sdk/<package>` in `bootstrap/standard.api`. The same rows drive parameter labels, signature help, fast checks and full builds. `Future<T>` in the catalog becomes an internal `sdk.Future<T>` in the solver. The wrapper expression `await_rust` supplies its result to `?`, matches and field projections. Keep the catalog separate from ordinary Cargo imports with identical names. Unknown host signatures can determine otherwise unresolved type arguments, so full checks leave those inference errors to Rust.

Run `python3 tests/sdk_signatures.py` for the standalone driver, `python3 tests/lsp.py --catalog` for editor behavior and `tests/portable_sdk.py` on an installed kit. The directory reader exercises nested options, awaited records and field types in a streamed loop.

## Incremental source checks

`bootstrap/frontend.rs` keeps only the last successful source snapshot per session. `compiler/interfaces.rv` and its seed use the declaration scanner's opening braces to identify function bodies and embedded inputs. Retain everything outside function interiors with original offsets. Replay name binding, signatures, defaults and type checking against those headers plus changed bodies. Reuse requires byte-identical body text and an unchanged file set. Keep body elision out of translation, native metadata and verified rewrite paths.

On a changed interface, `bootstrap/dependencies.rs` compares top-level function headers by name, including visibility and defaults. When other declarations change, `definition_ranges` in `compiler/dependencies.rv` separates top-level constants and aliases from the remaining structure. Track references between definitions in every file so an imported constant can invalidate an alias, then its users. A name or visibility change to those definitions, or a change that reaches a record, trait or method signature, still requires a full check. Changes to imports and the file set also invalidate reuse.

When creating each snapshot, group identifier tokens from headers and bodies by spelling. Save the indexes of their enclosing functions once per spelling, including names that a later declaration might shadow. At this point the scanner has expanded interpolated expressions and skipped comments. Default arguments, stored functions and expressions in strings count as uses. Literal text does not. Looking up each spelling once avoids rescanning all unchanged files on an interface edit. A shared spelling across namespaces may recheck extra bodies. `compiler/dependencies.rv` walks the reverse graph to a fixed point, including cycles. Same-interface edits skip graph construction. The language server checks the document generation before publishing.

`bootstrap/lsp/check.rs` gives the first pending edit an 8 ms delay. Further edits before the worker takes that snapshot restart an 18 ms quiet period. Keep the deadline with the latest buffers under one lock. If a previous check runs past the deadline, the worker can start immediately. `python3 tests/lsp.py` sends a burst, an out-of-order update, a repair and a shutdown with a pending edit. It also consumes diagnostics for incomplete calls before reopening the same document with reused version numbers.

Run `python3 tests/edit_sessions.py` for incremental versus fresh diagnostics and watch mode. Use `--seed 0 --cases 1600` to replay edits to a three-file project with `tests/edit_variants.py`. The test compares plain text and JSON after every edit and mutates the last successful revision. It then alternates generated programs and declarations in that session. Use `--seed 4000 --mutations 5000` to exercise both generators over seeds 4000 through 6499. Failed revisions must leave the last good snapshot intact. `python3 tools/bench_edits.py --frontend build/rustv1` times the isolated checker without the editor delay. Compare the body and signature cases to measure the effect of invalidation.

## Interpolated text

`bootstrap/interpolation.rs` hides nested quoted values from both outer scanners and the formatter using byte-for-byte padding. Restore the original bytes only when scanning each expression. This preserves source coordinates, escape layers and compatibility with `\"`. Colons inside calls, subscripts and records belong to the expression. `docs/highlight.js` tracks the same boundaries in UTF-16 for editor selections. Run `python3 tests/interpolation.py`, `node tests/docs_api.cjs` and `node tests/docs_worker.cjs <<< '[]'` after rebuilding the compiler and manual.

`compiler/formats.rv` validates the static suffix after any fill and alignment. Keep it equivalent to `seed_format_tail` in `bootstrap/interpolation.rs`, including diagnostic priority on malformed input. Build format literals only from validated tokens and quote the final literal. Bind each field once and count the percent sign in both numeric padding and alignment. Run `python3 tests/format_fields.py` for stage agreement, compiled examples and Python comparisons.

During declaration discovery, `json sparse struct` has the same JSON capabilities as `json struct`. The extra modifier changes encoding of absent fields only. Check generic payloads through both forms with `python3 tests/obligations.py` and `python3 tests/value_calls.py`.

## Source locations

`compiler/recovery.rv` and the `bootstrap/recovery.rs` seed isolate a complete failed statement inside a balanced function, insert a missing terminator before a statement keyword, or omit the body with `@elided`. `compile_tokens` retries only for failed native source parses, using fresh state and original byte offsets. It always returns an error and discards recovered code. Up to seven retries are allowed. Use `statement_start` for both diagnostic hints and fixes. After a completed block followed by a new statement keyword, preserve the block when recovering a later statement. Check `tests/recovery.py` for Unicode ranges, failed builds, dependency suppression and verified repairs. Keep the editor and CLI on the same exact hint in `bootstrap/lsp/fixes.rs`.

`bootstrap/source_diagnostics.rs` collects original offsets for `check --fast --json` and incremental editor checks. The CLI emits a structured entry per bad argument. Preserve human-readable grouping in `bootstrap/diagnostics.rs`. The source scanner normalizes floats, so `token_end` uses the next original token boundary when recovering their spelling. Run `python3 tests/source_diagnostics.py` and `python3 tests/edit_sessions.py` for cold and incremental comparisons.

The parser records the start of a qualified `error.here()` or `error.trace(...)` call before resolving the module alias. `bootstrap/source_sites.rs` sorts nested calls by source offset and maps their original indices to one-based line and Unicode scalar columns. Each source unit gets a constant array only if it uses these operations. Store only the filename. The host and synchronous implementations both turn a borrowed site into an owned location on demand. Assertion reports reuse the coordinate calculation and keep their full test paths.

## Block exit checks

`bootstrap/parser.rs` and `bootstrap/patterns.rs` record structured events in evaluation order. `compiler/flow.rv` and the independent seed in `bootstrap/flow.rs` track normal completion, breaks and propagation with an explicit stack. Merge alternative arms, keep short-circuit operands optional, consume breaks at their loop and isolate callbacks. Add implicit `unit` constraints at reachable closing braces and reject a `let … else` that can continue. `bootstrap/frontend.rs` marks previously checked bodies with the internal `@elided` token. An empty edited function still needs checking.

`Flow::discard` keeps a possible semicolon separate from the block result. Only a reachable implicit unit mismatch can refer to it. In `bootstrap/inference.rs` compare complete solved types before offering removal or propagation. `Graph::binding_for` follows unresolved slots into the actual initializer type before recommending a local annotation. Run `python3 tests/diagnostics.py`, `python3 tests/source_diagnostics.py` and `python3 tests/inference_holes.py`.

Run `python3 tests/control_paths.py` for branch combinations and backend comparisons. `python3 tests/edit_sessions.py` checks deletion and restoration of a function body.

### Deferred actions

`compiler/cleanup.rv` selects the reverse suffix of active actions for each typed exit in `bootstrap/ir.rs`. Token positions identify lexical block, iteration and local propagation boundaries. `bootstrap/cleanup.rs` saves the exit value once and emits one-shot closures or native futures. Each callable resets its enclosing loop, propagation and cleanup boundaries. The stored-function capture rules freeze the registration snapshot. Check with `python3 tests/defer.py`.

## Local propagation

The seed and `compiler/syntax.rv` recognize `try option` and `try result` as expression prefixes. `bootstrap/parser.rs` gives each block a local destination for `RvPropagate::branch` and uses explicit loop targets when necessary. This preserves the surrounding task, return and loop scopes. Reset both targets inside callbacks. In the worker, `Propagated` also exits an ordinary call but is the only signal a try block handles. Cover nested control flow, custom errors, synchronous hosts and typed JSON with `python3 tests/syntax.py` and `node tests/try_blocks.cjs`.

## Named arguments

The Rust seed consumes a leading `mut` before parsing each parameter type. For fresh and cached scanner signatures, `bootstrap/parser.rs::parameter_references` skips that modifier before registering type references. Keep nested `mut` tokens visible to `bootstrap/declarations.rs` so the fast checker rejects them at the same source position as other unknown types. Run `python3 tests/fast_check.py` and `python3 tests/compiler_fuzz.py --seed 209892 --cases 1 --native` for the callback return type regression.

The signature scan in `compiler/types.rv` and `bootstrap/signatures.rs` collects parameter names and callback positions before parsing bodies. `Declarations::discover_calls` lends the same token list to all headers. Keep the range after any method receiver and before the body. Bound the default expression walk to that range so an incomplete signature cannot consume the next declaration. Compare punctuation directly in the token list after checking the bound. Check the closing delimiter after a loop, including when the last token was a trailing comma. Use `type_token` for values that need an end marker. Run `python3 tests/type_parser.py` for truncated signatures and trailing commas. `bootstrap/named_arguments.rs` checks the positional prefix and maps each label to its slot. Preserve source evaluation order, early exits, callback inference and source spans when reordering. A label becomes `@argN` in the browser token stream. The evaluator uses the corresponding parameter type when evaluating each argument in source order. Run `python3 tests/named_arguments.py` and `node tests/named_arguments.cjs` for source functions.

`compiler/arguments.rv` plans temporaries and default wrappers once the parser has assigned distinct parameter positions. Keep inline closures at the call site to retain type inference. Evaluate stored function expressions alongside other values in written order. The Rust seed in `bootstrap/named_arguments.rs` handles the same layouts. Qualified library calls share their labels with the editor via the sorted `args` rows of `bootstrap/lsp/catalog.api`. Match callbacks by resolved position, including mutable retry callbacks and Lantern. Run `python3 tests/standard_labels.py` for reversed names across the module catalog and `python3 tests/lsp.py` for signature help and completions. The probes supply typed values and callback parameters for generic slots. A diverging placeholder alone leaves these slots unresolved. Standard labels target compiled code.

### Defaults

The native compiler parses default expressions in the declaration scope. The RustV header scan in `compiler/types.rv` and the seed in `bootstrap/signatures.rs` skip nested expressions to find the next parameter. `bootstrap/parser.rs` keeps a full-arity entry point for callbacks and hosts. Calls with omissions use a second entry point that takes `Option<T>` per default and evaluates each missing value after the preceding bindings. Explicit `none()` stays distinct. Verify both output modes, diagnostics and editor navigation with `python3 tests/default_arguments.py`, `python3 tests/signatures.py` and `python3 tests/lsp.py`. Playground support is deferred.

## Methods

The symbol index identifies each method's enclosing type before code generation. `bootstrap/methods.rs` indexes method signatures separately from free functions. `bootstrap/implementations.rs` parses `impl` and evaluates the receiver before any named-argument temporaries. `self` is an owned RustV value and `mut self` changes the local copy. Keep generated method names, receiver types, module access checks and LSP keys in sync. Run `python3 tests/methods.py` and `python3 tests/lsp.py` after rebuilding all stages.

An unresolved method receiver can use a shared argument layout during parsing. `Types::finish_methods` in `bootstrap/semantic_types.rs` follows later constraints before checking visibility, bounds and the specialized signature. It projects inputs and output through a pending function type. A chain may need another pass after an earlier method supplies its result. Preserve each generic parameter's original bounds even after leaving its scope. Run `python3 tests/receiver_types.py` and `python3 tests/closure_types.py`.

## Associated functions and dispatch

`compiler/dispatch.rv` and `bootstrap/methods.rs` choose a visible receiver and distinguish associated functions from value methods. The scanner and body parser share `signatures::receiver_width`. For a type call, specialize the enclosing type separately from the function slots and omit the runtime receiver. `Self` inside an `impl` uses the current type, including defaults that forward via `Self::` in generated Rust. A pattern or callback can provide an inferred type even without a named constructor. Run `python3 tests/associated.py`, `python3 tests/receiver_types.py`, `python3 tests/methods.py` and `python3 tests/lsp.py`.

## User-defined iteration

`Parser::iteration_source` in `bootstrap/implementations.rs` chooses a visible `iter(self)` before the usual loop or comprehension binds its patterns. Resolve an inferred source only when the project has an `iter` method. Pending projections remain available for final checking. Apply one conversion, then use the existing index, map, view or lazy stream path. A returned `iter.Iter` needs `Advance` even when the importing module uses no `std iter` alias. Run `python3 tests/user_iteration.py` and `python3 tests/iter.py`.

## User-defined bounds

In a generic declaration, `Types::specialize` creates a distinct rigid type for each parameter and for a trait's `Self`. Local annotations use the same slots. Calls still get fresh inference variables. `compiler/parameters.rv` and the seed in `bootstrap/obligations.rs` check bound implications, including the difference between numeric comparisons and total order. Format errors with the parameter's source name. Run `python3 tests/generic_bodies.py` and `python3 tests/generic_bounds.py`.

`bound_proof` in `compiler/parameters.rv` and the seed in `bootstrap/obligations.rs` classify implied, incompatible and missing bounds. The checker and editor share this decision. `integer` supplies total order and arithmetic. `float` implies `signed`, which permits negation. Both `signed` and `integer` imply `number`. Plain interpolation still needs `show`. Keep the operator requirements in `bootstrap/inference.rs` aligned with the traits in `bootstrap/scalar.rs`. `RvInteger` supplies standard range iterators for concrete endpoints so generic loops work on stable Rust without a heap or the unstable `Step` trait. Verify native, synchronous and freestanding code with `python3 tests/numeric_bounds.py`.

For default methods, discovery records whether a trait declaration has a body. After all signatures are known, `Methods::link_defaults` links each inherited name to the original trait signature unless the implementation supplies an override. Keep an empty `impl` in this pass. The seed and `compiler/constraints.rv` require only bodyless methods. Run `python3 tests/trait_defaults.py` to compare native and synchronous execution, across-module visibility and diagnostics.

`compiler/obligations.rv` classifies resolved generic requirements. `bootstrap/obligations.rs` contains the independent seed and the evidence from declarations and implementations. Store bounds with the header slot they constrain. Instantiate obligations with the same fresh variables as the call and visit resolved element types only after the inference graph settles. Skip opaque native terms. The backend still checks sendability, nontrivial specialized implementations and host obligations. `python3 tests/obligations.py` compares check, snapshot, sync and module diagnostics with no backend on PATH.

`compiler/constraints.rv` checks declared bounds and method labels. `bootstrap/constraints.rs` retains the seed check and tracks trait definitions, implementations and active type parameters. `bootstrap/semantic_types.rs` compares substituted method signatures, including trait `Self`, parameter and result aliases and generic parameters matched by position. Method call slots are ordered as method parameters, enclosing implementation parameters and finally the receiver type. Connect the receiver before checking the arguments to keep nested field and callback types through chains. Host-only terms remain opaque. Run `python3 tests/receiver_types.py` for all three stages without a backend on PATH. The public trait name controls visibility across modules and each implementation lives in the type's module. Run `python3 tests/traits.py` with all three stages, then `python3 tests/generic_bounds.py` and `python3 tests/lsp.py`.

### Supertraits

Discover direct links before checking bodies in any source file. `bootstrap/supertraits.rs` shares one graph between method lookup and generic proofs. The seed and `inherited_bounds` in `compiler/constraints.rv` propagate built-in requirements in dependency order. Only the built-ins use bit positions from `constraints::BOUNDS`. User traits keep their names and lookup visits a shared ancestor once. The layout cycle finder supplies a concrete path for cyclic headers.

`bootstrap/implementations.rs` checks each direct parent on the implementation target with the generic slots of that header. Keep the child declaration as a related source location. An inherited method uses the parent's original signature. Run `python3 tests/supertraits.py` for modules, overrides, conditional implementations, ordering, cycle reports and a chain of 256 diamonds.

## Stored functions

`compiler/types.rv` and the seed distinguish inline callback parameters from owned `fn(...) -> T` values. At a statement boundary, `bootstrap/parser.rs` keeps a following parenthesis separate from an ungrouped branch to preserve tuple tails such as `core/collections.rv`. `bootstrap/function_values.rs` snapshots captures at creation and again per async call. A type alias in parameter position requests an owned function, keeping ordinary `impl AsyncFn` and synchronous borrowing compatible. Keep named calls and bare callback slots bound to declared functions on a collision with a regular local. `tests/synchronous.py` covers a `before` binding introduced by a destructuring pattern. Forward a stored expression to a callback with a closure and preserve source order when labels move. `RvAdd::rv_plus` in both expression parsers lets an addition constrain an inferred argument. Verify with `python3 tests/function_values.py`, `python3 tests/binary_expressions.py` and `python3 tests/synchronous.py`.

`Shape::parse` stores a function's inputs followed by its output in one `fn` term. A zero-argument function still has a result slot. `Graph::closure` reserves its expected type before parsing the body so return errors point inside the closure. A generic call or subscript may yield a function that is still unresolved. `Types::callable` and `Types::input` project its result and inputs in source order. Keep the projection cases in `compiler/inference.rv` and the seed in `bootstrap/inference.rs` in sync. Run `python3 tests/inference.py`, `python3 tests/function_values.py` and `python3 tests/lsp.py` for call sites, argument counts and edits in unsaved buffers.

`bootstrap/closure_types.rs` renders closure parameter patterns after the final graph solve. The seed and `compiler/closure_types.rv` retain partial structure around opaque leaves. Fix up backend spans in `bootstrap/diagnostics.rs` at the same time. This supports field access inside a closure even if only a later generic call establishes the receiver type. Run `python3 tests/closure_types.py`.

Stored native closures need a sendable future. For a trait with a direct or inherited `send` bound, `bootstrap/parser.rs` and `bootstrap/function_values.rs` emit that guarantee for both required and default methods. A bound only on the caller's type parameter covers the value alone. Synchronous output has no future.

Read-only async callbacks with local captures receive a snapshot outside the loop. A closure that uses a borrowed callback parameter still borrows it. Sorting and the sequence library accept `AsyncFn` so captures can live in the callback itself. For mutable retry callbacks, `__rustv_attempts!` in `stdlib/modules/task_jobs.rs` keeps the concrete callback and its borrow in the same future. The backend otherwise fails to establish `Send` for submitted jobs. The callback expression runs once and each attempt can update local state. Run `python3 tests/task_channels.py` and `python3 tests/synchronous.py` after a compiler and SDK rebuild.

### Mutable callbacks

`compiler/types.rv` and the seed use an input tuple for both `RvFunction`
and `RvAction`. The former hides the erased function and future lifetimes
from the backend's `Send` checks. The latter lets the caller lend state
again after each suspension. Both native and compiled web SDKs export
`stdlib/callbacks.rs`. Rebuild the SDK with the compiler, including
`core/iter.rv`. The iterator cursor calls its RustV `next` function on
both synchronous and asynchronous hosts.

`bootstrap/function_values.rs` records resolved local uses in each closure
and propagates writes through nested blocks. Give `rv_borrow!` a shared
reference for reads and a mutable reference for writes. Keep these
captures separate so the backend can infer independent borrow lifetimes
without a heap allocation per invocation. `Types::callback_inputs` in
`bootstrap/semantic_types.rs` supplies record and function shapes to the
adapter. Resolve any nested generic inputs from one inference snapshot.
Verify with `python3 tests/library_functions.py`, `python3 tests/task_channels.py`,
`python3 tests/host_functions.py` and `python3 tests/iter.py`.

### Recursive closures

For a callback argument, `compiler/callbacks.rv` and the independent seed
in `bootstrap/syntax_seed.rs` distinguish a named callback from a factory
call. Skip nested type arguments, including function result arrows.
`bootstrap/function_values.rs` binds core and module signatures at the
reference site. Capture a source location there for error helpers.
Box the selected asynchronous function's future directly so borrowed
inputs live through the call. Synchronous hosts keep direct calls. In
engine callbacks give `Canvas` and `Input` fresh lifetimes for each call.

`callback_once` recognizes single-use, read-only parameters passed to
another callback. Moving them into that call lets the native backend
prove that a suspended grid or sequence operation can run on another
thread. For repeated forwarding or nested captures, the parser shares
a read-only callback with one Arc per parameter per invocation. Clone
the handle at the forwarding site, including inside loops. Plain calls
still borrow directly. Mutable callbacks retain an exclusive borrow. Keep
`semantic_types.rs` conservative for aliases and generic parameters.
A field, index or `?` can extract a function even when the producing
call returns a container. `tests/aliases.py` checks a later factory and
the by-name diagnostic. `tests/function_values.py` also checks the
synchronous output and qualified calls.

The parser records calls inside stored functions separately from ordinary recursion. `bootstrap/function_values.rs` gives a factory called by its own stored closure an explicit `Future + Send` return bound. This breaks a circular auto-trait proof while retaining the host's safety checks. Coerce the tail and early returns to the declared type so separate closures can share one signature. Keep the synchronous code path direct. Rebuild the stages and run `python3 tests/function_values.py` and `python3 tests/methods.py`.

## Callback patterns

`bootstrap/patterns.rs` parses callback parameters at the same pattern depth as loop items. A parameter must always match. Plain tuples and records lower directly to closure parameters. A capture or list view needs extraction in the body so it can borrow the argument and clone bound values. `playground/runtime.js` uses the existing `bindPattern` for each invocation. Check `tests/callback_patterns.rv` with `python3 tests/tuples.py` and `node tests/tuples.cjs`. Both cover nested destructuring and mutable captures. `tests/lsp.py` checks parameter scope and signature commas, and `tests/completion.cjs` checks field inference.

## Type reference checks

`bootstrap/type_requirements.rs` checks record, enum, library and ordered collection bounds at the type argument. Discover requirements before checking any bodies. Bind declaration parameters for fields and implementation targets just as function signatures do. Follow aliases only when they lead to a constraint. Source arguments have separate inference slots during alias substitution so equal scalar IDs still produce distinct locations. Use `python3 tests/type_requirements.py` for aliases, nested callbacks, forward definitions and the depth tests. The generated type catalog supplies the SDK bounds and channel defaults.

`bootstrap/declarations.rs` saves unqualified names and argument counts from parsed type spans. The two signature parsers record those spans separately in `bootstrap/parser.rs`. Skip parameters of the current item and host-defined paths. Resolve standard, Lantern, engine and native paths against per-file imports. Validate after every input has supplied its declarations, including forward aliases and local modules. `Libraries.complete_types` is set for standalone programs and compiled web exports. Leave it clear when emitting a module that may use a host-provided type. The CLI and LSP collect up to 20 errors. The browser uses the first location for navigation. Check `tests/type_aliases.py`, `tests/type_aliases.cjs` and `tests/lsp.py` for cursor positions, module boundaries and spelling fixes.

`Types::constructor_owner` in `bootstrap/semantic_types.rs` checks the type before `::` in a constructor or pattern when `complete_types` is set. Keep this location separate from the payload and field locations. Use the collected enum names for variant suggestions and record names for named records. See `tests/source_diagnostics.py` for declaration fuzz seed 31486 and forward declarations, `tests/lsp.py` for the replacement range and `tests/type_aliases.py` for host-provided types.

## Collection construction

The seed and `compiler/syntax.rv` keep `map[i]` and `set[i]` as subscripts when the name is bound. `bootstrap/collection_literals.rs` handles typed constructors and spread order. Each comprehension uses the ordinary `for_loop` and a collection-specific insertion. A leading spread shares the source until the first mutation. The browser frontend transfers the resolved literal positions as `@map`, `@set` and `@list` tokens with unchanged offsets. It never parses user source twice for name resolution. Check `python3 tests/collection_literals.py`, `node tests/collection_literals.cjs`, `node tests/completion.cjs` and `python3 tests/lsp.py`.

## Type inference and generic headers

`bootstrap/locals.rs` keeps both the binding and type slot in one copy-on-write scope. A pattern can establish its type before it introduces a binding. Read-only child blocks share storage. For small scopes lookup scans a short vector in reverse. Larger ones use a hash table. This avoids hashing every name in short functions while keeping large generated functions efficient. Test both sides of the switch with `python3 tests/inference_graphs.py` and `python3 tests/library_functions.py`.

A parser owns a bounded `HeaderSyntax` cache of the preceding type parameters and signature in the same file. Compare the complete token slice including the following delimiter. Relocate each parameter end before checking references. After a successful parse share parameter labels, rendered text and layout offsets. Rebind each input to the new declaration’s type slots. Exported or borrowed signatures, defaults and generic names that can hide an enclosing type bypass reuse. Adjacent free functions with equal header tokens after the name can also share the immutable layout and structural type template in `bootstrap/declarations.rs`. Every occurrence still gets a new inference environment and declaration location. Check the latter with `python3 tests/source_diagnostics.py`. Run `python3 tests/signatures.py` to compare with the uncached seed.

`compiler/inference.rv` and the Rust seed link two variables by rank. `Terms` keeps one contiguous table of argument IDs per graph. Each node stores its end offset, and the previous end gives its start. The seed reads its slice through `Terms::at`, and `scanner::solve_types` passes the start, arity and shared table to RustV. A solve borrows the table through one `RvList`. Deferred field resolution can append new types between solves. Existing ranges stay valid because they are offsets. Use the exact arity for projections so a read cannot cross into an adjacent term. An occurs check distinguishes a recursive constraint from an opaque host value. Compare all child pairs, remembering visited pairs on larger graphs. The display budget in `Graph::show` can skip a hint but must never discard a conflict. `Shape::expand` in `bootstrap/semantic_types.rs` traverses alias bodies iteratively. Repeated arguments share type IDs. Only visits through aliases consume the 65,536-node expansion budget. Keep that distinct from the parser's nesting limit. Verify with `python3 tests/inference_graphs.py` and `python3 tools/bench_frontend.py --links 4000`.

Operators reuse the recursive bound checker after unification. `compiler/obligations.rv` and `compiler/parameters.rv` use the internal string `<=` for partial ordering so a user trait named `compare` stays distinct. Keep `ord` stricter for keys and sorting. `python3 tests/comparisons.py` compares the standalone frontend with independent rustc checks on the host embedding path.

For standalone programs, `Graph::check_holes` in `bootstrap/inference.rs` checks unsolved type slots after ordinary constraints, projections and bounds. Register the slot when an empty value, closure parameter or generic call needs a type. Checking every local instead would reject diverging branches and opaque host values. A literal `none()` in a tag check needs no payload. Keep the parser's special sort evaluation order while instantiating the same signatures as the other generic built-ins. Run `python3 tests/inference_holes.py` and `python3 tests/boxed_values.py`.

`compiler/types.rv` parses generic parameter lists, bounds and explicit type arguments. Keep error cursors synchronized with the seed in `bootstrap/parser.rs`. For an unknown qualifier, stop after its name so `Parser::type_result` can use the import table for the same suggestion in annotations, signatures and explicit arguments. Test with `python3 tests/type_parser.py`. The caller distinguishes declaration types from local annotations, where `_` can appear at any depth up to the shared limit of 96. `playground/parser.js` marks types containing holes. `Scope.resolve` in `playground/values.js` shares a slot for repeated uses of one alias argument and creates fresh slots for every evaluation. Test with `python3 tests/type_arguments.py`, `python3 tests/generic_bounds.py`, `node tests/type_arguments.cjs`, `node tests/completion.cjs` and `make bootstrap-report`.

## Explicit calls

`bootstrap/parser.rs` recognizes `::<…>` before variant parsing. Keep the original declaration key separate from the generated type arguments. Callback arity, direct record construction and declaration diagnostics use that key. `bootstrap/declarations.rs` checks the number of supplied slots after all files have been parsed. `playground/runtime.js` allocates fresh slots for each call and forwards the expected type to the JSON decoders. Run `python3 tests/type_arguments.py` and `node tests/type_arguments.cjs`.

## Type aliases

`bootstrap/parser.rs` lowers a transparent alias to a public Rust type alias. Export the same symbol from a multi-file unit. `bootstrap/declarations.rs` checks for cycles as each declaration closes a path, ignoring qualified SDK types and the alias's own parameters. `type` is contextual so records can keep a field named `type`.

`bootstrap/type_aliases.rs` finds the outer type of a sparse JSON field before all declarations are parsed. An alias for `option<T>` omits an absent field, including through a forwarded type parameter. A tuple containing an option still has a fixed length.

`bootstrap/semantic_types.rs` keeps record and alias names until all headers have been read. Resolve each alias with the current file's type arguments. Cache the resulting graph node by alias and argument IDs, so repeated parameters share the same inferred type. Limit nesting and work on malformed headers. Leave cycle and arity diagnostics to `bootstrap/declarations.rs`. A generic record constructor reserves a constraint before reading the fields, so the expected type can reach the inner field. Check `tests/inference.py`, `tests/type_aliases.py`, `tests/diagnostics.py` and `tests/local_modules.py`.

The playground defers alias uses until all files have been read. Resolve nested arguments before their parent, preserve generic shadowing and keep the declared target independent of its instantiations. Browser completion has a separate, bounded resolver for incomplete edits. Run `python3 tests/type_aliases.py`, `node tests/type_aliases.cjs` and `node tests/completion.cjs` after rebuilding.

## Shared type checks

`bootstrap/semantic_types.rs` reads function headers including forward and named calls. `bootstrap/parser.rs` records typed source expressions and constraints per file using `bootstrap/inference.rs`. Zero means opaque, including unknown host types. Each call gets fresh variables. `compiler/inference.rv` unifies structural types and retains the source edge of each conflict. `TypeKind` distinguishes the constructors used by projections. Other nominal types receive a per-file numeric ID in `scanner::solve_types`. Keep names in the original graph for diagnostics. Two different resolved roots can bind directly when the candidate has no children. The independent Rust seed and RustV solver limit link depth, work per edge and diagnostic count together. Retain the backend for remaining obligations and for `RUSTV_RAW_ERRORS=1`.

`bootstrap/standard_types.rs` looks up a resolved call only after checking for a source declaration. The compiler embeds the sorted [signature table](../bootstrap/standard.api) so every stage and the editor can check arguments and results offline. Parse each signature on first use and instantiate fresh type variables on every call, including mutations. Index qualified names from the signature table even when their fields are private. Losing an opaque leaf such as `io.Reader` used to erase its enclosing callback. Run `python3 tests/standard_records.py` and `python3 tests/standard_calls.py` for handle and callback coverage. Record and variant constructors share the same input types for positional and named forms. Keep field labels in declaration order and check values in source order. A base expression must match the entire record. A generic constructor reserves an edge before its fields so a later annotation can constrain them. The host still checks opaque types. See [the library notes](library.md#add-or-extend-an-api) for regeneration and `tests/borrowed_reads.py` for shadowing.

Keep generic parameter order independent of where a type first appears in a signature. For example, `seq.map` declares its input type first and returns a list of its second type. `native_parameters` in `tools/standard_signatures.py` reads those declarations from the native sequence implementation, including comparison bounds. Run `python3 tests/standard_calls.py` after changing the signature table.

Keep expression results indexed by the first token and verify the end token before reusing a type. The graph and its scalar IDs belong to one file. `compiler/expressions.rv` reads the precedence levels already computed by the parser and returns the operand reduction order with each binary expression. Reuse that order for type constraints so the two passes agree about precedence and associativity. `binary_prefix` reads it backwards for the current left operand. Skip nested slots and stop at any prefix already closed by a literal `none()` comparison. Check long chains and mixed operators with `python3 tests/binary_expressions.py`. The seed collects the same constraints during its own precedence walk. In `bootstrap/inference.rs`, assignments to locals check the declared or inferred binding. Delay operator requirements on unresolved arguments until after solving the file.

`bootstrap/pattern_types.rs` gives each component of a pattern a type. An `as` binding keeps the entire input. Match alternatives share bindings. Clear a shadowed name from the success scope before checking the pattern. For loops, parse the source in the outer scope and bind the pattern before the guard. `IterIndex` and `IterValue` in `compiler/inference.rv` and the seed in `bootstrap/inference.rs` distinguish map keys, numeric indices, values and view elements. Match the type tags in `bootstrap/compiler.rs`. Test with `python3 tests/inference.py`, `python3 tests/collection_literals.py` and `python3 tests/patterns.py`.

`Types::begin_file` loads standard module names for both header discovery and body checking. Resolve type aliases in the file that declares them. The catalog already uses canonical paths. Keep the elements of `VIEWS` in `bootstrap/inference.rs` aligned with `RvSequence` implementations in `stdlib/modules/`. `TypeKind::Iterator(0)` represents a lazy iterator. Positive tags identify distinct view types. Only the solver sees the view's element argument. Test with `python3 tests/inference.py`, `python3 tests/iter.py` and `python3 tests/lsp.py`.

`Graph::branch` reserves a constraint before the arms of an `if` or `match`. A declared return or annotation can then constrain each arm independently, including nested branches. `Scope::tail_type` belongs to the current block. `Scope::return_type` belongs to the callable. Reset the former for ordinary loops and other statement blocks. Exercise both the expression and statement paths with `python3 tests/inference.py` and `python3 tests/lsp.py`.

`Scope::loop_value` links `break` to the innermost value loop. A local `try` changes only `Scope::try_target`. Reset both on callback entry. `Graph::payload` checks the exit kind after inference and shares only the error argument between results. Keep `Projection::Error` in sync with `compiler/inference.rv`. Outside a local `try`, files using external crates delegate error conversion to Rust. Run `python3 tests/syntax.py` for positive, nested and invalid exits and `python3 tests/inference.py` for diagnostics without a backend.

`Parser::instantiation` keeps the checked source types alongside the emitted type arguments for each call. `Types::instantiate` substitutes them in the declared order, sharing each inferred slot within that call. Use the declared parameter order and bounds for RustV modules in `bootstrap/standard.api`. The [type table](../bootstrap/library_types.api) indexes qualified names and arities for records, callbacks and opaque handles from API signatures and fields. Resolve aliases per source before checking a use. A host or Cargo import can reuse a standard name. Run `python3 tests/library_types.py` for arity, defaults, aliases and byte ranges. The [record table](../bootstrap/records.api) stores fields in source order. Resolve layouts lazily and share slots for repeated parameters in each field access. Run `python3 tests/standard_records.py` for record fields, callback fields and generic API constraints with an empty PATH. The first variable in a return type can be the second or third declared parameter. `tests/inference.py` covers nested tuples, methods, generic record fields, partial inference and result errors. `tests/lsp.py` checks typed JSON through `?` in an unsaved buffer.

A generic receiver can still be a variable when `Types::field` reads it. `Graph::defer_field` reserves a constraint in source order. After the first solve, `Model::record_field` looks up the field and substitutes the resolved record's type arguments. The seed and RustV solvers return projection edges whose input was still a variable at the time of the read. Merge them with deferred fields by source edge. Resolved reads become direct constraints and supply subsequent reads in the same pass. Repeat while a read resolves, stopping if the remaining inputs are opaque. Test with `python3 tests/inference.py` and `python3 tests/lsp.py`, including unsaved callback bodies and chained fields.

`Shape::Inferred` in `bootstrap/semantic_types.rs` creates one variable per `_` slot. Keep this separate from an opaque host type. In `bootstrap/collection_literals.rs` track the whole container for spreads, its key or element for each item, and an independent value type for maps. Preserve the start of the entire typed expression for later reads. Run `python3 tests/collection_literals.py` and `python3 tests/type_arguments.py` as well as the inference tests.

Known receivers expose an item, tuple field or `?` payload directly. When the receiver still has an inference variable, `bootstrap/inference.rs` emits a projection in source order. `projected_type` in `compiler/inference.rv` reads earlier bindings before unifying the selected value. The seed uses `Projection::select`. Both paths check index and slice bounds for type `int`. Tuple positions are checked at compile time. Runtime container bounds and byte narrowing are unchanged. Compare `tests/index_writes.py` and `tests/tuples.py` after editing either path.

Format field requirements come from the same classification used to emit each conversion. Check them against resolved type variables after solving the file. Preserve the source offset of the field expression for `E0277`. Unknown host types still reach backend checking.

Run `python3 tests/inference.py` to compare module, synchronous and CLI diagnostics with an empty executable search path. `python3 tests/diagnostics.py` and `python3 tests/lsp.py` cover the excerpt formatter, cross-file argument locations, multiple errors and UTF-16 columns.

### Library lookup

The `streams` SDK interface includes traits. For importing files, `compile_pass` adds the same RustV source used to generate the SDK module to declaration discovery. `bootstrap/modules.rs` reserves a namespace separate from local modules, keeps the original import for target checks and emits aliases to the precompiled definitions. `bootstrap/declarations.rs` records interface arities and fields during discovery because client compilation skips those bodies. `tools/standard_signatures.py` supplies editor signatures, including trait names. For a bound standard constructor, `modules::interface_item` recovers the public module and item so label lookup can use the editor catalog. Keep the temporary assignments from `named_arguments::Order` around the record expression so arguments run once in written order. Test imports, typed fields, aliasing, local modules with the same name, label order and bound diagnostics with `python3 tests/stream_traits.py` and `python3 tests/lsp.py`.

Resolve a pending projection of a generic receiver in `bootstrap/implementations.rs` before picking an implementation by name. Otherwise a default method call after a generic factory and `?` can get the first concrete override's output. See `tests/generic_traits.rv` and run `python3 tests/generic_traits.py`.

`bootstrap/catalog_index.rs` splits each sorted tab-separated table at line boundaries near its byte midpoint. The first two columns form the search key. Each lookup initializes only the rows on that path, parsing a signature, label list or field list when a key matches. An ordered scan for the editor bypasses the lookup cache. Keep the source sorted and keys unique. Run `rustc --edition=2021 --test tests/catalog_index.rs -o build/test-catalog-index && build/test-catalog-index` to check every key, UTF-8 boundaries, CRLF and concurrent reads.

## Inferred local types

`rustv types` and editor hints request a map of source offsets to resolved types through `Libraries::local_types`. Mark only binding tokens during pattern parsing. Once the subject is known, assign the scope's IDs to those exact tokens. `Graph::finish` formats resolved types after the final solve. Collect nothing on ordinary checks and builds. Never publish the results of failed checks or unresolved host types. Test the three drivers with `python3 tests/type_report.py` and verify edits through [the language server](editor.md#native-language-server).

## Tuple values

- `compiler/scanner.rv` and the seed in `bootstrap/compiler.rs` separate decimal projections from fractions and ranges. `compiler/types.rv` and `bootstrap/parser.rs` preserve the trailing comma that distinguishes a one-field tuple from grouping. Keep record layout and forward callback discovery aware of nested parentheses.
- `bootstrap/patterns.rs` handles tuple patterns. A single field reuses payload coverage. For multiple fields, `bootstrap/pattern_matrix.rs` preserves each unguarded row through declaration collection and projects intervals for the RustV search in `compiler/coverage.rv`. The independent seed lives in `bootstrap/coverage.rs`. On unknown shapes or exhausted budgets keep backend checks and the required fallback for projected lists. Run `python3 tests/pattern_coverage.py` to compare the three-bit truth tables and nested witnesses. The playground stores tuples as records with decimal keys and a type name unavailable in source. JSON uses arrays.
- Run `python3 tests/tuples.py` and, after `make docs`, `node tests/tuples.cjs`. `tests/lsp.py` checks navigation into nested patterns.

## Record values and direct awaits

For a native positional record call, `bootstrap/parser.rs` emits a literal
using the declared field order. Each argument runs once, left to right.
Keep the async constructor available for callbacks and spawned tasks.
Synchronous modules keep direct function calls. Mismatched arity still
goes through declaration checks before the backend runs.

Known SDK value operations use ordinary awaits. This removes the box
and its cleanup from each call site. `bootstrap/operations.rs` classifies the eligible modules. `bootstrap/standard_types.rs` derives callback argument indices and arities from parsed function types on first use. Function fields on constructors are owned and never counted as inline callbacks. Review any new operation that invokes application code through opaque handles. Run `python3 tests/standard_calls.py` for each callback slot, generic arity and mixed inference. Keep I/O,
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
`python3 tests/diagnostics.py --stage rustv1` to check both cases.

Run `make build/rustv2` and `python3 tests/value_calls.py` to compare
both input orders and execute the three compilers' output, including
nested records, argument ordering and recursive shadowing. `tests/synchronous.py` covers direct host calls.

## Borrowed JSON reads

An SDK JSON value owns its tree. `Reads::json_read` in
`bootstrap/reads.rs` inspects a binding, field or simple list entry directly.
For `json.get` and `json.pointer`, borrow only a literal key or a second
simple field path and clone the selected value. A computed key can
change the input, so preserve the normal call in that case. Keep numeric,
text, boolean and null operations aligned with the conversions in
`stdlib/modules/lib.rs`. Qualifying methods through the SDK value type
preserves argument type checks. Other calls and registered callbacks
continue to use the original async functions.

When a call borrows places directly, use `Trace::borrow_arguments` in
`bootstrap/diagnostics.rs` to match the borrowed expressions to their
original argument spans. Apply it only after deciding to borrow the
arguments. The source map must handle identical fields separately
without changing generated code. Run `python3 tests/diagnostics.py`.

Run `python3 tests/value_calls.py` after building all three stages to
check alias resolution, escaped keys, trailing commas, the unsigned
integer boundary, independent results and computed argument order.

## Direct reads and small calls

When lowering `text_byte_at(words[i], position)`, use `Reads::text_piece` to pass the borrowed element through `String::as_str`. Rust 1.94 infers the unsized element type `str` if the generic list read feeds the `&str` argument directly. The scanner uses this pattern during `make build/rustv1`. Check the generated borrow and snapshot fallback with `python3 tests/indexed_reads.py`.

For `rows[i].label.title`, `Parser::subscript` can project through a checked `RvList::element_ref` and copy just the selected field. `Reads::reference` can use that field or a list element directly in a read-only library operation. Keep the type checks and index checks. A method can consume the whole record. A computed index, key, piece or separator can mutate the input. Preserve the snapshot in those cases. Run `python3 tests/indexed_reads.py` and `python3 tests/buffer_reads.py`.

`Reads::value_read` in `bootstrap/reads.rs` lowers simple reads to `RvRead` in the shared runtime. Restrict this to bindings, fields and proven list reads with simple offsets. A computed key must see the receiver's previous snapshot. `Reads::text_join` can join a simple list through its slice or borrow up to 64 strings in a literal list. Keep longer lists on the heap. Any computed piece or separator still uses the ordinary call, preserving side effects and value order. Only elide clones on a local with a known copyable scalar type. The synchronous prelude lives in its own module so an application can shadow its helpers. Keep the API extractor focused on top-level core functions. Run `python3 tests/borrowed_reads.py`, `python3 tests/value_calls.py` and `python3 tests/synchronous.py`.

`bootstrap/mutations.rs` appends a string literal or a simple field rooted in a different binding by reference. An overlapping read such as `text_append(s, s)` or a computed argument still takes a snapshot before the final mutable borrow. Preserve the suffix span in the source map. `python3 tests/borrowed_reads.py` checks the generated calls and exercises self-appends, indexed destinations and closures that clear the buffer.

`Reads::buffer_read` borrows literal text and simple text or byte paths. In `Parser::match_body`, borrow a text subject only when every arm has no bindings or guard. A guard that mutates the subject must leave a snapshot for the next arm. Keep the type-specific conversion even when the Rust method can also accept other types. `Parser::field_read_binding` only borrows a list entry for an immutable local whose remaining straight-line block uses the local exclusively through fields and never reuses the input. Captures, computed indices and ambiguous uses keep their snapshots. Run `python3 tests/buffer_reads.py` and `python3 tests/language_programs.py`.

### Local lists and integer conversions

`local_list` in `compiler/transfers.rv` and the seed in `bootstrap/syntax_seed.rs` examine up to 384 tokens after a fresh mutable list. Require a push, check every use in the block and allow only direct pushes, length checks, simple indexed reads and an optional final transfer. A possible capture, rebinding of a built-in, uncertain read or earlier escape keeps ordinary shared storage. The lookahead limit bounds work for generated files with many declarations.

`ExpressionSite::MutableInitializer` in `bootstrap/parser.rs` restricts storage selection to the whole initializer. `Binding::LocalList` records the exact final use. `RvList::from_vec` shares the vector once there or after a comprehension. Both representations use `RvList::slice_ref` for the bounds check. For integer conversions the owning functions and `Reads::value_read` both use `RvRead` in `bootstrap/pure.rs`. Test with `python3 tests/indexed_reads.py`, `python3 tests/integer_math.py` and `python3 tests/value_calls.py`. The first two accept a path to an installed compiler.

`Parser::counter_arm` in `bootstrap/mutations.rs` accepts a single addition or subtraction of a literal on a known local `int` or `i64`. The guard selects the operand before the destination is borrowed. The ordinary assignment still performs the checked update. Exclude indexed targets, `if let`, `else`, non-integers and coverage runs. See `tests/conditional_updates.rv` and `python3 tests/test_coverage.py`.

### Native entry point

`Libraries::serial_entry` in `bootstrap/compiler.rs` uses the complete import
set and a file-wide `has_spawn` flag. Keep that flag separate from the
per-function join list, which resets after each body. Include unused
functions, nested callbacks and every source file. The standalone path
imports `stdlib/prelude.rs`'s `serial` module by glob to preserve shadowing.
It enters a current-thread Tokio runtime and writes to the console directly.
Keep timers and the blocking pool available. Keep hosts, packages, tests,
external dependencies, Lantern and modules outside the synchronous set on
the shared scheduler. Check any new synchronous module for work that must
run independently before adding it to that set.

### Native call planning

`final_input` in `compiler/transfers.rv` and the seed in `bootstrap/syntax_seed.rs` check simple local initializers and the final argument to a collection mutation. Bound both scans to 64 tokens. A nested block can only consume its own direct locals. Its enclosing scope or the next loop iteration can still use an outer binding. Never consume the destination or a callback capture. `tests/value_transfers.py` checks emitted code and the behavior of `tests/write_inputs.rv`.

`compiler/transfers.rv` and `bootstrap/syntax_seed.rs` identify the old local's one use in a complete assignment call. `Scope::transfer` is an exact token index valid for that statement only. For a function tail or explicit return, `return_end` checks up to 64 tokens inside a tuple or positional call. Nested calls, enum paths, field reads, a final tuple projection and sums are allowed. A unit literal is a simple argument. Keep method calls out of the field scan. Repeated reads of a receiver still need a snapshot until its last use. Keep named calls with a single colon on their normal argument plan. The parser transfers only the last occurrence of each name before that boundary. It clears both hints after the statement. Never transfer from a borrowed closure, across a local `?` exit, or from a receiver also read as an argument. Check the positive and negative generated cases with `python3 tests/value_transfers.py`.

`bootstrap/calls.rs` collects direct references from bounded bodies after module binding and declaration discovery. A grouping parenthesis may follow an operator without implying a call. Resolve ordinary names across files, including shadowed runtime helpers. Treat unknown calls and callbacks conservatively. `compiler/calls.rv` computes direct awaits in four rounds over the previous round’s costs. Charge every repeated edge and bound the expanded token cost at 256. Cycles never acquire a nonzero cost. A second flag marks scalar-only trees that cannot suspend. An ordinary call there uses a direct function body. Keep an async wrapper for the host, `spawn` and stored callbacks, with a single copy of the application body so coverage and error locations stay accurate. The synchronous and standalone paths skip this pass. Run `python3 tests/direct_calls.py` and `python3 tests/value_calls.py` for generated code and execution in both source orders. Use [the native benchmark](verification.md#native-runtime-measurements) to check hot calls.

## Comparison operands and imports

`Parser::append_field` in `bootstrap/parser.rs` writes one field or tuple index and lends that suffix to the type checker for both reads and assignments. Keep the field token position for diagnostics. Run `python3 tests/index_writes.py` and `python3 tests/inference.py`.

`Scope::comparison_operand` in `bootstrap/parser.rs` allows Rust to borrow simple operands directly. Require full expression boundaries. `Parser::subscript` can borrow a known list element via `RvList::element_ref` when the receiver is a simple place, `Scope::pure_offset` identifies a safe index and the other operand is also a simple read. Test both an index and another operand that mutate the list with `python3 tests/borrowed_reads.py`. Keep snapshots for calls and other computed values. Check generated code and mutation order with `python3 tests/binary_expressions.py` and `node tests/tuples.cjs`. The driver also caches the RustV representation of each file's imports after its header and skips callback discovery for headers without `fn`. Verify with `python3 tests/signatures.py`, `python3 tests/value_calls.py` and `make bench-frontend`.

`text_append` can share the checked `Reads::text_piece` path in `bootstrap/reads.rs`. Reject any suffix that mentions the destination root, including its index. For an indexed read, capture the reference before borrowing the destination mutably so bounds failures stay in order. Verify with `python3 tests/borrowed_reads.py` and inspect `rv_binary_expression` in the generated scanner.

## Integer literals and widths

`compiler/integers.rv` recognizes literal suffixes and checks the magnitude one digit at a time against the language limit. The seed in `bootstrap/integers.rs` independently checks separators and parses digits with `from_str_radix`. `Integer` holds sign, width and source spelling for constants, patterns and inference. A negative signed minimum has one extra unit of magnitude. All domains fit in `i128` for adjacent pattern bounds. The same `Integer` value sets the wrap width of a constant shift. Numeric suffixes belong to the whole literal even in nondecimal bases. `int` remains the unsigned 64-bit type and the type of every shift count. See [runtime operations](library.md#integer-arithmetic).

## Typed instructions

`bootstrap/ir.rs` describes binary operations and writes as an opcode, the operator location, operand locations and type slots. A slot stays valid as inference resolves it. Slot zero is reserved for opaque host values. The seed and `compiler/instructions.rv` select the operand constraints and snapshot policy. `Graph::check_operation` applies the constraints and returns a checked instruction with an output slot. The parser emits plain local stores directly, preserving snapshots of shared values. Keep indexed, borrowed, traced and conditional writes on the full place path. The representation is streamed. Scope exits use the typed cleanup plan. Branch bodies, method calls and foreign code retain their own lowering paths.

`Call` records its result and sends each typed argument to `Graph::argument` in source order. Preserve the formal position for reordered arguments. For ordinary calls, `compiler/invocations.rv` selects plain, scalar, direct or indirect dispatch. A unary conversion in the prelude with known integer input and output can use `Some(From::from(value))` when its entire domain fits. The seed proves this from value ranges. Keep narrow, generic, explicit, shadowed and indirect conversions on their normal paths. Run `python3 tests/invocations.py` and `python3 tests/direct_calls.py`.

Run `python3 tests/instructions.py`, `python3 tests/operator_order.py` and `python3 tests/bit_updates.py` to compare emission, aliasing, evaluation order and failed assignments.

## Compound assignments

Keep `assignment_at` in `compiler/syntax.rv` in sync with the seed, `bit_assignment` in `bootstrap/parser.rs`, formatting and lint. Recognize `>>=` after a writable place. Scanning it as one token would break `list<list<int>>=...`. The scanner sees `<<=` as `<` followed by `<=`. The formatter must preserve the distinct tokens of a spaced `< < =`.

Evaluate indices and the right operand before taking the destination's mutable borrow. `RvAdd`, `RvNumber` and `RvInteger` in `bootstrap/scalar.rs` supply the operand types for assignments whose payload comes from `?`. Run `python3 tests/bit_updates.py` to check signed and unsigned values, shift masking, evaluation order, early return and editor handling across all stages.

## Operator order

The primary parser in `compiler/syntax.rv` returns only a tag for names and numbers. Read the original spelling at the first token in `bootstrap/parser.rs`. The shared parser in `bootstrap/expression_ir.rs` collects typed operands. Decode each operator once with `Instruction::decode` and use its opcode for precedence, checking and rendering. An assignment or a non-operator ends the expression. `compiler/reductions.rv` schedules each pair in dependency order, associating equal levels to the left. Check every operation, including discarded constants, before folding. `compiler/folding.rv` can replace a pair of known unsigned or boolean operands with one value, preserving width and masked shifts. A call, a signed or floating operand, an overflow or an invalid divisor retains its original operation. Parentheses pass a constant only across an exact token range.

`compiler/expressions.rv` emits the surviving instructions iteratively. Leaf slots precede operation slots. A pair uses the same checker and optimizer without allocating a schedule. Keep the opcode in a local for calls to `binary_open`, `binary_middle` and `binary_close`. A simple rebind transfers the output buffer, while passing a projected field can copy the growing string. The seed implements reduction, folding and rendering independently. Run `python3 tests/folding.py`, `python3 tests/operator_order.py` and `python3 tests/binary_expressions.py` for constant and mixed programs, precedence, option presence and long expressions.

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

In `playground/standard.js`, a skipped callback can change the type of
a result. Use available declarations or direct constructors without
invoking the callback. Rewrap an early return from `?` so the enclosing
function can supply its own success type. The interpreter cannot infer
every unexecuted expression. Use `rustv check` for static checks.

Run `make bootstrap-report`, `python3 tests/binary_expressions.py` and
`python3 tests/synchronous.py` with the native SDK libraries installed.
After `make docs`, run `node tests/generic_bounds.cjs` for equality errors,
`?`, callback isolation and JSON output. `tests/docs.py` also compares
`tests/empty_payloads.rv` and the [seat example](../docs/language.md#check-for-an-empty-seat)
with the native compiler.

## Typed host functions

`host fn` is a bodyless top-level declaration. Use the ordinary symbol, signature, bound and call passes. `Libraries::host_declarations` enables it for explicitly embedded targets, fast library checks and type inspection. `Parser::function` emits a crate-private forwarding function so Rust validates even unused host signatures. The synchronous wrapper imports its sibling `host` module. Async consumers bring `host` into scope themselves. Keep multi-source reexports crate-private. Check `tests/host_functions.py` for all three stages and mismatched Rust definitions. Keep `use host;` for open-ended synchronous bindings.

## Libraries and targets

`bootstrap/synchronous.rs` declares RustV sources and host aliases in `embedded_modules!`. Its `supports` predicate drives both import checking and the CLI. `compile_imports` expands actual imports from the embedded RustV sources, including Lantern helpers. Compile each module once even through a self-import, then emit in registry order to keep output deterministic. Native pack restrictions remain in `bootstrap/targets.rs` and compiled WebAssembly imports in `bootstrap/web.rs`.

The [data profile](../docs/portable-sdk.md#precompile-data-libraries) uses
`rustv_modules/portable-data` in the same locked Cargo invocation as the
selected packages. `tools/build_portable_sdk.py` marks each target with
`data-libs`. The portable link step in `bootstrap/compiler.rs` selects
`cfg(rustv_data)` from that target's manifest. Keep the profile opt-in.
Put optional features after `target:` and before `portable`. Release checks
compare everything before `target:` to the exact output of `rustc -vV`.
Run `python3 tests/portable_data.py PATH_TO_KIT` to check the Serde types,
SQLite features, Tokio and tracing together. Drivers supporting explicit
Rust roots link all targets. The direct rustc fallback type checks foreign
targets. Verify the pinned archives and offline dependency resolution with
`python3 tests/vendor_sources.py`.

The standard module registry lives in `bootstrap/compiler.rs`. See `stdlib/modules/`, `core/`, `tools/build_std.py` and the Makefile for implementations and generated RustV modules. Check portable support in `bootstrap/targets.rs`. Preserve the pinned dependency mirror when changing Cargo dependencies.

`tools/extend_portable_sdk.py` builds direct bindings with the target
rlibs already in the kit. Only enable `precompiled-deps` for packages
without a build script or target-specific dependency selection. List
earlier compatible SDK versions explicitly after testing them. The
first binding, `stdlib/packages/gzip`, reuses flate2 from the image
module. On a kit without gzip run
`python3 tests/extend_portable_sdk.py "$SDK"` to check both drivers,
the manifest hashes, an incompatible kit and failed publication.

The browser compiler uses the shared frontend compiled to WebAssembly. The interpreter in `playground/` executes the resulting tokens. A native type check alone cannot verify browser execution. `tools/build_docs.py` assembles `build/site/` and the offline ZIP from the manual, examples, frontend and runtime.

### SQLite packages

Use [sqlite](../stdlib/packages/sqlite/lib.rs) for a bounded read snapshot.
[sqlite_store](../stdlib/packages/sqlite_store/lib.rs) handles creation and
immediate write transactions in a separate package. It reuses the same
bundled engine and scalar formats, checks both file header values under
the writer lock and returns a receipt only after commit. The application
supplies trusted SQL and a private directory. Keep untrusted input in
parameters. See the [guide](../docs/api/sqlite_store.md) for the limits.

Build a portable kit with `--package sqlite --package sqlite_store`.
Run `python3 tests/sqlite_store.py build/rustv0 build/rustv1` and
`python3 tests/sqlite_snapshot.py build/rustv0 build/rustv1` with the
two installed drivers. The store suite independently reads the committed
files and checks rollback, row counts, concurrency and file preservation.
The official 0.0.2 Linux x86-64 kit has the dependencies needed to extend
it offline with both `sqlite_store` and `gzip`. Both drivers passed the
store and snapshot suites in the extended kit. A custom kit built without
`sqlite` can lack the precompiled `rusqlite` dependency.

## Lantern

Both the Makefile and `tools/build_portable_sdk.py` compile the output of
`tools/lantern_interface.py` as a crate root with `--emit=metadata,link`.
When no engine is present, `rustv check` uses the metadata. Only the
isolated runner in `bootstrap/testing.rs` may link the corresponding
`.rlib` to test game logic. It enters a case without calling `main`.
Every unavailable engine call names itself and exits the case, including
calls in spawned tasks. Do not return dummy values or allow the test
library in normal builds. Run `python3 tests/lantern_tests.py` against
a core SDK and `python3 tests/launch.py build/lantern-local` for the engine.

The included helpers refer to that root with `use crate as lantern`.
The equivalent `use super as lantern` failed with E0432 on rustc 1.94
while the release nightly accepted it. Recheck with
`python3 tools/build_portable_sdk.py --output build/check-interface`.

`core/lantern*.rv` and the portable SDK provide Lantern core. `web --playground` embeds the offline browser interpreter. The separate compiled web and native window backends use LanternEngine. See [the engine guide](../docs/lantern.md), `native/` and `tools/build_lantern.py`.

`tools/build_lantern.py` pins the public [GPL-3.0-only engine](https://github.com/ktheindifferent/LanternEngine/commit/5051e48af419e791d4fad81bb6693ecb3589789e). `tests/lantern_build.py` compares the default license with the pinned Git object. Keep overrides with different terms local. `tools/lantern_package.py` records the staged sources and `tools/check_staged_sdk.py` verifies them after extraction.

Set `LANTERN_ENGINE_DIR` to the checkout and run `make sdk-linux-lantern-web` to check the native and WebAssembly targets and package both. The combined archive includes the manual for `play` and `web --playground`. Portable kits use Lantern core and the playground independently. `tools/build_lantern_component.py` stages an optional matching engine and compiled WebAssembly target for each host. `bootstrap/components.rs` authenticates the archive against the installed inventory, then verifies all files before an atomic directory rename. Linux uses RustV-SDL. The macOS and Windows staging step switches the engine to its pinned static upstream SDL source. The web target uses the host SDK’s Rust compiler and rust-lld with a separate wasm32 sysroot.
