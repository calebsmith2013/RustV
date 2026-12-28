# Operating system development

[compile.rv](compile.rv) is a host-side entry point. Compare
[the Finch sources](finch.rv) and [project file](finch.rvp) with
[the browser program](browser.rv) and [its project file](browser.rvp).
[Device buffers](device_buffers.rv) simulates a late completion and
out-of-order delivery in a booted kernel. [RAM files](ram_files.rv)
replaces a settings file while an earlier reader still uses it.
[Mounted files](mounted_files.rv) combines a boot archive, a read-only
FAT image and RAM under [one root](../../docs/kernels.md#mount-three-filesystems).
Run `make check-os-standalone` to build the command SDK and exercise
all three examples with QEMU.
[Disk survey](disk_survey.rv) and [the boot card](boot_card.rv)
exercise image handling and startup information. [Pulse](pulse.rv) uses
[returning timer and keyboard interrupts](../../docs/kernels.md#sleep-between-interrupts)
to sleep between updates. Choose the legacy PIC or [I/O APIC](../../docs/kernels.md#route-interrupts-through-the-io-apic) with the same kernel entry. [File Reader](disk_file.rv) runs from
[ATA or a VirtIO disk](../../docs/kernels.md#read-a-virtio-disk) with
separate entry functions and one shared filesystem reader.

See the [UEFI module](../../docs/api/uefi.md), [disk helpers](../../docs/api/disk.md)
and [native routines](../../core/native/README.md). Use `make check-os`
with the [emulator setup](../../PROJECT-CONTEXT/verification.md) to
exercise images in isolation.
