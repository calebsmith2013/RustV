# Runtime checks

[serial.rs](serial.rs) exercises nested standalone calls, panics, private
wake signals and repeated notifications in the [single-future driver](../../modules/task/task_serial.rv).

[children.rs](children.rs) drops a suspended join and checks that the
active child and the unvisited tail release their captures. It also
checks a panicking child with a later sibling, cancellation during a poll,
late wakeups and nested joins with no enclosing host runtime. The [join policy](../../../core/runtime/child_jobs.rv)
runs through the [native guards](../../modules/task/task_children.rv).

[blocking.rs](blocking.rs) exercises submission order, wake registration,
worker panics, cancelled launches, reuse of idle threads and draining the
last owner's queue. Follow the
[executor](../../executor.rs) into the [RustV worker](../../modules/task/task_blocking.rv)
and its [queue policy](../../../core/runtime/blocking_jobs.rv).

From the checkout root, run `make compiler` before the focused checks.

```sh
RUSTV_CORE_DIR="$PWD/build" RUSTV_GLOB_RS="$PWD/build/glob.rs" \
    RUSTV_TIME_RS="$PWD/build/time.rs" cargo test --locked --offline \
    --manifest-path stdlib/Cargo.toml --config build/vendor.toml \
    --target-dir build/cargo -p rustv_std --lib
```

[timers.rs](timers.rs) checks wake handle replacement, abandoned
registrations, shared sleepers and paused hosts. [Clock waits](../../modules/task/task_timers.rv)
use the [timer queue](../../../core/runtime/timer_queue.rv) on the shared executor.
