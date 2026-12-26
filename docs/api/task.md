# Coordinate concurrent work

Use a bounded channel for messages, a group for job results and a shared token to stop waiting. Choose [sequential transforms](seq.md) for callbacks whose order matters.

## Exchange a bounded message

Create a channel with one slot and send a message. Once the first message has been read, the queue is empty. The channel record still owns a sender, so use a timeout for the second receive.

```rustv
use std task;

fn main() -> result<unit> {
    let queue = task.channel(1)?;
    task.send(queue.sender, "ready")?;
    if let some(line) = task.receive(queue.receiver) { print(line); }
    let later = task.receive_timeout(queue.receiver, 10);
    print(option_unwrap_or(later, "no more messages"));
    return ok(());
}
```

### `task.channel`

Create a bounded text queue and return its `sender` and `receiver` handles. Zero capacity and capacities above the runtime limit return errors. Copies share the queue.

### `task.send`

Enqueue a message of the channel's type, waiting for space when the queue is full. Sending to a closed channel returns an error.

### `task.receive`

Wait for the next queued message. After all senders have gone and the queue is empty the result is `none()`. Copies of a receiver compete for messages.

### `task.receive_timeout`

Wait for a message for at most the requested milliseconds. Timeout and a closed, drained queue both yield `none()`. Zero polls once, leaving future messages for the next receive.

## Listen to several queues

Give the queue a message type. Here a scoreboard listens to two teams. `task.select` returns the original zero-based input index and the message together. Closing one input still lets the other team score.

```rustv
use std task;

struct Goal(text player, int points);

fn main() -> result<unit> {
    let home: task.Channel<Goal> = task.channel_of(4)?;
    let away: task.Channel<Goal> = task.channel_of(4)?;
    let teams = ["Comets", "Owls"];
    let feeds = [home.receiver, away.receiver];
    if let some(warmup) = task.try_receive(home.receiver)? { print(warmup.player); }
    task.close(home.receiver);
    if !task.try_send(away.sender, Goal("Amal", 3))? { return err("Scoreboard busy"); }
    task.close(away.receiver);
    while let some(hit) = task.select(feeds) {
        let goal = hit.value;
        print(f"{teams[hit.index]} score {goal.points} through {goal.player}");
    }
    if let some(late) = task.select_timeout(feeds, 20) { print(late.value.player); }
    return ok(());
}
```

### `task.channel_of`

Make a bounded `task.Channel<T>` with a `task.Sender<T>` and a `task.Receiver<T>`. Infer `T` from an annotation or from a later send. Omitting the type argument on a channel handle still means `text`.

### `task.try_send`

Try to enqueue immediately. Returns `ok(true)` on success, `ok(false)` if full or an error if closed.

Blocked senders wait in arrival order. A timed-out send leaves its
message out of the queue. Closing the receiver wakes blocked senders and
keeps messages already queued available to read.

### `task.try_receive`

Take the next message immediately. Returns `ok(none())` if empty or another reader is busy, and an error if the queue is closed and drained.

### `task.close`

Stop accepting new messages and wake waiting readers and writers. Existing messages can still be read. Closing a receiver twice is safe.

### `task.select`

Wait for one message from a list of same-type receivers. A `task.Selected<T>` holds `index` and `value`. Ties have no specified order. Only the selected message is consumed. An empty list or a list of closed, drained queues returns `none()`.

### `task.select_timeout`

Wait up to the given number of milliseconds. Zero checks the inputs once. An expired wait returns `none()` and leaves pending messages available for the next call.

## Stop waiting together

Pass a token to each task that shares a lifetime. Cancellation is cooperative. It wakes operations using that token, including callers that started waiting earlier, and leaves the queues usable.

```rustv
use std task;

fn main() -> result<unit> {
    let inbox = task.channel(1)?;
    let stop = task.cancellation();
    if !task.send_until(inbox.sender, "next round", stop)? { return err("Stopped early"); }
    task.cancel(stop);
    task.wait_cancelled(stop);
    if task.is_cancelled(stop) && task.receive_until(inbox.receiver, stop) == none() {
        print("Round over");
    }
    let restart = task.cancellation();
    if let some(hit) = task.select_until([inbox.receiver], restart) { print(hit.value); }
    return ok(());
}
```

