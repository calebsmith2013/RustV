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
for one installed backend target. With `--bundled`, the helper looks for
a matching prebuilt cross runtime in the running kit. In its absence,
supply the target's normal linker, SDK and native tools.
Repeat `--package` for multiple packages. Use the same package order,
`--features`, `--target` and `--release` selections in both commands.
`--jobs` can change independently.

To build just one application from a larger dependency pack, add
`--subset` to the build. Prepare with explicit workspace member names.
Qualify each feature with its package name and repeat the features for
the packages you keep.

```sh
rustv1 project prepare port --pack ./suite --package reader --package chart \
    --features reader/view,chart/view
rustv1 project build port --pack ./suite --subset --package reader \
    --features reader/view --target-dir ./output
```

The external libraries retain the features compiled for the whole suite.
If you need the dependencies resolved for just one package, prepare a
separate pack. RustV checks each local unit's features, including those
of shared workspace libraries. A selection that changes them fails.
Only the selected applications and their local dependencies need their
system library directories. Use a separate `--target-dir` if you omit a
platform sysroot used by the full build.

With a kit prepared using `--prebuilt-runtime --embed-cargo`, select an
installed foreign platform using `--bundled` and its target triple.
Start a fresh output directory when switching from a system linker
to a prebuilt runtime. The following example runs on another host
such as macOS.

```sh
target=x86_64-unknown-linux-gnu
kit/rustv1 project prepare example --package example --pack ./libraries \
    --target "$target" --bundled
kit/rustv1 project build example --package example --pack ./libraries \
    --target "$target" --bundled --target-dir ./cross-output
```

You can also choose `--sdk-root kit/targets` in a multi-target kit or
`--sdk-root kit` when `sdk.version` is beside the driver. An explicit
root takes precedence. Keep the project, libraries and output outside
that directory. A host build keeps its ordinary linker.

For a target missing from the receiving kit, use
[`targets --export`](portable-sdk.md#export-prebuilt-targets) on a producer
with a prebuilt runtime. The receiving kit must match its host, Rust
compiler and RustV version. This alternative starts in a parent directory
containing the project and the two kits.

```sh
target=x86_64-unknown-linux-gnu
producer/rustv1 targets --export ./platforms --target "$target"
kit/rustv1 project prepare example --package example --pack ./libraries \
    --target "$target" --sdk-root ./platforms
kit/rustv1 project build example --package example --pack ./libraries \
    --target "$target" --sdk-root ./platforms --target-dir ./cross-output
```

`--sdk-root` implies `--bundled` and requires an explicit target. Keep the
platform export and project libraries in separate directories. Both can
move between preparation and the first build. Subsequent builds at a new
platform path need a fresh output directory. A pack prepared with
`--sdk-root` requires the same platform inputs at build time. The original
kit and its export can use each other's packs. A library pack prepared
with an ordinary installed Cargo target can also use a matching export.

A native pack can survive a RustV library update. Keep the new
`target-sdk.version` beside `pack.json`. This copy of the original
platform manifest lets the driver verify a replacement with the same
compiler, flags, Rust standard libraries, runtime and file names. Only
the contents of the RustV module, standard and package archives may
differ. Use a fresh output directory for the changed platform.

For an older pack, copy the **original** target's `sdk.version` into the
pack as `target-sdk.version` before upgrading. Both installed and exported
manifests work. The file must reproduce the original pack fingerprint.
If you no longer have that manifest, keep the original SDK or prepare a
new pack with the updated SDK. Exact matches do not need the copy.

The host still builds and runs the project's build scripts and procedural
macros. The target uses the selected standard library and runtime with the
kit's LLD unless you set `CARGO_TARGET_<TRIPLE>_LINKER`. A project with C
sources can still need a C toolchain during preparation. Supply any other
platform headers and libraries required by your project, including the
Apple SDK for Apple targets.

Windows GNU targets prepared with `--prebuilt-runtime --embed-cargo` also
carry a small host resource compiler. Native pack commands set
`RC_x86_64_pc_windows_gnu` for Cargo build scripts such as `embed-resource`.
The adapter accepts the input, output, include directories, defines and
code page used to create x86-64 COFF resources. Scripts can use project
headers, icons, version data and application manifests. The export does
not contain the Windows SDK headers. Set `RC` or a target-specific
`RC_<triple>` to select a different compiler. Older exports keep using
the host tools until regenerated.

The same setup supplies the x86-64 Windows GNU import tool for
[`raw-dylib`](https://doc.rust-lang.org/reference/items/external-blocks.html#the-link-attribute).
When using `--sdk-root`, the adapter passes definitions to the
receiving kit's LLD with paths intact. This works for dependencies
and local packages even when the pack directory contains spaces.
Set [`-C dlltool=PATH`](https://doc.rust-lang.org/rustc/codegen-options/index.html#dlltool)
in your target Rust flags to keep using a specific tool. Selecting
a custom final linker alone leaves this import step in place.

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
