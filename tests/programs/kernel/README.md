# Kernel programs

Inputs for native buffers, disk operations, fault handling and emulator runs.

- [`native_arrays.rv`](native_arrays.rv)
- [`native_ata.rv`](native_ata.rv)
- [`native_banks.rv`](native_banks.rv) verifies two I/O APICs against [QTest readback](uefi_faults.rv) in `make check-os-interrupt-banks`.
- [`native_fault.rv`](native_fault.rv)
- [`native_interrupts.rv`](native_interrupts.rv) with [timer and keyboard boot checks](uefi_faults.rv) for the PIC and I/O APIC. Pass `--interrupts` to the QEMU test runner to select these four boots.
- [`uefi_qemu.rv`](uefi_qemu.rv) boots the [late completion simulation](../../../examples/os/device_buffers.rv), [RAM filesystem example](../../../examples/os/ram_files.rv) and [mounted volumes](../../../examples/os/mounted_files.rv). Use `make check-os-standalone` for a focused run with the command SDK.

[Program index](../README.md) · [Test drivers](../../README.md)