### `task.cancellation`

Create a fresh `task.Cancellation` token. Copies share a single one-way signal.

### `task.cancel`

Signal every waiter. Returns `true` for the first cancellation and `false` for subsequent calls.

### `task.is_cancelled`

Check whether the token has been cancelled without waiting.

### `task.wait_cancelled`

Wait for cancellation or return immediately if it already happened.

### `task.send_until`

Wait for room to send a value or for cancellation. A successful send returns `ok(true)`. Cancellation returns `ok(false)` without enqueuing. A closed channel returns an error.

### `task.receive_until`

Wait for a message or for cancellation. A previously cancelled token takes priority over buffered messages. Cancellation and a closed, drained channel both return `none()`.

### `task.select_until`

Wait for one of several receivers or for cancellation. Cancelling the wait returns `none()` without consuming a message.

## Choose input order or completion order

A parallel map returns results in input order. A group lets the first job to finish be processed immediately. A timed wait adds an outer option. If it expires, keep draining the pending jobs.

```rustv
use std task;

fn double(int n) -> int { return n * 2; }
fn main() -> result<unit> {
    print(int_text(task.cpu_count()));
    let values = task.parallel_map([3, 1], double);
    print(int_text(values[0])); // 6
    let jobs = task.group();
    task.submit(jobs, 3, double);
    task.submit(jobs, 1, double);
    if let some(done) = task.next_timeout(jobs, 50)? {
        if let some(value) = done { print(int_text(value)); }
    }
    while true {
        let some(n) = task.next(jobs)? else { break; };
        print(int_text(n));
    }
    return ok(());
}
```

### `task.cpu_count`

Report the number of logical CPUs available to the process. Use it as an input to a concurrency policy. The executor can have a different number of workers.

### `task.parallel_map`

Run a one-argument function concurrently with at most one outstanding job per executor worker. Results retain input order. A panicking job also fails the map.

### `task.group`

Create an empty group for jobs returning a common type. Submissions determine the result type. Dropping the last handle cancels unfinished jobs.

### `task.submit`

Start a named function, a stored function or a read-only closure on the supplied value. The job owns a snapshot of its captures and shares any channel handles. The call returns immediately. Use `task.map_limit` for a list with a fixed concurrency limit.

### `task.next`

Wait for the next job to finish. Success gives `some(value)` for a completion or `none()` when the group is empty. Cancelled jobs are skipped. A panicking job returns an error.

### `task.next_timeout`

Wait up to the requested milliseconds for one completion. After `?`, `none()` means timeout, `some(none())` means an empty group, and `some(some(value))` carries the result. Zero polls the group once. Timeout leaves pending jobs in the group.

## Remember and consume a signal

Use a text key to signal cancellation between tasks. Marks act like set membership. Repeatedly marking the same key leaves a single pending signal.

```rustv
use std task;

fn main() {
    let pending = task.signals();
    task.mark(pending, "job-7");
    if task.marked(pending, "job-7") { print("cancelling"); }
    if task.take_mark(pending, "job-7") { print("acknowledged"); }
}
```

### `task.signals`

Create an empty, shared set of text keys. Passing the handle to another task lets both tasks observe the same marks.

### `task.mark`

Record a key in the shared set. A second mark for the same key has no additional effect.

### `task.marked`

Check whether a particular key is present, leaving the set unchanged. The result reflects the state at the time of the read.

### `task.take_mark`

Remove a key and return true if it was present. Concurrent callers can consume a given mark only once.

## Cache recent results

Choose a capacity of two. Looking up `a` makes it more recent than `b`, so the next insert evicts `b`. Peeking is useful when inspecting the cache without changing that order.

