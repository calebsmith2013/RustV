# Native toolchain and Rust interoperability

## Application builds

`make compiler` builds the Rust seed, the compiler components written in RustV, and the host's standard libraries. Cargo uses the workspace lockfile under `stdlib/`. The Linux build needs GNU Make 4.3+, Git, Python 3.11+, rustc and Cargo from the same toolchain, a C compiler, an archiver, pkg-config, libc, OpenSSL and ALSA development files.

During SDK construction the builder verifies the `libgit2-sys` source archive against its Cargo.lock SHA-256 and applies RustV's checkout permissions and SSH trust-file patches in a private build directory. Cargo compiles that copy. Gitbox selects Git-style modes for account clones, external HTTP clones and fast-forwards, letting the kernel apply the user's umask and default ACLs in one checkout operation. A fresh anonymous HTTPS clone uses the stock libgit2 modes, matching upstream's built-in HTTPS transport. The SDK's `sources/libgit2-sys-*/` directory includes the original source archive, patches, license and checksums. Application builds use the resulting precompiled library. [Checkout patch](../tools/patches/libgit2-worktree-mode.patch) · [SSH trust-file patch](../tools/patches/libgit2-known-hosts.patch)

`rustv1 build program.rv -o program` emits the application as Rust and invokes rustc. Runtime, Lantern and standard module implementations are already compiled. Programs pay for native code generation, applicable generic instantiations and linking. A standard-only build can run offline with the SDK and matching host Rust toolchain. Playback uses a separate precompiled library so a WAV converter can run without opening a sound device.

`make sdk` writes `build/rustv-sdk.tar.gz`. Extract the archive into one directory and run its `rustv1` there or by absolute path. Keep the archive's directory structure together. `sdk.version` records the exact rustc revision, host and library hashes. Build a new SDK for each supported host/toolchain pair. Compiled applications can be moved independently and use the target's normal system libraries.

## Requiring precompiled dependencies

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

Pass a supported `.rs` file to the same build command. The driver runs the adjacent `rustv-import` binary, reads its RustV output, and builds it alongside any `.rv` inputs. A translation error includes the Rust input location and stops the build. Cargo is needed to assemble the importer from source. The installed Linux SDK can translate and build a supported program with an empty executable search path. [Supported syntax and Gitbox example](rust-import.md)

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

