# Native functions

Use `use native;` for the host buffer operations in the public guide. The freestanding sources in this folder also implement memory, interrupt, storage, device and boot primitives.

[API guide](../../docs/api/native.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Compare window storage | `native.overlaps` |
| Compare binary markers | `native.equal`, `native.equal_ascii_case` |
| Iterate UTF-8 in a borrowed byte window | `native.utf8_width`, `native.utf8_codepoint`, `native.utf8_previous` |
| Convert editor positions | `native.utf8_to_utf16_index`, `native.utf16_to_utf8_index` |
| Work with UTF-16 bytes | `native.utf16_width`, `native.utf16_codepoint`, `native.utf16_previous` |
| [Read JSON without a heap](../../docs/api/native.md#read-json-without-a-heap) | `native.json_index`, `native.json_member`, `native.json_token`, `native.json_string` |
| Copy a bounded window | `native.slice`, `native.region`, `native.length` |
| Swap two samples and check the result | `native.view`, `native.u16`, `native.swap` |
| Write and verify an unsigned header | `native.little_endian`, `native.put_u8`, `native.put_u16` |
| Preserve signed values of different widths | `native.put_i8`, `native.put_i16`, `native.put_i32` |
| Store two floating-point measurements | `native.put_f32`, `native.put_f64`, `native.f32` |
| Scale a row of samples | `native.f32_length`, `native.f32_view`, `native.f32_slice` |
| Accumulate double-precision values | `native.f64_length`, `native.f64_view`, `native.f64_slice` |
| Select a token ID | `native.u32_length`, `native.u32_view`, `native.u32_slice` |
| Fill runs of different element sizes | `native.fill_u8`, `native.fill_u16`, `native.fill_u24` |
| Pack a pixel and a signed sample | `native.u24`, `native.i24`, `native.put_u24` |
| Swap red and blue | `native.map_words` |
| Blend a stencil into a row | `native.combine_words` |
| Read packed fields without a heap | `native.contains_range`, `native.record_offset`, `native.read_uint` |
| Inspect a boot record | `native.boot_info`, `native.boot_map`, `native.boot_resource` |
| Allocate physical frames | `native.frame_bytes`, `native.frame_init`, `native.frame_from_boot` |
| Draw on a linear framebuffer | `native.surface`, `native.boot_surface`, `native.surface_read` |
| Draw a scaled panel | `native.canvas_at`, `native.canvas_fit`, `native.canvas_region` |
| Load and save PNG images without a heap | `native.png_layout`, `native.png_decode`, `native.png_space`, `native.png_encode` |
| Decode JPEG and WebP in caller memory | `native.photo_layout`, `native.photo_decode` |
| Draw sprites from an atlas | `native.atlas_storage`, `native.atlas_open`, `native.atlas_frame` |
| Sample and export RGBA pixels | `native.sprite`, `native.sprite_rgba`, `native.atlas_grid_size` |
| Write to a framebuffer console | `native.console`, `native.console_colors`, `native.console_clear` |
| Dispatch cooperative jobs | `native.work_bytes`, `native.work_init`, `native.work_add` |
| Wake on events and deadlines | `native.work_stats`, `native.work_wait`, `native.work_notify` |
| Extend a hardware counter | `native.clock_start`, `native.clock_sample`, `native.clock_wait` |
| Decode a returning interrupt | `native.interrupt_hardware`, `native.interrupt_event`, `native.interrupt_control`, `native.x64_interrupt_map` |
| Schedule a kernel callback | `native.wake_at`, `native.timer_stop` |
| Test a timer handoff | `native.pm_timer`, `native.timer_open`, `native.timer_sample` |
| Pass messages through a bounded mailbox | `native.mailbox_bytes`, `native.mailbox_init`, `native.mailbox_stats` |
| Allocate temporary buffers in a workspace | `native.heap_init`, `native.heap_alloc`, `native.heap_region` |
| Prepare x64 exception tables | `native.x64_set_gate`, `native.x64_gate`, `native.x64_fault_tables` |
| Inspect an x64 fault | `native.x64_fault`, `native.x64_register`, `native.x64_page_fault` |
| Look up a kernel address | `native.boot_symbol`, `native.symbol_name`, `native.symbol_file` |
| Map exception stacks and draw a report | `native.x64_fault_map`, `native.x64_fault_screen` |
| Prepare x86-64 page tables | `native.x64_canonical`, `native.x64_init`, `native.x64_flags` |
| Set up a paged EFI handoff | `native.x64_boot_map` |
| Browse an in-memory FAT volume | `native.fat_mount`, `native.fat_name_bytes`, `native.fat_open` |
| Read named boot files | `native.initrd_count`, `native.initrd_entry`, `native.initrd_name` |
| Inspect a firmware snapshot | `native.boot_tables`, `native.boot_table`, `native.acpi_root` |
| Read interrupt controllers | `native.apic_info`, `native.apic_processor`, `native.io_apic`, `native.irq_override` |
| [Select an interrupt controller and processor](../../docs/api/native.md#select-an-interrupt-controller-and-processor) | `native.record_io_apic`, `native.io_apic_bank`, `native.io_apic_isa` |
| [Resolve ISA interrupt routes](../../docs/api/native.md#resolve-isa-interrupt-routes) | `native.isa_route`, `native.io_apic_entry`, `native.io_apic_plan`, `native.x64_io_apic_map` |
| Locate a PCIe configuration register | `native.mcfg_count`, `native.mcfg_region`, `native.ecam_address` |
| Supply a firmware collector | `native.acpi_request` |
| Inspect a PCI inventory | `native.pci_inventory`, `native.pci_location`, `native.pci_config` |
| Read PCI resources | `native.pci_bar`, `native.pci_resource`, `native.pci_bridge` |
| Walk PCI capabilities | `native.pci_capability_count`, `native.pci_capability`, `native.pci_find` |
| Decode interrupt capabilities | `native.pci_msi`, `native.pci_msix`, `native.pci_vector` |
| Format into a fixed buffer | `native.writer`, `native.write_bytes`, `native.write_byte` |
| Handle a serial event | `native.serial_event`, `native.serial_wait`, `native.serial_more` |
| Decode a PC mouse | `native.mouse_init`, `native.mouse_pointer`, `native.mouse_place` |
| Decode a PC keyboard | `native.keyboard_init`, `native.key_step`, `native.key_held` |
| Edit a line of input | `native.line_init`, `native.line_step`, `native.line_state` |
| Prepare a serial callback test | `native.Writer`, `native.SerialEvent`, `native.SerialReply` |
| Plan a byte range on a block device | `native.block_range`, `native.block_part`, `native.block_copy` |
| [Check device registers](../../docs/api/native.md#check-device-registers) | `native.device_register`, `native.register_access`, `native.register_write` |
| [Track device buffers](../../docs/api/native.md#track-device-buffers) | `native.dma_plan`, `native.dma_receive`, `native.dma_finish` |
| [Mount boot, FAT and RAM files](../../docs/api/native.md#mount-boot-fat-and-ram-files) | `native.vfs_path`, `native.vfs_read`, `native.vfs_next`, `native.vfs_replace` |
| [Keep files in RAM](../../docs/api/native.md#keep-files-in-ram) | `native.ram_init`, `native.ram_open`, `native.ram_replace` |
| [Read a VirtIO block queue](../../docs/api/native.md#read-a-virtio-block-queue) | `native.virtio_queue`, `native.virtio_submit`, `native.virtio_complete` |
| Inspect an ATA device | `native.ata_identify`, `native.ata_model`, `native.ata_serial` |
| Handle an ATA transfer | `native.ata_start`, `native.ata_event`, `native.ata_data` |
| Check borrowed byte streams | `native.crc32`, `native.crc32_append`, `native.adler32` |
| Inspect primary MBR slots | `native.mbr_table`, `native.mbr_entry` |
| Read GPT sectors on demand | `native.gpt_storage`, `native.gpt_begin`, `native.gpt_next` |
| Use a GPT partition | `native.gpt_entry`, `native.gpt_lba`, `native.gpt_name` |
| Stream a FAT file from disk | `native.fat_stream_bytes`, `native.fat_stream_begin`, `native.fat_stream_next` |
| List a FAT directory from disk | `native.fat_list_bytes`, `native.fat_list_begin`, `native.fat_list_item` |
| Parse commands and format terminal output | `native.command_word`, `native.command_args`, `native.parse_number` |
| Handle serial input and disk reads together | `native.io_event`, `native.io_data`, `native.io_serial` |
| Wait for a device or a deadline | `native.io_wait`, `native.io_exit`, `native.io_until` |
| Test the timed device adapter | `native.poll_event`, `native.poll_control` |
| Read the PC keyboard | `native.keyboard_present`, `native.poll_keyboard`, `native.read_key` |
| Read a PC mouse | `native.poll_mouse`, `native.read_mouse` |

For kernels, start with [native_core.rv](native_core.rv) and the [OS examples](../../examples/os/README.md). See the [freestanding notes](../../PROJECT-CONTEXT/bare-metal.md) before changing host boundaries.

## Source files

[`native_acpi.rv`](native_acpi.rv) [`native_apic.rv`](native_apic.rv) [`native_ata.rv`](native_ata.rv) [`native_atlas.rv`](native_atlas.rv) [`native_blocks.rv`](native_blocks.rv) [`native_boot.rv`](native_boot.rv) [`native_dma.rv`](native_dma.rv) [`native_ramfs.rv`](native_ramfs.rv) [`native_vfs.rv`](native_vfs.rv) [`native_registers.rv`](native_registers.rv) [View all sources](.)

## Tests

[`kernel.clock`](../../tests/contracts/kernel/clock.rv) · [`kernel.dma`](../../tests/contracts/kernel/dma.rv) · [`kernel.ramfs`](../../tests/contracts/kernel/ramfs.rv) · [`kernel.vfs`](../../tests/contracts/kernel/vfs.rv) · [`kernel.virtio`](../../tests/contracts/kernel/virtio.rv) · [`kernel.ata`](../../tests/contracts/kernel/ata.rv) · [`kernel.atlas`](../../tests/contracts/kernel/atlas.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py kernel.clock kernel.ata kernel.atlas --stage 2
```
