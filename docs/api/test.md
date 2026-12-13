# Check a RustV program

Import `std test` to check exact results, compare measurements or explain why a condition must hold. In a development SDK, [run a suite](../toolchain.md#run-tests-and-benchmarks) with `rustv test`. You can also use the assertions directly in the playground.

## Check a score and a timer

Change the expected score from 15 to 20 and run again. The first failing assertion stops this example.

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

Save the five bytes `hello` without a newline in `tests/fixtures/greeting.txt` in the project directory. The native runner starts each case in that directory's project root.

```rustv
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

Read a UTF-8 text file under `tests/fixtures/`. Report unreadable files and invalid text as errors. Use [embedded text](../embedded.md) for a fixture that also works in a browser.

### `test.fixture_bytes`

Read a file under `tests/fixtures/` as bytes. Both fixture functions take a relative path and reject parent components and paths resolving outside the fixture directory.
