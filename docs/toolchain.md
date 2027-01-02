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
`main.rv`. The self-hosted compiler reads manifests and checks dependency
locks directly. Keep `rustv-import` next to the seed compiler for those
operations. Use a full `rustv check`
before building. The source checker verifies method calls, specialized
implementations and [captured RustV values](language.md#generic-constraints).
The backend validates host types, the full future across suspension
points, installed packages and target restrictions. Inputs using `use rust`, custom SDK packages outside the
catalog or native Rust source files require the full check. The `--incremental-dir` option controls the native compiler cache.

A library that declares `host fn` can pass its source check before a
host exists. A successful check prints a note to compile the host.
The JSON response includes `"requires":["host"]` and editor hover
shows the same reminder. RustV has checked callers against the
declaration. Only the host build can verify that its definition agrees.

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

### Explore a library in the native console

Run `rustv console` for a scratch session or `rustv console weather` to
load a local RustV library. Use `rustv console --locked weather` to check
its lockfile first. The console imports the library's public modules and
keeps its own lock on the selected sources. Restart after changing the
library. The session never changes the project's lock.

For example, create `weather` with `rustv new --lib weather` and put
the following in a new file named `weather/station.rv`.

```rustv
module station;

pub fn valid(int humidity) -> bool { humidity <= 100 }
```

Start `rustv console weather` and enter these commands one line at a time.

```text
:sig station.valid
:run let reading = 73
:type station.valid(reading)
:run station.valid("wet")
:run station.valid(reading)
:save lake
:reset
:quit
```

The first call with text reports a type error. The next call prints
`bool = true`. Run `rustv test weather` to check the assertion in
`weather/lake_test.rv`. The saved test includes the input value and calls
`station.valid` again. It needs the library and no console history.

| Command | Behavior |
| --- | --- |
| `:sig NAME` | Look up a public library declaration or an SDK call such as `text.lower`. |
| `:use MODULE` | Import a standard module for this session, for example `:use text`. |
| `:type EXPR` | Infer the type without running the expression. |
| `:run EXPR` | Compile and execute one native expression. Use `:run let NAME = EXPR` to keep its value. |
| `:bindings` | Show stored values and inferred types. |
| `:save NAME` | Write the last successful expression as an assertion in a new `NAME_test.rv` beside the library entry, or in the working directory for a scratch session. |
| `:reset` | Clear stored values, standard imports and the last experiment. Keep the library loaded. |
| `:help` and `:quit` | List commands or leave the session. End of input also closes it. |

Only `:run` executes your expression. Use trusted code. It runs with
your permissions in the current working directory. The child receives
no terminal input. Its output appears when it exits. Failed evaluations
keep earlier bindings and the previous successful experiment. External
changes such as a file write survive errors and resets.

Each successful binding holds a snapshot. Reusing it skips the original
expression, including any file reads or writes. Rebind with
`:run let reading = reading + 1`. Values must round-trip through
[typed JSON](api/json.md#encode-typed-records) in at most 1 MiB. Use
`:type` for function values, live handles and ambiguous optional values
such as `option<option<int>>`. Review the saved source before sharing it.
It contains the referenced inputs, and running the test repeats the last
expression's effects.

## Check a target before building

Use `--for` to check imports, individual calls and language features. The
compiler reports a source location and an alternative when a target lacks
an operation. The check reads RustV sources without invoking the backend.
Use `--json` with the same command for structured diagnostics.

```sh
rustv check --fast --for portable ./app
rustv check --fast --for installed ./app
rustv check --fast --for web --json ./app
rustv capabilities url.ip
rustv capabilities --json fixed-arrays
```

| Profile | What it checks |
| --- | --- |
| `installed` | This driver's SDK profile, installed packages and native Lantern engine |
| `full` | Full native SDK with the Lantern component |
| `portable` | Base portable SDK with graphics and without optional components |
| `sync` | Synchronous host imports and calls for `emit-sync` |
| `web` | Compiled WebAssembly calls, including the in-memory CSV operations |
| `playground` | The interpreter's calls and syntax, including fixed arrays |

For example, `url.ip` works on all five profiles. Use the full or portable
native SDK for `url.parse`. Use `rustv capabilities --json` for the complete
list. The `targets` field names compatible profiles, `requires` identifies
additional components and `installed` reports support in this installation.
A normal `check --fast` without a profile remains usable with a standalone
compiler. A target check does not link the application, verify a custom
Rust host or run the playground's resource limits.

In the VS Code extension set `rustv.server.target` to a profile to check
unsaved edits. Clear the setting to resume target-independent checking.
Other clients can start `rustv lsp --stdio --for playground`. Hover over
a library call for its targets, even when the manual is unavailable.

## RustV projects

`rustv new garden` creates `RustV.toml` and `main.rv`. Choose `rustv new --lib music` for a library with `lib.rv` or `rustv new --lantern --template garden song` for a game. The commands below use the SDK on PATH. From a checkout, build with `make compiler` and add its `build` directory to PATH.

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

Paths start at the manifest directory. Listing `sources` switches off sibling discovery. The entry is always included, even with `sources = []`. A dependency points to a local library directory or a single `.rv` file. RustV follows nested dependencies, shares duplicate sources, and reports dependency cycles. It does not download packages or run build scripts to discover source files. Use [native workspaces](#work-with-several-packages) to run a command across packages.

Keep names from different libraries separate with [local modules](language.md#local-modules).
When the music library declares `module notes;`, write
`use local music.notes as tune;` to call `tune.play()`. The shorter
`use local notes as tune;` works for a unique module. Each package
chooses its own dependency keys. See [package imports](language.md#import-a-module-from-a-dependency)
for resolving two libraries with the same module and type names.

### Start an application offline

A 0.1.0 development compiler carries seven example programs and their
guides. Each command creates a directory with `RustV.toml`, a local
`.gitignore`, `README.md` and an editable `main.rv`. Start with an empty
directory. You can create projects without a network connection or a
copy of the manual. Install the matching SDK to build and run them.

| Make a project | First step inside it | What you can edit |
| --- | --- | --- |
| `rustv new --web harbor` | `rustv run` | A live [HTTP dashboard](web-forms.md) with a resumable stream |
| `rustv new --ui visitors` | `rustv run` with Lantern | Fields, colors and scaling in a desktop visitor desk |
| `rustv new --ai marks` | `rustv run -- marks.model` | Training, saving and evaluating a [neural network](learning.md) |
| `rustv new --sqlite stock` | `rustv run -- stock.db init` | A transactional inventory and its audit history |
| `rustv new --iot meter` | `rustv run` | [Modbus](api/modbus.md) registers and a simulated station |
| `rustv new --os boot` | `rustv-os main.rv -o BOOTX64.EFI` | An [x86-64 UEFI boot report](kernels.md) |
| `rustv new --arduino light` | `rustv-arduino uno main.rv blink.hex` | An [Uno blink program](boards.md) |

Run `rustv test` in any of the first five projects. For Harbor, open
the printed loopback address in two tabs. Pause one feed, wait for several
readings and resume it. To design a form with a visual editor instead,
see [Form Studio](#build-a-form-visually).

![Night Pass with a live ticket preview, visitor form and display controls](assets/night-pass.png)

The last two projects use dedicated SDK commands to produce images.
Building an image does not write it to a physical device.

### Configure project settings

From a project root or its `src` directory, open `rustv env`. Use **Ctrl+N** for a new name, **Enter** to replace the selected value, **Ctrl+K** to remove it, **Ctrl+O** to write and **Ctrl+X** to exit. Use the arrow keys to navigate. **Ctrl+U** clears the active field and **Ctrl+C** cancels it. Value fields start empty and display a mask. Pressing Enter with an empty field stores an empty value.

The full-screen editor uses [`terminal.with_screen`](api/terminal.md#read-individual-keys-in-the-alternate-screen) on Linux, macOS and Windows consoles with virtual terminal support. The SDK saves the terminal modes and restores them when you leave. Use `rustv env --line` for a prompt with `list`, `set NAME`, `unset NAME`, `save` and `quit`. Other terminals use this mode automatically. Pass `--project DIRECTORY` to select a different RustV project root.

```sh
rustv env --set DATABASE_URL
rustv env --list
rustv env --check
rustv env --example > .env.example
rustv env --unset OLD_NAME
```

`--set` reads one line from standard input, hiding interactive input. Keep values out of command arguments and shell history. `--list` prints names only. `--check` requires an existing, valid file. Redirection replaces a template, so review the destination first. The editor retains comments in `.env` and excludes comments and values from the template. Read [the file format](api/dotenv.md) for limits and quoting.

New projects include Git exclusions for `.env` and `.env.*` with an exception for `.env.example`. Existing projects receive the rules on save. Inside a Git worktree, the editor needs Git to verify that `.env` is untracked and ignored. It refuses symlinks, special files and changes detected since opening the file. On Unix, a saved file has owner-only read and write access. Git exclusions cannot remove previously committed secrets from history. Rotate exposed credentials.

Applications opt in with `use std dotenv;`, `dotenv.load(path(".env"))?` and `dotenv.lookup(settings, "DATABASE_URL")`. The compiler never sources the file and the editor never executes values. Keep credentials in server-side applications and out of browser bundles.

### Manage project migrations

Generate native RustV changes with `rustv db new create_users email:string:unique`. Run `rustv db check` to validate them offline. Set `DB_ADAPTER` and the connection settings, then use `rustv db migrate --dry-run` to preview and `rustv db migrate` to apply. See [project database migrations](databases.md#migrate-a-project-database) for status, rollback and server settings.

### Connect a local assistant

Configure a client that supports the Model Context Protocol over standard input and output. Point `--project` at the root containing `RustV.toml`, `main.rv` or `lib.rv`. With no explicit selection, the command uses the current RustV project when available. Use `--no-project` to offer only language and SDK help.

Linux kits with Studio include a prebuilt RustV MCP helper to reduce startup time. Keep `rustv-mcp` and `rustv-mcp.sha256` beside the compiler when moving the kit. Always start the server with `rustv mcp` so the compiler supplies the catalog and the selected project scope. Kits without a matching helper build it from the embedded RustV source on demand.

```json
{
  "mcpServers": {
    "rustv": {
      "command": "rustv",
      "args": ["mcp", "--stdio", "--project", "./demo"]
    }
  }
}
```

| Tool | What the assistant can request |
| --- | --- |
| `rustv_syntax` | Select `topic` from `basics`, `errors`, `projects`, `environment`, `testing`, `web` or `collections` for an explanation and example. |
| `rustv_api` | Find calls and types in the installed SDK. Check target availability with `rustv capabilities`. |
| `project_environment` | Compare names in `.env` and `.env.example` and report `set`, `empty` or `missing`. Available only with a project. |

Choose one search mode per `rustv_api` call.

| Arguments | Result |
| --- | --- |
| `{"names":["http.Request","webapp.query","http.html_reply"]}` | Check up to eight exact names together. Each distinct name appears once in `matches` or `missing` in request order. Pass `names` alone. |
| `{"query":"webapp query"}` | Find calls and types containing all one to six terms, ignoring ASCII case. Exact spelling ranks first. The default page has eight rows. |
| `{"prefix":"webapp."}` | List calls starting with this case-sensitive prefix. The default page has 32 rows. |

Both `names` and `query` return a signature, an `importLine` and a list of public `fields` for each match. For an SDK enum such as `webapp.Status`, the signature lists its fieldless variants in declaration order. An optional `example` shows how to match them using `webapp.Status::Found { … }`. Use the alias in place of `webapp` when the module has an alias. When a module or operation is unavailable in the installed SDK, `unavailable` carries the compiler’s explanation. An omitted warning means the compiler found no target restriction for that name. An empty import means the name needs no import. Use `prefix` for the original name and signature format. The settings tool also accepts `prefix` with 32 rows by default.

For paged results, set `limit` between 1 and 64 and use `nextOffset` as the next `offset` until it is null. Clients can also read `rustv://language/quickstart` and, with a project, the first 64 names from `rustv://project/environment`.

The server provides names and presence metadata. It never supplies credential values, comments or inherited environment variables. It accepts no arbitrary file paths, commands or writes. Names can reveal which services a project uses. Use `--no-project` if you prefer to keep even those details local. Configure actual values yourself through `rustv env`.

### Lock local dependencies

Run `rustv lock` in your project and commit `RustV.lock` alongside
`RustV.toml`. It lists the resolved paths and SHA-256 checksums for the
local libraries, including their manifests, nested sources, declared assets,
license files and files read by `embed_text` and `embed_bytes`. Your own application code and tests
can change without refreshing the lock. The standalone SDK can create
and verify this same lock without `rustv-import`.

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

### Share a library offline

You can export, verify and import libraries with the standalone SDK.
When you use `--replace`, the compiler updates the existing dependency
path and preserves the surrounding comments and table layout.

A RustV library ZIP carries source for one version of a package and all its
local dependencies. Give your library a version in `RustV.toml`. For
example, a weather library with its entry point at `src/lib.rv` can use

```toml
[package]
name = "weather"
version = "1.2.0"
entry = "src/lib.rv"
assets = ["data/regions.csv"]
licenses = ["legal/terms.txt"]
```

The two lists are optional. Each path names a regular file inside the package.
RustV also collects files used by `embed_text` and `embed_bytes` and common
license and notice files at the top of each library. Check the ZIP contents
and permissions before sharing it. Separate test files and unselected
sources stay out. An application entry point belongs in a separate package.

```sh
rustv lock ./weather
rustv library export --locked ./weather -o weather-1.2.0.zip
rustv library verify weather-1.2.0.zip
```

Transfer the ZIP to another machine. Export prints a SHA-256 digest for the
whole ZIP. Get that value from the sender through a trusted channel and pass
it with `--sha256 HASH` to `verify` or `import` to check the expected bytes.
The checksums inside the ZIP detect damage. They cannot identify a publisher.

The reader accepts v1 libraries exported by earlier SDKs. Exporting again
can change the ZIP compression and its digest. Keep the original ZIP for
an existing pin. The limit is 4,096 regular files and 128 MiB of contents,
including `SHA256SUMS`. Member paths can use up to 240 UTF-8 bytes. Use
portable names without Windows device names, trailing dots or spaces.

```sh
rustv library import weather-1.2.0.zip --as north ./client
rustv test --locked ./client
rustv run --locked ./client
```

If the library declares `module config;`, the client can now write
`use local north.config;`. Import verifies the library and its dependency
lock, places the files under `vendor/weather-1.2.0/`, adds the dependency
key and refreshes the client lock. The package name is the default key.
Keep `vendor/`, `RustV.toml` and `RustV.lock` together when moving the project.

To upgrade after reviewing a new version, run
`rustv library import weather-2.0.0.zip --as north --replace ./client`.
The earlier copy stays available. Repeat the command with the previous
archive to switch back. A modified installation or stale project lock
needs review before an update. Imports require no registry or network
connection. Library ZIPs support up to 4,096 files and 128 MiB unpacked,
including their manifests and checksums.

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

Each package runs its own tests with its own working directory and fixtures. Test names can repeat across packages. A filter only needs a match in one selected package. A failing package leaves the others free to run. Use `rustv test --workspace --lcov team.info` for [one combined coverage report](#measure-line-coverage). A package contributes its own production files once. Only its own tests count toward them. Use `--package` to restrict the report.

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

A directory or `RustV.toml` selects a project. Use `--locked` to check its dependency lock. You can also pass source files explicitly. Use `--stdout` to print HTML. `--json` prints a `rustv-doc-v1` object with the project name, module descriptions and a list of declarations. Each signature that uses local imports includes an `imports` map from alias to resolved module. The HTML page identifies external types on hover. Supply `-o FILE` to save either format. `--check` compares the saved file with the current sources without changing anything. It fails for a missing or outdated file. Repeated writes accept a previous RustV reference in the same format.

The JSON entries have optional `implements`, `implemented_by`, `supertraits` and `required_by` arrays. Each contains sorted, qualified declaration names. The arrays list direct links between declarations in this reference. Empty arrays are omitted. Built-in bounds such as `ord` remain in the signature. For a generic implementation, check the `impl` declaration for any additional bounds on its type arguments. The `trait` field on a method identifies its contract.

Use `rustv docs` to search the installed SDK manual.

### Compare two library APIs

Use `rustv api diff` before publishing a library. Each input can be a project
directory, a RustV source or an earlier `rustv doc --json` export with a
`.json` extension. Keep the old export outside the library's source tree.
For example, export the API before editing, then compare after making a change.

```sh
rustv doc --json ./station -o before.json
rustv api diff before.json ./station
rustv api diff --locked --json before.json ./station
```

The command uses the same public declarations as `rustv doc`. It ignores
file locations, comments, formatting and private edits. It flags removed
declarations, changed parameter names, stronger generic bounds and newly
required trait methods. For example, changing `fn offset(int value)` to
`fn offset(int delta)` breaks calls written as `offset(value: 3)` even
when positional calls still build. The JSON export includes a `required`
boolean on trait methods so the checker can recognize a default body.

| Exit | Result in the report | Meaning |
| --- | --- | --- |
| 0 | `compatible` | No known incompatibilities or uncertain comparisons |
| 1 | `breaking` | At least one breaking change, possibly alongside unknown changes |
| 2 | `unknown` | The checker needs help classifying a change or reading a saved export |

With `--json`, the `rustv-api-diff-v1` report contains `status`, counts
and a `changes` list. Each change gives a `code`, `symbol`, `message` and
the `before` and `after` signatures. A command or build error can also
exit unsuccessfully. Require a valid report before using the counts in CI.
Review unknowns such as changed return types, unrelated trait bounds
and older exports that omit the relevant method information. Run client
tests to check behavior and dependencies outside the public signatures.

The driver builds its bundled RustV comparison program in a private
temporary directory using the installed SDK. It reads the selected
libraries without running their code. `--locked` checks project locks
for directory inputs. Saved exports need no original sources.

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

Since 0.1.0-dev a statement such as `io.open(file);` produces `unused-result`. Propagate with `?` or handle both cases. To intentionally ignore the whole result write `let _ = io.open(file);`. Review this choice before migrating a project that uses `--deny-warnings`. `rustv fix` leaves these sites alone.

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

### Trace a native failure

A native executable built by `rustv build` or `rustv run` reports RustV source locations for failures such as an invalid subscript and checked integer overflow. Start at the first line, then follow `called from` to the callers. A child failure includes `spawned at`. A failed join can also be reported by the parent. These locations are recorded during compilation and work in optimized builds. Only the filename and RustV function name are stored. Module names distinguish functions from different modules.

The stack follows RustV functions across suspension points. A native callback, external library or hand-written host can have no RustV frame. A call into such code names the last known RustV site when available. At most 64 frames are retained per polling thread. The report names the number of unavailable inner frames when this bound is exceeded. Set `RUSTV_RAW_ERRORS=1` when running a program to use the underlying panic report.

### Inspect live tasks

Start a program with a new snapshot filename. The snapshot is local to this run.

```sh
rustv run --tasks tasks.json server.rv
```

Read it while the application is running from a second terminal in the same directory.

```sh
rustv tasks tasks.json
rustv tasks --json tasks.json
```

For an already built executable set `RUSTV_TASK_SNAPSHOT` to a new file. Choose a writable directory. On filesystems without exclusive rename support the writer uses a hard link. The first complete snapshot appears there without replacing an existing file. The writer samples live tasks every 25 ms. Look for a producer in `task.send` with a full queue, follow its parent number to the task that launched it and check the indicated source line. A wait disappears after completion or cancellation. A missing wait means the inspector has no active instrumented operation for that task. Short waits can finish between samples.

The version 1 JSON object contains `schema`, `pid`, `finished`, `omitted` and `tasks`. Each task gives its `id`, optional `parent`, `spawn` site and current `wait`. A site contains `file`, `function`, `line` and `column`. A wait records the operation, elapsed `milliseconds`, its site and, for a queue when available, `queued` and `capacity` observed on entry. The inspector keeps up to 1024 live tasks and one current wait per task. It records no message data, argument values or event history. The final snapshot marks normal termination. A crash or forced exit may leave the last live snapshot. Without a snapshot filename the program starts no sampler.

### Control time in tests

```sh
rustv test --virtual-time clock.rv
rustv test --record-time clock.trace clock.rv
rustv test --replay-time clock.trace --repeat 100 clock.rv
```

Use the [clock example](api/test.md#control-a-scheduler-clock) for `clock.rv`. Each case runs in its own process on a single scheduler thread with a paused monotonic clock. Use `test.advance` for an explicit step. When all tasks are parked and no worker request is pending, RustV advances directly to the next timer. Timers at the same instant wake in registration order. Sleep, retries, group waits, channel timers, deadlines and `time.monotonic_ms` share this clock. Check readiness with a channel before advancing if another task must already be waiting. Test real network connections, blocking I/O, wall time and external processes separately. Their completion order is outside the scheduler's control.

Recording and replay enable virtual time. Choose a new trace file for a single project. The text format begins with `rustv-time-v1` and groups advances, `test.event` checkpoints and `task.select_pair` outcomes by case. Each event carries elapsed virtual milliseconds. A trace can hold up to 1 MiB per case and 16 MiB in total. Recording keeps events from failing cases. Pass the same filter or a narrower one to replay a case. Replay supplies the recorded steps and checks the exact order, times and outcomes. It fails on extra, missing or changed events. Use `--repeat` with replay for 1 to 10000 independent runs of each selected case. A failure stops repetition of that case.

### Cancellation and cleanup

Make a request token with `task.deadline(parent, milliseconds)` once. Pass it to each [queue or job wait](api/task.md#wait-for-readings-or-configuration) and to [staged publication](api/io.md#publish-output-after-validation). An operation that restarts a relative timeout at every step can exceed the caller's budget.

| Exit | Children and queues | Output and cleanup |
| --- | --- | --- |
| Success, early return or `?` | The function joins its `spawn` children. An ordinary error return still joins. Explicit groups retain their own jobs until drained, cancelled or dropped. | Registered `defer` actions run in reverse order on ordinary scope exit and may suspend. A staged file needs a commit. An `io.with_writer` callback publishes only on success. |
| A token fires or a wait times out | An interrupted queue wait leaves the message or free slot available. `task.next_until` stops the wait, keeping the job. Pass the token into children for cooperative shutdown. | Already completed writes remain visible. Check the token again with `io.commit_until` at the final publication boundary. A token alone never runs cleanup. |
| The enclosing operation is dropped, including during an implicit join | Dropping `task.run_until` work or a timed-out callback requests termination of its guarded children at suspension points. Group cancellation also needs a drain to wait for shutdown. | A pending `defer` can be interrupted. The final owner of an unpublished stage abandons it. Running blocking work may still complete, including writes and a replacement already submitted to the OS. |
| Panic | Unwinding drops owned guards. A failed `spawn` child is reported when joined. | Asynchronous `defer` actions have no unwind guarantee. An uncommitted stage is abandoned when its last owner drops. Process abort and power loss cannot guarantee cleanup. |

### Measure line coverage

```sh
rustv test --coverage
rustv test --filter parse --coverage
rustv test --coverage-by-test --lcov coverage.info
rustv test --lcov coverage.info --min-coverage 80 --min-branch-coverage 75
```

The native test runner shows the number of covered RustV lines in each file, the missed line ranges and the project total. `--lcov` and `--min-coverage` turn coverage on automatically. The minimum is a whole percentage from 0 to 100. RustV checks it against the exact fraction after writing the report. For example, 7 of 11 lines falls short of 64%.

Use `--coverage-by-test` to turn on coverage and print the lines each case reached. A row such as `covered  test_empty  lib.rv  3-4, 7-8` means that case ran lines 3, 4, 7 and 8. Each file with a hit has its own row. Use `--filter` to narrow the list. The LCOV file still contains the combined counts for all selected tests.

A line counts when a statement or a single-expression callback starts there. A loop executed repeatedly and several statements on one line count once per test. A covered line can still contain an untested branch. The report identifies missing outcomes by line and column. Each `if` contributes true and false paths, including an implicit fallthrough. Each `match` arm contributes one path when its guard succeeds. Each `?` counts continuing and propagating separately, even inside a local `try` block. `--min-branch-coverage` sets an independent minimum percentage when branches exist. Declarations, empty bodies, blank lines and comments alone add no lines.

A project measures its own sources. Dedicated test files, inline `test_` and `bench_` functions and local dependencies stay out of the total. For explicit source lists, `*_test.rv` and `*.test.rv` files also stay out. Use `--filter` to measure selected tests. Coverage needs at least one test and one executable source line. It cannot run with `--bench` or `--list`.

LCOV stores absolute source paths and the number of tests that reached each line and branch. Each `BRDA` record uses a separate decision number even on a shared line. A dash means no outcome of the decision ran and a zero means another outcome ran. A relative report filename resolves from the command's working directory. Use a new file or an existing RustV coverage report. Ordinary assertion failures still produce a report and a failing exit status. If a test exits without returning coverage data, the runner reports incomplete coverage and preserves the previous file.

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

Choose a UTF-8 path for the incremental directory. Spaces are allowed.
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
A record field, trait or method change rechecks the affected callers,
including uses through inferred types, inherited defaults and aliases.
A shared name may cause extra checks. Unrelated functions can stay cached.
Changing imports, the file list or a declaration the checker cannot
track still triggers a full check. Functions that embed files always check their inputs.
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

The Linux developer kit includes [RustV Studio](studio.md). Run `rustv ide` from the project root, `rustv ide PROJECT` for a folder or `rustv ide --assistant FILE.rv` to open a source file alongside Assistant. Studio uses this SDK’s language server and compiler.

Enable inlay hints in your editor to display [inferred types](#inspect-inferred-types) beside bindings. Hover over a local variable to see its type where available. Hints use the current text of all open project files. While the checker finds an error, the editor suppresses hints for that snapshot.

Start `rustv lsp --stdio` from an editor that supports the Language Server Protocol. Associate `.rv` files with the `rustv` language. The compiler reads local file URIs and UTF-16 positions. Open a project containing `main.rv`, `lib.rv` or `RustV.toml` to navigate between files. Standalone files work too.

Use `rustv lsp --stdio --for installed` to check for unsupported imports and calls before building with this SDK. Target restrictions appear in completion documentation and hover help, as well as in live diagnostics and `rustv/checkEdit` results. The server keeps the original signatures and import edits so you can inspect code written for another target. Without `--for`, the language server checks the source independently of the installed components.

Keep the SDK together when configuring the editor. The self-hosted compiler reads `RustV.toml` directly. Rename uses the compiler backend to check the edited project. If project symbols are missing or a rename fails, run `rustv doctor --quick` with the same executable your editor uses.

Type a dot after a module name, a record or one of its fields to see available members. Type `::` after an enum name, including an explicit type such as `Status::<int>`, to list its variants. With `use std webapp as site;`, `site.Status::` offers the SDK variants. After `site.Status.` the same choices carry a `textEdit` replacing the dot and typed prefix with `::` and the variant. Apply this edit as one operation. SDK fields and enum variants carry the canonical owner name in `CompletionItem.data.rustvSdkOwner` for read-only API lookups. Completion ignores ASCII case. A list of `http.Request` values offers request fields after `requests[0].` or `list_get(requests, 0)?.`. Choosing `webapp` after `webap` in an expression or `trim` after `text.` can add the missing import for you. Choose `parse_int` after `int.pa` to replace the entire expression. At the start of an argument, completion suggests unused parameter names from the function or method and inserts the colon.

Clients that detect `capabilities.experimental.rustvSdkReferences` can call `rustv/sdkReferences` with `textDocument.uri` and a UTF-16 `range`. The response contains `names` and a Boolean `more`. It lists up to eight distinct catalog names in source order for an exact `rustv_api` lookup. The range is limited to 64 KiB of UTF-8. For an open tab, the server uses its unsaved text. The request returns names only and makes no MCP calls itself.

Clients that detect `capabilities.experimental.rustvCheckEdit` can call `rustv/checkEdit` before applying a change. Send the open document’s URI and version and the full proposed text. For example, the request parameters for version 3 of a file are

```json
{"textDocument":{"uri":"file:///work/app/main.rv","version":3},"text":"fn main() { print(\"Hello\"); }\n"}
```

The response includes `version`, the number of `files` checked and reports named `before` and `after`. Each report has a `total` and up to 64 `items` containing `uri` and a standard LSP `diagnostic`. The server limits each list to 256 KiB. Use `total` to detect omitted errors. The compiler frontend compares both versions against the same project snapshot. The request never publishes diagnostics, writes files or runs the program. It requires a current open version and a complete project snapshot. Custom native packages need the normal project check.

Add `"includeFix":true` at the top level of the request parameters to ask for a local correction. For a proposal up to 1 MiB with a single error in the target document, the server can return an optional `fix` with a `title` and one `edit`. The edit has a UTF-16 `range` in the **proposed** text and a `newText` field. The compiler must find no errors when it checks the corrected version against the same snapshot. The `after` report still describes the original proposal. Review the corrected diff separately and discard it if any input changes. Older servers can omit `fix`.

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

## Build a form visually

In a 0.1.0 development SDK, start with the desktop app. The editor and
the desktop window need [Lantern](lantern.md#build-the-development-sdk).

```sh
rustv new --form workshop
cd workshop
rustv run designer
```

Drag **Checkbox** onto **Workshop** to insert a field just above it.
Set the label to `I need step-free access` and the field key to
`accessible`. Choose **Apply**. The new checkbox is now the second field.

![Form Studio showing the new checkbox between the name and workshop fields, with its label and key open for editing](assets/form-studio.png)

Click a palette item to append it. Drag a row or use **Move up** and
**Move down** to change the order. To rename a label, select its row,
edit **Label** and choose **Apply**.

Open **Rules** to see the date check. Add a rule with **New rule**,
choose both field keys, a comparison and a message and press **Apply**.
Ordered comparisons take two dates or two numbers. The editor follows a
renamed field in existing rules and asks you to remove a dependent rule
before removing the field. To change dropdown options, enter one CSV
row per option. The first column holds the submitted key, the second
holds the label. For example, `print,"Ink, type and paper"` is one option.

**Preview** opens a temporary draft. Enter a name, set the last date to
the first date and press **Check details**. The error appears on the last
date. Preview runs validation without calling your application. Return
to the editor with **Back to design**. **Undo** and **Redo** cover the last
32 applied changes. Use **Reset** for unapplied properties.

To ask for dates on a second page, select **First day** in the field
list and choose **Start page**. Try **Preview** again. Enter a name,
choose **Continue**, change a date and go **Back**. Both pages keep your
changes. To merge the pages, select **First day** and choose **Join pages**.
A layout with page breaks needs a compiler and designer that support the
[version-two format](api/forms.md#design-a-reusable-form). Joining every page
restores version one.

Choose **Save** or press Ctrl+S before closing. Run `rustv run` from the
same directory to start the app. Open `rustv run designer` again to keep
editing. Only `layout.form` changes on save. If another window saved a
new version first, the editor leaves that file intact. Reopen it before
continuing. Closing the window discards unsaved edits.

### Use the same form on the web

Create a local server in a second directory. Run these commands from
the parent directory of `workshop`.

```sh
rustv new --form --web registration
cp workshop/layout.form registration/layout.form
cd registration
rustv run
```

Open the exact address printed by the program. It listens on a random
loopback port and accepts submissions from that origin. The server
renders [HTML controls](api/html.md) and rechecks every submission.
A failed rule returns HTTP 422 with the draft values and field messages.
For a [multi-page signup](api/forms.md#split-a-form-into-steps), the browser
sends earlier answers back as editable hidden fields. Keep private values on
the server. Both apps check every page before calling `on_submit`.
Stop the local server with Ctrl+C. Rebuild or restart either app after
changing an embedded layout.

Both starters call `on_submit` in `events.rv` after validation.
The sample counts the submitted pairs without recording them. Read a
particular value with `forms.value(submitted,"workshop")?`. Use
`forms.checked` for a checkbox because unchecked boxes are absent from
the submitted pairs. Keep these keys in sync with custom code if you
rename a field. The [file format](api/forms.md#design-a-reusable-form)
stores labels, defaults and rules. Keep credentials out of defaults and
source files. Use [project settings](api/dotenv.md) for private values.

## Licensing your application

You choose the license for an independent application, including a
proprietary license. The [RustV Runtime Exception](../RUNTIME-EXCEPTION.md)
covers original RustV code included by generation, static or dynamic
linking, and packaging. You can ship an executable with the unmodified
covered runtime without publishing your application source.

Keep the GPL, runtime exception and applicable notices in your distribution.
For a firmware image, the accompanying documentation can carry them.
If you change and distribute the runtime itself, the GPL source obligations
for that runtime still apply. Check that your version carries the exception.

Review the [component credits](../CREDITS.md) and the actual notices for
your target. Separately licensed engines, libraries, fonts and data can
impose their own requirements. In particular, check LanternEngine's
license before shipping a game that includes it.

## Application builds

Use [`rustv bundle`](application-bundles.md) to deliver an executable with assets, libraries and notices for the current host.

`make compiler` builds the Rust seed, the compiler components written in RustV, and the host's standard libraries. Cargo uses the workspace lockfile under `stdlib/`. The Linux build needs GNU Make 4.3+, Git, Python 3.11+, rustc and Cargo from the same toolchain, a C compiler, an archiver, CMake 3.15 or newer, pkg-config, libc, OpenSSL and ALSA development files.

Games can use [Lantern music](lantern-music.md) and the [RustV-SDL audio converter](sdl.md#convert-recorded-audio) directly. The build compiles the synthesizer in [core/audio/sound.rv](../core/audio/sound.rv) for each target and verifies the [SDL implementation](sdl.md#build-from-source) in native Lantern packages.

The standard library and its optional service clients resolve no external Cargo packages. Source builds still use the Rust bootstrap, native providers and build tools. See [TLS sessions](../stdlib/tls_sessions/README.md) for the boundary between protocol decisions and provider operations.

The [SDK mirror](../stdlib/vendor/README.md) includes every registry dependency selected by the Rust importer, playground, SDK compatibility tests and pinned LanternEngine revision. The builder checks each source release, keeps simultaneous versions separate and invokes Cargo with `--locked --offline`. Neither `make compiler` nor `make sdk-linux` needs a preloaded Cargo cache. A project choosing `use rust` resolves its own dependencies. The [engine build](lantern.md) also needs a [LanternEngine checkout](https://github.com/ktheindifferent/LanternEngine) and native development files.

Repeated builds can [reuse Cargo’s per-file checksums](../stdlib/vendor/README.md#rechecking-a-build) after matching them against the tracked archive inventory. Every source file and archive is still hashed. Run `python3 tools/vendor_sdk.py --receipts` after changing the set of locked archives to regenerate that inventory offline.

On Debian x86-64 with Bubblewrap, run `python3 tools/check_offline_build.py build/offline-check` to reproduce a clean build from HEAD. The test creates a new source tree, hides the user's home directory and disables the network. After packaging, it builds and executes SDK clients with an empty executable search path. Add `--docs` after preparing the WebAssembly target, or `--lantern-dir stdlib/lantern` to include the optional engine build after initializing both [game submodules](lantern.md#build-the-development-sdk). Use `--sdl-dir` to supply the matching SDL checkout elsewhere.

The full SDK checks the pinned libgit2 and libssh2 source archives and applies RustV's four patches to a private copy of libgit2. RustV selects the target sources and flags, invokes the C compiler and embeds the archive in `rustv_git`. Git object streams, pack checksums, HTTP response framing, regular expressions and SSH compression use [RustV](../stdlib/git_driver/README.md). The SDK includes the original sources, private headers, patches, licenses and checksums in `sources/git-engine/`. Checkout operations can use Git-style modes so the kernel applies the user's umask and default ACLs. Applications use the precompiled library.

For custom Unix builds, set `OPENSSL_DIR` or supply `OPENSSL_INCLUDE_DIR` and `OPENSSL_LIB_DIR` separately. The builder also checks the target-qualified names and native pkg-config paths. The macOS builder looks for Homebrew OpenSSL 3. Windows uses platform cryptography and WinHTTP. Programs using `std git` need no changes. Native code using a private `libgit2_sys` dependency must supply its own crate and engine.

[Checkout patch](../tools/patches/libgit2-worktree-mode.patch) · [SSH trust-file patch](../tools/patches/libgit2-known-hosts.patch) · [Git HTTP patch](../tools/patches/libgit2-rustv-http.patch) · [Git regex patch](../tools/patches/libgit2-rustv-regex.patch)

The bundled Git client uses RustV byte patterns. Use ordinary groups,
alternatives, classes and repetitions for commit message searches. A
final `$` also matches before a trailing LF. You can also use lookaround,
numbered and named backreferences to earlier groups, atomic groups and
possessive repetitions. For example, `:/fix(?=: )` finds a subject or body
with `fix` followed by a colon and space. `:/(\w+) \1` finds repeated
text such as `the the`.

A variable-width lookbehind alternative can span up to 255 bytes. A fixed
one can span up to 65,535. Avoid recursive calls and unbounded lookbehind.
The bundled engine rejects those patterns. It limits searches with these
extra operators to 10 million steps and bounds the saved branches. Reaching
a limit reports a pattern error. A system libgit2 uses its own regex
provider. The public `std regex` syntax stays the same.

### Build the native TLS provider

The full and portable SDK builders verify the pinned [AWS-LC sources](../stdlib/aws_lc_driver/NOTICE.txt) and use CMake to build the static provider for [RustV TLS](../stdlib/tls_sessions/README.md). The SDK supplies prefixed declarations and the x64 Windows assembly objects. Building an application with a prebuilt SDK needs no CMake, Go, Perl or NASM for this library.

For a source build, put CMake on `PATH` or set `CMAKE` to the executable. MSVC builds use Ninja and the Visual Studio C++ tools for the target. Arm64 MSVC builds use clang-cl. For a custom target, set `CMAKE_TOOLCHAIN_FILE` or supply the tools separately with `CC`, `AR` and `RANLIB`. You can append an underscore and the target triple with hyphens replaced by underscores to each variable name. For Android, set `ANDROID_NDK_HOME` to the NDK and `ANDROID_PLATFORM` to the target API.

Programs using the RustV crypto and TLS APIs need no changes. The [local TLS interface](../stdlib/tls_provider/README.md) supplies the `aws-lc-rs` operations used by the SDK. It uses the mainline AWS-LC provider. The local `aws-lc-sys` package implements the native bindings. Native integrations that need additional features of the upstream package must supply their own dependency and use compatible symbol prefixes.

The local [certificate verifier](../stdlib/certificate_checks/README.md) supplies the `webpki` interface used by `rustv_tls`. It checks server names, certificate paths, validity, intended use and caller-supplied revocation lists. AWS-LC checks signatures. Native applications needing additional `rustls-webpki` features should supply their own dependency.

The SDK also supplies the `untrusted` reader for native callers and the `rustls-pki-types` containers used by its TLS stack. Native callers can use `rustv_tls::pki_types`. Applications written against upstream `rustls` must provide that dependency themselves. The SDK targets the hosted TLS feature set. Its local `zeroize` package covers the byte storage and guards used by TLS. The local `subtle` package covers the byte comparisons used by native clients. The local `once_cell` package supplies `race::OnceBox` and `unsync::Lazy` for the SDK and web bindings. Its PEM reader limits both a single line and the encoded contents of a section to 256 MiB.

### Native I/O buffers

The [RustV buffer adapter](../stdlib/async_bytes/README.md) supplies the
`Buf`, `BufMut`, `Bytes` and `BytesMut` operations used by the shared runtime in
`--data-libs` kits. Native callers can read and write primitive values in
either byte order, use borrowed slices or grow a queue across partial reads.
For other `bytes` APIs, build your native package with its own upstream
dependencies and pass slices across the interface.

The [entry macros](../stdlib/async_macros/README.md) in the same kit
support `#[tokio::main]`, `#[tokio::test]` and `tokio::select!`. Use
`flavor = "current_thread"` to run on one thread or `flavor = "multi_thread"`
with a positive decimal `worker_threads` count. Tests default to one thread.
The data kit's `tokio` library is the [RustV shared runtime](../stdlib/shared_runtime/README.md).
It supports the SDK's task, timer, synchronization, duplex stream and
whole-file operations. The `start_paused` attribute requires `test-util`,
which is enabled only for runtime tests.

An application that needs upstream Tokio can keep its own Cargo workspace
and select `shared-runtime` on `rustv_std` or `host-runtime` on
`rustv_modules`. The local runtime patch applies only at the root of
the RustV SDK workspace. An external Cargo root can resolve its own
Tokio 1.x for both the application and the RustV libraries. Use one
runtime throughout the application. Timers, tasks and handles from
separate builds belong to different executors.

The native token readers in the data and web builds use
[RustV's Unicode 18 identifier tables](../stdlib/identifier/README.md).
This covers identifier recognition in Rust dependencies. RustV source
continues to follow the RustV grammar.

The [pin projection generator](../stdlib/pin_projections/README.md)
covers named structures and enum variants used by the SDK. Native
projects using tuple fields, const parameters or custom attribute
macros should use their own macro dependency.

### JSON in native Serde hosts

The [native Serde imports](../stdlib/record_api/README.md) share one
set of [local record traits](../stdlib/record_traits/README.md) across
the SDK. The [local derive generator](../stdlib/record_macros/README.md)
supports Serde records and externally tagged enums. Native projects
using `flatten`, custom field codecs or different tag layouts should
supply their own upstream Serde dependency with its `derive` feature.
If an external crate implements upstream Serde traits, use the same
upstream dependencies throughout that native project. Rust treats
traits from separate crate builds as distinct types.

`make serde-sdk` and portable kits built with `--data-libs` supply a [local `serde_json` adapter](../stdlib/json_host/README.md). RustV programs can continue to use [`json`](api/json.md) with the default kit. Native callers can read from strings, slices and readers, write compact or indented JSON to strings, vectors and writers, and convert to and from `Value`. The adapter supports `json!`, `RawValue` and iterating over consecutive values in a string or slice.

The adapter uses the local `itoa::Buffer` for primitive integers and `zmij::Buffer` for `f32` and `f64`. Its `memchr` adapter covers forward searches for up to three bytes, a single-byte reverse search and a forward match iterator. Object keys in a `Value` use sorted order. The streaming record writer retains field order. If your native project needs other interfaces, including custom `Serializer` formatters, `Deserializer::from_reader`, `preserve_order` or `arbitrary_precision`, build it with its own upstream dependencies. Exchange JSON text or bytes across the package boundary when the two hosts have different `Value` types.

`rustv1 build program.rv -o program` emits the application as Rust and invokes rustc. Runtime, Lantern and standard module implementations are already compiled. Programs pay for native code generation, applicable generic instantiations and linking. A standard-only build can run offline with the SDK and matching host Rust toolchain. Playback uses a separate precompiled library so a WAV converter can run without opening a sound device.

`make sdk` writes `build/rustv-sdk.tar.gz`. Extract the archive into one directory and run its `rustv1` there or by absolute path. Keep the archive's directory structure together. `sdk.version` records the exact rustc revision, host and library hashes. Build a new SDK for each supported host/toolchain pair. Compiled applications can be moved independently and use the target's normal system libraries.

Use the [Lantern Web SDK](lantern-web.md) to compile a game to WebAssembly. `rustv1 web` uses the matching target libraries and linker from the installed package.

### Build a standalone command SDK

Run `make standalone-sdk` to build commands that only need the RustV
runtime and its local adapters. Use the same Rust toolchain that built
the kit. This target uses the [RustV adapter builder](../tools/native/README.md)
to translate local sources. It needs the bootstrap compiler toolchain and
the pinned RustV-SDL checkout. It can build with an empty Cargo home,
without Cargo or third-party Rust crates. The full SDK still supplies
Rust project conversion and the hosted database and TLS providers.

```sh
make standalone-sdk
build/standalone-sdk/rustv --modules
build/standalone-sdk/rustv build tests/programs/concurrency/callback_tasks.rv -o build/joined
build/joined
```

Run `make compiler-lantern-standalone` for a [separate game kit](lantern.md#build-a-standalone-game-sdk)
with the same standard modules and an installed Lantern engine. The command
kit stays in place for tools that do not open a game window.

To check a different target, build just the libraries and module list.
Use a separate output directory for each target and toolchain. For example,
with the Win64 GNU target installed in the active Rust toolchain, run

```sh
make standalone-libraries STANDALONE=build/commands-win64 \
    STANDALONE_FLAGS='--edition=2021 --crate-type=rlib --target x86_64-pc-windows-gnu -Cdebuginfo=0 -Copt-level=0 -Dwarnings'
```

That directory contains the target libraries for linking applications.
Use `make standalone-sdk` on the host to include the compiler.

You can move the whole `build/standalone-sdk` directory. The compiler reads
`RustV.toml` directly, including workspace members, local dependencies and
explicit source lists. These commands work without `rustv-import`. Its module list
covers imports available to commands, including `std task`, `std stats`,
`std parallel`, `std log`, `std time`, `std env`, `std glob`, `std ids` and `std uuid`.
Run `build/standalone-sdk/rustv run tests/programs/concurrency/local_services.rv`
to check clocks, identifiers, colors, file patterns and XML. The separate
`tests/programs/concurrency/standalone_syntax.rv` example exercises syntax trees.
The [command example](../tests/programs/runtime/command_tools.rv) uses
`std cli`, `std docopt` and `std dotenv` to parse arguments and local
settings, then uses `std regex`, `std streams` and `std archive` to archive
the result. Clipboard and notification calls in `std system` need a supported
desktop session.
Use `std fs`, `std io` and `std process` for files, local connections and
child processes. On Unix and Windows, use [`std service`](api/service.md)
to manage per-user timers. The [timer example](../tests/programs/storage/service_schedule.rv)
uses the same executable for its controls, supervisor and scheduled job.
The kit also provides `std terminal`, `std wav`, `std toml`, `std compression`, `std csv`, `std storage`
and `std json`, including typed CSV, JSON lines and Zstandard snapshots.
`make check-standalone-sdk` runs a [combined example](../tests/programs/storage/standalone_files.rv)
with a temporary storage directory.

Use [`std hash`](api/hash.md) for incremental digests, checksums and
parallel file hashing. The [asset example](../tests/programs/runtime/command_assets.rv)
checks the file against its in-memory digest, then checks that a failed
preview preserves the original file.

```sh
build/standalone-sdk/rustv build tests/programs/runtime/command_assets.rv -o build/assets
build/assets
```

For a PNG preview and text extraction from an RTF file, point `sdk_path()`
at a matching full Linux SDK. The standalone kit includes the
[desktop](api/desktop.md) and [document](api/document.md) APIs. The renderer,
the document converters and their isolation tools come with the full installation.

```sh
RUSTV_SDK=/path/to/full-sdk build/assets preview
```

To send binary data over loopback, use [`std net`](api/net.md) and
[`std encoding`](api/encoding.md). A standalone command can resolve names,
open TCP listeners, exchange UDP datagrams and compute digests. Run the
[network tests](../tests/programs/network/standalone.rv) and check which
operations the installed compiler can link.

```sh
kit=build/standalone-sdk/rustv
"$kit" test tests/programs/network/standalone.rv
"$kit" capabilities --json net.tcp_connect
"$kit" check --fast --for installed tests/programs/network/standalone.rv
```

Use [`std http`](api/http.md) to serve a local web application, stream
files and call APIs over plain HTTP. The [Print Quote example](../examples/web/print_quote.rv)
checks a request, decodes the result according to the status code and
closes its own listener.

```sh
build/standalone-sdk/rustv run examples/web/print_quote.rv
```

For an interactive local app, exchange [WebSocket messages](api/net.md#exchange-websocket-messages)
with an explicit `ws://` address. These sockets send plaintext. HTTPS and
`wss://` requests fail before the command opens a connection. Use the full SDK
or the [Linux service SDK](#build-a-linux-service-sdk) for TLS
and for the provider functions `encoding.open_aes256_gcm` and `hash.equal`. The command compiler identifies these
operations at the call site, including calls made through an import alias.

Try the [source indexer](../tests/programs/runtime/command_data.rv)
with `build/standalone-sdk/rustv run tests/programs/runtime/command_data.rv`.
It reads process information, normalizes a name and URL, finds a function
with `std syntax` and prepares a bound PostgreSQL query with `std db`.
Use the full SDK or the [Linux service SDK](#build-a-linux-service-sdk) to connect to database servers.

[Local record processing](../tests/programs/runtime/command_records.rv)
can combine typed CSV, JSON snapshots, TOML, streams, saved values and
local sockets. [Resource preparation](../tests/programs/runtime/command_media.rv)
uses QR codes, software image operations, WAV and compressed archives.
Run `make check-standalone-sdk` to exercise both examples in a temporary
directory. A full Lantern window still needs the Lantern SDK.

Use [`std parquet`](api/parquet.md) to write typed records and read
selected columns. The kit includes its own Snappy and Zstandard codecs.
Try paging through nested records from the repository root.

```sh
build/standalone-sdk/rustv run tests/programs/formats/parquet_browser.rv
```

To play a WAV file, import [`std audio`](api/audio.md) and call
`audio.play_wav(path("alert.wav"))?` in a function returning a result.
Playback uses the system audio device. On Linux, linking a playback
command needs the ALSA development library. A data-only application
doesn't link the audio adapter.

You can also [edit a project's settings](#configure-project-settings)
with `build/standalone-sdk/rustv env` and [start a local assistant
server](#connect-a-local-assistant) with `build/standalone-sdk/rustv mcp --stdio`.
The server lists setting names and whether they have values. It keeps the
values private.

Use [a worker pool](../tests/programs/concurrency/command_pool.rv) with
`std parallel` to process inputs in batches.
Tasks launched with `spawn` can call these modules too. See
[how the compiler chooses a runtime](#startup-for-short-commands).

Use [`std test`](api/test.md) with a command or a library. The runner supplies
the entry point. To watch a child task advance a paused clock and then
replay that schedule, run these commands from the repository root.

```sh
kit=build/standalone-sdk/rustv
suite=tests/programs/concurrency/paused_clock.rv
trace=$(mktemp -d)/schedule.txt
"$kit" test --record-time "$trace" "$suite"
"$kit" test --replay-time "$trace" --repeat 5 "$suite"
```

The [test clock](#control-time-in-tests) covers sleeps, retries, group waits
and channel deadlines. Record and replay with the same kit. Time spent
waiting for real devices, files and services can vary between runs.

### Build a Linux compute SDK

Use `use sdk compute;` for explicit single-precision tensor work. Start with
the [example](../examples/ai/compute.rv) and a CPU-only kit. This command
builds the precompiled package beside the standalone SDK. Leave the base
SDK in place for applications that do not need compute.

```sh
make check-compute
kit=build/compute-sdk/rustv
"$kit" build --sdk-only examples/ai/compute.rv -o build/product
build/product cpu
```

Select the providers when assembling the kit. Vulkan uses the pinned
RustV-SDL engine bindings, CMake, Ninja and either `glslc` or
`libshaderc.so.1`. OpenCL uses `clang-18` and `llvm-spirv-18`. Override
`CLANG` and `LLVM_SPIRV` together for another matching pair. Both paths
embed their own SPIR-V in the library. You can build the SDK and your
application without a GPU. Application builds use the matching Rust
toolchain and precompiled libraries. Only SDK assembly needs shader tools.

```sh
make compute-sdk COMPUTE_BACKENDS="vulkan opencl"
build/compute-sdk/rustv build --sdk-only examples/ai/compute.rv -o build/product
SDL_VIDEO_DRIVER=offscreen build/product vulkan
build/product opencl
```

To use compute with [host service clients](../stdlib/service_clients/README.md)
such as bcrypt or HS256, start with the clients SDK. The following builds
a CPU kit. Append `vulkan`, `opencl` or both to the builder command to
include device support.

```sh
make sdk-service-clients
python3 tools/build_compute_sdk.py --base build/clients-sdk
python3 tests/sdk/compute.py --base build/clients-sdk
```

Use `build/compute-sdk/rustv` for the combined application. Rebuilding
replaces this output kit. The input `build/clients-sdk` keeps the same
files and capabilities.

`compute.installed()` lists the providers in the kit. Call
`compute.open(name)?` once on the main thread. `"cpu"` and `"auto"` choose
the CPU. Automatic selection stays on CPU while device timings are being
evaluated. `"vulkan"` requires a working Vulkan driver and an SDL video
backend. `"opencl"` requests a GPU and `"opencl-cpu"` requests a CPU device.
Both require the OpenCL loader and a little-endian 64-bit device advertising
SPIR-V 1.2 with `clCreateProgramWithIL` support. Explicit choices return an
error if unavailable. Inspect `compute.info(session)` for the backend, device
name, selection reason and setup time in microseconds.

To check an OpenCL GPU, run `python3 tests/sdk/compute.py opencl` from
the source tree after building the kit. Check the device name in the
output. The test exercises the precompiled kernels on that GPU and
compares the results with double-precision tensor operations. Use
`opencl-cpu` to test an OpenCL CPU implementation separately.

- `await_rust(compute.matmul_f32(session, input, weights))?` multiplies
  `[..., M, K]` by `[K, N]`, sharing the right matrix across batches.
- `await_rust(compute.filter_f32(session, input, weights))?` applies a
  rank-two kernel to each plane in `[..., height, width]`. It preserves
  shape, uses zero padding and keeps the kernel in its original orientation.
  Each kernel dimension must be odd and at most 31.

Use `compute.run_f32` to keep intermediate results on the device. The list
below describes two layers. The first product, bias and ReLU run in one
pass. The second product reads the activated values directly and returns
the two scores. Reuse the list and session for the next batch.

```rustv
use sdk compute;
use std tensor;

fn main() -> result<unit> {
    let session = compute.open("cpu")?;
    let x = tensor.create([2, 2], [1f64, -2f64, 3f64, 4f64])?;
    let w = tensor.create([2, 2], [1f64, 2f64, -1f64, 1f64])?;
    let b = tensor.create([2], [-1f64, 1f64])?;
    let head = tensor.create([2, 1], [2f64, 1f64])?;
    let steps = [compute.matmul(w), compute.bias(b), compute.relu(), compute.matmul(head)];
    let out = await_rust(compute.run_f32(session, x, steps))?;
    let scores = tensor.data(out.value);
    print(f"{scores[0]} {scores[1]} in {out.dispatches} passes");
    ok(())
}
```

This prints `5.0 11.0 in 2 passes`. Use `compute.filter(kernel)` for a
same-size filter in the list. `compute.bias(b)` accepts a scalar, a
one-element vector or a vector matching the last axis at that point in
the list. `compute.relu()` sets negative values to zero. Steps run in the
order given. Each call accepts 1 to 64 steps and up to 33,554,432 distinct
parameter elements. Shapes are checked before submission.

All three calls narrow inputs to `f32`, accumulate in `f32` and return
`.value` as an `f64` [tensor](api/tensor.md). Nonfinite conversions,
intermediates and results are errors. Rounding can vary by device.
Keep using `std tensor` for double precision.

Session handles share buffers and serialize submissions. Unchanged
parameters at the same offsets can stay resident between calls. A change
to one bias can upload just that bias. Growing the packed parameter buffer
requires a full upload. Inspect the other fields on `compute.Output`.

- `reused_weights` is true when the call had parameters and all were reused.
- `dispatches` counts passes after fusion, including on the CPU.
- `uploaded_bytes` and `downloaded_bytes` count host transfers of tensors,
  changed parameters and one four-byte error flag in each direction for
  multi-pass calls. They exclude command data and are zero on the CPU.
- `elapsed_us` includes validation, conversion, queueing and readback.

For a complete classifier, try [scoring Ink shapes](../examples/ai/README.md#models-and-inference).
The first pass scores 64 templates. The second combines their votes into
four class scores for each input. The example checks the predictions for
every possible single-pixel change to the templates.

The [Loupe example](../examples/ai/compute_loupe.rv) runs a trained
image model. It sends one batch of 5×5 patches with four border flags per
pixel. Three matrix products keep all twelve feature channels on the device
until the last pass returns four values per pixel. The example restores
the mean of each 2×2 tile in `f64` and checks all 32,768 predictions against
[Loupe's original graph](../examples/ai/loupe.rv). It prints the compute
time and the total prediction time including patch preparation and
correction. The latter excludes session setup and the reference checks.

```sh
build/compute-sdk/rustv build --sdk-only -O examples/ai/compute_loupe.rv examples/ai/loupe.rv examples/ai/loupe_samples.rv -o build/compute-loupe
build/compute-loupe cpu
SDL_VIDEO_DRIVER=offscreen build/compute-loupe vulkan
```

Open a session once and reuse it across images. Drivers can still spend
time preparing the embedded SPIR-V when you open the first session.

Run the [workload comparison](../examples/ai/compute_bench.rv) on the
deployment machine. Compare setup and first call separately from the
median and 95th percentile of repeated calls. Small images can cost more
to transfer than to filter on the CPU.

```sh
build/compute-sdk/rustv build -O --sdk-only examples/ai/compute_bench.rv examples/ai/loupe_samples.rv -o build/compute-bench
build/compute-bench cpu 31
SDL_VIDEO_DRIVER=offscreen build/compute-bench vulkan 31
```

The [chain benchmark](../examples/ai/compute_chain_bench.rv) compares
separate calls with a single chain. It checks both against the standard
tensor operators and keeps each layer's weights warm in both modes.

```sh
build/compute-sdk/rustv build -O --sdk-only examples/ai/compute_chain_bench.rv examples/ai/loupe_samples.rv -o build/compute-chain-bench
build/compute-chain-bench cpu 31
SDL_VIDEO_DRIVER=offscreen build/compute-chain-bench vulkan 31
```

#### Keep a tensor across calls

Use `compute.run_f32` when the whole sequence is known. It needs one
submission. Use a `compute.Resident` when later calls need the same
input, when the next operation depends on a decision in your program,
or when you need to save an intermediate result for another branch.

The [signal example](../examples/ai/compute_resident.rv) smooths a signal
once. It uses the result twice, first for another pass and then to pick
out peaks. Only the two answers return to the host.

```sh
kit=build/compute-sdk/rustv
"$kit" build -O --sdk-only examples/ai/compute_resident.rv -o build/compute-resident
build/compute-resident cpu
SDL_VIDEO_DRIVER=offscreen build/compute-resident vulkan
```

1. `let x = await_rust(compute.upload_f32(session, input))?;` checks the
   conversion to single precision. The immutable handle keeps the session
   alive. On CPU the session holds the converted values in memory.
2. `let y = await_rust(compute.apply_f32(x, steps))?;` runs the same 1 to
   64 steps as `run_f32` on the device that owns `x`. Both values remain
   available. Reassign the result to a mutable variable to let the session
   reuse storage as you iterate.
3. `compute.shape(y)` reads the dimensions locally.
   `compute.reshape(y, [5])?` creates a view of five values with no copy.
   Supply up to 32 positive dimensions with the same element count.
   Use `[]` for a scalar.
4. `let out = await_rust(compute.download_f32(y))?;` checks the arithmetic
   and returns a `compute.Output` with the widened tensor in `out.value`.
   Reading a value leaves it available for other calls.

**Check the download result.** Invalid shapes and out-of-range inputs
or parameters fail on the call that receives them. A nonfinite result
during `apply_f32` marks that output and every result derived from it.
Their downloads fail even if a later ReLU would hide the overflow.
Other branches of the same input can still succeed.

Each `Resident` reports the same per-call counters as `Output`.
On Vulkan and OpenCL, each upload and download includes four bytes per
sample and a four-byte error flag. An apply only uploads changed
parameters. A reshape transfers zero bytes. Each apply still waits for
its own submission, which can dominate small workloads.

The [blur benchmark](../examples/ai/compute_resident_bench.rv) compares
eight separate calls that return each image to the host, eight calls on
resident images including the initial upload and final download, and
one eight-pass chain. It checks the first and last results against
double-precision convolutions and reports the sum of the call times in
each trial. Use a multiple of six trials to balance the execution order.

```sh
"$kit" build -O --sdk-only examples/ai/compute_resident_bench.rv -o build/compute-resident-bench
build/compute-resident-bench cpu 30
SDL_VIDEO_DRIVER=offscreen build/compute-resident-bench vulkan 30
```

#### Record and replay a compute graph

Record a graph when a fixed sequence branches or you want to keep
several intermediate results. Recording checks shapes, chooses storage
and packs the weights once. It needs no device. Reuse the graph with
any resident input of the recorded shape, including on another session.

```rustv
use sdk compute;
use std tensor;

fn main() -> result<unit> {
    let kernel = tensor.create([1, 3], [0.25f64, 0.5f64, 0.25f64])?;
    let smooth = [compute.filter(kernel)];
    let threshold = [compute.bias(tensor.filled([], -3f64)?), compute.relu()];
    let graph = await_rust(compute.graph_f32([1, 5], [
        compute.node(0, smooth),
        compute.node(1, smooth),
        compute.view(1, [5]),
        compute.node(3, threshold),
        compute.add(3, 4)
    ], [2, 5]))?;

    let session = compute.open("cpu")?;
    let signal = tensor.create([1, 5], [0f64, 0f64, 16f64, 0f64, 0f64])?;
    let x = await_rust(compute.upload_f32(session, signal))?;
    let batch = await_rust(compute.replay_f32(x, graph))?;
    let peaks = await_rust(compute.download_f32(batch.outputs[1]))?;
    let values = tensor.data(peaks.value);
    print(f"middle peak {values[2]} in {batch.dispatches} passes");
    ok(())
}
```

This prints `middle peak 13.0 in 4 passes`. Input zero is `x`. Number the
nodes from one in list order. Inputs must refer to earlier values.
Node 1 smooths the signal once. Node 2 smooths that result again. Node 3
gives the first result a different shape, with no allocation or dispatch.
Node 4 finds peaks above the threshold. Node 5 adds them back to the
flattened signal. The requested IDs `[2, 5]` put those results at
positions 0 and 1 in `batch.outputs`. Both are immutable resident tensors.
Download either, both or neither.

- Use 1 to 64 nodes and 1 to 64 steps in total. Each `compute.node`
  takes a nonempty step list. Group steps in a node to allow fusion.
  `compute.view` follows the same rules as `compute.reshape`.
  `compute.add(left, right)` adds two equally shaped values element by
  element in one step. It can combine branches or add back the original
  input. A failure on either path carries into the sum.
- Every node must feed another node or appear in the output list. Request
  at least one output and use distinct IDs. You can include zero and
  multiple views of a single result. Record a new graph to change the
  input shape, operations or weights.
- `graph.output_shapes` follows output order. `graph.dispatches` counts
  passes after fusion. `graph.slots` counts buffers for branches and
  retained results. Their combined planned capacity is limited to
  67,108,864 samples (256 MiB). The input, scratch buffers, status words
  and up to 33,554,432 distinct parameter values are separate.

Each replay submits all paths together. Vulkan uses one command buffer.
OpenCL queues the passes in order and waits once after the last pass.
Changed weights can still require a blocking upload. A nonfinite
result marks just that path and its descendants. Check each download.
The `compute.Replay` carries the counters for the entire submission.
Its `elapsed_us` excludes recording, the initial upload and subsequent
downloads. The returned handles start with zero counters.

The [two-signal example](../examples/ai/compute_graph.rv) uses
[`task.submit`](standard.md) to prepare the next host tensor while a
replay runs, then collects the result with `task.try_gather`. Calls on
one session serialize. The [benchmark](../examples/ai/compute_graph_bench.rv)
performs eight filter passes with two outputs. It compares eight calls,
three chains and one replay with the same resident input and warm weights.
It reports the sum of the call times per trial. First and last results
are checked against double-precision convolutions outside the timer.

```sh
kit=build/compute-sdk/rustv
"$kit" build -O --sdk-only examples/ai/compute_graph.rv -o build/compute-graph
build/compute-graph cpu
"$kit" build -O --sdk-only examples/ai/compute_graph_bench.rv -o build/compute-graph-bench
SDL_VIDEO_DRIVER=offscreen build/compute-graph-bench vulkan 30
```

### Build a Linux service SDK

Use the service kit to build database clients, HTTPS services and encrypted
socket applications on Linux. Start with a normal RustV bootstrap toolchain.
The kit uses the system OpenSSL 3 libraries (`libssl.so.3` and
`libcrypto.so.3`) and the system CA bundle. Install `libsqlite3.so.0` for
the SQLite packages. Keep those libraries available on the deployment host.
You can build and move the service kit without Cargo or a crate registry.

```sh
make service-sdk
kit=build/service-sdk/rustv
"$kit" --modules
"$kit" capabilities --json net.server_tls
"$kit" check --fast --for installed tests/stages/database/mutual.rv
make check-service-sdk
```

The check moves a copy of the compiler and its libraries, creates temporary
TLS identities and runs client and server tests on loopback. It needs Python 3
and the `openssl` command. Checking the database example needs no login.

The service kit includes the [command modules](#build-a-standalone-command-sdk)
and [packages](#use-packages-in-a-standalone-command). It also provides the
following native features.

| Task | RustV modules |
| --- | --- |
| Query a database over TLS | [PostgreSQL](api/postgres.md), [MySQL and MariaDB](api/mysql.md), [SQL Server](api/mssql.md) |
| Use HTTPS, secure WebSockets and TLS sockets | [http](api/http.md), [net](api/net.md) |
| Authenticate data or store local secrets | [crypto](api/crypto.md), [vault](api/vault.md), [hash](api/hash.md), [encoding](api/encoding.md) |

Use the host name on the service certificate. The kit requires TLS 1.2
or newer and checks the peer name against the certificate's alternative names.
For a [private database](databases.md#choose-a-connection), pass the DER
authority to `db.remote`. A supplied authority is the only trust anchor
for that connection.

Before starting an HTTPS application, you can set `SSL_CERT_FILE` to a
PEM bundle, `SSL_CERT_DIR` to a colon-separated list of trusted directories,
or both. The service kit now reads regular files in these directories,
including symlink targets. It skips subdirectories. A file setting or
any nonempty directory path replaces OpenSSL's default bundle for HTTPS.
Unset `SSL_CERT_DIR` if only the file should be trusted. Raw TLS and secure
WebSockets use the system bundle by default. Restart the process after
changing trust settings.

Build with `make compiler` and `build/rustv` to use hosted extensions.
The full, command and service kits have separate output directories.

### Build a Linux developer SDK

The developer kit adds [Git repositories](api/git.md) and the
[Git LFS interface](api/lfs.md) to the [service kit](#build-a-linux-service-sdk).
It uses the same RustV drivers as the full SDK. Use a 64-bit Linux machine
with a threaded `libgit2.so.1.9` and the standard 20-byte object ID ABI.
You can build the kit without Cargo. The relocation test also needs the
Git command for creating local test repositories.

```sh
make developer-sdk
kit=build/developer-sdk/rustv
"$kit" capabilities --json git.status_report
"$kit" check --fast --for installed tests/programs/storage/git_updates.rv
make check-developer-sdk
```

Use the developer kit on its own to read trees, compare the committed
file with the index, list linked worktrees and review a fast-forward.
The tests exercise local repositories without accessing a remote service.

History searches, external Git transports and LFS checkout operations
require the private `engines/` directory of the matching full Linux SDK.
Pass that SDK root to those calls. The developer kit does not install
the engine directory. A missing helper returns an error. A Git or Git LFS
executable on the application's search path cannot replace the sandbox.

### Combine Lantern and the Linux developer SDK

Run `make developer-lantern` with the developer kit's system libraries
and [Lantern build tools](lantern.md#build-a-standalone-game-sdk).
The resulting `build/lantern-developer` directory includes the full set of
standard module imports, the fourteen command packages, the RustV-SDL
renderer, the native module builder and the two image compilers.

```sh
make developer-lantern
kit=build/lantern-developer
"$kit/rustv" --lantern
"$kit/rustv" --sdl
"$kit/rustv" run tests/programs/lantern/developer.rv -- "$kit"
"$kit/rustv-arduino" uno examples/arduino/blink.rv build/blink.hex
"$kit/rustv-os" examples/os/boot_card.rv -o build/card.efi
```

Run the commands from a checkout with a commit. The [integration program](../tests/programs/lantern/developer.rv)
reads that commit ID, signs it with a new temporary key and reads the
revision and signature back through a SQLite snapshot. It checks the
rendered status indicator and builds two device images in a temporary
directory. Use `make check-developer-lantern` to run the device, SDK
integrity and application checks together. Transport and history queries
keep the helper requirements described above.

### Install a Linux developer kit

Install the [Studio desktop libraries](studio.md#install-the-linux-desktop-libraries) before building the complete kit. For the compiler and game SDK alone use `make developer-lantern`.

To use the [combined SDK](#combine-lantern-and-the-linux-developer-sdk)
outside the checkout, build the kit and its matching installer together.
Choose a new directory in a location you own. This example sets the
search path for the current terminal.

```sh
make developer-kit
kit="$HOME/rustv-developer"
build/rustv-kit install build/lantern-developer "$kit"
build/rustv-kit verify "$kit"
export PATH="$kit:$PATH"
rustv --version
rustv new --lantern --list
```

To include a local copy of the manual and playground, use this build
and pass the generated site as the final argument.

```sh
make developer-kit-manual
kit="$HOME/rustv-with-manual"
build/rustv-kit-manual install build/lantern-developer "$kit" build/site
build/rustv-kit-manual verify "$kit"
"$kit/rustv" docs
```

The installer checks the copied files before making the directory
available. It leaves existing destinations alone. Keep projects and
build products outside the installation. To move it, move the entire
directory and rerun `verify` with its new path. For an upgrade, install
into a fresh directory and update your search path.

Build from a trusted checkout and keep a copy of the original installer.
It contains the expected file names, sizes, SHA-256 hashes and owner
execute bits for that particular build. Verification compares files with
that record. You still need the matching host Rust compiler, linker and
[system libraries](#build-a-linux-developer-sdk). Building applications
with the supplied standard packages does not require Cargo.

### Use packages in a standalone command

The command, service, developer and standalone Lantern kits include fourteen packages. Import
them with `use sdk`. The compiler links the packages the program requests.
The files live under `packages/` next to the compiler. Move that directory
with the rest of the kit.

| Task | Available packages |
| --- | --- |
| Inspect files and walk folders | [file_metadata](api/file_metadata.md), [directory_reader](api/directory_reader.md), [directory_tree](api/directory_tree.md) |
| Manage temporary files | [temp_space](api/temp_space.md) |
| Compress data and write archives | [gzip](api/gzip.md), [zip_writer](api/zip_writer.md) |
| Serve status pages on loopback | [local_http](api/local_http.md) |
| Read, write and migrate a local database | [sqlite](api/sqlite.md), [sqlite_store](api/sqlite_store.md) |
| Read system metrics | [host_metrics](api/host_metrics.md), [clock_metrics](api/clock_metrics.md), [pressure_metrics](api/pressure_metrics.md), [volume_metrics](api/volume_metrics.md), [windows_metrics](api/windows_metrics.md) |

The [example](../tests/programs/packages/standalone.rv) creates a temporary
note, checks its size and contents, tests a bounded archive and serves a
single local status request. It cleans up without reading project files.

```sh
kit=build/standalone-sdk/rustv
"$kit" capabilities --json local_http.listen
"$kit" check --fast --for installed tests/programs/packages/standalone.rv
"$kit" run tests/programs/packages/standalone.rv
```

The database packages share `stdlib-deps/librustv_sqlite.rlib`. Programs
using them need a thread-safe system SQLite 3.37 or newer at link and run
time. The adapter selects `libsqlite3.so.0` on Linux, `winsqlite3.dll` on
Windows and `sqlite3` on other hosts. Use the full SDK when you need a
bundled SQLite engine. Other standalone commands do not link SQLite.

Try the [equipment cupboard](../examples/database/README.md). It records
stock and movement history in one transaction.

```sh
build/standalone-sdk/rustv test examples/database/lending.rv
```

A missing package archive removes its capabilities from the installed
profile. A missing SQLite adapter disables both database packages.
`--for full` checks the full SDK interface independently. Gitbox
storage still needs the full SDK.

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

For LDAP authentication, bcrypt, HS256 JWT, SAML or SMTP, build the [optional host service clients](../stdlib/service_clients/README.md). Run `make sdk-service-clients`. Use the OpenSSL command line for the independent integration tests. The packages use the existing SDK dependencies and install into `build/clients-sdk`. No extra Cargo download is needed.

You can check code using the documented SDK packages before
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
existing local databases through `use sdk sqlite;`. Full and standalone
kits share the [RustV adapter](../stdlib/sqlite_driver/README.md).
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

`make check-bootstrap` runs this comparison, checks type spellings, [function signatures](../tests/compiler/signatures.py) and diagnostic positions across all three compilers, and executes word count through the second compiler. Keep the Rust seed as a reproducible starting point and run the same language and diagnostic fixtures at each migration.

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
[sequence callbacks](../stdlib/modules/types/seq.rv). From the repository root,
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
The report also lists changes in generated Rust relative to the reference.
Use `--strict-reference` to fail on those changes, even when the current
stages agree.

The optional `--lint` compares diagnostics and exit codes across the
current stages and with the reference. Strict mode also fails on changed
reference lint reports. Use `--allow-added-lint CODE` for a new warning
that is part of a documented migration. Existing diagnostics still have to
match. A file that depends on types in another file can emit a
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

Use `python3 tools/check_edit_latency.py --reference OLD_DRIVER NEW_DRIVER`
to repeat the 468-edit benchmark with both compilers. It reports the
median, 95th percentile and maximum and returns a failure if any edit
on the new driver exceeds 50 ms. A document open is timed separately.
Choose `--limit MILLISECONDS` to use a different budget.

For a separate end-to-end native build comparison, run
`python3 tools/bench_project.py --samples 5 OLD_DRIVER NEW_DRIVER`.
Each trial generates the same 100 input files, starts with an empty
incremental cache, rebuilds unchanged and changes one method default.
It verifies the program's output after each build. JSON includes all
samples and medians for elapsed milliseconds, executable bytes and peak
memory in KiB (largest individual process on Linux and macOS, otherwise
`null`). Use `-O` to compare optimized applications.

### Startup for short commands

A standalone native program can run on the calling thread if all its source
files are RustV, it uses no `spawn` and it stays within the serial modules
of the [standalone kit](#build-a-standalone-command-sdk). These include
`std audio`, `std db`, `std env`, `std parquet`, `std syntax`, `std unicode` and `std url`. The
[synchronous export](cli.md#list-available-imports) has its own import list.
It can still suspend. RustV waits for a wakeup on the calling thread.
In this mode `sleep` pauses that thread, file operations run there and
`print` and `stderr` write directly. The entry point starts no scheduler.
The compiler chooses the runtime for the whole program. Adding `spawn`
anywhere in those sources starts workers on demand for child tasks.
The main function stays on the calling thread. Other workers handle
blocking operations while RustV schedules timers and runnable children.
Importing `std task`, `std parallel` or `std stats` selects the parallel driver even
without `spawn`. Groups, channels and table summaries can start work
while the main function waits. For example, run
`build/standalone-sdk/rustv run tests/programs/concurrency/task_stats.rv`
to summarize two columns in parallel.
`std io` and `std fs` also use RustV workers. A native RustV program can
use the same workers for `std net`, `std http`, `use sdk` packages and
Lantern callbacks. These imports require the full SDK. Tests and
applications embedded in a host keep their existing runtime and clock.

The native SDK uses RustV's scheduler by default. A portable SDK built
with [`--data-libs`](portable-sdk.md) includes a [shared host for native
callers](#native-io-buffers).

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
level 3. The [native reference](../tools/kernels/native_reference.rv)
is translated into Rust once before timing begins. The arithmetic loop
and a call to a helper compute the same result.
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

The host module brings `rustv_std::prelude::*` into scope and provides the selected standard modules under `rustv_modules`. For `use lantern;` it also supplies the `lantern` name. [The native host](../native/visual/lantern.rv) uses its own engine bindings. The playable documentation loads the same [RustV source](../native/lantern/controls.rv) in its interpreter. The bootstrap check compares the generated helpers across compiler stages.

## Multi-file applications and the Linux SDK

Use `rustv1 build -O main.rv -o app` or `build --optimize` to optimize
the application. The option belongs immediately after `build`. The backend
keeps integer overflow checks enabled in both modes. Optimization takes
longer to compile and helps with compute-heavy loops such as formatting
binary data. In 0.0.8, optimized SDK applications also drop debug sections
and retain function symbols for backtraces. Use the default build for
debugging. The precompiled SDK stays unchanged. A packaged compiler
tracks the selected mode in the executable's build receipt.

Pass all source paths in one invocation. Each file declares its own imports. Functions and records share an application namespace. The compiler emits each input file as a Rust module with explicit exports so the backend can partition code generation at file boundaries. Filenames determine module order, with the supplied path breaking ties. Reordering the same inputs preserves the module numbers that enter the executable. When the matched Rust backend supports parallel frontend queries, multi-file builds use up to eight available workers. A fresh incremental build requests at most four to leave room for the dependency graph. An existing incremental application or check directory uses the backend default, as do single-file builds. The backend still validates its cached work on every invocation. A direct Rust import selects Cargo for the whole application and the driver locates the manifest from the first source path on the command line.

```sh
build/rustv1 build main.rv helpers.rv -o build/app
```

On x86-64 Debian GNU/Linux, `make sdk-linux` creates `build/rustv-linux-sdk.tar.gz` with a static RustV driver, the matching Rust backend and LLD, GNU startup objects, the dynamic loader, native libraries and public Mozilla trust anchors. Extract it into an installation directory before building standard-only applications. Each resulting executable refers to that installation's absolute loader and library paths. Rebuild applications after moving the SDK. The kernel must support x86-64 Linux. DNS, networking, user configuration and credentials still come from the execution environment.

For a staged installation, set `RUSTV_RUNTIME_SDK=/opt/rustv` when compiling with the bundled backend. The compiler reads build inputs from its current installation and records the specified absolute path for the runtime loader, libraries, CA bundle and SDK assets. Install the matching SDK at that path on the target. Several applications can share it. The regression test builds the same sources using two different SDK mount points for one deployment path, compares the executable bytes, and runs the result.

On a repeated default Linux SDK build the driver checks the source paths and contents, output path, build environment and installed compiler and library file identities. It skips rustc and the linker when these inputs match and the executable's contents and permissions verify against a SHA-256 receipt. The driver stores the receipt in a Linux user extended attribute on the executable. It publishes a completed build and its receipt together. Copying the executable without extended attributes or using a filesystem without user extended attributes causes a rebuild. The executable runs either way.

Set `RUSTV_FORCE_REBUILD=1` to run the backend again and see its diagnostics. Direct Cargo imports, explicit Rust incremental builds and compiler or dynamic-loader overrides keep their existing build paths. [Driver regression tests](../tests/compiler/build_reuse.py)

A bundled build that imports Parquet links to `librustv_sdk.so` and Rust's shared standard library. Programs using smaller subsets can link SDK code from precompiled static libraries. The compiler and document converters stay in the SDK installation. A Linux executable built with the bundled backend still references the SDK loader even if its application code uses only the core library.

`make sdk-linux-full` includes the private Linux filesystem for sandboxed document conversion in `build/rustv-linux-full-sdk.tar.gz`. The packaging host needs Docker Buildx and access to Debian packages. Installed applications invoke the included Bubblewrap, resource limiter and converters directly. The full SDK also includes Git, Git LFS, a shell for configured token commands, Qt, a private TigerVNC display server and a private D-Bus daemon for desktop tray sessions. Document conversion requires kernel support for unprivileged user namespaces. The image's Debian package/version inventory is under `engines/usr/share/rustv-engine-packages.tsv` for the document layer and `engines/usr/share/rustv-runtime-packages.tsv` for the full environment.

### Component sources

Linux releases include source archives for the bundled Rust compiler and LLVM, the SDK’s locked Cargo dependencies, and the Debian source packages corresponding to its native libraries and Linux engines. The release’s `SOURCE-MANIFEST.json` records source versions, archive names, upstream locations and SHA-256 digests. Source files from RustV itself, including the build scripts and libgit2 patch, are in the version tag. Component notices are under `licenses/`, `backend/licenses/rust/` and `engines/usr/share/doc/` in the SDK.

Download all numbered third-party source parts from the same release. From the directory containing them, run:

```sh
mkdir upstream-sources
cat rustv-0.0.9-third-party-sources.tar.part-* | tar -x -C upstream-sources
```

To regenerate the source mirror, use the packaged SDK or its archive. The inventory reads installed Debian source metadata and resolves historical versions through the Debian snapshot archive. The mirror verifies every file against the manifest before writing the numbered assets.

```sh
python3 tools/release_sources.py inventory /path/to/full-sdk SOURCE-MANIFEST.json
python3 tools/release_sources.py mirror SOURCE-MANIFEST.json ./source-cache ./release-assets
```

Run `make check-sdk-linux-full` to unpack and test the release archive, including the Rust importer, virtual desktop, timer, vault, Git LFS and document engines. The standalone desktop fixture uses a host `gdbus` client to check the SDK’s StatusNotifierItem interface. The SSH fixture uses Paramiko, Git, Git LFS and OpenSSH tools on the test host. The Linux SDK tests use Bubblewrap to run an application build with an empty executable search path.

To measure [incremental compilation](#reuse-work-between-edits), compare a first build with a second build after editing a single input file. Use the same output path for both.
