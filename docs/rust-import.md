# Importing Rust source into RustV

The SDK includes `rustv-import`, which translates supported Rust functions and their data types into editable RustV. The ordinary RustV compiler builds the result against the precompiled SDK. Gitbox uses translated code to recognize forge providers, choose token defaults, classify document errors, identify training text and Git LFS pointers, and construct export manifest paths. [Provider defaults](../ports/gitbox/provider.rv) · [Document errors](../ports/gitbox/document_failure.rv) · [Export helpers](../ports/gitbox/imported_export.rv) · [Manifest paths](../ports/gitbox/export_manifest.rv)

## Building a program

Save the following as `example.rs` and set `sdk` to the absolute path of your installed SDK.

```rust
enum Provider { GitHub, GitLab }

fn parse_provider(name: &str) -> Option<Provider> {
    match name {
        "github" => Some(Provider::GitHub),
        "gitlab" => Some(Provider::GitLab),
        _ => None,
    }
}

fn token_env(name: &str) -> Option<&'static str> {
    match parse_provider(name)? {
        Provider::GitHub => Some("GITHUB_TOKEN"),
        Provider::GitLab => Some("GITLAB_TOKEN"),
    }
}

fn main() {
    println!("{}", token_env("gitlab").unwrap_or("unknown"));
}
```

```sh
"$sdk/rustv1" build example.rs -o example
./example
```

This prints `GITLAB_TOKEN`. To save the translation for editing, run the importer directly. A build can also take several source files, including a mixture of `.rs` and `.rv`.

```sh
"$sdk/rustv-import" example.rs > example.rv
"$sdk/rustv1" build example.rv -o example
```

## Porting functions from a larger module

`--function` selects a top-level free function. Repeat it for each function in the file that you want to include, including any callees. The importer emits the structs and enums those functions use, follows their field and payload types, and inlines supported string constants. It parses the whole source file. Whole-file mode also checks every top-level item. Translation errors identify the Rust source path, line and column. The importer writes output after translation succeeds.

For example, these two Gitbox functions share the `Provider` enum. The command emits the enum once alongside both functions.

```sh
"$sdk/rustv-import" --function parse_provider_name --function default_token_env \
    /path/to/gitbox/src/app.rs > provider.rv
```

## Supported Rust

