# Run iterator work on a pool

Use `std parallel` with a native [worker pool](task.md#reuse-a-worker-pool) and a [lazy iterator](iter.md). Each request for more results reads at most one pool-sized batch at a time. Jobs within that batch can finish in any order. The next batch starts on demand. Effects such as writing to a channel can happen out of order.

## Take a prefix

This source can produce more numbers than the caller needs. Creating the pipeline leaves the source untouched. With three workers the first five squares need two batches, so six transforms run. Each batch finishes before its first result becomes available. Closing the pool after collection leaves no workers waiting.

```rustv
use std parallel;
use std task;
use std iter;

fn main() -> result<unit> {
    let pool = task.pool(3)?;
    let source = iter.range(0, 1000000000);
    let squares = parallel.map(pool, source, |n| n * n);
    let first = iter.try_collect(iter.take(squares, 5))?;
    task.close_pool(pool)?;
    print(text_join([for value in first { int_text(value) }], ","));
    ok(())
}
```

```text
0,1,4,9,16
```

### `parallel.map`

Transform a batch in parallel and yield successful values in input order. Results carry errors because a pool can close or a job can fail. Reusing a starting iterator repeats the work. A tail can reuse results already computed in its current batch.

## Transform selected values

Keep even numbers, then label only the multiples of three. Each filter can read several batches before finding a match. Collecting between these steps lets the first error propagate through `?`.

```rustv
use std parallel;
use std task;
use std iter;

fn main() -> result<unit> {
    let pool = task.pool(2)?;
    let even = parallel.filter(pool, iter.range(1, 13), |n| n % 2 == 0);
    let selected = iter.try_collect(even)?;
    let labels = parallel.filter_map(pool, iter.from_list(selected), |n| {
        if n % 3 == 0 { some(f"row {n}") } else { none() }
    });
    print(text_join(iter.try_collect(labels)?, ", "));
    task.close_pool(pool)
}
```

```text
row 6, row 12
```

### `parallel.filter`

Keep each item whose predicate returns true. The relative order of matching values stays unchanged.

### `parallel.filter_map`

Apply a function returning `option<U>` and yield only the values wrapped in `some`.

## Handle a failed batch

If a job fails, the scope cancels the rest of its batch. Earlier batches are complete. The failed batch yields a single error and ends the iterator. When several jobs fail together, the first error observed wins.

```rustv
use std parallel;
use std iter;
use std task;

fn main() -> result<unit> {
    let pool = task.pool(4)?;
    let rows = parallel.try_map(pool, iter.range(0, 100), |n| {
        if n == 6 { return err(f"bad row {n}"); }
        ok(n)
    });
    if let err(message) = iter.try_collect(rows) { print(message); }
    task.close_pool(pool)
}
```

```text
bad row 6
```

### `parallel.try_map`

Use a transform returning `result<U>`. Keep fallible work inside the job when a failure should stop other jobs in its batch.

## Combine adjacent values

For five inputs the first round forms `ab`, `cd` and `e`. The next round forms `abcd` and `e`. Use an associative operation because the order of grouping can affect the result.

```rustv
use std parallel;
use std iter;
use std task;

fn main() -> result<unit> {
    let pool = task.pool(2)?;
    let letters = iter.from_list(["a", "b", "c", "d", "e"]);
    let word = parallel.reduce(pool, letters, |left, right| left + right)?;
    print(option_unwrap_or(word, ""));
    task.close_pool(pool)
}
```

```text
abcde
```

### `parallel.reduce`

Reduce a finite iterator by combining adjacent pairs in parallel, carrying an odd last item unchanged to the next round. Each round stores the intermediate values. An empty iterator returns `ok(none())`.

## Visit every item

Use a synchronized handle to share results with the calling task. Only check for completion after all jobs have returned.

```rustv
use std parallel;
use std iter;
use std task;

fn main() -> result<unit> {
    let pool = task.pool(2)?;
    let done = task.signals();
    parallel.try_for_each(pool, iter.range(1, 6), |n| {
        task.mark(done, int_text(n));
        ok(())
    })?;
    let ready = task.marked(done, "5");
    print(f"{ready}");
    task.close_pool(pool)
}
```

```text
true
```

### `parallel.try_for_each`

Visit one batch at a time without collecting the full stream. An error stops further work. Earlier external effects remain visible.
