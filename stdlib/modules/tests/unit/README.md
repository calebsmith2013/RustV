# Private module checks

These tests use private state in their owning modules. Keep the public
[portable smoke test](../portable.rs) one level above them.

| Checks | What they exercise |
| --- | --- |
| [Input blocks](../../../../tests/programs/runtime/adapters/input_blocks.rv) and [local input](../../../../tests/programs/runtime/adapters/local_input.rv) | Buffer boundaries, partial reads and message framing |
| [Socket readiness](../../../../tests/programs/runtime/adapters/socket_ready.rv) | Waker replacement, cancellation, simultaneous interests and hangup |
| [Windows local pipes](../../../../tests/programs/runtime/adapters/local_pipe.rv) | Interrupted accepts and reads, UTF-8 boundaries, short writes and disconnects |
| [TCP transfers](tcp_stream.rs) | Independent pending operations and write shutdown |
| [Socket I/O](socket_io.rs) | Vectored operations and transfer progress |
| [Buffers](../../../../tests/programs/runtime/tasks/task_buffer.rv) and [cache](../../../../tests/programs/runtime/tasks/task_cache.rv) | Task storage, replacement and value lifetimes |
| [Channels](../../../../tests/programs/runtime/tasks/task_channels.rv) | Stream producer cancellation on close and final receiver drop |
| [Clock](../../../../tests/programs/runtime/tasks/task_clock.rv), [gate](../../../../tests/programs/runtime/tasks/task_gate.rv) and [signal](../../../../tests/programs/runtime/tasks/task_signal.rv) | Timers, slot handoff and cancellation |
| [Queue](../../../../tests/programs/runtime/tasks/task_queue.rv), [set](../../../../tests/programs/runtime/tasks/task_set.rv), [group](../../../../tests/programs/runtime/tasks/task_jobs.rv) and [worker](../../../../tests/programs/runtime/tasks/task_worker.rv) | Job completion, worker identity and shutdown |

See the [task adapters](../../task/) and [runtime tests](../../../tests/)
for the implementation and blocking executor. Run `make compiler` first,
then use the module library target from the checkout root.

```sh
RUSTV_CORE_DIR="$PWD/build" RUSTV_GLOB_RS="$PWD/build/glob.rs" \
    RUSTV_TIME_RS="$PWD/build/time.rs" cargo test --locked --offline \
    --manifest-path stdlib/Cargo.toml --config build/vendor.toml \
    --target-dir build/cargo -p rustv_modules --lib
```
