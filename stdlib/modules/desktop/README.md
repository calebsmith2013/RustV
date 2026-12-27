# Desktop sessions

[desktop.rv](desktop.rv) opens the display, waits for its ready message and
shares the event and update pipes across session handles. The last handle
stops the display process. A Linux virtual session keeps a lock on the
socket directory. Recovery checks for live sockets before removing stale
entries. Snapshots use a temporary file next to the requested destination.

The [core desktop module](../../../core/desktop/) defines layout and event
rules. The host still runs the packaged [display](../platform/desktop.py)
and [tray](../platform/desktop_tray.py) helpers. See the
[desktop API](../../../docs/api/desktop.md) for supported operations.

Run `python3 tools/contracts.py stdlib.desktop stdlib.desktop_input`.
