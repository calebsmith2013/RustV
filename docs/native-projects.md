# Native RustV programs and Cargo projects

## Build a native RustV program

Use `build --native-host` for a tool that needs native platform types,
system bindings or explicit control of its entry point. The SDK links
`rustv_std` and `rustv_modules` and uses the importer beside the compiler.
A Cargo manifest and the game SDK are optional.

Save this file as `count.rv`. The first line selects the native profile.
The program uses the SDK's JSON decoder and the RustV runtime.

```text
use rust native;

fn count() -> result<int, text> {
    rustv_std::block_on(rustv_modules::json::rv_decode::<u64>("42".into()))
}

fn main() -> result<(), text> {
    println!("{}", count()?);
    ok(())
}

#[test]
fn reads_number() {
    assert_eq!(count().unwrap(), 42);
}
```

```sh
rustv build --native-host count.rv -o count
./count
rustv build --native-host count.rv --test -o count-tests
./count-tests
```

The program prints `42`. For a directory build, pass the directory name
and put the entry point in `main.rv`. Use `mod limits;` to load a sibling
`limits.rv`. An ordinary synchronous function `fn limit(int n) -> int` in
that file is available as `limits::rustv::rv_limit(n)`. Keep outputs
outside the source tree and rebuild the complete directory after editing
a sibling. Native code can use unsafe platform operations. Review the
lifetime, bounds and ownership rules of each foreign call.