```rustv
use std task;

fn main() {
    let counts: task.Cache<int> = task.cache(2);
    task.cache_put(counts, "a", 1);
    task.cache_put(counts, "b", 2);
    let recent = task.cache_get(counts, "a");
    task.cache_put(counts, "c", 3);
    print(text_join(task.cache_keys(counts), ",")); // a,c
    if task.cache_peek(counts, "b") == none() { print("evicted"); }
    task.cache_remove(counts, "a");
    task.cache_clear(counts);
}
```

### `task.cache`

Create a shared, text-keyed cache with a fixed entry capacity. Specify the value type on the binding if needed. Zero capacity retains no entries. A lookup updates recency without scanning the other keys. The cache grows on demand and reuses the slots of evicted or removed entries.

### `task.cache_put`

Insert or replace a value and make its key the most recently used. If the capacity is exceeded the least recently used entry is evicted.

### `task.cache_get`

Return a copy of a value inside `some` and mark that key as recently used. A missing key yields `none()`.

### `task.cache_peek`

Read a value as an option without changing eviction order. This is useful for checking membership without extending an entry’s lifetime.

### `task.cache_keys`

Snapshot the keys in order from least recently used to most recently used. A subsequent cache change leaves this list intact.

### `task.cache_remove`

Delete one key and its recency entry. Removing a missing key is a no-op.

### `task.cache_clear`

Remove every entry from the shared cache while retaining its configured capacity. All copies of the handle observe the cleared state.

## Publish a value only if it is still current

Read both the value and revision before preparing an update. If another task publishes first, the old revision fails the check. Read again before deciding whether to retry.

```rustv
use std task;

fn main() {
    let current: task.Slot<text> = task.slot();
    let before = task.slot_read(current);
    if task.slot_publish(current, before.revision, "v1") {
        let after = task.slot_read(current);
        print(option_unwrap_or(after.value, "empty"));
        print(int_text(after.revision)); // 1
    }
}
```

### `task.slot`

Create a shared slot with revision zero and no value. Use a `task.Slot<T>` type annotation to specify what may be published.

### `task.slot_read`

Snapshot a slot’s `revision` and optional `value` together. A subsequent publication leaves the snapshot unchanged.

### `task.slot_publish`

Store the supplied value and increment the revision only if it equals `expected`. A stale revision or a revision already at the largest `int` returns false with the slot unchanged. A successful publication returns true.

## Limit a wait

Give a busy consumer time to catch up. A zero timeout checks immediately. This example allows five milliseconds for the second update.

```rustv
use std task;

fn main() -> result<unit> {
    let events: task.Channel<int> = task.channel_of(1)?;
    let stop = task.cancellation();
    task.send(events.sender, 1)?;
    if !task.send_timeout(events.sender, 2, 5)? { print("Queue full"); }
    task.cancel(stop);
    if task.wait_cancelled_timeout(stop, 100) { print("Stopped"); }
    return ok(());
}
```

### `task.send_timeout`

Wait up to the given number of milliseconds for capacity. Return `true` when queued or `false` on timeout. A timed-out item never appears later. A closed channel returns an error.

### `task.wait_cancelled_timeout`

Return `true` if the token was already cancelled or if cancellation arrives before the timeout in milliseconds. Zero checks the token and its inherited deadlines immediately. A timeout leaves the token unchanged.

## Stop a branch of work

A child token observes its parent. Cancelling a child lets the rest of a request continue. Wrap an operation in `run_until` to stop waiting on cancellation, or `timeout` to give it a time budget.

```rustv
use std task;

fn main() {
    let request = task.cancellation();
    let preview = task.child(request);
    task.cancel(preview);
    if task.run_until(3, preview, |n| n + 1) == none() {
        print("preview stopped");
    }
    let saved = task.timeout(7, 1000, |n| n * 2);
    if let some(value) = saved {
        if !task.is_cancelled(request) { print(f"saved {value}"); }
    }
}
```

### `task.child`

Create a token that observes cancellation of any ancestor. It starts cancelled if its parent is already cancelled. Cancelling this branch leaves its ancestors and siblings alone.

### `task.run_until`

Run the callback on one input and return `some(value)` on completion. Return `none()` on cancellation. An already cancelled token prevents the callback from starting. Dropping the operation requests cancellation of unfinished `spawn` children.

