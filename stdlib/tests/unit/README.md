# Blocking runtime checks

[blocking.rs](blocking.rs) exercises submission order, wake registration,
worker panics, cancelled launches and concurrent retirement. Follow the
[executor](../../executor.rs) into the [RustV worker](../../modules/task/task_blocking.rv)
and its [queue policy](../../../core/runtime/blocking_jobs.rv).

From the checkout root, run `make compiler` before the focused checks.

```sh
RUSTV_CORE_DIR="$PWD/build" RUSTV_GLOB_RS="$PWD/build/glob.rs" \
    RUSTV_TIME_RS="$PWD/build/time.rs" cargo test --locked --offline \
    --manifest-path stdlib/Cargo.toml --config build/vendor.toml \
    --target-dir build/cargo -p rustv_std --lib
```
