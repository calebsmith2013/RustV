# Native runtime

[executor.rv](executor.rv) chooses a driver, schedules children and handles
blocking work, timers and output. The [task adapters](../modules/task/)
implement the queues and wake logic shared by the standalone and hosted
SDKs. The [prelude](../prelude/) selects the appropriate entry point for a
compiled application.

Native applications and the parallel entry point share `block_on_native`.
A host built with the optional shared runtime can use the same function to
run a borrowed future on RustV workers. `trace::Site` formats as
`file:line:column in function` for use in diagnostics.

[callbacks.rv](callbacks.rv) supports direct, borrowed and stored functions.
The [web runtime](../../web/runtime/) uses the same callback definitions.
[trace.rv](trace.rv) records source locations across polls, tracks pending
waits and publishes task snapshots. [unix.rv](unix.rv) applies platform
flags to checked file and directory operations.

The [SDK root](../lib.rv) connects these modules to the
[bootstrap runtime](../../bootstrap/native_runtime.rs).
Run `make compiler` and the [executor checks](../../tests/programs/runtime/executor/).
Use `make check-standalone-sdk` to exercise a relocated standalone kit.