### `task.timeout`

Give the callback a number of milliseconds to return `some(value)`. If time expires, drop the operation and return `none()`. A zero budget polls the callback once. A ready result succeeds immediately. Timeouts take effect when an operation yields. Blocking system calls and earlier side effects can persist.

## Bound parallel work

Limit the number of active jobs while keeping input order in the returned list. An inline job can read local values. The compiler takes a snapshot for each job, so it cannot modify a caller's local variable.

```rustv
use std task;

fn main() -> result<unit> {
    let rate = 3;
    let totals = task.map_limit([5, 2, 8], 2, |n| n * rate)?;
    let invoices = task.try_map(totals, 2, |n| -> result<text> {
        if n == 0 { return err("empty invoice"); }
        ok(f"total {n}")
    })?;
    for invoice in invoices { print(invoice); }
    ok(())
}
```

### `task.map_limit`

Run up to `limit` jobs at once. Each completion frees a slot even when an earlier job is still running. Results follow input order. Zero capacity or a job panic returns an error.

### `task.try_map`

Map a callback that returns `result<U>`. A failure stops further submissions, cancels outstanding jobs and returns the first observed error after those jobs stop. Successful values retain input order.

## Reuse a worker pool

A pool keeps worker tasks alive across scopes. The jobs in a scope can run concurrently. Results come back in the order you submitted them. Use [parallel iterators](parallel.md) when you want to request work in small batches.

```rustv
use std task;

fn main() -> result<unit> {
    let pool = task.pool(2)?;
    let size = task.pool_size(pool);
    for start in [1, 4] {
        let squares = task.scope(pool, |jobs| {
            for n in start..start + 3 {
                task.fork(jobs, n, |x| {
                    if !is_some(task.worker_index(pool)) { return err("missing worker"); }
                    ok(x * x)
                })?;
            }
            ok(())
        })?;
        let values = text_join([for square in squares { int_text(square) }], " ");
        print(f"{size} workers, squares {values}");
    }
    task.close_pool(pool)
}
```

```text
2 workers, squares 1 4 9
2 workers, squares 16 25 36
```

### `task.pool`

Create 1 through 4,096 persistent workers on the native scheduler. Each worker runs one child at a time. At most one more job per worker can wait in the queue. The scheduler and available CPU cores determine how many jobs run simultaneously.

### `task.pool_size`

Return the configured worker count. Copies of a pool share workers and the queue.

### `task.scope`

Run the body with a new `task.Scope<T>` and collect the successful values of its children. The body returns `result<unit>`. Declare the result type with `task.scope::<int>` when an empty scope has no jobs to infer it from.

An error in the body or a child cancels the remaining work in the scope and waits for the children to stop before returning the first error observed. A child failure can interrupt a suspended body. Dropping the caller signals cancellation too. Cancellation takes effect at suspension points. Already performed writes and running blocking operations can still be visible.

### `task.fork`

Submit one value and a job returning `result<T>`. A full queue suspends submission. Use an owned function, a named function or a closure that captures a snapshot. After the body returns, further submissions through any copy of the scope fail.

### `task.worker_index`

Return the current worker's zero-based index within this pool, or `none()` outside it. A job cannot submit to its own pool, start another scope on it or close it. These calls return an error so a pool cannot wait on itself.

### `task.close_pool`

Stop accepting jobs through all copies, drain accepted work and wait for worker exit. Closing again is harmless. Use separate pools for independent limits.

## Finish or cancel a group

Use a group to submit jobs individually and collect them in completion order. Finish submitting before gathering when you need to include all jobs. A group may be reused after draining.

```rustv
use std task;

fn main() -> result<unit> {
    let jobs: task.Group<int> = task.group();
    let stop = task.cancellation();
    task.submit(jobs, 1, |n| { task.wait_cancelled(stop); n });
    print(f"pending {task.pending(jobs)}");
    task.cancel_group(jobs);
    print(f"completed {list_len(task.gather(jobs)?)}");
    let reads: task.Group<result<int>> = task.group();
    task.submit(reads, 5, |n| -> result<int> { ok(n * 4) });
    let values = task.try_gather(reads)?;
    print(f"read {values[0]}");
    ok(())
}
```

