# system

Use the clipboard and notifications. Import with `use std system;`.

[API guide](../../docs/api/system.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Copy a result or signal completion | `system.copy_text`, `system.clipboard_text`, `system.notify` |

## Source files

[`system.rv`](system.rv)

[`clock_state.rv`](clock_state.rv) interprets Linux clock state and status for
[clock metrics](../../stdlib/packages/clock_metrics/).

[`windows_counters.rv`](windows_counters.rv) selects and checks local CPU,
memory and disk readings for [Windows metrics](../../stdlib/packages/windows_metrics/).

[`host_counters.rv`](host_counters.rv) checks memory, CPU time and processor
topology for [host metrics](../../stdlib/packages/host_metrics/).

[`mount_table.rv`](mount_table.rv) parses Linux mountinfo records for
`mounts()` and volume metrics, retaining native path bytes.

[`volume_roots.rv`](volume_roots.rv) selects local candidates for
[volume metrics](../../stdlib/packages/volume_metrics/).

[`pressure_scope.rv`](pressure_scope.rv) resolves the process's cgroup for
the [pressure metrics SDK package](../../stdlib/packages/pressure_metrics/).

The [SDK adapter](../../stdlib/modules/command/system.rv) links the implementation to the native runtime.

## Tests

[`stdlib.system`](../../tests/contracts/stdlib/system.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.system --stage 2
python3 tools/contracts.py stdlib.pressure_scope --stage 2
python3 tools/contracts.py stdlib.mount_table --stage 2
python3 tools/contracts.py stdlib.clock_state --stage 2
python3 tools/contracts.py stdlib.volume_roots --stage 2
python3 tools/contracts.py stdlib.host_counters --stage 2
python3 tools/contracts.py stdlib.windows_counters --stage 2
```
