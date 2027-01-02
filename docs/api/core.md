# Use built-in values and collections

These names are available without a standard-module prefix. Most examples need no imports. The interop and SDK path examples explain their extra requirements. Letters such as `T`, `K` and `V` in signatures stand for the value, key or element type you supply. Start with the [language guide](../language.md).

## Take a path from the command line

Program arguments arrive as native paths. Use a default if there is no argument. Send diagnostics to stderr so redirected stdout contains only the chosen name.

```rustv playground
fn main() -> result<unit> {
    let files = args();
    let file = option_unwrap_or(list_first(files), path("notes.txt"));
    if stdout_terminal() { stderr("Selected input"); }
    print(path_text(file)?);
    return ok(());
}
```

```text
notes.txt
```

In the playground, expand **Arguments & standard input**. Enter `"field notes.txt" second.txt` under **Command arguments** and run again. The quotes keep the first path together, so the program prints `field notes.txt`. Remove the quotes and it prints just `field`.

### `args`

Collect the program arguments after the executable name as a list of native paths. The first user argument is at index zero. With no arguments the list is empty.

### `path`

Convert text to a native path without accessing the filesystem. Relative paths remain relative until used by a filesystem operation.

On Linux and in the playground, comparisons use path components. A set or map treats `path("a//./b/")` and `path("a/b")` as the same key. A leading `./` and any `..` components remain significant. Use `text` keys when the exact spelling matters.

### `path_text`

Convert a native path to UTF-8 text. A path with non-Unicode data returns an error. For display with replacement characters use `fs.display`.

### `print`

Write a line of text to standard output, adding a newline. Convert numbers to text first. Use `io.write_text` to omit the newline and observe I/O errors.

### `stderr`

Write one message and a newline to standard error, keeping it separate from normal program output.

### `stdout_terminal`

Check whether standard output is connected to a terminal. This can be false when output is redirected or captured by the playground.

## Bundle assets with a program

