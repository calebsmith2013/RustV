# Link a RustV kernel for UEFI

Use `std uefi` to turn a freestanding RustV static library or object into an x64 EFI application. The [kernel guide](../kernels.md) covers source builds, memory ownership, the boot record and testing in QEMU.

## Prepare an image in memory

Use [ELF](elf.md) to create a tiny example function that returns zero. Link the global function, embed a resource and inspect the resulting [PE](pe.md) file. This example does not execute any machine instructions from the object.

```rustv playground
use std elf;
use std uefi;
use std pe;

fn main() -> result<unit> {
    let code = elf.Part(".text", 6, 16, hex"31c0c3", 0);
    let entry = elf.Symbol("rv_kernel", 1, 2, 0, 1, 0, 3);
    let obj = elf.relocatable64(62, true, [code], [entry], list<elf.Relocation>())?;
    let kernel = uefi.link(obj, "rv_kernel")?;
    let sizes = uefi.summary(kernel);
    let preset = uefi.defaults();
    let settings = uefi.Options(65536, preset.stack, preset.map_capacity, false);
    let app = uefi.application(kernel, settings, b"welcome")?;
    let image = pe.parse(app)?;
    let header = pe.header(image);
    print(f"Kernel RVA {sizes.entry}, firmware entry {header.entry}");
    print(f"{list_len(pe.sections(image))} sections");
    print(f"{settings.workspace} bytes reserved for work");
    ok(())
}
```

```text
Kernel RVA 8192, firmware entry 4096
4 sections
65536 bytes reserved for work
```

### `uefi.link`

Link the first x86-64 little-endian ELF object defining the requested global function. Accept a relocatable object or a regular `ar` archive, such as the output of `build-lib` on x86-64 Linux. One member must contain the entire kernel. The entry must accept a writable framebuffer, a read-only boot record and a writable workspace and return an `int`. An ELF symbol does not encode the full signature. Use `rustv-os` with source files to type-check it.

The static linker handles 64, PC32, PLT32, GOTPCREL, PC64, GOTPCRELX and REX_GOTPCRELX x86-64 relocations. It supplies abort and a small set of memory routines. It rejects unresolved functions, TLS, writable executable sections and unsupported relocations. Debug and unwind metadata stay out of the loaded program.

### `uefi.summary`

Inspect the kernel entry RVA, page-padded code and constants, writable storage and count of pointer fixups. The first code page contains the firmware adapter.

### `uefi.defaults`

Reserve a 4 MiB zeroed workspace, 256 KiB stack and 256 KiB memory map. QEMU port access is off.

### `uefi.Options`

Choose the workspace, stack, map capacity and whether to enable QEMU ports. Use multiples of 4,096 bytes. The workspace can be empty or up to 64 MiB, the stack 64 KiB through 8 MiB, and the map 4 KiB through 4 MiB. Use `emulator = true` only for the QEMU debug console and exit device.

### `uefi.application`

Build an unsigned EFI application with up to 32 MiB of resource bytes. The linked program is limited to 32 MiB, including reserved code and headers. The final image must fit the [PE writer’s limits](pe.md). A resource can be empty.

