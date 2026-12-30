# Distribute a native application

Use `rustv bundle` to give someone a native program they can run without
installing RustV, Cargo or your build directory. Build once on each
operating system and architecture you support. The command targets the
local SDK host on Linux, macOS and Windows, on x86-64 and ARM64.

Use relative names of at most 240 UTF-8 bytes for packaged files.
Rename files whose names end in a space or period, or whose base names
are [reserved on Windows](https://learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file).
This includes `COM¹`, `COM²`, `COM³`, `LPT¹`, `LPT²` and `LPT³` even
with an extension. The playground also rejects `CONIN$`, `CONOUT$`,
`COM0` and `LPT0` and ignores trailing whitespace before the first
extension when checking these names. These limits also apply to shared
library files.

## Make a folder or ZIP

From a source checkout with the compiler on your path, try the
[word counter](../examples/word_count.rv).

```sh
rustv bundle examples/word_count.rv -o counter
./counter/word_count "rain sun rain"
rustv bundle -O examples/word_count.rv -o counter.zip
```

On Windows run `.\counter\word_count.exe "rain sun rain"`. Extract the
whole ZIP before running the program. On Unix choose an extractor that
preserves execute permissions. Keep the files together when moving a
folder. ZIP entries use the stored method and preserve UTF-8 names.

For a project, use a directory, its `RustV.toml` or the current directory.
Choose a new destination with an existing parent. Neither form replaces an
existing output. Use `--locked` to require the current
[dependency lock](toolchain.md#rustv-projects).

```sh
rustv lock report
rustv bundle report --locked -O -o report.zip
```

The executable takes the package name or the source file stem.
`dependencies.json` identifies the platform, processor, packages, asset
names, imported libraries and host requirements. `SHA256SUMS` covers
every other file in the folder, including the report. Verify it inside
the extracted directory with `sha256sum -c SHA256SUMS` when available.
Use a separate trusted channel to authenticate a download.

## Find a file beside the program

In `RustV.toml`, declare the runtime files and additional notices for
the project. Use regular files within the package. Symbolic links,
parent traversal and colliding names fail the build.

```toml
[package]
name = "report"
assets = ["data/stations.csv"]
licenses = ["data/ATTRIBUTION.txt"]
```

The application keeps `data/stations.csv` at that same relative path.
Resolve it from [`fs.application_dir()`](api/fs.md#locate-an-application-asset)
so the caller can start the program in another directory.

```rustv
use std fs;

fn main() -> result<unit> {
    let file = fs.join(fs.application_dir()?, "data/stations.csv");
    print(fs.read_text_bounded(file, 1048576)?);
    ok(())
}
```

Dependencies keep their assets under `dependencies/dep-0001/`,
`dependencies/dep-0002/` and so on. See the package labels in
`dependencies.json`. Embedded data already travels with the executable.
Application and dependency notices appear in `notices/`, including
recognized top-level license files and declared notices. The SDK
contributes its license and available dependency notices. Include other
notices with `--notice FILE`. Review the contents before distribution,
especially when including external libraries.

A bundle can contain up to 4,096 files including checksums, up to 512 MiB
per input file and 2 GiB of input data. The dependency scan accepts at
most 512 native images.

## Include shared libraries

Use `--executable FILE` to package an existing native executable. Add a
project argument to include its assets and notices. This mode skips the
application build. The SDK still compiles the RustV packaging tools.
When building from source, the compiler rejects calls to `sdk_path()`
because the recipient may have no SDK. Check prebuilt programs for
these calls yourself.
Repeat `--library FILE` for every additional library, including libraries
loaded by name at runtime.

```sh
rustv bundle report --executable build/report --library build/libreadings.so --notice COPYING -o report.zip
```

The dependency reader follows the binary import tables without starting
the application. It cannot discover optional plugins opened at runtime,
child commands, external services or files your program selects from
input. Test the result in a clean environment on the intended host.
The recipient needs any libraries listed under `host`. For an additional
system-provided library on Linux or Windows, declare its exact name with
`--host-library NAME`. This records a requirement and leaves installation
to the recipient.

- Linux accepts little-endian ELF64 programs. Ordinary applications use
  the host loader. Applications with included libraries use a `/bin/sh`
  launcher and a private `lib/` directory. Avoid `:` and `;` in the
  installation path because the loader treats them as separators.
- The bundled x86-64 Linux SDK normally links programs to its own absolute
  loader and search paths. Run `rustv bundle` on the project to link it
  for relocation. The launcher selects the packaged loader, libraries
  and certificate file. An existing `SSL_CERT_FILE` still takes priority.
  A prebuilt executable pointing into the SDK fails inspection.
- macOS accepts thin 64-bit Mach-O images. Use `@executable_path/lib/`
  or a matching `@rpath/` for included dylibs. System frameworks and
  libraries under `/usr/lib/` stay on the host.
- Windows accepts PE32+ executables. DLLs sit beside the program.
  The report includes ordinary imports and delay-loaded libraries,
  including any system or Visual C++ runtime DLLs required by the program.

The bundle command does not sign, notarize or publish the application.
