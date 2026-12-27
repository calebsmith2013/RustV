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
| [Buffers](task_buffer.rs) and [cache](task_cache.rs) | Task storage, replacement and value lifetimes |
| [Channels](task_channels.rs) | Stream producer cancellation on close and final receiver drop |
| [Clock](task_clock.rs), [gate](task_gate.rs) and [signal](task_signal.rs) | Timers, slot handoff and cancellation |
| [Queue](task_queue.rs), [set](task_set.rs), [group](task_jobs.rs) and [worker](task_worker.rs) | Job completion, worker identity and shutdown |

See the [task adapters](../../task/) and [runtime tests](../../../tests/)
for the implementation and blocking executor. Run `make compiler` first,
then use the module library target from the checkout root.

```sh
RUSTV_CORE_DIR="$PWD/build" RUSTV_GLOB_RS="$PWD/build/glob.rs" \
    RUSTV_TIME_RS="$PWD/build/time.rs" cargo test --locked --offline \
    --manifest-path stdlib/Cargo.toml --config build/vendor.toml \
    --target-dir build/cargo -p rustv_modules --lib
```
