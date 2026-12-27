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
