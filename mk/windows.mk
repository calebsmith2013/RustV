# SPDX-License-Identifier: GPL-3.0-only
# Source build for native Windows clients. Reuse the standard Unicode and
# URL translations without linking the asynchronous SDK or Cargo packages.
WINHTTP_IMPORT ?= build/rustv-import
WINHTTP_BACKEND ?= rustc
WINHTTP_RUNNER ?= wine
WINHTTP_LINKER ?= x86_64-w64-mingw32-gcc
WINHTTP_FLAGS := --edition=2024 --crate-name rustv_winhttp -D warnings
WINHTTP_TARGET = --target=x86_64-pc-windows-gnu -Clinker=$(WINHTTP_LINKER)
WINHTTP_INPUTS := build/windows/lib.rs build/unicode_text.rs build/url_scope.rs mk/windows.mk

.PHONY: compiler-winhttp check-winhttp-host check-winhttp
build/windows/%.rs: stdlib/windows/%.rv $(WINHTTP_IMPORT) mk/windows.mk $(GENERATOR_RULES)
	@mkdir -p $(@D)
	$(call emit_source,"$(WINHTTP_IMPORT)" --project lower $<,,,stdout)

# Keep toolchain overrides and target files out of the normal SDK. Always
# ask the selected backend to link its own copy when switching compilers.
compiler-winhttp: $(WINHTTP_INPUTS) build/windows/winhttp.rs
	RUSTV_CORE_DIR="$(abspath build)" "$(WINHTTP_BACKEND)" $(WINHTTP_FLAGS) $(WINHTTP_TARGET) \
		--crate-type=rlib -Copt-level=2 -Coverflow-checks=yes $< -o build/windows/librustv_winhttp.rlib

check-winhttp-host: $(WINHTTP_INPUTS) build/windows/checks.rs build/windows/winhttp.rs
	RUSTV_CORE_DIR="$(abspath build)" "$(WINHTTP_BACKEND)" $(WINHTTP_FLAGS) \
		--test $< -o build/windows/host-tests
	build/windows/host-tests

check-winhttp: check-winhttp-host compiler-winhttp build/windows/example.rs
	"$(WINHTTP_BACKEND)" --edition=2024 $(WINHTTP_TARGET) -D warnings \
		--extern rustv_winhttp=build/windows/librustv_winhttp.rlib build/windows/example.rs -o build/windows/status.exe
	RUSTV_CORE_DIR="$(abspath build)" "$(WINHTTP_BACKEND)" $(WINHTTP_FLAGS) $(WINHTTP_TARGET) \
		--test build/windows/lib.rs -o build/windows/winhttp-tests.exe
	$(WINHTTP_RUNNER) build/windows/winhttp-tests.exe --test-threads=1

.PHONY: check-winhttp-contracts
check-winhttp-contracts: check-winhttp-host build/rustv2
	python3 tools/contract_winhttp.py --stage 2 --backend "$(WINHTTP_BACKEND)" --runner "$(WINHTTP_RUNNER)" \
		$(WINHTTP_CONTRACT_FLAGS) $(if $(WINHTTP_REPORT),--report "$(WINHTTP_REPORT)")
