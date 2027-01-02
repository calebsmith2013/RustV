# Native language guide

## Functions and records

Program execution starts at `fn main()`. Parameters use type-first syntax.
A function that produces a value declares its return type after `->`.
Records have named fields and a positional constructor.
Function parameters, call arguments, list items and record fields may
end with a trailing comma. This makes it easy to add or move a line.

```rustv
fn score(text player, int points,) -> text {
    return f"{player} {points}";
}

fn main() {
    print(score(
        "Sky",
        12,
    ));
}
```

Create a `Sample` with two readings, then add one to its `count` field.
Change the starting count and predict what `describe` will print.

```rustv playground id=sample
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

```text
readings=3
```

Use `let` for a binding or `let mut`
when a local or one of its fields must change. Nested assignments such as
`actor.position.x = 5;` update the field in that binding. A record copied
to another binding keeps its earlier field values.

An integer literal without a suffix has type `int`, an unsigned 64-bit integer.
Use a [fixed-width suffix](#fixed-width-integers) for other integer types.
Use decimal, binary (`0b1010`), octal (`0o666`), or hexadecimal (`0xff`) literals.
Place a single underscore between digits to group them. For example,
`65_535`, `0xff_ff` and `0b1111_1111_1111_1111` have the same value.
Fractional digits can also be grouped, as in `1_024.125_25f64`. See
[numeric precision](#numeric-precision) for exponents and floating-point suffixes.

Each function call awaits completion.
Use `spawn` for concurrent work. The native runtime schedules children on the RustV executor and joins them on normal return, including early returns. Cancelling a parent also requests cancellation of its unfinished children, including while it waits for them to finish. Work already running in the blocking pool can still complete. Timers suspend without occupying an OS thread. Blocking I/O uses a separate pool with up to 32 workers.

Function parameters are immutable by default. Write `mut` before the
parameter type to update the local value. The caller keeps its original
snapshot, including list elements and nested fields. Loop variables and
match payloads are immutable. Use `let mut` for a local copy.

Use `copy struct` or `copy enum` for small value types such as coordinates, poses and input states. The generated Rust type implements `Copy`, `Debug` and `PartialEq` as well as `Clone`. The native backend checks these requirements for every field. Use ordinary declarations for types that own text, lists, sets or maps. The [perspective lesson](index.html#play/perspective) defines a copyable camera. See [embedding RustV](embedded.md) for passing these values through synchronous engine callbacks.

Use `eq struct` and `eq enum` to compare snapshots with owned fields.
For example, `eq struct Row(text title, list<int> points);` supports
`Row("tiles", [2, 4]) == Row("tiles", [2, 4])`. Equality compares fields
and variant tags. It requires every field to support `==` and preserves
floating-point rules, including `NaN != NaN`. The generated type implements
`Clone` and `PartialEq`. This modifier does not change the C ABI.

To check whether an `option<T>` holds a value, use `is_some(item)` or
`item != none()`. The reverse order also works. Both `item == none()`
and `is_none(item)` check for absence. These tests work with any `T`.
Two empty literals compare equal, so `none() == none()` needs no type
annotation. Comparing two option variables requires equality on `T`.
The same rule applies inside lists, tuples, results, boxes and map values.
For example, comparing two `list<option<Row>>` values requires `eq struct Row`,
`ord struct Row`, `hash struct Row` or a copyable `Row`. If a nested type lacks equality, `check --fast`
points to the comparison and names that type.

Relational operators such as `<` and `>=` allow floating-point values and
ordered sequences of them. A floating-point comparison with `NaN` is false.
The `ord` bound used for keys and sorting requires a total ordering.
Maps support equality when their values do, and have no ordering.
[Try checking a seat](#check-for-an-empty-seat) with a record that has
no `eq` declaration.

### Private record fields

Mark a field `private` when only the defining module should set or read it.
For example, put this record in `climate.rv`.

```rustv
module climate;

pub struct Humidity(private int raw, text unit);

pub fn valid(int value) -> result<Humidity> {
    if value > 100 { return err("outside humidity range"); }
    ok(Humidity(value, "pct"))
}

impl Humidity {
    pub fn percent(self) -> int { self.raw }
}
```

In the same project, use the validation function in `main.rv`.

```rustv
use local climate;

fn main() -> result<unit> {
    let reading = climate.valid(42)?;
    print(f"{reading.percent()} {reading.unit}");
    ok(())
}
```

```text
42 pct
```

An `int` is unsigned, so the factory accepts exactly 0 through 100.
Any private field restricts direct construction, named construction and
record updates to the defining module. Other modules can still use public
fields and match them with `climate.Humidity::{ unit, .. }`. Separate
files in `module climate;` share access. To keep a value read-only,
mark every field that affects the invariant private.

Automatic JSON and CSV decoding would skip the factory. Decode an
ordinary input record, then pass the untrusted value to `climate.valid`.
The compiler rejects private fields on automatically decoded records.
In generated Rust, private fields and a restricted record's constructor
are visible within the implementing crate. Other crates must use a public
factory. Native code in the same crate and hosts working with a C
representation must still uphold the record's rules.

### Ordered records and enums

Use `ord struct` or `ord enum` when your own values should work as map keys,
set elements, sorted items or [graph nodes](api/graph.md). This also enables
equality. Records compare the first field that differs, in declaration order.
Enum variants sort in declaration order. Values of the same variant compare
their payloads in field order.

```rustv
ord struct Station(text line, int stop);
ord enum Ticket { Open, Stop(Station), Transfer(Station, Station) }

fn main() -> result<unit> {
    let first = Station("blue", 1);
    let next = Station("blue", 2);
    let mut prices = map<Station, int>();
    put(prices, next, 5);
    put(prices, first, 3);
    if map_keys(prices) != [first, next] { return err("stop order"); }
    if Ticket::Open >= Ticket::Stop(first) { return err("ticket order"); }
    ok(())
}
```

You can combine the two properties in `copy ord struct Seat(int row, int column);`.
An ordinary `copy` declaration alone does not enable ordering. A fixed field
such as `f64` cannot provide a total order. For `ord struct Tagged<T>(T value);`,
the order depends on `T`. You can compare two `Tagged<f64>` values with `<`,
but a set of them would require a total order. Use a [generic constraint](#generic-constraints)
such as `T: ord` to guarantee that a generic key works.

### Hashable keys

Use `hash struct` or `hash enum` to derive hashing and equality together.
Combine `hash` with `ord` or `copy` when a key needs those properties too.
For example, `hash ord struct Tag(text name, u8 code);` can serve as a
key in both kinds of table. Equality and order on their own do not supply
hashing. [`hash_code`](api/core.md#hash-equal-values) uses a process-local seed.

Integers, booleans, text, bytes, paths and unit support hashing. For records,
enums, tuples, arrays, lists, boxes, options, results, sets and maps, every
part must support it too. A generic `hash struct Key<T>(T item);` accepts
any field type, but only `Key<T>` with `T: hash` may be hashed.

### Named arguments

Write `parameter: expression` to supply a value by name in a RustV
function, method or standard module call. Positional arguments come first. Named
arguments may follow in any order. Supply each required parameter once.

```rustv
fn within(int value, int lower, int upper) -> bool {
    lower <= value && value <= upper
}

fn main() {
    let accepted = within(17, upper: 20, lower: 10);
    print(f"{accepted}");
}
```

RustV evaluates the arguments once, from left to right as written.
In `within(read(), upper: high()?, lower: low()?)`, `high` runs before
`low`. A failed `?` skips the remaining arguments and the call.

Local module functions, generic calls and parameters taking callbacks
support labels. Renaming a public parameter affects callers that use
its label. Positional calls keep working.

The [standard library](standard.md) uses the parameter names shown in the
API reference and editor. A module alias preserves the same labels. Here the
callback is written first and gets its element type from `source`.

```rustv
use std iter as it;

fn main() {
    let numbers = it.range(end: 5, start: 1);
    let doubled = it.map(transform: |n| n * 2, source: numbers);
    for value in it.take(amount: 2, source: doubled) { print(int_text(value)); }
}
```

The output is `2` followed by `4`. Use positional arguments for unqualified
built-ins like `print`, calls through callback parameters, native ABI calls
and imported Cargo functions. Use [record syntax](#enums-and-named-construction)
for named fields. The browser playground supports labels on source functions.
Use the compiler for labels on standard module calls.

### Default arguments

In the native compiler, an `=` after a parameter name supplies a default
expression. A caller can omit that argument or override it by name.

```rust
fn range_label(int start, int stop = start + 1, text label = "range") -> text {
    f"{label} {start}..{stop}"
}

fn main() {
    print(range_label(5));
    print(range_label(5, label: "page"));
    print(range_label(5, 12));
}
```

The three lines read `range 5..6`, `page 5..6` and `range 5..12`.
Explicit arguments run first in the order written. The function evaluates
only the missing defaults, once per call in parameter order. Each default
can use the declaration's imports and earlier parameters. For an
`option<T>` parameter, passing `none()` overrides the default.

A required parameter can follow an optional one. Use its label when
skipping an earlier argument. A callback parameter and an exported C
parameter always require an argument. Passing a function as a callback
keeps its full parameter list.

### Build a label from text

[Build a station sign in the playground](index.html#play/sign). Use `+` to join two `text` values. Use `+=` to append to a mutable local, a record field or a list element. Convert numbers explicitly so you can choose how to display them.

```rustv
fn main() {
    let stops = 3;
    let mut label = "Night Line" + " / " + int_text(stops);
    let saved = label;
    label += " stops";
    print(saved);
    print(label);
}
```

The first line reads `Night Line / 3`. The second reads `Night Line / 3 stops`. Appending leaves the earlier value intact. Both operations evaluate each operand once. For instance, `label += label;` doubles the current text.

Use `text_append(out, suffix)` to append to a mutable `text` local or
record field. The suffix is evaluated once before the update, so
`text_append(out, out)` doubles the current text. Use `text_clear(out)`
to empty the same buffer for reuse. Both operations return `unit`.

### Update numbers

Mutable numeric locals and their numeric record fields support `+=`, `-=`,
`*=`, `/=`, and `%=`. Both operands must have the same numeric type
(an integer or float). For example, `offset += chunk_size;` advances an offset
and `offset %= capacity;` wraps it. The remainder operator `%` has the
same precedence as multiplication and division. All three group from left
to right.

## Tuples

A tuple has a fixed number of fields. Each field has its own type. The type
`(text, int)` accepts `("ready", 3)`. A function with return type
`-> (text, int)` can return that value directly. Tuples work inside records,
enum payloads, generic types, callback signatures and other tuples.

| Form | Meaning |
| --- | --- |
| `()` | The single value of type `unit` |
| `(n)` | A grouped expression |
| `(n,)` | A tuple with one field, such as `(int,)` |
| `pair.0`, `pair.1` | Fields in source order, starting at zero |
| `pair.1 += 1` | Update the second field of a mutable pair |
| `let (label, count) = pair;` | Bind both fields after evaluating the expression once |
| `let mut (x, y) = point;` | Bind both fields as independent mutable locals |
| `for (key, value) in pairs` | Unpack each pair in a list |
| `for i, (key, value) in pairs` | Also bind the list index |

Use `_` for an ignored field. Patterns nest, so `if let (some(x), true) = status`
binds `x` only if both fields match. A `let` pattern that can fail needs an
`else` block that exits. Its bindings are immutable. Numeric field selectors
use decimal digits without separators or leading zeros. They can chain with
named fields and list indexes, as in `rows[0].1.0`.

Equality compares the corresponding fields. Ordering compares fields from
left to right until the first difference. Each field must support the
requested operation. Typed JSON represents a nonempty tuple as an array
of exactly the declared length and `unit` as `null`.

## Type aliases

`type Entry<T> = (text, T);` gives a type a second name. A parameter
declared as `Entry<int>` accepts an ordinary `(text, int)`. Assignments,
callbacks, ordering and JSON use the underlying type directly. An alias
adds no wrapper, conversion or constructor. A sparse JSON record omits
an absent `option` field even when its type is an alias. Construct records and enum
variants with their original names.

Aliases can refer to types declared later and to other aliases, as in
`type Rows<T> = list<Entry<T>>;`. Every parameter must occur in the
target. Put bounds on the function or record that uses the alias.
Recursive aliases and built-in names such as `int` are rejected.

A repeated type argument shares one underlying type. Even a long chain of
`Pair<T> = (T, T)` aliases can be checked without spelling out every field.
An alias that substitutes different types down each branch can grow
exponentially. If expansion exceeds 65,536 nodes in alias bodies for one
use, RustV reports `E0275`. Introduce named records for intermediate types
to keep the structure small. This limit is independent of how many fields
you write directly.

The compiler checks the underlying type before generating code. With
`type Pair<T> = (T, T);`, both items in `Pair<_>` must have the same type.
In `let row: Pair<_> = ("oak", 5);` the two items disagree. Use
`Entry<int>` when the first item is a label and the second is a count.

Inside a local module, `pub type` shares the name. With `use local data as d;`
a caller can write `d.Rows<int>`. The module's private aliases stay local.
An import alias after `as` changes the spelling of a module within one file.

## Return a block’s value

The last expression in a function or callback supplies its result. Leave
off the semicolon to keep the value. A semicolon discards it, so a block
that ends in a statement produces `unit`. Use `return value;` to finish
the whole function or callback early.

For `fn next(int n) -> int { n + 1; }`, RustV points to the extra
semicolon. Removing it returns `n + 1`. If the last expression has a
different type from the promised result, the compiler leaves out that
suggestion.

The source checker follows the exits of each block. If a function promises `int`, every path that reaches the end needs to produce an integer. A branch that returns early or loops forever already leaves that path. A final `if` without `else` can finish with `unit`. For instance, `if ready { return 3; }` still needs a result for the case where `ready` is false.

The body of a `for`, `while` or `loop` finishes an iteration with `unit`. Use `break value;` in a [loop expression](#loop-expressions) to supply its result. Put a semicolon after a value you want to discard. A [`let … else` block](#early-exits-and-literal-matches) must leave its path, for example with `continue;` in a loop.

An `if` or `match` arm can do several things before producing its value.
Here the winning move earns a bonus. Try changing `some(3)` to `none()`
to see how the two branches differ.

```rustv playground id=block-values
use std seq;

