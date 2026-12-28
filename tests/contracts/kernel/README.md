# Kernel and buffer contracts

The [kernel runner](../../../tools/contract_kernels.py) pairs these
suites with [native routines](../../../core/native/README.md), portable
SDL functions and selected media kernels. [Mounted paths](vfs.rv),
[fragmented FAT volumes](fat.rv), [RAM file handles and replacement](ramfs.rv),
[register access and device buffers](dma.rv), [ATA](ata.rv), [VirtIO split queues](virtio.rv), [bitmaps](bmp.rv),
[borrowed JSON](json.rv), [PNG](png.rv), [JPEG and WebP](photo.rv) and [blit bounds](blit_bounds.rv) show how buffer tests are organized.
Use `python3 tools/contracts.py kernel --stage 2` for this group.
The [native RustV adapter](../kernel_host.rv) checks both sides of the
output, scratch, diagnostic and typed array slices. Use `kernel.fields
kernel.typed --from-input 0 --cases 513` to exercise all input lengths.
Emulator coverage is listed separately in the
[verification guide](../../../PROJECT-CONTEXT/verification.md).
