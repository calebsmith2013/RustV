# Board development

`core/source/source.rv` is a public wrapper around `compiler/scanner.rv`, `compiler/integers.rv`, `compiler/escapes.rv` and `compiler/names.rv`. `source.identifier` uses the same reserved words as the compiler. Keep those four inputs in `mk/library.mk`, portable builder, synchronous registry and playground. `core/runtime/source_playground.rv` maps the compiler's indexed text reads to the interpreter's byte primitive. Token ranges use UTF-8 byte offsets and display columns count scalars. A numeric token is still a candidate spelling, even for an unfinished exponent.

`core/firmware/firmware.rv` normalizes disjoint 32-bit byte regions and handles Intel HEX and main-flash UF2 blocks. The opaque type is `firmware.Memory`. The catalog maps an unqualified `Image` to the built-in graphics type. Keep the page budget checks before padding because widely spaced writes can expand a small input.

[Stateful sketches](../docs/boards.md#carry-state-between-readings) use either two unit entries or `setup() -> T` and `cycle(T) -> T`. `core/arduino/arduino_records.rv` checks the pair, parses declarations and lowers record copies. Keep it in the same compiler, playground, bootstrap, target and SDK lists as `arduino_blocks.rv`. The reset loop already carries a scalar in r24:r25. Records share one persistent SRAM slot between the two entries. Helpers copy arguments by value and have private result slots. Constructors targeting live storage stage a full snapshot to preserve field order and old array contents.

Run `make check-arduino` to compare the [state fixture](../tests/fixtures/arduino_state.rv) and [rolling meter](../examples/arduino/meter.rv) with the same programs on the desktop. The state driver calls `cycle` 65 times. The meter emits 64 readings and goes idle. The [window test](../tests/programs/arduino/arduino_meter.rv) recomputes the statistics over 2,048 inputs. The [board contracts](../tests/contracts/stdlib/arduino.rv) cover exact RAM boundaries with and without a constructor snapshot, signature errors and field guards.

`core/arduino/arduino.rv` compiles the [board subset](../docs/boards.md#language-subset), assigns static slots and computes a stack bound including saved arguments, temporaries and return addresses. The helper call graph is acyclic by declaration order. The caller saves scalar arguments on the stack and defers array copies until all scalar expressions finish. A nested call to the same helper cannot clobber an earlier argument. `core/arduino/arduino_blocks.rv` handles statements, arrays and snapshots. A loop reading a mutable array copies it, except when the value is discarded. The compiler counts every slot and snapshot toward SRAM. `int` indices are checked unsigned pairs on AVR. `u16` arithmetic still wraps. A computed EEPROM address is checked before evaluating a write value. `core/arduino/arduino_avr.rv` emits [AVR instructions](https://ww1.microchip.com/downloads/en/devicedoc/AVR-Instruction-Set-Manual-DS40002198A.pdf). It keeps addresses in instruction words until serialization. Mega CALL and JMP use bit 0 of their first word for address bit 16. Keep each playground helper below 32 KiB. The browser checks individual helper files before combining them.

UART selection must consider divider 4095 when both mathematical candidates exceed the register range. Compare the fractional errors before rounding. At 16 MHz the low-end rate is 244.140625 baud, which is within three percent of 238 but outside three percent of 237. The contract suite enumerates all 8192 settings for each generated rate. Run `python3 tools/contracts.py stdlib.arduino --stage 2` after changing a clock or divisor.

The [board contracts](../tests/contracts/stdlib/arduino.rv) decode the limits loaded into r19 and r18 before unsigned AVR comparisons. A direct read, write or EEPROM access must stop on failure. `array_get` must branch around a zero payload and absent flag on success. Replay `python3 tools/contracts.py stdlib.arduino --replay 0` for an empty array or use `--replay 256` to check the first high byte.

Run `python3 tools/contracts.py stdlib.arduino stdlib.arduino_math --stage 2 --cases 1024 --sdk-coverage`.
The second suite compiles sketches using `arduino.compile` and decodes
the result in RustV. Its instruction budget and checked register, stack
and branch targets apply only to those sketches. Include both suites to
measure the board helpers in `core/arduino/arduino_avr.rv`. Keep QEMU as the
independent check on the complete program and boot sequence.

Keep the generated `test_avr_let_else_paths` in that second suite.
Fixed rejection examples reached `_early_exit` in `core/arduino/arduino_control.rv`
only outside trials. In `avr_run` the early path requires a return
before the final instruction and zero stores. The normal path still
requires every address in order. Replay `0` for a failed checked
subtraction and its matching `none()` branch.

Run `python3 tools/contracts.py stdlib.arduino_math --stage 2 --cases 256 --seed 985132 --sdk-coverage`.
`avr_run` also checks the SRAM write sequence for record copies and
statement matches. The test supports at most 64 local bytes, including
the compiler's temporary record for a field swap. Decode the X and Z
post-increments one byte at a time and check initialization before each
load. Test the full snapshot budget separately with `arduino.compile`.
The six input residues in `test_avr_assignment_errors` each select
three invalid sketches.

Run `make compiler-arduino` and `build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/{source,arduino,firmware}.rv`. The compiler tool in `examples/arduino/compile.rv` accepts only file output. Ordinary `check --fast --lib` can also validate board declarations. Check the [SDK examples](../examples/arduino) in `mk/embedded.mk`, `tools/build_portable_sdk.py` and `tools/package_backend.py`.

On Linux with GNU timeout and QEMU's AVR emulator, `make check-arduino` compares 48 arithmetic vectors and the [array fixture](../tests/fixtures/arduino_arrays.rv) against desktop output per machine. It checks nine runtime guards and decodes the light and climate traces. `tests/programs/arduino/arduino_bus.rv` links the same climate sampling code with simulated host functions and checks 71 traces, including each single-bit error in a six-octet reply, failed commands, short reads and STOP recovery. `tests/programs/arduino/arduino_qemu.rv` places the Mega entry points above 128 KiB. The Uno tests also check that division and remainder by zero stop transmission at a known marker. Require the emulator to stay alive until timeout so an early exit cannot masquerade as a stopped board. Pass `build/avr-light-probe.out` as the second argument to `examples/iot/sensor_node.rv` after the loopback port. Expect ADC medians 113, 510 and 913. To cross-check HEX, run `avr-objcopy -I binary -O ihex build/avr-light-probe.bin build/reference.hex` and normalize line endings.

QEMU covers CPU and USART behavior. SimAVR 1.6 also exercised digital output, pull-ups, PWM endpoints, ADC, EEPROM read-back and the no-device I²C path on the three MCU types. For that last case run `build/rustv-arduino uno examples/arduino/register_reader.rv build/register.hex` and `timeout 2s simavr -m atmega328p -f 16000000 build/register.hex`. Expect repeated `No response` output. For an EEPROM loop, check nested `eeprom_update(i, eeprom_read(j))` across byte 255. SimAVR read all 24 test values back on the three chips. Physical pin behavior, timing and transactions with attached SPI and I²C devices remain unverified.

## Linked sources and persistent settings

`arduino.compile_sources` shares one symbol table. `_board_sources` checks
each file's imports and delimiter pairs before rebasing retained tokens.
Source bytes, tokens, memory and routine counts apply to the whole image.
Keep `arduino.compile` on the same path for identical diagnostics on one file.

[avr_settings.rv](../core/arduino/avr_settings.rv) is a firmware input
returned by `arduino.settings_source()`. It uses board host declarations.
Bundle the original text in `bootstrap/synchronous.rs` for compiled programs
and `tools/build_docs.py` before tokenizing SDK helpers. An attachment in a
project must not shadow it. Link it exactly once with `--settings` or
`--lib core/arduino/avr_settings.rv`.

Run `make check-arduino`. The [host test](../tests/programs/arduino/arduino_settings.rv)
replays changed bytes, since an update to an identical cell skips the
physical write. It checks every cut, selected torn bytes, every single-bit
change to the latest slot and generation wrap. This does not model
low-voltage writes to other cells. Use a disposable EEPROM image for the
[rotation fixture](../tests/fixtures/arduino_settings.rv). A separate SimAVR
1.6 check on all four profiles yielded `0 1 2 3 4 5 6 settings ok`.
For example, after the build, run
`timeout 12s simavr -m atmega328p -f 16000000 build/avr-settings-uno.hex`.
The idle loop runs until timeout. Hardware qualification remains open.

## Modbus on boards and desktop

`core/modbus/modbus.rv` implements the PDU checks, four-table simulator, RTU timing and incremental TCP framing. Use the same input corpus through `tests/contracts/stdlib/modbus.rv` on stages 0, 1 and 2. The serial decoder takes silence between characters. `examples/arduino/register_bank.rv` instead samples a wrapping clock at the end of each character, so it adds one character time to both thresholds on a nonempty read.

The host-side `core/modbus/modbus_gateway.rv` uses the same RTU decoder.
A client number identifies a connection, independent of the transaction ID.
A dispatch ticket ends at write acknowledgement. A timeout or write
failure pauses the bus because RTU has no identifier to distinguish a
late response from the next one. Resume only after device recovery and
the quiet interval. Exercise this via `build/rustv run examples/iot/line_queue.rv`
and `python3 tools/contracts.py stdlib.modbus_gateway --stage 2 --cases 256`.
The example uses local TCP and a simulated serial device.

`make check-arduino-standalone` runs the hosted board recipes with
`build/standalone-sdk/rustv` and its sibling `rustv-arduino`. Keep both
drivers in the same kit. The installed command kit has no `rustv1`.
Run the base `make check-arduino` separately to check the hosted drivers.

The AVR compiler accepts separate aliases for `math` and `modbus`. The only board operation from the latter is `update_crc`. `core/arduino/arduino_avr.rv` emits the reflected 16-bit loop directly. `serial_config` sets the UART frame width, parity and stop bits. `tests/contracts/stdlib/arduino.rv` checks all 24 formats. `make check-arduino` compares serial replies against the desktop codec in `tests/programs/arduino/arduino_qemu.rv`. Save the first reply for `examples/iot/panel_meter.rv`, which also checks pipelined traffic with out-of-order responses. The AVR integration reads the guest instruction count through QMP between requests. Wall time alone can leave a partial frame pending under host load. Check exact character gaps, error flags and wraparound independently with `tests/programs/arduino/arduino_station.rv` in the same target.

## Board control flow

`core/arduino/arduino_control.rv` lowers statement and expression branches. Keep it in every list of Arduino module inputs alongside `core/arduino/arduino_blocks.rv`. Pattern misses jump to the next alternative with the original selector in r25:r24 and presence in r20. A guard saves and restores these registers. [AVR POP preserves the flags](https://onlinedocs.microchip.com/oxy/GUID-06C36746-0136-4691-8940-69BFD41FCC56-en-US-1/GUID-64F3D141-2594-4755-9103-550108045801.html) from the last boolean test. Stack estimates include these saves. A routine reserves a two-byte static slot for each named option pattern, so its payload survives nested calls. The compiler checks coverage in blocks of 32 values. Endpoints use 17 bits so 65536 can represent the exclusive end.

`make check-arduino` links the [choices fixture](../tests/fixtures/arduino_choices.rv) against [desktop serial functions](../tests/programs/arduino/arduino_uart.rv) and compares all bytes on three AVR machines. Keep the selector and guard markers so extra evaluations change the trace. `stdlib.arduino_math` independently executes generated pattern tests and rejects scope, coverage and stack errors.

## Wiring reports

[`arduino.plan_pins`](../core/arduino/arduino_pins.rv) calls the same `_parse`
and `_assemble` passes as the firmware path. Clock declarations reserve
Timer1 even without a call. `_clock_issue` can run before the compiler
checks later expressions, so collection must tolerate malformed arguments.
Use `_timer` for PWM and keep the bus assignments in sync with
[the AVR emitter](../core/arduino/arduino_avr.rv). Use first sites per
pad and role to bound diagnostic growth across repeated calls.
[Review mode](../docs/boards.md#review-wiring-before-a-build) treats possible
sharing as an error. Ordinary builds still allow intentional changes of
pin mode. Run `python3 tools/contracts.py stdlib.arduino_compile --stage 2`
and `make check-arduino` for board-specific aliases, timers, source
locations and command output preservation.

## AVR clocks and arithmetic

A `millis` or `micros` declaration selects the interrupt reset path in
`core/arduino/arduino_avr.rv`. Timer1 compare A runs at 16 MHz / 8 / 2000.
Use vector 11 on the [168 and 328P](https://www.microchip.com/content/dam/mchp/documents/MCU08/ProductDocuments/DataSheets/ATmega48A-PA-88A-PA-168A-PA-328-P-DS-DS40002061B.pdf)
and 17 on the [2560](https://www.microchip.com/bin/mchp/product-ds.ATmega2560.pdf).
Read the software count before the latched timer and recheck the low
millisecond byte. Leave interrupts enabled so a compare forces a retry.
Do not depend on a pending flag being cleared on interrupt entry. The
[QEMU Timer16 model](https://github.com/qemu/qemu/blob/master/hw/timer/avr_timer16.c)
and AVR hardware handle flag writes differently. Bound the sub-tick at
TOP if emulation delivers a late compare. Save SREG around the EEPROM
write-enable pair. The handler only touches SREG and r25:r24.

Keep the import parser beside the lexer alias in `core/arduino/arduino.rv`,
expression lowering in `core/arduino/arduino_blocks.rv` and arithmetic emitters
in `core/arduino/arduino_avr.rv`. The manual checks each SDK helper with
comments against the 128 KiB build limit. Board
`math` calls use `u16` data so host tests see the same width. Count
the left operand on the stack and keep checked presence in r20.

Run `make check-arduino`. The [clock fixture](../tests/fixtures/arduino_clock.rv)
compares 256 operand pairs with a full-width reference on three emulators.
Use instruction counting to decouple timer checks from host load.
The UART test waits for a firmware greeting, then exchanges all 256
input bytes one at a time. Real parity and framing errors need hardware.
[Trace](../examples/arduino/trace.rv) sends 256 timed frames per machine.
`tests/programs/arduino/arduino_qemu.rv` checks the words independently, then requires
`sensors.trace_decode` and `sensors.trace_frame` to reproduce the capture.
Allow five seconds for short runs and twelve for timed runs. On a busy
build host a two-second limit could expire before the first UART byte.
`tests/programs/arduino/arduino_timing.rv` links the same loop with simulated pins, ADC,
serial stalls and wrapping clocks. Exercise failures in the middle of a
packet as well as between samples. Hardware timing remains unverified.