fn award(int score, option<int> streak) -> int {
    if let some(count) = streak {
        let bonus = count * 2;
        score + bonus
    } else {
        score
    }
}

fn main() {
    let points = seq.map([4, 9], |score| {
        let streak = if score > 5 { some(3) } else { none() };
        award(score, streak)
    });
    print(f"Scores {points[0]} and {points[1]}");
}
```

```text
Scores 4 and 15
```

The `bonus` binding is local to the successful arm. A final expression
ends just that block. A `return` or a failed `?` inside the arm leaves
the enclosing function or callback.

## Run cleanup on block exit

Use `defer expression;` or `defer { statements }` to schedule a unit action at the
end of the current block. Registration takes a snapshot of each captured
value. The expression itself runs on exit. Actions run in reverse order.

```rustv
fn read(option<int> input) -> option<int> {
    let mut name = "input";
    defer print(name);
    name = "result";
    defer { print(name); }
    some(input? + 1)
}

fn main() {
    let present = read(some(4));
    let missing = read(none::<int>());
}
```

```text
result
input
result
input
```

Both calls run the same cleanup, even though the second leaves through `?`.
RustV evaluates a block’s final value, return value or break value before
running cleanup. A `break`, `continue` or `?` runs only the actions for
blocks it leaves. Cleanup outside a local `try` stays pending.

A deferred action has its own return boundary. A bare `return;` ends that
action. It cannot break an outer loop, change captured variables or retain
a borrowed callback. On native targets cleanup can suspend and join child
tasks. These guarantees apply to ordinary control flow. A process abort,
panic or a dropped future can interrupt cleanup.

## Handle failure in a block

Use `try option { ... }` or `try result { ... }` to keep a failed
`?` local to a group of expressions. Each block produces an ordinary
option or result. The enclosing function can return any type.

```rustv
fn main() {
    let fields = ["11", "23"];
    let numbers = try option {
        (list_get(fields, 0)?, list_get(fields, 1)?)
    };
    if let some((a, b)) = numbers {
        let total = try result { parse_int(a)? + parse_int(b)? };
        if let ok(n) = total { print(int_text(n)); }
    }
}
```

| Block | Last expression evaluates to `value` | An operation fails at `?` |
| --- | --- | --- |
| `try option` | `some(value)` | `none()` |
| `try result` | `ok(value)` | `err(error)` with the original error |

Each `?` must use the block's kind. A result block propagates one
consistent error type, including a user-defined one. Annotate the binding
when the type needs context, as in `let n: result<int> = try result { 3 };`.
An empty block or a final statement supplies `unit`.

Only the nearest block receives the failure. Functions and callbacks
handle their own `?`. An explicit `return` still exits the function or
callback. `break` and `continue` still target the innermost loop. A
failed operation skips the rest of the block and keeps earlier effects.
The block does not catch runtime errors such as an out-of-bounds index.

## Name a constant

Put `const` after the imports, outside any function. A constant gives a
name to a fixed value. Here the screen width follows the tile size. Change
`TILE` from 16 to 24 and predict the new width before running the program.

```rustv playground id=tiles-wide
const TITLE = "Moss";
const TILE: int = 16;
const COLUMNS = 10;
const WIDTH = COLUMNS * TILE;
const SKY = 0x182d40;

fn main() {
    print(f"{TITLE} · {WIDTH} px · #{SKY:06X}");
}
```

```text
Moss · 160 px · #182D40
```

In the playground, choose [Tune](playground.md#tune-a-program) to edit
`TILE` or pick a color. `WIDTH` stays a formula. [Star Spiral](index.html#play/stars)
uses the same technique for the sky and the number of points on each star.

The compiler infers an integer, float, `bool` or `text` type. An optional
annotation checks the inferred type. For example, `const LOW: i64 = -2i64;`
uses the signed suffix. Constants can refer to others declared later or in
another input file. Their names must be unique within their module. Files
without a module declaration share one namespace.

Use arithmetic, integer bits, comparisons, boolean logic and parentheses.
The [ordinary precedence rules](#integer-bits-and-precedence) apply. The
compiler diagnoses cycles, integer overflow, division by zero and non-finite
results. Calls, interpolation and collections belong in a function. Use
`let` for a value computed at run time.

Integer, text and boolean constants also stand for their values in patterns.
For example, `match n { 0..COLUMNS { true } _ { false } }` checks a column
index. A constant in a pattern compares the value. Choose a fresh name when
you want to bind a variable.

## Short module names

Write `use lantern as art;` to call `art.circle` and declare a parameter
of type `art.Frame`. You can still use `lantern` in the same file. An alias
works in nested types, qualified calls and named callbacks. For example,
`use std tween as ease;` lets you pass `ease.smooth` to `seq.map`.

You can also qualify an enum variant or a named record in an expression
or a pattern. With `use lantern as art;`, `art.DayPhase::Dawn` refers to
the Lantern phase even if your application declares its own `DayPhase`.
The same rule applies to `art.GridPoint::{ x: 1, y: 2 }` and to matches
such as `if let art.DayCycleSample::{ phase, .. } = sample { ... }`.

Each source file chooses its own aliases. An alias cannot reuse another
imported module name or alias in that file. A field such as `sprite.art`
keeps its name. The same syntax works with `use rust` and `use sdk` in
[native programs](toolchain.md). An alias selects no additional dependencies.

A type path needs an imported module or alias. For example, `json.Value`
requires `use std json;` in the same file. RustV points to a missing
import and suggests a nearby name for a misspelled alias.

### Library types

Use the imported name in a type annotation as well as in a call. After
`use std stats as s;`, a function can take `list<s.Summary>` and return
`s.Line`. Hovering over `s.Line` in the return type shows the record fields.
Hovering over `s.Line(...)` shows the constructor parameters.

A type such as [`graph.Graph<int>`](api/graph.md) needs a key type. In the
[task module](api/task.md), `task.Channel`, `task.Sender` and `task.Receiver`
default to `text`. Use `task.Channel<int>` for integers. The fast checker
checks type names and argument counts in standard modules, Lantern and
[documented SDK packages](toolchain.md#precompiled-sdk-packages). In a synchronous module, `use lantern engine;`
makes both `engine.Camera` and `lantern.Vec3` available. Rust and host bindings supply their own types.

## Local modules

In 0.0.8, put `module deliveries;` at the start of a file to give
its functions, constants and types their own names. Here is a two-file
example. In the [playground](playground.md#work-with-multiple-files),
choose **Files**, create `day.rv` and put the following code there.

```rustv
module deliveries;

pub const BASE = 5;
pub struct Stop(int score);

fn bonus() -> int {
    return 1;
}

pub fn score(Stop stop) -> int {
    return stop.score * BASE + bonus();
}
```

Put the entry point in `main.rv` and press **Run**. From a terminal,
save both files in the same directory and run `rustv run` there.

```rustv
use local deliveries as day;

fn main() {
    let stop = day.Stop(4);
    print(f"Score {day.score(stop)}");
}
```

The program prints `Score 21`. Try calling `day.bonus()` from `main.rv`.
The compiler points to the private helper. Put `pub` before a declaration,
including before modifiers such as `copy` or `eq`, to share it outside
its module. Files in the same package beginning with the same module
declaration can call each other's private helpers directly.

Use `use local deliveries;` to write `deliveries.score(stop)` instead.
Each file chooses its own imports. A module name is independent of the file
name. The compiler looks for modules in the [project's selected sources](toolchain.md#rustv-projects),
including local dependencies. When passing files explicitly, include all
the files needed for the program.

Run `rustv run examples/modules` from a checkout for a [scoreboard](../examples/modules/main.rv)
with two different `score` functions. Run `rustv test examples/modules`
to see how a test inside a module exercises private helpers.

### Import a module from a dependency

If two libraries both declare `module config;`, select one by the key in
your [project manifest](toolchain.md#rustv-projects). Create sibling
directories named `east`, `west` and `app`. Put this in `east/lib.rv`.

```rustv
module config;

pub struct Settings(int value);
fn parse() -> int { 19 }
pub fn load() -> Settings { Settings(parse()) }
```

The second library in `west/lib.rv` can use the same names.

```rustv
module config;

pub struct Settings(int value);
fn parse() -> int { 23 }
pub fn load() -> Settings { Settings(parse()) }
```

Use `app/RustV.toml` to select the two libraries.

```toml
[dependencies]
east = "../east"
west-kit = "../west"
```

Put the following program in `app/main.rv` and run `rustv run app`
from the parent directory.

```rustv
use local east.config as coast;
use local "west-kit".config as hills;

fn main() {
    let first: coast.Settings = coast.load();
    let second: hills.Settings = hills.load();
    print(int_text(first.value + second.value));
}
```

```text
42
```

The first name selects a direct dependency of the importing package.
Quote keys that contain hyphens or start with a digit. The final name
selects a module declared by that package. Without `as`, the module name
is the local name. Each file can choose its own aliases. You can rename
an explicit alias in the editor without editing the manifest or library.

An unqualified `use local config;` prefers a module in the current
package. Otherwise it needs exactly one matching module among reachable
dependencies, including transitive dependencies. Two paths to the same
library share one type. Two copies installed in separate directories
provide distinct types. Files without a `module` header still share the
original global namespace. Use a named module to control exports.

An explicit list of files forms a single package. To resolve dependency
keys pass the directory or manifest. Standalone playground exports give
colliding modules distinct local names and keep the aliases in your code.

## Inline callbacks

Write the parameters between vertical bars and follow them with an
expression or a block. The operation supplies the types. Each parameter
can be a name, `_` or a pattern that always matches its input type.
For example, `seq.fold(pairs, 0, |sum, (_, count)| sum + count)`
takes two arguments. The second is a pair. Record patterns such as
`|Row::{name, ..}| name` bind fields by name. Use `as` to retain the whole
value alongside the parts. Parameter bindings are immutable. For a pattern
that can fail, such as `some(n)`, use `if let` or `match` inside the callback.

A later call can supply the type of a stored closure. For example, given
`struct Row(text name);`, the call `title(Row("fern"))` tells RustV that
`let title = |row| row.name;` takes a `Row`. Inference follows nested record
fields, tuples, arrays and generic arguments. It also checks method
calls such as `|row| row.title()` against the inferred receiver. When
methods with the same name take different argument lists or labels,
give the receiver a type, as in `|row: Row| row.title()`. For a field,
write `|row: Row| row.name` or leave a partial annotation such as
`|cell: Cell<_>| cell.item.name`. All calls to one stored closure must
agree on the same argument types.

In this example each call
to `filter` reads the same cutoff, and `map_indexed` receives the index
before the score. Raise the cutoff to 9 and run it again.

```rustv playground id=callbacks
use std seq;

fn main() {
    let cutoff = 5;
    let scores = seq.filter([8, 2, 10, 3], |n| n >= cutoff);
    let labels = seq.map_indexed(scores, |i, n| f"Seat {i + 1} scored {n}");
    for line in labels { print(line); }
    print(f"Total {seq.fold(scores, 0, |sum, n| sum + n)}");
}
```

```text
Seat 1 scored 8
Seat 2 scored 10
Total 18
```

By default, a callback can read names in the surrounding block, including
mutable bindings. Only a [mutable callback](#mutable-callbacks) can reassign
a captured mutable binding or edit a captured mutable collection.
Choose a fresh name for each parameter, or write `_` to ignore a value.

An `if` or `match` expression can select a result. A `?` returns early
from the current callback invocation. For instance,
`seq.filter_map(rows, |row| some(list_get(row, 0)? * 2))` skips empty
rows and doubles the first element of every other row.

With a result, `?` carries the original error out of the callback. It
can also tell the compiler which error type to use. For example,
`seq.try_map(rows, |s| ok(parse_int(s)? * 2))?` doubles the numbers in
the text rows. Both question marks pass along the same parse error.
Use [`result.map_err`](index.html#api/result.map_err) to change it, or
[attach a row number](api/seq.md#report-the-first-broken-row) as you go.

For several steps, put a [block](#return-a-blocks-value) inside the callback.
Each invocation gets fresh local variables. Here the
first empty row ends just that call. The last row still contributes a score.

```rustv playground id=callback-block
use std seq;

fn main() {
    let rows = [[8, 4], [], [2], [3, 7]];
    let labels = seq.filter_map_indexed(rows, |i, row| {
        let first = list_get(row, 0)?;
        if first < 3 { return none(); }
        let mut total = 0;
        for value in row { total += value; }
        some(f"Table {i + 1} scored {total}")
    });
    for label in labels { print(label); }
}
```

```text
Table 1 scored 12
Table 4 scored 10
```

The shorter form `|n| n + 1` is equivalent to `|n| { return n + 1; }`.
A block that finishes without returning a value produces `unit`.
`break` and `continue` only refer to loops inside the callback. On the
native runtime, child tasks started with `spawn` finish before that
invocation returns, including when it exits early.

If a callback only returns `none()`, the compiler may need a hint about
what a filled slot holds. Put `->` and the return type before the block,
just as you would on a named function. This lobby starts with three
empty seats. Change the callback to `|seat| -> option<text> { return
some(f"Guest {seat}"); }` to fill them all.

```rustv playground id=callback-types
use std seq;

