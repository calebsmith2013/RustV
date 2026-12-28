# Kernel and buffer contracts

The [kernel runner](../../../tools/contract_kernels.py) pairs these
suites with [native routines](../../../core/native/README.md), portable
SDL functions and selected media kernels. [register access and device buffers](dma.rv), [ATA](ata.rv), [VirtIO split queues](virtio.rv), [bitmaps](bmp.rv),
[borrowed JSON](json.rv), [PNG](png.rv), [JPEG and WebP](photo.rv) and [blit bounds](blit_bounds.rv) show how buffer tests are organized.
Use `python3 tools/contracts.py kernel --stage 2` for this group.
Emulator coverage is listed separately in the
[verification guide](../../../PROJECT-CONTEXT/verification.md).