The adapter locates the current display and ACPI configuration table, obtains the firmware memory map, exits boot services and calls the program on a dedicated stack with maskable interrupts disabled. Returning from an ordinary kernel stops the processor. A [serial callback](#select-a-serial-entry) can also request another call. Emulator mode also writes the return code to the QEMU exit device.

## Find a function by image offset

A crash report prints the saved instruction pointer and its offset within the loaded image. The offset stays the same if firmware places the same image at a different base. This example creates a four-byte function and looks up its last byte.

```rustv playground
use std elf;
use std uefi;

fn main() -> result<unit> {
    let code = elf.Part(".text",6,16,hex"9031c0c3",0);
    let entry = elf.Symbol("rv_start",1,2,0,1,0,4);
    let file = elf.relocatable64(62,true,[code],[entry],list<elf.Relocation>())?;
    let image = uefi.link(file,"rv_start")?;
    if uefi.functions(image) == [uefi.Function(8192,4,"start")] {
        if let some(found) = uefi.function_at(image,8195) {
            print(f"{found.name} + {8195-found.offset}");
        }
    }
    let named = uefi.with_symbols(image,[("start","main.rv",12)])?;
    let _ = uefi.application(named,uefi.defaults(),b"")?;
    ok(())
}
```

```text
start + 3
```

### `uefi.Function`

Describe one emitted function with a starting image offset, byte count and display name. The range includes the first byte and excludes the end.

### `uefi.functions`

Return the sorted, nonoverlapping function ranges that have a nonzero size, fit in linked executable bytes and have a supported name. Exported RustV names lose their `rv_` prefix. The linker also recognizes private helpers in single-file and multi-file SDK objects. Aliases share one range. The optimizer can inline a function and omit its separate entry.

### `uefi.function_at`

Find a function by image offset with binary search. An address in padding, in the loader or outside the image returns `none`. For an absolute instruction pointer in a live kernel, use [`native.boot_symbol`](native.md#look-up-a-kernel-address).

### `uefi.with_symbols`

Include the function ranges in the [boot record](../kernels.md#locate-a-fault-in-source). Supply zero or more triples of function name, source basename and one-based declaration line. Names must be unique. Use ASCII letters, digits, periods, hyphens and underscores. The limits are 96 bytes per function, 80 per basename and a positive 32-bit line number. A table can have 1 to 16,384 ranges and at most 16,384 declarations. The encoded table must fit in 2 MiB. Extra declarations for inlined functions are ignored. Without this call, the image contains no table.

## Link a page setup function

Use `rustv-os --paging` to supply a working [setup function](native.md#set-up-a-paged-efi-handoff). This example checks the extra memory reservation without booting. Its two placeholder functions return zero, so the adapter would stop before installing any tables.

```rustv playground
use std elf;
use std pe;
use std uefi;

fn main() -> result<unit> {
    let code = elf.Part(".text", 6, 16, hex"31c0c331c0c3", 0);
    let start = elf.Symbol("start", 1, 2, 0, 1, 0, 3);
    let setup = elf.Symbol("setup", 1, 2, 0, 1, 3, 3);
    let object = elf.relocatable64(62, true, [code], [start, setup], list<elf.Relocation>())?;
    let program = uefi.link_paged(object, "start", "setup")?;
    let plain = uefi.link(object, "start")?;
    let options = uefi.defaults();
    let app = pe.parse(uefi.application(program, options, b"")?)?;
    let reference = pe.parse(uefi.application(plain, options, b"")?)?;
    let extra = pe.header(app).image_size - pe.header(reference).image_size;
    print(f"{extra / 4096} additional pages");
    ok(())
}
```

```text
257 additional pages
```

### `uefi.link_paged`

Link an entry function and a distinct, trusted setup function from one object. Both must be global symbols in executable storage. Check the [paging guide](../kernels.md#use-four-level-paging) before booting.

The setup function accepts `(native.View boot, native.Buffer tables, int layout, int bits)` and returns the physical PML4 address. The adapter supplies a 1 MiB table arena and the CPU physical address width. The low three 16-bit fields of `layout` contain the page indices of the constants, writable data and boot record relative to the image base. Return `0` to stop. Returning any value other than the second page address also stops the adapter. The linker cannot validate a custom function's type or mappings.

## Link a firmware collector

This example links two placeholder functions to measure the space needed for a snapshot. To boot with a working collector, see [Capture firmware tables](../kernels.md#capture-firmware-tables).

```rustv playground
use std elf;
use std pe;
use std uefi;

fn main() -> result<unit> {
    let code = elf.Part(".text", 6, 16, hex"31c0c331c0c3", 0);
    let start = elf.Symbol("start", 1, 2, 0, 1, 0, 3);
    let copy = elf.Symbol("collect", 1, 2, 0, 1, 3, 3);
    let object = elf.relocatable64(62, true, [code], [start, copy], list<elf.Relocation>())?;
    let kernel = uefi.link_acpi(object, "start", "collect", "")?;
    let plain = uefi.link(object, "start")?;
    let options = uefi.defaults();
    let app = pe.parse(uefi.application(kernel, options, b"")?)?;
    let base = pe.parse(uefi.application(plain, options, b"")?)?;
    let extra = pe.header(app).image_size - pe.header(base).image_size;
    print(f"{extra / 4096} additional pages");
    ok(())
}
```

```text
128 additional pages
```

### `uefi.link_acpi`

Link distinct, trusted entry and [collector](native.md#supply-a-firmware-collector) functions from the same object. The last argument names an optional [page setup](#link-a-page-setup-function) function. Use an empty string to retain firmware translations. The collector receives a mutable boot record on the private stack after boot services exit. It runs before page setup and returns a validated physical address to copy or zero to finish. The adapter checks the destination and bounds the number of requests. As with page setup, the linker cannot verify the callback type or behavior.

## Include PCI configuration snapshots

Request a read-only inventory from the firmware before the final memory map. This example measures the extra space reserved in RAM for a program that returns zero.

```rustv playground
use std elf;
use std pe;
use std uefi;

fn main() -> result<unit> {
    let code = elf.Part(".text",6,16,hex"31c0c3",0);
    let start = elf.Symbol("kernel",1,2,0,1,0,3);
    let file = elf.relocatable64(62,true,[code],[start],list<elf.Relocation>())?;
    let program = uefi.link(file,"kernel")?;
    let settings = uefi.defaults();
    let base = pe.parse(uefi.application(program,settings,b"")?)?;
    let next = pe.parse(uefi.application(uefi.with_pci(program),settings,b"")?)?;
    let added = pe.header(next).image_size - pe.header(base).image_size;
    print(f"{added / 4096} additional pages");
    ok(())
}
```

```text
19 additional pages
```

### `uefi.with_pci`

Enable the [PCI inventory](../kernels.md#collect-pci-devices) on a linked kernel. Compatible with ordinary, paged and ACPI-enabled images. Reapplying this option is harmless. The adapter reserves 76 KiB in the boot record and copies up to 256 conventional configuration snapshots from [UEFI PCI I/O](https://uefi.org/specs/UEFI/2.10/14_Protocols_PCI_Bus_Support.html). Firmware may omit devices. Check [native.pci_inventory](native.md#inspect-a-pci-inventory) after handoff.

## Select a timer entry

Use [rustv-os --timer](../kernels.md#run-periodic-jobs) to check a source callback. This example constructs an image with two stub symbols to inspect the layout without booting the image.

```rustv playground
use std elf;
use std pe;
use std uefi;

fn main() -> result<unit> {
    let code = elf.Part(".text",6,16,hex"31c0c3b878000000c3",0);
    let symbols = [elf.Symbol("collect",1,2,0,1,0,3),elf.Symbol("timer",1,2,0,1,3,6)];
    let file = elf.relocatable64(62,true,[code],symbols,list<elf.Relocation>())?;
    let app = uefi.link_acpi(file,"timer","collect","")?;
    let timed = uefi.with_timer(app);
    let image = pe.parse(uefi.application(timed,uefi.defaults(),b"")?)?;
    if pe.header(image).image_size > 0 { print("timer image"); }
    ok(())
}
```

```text
timer image
```

### `uefi.with_timer`

Select ACPI PM timer polling for an entry compiled with the matching System V convention. This requires ACPI capture. Use [uefi.link_events](#link-a-timed-device-entry) for a timed device entry. Repeated selection is idempotent. The stack reservation is 96 bytes including the three outgoing arguments and a private 64-byte state span.

The entry receives the usual framebuffer, boot record and workspace followed by an unsigned signal and a writable state span. On signal `~0`, call [native.timer_open](native.md#test-a-timer-handoff) and return the setup word with the port in bits 0–15, width in bits 16–31 and 1 in the upper 32 bits. Thereafter the signal is the raw counter. Return `native.timer_control` with status 0–127 or a positive tick distance in the low 32 bits and 2 in the high 32 bits. A missing timer, malformed setup or stalled poll stops with status 120.

## Select a serial entry

Use [rustv-os --serial](../kernels.md#run-an-interactive-serial-monitor) to check a RustV callback at build time. At the lower level, mark a linked program as a serial handler before writing the image. This example builds a callback that immediately returns a stop word with zero output. It inspects the image without executing it.

```rustv playground
use std elf;
use std pe;
use std uefi;

fn main() -> result<unit> {
    let code = elf.Part(".text",6,16,hex"b800000200c3",0);
    let start = elf.Symbol("handler",1,2,0,1,0,6);
    let file = elf.relocatable64(62,true,[code],[start],list<elf.Relocation>())?;
    let program = uefi.link(file,"handler")?;
    let serial = uefi.with_serial(program);
    let app = uefi.application(serial,uefi.defaults(),b"")?;
    let image = pe.parse(app)?;
    if pe.header(image).image_size > 0 { print("serial image"); }
    ok(())
}
```

```text
serial image
```

### `uefi.with_serial`

Select a polling COM1 adapter. Enabling it changes the entry convention. Only use a callback compiled for that convention. The linker cannot check its machine-level signature. This option can be combined with the firmware inventory and page setup options. Applying it twice has the same effect as applying it once.

After optional paging, the adapter passes the three standard spans, a 64-bit [event word](native.md#handle-a-serial-event) and a writable output span of 4,096 bytes using the x86-64 System V calling convention. The 64-bit return value is the result of `native.serial_control`. The output span is cleared before every call. The stack reservation includes 4,128 bytes for output and arguments. The workspace persists until the program stops.

## Select a disk entry

Use [rustv-os --ata](../kernels.md#read-a-second-disk) to check the RustV kernel signature. To assemble a PE image from a lower-level entry, select the callback convention before writing it. Here the callback returns zero immediately.

```rustv playground
use std elf;
use std pe;
use std uefi;

fn main() -> result<unit> {
    let code = elf.Part(".text",6,16,hex"31c0c3",0);
    let start = elf.Symbol("handler",1,2,0,1,0,3);
    let file = elf.relocatable64(62,true,[code],[start],list<elf.Relocation>())?;
    let program = uefi.with_ata(uefi.link(file,"handler")?);
    let image = pe.parse(uefi.application(program,uefi.defaults(),b"")?)?;
    if pe.header(image).image_size > 0 { print("disk image"); }
    ok(())
}
```

```text
disk image
```

### `uefi.with_ata`

Select a polling adapter for read-only access to the primary ATA master. This is idempotent and compatible with ACPI, PCI and paging. The standalone adapters share code space and have different signatures. `uefi.application` rejects a program with both selected. Use [uefi.link_io](#link-a-combined-console-and-disk-entry) for the combined callback.

The x86-64 System V entry takes the ordinary three spans, a task word, a read-only pair of sectors and a report word. The four extra stack arguments are the task, pair address, pair length (1,024) and report. Use [native.ata_event](native.md#handle-an-ata-transfer) to interpret them and return the 64-bit result of `native.ata_control`. The linker cannot verify a machine-level signature. The adapter reserves 1,056 stack bytes for the sectors and arguments.

## Link a VirtIO disk entry

Use [rustv-os --virtio-block](../kernels.md#read-a-virtio-disk) for a source callback. This example links a stub that returns zero and checks the position of the object after the device page.

```rustv playground
use std elf;
use std uefi;

fn main() -> result<unit> {
    let code = elf.Part(".text",6,16,hex"31c0c3",0);
    let stop = elf.Symbol("stop",1,2,0,1,0,3);
    let obj = elf.relocatable64(62,true,[code],[stop],list<elf.Relocation>())?;
    let program = uefi.link_virtio(obj,"stop","","")?;
    if uefi.summary(program).entry == 12288 { print("queue adapter"); }
    ok(())
}
```

```text
queue adapter
```

### `uefi.link_virtio`

Link a disk entry with optional ACPI and identity-paging callbacks, using empty strings to omit either. The EFI application reserves one device code page and two nine-page banks above the requested kernel stack. The boot record includes both banks in the total stack reservation. Use a dedicated entry with no additional device or fault callbacks.

After the three usual spans the machine ABI passes a mutable 36 KiB staging span, a physical address, queue entry count, capacity in sectors, expected used index, requested LBA and transport report. Return the result of [`native.virtio_control`](native.md#read-a-virtio-block-queue). The physical address identifies the separate DMA bank. Keep ACPI and page setup separate from the entry.

## Link a combined console and disk entry

Use [rustv-os --serial --ata](../kernels.md#browse-a-disk-over-serial) for a checked source entry. Lower-level callers can link an object already compiled for the combined callback. This example inspects an image with a minimal stop callback. The extra loader page moves the start of the object code from `0x2000` to `0x3000`.

```rustv playground
use std elf;
use std pe;
use std uefi;

fn main() -> result<unit> {
    let code = elf.Part(".text",6,16,hex"b800000200c3",0);
    let start = elf.Symbol("stop",1,2,0,1,0,6);
    let file = elf.relocatable64(62,true,[code],[start],list<elf.Relocation>())?;
    let program = uefi.link_io(file,"stop","","")?;
    let image = pe.parse(uefi.application(program,uefi.defaults(),b"")?)?;
    if is_some(pe.offset(image,uefi.summary(program).entry,6)) { print("device image"); }
    ok(())
}
```

```text
device image
```

### `uefi.link_io`

Link the object or archive with the named device entry, ACPI collector and page setup callback. Use an empty string for either optional setup function to omit it. All selected entry addresses must be distinct. You may add `uefi.with_pci`. The image builder rejects attempts to override this convention with `uefi.with_ata` or `uefi.with_serial`.

The machine entry receives the three normal spans followed by the task, sector pair address and length, report, packet address and length. The sector pair is read-only and contains two 512-byte sectors. The packet is cleared before each call. Use the first 4,096 bytes for serial output and the last eight for the command slot. See [the device helpers](native.md#handle-serial-input-and-disk-reads-together) to decode events and produce a control word. These six extra stack arguments, both buffers and padding use 5,200 bytes of the configured stack. The linker cannot validate a machine-level signature.

## Link a timed device entry

Select at least one device. This example links two stub symbols and inspects the reserved space without booting the image.

```rustv playground
use std elf;
use std pe;
use std uefi;

fn main() -> result<unit> {
    let code = elf.Part(".text",6,16,hex"31c0c3b878000000c3",0);
    let symbols = [elf.Symbol("tables",1,2,0,1,0,3),elf.Symbol("events",1,2,0,1,3,6)];
    let object = elf.relocatable64(62,true,[code],symbols,list<elf.Relocation>())?;
    let app = uefi.link_events(object,"events","tables","",true,false)?;
    let keys = uefi.link_keyboard(object,"events","tables","",false,false)?;
    let mouse = uefi.link_mouse(object,"events","tables","",false,false)?;
    if uefi.summary(mouse).entry != uefi.summary(keys).entry { return err("pointer layout"); }
    if uefi.summary(keys).entry != uefi.summary(app).entry { return err("loader size changed"); }
    let image = pe.parse(uefi.application(app,uefi.defaults(),b"")?)?;
    if pe.header(image).image_size > 0 { print(int_text(uefi.summary(app).entry)); }
    ok(())
}
```

```text
12291
```

### `uefi.link_events`

Link the device entry, a required ACPI collector and an optional page setup name, then select the serial and ATA ports with two booleans. The extra loader page is reserved before relocation. To add PCI inventory use `uefi.with_pci`. The standalone timer, serial and ATA selectors cannot override this entry.

The machine entry receives the three usual spans, then the task, sector pair address and length, report, packet address and length, and raw count. The 1,024-byte pair survives each callback. In the 4,168-byte packet, the first 4,096 bytes hold output, the next eight hold an optional disk command and the final 64 hold the timer state. The loader clears output and command bytes before each call. Including private words, arguments and padding, it reserves 5,280 stack bytes.

Task `~0` asks the entry to initialize the clock with [native.timer_open](native.md#test-a-timer-handoff). The first sample follows UART setup and any initial disk identification. For subsequent calls use [native.poll_event and native.poll_control](native.md#wait-for-a-device-or-a-deadline). The high 32 bits of the response give the timer distance. The low 32 bits select transmission, an ATA request, waiting or exit. Use [the source driver](../kernels.md#combine-input-with-a-deadline) to generate the adapter and type-check the kernel signature.

### `uefi.link_keyboard`

Link the same timed adapter with a polling keyboard. The booleans still select serial and disk. Passing `false,false` gives a keyboard and clock alone. Use [native.keyboard_present](native.md#read-the-pc-keyboard) before opening the clock, then decode reports with `native.poll_keyboard`. The loader reads the keyboard after a successful clock setup. It uses no controller configuration commands. Use [rustv-os --keyboard](../kernels.md#read-a-pc-keyboard) for a checked entry.

### `uefi.link_mouse`

Link the same entry with the keyboard and a PS/2 mouse. The booleans select COM1 and primary ATA. Before returning a valid clock descriptor on task `~0`, check `native.keyboard_present`. The loader enables the second port, negotiates a packet format and starts reporting. Use [native.poll_mouse](native.md#read-a-pc-mouse) for later calls. The stack reservation and kernel offsets stay the same. Use [rustv-os --mouse](../kernels.md#read-a-pc-mouse) for a checked adapter.

## Link an exception handler

Use [`rustv-os --faults`](../kernels.md#stop-on-a-kernel-fault) for a source kernel. The low-level linker accepts a complete object with trusted setup and reporting functions. This example reserves the loader page with three one-byte symbols and checks the entry layout without running the image.

```rustv playground
use std elf;
use std uefi;

fn main() -> result<unit> {
    let part = elf.Part(".text",6,16,hex"c3c3c3",0);
    let names = [elf.Symbol("entry",1,2,0,1,0,1),elf.Symbol("install",1,2,0,1,1,1),
        elf.Symbol("report",1,2,0,1,2,1)];
    let obj = elf.relocatable64(62,true,[part],names,list<elf.Relocation>())?;
    let devices = uefi.Devices(false,false,false,false,false);
    let program = uefi.link_faults(obj,"entry","","","install","report",devices)?;
    print(int_text(uefi.summary(program).entry));
    ok(())
}
```

```text
12288
```

### `uefi.Devices`

Select the serial, ATA, timer, keyboard and mouse entry options in that order. Mouse input implies keyboard input. Both require a timer. Timed entries require an ACPI collector. Select five false values for the ordinary kernel entry.

### `uefi.link_faults`

Supply the object or archive, entry, ACPI collector, page setup, descriptor builder, fault reporter and device options. Use an empty name for an unused collector or page setup. All named functions must have distinct addresses in executable sections of the selected object. The linker checks names and addresses. The caller is responsible for matching the entry types.

The descriptor builder takes `(native.Buffer data, int base, int first)`. Return 1 after [building the tables](native.md#prepare-x64-exception-tables) with a 12-byte vector stride, stacks at `base+12288` and 69,632 bytes per stack including the guard. For paged kernels use [`native.x64_fault_map`](native.md#map-exception-stacks-and-draw-a-report). The loader installs the tables after ACPI capture and before page setup.

The reporter takes `(native.Buffer video, native.View boot, native.View frame, native.Buffer message)`. The frame holds 192 bytes in [RustV exception order](native.md#inspect-an-x64-fault). Write the message into the supplied 1,024-byte buffer and return its length. A length above 1,024 suppresses emulator output. The source command generates this adapter for you.

## Link a sleeping kernel

Use [`rustv-os --interrupts`](../kernels.md#sleep-between-interrupts) for a source kernel. This example places four stub symbols to inspect the link layout without booting the code.

```rustv playground
use std elf;
use std uefi;

fn main() -> result<unit> {
    let part = elf.Part(".text",6,16,hex"c3c3c3c3",0);
    let names = [elf.Symbol("entry",1,2,0,1,0,1),elf.Symbol("read",1,2,0,1,1,1),
        elf.Symbol("install",1,2,0,1,2,1),elf.Symbol("report",1,2,0,1,3,1)];
    let obj = elf.relocatable64(62,true,[part],names,list<elf.Relocation>())?;
    let program = uefi.link_interrupts(obj,"entry","read","","install","report",true)?;
    let routed = uefi.link_io_apic(obj,"entry","read","","install","report",true)?;
    if uefi.summary(program).entry != uefi.summary(routed).entry { return err("different layout"); }
    print(int_text(uefi.summary(program).entry));
    ok(())
}
```

```text
16384
```

### `uefi.link_interrupts`

Pass an x64 ELF object or archive, entry, ACPI collector, optional page setup, descriptor builder, fault reporter and a keyboard flag. Pass an empty string to keep the firmware page tables. The callbacks follow [the fault adapter](#link-an-exception-handler) except for two changes.

1. A page setup callback must include the [xAPIC window](native.md#decode-a-returning-interrupt).
2. The entry receives `(native.Buffer video, native.View boot, native.Buffer work, int report, int ticks)`. Decode the final two words with `native.interrupt_event`. At opening, require `native.interrupt_hardware` with the same keyboard choice. Return a word from `native.interrupt_control`.

The loader reserves one device page and one fault page before the linked code. Timed polling, serial and ATA handoffs have incompatible entry contracts.

### `uefi.link_io_apic`

Use the same entry, ACPI capture, page, exception and keyboard arguments as
`uefi.link_interrupts`. If you install new page tables, build them with
[`native.x64_io_apic_map`](native.md#resolve-isa-interrupt-routes).
On the opening call, validate [`native.io_apic_plan`](native.md#resolve-isa-interrupt-routes)
with the same keyboard setting. If the kernel wants to sleep, return that
plan on the opening call only. Later waits return 128. Every callback
can stop with a status of 0 through 127.

The opening plan uses byte 0 for 128, bytes 1–3 for the timer and bytes
4–6 for the optional keyboard. Each slot holds a 16-bit unmasked control
word and an eight-bit low selector in little-endian order. Unused bytes
are zero. The loader checks selectors and control bits before programming
the controller. The [source adapter](../kernels.md#route-interrupts-through-the-io-apic)
supplies this protocol.
