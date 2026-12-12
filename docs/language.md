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
these rules for assignment, field writes, and updates to collections and text.

Use `text_append(out, suffix)` to append to a mutable `text` local or
record field. The suffix is evaluated once before the update, so
`text_append(out, out)` doubles the current text. Use `text_clear(out)`
to empty the same buffer for reuse. Both operations return `unit`.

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

`for i in start..end { ... }` visits unsigned integers in increasing order
up to the exclusive end. Use `start..=end` to include the end. Both bounds
are required and evaluated once, left to right. A descending range is empty.
The loop uses constant space, including when the inclusive end is the
largest `int`.

## Typed lists

Both native compiler stages accept `list<T>` in function signatures and record
fields. Construct lists with `[a, b]` or an explicitly typed empty constructor
such as `list<Token>()`. Use `items[i]`, `list_len(items)`, and
`for item in items { ... }` to read them. Indexing requires an unsigned
integer and checks the bounds at runtime.

Use `for index, item in items { ... }` when you need the zero-based index
alongside each value. The loop evaluates its source once and visits the
original snapshot even if the body updates the list. Both bindings are
immutable. Byte buffers support the same one- and two-binding loops.
For example, `for offset, octet in b"雪" { ... }` visits three UTF-8 bytes
at offsets 0, 1 and 2. Both forms iterate directly over the buffer.

On `text`, `for ch in value` yields one Unicode scalar as a `text` value.
The two-binding form supplies its UTF-8 byte offset. For example,
`for offset, ch in "雪a"` visits `(0, "雪")` and `(3, "a")`.
Use these offsets in text slices such as `value[..offset]`. Both ends of
a half-open text slice must lie on scalar boundaries. An inclusive end
names the last included byte. An invalid range panics, and
`text.get_range(value, start, end, inclusive)` provides a checked read.
Byte buffers also accept `data[i]` and `data[start..end]`, with each
position measured in bytes.

With `use std bytes;`, `for n, block in bytes.chunks(data, 4)` visits
consecutive four-byte blocks, including a short final block. The index
`n` counts blocks from zero. Byte segment views share their input and
copy each segment when visited, so a segment can be saved after the loop.
Direct loops over `bytes.first_lines` and `bytes.line_range` read one line
at a time. A call assigned to a local still produces a list.

Standard text views also support one- and two-binding loops. For example,
`for n, line in text.iter_lines(source)` supplies a zero-based line number
and the line text. A direct loop over `text.lines(source)` also reads one
line at a time. Assigning `text.lines(source)` to a local produces a list.

`items[1..3]` selects elements at indices 1 and 2. An omitted start means
zero, and an omitted exclusive end means the list length. For example,
`items[2..]` selects the tail, `items[..=2]` selects the first three
elements, and `items[..]` takes a snapshot of the whole list. Updates to
either list preserve the other. An invalid slice panics. For a fallible
read, `list_get_range(items, 1, some(3), false)` returns an option.

Use `let mut items = list<Token>();` and `push(items, token);` to append.
List copies share storage until mutation. Passing a list to a spawned function
or iterating through it captures its current value. The compiler's RustV
scanner uses these operations to collect and return token spans.

`list_last(items)` reads the final element and `list_pop(items)` removes
and returns it. Both return `some(value)` for a nonempty list and
`none()` for an empty list. Use `list_contains(items, value)` to test
membership in a list of elements that support equality.

`list_extend(items, more)` appends a snapshot of another list in order.
For example, extending `[1, 2]` with itself produces `[1, 2, 1, 2]`.
`list_truncate(items, limit)` keeps the first `limit` elements. A zero
limit clears the list, and a limit greater than its length keeps every element.
Both operations return `unit`.

Use `list_sort(items)` to put a mutable list in ascending order and
`list_is_sorted(items)` to check its order. For records, pass a named
key function to `sorted_by`. For example, `sorted_by(rows, priority, 10)`
returns the ten rows with the smallest priority keys, or all rows if there
are fewer than ten. Rows with equal priority keep their input order,
including ties at the cutoff. Omit the limit to return every row.

```rust
let mut pending = ["first", "second"];
while let some(item) = list_pop(pending) {
    print(item);
}
```

This loop prints `second` and then `first`.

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
an option and `map_keys` returns the keys in ascending order. Use
`map_len(counts)` for the number of distinct keys and
`map_contains(counts, key)` to test whether a key is present. Keys must
support a total order, such as text or unsigned integers. Copies share
storage until an update, preserving existing snapshots.

Use `for key, value in counts { ... }` to traverse entries in ascending
key order. The loop evaluates the map expression once. Both bindings are
immutable and local to the loop body. Updating the source map inside the
body preserves the entries the loop will visit. When only a list of values
is needed, `map_values(counts)` returns one in the same key order.

Use `map_iter_keys(counts)` or `map_iter_values(counts)` to visit just
the keys or values. Both capture the current map and copy each item as
the loop visits it. A view can be reused or passed to a function as
`map_key_view<K,V>` or `map_value_view<K,V>`. In a two-binding loop such
as `for i, key in map_iter_keys(counts)`, `i` counts from zero.

`list_replace(items, index, value)` returns the previous element as
`some(old)`. An index outside the list returns `none()` and preserves
its length and contents. `map_take(table, key)` removes the named entry
and returns its previous value, or `none()` if the key is absent.
All collection updates accept a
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
