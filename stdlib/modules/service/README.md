# Service and timer integration

[service.rv](service.rv) connects the [scheduling rules](../../../core/service/)
to per-user storage, worker lifetimes and login activation. A control lock
protects schedule changes. A separate worker lock prevents two workers
from serving the same timer. The parent waits for a ready message before
reporting startup.

Windows uses [login entries](../platform/service_windows_login.rv) and
[Shell links](../platform/service_shell.rv). Unix hosts use desktop entries
or macOS launch agents. The [unsupported target adapter](../platform/admin_unavailable.rv)
keeps the failure explicit when a service backend is unavailable.

See the [service API](../../../docs/api/service.md) and run
`python3 tools/contracts.py stdlib.service stdlib.service_state`.
