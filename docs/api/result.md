# Handle success and failure

`result<T>` carries either a value or a text error. Use `result<T, E>` to choose your own error type. Import `std result` for the operations below. A branch callback runs only for its matching outcome. Batch operations visit inputs in order.

## Label a bad input

Read a number of players and check the capacity of the table. The second value parses successfully but fails the capacity check.

```rustv playground
use std result;

fn seats(int count) -> result<int> {
    if count > 4 { return err("table is full"); }
    return ok(count);
}

fn main() {
    for entry in ["2", "5"] {
        let checked = result.and_then(parse_int(entry), seats);
        let label = result.map(checked, |n| f"Seats left {4 - n}");
        let report = result.map_err(label, |reason| f"Party of {entry} / {reason}");
        print(result.unwrap_or_else(report, |problem| problem));
    }
}
```

```text
Seats left 2
Party of 5 / table is full
```

### `result.and_then`

Pass a success to a second fallible function. Both calls use the same error type. On failure, skip the second call and preserve the error.

### `result.map`

Transform a success and wrap the value in `ok`. Errors pass through unchanged.

### `result.map_err`

Transform the error in `err(error)`. A success passes through unchanged. Use this to add a filename, row number or other context before applying `?`.

### `result.unwrap_or_else`

Extract a success. On failure, pass the error to a callback that supplies a replacement value.

## Try another source

Keep a numeric error code while making the decision. Recover a missing profile from a backup and convert other failures to text.

```rustv playground
use std result as res;

fn backup(int code) -> result<text> {
    if code == 404 { return ok("Visitor"); }
    return err(f"Profile error {code}");
}

fn main() -> result<unit> {
    let profile: result<text, int> = err(404);
    print(f"Missing {res.is_err_and(profile, |code| code == 404)}");
    let found = res.or_else(profile, backup);
    let ready = res.is_ok_and(found, |name| name != "");
    print(f"Ready {ready}");
    let saved = res.flatten(ok(found));
    print(saved?);
    return ok(());
}
```

```text
Missing true
Ready true
Visitor
```

Replace `err(404)` with `ok("Rae")` in `profile`. The backup function is skipped. The first line changes to `Missing false` and the last line prints `Rae`.

### `result.is_err_and`

Return true for an error that passes the test. A successful result skips the test.

### `result.or_else`

Pass an error to a recovery function that returns another result. The success type stays the same. Recovery can use a different error type.

### `result.is_ok_and`

Return true for a success that passes the test. A failed result skips the test.

### `result.flatten`

Remove one layer from `result<result<T, E>, E>`. Keep the first error from the outside in.

## Collect the values that exist

