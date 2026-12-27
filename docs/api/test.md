# Check a RustV program

Import `std test` to check exact results, compare measurements or explain why a condition must hold. In the full or standalone SDK, [run a suite](../toolchain.md#run-tests-and-benchmarks) with `rustv test`. In the playground, choose [**Run tests**](../playground.md#run-project-tests) to run each `test_` function separately, or **Run** to start at `main`.

## Check a score and a timer

Change the expected score from 15 to 20 and run again. The first failing assertion stops this example. Both `rustv test` and **Run tests** show the file, line and column of the failed assertion. Other test functions still run.

```rustv playground
use std test;

fn test_score() {
    let scores = [5, 10];
    test.equal(scores[0] + scores[1], 15);
    test.not_equal(scores[0], scores[1]);
    test.expect(list_len(scores) == 2, "two deliveries");
    test.close(0.1 + 0.2, 0.3, 0.0001);
    test.close64(1.0f64 / 3.0f64, 0.333333f64, 0.000001f64);
}

fn main() {
    test_score();
    print("Score and timer passed");
}
```

```text
Score and timer passed
```

### `test.equal`

Require two values of the same type to be equal. Works with equality-comparable values, including lists.

### `test.not_equal`

Require two comparable values of the same type to differ.

### `test.expect`

Require a true condition. If the condition is false, stop the case with the supplied message.

### `test.close`

Check two `f32` values using an inclusive absolute tolerance. Use a finite, nonnegative tolerance.

### `test.close64`

Check two `f64` values using the same absolute tolerance rule.

## Read a fixture

The example includes the five bytes `hello` without a newline in
`tests/fixtures/greeting.txt`. The native runner looks in the project
directory. The playground reads attached files under the same name.

```rustv playground assets=test-a-sign
use std bytes;
use std test;

fn test_greeting() -> result<unit> {
    let greeting = test.fixture("greeting.txt")?;
    test.equal(greeting, "hello");
    let raw = test.fixture_bytes("greeting.txt")?;
    test.equal(bytes.len(raw), 5);
    return ok(());
}

fn main() -> result<unit> {
    return test_greeting();
}
```

### `test.fixture`

Read a UTF-8 text file under `tests/fixtures/`. Missing files and invalid
text return errors. In the playground, use **Files** to attach a fixture
under that directory. The browser has no access to your local filesystem.

### `test.fixture_bytes`

Read a file under `tests/fixtures/` as bytes. Both fixture functions take a relative path and reject parent components and paths resolving outside the fixture directory.

## Check rows of data

Use a callback that returns a result. A returned error identifies the row. A failed assertion or panic stops the entire test function. Both helpers reject an empty input so a missing dataset cannot pass silently.

```rustv
use std test;

fn main() -> result<unit> {
    test.each([2, 4, 8], |x| {
        if x % 2 == 0 { return ok(()); }
        err(f"expected an even number, got {x}")
    })?;
    let rows = [("zero", (0, 0)), ("positive", (3, 6))];
    test.table(rows, |row| {
        let (input, expected) = row;
        if input * 2 == expected { return ok(()); }
        err(f"unexpected result for {input}")
    })?;
    print("rows passed");
    ok(())
}
```

### `test.each`

Check each value in order. The first returned error includes the zero-based case index.

### `test.table`

Check named rows and report all returned errors with their indices and names. Each row is a pair of a label and one input value. Use tuples or records for several parameters.

## Generate repeatable inputs

In native tests, return the result or propagate it with `?` so the runner sees a failed property. Keep generation and verification deterministic. Use the reported trial as the callback input to rerun a single failure.

```rustv
use std test;
use std random;

fn main() -> result<unit> {
    test.property(42, 128, |trial| {
        let a = random.int_at(trial, 0);
        let b = random.int_at(trial, 1);
        if ((a ^ b) ^ b) != a { return err("xor did not round trip"); }
        ok(())
    })?;
    test.integers(42, 128, 1000, |n| (n * 2) / 2 == n)?;
    print("draws passed");
    ok(())
}
```

### `test.property`

Run a positive number of trials. Trial `i` receives `random.int_at(seed, i)`. The first returned error includes the seed, zero-based index, trial and callback message.

### `test.integers`

Test values from zero up to a positive exclusive limit. Each value comes from `random.below_at(trial, 0, limit)`. On failure, try smaller inputs and report the original and reduced values. The callback should return false for a failing input.

## Reduce a counterexample

Use `test.check` for custom generators or to inspect a failure as data. This example deliberately rejects values at or above 37 and checks that reduction reaches the boundary.

```rustv
use std test;

fn main() -> result<unit> {
    let failure = test.check(42, 10, |trial| trial, test.shrink_int,
        |n| if n < 37 { ok(()) } else { err("out of bounds") })?;
    let some(found) = failure else { return err("expected a counterexample"); };
    let replay = test.Counterexample(found.seed, found.index, found.trial,
        found.original, found.value, found.reason, found.attempts);
    test.equal(replay.value, 37);
    print(f"first rejected value {replay.value}");
    ok(())
}
```

### `test.check`

Generate inputs from trial seeds and return `ok(none())` when all pass. On the first failure, keep the first failing candidate from each reduction, in list order. Stop when no candidate fails or after 4,096 candidate checks. A failing property returns `ok(some(counterexample))`. Handle it explicitly to fail the test. A zero trial count is an error.

### `test.shrink_int`

Suggest nonnegative values smaller than the input. Try zero first, then remove successively smaller amounts down to one. Zero has no candidates. The result of reduction depends on the order and the property. A reduced value need not be the smallest possible failure.

### `test.Counterexample`

Build a [failure record](../api-types.md) from a seed, index, trial, original input, reduced input, final reason and number of candidate checks. To replay the initial failure, pass the trial to the same generator or check the original input directly.

## Control a scheduler clock

Save as `clock.rv` and run `rustv test --virtual-time clock.rv`. The test advances thirty seconds in one step. Use [record and replay](../toolchain.md#control-time-in-tests) to run the same sequence again. Ordinary programs and tests use real time.

```rustv
use std task;
use std test;

fn test_budget() -> result<unit> {
    let stop = task.deadline(task.cancellation(), 30000);
    test.event("started")?;
    test.advance(30000)?;
    test.expect(task.is_cancelled(stop), "deadline expired");
    test.event("expired")
}

fn main() {
    print("Run test_budget with rustv test --virtual-time");
}
```

### `test.advance`

Advance the paused scheduler by a number of milliseconds and yield to other tasks. Use a channel or a group to wait for a specific task to finish. During replay the recorded advance controls time. Outside a virtual test this call returns an error.

### `test.event`

Mark a checkpoint in a virtual test. Use 1 to 80 ASCII letters, digits, dashes, underscores or dots. The trace records the label and elapsed virtual milliseconds. A different label, time or order fails replay. Keep confidential information out of labels.