### `task.pending`

Count submitted jobs that have yet to be collected. This includes completed results and cancelled jobs awaiting removal.

### `task.cancel_group`

Request cancellation of all unfinished jobs currently in the group. Already completed values remain available. Use `task.gather` to wait for shutdown and recover those values.

### `task.gather`

Drain the group until it is empty, skipping cancelled jobs. A panic causes an error as with `task.next`.

### `task.try_gather`

Drain jobs returning `result<T>`. A failure cancels and drains remaining jobs before returning the first observed error. Stop submitting new jobs before calling this function.

## Retry temporary failures

A retry callback receives an attempt number starting at one. It can update a local counter because attempts run one at a time. Only retry operations that are safe to repeat.

```rustv
use std task;

fn main() -> result<unit> {
    let mut calls = 0;
    let response = task.retry(3, 1, 10, |attempt| -> result<text> {
        calls += 1;
        if attempt == 1 { return err("busy"); }
        ok("ready")
    })?;
    print(f"{response} after {calls}");
    let stop = task.cancellation();
    task.cancel(stop);
    let later = task.retry_until(stop, 3, 100, 500, |n| -> result<int> { ok(n) })?;
    if later == none() { print("skipped"); }
    ok(())
}
```

### `task.retry`

Try at most `attempts` times. Start immediately, then wait `delay_ms` milliseconds before retrying and double each subsequent delay. Cap every delay at `maximum_ms`. Zero delay yields to other tasks. Return the first success or the last error. At least one attempt is required.

### `task.retry_until`

Use the same retry policy with a cancellation token. Cancellation during an attempt or a delay returns `ok(none())`. Success returns `ok(some(value))`. An already cancelled token prevents any attempt.

## Wait for readings or configuration

Pass the same deadline through the queue and a job group. A reading is already available here. A late device can use the shorter local timer without cancelling the request.

```rustv
use std task;

fn main() -> result<unit> {
    let request = task.deadline(task.cancellation(), 30000);
    let sensor: task.Channel<int> = task.channel_of(1)?;
    let config = task.channel(1)?;
    task.send(sensor.sender, 34)?;
    let event = task.select_pair(sensor.receiver, config.receiver, request, 1000);
    if let some(value) = event.left {
        let jobs: task.Group<int> = task.group();
        task.submit(jobs, value, |reading| reading * 2);
        if let some(next) = task.next_until(jobs, request)? {
            if let some(total) = next { print(f"Twice the reading is {total}"); }
        }
    }
    if let some(setting) = event.right { print(setting); }
    if event.cancelled { print("Request ended"); }
    if event.timed_out { print("No reading yet"); }
    if event.closed { print("Both inputs ended"); }
    ok(())
}
```

```text
Twice the reading is 68
```

### `task.deadline`

Create a child cancellation token with a budget in milliseconds starting now. Copies and descendants share the same expiration. An earlier parent deadline wins. Zero expires immediately. Explicit cancellation of the parent also wakes the child. Use [one token for the request](../toolchain.md#cancellation-and-cleanup), including retries and staged output.

### `task.select_pair`

Wait for one of two potentially different message types. At each poll a cancelled or expired token wins first, then the timer, then a message. A zero timer always beats a ready message. The first queue poll starts on the left. Subsequent waits sharing that left receiver alternate the first poll, so a continuously ready left queue cannot starve the right in a single consumer loop. Concurrent consumers share this rotation. A closed input still yields buffered values. After draining one side, keep waiting on the other. Both drained and closed sets `closed`. Only the winning message leaves its queue. A timer or cancellation consumes neither.

### `task.next_until`

Wait for one group result. On cancellation return `ok(none())` and leave jobs and their results in the group. A completed group yields `ok(some(none()))`. A value yields `ok(some(some(value)))`. Give each job the same token for cooperative shutdown, or use `task.cancel_group` and then `task.gather`.
