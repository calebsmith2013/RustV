# Porting a Cargo project

Use `rustv1 project` to migrate a Cargo tree incrementally. Each module can
use ordinary synchronous RustV or the explicit native profile. This workflow
keeps Cargo dependencies, platform bindings, build scripts and the existing
test suite available while you move algorithms into portable RustV.

For a standalone crate root that uses only the standard library or
installed SDK crates, [compile a Rust host](portable-sdk.md#compile-a-rust-host)
directly with the portable driver. The same command can link
a synchronous RustV module on several targets.

## Import and verify

The SDK's `rustv1` and `rustv-import` executables belong together. The
following commands assume both are installed and `rustv1` is on your path.
Choose an input containing the whole workspace. For local dependencies in
neighboring folders, import each one separately and list it in `RustV.toml`.

```sh
rustv1 project import original -o port
rustv1 project verify port
rustv1 project emit port -o generated
rustv1 project test port -- --offline --locked
```

Import translates UTF-8 `.rs` files to editable `.rv` sources. It parses the
syntax before changing a type, parameter, pattern or call. Each imported
module must lower back to its input bytes, including comments and line
endings. An import reuses the syntax tree when a conversion step restores
the same text. A syntax error or ambiguous rewrite stops the import.

Multi-file conversions use up to four workers by default, limited by
available CPUs and the number of modules. Set `RUSTV_PROJECT_JOBS` to an
integer from 1 to 32 to choose the worker limit. Use 1 for serial
conversion on memory-constrained machines. This setting controls import,
verification, emission and project staging, independently of Cargo's
`--jobs`. Diagnostics stay in sorted path order. A translation error
leaves the previous staged project in place.

Both import and emit require a new output directory. They copy supporting
files, preserve executable permissions and skip `.git`, `.rustv`, `target`,
`node_modules` and `__pycache__`. A symlink or a collision between paired
source names is an error. Check the input for private data before sharing
an output tree. Use `project emit port -o generated --modules-only` to
generate just the source modules without copying assets.

`verify` exercises lowering without running Cargo. It checks source syntax
and conversion, while `check`, `test`, `build` and `run` invoke real Cargo
commands. As with Cargo itself, use these commands with trusted projects.
Arguments after the first `--` go to Cargo. The cache is in `port/.rustv/target`.
To choose a different cache, pass Cargo an absolute `--target-dir`. The
driver scopes this option to the outer build, so a test that builds another
project can use that project's own cache.
The executable launched by `run` sees the original port directory as its
working directory. By default the emitted sources live in a temporary tree.

## Local dependencies and stable build paths

Suppose `Game/Cargo.toml` imports an adjacent `Renderer` through
`path = "../Renderer"`. Add this file to `Game/RustV.toml`.

```toml
[workspace]
siblings = ["Renderer"]
```

If the manifest instead uses `path = "renderer_api"`, place the adjacent
project inside the generated game directory with this mapping.

```toml
[workspace.mounts]
renderer_api = "Renderer"
```

Each name identifies one directory. Use immediate neighbors containing
`Cargo.toml` and RustV sources. List every required neighbor explicitly.
The driver does not recursively load their `RustV.toml` files. A mount
cannot replace a directory already in the project. Symlinks and paths
containing separators are rejected.

```sh
rustv1 project stage Game
rustv1 project check Game -- --offline
rustv1 project test Game -- --offline --locked
```

`stage` prints the path to the generated Cargo package. It works without
configuration too. With `RustV.toml`, each check, test, build or run refreshes
`Game/.rustv/generated/Game` before starting Cargo. A file containing just
`[workspace]` enables stable paths for a standalone project. This also lets
programs use `CARGO_MANIFEST_DIR` to find assets after a build. The generated
top-level packages each have an explicit Cargo workspace boundary.

Keep `.rustv/` out of version control. Edit source files and assets only in
the original directories. A successful refresh replaces the generated tree,
removes stale outputs and preserves timestamps for unchanged files. A failed
translation leaves the previous snapshot available. A simultaneous build of
the same project reports a busy workspace. A source `Cargo.lock` always wins.
If Cargo created a lockfile in the generated tree, the driver keeps it while
the generated manifest stays unchanged. Copy that lockfile to the source
project to pin those versions permanently.

For a dependency still written in Rust, leave its path out of the sibling
and mount lists. A relative dependency outside the staged packages in a
top-level `Cargo.toml` is resolved against its original directory. This also
works for target dependencies and workspace dependency tables. Source
manifests stay unchanged. Cargo runs from the original project so relative
paths in its `.cargo/config.toml` still refer to local files.

## Reuse compiled dependencies

The optional `--pack` workflow separates external dependency compilation
from editing a native project. Both project commands use the installed
`native_pack.py` and `native_pack.rv` helpers. Use Python 3.11 or later and a
trusted SDK, project and pack. Build scripts and procedural macros run on
the host. A checksum detects changed files but does not establish the
identity of the publisher.

Use one Cargo workspace with a lockfile. Fetch locked sources on the
preparation machine if needed. The commands run Cargo offline. Keep the
library and output directories outside the project. These paths are
relative to the directory where you run the commands.

```sh
rustv1 project prepare port --pack ./libs --package example
rustv1 project build port --pack ./libs --package example --target-dir ./local
```

Both commands stage the current project and hold its workspace lock for
the operation. After editing a source file, repeat just the build command.
A missing helper or incompatible pack stops the command. Plain
`project build port -- CARGO_ARGS` retains the usual Cargo behavior.

For build drivers that already stage the sources, use the same options
on the helper directly. For example, in a kit with Python 3.11 available,
these commands produce and consume a separate pack.

```sh
kit=/absolute/path/to/sdk
staged=$("$kit/rustv1" project stage port)
python3 "$kit/native_pack.py" prepare "$staged" --pack ./other-libs --package example
python3 "$kit/native_pack.py" build "$staged" --pack ./other-libs --package example --target-dir ./other-output
```

Pass `--bundled` to both steps to select a kit's embedded Rust compiler
and Cargo. On macOS, the helper also locates the kit's LLVM library for
the compiler's linker and symbol tools. The setting is local to the build.
Without `--bundled` both tools come from the environment. Add `--target TRIPLE`
for one installed backend target. Supply its normal linker, SDK and native
tools. Repeat `--package` for multiple packages. Use the same package order,
`--features`, `--target` and `--release` selections in both commands.
`--jobs` can change independently.

To prepare several packs from the same staged workspace, pass an
optional `--target-dir ./prepare-cache` to each `prepare` command.
Start with an empty directory. Keep it separate from the application
output directory and from the packs. Cargo can then reuse unchanged
dependencies when selecting another package. The preparation cache
is local to the build machine. Keep the native toolchain and its inputs
stable and use a fresh cache after changing platform libraries.
Omit this flag on `prepare` to discard intermediate files automatically.

Preparation substitutes inert targets for the application's sources and
build scripts. It collects the external libraries Cargo selected, including
transitive dependencies, host macros and native archives. The pack contains
compiled code, a binding table and input hashes. Keep any redistribution
of compiled dependencies consistent with your project's licensing and
privacy requirements. Debug builds may embed local paths.

Move the complete pack to another directory or a machine with the same
host, compiler, Cargo, target and build settings. If calling the helper
directly, refresh the stage after editing. The build keeps its own Cargo
home, manifest copies and output cache. The example produces
`local/debug/example` on a Unix host. Keep this local cache private to
one trusted project. On POSIX systems with precise change times, the
adapter can reuse verification of unchanged files. It rechecks directory
entries on every build. A fresh output directory always verifies every
library. An explicit target adds its triple before the profile.
Use `--jobs N` to allow up to four parallel SHA-256 readers when at least
two files totaling 8 MiB or more need checking. This also applies to
preparation and library exports. The default and `--jobs 1` read serially.
A changed lockfile, manifest, vendor tree, compiler,
profile or feature selection requires a fresh pack and output directory.

This workflow covers normal application builds. Use regular project
commands to run tests. Keep local external path dependencies under a
workspace-level `vendor` directory, outside the workspace membership.
All member projects must live inside the staged root. The pack handles
Rust libraries and native archives in Cargo's output tree. It also
supports target import libraries that ship inside a dependency, such
as the Windows GNU archives. Only `.a` and `.lib` files in a directory
that the dependency declared to Cargo and the application selected
are copied from package sources.

During a packed build, local build scripts can read `RUSTV_PACK_LIBS`.
It points to the verified library directory of the selected pack.
For example, a Windows program may need to copy a runtime DLL from
an output directory under `$RUSTV_PACK_LIBS/native/` next to its executable.
Look up the expected filename and target architecture each time.
The numbered subdirectories can change between packs.

For platform libraries outside the build tree, set the target's absolute
pkg-config sysroot for both commands. For example, export
`PKG_CONFIG_SYSROOT_DIR_x86_64_unknown_linux_gnu=/opt/linux-sdk`.
The pack records library search directories relative to that root.
Supply the matching platform SDK on the build host, at its local path.
The pack includes no system libraries. A different root requires a new
output directory. Other external search directories are rejected.

If an external package declares Cargo `links`, each local build script
receives its own dependency metadata through `DEP_*` variables. The pack
can carry simple values, individual files and JSON arrays of absolute
file paths. File inputs must be inside the declaring package's source
or output directory, or in a native provider's selected Cargo output.
An external package can forward a native library directory and an
`include` or `headers` tree containing header files. RustV copies the
selected libraries and declared headers without copying intermediate
objects. Review third-party files before sharing a pack.
Use the normal Cargo build for other native search paths, directory
trees, compound paths or metadata that needs the original source tree.

### Precompile workspace libraries

When an application depends on stable workspace libraries, you can save
them in a new, self-contained pack with the external dependencies. Start
with a working dependency pack. Suppose `example` uses `util` which in
turn uses a second workspace library called `leaf`. Select both by Cargo
package name. Run these commands from the directory containing `port`.

```sh
rustv1 project build port --pack ./libs --package example --target-dir ./producer \
    --export-pack ./with-libraries --precompile util --precompile leaf \
    --library-key "$INPUT_DIGEST"
rustv1 project build port --pack ./with-libraries --package example \
    --target-dir ./consumer --library-key "$INPUT_DIGEST"
```

Set `INPUT_DIGEST` to the lowercase hexadecimal SHA-256 digest of your
project's additional build inputs. Include files outside the selected
packages, relevant environment settings and external code generator
versions. Hash a stable description of the inputs on both machines.
Do not reuse a constant when these inputs can change. Keep libraries
with machine-specific, time-dependent or untracked build inputs in the
ordinary dependency build.

The first command runs local build scripts and compiles the application
normally. It copies the dependency pack and the requested library archives
into a new directory. On macOS and Linux, the exporter asks the system
copy tool to share disk blocks when it supports copy-on-write cloning.
This includes rebuilt libraries and archives reused from an earlier
export. A filesystem or tool without cloning support uses ordinary
copies, so allow enough space for both packs. Edits to either copy
leave the other one intact. The second command uses
the exported libraries directly. Their build scripts do not run. You can
edit the application without rebuilding these libraries. RustV checks the
key, the contents of each staged library package, and the original pack
inputs and archive hashes.

If the producer only needs to refresh the pack, add `--libraries-only`
to the first command. Cargo builds the requested library targets and
their build scripts. It skips the application, its build script and
its test harness. Keep the original application selection, features and
target so RustV can validate the dependency recipe. Only the producer
invocation selects the libraries as Cargo's primary packages. Use the
ordinary export if a library changes its behavior when built as a
primary package. Build the consumer separately to verify the final link.

If you edit `util` frequently, you can give `leaf` its own key within
the same export. Include the selected package names when computing each
key, even if both selections have identical external inputs. Use the
extra key on the consuming build to compile `util` from the current
sources with the prebuilt `leaf`.

```sh
rustv1 project build port --pack ./libs --package example --target-dir ./producer \
    --export-pack ./grouped --precompile util --precompile leaf \
    --library-key "$INPUT_DIGEST" --library-group "$LEAF_DIGEST=leaf"
rustv1 project build port --pack ./grouped --package example \
    --target-dir ./editing-util --library-key "$LEAF_DIGEST"
```

Each `--library-group` takes a distinct lowercase SHA-256 key followed
by `=` and comma-separated package names. A group must contain a
nonempty proper subset of the exported libraries and every local
dependency of the libraries it keeps. You can repeat the option. The
export stores one set of archives. Each selection has its own bindings
and needs a separate target directory. Source checks apply to the
retained packages. The archive checks still cover the entire pack.
This also works with native unit test packs when the kit supports them.
To add groups to a previous export, use the refresh command below with
the group options and a fresh destination.

When only `util` changed, you can also refresh the export without
recompiling `leaf`. Supply the original group key and package list
alongside the new key for the complete set. Use a fresh destination.

```sh
rustv1 project build port --pack ./grouped --package example \
    --target-dir ./refresh-util --export-pack ./refreshed --libraries-only \
    --precompile util --precompile leaf --library-key "$CURRENT_INPUT_DIGEST" \
    --library-group "$LEAF_DIGEST=leaf" --reuse-library-group "$LEAF_DIGEST"
rustv1 project build port --pack ./refreshed --package example \
    --target-dir ./consumer --library-key "$CURRENT_INPUT_DIGEST"
```

`--reuse-library-group` takes one existing group. Its sources, key,
package names and recorded bindings must match. Newly exported packs
record the exact archive for each package. An earlier pack can supply
an archive through an unambiguous direct binding. Indirect libraries can
also be reused when every package has exactly one standard Cargo output
such as `libleaf.rlib` in the verified export. If that information is
missing or a retained input has changed, refresh from the original
dependency graph with `--rebuild-libraries`.

Only the exported pack is needed on the build machine. After a library
edit, request the original dependency graph in a separate output directory.
The local build scripts run again and the external archives stay prebuilt.

```sh
rustv1 project build port --pack ./with-libraries --package example \
    --target-dir ./from-source --rebuild-libraries
```

To refresh the export, repeat the command with a new destination and a
key computed from the current inputs. This can reuse the local outputs
just built in `./from-source`.

```sh
rustv1 project build port --pack ./with-libraries --package example \
    --target-dir ./from-source --rebuild-libraries --export-pack ./updated \
    --precompile util --precompile leaf --library-key "$CURRENT_INPUT_DIGEST"
```

RustV checks the saved `dependencies.json` against its digest in
`pack.json` before a source rebuild. Older exports without that
manifest need the original dependency pack for a source rebuild.
Kits that supply a verified `target-sdk.version` also carry it forward
when exporting workspace libraries. Keep it alongside `pack.json`.

When your kit also includes native unit test packs, export libraries
from a test pack with `build --test-bin NAME` or `build --test-lib`.
Select the same package and test target on the consuming `build` or
`test` command. Both commands accept a matching `--library-key` to
use the saved libraries or `--rebuild-libraries` to compile local edits.
Only `build` can export libraries. A test pack can bind an unconditional
development dependency directly to the harness. Other targets in the
same package keep their normal dependencies.

Use ordinary, featureless `lib` or `rlib` packages in separate directories.
Include all their local dependencies. Edges to these libraries must be
unconditional, unrenamed and nonoptional. Build
dependencies, packages declaring `links`, and procedural macros belong
in the ordinary build. Keep the same target, compiler, features and
profile on both machines. Exported archives can contain project code
and local paths. Use trusted, private packs and review their contents
before sharing them.

## Show editor locations

Use Cargo's short format for one-based file, line and column locations.

```sh
rustv1 project check Game -- --offline --message-format=short
```

For a diagnosed module in the current project, the driver regenerates its
source map on demand. Native profile positions follow the declarations and
calls through translation. For an ordinary RustV module, the driver reports
the innermost matching expression or identifier. If the file has changed
since the build, the reported location may still refer to the generated
`.rs` file. The same applies to dependencies outside the current project
and code without a source location. Set `RUSTV_RAW_ERRORS=1` to see the
original compiler output. Cargo's human and JSON formats are unchanged.

## Replace a module

Suppose the imported binary is a small game. Replace `src/score.rv` with
ordinary RustV. The compiler processes each such file independently with
[`emit-sync`](embedded.md), including its own runtime and types.

```rustv
fn score(int points) -> int {
    let mut turns = [points; 2];
    turns[1] += turns[0];
    return turns[1];
}
```

Keep the Cargo entry point in `src/main.rv`. This file uses the native
profile, selected by the exact first line `use rust native;`. The
declaration `mod score;` loads the ordinary module generated above.

```text
use rust native;
mod score;

fn read(list<int> values) -> option<int> {
    values.into_iter().next()
}

fn main() {
    let points = unwrap_or(read(list![7]), 0);
    println!("{}", score::rustv::rv_score(points));
}
```

Run `rustv1 project run port -- --offline --quiet` to print `14`.
Ordinary functions and records appear under `rustv` with an `rv_` prefix.
Fields have a `p_` prefix. Use `rustv1 project lower port/src/score.rv`
to inspect an interface. For a single Rust file, run
`rustv1 project translate original/src/main.rs` to preview its translation.

## Work with borrowed bytes

A synchronous RustV file with a `use native;` import and an explicit
`export fn` selects the slice backend in a Cargo project. This lets the caller lend a file
buffer or image to a function without copying it into a RustV collection.
For example, save this as `src/scan.rv`.

```rustv
use native;

export fn count_zeros(native.View data) -> int {
    let mut count = 0;
    for i in 0..native.length(data) {
        if native.u8(data, i) == 0 { count += 1; }
    }
    return count;
}
```

Add `mod scan;` to the native-profile entry point and call
`scan::rustv::rv_count_zeros(&bytes)`. The generated wrapper accepts a
`&[u8]` and returns a `u64`. To change a caller's bytes, declare a
`native.Buffer` argument and pass a mutable slice. Only exported functions
cross this boundary. You can also generate an individual module with
`rustv1 emit-sync --slices src/scan.rv -o scan.rs`.

The zero counter also works in a `#![no_std]` crate. The slice backend
automatically leaves out unused hosted math routines. See the
[native interface](native.md#call-from-a-safe-rust-host) for the limits.

### Combine borrowed input with text and callbacks

For a Rust caller that needs strings, collections, callbacks or other
RustV values, use ordinary functions throughout the file. The generated
module exposes the safe window types under `rustv::native`. This example
reads one scalar from a borrowed byte slice and returns an owned label.

```rustv
use native;
use std text;

fn initial(native.View bytes, fn(int) -> bool accept) -> option<text> {
    let some(code) = native.utf8_codepoint(bytes, 0) else { return none(); };
    if !accept(code) { return none(); }
    let mut out = "";
    text_push_codepoint(out, code);
    return some(text.upper(out));
}
```

With the source in `src/label.rv`, the native caller can write
`let input = label::rustv::native::View::Read(name.as_bytes());` and then
`let key = label::rustv::rv_initial(input, |c| c != 32);`. Wrap mutable
bytes with `native::Buffer::new(&mut bytes)` inside the generated
namespace. Numeric windows use the corresponding `F32View`, `F64View`
or `U32View` and buffer types. Rust checks the lifetime of the original
slice. A returned window cannot outlive its input.

You can also generate this version with plain `rustv1 emit-sync`.
Keep functions for C or `--slices` in a separate module with exportable
signatures. The C interface still accepts its fixed set of value types.

## Native profile

Native functions use type-first parameters and fields wherever supported.
Type aliases include `int` for `u64`, `text` for `String`, `list<T>` for
`Vec<T>`, `map<K,V>` for `BTreeMap<K,V>`, `set<T>` for `BTreeSet<T>`,
`option<T>` for `Option<T>` and `result<T,E>` for `Result<T,E>`.
Calls include `len(items)`, `push(items, value)`, `some(value)`, `none()`,
`ok(value)`, `err(error)` and `await_rust(future)`. Macro tokens keep
their original syntax. Raw identifiers protect names such as `r#len`
that refer to user functions.

The native profile preserves Rust ownership, borrowing, trait dispatch,
unsafe blocks, platform conditions and procedural macros. It depends on
Rust and Cargo. Native modules may require target-specific tools and are
outside the portable interpreter and Web SDK. Ordinary RustV files use
their usual value semantics. Move a module at a time, keep its boundary
small, and compare observable behavior with the original tests. For
standalone functions in the portable subset, use the
[function importer](rust-import.md#porting-functions-from-a-larger-module).
