# SPDX-License-Identifier: GPL-3.0-only
# Local Windows APIs have no dependency on the LDAP or HTTP clients.
WINDOWS_NATIVE ?= build/rustv-native
WINDOWS_BACKEND ?= rustc
WINDOWS_LINKER ?= x86_64-w64-mingw32-gcc
WINDOWS_TARGET ?= x86_64-pc-windows-gnu
WINDOWS_RUNNER ?= wine
WINDOWS_WINDRES ?= x86_64-w64-mingw32-windres
WINDOWS_OBJCOPY ?= x86_64-w64-mingw32-objcopy
WINDOWS_FLAGS := --edition=2024 -D warnings -Coverflow-checks=yes \
    --target=$(WINDOWS_TARGET) -Clinker=$(WINDOWS_LINKER)
WINDOWS_SOURCES := $(addprefix build/windows/,lib.rs accessibility.rs affiliation.rs appearance.rs breaks.rs \
    calendar.rs canonical.rs changes.rs clock.rs collation.rs configuration.rs console.rs desktop.rs \
    dialogs.rs distinguished.rs documents.rs domain.rs domain_profile_changes.rs domain_profile_file.rs \
    domain_profiles.rs dpi.rs \
    effective.rs encoding.rs energy.rs env_file.rs env_schema.rs env_session.rs environment.rs environment_edits.rs \
    environment_layer.rs \
    files.rs filetime.rs folders.rs guid.rs icalendar.rs identity.rs idn.rs ini.rs ini_bindings.rs ini_edits.rs \
    input.rs intervals.rs language_priority.rs languages.rs layout.rs lists.rs locale.rs locations.rs \
    meetings.rs memory.rs merge.rs monitors.rs optional.rs overlay_graph.rs overlays.rs package.rs paper.rs \
    path_list.rs paths.rs policy.rs power.rs power_events.rs \
    process.rs profile.rs recurrence.rs regional.rs regions.rs registry.rs resources.rs scenarios.rs schedule.rs settings.rs \
    storage.rs system.rs tables.rs template.rs text_index.rs timers.rs timezone.rs typography.rs unicode.rs \
    version.rs volume.rs workplace.rs zone_ids.rs)
WINDOWS_CHECKS := $(addprefix build/windows/tests/,checks.rs env.rs domains.rs settings.rs \
    desktop.rs international.rs calendar.rs data.rs)
WINDOWS_EXAMPLES := $(addprefix build/windows/examples/,environment.rs contact_labels.rs)

$(WINDOWS_SOURCES): build/windows/%.rs: stdlib/windows/%.rv $(WINDOWS_NATIVE) $(GENERATOR_RULES) mk/windows.mk
	@mkdir -p $(@D)
	$(call emit_source,"$(WINDOWS_NATIVE)" $<,,,stdout)

$(WINDOWS_CHECKS): build/windows/tests/%.rs: tests/windows/%.rv $(WINDOWS_NATIVE) $(GENERATOR_RULES) mk/windows.mk
	@mkdir -p $(@D)
	$(call emit_source,"$(WINDOWS_NATIVE)" $<,,,stdout)

$(WINDOWS_EXAMPLES): build/windows/examples/%.rs: examples/windows/%.rv $(WINDOWS_NATIVE) $(GENERATOR_RULES) mk/windows.mk
	@mkdir -p $(@D)
	$(call emit_source,"$(WINDOWS_NATIVE)" $<,,,stdout)

.PHONY: compiler-windows check-windows check-windows-abi check-windows-coverage check-windows-examples
compiler-windows: build/windows/librustv_windows.rlib

build/windows/librustv_windows.rlib: $(WINDOWS_SOURCES)
	"$(WINDOWS_BACKEND)" $(WINDOWS_FLAGS) -Copt-level=2 --crate-name rustv_windows \
		--crate-type=rlib $< -o $@

build/windows/tests/resources.o: tests/windows/resources.rc mk/windows.mk
	@mkdir -p $(@D)
	"$(WINDOWS_WINDRES)" -O coff $< $@

build/windows/windows-tests.exe: $(WINDOWS_CHECKS) build/windows/librustv_windows.rlib build/windows/tests/resources.o
	"$(WINDOWS_BACKEND)" $(WINDOWS_FLAGS) --test --extern rustv_windows=build/windows/librustv_windows.rlib \
		-Clink-arg=build/windows/tests/resources.o $< -o $@

check-windows: build/windows/windows-tests.exe
	$(WINDOWS_RUNNER) $<

# Compare target metadata only. No Win64 launcher or user session is needed.
check-windows-abi: $(WINDOWS_SOURCES) $(WINLDAP_COMMON) build/winldap/winldap.rs build/winldap/effective.rs
	python3 tests/windows/abi.py --compiler "$(WINDOWS_LINKER)" --objcopy "$(WINDOWS_OBJCOPY)" \
		--backend "$(WINDOWS_BACKEND)" $^

build/windows/environment.exe: build/windows/examples/environment.rs build/windows/librustv_windows.rlib
	"$(WINDOWS_BACKEND)" $(WINDOWS_FLAGS) --extern rustv_windows=build/windows/librustv_windows.rlib $< -o $@

# This example is the only application here that also needs the directory kit.
build/windows/contact-labels.exe: build/windows/examples/contact_labels.rs build/windows/librustv_windows.rlib \
        build/windows/librustv_winldap.rlib
	"$(WINDOWS_BACKEND)" $(WINDOWS_FLAGS) --extern rustv_windows=build/windows/librustv_windows.rlib \
		--extern rustv_winldap=build/windows/librustv_winldap.rlib $< -o $@

check-windows-examples: build/windows/environment.exe build/windows/contact-labels.exe
	$(WINDOWS_RUNNER) build/windows/environment.exe
	$(WINDOWS_RUNNER) build/windows/contact-labels.exe

check-windows-coverage: build/rustv-native
	python3 tools/contract_windows.py --backend "$(WINDOWS_BACKEND)" --linker "$(WINDOWS_LINKER)" \
		--windres "$(WINDOWS_WINDRES)" --runner "$(WINDOWS_RUNNER)" --report build/windows-coverage.json
