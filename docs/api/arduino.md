# Compile RustV for Arduino boards

Use `std arduino` to compile a small, statically allocated subset of RustV directly to AVR instructions. The compiler runs on the host. The resulting program runs without a heap, runtime library or operating system. It starts with interrupts disabled, initializes the stack, calls `setup` once and repeats `cycle`. The board compiler never opens a serial port or writes to a device.

## Choose a board and pin

The Uno's D13 LED is on bit 5 of port B. The onboard LED on the Mega uses a different bit. Look up the pin before choosing an output.

```rustv playground
use std arduino as a;

fn main() -> result<unit> {
    let board = a.Board::Uno;
    let chip = a.profile(board);
    print(f"{chip.chip} with {chip.ram} bytes of RAM");
    for target in [board, a.Board::Mega2560] {
        let led = a.pin(target, 13)?;
        print(f"bit {led.bit}");
    }
    let rate = a.serial(board, 115200)?;
    print(f"divider {rate.divider} gives {rate.actual} baud");
    ok(())
}
```

```text
atmega328p with 2048 bytes of RAM
bit 5
bit 7
divider 16 gives 117647 baud
```

### `arduino.profile`

Select a classic 16 MHz AVR model. The [Arduino AVR definitions](https://github.com/arduino/ArduinoCore-avr/blob/master/boards.txt) give the space available to applications below the bootloader. Verify the chip and clock on your particular board. The Uno R4, Nano Every, Nano 33 and Nano RP2040 use other processors.

| Board variant | Command | Chip | Flash bytes | SRAM bytes | EEPROM bytes |
| --- | --- | --- | ---: | ---: | ---: |
| `Board::Uno` | `uno` | ATmega328P | 32,256 | 2,048 | 1,024 |
| `Board::Nano` | `nano` | ATmega328P | 30,720 | 2,048 | 1,024 |
| `Board::Duemilanove168` | `duemilanove168` | ATmega168 | 14,336 | 1,024 | 512 |
| `Board::Mega2560` | `mega2560` | ATmega2560 | 253,952 | 8,192 | 4,096 |

### `arduino.pin`

Look up a digital pin to get its input register's data-space address, bit number and PWM capability. An out-of-range pin returns an error. D14 through D19 double as A0 through A5 on the three smaller boards. Classic Nano A6 and A7 are analog-only. On the [Mega](https://github.com/arduino/ArduinoCore-avr/blob/master/variants/mega/pins_arduino.h) D54 through D69 double as A0 through A15. Use analog channel numbers starting at zero with `analog_read`.

### `arduino.serial`

Choose a UART divisor for the requested baud rate. The routine considers normal and double speed and prefers normal on ties. The requested rate must be between 1 and 2,000,000 baud. The routine rejects an error above three percent before rounding the returned `actual` rate to the nearest whole baud. On the supported 16 MHz boards, 238 baud is the lowest accepted request. It selects divider 4095 at normal speed and reports 244 baud. Check that the receiving device tolerates the difference.

## Plan a wiring layout

An Uno project needs both a clock and a dimmable output. Choose D5, then
ask which PWM pins could drive another LED.

```rustv playground
use std arduino as a;

fn main() -> result<unit> {
    let sketch = "host fn millis() -> u16; host fn analog_write(int p, u16 value);" +
        "fn setup() {} fn cycle() { analog_write(5,100u16); }";
    let plan = a.plan_pins(a.Board::Uno,[sketch])?;
    for use_site in plan.uses {
        print(f"{use_site.operation} uses {use_site.timer}");
    }
    for pin in plan.free_pwm { print(f"free D{pin}"); }
    ok(())
}
```

```text
millis uses Timer1
analog_write uses Timer0
free D3
free D6
free D11
```

### `arduino.plan_pins`

Pass a board and the same ordered list of sources as `arduino.compile_sources`.
The result contains [wiring and source locations](../api-types.md#arduinowiring).
The planner runs the full board compiler. A compilation failure returns an error.
This includes using Timer1 for PWM when `millis` or `micros` reserves it.
The error identifies both locations and suggests an unused PWM pin when possible.

On success inspect `uses` in source order. Each entry is the first use of a
role on a pad or the declaration of a clock function. Calls reserve both
UART0 lines, all four SPI lines or both I²C lines for the selected bus. A
declaration alone reserves a timer only for the clock. An uncalled helper
and both sides of a branch count. Comments and string literals never count.
The list `free_pwm` excludes occupied pads, including digital reads, and
every timer channel reserved for the clock.

Check `conflicts` for roles that may interfere. Digital reads can observe
other roles. Setting the direction to output before writing GPIO, enabling
PWM or driving SPI SS is allowed. A digital write can set an input pull-up
or drive SPI SS. Other pairs of distinct roles on one pad are reported.
This conservative check cannot tell whether two uses overlap in time.
Review deliberate mode changes and any hardware connected outside the
program. The [`--pins` command](../boards.md#review-wiring-before-a-build)
exits unsuccessfully for any reported conflict.

## Generate program bytes

A host declaration describes a board operation. Compile the two entry functions together. Here `setup` configures D13 as an output and `cycle` drives it high. The second program finds the largest of four samples. Its SRAM total includes both the local array and the copy passed to `peak`.

```rustv playground
use std arduino;
use std bytes;
use std firmware;

fn main() -> result<unit> {
    let code = "host fn pin_output(int pin);\n" +
        "host fn digital_write(int pin, bool high);\n" +
        "fn setup() { pin_output(13); }\n" +
        "fn cycle() { digital_write(13, true); }";
    let program = arduino.compile(arduino.Board::Uno, code)?;
    let flash = program.flash;
    let memory = firmware.image([firmware.Region(0,flash)], none())?;
    let file = firmware.ihex(memory,16)?;
    if firmware.read_ihex(file)? != memory { return err("HEX changed"); }
    print(f"{bytes.len(flash)} bytes of flash");
    print(f"{program.static_ram} static, {program.stack} stack");

    let buffer = "fn peak(array<u16, 4> values) -> u16 { let mut high = 0u16; " +
        "for value in values { if value > high { high = value; } } high } " +
        "fn setup() { let samples = array[44u16, 62u16, 12u16, 17u16]; " +
        "let result = peak(samples); } fn cycle() {}";
    let batch = arduino.compile(arduino.Board::Uno, buffer)?;
    print(f"{batch.static_ram} static, {batch.stack} stack");
    ok(())
}
```

```text
48 bytes of flash
0 static, 2 stack
26 static, 6 stack
```

### `arduino.compile`

Compile one board source string into an `arduino.Program` with raw `flash` bytes and SRAM usage. It reuses the RustV [source scanner](source.md). Syntax and type errors usually include a one-based line and column. The compiler checks the selected board's pins, timers, flash and SRAM. [Firmware files](firmware.md) can carry the byte image to a simulator or programmer.

Check the [board language guide](../boards.md#keep-samples-in-a-fixed-array) for array bounds, [stateful cycles and copy records](../boards.md#carry-state-between-readings), [pattern matching and guarded lookups](../boards.md#branch-on-a-reading), computed EEPROM addresses and the [temperature and humidity example](../boards.md#read-temperature-and-humidity). For repeated measurements, see [wrapping clocks](../boards.md#schedule-a-reading-without-blocking), [board arithmetic](../boards.md#choose-the-arithmetic-for-a-board-value) and [two-channel sampling](../boards.md#capture-two-channels).

## Link board libraries

Compile helper files before the sketch. This small calibration library
limits a value to the Uno's ten-bit ADC range. The sketch calls the helper
from a separate source and checks the SRAM budget. Before adding EEPROM
support, check that its library still fits the compiler's source limit.
The [desktop example](../boards.md#compile-an-eeprom-sketch-from-rustv) shows how to compile the full library.

```rustv playground
use std arduino;
use std text;

fn main() -> result<unit> {
    let board = arduino.Board::Uno;
    let library = "fn clipped(u16 raw) -> u16 { if raw > 1023u16 { return 1023u16; } raw }";
    let setup = "fn setup() -> u16 { clipped(1200u16) }";
    let cycle = "fn cycle(u16 current) -> u16 { current }";
    let used = text.byte_len(library) + text.byte_len(setup) + text.byte_len(cycle);
    let settings = text.byte_len(arduino.settings_source());
    print(if used + settings <= 128 * 1024 { "settings fit" } else { "source too large" });
    let app = arduino.compile_sources(board,[library,setup,cycle])?;
    let ram = app.static_ram + app.stack;
    print(if ram <= arduino.profile(board).ram { "fits" } else { "too large" });
    ok(())
}
```

```text
settings fit
fits
```

### `arduino.compile_sources`

Pass the board and one to 32 source strings in declaration order. Each file
starts with its own optional imports and contains complete declarations.
All files share constants, imports, host declarations and helper names.
Repeat an identical module alias in separate files if needed. An alias
cannot refer to two modules. Define each helper before its first call.

The whole input shares the single-source limits, including 128 KiB of
UTF-8 and 32,768 tokens. The compiler checks delimiters before linking.
A source number in a diagnostic counts from one.

### `arduino.settings_source`

Return RustV source for an EEPROM ring. Put it before the sketch once.
It declares `eeprom_size`, `eeprom_read` and `eeprom_update` and imports
`math` and `modbus`. [Save and recover eight words](../boards.md#keep-settings-across-restarts)
with an application schema and a generation counter.
