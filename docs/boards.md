# Arduino and firmware

Compile a RustV program to a raw flash image or Intel HEX for the [supported AVR boards](api/arduino.md#choose-a-board-and-pin). Start with the LED example, then use the light probe to send a serial capture to a broker.

## Build and check a board file

The [blink example](../examples/arduino/blink.rv) toggles the onboard LED every half second. From a source checkout, build the tool and check the board declarations with the ordinary RustV checker.

```sh
make compiler-arduino
build/rustv1 check --fast --lib examples/arduino/blink.rv
build/rustv-arduino uno examples/arduino/blink.rv build/blink.hex
```

In an installed SDK, use the included [command source](../examples/arduino/compile.rv) with `rustv run examples/arduino/compile.rv -- uno examples/arduino/blink.rv blink.hex`. A `.hex` destination receives Intel HEX. A `.bin` destination receives raw flash bytes starting at address zero. The compiler reports the required memory and publishes the output only after successful compilation. No AVR C compiler or assembler is needed.

### Build without Cargo

The command kit includes the board compiler's libraries. Build the
tool once and keep it alongside the other command tools.

```sh
make compiler-arduino-standalone
build/standalone-sdk/rustv-arduino uno --pins examples/arduino/blink.rv
build/standalone-sdk/rustv-arduino uno examples/arduino/blink.rv build/blink.hex
```

`make check-arduino-standalone` runs the same board tests as
`make check-arduino`, including AVR emulation. On Linux install GNU
`timeout` and `qemu-system-avr` for the emulator checks. The compiler
itself needs neither. See [Line Queue](api/modbus.md#share-a-serial-line)
to route several TCP clients to a serial station from a host application.

## Review wiring before a build

Run `--pins` immediately after the board name. Omit the output file.

```sh
build/rustv-arduino uno --pins examples/arduino/light_probe.rv
build/rustv-arduino uno --pins --settings examples/arduino/preferences.rv
build/rustv-arduino mega2560 --pins --lib core/arduino/avr_settings.rv examples/arduino/preferences.rv
```

The first command reports UART0 on D0 and D1, the mode input on D2, the
light sensor on D14/A0 and PWM on D5. It lists the remaining PWM pins.
Each location gives the source number, line and column. Number sources
from one in command order, counting `--settings` as one library.

For a timed sketch, declaring `millis` or `micros` reserves Timer1 before
`setup`. On the [Uno](https://docs.arduino.cc/resources/pinouts/A000066-full-pinout.pdf),
[classic Nano](https://docs.arduino.cc/resources/pinouts/A000005-full-pinout.pdf)
and Duemilanove 168 that rules out PWM on D9 and D10. On the
[Mega 2560](https://docs.arduino.cc/resources/pinouts/A000067-full-pinout.pdf)
it rules out PWM on D11 and D12. The compiler points to the clock declaration
and the PWM call and suggests a free channel when one is available. Check
the board connections before moving a wire.

A pin review also flags possible sharing, such as sampling A4 while I²C
owns SDA on an Uno. It exits with a failure status so automated builds can
require a review. Normal firmware builds still allow intentional reuse.
Use [`arduino.plan_pins`](api/arduino.md#plan-a-wiring-layout) for a structured
report. The planner cannot detect external wiring or establish electrical
compatibility.

## Keep settings across restarts

The [preferences example](../examples/arduino/preferences.rv) uses a saved
threshold for its LED. On startup D2 selects whether to save A0 as the new
threshold. The default is 512 when the record is missing, incompatible or
out of range. To build the image without writing a device, run

```sh
build/rustv-arduino uno --settings examples/arduino/preferences.rv build/preferences.hex
```

Reserve an exclusive region of EEPROM. The example uses 16 slots starting
at byte zero, so the next available address is 384. Call
`settings_fit(base,slots)` before choosing a layout. You need at least two
slots of 24 bytes each. Keep the base and slot count fixed across restarts.

- `settings_load(base,slots)` returns a `Settings` record. Check `valid`
  and `schema` before reading the eight `u16` words in `values`.
  `slot` is zero-based. `generation` starts at zero and wraps after 65,535.
  `settings_read(base,slot)` inspects an individual slot.
- `settings_save(base,slots,schema,values)` verifies writes and returns
  `false` on a bad region or failed read-back. Saving the same schema and
  values succeeds without changing EEPROM. Saving different data writes
  the next slot. Call it only when needed. Byte writes block the sketch.
- A schema change is an application decision. Read and migrate the last
  record before saving new values. The loader always selects the newest
  complete record regardless of schema.

Byte 0 is the commit marker `0xa5`. Byte 1 is format 1. The schema,
generation and values occupy bytes 2 through 21 as little-endian words.
The last word is the [Modbus CRC](api/modbus.md) of bytes 1 through 21.
The writer clears the destination marker, checks the body and checksum,
then sets the marker last. The previous slot survives an interrupted update.
A checksum detects many accidental changes. It cannot authenticate data.

This assumes a single writer and interruptions confined to the byte being
programmed. Enable suitable reset and brown-out protection for the device.
See Microchip's [EEPROM guidance](https://onlinedocs.microchip.com/oxy/GUID-74F8229E-4C43-4FA0-BE7D-1AA303C6F8A4-en-US-6/GUID-33B45CA0-6DBF-4BC2-A53A-0177831FA698.html)
and [wear distribution note](https://www.microchip.com/en-us/application-notes/an2526).

### Compile an EEPROM sketch from RustV

Use the desktop SDK for a complete EEPROM program. This example reads
the first saved value only when its schema is current. The board compiler
includes the settings routines in the program's memory estimate.

```rustv
use std arduino;

fn main() -> result<unit> {
    let board = arduino.Board::Uno;
    let setup = "fn setup() -> u16 { let saved = settings_load(0,4); " +
        "if saved.valid && saved.schema == 1u16 { return saved.values[0]; } 42u16 }";
    let cycle = "fn cycle(u16 current) -> u16 { current }";
    let app = arduino.compile_sources(board,[arduino.settings_source(),setup,cycle])?;
    let ram = app.static_ram + app.stack;
    print(if ram <= arduino.profile(board).ram { "fits" } else { "too large" });
    ok(())
}
```

```text
fits
```

## Share a board helper

Put reusable declarations in a separate `.rv` file and pass `--lib FILE.rv`
before the sketch. Repeat this option to link multiple files. In a checkout
these two programs use the same source.

```sh
build/rustv-arduino uno --lib core/arduino/avr_settings.rv examples/arduino/preferences.rv build/linked.hex
cmp build/preferences.hex build/linked.hex
```

The [library API](api/arduino.md#link-board-libraries) takes strings in the
same order. Each file brings complete declarations. One namespace and
memory budget cover all files, including the built-in `--settings` input.

## Language subset

- Supply `fn setup()` and `fn cycle()` for a program with no persistent state. To [carry state between readings](#carry-state-between-readings), return a value from `setup` and accept and return the same type in `cycle`. Define helpers before calling them. A helper takes up to eight scalars, fixed arrays or records and returns `unit`, a scalar or a record. Recursive calls are unsupported.
- Use `const LED = 13` for an integer pin or `const MAX: u16 = 1023u16` for a runtime value. Board operations require literal or named constants for pins, channels, rates, modes and I²C device addresses. EEPROM byte addresses may also be computed. Pass a quoted literal to `serial_text`.
- Use `let`, `let mut`, assignments and arithmetic compound assignments. Names cannot shadow a local or constant. Use [branches and patterns](#branch-on-a-reading), `for`, `while`, `loop`, `break`, `continue`, `return` and a final value expression. A value-returning helper must cover all paths.
- Use `+`, `-`, `*`, `/`, `%`, `&`, `|`, `^`, `~`, `<<` and `>>` on `u16`. Arithmetic wraps at sixteen bits. Shift counts are constants from 0 through 15. Division or remainder by zero halts execution. Comparisons are unsigned. Booleans support equality, `!`, `&&` and `||` with short-circuit evaluation.
- Declare a runtime index with `let mut cursor: int = 0;`. On AVR a runtime `int` ranges from 0 through 65,535. It supports arithmetic, `&`, `|`, `^` and comparisons. Overflow and underflow halt execution. Keep larger constant arguments such as baud rates in their board calls.
- The limits are 128 KiB of source, 32,768 tokens, 128 functions, 24 nested blocks and 40 nested expression levels. The browser has smaller [playground limits](playground.md). The board compiler accepts the [math subset](#choose-the-arithmetic-for-a-board-value) below and [`modbus.update_crc`](#read-a-register-station). Other imports, dynamic collections, heap allocation, user-defined interrupts and general host calls are outside this target.

## Keep samples in a fixed array

Use an array of `u16`, `bool` or bounded `int` values. Supply individual elements, repeat a value with `array[0u16; COUNT]` or use `array<bool, 0>[]` for an explicitly empty array. A length is an integer literal or a named constant defined before use. A repeated initializer runs once, even for zero elements.

```rustv
host fn analog_read(int channel) -> u16;
host fn serial_begin(int baud);
host fn serial_u16(u16 n);

const COUNT = 8;

fn mean(array<u16, COUNT> samples) -> u16 {
    let mut sum = 0u16;
    for value in samples { sum += value; }
    sum / 8u16
}

fn setup() { serial_begin(115200); }

fn cycle() {
    let mut samples = array[0u16; COUNT];
    for i in 0..array_len(samples) { samples[i] = analog_read(0); }
    serial_u16(mean(samples));
}
```

A range evaluates its bounds once and excludes the upper bound. Use `for i, value in samples` to get the index and the original value. A loop reading a mutable array takes a snapshot, so updates during the loop do not change later values. An immutable array needs no snapshot. Use a range to read changes as you go.

A constant index outside the array is a compile error. A bad computed index stops the board before the memory access. For a recoverable read, use `let reading = array_get(samples, cursor);` and `option_unwrap_or(reading, 0u16)`. The fallback expression always runs. The same option operations, including `is_some` and `is_none`, work with `to_int` and `to_u16`.

Parameters and locals use static slots initialized on entry. Each scalar and array element takes two bytes, each optional scalar three. Binding an array to another name and passing it to a helper both copy the array. A range reserves four bytes. An array loop reserves another two bytes for a named value. A mutable array snapshot costs the size of the array, unless the value is discarded with `_`. To keep samples between readings, declare the array outside a `loop` inside an entry function or include it in a state record. Check the compiler report for the total including the stack.

## Carry state between readings

Return an initial value from `setup`. The first `cycle` receives that value. Each subsequent call receives the previous return value. For example, this program sends successive sixteen-bit counts at 115200 baud.

```rustv
host fn serial_begin(int baud);
host fn serial_u16(u16 n);
host fn serial_text(text message);

fn setup() -> u16 {
    serial_begin(115200);
    0u16
}

fn cycle(u16 count) -> u16 {
    serial_u16(count);
    serial_text("\n");
    count + 1u16
}
```

Choose `bool`, `u16`, bounded `int` or a flat `copy struct`. Define the record before the functions that use it. A record has up to 64 named fields of those scalar types or fixed arrays of scalars. It needs at least one scalar or array element for storage. This state remembers the last four samples.

```rustv
host fn analog_read(int channel) -> u16;

const N = 4;
copy struct History(array<u16,N> values, int next);

fn setup() -> History {
    History(array[0u16; N],0)
}

fn cycle(mut History history) -> History {
    let sample = analog_read(0);
    if sample <= 1023u16 {
        history.values[history.next] = sample;
        history.next = (history.next+1)%N;
    }
    history
}
```

- Use positional constructors, named fields and array indices. To replace a whole record, assign a constructor, another variable or a helper result. A constructor can read the old fields in any order. For example, `p = Pair(p.right,p.left);` exchanges two values.
- Pass a named record to a helper and bind its return value before selecting fields. Use `mut` to modify the local copy. Return the updated record to keep the changes. Each helper has its own parameter slots and, for a record return, a result slot.
- The two entry functions share one persistent record. `History` above uses ten bytes for its fields. Returning the parameter reuses that storage. Reconstructing a live record from a constructor reserves another record for the intermediate result. Check the reported static and stack totals before increasing a window size.

### Run the rolling meter

[Meter](../examples/arduino/meter.rv) reads A0 every 125 ms. It keeps the eight most recent valid readings and sends CSV over the serial port at 115200 baud. The mean uses the number of available samples while the window fills. The output on D13 switches on at a mean of 640 and off at 384, keeping its previous state in between. A timed-out ADC read leaves the history unchanged. If a cycle runs late, it skips missed slots.

```sh
make compiler-arduino
build/rustv-arduino uno examples/arduino/meter.rv build/meter.hex
```

Hold D2 low during reset to send 64 deterministic samples and then idle. The first four lines are

```csv
sample,raw,mean,low,high,led
1,0,0,0,0,0
2,64,32,0,64,0
3,128,64,0,128,0
```

On Linux, `make check-arduino` compares this output byte for byte to the desktop program. The [desktop test](../tests/programs/arduino/arduino_meter.rv) also checks the window, skipped deadlines and timer and sample counter rollover.

## Branch on a reading

Try this sketch in a serial terminal at 115200 baud. Press a digit to look up a level. The output for `012345` is `1`, `2`, `2`, `3`, `3` and `0` on separate lines. Each iteration polls once. Empty polls, UART errors and other keys leave the loop free for the next event.

```rustv
host fn serial_begin(int baud);
host fn serial_poll() -> u16;
host fn serial_u16(u16 n);
host fn serial_text(text message);

fn setup() { serial_begin(115200); }

fn cycle() {
    let levels = array[100u16,250u16,500u16,750u16,1000u16];
    let key = serial_poll();
    let 48u16..=57u16 = key else { return; };
    let some(index) = to_int(key-48u16) else { return; };
    let label = match array_get(levels,index) {
        some(n) if n >= 750u16 { 3u16 }
        some(n) if n >= 250u16 { 2u16 }
        some(_) { 1u16 }
        none() { 0u16 }
    };
    serial_u16(label);
    serial_text("\n");
}
```

Use `let … else` to exit early with `return`, `break` or `continue`. Each path in the `else` block must exit. A payload in `some(name)` is immutable and costs two bytes of static memory. Use `some(_)` when only presence matters.

- `if`, `else if` and `match` work as statements or values. Give each branch of a value expression one expression of the same type. Only the selected branch runs.
- Match a `bool`, `u16`, bounded `int` or optional scalar. Use `some(name)` and `none()` in separate option arms. For integers, use literals and named constants of the selector's type, `..` and `..=` ranges, or `|` alternatives. Use a final `_` for `int` and whenever unconditional arms leave a gap.
- A guard such as `if n >= 750u16` runs only after the pattern matches. A false guard tries the next alternative, then the next arm. A guard may run more than once. The selector runs once. Budget two stack bytes for the saved selector or three for an option, plus the guard's own work.
- Combine tests in `if let` and `while let` with `&&`. Later tests see earlier bindings. Failed tests skip the rest of the chain. Parenthesize `||` expressions in a chain.

For example, `while let some(x) = array_get(levels,i) && x < 500u16 { i += 1; }` advances a mutable `int` index to the first level at least 500 or the end of the array.

## Read temperature and humidity

The [climate example](../examples/arduino/climate.rv) uses the [SHT3x-DIS protocol](https://sensirion.com/media/documents/213E6A3B/63A5A569/Datasheet_SHT3x_DIS.pdf). It starts a high-repeatability measurement at address `0x44`, waits 20 ms, then reads six octets. It checks the CRC-8 of each two-byte word before sending one SLIP frame at 115200 baud. The payload carries the original temperature word, checksum, humidity word and checksum. Both words are big-endian. Use `wire.decoder(wire.Format::Slip, 6, false)` because the sensor supplies its own checksums.

```sh
build/rustv-arduino uno examples/arduino/climate.rv build/climate.bin
```

Holding D2 low at reset replays three valid readings and two damaged packets, then idles. Only three frames should arrive. The first contains `66 66 93 80 00 A2`, corresponding to 25 °C and about 50% relative humidity. With D2 high, use a sensor at the configured address. A missing acknowledgement, failed read or bad checksum drops that measurement. The next sampling cycle tries again.

## Schedule a reading without blocking

Declare `millis` or `micros` to start a Timer1 clock before `setup`. The first counts milliseconds and wraps every 65.536 seconds. The second counts microseconds and wraps every 65.536 milliseconds. Read often enough that the elapsed time, including any delay between polls, stays below a full counter period. Subtract timestamps with `math.wrapping_sub`. A deadline comparison like `now >= last + 20u16` can fire early at rollover.

```rustv
use std math;

host fn millis() -> u16;
host fn serial_begin(int rate);
host fn serial_writable() -> bool;
host fn serial_put(u16 octet);

fn setup() { serial_begin(115200); }

fn cycle() {
    let mut last = millis();
    loop {
        let now = millis();
        let age = math.wrapping_sub(now, last);
        if age >= 20u16 && serial_writable() {
            last = math.wrapping_sub(now, age % 20u16);
            serial_put(46u16);
        }
    }
}
```

This sends one dot every 20 ms. If a full transmit buffer delays a dot, the next deadline stays on the original schedule. Each call to `cycle` starts with fresh locals. To keep the deadline, put it outside the inner loop as shown here or return it from a [stateful cycle](#carry-state-between-readings).

The compiler reserves two bytes of SRAM and accounts for the interrupt handler on the stack. Timer1 is then unavailable to `analog_write` on D9 and D10 of Uno, Nano and Duemilanove 168, or D11 and D12 of Mega 2560. Digital I/O still works on those pins. A declaration reserves the timer even if the function is unused. Programs with neither clock declaration keep their original startup code.

### Choose the arithmetic for a board value

Begin a file with `use std math;` or `use std math as m;` to use these [integer operations](api/math.md#choose-an-overflow-policy) with two `u16` arguments. Each call compiles to AVR instructions.

| Functions | Result |
| --- | --- |
| `wrapping_add`, `wrapping_sub`, `wrapping_mul` | Keep the low 16 bits. These match ordinary `u16` operators on the board and make wraparound explicit when testing on a desktop. |
| `saturating_add`, `saturating_sub`, `saturating_mul` | Limit the result to 0 through 65,535. |
| `checked_add`, `checked_sub`, `checked_mul` | Return `none()` on overflow or underflow. |
| `checked_div`, `checked_rem`, `checked_div_euclid`, `checked_rem_euclid` | Return `none()` on a zero divisor. |
| `checked_shl`, `checked_shr` | Take a `u16` value and a runtime `int` count. Return `none()` for a count of 16 or more. |

For example, `option_unwrap_or(math.checked_div(total, count), 0u16)` handles an empty sample window. The board subset supports `is_some`, `is_none` and `option_unwrap_or` on the checked results.

## Read a register station

[Register bank](../examples/arduino/register_bank.rv) responds to eight-byte Modbus RTU queries addressed to unit 17. Its four read-only input registers are A0, A1, the successful read count modulo 65,536 and the highest A0 so far. The two channels are sampled in order for every successful function 4 query. This example uses UART0 directly. It has no RS-485 driver enable control.

```sh
make compiler-arduino
build/rustv-arduino uno examples/arduino/register_bank.rv build/registers.hex
make check-arduino
```

Use 9,600 baud, eight data bits, even parity and one stop bit. Select inputs, starting at zero, with quantity four. The [RTU decoder](api/modbus.md#separate-frames-using-silence) and [TCP stream decoder](api/modbus.md#read-a-tcp-stream) also run in the playground.

Hold D2 low at reset to use repeatable samples. The first successful reply contains `113 910 1 113` and the next contains `114 909 2 114`. With the internal pull-up holding D2 high, the program uses the ADC. The demo ignores bad checksums, wrong units, broadcasts and damaged frames. An unsupported function in an eight-byte request returns exception 1. An out-of-range span returns 2 and an invalid count returns 3.

`make check-arduino` boots the firmware in QEMU, supplies queries on the emulated serial port and compares replies with the desktop [Modbus codec](api/modbus.md). Allow the board to finish starting before sending a frame. The test checks serial data and firmware behavior. Timing tolerance, parity on the wire and the analog inputs still need measurement on a physical board.

The board subset accepts `use std modbus as bus;` alongside `use std math;`. Only `bus.update_crc(previous,octet)` from this module runs on AVR. Both arguments and its result are `u16`. Start at `65535u16`. After folding a complete frame including the two checksum bytes, the result must be zero.

### Follow the station on a desktop

Run [Panel Meter](../examples/iot/panel_meter.rv) with no arguments to simulate three reads of the same station on a temporary loopback port. The reader sends transaction numbers 65,535, 0 and 1. The simulated station completes the last one first. The reader handles five-byte chunks and restores request order before printing.

```sh
build/rustv1 run examples/iot/panel_meter.rv
build/rustv1 run examples/iot/panel_meter.rv -- build/avr-registers-uno.out
```

The second command decodes a raw serial reply captured by `make check-arduino`. Pass a file containing exactly one reply to unit 17's four-register request. The input must be binary, with the CRC present. The first reading looks like this.

```text
RTU read request  110400000004f359
A0,A1,count,peak
113,910,1,113
```

The request line shows the eight bytes to send in hexadecimal. Panel Meter does not open a serial port. It rejects replies with invalid checksums, the wrong address or values outside this station’s ten-bit sample range.

## Capture two channels

[Trace](../examples/arduino/trace.rv) reads ADC channels A0 and A1 in sequence. It starts at one pair every 4 ms. At 115200 baud, send `p` to pause after the current packet, `r` to resume, `-` to double the interval or `+` to halve it. The interval stays between 4 and 128 ms. The loop checks for input between outgoing bytes and never overwrites a frame in progress.

For a reproducible capture, hold D2 low at reset. The board sends 256 pairs of triangle waves with a 12-sample offset, then stops transmitting. The Linux emulator test uses this mode. Run `make check-arduino` to write `build/avr-trace-uno.out`, `build/avr-trace-2009.out` and `build/avr-trace-mega2560.out`. QEMU uses an instruction clock for repeatable interrupts. Measured durations in the emulator do not predict physical ADC timing.

Use [`sensors.trace_decode`](api/sensors.md#read-two-adc-channels) to decode a complete recording of up to 1 MiB. For a live connection, use [`sensors.trace_read`](api/sensors.md#process-a-serial-stream) and carry its reader between chunks. The decoder tracks both counter wraps and marks gaps where lines on a chart should stop.

To inspect the individual words, read the capture with [`wire.decoder(wire.Format::Slip, 12, true)`](api/wire.md). Validate each packet length before reading six little-endian 16-bit fields. The wire decoder removes the trailing big-endian CRC-16.

| Byte | Field |
| --- | --- |
| 0 | Sequence number starting at zero, wrapping after 65,535 |
| 2 | Millisecond timestamp at the start of the reading |
| 4, 6 | Channel A and B readings from 0 to 1,023 |
| 8 | Microseconds spent acquiring both readings |
| 10 | Low byte for the interval in milliseconds. Flags `0x1000` for a missed period, `0x2000` for resuming, `0x4000` for demo data and `0x8000` for an input error. |

## Inspect a recording

[Trace Report](../examples/iot/trace_report.rv) reads a complete capture up to 1 MiB. It prints the number of sample pairs, continuous runs and known losses. It also shows the range, first peak index and rising edge count on each input. To try it from the source checkout, run `make check-arduino` and use the Uno recording.

```sh
build/rustv1 build examples/iot/trace_report.rv -o build/trace-report
build/trace-report build/avr-trace-uno.out
build/trace-report build/avr-trace-uno.out --csv > build/readings.csv
build/trace-report build/avr-trace-uno.out --scope > build/recording.txt
```

The CSV includes the raw counter, milliseconds since the start of each run, both ADC values and timing flags. A blank loss count means the number of missing pairs is unknown. Use `--scope` for recordings up to 49,152 bytes. It writes an [RVADC1 transfer](api/sensors.md#read-two-adc-channels) in lines of at most 960 characters.

With a Lantern SDK, open [Trace Scope](lantern.md#inspect-two-sensor-channels) and pass the text as one argument. In a browser, send one line at a time in the game's text box. Keep the final period. The scope checks the entire transfer before replacing the current plot.

```sh
rustv run examples/lantern/trace_scope.rv -- --capture "$(cat build/recording.txt)"
```

## Board operations

Declare only the functions you need. For example, `host fn digital_write(int pin, bool high);` and `host fn analog_read(int channel) -> u16;`. Parameter names can differ. Types and arity must match this table.

| Declaration after `host fn` | Behavior |
| --- | --- |
| `pin_output(int pin)` | Select output mode and disconnect PWM for this pin. |
| `pin_input(int pin, bool pullup)` | Select input mode with optional internal pull-up. |
| `digital_write(int pin, bool high)` | Set a digital level and disconnect PWM. Configure the direction first. |
| `digital_read(int pin) -> bool` | Sample the pin's input register. |
| `analog_read(int channel) -> u16` | Read ten bits using AVCC as the reference. |
| `analog_write(int pin, u16 duty)` | Drive fast PWM at a clock divisor of 64. Zero is continuously low and 255 or more is continuously high. |
| `millis() -> u16` and `micros() -> u16` | Read a [wrapping Timer1 clock](#schedule-a-reading-without-blocking). |
| `serial_writable() -> bool` | Report whether UART0 can accept another byte. |
| `serial_poll() -> u16` | Return 65535 immediately when empty. Otherwise consume one byte. Values 0 through 255 are clean. Higher values carry the byte in the low eight bits and [status flags](https://onlinedocs.microchip.com/oxy/GUID-EC8D3BAB-0B5E-454F-AB6E-6A7C91C6F103-en-US-3/GUID-292AFB57-4F86-4BAB-A5D3-FA137047A790.html) for parity (`0x100`), overrun (`0x200`) and framing (`0x400`). |
| `delay_ms(u16 duration)` and `delay_us(u16 duration)` | Busy-wait for approximately the requested duration at 16 MHz. Instruction overhead matters for short delays. |
| `serial_config(int baud, text format)` | Set UART0 data bits from 5 to 8, parity `N`, `E` or `O`, and 1 or 2 stop bits. Use a three-character literal such as `"8E1"` or `"8N2"`. |
| `serial_begin(int baud)` | Configure UART0 for eight data bits, no parity and one stop bit. |
| `serial_ready() -> bool` and `serial_get() -> u16` | Check for a byte or block for one. Call `serial_begin` or `serial_config` before using UART0. |
| `serial_put(u16 value)`, `serial_u16(u16 value)` and `serial_text(text literal)` | Send the low byte, decimal digits or the literal's UTF-8 bytes. Output can block. Each literal byte costs six bytes of flash. |
| `spi_begin(int hz, int mode)` | Configure MSB-first SPI controller mode 0 through 3 at 125,000 Hz or a power-of-two multiple through 8 MHz. Hardware SS starts high. The application controls chip select. |
| `spi_transfer(u16 value) -> u16` | Exchange the low byte. Returns 65535 on timeout. |
| `i2c_begin(int hz)` | Initialize the two-wire controller at 10, 50, 100 or 400 kHz. Supply Hz. |
| `i2c_start(int address, bool reading) -> bool` | Start or repeat a transaction at an unshifted 7-bit address from 8 through 119. Return whether the device acknowledged. |
| `i2c_write(u16 value) -> bool` | Send the low byte and check the acknowledgement. |
| `i2c_read(bool acknowledge) -> u16` | Request a byte. Pass `false` for the last one. Returns 65535 on failure. |
| `i2c_stop() -> bool` | Request STOP and report completion. I²C operations use bounded polling. |
| `eeprom_size() -> int` | Return the selected board’s EEPROM capacity in bytes. |
| `eeprom_read(int address) -> u16` | Read one persistent byte. A computed address is checked before access. |
| `eeprom_update(int address, u16 value)` | Check the byte address, write the low byte only if it differs and wait for completion. An invalid computed address halts the board. |

SPI, I²C, ADC, PWM and UART use the board's hardware pins and registers. Avoid assigning the same pin to conflicting functions. Check the [ATmega328P datasheet](https://ww1.microchip.com/downloads/en/DeviceDoc/Atmel-7810-Automotive-Microcontrollers-ATmega328P_Datasheet.pdf) or [ATmega2560 documentation](https://www.microchip.com/en-us/product/atmega2560) for the selected package. The [register reader](../examples/arduino/register_reader.rv) checks acknowledgement, uses a repeated START and recovers after an absent device.

## Send a probe capture to a broker

The [light probe](../examples/arduino/light_probe.rv) samples A0 and drives D5. D2 is an input with a pull-up. A low D2 at startup selects fifteen known readings, including bytes that require SLIP escaping. The board adds CRC-16 to each reading. Its normal sampling loop sends a reading approximately every 100 ms at 115200 baud.

[QEMU's Uno model](https://www.qemu.org/docs/master/system/target-avr.html) supports serial output and has limited peripheral emulation. Its unused D2 input reads low in this demo. On Linux, create the sample capture and pass it to the [MQTT node](api/mqtt.md) with a test broker listening on loopback port 1883.

```sh
build/rustv-arduino uno examples/arduino/light_probe.rv build/probe.bin
timeout 2s qemu-system-avr -machine uno -bios build/probe.bin \
    -nographic -monitor none -serial stdio > build/probe.slip
build/rustv1 run examples/iot/sensor_node.rv -- 1883 build/probe.slip
```

The firmware continues to run after sending the trace. The timeout stops the emulator and normally returns 124. The node recovers complete, valid frames from the capture, computes medians of 113, 510 and 913 and checks broker delivery at QoS 0, 1 and 2. Use `-` as the second argument for a binary stream on standard input.

## Graph a climate capture

Run `make check-arduino` on Linux with `qemu-system-avr` and GNU timeout to create `build/avr-climate.out`. To use a real board, capture the [climate example](../examples/arduino/climate.rv) as binary serial data at 115200 baud. Stop at a SLIP frame boundary. The [logger](../examples/iot/climate_log.rv) reads up to 65,536 bytes, checks each packet with [`std sensors`](api/sensors.md) and writes a CSV series for one channel. A bad measurement leaves any previous CSV intact.

```sh
build/rustv1 run examples/iot/climate_log.rv -- sht3x temperature build/avr-climate.out build/temperature.csv
build/rustv1 run examples/iot/climate_log.rv -- sht3x humidity build/avr-climate.out build/humidity.csv
build/rustv1 run examples/web/fieldbook.rv
```

Open the printed loopback URL and upload each CSV to [Fieldbook](../examples/web/fieldbook.rv). The first replayed sample is 25 °C and about 50% relative humidity. For a pipe, use `-` in place of either path. Set the family to `sht4x` only for captures from that family. The two payload formats look alike and their humidity conversions differ.
