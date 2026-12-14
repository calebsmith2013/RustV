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

Wait for a message for at most the requested milliseconds. Timeout and a closed, drained queue both yield `none()`. A later receive can still read future messages.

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

### `task.try_receive`

Take the next message immediately. Returns `ok(none())` if empty or another reader is busy, and an error if the queue is closed and drained.

### `task.close`

Stop accepting new messages and wake waiting readers and writers. Existing messages can still be read. Closing a receiver twice is safe.

### `task.select`

Wait for one message from a list of same-type receivers. A `task.Selected<T>` holds `index` and `value`. Ties have no specified order. Only the selected message is consumed. An empty list or a list of closed, drained queues returns `none()`.

### `task.select_timeout`

Wait up to the given number of milliseconds. An expired wait returns `none()` and leaves pending messages available for the next call.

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

Run a named one-argument function concurrently with at most one outstanding job per executor worker. Results retain input order. A panicking job also fails the map.

### `task.group`

Create an empty group for jobs returning a common type. Submissions determine the result type. Dropping the last handle cancels unfinished jobs.

### `task.submit`

Start a named function on the supplied value and add its pending result to the group. It returns immediately. Limit the number of outstanding jobs in the caller.

### `task.next`

Wait for the next job to finish. Success gives `some(value)` for a completion or `none()` when the group is empty. A failed task join returns an error.

### `task.next_timeout`

Wait up to the requested milliseconds for one completion. After `?`, `none()` means timeout, `some(none())` means an empty group, and `some(some(value))` carries the result. Timeout leaves pending jobs in the group.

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

Create a shared, text-keyed cache with a fixed entry capacity. Specify the value type on the binding if needed. Zero capacity retains no entries.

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

Store the supplied value and increment the revision only if it equals `expected`. A stale revision returns false with the slot unchanged. A successful publication returns true.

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

Return `true` if the token was already cancelled or if cancellation arrives before the timeout in milliseconds. A timeout leaves the token unchanged.
