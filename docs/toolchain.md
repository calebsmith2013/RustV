# Native toolchain and Rust interoperability

## Check RustV without a Rust compiler

Use `rustv check --fast` for quick feedback while editing. It checks the
selected RustV sources, names, generic bounds, arguments, patterns,
control flow and inferred types. The compiler includes signatures for
standard modules and the [public SDK packages](#precompiled-sdk-packages). It creates no build or temporary files and never invokes
Cargo or rustc.

```sh
rustv check --fast
rustv check --fast src/main.rv src/config.rv
rustv check --fast --lib ./library
rustv check --fast --locked ./app
rustv watch check --fast ./app
```

A single driver can check loose RustV files or discover siblings beside
`main.rv`. For manifest and dependency lock support, keep the SDK's
`rustv-import` tool next to the compiler. Use a full `rustv check`
before building. That adds backend validation of host types, thread
safety, installed packages, target restrictions and remaining type
obligations. Inputs using `use rust`, custom SDK packages outside the
catalog or native Rust source files require the full check. The `--incremental-dir` option controls the native compiler cache.

### Read source diagnostics as JSON

Use `rustv check --fast --json` to check sources in an editor script or a continuous integration job. It accepts the same project, `--lib`, `--workspace`, `--package` and `--locked` options as a fast check. The exit status is 0 for success and 1 for failure. Read one JSON object from standard output on either outcome.

```json
{"format":"rustv-check-v1","ok":true,"diagnostics":[]}
```

When a statement fails to parse, RustV can continue with independent statements or functions in the same check. It retries up to seven times after the first failure. An unbalanced body or broken declaration can still stop the check. An initializer used later in a function may cause RustV to skip the rest of that body to avoid reporting spurious missing names. For a missing semicolon before a statement such as `defer` or `continue`, `rustv fix --dry-run` previews the insertion before any trailing comment. The compiler never builds from recovered input.

A diagnostic includes `severity`, an optional error `code`, `message`, a list of `help` strings and a `location`. When a function call has several invalid arguments, each one gets its own entry. Follow `related` to find other locations such as the function declaration. Workspace errors for a particular member include `package`.

A location has a `path`, one-based `line` and Unicode character `column`, and zero-based UTF-8 byte offsets `start` and `end`. The end is exclusive. The location is `null` for errors that do not belong to a particular source token. The code is `null` for errors without a compiler code. This format covers the RustV source checker. Use the regular full check for backend diagnostics.

### Inspect inferred types

Run `rustv types` to see what the source checker knows about unannotated local variables, callback and loop parameters, and names inside patterns. No entry point, native build or temporary directory is required.

```sh
rustv types
rustv types --locked ./app
rustv types --json src/main.rv src/config.rv
```

The report uses constraints from the entire function. If `let pending = none();` is followed by a comparison with `some(true)`, the checker can report `pending: option<bool>`. It omits incomplete types and explicit annotations. Module names are canonical even when a file uses an alias.

Text output gives the path, line, column, name and type. JSON output has `format` set to `rustv-types-v1` and an array of `bindings`. Each binding contains `path`, `line`, `column`, `name`, `type`, `start` and `end`. Lines and Unicode character columns start at one. The byte offsets start at zero and exclude the end of the identifier. A failed check prints the diagnostic and returns no bindings.

## RustV projects

In 0.0.8, `rustv new garden` creates `RustV.toml` and `main.rv`. Choose `rustv new --lib music` for a library with `lib.rv` or `rustv new --lantern --template garden song` for a game. The commands below use the SDK on PATH. From a checkout, build with `make compiler` and add its `build` directory to PATH.

```sh
rustv new concert
cd concert
rustv sources
rustv fmt --check
rustv check
rustv run
rustv build
```

The executable goes in `.rustv/build/`. Pass `-o FILE` to choose another location. Add a second function in a sibling `.rv` file and call it from `main.rv`. Inside a project, commands can use the current directory. A subdirectory can find its enclosing manifest. From elsewhere, pass the project directory or `RustV.toml` as the input. Use `rustv check --lib` to check a library.

Without an explicit entry, RustV looks for `main.rv`, `src/main.rv`, `lib.rv` or `src/lib.rv`, in that order. It includes ordinary `.rv` files beside the entry, skipping hidden files, symlinks, `*_test.rv` and `*.test.rv`. Run `rustv sources` before sharing a project. An explicit file list such as `rustv check main.rv helpers.rv` continues to mean exactly those files.

Run `rustv test` from the project root, `src/` or `tests/` to use the same package fixtures. The compiler and editor stop searching for a manifest at a Git repository boundary. If a directory inside another package is a separate project, pass it explicitly with `rustv test .` or give it its own `RustV.toml`.

To select sources yourself, edit `RustV.toml`. For example, this package uses an entry point in `src`, one additional source and a local dependency.

```toml
[package]
name = "concert"
version = "0.1.0"
entry = "src/main.rv"
sources = ["src/score.rv"]

[dependencies]
music = { path = "../music" }
```

Paths start at the manifest directory. Listing `sources` switches off sibling discovery. The entry is always included, even with `sources = []`. A dependency points to a local library directory or a single `.rv` file. RustV follows nested dependencies, shares duplicate sources, and reports cycles and conflicting paths. It does not download packages or run build scripts to discover source files. Use [native workspaces](#work-with-several-packages) to run a command across packages.

Keep names from different libraries separate with [local modules](language.md#local-modules).
A dependency key selects files. Import the name declared in those files with
`use local`. For example, when the music library declares `module notes;`,
write `use local notes as tune;` to call `tune.play()`.

### Lock local dependencies

Run `rustv lock` in your project and commit `RustV.lock` alongside
`RustV.toml`. It lists the resolved paths and SHA-256 checksums for the
local libraries, including their manifests, nested sources and files read
by `embed_text` and `embed_bytes`. Your own application code and tests
can change without refreshing the lock.

```sh
rustv lock
rustv lock --check
rustv test --locked
rustv build --locked -O
```

Use `--locked` with a project directory or manifest for `check`, `build`,
`test`, `run`, `watch`, `web`, `preview`, `play` and `package`. It checks the lock
before compiling. Ordinary builds keep using the current local files.
After changing a library, review the changes and run `rustv lock` again
to accept them. A changed path, a new sibling source or different line
endings can change a checksum. Moving the workspace as a whole preserves
the relative paths. The lock tracks local dependencies only. Keep
`Cargo.lock` too when using external Cargo packages.

### Work with several packages

A workspace groups RustV packages for checks, tests and lock updates. Place a `RustV.toml` above the package directories and list them in the order you want to visit them.

```toml
[workspace]
members = ["libraries/units", "libraries/report", "viewer"]
```

Give every member its own `RustV.toml` and a unique package name. For example, `viewer/RustV.toml` can select one of the libraries.

```toml
[package]
name = "viewer"

[dependencies]
report = "../libraries/report"
```

Only declared dependencies contribute source files. If `report` needs `units`, declare `units = "../units"` under `[dependencies]` in `libraries/report/RustV.toml`. Use `rustv tree` in a package to show each dependency name and resolved path. Repeated paths are marked `(*)` and expanded once per package. Use `--json` for a list of packages with a name, path and edges. Each edge has `from`, `alias` and `path`. Paths are relative to the selected package or workspace root.

```sh
rustv tree --workspace
rustv tree --workspace --json
rustv sources --workspace --package viewer
rustv check --fast --workspace
rustv lock --workspace
rustv lock --check --workspace
rustv check --workspace --locked
rustv test --workspace --locked --filter totals
```

With no path, `--workspace` searches upward from your current directory through the nearest Git root. You can also give the workspace directory or its `RustV.toml` explicitly. Add `--package NAME` to select a single member. Ordinary commands in a member directory still operate on that package. A `lib.rv` entry selects library checking automatically under `--workspace`. Pass `--lib` to check custom library entry names.

Each package runs its own tests with its own working directory and fixtures. Test names can repeat across packages. A filter only needs a match in one selected package. A failing package leaves the others free to run. Use `--coverage` for separate reports and choose an individual package directory for `--lcov`.

Commit a `RustV.lock` in each package. RustV prepares every selected lock before replacing any file. Each replacement is atomic. An interruption during publication can leave some packages updated. Run `rustv lock --check --workspace` to verify them all. With `--locked`, all selected locks must pass before the first test runs. The runner checks each lock again before starting its suite.

A workspace manifest contains only `[workspace]` with 1 to 256 member directories. Use relative paths with forward slashes inside the workspace. Keep symlinks, wildcards and parent components out of member paths. The separate [Cargo migration commands](native-projects.md) use `siblings` and `mounts` in their own manifests.

### Start a practice project

With the matching offline manual installed, choose a
[function exercise](playground.md#practice-with-function-checks).
From a checkout, run `make docs` once first.

```sh
rustv new --exercise --list
rustv new --exercise fares tickets
cd tickets
rustv test
```

The first run shows which prices the ferry charges incorrectly. Read
`README.md` for the fare rules and a hint. Edit `fare` in `main.rv` and
run `rustv test` until all seven cases pass. To run the tests on every
save, use `rustv watch test`. Press Ctrl+C to stop.

`rustv run` prints the result for a single passenger. The tests in
`tests/exercise.rv` call the function at each age, including the exact
birthdays when prices change. Each new project starts from the original
lesson. Browser drafts stay in the browser.

### Format a package

Run `rustv fmt` to update the package's source files, sibling `*_test.rv` or `*.test.rv` files, and direct `.rv` files under `tests/`. Local dependencies keep their own formatting. You can also pass one or more source paths.

Use `rustv fmt --check` in CI to list files that need formatting and exit with a failure status without writing. Use `rustv fmt --stdout main.rv` to preview the result for one file. The formatter preserves comments, literal spellings and the file's LF or CRLF convention. It scans the result again before writing to check that the program's tokens are unchanged. Run `rustv check` separately to check syntax and types.

### Generate a project API reference

Run `rustv doc` inside a project to write `.rustv/doc/index.html`. Open the file directly or share it as a single page. Search with `/`, press Enter to follow the first match and clear the filter with Escape. Headings and links work offline with scripting disabled.

```sh
rustv doc
rustv doc --private -o internal.html
rustv doc --json -o api.json
rustv doc --check --json -o api.json
```

Place `//` or `///` comments directly above a module, declaration, method or variant. Wrap a name such as `` `orders.Order` `` in backticks to link to that declaration. HTML in comments appears as text. The page groups signatures by module and shows source locations, record fields, enum payloads and trait implementations.

Follow **Implements** from a record or enum to a trait, or **Implemented by** to go back. An empty `impl` counts even when all methods use defaults. A trait's signature links to its direct [supertraits](language.md#supertraits). **Required by** lists the traits that name it as a parent.

By default the reference includes shared top-level declarations and `pub` items from local modules. The application's `main` function, separate test files and dependency declarations are omitted. Use `--private` to include internal module declarations. Inspect the output before sharing it, especially comments, constant values and default arguments.

A directory or `RustV.toml` selects a project. Use `--locked` to check its dependency lock. You can also pass source files explicitly. Use `--stdout` to print HTML. `--json` prints a `rustv-doc-v1` object with the project name, module descriptions and a list of declarations. Supply `-o FILE` to save either format. `--check` compares the saved file with the current sources without changing anything. It fails for a missing or outdated file. Repeated writes accept a previous RustV reference in the same format.

The JSON entries have optional `implements`, `implemented_by`, `supertraits` and `required_by` arrays. Each contains sorted, qualified declaration names. The arrays list direct links between declarations in this reference. Empty arrays are omitted. Built-in bounds such as `ord` remain in the signature. For a generic implementation, check the `impl` declaration for any additional bounds on its type arguments. The `trait` field on a method identifies its contract.

Use `rustv docs` to search the installed SDK manual.

### Inspect and fix code

```sh
rustv lint
rustv lint --deny-warnings
rustv lint --json src/main.rv src/util.rv
rustv fix --dry-run
rustv fix --check
rustv fix
```

`rustv lint` checks the selected sources and reports unused imports, local bindings, unnecessary `mut` and unused private functions. It also flags statements after an unconditional exit, assignment of a variable to itself, constant conditions and redundant boolean tests. A name beginning with `_` marks an intentionally unused binding. The analysis keeps uncertain uses and never deletes a function. Use `rustv check` for the full native type check.

Warnings include a file, line and column. `--json` returns an array with `path`, one-based `line` and `column`, `code`, `message` and `fixable`. Columns count Unicode characters. Use `--deny-warnings` to make warnings fail the command.

`rustv fix --dry-run` previews verified edits. `--check` also exits unsuccessfully when edits are available. Running `rustv fix` applies those edits. It can insert a missing semicolon before another statement, add a missing standard import, accept a compiler spelling hint for a standard module or operation, remove an unused import or `mut`, prefix an unused local with `_` and simplify conditions such as `if ready == false`. Initializers still run. The command leaves ambiguous cases, self-assignments, unreachable code and constant conditions for review.

A directory includes package sources and tests. Local dependencies are read for checking and left untouched. An explicit source list selects just those files. RustV checks the proposed edits together in memory with the SDK-only compiler before writing any source. Files that require Cargo cannot pass that verification. If verification fails the command leaves the sources unchanged. Review the diff and rerun the tests after applying fixes.

### Run tests and benchmarks

Start with a working example in the installed SDK.

```sh
rustv new --lib counter
cd counter
rustv test --list
rustv test
```

RustV finds top-level functions named `test_*` in the package's sources and test files. Put them beside the entry point in `*_test.rv` or `*.test.rv`, or in direct `.rv` children of `tests/`. Those extra files stay out of a normal application build. Local dependency functions are available to call, but their tests run only in their own package. An explicit list of source paths selects just those files.

Each case takes no parameters. Return `unit`, a boolean, a process status (`int`) or a `result<unit>` or `result<int>`. A failed assertion, `false`, a nonzero status or an error fails the case. RustV compiles one executable and runs each case in a separate process from the package root. A suite does not call the application's `main`. Use `rustv test --filter double` for names containing `double`. See [the test library](api/test.md) for assertions and fixture files.

Add `--with-tests` to `rustv new --lantern` to include sample cases. An SDK with Lantern core can [test a game's rules](lantern-web.md#check-the-harvest-in-pearlight) even when its `main` opens a window. Call your scoring, movement or collision functions directly. A case that calls an engine function fails with the name of the call. Use the [Lantern SDK](lantern.md#build-the-development-sdk) for cases that require native frames or sound.

To practice reading failures, create a library with `rustv new --lib scores`.
In `scores/lib_test.rv`, change the expected value from `42` to `43` and run
`rustv test scores`. Look for the location of the failed assertion.

```text
lib_test.rv:4:5: expected 43, received 42
```

The location can point into a helper in another file. Columns start at
one and count Unicode characters. The `FAILED` line identifies the test
that called the helper. Restore `42` and rerun the test. Set
`RUSTV_RAW_ERRORS=1` to see the original Rust panic for an assertion.

For [parameterized tests and generated inputs](api/test.md#check-rows-of-data), return the result of `test.table`, `test.integers` or `test.property` from a `test_` function. A failed generated case prints its seed, index and trial. Use `test.check` when a failing input has a custom structure and you want to reduce it.

To measure a function, add a `bench_` case to `lib_test.rv`.

```rustv
fn bench_double() -> bool {
    return double(21) == 42;
}
```

Run `rustv test --bench --iterations 1000` for an optimized build. RustV measures the repeated calls inside the process and reports the mean time in nanoseconds. The default is 100 iterations. Keep setup and printing out of the case when comparing timings. Optimizers can simplify constant expressions like the one above.

### Compare benchmarks

```sh
rustv bench --list
rustv bench --iterations 1000 --samples 7 --save before
rustv bench --history
rustv bench --compare before --save after
rustv bench --compare before --filter parse --max-regression 15
```

`rustv bench` finds the same `bench_` functions as `rustv test --bench`. It builds an optimized executable once, starts a fresh process per case and times several batches of calls inside that process. The reported time per iteration is the median batch duration divided by the number of iterations. An even sample count uses the midpoint of the two middle times. The defaults are five samples and 100 iterations per sample. Choose 1 to 101 samples and 1 to 10,000,000 iterations.

Use `--save NAME` to keep raw sample durations in `.rustv/benchmarks/bench-NAME.json` under the package root. With explicit source files the directory is relative to the current working directory. Names use up to 64 ASCII letters, digits, underscores or hyphens and cannot start with a hyphen. Pick a new name for each successful run. An ordinary run saves nothing. `--history` shows each saved run and its per-case medians.

`--compare NAME` reuses the sample and iteration counts and checks the architecture, operating system and selected case names. A positive percentage means slower. For reliable comparisons, use the same machine, power settings and background load. `--max-regression` accepts a nonnegative whole percentage. A case that exceeds the limit fails the command and prevents saving new results. The original report stays intact.

### Measure line coverage

```sh
rustv test --coverage
rustv test --filter parse --coverage
rustv test --lcov coverage.info --min-coverage 80
```

The native test runner shows the number of covered RustV lines in each file, the missed line ranges and the project total. `--lcov` and `--min-coverage` turn coverage on automatically. The minimum is a whole percentage from 0 to 100. RustV checks it against the exact fraction after writing the report. For example, 7 of 11 lines falls short of 64%.

A line counts when a statement or a single-expression callback starts there. A loop executed repeatedly and several statements on one line count once per test. A covered line can still contain an untested branch. Split branches across lines for a clearer report. Declarations, empty bodies, blank lines and comments alone add no lines.

A project measures its own sources. Dedicated test files, inline `test_` and `bench_` functions and local dependencies stay out of the total. For explicit source lists, `*_test.rv` and `*.test.rv` files also stay out. Use `--filter` to measure selected tests. Coverage needs at least one test and one executable source line. It cannot run with `--bench` or `--list`.

LCOV stores absolute source paths and the number of tests that reached each line. A relative report filename resolves from the command's working directory. Use a new file or an existing RustV coverage report. Ordinary assertion failures still produce a report and a failing exit status. If a test exits without returning coverage data, the runner reports incomplete coverage and preserves the previous file.

### Reuse work between edits

For a multi-file RustV project, choose a private directory on a local disk.

```sh
rustv check --incremental-dir .rustv/cache
rustv build --incremental-dir .rustv/cache
```

Both commands resolve the current project, read its local dependencies and
embedded files, and report errors in the original sources on each pass.
The backend can reuse work for unchanged modules. Adding a sibling file
keeps the other modules' names stable. Checks and executable builds have
separate entries. Optimized builds also have their own entries.

Set `RUSTV_INCREMENTAL_DIR` to enable this for builds in your shell.
An explicit flag takes precedence. Plain `rustv check` ignores the variable
to keep editor and command-line checks free of cache writes. Set
`RUSTV_FORCE_REBUILD=1` for a fresh build or delete the cache between
builds to reclaim space. For whole-executable reuse in portable SDKs,
see [the link cache](portable-sdk.md#reuse-unchanged-target-links).

### Watch for changes

Run `rustv watch` to check the project and repeat after a change. Use `rustv watch --lib` for libraries. Choose `rustv watch build`, `rustv watch test` or `rustv watch run` to repeat another command. The watcher waits for each command to finish and picks up edits made while that command was running.

Use `rustv watch check --fast` to keep a RustV checker in memory.
After a successful check, editing a function body checks that function
again and skips unchanged bodies. A change to a top-level function's
signature, visibility or defaults rechecks that function and the functions
that depend on it, including indirect callers. Adding or removing a
function also rechecks references to its name. A name inside a default
argument or an interpolated expression counts as a reference. The same
word in a comment or literal text does not.

The checker follows changes to a constant value or a type alias through
other constants and aliases. For example, changing `WIDTH` in another file
can affect a function returning `Row` when `type Row = array<int, WIDTH>;`.
Unrelated functions can stay cached. Changes that reach a record, trait
or method signature trigger a full check, as do changes to imports or
the file list. Functions that embed files always check their inputs.
A failed edit leaves the last successful snapshot intact. The cache
disappears when you stop watching.
Use `--lib` or `--locked` as needed. The separate `--incremental-dir`
option applies to native checks and builds.

The watcher follows source files, local dependencies, manifests, `RustV.lock`, new sibling files and paths named by `embed_text` and `embed_bytes`. Watching tests also includes test files and literal fixture names. It compares file contents, so touching a source file without editing it skips a rebuild. For assets larger than 128 KiB it uses file size and modification time.

- `rustv watch test --filter parse` runs tests whose names contain `parse`.
- `rustv watch check --locked` verifies the [dependency lock](#lock-local-dependencies) on each pass. After a dependency edit, updating `RustV.lock` triggers another check.
- `rustv watch build --incremental-dir .rustv/cache` lets the compiler reuse intermediate work across edits. This option also works with `check`, `test` and `run`. Choose a writable directory relative to the current directory or use an absolute path. The first pass populates the cache. For one check, use `rustv check --incremental-dir .rustv/cache`. An ordinary `rustv check` leaves the project untouched even when the shell sets `RUSTV_INCREMENTAL_DIR` for builds. Builds with external packages or native library output can skip this cache.

The default interval is 300 ms. Set `--interval` in milliseconds or use `--once` to run one pass and return the command status. Stop watching with Ctrl+C. For Lantern games, [`rustv play --tests`](lantern-web.md#test-movement-while-the-game-runs) shows test results in the browser. You can edit separate tests and their fixtures without restarting the game.

### Editor support

Enable inlay hints in your editor to display [inferred types](#inspect-inferred-types) beside bindings. Hover over a local variable to see its type where available. Hints use the current text of all open project files. While the checker finds an error, the editor suppresses hints for that snapshot.

Start `rustv lsp --stdio` from an editor that supports the Language Server Protocol. Associate `.rv` files with the `rustv` language. The compiler reads local file URIs and UTF-16 positions. Open a project containing `main.rv`, `lib.rv` or `RustV.toml` to navigate between files. Standalone files work too.

Keep the SDK together when configuring the editor. The `rustv-import` executable next to the compiler reads `RustV.toml`. Rename uses the compiler backend to check the edited project. If project symbols are missing or a rename fails, run `rustv doctor --quick` with the same executable your editor uses.

Type a dot after a module name, a record or one of its fields to see available members. Type `::` after an enum name, including an explicit type such as `Status::<int>`, to list its variants. Choosing `trim` after `text.` can add the missing `use std text;` for you. At the start of an argument, completion suggests unused parameter names from the function or method and inserts the colon.

In an annotation, typing a dot after a library name suggests [types](language.md#library-types) with their bounds and default arguments. Hover over a record type to inspect its fields. Hover over a call to see its signature. The compiler includes parameter names, return types and record fields for standard modules, Lantern and SDK packages. Completions and signature help work without a manual. A matching offline manual adds descriptions and playground support information for calls with the same signature. Set `RUSTV_DOCS` to the directory containing its `index.html` to select a manual.

Use **Go to Definition**, **Find All References** and the outline to explore functions, methods, variables, record fields and local modules. For a field, references include labels in record literals and accesses through nested records. The server checks unsaved buffers together, reports source errors and offers quick fixes for suggested spellings and missing standard imports. When a block ends with a discarded value of the expected type, the editor can remove just the trailing semicolon. **Format Document** returns the same edits as `rustv fmt`.

If an operation needs a stronger [generic bound](language.md#generic-constraints), select the operation and open **Quick Fix**. For example, using `x & x` with `T: show + number` offers **Require integer for T**. It changes the declaration to `T: show + integer`. Review callers before accepting this change. Floating-point arguments will no longer be accepted. The command-line fixer leaves these decisions to you.

Use **Go to Symbol in Workspace** to search the project's source files, local libraries, tests and open files. A qualified search such as `deliveries.score` narrows the results to one module.

**Rename Symbol** (F2 in VS Code) updates a declaration and its uses, including named arguments, interpolated expressions and matching trait implementations. The server checks for changes in name resolution and asks the compiler to verify the edited project, including test files. Review the proposed edits in the editor. Other projects that import a public name need a separate update. The entry point, module names, standard APIs and dependencies are outside the rename scope.

While you type, the editor uses the same incremental RustV checks as
`watch check --fast`. Run `rustv check` to include native diagnostics.
SDK imports use the SDK checker. Background checks never run the application
or an external Cargo build. Run `rustv check` explicitly for projects using
`use rust`. In VS Code, **RustV Language Tools** starts the server in trusted
workspaces. Set `rustv.server.path` to the absolute path of a development
compiler if it isn't on PATH. Set `rustv.server.enabled` to false for
highlighting alone.

To make a game in VS Code, open a trusted workspace folder and choose **RustV: New Lantern Game** from the Command Palette. The picker searches the installed compiler's starters. Pick **Pearlight**, enter a new folder name and choose **Play with Tests**. Open `harvest_test.rv` to [try changing the score](lantern-web.md#check-the-harvest-in-pearlight). The command works from an empty folder and leaves existing folders alone.

Other editors can run `rustv new --lantern --list --json`. Each entry in the returned array contains a template `name`, a `title`, a `description`, a `demo` flag and a `tests` array of sample filenames. Pass the name to `--template` with `--with-tests`. Include `--with-demo` when the flag is true to copy the recording.

To run saved code, open a source file in a trusted project and choose **Run RustV Project** in the VS Code editor toolbar. **Run Project Tests** starts `rustv test` from the file's directory. **Play Lantern** and [**Play Lantern with Tests**](lantern-web.md#test-movement-while-the-game-runs) start a live preview. The task terminal prints the address. Disable `rustv.preview.openBrowser` to open the URL yourself or choose a fixed port with `rustv.preview.port`. Press Ctrl+C in the terminal to stop the preview.

## Application builds

`make compiler` builds the Rust seed, the compiler components written in RustV, and the host's standard libraries. Cargo uses the workspace lockfile under `stdlib/`. The Linux build needs GNU Make 4.3+, Git, Python 3.11+, rustc and Cargo from the same toolchain, a C compiler, an archiver, pkg-config, libc, OpenSSL and ALSA development files.

Games can use [Lantern music](lantern-music.md) and the [RustV-SDL audio converter](sdl.md#convert-recorded-audio) directly. The build compiles the synthesizer in [core/sound.rv](../core/sound.rv) for each target and verifies the [SDL implementation](sdl.md#build-from-source) in native Lantern packages.

The [SDK mirror](../stdlib/vendor/README.md) includes every registry dependency selected by the standard library, Rust importer, playground, SDK compatibility tests and pinned LanternEngine revision. The builder checks each source release, keeps simultaneous versions separate and invokes Cargo with `--locked --offline`. Neither `make compiler` nor `make sdk-linux` needs a preloaded Cargo cache. A project choosing `use rust` resolves its own dependencies. The [engine build](lantern.md) also needs a [LanternEngine checkout](https://github.com/ktheindifferent/LanternEngine) and native development files.

Repeated builds can [reuse Cargo’s per-file checksums](../stdlib/vendor/README.md#rechecking-a-build) after matching them against the tracked archive inventory. Every source file and archive is still hashed. Run `python3 tools/vendor_sdk.py --receipts` after changing the set of locked archives to regenerate that inventory offline.

On Debian x86-64 with Bubblewrap, run `python3 tools/check_offline_build.py build/offline-check` to reproduce a clean build from HEAD. The test creates a new source tree, hides the user's home directory and disables the network. After packaging, it builds and executes SDK clients with an empty executable search path. Add `--docs` after preparing the WebAssembly target, or `--lantern-dir "$LANTERN_ENGINE_DIR"` to include the optional engine build.

During SDK construction the builder verifies the `libgit2-sys` source archive against its Cargo.lock SHA-256 and applies RustV's checkout permissions and SSH trust-file patches in a private build directory. Cargo compiles that copy. Checkout operations can use Git-style modes so the kernel applies the user's umask and default ACLs. The SDK's `sources/libgit2-sys-*/` directory includes the original source archive, patches, license and checksums. Application builds use the resulting precompiled library. [Checkout patch](../tools/patches/libgit2-worktree-mode.patch) · [SSH trust-file patch](../tools/patches/libgit2-known-hosts.patch)

`rustv1 build program.rv -o program` emits the application as Rust and invokes rustc. Runtime, Lantern and standard module implementations are already compiled. Programs pay for native code generation, applicable generic instantiations and linking. A standard-only build can run offline with the SDK and matching host Rust toolchain. Playback uses a separate precompiled library so a WAV converter can run without opening a sound device.

`make sdk` writes `build/rustv-sdk.tar.gz`. Extract the archive into one directory and run its `rustv1` there or by absolute path. Keep the archive's directory structure together. `sdk.version` records the exact rustc revision, host and library hashes. Build a new SDK for each supported host/toolchain pair. Compiled applications can be moved independently and use the target's normal system libraries.

Use the [Lantern Web SDK](lantern-web.md) to compile a game to WebAssembly. `rustv1 web` uses the matching target libraries and linker from the installed package.

## Requiring precompiled dependencies

Inside a project, `rustv build --sdk-only -o app` checks the selected
application sources and local dependencies. Separate tests stay out of
the build. Use `rustv sources` to inspect the selection.

Use `rustv1 build --sdk-only main.rv helpers.rv -o app` to keep application
builds on the direct compiler path. A `use rust` import in any source reports
the file, line, column and crate before starting Cargo or writing generated
project files. Standard modules, Lantern, installed `use sdk` packages and
supported `.rs` source translation remain available. A missing SDK package
is still an error. Omit the flag to allow the usual Cargo integration.

The flag controls dependency resolution. The compiler still translates and
compiles application code and links it with the matching SDK. The host SDK
still needs its matching Rust toolchain. Preparing the SDK itself uses Cargo.

## Building from Rust source

For a Rust host that calls RustV from its existing event loop, use [synchronous modules](embedded.md). The host can compile the generated module for its own target. The engine-enabled SDK can also link a native LanternEngine application directly.

Pass a supported `.rs` file to the same build command. The driver runs the adjacent `rustv-import` binary, reads its RustV output, and builds it alongside any `.rv` inputs. A translation error includes the Rust input location and stops the build. Cargo is needed to assemble the importer from source. The installed Linux SDK can translate and build a supported program with an empty executable search path. [Supported syntax and examples](rust-import.md)

## Importing a Cargo dependency

Place a regular Cargo manifest in the RustV source directory or an ancestor. Declare the generated binary target once. Cargo's dependency syntax supports versions, features, local paths and renamed dependencies.

```toml
[package]
name = "my-url-tool"
version = "0.1.0"
edition = "2021"

[[bin]]
name = "rustv_app"
path = ".rustv/main.rs"

[dependencies]
url = "2"
```

```rustv
use rust url;

fn host(text input) -> result<text> {
    let address = rust_result(url.Url.parse(borrow(input)))?;
    if let some(name) = address.host_str() { return ok(owned(name)); }
    return err("URL has no host");
}
```

Use the same build command as for standard-only programs. The compiler emits a call to `url::Url::parse`. Cargo resolves and builds the graph declared by the project's manifest and retains the build products across application edits. Commit the project lockfile. The driver serializes writes to the generated binary source under `.rustv/` and copies a successful executable to the requested output. The SDK version participates in Cargo's freshness checks. Reserve `.rustv/` for generated files.

RustV `int`, `text`, `bytes`, `option<T>` and `result<T,E>` lower to `u64`, `String`, `Arc<[u8]>`, `Option<T>` and `Result<T,E>`. External type paths use dots, e.g. `url.Url`. Rust functions are synchronous unless you explicitly await their returned future with `await_rust(call)`. Use `borrow(value)` for an immediate reference argument, `owned(value)` to copy a borrowed result, and `rust_result(value)` to convert a displayable Rust error to RustV's default text error. Rust checks the generated calls and lifetimes. RustV binding reads have value semantics and generally require cloneable values. A Rust adapter crate can expose macros, callbacks, mutable borrows and generic APIs through ordinary functions. Method-call syntax is available in files with explicit Rust imports.

Run `make check-interop` for an executable test of successful and failed URL parsing. The example is under [examples/rust_url](../examples/rust_url/).

## Precompiled SDK packages

You can check code using the twelve documented SDK packages before
installing them. Run `rustv check --fast` for call and argument checks or
`rustv types` to inspect inferred values. The editor shows which calls need
`await_rust`. Wrap the call first and then apply `?` to propagate errors.

```rustv
use sdk directory_reader as files;

fn main() -> result<unit> {
    let reader = await_rust(files.open(path(".")))?;
    let page = await_rust(files.next(limit: 10, reader: reader))?;
    print(int_text(list_len(page.entries)));
    ok(())
}
```

Here `page` is a `directory_reader.Batch`. The compiler checks
`page.entries` as a `list<directory_reader.Entry>` and checks the labels
`reader` and `limit` in either order. Use `rustv check` with the installed
package before shipping. A fast check cannot tell whether the target SDK
contains the package.

[SQLite snapshots](sqlite.md) provide parameterized, read-only queries on
existing local databases through `use sdk sqlite;`. The SDK builds the
SQLite engine and Rust adapter together.
In RustV 0.0.8, [SQLite transactions](api/sqlite_store.md) add
creation and checked write batches with `use sdk sqlite_store;`.

For a local web viewer, import [loopback HTTP](local-http.md) with `use sdk local_http;`. Choose the package when preparing a [portable SDK](portable-sdk.md). The compiler passes its rlib directly to the matched backend. The Rust type and calling conventions above apply, including `await_rust` for a package function returning a future. A project can combine SDK packages with `use rust` dependencies. A package name must have one resolution method throughout a build. The compiler reports a missing installed package before invoking the backend.

## Bootstrap

The Rust seed emits the scanner, record-layout parser and renderer, binary-expression parser, type parser and function signature parser from `compiler/*.rv`. Stage one runs those components when compiling applications. RustV's binary-expression parser implements precedence and left associativity, including short-circuit expressions. The RustV type parser resolves built-ins, nested collection and result types, and qualified standard, Lantern and Rust crate types to their Rust representations. It reads the shared token list and returns the next token position so malformed types retain their source location.

The [declaration index](../compiler/symbols.rv) locates functions, records, enums and type aliases across source files. It skips function bodies, tracks braces in parameter defaults and records the source range of each enum payload. The compiler and editor share these ranges. The [signature parser](../compiler/types.rv) discovers callback arguments across source files before reading bodies. It records the type and position of each parameter and checks the return type. A partial signature keeps the name positions so an earlier duplicate wins over a later syntax error.

The [type checker](../compiler/inference.rv) follows types through calls, operators and collections. It checks unused functions and code inside branches that never run. The seed compiler, self-hosted compilers and language server use the same embedded standard library signatures. These checks work offline, before the host compiler checks remaining types and bounds.

The [control-flow linter](../compiler/lints.rv) finds suspicious conditions, self-assignments and code following an unconditional exit. The driver uses the editor's binding index to qualify warnings and check proposed changes.

The [format parser](../compiler/formats.rv) validates signs, base prefixes, widths, precision and numeric styles inside interpolated strings. It bounds the parsed numbers while reading the digits, even if a literal contains thousands of zeros.

The [constraint checker](../compiler/constraints.rv) resolves built-in and user-defined generic bounds. It checks that each implementation provides the methods and parameter labels promised by its trait. The seed uses [the same rules](../bootstrap/constraints.rs).

The [syntax parser](../compiler/syntax.rv) identifies statements, recognizes assignments through nested indices and parses binding and return forms. It reads primary expressions such as literals, prefix operations and constructors. Each result carries the first unread token, including on errors. The [pattern parser](../compiler/patterns.rv) reads pattern heads, variant paths and record fields. The driver can then enter a nested scope or read a function's arguments. The seed uses a [Rust implementation](../bootstrap/syntax_seed.rs) of the same interface. Rust still handles local module qualification, nested control flow, scope checks, backend invocation and native type checks.

Run `make bootstrap-report` for a per-component comparison. The command regenerates each component with all three compilers and fails if the output differs. It writes `build/bootstrap-progress.json` with source and output SHA-256 hashes, counts of declared functions, source lines excluding comments and blanks, and generated byte counts. These measurements describe the compiler components written in RustV. Full self-hosting also requires the remaining parser, semantic checks, emitter and driver.

`make check-bootstrap` runs this comparison, checks type spellings, [function signatures](../tests/signatures.py) and diagnostic positions across all three compilers, and executes word count through the second compiler. Keep the Rust seed as a reproducible starting point and run the same language and diagnostic fixtures at each migration.

### Where diagnostics come from

Start at the first RustV source location in an error. A message such as
`app.rv:4:12: unknown field hits in Row` points at the use of `Row`.
Its declaration may be in a different file. Compare the field names first,
then check whether a pattern should end in `..`.

| Check | What the compiler knows |
| --- | --- |
| [Scanning](../compiler/scanner.rv) and [literal decoding](../bootstrap/literals.rs) | The original token position, valid escape sequences and the precision of a decimal literal. |
| [Type syntax](../compiler/types.rv) | The end of a type, including nested angle brackets. In `let ids: set<int>=set<int>();` the first `>` closes the type. In `n >= 2` the same characters form a comparison. |
| [Pattern coverage](../bootstrap/patterns.rs) | Which unguarded alternatives already cover a value. For example, `0..5` and `5..10` together make a later `3..7` unreachable. |
| [Declarations](../bootstrap/declarations.rs) | The functions, record fields and enum variants declared across the input files. This check runs after parsing, so a caller can appear before the function it calls. |

The playground runs these checks on the editor source before execution.
The native backend also checks the types of expressions, callback return
values and combinations of fields in a match. Use `rustv1 build` for
the final check of a native application.

To trace a complete example, compare the [station report](../examples/station_report.rv)
with its [ordered set operations](../bootstrap/sets.rs) and
[sequence callbacks](../stdlib/modules/seq.rs). From the repository root,
run the following commands to inspect its generated Rust.

```sh
make compiler
build/rustv1 emit-module examples/station_report.rv -o build/station_report.rs
```

### Check source compatibility

Use an installed compiler from a previous release to find the files that
release could translate on their own. Run the comparison from a Git
checkout with the corresponding tag available locally.

```sh
make build/rustv2
python3 tools/check_compatibility.py --revision v0.0.4 \
  --reference previous/build/rustv1 --lint
```

The command extracts the selected revision into a temporary directory.
It checks the reference version and runs `emit-module` on each RustV
source. Every input accepted by the reference must still translate in
all three current stages. The current stages must agree byte for byte.
Generated code may change between releases.

The optional `--lint` compares diagnostics and exit codes across the
current stages. A file that depends on types in another file can emit a
module yet fail lint on its own. `build/source-compatibility.json` lists
those files separately from inputs the reference skipped. Use the
project tests to check linking and runtime behavior.

## Compile speed

`make bench` times seven native builds per workload after a warm-up, then runs 2,000 sleeping children alongside a busy child. On Linux it samples process threads and resident memory. Run it after the SDK build on an otherwise idle machine. Measure cold SDK installation, first external Cargo build, source-only rebuild and warm native compilation separately. The V comparison in the initial study used V 0.5.3's default backend. Equivalent applications and matching cache conditions are needed for comparisons.

`make bench-frontend` measures translation alone. To compare another version,
give the tool its compiler executable and a directory of RustV compiler
sources both versions understand. Use matching build profiles.

```sh
python3 tools/bench_frontend.py --repetitions 15 \
  --reference previous/build/rustv1 \
  --compiler-sources previous/compiler build/rustv1
```

To isolate startup, run `python3 tools/bench_frontend.py --startup --repetitions 50 build/rustv1`. Each measurement starts a new `check --fast` process on a small program. The five inputs exercise a prelude call, a library call, a generic callback, a named argument and a record field. Both drivers in a comparison need to support `check --fast`. The report includes timings and input hashes. This mode generates no Rust code.

Pass `--links 4000` to add a type inference workload. It links 4,000 option
variables before assigning a concrete value. Checking that value must
resolve the whole group. The other workloads cover the compiler sources,
generic signatures and comparisons.

The tool warms each driver on every workload. Each round measures every
workload, rotating which program runs first and which driver starts each
pair. This spreads changes in machine load across the suite. The tool checks
that the current stages produce identical Rust and checks the previous
version separately.
`build/bench-frontend.json` includes input hashes, generated size, clone and
pin counts, and median elapsed time for each workload. On systems with
child process accounting it includes CPU time as well. To compare short
runs with an older compiler, run both drivers with the current tool.
Earlier versions could include an extra polling delay on Unix. Positive reductions
mean the new driver took less time. Totals add the workload medians. They
exclude the Rust backend and linker.

### Profile translation

Run the profiler with Valgrind installed. Supply a previous driver and a shared set of compiler sources to compare versions. This command profiles the same four workloads as `bench_frontend.py --links 4000`.

```sh
python3 tools/profile_frontend.py --reference previous/build/rustv1 \
  --compiler-sources previous/compiler --keep build/heap build/rustv1
```

Read `build/profile-frontend.json` for total allocation counts, bytes allocated over the whole process and live bytes at the global heap peak. The detailed reports in `build/heap` identify allocation sites. Run the timing benchmark separately to avoid the cost of instrumentation.

On Linux, add `--instructions 5` to collect the median of five hardware instruction counts per workload with `perf`. Each measurement needs one unscaled count of user instructions covering the whole run. Use `--no-heap` with that option to skip Valgrind and omit `--keep`. The timing and profiling tools require fresh output in each round. Each translation must match the same compiler’s warmup byte for byte. Different compilers can emit different code.

To compare repeated translations, save each timing run with a distinct
`--output` name. Use the same `--reference`, inputs and repetition count
each time. The following command also reads a profile of those inputs.

```sh
python3 tools/compare_frontend.py build/round-*.json --profile build/profile-frontend.json
```

The report checks input and translation hashes before showing the range
for each workload and the median reduction across runs. It keeps peak
memory separate for each process. Omit `--profile` for timing alone.
Add `--edits build/edits.jsonl` to summarize output saved from
`python3 tools/bench_edits.py --json build/rustv1`. The editor section
reports initial opens separately from edits and groups measurements by
compiler, project size and checking mode.

### Replay editor changes

Use a saved request stream to measure the incremental checker with a profiler.
Each request carries the full project in memory. Generate the stream once,
then feed the same bytes to each driver. This example opens a 12-file
project and changes a constant 70 times.

```sh
python3 tools/bench_edits.py --emit-stream constant --rounds 70 > build/edits.stream
build/rustv1 lsp --check-stream < build/edits.stream > build/edits.reply
```

Choose `edit` for a function body, `signature` for a new function,
`constant` for an array length or `alias` for its element type.
Use `--rounds 0` for the initial check alone. Use `--files 1 --functions 176`
to put all 176 helpers and the entry point in a single file.

The reply contains one framed JSON record per request. Check for empty
`errors` and `diagnostics` and inspect the number of `reused` functions.
On Linux you can prefix the compiler command with `perf stat -e instructions:u`
or `valgrind --tool=dhat`. For end-to-end edit latency, run
`python3 tools/bench_edits.py build/rustv1` to include the editor queue,
index and transport.

### Startup for short commands

A standalone native program can run on the calling thread if all its source
files are RustV, it uses no `spawn` and it imports only
[modules available to synchronous hosts](cli.md#list-available-imports).
It can still suspend. Timers use the runtime and blocking operations can
start a worker when needed. In this mode `print` and `stderr` write directly.
The compiler makes the choice for the whole program. A child task in
another file, a `std task` import, Lantern or a host integration keeps
the shared scheduler.

Run `make bench-startup` to time short commands in fresh processes. The
four cases read an empty argument list, print a line, print 200 lines or
wait for a 5 ms timer and print a message. Each launch checks the complete
output. For a paired comparison with another SDK, run
`python3 tools/bench_native.py --startup --reference previous/build/rustv1`.
The default report in `build/bench-startup.json` records 24 rounds per
case. Wall time includes the timer delay. Process CPU time, when available,
counts the work done by the program and its runtime.

### Native execution speed

Run `make bench-native` with rustc and a GCC-compatible C compiler on PATH.
It builds the same five workloads in RustV, Rust and C at optimization
level 3. The arithmetic loop and a call to a helper compute the same result.
The `indexed` loop sums integers at random positions. Two more loops read
records that contain a number and its decimal spelling. The `records` loop
binds each selected record to a local and adds its number and text length.
The `fields` loop reads the number directly and adds one if the spelling
starts with 1. C allocates its arrays at their final size. All inputs keep
the unsigned sums within 64 bits.

The harness checks short runs against Python, warms each executable, rotates
their order and verifies every checksum. Each measurement includes process
startup, table construction and printing the answer. Build time is separate.
`build/bench-native.json` records the flags, compiler versions, input hashes,
binary sizes, wall time and, where available, child CPU time. These five
workloads measure specific operations. An application with I/O or scheduling
needs its own measurements.

To compare another RustV driver with its adjacent SDK, run

```sh
python3 tools/bench_native.py --reference previous/build/rustv1 --rounds 12
```

With `--reference`, the last columns compare RustV drivers in each round.
Positive percentages mean less time with the current compiler. The report
uses the median of the individual reductions, so a change in machine load
between rounds has less influence. `faster` counts the pairs where the
current driver’s program took less time. The JSON includes both quartiles
for each metric. A pair with a zero timer reading is excluded. Inspect the
raw samples and repeat on an idle host before drawing wider conclusions.

On Linux with access to hardware counters, run

```sh
python3 tools/bench_native.py --instructions --rounds 5
```

This counts user-space instructions for each program with
`perf stat -e instructions:u`. It checks the same answers and writes
`build/bench-native-instructions.json`. The counter has to run for the
whole sample. A missing, partial or ambiguous count stops the run. This
mode also works with `--startup`, `--updates` and `--reference`. With a
reference, `fewer` counts the rounds in which the current program executed
fewer instructions. Use a separate timed run for latency. A cache miss
and an arithmetic operation can take very different amounts of time.

### Measure heap use in native programs

With Valgrind on your path, run

```sh
python3 tools/bench_native.py --heap --updates --count 1024 --seed 73 --keep build/updates-heap
```

Read `build/bench-updates-heap.json` for the number of allocations, total
bytes allocated and live bytes at the global heap peak. These counts
include startup. The peak excludes the stack and executable code.
`--keep` saves a DHAT report for each measured process so you can
inspect individual allocation sites.

Run with `--startup` for short programs or omit both workload flags to
compare RustV, Rust and C. The default is one measured round after a
warmup. Use `--rounds` for more samples. Each answer must match the
unprofiled run. With `--reference`, a zero allocation count is a valid
measurement. A percentage change needs a nonzero reference value.
Measure time and instructions in separate runs.

### Accumulating a list or text

Run `make bench-updates` to compare direct `push`, updates through a helper
or a callback, [queues](api/collections.md) and text appends. The `forward`
and `forward_text` cases add a second helper between the caller and the
update. The `deque` case appends each number at the back. The `priority`
case distributes the same numbers among 31 priorities.
To measure the same source with an earlier RustV compiler, run

```sh
python3 tools/bench_native.py --updates --reference previous/build/rustv1 --count 24000 --seed 73
```

Each result is checked against the sum of the input sequence or the expected
byte length. The default report is `build/bench-updates.json`. The workload
includes program startup. Use modest counts when comparing against versions
that copy the entire list on each call.

When a function ends with `push(rows, item);` followed by `rows`, the
compiler can move `item` into the list. In a loop it checks that the item
belongs to the current iteration. You can keep using ordinary assignments
and retain earlier versions when you need them.

With `rows = append(rows, item);`, RustV can transfer the old value to
`append` when no other argument needs it. An earlier `let saved = rows;`
still keeps its snapshot. Editing that shared list copies its contents once
so `saved` stays intact. A call such as `rows = append(rows, list_len(rows));`
keeps both reads because the second argument also uses `rows`.

A helper that ends in `append(rows, item)` can pass `rows` on without
making another snapshot. This also works with explicit returns and nested
constructors. For `return (name, name);`, the first slot gets a copy and
the second takes the original. Reusable closures and expressions that can
exit partway through a call keep their snapshots.

### Local Linux measurements

On the x86-64 Linux development host with rustc 1.99.0-nightly (8ab9fdff5), application build times included emitting Rust, compiling and linking the executable. Both columns use warm filesystem caches and an already-built compiler.

| Program | Earlier compiler | Precompiled SDK |
| --- | ---: | ---: |
| Hello world | 338 ms | 68 ms |
| Tasks | 346 ms | 104 ms |
| Word count | 421 ms | 134 ms |
| Lantern geometry | 456 ms | 103 ms |

V 0.5.3 built the equivalent hello-world executable in 119 ms on this host during the baseline study. The scheduler benchmark completed in 505 ms with a sampled peak of 10 threads and 4,220 KiB RSS. Its 100 ms timer woke after 101 ms.

For the external URL example, one run with cached crate downloads took 15.06 s with an empty Cargo target directory, 92 ms with no edit, 200 ms after an application edit, and 7.75 s after enabling the dependency's serde feature. These figures are local measurements. The lockfile, dependency features, linker, host load and Cargo cache all affect results.

`emit-module` translates one or more RustV sources into an asynchronous module for inclusion in a Rust crate. Each file declares its own imports. The files can call one another's functions. For example, run `build/rustv1 emit-module native/lantern/*.rv -o build/lantern_api.rs` to translate the Lantern helpers.

The host module brings `rustv_std::prelude::*` into scope and provides the selected standard modules under `rustv_modules`. For `use lantern;` it also supplies the `lantern` name. [The native host](../native/lantern.rs) uses its own engine bindings. The playable documentation loads the same [RustV source](../native/lantern/controls.rv) in its interpreter. The bootstrap check compares the generated helpers across compiler stages.

## Multi-file applications and the Linux SDK

Use `rustv1 build -O main.rv -o app` or `build --optimize` to optimize
the application. The option belongs immediately after `build`. The backend
keeps integer overflow checks enabled in both modes. Optimization takes
longer to compile and helps with compute-heavy loops such as formatting
binary data. In 0.0.8, optimized SDK applications also drop debug sections
and retain function symbols for backtraces. Use the default build for
debugging. The precompiled SDK stays unchanged. A packaged compiler
tracks the selected mode in the executable's build receipt.

Pass all source paths in one invocation. Each file declares its own imports. Functions and records share an application namespace. The compiler emits each input file as a Rust module with explicit exports so the backend can partition code generation at file boundaries. Filenames determine module order, with the supplied path breaking ties. Reordering the same inputs preserves the module numbers that enter the executable. When the matched Rust backend supports parallel frontend queries, multi-file builds use up to eight available workers. Single-file builds retain the backend default. A direct Rust import selects Cargo for the whole application and the driver locates the manifest from the first source path on the command line.

```sh
build/rustv1 build main.rv helpers.rv -o build/app
```

On x86-64 Debian GNU/Linux, `make sdk-linux` creates `build/rustv-linux-sdk.tar.gz` with a static RustV driver, the matching Rust backend and LLD, GNU startup objects, the dynamic loader, native libraries and public Mozilla trust anchors. Extract it into an installation directory before building standard-only applications. Each resulting executable refers to that installation's absolute loader and library paths. Rebuild applications after moving the SDK. The kernel must support x86-64 Linux. DNS, networking, user configuration and credentials still come from the execution environment.

For a staged installation, set `RUSTV_RUNTIME_SDK=/opt/rustv` when compiling with the bundled backend. The compiler reads build inputs from its current installation and records the specified absolute path for the runtime loader, libraries, CA bundle and SDK assets. Install the matching SDK at that path on the target. Several applications can share it. The regression test builds the same sources using two different SDK mount points for one deployment path, compares the executable bytes, and runs the result.

On a repeated default Linux SDK build the driver checks the source paths and contents, output path, build environment and installed compiler and library file identities. It skips rustc and the linker when these inputs match and the executable's contents and permissions verify against a SHA-256 receipt. The driver stores the receipt in a Linux user extended attribute on the executable. It publishes a completed build and its receipt together. Copying the executable without extended attributes or using a filesystem without user extended attributes causes a rebuild. The executable runs either way.

Set `RUSTV_FORCE_REBUILD=1` to run the backend again and see its diagnostics. Direct Cargo imports, explicit Rust incremental builds and compiler or dynamic-loader overrides keep their existing build paths. [Driver regression tests](../tests/build_reuse.py)

A bundled build that imports Parquet links to `librustv_sdk.so` and Rust's shared standard library. Programs using smaller subsets can link SDK code from precompiled static libraries. The compiler and document converters stay in the SDK installation. A Linux executable built with the bundled backend still references the SDK loader even if its application code uses only the core library.

`make sdk-linux-full` includes the private Linux filesystem for sandboxed document conversion in `build/rustv-linux-full-sdk.tar.gz`. The packaging host needs Docker Buildx and access to Debian packages. Installed applications invoke the included Bubblewrap, resource limiter and converters directly. The full SDK also includes Git, Git LFS, a shell for configured token commands, Qt, a private TigerVNC display server and a private D-Bus daemon for desktop tray sessions. Document conversion requires kernel support for unprivileged user namespaces. The image's Debian package/version inventory is under `engines/usr/share/rustv-engine-packages.tsv` for the document layer and `engines/usr/share/rustv-runtime-packages.tsv` for the full environment.

### Component sources

Linux releases include source archives for the bundled Rust compiler and LLVM, the SDK’s locked Cargo dependencies, and the Debian source packages corresponding to its native libraries and Linux engines. The release’s `SOURCE-MANIFEST.json` records source versions, archive names, upstream locations and SHA-256 digests. Source files from RustV itself, including the build scripts and libgit2 patch, are in the version tag. Component notices are under `licenses/`, `backend/licenses/rust/` and `engines/usr/share/doc/` in the SDK.

Download all numbered third-party source parts from the same release. From the directory containing them, run:

```sh
mkdir upstream-sources
cat rustv-0.0.8-third-party-sources.tar.part-* | tar -x -C upstream-sources
```

To regenerate the source mirror, use the packaged SDK or its archive. The inventory reads installed Debian source metadata and resolves historical versions through the Debian snapshot archive. The mirror verifies every file against the manifest before writing the numbered assets.

```sh
python3 tools/release_sources.py inventory /path/to/full-sdk SOURCE-MANIFEST.json
python3 tools/release_sources.py mirror SOURCE-MANIFEST.json ./source-cache ./release-assets
```

Run `make check-sdk-linux-full` to unpack and test the release archive, including the Rust importer, virtual desktop, timer, vault, Git LFS and document engines. The standalone desktop fixture uses a host `gdbus` client to check the SDK’s StatusNotifierItem interface. The SSH fixture uses Paramiko, Git, Git LFS and OpenSSH tools on the test host. The Linux SDK tests use Bubblewrap to run an application build with an empty executable search path.

To measure [incremental compilation](#reuse-work-between-edits), compare a first build with a second build after editing a single input file. Use the same output path for both.
