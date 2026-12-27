# arduino

Compile RustV for Arduino boards. Import with `use std arduino;`.

[API guide](../../docs/api/arduino.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Choose a board and pin | `arduino.profile`, `arduino.pin`, `arduino.serial` |
| [Review wiring](../../docs/boards.md#review-wiring-before-a-build) and locate conflicts | `arduino.plan_pins` |
| Generate program bytes | `arduino.compile` |
| Link helpers and [persistent settings](../../docs/boards.md#keep-settings-across-restarts) | `arduino.compile_sources`, `arduino.settings_source` |

## Source files

[`arduino.rv`](arduino.rv) [`arduino_avr.rv`](arduino_avr.rv) [`arduino_blocks.rv`](arduino_blocks.rv) [`arduino_control.rv`](arduino_control.rv) [`arduino_pins.rv`](arduino_pins.rv) [`arduino_records.rv`](arduino_records.rv) [`avr_settings.rv`](avr_settings.rv) [View all sources](.)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.arduino`](../../tests/contracts/stdlib/arduino.rv) · [`stdlib.arduino_compile`](../../tests/contracts/stdlib/arduino_compile.rv) · [`stdlib.arduino_math`](../../tests/contracts/stdlib/arduino_math.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.arduino stdlib.arduino_compile stdlib.arduino_math --stage 2
```
