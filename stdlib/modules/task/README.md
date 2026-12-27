# Task runtime

Channel state, shared caches, jobs and worker pools connect
[the RustV task sources](../../../core/task/README.md) to the native SDK.

- [`tasks.rv`](tasks.rv) shares the task modules and [private tests](../../../tests/programs/runtime/tasks/) between the standalone and full builds.
- [`task_blocking.rv`](task_blocking.rv) dispatches blocking operations and wakes their callers.
- [`task_budget.rv`](task_budget.rv) applies the current poll allowance and routes deadlines to its clock.
- [`task_children.rv`](task_children.rv) schedules standalone work, delivers results and cancels unjoined jobs.
- [`task_serial.rv`](task_serial.rv) drives a single application and remembers early wakes.
- [`task_timers.rv`](task_timers.rv) wakes tasks from the real or paused deadline queue.
- [`task_session.rv`](task_session.rv) opens a trace for one test, records events and checks the last replay row.
- [`task_replay.rv`](task_replay.rv) runs local tests on a single queue and advances time when all tasks are parked.
- [`task_clock.rv`](task_clock.rv) polls jobs against cancellation and deadlines.
- [`task_gate.rv`](task_gate.rv) orders lock and permit requests and transfers reservations on cancellation.
- [`task_error.rv`](task_error.rv) returns undelivered payloads to native senders.
- [`task_buffer.rv`](task_buffer.rv) stores pending messages and channel wakeups.
- [`task_signal.rv`](task_signal.rv) wakes cancellation observers.
- [`task_set.rv`](task_set.rv) collects completed jobs.
- [`task_channels.rv`](task_channels.rv) connects channel operations to pending messages and token deadlines.
- [`task_cache.rv`](task_cache.rv) stores cache payloads, signal sets and revisioned slots.
- [`task_jobs.rv`](task_jobs.rv) moves completed values between groups, retries and ordered maps.
- [`task_worker.rv`](task_worker.rv) restores the enclosing worker on return, suspension or panic.
- [`task_pool.rv`](task_pool.rv) holds worker futures and scope guards.

See [the task API](../../../docs/api/task.md) for caller-visible
behavior and [the adapter index](../README.md) for shared build inputs.
