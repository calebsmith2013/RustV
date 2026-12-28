# UEFI boot report

Build an x86-64 UEFI application with the SDK image compiler.

```sh
mkdir -p esp/EFI/BOOT
rustv-os main.rv -o esp/EFI/BOOT/BOOTX64.EFI
```

Use a disposable virtual machine with x86-64 UEFI firmware and attach
`esp` as a FAT volume. The boot report draws to the framebuffer after
the firmware hands over control. The image needs no installed OS.

Start with the text and colors in `report`. The entry point `kernel`
receives the framebuffer, the boot data and a bounded workspace. Use
`rustv-os` to compile this freestanding program. The host command
`rustv run` expects a desktop entry point.
