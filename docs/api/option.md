# Work with optional values

Use `option<T>` when a value may be absent. The [built-in constructors](core.md#handle-absence-separately-from-failure) are `some(value)` and `none()`. Import `std option` for the operations below. The SDK supports native programs, synchronous hosts and compiled WebAssembly. Examples with a run button also work in the playground.

## Choose a name only when needed

The backup prints a line when it runs. Add another name at the front of the list and see how often the backup runs. A pair of bars with nothing between them introduces a callback with no arguments.

```rustv playground
use std option;

fn guest() -> text {
    print("Making a name");
    return "Guest";
}

fn main() -> result<unit> {
    let names = ["Pip"];
    print(option.unwrap_or_else(list_get(names, 0), guest));
    print(option.unwrap_or_else(list_get(names, 1), || guest()));
    let spare = option.or_else(list_get(names, 2), || list_first(names));
    let n = list_len(names);
    print(option.ok_or_else(spare, || f"No players in {n} seats")?);
    return ok(());
}
```

```text
Pip
Making a name
Guest
Pip
```

### `option.unwrap_or_else`

Return the contained value. On `none()`, call the fallback once and return its value. Use [`option_unwrap_or`](core.md#handle-absence-separately-from-failure) for a default that is already available.

### `option.or_else`

Keep a present option. On `none()`, run another lookup. The second lookup can also return `none()`.

### `option.ok_or_else`

Turn `some(x)` into `ok(x)`. On `none()`, call the failure function and wrap its value in `err`. This lets a result-returning function use `?` after a lookup.

## Check the next stop

Find a destination and its fare. A missing index or an empty seat leaves the destination absent.

```rustv playground
use std option as opt;

fn main() {
    let stops = ["Elm", "Cove"];
    let seat = opt.filter(some(1), |i| i < list_len(stops));
    let stop = opt.and_then(seat, |i| list_get(stops, i));
    let fare = opt.map(seat, |i| i + 2);
    let ticket = opt.zip_with(stop, fare, |name, cost| f"{name} / {cost}");
    print(option_unwrap_or(ticket, "No ticket"));
    print(f"Boarding {opt.is_some_and(fare, |n| n <= 4)}");
    let limit: option<int> = none();
    print(f"Unlimited or enough {opt.is_none_or(limit, |n| n >= 3)}");
}
```

```text
Cove / 3
Boarding true
Unlimited or enough true
```

Change `some(1)` to `some(2)`. The filter drops index 2 because the last stop is at index 1. The ticket and fare are now absent. Compare the two tests on the last two lines to see how they treat a missing value.

### `option.filter`

Keep a present value when the test returns true. A failed test gives `none()`. An absent value skips the test.

### `option.and_then`

Pass a present value to a function returning another option. A missing value skips the call. Use this for a second lookup that depends on the first.

### `option.map`

Turn `some(x)` into `some(transform(x))`. A `none()` passes through. The transformation can change the inner type.

### `option.zip_with`

Combine two present values in left-to-right order. Both input expressions run before the call. If either is absent, the combining function is skipped.

### `option.is_some_and`

Return true when there is a value and it passes the test.

### `option.is_none_or`

Return true for a missing value. Otherwise return the test result. This is useful for an optional limit.

## Read an optional number

An absent measurement is allowed. An invalid measurement should still report an error. Change `"12"` to `"rain"` to try the error path.

```rustv playground
use std option;

fn main() -> result<unit> {
    let rows = [some("12"), none()];
    for i in 0..3 {
        let field = option.flatten(list_get(rows, i));
        let value = option.transpose(option.map(field, parse_int))?;
        print(option_unwrap_or(option.map(value, int_text), "missing"));
    }
    return ok(());
}
```

```text
12
missing
missing
```

### `option.flatten`

Remove one layer from `option<option<T>>`. The inner value survives only if both layers are present.

### `option.transpose`

Move a result outside an option. `none()` becomes `ok(none())`. A present success becomes `ok(some(value))` and a present failure becomes `err(error)`. [`result.transpose`](result.md#collect-the-values-that-exist) reverses this operation.

## Pairs and lists

These operations require every input to be present. They preserve the order and types of the contained values.

```rustv playground
use std option;

fn main() {
    let pair = option.zip(some("size"), some(8));
    let (label, size) = option.unzip(pair);
    let some(name) = label else { return; };
    let some(values) = option.collect([size, some(12)]) else { return; };
    print(f"{name} {values[0]} {values[1]}");
}
```

```text
size 8 12
```

### `option.zip`

Combine `option<A>` and `option<B>` into `option<(A, B)>`. If either input is absent, the result is `none()`. Use `option.zip_with` to apply a function to the two values.

### `option.unzip`

Split `some((a, b))` into `(some(a), some(b))`. An absent pair becomes `(none(), none())`.

### `option.collect`

Turn `list<option<T>>` into `option<list<T>>`. Stop at the first `none()`. An empty input produces a present empty list.

## Use an optional setting

Inspect a setting without replacing it. Use `fold` for two lazy branches or `map_or` when a fixed fallback is already available.

```rustv
use std option;

fn main() {
    let seats = option.inspect(some(4), |n| { print(f"Requested {n}"); });
    let label = option.fold(seats, || "Any table", |n| f"Table for {n}");
    print(label);
    if option.contains(seats, 4) { print("Fits"); }
    print(option.map_or(none::<int>(), "No deposit", |n| f"Deposit {n}"));
}
```

```text
Requested 4
Table for 4
Fits
No deposit
```

### `option.inspect`

Visit a present value once and return the original option. Absence skips the callback.

### `option.fold`

Return the result of the zero-argument callback for absence or the one-argument callback for presence. Both return the same type.

### `option.contains`

Return true when the option contains a value equal to the second argument. Elements need the `eq` bound.

### `option.map_or`

Transform a present value or return the supplied fallback. The fallback expression runs before the call.

## Combine optional sources

Use `xor` when exactly one source must be present, or merge two settings with a function. A triple can keep three related fields together until all are available.

```rustv
use std option;

fn main() {
    let selected = option.xor(none::<text>(), some("tea"));
    let count = option.merge_with(some(2), some(3), |a, b| a + b);
    let order = option.zip3(selected, count, some("hot"));
    let (drink, amount, style) = option.unzip3(order);
    print(option_unwrap_or(drink, "missing"));
    print(int_text(option_unwrap_or(amount, 0)));
    print(option_unwrap_or(style, "missing"));
}
```

```text
tea
5
hot
```

### `option.xor`

Return the only present input. Return `none()` if both or neither are present.

### `option.merge_with`

Return the only present input or combine both in left-to-right order. Two absent inputs produce `none()`.

### `option.zip3`

Return a triple when all three inputs are present. The element types can differ.

### `option.unzip3`

Split a present triple into three options. An absent triple returns three absent values.

## Keep absence separate from a failed check

An optional quantity can be missing, rejected by a rule or malformed. Use fallible callbacks to keep a malformed input visible to the caller.

```rustv
use std option;

fn main() -> result<unit> {
    let count = option.try_map(some("3"), parse_int)?;
    let accepted = option.try_filter(count, |n| ok::<bool>(n > 0))?;
    let cost = option.try_zip_with(accepted, some(7), |n, price| ok::<int>(n * price))?;
    print(int_text(option_unwrap_or(cost, 0)));
    if is_err(option.try_map(some("bad"), parse_int)) { print("Invalid number"); }
    ok(())
}
```

```text
21
Invalid number
```

### `option.try_map`

Transform a present value with a fallible function. Absence produces `ok(none())`. A failed transformation preserves its error type.

### `option.try_filter`

Keep a value when the fallible predicate returns true. A false result produces `ok(none())` and an error passes through unchanged.

### `option.try_zip_with`

Call the fallible combiner only if both inputs are present. Either missing input produces `ok(none())`.

## Locate gaps in a batch

Compact a column for display or keep the original zero-based positions for filling gaps.

```rustv
use std option;

fn main() {
    let column = [none(), some("Ada"), none(), some("Bo")];
    print(option_unwrap_or(option.first_some(column), "Empty"));
    print(text_join(option.compact(column), ", "));
    for (index, name) in option.indexed(column) { print(f"{index} {name}"); }
    for gap in option.missing(column) { print(f"Missing {gap}"); }
}
```

```text
Ada
Ada, Bo
1 Ada
3 Bo
Missing 0
Missing 2
```

### `option.first_some`

Return the first present value, or `none()` when the input is empty or entirely absent.

### `option.compact`

Collect every present payload in its original order.

### `option.indexed`

Return the index and payload of every present entry as a list of pairs.

### `option.missing`

Return the indices of absent entries in ascending order.
