# Your first RustV program

Write a greeting in one file. You can run it in the browser, change the message, then build the same program as a native application.

## Try it in the browser

Choose **Run here** in the interactive guide to see the output below the code.

```rustv
fn main() {
    let name = "RustV";
    let greeting = "Hello, " + name;
    print(greeting);
}
```

The program prints `Hello, RustV` followed by a newline. The binding `name` has type `text`. The `+` operator joins two pieces of text. Here the comma and space are part of `"Hello, "`. Each statement ends with a semicolon. For a whole list of names, use `text_join` to insert a separator between them.

**Try a change.** Open [your first lesson](index.html#play/hello), replace `"RustV"` with `"Lantern"` and press Ctrl + Enter or Command + Enter. The new output should be `Hello, Lantern`. Change `"Hello, "` to `"Hello / "` and predict the next line before running again.

The browser checks your code with RustV’s compiler front end and runs a [subset of the language](playground.md#understand-the-browser-target) locally. Use the download button above the program to save the original `main.rv`. To save your edits, choose **Download** in the playground.

## Use an installed SDK

These examples use RustV 0.0.8. The [portable SDK](portable-sdk.md#use-a-release-kit) supports Windows, macOS and Linux on x86-64 and ARM64. After installation, open a new terminal in the directory containing the downloaded `main.rv`.

```sh
rustv --version
rustv check --fast main.rv
rustv run main.rv
```

Expect `rustv 0.0.8` and the greeting. The [fast check](toolchain.md#check-rustv-without-a-rust-compiler) checks the source without building an executable. If the check passes but the program fails to build, use `rustv doctor` to test the SDK and linker. See [Manage the SDK](portable-sdk.md#manage-the-sdk) for updates.

If you extracted the kit yourself, use `./rustv1` in a terminal or `.\rustv1.exe` in PowerShell from the kit directory. The included greeting there is named `hello.rv`.

## Use the self-contained Linux SDK

On x86-64 GNU/Linux, extract an SDK archive into a directory where it can stay. Set `RUSTV_SDK` to its absolute path. The compiler, backend, linker and standard libraries are packaged together.

```sh
export RUSTV_SDK="$HOME/.local/share/rustv/0.0.8"
mkdir -p "$RUSTV_SDK"
tar -xzf rustv-linux-sdk.tar.gz -C "$RUSTV_SDK"
"$RUSTV_SDK/rustv1" --version
"$RUSTV_SDK/rustv1" --modules
"$RUSTV_SDK/rustv1" --lantern
```

Save the original program as `hello.rv`. If you downloaded `main.rv`, rename it or use that filename in the build command. Compile and run it from the same directory.

```sh
"$RUSTV_SDK/rustv1" build hello.rv -o hello
./hello
```

A program built this way locates the runtime through the installed SDK. Rebuild after moving the installation. An application that uses only standard imports needs no Cargo manifest and performs no crate downloads during compilation.

For a quick edit and run, use `"$RUSTV_SDK/rustv1" run hello.rv`. Pass arguments after `--`. The temporary binary is removed on exit. With the Lantern SDK, [create a game and preview a frame](lantern.md#start-a-game) or [try it in the browser](index.html#play/glow).

## Build from source

Use a recent matched Rust compiler and Cargo, GNU Make 4.3 or later, Python 3.11 or later, Git, a C compiler, `ar`, pkg-config, and the libc, OpenSSL and ALSA development headers. Run these commands at the repository root.

```sh
make compiler
build/rustv1 --version
build/rustv1 check examples/word_count.rv
build/rustv1 build examples/word_count.rv -o build/word-count
build/word-count "pear apple pear"
```

Expect two rows in ascending key order.

```text
apple,1
pear,2
```

The source build uses Cargo to compile the SDK, including its [mirrored sources](../stdlib/vendor/README.md). Run `make sdk-linux` to package the standard installation. See the [toolchain guide](toolchain.md) for stage checks, relocation, optional components and Rust interoperability.

## Check a project

Run `rustv1 check main.rv` while you edit. A
successful check returns zero and leaves no executable. The compiler checks
types, imports and embedded files. It skips linking and running the program.
A later build can still find a missing native library at link time.

* `rustv1 check pond` checks `pond/main.rv`. The portable SDK includes
  Lantern’s public types, so you can check [a game](lantern-sketch.md)
  without installing the engine. A check opens no window or audio device.
* `rustv1 check main.rv colors.rv` checks both files as one program.
* `rustv1 check --lib colors.rv` checks helper functions without requiring
  `fn main()`.

A [Cargo project](toolchain.md) with `use rust` still uses its local Cargo
toolchain, build scripts and cache. Check trusted projects just as you would
when building them.

## Read a compiler error

Open [the greeting](index.html#play/hello) and insert `name = "Lantern";` on a new line immediately below `let name = "RustV";`. Keep the four spaces of indentation. Choose **Run**.

```text
main.rv:3:5: cannot modify immutable binding name
```

The message points to the assignment in `main.rv`, line 3, column 5. Choose **Go to line 3** to put the cursor there. The declaration one line above tells you why the assignment failed. A binding created with `let` keeps its original value.

Change line 2 to `let mut name = "RustV";` and run again. The greeting now says `Hello, Lantern`. If the name stays the same throughout your program, keep `let` and set the desired name when you declare it.

The RustV front end checks [which bindings you can change](language.md#functions-and-records). The native backend also checks the generated Rust types. If a message mentions a name such as `rv_main`, see [where diagnostics come from](toolchain.md#where-diagnostics-come-from).

## Choose a path

* [Learn the language](language.md) through types, functions, control flow and error handling.
* [Work through a station report](collections.md) with ordered sets and optional measurements.
* [Read an API signature](api.md#read-a-signature) and find examples by argument or return type.
* [Build a CLI](cli.md) that parses flags, reads a byte stream and prints a checksum.
* [Draw with LanternEngine](lantern.md) on a frame or in a window.
* [Explore the standard library](standard.md) by module and capability.
