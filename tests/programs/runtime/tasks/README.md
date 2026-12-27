# Private task tests

The [shared task adapter](../../../../stdlib/modules/task/tasks.rv) includes
these native RustV fixtures only when testing. Compiling the tests inside
their owning modules gives them access to private state.

| Fixtures | Behavior |
| --- | --- |
| [Buffers](task_buffer.rv) and [cache](task_cache.rv) | Storage, replacement and value lifetimes |
| [Channels](task_channels.rv) | Closing streams and dropping the final receiver |
| [Clock](task_clock.rv), [gate](task_gate.rv) and [signal](task_signal.rv) | Timeouts, permit handoff and cancellation |
| [Queue](task_queue.rv), [set](task_set.rv) and [jobs](task_jobs.rv) | Pending work, completion and result ownership |
| [Worker](task_worker.rv) | Worker identity, wakeups and shutdown |

See the [native test guide](../../../../stdlib/modules/tests/unit/README.md)
for the module test command and the [verification guide](../../../../PROJECT-CONTEXT/verification.md)
for replay checks.
