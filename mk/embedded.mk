# SPDX-License-Identifier: GPL-3.0-only
# Freestanding x64 and microcontroller toolchains and emulator checks.

.PHONY: compiler-os check-os check-os-finch
compiler-os: build/rustv-os

build/rustv-os: examples/os/compile.rv build/rustv1 build/sdk.version $(SDK_HELPERS)
	build/rustv1 build $< -o $@

# Use the movable command kit for the host utility and the guest compiler.
# The standalone kit has no sibling rustv1 or project importer.
.PHONY: compiler-os-standalone check-os-standalone
compiler-os-standalone: standalone-sdk
	$(STANDALONE)/rustv build examples/os/compile.rv -o $(STANDALONE)/rustv-os

check-os-standalone: compiler-os-standalone
	$(STANDALONE)/rustv run tests/programs/kernel/uefi_qemu.rv tests/programs/kernel/uefi_faults.rv -- --device-buffers $(STANDALONE)/rustv-os

# Replay the editor model, five exports and interrupted session recovery.
check-os-finch: compiler-os
	build/rustv1 run tests/programs/kernel/uefi_qemu.rv tests/programs/kernel/uefi_faults.rv -- --finch

# QEMU microvm with two emulated I/O APICs and a q35 UEFI test boot.
.PHONY: check-os-interrupt-banks
check-os-interrupt-banks: compiler-os
	build/rustv1 run tests/programs/kernel/uefi_qemu.rv tests/programs/kernel/uefi_faults.rv -- --interrupt-banks

# Optional x86-64 Linux check with OVMF, QEMU and GNU timeout.
check-os: compiler-os
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/buffer.rv tests/contracts/stdlib/elf.rv tests/contracts/stdlib/pe.rv tests/contracts/stdlib/uefi.rv tests/contracts/stdlib/disk.rv tests/contracts/stdlib/fat.rv tests/contracts/stdlib/initrd.rv tests/contracts/stdlib/packed.rv
	build/rustv1 run tests/programs/kernel/uefi_qemu.rv tests/programs/kernel/uefi_faults.rv

.PHONY: compiler-arduino
compiler-arduino: build/rustv-arduino

build/rustv-arduino: examples/arduino/compile.rv build/rustv1 build/sdk.version $(SDK_HELPERS)
	build/rustv1 build $< -o $@

# Optional Linux integration test with GNU timeout and qemu-system-avr.
.PHONY: check-arduino
check-arduino: compiler-arduino
	build/rustv1 run tests/programs/arduino/arduino_pins.rv -- build/rustv-arduino
	build/rustv1 check --fast --lib examples/arduino/blink.rv
	build/rustv1 check --fast --lib examples/arduino/register_reader.rv
	build/rustv1 check --fast --lib examples/arduino/climate.rv
	build/rustv1 check --fast --lib examples/arduino/trace.rv
	build/rustv1 check --fast --lib examples/arduino/meter.rv
	build/rustv1 check --fast --lib examples/arduino/register_bank.rv
	build/rustv1 check --fast --lib core/arduino/avr_settings.rv examples/arduino/preferences.rv
	build/rustv1 check --fast --lib core/arduino/avr_settings.rv tests/fixtures/arduino_settings.rv
	build/rustv1 check --fast --lib tests/fixtures/arduino_clock.rv
	build/rustv1 check --fast --lib tests/fixtures/arduino_arrays.rv
	build/rustv1 check --fast --lib tests/fixtures/arduino_choices.rv
	build/rustv1 check --fast --lib tests/fixtures/arduino_state.rv
	build/rustv-arduino uno examples/arduino/blink.rv build/blink.hex
	build/rustv-arduino uno --settings examples/arduino/preferences.rv build/avr-threshold.hex
	build/rustv-arduino uno --lib core/arduino/avr_settings.rv examples/arduino/preferences.rv build/avr-linked.hex
	cmp build/avr-threshold.hex build/avr-linked.hex
	@set -eu; for board in uno nano duemilanove168 mega2560; do \
	    build/rustv-arduino "$$board" --settings tests/fixtures/arduino_settings.rv "build/avr-settings-$$board.hex"; \
	done
	sed '/^host fn /d' core/arduino/avr_settings.rv > build/arduino-settings.rv
	build/rustv1 test tests/programs/arduino/arduino_settings.rv build/arduino-settings.rv
	sed '/^host fn /d' examples/arduino/climate.rv > build/arduino-climate.rv
	build/rustv1 run tests/programs/arduino/arduino_bus.rv build/arduino-climate.rv
	sed '/^host fn /d' examples/arduino/trace.rv > build/arduino-trace.rv
	build/rustv1 run tests/programs/arduino/arduino_timing.rv build/arduino-trace.rv
	sed '/^host fn /d' tests/fixtures/arduino_choices.rv > build/arduino-choices.rv
	build/rustv1 run tests/programs/arduino/arduino_uart.rv tests/programs/arduino/arduino_once.rv build/arduino-choices.rv > build/avr-choices.ref
	sed '/^host fn /d' tests/fixtures/arduino_state.rv > build/arduino-state.rv
	build/rustv1 run tests/programs/arduino/arduino_uart.rv tests/programs/arduino/arduino_state.rv build/arduino-state.rv > build/avr-state.ref
	sed '/^host fn /d' examples/arduino/meter.rv > build/arduino-meter.rv
	build/rustv1 test tests/programs/arduino/arduino_uart.rv tests/programs/arduino/arduino_meter.rv build/arduino-meter.rv
	build/rustv1 run tests/programs/arduino/arduino_uart.rv tests/programs/arduino/arduino_state.rv tests/programs/arduino/arduino_meter.rv build/arduino-meter.rv > build/avr-meter.ref
	sed '/^host fn /d' examples/arduino/register_bank.rv > build/arduino-station.rv
	build/rustv1 test tests/programs/arduino/arduino_station.rv build/arduino-station.rv
	build/rustv1 run tests/programs/arduino/arduino_qemu.rv
	build/rustv1 run examples/iot/climate_log.rv -- sht3x temperature build/avr-climate.out build/temperature.csv
	build/rustv1 run examples/iot/trace_report.rv -- build/avr-trace-uno.out
	build/rustv1 run examples/iot/panel_meter.rv -- build/avr-registers-uno.out
