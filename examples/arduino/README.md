# Arduino programs

Start with [blink.rv](blink.rv). [Light probe](light_probe.rv) and
[climate](climate.rv) use sensor data. [Register bank](register_bank.rv)
and [register reader](register_reader.rv) illustrate both sides of a
register exchange. [compile.rv](compile.rv) runs on the development host. Its [`--pins` mode](../../docs/boards.md#review-wiring-before-a-build) reviews the sketch without writing firmware.

[Preferences](preferences.rv) saves an ADC threshold to rotating EEPROM
slots. Build it with [the settings library](../../docs/boards.md#keep-settings-across-restarts).

Follow [the board compiler guide](../../docs/api/arduino.md) for the
supported subset and image generation. Use `make check-arduino` with
the [emulator prerequisites](../../PROJECT-CONTEXT/verification.md).
