# SPDX-License-Identifier: GPL-3.0-only
# A synchronous Windows source library, independent of the credential-based
# directory_auth client and of the asynchronous host SDK.
WINLDAP_NATIVE ?= build/rustv-native
WINLDAP_BACKEND ?= rustc
WINLDAP_LINKER ?= x86_64-w64-mingw32-gcc
WINLDAP_RUNNER ?= wine
WINLDAP_TARGET := --target=x86_64-pc-windows-gnu -Clinker=$(WINLDAP_LINKER)
WINLDAP_FLAGS := --edition=2024 -D warnings -Coverflow-checks=yes

build/winldap/rules.rs: stdlib/windows/directory/rules.rv stdlib/windows/directory/policy_rules.rv \
    build/rustv0 $(GENERATOR_RULES) mk/winldap.mk
	@mkdir -p $(@D)
	$(call emit_source,build/rustv0 emit-sync --export-runtime $(filter %.rv,$^))

build/winldap/%.rs: stdlib/windows/directory/%.rv $(WINLDAP_NATIVE) mk/winldap.mk
	@mkdir -p $(@D)
	$(call emit_source,"$(WINLDAP_NATIVE)" $<,,,stdout)

.PHONY: compiler-winldap check-winldap-host check-winldap
compiler-winldap: build/winldap/lib.rs build/winldap/winldap.rs build/winldap/policy.rs build/winldap/rules.rs
	@mkdir -p build/windows
	"$(WINLDAP_BACKEND)" $(WINLDAP_FLAGS) $(WINLDAP_TARGET) --crate-name rustv_winldap \
		--crate-type=rlib -Copt-level=2 $< -o build/windows/librustv_winldap.rlib

check-winldap-host: build/winldap/lib.rs build/winldap/checks.rs build/winldap/policy.rs build/winldap/rules.rs
	"$(WINLDAP_BACKEND)" $(WINLDAP_FLAGS) --test $< -o build/winldap/host-tests
	build/winldap/host-tests

check-winldap: check-winldap-host compiler-winldap build/winldap/example.rs
	"$(WINLDAP_BACKEND)" $(WINLDAP_FLAGS) $(WINLDAP_TARGET) --extern rustv_winldap=build/windows/librustv_winldap.rlib \
		build/winldap/example.rs -o build/windows/count-users.exe
	"$(WINLDAP_BACKEND)" $(WINLDAP_FLAGS) $(WINLDAP_TARGET) --test build/winldap/lib.rs \
		-o build/windows/winldap-tests.exe
	$(WINLDAP_RUNNER) build/windows/winldap-tests.exe
