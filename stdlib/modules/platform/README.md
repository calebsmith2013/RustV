# Operating system integration

The platform adapters cover [desktop helpers](desktop.py),
[tray actions](desktop_tray.py), [service integration](service_shell.rs)
and [private state](private_state.rs). Windows uses separate
[argument](windows_arguments.rs) and [state](private_state_windows.rs)
handling. Consult [desktop](../../../docs/api/desktop.md),
[system](../../../docs/api/system.md) and
[service](../../../docs/api/service.md) for the public interfaces.

[Unix process calls](unix_process.rs) supply the effective IDs, session,
host name and inherited display handle. [Unix polling](unix_poll.rs) waits for readiness. The pre-exec closures must use only
async-signal-safe operations.

On Linux and Android the same polling adapter watches both the
cancellation socket and the inotify descriptor, even during event floods.

The [socket readiness queue](socket_ready.rv) watches pending operations
through [Unix poll](unix_poll.rs) or [Windows WSAPoll](windows_poll.rs).
A control stream interrupts the wait when registrations change. Rebuild
with `make build/socket_ready.rs`. The [unit tests](../tests/unit/socket_ready.rs)
exercise cancellation, hangups, TCP listeners and UDP on both systems.

[Local connections](unix_dial.rs) open Unix streams without blocking a task. Check the address layout and flags with `cc -fsyntax-only tests/programs/runtime/unix_process.c`.

[Named pipe operations](pipe_jobs.rv) use the [Windows completion port](windows_pipe.rs).
Keep pending buffers until the system returns their completion packet.
See [CancelIoEx](https://learn.microsoft.com/en-us/windows/win32/api/ioapiset/nf-ioapiset-cancelioex)
and [GetQueuedCompletionStatus](https://learn.microsoft.com/en-us/windows/win32/api/ioapiset/nf-ioapiset-getqueuedcompletionstatus).
Check the layouts and mode flags against Windows headers in [private_layout.c](../../../tests/programs/runtime/private_layout.c).

The [outbound TCP adapter](tcp_open.rs) opens a nonblocking stream and
starts a single connection attempt. [Unix headers](../../../tests/programs/runtime/unix_process.c)
and [Windows headers](../../../tests/programs/runtime/private_layout.c)
check the address layouts and selectors. The [stream](../net/tcp_stream.rv)
owns cancellation and checks the result before sending application bytes.