Separate successes from errors with [`seq.filter_map`](seq.md#parse-readings-and-keep-useful-values). A successful empty row can also be skipped while preserving failures.

```rustv playground
use std result;
use std seq;

fn main() {
    let rows: list<result<option<int>, int>> = [ok(some(6)), ok(none()), err(3)];
    let present = seq.filter_map(rows, result.transpose);
    let scores = seq.filter_map(present, result.ok);
    let problems = seq.filter_map(present, result.err);
    print(f"Score {scores[0]}");
    print(f"Bad row {problems[0]}");
}
```

```text
Score 6
Bad row 3
```

### `result.transpose`

Move an option outside a result. `ok(none())` becomes `none()`. Preserve a present value as `some(ok(value))` and a failure as `some(err(error))`. [`option.transpose`](option.md#read-an-optional-number) moves the result back outside.

### `result.ok`

Keep the success as an option. A failure becomes `none()`, discarding the error.

### `result.err`

Keep the error as an option. A success becomes `none()`, discarding its value.

## Pairs and lists

Choose `result.collect` for the first error or `result.partition` for every error. The error type can be any RustV type shared by the inputs.

```rustv playground
use std result;

fn main() {
    let rows: list<result<int, int>> = [ok(5), err(2), ok(7), err(4)];
    let pair = result.zip(rows[0], rows[2]);
    if let ok((x, y)) = pair { print(f"{x} and {y}"); }
    let sum = result.zip_with(rows[0], rows[2], |x, y| x + y);
    if let ok(total) = sum { print(f"total {total}"); }
    if let err(line) = result.collect(rows) { print(f"first error {line}"); }
    let (values, errors) = result.partition(rows);
    print(f"{values[1]} and errors on {errors[0]}, {errors[1]}");
}
```

```text
5 and 7
total 12
first error 2
7 and errors on 2, 4
```

### `result.zip`

Combine `result<A, E>` and `result<B, E>` into `result<(A, B), E>`. When both fail, keep the left error. Both input expressions run before the call.

### `result.zip_with`

Call the combining function once when both inputs succeed. Return its value in `ok`. On failure, skip the callback and preserve the first error from left to right.

### `result.collect`

Turn `list<result<T, E>>` into `result<list<T>, E>`, preserving order. Return the first error or a successful list, including for an empty input. Use [`seq.try_map`](seq.md) to stop producing new results after a failure.

### `result.partition`

Return `(list<T>, list<E>)` with every success in the first list and every error in the second. Each list preserves the relative order of its inputs.

## Inspect either branch

Log a value or failure without changing it. Use `fold` to produce the same output type on both branches, or `map_both` to change both payload types and keep the result.

```rustv
use std result;

fn main() {
    let price = result.inspect(ok::<int>(7), |n| { print(f"Price {n}"); });
    let issue = result.inspect_err(err::<int>("missing"), |reason| { print(reason); });
    if result.contains(price, 7) && result.contains_err(issue, "missing") {
        print(result.fold(price, |n| f"Total {2*n}", |reason| reason));
    }
    let display = result.map_both(issue, |n| f"{n}", |reason| 404);
    print(result.map_or(display, "Unavailable", |s| s));
}
```

```text
Price 7
missing
Total 14
Unavailable
```

### `result.inspect`

Run a callback on success and return the original result.

### `result.inspect_err`

Run a callback on failure and return the original result.

### `result.contains`

Test the success payload for equality with the expected value. An error returns false.

### `result.contains_err`

Test the error payload for equality with the expected error. Success returns false.

### `result.fold`

Call the matching callback and return its value. Both branches produce the same type.

### `result.map_both`

Transform a success with the first callback or a failure with the second. The new value and error types can differ.

### `result.map_or`

Transform a success or return the fallback on failure. The fallback is evaluated before the call.

## Validate related values

Apply a rule to a successful value, then compute a total. A failed input skips the rule, the explanation and any later computation that depends on it.

```rustv
use std result;

fn main() -> result<unit> {
    let count = result.ensure(parse_int("3"), |n| n > 0, |n| f"Invalid count {n}");
    let price = parse_int("8");
    let total = result.try_zip_with(count, price, |n, cost| ok::<int>(n * cost));
    let (units, each, sum) = result.zip3(count, price, total)?;
    print(f"{units} at {each} costs {sum}");
    let (a, b) = result.unzip(err::<(int, text)>("missing pair"));
    if is_err(a) && is_err(b) { print("Both fields failed"); }
    ok(())
}
```

```text
3 at 8 costs 24
Both fields failed
```

### `result.ensure`

Keep a success that passes a predicate. Call the explanation function with the rejected value only when the predicate returns false. Preserve an incoming failure.

### `result.try_zip_with`

Combine two successes with a fallible callback. The first input error wins. Both argument expressions evaluate before the call.

### `result.zip3`

Return a triple of all three successes or the first error from left to right.

### `result.unzip`

Split a successful pair into two results. A failure gives both results the same error.

## Report every invalid row

Validate every input even after a failure. Keep indices for a report or collect all failures when the row numbers are already part of the messages.

```rustv
use std result;

fn check(int n) -> result<int> {
    if n == 0 { return err("zero"); }
    ok(n * 2)
}

fn main() {
    if let err(problems) = result.validate([0, 4, 0], check) {
        for (i, message) in problems { print(f"Row {i} is {message}"); }
    }
    let rows = [check(0), check(4), check(0)];
    if let err(messages) = result.collect_all(rows) { print(text_join(messages, ", ")); }
    let (valid, invalid) = result.partition_indexed(rows);
    print(f"{list_len(valid)} valid, {list_len(invalid)} invalid");
    if let ok(n) = result.first_ok(rows) { print(int_text(n)); }
}
```

```text
Row 0 is zero
Row 2 is zero
zero, zero
1 valid, 2 invalid
8
```

### `result.validate`

Run a fallible callback on every item. Return all successes if none failed. Otherwise return a list of zero-based index and error pairs in input order.

### `result.collect_all`

Return all successful values or all errors in order. An empty input succeeds with an empty list. Use `result.collect` to stop at the first error.

### `result.partition_indexed`

Return both groups. Each entry keeps its original zero-based index and its success or failure payload.

### `result.first_ok`

Return the earliest success or a list of all errors. An empty input produces an empty error list. The input list is already evaluated.

## Release a resource on either outcome

Use `result.using` to run a body and then release a resource. A failure returned through `?` inside the body still reaches the release callback. Here the channel closes even when the message cannot be parsed.

```rustv
use std result;
use std task;

fn read(task.Channel queue) -> result<int> {
    task.send(queue.sender, "bad")?;
    let raw = option_ok_or(task.receive(queue.receiver), "empty")?;
    let value = parse_int(raw)?;
    ok(value)
}

fn close(task.Channel queue) -> result<unit> {
    task.close(queue.receiver);
    print("Closed");
    ok(())
}

fn main() {
    let outcome = result.using(task.channel(1), read, close);
    if let err(problems) = outcome { print(f"{list_len(problems)} failure"); }
}
```

```text
Closed
1 failure
```

### `result.using`

A failed acquisition returns a one-element error list and skips both callbacks. After successful acquisition the body runs once, followed by release once. Both receive the same handle through RustV value copies. If both fail, the error list contains the body error first. A successful body returns its value only after release succeeds. This covers returned results. A panic, cancellation that drops the task or process termination can prevent release.
