# uefi

Link a RustV kernel for UEFI. Import with `use std uefi;`.

[API guide](../../docs/api/uefi.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Prepare an image in memory | `uefi.link`, `uefi.summary`, `uefi.defaults` |
| Find a function by image offset | `uefi.functions`, `uefi.function_at`, `uefi.with_symbols` |
| Link a page setup function | `uefi.link_paged` |
| Link a firmware collector | `uefi.link_acpi` |
| Include PCI configuration snapshots | `uefi.with_pci` |
| Select a timer entry | `uefi.with_timer` |
| Select a serial entry | `uefi.with_serial` |
| Select a disk entry | `uefi.with_ata` |
| [Link a VirtIO disk entry](../../docs/api/uefi.md#link-a-virtio-disk-entry) | `uefi.link_virtio` |
| Link a combined console and disk entry | `uefi.link_io` |
| Link a timed device entry | `uefi.link_events`, `uefi.link_keyboard`, `uefi.link_mouse` |
| Link an exception handler | `uefi.link_faults` |
| Link a sleeping kernel | `uefi.link_interrupts`, [`uefi.link_io_apic`](../../docs/api/uefi.md#uefilink_io_apic) |

## Source files

[`uefi.rv`](uefi.rv) [`disk_playground.rv`](disk_playground.rv) [`disk_tables.rv`](disk_tables.rv) [`fat_tables.rv`](fat_tables.rv) [`uefi_virtio.rv`](uefi_virtio.rv) [`uefi_ata.rv`](uefi_ata.rv) [View all sources](.)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.uefi`](../../tests/contracts/stdlib/uefi.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.uefi --stage 2
```
