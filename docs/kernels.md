# Boot a RustV kernel

Build a freestanding x86-64 program that draws a report in the framebuffer after leaving firmware boot services. Its [source](../examples/os/boot_card.rv) includes a tiny bitmap font. The memory figures and colored cells come from the running machine.

![A RustV kernel showing conventional memory, workspace, display dimensions and the firmware memory map](assets/boot-card.png)

## Build the boot report

Use an x86-64 Linux checkout with the [source toolchain](toolchain.md). This builds a host command and a file named `BOOTX64.EFI`. It leaves the host’s boot configuration alone.

```sh
make compiler-os
mkdir -p build/esp/EFI/BOOT
build/rustv-os examples/os/boot_card.rv -o build/esp/EFI/BOOT/BOOTX64.EFI
```

To build this tool without Cargo, run `make compiler-os-standalone`.
Move the entire `build/standalone-sdk` directory together. Its
`rustv-os` uses the adjacent `rustv` command when there is no `rustv1`.

The Linux SDK also includes `rustv-os` beside `rustv1`. To build the [command](../examples/os/compile.rv) separately, run `rustv1 build examples/os/compile.rv -o rustv-os` and supply `--compiler /path/to/rustv1` if the compiler is elsewhere.

To customize the status line, supply a short file with `--resource`. The example displays up to 49 bytes. Its font covers Latin letters, digits, spaces and a few punctuation marks. A different kernel can use the same resource for arbitrary data up to 32 MiB.

```sh
printf 'HELLO FROM THE RESOURCE FILE' > build/message.txt
build/rustv-os -r build/message.txt examples/os/boot_card.rv -o build/esp/EFI/BOOT/BOOTX64.EFI
```

## Share a binary record

The [temperature display](../examples/os/scope.rv) plots a file of readings after boot. A [desktop program](../examples/os/scope_data.rv) makes the file. Both use one [packed declaration](../examples/os/samples.rvp), with explicit byte order, two bit fields in the same byte and an array of signed 24-bit millidegree values.

```text
packed struct Samples(32) {
    u16be marker at 0;
    u16le sequence at 2;
    msb(0, 3) version at 4;
    lsb(0, 4) count at 4;
    u24be color at 5;
    i24le readings[8] at 8;
}
```

Generate the desktop helpers, make the sample file and build a boot disk. The commands below use a checkout. In an extracted Linux SDK, run `mkdir -p build` in place of `make compiler-os` and invoke `./rustv-os` and `./rustv1` from the kit root. Keep the generated files under `build/`.

```sh
make compiler-os
build/rustv-os --emit-layout hosted examples/os/samples.rvp -o build/host_samples.rv
build/rustv1 run build/host_samples.rv examples/os/scope_data.rv -- build/samples.bin
build/rustv-os examples/os/scope.rv examples/os/samples.rvp --paging --stack 65536 \
    --resource build/samples.bin -o build/scope.img
```

