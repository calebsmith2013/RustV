# SDK module tests

[portable.rv](portable.rv) exercises the public module interface on macOS and
Windows with the full SDK. The [module registry](../../../../stdlib/modules/lib.rv)
and [target matrix](../../../../tools/target_matrix.py) describe which calls
are available on each host. Cargo discovers the portable test through the
[bootstrap test entry](../../../../bootstrap/native_test.rs).

The other fixtures need access to their module's private state. The owning
modules include them only in test builds. These checks share the
[task adapters](../../../../stdlib/modules/task/) and complement the
[executor checks](../../../../stdlib/tests/).

| Checks | What they exercise |
| --- | --- |
| [Input blocks](../adapters/input_blocks.rv) and [local input](../adapters/local_input.rv) | Buffer boundaries, partial reads and message framing |
| [Socket readiness](../adapters/socket_ready.rv) | Waker replacement, cancellation, simultaneous interests and hangup |
| [Windows local pipes](../adapters/local_pipe.rv) | Interrupted accepts and reads, UTF-8 boundaries, short writes and disconnects |
| [TCP transfers](tcp_stream.rv) | Independent pending operations and write shutdown |
| [Socket I/O](socket_io.rv) | Vectored operations and transfer progress |
| [Buffers](../tasks/task_buffer.rv) and [cache](../tasks/task_cache.rv) | Task storage, replacement and value lifetimes |
| [Channels](../tasks/task_channels.rv) | Stream producer cancellation on close and final receiver drop |
| [Clock](../tasks/task_clock.rv), [gate](../tasks/task_gate.rv) and [signal](../tasks/task_signal.rv) | Timers, slot handoff and cancellation |
| [Queue](../tasks/task_queue.rv), [set](../tasks/task_set.rv), [group](../tasks/task_jobs.rv) and [worker](../tasks/task_worker.rv) | Job completion, worker identity and shutdown |

Run `make compiler` in the checkout root before the module library tests.
To include the portable target, add `--test portable` after `--lib`.
Run `make check-task-host` separately for the optional host runtime.

```sh
RUSTV_CORE_DIR="$PWD/build" RUSTV_GLOB_RS="$PWD/build/glob.rs" \
    RUSTV_TIME_RS="$PWD/build/time.rs" cargo test --locked --offline \
    --manifest-path stdlib/Cargo.toml --config build/vendor.toml \
    --target-dir build/cargo -p rustv_modules --lib
```
