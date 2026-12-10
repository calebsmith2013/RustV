# Native language guide

## Functions and records

Program execution starts at `fn main()`. Parameters use type-first syntax.
A function that produces a value declares its return type after `->`.
Records have named fields and a positional constructor.

```rust
struct Sample(text name, int count);

fn describe(Sample sample) -> text {
    return text_join([sample.name, int_text(sample.count)], "=");
}

fn main() {
    let mut sample = Sample("readings", 2);
    sample.count += 1;
    print(describe(sample));
}
```

This program prints `readings=3`. Use `let` for a binding or `let mut`
when a local or one of its fields must change. Nested assignments such as
`actor.position.x = 5;` update the field in that binding. A record copied
to another binding keeps its earlier field values. Native `int` is an unsigned 64-bit integer.
Use decimal, binary (`0b1010`), octal (`0o666`), or hexadecimal (`0xff`) literals.
Use `b"message\n"` to encode a text literal as immutable UTF-8 bytes. Use `hex"00ff22"` for an immutable `bytes` value containing three bytes. Each pair of hexadecimal digits specifies one byte. `hex""` represents empty input.
Both compiler stages check digits and overflow. Native `f32` is a single-precision float. Each function call awaits completion.
Use `spawn` for concurrent work. The native runtime schedules children on a shared Tokio executor and joins them on normal return, including early returns. Timers suspend without occupying an OS thread. Blocking I/O uses a separate pool with up to 32 workers.

Function parameters, loop variables, and match payloads are immutable. To
modify a local copy, bind it with `let mut`. The RustV front end checks
these rules for assignment, field writes, and collection updates.

Mutable numeric locals and their numeric record fields support `+=`, `-=`,
`*=`, `/=`, and `%=`. Both operands must have the same numeric type
(`int` or `f32`). For example, `offset += chunk_size;` advances an offset
and `offset %= capacity;` wraps it. The remainder operator `%` has the
same precedence as multiplication and division. All three group from left
to right.

## Control flow

Both native compiler stages support statement blocks for `if`, `else if`,
`else`, and `while`. Bindings declared inside a block are local to it.
`break;` exits the nearest loop and `continue;` starts its next iteration.
Boolean expressions support `!`, `&&`, and `||`. Comparisons bind more
tightly than `&&`, which binds more tightly than `||`. A skipped operand
does not call or schedule its async functions. Run `make check-language`
to exercise these semantics with both compilers.

## Typed lists

Both native compiler stages accept `list<T>` in function signatures and record
fields. Construct lists with `[a, b]` or an explicitly typed empty constructor
such as `list<Token>()`. Use `items[i]`, `list_len(items)`, and
`for item in items { ... }` to read them. Indexing requires an unsigned
integer and checks the bounds at runtime.

Use `let mut items = list<Token>();` and `push(items, token);` to append.
List copies share storage until mutation. Passing a list to a spawned function
or iterating through it captures its current value. The compiler's RustV
scanner uses these operations to collect and return token spans.

## Options and maps

Native RustV uses `option<T>` for a value that can be absent. Construct
values with `some(value)` and `none()`. A match handles both arms, and
postfix `?` propagates absence from an option-returning function.
`list_get(items, index)` returns an option for every unsigned index.

Use `if let` to handle a single option or result variant. Allowed patterns
are `some(name)`, `none()`, `ok(name)`, and `err(name)`. The compiler
evaluates the right side once. A payload name is immutable and visible only
in the matching branch. An `else` or `else if` sees the enclosing scope.
The same forms work in value-producing `if` expressions and in `while let`
loops, which evaluate the right side again on each iteration.

```rust
let label = if let some(name) = list_get(names, 0) { name } else { "unknown" };
while let some(entry) = glob.next(entries)? {
    push(found, entry);
}
```

Create a dictionary with `let mut counts = map<text, int>();`.
`put(counts, key, value);` inserts or replaces a value. `map_get` returns
an option and `map_keys` returns the keys in ascending order. Keys must
support a total order, such as text or unsigned integers. Copies share
storage until an update, preserving existing snapshots.

`list_replace(items, index, value)` returns the previous element as
`some(old)`. An index outside the list returns `none()` and preserves
its length and contents. `map_take(table, key)` removes the named entry
and returns its previous value, or `none()` if the key is absent.
All four updates (`push`, `put`, `list_replace`, and `map_take`) accept a
mutable local or a field nested inside one. For example,
`push(scene.inventory.slots, item);` appends to the scene’s inventory.
Arguments are evaluated before the update, so a replacement can read the
same collection. Earlier copies of the scene retain their original contents.

Use `==` and `!=` on lists and maps whose elements or values support
equality. Lists compare elements in order. Maps compare keys and values
regardless of insertion order. Both comparisons work with nested collections.

## Enums and named construction

An enum can carry distinct types in each variant. Declare positional payloads
in parentheses and named payload fields in braces. Match on a variant to
bind its payload. A wildcard arm handles any remaining variant.

```rust
enum Transfer {
    Ready,
    Error(text),
    Progress { int received, int total },
}

fn describe(Transfer value) -> text {
    match value {
        Transfer::Ready { return "ready"; }
        Transfer::Error(message) { return message; }
        Transfer::Progress::{received: count, total: _} {
            return int_text(count);
        }
    }
}
```

Construct those variants with `Transfer::Ready`, `Transfer::Error("timeout")`
or `Transfer::Progress::{total: 100, received: 40}`. Enum declarations and
matches compile to native Rust enums and matches. The backend checks payload
types and missing variants. Variant patterns also work in `if let` and
`while let`. Named construction works for a record too, as in
`Sample::{count: 2, name: "readings"}`. Initializers execute once each in
the order they appear in the constructor.

## Numeric precision

Use `f32` for single precision or `f64` for double precision. A decimal literal such as `1.25` is single precision. Append `f64` for a double-precision literal such as `1.25f64`. Double-precision arithmetic preserves integers through 2⁵³. `math.real` converts an unsigned RustV integer to double precision, `math.widen` converts an `f32` and `math.narrow` rounds back to single precision. `json.real` reads a JSON number into an `option<f64>`.