Use the [Lantern and SDL host builds](lantern.md#build-with-the-rustv-engine-modules)
when the entry point needs the engine or SDL bindings.

## Porting a Cargo project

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

If your build tool immediately needs both representations, run
`rustv1 project import original -o port --keep-lowered`. The editable
files are unchanged. For each imported module, the importer also writes
the result of its round-trip check to `port/.rustv/lowered`, preserving
the relative path and `.rs` extension. This costs extra memory during
conversion and disk space for a second copy of the module text. The
snapshot excludes assets and manifests. It is safe to remove after use.

Use these outputs only with the matching import. Check the importer
identity, original content and corresponding `.rv` file before reusing
a result. Always lower overrides and edited modules separately. The SDK
ignores this snapshot on later imports, verification, staging and emission.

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

`verify` exercises lowering without running Cargo. With the
[standalone Lantern SDK](lantern.md#build-a-standalone-game-sdk) it checks
native declarations and compiles synchronous helpers with the adjacent
compiler. A successful check reports both module counts. A failed check
lists translation errors by source path. No generated tree is written.
Build the application to check native types and linkage. The same worker
limit applies to verification and module emission in the standalone kit.

Choose a directory of independent modules. Files that share declarations
in a single compilation unit must be passed to the compiler together.
For example, from a RustV checkout with its SDL submodule initialized,
check the adapters as a project and the portable kernels as one unit.

```sh
rustv1 project verify stdlib/rustv-sdl/port/adapter
rustv1 emit-sync --slices stdlib/rustv-sdl/port/src/*.rv -o build/sdl-kernels.rs
```

The full importer also provides `check`, `test`, `build` and `run` through
Cargo. As with Cargo itself, use these commands with trusted projects.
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

## Pin dependencies before building

To share a dependency resolution between machines or targets, generate the
source project's `Cargo.lock` before your first locked build.

```sh
rustv1 project generate-lockfile Game
rustv1 project build Game -- --locked
```

With a populated Cargo cache, use
`rustv1 project generate-lockfile Game -- --offline`. The command stages
the same modules and local dependencies as `project stage`, runs Cargo's
dependency resolver and writes the lockfile to `Game/Cargo.lock`. It works
with or without `RustV.toml`. It does not compile packages. Run it again
when you want Cargo to refresh the entire resolution, including dependencies
that were already pinned. Inspect the diff before committing the lockfile.
A failed resolution leaves the source lockfile intact.
Pending files use the reserved `.rustv-Cargo.lock-` prefix in the project
root and are excluded from Cargo staging. The command rechecks the source
immediately before publication, but does not lock out other tools writing
`Cargo.lock`.

Keep `.rustv/` out of version control. Edit source files and assets only in
the original directories. A successful refresh replaces the generated tree,
removes stale outputs and preserves timestamps for unchanged files. A failed
translation leaves the previous snapshot available. A simultaneous build of
the same project reports a busy workspace. A source `Cargo.lock` always wins.
If Cargo created a lockfile in the generated tree, the driver keeps it while
the generated manifest stays unchanged. Copy that lockfile to the source
project to pin those exact versions instead of refreshing the resolution.

On repeat builds the driver can reuse a previous native translation.
It checks a SHA-256 digest covering the entire RustV source and its
generated Rust file. A change to either file or the importer triggers
translation again. The compiler reports how many native modules it
reused. Ordinary RustV modules still run through the synchronous compiler.
Keep this generated workspace private to the project. Deleting the
generated tree also discards the translation cache.

For a dependency still written in Rust, leave its path out of the sibling
and mount lists. A relative dependency outside the staged packages in a
top-level `Cargo.toml` is resolved against its original directory, including
in temporary builds without `RustV.toml`. This also works for target
dependencies and workspace dependency tables. Source manifests stay
unchanged. Cargo runs from the original project for both staged and temporary
builds, so relative paths in its `.cargo/config.toml` still refer to local files.
Temporary builds also use an explicit workspace boundary, matching lockfile
generation. For a standalone package without a Cargo workspace, that boundary
excludes in-tree path dependencies so they retain standalone membership and
their dev-dependencies do not change the root lockfile. An existing Cargo
workspace retains its own membership. On Unix, a project with a non-UTF-8
directory name can generate a lockfile. A temporary build needs a UTF-8 `--target-dir` and UTF-8 paths to
external dependencies, since Cargo and Rust require UTF-8 paths for compiler
arguments and manifest entries.

## Reuse unit test dependencies

Choose one package and one unit test target. For a binary, use the
name from the Cargo manifest, which may differ from the package name.
For a library, replace `--test-bin example` with `--test-lib` on each
command. Keep a separate output directory for each selection. When
the package has development dependencies, prepare a separate test pack.

```sh
rustv1 project prepare port --pack ./unit-libs --package example --test-bin example
rustv1 project build port --pack ./unit-libs --package example --test-bin example --target-dir ./unit-out
rustv1 project test port --pack ./unit-libs --package example --test-bin example --target-dir ./unit-out --filter parser
```

`prepare` includes the target's development dependencies. `build`
compiles the actual harness without executing it. Use the same
`--target` for both steps to produce a foreign executable. `test`
executes the selected unit tests on the compiler host only. Omit
`--filter` to run that entire harness. A filter is a test name
substring, never a test runner switch. Changing it can reuse the same
output directory. Integration tests, documentation tests and custom
harnesses are outside this selection.

If the selected package declares no development dependencies, you
can run tests against its regular build pack. For example, with a pack
already prepared for `example`, use a new output directory and add
`--test-from-build` to each test command.

```sh
rustv1 project build port --pack ./app-libs --package example --test-lib --test-from-build --target-dir ./library-tests
rustv1 project test port --pack ./app-libs --package example --test-lib --test-from-build --target-dir ./library-tests --filter parser
```

This mode reuses the exact libraries, profile and features of the
prepared build. It requires a binding for the requested library or
binary and leaves the pack unchanged. Use a dedicated test pack for
any `dev-dependencies` declaration, including target-specific ones,
or to resolve dependencies specifically for a test profile.

The [pack requirements below](#reuse-compiled-dependencies) also apply
to tests. Application and test packs have separate identities, even
when a package's binary and library share the same name.

## Reuse compiled dependencies

The optional `--pack` workflow separates external dependency compilation
from editing a native project. Both project commands use the installed
`native_pack.py` and `native_pack.rv` helpers. Use Python 3.9 or later.
Python 3.9 and 3.10 use the SDK’s `rustv-import` to read TOML. Update
that executable with the helper. Python 3.11 and later use the built-in
`tomllib` module. No Python packages are required for this workflow.
The helper sorts keys in the local Cargo manifests it generates. After
updating the helper you may see a one-time rewrite. Switching interpreters
then keeps the same manifest bytes, including for projects that embed them.

Use a trusted SDK, project and pack. Build scripts and procedural macros run on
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
on the helper directly. These commands produce and consume a separate
pack.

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
Use `--jobs N` to allow up to four parallel SHA-256 readers when at least
two files totaling 8 MiB or more need checking. This also applies to
preparation and library exports. The default and `--jobs 1` read serially.
A changed lockfile, manifest, vendor tree, compiler,
profile or feature selection requires a fresh pack and output directory.

### Reuse a pack after version changes

If only the version of a workspace member and its matching lockfile
entry changed, prepare a new pack from the old one. Update the project
files first. Supply the **previous** version of each changed member.

```sh
rustv1 project prepare port --pack next-libs --reuse-pack libs \
  --previous-version example=1.0.0
rustv1 project build port --package example --pack next-libs --target-dir next-output
```

Repeat `--previous-version NAME=VERSION` for multiple members. The
refresh inherits the old package selection, features, profile, target
and compiler requirements. Use the original build options when consuming
the new pack. Neither Cargo nor project build scripts run during the
copy. The next build compiles local code with the new versions. A pack
with precompiled workspace libraries needs its original external recipe
and the workspace export helper. Refreshing it copies external inputs
only. Export the local libraries again after the build.

If the old pack has a saved `target-sdk.version` for a pinned target,
the new one carries it forward byte for byte. This allows a later build
to check the original platform even after a compatible library update.
Keep the original compiler and platform requirements in mind. Copying a
pack does not establish compatibility with a different toolchain.

Use literal versions on separate lines in the member manifests and the
matching Cargo-generated lockfile. The helper reverses these substitutions
in memory and requires the original hashes of every manifest, the lockfile
and the vendor tree. It verifies the copied libraries before publishing
the directory. Keep the old pack available. An existing output, different
dependency graph, ambiguous package, inherited version or additional
manifest edit requires a different destination or normal preparation.

### Dependency pack contents and limits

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

### Smaller development binaries

To remove symbols from an executable built with an existing development
pack, pass `--strip-symbols` to `project build`. This can reduce file size
at the cost of less information in stack traces. Omit the flag on the
next build to restore the project's normal development settings.

For frequent builds, you can optimize the reusable dependencies for size
once. Prepare a separate pack and repeat `--compact` when using it.

```sh
rustv1 project prepare port --package example --pack ./small-libs --compact
rustv1 project build port --package example --pack ./small-libs --compact --target-dir ./small-out
```

Preparation sets Cargo's [development profile override](https://doc.rust-lang.org/cargo/reference/profiles.html#overrides)
for non-workspace dependencies to `opt-level = "s"`. It may take longer.
An explicit per-package override still takes precedence. The build
strips symbols and keeps the application's own optimization settings.
Kits with workspace library export also optimize the packages selected
for export. Size savings depend on the linker and how much generic code
is compiled in the application. Measure the resulting file on each target.

Choose one of these options for development builds. Neither applies to
release or unit test profiles. Use ordinary packs without either option
when debugging with symbols.

### Platform library inputs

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

Write the type before a function parameter or named field. This works
in structs, unions and enum variants, including declarations with a
`where` clause. Tuple fields have only types. Construct and match a
variant by its field names.

Save this example as `reading.rv`.

```text
use rust native;

enum Reading<T> where T: Copy {
    Offline,
    Sample { int sensor, T value },
    Pair(T, T),
}

fn sample(Reading<u16> reading) -> option<(int, u16)> {
    match reading {
        Reading::Sample { sensor, value } => some((sensor, value)),
        Reading::Pair(first, _) => some((0, first)),
        Reading::Offline => none(),
    }
}

fn main() {
    let reading = Reading::Sample { sensor: 7, value: 42 };
    assert_eq!(sample(reading), Some((7, 42)));
    assert_eq!(sample(Reading::Pair(5, 6)), Some((0, 5)));
    assert_eq!(sample(Reading::Offline), None);
}
```

Run `rustv project lower reading.rv` to see the generated source. The
`sensor` field becomes `sensor: u64`. The expressions in the match keep
their original names. A field already written as `sensor: int` is also
accepted. Use the native spelling inside macros such as `assert_eq!`.

The same rule applies to `union Word { int number, [u8; 8] bytes }`.
Reading a union field still requires an unsafe block. Prefer a tagged
enum when the consumer needs to know which value is present.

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