fn main() {
    let seats = seq.map([1, 2, 3], |_| -> option<text> {
        return none();
    });
    let open = seq.filter(seats, |player| is_none(player));
    print(f"{list_len(open)} open seats");
}
```

```text
3 open seats
```

This also works with a custom error type such as
`|score| -> result<int, int> { return ok(score + 10); }`.
Use a block whenever you supply a return type.

Use `||` to write a callback with no parameters. In
`option.unwrap_or_else(player, || guest_name())`, the call to
`guest_name()` runs only if `player` is missing. Between two boolean
expressions, `||` still means logical OR.

Inline callbacks work with [options](api/option.md), [results](api/result.md),
[sequence operations](api/seq.md),
`sorted_by`, `sorted_with`, [Lantern sketches](lantern-sketch.md#paint-with-a-callback)
and `lantern.run`. Pass them directly to the operation. Tasks that run
in the background still take a named function.

## Function values

A native RustV program can store a function, pass it around or return
one from another function. Write `fn(int) -> int` for a function taking
one `int` and producing an `int`. Use `fn() -> unit` for an action
without a parameter or a result.

```rust
type Change = fn(int) -> int;

fn offset(int amount) -> Change { |value| value + amount }
fn double(int value) -> int { value * 2 }

fn main() {
    let add_five = offset(5);
    let operations: list<Change> = [add_five, double];
    let answer = operations[1](operations[0](16));
    print(f"{answer}");
}
```

A function name without parentheses gives you the function itself.
You can store a [core function](api/core.md) or a function from an
imported module in the same way. For a generic function, use the
destination type to select its arguments or give the types explicitly.

```rust
use std math as m;
use std seq;

fn main() {
    let add: fn(i64, i64) -> i64 = m.saturating_add;
    let bits = m.count_ones::<i64>;
    let show = int_text;
    let counts = seq.map([add(3i64, 4i64), 8i64], bits);
    print(show(counts[0])); // 3
}
```

Here `bits` takes an `i64` and returns an `int`. You can also pass
`m.count_ones::<i64>` straight to `seq.map`. A stored function has
one concrete signature. Collection updates such as `push` and special
forms such as `embed_bytes` still need call syntax. A stored function
requires the same runtime as an ordinary call.
For `error.here` and `error.trace`, the location is the place where
the function name appears, including when another function calls it later.

A callback can itself accept a function. For example, a parameter of
type `fn(list<int>, fn(int) -> int) -> list<int>` can receive
`seq.map::<int, int>` directly. Pass a stored transform to that callback
when you call it.

If a local and a declared function share a name, a direct call such
as `double(2)` or a bare callback argument such as `apply(2, double)`
uses the declared function. Parenthesize the local to choose its value,
as in `(double)(2)` or `apply(2, (double))`. A callback parameter still
takes precedence over the declared function.

Pass `double` directly when the callee should call it later. Write
`offset(5)` when the argument itself needs to produce a function.
RustV checks declarations throughout the project, so the factory
can follow its caller or live in another file.

To call the result of a branch at the start of a statement, group it.
For instance, `(if fast { double } else { add_five })(2)` calls the
selected function. A standalone `if`, `match` or `loop` can then be
followed by a tuple on the next line without an extra semicolon.

The first operation keeps `amount` after `offset` returns. It adds 5
to 16 and the second doubles 21. A stored closure takes a read-only
snapshot of the values it uses when you create it. Changing a local
later leaves that snapshot intact. Calls can suspend, and each call
can use the same captured data. A function in a record field can be
called directly with `rule.apply(input)`.

RustV checks the arguments and result of a function value wherever its
signature is known. For example, if `step` has type `fn(int) -> int`,
`step("2")` points to the text argument and `step()` reports the missing
argument. In `let step: fn(int) -> bool = |n| n;` the final `n` is an
`int`. Use a comparison such as `|n| n > 0` to return a `bool` instead.
The editor shows the same errors while you type.

An inline `fn(int) -> int f` parameter is a borrowed callback. It can
use caller data for the duration of a call. To keep a callback for
later, use a type alias like `Change` and declare a `Change f` parameter.
This also works in generic APIs and record fields. Type annotations help
when a closure reads fields, as in `let key: fn(Item) -> int = |item| item.id;`.

A stored function can call the function that created it. This lets a
record describe the next step without building every later step up front.

```rust
struct Counter(int value, fn() -> Counter next);

fn count_up(int value = 0) -> Counter {
    Counter(value, || count_up(value + 1))
}

fn main() {
    let start = count_up();
    print(int_text(start.next().next().value));
}
```

The example prints `2`. Calling `start.next()` again produces a counter
at `1`. A generic value captured by a stored function needs the `send`
bound. A closure can follow an early-return `if` directly.
[HTTP handlers](api/http.md#serve-a-local-route) can capture data this way to share
a prepared response across requests.

## Callback parameters

Use a function type for an operation the caller supplies. For example,
`fn(int) -> bool` takes one number and returns a decision. The parameter's
name follows the type. Here the same function filters two copies of a list.

```rustv playground id=filter-cells
fn selected(mut list<int> cells, fn(int) -> bool keep) -> list<int> {
    let mut count = 0;
    for cell in cells {
        if keep(cell) {
            cells[count] = cell;
            count += 1;
        }
    }
    list_truncate(cells, count);
    return cells;
}

fn even(int cell) -> bool { return cell % 2 == 0; }

fn main() {
    let cells = [3, 8, 10, 7];
    let minimum = 7;
    let near = selected(cells, |n| n >= minimum);
    let pairs = selected(cells, even);
    print(f"{list_len(near)} nearby, {list_len(pairs)} even, {list_len(cells)} total");
}
```

```text
3 nearby, 2 even, 4 total
```

Pass a function by name or write an inline callback. A callback parameter
can be called repeatedly and forwarded to other callback parameters. Keep
the complete type, including `-> unit` for a callback without a result.
Use `fn() -> int` with `|| 42` for a value produced on demand.

Synchronous Rust hosts can pass a closure that borrows their own buffers.
The host calls the generated function directly and leaves ownership of the
buffers with the host. C ABI exports accept data parameters only.

## Mutable callbacks

When each call should advance the same stream, declare the parameter as
`mut fn`. The caller still writes an inline callback or passes a function
by name. Here the first call consumes two values and the second resumes
at the third value.

```rustv playground id=mutable-callbacks
fn pair(mut fn() -> int next) -> int {
    return next() + next();
}

fn main() {
    let mut cursor = 0;
    let mut pairs = list<int>();
    for i in 0..2 {
        let total = pair(|| {
            cursor += 1;
            return cursor;
        });
        push(pairs, total);
    }
    print(f"{pairs[0]}, {pairs[1]} after {cursor} calls");
}
```

```text
3, 7 after 4 calls
```

Only variables declared with `mut` can change. The callback itself remains
a parameter and cannot be replaced. Forward it to another `mut fn` parameter
to share its current position. A plain `fn` parameter and the built-in
sequence operations take read-only callbacks. Captures must obey the host's
borrowing rules. Give callbacks that run within the same call distinct
mutable state, or combine their writes in one callback.

You can store `pair` itself. With `type Next = fn() -> int;`, the binding
`let saved: fn(Next) -> int = pair;` takes a stored function. Each
`saved(next)` calls that function twice. A stored closure keeps a snapshot
of its captures. To update the caller's cursor, pass a mutable callback
directly to `pair` or forward one from another `mut fn` parameter.
Two callbacks may read the same cursor when neither changes it.

Lantern's `sketch` and `run` accept mutable callbacks. Try a
[tap counter](lantern-sketch.md#keep-a-score-between-frames) that
keeps its score from one frame to the next.

## Generic functions

Put type parameters after the function name to reuse the same code with
different types of values. In `fn first_or<T>(list<T> items, T fallback) -> T`,
the list items, fallback and return value all share one type. RustV infers
it separately on each call from the arguments and the expected result.

### Where clauses

To keep a signature readable, put bounds after the return type. For a function returning `unit`, put the clause after the parameter list.

```rustv
fn limit_to<T>(T value, T low, T high) -> T where T: ord {
    if value < low { return low; }
    if value > high { return high; }
    value
}

fn main() {
    print(int_text(limit_to(7, 1, 5)));
}
```

```text
5
```

Separate parameters with commas in `where T: ord + show, U: eq`. A trailing comma is allowed. Inline bounds and predicates on the same parameter combine. A duplicate or contradictory bound produces an error.

A clause follows the fields of a tuple record, as in `struct Pair<T>(T left, T right) where T: eq;`. For an enum or an implementation it goes before the opening brace. Name a generic parameter declared on that item. A method can add bounds for its own type parameters. Put bounds for the enclosing type on the `impl` declaration.

### Explicit type arguments

A call may supply types in declaration order. In `first_or::<text>(items, fallback)`
the caller selects `text`. In `combine::<_, int>(a, b)` the first type
comes from the arguments and the second must be `int`. Provide a slot for every type parameter or leave off the entire
`::<…>` list. Declared bounds still apply.

| Expression | Type selected by the caller |
| --- | --- |
| `empty::<(text, int)>()` for `fn empty<T>() -> list<T>` | `list<(text, int)>` |
| `Boxed::<int>(42)` for `struct Boxed<T>(T item);` | `Boxed<int>` |
| `Prize::<text>::Waiting` | `Prize<text>` |
| `box::<list<int>>([])` | `box<list<int>>` |
| `list_len::<text>` as a [function value](#function-values) | `fn(list<text>) -> int` |
| `seq.map::<_, text>([1, 2], int_text)` | `list<text>` with the input type inferred as `int` |
| `sorted_by::<_, int>(rows, priority, 10)` | The key must be an `int`. The list determines the row type. |
| `map_get::<text, _>(scores, "Ada")` | An option with the value type of `scores` |
| `none::<int>()` or `some::<int>(42)` | `option<int>` |
| `ok::<int>(42)` or `err::<int>("missing")` | `result<int>` with the default `text` error |
| `err::<int, bool>(false)` | `result<int, bool>` |
| `graph.directed::<text>([])` with `use std graph;` | `graph.Graph<text>` |
| `iter.zip::<_, text>(numbers, labels)` with `use std iter;` | A stream of pairs. The first type comes from `numbers`. |
| `json.decode::<Config>(raw)` or `json.from_value::<Config>(value)` | `result<Config>` |
| `json.read_zstd::<Config>(file, 4096, 16384)` | `result<Config>` in the full SDK |
| `json.store_zstd::<Config>(file, value, 4096, 16384)` | `result<unit>` in the full SDK |

These forms work with user declarations across local modules, including
generic record and enum constructors. Library functions defined in RustV
also accept explicit types. Built-in value functions such as `list_get`, `map_get`, `set_from` and `unbox` accept them in the same order as their [signatures](api/core.md). For a host operation without explicit type
parameters, annotate the result or an input to guide inference. Keep the usual `list<T>()`, `set<T>()`
and `map<K, V>()` spelling for empty collections.

RustV checks explicit arguments at the call site. For example,
`Boxed::<text>(42)` points to `42` because the constructor needs `text`.
The checker carries that type into field reads and also checks explicit
method arguments and the error type in `err::<int, bool>(false)`.

### Partial type inference

Use `_` where surrounding code determines a type. Each occurrence creates
a separate inference variable. A single generic argument stays consistent
wherever its declaration reuses it. For example, if `type Twice<T> = (T, T);`,
then `Twice<_>` requires both elements to have the same type.

| Position | Type information |
| --- | --- |
| `let rows: list<(_, int)> = [("a", 2)];` | Each row is a `(text, int)` pair. |
| `let (name, n): (text, _) = entry;` | The second field comes from `entry`. |
| `let mut counts = map<text, _>();` | Later `put` calls determine the value type. |
| `keep::<list<Row<_>>>(rows)` | Infer the parameter of `Row` from `rows`. |
| `\|value\| -> option<_> { some(value) }` | Infer the payload from the callback body. |

Each `_` gets a separate type. In `map<text, _>["first" => 3, "next" => false]`
the first value fixes the missing type to `int`. RustV reports the mismatch
at `false`. A spread must have the same collection type as its destination,
including the key and value types for maps.

Function signatures, record and enum fields, and alias definitions require
named types or declared type parameters. Nested type annotations have a
depth limit of 96.

RustV waits for later uses before reporting `E0282`. For example,
`let mut rows = [];` followed by `push(rows, 42);` gives `rows` the type
`list<int>`. Calling only `list_len(rows)` leaves the element type open.
In that case write `let rows: list<int> = [];` or `let rows = list<int>();`.
The diagnostic names the binding when its type would resolve the missing
argument. For `let count = list_len([]);`, `count` already has type `int`.
Choose the element type at the call, for example `list_len(list<text>())`.

This also applies to unused values. Write `none::<text>()` when no use
determines the payload or `ok::<int>(42)` to select the default text error.
If a function's type parameter appears in neither its inputs nor its
result, supply it at the call, as in `size::<int>()`.

### Generic constraints

Here `winner` picks a player by score, then a word by length. The player
record needs no ordering of its own. Only the key returned by `rank`
must be ordered. Change Pip's score to 9 to try a tie.

```rustv playground id=generic-functions
use std seq;
use std text;

struct Player(text name, int points);

fn winner<Item, Key: ord>(list<Item> entries, fn(Item) -> Key rank) -> option<Item> {
    return seq.max_by(entries, rank);
}

fn count<T: eq>(list<T> values, T target) -> int {
    return list_len(seq.filter(values, |value| value == target));
}

