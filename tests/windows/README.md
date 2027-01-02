# Native Win64 application checks

Run `make check-windows` for the public [Windows library](../../stdlib/windows/README.md).
The [harness](checks.rv) links the library as a separate crate and uses
[executable resources](resources.rc) for version, string and data lookups.
Tests use synthetic domain and account data. File tests use temporary
files with private names and clean up what they create.

Use `make check-windows-abi` for a compile-only check of both libraries.
The [layout checker](abi.py) reads sizes, alignments and field offsets
from a MinGW-w64 object and compares them with the translated modules.
It covers the COM slots used for file dialogs without opening a window.

| File | Coverage |
| --- | --- |
| [env.rv](env.rv) | Conditional edits, environment layers, history, typed reloads and exact save confirmation |
| [domains.rv](domains.rv) | Names, GUIDs, join evidence, profile selection and change review |
| [settings.rv](settings.rv) | Application policy, overlay diagnostics, INI and table edits |
| [data.rv](data.rv) | Native paths, files, encodings, resources, process readings and notifications |
| [desktop.rv](desktop.rv) | Monitor placement, DPI, power events and plans, text measurement and label previews |
| [international.rv](international.rv) | Language choices, region projections, Unicode and sorting |
| [calendar.rv](calendar.rv) | Fixed offsets, schedules, recurrence, meetings, clock adjustments, timers and iCalendar |

Run `windows-tests.exe --include-ignored` on a Windows machine with the
standard US time-zone rules to include native duration formatting and
daylight transitions. Optional ICU and precise clock checks exercise their
extra paths when the exports are installed. See [coverage](../../docs/contract-tests.md#measure-native-windows-applications)
and the separate [offline directory fixtures](../../stdlib/windows/directory/checks.rv).