```rust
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

[SQLite snapshots](sqlite.md) provide parameterized, read-only queries on
existing local databases through `use sdk sqlite;`. The SDK builds the
SQLite engine and Rust adapter together.

`use sdk gitbox_storage;` imports a precompiled package from the installed SDK. The compiler passes its rlib directly to the matched backend. The Rust type and calling conventions above apply, including `await_rust` for a package function returning a future. A project can combine SDK packages with `use rust` dependencies. A package name must have one resolution method throughout a build. The compiler reports a missing installed package before invoking the backend.

The Gitbox package ships `packages/gitbox_storage.sha256` alongside its compiled library. This lists `training_text.rv` and the Rust and RustV inputs under `storage/`. To check a source tree against an unpacked SDK, run `(cd ports/gitbox && sha256sum --check "$RUSTV_SDK/packages/gitbox_storage.sha256")` with an absolute `RUSTV_SDK` path. Rebuild the SDK after editing these inputs.

## Bootstrap

The Rust seed emits the scanner, record-layout parser and renderer, binary-expression parser, and type parser from `compiler/*.rv`. Stage one runs those components when compiling applications. RustV's binary-expression parser implements precedence and left associativity, including short-circuit expressions. The RustV type parser resolves built-ins, nested collection and result types, and qualified standard, Lantern and Rust crate types to their Rust representations. It reads the shared token list and returns the next token position so malformed types retain their source location. The Rust driver still handles primary expressions, statements, scope checks, file I/O and backend invocation. Rust checks the resulting program's types.

`make check-bootstrap` builds a second compiler using the regenerated components, compares their second- and third-stage output byte for byte, compares type spellings and malformed-type diagnostics across all three compilers, and executes word count through the second compiler. It also checks that the RustV research scanner shipped in Gitbox’s precompiled storage package translates identically under the seed and the rebuilt compiler. Full self-hosting requires moving the remaining parser, semantic checks, emitter and driver into RustV. Keep the Rust seed as a reproducible starting point and run the same language and diagnostic fixtures at each migration.

## Compile speed

`make bench` times seven native builds per workload after a warm-up, then runs 2,000 sleeping children alongside a busy child. On Linux it samples process threads and resident memory. Run it after the SDK build on an otherwise idle machine. Measure cold SDK installation, first external Cargo build, source-only rebuild and warm native compilation separately. The V comparison in the initial study used V 0.5.3's default backend. Equivalent applications and matching cache conditions are needed for comparisons.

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

`emit-module` can translate RustV modules with standard-library imports for inclusion in a Rust crate. The host crate supplies the corresponding RustV libraries and prelude. The Gitbox SDK builds its text-decoding policy this way and compares the generated module across bootstrap stages.

## Multi-file applications and the Linux SDK

Pass all source paths in one invocation. Each file declares its own imports. Functions and records share an application namespace. The compiler emits each input file as a Rust module with explicit exports so the backend can partition code generation at file boundaries. Filenames determine module order, with the supplied path breaking ties. Reordering the same inputs preserves the module numbers that enter the executable. When the matched Rust backend supports parallel frontend queries, multi-file builds use up to eight available workers. Single-file builds retain the backend default. A direct Rust import selects Cargo for the whole application and the driver locates the manifest from the first source path on the command line.

```sh
build/rustv1 build ports/gitbox/*.rv -o build/gitbox
```

On x86-64 Debian GNU/Linux, `make sdk-linux` creates `build/rustv-linux-sdk.tar.gz` with a static RustV driver, the matching Rust backend and LLD, GNU startup objects, the dynamic loader, native libraries and public Mozilla trust anchors. Extract it into an installation directory before building standard-only applications. Each resulting executable refers to that installation's absolute loader and library paths. Rebuild applications after moving the SDK. The kernel must support x86-64 Linux. DNS, networking, user configuration and credentials still come from the execution environment.

For a staged installation, set `RUSTV_RUNTIME_SDK=/opt/rustv` when compiling with the bundled backend. The compiler reads build inputs from its current installation and records the specified absolute path for the runtime loader, libraries, CA bundle and SDK assets. Install the matching SDK at that path on the target. Several applications can share it. The regression test builds the same Gitbox sources using two different SDK mount points for one deployment path, compares the executable bytes, and runs the result.

On a repeated default Linux SDK build the driver checks the source paths and contents, output path, build environment and installed compiler and library file identities. It skips rustc and the linker when these inputs match and the executable's contents and permissions verify against a SHA-256 receipt. The driver stores the receipt in a Linux user extended attribute on the executable. It publishes a completed build and its receipt together. Copying the executable without extended attributes or using a filesystem without user extended attributes causes a rebuild. The executable runs either way.

Set `RUSTV_FORCE_REBUILD=1` to run the backend again and see its diagnostics. Direct Cargo imports, explicit Rust incremental builds and compiler or dynamic-loader overrides keep their existing build paths. [Driver regression tests](../tests/build_reuse.py)

Gitbox imports Parquet, so a bundled build links to `librustv_sdk.so` and Rust's shared standard library. Programs using smaller subsets can link SDK code from precompiled static libraries. The compiler and document converters stay in the SDK installation. A Linux executable built with the bundled backend still references the SDK loader even if its application code uses only the core library.

`make sdk-linux-full` includes the private Linux filesystem for sandboxed document conversion in `build/rustv-linux-full-sdk.tar.gz`. The packaging host needs Docker Buildx and access to Debian packages. Installed applications invoke the included Bubblewrap, resource limiter and converters directly. The full SDK also includes Git, Git LFS, a shell for configured token commands, Qt, a private TigerVNC display server and a private D-Bus daemon for desktop tray sessions. Document conversion requires kernel support for unprivileged user namespaces. The image's Debian package/version inventory is under `engines/usr/share/rustv-engine-packages.tsv` for the document layer and `engines/usr/share/rustv-runtime-packages.tsv` for the full environment.

### Component sources

Linux releases include source archives for the bundled Rust compiler and LLVM, the SDK’s locked Cargo dependencies, and the Debian source packages corresponding to its native libraries and Linux engines. The release’s `SOURCE-MANIFEST.json` records source versions, archive names, upstream locations and SHA-256 digests. Source files from RustV itself, including the build scripts and libgit2 patch, are in the version tag. Component notices are under `licenses/`, `backend/licenses/rust/` and `engines/usr/share/doc/` in the SDK.

Download all numbered third-party source parts from the same release. From the directory containing them, run:

```sh
mkdir upstream-sources
cat rustv-0.0.1-third-party-sources.tar.part-* | tar -x -C upstream-sources
```

To regenerate the source mirror, use the packaged SDK or its archive. The inventory reads installed Debian source metadata and resolves historical versions through the Debian snapshot archive. The mirror verifies every file against the manifest before writing the numbered assets.

```sh
python3 tools/release_sources.py inventory /path/to/full-sdk SOURCE-MANIFEST.json
python3 tools/release_sources.py mirror SOURCE-MANIFEST.json ./source-cache ./release-assets
```

Run `make check-sdk-linux-full` to unpack and test the release archive, including the Rust importer, virtual desktop, timer, vault, Git LFS and document engines. The standalone desktop fixture uses a host `gdbus` client to check the SDK’s StatusNotifierItem interface. The SSH fixture uses Paramiko, Git, Git LFS and OpenSSH tools on the test host. Run `python3 tests/linux_sdk.py /absolute/sdk` to compile and execute the Gitbox port in an empty filesystem with the installed SDK, writable output, temporary storage and kernel devices mounted. It compiles the port sources shipped inside the SDK with an empty executable search path. The test uses Bubblewrap on the test host to create that environment.

To measure end-to-end Gitbox builds, run `python3 tools/bench_gitbox.py /absolute/sdk`. It edits the RustV source for each sample, builds an executable, runs it and verifies the edit. It measures full and incremental builds separately. For incremental compilation set `RUSTV_INCREMENTAL_DIR` to a writable application cache directory.

The Linux Gitbox timings include real source edits in the port and report first-build and subsequent-build results separately. [Gitbox measurements](gitbox.md#gitbox-build-times)