fn main() {
    let players = [Player("Pip", 6), Player("Mai", 9)];
    if let some(best) = winner(players, |p| p.points) {
        print(f"{best.name} wins with {best.points}");
    }
    let words = ["rain", "sun", "rain", "rainbow"];
    if let some(longest) = winner(words, text.char_count) {
        print(f"Longest word is {longest}");
    }
    let rainy = count(words, "rain");
    print(f"Rain count {rainy}");
}
```

```text
Mai wins with 9
Longest word is rainbow
Rain count 2
```

* Use `T` to pass a value through, store it or give it to a callback.
  Type parameters also work in local annotations such as `let copy: T = input;`
  and constructors such as `list<T>()`.
* Use `T: eq` for equality. User records can opt in with `eq struct` or
  `copy struct`.
* Use `T: ord` for ordered comparisons, sorting and map keys. This also
  allows equality. Floating-point values lack a total order. For a list
  of `f32` values, use `sorted_with(values, math.total_less)`.
* Use `T: hash` for [hashable keys](#hashable-keys). This includes equality.
* Use `T: add` for `+` and `+=` on two values of the same numeric type
  or on two pieces of text.
* Use `T: number` for arithmetic and comparisons on integers and floats.
  It includes addition. It also permits subtraction,
  multiplication, division and remainder, including compound assignment.
* Use `T: integer` for any integer width. It includes `number`, `ord` and `hash`,
  [bit operations](#integer-bits-and-precedence), integer ranges and
  binary, octal and hexadecimal formatting. The [integer math functions](api/math.md#choose-an-overflow-policy)
  preserve the input width. For example, `math.checked_mul(a, b)` returns
  `option<T>` and `math.abs_diff(a, b)` returns `int` even for `i64`.
  Shift counts always use `int`.
* Use `T: signed` for unary negation and arithmetic on signed integers and
  floats. Combine `signed + integer` for signed integer operations.
* Use `T: float` for `f32` and `f64`. It includes `signed` and allows
  precision, exponent and percent formats. Floating-point values cannot
  satisfy `integer`, `ord` or `hash`.
* Use `T: show` to insert a number, boolean or text into an interpolated
  string. For custom types, accept a formatting callback.
* Use `T: csv` with `use std csv;` to work with any [CSV record](#csv-records).
  Use `T: csv + send` when a worker reads or writes a record through a stream.
* Use `T: json` with `use std json;` to write a loader or encoder for
  several [JSON record types](api/json.md#decode-a-known-shape). Use `json struct`
  for each record that should cross the file boundary.
* Use `T: send` for owned values you can pass to and share with a native
  task. To call a method on a generic receiver inside a stored closure,
  declare `send` on the trait that provides it, as in
  `trait Reader: send { fn title(self) -> text; }`. The method can then
  move between threads while suspended. A trait that inherits `Reader`
  makes the same promise for its own methods. The native compiler checks
  implementations, including any values held across a suspension.

For a misspelling such as `T: integre`, RustV suggests `integer` when it
is the unique closest match. It also checks the names of declared traits.
In `T: float + integre`, the compiler leaves out the suggestion because
`float` and `integer` cannot apply to the same type.

One function can select bits from either integer type,
and another can format a fraction of either precision. Use `show` for
plain interpolation such as `f"{value}"`. The explicit formats below
already identify the numeric operation.

```rustv
fn masked<T: integer>(T value, T mask) -> text { f"{value & mask:#x}" }
fn rate<T: float>(T fraction) -> text { f"{fraction:.1%}" }
fn main() {
    print(masked(0x7b, 0x0f));       // 0xb
    print(masked(-1i64, 15i64));     // 0xf
    print(rate(0.125f64));           // 12.5%
}
```

RustV checks bounds on a call once its argument and return types are
known. A record with a method called `score` still needs an explicit
`impl Scored` to satisfy `T: Scored`. When a type fails a bound, look
for the argument location and the declaration named in the diagnostic.
A specialized implementation such as `impl Score for Reading<int>`
satisfies the bound only for the declared receiver. The checker also
follows nested and repeated parameters in the implementation.

A stored closure captures a snapshot of each outer value it reads.
RustV checks the `send` bound at that use, including values held in
records, tuples, arrays and lists. The arguments of an asynchronous
stored function also move into its future. If a generic helper fails
this check, add `T: send` or pass a borrowed callback when the callee
can finish the work before it returns. An inline `defer` stays in the
current scope. The backend still checks the complete future, including
host values kept across suspension points.

The same bounds apply when a type appears in a field, a callback, a
function signature or an implementation. For example, after
`struct Key<T: ord>(T value);`, the annotation `Key<f64>` is invalid even
if the function never constructs a key. A type alias preserves that
requirement. Use `K: ord` for the key of `map<K, V>`, `map_key_view<K, V>`
or `map_value_view<K, V>`, and for the element of `set<K>`. The value
`V` may be a floating-point type.

RustV also checks the body of a generic function before anyone calls it.
For example, `fn keep<T>(T value) -> T { 7 }` fails because a caller
could choose `text` for `T`. Returning `value` works for every choice.
Distinct parameters such as `T` and `U` stay distinct even if a particular
call supplies `int` for both.

If one generic function calls another, the caller needs enough bounds
to satisfy the callee. A function with `T: number` can pass a `T` to a
function requiring `add` or `eq`. It cannot promise `ord` because
floating-point values are allowed. Use `rustv check --fast` to see which
bound is missing and where it is needed.

Use a binding annotation if the call has no other clue about the type.
For example, `fn blank<T>() -> list<T> { return list<T>(); }` can be
called with `let scores: list<int> = blank();`. The playground checks
values as the program runs. Use `rustv1 check` to check the entire
function against its declared bounds. Keep `main` and native `export fn`
signatures concrete. They can call generic helpers internally.

[Score the team](index.html#play/podium) uses two calls to the same
function. Find which callback makes `U` a `text` and which makes it an
`int`, then give every rider a bonus.

### Combine bounds

Join requirements with `+`. A scoreboard can combine two values and add
a label. The same function can join two pieces of a team name.

```rustv playground id=combine-bounds
fn caption<T: add + show>(text name, T first, T second) -> text {
    let combined = first + second;
    return f"{name}: {combined}";
}

fn main() {
    print(caption("Score", 4, 7));
    print(caption("Team", "Blue ", "Birds"));
}
```

```text
Score: 11
Team: Blue Birds
```

Try `caption("Ready", true, false)`. Booleans satisfy `show` but fail
the `add` requirement. The [generic totals example](../examples/generic_totals.rv)
puts bounds on a record and uses `number` to calculate distances.

### User-defined bounds

Declare a `trait` when several RustV types should offer the same
methods. A generic parameter can require that trait alongside built-in
bounds. An `impl Trait for Type` block supplies the methods.

```rust
trait Scored {
    fn score(self, int bonus) -> int;
    fn bump(self) -> Self;
    fn final_score(self) -> int { self.bump().score(bonus: 3) }
}

struct Order(int price);

impl Scored for Order {
    fn score(self, int bonus) -> int { self.price + bonus }
    fn bump(mut self) -> Self { self.price += 1; self }
}

fn total<T: Scored>(T item) -> int {
    item.final_score()
}

fn main() {
    print(int_text(total(Order(4))));
}
```

`Self` is the implementing type. Here `bump` returns an updated `Order`
and the program prints 8.

#### Generic traits

Give a trait type parameters when callers need to relate the receiver, its inputs and its output. The implementation can bind them to concrete types or to expressions involving its own parameters.

```rustv
trait Convert<A, B> {
    fn convert(self, A value) -> B;
}

struct Prefix(text label);
impl Convert<int, text> for Prefix {
    fn convert(self, int value) -> text {
        self.label + int_text(value)
    }
}

fn apply<C, A, B>(C f, A value) -> B where C: Convert<A, B> {
    f.convert(value)
}

fn main() {
    print(apply(Prefix("row "), 12));
}
```

```text
row 12
```

The call infers `A` as `int` and `B` as `text`. A generic implementation such as `impl<T> Convert<list<T>, T> for Last<T>` can supply both arguments from the same `T`. Declare one implementation of a trait per receiver type. The [generic trait tests](../tests/programs/types/generic_traits.rv) also cover a default method that returns a pair of converted values.

#### Associated types

Use an associated type when an implementation chooses the type of a value. Declare it inside the trait and define it inside each implementation. Within the trait and its methods, `Self::Item` refers to that choice. A function with `S: Source` can refer to the same type as `S::Item`.

```rustv
trait Source {
    type Item;
    fn read(self) -> Self::Item;
}

struct Cell<T>(T value);
impl<T> Source for Cell<T> {
    type Item = T;
    fn read(self) -> Self::Item { self.value }
}

fn read<S: Source>(S source) -> S::Item {
    source.read()
}

fn heading<S>(S source) -> text where S: Source<Item = text> {
    "# " + source.read()
}

fn main() {
    print(heading(Cell("Notes")));
    print(int_text(read(Cell(12))));
}
```

```text
# Notes
12
```

A declaration such as `type Item: ord + show;` promises ordering and interpolation for every implementation. An equality binding such as `Source<Item = text>` restricts a particular caller. If the trait also takes positional arguments, write them first, as in `Transform<int, Output = text>`. The [associated type tests](../tests/programs/types/associated_types.rv) include nested projections, record fields and default methods.

#### Default trait methods

A method that ends with `;` is required. A body gives the method a
default implementation. Here `Order` implements `bump` and `score` and
inherits `final_score`. You can also call `Order(4).final_score()` directly.
Override a default by defining the method inside `impl Scored for Order`.
An empty `impl` is enough when every method has a default.

Implementations must use the argument names and types from the trait so
that labeled calls work for every type. Trait methods cannot have default
argument values. A type must explicitly implement the trait even if it
already has an ordinary method with the same name. Giving two inherited
methods the same name makes a call ambiguous.

Use `T: Scored + Labeled` to require two traits. A local module shares a
trait with `pub trait`. Import the module and use its qualified name in
a bound or an implementation, for example `T: orders.Scored`. Put each
implementation in the module defining the record or enum.

#### Supertraits

A trait can require other traits and built-in bounds. In this example
`Scored` requires both `Priced` and `ord`. Any function with a
`T: Scored` parameter can call `price` and compare two values of type `T`.

```rustv
trait Priced { fn price(self) -> int; }
trait Scored: Priced + ord {
    fn points(self) -> int { self.price() + 1 }
}

ord struct Ticket(int cost);
impl Priced for Ticket { fn price(self) -> int { self.cost } }
impl Scored for Ticket {}

fn better<T: Scored>(T a, T b) -> int {
    if a < b { a.points() } else { b.points() }
}

fn main() { print(int_text(better(Ticket(5), Ticket(3)))); }
```

This prints `4`. Supply each trait's methods in its own `impl`.
An empty `impl Scored` selects the default `points` method.
Implementing only `Priced` leaves the type ineligible for `better`.

Requirements carry through several levels. If two parents both require
`Priced`, the shared `price` method is available once. If they each
declare their own method named `price`, a call through the combined
bound is ambiguous. A cycle in the trait declarations is an error.
The [supertrait tests](../tests/programs/types/supertraits.rv)
show how a generic type can implement two traits that share a parent.

## Generic records and enums

Put type parameters after the name of a record or enum. In this example
`Prize<int>` carries points and `Prize<text>` carries a collectible. The
same `Delivery<T>` enum can hold either kind of prize. Each individual
delivery has one concrete type.

```rustv playground id=generic-data
struct Prize<T>(text player, T reward);
enum Delivery<T> { Waiting, Ready(Prize<T>) }

fn deliver<T>(text name, T gift) -> Delivery<T> {
    Delivery::Ready(Prize(name, gift))
}

fn main() {
    let points = deliver("Pip", 8);
    let mut badge: Delivery<text> = Delivery::Waiting;
    badge = deliver("Rae", "a comet");
    if let Delivery::Ready(Prize::{player, reward}) = points {
        print(f"{player} earned {reward}");
    }
    if let Delivery::Ready(prize) = badge {
        print(f"{prize.player} earned {prize.reward}");
    }
}
```

```text
Pip earned 8
Rae earned a comet
```

Write type arguments in annotations, including nested ones like
`list<Prize<int>>`. Patterns use the constructor name. Calls may supply explicit types.
The annotation on `badge` supplies the missing type for the payload-free
`Waiting` variant. A record can have several parameters, such as
`struct Pair<A, B>(A left, B right);`. Reuse the same letter to require
matching types, as in `struct Span<T: ord>(T low, T high);`.

The [undo history](api/history.md) in the standard library uses this
feature. A `history.Timeline<bytes>` can remember a drawing and a
`history.Timeline<text>` can remember its name.

### Recursive data

Every record and enum needs a finite size. In `struct Node(option<Node> next);`, the optional field would need space for another complete `Node` inside each node. Tuples, results and records that store a value directly have the same restriction. RustV traces the cycle through aliases and generic fields and reports the path at the declaration.

Use [`box<T>`](api/core.md#store-one-recursive-child) for one child. An optional link can use `option<box<Node>>`. A binary expression can use `enum Expr { Number(int), Add(box<Expr>, box<Expr>) }`. Create a link with `box(value)` and read it with `unbox(link)`.

A list stores its elements separately. A tree can hold any number of children with `struct Tree<T>(T label, list<Tree<T>> children);`. The `label` gives the type parameter a use outside the recursive references. If the tree carries no data of type `T`, omit the parameter.

For a generic wrapper, the field type determines where each argument is stored. With `struct Step<A, B>(A first, list<B> rest);`, the field `Step<int, Path>` fits inside `Path`. Swapping the arguments to `Step<Path, int>` would put another complete path inside the first one.

## Text and byte literals

Write Unicode directly between double quotes or use an escape. RustV compares
the decoded text, including in [patterns](#nested-patterns).

| Spelling | Value |
| --- | --- |
| `\n`, `\r`, `\t`, `\0` | Line feed, carriage return, tab and NUL |
| `\"`, `\'`, `\\` | Double quote, single quote and backslash |
| `\x41` | ASCII character `A`. Use two hexadecimal digits from `00` through `7f`. |
| `\u{96ea}`, `\u{1_f980}` | Unicode scalar values 雪 and 🦀. Use one to six hexadecimal digits, optionally separated by single underscores. |

Use `b"…"` for the UTF-8 bytes of text. A character may take more than
one byte. Use `hex"…"` for raw bytes, with two hexadecimal digits per byte.
For example, `hex"ff"` holds one byte and `hex""` holds none.

```rustv playground id=escaped-text
fn main() {
    let label = "\u{96ea}\x21";
    if b"\u{96ea}!" == hex"e99baa21" { print(label); }
}
```

```text
雪!
```

A Unicode escape cannot name a surrogate
(`d800` through `dfff`) or exceed `10ffff`. For an arbitrary byte above
`7f` use a hex literal. For example, `b"\u{ff}"` encodes the character
`ÿ` as `hex"c3bf"`.

