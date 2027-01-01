# Shared runtime for native applications

The optional data kit exports this adapter as `tokio`. RustV programs
normally run on the [standalone scheduler](../runtime/executor.rv).
This host also lets a native caller own the runtime and drive a RustV
future on its own thread or on a worker pool.

The [RustV registry](../../core/runtime/shared_dispatch.rv) holds jobs
even after callers drop their join handles. Only a job number enters
the ready queue. RustV registers each job with its first signal, selects
work for the clock driver and returns cancelled work for cleanup after
unlocking. [Task transitions](../../core/runtime/ready_tasks.rv)
prevent overlapping polls and order cancellation before notification.
[The clock](../../core/runtime/timer_queue.rv) orders equal deadlines by
registration. It shares registration and refresh rules with the task clock.
A pending wait that moves to a different task keeps its place. A paused
current-thread host waits for blocking work before
advancing to its next deadline.

The host implements the SDK's native subset of these APIs.

- [Runtime construction](shared_runtime.rv), handles, task IDs, worker
  counts, current-thread and multi-thread drivers
- [Spawning and joining](shared_task.rv), abort handles, blocking calls,
  yielding and [cooperative poll budgets](shared_budget.rv)
- [Instants, sleep and timeouts](shared_time.rv), including test-only
  paused clocks and manual advances
- [Notifications and reusable barriers](shared_sync.rv) with RustV
  [waiter and permit accounting](../../core/runtime/shared_signals.rv)
- [Bounded duplex streams](shared_io.rv) with [short transfers and
  half-close](../../core/runtime/shared_stream.rv), initialized read
  buffers, integer and floating-point operations in both byte orders
- [Whole-file operations](shared_fs.rv) on blocking workers
- [Entry attributes](../async_macros/README.md), [selection and
  pinning macros](shared_select.rv)

RustV also manages the blocking queue and worker limit. A failed first
worker launch cancels the submission. If a worker already exists it drains
the backlog in submission order. Running and queued calls both keep a
paused clock from advancing automatically.

The [native engine](shared_engine.rv) owns OS threads, futures, locks,
wakers and clock readings. No reactor for native sockets is included.
Use the RustV networking modules in an SDK program. For an external
application using upstream Tokio's network, process, signal or other
interfaces, see [Cargo integration](../../docs/toolchain.md#native-io-buffers).

Run `make check-task-host` and
`python3 tools/contracts.py stdlib.shared_runtime stdlib.shared_dispatch stdlib.shared_signals stdlib.shared_stream --stage 2`.
The [native checks](../../tests/contracts/shared_jobs.rv) exercise
both runtime modes. The [stream checks](../../tests/contracts/shared_io_checks.rv)
include short buffers and losing selection branches.
