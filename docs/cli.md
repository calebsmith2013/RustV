# Building a command-line tool

The SDK supplies option parsing, native paths, byte streams and BLAKE3. A RustV application imports those modules directly. Use `rustv1 --modules` to list the standard modules in an installation. Use `rustv1 --version` to check the driver.

## List available imports

Use these commands with the RustV 0.0.8 compiler. Each list is sorted by the name you use in `use std`.

| Command | Standard modules shown |
| --- | --- |
| `rustv --modules` | Native modules in this SDK. Portable kits show the modules shared by the installed target packs. |
| `rustv --modules --sync` | Imports accepted by [synchronous Rust modules](embedded.md#scope). |
| `rustv --modules --web` | Imports supported by the compiled WebAssembly target. |
| `rustv --modules --json` | All three lists in a JSON object with the keys `native`, `synchronous` and `compiledWeb`. |

The last two target lists describe which imports the compiler accepts. A web build still needs the [Lantern component](portable-sdk.md). Individual calls can have additional platform requirements. For example, `io` is available in compiled web programs, where streams use the application's console.

## Read files or standard input

Build the [checksum example](../examples/checksum.rv) and compare a pipe with a file.

```sh
make compiler
build/rustv1 build examples/checksum.rv -o build/checksum
printf abc | build/checksum --bare
printf abc > build/input.txt
build/checksum build/input.txt
build/checksum --help
```

The first digest starts with `6437b3ac`. The second command adds two spaces and the filename. Keep filenames as `path` through parsing and I/O. `fs.display` substitutes a replacement character for invalid Unicode bytes and is intended for display. `path_text` reports conversion errors.

## Declare the interface

The playground supplies the arguments `-n2 Sam`. If you build the program as `greet` in the current directory, run `./greet -n2 Sam` for the same result.

```rustv playground id=greet args=-n2 Sam
use std cli;

fn main() -> int {
    let spec = cli.command("greet", "1.0", "Greet a reader", [
        cli.default_value(cli.number("times", "n", "N", "Repetitions"), "1"),
        cli.required(cli.positional("name", "NAME", "Reader"))
    ]);
    match cli.parse_args(spec) {
        err(issue) { return cli.report(issue); }
        ok(flags) {
            let count = option_unwrap_or(cli.get_int(flags, "times"), 1);
            let name = option_unwrap_or(cli.get(flags, "name"), "");
            for i in 0..count { print(text_join(["Hello", name], " ")); }
            return 0;
        }
    }
}
```

```text
Hello Sam
Hello Sam
```

Try `-n3 Sam` to add a third greeting. An invalid unsigned integer reports a usage error and returns status 2. `--help` and `--version` return status 0. Omit generated version handling by supplying an empty version.

`cli.command(name, version, description, arguments)` returns a `cli.Command`. Arguments are a list of `cli.Argument` values. Use bare long names and either one alphanumeric short name or `""`. Give each parameter a help string. Two newlines separate the summary used by `-h` from further detail shown by `--help`.

| Declaration | Reading a `cli.Matches` value |
| --- | --- |
| `cli.flag(name, short, help)` | `cli.has(flags, name)` returns whether the user supplied it. |
| `cli.count(name, short, help)` | `cli.occurrences(flags, name)` counts occurrences up to 255. |
| `cli.value(name, short, label, help)` | `cli.get(flags, name)` returns `option<text>`. |
| `cli.number(name, short, label, help)` | `cli.get_int(flags, name)` returns `option<int>`. |
| `cli.file(name, short, label, help)` | `cli.get_path(flags, name)` returns `option<path>`. |
| `cli.positional(name, label, help)` | Read a positional text argument with `cli.get`. |
| `cli.operand(name, label, help)` | Read a positional native path with `cli.get_path`. |

Apply `cli.required(arg)` to require an argument or `cli.repeat(arg)` to collect multiple values. Use `cli.values`, `cli.numbers` or `cli.paths` to retrieve those values in input order. Put required operands before optional ones and a repeated operand last. Use `--` to stop option parsing, or `cli.allow_hyphen(arg)` to accept option-like values for one parameter.

`cli.choices(arg, ["json", "csv"])` limits a text value. `cli.default_value(arg, "5")` supplies a default that passes through the argument's parser. `cli.has` only reports values provided on the command line. `cli.requires(arg, other_name)` and `cli.conflicts(arg, names)` express relationships by name. Single-value readers return `none()` for missing names or incompatible types. List readers return an empty list.

Add a child with `cli.subcommand(parent, child)`. Repeat to nest commands. `cli.selected(matches)` yields the child name as an option. `cli.child(matches, name)` yields an optional child match. Read each level's arguments from that level's match.

`cli.require_command(spec)` requires one of the declared subcommands and shows help on an empty invocation. `cli.after_help(spec, examples)` appends examples. `cli.display_name(spec, name)` controls the name used in version and help output.

Use `cli.required_unless(arg, names)` to require an argument unless the user supplied at least one of the named alternatives. Apply `cli.ignore_case(arg)` to case-insensitive text choices. `cli.path_hint(arg)` tells shell completions that a native path or a text argument can be filled with a filename.

Use `cli.command_alias(child, "colour")` to accept an alternative child name without listing it. `cli.selected` returns the canonical name. Duplicate names and aliases across siblings are rejected. `cli.long_about(spec, text)` sets a separate long description. `cli.alphabetical(spec)` sorts commands and flags in usage output. `cli.hide_default(arg)` and `cli.hide_choices(arg)` omit the corresponding help details while retaining the default and validation.

Add alternate spellings with `cli.alias(arg, long, short)`. Pass an empty string for either unused spelling. Alternate spellings stay out of the help text. `cli.summary(arg, brief)` overrides only the short help description. `cli.help_template(spec, template)` customizes the layout with placeholders such as `{name}`, `{version}`, `{usage}` and `{all-args}`.

`cli.parse_args(spec)` uses the process arguments. `cli.parse(spec, paths)` accepts an explicit `list<path>` without the executable name. Both return `result<cli.Matches, cli.Diagnostic>`. Parsing never exits. Diagnostics carry `message`, `status` and `stderr`. Use `cli.report(issue)` to write the message to the intended stream and return a status, or inspect the fields in a test.

Use `cli.visible_alias(arg, long, short)` to list aliases in help. Use
`cli.short_only(arg)` for a short option without a long form and
`cli.hidden(arg)` to omit a compatibility switch from help. With
`cli.overrides(arg, other_name)`, the last of the two arguments wins.
`cli.nonzero(cli.number(...))` rejects zero. Apply `cli.range(arg, minimum, maximum)`
to an integer argument to restrict both user input and defaults to an
inclusive range. An empty range yields a diagnostic. Supply one help string per
possible value using `cli.describe_choices(cli.choices(arg, values), descriptions)`.

Use `cli.help_width(spec, columns)` to cap line wrapping at 1 to 4096
columns. `cli.completion(spec, shell)?` returns a completion script for
`bash`, `elvish`, `fish`, `powershell` or `zsh`. Offer it as output
from a command such as `myapp --completion fish`. The SDK does not install
anything into a user's shell. Generate a fresh script after adding options,
aliases, choices or subcommands. The scripts follow the selected command
and consume option values before looking for another subcommand.
`cli.hidden` and `cli.hide_choices` control suggestions. Treat the generated
text as shell code and use trusted command definitions.

Pass a declared value and a short spelling to `cli.choice_alias(arg, "uuid7", "u7")`. Either spelling yields `"uuid7"` from `cli.get`. Aliases must be distinct from other spellings in the same option, including when `cli.ignore_case` is set. An unknown target yields a command diagnostic.

`cli.fixed_width(spec, columns)` sets an explicit wrapping width up to 4096 for the whole command tree. Zero preserves the source layout. `cli.hidden_command(child)` leaves a subcommand callable while omitting it from help. Use `cli.author(spec, name)` to add author metadata and `cli.manpage(spec)?` to render the command as roff text in the SDK or playground. An application decides where to save the result.

[Try the argument parser](index.html#play/flags) and inspect `--help` without installing the native SDK.

## Stream bytes

`io.stdin()` returns an `io.Reader`. `io.open(file)?` opens a buffered file reader. A dash is a literal filename unless your program chooses to interpret it as standard input. Copies share a single cursor. Read operations run on workers.

| Operation | Behavior |
| --- | --- |
| `io.read_chunk(reader, size)?` | Read up to 1–16,777,216 bytes per call. A short read may precede more data. An empty buffer signals EOF. |
| `io.read_up_to(reader, size)?` | Fill the request unless EOF arrives first. Accept zero through 16 MiB. On live input this may wait for more data. |
| `io.skip(reader, distance)?` | Seek forward on files, or consume bytes on stdin and pipes. Return the distance traversed. A file can seek beyond EOF. |
| `io.seek(reader, offset)?` | Set an absolute file position and return it. |
| `io.seek_tail(reader, length)?` | Seek to a file position the specified number of bytes before EOF. Return its absolute position. |
| `io.read_all(reader, limit)?` | Collect the remaining bytes. Read at most one byte past the limit and report an error on excess input. |
| `io.next_line(reader)?` | Return an optional UTF-8 line without LF or CRLF. Preserve empty lines and the final unterminated line. |
| `io.write_bytes(data)?` | Write all bytes to stdout and flush, without text conversion or a newline. |
| `io.write_text(value)?` and `io.write_line(value)?` | Write UTF-8 and flush. The latter adds a newline. |
| `io.stdin_terminal()` and `io.stdout_terminal()` | Test whether the corresponding stream connects to a terminal. |

## Display bytes in a terminal

Build [one row of a byte viewer](../examples/byte_view.rv) with the SDK.

```sh
build/rustv1 build examples/byte_view.rv -o build/byte-view
printf 'xRV\377' | NO_COLOR=1 build/byte-view -s1 -c3
```

The row reads `00000001 52 56 FF`. The first number is the actual byte
offset. The viewer uses [`cli.range`](api/cli.md#validate-numbers-and-count-switches) to accept lengths
from 1 through 256 for both `--length` and its alias `--bytes`. Invalid
lengths exit with status 2 before the viewer opens a file or reads stdin.
At the end of input a row can contain fewer bytes than requested.

`text.radix(value, base, width, uppercase)?` converts an
unsigned integer to base 2 through 36, padding with zeros to at least
`width` digits. Width can be zero through 4096. Larger values retain
all significant digits.

Import `use std terminal;` and check `terminal.size()` for an optional
record with `columns` and `rows`. Piped output often has no known size.
`terminal.stdout_colors()` and `terminal.stderr_colors()` report
`basic`, `palette` and `truecolor` support independently. Use
`terminal.foreground("cyan")` for an optional ANSI prefix or
`terminal.rgb(40, 180, 255)?` for 24-bit color. Each channel accepts
0 through 255. Append `terminal.reset_foreground()` to restore the
default foreground. The program chooses when to emit those bytes.

## Replace text and binary data

Build the [record filter](../examples/replace.rv) and feed it lines of different lengths.

```sh
build/rustv1 build examples/replace.rv -o build/replace
printf 'draft draft\ndraft' | build/replace
```

The output is `ready draft`, a line break, then `ready` with no final newline. A record can contain arbitrary bytes. The delimiter itself is copied unchanged. For NUL-separated records pass `0` in place of `10`.

* Use `regex.escape(find)` for a literal search. `regex.replace(pattern, text, replacement, limit, literal)` accepts a pattern from `regex.compile`. Zero replaces every match. Set `literal` to true to insert replacement text verbatim. Otherwise `$1` and `$name` expand captures. Use braces to separate a capture from neighboring letters.
* `regex.compile_bytes(pattern, ignore_case, multiline, dot_all)?` creates a `regex.BytePattern`. Use `(?-u:...)` within a pattern to match raw bytes outside UTF-8. `regex.replace_bytes(pattern, data, replacement, limit, literal)` accepts and returns `bytes`.
* `regex.replace_records(pattern, reader, writer, delimiter, replacement, limit, literal)?` works on one record at a time. Memory use depends on the largest record and its replacement. The limit applies separately to each record. The result counts processed records. Two adjacent delimiters enclose an empty record. EOF after a delimiter adds no record.
* `text.codepoint(ch)` accepts exactly one Unicode scalar and returns `option<int>`. `text.from_codepoint(n)` returns `none()` for a surrogate or any value above `0x10ffff`. `text.parse_radix(digits, base)` returns an optional unsigned integer for bases 2 through 36.

## Publish a completed file

```rustv
use std io;

fn main() -> result<unit> {
    let output = io.stage(path("message.txt"))?;
    io.write(output, b"ready\n")?;
    return io.commit(output);
}
```

`io.stage(file)?` creates a private temporary file in the same directory. It rejects existing directories, symbolic links and other non-regular destinations. Resolve a link explicitly with `fs.canonical(file)?` if you intend to replace its target. A successful `io.commit(output)?` flushes the data and replaces the path by rename. On Unix it keeps the prior read, write and execute bits. Ownership, special bits, extended attributes and hard-link relationships can change. A directory sync error after replacement reports that the file changed.

Copies of `io.Writer` share state. A write failure, `io.discard(output)?` or dropping all handles abandons the staged output. A closed file handle cannot commit again. For `io.stdout()` each write goes directly to the terminal or pipe. Commit flushes the stream. Bytes already written to stdout cannot be recalled.

`io.stdin_terminal()`, `io.stdout_terminal()` and `io.stderr_terminal()` report whether each stream is attached to a terminal. Check each separately, since the user may redirect output to a file while reading diagnostics on screen. See [terminal paint](color.md#style-a-terminal) for styled text.

## Hash a stream

`hash.blake3()` creates an initial state. `hash.keyed(key)?` takes exactly 32 bytes. `hash.derive_key(context)` selects key derivation mode. Each produces a `hash.Blake3`. Save the returned value of every update. Earlier states stay usable, so two tasks can hash separate suffixes of a shared prefix.

* `hash.update(state, bytes)` returns the extended state.
* `hash.read(state, reader)?` reads to EOF without retaining the whole input.
* `hash.pool(threads)?` creates a reusable worker pool. Zero selects the Rayon default. `hash.mapped(state, file, pool)?` uses BLAKE3's parallel file path when available. Only map files that will stay unchanged during the read.
* `hash.digest(state)` returns 32 bytes. `hash.output(state, offset, length)?` returns a slice of the extended output, up to 16 MiB per call. Offsets and lengths count bytes before encoding.
* `hash.equal(left, right)` compares complete byte buffers using AWS-LC on native systems and RustV on the web. Treat lengths as public. The web loop reads both equal-length inputs in full. Browser engines offer no constant-time guarantee. `encoding.hex` and `encoding.hex_upper` format bytes. `encoding.unhex` decodes either case.

## Export a console program

`rustv web --console` exports a text program with editable arguments and
standard input. The page runs locally in a worker. Each run starts a fresh
instance and reports standard output, standard error and the exit code.
No canvas or `use lantern` import is required.

| Output | Command | Requirement |
| --- | --- | --- |
| Standalone HTML with source | `rustv web --console --playground report.rv -o report.html` | Portable SDK and matching offline manual |
| Standalone HTML with compiled code | `rustv web --console report.rv -o report.html` | [Console or Lantern component](portable-sdk.md#compile-console-programs-for-the-web) |
| WebAssembly module | `rustv web --console report.rv -o report.wasm` | [Console or Lantern component](portable-sdk.md#compile-console-programs-for-the-web) and a host for the module |

The standalone [console component](portable-sdk.md#compile-console-programs-for-the-web) supports these options for both `.wasm` and `.html` output.

| Option | Effect |
| --- | --- |
| `-O` | Optimize at link time with a preference for compact output. |
| `-O3` | Optimize at link time for speed. This can increase download size. |
| `--simd` | Enable WebAssembly SIMD instructions. Choose this only when the target supports SIMD. |

Choose at most one of `-O` and `-O3`. Either can be combined with `--simd`.
For example, `rustv web --console -O3 --simd report.rv -o report.wasm`
builds for a SIMD-capable target. Omit `--simd` for a portable fallback.
Measure build time, download size and execution time for your application.
The memory, stack, input and overflow checks stay the same.
Omit these options for `--playground`, programs using graphics and kits
with only the Lantern component.

For HTML, arguments after `--` are the initial values. For instance,
`rustv web --console --playground examples/word_count.rv -o words.html -- "pear apple pear"`
preserves the phrase as one argument. The [word counter](../examples/word_count.rv)
prints one CSV row per word. You can also choose **HTML** in the
[playground](playground.md#save-a-console-program) after a successful run.

The console accepts up to 256 arguments and 32 KiB of UTF-8 input, including
the arguments and one separator between each pair. [`io.read_line`](api/io.md#echo-a-line-of-text)
returns `ok(none())` at the end of the supplied text. Use `io.write_text`,
`io.write_line`, `print` and `stderr` for output. Terminal checks return
`false`. Browser programs can offer a download with `write_bytes`.
A native filesystem, child processes and background tasks require a native
build. The HTML runner stops a program after ten seconds. Keep output
within 64 KiB.

Compiled exports read LF and CRLF as line endings. A lone carriage return
stays in the line. Standard output and error share 65,536 UTF-8 bytes,
including line breaks. If the next write exceeds the remaining space,
the worker skips that whole write, prints `[output limit reached]` once
and stops accepting output. Filling the buffer exactly ends output silently.
A fresh run starts with new input and an empty output buffer.

For a raw module, the [compiled worker](../web/worker.js) exports
`compiledProgram(binary)`. Call the returned function with
`{args: ["two words"], stdin: "line\n"}`. It returns `stdout`, `stderr`
and `status` on completion, or `error` on a runtime failure. A returned
`err(message)` prints `Error: message` on standard error and exits with
code 1. The [module protocol](lantern-web.md#use-the-module-in-a-different-page)
uses `reserve`, `start` and `message`. Console programs need no frame or
update calls.

### Read a text file in a compiled console

For larger input, pass the contents of one file to the raw compiled module.
The host reads the file and supplies its text. A string in the `file` field
is the content itself. The module has no access to a path on the host.

```js
const run = compiledProgram(binary)
const result = run({args: ["report"], stdin: {file: await selectedFile.text()}})
```

The program reads this input with the same `io.read_line()` calls. The
file can contain up to 8 MiB of UTF-8 text. Arguments still have a separate
32 KiB allowance and a limit of 256 entries. The entire serialized launch
message, including JSON escapes, must fit in 12 MiB plus 64 KiB. A string
`stdin` still shares 32 KiB with the arguments. The HTML input boxes,
playground and game protocol keep their existing limits.

### Read binary input in a compiled console

Pass a file to a raw `.wasm` console without converting its bytes to text.
The following program offers up to 8 MiB for download.

```rustv
use std io;

fn main() -> result<unit> {
    let data = io.read_stdin(8388608)?;
    io.save_file(path("copy.bin"), data)
}
```

Write the UTF-8 options and the file into a single reservation. Put the first
file byte immediately after the closing JSON delimiter. Every byte counts,
including spaces, NUL and line endings. Only the console accepts this form.

```js
const wasm = new WebAssembly.Instance(new WebAssembly.Module(binary)).exports
const data = new Uint8Array(await selectedFile.arrayBuffer())
if (data.length > 8388608) throw new Error("Input exceeds 8 MiB")
const header = new TextEncoder().encode(JSON.stringify({stdin: {bytes: data.length}}))
const size = header.length + data.length
const offset = wasm.reserve(size)
if (!offset) throw new Error("Input too large")
const input = new Uint8Array(wasm.memory.buffer, offset, size)
input.set(header)
input.set(data, header.length)
const length = wasm.start()
const reply = new Uint8Array(wasm.memory.buffer, wasm.message(), length)
const result = JSON.parse(new TextDecoder().decode(reply))
if (result.error || result.status) throw new Error(result.error || result.stderr)
const copy = new Uint8Array(wasm.memory.buffer, wasm.file_bytes(), result.file[1]).slice()
```

The worker checks the declared byte count before starting the program.
Do not combine `file` and `bytes`. Each launch starts with a fresh cursor.
See [reading prefixes](api/io.md#copy-a-bounded-prefix) for mixed byte and line reads.

## Build without Cargo

The SDK builder verifies [mirrored crate sources](../stdlib/vendor/README.md) and precompiles their RustV bindings. Creating the base SDK from source requires a compatible Rust toolchain and native development files. The repository includes all locked registry packages for the compiler and standard library. An installed Linux SDK can compile these applications with an empty executable search path and an empty Cargo home.

```sh
make sdk-linux
mkdir -p build/local-sdk build/no-cargo
tar -xzf build/rustv-linux-sdk.tar.gz -C build/local-sdk
env -i PATH= HOME="$PWD/build/no-cargo" CARGO_HOME="$PWD/build/no-cargo" \
  "$PWD/build/local-sdk/rustv1" build examples/checksum.rv -o build/local-checksum
printf abc | build/local-checksum -b
```

Keep the SDK installation in that location while using its applications. To distribute a movable folder or ZIP, [bundle the application](application-bundles.md) from source. For an application compiled with `use rust`, see [Cargo interoperability](toolchain.md).
