# Portable SDK

Use this profile to build command-line programs with precompiled standard
modules. A native compiler and source importer can serve one or more
target library directories. The driver can use an installed or embedded
Rust backend. Application builds never create a Cargo project.

## Use a release kit

Linux release packages built from **0.1.0-dev** include [RustV Studio](studio.md). Install the desktop libraries, then use `rustv ide`. A game or desktop form also needs the [Lantern component](#add-lantern-to-a-release-kit).

The RustV 0.0.9 downloads for Linux, macOS and Windows each come in x86-64
and ARM64 editions. Choose the host that runs `rustv`. Each archive has
the matching Rust compiler and Cargo, [SQLite](sqlite.md), [host metrics](host-metrics.md),
[loopback HTTP](local-http.md) and a copy of the offline playground.
Native programs need the host C linker. Use a C toolchain on Linux,
Command Line Tools on macOS or the Visual Studio C++ Build Tools on Windows.

The 0.0.9 full Linux SDK includes a `pdfdetach` executable affected by
[CVE-2026-131842](https://security-tracker.debian.org/tracker/CVE-2026-131842).
Running that utility to extract attachments from a malicious PDF can write
outside the output directory with the invoking user's privileges. If it is not
needed, remove both `engines/usr/bin/pdfdetach` and `engines/bin/pdfdetach`
from the installed SDK.
RustV PDF text extraction uses `pdftotext` instead. Removing the executable
does not patch the bundled Poppler libraries or the published archive.

The one-line installer checks `rustc --version` and `cargo --version`. If either
command is unavailable, it adds the bundled toolchain to PATH. RustV always
uses its own backend. You can run the same installer offline with the archive
and `SHA256SUMS` in the current directory using `sh install.sh --from .`
or `.\install.ps1 -From .` in PowerShell.

After installing, try `rustv --version` and `rustv targets`. The `rustv1` command remains available. If you extracted the
archive by hand, open a terminal in its directory and use `./rustv1` or
`.\rustv1.exe` in PowerShell. Run `./rustv1 run hello.rv` there to compile
and run the included greeting. Open `site/index.html` to edit a lesson
offline, or [make a Lantern game](#module-coverage).

For text programs, [`rustv web --console --playground`](cli.md#export-a-console-program)
uses the included manual to produce an offline HTML console. To compile
a program, install the console component.

## Compile console programs for the web

Run `rustv sdk list` in a matching 0.1.0 native portable kit. A kit with
`console` available can build standalone HTML or raw WebAssembly for text
programs. For an offline or development installation, put the matching
`rustv-…-console.tar.gz` in `downloads`. Try the word counter from a
RustV source checkout.

```sh
rustv sdk add console --from downloads
rustv sdk verify console
rustv web --console examples/word_count.rv -o words.html -- "pear apple pear"
rustv web --console examples/word_count.rv -o words.wasm
```

The first export opens offline with editable arguments. Run it to see
`apple,1` and `pear,2`. The second export expects a
[WebAssembly host](cli.md#export-a-console-program). For a published kit
that offers the component, `rustv sdk add console` downloads it directly.

The standalone console component supports link-time optimization.
For a smaller release build, try
`rustv web --console -O examples/word_count.rv -o words.wasm`.
Allow extra build time. The same option works for compiled HTML.
Only programs that use the console component can request `-O`.

The console component includes its own WebAssembly target libraries.
Programs importing Lantern, `std color`, `std raster` or `std sdl` use
the [Lantern component](#add-lantern-to-a-release-kit), including in
console mode. The Lantern component can also compile text programs on
its own. With both installed, RustV chooses the smaller target for text
programs that do not use these imports.

## Add the HTTP client

A matching native 0.1.0 portable SDK can add outbound HTTP and HTTPS
support. Run `rustv sdk list` to see which components your kit supports.
Development builds require the offline form. Put the matching
`rustv-…-http.tar.gz` in a directory such as `downloads`, then run

```sh
rustv sdk add http --from downloads
rustv sdk verify http
rustv capabilities http.get_public_bytes
```

For a published kit with this component, `rustv sdk add http` fetches its
pinned archive. Repeat installation verifies the installed files locally.
Keep each component with the kit that supplied its checksums. The component
targets the kit's native host. Cross-target packs do not inherit it.

Use [`std http`](api/http.md) in a program. For example, save this as
`fetch.rv` to accept a URL and print the size of a download of up to
one MiB. The ten-second deadline includes redirects and body reads.

```rustv
use std bytes;
use std http;

fn main() -> result<unit> {
    let some(address) = list_get(args(), 0) else { return err("expected a URL"); };
    let data = http.get_public_bytes(path_text(address)?, "*/*", 1048576, 10000)?;
    print(int_text(bytes.len(data)));
    ok(())
}
```

Try `rustv run fetch.rv -- https://example.org/`. Check the installed kit
with `rustv check --for installed fetch.rv`. The `portable` check profile
describes a base kit without optional components.

### Build a native Windows application

The [Windows source library](../stdlib/windows/README.md) supplies native
RustV modules for desktop applications, local settings, domain identity
and scheduling. Build it from a checkout with GNU Make, a backend with
`x86_64-pc-windows-gnu` installed and MinGW-w64. The library has no
dependency on the HTTP or directory clients. For example, on Linux run

```sh
make compiler-windows
make build/windows/environment.exe
wine build/windows/environment.exe
```

For your own `use rust native;` entry file, translate it with the same
`build/rustv-native` and link the resulting program with the target backend.
The examples use the following flags.

```sh
build/rustv-native examples/windows/environment.rv > build/windows/app.rs
rustc --edition=2024 --target=x86_64-pc-windows-gnu -Clinker=x86_64-w64-mingw32-gcc \
  --extern rustv_windows=build/windows/librustv_windows.rlib \
  build/windows/app.rs -o build/windows/app.exe
```

Set `WINDOWS_NATIVE`, `WINDOWS_BACKEND` or `WINDOWS_LINKER` to override the
tools used by [Make](../mk/windows.mk). Use the same backend for the
application and its libraries. Run `make check-windows-examples` to build
and execute [both examples](../examples/windows/README.md). Run
`make check-windows` for the [application tests](../tests/windows/README.md).
The tests also need the MinGW resource compiler. Set `WINDOWS_WINDRES` and
`WINDOWS_RUNNER` to select it and the Win64 launcher.

Without a Win64 launcher, run `make check-windows-abi` to compare both
libraries with the installed headers. This check uses the MinGW-w64
compiler and `objcopy`. Set `WINDOWS_OBJCOPY` for an alternate path.

#### Choose settings for a domain

The [profile example](../examples/windows/environment.rv) parses a literal
environment document and selects one row of a CSV file. It needs no domain
connection. To adapt it to your own application, follow the same steps.

1. Choose the source of the domain observation. Use `domain::DomainReference`
   for a DNS name, a domain GUID or both. `from_primary` returns no domain
   for a standalone machine. For a directory bookmark use its domain ID
   when available. A user or container GUID identifies a different object.
2. Declare the primary DNS, alias and GUID columns in `domain_profiles::Columns`.
   `Catalog::compare` reports a split match, an unlisted spelling or a
   conflicting identity. `Requirement::Both` requires a name and GUID on
   the same row. Keep device registration, principal suffixes and directory
   membership separate. These observations cannot grant access.
3. Map only the intended columns to variables with `scenarios::Schema`.
   Mark each as a literal or template, choose how to handle absent cells
   and provide a private base block. Use `env_schema::Schema` to validate
   the complete result before giving it to the application.
4. For an open profile file, use `domain_profiles::Layout::load` and
   `Settings::refresh_typed`. A mismatch or invalid field leaves the prior
   view intact. `Catalog::changes_since` follows stable domain GUIDs across
   a reorder or rename. Only two rows without GUIDs can match solely on
   their primary DNS name. An alias alone cannot transfer a pending edit.

#### Preview environment and policy changes

`environment::Block::new` starts empty. Add explicit values or copy named
variables with `Block::from_process`. `Block::apply` replaces a command
builder's environment. Include `SystemRoot` and other values required by
the child. The caller controls whether the command is ever started.

For persistent values, `Persistent::capture` reads the same selection
from the machine and user scopes. `Persistent::simulate` accepts proposed
readings in that order. Return `none()` for a missing value and a
`Variable` containing empty text for a present empty value. Simulated
readings reject live refresh. Compare them with `impact` to see both
changed source positions and effective variable changes. The latter include
dependent templates and omit changes hidden by a later override.

Select `Expansion::Dependencies` to resolve references within a layer.
An explicit self-reference reads the preceding layer. `UserPath::Append`
avoids adding the old search path twice when a user template already
references `%PATH%`. A template can be inspected with `env_file::File::diagnose`
before composition. Source positions refer to the original quoted tokens.

`settings::Inspection::simulate` and `policy::Review::simulate` apply the
application's source precedence to proposed registry readings. They
distinguish a missing value, a read error and an explicit override.
The library does not install these proposals in the registry.

#### Keep local edits during a reload

Capture a caller-opened file with `documents::Snapshot::capture` and
construct an `env_session::Session` from it. Use `preview` and `edit`
for conditional edit batches. Undo and redo keep up to eight local steps.
When a file notification arrives, open the current document and call
`reload`. Use `Replacement::RequireSame` to reject a new file identity
or `Replacement::Allow` for an application that saves by rename.

Inspect `comparison` and resolve conflicts explicitly. `Current` means
the newly read file and `Incoming` means the unsaved draft. Dropping
the review makes no changes. `accept_typed` checks the selected values
and rechecks the file's identity and bytes before accepting a new baseline.
To save, write `session.bytes()` using the application's own save procedure
and call `confirm` on the resulting handle. A different readback requires
another review. These checks do not lock the file against other writers.

#### Schedule and display work

Use `timezone::named` for installed Windows rules or `Zone::fixed` for
an explicit offset in minutes east of UTC. A repeated or missing local
time requires a decision in `schedule::Policy`. Resolve schedules and
recurrences into half-open intervals before comparing availability with
`meetings::Request`. The iCalendar exporter writes explicit events or
free/busy periods. `refresh_free_busy` checks the report identity and
revision independently of the file identity.

Choose `clock::Basis::Awake` for work that pauses during sleep or
`Basis::Elapsed` to include suspended time. Use `Clock::sample` for
live readings and `Reading::from_ticks` to replay UTC and both pairs
of interrupt counts from one boot. `Reading::since` bounds the time
spent suspended and reports any wall-clock shift outside the sampling
window. `Reading::after` and `Deadline::remaining_at` use the selected
counter even when the wall clock moves backward.

To preview a switch to battery power, construct an `energy::Plan` with
`Plan::simulate` and pass it to `power::Snapshot::simulate` with the
proposed status. Compare with `changes_since` using the same set of
timers. The report separates AC and battery setting changes from changes
to the timeout that now applies. Simulated plans reject live refresh.

UI applications can preserve a window position across monitor or DPI
changes, map original UTF-8 spans to UTF-16 selections and measure a
wrapped block before previewing a sheet. Optional components such as
system ICU can return `Error::Unavailable`. Handle each optional result
before relying on a local formatting or time-zone conversion.

### Read and update directory contacts on Win64

The [Active Directory source library](../stdlib/windows/directory/README.md)
uses native RustV and the Windows LDAP API. Use `make check-winldap-host`
for the offline tests and `make compiler-winldap` to build the library.
The [example](../stdlib/windows/directory/example.rv) counts eligible users
in a specified organizational unit under the signed-in Windows identity.
Review the controller, scope and proposed values before updating a profile.
Use a worker thread for these blocking calls.

### Call a JSON service from Win64

A native Windows game or desktop application can send a GET or a JSON
POST without the asynchronous SDK. This [RustV Windows client](../stdlib/windows/README.md)
uses the standard URL and Unicode modules and links Windows' WinHTTP
library directly. The following source build runs on x86-64 Linux with
a backend supporting `x86_64-pc-windows-gnu` and MinGW-w64.

```sh
make compiler-winhttp
make check-winhttp-host
```

The first target builds `build/windows/librustv_winhttp.rlib`. The second
runs the URL, input limit and deadline checks locally. To select an
installed RustV importer and a backend with the Windows target, pass
`WINHTTP_IMPORT=/path/to/rustv-import` and `WINHTTP_BACKEND=/path/to/rustc`
to Make. Run `make check-winhttp` with Wine to build and run the Windows
loopback tests. Set `WINHTTP_RUNNER` to the Wine executable if needed.
For [generated client checks](contract-tests.md#check-the-standalone-win64-client)
run `make check-winhttp-contracts`. This also works on hosts without a
Windows toolchain by substituting a local test transport.

The [status example](../stdlib/windows/example.rv) accepts a trusted
service origin and requests `/status`. For a service running on loopback
port 8080, run the following commands after `make check-winhttp`.

```sh
wine build/windows/status.exe http://127.0.0.1:8080
```

To use the client in a native RustV module, pass
`--extern rustv_winhttp=build/windows/librustv_winhttp.rlib` to the same
backend when linking the Windows application. `rustv_winhttp::Client::new`
takes the user agent, total deadline in milliseconds and response byte
budget. Send requests from a worker to keep the application's event
loop responsive. HTTPS uses Windows trust settings. The cleartext HTTP
exception is limited to loopback hosts. Redirects return their original
HTTP status. Use a fixed, trusted service for authenticated requests.
It is possible to contact private hosts. Do not use this API to fetch
URLs submitted by untrusted users.

#### Build from an installed Lantern SDK

New Lantern SDKs carry the client and its URL tables in
`sources/winhttp`. You can build the library from that directory offline.
Start with an absolute `RUSTV_SDK` path to the desktop kit, a matching
backend for the Win64 target and a fresh output directory.

```sh
driver="$RUSTV_SDK/rustv1"
src="$RUSTV_SDK/sources/winhttp"
backend=$(command -v rustc)
out=$(mktemp -d)
"$driver" project lower "$src/build.rv" > "$out/build.rs"
"$backend" --edition=2024 "$out/build.rs" -o "$out/build-winhttp"
"$out/build-winhttp" "$driver" "$backend" "$src" "$out/client"
"$out/build-winhttp" "$driver" "$backend" "$src" "$out/tests" --test
wine "$out/tests/winhttp-tests.exe" --test-threads=1
```

Link the application to `$out/client/librustv_winhttp.rlib`. Each invocation
creates its own destination. The builder refuses to overwrite an existing
folder. Use the same compiler, backend and source bundle for both invocations.

### Build a native Android application

The [Android application kit](../stdlib/android/app/README.md) builds
ordinary synchronous RustV screens into an APK for Android 11 or later.
It includes a native view host, action handling, optional Java extensions
and a small guest book example. A relocated developer SDK carries the
sources in `sources/android-app`. Supply a JDK, the Android SDK and NDK,
and a compatible backend with the Android target libraries.

```sh
kit="$RUSTV_SDK/sources/android-app"
RUSTV1="$RUSTV_SDK/rustv1" python3 "$kit/build.py" "$kit/example" \
  --abi arm64-v8a --abi x86_64 -o build/trail.apk
```

This produces an unsigned APK. See the [build guide](../stdlib/android/app/README.md#build-the-example)
for signing, installation and the tool versions. The app host works
independently of SDL.

### Call a JSON service from Android

RustV-SDL applications can use the [Android client](../stdlib/android/README.md)
through the same `origin`, `Client` and `Response` interface as Win64.
Use the SDK's direct application build with the Android target standard
library and NDK. Choose a trusted, fixed HTTPS origin. Grant Internet access
in the app manifest. Android's
[HTTPS connection](https://developer.android.com/reference/javax/net/ssl/HttpsURLConnection)
uses the application's trust configuration. The client explicitly disables
[automatic redirects](https://developer.android.com/reference/java/net/HttpURLConnection#setInstanceFollowRedirects(boolean))
and caching. The URL policy permits cleartext only for loopback. Device
policy can disallow even that exception.

The source kit keeps both targets in `sources/winhttp` so existing Windows
build scripts can use the same path. In a Linux SDK, set `RUSTV_SDK` to
the absolute kit directory and select the matching backend in `PATH`.

```sh
driver="$RUSTV_SDK/rustv1"
src="$RUSTV_SDK/sources/winhttp"
backend=$(command -v rustc)
out=$(mktemp -d)
"$driver" project lower "$src/build.rv" > "$out/build.rs"
"$backend" --edition=2024 "$out/build.rs" -o "$out/build-http"
"$out/build-http" "$driver" "$backend" "$src" "$out/device" --android-arm64
"$out/build-http" "$driver" "$backend" "$src" "$out/emulator" --android-x86_64
```

Pass `--extern rustv_android_http=<output>/librustv_android_http.rlib` and
link RustV-SDL for the selected ABI. Initialize SDL before constructing a
client. The client thread asks [SDL for its Android JNI environment](https://wiki.libsdl.org/SDL3/SDL_GetAndroidJNIEnv)
on each transfer. A request may still reach the server if the caller times
out. Handle write retries in the application.

For a local build use `make compiler-android-http`. Set
`ANDROID_HTTP_TARGET=x86_64-linux-android` for the emulator. On Linux,
`make check-android-http-host JAVA_HOME=/path/to/jdk` runs the local
fixture through a checked Java VM without an Android SDK.

For a complete device build see [Lantern Ink on Android](lantern.md#target-android).
In a combined Linux Lantern archive use `sources/lantern` for the engine
source directory and `sources/rustv-sdl` for the matching ABI and packager.
The local development build exports the engine to `build/lantern-src`.
The SDK keeps both HTTP clients together in `sources/winhttp` so existing
Windows build scripts can keep their paths.

## Add Lantern to a release kit

The base kit can run `rustv play` and export a self-contained HTML game
with `rustv package`. RustV 0.0.8 kits with a matching
component can also open a native window, render a PNG preview and
compile the game to WebAssembly. Check the kit first.

```sh
rustv sdk list
rustv sdk add lantern
rustv new --lantern --template pearlight --with-demo orchard
rustv preview orchard --replay orchard/demo.json -o harvest.png
rustv package --compiled orchard -o orchard.html
rustv play --native orchard
```

To add the engine during installation, use `sh install.sh --lantern`
or `.\install.ps1 -Lantern` in PowerShell. The same flags work with
the offline installers. For an upgrade use `rustv update --lantern`.
The installer checks the engine before switching to the new kit.

Each optional archive belongs to one host and one RustV build. The SDK
checks its SHA-256 digest before extraction and verifies each file before
making the targets available. `rustv sdk verify lantern` checks an existing
installation. A repeat `add` checks the files locally.

For offline installation put the matching `rustv-…-lantern.tar.gz` in a
folder and run `rustv sdk add lantern --from FOLDER`. Use this form for a
development build. Both methods use `tar`. The online command also
requires `curl`. Compiled web export uses the included Rust compiler and
WebAssembly linker. Native programs still use the host C linker.
A component belongs to its installation, so run `sdk add lantern` again
after switching to a new SDK.

## Manage the SDK

Use `rustv doctor` to find the active SDK, inspect its tools and libraries and compile, link and run a small program in a temporary directory. Use `rustv doctor --quick` to skip that last step. The manual and native Lantern window support are optional.

Open the manual with `rustv docs`. Use `--print` to display the local URL without launching a browser. Set `RUSTV_DOCS` to use an extracted copy of the matching manual instead.

```sh
rustv docs --play jelly
rustv docs --guide language
rustv docs --api test.equal
rustv docs --gallery
rustv docs --print color
```

Use `rustv update --check` to compare versions without installing anything. It queries the latest stable RustV release on GitHub over HTTPS using curl. Run `rustv update` to install a newer release. A newer development version stays in place. The installer built into the current compiler checks the host archive against the selected release's `SHA256SUMS` and verifies the extracted tools before switching to the new kit. The old version remains on disk.

For an offline upgrade from 0.0.4 or 0.0.7, put the 0.0.9 portable archive for your host and `SHA256SUMS` in a trusted directory. Open a terminal there and select the new version explicitly. Without `--version`, offline selection defaults to the running compiler's version.

```sh
rustv update --check --version 0.0.9 --from .
rustv update --version 0.0.9 --from .
```

The first command compares versions. The second verifies and installs the archive. To include native Lantern and compiled WebAssembly, place the matching `rustv-…-lantern.tar.gz` in the same directory and append `--lantern` to the second command. Open a new terminal, check `rustv --version` and run `rustv doctor`. With the optional engine, run `rustv sdk verify lantern` too.

An explicit `--version` can also select an older release. Choose `--prefix DIRECTORY` for a separate installation and `--no-path` to leave shell profiles and the Windows user PATH unchanged.

## Compile a Rust host

In portable kits, use `rustv1 sdk-crates` to list one target
and crate name per line. The list contains each uniquely named Rust
library in a target's `stdlib-deps`. Availability and compiled features
depend on the kit. Use the exact name shown, including underscores.
Select a different pack directory with `--sdk-root DIR`, as for
`rustv1 targets`.

When several archives have the same name, use either of these listings.

- `rustv1 sdk-crates --versions` lists unambiguous `NAME@VERSION`
  selectors. For example, if the selected targets all list
  `serde_json@1.0.157`, use `--sdk-crate serde_json@1.0.157` or
  `sdk-crates = ["serde_json@1.0.157"]` in a program manifest. Versions
  match exactly. Each target can use a different archive hash. A pack
  built before the version index was added has no entries in this view.
- `rustv1 sdk-crates --variants` lists every `NAME#HASH` selector,
  including different builds of the same version. Copy the entire
  selector, including the hash after the crate name. This form also
  works with older compatible packs. The hash is the filename suffix
  assigned by Cargo and can change when the target, compiler or build
  settings change. It does not identify a semantic version.

Choose one selector per crate name. In Rust source the import is still
`serde_json`. A selector must resolve to exactly one file for every
requested target. When a single hash is absent on another target, use
an available version selector or build those targets separately. The
driver never fetches a missing dependency.

Save the following function in `counter.rv`.

```rustv
fn next_count(int value) -> int {
    return value + 1;
}
```

Save the Rust entry point in `host.rs`. The include makes the synchronous
module available at compile time. Rust still resolves `mod` declarations
and relative file paths from the original crate root.

```rust
include!(env!("RUSTV_MODULE"));

fn main() {
    let count = rustv::rv_next_count(41);
    println!("{}", serde_json::json!({"count": count}));
}
```

Pick a kit with `--data-libs` on the desired targets to use `serde_json`. The first build uses
the default target. The second creates one executable per target.

```sh
rustv1 sdk-crates
rustv1 build --rust-host host.rs --sdk-crate serde_json counter.rv -o counter
rustv1 build --rust-host host.rs --sdk-crate serde_json --all-targets --out-dir out counter.rv -o counter
```

The driver translates the RustV inputs together once, then passes the
generated [synchronous module](embedded.md) to each target compiler as
`RUSTV_MODULE`. The path exists only during compilation. Omit the include
and the `.rv` inputs for a plain Rust entry point. Each Rust host uses
edition 2024, the crate name `rustv_host` and `cfg(rustv_host)`.
Use trusted Rust sources and SDKs. Native Rust and proc macros keep their
usual compiler privileges.

- Repeat `--sdk-crate` before the RustV file list for each direct
  dependency. Use a bare name for an unambiguous crate, or qualify it
  with an exact version or archive suffix as described above.
- Add `--test` to build a Rust test executable. Run it only on its matching
  platform. Use `--deny-warnings` for strict checks or `-O` for optimization.
- Host builds always use the SDK. They do not evaluate Cargo manifests,
  run build scripts or select new dependency features. Provide required
  generated files and build environment variables before invoking the
  compiler. `--sdk-only` is accepted for consistency.
- Set `RUSTV_INCREMENTAL_DIR` to a writable local folder for repeated
  edits. The Rust backend saves intermediate compiler work separately
  for each target, host source path and test mode. A build reads the
  current RustV module, runs the backend and links each selected output.
  Use a private folder. During compilation the driver also writes the
  translated module there and removes it when the compiler returns.
  A busy filename causes that job to use its own temporary directory.
  The first build can take longer, so measure the edits you make most often.
  Remove the variable or set it to an empty value to disable this option.
- `--cache-dir` is unavailable for this mode. A Rust host can pull in
  additional source files, assets and environment values that a RustV
  source cache cannot track. Existing outputs survive a failed link.

## Build several programs

Use the portable SDK to build a set of independent programs
for the same targets. List the inputs in a TOML file. Each program can
share files with other entries. A Rust host can also use prebuilt SDK
libraries. This command does not invoke Cargo, a shell or a project
build script.

Save the following as `programs.toml` next to the source files.

```toml
[[program]]
name = "plain-app"
sources = ["show.rv", "shared value.rv"]

[[program]]
name = "mixed"
rust-host = "show.rs"
sdk-crates = ["serde_json"]
deny-warnings = true
sources = ["shared value.rv"]
```

In `shared value.rv`, define a function used by both programs.

```rustv
fn total() -> int { return 42; }
```

In `show.rv`, supply the RustV entry point.

```rustv
fn main() { print(int_text(total())); }
```

In `show.rs`, call the synchronous RustV module from Rust.

```rust
include!(env!("RUSTV_MODULE"));
fn main() {
    println!("{}", serde_json::to_string(&rustv::rv_total()).unwrap());
}
```

Use a kit with `--data-libs` on the selected targets for `serde_json`.

```sh
rustv1 build --programs programs.toml --all-targets --out-dir out --cache-dir cache --jobs 3
```

`rustv1` reads the manifest directly. It checks the whole file before
starting a build, including entries you leave out with `--program`.
Use distinct names even when case is ignored. Names such as `CON` and
`LPT1` are reserved on every target.

Each target gets a directory under `out` with both programs. Windows
executables have the `.exe` suffix. Replace `--all-targets` with repeated
`--target TRIPLE` flags for a subset or omit target flags for the kit's
default. `--jobs` sets a common limit on concurrent links. As with
individual builds, `--sdk-root` selects installed packs and `-O` enables
optimization. Use trusted inputs and a private cache.

For a smaller edit cycle, select a program by its exact manifest name.

```sh
rustv1 build --programs programs.toml --program plain-app --all-targets --out-dir out --cache-dir cache
```

Repeat `--program NAME` to request several programs. Omit it to build
everything. The driver keeps manifest order, rejects duplicate or unknown
selections and leaves other binaries alone. It validates the whole manifest
and checks the listed source paths, including those for skipped programs.
Only the selected programs require their SDK packages and named Rust
libraries. If you change a shared file, select every program that should
pick up the edit or rebuild the whole manifest.

- Supply a regular UTF-8 manifest up to 64 KiB. Program names use up to
  96 ASCII letters, digits, underscores and hyphens. Avoid a leading
  hyphen, Windows device names and duplicate names ignoring case.
- Paths use forward slashes and are relative to the manifest's directory.
  List `.rv` files explicitly under `sources`. A Rust host specifies a
  `.rs` root under `rust-host` and may omit the RustV module. Only hosts
  accept `sdk-crates` and `deny-warnings`.
- With `--cache-dir`, ordinary RustV applications use the link cache.
  Add [`--incremental`](#reuse-unchanged-target-links) to save backend
  work between edits to each selected application.
  Hosts use backend intermediates in a separate folder and always relink.
  An explicit `RUSTV_INCREMENTAL_DIR` selects backend reuse for each
  program. An empty value disables automatic host intermediates.
- The driver finishes all links before replacing any previous file.
  A compile or link error leaves the previous set in place. Final
  publication uses individual renames, so a filesystem error at that
  step can leave a partial update. Remove obsolete programs separately.

## Build a local native SDK without Serde

The [source build](getting-started.md#build-from-source) uses RustV field
visitors by default. Typed JSON, CSV, TOML and bounded Zstandard snapshots
work with the development compiler.

```sh
make compiler
build/rustv1 run tests/programs/types/typed_json.rv
python3 tests/sdk/direct_records.py build
```

Choose a separate directory for each host interface.

| Build | Compiler | When to use it |
| --- | --- | --- |
| `make compiler` | `build/rustv1` | RustV programs and native hosts using RustV records |
| `make direct-sdk` | `build/direct-sdk/rustv` | A separate local copy of the native record profile |
| `make serde-sdk` | `build/serde-sdk/rustv` | An existing Rust host implementing Serde traits or exchanging `serde_json::Value` |

Run `make check-direct-sdk` and `make check-serde-sdk` to test the two
local kits. They share source generation, compatible build intermediates
and the offline source mirror. Each has its own installed libraries and
identity. Rebuild your generated modules with the matching SDK when
switching profiles.

For games and windowed apps, [build Lantern](lantern.md#build-lantern-without-serde)
with `make compiler-lantern`. Hosts that import Serde use
`make compiler-lantern-serde`.

## Prepare the host SDK

Install Python 3.11 or newer, rustc and Cargo from one toolchain and the
host C compiler, archiver, linker and CMake 3.15 or newer. On macOS use
the Command Line Tools. For MSVC, install the Visual Studio C++ tools for
the target and Ninja. For Windows on Arm64, also install clang-cl.
The [native TLS provider](toolchain.md#build-the-native-tls-provider)
uses these tools even in a headless source build.
From the RustV source directory, choose a new directory for each SDK.

```sh
python3 tools/build_portable_sdk.py --output build/host
python3 tests/sdk/portable_sdk.py build/host
build/host/rustv1 build examples/word_count.rv -o build/word_count
build/word_count "pear apple pear"
```

The builder verifies the [SDK source mirror](../stdlib/vendor/README.md) and
RustV-SDL sources, compiles both optimized drivers, the locked library graph
and importer offline with Cargo, collects target libraries and host proc macros,
and links a sample without running it. The directory appears only after
the link succeeds. The builder refuses to overwrite an existing SDK.
By default it writes to `build/portable/TARGET`. Move the directory as a
unit. Rebuild it after changing Rust versions. Inspect `sdk.version` for
the toolchain, host, target and hashes of the top-level libraries and
selected packages.

### Skip graphics for command-line programs

Add `--headless` to omit the QR, raster, SDL and Lantern libraries from
every selected target. Setup skips their generated code, image codecs,
QR dependencies and graphics metadata. This reduces the dependency graph
for command-line programs and services. Standard kits retain graphics.

```sh
python3 tools/build_portable_sdk.py --headless --release-packages --data-libs --output build/headless
build/headless/rustv1 --modules
build/headless/rustv1 doctor
python3 tests/sdk/portable_sdk.py build/headless
```

The flag also works with repeated `--target` options and
[`--prebuilt-runtime`](#prepare-native-linker-inputs-once). Verify those
kits with `python3 tests/sdk/prebuilt_runtime.py KIT`. Each `sdk.version`
records the choice. The driver checks the selected pack before linking a
graphics import. Use a regular kit for graphics applications and release
archives.

### Precompile data libraries

All six 0.0.8 release kits include precompiled data libraries. Older
0.0.3 kits require a rebuild to add them. Check for a `data-libs` line
in the target's `sdk.version`.
Custom 0.1.0 kits use the RustV record reader and writer by default.
Add `--data-libs` if a Rust host imports `serde` or `serde_json`, exchanges
`serde_json::Value` with `json.Value`, or needs the Serde traits on generated
records. Rebuild generated Rust code with the matching SDK. RustV programs
can use [the JSON module](api/json.md) in either profile. The builder
resolves features once with all selected packages. This option works
with one or more targets. Custom builds can still select
`--release-packages` independently.

```sh
python3 tools/build_portable_sdk.py --data-libs --output build/data
python3 tests/sdk/portable_data.py build/data
```

The kit records `data-libs` in each target's `sdk.version`. A
[Rust host](#compile-a-rust-host) can use `#[cfg(rustv_data)]` for code
that needs these features. Select its direct dependencies individually
with `--sdk-crate`. The profile can be combined with `--prebuilt-runtime`.

| Library | Available in this profile |
| --- | --- |
| serde_json | JSON values for native Rust host compatibility |
| rustv_sqlite | Bundled SQLite driver, reusable statements, progress hooks and online backup |
| tokio | RustV shared executor, timers, notifications, duplex streams, whole-file operations and Rust macros |

RustV schedules tasks, socket waits and HTTP requests in the base kit.
The optional HTTP client uses the kit's scheduler. Select `--data-libs`
for the SDK's [shared runtime](../stdlib/shared_runtime/README.md),
`#[tokio::main]` and `tokio::select!`. Native callers can keep using
`--sdk-crate tokio` for the supported operations. For upstream Tokio,
including native network and process APIs, use a [Cargo host](toolchain.md#native-io-buffers)
with one matching set of dependencies.

Use [`std tracing`](api/tracing.md) to emit structured events and time
nested spans. The data example sends the stored identifier back to RustV
for logging. Rust hosts using `--sdk-crate tracing` should now declare
`tracing` in Cargo.

Use [`std time`](api/time.md#show-local-time-for-a-utc-instant) for the clock,
zone offsets and RFC 3339 timestamps. The [data example](../tests/programs/runtime/portable_data.rv)
passes a formatted timestamp and its IANA name to a Rust host as JSON strings.
Use [`url.network`](api/url.md#check-a-cidr-block) for CIDR strings.
Rust hosts importing `chrono`, `chrono-tz` or `ipnet` should declare them
in Cargo.

Use [`std uuid`](api/uuid.md) for identifiers. A Rust host can exchange
`uuid.hyphenated` text or `uuid.bytes` with RustV. Hosts using the Rust
`uuid` crate directly must now declare it in their own Cargo manifest.

Use `--package sqlite` for RustV's [SQLite reader](sqlite.md) and
`--package sqlite_store` for [transactions](api/sqlite_store.md).
Both packages use the bundled SQLite engine directly through a shared
RustV adapter. A Rust host can select `--sdk-crate rustv_sqlite` with
`--data-libs`, even when the kit has no SQLite packages. See the
[host example](../tests/programs/runtime/portable_consumer.rv).
The SDK builds the pinned SQLite C source with its target C toolchain. Current kits no longer ship `libsqlite3_sys`. Hosts that used `--sdk-crate libsqlite3_sys` should use `rustv_sqlite` or supply their own bindings and engine. Avoid linking two SQLite engines into one application.
For older Rust hosts using `rusqlite`, change the import and flag together.
Use `Connection::statement` and `Statement::repeat` for parameterized writes,
`i64::try_from` for unsigned inputs, `Connection::progress` for cancellation
and `Connection::backup` to copy pages. The row borrows the cursor, so
decode or copy it before advancing. Hosts that need additional
`rusqlite` APIs should declare that crate in Cargo.
Keep the libraries together as
a unit. Swapping one rlib between kits can break type identity or cause
the linker to select different features. The test round-trips a typed
record through an in-memory database. It executes native code only.

### Select SDK packages

To include a precompiled package, repeat `--package NAME` for each
selection. The builder accepts only workspace packages under
`stdlib/packages` marked `portable = true` in `[package.metadata.rustv]`.
The package and library must share the same Rust identifier. Cargo resolves
the selected packages with the standard modules so that exported types
use the same dependency versions. Applications import them with
`use sdk NAME;`. No package is selected by default. Use `--release-packages`
to select every package marked `release = true` and `portable = true`.
Combine it with `--package NAME` to add a development package.
For example, include
[SQLite](sqlite.md), [host metrics](host-metrics.md) and [loopback HTTP](local-http.md) together.

```sh
python3 tools/build_portable_sdk.py --package sqlite --package host_metrics --package local_http --output build/viewer-sdk
```

Add `--package sqlite_store` for [checked SQLite transactions](api/sqlite_store.md).
The 0.0.8 portable kits include this binding. The 0.0.2 archives
include only the read package.

Add `--package zip_writer` for [in-memory ZIP files](api/zip_writer.md).
Use `zip_writer.create` to write ZIP and ZIP64 records and
`zip_writer.read` to check and decompress files on a worker. Native
Rust hosts using `--sdk-crate zip` or `--sdk-crate flate2` now need to
declare those dependencies in Cargo. Run `python3 tests/sdk/zip_writer.py KIT`
to link both compiler stages and check interoperability with Python.

## Extend an installed SDK offline

The 0.0.8 portable releases already include the twelve packages selected by `--release-packages`. These include gzip, SQLite reads and transactions, ZIP writing, local HTTP and all the metrics bindings below. Use this section for a custom kit that omits a package or an older compatible kit. Adding an installed binding a second time fails.

Some packages can be built offline with an installed kit. For example,
the extension tool compiles the [gzip](api/gzip.md) codec from RustV
sources using the kit's own compiler and links it with the installed runtime.
When preparing a kit from source, add `--package gzip`.
To extend an existing 0.0.2 portable kit from a matching source checkout
that includes the binding, use a fresh output directory.

```sh
python3 tools/extend_portable_sdk.py --sdk build/host --package gzip --output build/compressed
build/compressed/rustv1 build --sdk-only tests/programs/packages/gzip.rv -o build/roundtrip
build/roundtrip
```

The 0.0.2 release kits include the SQLite reader. To try the
[transaction example](api/sqlite_store.md#create-and-update-a-counter)
with a copy of that SDK, run

```sh
python3 tools/extend_portable_sdk.py --sdk build/host --package sqlite_store --package gzip --output build/extended
```

The extension uses the installed compiler to build the RustV staging
helper for each 0.0.2 target and records its checksum in `sdk.version`.
Current kits already include the helper. Use a normal SDK build if your
kit lacks the reader's compiled dependencies.

To add [Linux clock status](api/clock_metrics.md) and [resource pressure](api/pressure_metrics.md)
to a 0.0.2 or custom kit, select either binding or both. The clock reader
needs no precompiled Rust dependencies. The pressure reader needs `rustv_std`
in each pack. Choose only packages the kit lacks. Extending the kit keeps its linker requirements.
On 0.0.2, keep the host C linker on PATH when building the programs.

```sh
python3 tools/extend_portable_sdk.py --sdk build/host --package clock_metrics --package pressure_metrics --output build/metrics-kit
build/metrics-kit/rustv1 build --sdk-only tests/programs/packages/clock_metrics.rv -o build/clock-sample
build/metrics-kit/rustv1 build --sdk-only tests/programs/packages/pressure_metrics.rv -o build/pressure-sample
```

For [bounded directory visits](api/directory_reader.md), select
`--package directory_reader`. It uses the kit's `rustv_std` on each target, including in version 0.0.2.

To add [file observations](api/file_metadata.md), select
`--package file_metadata`. The extension uses the host kit's compiler
to translate the RustV timestamp formatter. Each pack needs its matching
`rustv_std`. Current and 0.0.2 kits can use this binding offline.

```sh
python3 tools/extend_portable_sdk.py --sdk build/host --package file_metadata --output build/files-kit
build/files-kit/rustv1 build --sdk-only tests/programs/packages/file_metadata.rv -o build/file-sample
```

For gzip, file metadata, directory batches, pressure readings and SQLite
writes, the extension tool uses the kit's `rustv-import` to translate native
RustV sources. When extending a kit without that executable, first run
`make build/rustv-import` in the checkout. The extension uses that importer
for the bindings and the kit's driver for the synchronous kernels.

The extension tool copies the trusted SDK, compiles only the new binding
as an rlib for each installed target and records each digest in
`sdk.version`. It uses the kit's embedded compiler if present, otherwise
the matching installed rustc. It never runs Cargo or fetches dependencies.
It requires Python 3.11 or later. A multi-target kit needs a separate
matching dependency set for each target.

The binding must opt in with `portable = true` and `precompiled-deps = true`
under `[package.metadata.rustv]`. Use only for a direct library with no
build script or Cargo feature selection whose dependencies already have
the required versions and features in the matching SDK. Missing or
ambiguous libraries fail the extension. Older kits must be explicitly
listed in the binding's `compatible-sdk-versions`. Use a normal SDK build to change
the dependency graph or replace an installed package.

## Use another target

Install the target's Rust standard library and C toolchain first. For
example, on an Intel Mac with the macOS SDK and MinGW-w64 installed, use
these commands after adding the corresponding targets with rustup.

```sh
python3 tools/build_portable_sdk.py --target aarch64-apple-darwin
python3 tools/build_portable_sdk.py --target x86_64-pc-windows-gnu
build/portable/x86_64-pc-windows-gnu/rustv1 build examples/word_count.rv -o build/words.exe
```

When the default linker is unsuitable, set the Cargo target variable
such as `CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER` to its executable
path for SDK preparation and application compilation. The driver reads
that variable directly. C build scripts may also need `CC_aarch64_unknown_linux_gnu`
and `AR_aarch64_unknown_linux_gnu` while preparing the SDK.

## Build for several targets in one pass

Repeat `--target` during SDK preparation to build one pair of native
drivers, one Rust source importer and a `targets/TRIPLE` pack for each
destination. Prepare a kit on each host OS and CPU that runs the driver.
The generated modules and host build cache are shared across targets.
The default directory for a multi-target SDK is `build/portable/multi`.

For example, on macOS with Command Line Tools installed, first install the
Rust standard libraries for the targets below. With Zig 0.14.1 on PATH or
`ZIG` set to its executable, run the following from the RustV repository.

```sh
python3 tools/build_portable_sdk.py --output build/kit --zig \
    --target x86_64-apple-darwin --target aarch64-apple-darwin \
    --target x86_64-unknown-linux-gnu --target aarch64-unknown-linux-gnu \
    --target x86_64-pc-windows-gnu
build/kit/rustv1 targets
build/kit/rustv1 build --all-targets --out-dir build/apps examples/word_count.rv -o words
build/kit/rustv1 build --target x86_64-pc-windows-gnu examples/word_count.rv -o build/words.exe
python3 tests/sdk/multi_target.py build/kit
```

On Linux or Windows, select targets with installed platform SDKs and Rust
standard libraries. The same driver sources build with the native host
toolchain. Use `rustv1.exe` on Windows. The Zig adapter is a native
executable on all hosts. Every foreign link requires compatible system
libraries and a supported linker. No emulator, container, shell script
or foreign RustV driver runs during application compilation.

During Zig setup the builder selects target-specific `CC`, `AR` and
`RANLIB` executables together. This keeps the archive index in the
target's format, including when a Mac prepares Linux libraries. Packs
that still use Zig to link include all three executables. They live
beside `sdk.version` in the kit root or in `targets/TRIPLE`. Keep
Zig on PATH or set `ZIG` to the executable when using them directly.
For a Cargo build, select each executable with the same underscored
target suffix, for example `CC_x86_64_unknown_linux_gnu`,
`AR_x86_64_unknown_linux_gnu` and `RANLIB_x86_64_unknown_linux_gnu`.
Packs with a prebuilt runtime only use the adapters during setup. The
setup host keeps them in `build/portable-generated/TRIPLE`.

- `build --target TRIPLE` selects one pack. Repeat the flag to select
  several or use `--all-targets` for all installed packs. A multi-target
  kit defaults to its host pack, which must be installed to build without
  target flags. A single-target kit keeps its configured default.
- `--out-dir DIR` writes `DIR/TRIPLE/NAME`, appending `.exe` for Windows
  if necessary. Use a plain name after `-o`. For one target without
  `--out-dir`, give the exact output path. The parent must exist.
- The frontend reads, imports and translates the input files once.
  Backends run concurrently with a default of up to three workers.
  Use `--jobs N` to adjust the bound (1 through 64). Give each application
  its own `RUSTV_INCREMENTAL_DIR`. Target caches are separated below it.
  Link failures discard all staged files and preserve old binaries.
  Successful outputs are published with one rename per file. A filesystem
  error during publication can leave some files already updated.
- `targets` lists the installed triples. `--sdk-root DIR` on either
  command selects a trusted directory of packs named by triple or one
  standalone portable SDK. It overrides `RUSTV_TARGET_DIR`. This also
  works with existing single-target SDKs made on the same host with the
  same Rust and RustV versions. The driver checks the target, host,
  compiler identities and required libraries before linking. SDKs
  contain executable code, including host proc macros and linkers.
- `--zig` during preparation uses Zig for all selected targets. Use
  repeated `--zig-target TRIPLE` instead to mix Zig with platform
  linkers. The adapter maps x86-64 and ARM64 Linux GNU and musl, x86-64
  Windows GNU and x86-64 and ARM64 macOS. For macOS, set `SDKROOT` to
  an installed macOS SDK or use the host's `xcrun`. For Windows GNU the
  adapter uses Zig's C runtime and unwind library. Windows MSVC requires
  a separately configured MSVC-compatible toolchain. Keep Zig's global
  cache between runs. An explicit Cargo linker variable takes precedence.
  When preparing a foreign pack, the builder selects the target linker
  for Rust dependencies that also produce shared libraries. macOS shared
  libraries use `rust-lld` to preserve their exported-symbol lists.
  Windows GNU passes the export definition to Zig as a file input.
  ARM64 Linux GNU uses Zig to prepare its startup files and libraries
  in both modes. Rust's LLD then links shared dependencies and programs
  with the Cortex-A53 workaround enabled. With `--zig` this uses your
  installed Rust toolchain unless you also select `--embed-tools`.
  Native build scripts and proc macros keep the host linker.

## Prepare native linker inputs once

Use `--prebuilt-runtime` in place of `--zig` to put the installed Rust
compiler, its LLD linker and prebuilt target runtime files in the kit.
This avoids running Zig, a C compiler or a shell to link applications.
It also avoids rebuilding C runtime files when the kit moves or Zig's
global cache is empty. This mode is opt-in. The standard release
archives retain their original native linker requirements.

```sh
python3 tools/build_portable_sdk.py --output build/native-kit --prebuilt-runtime \
    --target x86_64-unknown-linux-gnu --target aarch64-unknown-linux-gnu \
    --target x86_64-pc-windows-gnu
build/native-kit/rustv1 build --sdk-only --all-targets --out-dir build/out examples/word_count.rv -o words
python3 tests/sdk/prebuilt_runtime.py build/native-kit
```

Prepare a separate kit for each build host. Install the chosen rustup
target libraries and use Zig 0.14.1 for setup. From an Intel or ARM Mac
with its platform SDK, add `--target x86_64-apple-darwin` and
`--target aarch64-apple-darwin` as needed. The Apple SDK remains external.
Set `SDKROOT` to its absolute path when `xcrun` is unavailable. No foreign
program runs during preparation. A [target export](#export-prebuilt-targets)
can move individual packs between compatible kits. Matching backend
versions alone cannot make proc macros from one build host usable on another.

On Linux GNU, the kit carries startup objects, link-time glibc stubs and
unwind support. Executables still need glibc and the platform loader at
runtime. For Windows GNU, a native adapter selects the MinGW startup
object and UCRT import libraries. If an older target reports an unresolved
`nanosleep64` from a MinGW library, rebuild the Windows target with the
updated setup tools and export it again. The compatibility object travels
with the target. Other Windows libraries may require a separate linker.
Add `--embed-cargo` during setup for a Windows GNU target with the
[native project's resource compiler](native-projects.md#reuse-compiled-dependencies).
The builder uses Zig 0.14.1's resinator and Aro sources. Application
builds can compile project resources without an installed Zig or MinGW.
Native packs using that target also create Windows GNU import libraries
for Rust `raw-dylib` declarations with the kit's own LLD.

macOS uses the Mach-O linker directly. This option
supports exactly the five triples above. Use a configured toolchain for
other targets. An explicit `CARGO_TARGET_..._LINKER` bypasses the prebuilt
runtime on that target and disables link reuse for it.

The builder checks a sample link for each selected target. A missing
runtime input stops preparation. Runtime file digests appear in each
`sdk.version`. The builder records the Zig version and available component
notices in `runtime-notices` for kits with Zig runtime files. Review
component notices before redistributing an SDK. See
[the compiler tests](../tests/sdk/prebuilt_runtime.py) for a clean environment
check using both stages with an empty PATH.

In RustV 0.0.8, `rustv doctor --quick` checks each installed
target pack and the recorded runtime digests. For Lantern core, it also
checks the files needed to check a game and run its tests. If either file
is missing, reinstall the matching SDK. Headless packs omit both files.
`rustv doctor` also links a sample for every installed target and runs
only an exact host match.
To test a foreign-only kit, use explicit target flags or `--all-targets`.
The unqualified multi-target build still selects the host by default.

## Export prebuilt targets

In 0.0.8, use `rustv targets --export` to share targets between
compatible installations. To produce packs, start with the
[`--prebuilt-runtime` kit](#prepare-native-linker-inputs-once) above.
An installed 0.0.8 SDK can receive them. Choose a new directory
outside the producer's kit with an existing parent. Repeat `--target` to
check and export only those targets, or omit it to check and export
every installed pack.

```sh
build/native-kit/rustv targets --export build/extra-packs \
    --target aarch64-unknown-linux-gnu --target x86_64-pc-windows-gnu
```

Move the resulting directory as a unit. The receiving machine needs a
RustV driver with export support, the same host triple, Rust compiler
commit and RustV version, and the bundled host toolchain including LLD.
Use trusted packs because they include host proc macros and may contain
a linker adapter. The receiving kit can have just its native target.

```sh
rustv targets --sdk-root build/extra-packs
rustv build --sdk-only --sdk-root build/extra-packs --all-targets \
    --out-dir build/out examples/word_count.rv -o words
```

The development compiler also accepts this export with
[`rustv1 project prepare` and `project build --pack`](native-projects.md#reuse-compiled-dependencies).
For these commands, use a kit with embedded Cargo and specify one target
per command. The project dependency pack stays separate from the export.

The standalone example produces `build/out/aarch64-unknown-linux-gnu/words` and
`build/out/x86_64-pc-windows-gnu/words.exe`. On the respective systems,
run the program with the argument `"light rustv light"` to see `light,2`
and `rustv,1`.

The export carries the selected Rust standard libraries, RustV libraries,
precompiled packages, runtime inputs and available notices. The driver
uses the original installation's compiler and linker. No dependency
build, rustup download or Zig invocation is needed on the receiving
machine. Apple targets still require a local Apple SDK. Review component
notices before redistributing a pack.

`--sdk-root` selects the exported set for that invocation. It also works
with `--programs`, `--rust-host` and `--cache-dir`. Use `--target` or
`--all-targets` for exports that omit the default target. The export
command reads the packs installed beside the driver and leaves that
installation unchanged.

### Extend exported packs

Suppose the [export above](#export-prebuilt-targets) lacks
[`directory_reader`](api/directory_reader.md). From a RustV source
checkout, use a matching host SDK to add the package offline. Here
`build/host` is the directory containing `rustv` and `toolchain`.
Choose a new output directory outside both inputs.

```sh
python3 tools/extend_portable_sdk.py --sdk build/host \
    --sdk-root build/extra-packs --package directory_reader --output build/readers
build/host/rustv build --sdk-only --sdk-root build/readers --all-targets \
    --out-dir build/out tests/programs/packages/directory_reader.rv -o visit-test
```

The tool checks that the packs match the host SDK. It uses the host
compiler, each exported standard library and the dependencies already
in each pack. The extended directory keeps the notices and works with
`--sdk-root` just like the original. Neither input changes. To copy
and [extend a whole SDK](#extend-an-installed-sdk-offline), omit
`--sdk-root`.

## Reuse unchanged target links

For local development pass a private directory to `--cache-dir` before
the sources. Use the same directory on later invocations. This works with
one target or many and can restore missing output files.

```sh
build/kit/rustv1 build --cache-dir build/links --all-targets \
    --out-dir build/apps examples/word_count.rv -o words
python3 tests/sdk/portable_reuse.py build/kit
```

With `--cache-dir`, an existing executable with the same bytes and
permissions can keep its modification time. This applies to `--programs`
as well. Changed or missing executables are restored. Mixed Rust hosts
still relink so changes to included files take effect. The prebuilt
Windows GNU linker omits the build time from the executable. Set
`RUSTV_FORCE_REBUILD=1` to replace even unchanged outputs.

For repeated edits to a larger application, add `--incremental` to the
same command. It requires `--cache-dir DIR` and also works with `--programs`.
Unchanged applications still restore their executables. When a source
or asset changes, the backend can reuse intermediate work for that
application and target. The first build may take longer and use much more
disk space. For a clean comparison time several edits in both modes.

```sh
build/kit/rustv1 build --cache-dir build/links --incremental --all-targets \
    --out-dir build/apps examples/word_count.rv -o words
```

Use a private cache on a local disk. The compiler briefly stages the
translation inside `DIR/rustv-incremental` and removes it when the
backend returns. A file already occupying the staging name is left alone.
Remove the intermediate directory between builds to reclaim space.
Use `RUSTV_FORCE_REBUILD=1` to skip both forms of reuse for that invocation.
If you already set `RUSTV_INCREMENTAL_DIR`, unset it before selecting
`--incremental`. The environment variable alone keeps the previous
backend-only mode and bypasses whole-executable restores.

Within a working directory, `--programs` keeps one cached executable per
manifest, program name and target for programs written entirely in RustV.
Reordering the same `sources` entries can reuse that executable. Adding,
moving or removing a file replaces it after a successful link. If a new
file has a syntax error, undoing the edit can restore the last good build.
With `--incremental`, unchanged files in a multi-file program keep their
generated module names even when another file sorts before them. The same
applies to a `RustV.toml` project, including local dependencies. Editing
the source list replaces the project's previous successful link for
that output name and target.

To save only backend intermediates, use
`rustv build --incremental-dir .rustv/cache`. This also works with
`--programs` and the [ordinary compiler](toolchain.md#reuse-work-between-edits).
Use `--incremental-dir` separately from `--cache-dir` and `--incremental`.

With `--incremental`, an ordinary application can also restore a link
after a comment or formatting edit. The compiler reads and translates
the edited files first. Reuse requires identical generated code,
resolved module and package sets, source paths, embedded assets and
other link inputs. Moving a function or a traced operation can change the locations in a
panic report and trigger a rebuild. Adding an unused import can also
change the link.
A syntax error is reported even when a previous executable exists.

An explicit source list on the command line still uses the set of paths
to distinguish cache entries. Without `--incremental`, and for Lantern,
the key also includes the source contents after Rust import.
All modes check generated code, embedded asset contents, optimization and incremental modes,
the native driver, target manifest, library file stamps, selected compiler
inputs and relevant environment settings. The compiler hashes executable bytes with
SHA-256 as it copies them into or out of the cache. It verifies the
digest before accepting a restored file. The compiler prints `reused TARGET PATH` on
stderr for hits. Invalid entries and unsupported cache inputs fall back
to linking. Cached and freshly linked files share the same staging rules.

If two identical builds both link, check the environment. An explicit
target linker disables reuse for that target. Setting `RUSTV_FORCE_REBUILD`
or using a nonempty `RUSTV_INCREMENTAL_DIR` skips the link cache for the
entire build. RustV also skips it when a variable starts with `LD_`,
`DYLD_`, `LLD_`, `LLVM_`, `RUSTC_`, `LIBRARY_PATH`, `COMPILER_PATH` or
`GCC_EXEC_PREFIX`. These settings can change which tools or libraries
the linker uses. For example, some CI runners set `LD_LIBRARY_PATH`
when installing Python. Keep any settings your application needs.

Use a trusted cache and immutable SDKs. A checksum detects accidental
damage. Anyone who can write this directory can supply executable code.
Clear it or choose a fresh directory when replacing an external platform
SDK, system linker, sysroot or other toolchain component in place.
The driver does not hash system headers or every library's contents.
No shared or network cache is required. Omitting the flag leaves the
cache untouched.

## Carry the backend with the SDK

Add `--embed-tools` during preparation to copy the installed rustup
compiler and standard library components for the host and selected
targets. The builder reads the rustup component manifests. Pass
`--embed-tools --embed-cargo` to include the matching Cargo executable,
notices and manual pages as the release kits do.
When Zig is selected, use an unpacked Zig distribution with its
`lib` directory and `LICENSE` next to the executable. The kit includes
these files too. This trades local disk space for a relocatable build
environment. Move the entire SDK together. An explicit `ZIG` overrides
the embedded Zig. A platform SDK such as macOS, Android or MSVC and
any separately selected linker remain external. No Apple SDK is copied.
Review component notices before redistributing any kit.

The builder links a sample for every target before publishing the SDK.
`python3 tests/sdk/portable_sdk.py SINGLE_SDK` exercises a single target.
`python3 tests/sdk/multi_target.py MULTI_SDK` tests both native compiler
stages with mixed inputs, changed sources and a forced link failure.
The tests execute only binaries matching the host triple.

## Module coverage

Run `rustv1 --modules` to list the standard modules shared by the installed packs.
The compiler also [lists imports by target](cli.md#list-available-imports) with `rustv1 --modules --json`.
These include `cli`, `csv`, `fs`, `grid`, `hash`, `math`, `music`, `seq`,
`text`, `time` and `url`. Existing platform limits on individual operations
still apply. Compressed JSON snapshots require the full profile.

For a read-only loopback server, import [`sdk local_http`](local-http.md).
The portable kits include this package. [Add the HTTP client](#add-the-http-client)
for outbound requests. The `std http` server API requires the full SDK. Run `rustv check examples/server.rv`
from a checkout to verify the installed package. `check --fast` alone
checks the source and cannot confirm that a module is installed.

RustV 0.0.8 kits include [`std crypto`](api/crypto.md) and can read
existing [`encoding.open_aes256_gcm`](api/encoding.md#open-an-authenticated-message)
messages. Use a full build for this operation on 0.0.2.

Kits prepared without `--headless` include `qr`, `raster`, `sdl`, Lantern
core and the public types for checking games. In RustV 0.0.8,
[run game logic tests](lantern-web.md#check-the-harvest-in-pearlight)
with `rustv test`. You can test movement and scoring without a display.
Native engine calls need the [Lantern component](#add-lantern-to-a-release-kit) or the combined Linux Lantern SDK.

The release kits can export a playable page right away. If you built your own
kit, extract the [offline manual](README.md) into a folder named `site`
beside `rustv1` or set `RUSTV_DOCS` to the extracted folder.

```sh
rustv1 new --lantern --template garden song
rustv1 check song
rustv1 web --playground song -o song.html
```

Open `song.html` and tap the flowers. [Native game windows](lantern.md) require the separate engine build.

Portable native programs can [run child processes](api/process.md).
Programs launched by name must be installed separately. An optional
[HTTP component](api/http.md) provides client calls.

Use the [full toolchain](toolchain.md) for Cargo imports,
repository storage, archive, playback, desktop, document, Git, HTTP servers,
LFS, Parquet, service, syntax and vault APIs. The portable
profile omits the Linux shared runtime image.
It leaves the default workspace features and Linux packaging intact.
