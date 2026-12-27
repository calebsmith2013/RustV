# SPDX-License-Identifier: GPL-3.0-only
# Linux SDK packaging and installation checks.

.PHONY: sdk-linux
build/librustv_sdk.so: build/rustv_sdk.rs $(addprefix build/,$(SDK_LIBS)) build/sdk-deps.list
	rustc --edition=2021 -C prefer-dynamic --crate-type=dylib --crate-name=rustv_sdk $(STD_FLAGS) \
	    --extern rustv_modules=build/librustv_modules.rlib --extern rustv_audio=build/librustv_audio.rlib \
	    --extern rustv_parquet=build/librustv_parquet.rlib --extern rustv_lantern=build/librustv_lantern.rlib $< -o $@

sdk-linux: build/rustv-linux-sdk.tar.gz

LINUX_SDK_INPUTS := VERSION LICENSE README.md $(SDK_GUIDES) $(GITBOX_PORT_FILES) $(wildcard \
    stdlib/packages/*/*/tests.rs) tools/package_backend.py tools/lantern_package.py tools/release_sources.py \
    tools/check_staged_sdk.py build/rustv-import build/rustv-arduino build/rustv-os build/sdk.version $(SDK_HELPERS) \
    build/sdk-deps.list build/rustv-linux-driver build/rustv-linker build/librustv_sdk.so
build/rustv-linux-sdk.tar.gz: $(LINUX_SDK_INPUTS)
	python3 tools/package_backend.py

# A self-contained compiler and browser editor. The core-only package keeps
# its existing native build dependencies.
.PHONY: sdk-linux-playground
sdk-linux-playground: $(LINUX_SDK_INPUTS) docs
	python3 tools/package_backend.py --playground

.PHONY: sdk-linux-full
sdk-linux-full: build/rustv-linux-full-sdk.tar.gz

build/rustv-linux-full-sdk.tar.gz: build/rustv-linux-sdk.tar.gz tools/package_engines.py \
    tools/document-engines/Dockerfile
	python3 tools/package_engines.py

.PHONY: check-sdk-linux-full
check-sdk-linux-full: sdk-linux-full
	python3 tests/sdk/package_engines.py
	python3 tests/sdk/full_sdk.py build/rustv-linux-full-sdk.tar.gz