## Put values into text

Put `f` immediately before the opening quote to insert expressions between
braces. Each expression runs once, from left to right. Use `{{` and `}}` to
print literal braces. Plain quoted text always keeps its braces.

```rustv playground id=score-label
struct Round(text name, int score, int goal);

fn main() {
    let game = Round("Sky", 4, 8);
    let percent = game.score * 100 / game.goal;
    print(f"{game.name} {game.score}/{game.goal} · {percent}%");
}
```

```text
Sky 4/8 · 50%
```

Fields accept text, booleans, integers and floats. For a record, pick the field to show. For an
option or result, decide how to handle the missing value or error first.
The default `f32` output matches `f32_text`. Set a precision in the field
to show a rounded value without changing the number used by the program.

Fields accept ordinary expressions, including calls with named arguments,
subscripts, `if`, `match` and `?`. Inside a field, write string arguments
with ordinary quotes. For example, `f"{text_join(names, ", ")}"` joins
the names with a comma and space. Braces and colons inside a quoted string
are part of its value. Use `f"{parse_int("42")?:04}"` to format the parsed
number as `0042`. The earlier `f"{parse_int(\"42\")?}"` spelling still works.

## Format a scoreboard

Give a score a minimum width, round a timer and turn a color into a
hexadecimal label. All three work without imports.

```rustv playground id=scoreboard
fn main() {
    let name = "Pip";
    let score = 7;
    let seconds = 3.125;
    let color = 0x6bac;
    print(f"{name:<6}| {score:04} | {seconds:.2}s | #{color:06X}");
}
```

```text
Pip   | 0007 | 3.12s | #006BAC
```

| Field | Meaning |
| --- | --- |
| `{name:<6}`, `{name:>6}`, `{name:^6}` | Align left, right or center using spaces. The default is left for text and booleans and right for numbers. |
| `{score:04}` | Pad a number with zeros after any minus sign. A longer score keeps all its digits. |
| `{seconds:.2}`, `{seconds:06.2f}` | Show two decimal places. The second also pads to six characters. Exact ties round to the even digit, so 3.125 gives 3.12. |
| `{seconds:.3e}`, `{seconds:.3E}` | Use scientific notation with three places after the point. |
| `{color:06X}`, `{color:x}`, `{score:b}`, `{score:o}` | Show hexadecimal in either case, binary or octal. Negative values show their two’s complement bits at the original width. For example, formatting `-1i8` as hex gives `ff`. |

