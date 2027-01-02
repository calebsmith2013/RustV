# Native Win64 application libraries

[Build guide](../docs/portable-sdk.md#build-a-native-windows-application)
· [Modules](../stdlib/windows/README.md)
· [Directory transport](portable-linking.md#windows-directory-contacts)

## Boundaries

`mk/windows.mk` translates `stdlib/windows/lib.rv` and its explicit
source list with `rustv-native`. The result is a source-build library
for the GNU Win64 target. Adding a module also requires the matching
declaration in `lib.rv` and entry in `tools/contract_windows.py`.
The WinHTTP kit in `mk/platform_http.mk` owns different files in the
same folder. Keep the two inventories separate. Neither application
library requires the credential-based service client.

`mk/winldap.mk` additionally uses the seed compiler for synchronous
directory and vCard rules with `core/time/civil_calendar.rv`. Shared
sources are translated into each crate. Their Rust types are distinct.
Transfer GUIDs through Windows byte order and domain names through
validated text. Only a domain-root bookmark has a domain GUID.
`examples/windows/contact_labels.rv` links both crates without opening a
session. Keep the authentication and controller checks in the directory kit.

## Review state

- `directory/contact_batch.rv` keeps one row per earlier contact and
  keys results by GUID. A batch review requires matching drafts and one
  decision per GUID. Complete all conflict, omission and stale checks
  before replacing any draft. These operations update local state only.
  `directory/checks_contacts.rv` and `checks_exchange.rv` exercise the
  offline read projections, refreshes, draft history, tables and cards.
- `domain_profile_changes.rv` follows GUIDs even when rows move. Use
  primary DNS as a fallback only when neither side has an ID. Aliases
  are selection evidence, never a migration key. `domain_profile_file.rv`
  stages a full reread and validates typed values before publication.
- `environment.rv` shares name and UTF-16 validation across supplied
  and live sources. Simulated samples cannot refresh from Windows.
  `env_session.rv` keeps eight undo steps. Reload compares the accepted
  baseline, disk and unsaved draft, then rechecks identity and bytes.
  A save is caller-owned. Exact confirmation clears history. Source
  positions in `tables.rv` and `text_index.rv` include CSV quoting.
- Dynamic Windows zones and caller-selected fixed offsets have distinct
  representations in `timezone.rv`. A fixed offset has no registry key.
  Never substitute one for a zone whose daylight rules are unavailable.
- `clock.rv` replays counters from one boot in 100 ns units. Keep
  elapsed and awake bounds separate so a UTC adjustment cannot extend
  a timeout. `energy.rv` matches a timer selection by identity. In
  `power.rv`, switching sources can change the applicable timeout even
  with the same plan. The calendar and desktop fixtures cover both
  comparisons without precise timer exports or a physical battery.

## Verification

Use `make check-windows-abi` after changing an FFI structure or COM slot.
`tests/windows/abi.py` reads target constants from a COFF section and
compiles assertions inside private copies of the generated modules. Its
two source lists come from Make, so include `mk/winldap.mk` before
`mk/windows.mk`. Check method offsets on partial vtables, which omit
the SDK slots after the last method used.

Run `make check-windows check-windows-examples check-winldap` and
`make check-windows-coverage check-winldap-coverage`. The
[verification guide](verification.md#native-windows-application-checks)
has the combined report command. `contract_windows.py` measures entries
in a second library linked by `tests/windows/checks.rv`. Preserve
`GetLastError` across probes. Report optional branches as observed.
The directory kit has an explicit exclusion list for live transport
and Windows-only functions. A shared file earns hits independently.

Wine 10 exposed aborting stubs for dynamic time-zone conversion and
duration formatting. Run `windows-tests.exe --include-ignored` on Windows.
The isolated Wine runs do not verify packaged identities, signed-in
directory lookups, live permissions, interactive pickers or installed ICU
data. The directory session-options test is also native-only. See
`tests/windows/README.md` and `stdlib/windows/directory/README.md`.
