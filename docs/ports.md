# Command-line recipes

A RustV program can take native paths as arguments and pass bytes through a
pipe. These examples use the development SDK from the repository root.
Follow [the toolchain guide](toolchain.md) to prepare `build/rustv1`.

## Compare a file with a pipe

The [checksum program](../examples/checksum.rv) accepts a file or standard
input. The `--bare` option prints only the BLAKE3 digest, which lets a
script compare results without removing filenames.

```sh
build/rustv1 build --sdk-only examples/checksum.rv -o build/checksum
printf 'abc' > build/sample.txt
build/checksum --bare build/sample.txt
printf 'abc' | build/checksum --bare
```

Both lines start with `6437b3ac`. Add a newline to one input and compare
the digests again. The newline is a byte of data. See
[hashing a stream](cli.md#hash-a-stream) for the read loop.

## Change the first match on each line

The [replacement program](../examples/replace.rv) treats each input line
as a record. A limit of one changes just the first occurrence of `draft`
in that record. The pattern uses [byte matching](api/regex.md), so the
other bytes pass through unchanged.

```sh
build/rustv1 build --sdk-only examples/replace.rv -o build/replace
printf 'draft draft\ndraft copy\n' | build/replace
```

```text
ready draft
ready copy
```

## Inspect the bytes

The [byte viewer](../examples/byte_view.rv) displays a starting offset
followed by a row of hexadecimal values. Pipe the previous program into it
to see the five bytes of `ready` followed by a line feed.

```sh
build/rustv1 build --sdk-only examples/byte_view.rv -o build/byte-view
printf 'draft\n' | build/replace | build/byte-view --length 6
```

```text
00000000 72 65 61 64 79 0A
```

Try `--offset 1 --length 4` to skip the first byte. For terminal-aware
color and redirected output, see [terminal capabilities](api/terminal.md).

## Edit a setting

The [configuration example](../examples/toml_query.rv) reads `app.name`
from an in-memory TOML document, prints its current value and then prints
the edited document. The comment beside the value survives the edit.

```sh
build/rustv1 build --sdk-only examples/toml_query.rv -o build/settings
build/settings
```

To apply the same change to a file, first [query the document](toml.md)
and validate the new value. Then [stage the output](cli.md#publish-a-completed-file)
and commit it only after every write succeeds.