Use a width of 1 to 1024 Unicode scalar values. A wide glyph can occupy
more than one terminal cell. For display columns, use [Unicode formatting](api/unicode.md#fit-text-into-columns). Choose either explicit alignment or numeric zero padding.
Use 0 to 20 decimal places with `f32` or `f64`. The width and precision
are written as digits in the source. For precision chosen at run time,
use [text.fixed](api/text.md#control-decimal-precision).

### Signs, prefixes and percentages

In compiled programs, an optional fill character goes before the alignment. Put `+` for a decimal sign or `#` for a base prefix before the width. A percentage multiplies a float by 100 and includes the percent sign in the width.

| Input | Field | Result |
| --- | --- | --- |
| `42` | `{n:+05}` | `+0042` |
| `42` | `{n:#06x}` | `0x002a` |
| `9` | `{n:#b}` | `0b1001` |
| `"tea"` | `{name:·^7}` | `··tea··` |
| `0.125f64` | `{ratio:%}` | `12%` |
| `0.125f64` | `{ratio:+.1%}` | `+12.5%` |
| `0.125f64` | `{ratio:.<7.1%}` | `12.5%..` |

An omitted percentage precision means zero decimal places. Ties use the same rounding as `.0`. A fill is one Unicode scalar. Control characters, braces, colons, double quotes and backslashes cannot serve as fills. Each field evaluates its expression once. A decimal precision or percentage needs `f32` or `f64`. Binary, octal and hexadecimal formats accept all integer widths. The compiler and editor report known type mismatches at each expression, including inferred results of generic calls.

## Embed a file

The compiler reads `embed_bytes("art/icon.png")` into an immutable `bytes` value and `embed_text("levels/map.txt")` into UTF-8 `text`. Use a quoted literal path relative to the source containing the call. Desktop builds require regular files and directories in the asset path; symbolic links and Windows reparse points are rejected. You can pass either value directly to a function or bind it to a name. Reading the file happens at build time. No module import is needed.

```rustv playground id=greeting assets=ferry
fn main() {
    let title = embed_text("ferry/greeting.txt");
    print(title);
}
```

```text
STAR FERRY
```

The example includes the project files from [Star Ferry](index.html#play/ferry).
On desktop put `greeting.txt` under `ferry/` next to
`main.rv`. Changing an embedded file invalidates a cached build. See
[art and project files](lantern-assets.md#file-limits-and-paths) for the
supported paths and sizes.

## Fixed-width integers

| Bits | Unsigned | Signed |
| --- | --- | --- |
| 8 | `u8` | `i8` |
| 16 | `u16` | `i16` |
| 32 | `u32` | `i32` |
| 64 | `int` | `i64` |

Append the type to a literal, including after a binary, octal or hexadecimal
value. The compiler checks the range before generating code. For example,
`-128i8` fits but `128i8` exceeds the signed 8-bit range.

```rustv
const HEADER: u8 = 0xa3u8;
fn version(u8 header) -> u8 { header >> 4 }

fn main() {
    let flags = HEADER & 0x0fu8;
    let delta = -3i16;
    print(f"{version(HEADER)} {flags:04b} {delta}");
}
```

```text
10 0011 -3
```

Integer expressions preserve their width. Match the operand types, including
suffixes on literals, and use [checked conversions](api/core.md#convert-fixed-width-integers)
to change width or sign. For example, `to_u8(256)` yields `none()`.
Collection indices and shift counts use `int`. A `bytes` index still yields
an `int`. Use `list<u8>` for a list of explicitly typed 8-bit values.

Use [checked, saturating or wrapping math](api/math.md#choose-an-overflow-policy)
to specify how an operation should handle overflow.

## Signed measurements

Use `i64` for signed quantities from −9,223,372,036,854,775,808 to
9,223,372,036,854,775,807. Give integer literals the `i64` suffix.
For example, `-0x10i64` and `-16i64` denote the same value. Both
operands in arithmetic must have the same type.

```rustv playground id=signed
use std math;

fn main() -> result<unit> {
    let initial = parse_i64("-14")?;
    let limit = to_i64(18);
    let change = option_ok_or(limit, "outside i64 range")?;
    let current = option_ok_or(math.add_i64(initial, change), "overflow")?;
    print(i64_text(current));
    return ok(());
}
```

```text
4
```

`to_i64` and `to_int` return options, so a conversion
outside the destination range is detectable. `math.magnitude` returns an
unsigned `int` even for the smallest signed input. The checked operations
`math.add_i64`, `math.sub_i64`, `math.mul_i64`, `math.div_i64` and
`math.rem_i64` return `none()` on overflow. Division and remainder also
return `none()` for a zero divisor. Signed division truncates toward zero.
Use `math.real_i64` to convert to an `f64`, allowing for rounding above 2⁵³.

Use `for n in -2i64..=2i64` for a range across zero. In match patterns,
include the suffix on both positive and negative cases. A signed value
can be a map key. List indices and process exit codes still use `int`.

## Integer bits and precedence

An `int` has 64 unsigned bits. Use `~` to invert them, `&` to keep
bits present in both operands, `^` for exclusive OR and `|` for the
union. Shifts discard bits shifted out and reduce the count modulo the
left operand’s width. For example, `1u8 << 9` gives `2u8`. Shifts fill
with zeros except for a signed right shift, which copies the sign bit. A shift count always has type `int`. Use `!`, `&&` and `||` for boolean expressions.

```rustv
let header = 0xb4;
let version = header >> 4;
let flags = header & 0x0f;
let updated = (version << 4) | (flags ^ 1);
```

Use `&=`, `|=`, `^=`, `<<=` and `>>=` to update a mutable value, field
or list element. A mask must have the same type as the destination.
You can also update a byte by index. The result must fit in 0 through 255.
Shift counts use `int` even when the destination is signed.

```rustv
let mut bits = 0xb4;
bits &= 0x0f;
bits |= 0x20;
bits ^= 1;
bits <<= 64;       // Still 0x25
let mut value = -8i64;
value >>= 1;       // -4i64
```

For `rows[i()][j()] |= mask()`, RustV evaluates `i()`, `j()` and
`mask()` once each, in that order, then updates the selected element.
If `?` returns early from the right side, the assignment is skipped.

Binary operators of the same precedence group from left to right.
Read this table from tightest binding to loosest.

| Operators | Meaning |
| --- | --- |
| `!` `~` unary `-` | Negation or complement |
| `*` `/` `%` | Multiply, divide, remainder |
| `+` `-` | Add and subtract |
| `<<` `>>` | Shift left or right |
| `&` | Bitwise AND |
| `^` | Bitwise XOR |
| `\|` | Bitwise OR |
| `==` `!=` `<` `<=` `>` `>=` | Compare |
| `&&` | Short-circuit AND |
| `\|\|` | Short-circuit OR |

Try the [bit fields lesson](index.html#play/masks).

### Associated functions and constructors

A function in an `impl` block can build a value or provide a named
operation on its type. Leave out `self` and call it through the type.
`Self` refers to that type inside the implementation.

```rust
struct Player(text name, int health);

impl Player {
    fn new(text name, int health = 100) -> Self {
        Player(name, health)
    }

    fn guest() -> Self { Self.new("Guest", health: 80) }

    fn alive(self) -> bool { self.health > 0 }
}

fn main() {
    let player = Player.new("Kal");
    let guest = Player.guest();
    print(f"{player.alive()} {guest.health}");
}
```

This prints `true 80`. The name `new` is an ordinary function name.
`Player(name, health)` still constructs the record directly. Use
`pub fn` to make an associated function visible from a different
module. Enum implementations use the same syntax.

For `impl<T> Boxed<T>`, a function `fn wrap(T value) -> Self`
can infer the type from `Boxed.wrap(3)`. Specify it with
`Boxed::<int>.wrap(3)`. Type arguments **after** the function name
belong to the function's own type parameters.

### Methods on records and enums

Attach a method to a record or enum in an `impl` block. Its first parameter
is `self`. Call it with a dot, supplying only the remaining arguments.

```rust
struct Point(f32 x, f32 y);

impl Point {
    fn scaled(self, f32 factor = 2.0) -> Point {
        Point(self.x * factor, self.y * factor)
    }

    fn shifted(mut self, f32 distance) -> Point {
        self.x += distance;
        self
    }
}

fn main() {
    let origin = Point(4.0, 6.0);
    let double = origin.scaled();
    let triple = origin.scaled(factor: 3.0);
    let next = origin.shifted(1.0).scaled();
    print(f"{origin.x} {double.x} {triple.x} {next.x}");
}
```

Each method receives a value. With `mut self` the method can edit its own
copy. Here `shifted` returns that copy, so the last call doubles 5 and
`origin.x` stays 4. The receiver runs once, before the arguments.
Methods support [defaults](#default-arguments), named arguments,
callbacks and generic parameters. For a generic type write
`impl<T> Boxed<T> { fn get(self) -> T { self.value } }`.

Define methods in the type's module. Use `pub fn` inside the block to
expose a method to other modules. Two types may use the same method
name. If a call has more than one possible receiver, add a type to the
local binding, as in `let point: Point = load_point()?;`.

## Control flow

`if`, `else if`, `else`, `while`, `for` and `loop` use blocks.
Bindings declared inside a block are local to it.
`break;` exits the nearest loop and `continue;` starts its next iteration.
Boolean expressions support `!`, `&&`, and `||`. Comparisons bind more
tightly than `&&`, which binds more tightly than `||`. A skipped operand
does not call or schedule its async functions. Run `make check-language`
to exercise these semantics with both compilers.

An `if` expression can have several `else if` branches. Each arm supplies
one value of the same type. Include a final `else` for the case where all
conditions fail. Conditions run in source order and stop at the first
match. A pattern binding stays in its own arm.

```rustv
let route = if closed { "wait" }
    else if let some(turn) = detour { turn }
    else if distance > 80 { "ride" }
    else { "walk" };
```

Try [picking a route in the playground](index.html#play/route).

`for i in start..end { ... }` visits integers of the same type in increasing order
up to the exclusive end. Use `start..=end` to include the end. Both bounds
are required and evaluated once, left to right. A descending range is empty.
The loop uses constant space, including when the inclusive end is the
largest value of the endpoint type. Both endpoints must have the same integer type.
For a signed range, write `-1i64..2i64`. In `-1i64..2` the compiler
points to `2` because it has type `int`.

### Loop expressions

`loop { ... }` repeats until control leaves the block. A `break value;`
supplies the value of the loop expression. All exits with `break` must agree
on a type. A plain `break;` supplies `unit`. The body itself has type `unit`.

```rustv
let mut i = 0;
let found = loop {
    let some(value) = list_get(items, i) else { break none(); };
    if value > limit { break some((i, value)); }
    i += 1;
};
```

Each pass gets fresh local bindings. `break` and `continue` apply to the
innermost loop and cannot cross a callback boundary. `for` and `while`
accept only a plain `break;`. Outside a [try block](#handle-failure-in-a-block), a `return` or a failing `?` still exits
the enclosing function or callback.

### Chain conditions with let

Read the tests from left to right. If there is a first choice, parse it
as a number, then check that the seat is available. A failed check skips
the rest of the chain.

```rustv playground id=seat-choice
fn seat(list<text> choices) -> text {
    if let some(raw) = list_first(choices)
        && let ok(n) = parse_int(raw)
        && n >= 1 && n <= 12 {
        f"Seat {n}"
    } else {
        "Please choose a seat from 1 to 12"
    }
}

fn main() {
    print(seat(["4"]));
    print(seat(["window"]));
}
```

```text
Seat 4
Please choose a seat from 1 to 12
```

Each binding is immutable and visible to later tests and the successful
block. Every `else` branch starts with the original scope. The same syntax
works with `else if` and `while`. A loop starts fresh on each iteration.
Give each binding a distinct name. Put alternatives in parentheses, as
in `if let some(n) = next && (n == 2 || n == 4) { print("even"); }`.

An ordinary boolean test can come first. See how the [tile
painter](lantern-sketch.md#paint-connected-tiles) checks for a tap
before looking up a cell.

## Fixed-size arrays

An `array<T, N>` stores exactly `N` values inline. Lengths are constant `int` expressions, including named constants. A function that takes an `array<u8, 4>` rejects a three-element value at compile time. A type alias can keep the element type generic.

```rustv
const CHANNELS = 2;
type Stereo<T> = array<T, CHANNELS>;

fn reverse<T>(Stereo<T> pair) -> Stereo<T> {
    array[pair[1], pair[0]]
}

fn main() {
    let mut samples = array[0i16; CHANNELS];
    samples[0] = 12i16;
    for i, value in reverse(samples) {
        print(f"{i} {value}");
    }
}
```

```text
0 0
1 12
```

A [native library](native.md#keep-fixed-arrays-local) can use arrays inside functions and private records. Indexing, assignment, iteration, `array_get` and `array_len` work without an allocator. Keep fixed arrays inside the implementation and pass buffers across the host boundary.

Use `array[1, 2, 3]` to infer the length or `array<int, 0>[]` for an explicit empty array. The repeated form `array[value; N]` evaluates `value` once and copies it to each slot. Plain `[value; count]` still creates a dynamically sized list. Parenthesize shifts in a length, as in `array<int, (1 << 3)>`.

`array_len`, `array_get` and `array_to_list` infer both arguments from the array. To specify one or both, pass the element type first and the length second. For example, `array_get::<_, CHANNELS>(samples, 1)` checks the length while inferring the element type. You can store `array_len::<i16, 2>` as a function or pass it as a callback.

Direct indexing checks bounds. The compiler diagnoses out-of-range literal and named constant indices when it knows the length. Other out-of-range indices stop execution. Use [`array_get`](api/core.md#keep-a-fixed-number-of-samples) for a recoverable read, and `array_to_list` for slicing or resizing. Large inline arrays can exhaust the stack. Choose a list for large buffers.

[Run the sensor example](index.html#play/sensor-peaks) or [read the source](../examples/sensor_peaks.rv). It uses `array<T, 3>` so that the `peak` method can start with the first reading. Starting at zero would report a temperature the freezer sensor never recorded. The method needs `T: ord` to compare readings. Only the report function adds `show` to print the highest value.

From the repository root, run the example natively.

```sh
rustv run examples/sensor_peaks.rv
```

```text
freezer -14 above limit
humidity 45 within limit
```

The `i16` freezer reading exceeds −16. The `u8` humidity reading equals the limit, so the strict `>` comparison keeps it within range. Remove `-19i16` and its preceding comma to see `expected array length 3, found 2` from `rustv check --fast examples/sensor_peaks.rv`.

### Generic array lengths

Declare `const N` to share an array length across parameters and a result.
The compiler infers the same `N` from both arguments. It points to the
second array if its length differs.

```rustv
struct Batch<T, const N>(array<T, N> values);

fn combine<const N>(array<int, N> left, array<int, N> right) -> array<int, N> {
    let mut totals = array[0; N];
    for i in 0..N {
        totals[i] = left[i] + right[i];
    }
    totals
}

fn main() {
    let empty = combine(array<int>[], array<int>[]);
    let three: Batch<int, 3> = Batch(combine(array[1, 2, 3], array[3, 4, 5]));
    let big = combine::<16>(array[1; 16], array[4; 16]);
    print(f"{array_len(empty)} {three.values[2]} {big[15]}");
}
```

This prints `0 8 5`. Change the second argument of the middle call to
`array[3, 4, 5, 6]` to get `expected array length 3, found 4`.

A function, method, record, type alias or implementation can declare
one length alongside its ordinary type parameters. In a body, `N` is
an `int`. Use it directly in a dimension, a repeated literal or another
call such as `combine::<N>(a, b)`. When passing explicit arguments,
`_` leaves that slot open for inference. Concrete lengths may use
constant expressions. Arithmetic involving a generic length, such as
`array<int, N + 1>`, is unsupported.

## Typed lists

Use `list<T>` in function signatures and record
fields. Construct lists with `[a, b]` or `list<T>[a, b]`. Use `list<Token>()`
or `list<Token>[]` for an explicitly typed empty list. Use `items[i]`, `list_len(items)`, and
`for item in items { ... }` to read them. Indexing requires an unsigned
integer and checks the bounds at runtime.

Use `[value; count]` to initialize a list with a repeated value. RustV
evaluates the value once, even when the count is zero. The count is an
`int`. A mutable list supports indexed assignment, including through
records and nested lists. Index expressions run once from left to right,
then the right side runs, then the assignment updates the destination.
Copies retain their previous values.

```rustv
let mut cells = [[0; 4]; 3];
let original = cells;
cells[1][2] += 7;
push(cells[0], cells[1][2]);
// original[1][2] is still 0, and original[0] still has four elements.
```

An invalid index stops the program. To handle an invalid index as a
missing value, use `list_replace(items, index, new_value)`. Index assignment
applies to single list elements and individual bytes.

### Build a list from pieces

Write `..notes` inside a list to insert each note in order. Here the
second phrase swaps the first and last notes. Edit the middle of
`call` and run it again to see both phrases change. To hear the score,
try the [Lantern chime](lantern-music.md#write-a-melody).

```rustv playground id=list-spread
fn main() {
    let call = ["C4", "E4", "G4"];
    let [first, ..middle, last] = call else { return; };
    let answer = [last, ..middle, first];
    let song = [..call, ".", "|", ..answer, "~"];
    print(text_join(song, " "));
}
```

```text
C4 E4 G4 . | G4 E4 C4 ~
```

In a [pattern](#unpack-a-list), `..middle` collects the remaining items.
In a list literal it inserts them. A literal can insert several lists,
including empty ones. Each expression runs once from left to right.
Every item must have the same type. Later edits to `call` leave `song`
unchanged.

Try `[call, answer]` for two separate rows or `[..call, ..answer]` for
six notes in one row. To repeat a single item, use `["."; 4]` for four
rests. To repeat a whole phrase in one row, use `[..call, ..call]`.

### Collect a loop into a list

Put a `for` loop in square brackets to collect a value from each pass.
This is a list comprehension. The last expression in the block supplies
one item. Read the first line as “for each beat from one through eight,
keep the odd beats and put their numbers in a list.”

```rustv playground id=collect-beats
use std music;

fn main() {
    let beats = [for n in 1..=8 if n % 2 == 1 { int_text(n) }];
    print(text_join(beats, " "));

    let keys = [some(60), none(), some(64), some(67), some(72)];
    let lower = [for let i, some(key) in keys if key < 72 {
        let note = option_unwrap_or(music.name(key), "?");
        f"{i + 1}={note}"
    }];
    print(text_join(lower, " "));

    for word in ["A4", ".", "C5"] if let some(key) = music.key(word) && key > 69 {
        print(word);
    }
}
```

```text
1 3 5 7
1=C4 3=E4 4=G4
C5
```

The second loop skips a missing key with [`for let`](#select-items-with-for-let).
Its `if` guard skips the high C. The index `i` still comes from the
original list. Try removing the guard to bring back the note on beat five.
The last loop uses a [condition with `let`](#chain-conditions-with-let)
to print only pitches above A4. A guard works on an ordinary loop too.

The source runs once. For each item, RustV tries the pattern, tests the
guard if present and runs the body on success. `continue` adds nothing,
`break` keeps the list so far, and `return` or `?` exits the surrounding
function or callback as usual. With no matches the result is empty.

Use separate brackets for nested lists. For example,
`[for y in 0..2 { [for x in 0..3 { y * 3 + x }] }]` makes
`[[0, 1, 2], [3, 4, 5]]`. To combine the result with more values,
[spread](#build-a-list-from-pieces) the list into a new one.

### Iterate over your own types

Give a record or enum a method named `iter` that takes just `self`.
A loop or comprehension calls the method once, then visits the result.

```rust
use std iter;

struct Span(int start, int end);

impl Span {
    fn iter(self) -> iter.Iter<int> { iter.range(self.start, self.end) }
}

fn main() {
    let span = Span(3, 6);
    for i, n in span { print(f"{i} = {n}"); }
    let doubled = [for n in span { n * 2 }];
}
```

The loop prints `0 = 3`, `1 = 4` and `2 = 5`. The comprehension starts
another traversal and produces `[6, 8, 10]`. With a lazy
[`iter.Iter<T>`](api/iter.md), `break` stops pulling values immediately.

The method can also return a list, set, map, text, bytes or a sequence
view. A map still needs two bindings for its keys and values. Generic
records can use their own type arguments in the result. The method itself
must have no type parameters or extra arguments. For a configurable
traversal, call the method explicitly with its arguments.

Make `iter` public to share it across modules. A trait can provide the
method, including as a [default](#default-trait-methods). In a generic
function, use that trait as the bound on the source type.

### Edit an element

Use square brackets on a mutable list or byte buffer. Index expressions run once from left to right, then the right side runs, then RustV updates the destination. Earlier copies keep their old contents.

```rustv playground id=edit-element
use std encoding;

fn main() -> result<unit> {
    let mut pixels = [hex"0102", hex"0304"];
    let original = pixels;
    pixels[0][1] += 3;
    let some(previous) = byte_replace(pixels[1], 0, 255) else { return err("bad index"); };
    print(encoding.hex(original[0]));
    print(encoding.hex(pixels[0]));
    print(int_text(previous));
    return ok(());
}
```

```text
0102
0105
3
```

Each byte reads as an `int`. Writing outside the buffer or storing a value outside 0 through 255 stops the program. Use `byte_replace(data, index, value)` when either might be invalid. It returns `none()` without changing the bytes or `some(old)` after a successful edit. Use `list_replace` for a list. You can change elements through nested lists and record fields. Text and slice expressions do not accept indexed writes.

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
For a cursor that counts scalars, [read or replace a character range](api/text.md#edit-a-name-at-a-cursor)
with `text.slice_chars` or `text.replace_chars`. Convert between units
with `text.char_offset` and `text.char_index`.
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

Direct loops over `text.lines`, `text.iter_lines`, `text.codepoints`,
`text.iter_codepoints` and `text.iter_words` can borrow an immutable
string or field for the loop. No copy of the entire source is needed
in that case. A mutable source still supplies a snapshot. Replacing
it during the loop does not change the remaining items.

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

`list_first(items)` and `list_last(items)` read the first and final elements.
`list_pop(items)` removes the final element. All three return `some(value)` for a nonempty list and
`none()` for an empty list. Use `list_contains(items, value)` to test
membership in a list of elements that support equality.

`list_extend(items, more)` appends a snapshot of another list in order.
For example, extending `[1, 2]` with itself produces `[1, 2, 1, 2]`.
`list_truncate(items, limit)` keeps the first `limit` elements. A zero
limit clears the list, and a limit greater than its length keeps every element.
Both operations return `unit`.

For a mutable list `["a", "c"]`, `list_insert(items, 1, "b")` produces
`["a", "b", "c"]`. Calling `list_split_off(items, 1)` then returns
`["b", "c"]` and leaves `["a"]` in `items`. To remove a single element,
`list_remove(items, index)` keeps the other elements in order and
`list_swap_remove(items, index)` fills the gap with the last element.
Both return the removed value. An out-of-range indexed edit panics.

Use `list_swap(items, first, second)` to exchange two existing elements and
`list_reverse(items)` to reverse the entire list. Both work on any element type.
Use `list_sort(items)` to put a mutable list in ascending order and
`list_is_sorted(items)` to check its order. To collect distinct values from an unordered list of
integers or text, call `list_sort_unstable(items)` and then `list_dedup(items)`.
Use `list_dedup` alone to collapse adjacent repeats in their original order.
For records, pass a named
key function to `sorted_by`. For example, `sorted_by(rows, priority, 10)`
returns the ten rows with the smallest priority keys, or all rows if there
are fewer than ten. Rows with equal priority keep their input order,
including ties at the cutoff. Omit the limit to return every row.

For a custom ordering, use `sorted_with(rows, before)`. The named
function `before(a, b)` takes two values of the element type and returns
`true` when `a` goes before `b`. Use a strict comparison such as `<` or `>`
so ties keep their input order. RustV uses a stable merge sort and leaves
the source list unchanged. Lists also support lexicographic comparisons
when their elements are ordered. Try the [signed readings lesson](index.html#play/changes).

```rustv
let mut pending = ["first", "second"];
while let some(item) = list_pop(pending) {
    print(item);
}
```

This loop prints `second` and then `first`.

## Map and set literals

`map[key => value, ...]` builds an ordered map. `set[item, ...]` builds
an ordered set. Each key and value is evaluated once from left to right.
A later value for the same key replaces the earlier one. A set keeps one
copy of each distinct element. Iteration follows key or element order.

```rustv
let defaults = map["width" => 80, "height" => 24];
let options = map[..defaults, "width" => 100];
let tags = set["draft", "local", "draft"];
let names = set[..tags, "edited"];
```

A spread (`..source`) inserts the entries of another map or the elements
of another set. Both sides must have matching types. The source retains
its original contents. Use [`collections.try_from_entries`](api/collections.md#ordered-map-entries)
when duplicate keys should be an error.

### Collection types and comprehensions

An annotation or a use can supply the types for `map[]` or `set[]`.
An explicit type before the brackets works for every collection and can
contain [inferred slots](#partial-type-inference).

```rustv
let empty: map<text, int> = map[];
let points = list<(int, int)>[(2, 3), (5, 8)];
let labels = map<int, _>[2 => "two", 5 => "five"];
let missing = set<text>[];
```

A `set` comprehension takes an element from each pass. A `map`
comprehension takes a `(key, value)` pair. Both use the same bindings,
filters, guards and control flow as [list comprehensions](#collect-a-loop-into-a-list).
`continue;` skips a pass and `break;` keeps the entries collected so far.

```rustv
let squares = map[for n in 1..=5 { (n, n * n) }];
let even = set[for key, value in squares if key % 2 == 0 { value }];
```

When a local variable is named `map` or `set`, `map[i]` or `set[i]`
indexes that variable. The explicitly typed constructor remains available.

## Ordered sets

Use `set<T>()` for an empty collection of distinct values or `set_from(items)`
to collect a list. Elements must have a total order. Text, integers, booleans
and lists of ordered values qualify. Floating-point values can be unordered
and cannot be set elements.

```rustv playground id=set-iteration
fn main() {
    let mut tags = set_from(["sea", "sky", "sea"]);
    let saved = tags;
    if set_insert(tags, "air") { print("added"); }
    for i, tag in tags {
        print(text_join([int_text(i), tag], " "));
        set_remove(tags, tag);
    }
    print(text_join(set_values(saved), ", "));
}
```

```text
added
0 air
1 sea
2 sky
sea, sky
```

The loop visits all three elements even as it empties `tags`.
The final line comes from `saved`, which still holds the original two
elements. Each loop captures a snapshot in ascending
order and its optional first binding counts from zero. Insert and remove
return true exactly when the set changes. Use `set_contains` to test a
value or `set_difference` to find several missing values at once.
[Try it with weather stations](index.html#play/ordered-sets) or
[compare ways to remove duplicates](collections.md#choosing-a-collection).

## Options and maps

Native RustV uses `option<T>` for a value that can be absent. Construct
values with `some(value)` and `none()`. A match handles both arms, and
postfix `?` propagates absence from an option-returning function.
`list_get(items, index)` returns an option for every unsigned index.

The [option module](api/option.md) lets you filter a value, transform it
with `option.map`, or try a second lookup with `option.or_else`. Try
[welcoming a second player](index.html#play/guest) to see when a fallback
runs. When the caller needs a reason for failure, use
`option.ok_or_else` to supply one. The [result module](api/result.md)
can then add context with `result.map_err` or recover with `result.or_else`.

Use `if let` to handle a single pattern, such as `some(name)`, `none()`,
`ok(name)`, `err(name)` or [a nested case](#nested-patterns). The compiler
evaluates the right side once. A payload name is immutable and visible only
in the matching branch. An `else` or `else if` sees the enclosing scope.
The same forms work in value-producing `if` expressions and in `while let`
loops, which evaluate the right side again on each iteration.

```rustv
let label = if let some(name) = list_get(names, 0) { name } else { "unknown" };
while let some(entry) = glob.next(entries)? {
    push(found, entry);
}
```

### Read a level with a typed pattern

Write the type of the **whole input** after the pattern. In this example
`read` needs to know what it should decode. The annotation tells it to
return `result<Level>`. The first tile can be a gate or a sign. Try
changing `"sign"` to `"rock"` in the input to follow the fallback.

```rustv playground id=typed-patterns
use std json;
json struct Level(text name, list<text> tiles);

fn read<T: json>(text source) -> result<T> {
    return json.decode(source);
}

fn main() {
    let data = "{\"name\":\"Quarry\",\"tiles\":[\"sign\",\"north\"]}";
    if let ok(Level::{name, tiles}): result<Level> = read(data) {
        let ["gate", direction] | ["sign", direction] = tiles else {
            print("No direction here");
            return;
        };
        print(f"{name} leads {direction}");
    }
}
```

```text
Quarry leads north
```

`if let`, `while let` and `let … else` try alternatives from left to right.
The input runs once per test. Each choice must bind the same names with
compatible types. A later `&&` condition runs after the first match.
If the condition fails, the branch is skipped.

### Check for an empty seat

The `vacant` function works with any guest list. It only checks whether
a seat is empty, so the guest record can stay a plain `struct`. Change
`some(Guest("Mira"))` to `none()` and run it again.

```rustv playground id=vacant
struct Guest(text name);

fn vacant<T>(option<T> seat) -> bool {
    seat == none()
}

fn main() {
    let seat: option<Guest> = some(Guest("Mira"));
    if vacant(seat) {
        print("Available");
        return;
    }
    if let some(guest) = seat { print(f"Reserved for {guest.name}"); }
}
```

```text
Reserved for Mira
```

To compare two reservations with `first == second`, declare
`eq struct Guest(text name);`. RustV needs to know how to compare
guests even when both seats happen to be empty. To check whether
both seats are free, use `vacant(first) && vacant(second)` instead.

The playground uses the types it can see at runtime, including
function return types and the element type of an empty list.
Use `rustv check` to check every path, including callbacks the
program never calls.

### Look up a value in a map

Create a dictionary with `let mut counts = map<text, int>();`.
`put(counts, key, value);` inserts or replaces a value. `map_get` returns
an option and `map_keys` returns the keys in ascending order. Use
`map_len(counts)` for the number of distinct keys and
`map_contains(counts, key)` to test whether a key is present. Keys must
support a total order, such as text or unsigned integers. Copies share
storage until an update, preserving existing snapshots.

Keys can also be ordered collections. A list compares element by element,
so a fresh `[2, 5]` finds the original entry, while `[5, 2]` names another
one. Use a set key when the order inside a key should make no difference.

```rustv playground id=grid
fn main() {
    let mut grid = map<list<int>, text>();
    put(grid, [2, 5], "pine");
    put(grid, [5, 2], "lake");
    print(option_unwrap_or(map_get(grid, [2, 5]), "empty"));
}
```

```text
pine
```

The same key rules apply to `seq.group_by` and
`seq.count_by`. JSON object names must be strings. Encoding a map with
list or set keys returns an error. Use a list of key-value records if
you need to preserve those keys in JSON.

Use `for key, value in counts { ... }` to traverse entries in ascending
key order. The loop evaluates the map expression once. Both bindings are
immutable and local to the loop body. Updating the source map inside the
body preserves the entries the loop will visit. When only a list of values
is needed, `map_values(counts)` returns one in the same key order.

A loop over a map needs both bindings. Write `for _, value in counts`
to ignore the key. You can also use `map_iter_keys(counts)` or
`map_iter_values(counts)` to visit just the keys or values. Both capture
the current map and copy each item as the loop visits it. A view can be
reused or passed to a function as
`map_key_view<K,V>` or `map_value_view<K,V>`. In a two-binding loop such
as `for i, key in map_iter_keys(counts)`, `i` counts from zero.

`map_set(counts, key, value)` inserts or replaces a value and returns
the previous value as an option. In a map with optional values, replacing
a stored `none()` returns `some(none())`.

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

```rustv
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
or `Transfer::Progress::{total: 100, received: 40}`. Variant patterns also
work in `if let` and `while let`. Named construction works for a record too,
as in `Sample::{count: 2, name: "readings"}`. Initializers execute once each
in the order they appear in the constructor.

RustV checks the names, number and types of fields against the declaration,
even if it comes later or lives in another input file. For example,
`Transfer::Progress::{received: 40}` is missing `total`. Writing
`Transfer::Error(40)` points to `40` because `Error` expects `text`.
For a generic variant, an explicit type argument or a local annotation
can determine the expected payload type. In a pattern you can write
`Transfer::Progress::{received, ..}` to ignore other fields.

Both the playground and native compiler report missing variants before
the program runs. A guarded arm alone leaves that variant open. For
example, after `Transfer::Error("timeout")` handle other messages with
`Transfer::Error(message)` or finish with `_`.

### Missing combinations

Check related fields together. In this match, a closed door with a missing
key needs its own arm.

```rustv
fn state((bool, bool) door) -> text {
    match door {
        (true, _) { "open" }
        (false, true) { "locked" }
        (false, false) { "no key" }
    }
}
```

Remove the last arm and the compiler points to `match` with
`error[E0004]` and the missing pattern `(false, false)`. A conditional
arm can fail its guard, so it still needs an unconditional alternative.

The same check follows record fields, variants, nested options and results,
integer ranges, text literals and list lengths. The compiler bounds the
work on large matches. The backend checks the remaining cases where it
can see the patterns. For projected lists and captures, add a final `_`
arm if the compiler cannot prove coverage.

## Record updates and unpacking

Given a local named `count`, the shorthand `Sample::{name: "rain", count}`
uses its value for the field of the same name. Shorthand also works in
named enum payloads. To change a few fields of a record, supply the new
values and finish the constructor with `..base`. The base must have the
same record type, including its generic arguments.

```rustv playground id=record-base
struct Sample(text name, int count);

fn main() {
    let count = 2;
    let original = Sample::{name: "rain", count};
    let updated = Sample::{count: 3, ..original};
    let Sample::{name, count: total} = updated;
    print(text_join([name, int_text(total), int_text(original.count)], " "));
}
```

```text
rain 3 2
```

RustV evaluates explicit fields in source order,
then evaluates the base once. The base must be the same record type.
Unpacking reverses the operation. A field name binds its own value,
`count: total` gives it a different local name and a final `..` skips
unlisted fields. Each field and each local name may appear only once.
A plain `let` can unpack a record when the pattern always succeeds.

An imported record uses the same syntax. This example changes one
coordinate and reads the result through a module alias. Swap the fields
in the pattern to see that their names determine the values.

```rustv playground id=move-vector
use lantern as art;

fn main() {
    let start = art.Vec2(12.0, 8.0);
    let end = art.Vec2::{ x: start.x + 10.0, ..start };
    let art.Vec2::{ y, x } = end;
    print(f"Moved from {start.x:.0} to {x:.0} at height {y:.0}");
}
```

```text
Moved from 12 to 22 at height 8
```

### Unpack records in a loop

Put a record pattern in the item
position of a list loop or the value position of a map loop. An underscore
discards an unwanted binding and can be repeated. The other names are
immutable and local to one iteration.

```rustv playground id=loop-fields
struct Sample(text name, int count);

fn main() {
    let samples = [Sample("rain", 3), Sample("snow", 1)];
    for i, Sample::{name, count: total} in samples {
        print(text_join([int_text(i), name, int_text(total)], " "));
    }
}
```

```text
0 rain 3
1 snow 1
```

A plain `for` pattern must match every item. Use `for let` when a
nonmatch should skip the item.

## Select items with for let

Keep the original seat numbers when someone cancels. Change the
`none()` to `some("Kit")` and run the example again.

```rustv playground id=for-let
fn main() {
    let seats = [some("Pip"), none(), some("Rae")];
    for let i, some(guest) in seats {
        print(f"Seat {i + 1} for {guest}");
    }
}
```

```text
Seat 1 for Pip
Seat 3 for Rae
```

The loop evaluates the source once and visits the same snapshot as
`for`. When a pattern fails, execution moves directly to the next
item. Matching names are immutable and visible only inside the body.
With two patterns, both must match. Use `for let key, ok(value) in table`
to read successful entries in key order, or `for let i, 1 in board.cells`
to find the [lit tiles of a grid](api/grid.md#move-between-coordinates-and-list-indices).

Use `if let` inside a regular loop if the other cases need a response.
Use [`seq.filter_map`](api/seq.md) to collect transformed items into
a new list.

## Unpack a list

Give the first and last musicians a solo. The players between them
sing together. Try changing the lineup to `["Ivy"]` or `list<text>()`.

```rustv playground id=list-patterns
use std seq;

fn concert(list<text> names) -> text {
    match names {
        [] { "Open mic" }
        [solo] { f"Solo by {solo}" }
        [first, ..choir, last] {
            let count = list_len(choir);
            f"{first} opens, {count} in the choir, {last} closes"
        }
    }
}

fn main() -> result<unit> {
    let band = ["Ivy", "Jo", "Kit", "Mo", "Rey"];
    print(concert(band));
    for let [a, b] in seq.chunks(band, 2)? {
        print(f"Duet by {a} and {b}");
    }
    ok(())
}
```

```text
Ivy opens, 3 in the choir, Rey closes
Duet by Ivy and Jo
Duet by Kit and Mo
```

`[a, b]` matches exactly two items. [`seq.chunks`](api/seq.md#split-a-trip-into-batches-and-stops)
keeps a short final group. Here `for let` skips it. To include the last
player, use `for group in seq.chunks(band, 2)?` and handle `[solo]`
inside a `match`.

| Pattern | What it accepts |
| --- | --- |
| `[]` | Only an empty list |
| `[_, second]` | Exactly two items, binding the second |
| `[head, ..]` | At least one item, ignoring the rest |
| `[..start, last]` | At least one item, saving everything before the last |
| `[first, ..middle, last]` | At least two items. With two, `middle` is empty |
| `[some(x), ..]` | A list whose first option contains a value |

Use `..` once per list pattern. A named rest such as `..middle` gives you a
list with the same item type. Editing the original later leaves the
match intact. A bare `..` skips those items without copying them.
An underscore skips just one item.

A `match` must handle every length. Removing `[solo]` above would leave
a gap at length one. A pattern such as `[0, ..]` checks a value as well
as a length, so include another arm for lists that start differently.
When in doubt, finish with `_`. You can also use list patterns in
`let … else`, `if let` and `while let`, including inside an option,
an enum payload or a record field.

## Nested patterns

A payload or field can contain another pattern. Use an integer range to
test bounds, a literal for an exact value, `_` to ignore a single value
or an identifier to keep it. Both range bounds must be integer literals
of the same type. The end of `0..100` is excluded and the end of
`0..=100` is included. For signed bounds, write `-2i64..=2i64`.

```rustv
fn label(result<option<int>> reading) -> text {
    return match reading {
        ok(some(0..=100)) { "valid" }
        ok(some(_)) { "out of range" }
        ok(none()) { "missing" }
        err("offline") | err("busy") { "retry" }
        err(message) { message }
    };
}
```

Each arm tests the entire pattern before its guard runs. A failed test
leaves its bindings out of scope. Cover every remaining case, including
the other values of a partially matched variant. Use the same nested
patterns in `if let`, `while let` or a [`let … else` statement](#early-exits-and-literal-matches).
In `let ok(some(n)) = reading else { return; };`, either absence or an
error takes the early exit. [Check a reading](index.html#play/readings)
combines a record update with a range inside `some`.

## Numeric precision

Use [`bit_cast::<T>(value)`](api/core.md#read-the-same-bits-as-another-numeric-type) to read the same bits as another integer or floating-point type of equal width. For example, `bit_cast::<i8>(255u8)` gives `-1i8`. Checked numeric conversion with `to_i8(255u8)` gives `none()`.

Use `f32` for single precision or `f64` for double precision. A decimal
fraction or exponent defaults to `f32`. Either suffix can also follow a
whole decimal number. The compiler rounds the written value directly to
the chosen precision and rejects literals that would overflow it.

| Literal | Type | Value |
| --- | --- | --- |
| `1e3`, `1.0E+3f32`, `1000f32` | `f32` | 1000 |
| `1.25e-2f64` | `f64` | 0.0125 rounded to double precision |
| `0xff64` | `int` | 65380. All four digits belong to the hexadecimal integer. |

Write a decimal exponent with `e` or `E`, an optional sign and at least
one digit. Group digits with single underscores, as in `1_024.125e-0_3`.
Double-precision arithmetic preserves integers through 2⁵³. `math.real`
converts an unsigned RustV integer to double precision, `math.widen`
converts an `f32` and `math.narrow` rounds back to single precision.
`json.real` reads a JSON number into an `option<f64>`.

To store the representation of a value, use `math.bits(x)` for `f32`, `math.bits64(x)` for `f64` or `math.i64_bits(x)` for a signed integer. Read those bits back with `math.from_bits(n)`, `math.from_bits64(n)` and `math.i64_from_bits(n)`. For example, `math.from_bits(0x3f800000)` gives `1.0`. Each uses the low bits of an unsigned `int`. Use `math.swap_bytes16(n)`, `math.swap_bytes32(n)` or `math.swap_bytes64(n)` to reverse the bytes within that width. These calls also work in the browser. NaN payloads can change in floating-point operations.

### Keep a matched value

Write `pattern as name` to keep the value that matched. The name is
available to the guard and body after the pattern succeeds. This works
inside payloads, record fields and lists, and in `let`, `if let`,
`while let` and `for let` patterns.

```rustv playground id=keep-a-match
fn main() {
    let scores = [3, 2, 5];
    match scores {
        [1..=5 as first, ..rest] as all if list_len(rest) >= 2 {
            print(f"Opened with {first} across {list_len(all)} games");
        }
        _ { print("Waiting for scores"); }
    }
    for let 3..=5 as score in scores {
        print(f"Bonus for {score}");
    }
}
```

```text
Opened with 3 across 3 games
Bonus for 3
Bonus for 5
```

Try a first score of 6 to see the fallback arm. The `as` name
doesn't change the values a pattern covers. Each alternative in a
shared arm must bind the same names. The [scorecard example](../examples/pattern_captures.rv)
also keeps the record containing the scores.

## Early exits and literal matches

Use `let … else` to unpack a value when the other case ends the current
path through the function. The failure block must return, break, continue
or otherwise diverge. End the statement with a semicolon. The compiler
evaluates the right side once. New payload names are immutable and become
visible after the statement. Use `match` when you also need the error.

```rustv playground id=count-argument args=3
fn main() -> result<int> {
    let some(first) = list_get(args(), 0) else {
        stderr("usage: count NUMBER");
        return ok(2);
    };
    let count = parse_int(path_text(first)?)?;
    let label = match count {
        0 { "none" }
        1 { "one" }
        _ { "many" }
    };
    print(label);
    return ok(0);
}
```

```text
many
```

The playground supplies `3` as the argument. Change it to `1` to
print `one`. Clear the arguments to see the usage message and exit code 2.

### Match every value of a signed integer

Patterns may use `some`, `none`, `ok`, `err` or a named variant such as
`Message::Line(body)`. Literal matches accept text, signed or unsigned integers, or
booleans. Use `let 1..=100 = count else { return err("invalid count"); };`
to check a bound and exit on failure. In a `match`, use a final `_` arm
for text. For booleans, cover both values or use a wildcard. Integer
matches need a wildcard unless their unconditional ranges and literals
cover every value of the integer type. For example, these three arms
cover the entire signed domain, including both endpoints.

```rustv playground id=signed-domain
fn sign(i64 n) -> text {
    return match n {
        -9223372036854775808i64..0i64 { "negative" }
        0i64 { "zero" }
        1i64..=9223372036854775807i64 { "positive" }
    };
}

fn main() {
    for n in [-1i64, 0i64, 1i64] { print(sign(n)); }
}
```

```text
negative
zero
positive
```

Ranges may overlap if the later arm covers at least one new value.
After `0..5` and `5..10`, a third arm for `1..8` is unreachable.
Repeating an integer in another base still counts as a duplicate.
Statement arms contain statements and expression arms contain one value.

A `main` function returning `result<unit>` or `result<int>` can use `?`.
An `ok` value supplies the ordinary exit status. An `err` prints its
message with an `Error: ` prefix to standard error and exits with status 1.
Spawned tasks are joined before the status is reported.

## Match alternatives and guards

Use `|` between patterns to share a body. Every alternative must bind
the same names to values of compatible types. A following `if` tests
each matching alternative. RustV moves to the next arm only after all
alternatives in this arm have failed.

```rustv
enum Job { Copy(int), Move(int), Done }

fn describe(Job item) -> text {
    return match item {
        Job::Copy(n) | Job::Move(n) if n > 100 { "large" }
        Job::Copy(n) | Job::Move(n) { int_text(n) }
        Job::Done { "finished" }
    };
}

fn main() {
    for job in [Job::Copy(12), Job::Move(100), Job::Move(120), Job::Done] {
        print(describe(job));
    }
}
```

[Run the example](index.html#play/guards). Guarded patterns leave a case
open. Follow them with unconditional coverage. Put `_` in its own arm.
The same rules apply to a statement match and to a match returning a value.

RustV tries alternatives from left to right. When a guard fails, the
next matching alternative gets its own bindings and runs the guard again.
For example, the first alternative below binds `n` to zero. The second
binds it to seven and passes the guard, so the program prints `7`.
A guard with side effects may run more than once. The input expression
runs once.

```rustv playground id=guard-retry
enum Reading { Pair(int, int), Missing }

fn main() {
    let value = match Reading::Pair(0, 7) {
        Reading::Pair(n, _) | Reading::Pair(_, n) if n > 0 { n }
        _ { 0 }
    };
    print(int_text(value));
}
```

```text
7
```

## CSV records

After `use std csv;`, declare a flat record such as `csv struct Item(text label, int count, option<text> note);`. Each field occupies one column. Fields can use `text`, any integer type, `bool`, `f32`, `f64` or an `option` of one of those types. Aliases and generic arguments must resolve to one of those choices. Use [typed CSV](api/csv.md#decode-named-columns) to decode rows by name or position, write the header for an empty table and stream large files. CSV records also work with [typed JSON](api/json.md#decode-a-known-shape).

## Optional JSON fields

Import `std json` to define a JSON record. In a `json struct`, an absent optional field encodes as `null`. Use `json sparse struct` to omit fields whose outer type is `option` and whose value is `none()`. Present values such as `some(false)` and `some(0)` remain visible. The choice applies to each record definition independently.

```rustv
use std json;

json sparse struct Item(text name, option<int> count);

fn main() -> result<unit> {
    let item = Item("Pencil", none());
    print(json.encode_record(item)?);
    return ok(());
}
```

[Try it with a count](index.html#play/sparse). The first output is `{"name":"Pencil"}`. [`json.decode`](api/json.md#decode-a-known-shape) accepts a missing optional field or a JSON null. `json.encode_record` and `json.encode_record_pretty` retain field order. `json.encode_pretty` first builds a JSON value and sorts object keys. See [the standard API](standard.md) for other conversions.

## Migrate JSON and CSV records

Keep the current field name in source and add an `alias` for each older input spelling. Only the current name appears in output. The same rules apply to in-memory and streamed input.

```rustv
use std csv;
use std json;

csv strict struct Reading(
    alias("humidity") int humidity_pct,
    default("field") option<text> site
);

fn main() -> result<unit> {
    let row = csv.decode::<Reading>("humidity\n0\n")?[0];
    print(json.encode_record(row)?);
    ok(())
}
```

This prints `{"humidity_pct":0,"site":"field"}`. Supplying both `humidity` and `humidity_pct` is an error, even for equal values. Use `json strict struct` for nested JSON data or `json sparse strict struct` to omit absent options on output. Strict mode rejects extra names in that record. By default, unrelated fields are ignored.

`default` takes a scalar constant expression, which may use constants in the same module. Its type must match the field or the inner type of an option. It applies only when the key or header column is missing. Constructors still take all their arguments.

| Input for `site` | Value |
| --- | --- |
| Missing key or header column | `some("field")` |
| Explicit JSON `null` or empty CSV cell | `none()` |
| JSON empty string | `some("")` |

An explicit zero or false stays intact. A null or an empty numeric cell still fails for a required number. Headerless CSV keeps its fixed positional width. A short row is an error. For migration failures, look for the JSON field path, CSV header column or the CSV record number and field name. Duplicate keys already lost by parsing a dynamic JSON object cannot be recovered. Use `json.decode` directly to check the original input.

## Read a compiler error

Suppose you are showing a score in a game. Changing the third line of this example to `print(score);` asks `print` to handle an integer directly.

```rustv
fn main() {
    let score = 12;
    print(int_text(score));
}
```

If you save that change in `score.rv`, `rustv1 run score.rv` points to the argument.

```text
score.rv:3:11: error[E0308]: expected `text`, found `int`
  |     print(score);
  |           ^
  = use `int_text(value)` to format a number
```

Read the location as file, line and column, starting at one. Keep `int_text(score)` to display the score. For a missing argument, follow the function location to check its parameters, even when it is in another file.

RustV checks names and type argument counts across all files, including
unused functions. `rustv check` and the language server can report up to
20 independent declaration errors in one pass. The playground highlights the
first. A type name such as `txt` offers a correction to `text` when there
is one closest match.

With valid declarations, the compiler can report up to 64 type conflicts
before it generates host code. For instance, a function declared
`fn size(int n) -> int` still needs an integer in `size(true)` inside
`if false`. This check also runs for `emit-module` and `emit-sync`.
Each generic call gets its own type variables. Supplying an integer and
a string for two parameters of the same type `T` reports a mismatch at
the inconsistent value.

The checker follows standard library calls even through an alias. After
`use std math as numbers;`, the call `numbers.pow(2.0, false)` highlights
`false` and asks for `f32`. In `let mut names = list<_>();` followed by
`push(names, "oak");` the element type becomes `text`. A later
`push(names, 12);` points to `12`. A local declaration takes priority
over a standard function of the same name.

An `if` or `match` expression needs a consistent result across the branches
that produce a value. In `let n: int = if ready { "four" } else { 4 };`
the error points to `"four"`. Without an annotation, the first known result
sets the type for the others. An explicit `return` inside a branch still
uses the return type of the surrounding function or callback.

Destructuring a value preserves the type of each binding. If `rows` is
a `list<(text, int)>`, then `for index, (name, count) in rows` gives
`index` and `count` type `int` and `name` type `text`. In a loop over
a `map<text, int>`, the first binding is a `text` key. The same checks
apply inside comprehension guards and bodies. A map comprehension needs
a pair whose first value matches the key type and whose second matches
the value type.

RustV also checks operator operands and assignments to local variables.
In `let mut count = 1 + 2 * 3;` the type of `count` is `int`. Assigning
`false` to it points to the boolean with `E0308`. An operation such as
`true + false` points to `+` with `E0277` because addition needs numbers
or text.

A `break` value must agree with the other exits from its loop. In
`let n: int = loop { break "seven"; };` the checker points to `"seven"`.
A plain `break;` supplies `unit`. The checker also tracks where `?` can
send an error or a missing value. For example, `try option { parse_int("7")? }`
points to `?` because `parse_int` returns a result. Use `try result`
to keep that error, or handle the two outcomes explicitly.

The checker follows list items, byte reads, slices, tuple fields and the
success value of `?`. For example, if `rows` has type `list<(text, int)>`,
`rows[0].1` is an `int`. In `rows[false].1 = "five";` RustV highlights
both `false` and `"five"`. A missing tuple field such as `rows[0].2`
reports `E0609`. List and byte bounds are checked when the program runs.

A field keeps its declared type through a generic call. Given
`struct Row<T>(T entry);` and `fn keep<T>(T value) -> T { value }`,
`keep([Row(7)])[0].entry` is an `int`. Assigning it to a `text` binding
reports `E0308`. The compiler checks fields inside callbacks once
the input type is known.

The host compiler checks the remaining cases, including operations on
imported types and trait implementations.

For a misspelled local such as `socre`, the compiler checks the names in scope. It suggests `score` if that is the only closest match. It can also suggest a module name in an import, an alias or a sequence operation. If you forgot to import a standard module, the diagnostic shows the line to add. The [playground](playground.md#fix-a-spelling-mistake) can apply these edits for you.

If a call returns `result<Sprite>` and the next step needs a `Sprite`, handle the error explicitly or add `?` inside a function that returns a result. For example, `let flag = lantern.rotate_sprite(original, angle, "nearest")?;` passes the sprite on and returns any error to the caller.

`build`, `build-lib`, `run`, `preview` and `web` use the RustV location when the backend can identify a source expression. Generated helpers, host Rust, linker errors, imported Rust and Cargo builds can still show backend locations. For debugging the translation, use `RUSTV_RAW_ERRORS=1 rustv1 build score.rv -o score`. The browser editor has its own evaluator and reports errors while running the lesson.
