# Importing Rust source into RustV

The SDK includes `rustv-import`, which translates supported Rust functions and their data types into editable RustV. The ordinary RustV compiler builds the result against the precompiled SDK. Start with a complete file or select a set of functions.

For a Cargo workspace with platform bindings, traits or macros, see
[Porting a Cargo project](native-projects.md). It supports mixed native
and ordinary RustV modules while you migrate one component at a time.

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

The two functions in `example.rs` share the `Provider` enum. The command emits the enum once alongside both functions.

```sh
"$sdk/rustv-import" --function parse_provider --function token_env \
    example.rs > provider.rv
```

## Import numeric functions

Save these functions in `samples.rs`. The two widths matter when a calculation must preserve Rust's rounding.

```rust
#[inline]
fn blend(a: f32, b: f32, weight: f32) -> f32 {
    (1.0 - weight) * a + weight * b
}

fn interval(x: f64, y: f64, height: f64) -> f64 {
    (x - y).abs() * height / 2.0
}
```

Run `rustv-import samples.rs > samples.rv` and inspect the result. The first literal becomes `1.0f32` and the divisor becomes `2.0f64`. The importer retains the order of operations. For example, rewriting the interpolation as `a + (b - a) * weight` can change the last bits.

Floating-point methods `is_nan()`, `is_infinite()` and `is_finite()` use the matching [RustV math predicates](api/math.md#classify-floating-point-values). The importer preserves the receiver's width.

The importer handles finite literals, numeric constants initialized with a literal, selected standard constants such as `std::f64::consts::LN_2`, and plain `#[inline]` hints. An unsuffixed floating literal takes its width from a direct expected type or its other typed operand. A standalone floating literal defaults to Rust's `f64`. Use explicit annotations or suffixes when inference spans several statements. Give negative integer literals an `i64` suffix when their type is unclear.

The generated code uses [math functions](api/math.md) for checked signed arithmetic, supported wrapping operations, conversions, minima, maxima, trigonometry, logs and exponentials. Conversions using `as` cover `i64`, `u64`, 64-bit `usize`, `f32` and `f64`, including promotion of `u8` operands. Converting a float to an integer truncates it and saturates at the target limits. Converting a signed integer to an unsigned integer preserves its bits. Arbitrary narrowing to smaller integer widths remains outside the subset.

Imported `asin` and `acos` use RustV's angle calculations. Rounding can differ by a few steps from a host Rust build. Near the square root of one half, the two angles are nearly equal. Compare their difference with an absolute tolerance because a small change in one angle can be large relative to the difference.

Use checked methods when overflow is part of the algorithm. The importer maps `checked_add`, `checked_sub` and `checked_mul` on 64-bit integers to option-returning functions. Signed `checked_div` and `checked_rem` truncate toward zero. Use `checked_div_euclid` and `checked_rem_euclid` for a nonnegative remainder. For explicit modulo arithmetic, unsigned `wrapping_add`, `wrapping_sub` and `wrapping_mul` retain wrapping behavior.

## Supported Rust

Rust strings, including raw strings and values containing NUL and other
control characters, become [escaped RustV text](language.md#text-and-byte-literals).
For example, the Rust literal `"\0\x1b\u{1f980}"` retains all three characters.

| Area | Examples and scope |
| --- | --- |
| Values and expressions | `bool`, `u64`, `i64`, `f32`, `f64`, `usize` on the 64-bit SDK, `u8`, `()`, `String`, string slices, literals, calls to included functions, boolean operators and numeric comparisons. Give integer literals above `2147483647` an explicit suffix such as `u64`. |
| Control flow | Typed and inferred locals, `let mut`, local assignment, `+=` and `-=` for supported integers and floats, `return`, tail expressions, `if`, `if let`, `while`, `while let`, `break` and `continue`. Bounded integer loops support both `for i in start..end` and `for i in start..=end` with an immutable binding or `_`, compatible `u64`, `i64` or `usize` bounds, or nonnegative integer literals. A variant match can produce a value. A tail match can use literal alternatives or guarded arms with a final wildcard. |
| Ordered maps | Use `std::collections::BTreeMap<K, V>` or import `BTreeMap` by name. Supported keys are `bool`, `char`, `u8`, `u64`, `i64`, `usize`, and `String`. Give `new()` a map type through an annotation, expected type, or `BTreeMap::<K, V>::new()`. Supported methods include `len`, `is_empty`, `contains_key`, scalar `get(&key).copied()`, `get(&key).cloned()` for supported values, and mutable-local `insert`, `remove`, and `clear`. String keys also accept `&str` lookups. |
| Ordered sets | A named import or full path to `std::collections::BTreeSet<T>` becomes [`set<T>`](language.md#ordered-sets). The element types are the same as the supported map keys. Supply the type through an annotation, the expected type or `BTreeSet::<T>::new()`. Use `len`, `is_empty`, `contains`, `is_subset`, `is_disjoint` and mutable-local `insert`, `remove` and `clear`. A loop can visit the set directly or call `union`, `intersection`, `difference` or `symmetric_difference` with a reference to another set. Use `copied()` for borrowed scalars and `cloned()` for owned strings. [Comparison program](../tests/programs/interop/rust_import_sets.rs) |
| Optional vector reads | For a `Vec<T>`, follow `first()`, `last()` or `get(index)` with `cloned()` or, for scalar elements, `copied()`. Each read produces an `option<T>` and preserves the vector. |
| Ordered map loops | `into_keys()` and `into_values()` yield owned items in ascending key order. `keys()` and `values()` support the same borrowed loop bindings as vector elements, including `&value`, `copied()` for scalars, and `cloned()` for supported values. Append `enumerate()` for the zero-based ordinal. |
| Collection loops | Iterate over an owned `Vec<T>` directly or via `into_iter()`. Use `for &value in &xs` or `xs.iter().copied()` for integer and boolean vectors. Use `xs.iter().cloned()` for supported owned values. An enumerated borrow can bind `(index, &value)`. Iterating over borrowed records permits reading supported fields. Byte slices support `for byte in data`, `for &byte in data`, `iter()` and `iter().copied()`. Append `enumerate()` to a supported iterator to bind `(index, value)` with a zero-based `usize` index. Either binding can be `_`. |
| Optional values and errors | `Option<T>` and `Result<T, E>`, including nested combinations, `Some`, `None`, `Ok`, `Err`, and `?` with a compatible return type. Supported methods include `then_some`, `unwrap_or`, `ok_or`, `is_some`, `is_none`, `is_ok` and `is_err`. |
| User-defined types | Non-generic structs with named fields and enums with unit, tuple or named payloads. Construction preserves field-initializer order. Patterns can bind or ignore payloads. Immutable `&Record` parameters support reading scalar fields such as `u64` and `bool`. |
| Vectors | Construct with `vec![…]`, a typed binding such as `let mut xs: Vec<u64> = Vec::new();`, or `Vec::<u64>::new()`. Use `len()`, `is_empty()`, indexed reads such as `xs[i]`, and owned slices such as `xs[1..=3].to_vec()` or `xs[start..].to_vec()`. Vector indices and slice bounds use `usize`. Use `contains(&value)` when elements support equality. Mutable locals support `push(value)`, `pop()`, `insert(index, value)`, `remove(index)`, `swap_remove(index)`, `swap(first, second)`, `reverse()`, `split_off(index)`, `extend(other_vec)`, `truncate(usize)` and `clear()`. Use `dedup()` on mutable vectors of comparable elements to collapse consecutive duplicates. Use `sort()` or `sort_unstable()` on mutable vectors and `is_sorted()` on either mutable or immutable vectors of supported unsigned integers, booleans or strings. The supported `extend` argument is an owned vector of the same element type. Give empty vectors an element type when updating them. |
| String construction | Initialize with `String::new()`. A mutable `String` local supports `push_str(&str)`, `+= &str`, `push(ch)` with a `char` value, and `clear()`. Both string slices and owned strings support `repeat(usize)` and `chars().count()`. |
| UTF-8 traversal and search | `chars()` yields characters, `chars().enumerate()` counts scalar positions, and `char_indices()` yields `(usize, char)` pairs with byte offsets. `find` and `rfind` accept string slices and characters. Use `&s[start..end]` for indexing and `s.get(start..end)` for a checked read. Both support open and inclusive bounds. |
| Text segment loops | Use `lines()`, `split_whitespace()` or `split(pattern)` directly in a `for` loop, optionally followed by `enumerate()`. Each item has Rust type `&str`. Split patterns can be characters or string slices. |
| Text and native paths | Selected string operations include ASCII lowercase, prefix and suffix checks, `rsplit_once` and byte classification. `&Path`, `PathBuf`, `&OsStr` and `OsString` map to RustV native paths. Supported operations include `file_name`, `parent`, `with_file_name`, OS-string append and fallible `to_str`. Native paths preserve non-UTF-8 names on Unix. |
| Byte slices | Immutable `&[u8]`, byte literals, membership with `contains(&byte)`, checked `get`, indexing, inclusive and half-open slices, UTF-8 validation and selected iterator predicates. Out-of-range indexing fails and out-of-range `get` returns `None`. In a `for` loop, `chunks(width)`, `chunks_exact(width)`, and `windows(width)` yield byte slices and accept a `usize` width. For example, `for (i, pair) in data.chunks_exact(2).enumerate()` visits complete pairs with their zero-based ordinal. Supported predicates include byte-range tests and matching a literal window. |
| Output | `println!("literal")` and `println!("{}", value)` for supported text, boolean and integer values. Selected `format!` expressions support path messages and suffixes. |

Repeated vectors such as `vec![vec![0u64; width]; height]` translate to
repeated lists. Mutable local vectors support indexed assignment and
nested writes such as `grid[row][column] += cost`. Use `usize` counts and
indices. For `=` and primitive numeric `+=` or `-=`, the importer evaluates
the right operand first to preserve Rust's evaluation order.

The importer expects valid Rust and the standard meanings of the types, macros and methods it recognizes. Its type checks cover this subset. Borrowed outputs with an elided lifetime require one borrowed input. In these functions, the importer conservatively rejects `as_bytes()` on an owned `String`. A byte chunk from the borrowed input can be returned. RustV represents text, byte slices and native paths as values. Explicit lifetime relationships, mutable references, borrowed named-type returns and moves of owned fields through a borrowed struct are outside the subset.

User-defined generic types, trait implementations, arbitrary derives, layout-sensitive attributes such as `repr(C)`, explicit enum discriminants, general iterator and closure translation, async Rust functions and Cargo project resolution are also outside the subset. Import and test a supported module or individual functions incrementally. Existing RustV `use rust` interop builds external crates through Cargo. The SDK compiles the importer's `syn` dependency once when packaging the toolchain. [Toolchain](toolchain.md)

## Checking a translation

Use the same inputs for both executables and compare their outputs. For the example above, run these commands from the directory containing `example.rs`.

```sh
rustc example.rs -o original
"$sdk/rustv1" build example.rv -o translated
./original > expected.txt
./translated > actual.txt
diff -u expected.txt actual.txt
```

Try replacing `"gitlab"` with an unknown name, translate the file again and repeat the comparison. Both programs should print `unknown`.
