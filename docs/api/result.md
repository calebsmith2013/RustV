# Handle success and failure

`result<T>` carries either a value or a text error. Use `result<T, E>` to choose your own error type. Import `std result` for the operations below. A callback runs at most once, only on the branch it handles.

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
