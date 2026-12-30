# SPDX-License-Identifier: GPL-3.0-only
# Linux SDK packaging and installation checks.

.PHONY: sdk-linux
build/librustv_sdk.so: build/rustv_sdk.rs $(addprefix build/,$(SDK_LIBS)) build/sdk-deps.list
	rustc --edition=2021 -C prefer-dynamic --crate-type=dylib --crate-name=rustv_sdk $(STD_FLAGS) \
	    --extern rustv_modules=build/librustv_modules.rlib --extern rustv_audio=build/librustv_audio.rlib \
	    --extern rustv_parquet=build/librustv_parquet.rlib --extern rustv_lantern=build/librustv_lantern.rlib $< -o $@

sdk-linux: build/rustv-linux-sdk.tar.gz

LINUX_SDK_INPUTS := VERSION README.md tools/project_notices.py build/gitbox-client build/rustv0 build/rustv-native $(SDK_GUIDES) $(GITBOX_PORT_FILES) $(wildcard \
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

build/rustv-lfs: tools/document-engines/checkout.rv build/rustv1 build/sdk.version
	build/rustv1 build $< -o $@

.PHONY: check-lfs-checkout
check-lfs-checkout: build/rustv-lfs
	GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null GIT_TERMINAL_PROMPT=0 \
	    build/rustv1 test tools/document-engines/checkout.rv tests/programs/gitbox/lfs_checkout.rv

TRANSPORT_SOURCES := $(wildcard tools/document-engines/transport/*.rv)
build/rustv-lfs-ssh: $(TRANSPORT_SOURCES) build/rustv1 build/rustv-import build/sdk.version
	build/rustv1 build -O --native-host tools/document-engines/transport -o $@

.PHONY: check-lfs-transport
check-lfs-transport: build/rustv-lfs-ssh
	build/rustv1 build --native-host tools/document-engines/transport --test -o build/rustv-lfs-ssh-test
	build/rustv-lfs-ssh-test --test-threads=1

DISPLAY_SOURCES := $(wildcard tools/document-engines/display/*.rv)
build/rustv-desktop: $(DISPLAY_SOURCES) build/rustv1 build/rustv-import build/sdk.version
	build/rustv1 build -O --native-host tools/document-engines/display -o $@

.PHONY: check-desktop-renderer
check-desktop-renderer: build/rustv-desktop
	build/rustv1 build --native-host tools/document-engines/display --test -o build/rustv-desktop-test
	build/rustv-desktop-test --test-threads=1

build/rustv-linux-full-sdk.tar.gz: build/rustv-linux-sdk.tar.gz build/rustv-lfs build/rustv-lfs-ssh \
    build/rustv-desktop tools/package_engines.py \
    tools/document-engines/Dockerfile
	python3 tools/package_engines.py

.PHONY: check-sdk-linux-full
check-sdk-linux-full: sdk-linux-full check-lfs-checkout check-lfs-transport check-desktop-renderer
	python3 tests/sdk/package_engines.py
	python3 tests/sdk/full_sdk.py build/rustv-linux-full-sdk.tar.gz