Inspect the title and PNG from [Star Ferry](../index.html#play/ferry). The playground opens this example with the project's files attached. For a native build, save the source as `main.rv` beside the downloaded `ferry` folder. See [art and project files](../lantern-assets.md).

```rustv playground assets=ferry
fn main() {
    let title = embed_text("ferry/greeting.txt");
    let picture = embed_bytes("ferry/boat.png");
    print(title);
    if picture[0] == 137 { print("PNG signature starts here"); }
}
```

```text
STAR FERRY
PNG signature starts here
```

### `embed_text`

Read UTF-8 text into the program during compilation. Use a quoted literal path relative to the declaring source file. Desktop builds require regular asset files and directories; a symbolic link or Windows reparse point in the asset path gives a build error. Invalid UTF-8 and missing files also give build errors.

### `embed_bytes`

Include a regular file as immutable bytes. Desktop builds reject symbolic links and Windows reparse points in its asset path. The compiler tracks changes to the file when reusing builds. In the playground attach the data under **Files** before running.

## Store one recursive child

A `box<T>` keeps its contents in a separate allocation. Use it when a [recursive value](../language.md#recursive-data) has a fixed number of child slots. Each link below holds either one boxed successor or the end of the chain.

```rustv
struct Link(text name, option<box<Link>> next);

fn main() {
    let tail = Link("blue", none());
    let head = Link("green", some(box(tail)));
    if let some(child) = head.next {
        let next = unbox(child);
        print(f"{head.name} to {next.name}");
    }
}
```

```text
green to blue
```

For an arbitrary number of children, use `list<T>`. Both forms keep a finite record size. Very deep chains can exhaust the stack during recursive traversal or cleanup. Store nodes in a flat list and use indices when depth is unbounded.

### `box`

Put a value in an immutable box. Copying a box shares its storage. Equality and ordering compare the contents when the inner type supports the operation. JSON uses the representation of the inner value.

### `unbox`

Get the value stored in a box. The runtime takes it out when it owns the last reference and clones it when other references remain. Changing a returned list or record leaves the boxed value intact.

## Handle absence separately from failure

An option models a value that may be missing. A result carries either a value or an error. Use `?` when an enclosing function should return the first failure to its caller.

```rustv playground
fn label(int n) -> option<text> {
    if n == 0 { return none(); }
    return some(int_text(n));
}

fn positive(int n) -> result<int> {
    if n == 0 { return err("expected a positive value"); }
    return ok(n);
}

fn main() -> result<unit> {
    print(option_unwrap_or(label(0), "empty"));
    let chosen = bool_then_some(true, 9);
    let count = option_ok_or(chosen, "nothing selected")?;
    print(int_text(positive(count)?));
    return ok(());
}
```

```text
empty
9
```

Change `bool_then_some(true, 9)` to `bool_then_some(false, 9)`. The second lookup now fails with `nothing selected`. See [Choosing a fallback](../standard.md#choosing-a-fallback) to handle a missing setting and an invalid one separately.

### `some`

Wrap a value as the present case of an option. `some(0)` and `some("")` both carry a value and can be extracted with `if let some(value)`.

### `none`

Construct an empty option. Supply an `option<T>` annotation or surrounding return type when there is no value from which to infer `T`.

### `ok`

Construct a successful result containing the supplied value. Use `ok(())` to signal successful completion in a function returning `result<unit>`.

### `err`

Construct a failed result with an error of the declared type. In `result<T>` the default error type is `text`. An explicit `result<T,E>` accepts an error of type `E`.

### `bool_then_some`

Return `some(value)` when the condition is true and `none()` otherwise. The value argument is evaluated before the call even if the condition is false.

### `option_unwrap_or`

Return the value inside a present option, falling back to the supplied default on absence. The default is evaluated before the call. Use [`option.unwrap_or_else`](option.md#choose-a-name-only-when-needed) to compute it only when the option is empty.

### `option_ok_or`

Turn a present option into a successful result, or use the given error for a missing value. This allows a following `?` to propagate absence as a failure. Use [`result.map_err`](result.md#label-a-bad-input) to add context before propagating a failure.

## Check for a value or an error

Use a predicate when you only need the variant. The original option or
result remains available for a later read. Use `if let` to bind its payload.

```rustv playground
fn main() {
    let mut names = ["frame.wav"];
    let item = list_pop(names);
    let missing = list_pop(names);
    if is_some(item) && is_none(missing) { print("one file"); }
    let first: result<text, int> = ok("loaded");
    let second: result<text, int> = err(404);
    if is_ok(first) && is_err(second) {
        if let err(code) = second { print(int_text(code)); }
    }
}
```

```text
one file
404
```

### `is_some`

Test whether an option contains a value. A zero, an empty string or a false boolean still counts as a value.

### `is_none`

Test whether an option has no value. A function argument such as `is_none(list_pop(names))` evaluates the pop exactly once.

### `is_ok`

Test whether a result succeeded. This also works with `result<unit>` and results that declare a custom error type.

### `is_err`

Test whether a result contains an error. Checking the result leaves error handling to the caller.

## Convert signed and unsigned numbers

Use `int` for unsigned 64-bit values and `i64` for signed measurements. Check conversions when a sign or high bit may be lost. The two parsers return errors you can propagate with `?`.

```rustv playground
fn main() -> result<unit> {
    let count = parse_int("42")?;
    let delta = parse_i64("-7")?;
    let signed = option_ok_or(to_i64(count), "too large")?;
    let total = option_ok_or(to_int(signed + delta), "negative")?;
    print(i64_text(delta));
    print(int_text(total));  // 35
    return ok(());
}
```

```text
-7
35
```

### `parse_int`

Parse a decimal unsigned 64-bit integer from text. A leading plus is accepted. Negative values, whitespace, non-decimal digits and overflow yield errors.

### `parse_i64`

Parse a signed decimal integer with an optional sign. Invalid digits, whitespace and values outside the signed 64-bit range return errors.

### `to_i64`

Convert any integer to `i64`. A value above 2⁶³−1 yields `none()`.

### `to_int`

Convert any integer to an unsigned `int`. Negative inputs yield `none()`, and zero yields `some(0)`.

### `i64_text`

Format a signed integer in decimal, including the minus sign for negative values. The resulting text has no type suffix.

### `int_text`

Format an unsigned integer in decimal with no padding. Use `text.radix` when you need another base.

## Convert fixed-width integers

Use checked conversion when a field has a smaller range than its input.
Each function accepts any [integer width](../language.md#fixed-width-integers).
The result is `some(value)` when the value fits and `none()` otherwise.

```rustv playground
fn main() -> result<unit> {
    let code = option_ok_or(to_u8(255), "invalid code")?;
    let mask = option_ok_or(to_u16(code), "invalid mask")?;
    let count = option_ok_or(to_u32(mask), "invalid count")?;
    let delta = option_ok_or(to_i8(-1i32), "invalid delta")?;
    let offset = option_ok_or(to_i16(delta), "invalid offset")?;
    let total = option_ok_or(to_i32(count), "invalid total")?;
    print(f"{code:#x} {offset} {total} {is_none(to_u8(256))}");
    ok(())
}
```

```text
0xff -1 255 true
```

### `to_u8`

Convert to `u8` in the range 0 through 255.

### `to_u16`

Convert to `u16` in the range 0 through 65,535.

### `to_u32`

Convert to `u32` in the range 0 through 4,294,967,295.

### `to_i8`

Convert to `i8` in the range −128 through 127.

### `to_i16`

Convert to `i16` in the range −32,768 through 32,767.

### `to_i32`

Convert to `i32` in the range −2,147,483,648 through 2,147,483,647.

## Read the same bits as another numeric type

Build a single-precision negative zero from its sign bit. Reading the bits back
distinguishes it from positive zero even though the two compare equal.

```rustv playground
fn main() {
    let negative_zero = bit_cast::<f32>(0x80000000u32);
    let sign = bit_cast::<u32>(negative_zero);
    if sign == 0x80000000u32 { print("sign bit set"); }
}
```

```text
sign bit set
```

### `bit_cast`

Write `bit_cast::<T>(value)` with a concrete destination. The argument is evaluated once. Both types must belong to the same row.

| Bits | Types |
| --- | --- |
| 8 | `i8`, `u8` |
| 16 | `i16`, `u16` |
| 32 | `i32`, `u32`, `f32` |
| 64 | `int`, `i64`, `f64` |

This preserves the sign bit, signed zero and the payload bits of a NaN. Floating-point arithmetic may change a NaN payload. Use `to_u32` for a checked integer conversion and `math.from_int` to round an unsigned integer to a floating-point number.

## Limit a floating-point value

Clamp a nonnegative input before taking a square root. Single-precision results may show additional decimal digits when printed. Use `text.fixed` for a chosen number of places.

```rustv playground
fn main() {
    let sample = clamp(16.0, 0.0, 9.0);
    print(f32_text(sqrt(sample))); // 3.0
}
```

```text
3.0
```

### `clamp`

Restrict a single-precision number to the inclusive interval between `lower` and `upper`. Reversed bounds or a NaN bound panic. A NaN input stays NaN.

### `sqrt`

Return the square root of a single-precision value. Negative nonzero inputs produce NaN. Use `math.sqrt64` for doubles.

### `f32_text`

Format the single-precision value after widening it to double precision. An integral float can include a decimal point, and rounding in the original value can become visible.

## Build a line of text

Choose a literal split when empty fields matter and a word split when whitespace separates items. Appending and clearing update a mutable buffer. A copy taken earlier retains its original contents.

```rustv playground
fn main() {
    let fields = text_split("one,,three", ",");
    let words = text_words("  red   blue ");
    let mut out = text_join(fields, "|");
    text_append(out, " ");
    text_append(out, text_join(words, "-"));
    if text_contains(out, "||") { print(text_replace(out, "||", "|two|")); }
    text_clear(out);
    text_append(out, "next line");
    if text_push_codepoint(out, 0x21) { print(out); }
}
```

```text
one|two|three red-blue
next line!
```

### `text_split`

Split on every non-overlapping occurrence of the exact separator and collect all fields. Empty fields at either end and between adjacent separators are retained.

### `text_words`

Collect nonempty words separated by Unicode whitespace. Leading, trailing and repeated whitespace produce no empty items.

### `text_join`

Combine text elements in order with the separator between adjacent values. Empty input yields empty text and a single value gets no separator.

### `text_append`

Append a suffix to a mutable text binding or field. It returns `unit`. A suffix can read the previous value of the same binding.

### `text_push_codepoint`

Append one Unicode scalar to a mutable text buffer. A valid scalar returns
`true`. A surrogate or a number above `0x10ffff` returns `false` and leaves
the buffer unchanged. See [iterating over code points](text.md#copy-code-points-into-a-buffer).

### `text_clear`

Remove the contents of a mutable text buffer while retaining capacity for future appends. Earlier copies keep their text.

### `text_contains`

Test for an exact, case-sensitive substring. An empty search string matches every input.

### `text_replace`

Replace all non-overlapping literal matches with the supplied text. No pattern or capture expansion is performed. The original text remains available.

## Quote fields for export

For a single field or record, these built-ins handle common quoting rules. For a document or stream use the [JSON](json.md) and [CSV](csv.md) guides.

```rustv playground
fn main() {
    print(json_string("one\ntwo"));
    print(csv_row(["name", "blue, green", "say \"hello\""]));
}
```

```text
"one\ntwo"
name,"blue, green","say ""hello"""
```

### `json_string`

Encode text as one JSON string literal, including the surrounding quotes. Quotes, backslashes and control characters are escaped.

### `csv_row`

Join fields into one comma-separated record without a trailing newline. Fields containing commas, quotes, CR or LF are quoted, with internal quotes doubled.

## Keep a fixed number of samples

Use an [array](../language.md#fixed-size-arrays) when the number of elements is part of the value's type. Inspect a variable index with `array_get`. Convert to a list when a later step needs to grow the collection.

```rustv playground
fn main() -> result<unit> {
    let mut readings = array[0u16; 3];
    readings[1] = 42u16;
    let count = array_len(readings);
    if array_get(readings, count) != none() { return err("expected end"); }
    let mut history = array_to_list(readings);
    push(history, 81u16);
    print(f"{count} samples, middle {history[1]}, now {list_len(history)}");
    ok(())
}
```

```text
3 samples, middle 42, now 4
```

### `array_len`

Returns the compile-time length as an `int`, including zero for an empty array. For a callback with a particular length, use a function value such as `let count = array_len::<u16, 3>;`.

### `array_get`

Returns `some(value)` for an index below the length and `none()` otherwise. Use this for input that may fall outside the array.

### `array_to_list`

Returns a growable `list<T>` in index order. Editing the list leaves the array unchanged.

## Read and extend a typed list

Start with an explicit element type for an empty list. For uncertain indices use options, including the checked range form. The example collects the first two names without changing the original list.

```rustv playground
fn main() {
    let mut names = list<text>();
    push(names, "Ada");
    list_extend(names, ["Bo", "Cam"]);
    print(int_text(list_len(names)));
    if let some(first) = list_first(names) { print(first); }
    if let some(last) = list_last(names) { print(last); }
    if list_contains(names, "Bo") {
        print(option_unwrap_or(list_get(names, 1), "unknown"));
    }
    if let some(pair) = list_get_range(names, 0, some(2), false) {
        print(text_join(pair, " and "));
    }
}
```

```text
3
Ada
Cam
Bo
Ada and Bo
```

### `list`

Create an empty typed list with `list<T>()`. Replace `T` with the element type, such as `list<text>()`. A nonempty literal like `[1, 2]` infers its type.

### `push`

Add one element at the end of a mutable list. The value must match the element type. The operation returns `unit`.

### `list_extend`

Append every item of a second list in order. Both lists must have the same element type. An empty source makes no change. To [build a new list from pieces](../language.md#build-a-list-from-pieces), use `[..left, ..right]`.

### `list_len`

Count the elements of a list in constant time. For a nonempty list the last index is one less than this length.

### `list_first`

Return the first element inside `some` or `none()` for an empty list. Reading the first element leaves the list intact.

### `list_last`

Return the final element as an option without removing it. An empty list yields `none()`.

### `list_contains`

Test for an equal element, stopping at the first match. Elements must support equality. Empty lists return false.

### `list_get`

Read an element at a zero-based index. An index equal to or beyond the length gives `none()`.

### `list_get_range`

Return an optional sublist using a start and an optional end. Use `none()` with an exclusive end for the remaining items. Invalid bounds and inclusive-end overflow give `none()`. A full-range result shares storage.

## Edit a list by index

Insertion and splitting allow an index equal to the length. Removal and swapping need existing elements. A checked replacement instead returns the old value as an option. Here the prefix ends as `["a"]`.

```rustv playground
fn main() {
    let mut items = ["a", "c", "d"];
    list_insert(items, 1, "b");
    if let some(old) = list_replace(items, 2, "C") { print(old); }
    list_swap(items, 1, 2);
    print(list_remove(items, 1));         // C
    let tail = list_split_off(items, 2);
    print(text_join(tail, ","));          // d
    print(list_swap_remove(items, 1));    // b
    print(text_join(items, ","));
}
```

```text
c
C
d
b
a
```

### `list_insert`

Insert before the supplied index, shifting later elements right. An index equal to the length appends. Larger indices panic.

### `list_replace`

Overwrite the element at a valid index and return the previous value. An invalid index leaves the list unchanged and returns `none()`.

### `list_swap`

Exchange two elements of a mutable list. Both indices must be in bounds even when they are equal, or the call panics.

### `list_remove`

Remove and return the element at the given index, shifting later entries left to preserve order. An out-of-bounds index panics.

### `list_swap_remove`

Remove and return an element by moving the final element into its place. This can change order and takes constant time with unique storage. An invalid index panics.

### `list_split_off`

Keep the prefix in the mutable list and return the tail starting at the given index. Zero moves the whole list and the length gives an empty tail. An index beyond the length panics.

## Sort and shrink a list

Sorting first makes equal values adjacent so that deduplication can keep just one of each. The final list below contains the two largest distinct values in descending order.

```rustv playground
fn main() {
    let mut nums = [2, 1, 2, 3];
    if !list_is_sorted(nums) { list_sort(nums); }
    list_dedup(nums);
    list_reverse(nums);
    list_truncate(nums, 2);
    let mut ordered = nums;
    list_sort_unstable(ordered);
    if let some(n) = list_pop(ordered) { print(int_text(n)); } // 3
    for n in nums { print(int_text(n)); }
}
```

```text
3
3
2
```

### `list_is_sorted`

Check for nondecreasing order. Elements must have a total order. Empty and one-element lists pass.

### `list_sort`

Stably sort a mutable list in ascending order. Equal items retain their relative order. Elements must support a total order.

### `list_sort_unstable`

Sort a mutable list in ascending order, allowing ties to change relative order. The elements must support a total order.

### `list_dedup`

Keep the first item in each consecutive run of equal elements. Without sorting first, `[2,2,1,2]` becomes `[2,1,2]`.

### `list_reverse`

Reverse the order of a mutable list in place. An empty or one-element list stays unchanged.

### `list_truncate`

Shorten a mutable list to at most the requested length. A length of zero clears it, and a larger bound never pads the list.

### `list_pop`

Remove and return the last element. On an empty list return `none()` without changing the list.

## Sort by a key or comparison

Pass a named callback and keep the original list. Choose a key function for a stable ranking with an optional output limit, or supply a strict comparison for a custom order.

```rustv playground
use std text;

fn length(text word) -> int { return text.char_count(word); }
fn later(text a, text b) -> bool { return a > b; }

fn main() {
    let words = ["pear", "fig", "kiwi"];
    print(text_join(sorted_by(words, length, 2), ", ")); // fig, pear
    print(text_join(sorted_with(words, later), ", "));   // pear, kiwi, fig
}
```

```text
fig, pear
pear, kiwi, fig
```

### `sorted_by`

Return a new list in ascending key order, keeping input order for ties. The callback runs once per element in input order. The optional third argument caps the output length, even at zero. The key must satisfy `ord`. Use `sorted_by::<text, int>(words, length, 2)` to state both the item and key types.

### `sorted_with`

Return a stably sorted copy using a two-argument predicate. For example, `sorted_with::<int>(values, |a, b| a > b)` orders integers from largest to smallest. Return true when the first item belongs strictly before the second. Returning false for ties preserves their order.

## Store values in an ordered map

Map keys are unique. Look up a key before changing it, or let `map_set` return the previous value in one operation. A missing key and a present key holding zero are distinct.

```rustv playground
fn main() {
    let mut scores = map<text, int>();
    put(scores, "Ada", 0);
    if let some(old) = map_set(scores, "Ada", 5) { print(int_text(old)); }
    put(scores, "Bo", 7);
    print(int_text(map_len(scores)));
    if map_contains(scores, "Ada") {
        print(int_text(option_unwrap_or(map_get(scores, "Ada"), 0)));
    }
    if let some(final) = map_take(scores, "Bo") { print(int_text(final)); }
    map_clear(scores);
}
```

```text
0
2
5
7
```

### `map`

Create an empty ordered map with `map<K,V>()`. Supply keys with a total order and values of a single type. Key iteration follows ascending order.

### `put`

Insert a key and value or replace the value already stored there. This operation returns `unit`. Use `map_set` to retrieve the previous value.

### `map_set`

Insert or update a key, returning the previous value as an option. A new key yields `none()`, and replacing a present key yields `some(previous)`.

### `map_len`

Return the number of distinct keys in constant time. Replacing a value leaves the length unchanged.

### `map_contains`

Test whether a key is present without copying its value. A key mapped to an empty option is still present.

### `map_get`

Return a copy of the value for an exact key as an option. A missing key yields `none()` without changing the map.

### `map_take`

Remove the entry for a key and return its value. If the key is absent the map stays unchanged and the result is `none()`.

### `map_clear`

Remove all entries from a mutable map. Previously stored copies and existing iteration views retain their entries.

## Traverse a map snapshot

Use the predecessor lookup to find the value at the largest key strictly below a boundary. List snapshots support indexing. Iterable views copy only visited entries and preserve the state from before the map was cleared.

```rustv playground
fn main() {
    let mut stops = map<int, text>();
    put(stops, 20, "hill");
    put(stops, 10, "lake");
    if let some(place) = map_get_before(stops, 20) { print(place); }
    if let some(low) = map_first_key(stops) {
        if let some(high) = map_last_key(stops) { print(f"From {low} to {high}"); }
    }
    let keys = map_keys(stops);
    print(int_text(keys[0]));
    print(text_join(map_values(stops), ", "));
    let numbers = map_iter_keys(stops);
    let names = map_iter_values(stops);
    map_clear(stops);
    for n in numbers { print(int_text(n)); }
    for name in names { print(name); }
}
```

```text
lake
From 10 to 20
10
lake, hill
10
20
lake
hill
```

### `map_get_before`

Return the value at the greatest key strictly less than `end`. An exact match for the boundary is excluded. Without a smaller key the option is empty.

### `map_first_key`

Return the smallest key in map order, or `none()` for an empty map. This avoids collecting a list of keys.

### `map_last_key`

Return the largest key in map order, or `none()` for an empty map.

### `map_keys`

Collect all keys in ascending order as a list. The resulting list keeps its contents after later map changes.

### `map_values`

Collect values in ascending key order. Equal values attached to different keys appear separately.

### `map_iter_keys`

Create a reusable view of the keys in ascending order. Loops traverse a snapshot and only copy visited keys.

### `map_iter_values`

Create a repeatable view of the values in ascending key order. A two-variable loop supplies a zero-based ordinal and the value.

## Track distinct values

An ordered set stores each value once. Inserting the same value twice reports a change only on the first call. Iterate directly or take a sorted list for indexed access.

```rustv playground
fn main() {
    let mut seen = set<text>();
    if set_insert(seen, "pear") { print("first pear"); }
    set_insert(seen, "apple");
    set_insert(seen, "pear");
    print(int_text(set_len(seen)));            // 2
    print(text_join(set_values(seen), ", ")); // apple, pear
    if set_contains(seen, "apple") { set_remove(seen, "apple"); }
    set_clear(seen);
}
```

```text
first pear
2
apple, pear
```

### `set`

Construct an empty ordered set with `set<T>()`. Values must support a total order. Iteration visits distinct elements in ascending order.

### `set_insert`

Insert an element into a mutable set. Return true when it was newly added and false if it was already present.

### `set_remove`

Remove an element from a mutable set. A successful removal returns true. A missing element returns false without changing the set.

### `set_len`

Return the number of distinct elements in a set. Repeated insertions of the same value count once.

### `set_values`

Collect the set into a list of distinct values in ascending order. Later set changes leave the list intact.

### `set_contains`

Test membership using the set's ordering. The empty set returns false for every element.

### `set_clear`

Empty a mutable set while preserving the contents of previously made copies and active iterators.

## Compare two sets

Build sets from two lists of tags. Union, intersection, difference and symmetric difference each return a new set. The inputs are still available for later tests.

```rustv playground
fn main() {
    let a = set_from(["red", "blue", "red"]);
    let b = set_from(["green", "blue"]);
    let both = set_intersection(a, b);
    print(text_join(set_values(set_union(a, b)), ","));  // blue,green,red
    print(text_join(set_values(both), ","));             // blue
    print(text_join(set_values(set_difference(a, b)), ",")); // red
    let changed = set_symmetric_difference(a, b);
    if set_is_subset(both, a) && set_is_disjoint(changed, both) {
        print(text_join(set_values(changed), ",")); // green,red
    }
}
```

```text
blue,green,red
blue
red
green,red
```

### `set_from`

Build an ordered set from a list. Repeated elements collapse to one value regardless of where they occur in the list.

### `set_union`

Return every element present in either set. Elements present on both sides occur once.

### `set_intersection`

Return the elements common to both sets. If either set is empty the result is empty.

### `set_difference`

Return elements of `left` absent from `right`. Swapping the arguments changes which side is retained.

### `set_symmetric_difference`

Return the elements that belong to exactly one of the two sets. Equal sets produce an empty set.

### `set_is_subset`

Check whether every element of the first set occurs in the second. Equal sets pass, and an empty first set always passes.

### `set_is_disjoint`

Return true when two sets have no common elements. This includes comparisons with an empty set.

## Distinguish a missing byte from a zero

The first two indices contain a zero byte and the largest possible byte. The next position is past the end, so reading the three positions prints `0`, `255` and `256`.

```rustv playground
fn main() {
    let bytes = hex"00ff";
    for index in 0..3 { print(int_text(byte_at(bytes, index))); }
}
```

```text
0
255
256
```

### `byte_at`

Read one octet at a zero-based index. Return 256 for an invalid index so the caller can distinguish it from every valid byte. Use `bytes.get` for an option.

## Inspect the UTF-8 bytes of text

The character `é` takes two bytes in UTF-8. Read those bytes and the position immediately past the end without first copying the text into a byte buffer.

```rustv
fn main() {
    let word = "é";
    for i in 0..3 { print(int_text(text_byte_at(word, i))); }
}
```

```text
195
169
256
```

### `text_byte_at`

Read one byte from the UTF-8 representation of text. The index counts bytes
from zero. For example, `text_byte_at("é", 0)` gives `195`, index `1` gives
`169` and index `2` gives `256`. An index outside the text always gives
`256`. Use `text.byte_len` to find the number of bytes.

## Scan UTF-8 bytes

Find a whitespace character without decoding a whole buffer. This example starts with a space, a nonbreaking space and an em space. The next byte is invalid UTF-8.

```rustv playground
fn main() {
    let input = hex"20c2a0e28083ff";
    let mut offset = 0;
    while whitespace_width(input, offset) > 0 {
        offset += whitespace_width(input, offset);
    }
    print(int_text(offset));
    print(int_text(byte_at(input, offset)));
}
```

```text
6
255
```

### `whitespace_width`

Count bytes in the Unicode whitespace scalar beginning at `index`. Return zero for a non-whitespace character, an invalid sequence, a continuation byte or an offset outside the buffer.

## Query disk space on Linux

Inspect the mounts visible to this process and compare available blocks at two paths. Multiply `available` by `unit` for bytes available to an unprivileged caller, using checked arithmetic if the product might overflow. See [system utilities](../system.md).

```rustv
fn main() -> result<unit> {
    let volumes = mounts()?;
    print(int_text(list_len(volumes)));
    let here = space(path("."))?;
    print(int_text(here.available));
    let root = space_with_timeout(path("/"), 1000)?;
    print(int_text(root.unit));
    return ok(());
}
```

### `mounts`

Return the Linux process’s mount table. Records contain `id`, `parent`, `major`, `minor`, `root`, `target`, `source` and `kind`. Reading or parsing failures and unsupported targets yield an error.

### `space`

Query a native path on Linux, macOS or Windows. The result includes byte unit size, total, free and available block counts, plus inode counts on Unix. Unavailable statistics or unsupported platforms return an error. Use [local volumes](volume_metrics.md) to find roots across all three platforms.

### `space_with_timeout`

Request the same filesystem statistics with a millisecond deadline. Zero expires immediately. Timed-out probes may keep running. If eight probes are active the call reports that the workers are busy.

## Locate SDK support files and pause a task

Import `process`, `document`, `desktop` or `lfs` to make `sdk_path()` available. A short delay suspends the current task while others can run. See [the toolchain guide](../toolchain.md) for installation details.

```rustv
use std process;
use std fs;

fn main() {
    print(fs.display(sdk_path()));
    sleep(5);
}
```

### `sdk_path`

Return the native SDK root from `RUSTV_SDK` or the path recorded at build time. This helper is generated for applications using `process`, `document`, `desktop` or `lfs`.

### `sleep`

Suspend the current asynchronous task for a duration in milliseconds. It is also available as `time.sleep`. Synchronous host modules cannot call it.

## Create an RGBA image in memory

Pixels run left to right and then top to bottom. Each packed integer uses `0xRRGGBBAA`. Reading the second pixel of this two-pixel row returns translucent blue.

```rustv playground
use std encoding;

fn main() -> result<unit> {
    let strip = image_from_pixels(2, 1, [0xff0000ff, 0x0000ff80])?;
    let raw = image_bytes(strip);
    let copy = image_rgba(2, 1, raw)?;
    print(int_text(image_width(copy)));
    print(int_text(image_height(copy)));
    print(int_text(image_pixel(copy, 1, 0))); // 65408
    print(encoding.hex(raw));
    return ok(());
}
```

```text
2
1
65408
ff0000ff0000ff80
```

### `image_from_pixels`

Construct an image from one packed `0xRRGGBBAA` integer per pixel. Each value must fit in 32 bits. Dimensions must be 1 through 16384 with at most 67,108,864 pixels. Invalid sizes or counts return an error.

### `image_bytes`

Return raw RGBA bytes in row-major order. Each pixel contributes four bytes, with alpha 255 when the source has no alpha channel.

### `image_rgba`

Construct an image from exactly four bytes per pixel in red, green, blue, alpha order. Empty or oversized dimensions, more than 67,108,864 pixels or a mismatched buffer length produce errors.

### `image_width`

Return the width of an image in pixels. The largest valid horizontal coordinate is one less than this value.

### `image_height`

Return the height of an image in pixels. Use it as the exclusive upper bound when iterating rows.

### `image_pixel`

Read a pixel at zero-based coordinates as `0xRRGGBBAA`. The origin is the upper left. Coordinates outside the dimensions panic.

## Save a byte buffer

Choose **Save swatch.bin** to download three color bytes from the [playground](../playground.md#save-bytes-from-a-program). On desktop, run this in a scratch directory to create or replace the file immediately.

```rustv playground
fn main() {
    write_bytes("swatch.bin", hex"61edd2");
}
```

### `write_bytes`

Replace a file from a byte buffer using a temporary sibling and a rename. Supply a text path with an existing parent. Write failures panic. Use [`io.save_file`](io.md#save-a-file) for recoverable errors or a staged writer for several writes.

In a browser, the player offers the last file as a download. The player discards directories and uses `.bin` for unknown extensions. A download requires a click.

## Convert a PPM file to PNG

Run this example in a scratch directory. It writes a one-pixel PPM file and its PNG equivalent. The file loaders panic on failure, so for input supplied by users prefer a fallible read followed by `decode_png`.

```rustv
fn main() -> result<unit> {
    write_bytes("red.ppm", b"P3\n1 1\n255\n255 0 0\n");
    let red = load_ppm("red.ppm");
    let encoded = encode_png(red);
    let decoded = decode_png(encoded)?;
    write_bytes("red.png", encoded);
    let saved = load_png("red.png");
    if image_bytes(saved) == image_bytes(decoded) { print("same pixels"); }
    return ok(());
}
```

### `load_ppm`

Load a P3 or P6 PPM image with an 8-bit channel maximum of 255. A file error, unsupported format or malformed raster panics.

### `encode_png`

Encode an image into PNG file bytes. Pass them to a writer to save the file. Use `image_bytes` for raw, uncompressed pixels.

### `decode_png`

Decode an in-memory PNG buffer into an image, returning an error for invalid or unsupported data. For additional formats see `raster.decode`.

### `load_png`

Open and decode a PNG from a text path. An unreadable or unsupported file panics. Use `decode_png` on bytes when input can be invalid.

## Read a triangle mesh

Use a known GLB asset named `scene.glb` with a first mesh and primitive. Each index selects a vertex. Check counts before accessing attributes. The [Lantern guide](lantern.md) also shows vector and triangle helpers.

```rustv
fn main() {
    let asset = load_glb("scene.glb");
    let vertices = position_count(asset, 0, 0);
    let indices = index_count(asset, 0, 0);
    print(int_text(vertices));
    if indices > 0 {
        let v = vertex_index(asset, 0, 0, 0);
        print(f32_text(position_axis(asset, 0, 0, v, 0)));
        print(f32_text(vertex_channel(asset, 0, 0, v, 2, 3)));
    }
}
```

### `load_glb`

Load a binary glTF asset from a text path and return a shared model handle. A read or parse failure panics. Mesh and primitive positions for subsequent calls are zero-based.

### `position_count`

Count the vertices in a primitive’s position attribute. Use this bound for vertex lookups. An invalid mesh or primitive index panics.

### `index_count`

Count vertex references in a primitive, using its vertex count when it lacks an explicit index buffer. A triangle list uses three references per triangle.

### `vertex_index`

Map an index-buffer position to the corresponding vertex number. A non-indexed primitive uses the supplied position directly. An index at or past the reference count panics.

### `position_axis`

Read one coordinate of a vertex position. Axis 0 is x, 1 is y and 2 is z. An invalid vertex or axis panics.

### `vertex_channel`

Read a UV or color component. Sets 0 and 1 select UV coordinates with axes 0 and 1. Set 2 uses RGBA axes 0 through 3. Missing UVs default to 0 and missing color channels to 1. Invalid selectors panic.

## Read the base-color texture

Check whether the same GLB primitive has an embedded base-color image before requesting its UV set. Use the UV set chosen by the material when reading a vertex coordinate.

```rustv
fn main() {
    let asset = load_glb("scene.glb");
    if has_base_image(asset, 0, 0) {
        let texture = base_image(asset, 0, 0);
        let channel = base_uv_set(asset, 0, 0);
        print(int_text(image_width(texture)));
        if position_count(asset, 0, 0) > 0 {
            print(f32_text(uv_axis(asset, 0, 0, 0, channel, 0)));
        }
    }
}
```

### `has_base_image`

Check whether a mesh primitive’s material refers to a base-color texture. Call this first to handle primitives with no texture.

### `base_image`

Decode the primitive’s base-color image. An absent texture or a decoding failure panics. Keep the returned image for repeated pixel reads.

### `base_uv_set`

Return the texture coordinate set used by the base-color material. Requesting it on a primitive without a base-color texture panics.

### `uv_axis`

Read one UV coordinate for a vertex. Select set 0 or 1, then axis 0 for U or 1 for V. A missing attribute yields zero. Invalid indices or selectors panic.

## Adapt a Rust library call

Download the project and extract `main.rv`, `Cargo.toml` and `Cargo.lock` together. Build it with a [Cargo-enabled toolchain](../toolchain.md#importing-a-cargo-dependency). The first build may need network access to fetch the locked crates. Running the program prints `example.org`. Parsing the address makes no network request.

The Rust URL parser borrows its input. Copy the returned host into owned text before the parsed address goes out of scope.

```rustv cargo=rust_url
use rust url;

fn host(text input) -> result<text> {
    let address = rust_result(url.Url.parse(borrow(input)))?;
    if let some(name) = address.host_str() { return ok(owned(name)); }
    return err("missing host");
}

fn main() -> result<unit> {
    print(host("https://example.org/data")?);
    return ok(());
}
```

### `borrow`

Produce a shared Rust reference for an immediate argument to an imported Rust call. The compiler checks the lifetime of the referenced value. In signatures `&T` means a Rust reference.

### `owned`

Call Rust’s `to_owned` on a borrowed result, such as converting a borrowed string slice to RustV `text`. The resulting type depends on the value being copied.

### `rust_result`

Convert a Rust result’s displayable error into the default RustV text error, keeping the successful value unchanged. Use `?` after conversion to propagate it.

## Await a Rust future

An ordinary RustV call waits for its result. A Rust function in a precompiled package can return a future. Use `await_rust` to wait for the operation and `?` to propagate errors. This example asks the operating system for an unused [loopback HTTP](local_http.md) port, prints it and closes the listener.

```rustv
use sdk local_http;

fn main() -> result<unit> {
    let site = await_rust(local_http.listen(0))?;
    print(int_text(site.port));
    return await_rust(local_http.shutdown(site));
}
```

### `await_rust`

Wait for the future returned by an imported Rust function and yield its completed value. It requires the async runtime. For a future that resolves to a result, place `?` after the closing parenthesis.

## Replace a byte safely

A successful edit gives you the old byte. Try a value of 256 and compare the row with the saved copy.

```rustv playground
use std encoding;

fn main() {
    let mut row = hex"112233";
    let old = row;
    if let some(value) = byte_replace(row, 1, 255) { print(int_text(value)); }
    print(encoding.hex(old));
    print(encoding.hex(row));
}
```

```text
34
112233
11ff33
```

### `byte_replace`

Write one byte in a mutable buffer and return `some(previous)`. An invalid index or a value outside 0 through 255 leaves the buffer unchanged and returns `none()`. For an index and value known to be valid, use [square brackets](../language.md#edit-an-element).

## Hash equal values

Two equal keys always produce the same code within a process. Two different keys may have the same code, so a hash table also checks equality.

```rustv
hash struct Cell(text sheet, int row);

fn main() -> result<unit> {
    let a = Cell("Prices", 7);
    let b = Cell("Prices", 7);
    if a == b && hash_code(a) == hash_code(b) { print("same key"); }
    ok(())
}
```

```text
same key
```

### `hash_code`

Get a process-local `int` for a value satisfying [the hash bound](../language.md#hashable-keys). Codes can change between runs and across targets. Store the keys themselves when saving data. Use [std hash](hash.md) when a file or a protocol requires a specific digest.
