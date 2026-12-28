# Operating system integration

The platform adapters cover [service integration](service_shell.rv)
and [private state](private_state.rv). The [desktop module](../desktop/)
runs the full SDK's [RustV display](../../../tools/document-engines/display/).
Windows uses separate
[argument](windows_arguments.rv) and [state](private_state_windows.rv)
handling. [File and pipe ownership checks](windows_private.rv) share
[native declarations](windows_security.rv) across Windows profiles.
The standalone kit uses named pipes for local messages. Hosted builds
also use socket readiness for TCP. Consult [desktop](../../../docs/api/desktop.md),
[system](../../../docs/api/system.md) and
[service](../../../docs/api/service.md) for the public interfaces.

[Unix process calls](unix_process.rv) supply the effective user ID, session
and host name. [Unix polling](unix_poll.rv) waits for readiness in both
SDKs. The [full SDK extensions](unix_host.rv) supply the effective group,
inherit the desktop display handle and wait for service replies.
The pre-exec closures must use only async-signal-safe operations.

On Linux and Android the same polling adapter watches both the
cancellation socket and the inotify descriptor, even during event floods.

The [socket readiness queue](socket_ready.rv) watches pending operations
through [Unix poll](unix_poll.rv) or [Windows WSAPoll](windows_poll.rv).
A control stream interrupts the wait when registrations change. Rebuild
with `make build/socket_ready.rs`. The [unit tests](../../../tests/programs/runtime/adapters/socket_ready.rv)
exercise cancellation, hangups, TCP listeners and UDP on both systems.

[Local connections](unix_dial.rv) open Unix streams without blocking a task. Check the address layout and flags with `cc -fsyntax-only tests/programs/runtime/unix_process.c`.

[Named pipe operations](pipe_jobs.rv) use the [Windows completion port](windows_pipe.rv).
Keep pending buffers until the system returns their completion packet.
See [CancelIoEx](https://learn.microsoft.com/en-us/windows/win32/api/ioapiset/nf-ioapiset-cancelioex)
and [GetQueuedCompletionStatus](https://learn.microsoft.com/en-us/windows/win32/api/ioapiset/nf-ioapiset-getqueuedcompletionstatus).
Check the layouts and mode flags against Windows headers in [private_layout.c](../../../tests/programs/runtime/private_layout.c).

The [outbound TCP adapter](tcp_open.rv) opens a nonblocking stream and
starts a single connection attempt. Separate [Unix](tcp_open_unix.rv) and
[Windows](tcp_open_windows.rv) implementations expose completion to the
runtime. Other targets use the [worker fallback](tcp_connect_worker.rv).
[Unix headers](../../../tests/programs/runtime/unix_process.c)
and [Windows headers](../../../tests/programs/runtime/private_layout.c)
check the address layouts and selectors. The [stream](../net/tcp_stream.rv)
owns cancellation and checks the result before sending application bytes.