[Run the disk in QEMU](#run-in-qemu) using `build/scope.img`. The demo produces 144 readings in 576 bytes. To use a recorded series, pass the path to a UTF-8 CSV file after `build/samples.bin` on the `build/rustv1 run` line. Use headers `label,value` and 2 to 256 data rows. Each value is a temperature between −100 and 150 °C. The display validates every frame, including the reserved bit and unused array elements, before drawing. The plot fits the range of this capture.

The host gets a `Samples` record, `size_Samples()`, `read_Samples` and `write_Samples`. In the kernel, the reader takes a `native.View` and the writer takes a `native.Buffer`. The writer checks all values before changing any byte. It preserves gaps, so start with cleared storage to keep reserved bits zero. See [`std packed`](api/packed.md) for the complete grammar, dynamic access and signed-width limits.

Pass up to 32 record declarations across the `.rvp` files alongside the `.rv` sources. To use a record as a field, declare it earlier in the same file. `rustv-os` generates the freestanding helpers in its temporary build directory. For a standalone archive or to inspect the generated code, use `build/rustv-os --emit-layout native examples/os/samples.rvp -o build/kernel_samples.rv` and compile that file alongside the kernel instead. Give each record a distinct name. Use one generated variant per program.

## Describe a partition table

The [partition declaration](../examples/os/partition.rvp) describes a 512-byte boot sector with four primary slots. Each slot contains two three-byte addresses. The [image builder](../examples/os/legacy_data.rv) uses those types to write a sample disk with FAT12 volumes in slots 1 and 4. The middle two slots are empty.

```sh
make compiler-os
build/rustv-os --emit-layout hosted examples/os/partition.rvp -o build/host_partitions.rv
build/rustv1 run build/host_partitions.rv examples/os/legacy_data.rv -- build/legacy.raw
```

Read a sector with `read_BootSector(data, 0)`. After matching `some(header)`, `header.slots[3].start` is the LBA of slot 4 and `header.slots[3].last.sector` is its last sector number in the legacy address. The generated writer checks each field before changing the buffer. The first 440 bytes and bytes 444 and 445 belong to no field and survive a write.

A successful decode only checks that all the bytes are present. Validate the signature, partition types and extents before using them. The sample checks the result with [`disk.mbr`](api/disk.md#build-and-inspect-a-small-disk). A kernel can use [`native.mbr_table`](api/native.md#inspect-primary-mbr-slots) and `native.mbr_entry` for the same checks.

The [packed record API](api/packed.md#embed-one-record-in-another) also lets a tool read or update an individual field by name. For the start of the last slot, use `slots[3].start` with index zero. See [the UEFI partition format](https://uefi.org/specs/UEFI/2.10/05_GUID_Partition_Table_Format.html) for the legacy and protective MBR layouts.

## Pack named boot files

Repeat `--file NAME=PATH` to package several files. The name to the left of the first equals sign is the relative path inside the kernel's archive. The right side names a regular file on the build host. Quote the whole argument if it contains spaces. The example kernel displays the contents of `boot/message.txt` on the status line.

```sh
printf 'TWO FILES LOADED' > build/message.txt
printf 'scale=2\n' > build/display.conf
build/rustv-os --checksum --file boot/message.txt=build/message.txt \
    --file etc/display=build/display.conf examples/os/boot_card.rv -o build/boot.img
```

The [archive writer](api/initrd.md) builds an uncompressed `newc` archive by default. `--checksum` selects the `crc` variant with a 32-bit additive sum per file. The 32 MiB budget includes headers and padding. Missing parents count toward the 1,024-entry limit. You can also build just the archive, inspect its contents, then attach the unchanged bytes with `--resource`.

```sh
build/rustv-os --checksum -f boot/message.txt=build/message.txt \
    -f etc/display=build/display.conf -o build/files.cpio
build/rustv1 build examples/os/inspect.rv -o build/inspect
build/inspect --initrd build/files.cpio
build/rustv-os -r build/files.cpio examples/os/boot_card.rv -o build/boot.img
```

In a kernel, pass `native.boot_resource(boot)` to [`native.initrd_find`](api/native.md#read-named-boot-files) and read the matching entry with `native.initrd_data`. Both names and contents borrow the existing memory. To enumerate files, validate once with `native.initrd_count`, start at offset zero and follow each entry's `next` field. The reader uses a 16 KiB name table on the stack during validation.

## Read a FAT volume after boot

[Cabinet](../examples/os/cabinet.rv) uses the [native FAT reader](api/native.md#browse-an-in-memory-fat-volume) on bytes already in memory. Build a separate data volume with [the example writer](../examples/os/cabinet_data.rv). It contains seven files and fits in 64 KiB. The outer boot disk still has its own GPT and EFI system partition.

```sh
make compiler-os
build/rustv1 run examples/os/cabinet_data.rv -- build/survey.fat
build/rustv-os examples/os/cabinet.rv --paging --stack 65536 \
    --resource build/survey.fat -o build/cabinet.img
```

[Boot the disk](#run-in-qemu) using `build/cabinet.img`. The viewer lists up to eleven entries. Each row has a directory marker or a byte count. Names over 34 bytes use the short alias to keep the row on one line.

![Cabinet listing the root of the survey volume](assets/cabinet.png)

To preview one file, put the data volume and an entry path inside a [named archive](#pack-named-boot-files). The example removes a final line break from the path. Set it to a folder to list that directory instead.

```sh
printf '%s\n' 'Survey notes/Morning report.txt' > build/entry.txt
build/rustv-os examples/os/cabinet.rv --paging --stack 65536 \
    --file image=build/survey.fat --file path=build/entry.txt -o build/report.img
```

The viewer reads up to 512 bytes. An invalid UTF-8 prefix switches to a hex preview of up to 128 bytes. The kernel reads the supplied volume without a heap, firmware calls or a storage driver. The boot resource limit is 32 MiB including any archive overhead. For a larger volume, call the same functions from a native library with a borrowed view.

## Build a boot disk

Choose an `.img` output to get a complete GPT disk with an EFI System Partition and two matching allocation tables. The host command uses [`std disk`](api/disk.md) and [`std fat`](api/fat.md), then reads the application back before committing the output file.

```sh
build/rustv-os examples/os/boot_card.rv -o build/boot.img
build/rustv1 build examples/os/inspect.rv -o build/inspect
build/inspect build/boot.img
```

The default image is 66 MiB. The 64 MiB FAT32 partition starts at sector 2048 and contains `/EFI/BOOT/BOOTX64.EFI`. One MiB at each end leaves room for the protective MBR, primary GPT and backup GPT. The [inspector](../examples/os/inspect.rv) prints partition bounds, table status, cluster counts and the EFI relocation count. Use `--table-only` for a disk with unformatted partitions, `--volume` for a bare FAT volume or `--files-only` to skip the boot application check. It reads regular files up to 128 MiB and leaves them unchanged.

Use `--volume-mib` to select a partition size from 33 to 126 MiB. The disk and partition identifiers default to separate random UUIDs. For repeatable disk assembly, provide both with `--disk-id` and `--partition-id`, using distinct hyphenated GUIDs. Choose new identifiers for disks that will coexist. Disk options apply only to `.img` output.

## Run in QEMU

Use QEMU with an x64 OVMF firmware pair. The following paths are common on Debian. The firmware variables use a temporary snapshot, and the virtual disk is a read-only view of `build/esp`. Close the window when the report appears.

```sh
qemu-system-x86_64 -nodefaults -machine q35,accel=tcg -cpu max -m 256M \
  -nic none -no-reboot -vga std -display gtk -serial none \
  -drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,unit=1,snapshot=on,file=/usr/share/OVMF/OVMF_VARS_4M.fd \
  -drive if=virtio,format=raw,readonly=on,file=fat:build/esp
```

To boot the raw disk, replace `file=fat:build/esp` on the last line with `file=build/boot.img`. This exercises the partition table and filesystem in the image itself. Keep the disk read-only during the test.

For an automated run, `make check-os` uses GNU timeout, the same QEMU machine and no display window. Set `RUSTV_OVMF_CODE` and `RUSTV_OVMF_VARS` to change the firmware paths. The tests cover graphics, headless operation, archive linking, a raw GPT disk, the boot report and the freestanding memory and array operations. A normal image has no QEMU port writes. The test command adds `--emulator` and attaches a debug console and exit device. A trace of `EK` indicates that the adapter reached EFI entry and then the kernel call. The debug exit status is twice the low seven bits of the return value plus one.

## Sleep between interrupts

Try [Pulse](../examples/os/pulse.rv) on the QEMU q35 PC described above. The green row advances once per ten timer deliveries. Press a key to add an amber mark. Hold a key to check repeat suppression. Escape stops the example.

```sh
make compiler-os
mkdir -p build/pulse/EFI/BOOT
build/rustv-os --interrupts --keyboard --paging --workspace 4096 --stack 65536 \
    examples/os/pulse.rv -o build/pulse/EFI/BOOT/BOOTX64.EFI
```

![Pulse showing 25 green timer marks and the five key presses in RUSTV](assets/pulse.png)

Use the [QEMU command](#run-in-qemu) with `build/pulse` as its FAT directory. For a timer alone, omit `--keyboard`. This kernel stops after 100 delivered ticks.

```rustv
use native;

fn kernel(native.Buffer video, native.View boot, native.Buffer work,
    native.Interrupt event) -> option<int> {
    if event.ticks == 100 { return some(0); }
    none()
}
```

The [opening event](api/native.md#decode-a-returning-interrupt) runs once. Return `none()` to sleep again, or `some(0)` through `some(127)` to stop. The loader uses `STI` immediately followed by `HLT`. A hardware stub saves the report, acknowledges the device and returns with `IRETQ`. RustV code runs on its normal stack with interrupts disabled. Keep callbacks short. A slow callback can coalesce timer edges or lose input. Use the [PM timer](#run-periodic-jobs) for elapsed time.

By default this path takes ownership of PIT channel 0 and the legacy interrupt controllers on the boot processor. It selects a divisor of 11,932 (about 100 Hz) and vectors 32 and 33. It requires an enabled xAPIC at `0xfee00000` and a legacy PIC declared by ACPI. An optional translated PS/2 keyboard needs the firmware's 8042 flag. The reference target is QEMU with OVMF. Test in a disposable guest. See [I/O APIC routing](#route-interrupts-through-the-io-apic) for another delivery path. x2APIC and physical boards are unqualified.

`--interrupts` includes ACPI capture and [fault handling](#stop-on-a-kernel-fault). Pair it with `--paging` for guarded stacks. The adapter rejects `--timer`, `--mouse`, `--serial` and `--ata`, which use polling callbacks. Emulator logs include `I` after arming the controller. A failed setup returns 120.

## Route interrupts through the I/O APIC

Run [Pulse](../examples/os/pulse.rv) with the same callback and keyboard
decoder. Add `--io-apic` to change how the interrupts reach the processor.

```sh
build/rustv-os --interrupts --io-apic --keyboard --paging \
    --workspace 4096 --stack 65536 examples/os/pulse.rv -o build/routed.img
```

The adapter reads [ISA interrupt overrides](api/native.md#resolve-isa-interrupt-routes)
from the ACPI tables. In particular, IRQ0 may arrive on input 2. The
adapter also applies the specified polarity and trigger mode. The timer
still arrives as vector 32 and a key as vector 33. Both legacy PICs and
the local virtual-wire input stay masked. A delivered device interrupt
ends with one local APIC acknowledgement.

This path targets a quiescent QEMU q35 guest with one 24-input I/O APIC
at `0xfec00000`, a local xAPIC at `0xfee00000` and ISA devices. It checks
that all inputs start masked and idle. Use the normal `--interrupts` path
for the legacy PIC. Neither adapter starts secondary processors. The
routed build requires `--interrupts` and rejects the same polling flags.

For a disposable boot test, run the timer and keyboard checks in both modes.

```sh
make compiler-os
build/rustv1 run tests/programs/kernel/uefi_qemu.rv \
    tests/programs/kernel/uefi_faults.rv -- --interrupts
```

In emulator builds `R` means the loader read back the routed entries.
`I` marks readiness for the first interrupt. The keyboard check sends a
press and release, then requires another eight timer deliveries. A test
image using `--emulator` writes to QEMU debug ports. Run it only in QEMU.

### Check a machine with two controllers

For a custom kernel, [match the measured register banks to firmware](api/native.md#select-an-interrupt-controller-and-processor)
before selecting a physical destination. For example, an input numbered 24
can be the first pin on a second I/O APIC. Retain the processor's ACPI UID
separately from its APIC ID.

Run `make check-os-interrupt-banks` on Linux with OVMF and a QEMU build
that supports `microvm,ioapic2=on`. The test reads the firmware table and
both version registers on a stopped two-processor microvm. It programs
the masked first and last pin of each bank for different processors, reads
both words back and checks them in a [RustV kernel](../tests/programs/kernel/native_banks.rv)
under the q35 UEFI loader. Success prints status 76 and trace `EK`.
This checks register selection and encoding. The built-in `--io-apic`
interrupt handler still uses the single-controller q35 path above.

## Run periodic jobs

Boot [Cadence](../examples/os/cadence.rv) to watch three jobs share a hardware timer and the [cooperative queue](#run-cooperative-jobs). Use the [QEMU command](#run-in-qemu) above after building the application.

```sh
make compiler-os
mkdir -p build/esp/EFI/BOOT
build/rustv-os --timer --paging --stack 65536 --workspace 4096 \
  examples/os/cadence.rv -o build/esp/EFI/BOOT/BOOTX64.EFI
```

Each lane starts on the same clock. Jobs run every 50, 100 or 200 ms for 3.2 seconds. A tall bar indicates a completed turn. A short grey mark indicates a skipped period. Try changing the first period in `period`. Keep `SPAN` equal to 64 of the shortest periods so the chart still has 64, 32 and 16 slots.

A timer kernel takes the usual three spans and a [tick](api/native.md#schedule-a-kernel-callback). For a small example, save this source as `build/wait.rv` and substitute it for `examples/os/cadence.rv` above. The program waits one second before stopping.

```rustv
use native;

fn kernel(native.Buffer video, native.View boot, native.Buffer work, native.Tick tick) -> native.Alarm {
    if tick.first { return native.wake_at(1000000000); }
    if tick.now < tick.deadline { return native.timer_stop(1); }
    native.timer_stop(0)
}
```

Time zero is the first sample after firmware exit. All deadlines use that origin and nanoseconds. For periodic work use `native.periodic` with the previous scheduled time. That keeps the original phase after slow turns. In a queue, call `native.work_advance(queue,tick.now)` before dispatch. Use `native.work_stats` to find the next absolute deadline once the ready queue is empty.

`--timer` implies `--acpi`. It accepts source kernels with optional `--pci` and `--paging`. Use a [timed device entry](#combine-input-with-a-deadline) to include `--serial` or `--ata`. The standalone timer adapter reserves 96 bytes of stack and does not borrow space from the workspace. It reads an aligned System I/O [ACPI PM timer](https://uefi.org/specs/ACPI/6.6/04_ACPI_Hardware_Specification.html) identified by the [fixed ACPI description table](https://uefi.org/specs/ACPI/6.6/05_ACPI_Software_Programming_Model.html). No firmware timers, interrupts or register writes are needed.

The loop polls with interrupts disabled and consumes a CPU while waiting. It resamples long waits about every half second. Keep callbacks short. A 24-bit counter at 3,579,545 Hz reaches half a cycle in about 2.34 seconds. A delay that long can make the next reading ambiguous. An entire missed wrap is undetectable. This is elapsed time while running, with no calendar, suspend or preemption support.

With `--emulator` the debug trace adds `T` after `K` on successful setup. Missing or unsupported hardware, inconsistent samples, an invalid response or a poll that exhausts 16,777,216 attempts stops with status 120. A setup or polling failure adds `C`. Tests cover QEMU with OVMF. Physical hardware remains unverified.

## Combine input with a deadline

Enable `--timer` and either `--serial`, `--ata` or both. You can also enable the [PC keyboard](#read-a-pc-keyboard). A single callback handles elapsed time, input and completed reads. The loader probes only the requested devices. The ACPI counter and firmware requirements are the same as for [periodic jobs](#run-periodic-jobs). The adapter reserves 5,280 stack bytes.

```rustv
use native;

fn kernel(native.Buffer video, native.View boot, native.Buffer work, native.Tick tick,
    native.IoEvent event, native.View sector, native.Buffer out) -> native.IoReply {
    let w = native.writer();
    if tick.first { return native.io_until(native.io_wait(w),2000000000); }
    if event.serial != none() { return native.io_exit(w,0); }
    if tick.ready { return native.io_exit(w,1); }
    native.io_until(native.io_wait(w),tick.deadline)
}
```

Build this example with `--timer --serial`. It stops on serial activity or after two seconds. Use [`native.io_until`](api/native.md#wait-for-a-device-or-a-deadline) to schedule another absolute deadline. An ordinary reply cancels the previous one. A long wait can span several hidden samples.

| What woke the kernel | What to inspect |
| --- | --- |
| First call | `tick.first` and the result of disk identification, a serial opening or an empty event, in that order of precedence. |
| Serial activity | `event.serial` contains a byte, line error or continuation. |
| Disk completion | Check `event.disk` and its fault code before using the sector. |
| Keyboard input | `event.keyboard` carries a byte and any controller errors. |
| Timer alone | `tick.ready` is true and all three input fields are empty. A previously identified drive is still available. |

A device event can coincide with an expired deadline. Check `tick.ready` and `tick.late` on every call. Output drains and disk transfers run to completion before the next call. They can delay a deadline. Without `--serial`, return an empty writer. A rejected device reply stops with status 121 before sending bytes. Timer setup and sampling failures use 120 and UART hardware failures use 123.

### Time laps with Split Clock

[Split Clock](../examples/os/splits.rv) records up to 48 lap marks in memory and exports them through COM1. A display is optional. This build also reads a comparison table from sector zero of a separate ATA disk. The [layout](../examples/os/splits.rvp) generates both the host writer and the kernel reader.

```sh
make compiler-os
mkdir -p build/esp/EFI/BOOT
build/rustv-os --emit-layout hosted examples/os/splits.rvp -o build/goals.rv
build/rustv1 build build/goals.rv examples/os/split_goals.rv -o build/split-goals
build/split-goals build/goals.raw
build/rustv-os --timer --serial --ata --paging --stack 65536 --workspace 4096 \
  examples/os/splits.rvp examples/os/splits.rv -o build/esp/EFI/BOOT/BOOTX64.EFI
```

Use the [QEMU command](#run-in-qemu) with `-serial stdio` in place of `-serial none`. Add these three options to the command to attach the reference disk under a temporary snapshot.

```sh
-device isa-ide,id=channel \
-drive if=none,format=raw,snapshot=on,id=goals,file=build/goals.raw \
-device ide-hd,drive=goals,bus=channel.0,unit=0
```

In the serial terminal, press **S** to start or pause and **L** to mark a lap. The six most recent laps appear on the display. A mint marker means you reached the lap at or before its cumulative target. Gold means later. Pausing excludes time until the next start. **R** resets the session. **Q** stops the kernel. Use **C** before quitting or resetting to export the table.

Save just the CSV, starting with `lap,elapsed_ns,lap_ns`, to `build/laps.csv`. Run `build/split-goals build/goals.raw build/laps.csv` while QEMU is closed to use those times on the next boot. The writer checks the numbering, cumulative nanoseconds and each lap duration. The kernel checks the signature, CRC-32 and increasing targets. An absent or invalid table leaves free timing available. For a standalone stopwatch omit `--ata` and the reference disk.

## Read a PC keyboard

Use `rustv-os --keyboard` to receive physical key presses and releases after firmware exit. The flag enables the [timer and device callback](#combine-input-with-a-deadline). Add `--serial` for COM1 or `--ata` for disk reads. You can enable both. With just the keyboard, the opening event has no device data.

Save this as `build/key.rv`. It waits up to 30 seconds for Escape. A timeout returns status 2. Every other key keeps the original deadline.

```rustv
use native;

fn kernel(native.Buffer video, native.View boot, native.Buffer work, native.Tick t,
    native.IoEvent event, native.View data, native.Buffer out) -> native.IoReply {
    let w = native.writer();
    let keys = native.region(work,0,40);
    if t.first {
        if !native.keyboard_init(keys) { return native.io_exit(w,1); }
        return native.io_until(native.io_wait(w),30000000000);
    }
    if let some(key) = native.read_key(keys,event) {
        if key.code == 1 && key.pressed { return native.io_exit(w,0); }
    }
    if t.ready { return native.io_exit(w,2); }
    native.io_until(native.io_wait(w),t.deadline)
}
```

```sh
mkdir -p build/esp/EFI/BOOT
build/rustv-os --keyboard build/key.rv -o build/esp/EFI/BOOT/BOOTX64.EFI
```

Use the [QEMU command](#run-in-qemu) and focus its window. `--emulator` enables the test exit and trace ports. The keyboard marker is `B`, immediately after timer setup (`T`). See [the QEMU test](../tests/programs/kernel/native_keyboard.rv) for an editing session using `native.key_for_line` and `native.line_step`. See [the decoder](api/native.md#decode-a-pc-keyboard) for physical codes and US character mapping.

The target is an x86 PC with a firmware-configured [8042 controller](https://wiki.osdev.org/I8042_PS/2_Controller) and translated [scan set 1](https://wiki.osdev.org/PS2_Keyboard#Scan_Code_Set_1). The adapter checks the [ACPI FADT boot architecture flags](https://uefi.org/specs/ACPI/6.5_A/05_ACPI_Software_Programming_Model.html) before enabling port access. Missing support stops the handoff with status 120. Passing the check does not guarantee a connected keyboard. The loader polls ports `0x64` and `0x60`, consumes auxiliary bytes without forwarding them, and leaves controller settings and LEDs alone. USB keyboards need firmware emulation or a separate USB driver. Test on QEMU first.

Read `event.keyboard` to inspect timeouts and parity errors. [native.read_key](api/native.md#read-the-pc-keyboard) handles both and clears held keys on lost input. Keep the 40-byte state separate from the line editor. The callback can receive a timer wake and a key together. Check `t.ready` independently.

### Boot Trailhead

[Trailhead](../examples/os/trailhead.rv) is a packing list, a stopwatch and a device browser. It runs after firmware exit, draws straight into the framebuffer and keeps its state in 4 KiB of workspace.

![A mountain lake beside a seven-item day pack, with Water filter selected](assets/trailhead.png)

Build a disk from the [record layout](../examples/os/trailhead.rvp), [editing logic](../examples/os/trail_model.rv) and display code. In the SDK use `./rustv-os`. The QEMU window needs an 800 × 600 or larger display.

```sh
build/rustv-os --keyboard --serial --pci --paging --emulator \
  --stack 65536 --workspace 4096 \
  examples/os/trailhead.rvp examples/os/trail_model.rv examples/os/trailhead.rv \
  -o build/trailhead.img
qemu-system-x86_64 -nodefaults -machine q35,accel=tcg -cpu max -m 256M \
  -nic none -no-reboot -vga std -display gtk -monitor none -serial file:build/trip.log \
  -device isa-debug-exit,iobase=0xf4,iosize=4 \
  -drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,unit=1,snapshot=on,file=/usr/share/OVMF/OVMF_VARS_4M.fd \
  -drive if=virtio,format=raw,readonly=on,file=build/trailhead.img
```

Focus the window. Press **1**, **2** or **3** to open a page. Tab and the left and right arrows change pages. Esc returns to Pack.

| Page | Keys |
| --- | --- |
| Pack | Move with Up, Down, Home and End. Space checks an item. Press **N** to add, Enter to edit and Delete to remove. In the editor, use arrows and Backspace, then Enter to accept or Esc to cancel. |
| Pack history | **U** or Ctrl+Z undoes a change. **Y** or Ctrl+Y redoes it. Trailhead remembers 64 changes. A new change clears the redo history. |
| Clock | Space pauses or resumes, **L** keeps a mark and **R** resets. The clock continues across pages, keeps the six latest distinct marks and stops at 24 hours. |
| System | Browse the PCI devices with Up, Down, Home and End. |

**Save before quitting.** On Pack, press **S** to send a copy to COM1. Press **Q** and Enter to quit, or Esc to stay. QEMU exits with status 1 for a successful debug exit. No changes go back to the boot disk.

To resume, add `--resource build/trip.log` to the build command. Use a fresh serial file for the next session. Trailhead reads the last complete export from a log up to 1 MiB, including one with firmware output or a later partial save. Only the list is saved.

You can also write your own `pack.txt` and pass `--resource pack.txt`.

```text
[x] Map
[ ] Water filter
[ ] Rain shell
```

Use one row per item with a space after the closing bracket. A plain file can hold up to 32 rows and 1,100 bytes. Each label needs 1 to 28 printable ASCII characters with at least one non-space character. Use LF or CRLF. A single blank line starts an empty list. A zero-byte resource selects the sample list. A malformed list shows a warning and loads the sample.

## Read a PC mouse

Use `rustv-os --mouse` on a PC with a dual-channel [8042 controller](https://wiki.osdev.org/I8042_PS/2_Controller) and a [PS/2 mouse](https://wiki.osdev.org/PS/2_Mouse) on port two. This includes the keyboard and timer. Add `--serial` or `--ata` to keep using either device.

Save the following as `build/point.rv`. It waits 30 seconds for a left click inside the center 320 by 180 panel. A small gold square follows the pointer. A click in the margin leaves the deadline unchanged.

```rustv
use native;

fn mark(native.Buffer video, native.Canvas panel, native.Pointer at, int rgb) -> unit {
    if let some(pixel) = native.canvas_pick(panel,native.Point(at.x,at.y)) {
        let x = if pixel.x == 0 { 0 } else if pixel.x > 318 { 317 } else { pixel.x-1 };
        let y = if pixel.y == 0 { 0 } else if pixel.y > 178 { 177 } else { pixel.y-1 };
        native.canvas_fill(video,panel,x,y,3,3,rgb);
    }
    ()
}

fn kernel(native.Buffer video, native.View boot, native.Buffer work, native.Tick tick,
    native.IoEvent event, native.View data, native.Buffer out) -> native.IoReply {
    let w = native.writer();
    let some(screen) = native.boot_surface(boot) else { return native.io_exit(w,1); };
    let some(panel) = native.canvas_fit(screen,320,180) else { return native.io_exit(w,1); };
    if tick.first {
        if !native.mouse_init(work,0,screen.width,screen.height) ||
            !native.canvas_fill(video,panel,0,0,320,180,0x203954) {
            return native.io_exit(w,1);
        }
        if let some(at) = native.mouse_pointer(native.view(work)) {
            mark(video,panel,at,0xffc54d);
        }
        return native.io_until(native.io_wait(w),30000000000);
    }
    if let some(e) = native.read_mouse(work,event) {
        mark(video,panel,e.before,0x203954);
        mark(video,panel,e.after,0xffc54d);
        let p = native.Point(e.after.x,e.after.y);
        if !e.cancelled && (e.pressed & 1) != 0 && native.canvas_pick(panel,p) != none() {
            return native.io_exit(w,0);
        }
    }
    if tick.ready { return native.io_exit(w,2); }
    native.io_until(native.io_wait(w),tick.deadline)
}
```

```sh
mkdir -p build/esp/EFI/BOOT
build/rustv-os --mouse --emulator build/point.rv -o build/esp/EFI/BOOT/BOOTX64.EFI
```

Run the image in [QEMU](#run-in-qemu) with its standard PS/2 mouse. Avoid adding an absolute USB tablet. Click the gold square to exit. On a solid background you can erase the old position by painting over it. With a more complex [canvas](api/native.md#draw-a-scaled-panel), save and restore the covered pixels.

The loader checks the same ACPI flag as `--keyboard`, inhibits both ports and discards queued firmware input. It checks the second clock before sending any mouse commands, recognizes IDs 0, 3 and 4 and tries the wheel and extra-button sample rates. Setup restores the keyboard and leaves translation and interrupt settings alone. The emulator writes `M` after successful setup. Missing hardware, an unexpected response or an exhausted wait stops startup with status 120. Use `--keyboard` alone when a second port is unavailable.

See [the adapter](api/native.md#read-a-pc-mouse) and [the four QEMU configurations](../tests/programs/kernel/native_mouse.rv). The loader requires an auxiliary source flag in the controller status byte. Direct USB input, interrupts and hot-plug recovery need separate drivers. This path has been tested under emulation.

### Paint a sprite in Finch

[Finch](../examples/os/finch.rv) is a three-frame pixel editor. It runs on a 624 × 384 logical canvas, scaled to the screen by a whole number from one through six. Try it with an 800 × 600 or larger framebuffer. The preview plays frames 1, 2, 3, 2 in a loop. You can edit one frame while the others play.

![Finch showing a teal bird, three poses, four drawing tools and a sixteen-color palette](assets/finch.png)

With QEMU and OVMF installed on x86-64 Linux, run `make check-os-finch` from a source checkout. It tests the editor model and saves five snapshots in the emulator. It compares all three frames before drawing, after the brush stroke, after Undo and Redo, and after copying a frame. A second boot checks recovery from a cut-off save.

Build the [state record](../examples/os/finch.rvp), [editor model](../examples/os/finch_model.rv) and display together. In the extracted SDK replace `build/rustv-os` with `./rustv-os` and `build/rustv1` with `./rustv`. The serial capture is a binary file. Choose a new filename each time you run QEMU so you keep your earlier exports.

```sh
mkdir -p build
build/rustv-os --mouse --serial --paging --emulator \
  --stack 65536 --workspace 102400 \
  examples/os/finch.rvp examples/os/finch_model.rv examples/os/finch.rv \
  -o build/finch.img
qemu-system-x86_64 -nodefaults -machine q35,accel=tcg -cpu max -m 256M \
  -nic none -no-reboot -device VGA,xres=1280,yres=800 -display gtk \
  -monitor none -serial file:build/finch.log \
  -device isa-debug-exit,iobase=0xf4,iosize=4 \
  -drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,unit=1,snapshot=on,file=/usr/share/OVMF/OVMF_VARS_4M.fd \
  -drive if=virtio,format=raw,readonly=on,file=build/finch.img
```

Click inside the emulator to capture the pointer. Choose a swatch and **Fill**, then click the bird’s orange breast. Choose **Line**, drag across the bottom row and release. **Copy Next** replaces the next frame and selects it. Use **Undo** to restore it. Click **Export** to write all three frames.

| Action | Mouse and keys |
| --- | --- |
| Draw | Drag with the left button. Press **D** for pen, **L** for line, **F** for a four-neighbor fill or **E** for eraser. Esc or releasing outside the drawing board cancels the stroke. |
| Color | Roll the wheel to change ink. The middle button samples RGBA, including transparency. Hold the right button to erase with any tool. |
| Animate | Select a thumbnail with **1**, **2**, **3** or the left and right arrows. **C** copies to the next frame. Space pauses or resumes. **G** toggles the grid. |
| History | **U** and **Y**, Ctrl+Z and Ctrl+Y, or the two side buttons undo and redo up to 64 edits across frames. A new change discards the redo path. |
| Export | **S** or Ctrl+S sends a snapshot to COM1. Allow the transfer to finish before closing QEMU. |
| Clear or quit | Delete clears the current frame. **Q** quits. Confirm with a second click or Enter. Esc cancels. Quitting does not export. |

Use [finch_sheet](../examples/os/finch_sheet.rv) to take the last complete, checksum-valid snapshot from the capture. Its input can also be a 48 × 16 PNG or a three-frame [RVAT](api/atlas.md#save-and-load-a-sheet) atlas. The tool reads regular files up to 16 MiB and replaces its output on success.

```sh
build/rustv1 build examples/os/finch_sheet.rv -o build/finch_sheet
build/finch_sheet build/finch.log build/bird.rvat
build/finch_sheet build/bird.rvat build/bird.png
build/finch_sheet build/bird.png build/recolored.rvat
```

To continue editing, add `--resource build/bird.rvat` or `--resource build/finch.log` to the boot build. Convert PNGs to RVAT first. The editor accepts three frames in directory order, each with an original size of 16 × 16, including trimmed frames. Saving writes a single horizontal strip named `finch-0` through `finch-2`. The history and selected tools stay in memory only.

In a game, use `atlas.decode` with the RVAT bytes and [draw each frame](lantern.md#draw-a-trimmed-frame). For a web workflow open the PNG in [Cutline](web-forms.md#pack-sprites-in-cutline), choose **Regular grid** with three columns and one row, and save the repacked sheet.

## Run an interactive serial monitor

Use `--serial` when a kernel should accept commands after leaving firmware services. The [monitor](../examples/os/monitor.rv) can inspect memory totals, list the PCI snapshot and read an in-memory FAT volume. It runs without a display or a heap.

Build the sample data volume and a bootable disk. The command uses the sample from [Cabinet](#read-a-fat-volume-after-boot). In the extracted Linux SDK, create `build` and use `./rustv` and `./rustv-os`.

```sh
make compiler-os
build/rustv1 run examples/os/cabinet_data.rv -- build/survey.fat
build/rustv-os --serial --pci --acpi --paging --emulator \
  --resource build/survey.fat examples/os/monitor.rv -o build/monitor.img
qemu-system-x86_64 -nodefaults -machine q35,accel=tcg -cpu max -m 256M \
  -nic none -no-reboot -vga none -display none -monitor none -serial stdio \
  -device isa-debug-exit,iobase=0xf4,iosize=4 \
  -drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,unit=1,snapshot=on,file=/usr/share/OVMF/OVMF_VARS_4M.fd \
  -drive if=virtio,format=raw,readonly=on,file=build/monitor.img
```

Wait for `rv>`. Enter these commands one at a time. Type paths with spaces directly, without quotes.

```text
info
pci
ls
ls Survey notes
cat Survey notes/Morning report.txt
cat Survey notes/sample.bin
quit
```

The sample binary displays as `\xab\xff\x01#`. The monitor escapes bytes outside printable ASCII and converts line feeds to CRLF. It reads files up to 64 KiB in 512-byte pieces. Commands have a 256-byte limit. Use the arrow keys, Home, End, Delete or Backspace to edit. Ctrl+C cancels a line when the terminal forwards it. Use `quit` to stop. This returns zero from the kernel, so the debug device exits QEMU with host status 1.

### Write a serial kernel

Use this entry signature in a RustV source file. Here the first call greets the user. Later calls echo a byte or stop on `q`.

```rustv
use native;

fn kernel(native.Buffer video, native.View boot, native.Buffer work,
    native.SerialEvent event, native.Buffer out) -> native.SerialReply {
    let w = native.writer();
    if event.opened {
        return native.serial_wait(native.write_bytes(out,w,b"Ready\r\n"));
    }
    if event.errors != 0 { return native.serial_exit(w,1); }
    if let some(c) = event.data {
        if c == 113 { return native.serial_exit(w,0); }
        return native.serial_wait(native.write_byte(out,w,c));
    }
    native.serial_wait(w)
}
```

The first three parameters keep the [ordinary handoff](#understand-the-handoff). The workspace persists between calls. The adapter clears the 4 KiB output buffer on every call. Save any state needed after return in `work`. The output and argument area consumes 4,128 bytes of the configured stack. A [writer](api/native.md#format-into-a-fixed-buffer) checks each append. Use [serial actions](api/native.md#handle-a-serial-event) to wait, continue writing or stop. [Line editing](api/native.md#edit-a-line-of-input) works across calls and rejects a malformed or overflowing command as a unit.

The source command verifies the signature and rejects `--serial` with precompiled inputs. [uefi.with_serial](api/uefi.md#select-a-serial-entry) is the lower-level interface. The adapter polls a [16550-compatible UART](https://www.ti.com/lit/ds/symlink/tl16c550c.pdf) at COM1 (0x3f8). It selects divisor one, 115200 baud with the standard PC clock, eight data bits, no parity and one stop bit. Receive waits are indefinite. A transmit wait has a limit of 1,048,576 polls. Keep handlers short and pace input when sending large replies. No interrupt driver or flow control is installed.

The serial adapter has been tested in QEMU with OVMF. Run the example there. A successful debug trace adds `S` after `K`. A missing port or stuck transmitter produces `U` and status 123. An invalid callback result stops with status 122. `--emulator` enables the debug and exit ports independently of serial I/O.

## Wait for a late device completion

Run a small driver simulation inside the x64 kernel. The [source](../examples/os/device_buffers.rv)
uses [device registers](api/native.md#check-device-registers) for the address,
length and doorbell. Two [DMA slots](api/native.md#track-device-buffers)
share a separate control table. Everything stays inside the workspace
provided at boot. The simulator uses ordinary bytes and never touches a
real device.

```sh
make check-os-standalone
```

The first request times out. The second finishes while the first is
still active. The driver must reject an attempt to reuse the first
slot. When the old completion finally arrives, its data is discarded.
The next transfer gets a new ticket, and a repeated completion for the
previous ticket is rejected. The emulator reports status 29 and trace
`EK` for the completed sequence.

On a real device the transport must establish and protect the mapping.
Wait for the device and synchronize memory before calling
`native.dma_finish`. A cancelled request can remain in flight.

## Replace a file in RAM

[RAM files](../examples/os/ram_files.rv) builds a temporary directory
tree after leaving firmware. The kernel creates `/etc/mode`, writes
`quiet` and opens it for reading. It prepares `/pending` with `verbose`
and calls [`native.ram_replace`](api/native.md#keep-files-in-ram).
An existing reader still sees `quiet`. Opening `../etc/mode` from
`/etc` returns the new contents. Closing the original handle clears
the unlinked file and releases its storage.

```sh
build/rustv-os examples/os/ram_files.rv --emulator -o build/ram-files.efi
```

Run `make check-os-standalone` to exercise this example and the device
buffers example under QEMU. The file example returns status 31 and
trace `EK`. It uses the kernel workspace only. Nothing persists on
the EFI volume after a reboot.

## Mount three filesystems

[Mounted files](../examples/os/mounted_files.rv) gives a kernel one
[path interface](api/native.md#mount-boot-fat-and-ram-files) to three
volumes. The boot archive contains a file named `mode` with the five
bytes `quiet` and a FAT image named `store.img`. The FAT file
`Settings/Room mode.txt` contains the seven bytes `verbose`.
The guest reads them as `/boot/mode` and `/disk/Settings/Room mode.txt`.
It publishes a replacement under `/run/mode` in a private RAM volume.
The old reader keeps its original contents. Both source files stay intact.

Run `make check-os-standalone` on an x86-64 Linux host with QEMU and
OVMF. The [test driver](../tests/programs/kernel/uefi_qemu.rv) creates
the checksummed archive and FAT image with `std initrd` and `std fat`,
boots with paging and a 64 KiB stack and expects status 43 with trace
`EPK`. To reuse a prepared archive named `settings.cpio`, run

```sh
build/rustv-os examples/os/mounted_files.rv --emulator --paging \
    --stack 65536 -r settings.cpio -o build/settings.efi
```

This example serves an in-memory disk image. Use the
[sector reader](api/native.md#stream-a-fat-file-from-disk) to fetch
data from a drive that exceeds the available memory.

## Read a VirtIO disk

The [file reader](../examples/os/disk_file.rv) can open the same GPT partition and FAT file over either ATA or a transitional VirtIO block device. Compile the VirtIO entry and attach the EFI volume as a modern-only device so the guest probes just the data disk.

```sh
make compiler-os
build/rustv1 run examples/os/volume_data.rv -- build/volumes.raw
build/rustv-os --virtio-block --entry virtio_file --paging --stack 65536 \
  --workspace 36864 examples/os/disk_file.rv -o build/virtio.img
qemu-system-x86_64 -nodefaults -machine q35,accel=tcg -cpu max -m 256M \
  -nic none -no-reboot -vga std -display gtk -serial none \
  -drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,unit=1,snapshot=on,file=/usr/share/OVMF/OVMF_VARS_4M.fd \
  -drive if=none,id=boot,format=raw,readonly=on,file=build/virtio.img \
  -device virtio-blk-pci,drive=boot,disable-legacy=on,bootindex=1 \
  -drive if=none,id=data,format=raw,readonly=on,file=build/volumes.raw \
  -device virtio-blk-pci,drive=data,disable-legacy=off,disable-modern=on
```

For a minimal reader save this as `first.rv`. Build with `build/rustv-os --virtio-block --paging first.rv -o build/first.img` and use `first.img` in place of `virtio.img` above.

```rustv
use native;

fn kernel(native.Buffer video, native.View boot, native.Buffer work,
    native.VirtioDisk disk, native.View sector) -> native.VirtioReply {
    if disk.fault != 0 { return native.virtio_exit(60+disk.fault); }
    if disk.opened { return native.virtio_read(0); }
    if native.u16(sector,510) != 0xaa55 { return native.virtio_exit(1); }
    native.virtio_exit(0)
}
```

At discovery, read `disk.sectors` and `disk.entries`. Return `native.virtio_read(lba)` to request one absolute 512-byte sector. A successful response carries `disk.lba` and a borrowed sector. Consume or copy it before returning. An empty window accompanies discovery and every error. Return `native.virtio_exit(code)` after an error or when the job is complete. Exit codes are 0 through 127. Invalid requests stop with code 121. In emulator mode the loader writes `V` to the debug console when entering the transport.

This driver targets a trusted x86-64 QEMU guest after firmware exit. It uses the first matching transitional PCI block function on bus zero, an assigned I/O BAR, queue zero with 4 through 1,024 entries and polling without MSI-X. It assumes coherent identity-mapped memory. It never requests a disk write. It adds 72 KiB above the requested kernel stack for the live queue and a private snapshot. Keep `--serial`, `--ata`, timer, input, interrupt and exception callbacks in separate images. The driver accepts `--pci`, `--acpi` and `--paging`.

See [split queue operations](api/native.md#read-a-virtio-block-queue) for the standalone API and [the object ABI](api/uefi.md#link-a-virtio-disk-entry) for the eight stack arguments.

## Read a second disk

[Disk Survey](../examples/os/disk_survey.rv) boots from a virtual EFI disk and reads a separate ATA drive **after firmware exit**. The two disks have different roles. Changing the data disk needs no rebuild. Use the 64 KiB [sample volume](#read-a-fat-volume-after-boot) for a first run.

```sh
make compiler-os
build/rustv1 run examples/os/cabinet_data.rv -- build/survey.fat
build/rustv-os --ata --paging --stack 65536 examples/os/disk_survey.rv -o build/disk_survey.img
qemu-system-x86_64 -nodefaults -machine q35,accel=tcg -cpu max -m 256M \
  -nic none -no-reboot -vga std -display gtk -serial none \
  -drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,unit=1,snapshot=on,file=/usr/share/OVMF/OVMF_VARS_4M.fd \
  -drive if=virtio,format=raw,readonly=on,file=build/disk_survey.img \
  -device isa-ide,id=channel \
  -drive if=none,format=raw,snapshot=on,id=unit,file=build/survey.fat \
  -device ide-hd,drive=unit,bus=channel.0,unit=0
```

![Disk Survey showing a 128-sector ATA disk, a chart of nonzero byte counts and two checksums](assets/disk-survey.png)

The kernel samples up to 128 sectors evenly, including the first and last. The graph shows how many bytes in each sample are nonzero. The checksums cover the concatenated samples, which include the whole disk only for disks of at most 128 sectors. Supply `--resource sums.bin` to compare against an expected CRC-32 and Adler-32, each four bytes little-endian in that order. Status 69 means a mismatch. Omit the resource for a visual inspection.

### Write a disk callback

```rustv
use native;

fn kernel(native.Buffer video, native.View boot, native.Buffer work,
    native.AtaEvent event, native.View sector) -> native.AtaReply {
    if event.fault != 0 { return native.ata_exit(60 + event.fault); }
    let some(drive) = event.drive else { return native.ata_exit(65); };
    if event.opened { return native.ata_read(drive.sectors - 1); }
    if !native.put_u32(work,0,native.crc32(sector)) { return native.ata_exit(66); }
    native.ata_exit(0)
}
```

Build the source with `rustv-os --ata`. After optional page setup, the adapter sends IDENTIFY DEVICE and calls `kernel` with `opened` set. Check `fault` first. The first successful call provides the identification bytes. Subsequent calls provide the 512 bytes at the requested LBA. Each return asks for a single read or stops with a status between 0 and 127. The source command checks the signature. It rejects precompiled inputs. Adding `--serial` selects the [combined callback](#write-a-combined-callback). You may combine `--ata` with `--acpi`, `--pci` and `--paging`.

Keep persistent data in `work`. The incoming view lasts for one call. A failed transfer supplies an empty view. No further reads are allowed after failure. See [event fields and codes](api/native.md#handle-an-ata-transfer). The adapter reserves 1,056 bytes of stack in addition to the kernel's own stack usage. Use [block ranges](api/native.md#plan-a-byte-range-on-a-block-device) to combine partial sectors. An out-of-range request or invalid reply stops the wrapper with 121. Under `--emulator` the adapter adds `D` to the trace after `K`.

This experimental adapter targets the QEMU primary ATA master on ports `0x1f0` through `0x1f7` and `0x3f6`. It uses programmed I/O, supports LBA28 and LBA48, and requires 512-byte logical sectors. Each polling phase has a limit of 1,048,576 status checks. The limit counts polls, so it gives no wall-clock guarantee. The adapter issues no disk writes. AHCI, NVMe, secondary drives, interrupts and physical hardware are outside the tested configuration.

For the device protocol see the [ATA8-ACS working draft](https://crs.s3lab.io/cs4348/2024/fall/_static/read/hardware/ATA8-ACS.pdf) and [ATA PIO register guide](https://wiki.osdev.org/ATA_PIO_Mode). For the raw entry convention see [uefi.with_ata](api/uefi.md#select-a-disk-entry).

## Find partitions on a disk

The [partition map](../examples/os/volumes.rv) asks for metadata sectors after firmware exit. The work buffer holds both GPT headers and partition tables. Disk contents stay on the data drive. For a 128-slot disk with 512-byte sectors and 128-byte entries, reading both copies takes 67 sector reads and 34,080 bytes of GPT workspace. The display needs another 108 bytes for a name.

```sh
make compiler-os
build/rustv1 run examples/os/volume_data.rv -- build/volumes.raw
build/rustv-os --ata --paging --stack 65536 examples/os/volumes.rv -o build/volumes.img
```

Use the [second-disk QEMU command](#read-a-second-disk). Set the virtio boot file to `build/volumes.img` and the IDE data file to `build/volumes.raw`. The [data generator](../examples/os/volume_data.rv) creates four small FAT12 volumes on a 512 KiB disk. Keep the two disks separate. The sample's EFI system partition holds a text file and has no boot program.

![Four occupied GPT slots, their locations and the status of both GPT copies and the protective MBR](assets/partition-map.png)

The bar spans the disk. Colors match rows in slot order and dark gaps represent space outside partitions. The table lists the first nine occupied slots. ESP means EFI system partition. The small font displays up to 16 characters per name and uses a question mark outside printable ASCII.

Start a [GPT scan](api/native.md#read-gpt-sectors-on-demand) on the opening ATA event. Each subsequent event supplies one whole sector. Reserve the same workspace between calls. On completion, read [partition entries](api/native.md#use-a-gpt-partition) and use `native.gpt_lba` to translate addresses. A partition's slot number need not be consecutive with its neighbors.

The sample stops with status 0 on a clean disk, 2 when reading from the backup, 3 when only the primary is usable and 4 when both tables are valid but the protective MBR is missing or invalid. A reader fault returns 70 plus its code. Two inconsistent valid tables give status 75. No recovery path writes to the disk.

## Open a file on a second disk

[File Reader](../examples/os/disk_file.rv) boots from virtio and reads a file from a separate IDE disk. With the sample below, it opens GPT slot 5, finds `Current/Harbor winds.txt`, and displays the first page. The file stays on the data disk. Only a 512-byte preview and the running CRC-32 are kept.

```sh
make compiler-os
build/rustv1 run examples/os/volume_data.rv -- build/volumes.raw
build/rustv-os --ata --paging --stack 65536 --workspace 36864 \
  examples/os/disk_file.rv -o build/disk_file.img
```

Use the [second-disk QEMU command](#read-a-second-disk) with `build/disk_file.img` for virtio and `build/volumes.raw` for IDE. Expect 116 bytes and CRC-32 `167764F8`.

![File Reader showing the GPT slot, long name, wind readings, number of reads and CRC-32](assets/disk-file.png)

To view a different file, package its path and a decimal GPT slot as small text files. The path uses forward slashes. Omit `slot` when the IDE disk itself is a FAT volume. A trailing CR or LF in the request is ignored.

```sh
printf '2\n' > build/slot.txt
printf 'Logs/Station 01.csv\n' > build/path.txt
build/rustv-os --ata --paging --stack 65536 --workspace 36864 \
  --file slot=build/slot.txt --file path=build/path.txt \
  examples/os/disk_file.rv -o build/station.img
```

The first 544 bytes hold counters and preview data. The rest holds [GPT state](#find-partitions-on-a-disk) until the kernel copies the selected bounds. Then the [FAT stream](api/native.md#stream-a-fat-file-from-disk) reuses the same buffer. A raw FAT volume with 512-byte sectors needs just 3,552 bytes plus the path for this viewer. The firmware handoff, stack, input sector and framebuffer are separate.

In a custom callback, pass the partition start LBA and sector count to `native.fat_stream_begin`. Each request already contains an absolute LBA. On the next ATA event pass `event.lba` and the borrowed sector to `native.fat_stream_feed`. Consume a nonempty chunk before checking for completion or scheduling another read. Never retain the sector between callbacks. Use a stable disk throughout the operation.

A successful read returns status zero. GPT lookup of an empty slot gives 77. A FAT error gives 80 plus the [fault code](api/native.md#stream-a-fat-file-from-disk), including 86 for a missing file. For headless checks, `--file check=PATH` can supply two little-endian 32-bit integers, first the expected size and then the expected CRC-32. A mismatch returns 91. The check covers every byte, including bytes beyond the preview.

## Browse a disk over serial

[Disk Browser](../examples/os/browser.rv) accepts commands on COM1 and reads a second disk after firmware exit. It needs neither a display nor a heap. Keep the [packed state declaration](../examples/os/browser.rvp) next to the source. The compiler generates checked readers and writers for its fields.

```sh
make compiler-os
build/rustv1 run examples/os/volume_data.rv -- build/volumes.raw
build/rustv-os --serial --ata --paging --workspace 40960 --stack 65536 \
  examples/os/browser.rv examples/os/browser.rvp -o build/browser.img
qemu-system-x86_64 -nodefaults -machine q35,accel=tcg -cpu max -m 256M \
  -nic none -no-reboot -display none -serial stdio -monitor none \
  -drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,unit=1,snapshot=on,file=/usr/share/OVMF/OVMF_VARS_4M.fd \
  -drive if=virtio,format=raw,readonly=on,file=build/browser.img \
  -device isa-ide,id=channel \
  -drive if=none,format=raw,snapshot=on,id=unit,file=build/volumes.raw \
  -device ide-hd,drive=unit,bus=channel.0,unit=0
```

Wait for `disk> ` after each command. The first selection spans the entire disk. Try the following commands on the sample image.

```text
map
use 5
ls
ls Current
stat Current/Harbor winds.txt
read 35 26 Current/Harbor winds.txt
crc Current/Harbor winds.txt
use 2
ls Logs
cat Logs/Station 01.csv
quit
```

`ls` and `ls /` list the selected root. `ls DIR` shows names with a file size in bytes or `<DIR>`. A short alias in brackets is an alternative spelling. For example, `stat Current/HARBOR~2.TXT` opens the same file as `stat Current/Harbor winds.txt`. The kernel [walks the directory](api/native.md#list-a-fat-directory-from-disk) one sector at a time and can pause between names to flush the serial buffer.

The 26-byte read gives `North channel    8.4 knots`. CRC-32 for the whole file is `167764f8`. `use 0` returns to the raw disk. A failed lookup preserves the previous selection. `info` includes the number of sector reads. `cat` streams the entire file. For large files start with `stat` and use `read OFFSET COUNT PATH` to limit output. The browser escapes binary data and accepts spaces in paths without quotes. A missing disk leaves the console available. In a normal image `quit` stops the kernel. Close QEMU from the host, or use [emulator mode](#run-in-qemu) for an automated exit.

### Select a primary MBR partition

For a disk with a [master boot record](api/native.md#inspect-primary-mbr-slots), use `mbr` to show the original slot numbers, starting sectors, lengths, hexadecimal types and active flags. `use mbr SLOT` selects a primary partition. The command validates the entire table before changing the selection. It skips empty slots and refuses extended partition containers and protective entries. Use `map` on a GPT disk.

To try both volumes in the [two-partition sample](#describe-a-partition-table), build `legacy.raw` as shown there. In the QEMU command change `file=build/volumes.raw` to `file=build/legacy.raw`. Use the same browser boot disk.

```text
mbr
use mbr 1
ls Records
cat Records/Levels.csv
use mbr 3
info
use mbr 4
cat Read me.txt
crc Read me.txt
use 0
quit
```

After the empty slot 3, `info` still shows slot 1. The file in slot 4 has CRC-32 `173730c5`. Both `use 0` and a fresh boot start with the whole disk.

### Write a combined callback

Selecting both flags requires a source kernel with this signature.

```rustv
use native;

fn kernel(native.Buffer video, native.View boot, native.Buffer work,
    native.IoEvent event, native.View sector, native.Buffer out) -> native.IoReply {
    let mut w = native.writer();
    if let some(disk) = event.disk {
        if disk.fault != 0 {
            w = native.write_bytes(out,w,b"No disk data\r\n");
        } else if disk.opened {
            return native.io_read(w,0);
        } else {
            w = native.write_number(out,w,native.crc32(sector),16,8);
            w = native.write_bytes(out,w,b"\r\n");
        }
        return native.io_serial(native.serial_wait(w));
    }
    return native.io_serial(native.serial_exit(w,0));
}
```

Return a [device action](api/native.md#handle-serial-input-and-disk-reads-together) to select the next operation. An initial disk event follows COM1 setup. The kernel may request one sector at a time. A read completes or faults before the next callback. The loader drains outgoing serial bytes before dispatching an action. Wait for the prompt before sending another command because serial input is polled and long transfers can fill the hardware FIFO.

The adapter uses 5,200 bytes of the configured stack for arguments, sector storage and output. Work persists. In this example, a 40-byte record stores the volume bounds, selection, progress and checksum. The line editor and GPT name buffer fit before byte 1,280. All remaining bytes are available to the GPT and FAT readers. The combined loader adds one executable page before object code. At the object level use [uefi.link_io](api/uefi.md#link-a-combined-console-and-disk-entry) to account for this page during relocation.

## Write a kernel

For an ordinary one-shot entry, define `kernel` with these three parameters, in order. The names are up to you. Every file that uses borrowed buffers needs `use native;`. This example fills the display with gray when one is available and returns a status.

```rustv
use native;

fn kernel(native.Buffer screen, native.View boot, native.Buffer work) -> int {
    let some(info) = native.boot_info(boot) else { return 1; };
    if native.capacity(work) != info.workspace_size { return 2; }
    if let some(s) = native.boot_surface(boot) {
        if !native.surface_fill(screen, s, 0, 0, s.width, s.height, 0x292929) { return 3; }
    }
    return 0;
}
```

Pass one or more `.rv` paths to `rustv-os`. It adds a typed RustV adapter, invokes [`build-lib`](native.md#build-and-runtime) and links the resulting archive in memory. The compiler checks argument and return types. Use integers, fixed-width values, copy records, loops, [native byte windows](api/native.md) and allocation-free math. The compiler still uses its existing Rust backend. There is no hosted process, global heap, console or filesystem in this environment. An arithmetic panic stops the kernel.

For RustV source files, `--entry NAME` selects the function to call in place of `kernel`. The compiler checks its parameters and return type for the selected device. Use this to share a filesystem or renderer between two drivers, as in [the VirtIO example](#read-a-virtio-disk).

To link an existing archive instead, export `kernel` with `export fn`, build it with `rustv1 build-lib kernel.rv -o kernel.a`, then run `rustv-os kernel.a -o BOOTX64.EFI`. A single ELF object also works. The default symbol is `rv_kernel`. Use `--entry NAME` for a different external name. This path requires a trusted object with the exact AMD64 System V calling convention and signature. See [linker limits](api/uefi.md#prepare-an-image-in-memory).

## Understand the handoff

The adapter reads the [EFI system table](https://uefi.org/specs/UEFI/2.11/04_EFI_System_Table.html), requests the current [graphics mode](https://uefi.org/specs/UEFI/2.11/12_Protocols_Console_Support.html), and records the ACPI table address if available. It calls [GetMemoryMap and ExitBootServices](https://uefi.org/specs/UEFI/2.11/07_Services_Boot_Services.html) consecutively, retrying up to three times when the map key changes. It clears the direction flag, disables maskable interrupts and switches to a dedicated stack. Returning from the kernel halts. Add [`--faults`](#stop-on-a-kernel-fault) for a terminal exception handler. There is no scheduler.

The first parameter is a writable view of `pitch × height` pixels, with four bytes per pixel. Use pitch when moving between rows. A machine without a supported direct display gets an empty buffer. The third parameter is a separate zeroed workspace. The image remains live and contains code, globals, resource, map, workspace and stack.

The second parameter starts with a 160-byte header. All fields use little-endian byte order. Addresses are numeric values. Read through the supplied windows and keep their lifetimes within the kernel call.

| Byte offset | Width | Meaning |
| --- | --- | --- |
| 0 | 8 | ASCII `RUSTVOS1` |
| 8, 12 | 4 each | Version 1 and header length |
| 16, 24 | 8 each | Framebuffer address and exposed byte length |
| 32, 36, 40 | 4 each | Width, height and pitch in pixels |
| 44 | 4 | Bytes in memory are RGBX (0), BGRX (1) or no direct display (255) |
| 48, 56 | 8 each | Memory map byte offset within this view and byte length |
| 64, 72 | 8, 4 | Descriptor stride and version |
| 80 | 8 | Last map key, for diagnostics only |
| 88, 96 | 8 each | Relocated image base and in-memory image size |
| 104, 112 | 8 each | Workspace address and byte length |
| 120 | 8 | ACPI root pointer address, or zero |
| 128 | 8 | Kernel stack size in bytes |
| 136, 144 | 8 each | Resource offset within this view and length |
| 152 | 8 | System table address at entry |

Use [`native.boot_info`](api/native.md#inspect-a-boot-record) to read this header. Iterate from zero up to `info.region_count` with `native.boot_region(boot, i)`. For custom decoders, `native.boot_map` exposes the full array with the reported stride. Each descriptor starts with a four-byte kind at 0. Its physical address, virtual address, 4 KiB page count and attributes are eight-byte fields at 8, 16, 24 and 32. The example counts conventional pages (kind 7) without the runtime or special-purpose flags.

## Capture firmware tables

Add `--acpi` when building a RustV source kernel. The boot report replaces its status line with the number of enabled processors, I/O APICs and PCIe configuration windows if the interrupt table is available. Use [Run in QEMU](#run-in-qemu) with `-smp 4` to reproduce this four-processor example.

```sh
printf 'FIRMWARE TABLES AND BOOT FILES LOADED' > build/message.txt
build/rustv-os --acpi --paging --checksum --file boot/message.txt=build/message.txt examples/os/boot_card.rv -o build/boot.img
```

![A boot report with four enabled processors, one I/O APIC, one PCIe window and a message from a named boot file](assets/boot-tables.png)

After leaving boot services, the adapter copies selected tables under the existing firmware translations. The optional page setup happens next. The snapshot occupies 512 KiB of image memory between the resource and the memory map. The image reserves this space as zero-filled memory so the reservation adds no payload bytes to the file. The collector itself adds code. The workspace and kernel signature stay the same.

Use [`native.boot_tables`](api/native.md#inspect-a-firmware-snapshot) to check availability. Look up `b"APIC"` for [interrupt topology](api/native.md#read-interrupt-controllers) and `b"MCFG"` for [PCIe windows](api/native.md#locate-a-pcie-configuration-register). Read the copies even when paging is off. The addresses in the tables are physical numbers. Counting an enabled processor does not start it.

The collector requires the RSDP, directory and each requested table to fit in individual ACPI reclaimable or ACPI NVS descriptors. It assumes the firmware identity mappings used by OVMF and accepts at most 256 directory entries. It skips duplicate physical addresses and child tables that do not fit, have bad checksums or fall outside permitted regions. The selected signatures are `APIC`, `MCFG`, `FACP` and `HPET`. A missing or unusable root leaves the snapshot unavailable. Design a fallback for a missing table. The boot report continues with the memory map.

## Collect PCI devices

Build with `--pci` to include PCI function addresses and configuration snapshots. For a boot report with CPU and device counts, combine this option with `--acpi`. The options work independently.

```sh
printf 'DEVICE INVENTORY AND FIRMWARE TABLES LOADED' > build/message.txt
build/rustv-os --pci --acpi --paging --checksum --file boot/message.txt=build/message.txt examples/os/boot_card.rv -o build/devices.img
```

![Boot report for nine PCI functions, two storage controllers, four MSI-X capabilities and four processors](assets/boot-pci.png)

Use the [QEMU command above](#run-in-qemu) with the new image. For the configuration in the picture, add the following options and set the virtual CPU count to four.

```sh
-smp 4 \
-device pcie-root-port,id=branch,chassis=1,addr=0x09 \
-device virtio-balloon-pci,bus=branch,disable-legacy=on \
-device qemu-xhci,id=xhci,addr=0x08
```

Before the final memory map the boot adapter asks for [UEFI PCI I/O handles](https://uefi.org/specs/UEFI/2.10/14_Protocols_PCI_Bus_Support.html). For each handle, it requests the location and 256 conventional configuration bytes. It reserves 19 pages in memory before the optional ACPI area or memory map and leaves the boot header and resource unchanged. The loader issues no configuration writes.

In a kernel, call [`native.pci_inventory`](api/native.md#inspect-a-pci-inventory) first. Missing firmware support, more than 256 handles or an invalid inventory can leave the result unavailable. A failed individual read reduces `count` below `handles`. Even a complete capture covers only the functions firmware exposed through that protocol.

1. For each index below `count`, get the segment, bus, device and function with `native.pci_location`. Pass the bytes from `native.pci_config` to `native.pci_header`.
2. Look up the class code and identify compatible devices by vendor and device ID. Use [`native.pci_bar`](api/native.md#read-pci-resources) to inspect resource slots. A 64-bit memory BAR occupies two slots. Obtain the size separately before calculating register addresses.
3. Inspect [PCI capabilities](api/native.md#walk-pci-capabilities) and [interrupt tables](api/native.md#decode-interrupt-capabilities). The boot snapshot covers the conventional list. Extended capabilities require a separate view with up to 4 KiB of configuration space. MSI-X vector and pending tables live outside configuration space.

The snapshot is for discovery. Device registers can change after boot. The API does not map device pages, claim resources, start DMA or enable interrupts.

## Print a boot log

The [framebuffer console](api/native.md#write-to-a-framebuffer-console) works before a heap or a filesystem is available. Keep its returned state across calls. The state holds no framebuffer pointer, so each write takes the buffer explicitly.

```rustv
use native;

fn kernel(native.Buffer video, native.View boot, native.Buffer work) -> int {
    let some(screen) = native.boot_surface(boot) else { return 1; };
    let some(start) = native.console(screen, 0, 0, screen.width, screen.height, 2) else { return 2; };
    let mut c = native.console_clear(video, start);
    c = native.console_write(video, c, b"Workspace bytes  ");
    c = native.console_number(video, c, native.capacity(work), 10, 0);
    c = native.console_write(video, c, b"\n");
    if c.failed { return 3; }
    return 0;
}
```

The [inventory kernel](../examples/os/inventory.rv) adds device addresses, processor counts and interrupt capabilities from the firmware snapshot. Build the disk and follow [Run in QEMU](#run-in-qemu) with `build/inventory.img`.

```sh
make compiler-os
build/rustv-os --pci --acpi --paging --stack 65536 examples/os/inventory.rv -o build/inventory.img
```

At 800×600 or larger the example shows up to nine PCI functions. Its compact layout fits eight at 640×480. The footer compares the displayed count with the number of firmware handles. The vector column reports MSI-X table size or MSI capacity. It makes no claim about which interrupts are enabled. A missing display returns 33 to the emulator. A drawn inventory returns 32.

## Reserve a physical range

A [frame pool](api/native.md#allocate-physical-frames) uses two bits per 4 KiB page in a private part of the workspace. A pool for the first GiB needs 65,584 bytes. Firmware can list ranges in any order. The importer excludes gaps, nonconventional memory and pages already occupied by the boot image. It rejects overlapping descriptors in this window. Keep the metadata for the lifetime of the pool and never include the same page in two pools.

```rustv
use native;

fn kernel(native.Buffer screen, native.View boot, native.Buffer work) -> int {
    let some(size) = native.frame_bytes(262144) else { return 1; };
    let pool = native.region(work, 0, size);
    if !native.frame_from_boot(pool, 0, 262144, boot) { return 2; }
    let some(address) = native.frame_alloc(pool, 512, 512) else { return 3; };
    if address % 2097152 != 0 { return 4; }
    if !native.frame_free(pool, address, 512) { return 5; }
    return 0;
}
```

A successful allocation marks pages as owned and returns a physical byte address. This does not create a mapping or allow pointer dereferences. Use `native.region` for writable subranges of existing buffers. The [memory tests](../tests/programs/kernel/native_memory.rv) exercise the allocator against an independent model and then use the map from the running machine.

## Divide the workspace

A small fixed array fits on the kernel stack. Larger data can live in the supplied workspace. Split it into disjoint regions before initializing either allocator. Pass the actual base of the second region so its allocations respect physical alignment. This example uses the first 65,584 bytes for frame metadata and the remaining bytes for a variable-sized buffer.

```rustv
use native;

fn kernel(native.Buffer screen, native.View boot, native.Buffer work) -> int {
    let some(info) = native.boot_info(boot) else { return 1; };
    let some(size) = native.frame_bytes(262144) else { return 2; };
    if native.capacity(work) != info.workspace_size || size > info.workspace_size { return 3; }
    let frames = native.region(work, 0, size);
    let heap = native.region(work, size, info.workspace_size - size);
    if !native.frame_from_boot(frames, 0, 262144, boot) ||
        !native.heap_init(heap, info.workspace + size) { return 4; }
    let some(page) = native.heap_alloc(heap, 4096, 4096) else { return 5; };
    let buffer = native.heap_region(heap, page);
    if page.address % 4096 != 0 || !native.put_u32(buffer, 4092, 42) { return 6; }
    if !native.heap_free(heap, page) { return 7; }
    return 0;
}
```

The [workspace heap](api/native.md#allocate-temporary-buffers-in-a-workspace) supplies writable storage. Its metadata needs a 48-byte header plus 40 bytes per span and any alignment padding. It walks the spans before mutation. Keep it under a single owner and discard any outstanding windows before changing a block. The frame pool already excludes the whole boot image, so the two allocators manage disjoint resources.

## Run cooperative jobs

The [boot log viewer](../examples/os/logbook.rv) uses a [work queue](api/native.md#dispatch-cooperative-jobs) and a [mailbox](api/native.md#pass-messages-through-a-bounded-mailbox). One job reads the boot resource in 17-byte chunks. A second job checks the offsets and displays the UTF-8 stream. The log can be up to 4,096 bytes. Run this example from a source checkout.

```sh
make compiler-os
printf 'Reader ready\nDisplay ready\nInput → mailbox → console\n' > build/log.txt
build/rustv-os examples/os/logbook.rv --resource build/log.txt --paging \
    --stack 65536 -o build/logbook.img
```

[Boot the image in QEMU](#run-in-qemu) using `build/logbook.img`. A three-slot mailbox makes the higher-priority reader wait for space. Transfer a payload with `mailbox_send` before notifying the receiver. Read the oldest payload before `mailbox_release` clears the slot. Signal the sender when space becomes available. The example uses a zero-length final message, which is distinct from an empty mailbox.

For other drivers, keep each dispatch short. Store a state number or buffer offset in its value. Call `work_advance` with a monotonic tick, then `work_next` to select a job. A turn ends with `work_yield`, `work_wait` or `work_finish`. If nothing is ready, inspect `work_stats` for the next deadline. Pending signals are latched across turns. Use a mailbox for events that must stay distinct.

These helpers operate on one owner's buffers. Serialize access from other CPUs and interrupt handlers yourself. The application supplies its clock and event source. Use [timer callbacks](#run-periodic-jobs) to drive deadlines after firmware exit. Dispatch remains cooperative.

## Use four-level paging

By default the kernel continues using firmware translations. On a QEMU x64 guest you can give a source kernel its own address space with `--paging`. The kernel signature stays the same. Build the image and use the raw disk command from [Run in QEMU](#run-in-qemu).

```sh
build/rustv-os --paging examples/os/boot_card.rv -o build/boot.img
```

The adapter calls a RustV [page setup function](api/native.md#set-up-a-paged-efi-handoff) after leaving firmware boot services. It reserves 1 MiB for the tables below the workspace and one 4 KiB unmapped guard page between the workspace and stack. It uses 4 KiB identity mappings, so mapped bytes keep the same numeric addresses.

| Region | Kernel access |
| --- | --- |
| EFI header, constants, boot record, resource, memory map, page tables | Read |
| Adapter and kernel code | Read and execute |
| Globals, workspace and stack | Read and write |
| Direct framebuffer, when present | Read and write with page attribute table index 3 |
| Null page, stack guard and other physical memory | Unmapped |

The setup function checks address width and alignment. The adapter checks for execute-disable support, rejects active five-level paging, PCID or CET, enables `EFER.NXE`, clears global translations, installs the new root in `CR3` and sets `CR0.WP`. The [Intel system programming guide](https://cdrdv2-public.intel.com/922486/325384-092-sdm-vol-3abcd.pdf) describes the page-table format in the paging chapter. This example assumes QEMU's firmware cache settings. Add [`--faults`](#stop-on-a-kernel-fault) to see the failing address on an unmapped access. Firmware and ACPI addresses in the boot record are informational.

Use a QEMU monitor to run `info registers`, `info mem` and `info tlb` after the report appears. In emulator mode a successful handoff prints `EPK` on the debug console. A setup failure prints `EX` and exits with code 124 through the debug device. Without the debug device the failure path halts. The CLI generates the setup function for RustV source files. For custom objects see [`uefi.link_paged`](api/uefi.md#link-a-page-setup-function).

The [table builder](api/native.md#prepare-x86-64-page-tables) also works without booting. It supports ranges of 4 KiB, 2 MiB and 1 GiB leaves, splits, merges and checked permission changes. Use it on separate, inactive table storage. The active arena is outside the kernel's writable workspace.

## Stop on a kernel fault

For a source kernel, add `--faults` to install a handler after firmware exit. Pair it with [`--paging`](#use-four-level-paging) to catch access to the stack guard. The kernel's entry type stays the same.

```sh
build/rustv-os --faults --paging examples/os/boot_card.rv -o build/boot.img
```

Run the disk [in QEMU](#run-in-qemu). A normal boot displays the usual report. An exception draws a register dump and halts. Start with the vector and error code, then check `RIP` and the image-relative offset. For a page fault, the report identifies the access, address and reason. `CR2` may contain a previous address on other vectors. A RustV panic after installation enters vector 255. Its instruction pointer is inside the abort adapter.

Use `--fault-handler` to supply your own display. This flag enables `--faults` too. The [banner example](../examples/os/fault_banner.rv) checks whether a failed write reached the kernel stack guard.

```sh
build/rustv-os --fault-handler --paging examples/os/boot_card.rv examples/os/fault_banner.rv -o build/boot.img
```

Define `fn fault(native.Buffer video, native.View boot, native.View frame, native.View report) -> bool`. Use [`native.x64_fault`](api/native.md#inspect-an-x64-fault) on the saved frame. The last argument contains the finished plain text report. Return `true` after drawing or `false` to request the default screen. Keep the callback small. It has a 64 KiB emergency stack, no workspace and no way to resume the interrupted code. A fault while reporting halts immediately. On a headless guest `video` is empty.

The extra loader code takes one 4 KiB page. Another 284 KiB of memory holds the [descriptor tables](api/native.md#prepare-x64-exception-tables), a latch and four stacks. With paging each stack has an unmapped page below it. The tables become read-only when the new page map takes effect. The handler covers the boot processor. It leaves maskable interrupts disabled and does not schedule tasks or acknowledge devices.

With `--emulator` the debug console prints `F` after installation, `!` on a fault and the report text after the callback. The debug exit value is `96 + (vector & 31)`. Read the report for the full vector. A second fault prints another `!` and exits with 127. Setup rejection prints `X` and exits with 124. Keep the register dump local since it contains addresses. See [the QEMU checks](../tests/programs/kernel/uefi_faults.rv) for an abort, a stack overflow, a recursive fault and a non-maskable interrupt.

## Locate a fault in source

Add `--symbols` when you want the crash screen and the emulator log to identify the interrupted function. The option works with the default screen, a custom handler or a kernel that calls [`native.boot_symbol`](api/native.md#look-up-a-kernel-address) directly.

```sh
build/rustv-os --faults --symbols --paging examples/os/boot_card.rv -o build/boot.img
```

The page-guard check in `make check-os` uses a recursive helper in [the guest fixture](../tests/programs/kernel/native_fault.rv). An example report ends with these lines.

```text
In     dive + 0x55
From   native_fault.rv   line 6
```

The displacement counts bytes from the start of the compiled function. It can change with the compiler and optimization settings. Line 6 is the **function declaration**. The exact expression may have been inlined, and a shared abort path can be outside the recorded functions. In these cases, the original register values and image offset are still available.

Source builds record the final filename component and one-based declaration line where possible. Use short ASCII basenames to keep names readable. A path component with unsupported characters becomes `input-N.rv` using its one-based input position. A file being scanned can contain up to 4 MiB and 262,144 tokens. An object or archive can supply function names and sizes without RustV source. The new table sits before the resource, so [`native.boot_resource`](api/native.md#inspect-a-boot-record) still returns the original bytes. Omit `--symbols` to leave labels out of the image.

Use [`uefi.function_at`](api/uefi.md#find-a-function-by-image-offset) with the same linked program to look up an image offset on the host. Address gaps stay unnamed. Keep debug builds and reports with the source version they describe.

## Set memory limits

Pass values in bytes, in multiples of 4,096. Increase the map budget if firmware reports that the buffer is too small.

| Flag | Default | Range |
| --- | --- | --- |
| `--workspace` | 4 MiB | 0 through 64 MiB |
| `--stack` | 256 KiB | 64 KiB through 8 MiB |
| `--map` | 256 KiB | 4 KiB through 4 MiB |

This is an unsigned development image tested with QEMU and OVMF. Use disposable virtual machines. Hardware boot, Secure Boot signing, changing the display mode, loading additional objects, editing live page tables and enabling interrupts are outside this example.
