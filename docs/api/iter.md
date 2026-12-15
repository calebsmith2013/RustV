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