| Area | Examples and scope |
| --- | --- |
| Values and expressions | `bool`, `u64`, `usize` on the 64-bit SDK, `u8`, `()`, `String`, string slices, literals, calls to included functions, boolean operators and unsigned comparisons. Give integer literals above `2147483647` an explicit suffix such as `u64`. |
| Control flow | Typed and inferred locals, `let mut`, local assignment, `+=` and `-=` for supported integers, `return`, tail expressions, `if`, `if let`, `while`, `while let`, `break` and `continue`. Bounded integer loops support both `for i in start..end` and `for i in start..=end` with an immutable binding or `_`, compatible `u64` or `usize` bounds, or nonnegative integer literals. A variant match can produce a value. A tail match can use literal alternatives or guarded arms with a final wildcard. |
| Collection loops | Iterate over an owned `Vec<T>` directly or via `into_iter()`. Use `for &value in &xs` or `xs.iter().copied()` for integer and boolean vectors. An enumerated borrow can bind `(index, &value)`. Iterating over borrowed records permits reading supported fields. Byte slices support `for byte in data`, `for &byte in data`, `iter()` and `iter().copied()`. Append `enumerate()` to a supported iterator to bind `(index, value)` with a zero-based `usize` index. Either binding can be `_`. |
| Optional values and errors | `Option<T>` and `Result<T, E>`, including nested combinations, `Some`, `None`, `Ok`, `Err`, and `?` with a compatible return type. Supported methods include `then_some`, `unwrap_or`, `ok_or`, `is_some`, `is_none`, `is_ok` and `is_err`. |
| User-defined types | Non-generic structs with named fields and enums with unit, tuple or named payloads. Construction preserves field-initializer order. Patterns can bind or ignore payloads. Immutable `&Record` parameters support reading scalar fields such as `u64` and `bool`. |
| Vectors | Construct with `vec![…]`, a typed binding such as `let mut xs: Vec<u64> = Vec::new();`, or `Vec::<u64>::new()`. Use `len()`, `is_empty()`, indexed reads such as `xs[i]`, and owned slices such as `xs[1..=3].to_vec()` or `xs[start..].to_vec()`. Vector indices and slice bounds use `usize`. Use `contains(&value)` when elements support equality. Mutable locals support `push(value)`, `pop()`, `extend(other_vec)`, `truncate(usize)` and `clear()`. Use `sort()` on mutable vectors and `is_sorted()` on either mutable or immutable vectors of supported unsigned integers, booleans or strings. The supported `extend` argument is an owned vector of the same element type. Give empty vectors an element type when updating them. |
| String construction | Initialize with `String::new()`. A mutable `String` local supports `push_str(&str)`, `+= &str`, `push(ch)` with a `char` value, and `clear()`. Both string slices and owned strings support `repeat(usize)` and `chars().count()`. |
| UTF-8 traversal and search | `chars()` yields characters, `chars().enumerate()` counts scalar positions, and `char_indices()` yields `(usize, char)` pairs with byte offsets. `find` and `rfind` accept string slices and characters. Use `&s[start..end]` for indexing and `s.get(start..end)` for a checked read. Both support open and inclusive bounds. |
| Text segment loops | Use `lines()`, `split_whitespace()` or `split(pattern)` directly in a `for` loop, optionally followed by `enumerate()`. Each item has Rust type `&str`. Split patterns can be characters or string slices. |
| Text and native paths | Selected string operations include ASCII lowercase, prefix and suffix checks, `rsplit_once` and byte classification. `&Path`, `PathBuf`, `&OsStr` and `OsString` map to RustV native paths. Gitbox uses `file_name`, `parent`, `with_file_name`, OS-string append and fallible `to_str`. Native paths preserve non-UTF-8 names on Unix. |
| Byte slices | Immutable `&[u8]`, byte literals, membership with `contains(&byte)`, checked `get`, indexing, inclusive and half-open slices, UTF-8 validation and selected iterator predicates. Out-of-range indexing fails and out-of-range `get` returns `None`. In a `for` loop, `chunks(width)`, `chunks_exact(width)`, and `windows(width)` yield byte slices and accept a `usize` width. For example, `for (i, pair) in data.chunks_exact(2).enumerate()` visits complete pairs with their zero-based ordinal. Predicates used by Gitbox include byte-range tests and matching a literal window. |
| Output | `println!("literal")` and `println!("{}", value)` for supported text, boolean and integer values. Selected `format!` expressions support Gitbox path messages and suffixes. |

The importer expects valid Rust and the standard meanings of the types, macros and methods it recognizes. Its type checks cover this subset. Borrowed outputs with an elided lifetime require one borrowed input. In these functions, the importer conservatively rejects `as_bytes()` on an owned `String`. A byte chunk from the borrowed input can be returned. RustV represents text, byte slices and native paths as values. Explicit lifetime relationships, mutable references, borrowed named-type returns and moves of owned fields through a borrowed struct are outside the subset.

User-defined generic types, trait implementations, arbitrary derives, layout-sensitive attributes such as `repr(C)`, explicit enum discriminants, general iterator and closure translation, async Rust functions and Cargo project resolution are also outside the subset. Import and test a supported module or individual functions incrementally. Existing RustV `use rust` interop builds external crates through Cargo. The SDK compiles the importer's `syn` dependency once when packaging the toolchain. [Toolchain](toolchain.md)

## Checking the Gitbox translation

From the RustV source tree, set `sdk` to an extracted Linux SDK or to the absolute path of the local `build` directory. Use a Rust compiler for the reference executable. The following commands also compare fixture translations with a checkout of the [pinned Gitbox revision](https://github.com/ktheindifferent/gitbox/tree/ac2fcf9f41c2f60adf087f3b9fd7b3af67173faf).

```sh
gitbox=/path/to/gitbox
for test in rust_import rust_import_paths rust_import_bytes rust_import_records; do
    python3 "tests/$test.py" "$sdk/rustv-import" "$sdk/rustv1" --upstream "$gitbox" || exit 1
done
python3 tests/rust_import_control.py "$sdk/rustv-import" "$sdk/rustv1"
```

The suites compare separately built rustc and RustV programs. Cases include all seven document error categories, non-UTF-8 filenames, path suffixes, malformed JSON strings, all 256 byte values, slice bounds, provider names, payload-carrying research enums, field evaluation order and nested error propagation. The path, byte, record and classifier suites also run from local fixtures when you omit `--upstream`. [Classifier](../tests/rust_import.py) · [Paths](../tests/rust_import_paths.py) · [Bytes](../tests/rust_import_bytes.py) · [Named types](../tests/rust_import_records.py) · [Control flow](../tests/rust_import_control.py)
