# Read values on demand

Use `std iter` when you only need a prefix, want to stop at the first match or have an unbounded source. A `for` loop requests one item at a time. A second loop over the same value starts at the same place and can repeat effects such as printing. For functions that work on complete lists, see [seq](seq.md).

Use `iter.Mapper<T, U>` to name a stored `fn(T) -> U` and `iter.Reducer<A, T>` for a stored `fn(A, T) -> A`. For example, a scan that collects `int` values into a `text` summary takes `iter.Reducer<text, int>`. The first argument and the return value both have type `text`. The compiler checks these types even when the callback appears in a pipeline that never runs.

## Take the first few matches

A transform stores a [function value](../language.md#function-values) and captures its inputs at creation. Here the loop stops at the third multiple of four. It never computes the rest of the squares. A second binding gives you the zero-based index and the value.

```rustv
use std iter;

fn main() {
    let numbers = iter.range(1, 1000000);
    let squares = iter.map(numbers, |n| n * n);
    let matches = iter.filter(squares, |n| n % 4 == 0);
    for i, n in iter.take(matches, 3) { print(f"{i} {n}"); }
    let page = iter.collect(iter.take(iter.skip(matches, 3), 2));
    if page == [64, 100] { print("next page"); }
}
```

### `iter.range`

Start at the first integer and stop before the second. An equal or smaller end gives an empty source.

### `iter.map`

Transform each requested item once during a traversal.

### `iter.filter`

Keep asking for items until one passes the predicate or the source ends.

### `iter.take`

Stop after at most the requested number of items. Taking zero never requests an item.

### `iter.skip`

Discard the first few items when the first output is requested. Skipping past the end leaves an empty source.

### `iter.collect`

Read to the end and store the results in order. Bound an infinite source with `iter.take` before collecting.

## Build a source

Use a list, repeat a constant or start from a single value. A lazy source is a snapshot. An edit to the original list leaves the stream unchanged.

```rustv
use std iter as it;

fn main() {
    let mut names = ["June", "Kai", "Lee"];
    let saved = it.from_list(names);
    let rest = it.from_index(names, 1);
    push(names, "Rae");
    let title = it.chain(it.once("Names"), it.empty::<text>());
    for line in it.chain(title, saved) { print(line); }
    for (name, role) in it.zip(rest, it.repeat("guest")) {
        print(f"{name} {role}");
    }
}
```

### `iter.from_list`

Walk a saved list from the start in its original order.

### `iter.from_index`

Start at a zero-based list index. An index at or past the length returns an empty source.

### `iter.once`

Produce one value and stop.

### `iter.empty`

Produce no items. Give a type argument such as `iter.empty::<text>()` when the context leaves the type open.

### `iter.repeat`

Return the same value on every request, without an end.

### `iter.chain`

Read the first source to its end, then continue with the second.

### `iter.zip`

Pair items until either source ends. Each step checks the left side first. If only the right side has ended, the last unpaired left item has already been requested.

## Generate values from state

A step can compute its own successor. Return `none()` to finish. Use `iter.next` when you want to save the remaining work and resume it later.

```rustv
use std iter;

fn step(int balance) -> option<(int, int)> {
    if balance == 0 { return none(); }
    some((balance, balance / 2))
}

fn main() {
    let values = iter.unfold(12, step);
    let marker = iter.Iter(|| some((99, values)));
    if let some((start, later)) = iter.next(marker) {
        print(f"marker {start}");
        for n in later { print(f"{n}"); }
    }
}
```

### `iter.unfold`

Turn a state and a step function into a source. Each successful step returns an output item followed by the state for the next call. The two can have different types.

### `iter.Iter`

Wrap a zero-argument function that returns an optional pair of an item and the next `iter.Iter`. The function can capture values. Stored items and captured state must satisfy `send`.

### `iter.next`

Run one step. The result is `some((item, tail))` or `none()`. Call `iter.next(tail)` to advance again. Calling it on the original stream would repeat the first step.

## Search and stop early

Use a predicate to find a boundary or a single item. An infinite search needs a reachable match or an explicit limit.

```rustv
use std iter as it;

fn main() {
    let window = it.take_while(it.skip_while(it.range(0, 50), |x| x < 4), |x| x < 10);
    if let some(a) = it.first(window) { print(f"first {a}"); }
    if let some(b) = it.nth(window, 2) { print(f"third {b}"); }
    if let some(c) = it.find(window, |x| x > 7) { print(f"found {c}"); }
    if it.all(window, |n| n < 10) && it.any(window, |n| n == 5) { print("inside"); }
}
```

### `iter.skip_while`

Drop a matching prefix. Keep the first item that fails the test and everything after it.

### `iter.take_while`

Keep a matching prefix. The first item that fails the test is requested and discarded.

### `iter.first`

Read the first item as an option. Return `none()` for an empty source.

### `iter.nth`

Read the item at a zero-based offset. Return `none()` if the source ends too soon.

### `iter.find`

Return the first item that passes the predicate, or `none()` if the source ends without a match.

### `iter.all`

Stop at the first failed test. An empty source gives `true`.

### `iter.any`

Stop at the first successful test. An empty source gives `false`.

## Transform and batch items

Use an optional result for a transform that can discard an item. Produce a list when one input can generate several outputs.

```rustv
use std iter as it;

fn positive(int n) -> option<int> {
    if n == 0 { return none(); }
    some(n)
}

fn main() {
    let values = it.filter_map(it.range(0, 4), positive);
    let doubled = it.flat_map(values, |n| [n, n]);
    let batches = it.chunks(doubled, 4);
    for batch in batches { print(f"batch {list_len(batch)}"); }
    if it.collect(it.flatten(batches)) == [1, 1, 2, 2, 3, 3] { print("in order"); }
}
```

### `iter.filter_map`

Apply the transform once per input. Yield only the values inside `some`.

### `iter.flat_map`

Transform each item into a list and read that list before requesting the next input.

### `iter.chunks`

Gather consecutive items in fixed-size lists. Keep the final partial list. A zero size produces no lists and never reads from the source.

### `iter.flatten`

Read each list in turn, skipping empty lists.

## Accumulate results

Use `scan` for intermediate states, `fold` for the final value and `try_fold` to stop on an error. A fold can borrow its callback. A scan keeps the function with the stream.

```rustv
use std iter as it;

fn add(int sum, int item) -> int { sum + item }

fn budget(int sum, int item) -> result<int> {
    if sum + item > 5 { return err("over budget"); }
    ok(sum + item)
}

fn main() {
    let prices = it.from_list([2, 3, 4]);
    for n in it.scan(prices, 0, add) { print(f"{n}"); }
    print(f"{it.count(prices)} items cost {it.fold(prices, 0, add)}");
    if let err(reason) = it.try_fold(prices, 0, budget) { print(reason); }
}
```

### `iter.scan`

Yield the updated state after each input. The initial state alone produces no item.

### `iter.count`

Read to the end and return the number of items.

### `iter.fold`

Combine the state and each item from left to right. An empty source returns the initial state.

### `iter.try_fold`

Stop on the first `err` and return it unchanged. If every step succeeds, return the last state inside `ok`.

## Generate a repeating or evolving sequence

Choose a limit before collecting an infinite source. A traversal of a repeated source starts from its saved state, so its callbacks can run again.

```rustv
use std iter as it;

fn half(int n) -> option<int> {
    if n < 2 { return none(); }
    some(n / 2)
}

fn main() {
    let colors = it.cycle(it.from_list(["red", "blue"]));
    print(text_join(it.collect(it.take(colors, 3)), ", "));
    print(text_join(it.collect(it.repeat_n("go", 2)), " "));
    let powers = it.iterate(1, |n| n * 2);
    for n in it.take(powers, 3) { print(f"{n}"); }
    for n in it.successors(6, half) { print(f"{n}"); }
}
```

### `iter.repeat_n`

Yield the supplied value exactly `amount` times. Zero produces an empty stream.

### `iter.cycle`

Restart the original stream each time it ends. An empty source stays empty. Each pass can repeat effects.

### `iter.iterate`

Yield the initial value, then repeatedly call the function on the previous output. Requesting the first item does not invoke the function.

### `iter.successors`

Yield the initial value, then request a successor at each step. The first `none()` ends the sequence.

## Choose a stopping point

A window into a stream can leave a useful tail. Use `split_at` to save both. Each other operation here returns a lazy stream.

```rustv
use std iter as it;

fn small(int n) -> option<int> {
    if n > 5 { return none(); }
    some(n * 10)
}

fn main() {
    let numbers = it.range(1, 10);
    let (prefix, rest) = it.split_at(numbers, 2);
    print(f"{list_len(prefix)} used");
    let odd = it.step_by(rest, 2);
    for (index, number) in it.enumerate(it.take_until(odd, |n| n == 7)) {
        print(f"{index} = {number}");
    }
    let labels = it.map(it.map_while(rest, small), |n| int_text(n));
    print(text_join(it.collect(it.intersperse(labels, "/")), ""));
}
```

### `iter.split_at`

Read up to `amount` items into a list and return the list and remaining stream. A zero limit returns the original stream without reading from it. A short source leaves an empty tail.

### `iter.step_by`

Keep the first item and then every `stride`th item. A zero stride produces an empty stream without reading. Skipped items are pulled only when the next output is requested.

### `iter.enumerate`

Attach a zero-based index to each item. Enumerate before filtering to retain the original positions, or afterwards to renumber the remaining items.

### `iter.take_until`

Include the first item that satisfies the predicate, then stop. If none match, read to the end.

### `iter.map_while`

Transform each item until the first `none()`. Use `filter_map` when a missing result should skip just one item.

### `iter.intersperse`

Place a separator between consecutive values. Reading a separator also reads and saves the next value. Empty and single-item sources produce no separators.

## Compare neighboring values

Find transitions without reading the input twice. Adjacent duplicates often represent one uninterrupted event. For global uniqueness, collect only the first occurrence of each key.

```rustv
use std iter as it;

fn main() {
    let stream = it.from_list([1, 1, 3, 2, 4, 1]);
    for (a, b) in it.pairwise(it.dedup(stream)) { print(f"{a} to {b}"); }
    let parity = it.dedup_by(stream, |n| n % 2);
    print(f"{it.count(parity)} runs");
    print(f"{it.count(it.windows(stream, 3))} triples");
    let distinct = it.unique_by(stream, |n| n % 2);
    print(f"{list_len(distinct)} groups");
}
```

### `iter.pairwise`

Emit overlapping pairs in order. Each new pair needs one input after the first two. Fewer than two items produce no pairs.

### `iter.windows`

Yield a list for each full window of the given width, advancing one item at a time. Width zero produces no windows and reads no input.

### `iter.dedup`

Keep the first item in each run of equal values. A value can appear again after a different item.

### `iter.dedup_by`

Compute a key once per input and keep the first item each time the key changes. Only the previous key needs to be saved.

### `iter.unique_by`

Collect the first item for each distinct ordered key into a list. The result follows the order in which the keys first appeared. Memory grows with the number of distinct keys.

## Combine streams of different lengths

Choose whether the shorter or longer input determines when to stop. Use `unzip` to separate paired values while preserving their order.

```rustv
use std iter as it;

fn main() {
    let left = it.range(1, 4);
    let right = it.range(7, 9);
    for n in it.zip_with(left, right, |(x, y)| x + y) { print(f"{n}"); }
    let (a, b) = it.unzip(it.zip_longest(left, right));
    if b[2] == none() { print(f"{list_len(a)} rows"); }
    let names = it.interleave(it.from_list(["a", "b"]), it.once("x"));
    print(text_join(it.collect(names), " "));
}
```

### `iter.zip_with`

Read one item from each source, left first, and transform the pair. Stop when either source ends. A left item can be read before the right source reports its end.

### `iter.zip_longest`

Continue while either source has a value. Each pair contains two options, with `none()` on an exhausted side. Never pull that side again.

### `iter.interleave`

Alternate items, starting with the left stream. Finish with the remaining items from the longer one.

### `iter.unzip`

Consume a stream of pairs into two lists. Empty input produces two empty lists.

## Search and summarize a finite stream

Short-circuit when one answer is enough. To compute both extrema or divide values between two groups, walk the source once.

```rustv
use std iter as it;

fn found(int n) -> option<text> {
    if n >= 5 { return some(f"first {n}"); }
    none()
}

fn main() -> result<unit> {
    let values = it.from_list([4, 2, 7, 3]);
    let some(i) = it.position(values, |n| n > 5) else { return err("position"); };
    let some(label) = it.find_map(values, found) else { return err("missing"); };
    if it.contains(values, 2) { print(f"{label} at {i}"); }
    let (low, high) = it.partition(values, |n| n < 4);
    print(f"{list_len(low)} low, {list_len(high)} high");
    print(f"{it.count_if(values, |n| n % 2 == 0)} even");
    let some(end) = it.last(values) else { return err("empty"); };
    let some((a, b)) = it.minmax_by(values, |n| n) else { return err("empty"); };
    print(f"{a} to {b}, last {end}");
    ok(())
}
```

### `iter.position`

Return the zero-based index of the first match or `none()`. Stop as soon as a match is found.

### `iter.find_map`

Return the first `some` result of the callback. Return `none()` when every result is missing.

### `iter.contains`

Test equality with the given value, stopping at the first match.

### `iter.partition`

Return two lists. The first holds matching values, the second holds the rest. Each list keeps the original input order.

### `iter.count_if`

Count matching items through the end of the stream without collecting them.

### `iter.last`

Return the final item or `none()` for an empty source. This consumes the entire stream.

### `iter.minmax_by`

Return the items with the lowest and highest ordered keys, or `none()` for an empty stream. Compute each key once and keep the first item on ties.

## Stop a pipeline at the first error

Each fallible transformation emits successful results and at most one error. The first error ends that stream. Collecting it with `try_collect` gives a single result with the original error type.

```rustv
use std iter as it;

fn check(int n) -> result<int> {
    if n > 3 { return err(f"too large: {n}"); }
    ok(n * 2)
}
fn even(int n) -> result<bool> { ok(n % 2 == 0) }
fn label(int n) -> result<option<text>> {
    if n < 3 { return ok(none()); }
    ok(some(f"row {n}"))
}

fn main() -> result<unit> {
    let values = it.range(1, 6);
    if let err(reason) = it.try_collect(it.try_map(values, check)) { print(reason); }
    let accepted = it.try_collect(it.try_filter(values, even))?;
    print(f"{list_len(accepted)} even");
    let labels = it.try_collect(it.try_filter_map(values, label))?;
    print(text_join(labels, ", "));
    ok(())
}
```

### `iter.try_map`

Apply a fallible transformation lazily. Emit its first `err` once and discard the remaining input.

### `iter.try_filter`

Apply a fallible predicate. Yield the original item inside `ok` when the predicate returns `ok(true)`. An error is emitted once and ends the stream.

### `iter.try_filter_map`

Yield the value from each `ok(some(value))` inside `ok`. Skip `ok(none())` and stop after emitting an error.

### `iter.try_collect`

Collect a stream of results into a successful list, or return the first error without requesting another item. An empty stream returns `ok` with an empty list.

## Visit and reduce items

Use a visitor to perform an action, or keep the source lazy with `inspect`. A reduction uses the first item as its starting value and can report an empty input.

```rustv
use std iter as it;

fn log(int n) { print(f"read {n}"); }
fn show(int n) { print(f"got {n}"); }
fn accept(int n) -> result<unit> {
    if n > 2 { return err("limit"); }
    ok(())
}
fn add(int x, int y) -> result<int> { ok(x + y) }

fn main() -> result<unit> {
    let items = it.range(1, 4);
    it.for_each(it.take(it.inspect(items, log), 1), show);
    if let err(reason) = it.try_for_each(items, accept) { print(reason); }
    if let some(value) = it.reduce(items, |a, b| a * b) { print(f"product {value}"); }
    if let some(total) = it.try_reduce(items, add)? { print(f"sum {total}"); }
    ok(())
}
```

### `iter.inspect`

Call the observer just before yielding each item unchanged. Traversing again repeats those observations.

### `iter.for_each`

Call a visitor for every item in order. It returns unit and can borrow a callback for the duration of the call.

### `iter.try_for_each`

Visit items in order, returning the first error or `ok(())` on completion.

### `iter.reduce`

Combine values from left to right, using the first as the accumulator. Empty input returns `none()`. One item returns that item inside `some` without invoking the callback.

### `iter.try_reduce`

Use a fallible combiner and stop on the first error. Empty input returns `ok(none())`. A completed reduction returns `ok(some(value))`.
