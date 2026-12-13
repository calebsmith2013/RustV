COMPILER_SOURCES := bootstrap/compiler.rs bootstrap/parser.rs bootstrap/runtime.rs bootstrap/collections.rs bootstrap/maps.rs bootstrap/slices.rs bootstrap/sorting.rs bootstrap/seed_executor.rs VERSION
COMPONENTS := scanner records expressions types
STAGE1 := $(addprefix build/,$(addsuffix .rs,$(COMPONENTS)))
STAGE2 := $(addprefix build/,$(addsuffix -stage2.rs,$(COMPONENTS)))
LIBRARIES := librustv_std.rlib librustv_modules.rlib librustv_audio.rlib librustv_parquet.rlib
SDK_LIBS := $(LIBRARIES) librustv_lantern.rlib
SDK_GUIDES := $(sort $(wildcard docs/*.md))
STD_FLAGS := --extern rustv_std=build/librustv_std.rlib -L build -L build/stdlib-deps
GITBOX_PORT_FILES := $(wildcard ports/gitbox/*.rv ports/gitbox/examples/*.rv ports/gitbox/gui/*.rv ports/gitbox/gui/*.desktop ports/gitbox/gui/icons/hicolor/*/apps/*.png ports/gitbox/storage/*.rs ports/gitbox/storage/*.rv ports/gitbox/compat/src/*.rs ports/gitbox/compat/tests/*.rs) ports/gitbox/compat/build.rs ports/gitbox/compat/Cargo.toml ports/gitbox/compat/Cargo.lock ports/gitbox/compat/README.md ports/gitbox/LICENSE stdlib/packages/gitbox_storage/Cargo.toml
SDK_INPUTS := $(wildcard ports/gitbox/storage/*.rs stdlib/packages/*/Cargo.toml stdlib/packages/*/*.rs) $(wildcard stdlib/*.rs stdlib/*/*.rs stdlib/*/Cargo.toml bootstrap/*.rs native/*.rs native/*.c) \
              native/Cargo.toml stdlib/Cargo.toml stdlib/Cargo.lock stdlib/modules/lfs_sync.sh stdlib/modules/lfs_ssh.py stdlib/modules/desktop.py stdlib/modules/desktop_tray.py tools/build_std.py tools/prepare_libgit2.py $(wildcard tools/patches/libgit2-*.patch)

RUST_HOST := $(shell rustc -vV | sed -n 's/^host: //p')
build/rustv-import: $(wildcard tools/rust-import/src/*.rs) tools/rust-import/Cargo.toml tools/rust-import/Cargo.lock build/toolchain.id
	CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-Ctarget-feature=+crt-static" cargo build --locked \
	    --manifest-path tools/rust-import/Cargo.toml --release --target $(RUST_HOST) --target-dir build/rust-import-target
	cp build/rust-import-target/$(RUST_HOST)/release/rustv-import $@

.PHONY: bootstrap compiler sdk bench check-bootstrap FORCE
.DEFAULT_GOAL := bootstrap
bootstrap: build/rustv0 build/rustv-import build/sdk.version build/cargo_build.py
compiler: build/rustv1 build/rustv-import build/sdk.version build/cargo_build.py

build/toolchain.id: FORCE
	@mkdir -p build
	@rustc -vV > $@.tmp && (cmp -s $@.tmp $@ || cp $@.tmp $@)

build/rustv0: $(COMPILER_SOURCES) build/toolchain.id
	rustc --edition=2021 bootstrap/compiler.rs -o $@

$(STAGE1): build/%.rs: compiler/%.rv build/rustv0
	build/rustv0 emit-module $< -o $@

$(STAGE2): build/%-stage2.rs: compiler/%.rv build/rustv1
	build/rustv1 emit-module $< -o $@

build/rustv1: $(COMPILER_SOURCES) $(STAGE1)
	$(call compile_stage,)

DRIVER_LIBS = $(foreach name,sha2 rustix tempfile,--extern $(name)=build/$(filter stdlib-deps/lib$(name)-%.rlib,$(file <build/sdk-deps.list)))
build/rustv-linux-driver: $(COMPILER_SOURCES) bootstrap/build_reuse.rs $(STAGE1) build/sdk-deps.list
	$(call compile_stage,, -C opt-level=2 -C target-feature=+crt-static --cfg bundled_driver -L dependency=build/stdlib-deps $(DRIVER_LIBS))

build/rustv-linker: bootstrap/linux_linker.rs build/toolchain.id
	rustc --edition=2021 -C target-feature=+crt-static $< -o $@

build/rustv2: $(COMPILER_SOURCES) $(STAGE2)
	$(call compile_stage,-stage2)

define compile_stage
RUSTV_SCANNER_RS="$(abspath build/scanner$(1).rs)" \
RUSTV_RECORDS_RS="$(abspath build/records$(1).rs)" \
RUSTV_TYPES_RS="$(abspath build/types$(1).rs)" \
RUSTV_EXPRESSIONS_RS="$(abspath build/expressions$(1).rs)" \
rustc --edition=2021 $(2) --cfg rv_scanner bootstrap/compiler.rs -o $@
endef

build/csv.rs build/glob.rs build/time.rs: build/%.rs: core/%.rv build/rustv0
	build/rustv0 emit-module $< -o $@

SDK_PACKAGES := build/packages/libgitbox_storage.rlib build/packages/gitbox_storage.sha256 build/packages/libsqlite.rlib
GITBOX_STORAGE_MODULES := research binary checkouts
GITBOX_STORAGE_RS := $(addprefix build/gitbox_,$(addsuffix .rs,$(GITBOX_STORAGE_MODULES)))

$(GITBOX_STORAGE_RS): build/gitbox_%.rs: ports/gitbox/storage/%.rv build/rustv0
	build/rustv0 emit-module $< -o $@

build/gitbox_training_text.rs: ports/gitbox/training_text.rv build/rustv0
	build/rustv0 emit-module $< -o $@

$(addprefix build/,$(LIBRARIES)) $(SDK_PACKAGES) build/sdk-deps.list &: $(SDK_INPUTS) build/csv.rs build/glob.rs build/time.rs $(GITBOX_STORAGE_RS) build/gitbox_training_text.rs
	python3 tools/build_std.py

build/lantern.rs: $(wildcard core/lantern*.rv) core/texture_pixel.rv build/rustv0
	cat core/lantern*.rv core/texture_pixel.rv > build/lantern.rv
	build/rustv0 emit-module build/lantern.rv -o $@.items
	(echo 'use rustv_std::prelude::*;'; cat $@.items) > $@

build/librustv_lantern.rlib: build/lantern.rs build/librustv_std.rlib
	@set -eu; \
	output_dir=$$(mktemp -d "$(@D)/.rustv-lantern.XXXXXXXX"); \
	trap 'rm -rf "$$output_dir"' EXIT; \
	trap 'exit 1' HUP INT TERM; \
	rustc --edition=2021 -A unused -A nonstandard_style --crate-type=rlib --crate-name rustv_lantern $(STD_FLAGS) $< -o "$$output_dir/$(@F)"; \
	mv -f "$$output_dir/$(@F)" "$@"

build/cargo_build.py: tools/cargo_build.py
	mkdir -p build
	cp $< $@

build/sdk.version: Makefile $(SDK_PACKAGES) $(addprefix build/,$(SDK_LIBS)) build/toolchain.id
	(cat build/toolchain.id; if rustc -Zthreads=2 --print cfg >/dev/null 2>&1; then echo parallel-frontend; fi; sha256sum $(SDK_PACKAGES) $(addprefix build/,$(SDK_LIBS))) > $@

sdk: compiler build/sdk-deps.list
	tar -C build -czf build/rustv-sdk.tar.gz rustv1 rustv-import sdk.version cargo_build.py $(SDK_LIBS) -T build/sdk-deps.list -C .. VERSION LICENSE README.md $(SDK_GUIDES) $(GITBOX_PORT_FILES)

bench: compiler
	python3 tools/bench.py

# The standalone probe harness exercises internal C adapter failure paths.
build/librustv_sys.rlib: native/sys.rs native/statvfs.c build/toolchain.id
	$(CC) -std=c99 -O2 -c native/statvfs.c -o build/rvstat.o
	$(AR) rcs build/librvstat.a build/rvstat.o
	rustc --edition=2021 --crate-type=rlib --crate-name rustv_sys -L native=build native/sys.rs -o $@

check-bootstrap: compiler build/rustv2
	@for component in $(COMPONENTS); do \
		cmp build/$$component.rs build/$$component-stage2.rs || exit 1; \
		build/rustv2 emit-module compiler/$$component.rv -o build/$$component-stage3.rs || exit 1; \
		cmp build/$$component-stage2.rs build/$$component-stage3.rs || exit 1; \
	done
	@set -e; for module in $(GITBOX_STORAGE_MODULES); do \
		build/rustv2 emit-module ports/gitbox/storage/$$module.rv -o build/gitbox_$$module-stage2.rs; \
		cmp build/gitbox_$$module.rs build/gitbox_$$module-stage2.rs; \
	done
	build/rustv2 emit-module ports/gitbox/training_text.rv -o build/gitbox_training_text-stage2.rs
	cmp build/gitbox_training_text.rs build/gitbox_training_text-stage2.rs
	build/rustv2 build ports/gitbox/training_text.rv tests/gitbox_training_text.rv -o build/test-gitbox-training-text
	build/test-gitbox-training-text
	python3 tests/type_parser.py
	python3 tests/binary_expressions.py
	build/rustv1 build ports/geometry.rv -o build/geometry
	build/geometry
	build/rustv2 build examples/word_count.rv -o build/stage2-word-count
	build/stage2-word-count "pear apple pear" > build/stage2.actual
	printf 'apple,1\npear,2\n' | cmp - build/stage2.actual

.PHONY: check-language
check-language: compiler
	sh tests/control_flow.sh

.PHONY: check-system
check-system: compiler build/librustv_sys.rlib
	python3 tests/system.py
	rustc --edition=2021 --test tests/probes.rs --extern rustv_sys=build/librustv_sys.rlib -o build/test-probes
	build/test-probes

.PHONY: check check-examples
check: check-bootstrap check-language check-examples check-standard check-interop check-ports
ifeq ($(shell uname -s),Linux)
check: check-system
endif

check-examples: compiler
	build/rustv1 build examples/movement.rv -o build/movement
	build/movement > build/movement.actual
	printf '3.0\n2.0\n' | cmp - build/movement.actual
	build/rustv1 build examples/word_count.rv -o build/word_count
	build/word_count "pear apple pear" > build/word-count.actual
	printf 'apple,1\npear,2\n' | cmp - build/word-count.actual
	build/word_count "роза　pear  роза" > build/word-count.actual
	printf 'pear,1\nроза,2\n' | cmp - build/word-count.actual
	build/rustv1 build examples/tasks.rv -o build/tasks
	build/tasks

.PHONY: check-standard check-interop
check-standard: compiler build/rustv0
	python3 tests/standard.py
	python3 tests/sqlite_snapshot.py build/rustv0 build/rustv1
	build/rustv1 build examples/music_catalog.rv -o build/music_catalog
	build/music_catalog > build/music_catalog.actual
	printf '"Cello, live",https://example.org/music/cello.wav\n' | cmp - build/music_catalog.actual

check-interop: compiler
	python3 tests/sdk_only.py build/rustv0 build/rustv1
	python3 tests/rust_import.py build/rustv-import build/rustv1
	python3 tests/rust_import_paths.py build/rustv-import build/rustv1
	python3 tests/rust_import_control.py build/rustv-import build/rustv1
	python3 tests/rust_import_records.py build/rustv-import build/rustv1
	python3 tests/rust_import_bytes.py build/rustv-import build/rustv1
	build/rustv1 build examples/rust_url/main.rv -o build/rust_url
	build/rust_url > build/rust_url.actual
	printf 'example.org\n' | cmp - build/rust_url.actual

.PHONY: check-ports
check-ports: compiler
	build/rustv1 build ports/spotify_titles.rv -o build/spotify_titles
	printf 'artist,Track Name\r\nname," a,b "\r\nshort\r\nname,雪,extra\r\n' > build/playlist.csv
	build/spotify_titles build/playlist.csv > build/playlist.actual
	printf '"a,b"\n雪\n' | cmp - build/playlist.actual
	build/rustv1 build examples/wav_inventory.rv -o build/wav_inventory

GITBOX_SOURCES := $(wildcard ports/gitbox/*.rv)
.PHONY: gitbox check-gitbox
gitbox: build/gitbox build/gitbox-gtk
build/gitbox-gtk: $(wildcard ports/gitbox/gui/*.rv) ports/gitbox/desktop_shared.rv build/rustv1 build/sdk.version
	build/rustv1 build $(wildcard ports/gitbox/gui/*.rv) ports/gitbox/desktop_shared.rv -o $@
build/gitbox: $(GITBOX_SOURCES) build/rustv1 build/sdk.version
	build/rustv1 build $(GITBOX_SOURCES) -o $@

GITBOX_EXPORT_SOURCES := $(addprefix ports/gitbox/,archive.rv archive_policy.rv dataset.rv document_failure.rv imported_export.rv research.rv training_text.rv filtered_receipt.rv)
build/gitbox-research-export: ports/gitbox/examples/research_export.rv $(GITBOX_EXPORT_SOURCES) build/rustv1 build/sdk.version
	build/rustv1 build $< $(GITBOX_EXPORT_SOURCES) -o $@

check-gitbox: gitbox build/gitbox-research-export
	python3 tests/git_fetch_update.py build/rustv1
	python3 tests/gitbox_export_api.py build/gitbox-research-export
	python3 tests/gitbox.py build/gitbox
	python3 tests/gitbox_cli.py build/gitbox
	python3 tests/gitbox_pagination.py build/gitbox
	python3 tests/gitbox_admin.py build/gitbox
	python3 tests/gitbox_discovery.py build/gitbox
	python3 tests/gitbox_metadata.py build/gitbox
	python3 tests/gitbox_dataset.py build/gitbox
	python3 tests/gitbox_binary.py build/gitbox
	python3 tests/gitbox_receipts.py build/gitbox
	python3 tests/gitbox_retirement.py build/gitbox
	python3 tests/gitbox_prune.py build/gitbox
	python3 tests/gitbox_shard_recovery.py build/gitbox
	python3 tests/gitbox_head_probe.py build/gitbox
	python3 tests/gitbox_resume.py build/gitbox
	python3 tests/gitbox_sync.py build/gitbox

MCP_TESTS := $(sort $(wildcard tests/gitbox_mcp_*.py))
.PHONY: check-gitbox-mcp
check-gitbox-mcp: gitbox $(if $(RUSTV_SDK),,build/rustv-linux-full-sdk.tar.gz)
	@set -eu; sdk="$${RUSTV_SDK:-}"; \
	if [ -z "$$sdk" ]; then \
	    sdk=$$(mktemp -d); trap 'rm -rf "$$sdk"' EXIT; \
	    tar -xzf build/rustv-linux-full-sdk.tar.gz -C "$$sdk" engines; \
	fi; \
	for suite in $(MCP_TESTS); do RUSTV_SDK="$$sdk" python3 "$$suite" build/gitbox; done

check: check-gitbox check-gitbox-mcp

GITBOX_REFERENCE_CHECKOUT ?= build/gitbox-validation/main-ff387de
GITBOX_REFERENCE_CLI ?= $(GITBOX_REFERENCE_CHECKOUT)/target/debug/gitbox
GITBOX_PARITY_CLI ?= build/gitbox
GITBOX_PARITY_REQUIRE ?= all
GITBOX_PARITY_PORT ?= 41837
.PHONY: check-gitbox-parity
ifeq ($(GITBOX_PARITY_CLI),build/gitbox)
check-gitbox-parity: build/gitbox
endif
check-gitbox-parity:
	@test -x "$(GITBOX_REFERENCE_CLI)" || { echo "Build the upstream Gitbox CLI first (docs/gitbox.md)" >&2; exit 1; }
	@test -x "$(GITBOX_PARITY_CLI)" || { echo "Missing RustV executable: $(GITBOX_PARITY_CLI)" >&2; exit 1; }
	@mkdir -p build/gitbox-validation
	@if [ "$(GITBOX_PARITY_REQUIRE)" != "executable" ]; then \
	    GITBOX_REFERENCE_CLI="$(GITBOX_REFERENCE_CLI)" python3 tests/gitbox_cli.py "$(GITBOX_PARITY_CLI)" build/gitbox-validation/help-comparison.json && \
	    GITBOX_REFERENCE_CLI="$(GITBOX_REFERENCE_CLI)" python3 tests/gitbox_pagination.py "$(GITBOX_PARITY_CLI)" && \
	    GITBOX_REFERENCE_CLI="$(GITBOX_REFERENCE_CLI)" python3 tests/gitbox_head_probe.py "$(GITBOX_PARITY_CLI)" && \
	    GITBOX_REFERENCE_CLI="$(GITBOX_REFERENCE_CLI)" python3 tests/gitbox_prune.py "$(GITBOX_PARITY_CLI)" && \
	    GITBOX_REFERENCE_CLI="$(GITBOX_REFERENCE_CLI)" python3 tests/gitbox_receipts.py "$(GITBOX_PARITY_CLI)" && \
	    GITBOX_REFERENCE_CLI="$(GITBOX_REFERENCE_CLI)" python3 tests/gitbox_retirement.py "$(GITBOX_PARITY_CLI)" && \
	    GITBOX_REFERENCE_CLI="$(GITBOX_REFERENCE_CLI)" python3 tests/gitbox_shard_recovery.py "$(GITBOX_PARITY_CLI)" && \
	    GITBOX_REFERENCE_CLI="$(GITBOX_REFERENCE_CLI)" python3 tests/gitbox_resume.py "$(GITBOX_PARITY_CLI)"; \
	fi
	@status=0; for scenario in fresh reuse migration compressed sharded sharded-reuse sharded-migration research-filtered; do \
		python3 tools/gitbox_parity.py "$(GITBOX_REFERENCE_CHECKOUT)" "$(GITBOX_REFERENCE_CLI)" "$(GITBOX_PARITY_CLI)" \
		    --port "$(GITBOX_PARITY_PORT)" --scenario "$$scenario" --require "$(GITBOX_PARITY_REQUIRE)" \
		    > "build/gitbox-validation/$$scenario.json" || status=1; \
	done; exit $$status

.PHONY: sdk-linux
build/librustv_sdk.so: stdlib/sdk.rs $(addprefix build/,$(SDK_LIBS)) build/sdk-deps.list
	rustc --edition=2021 -C prefer-dynamic --crate-type=dylib --crate-name=rustv_sdk $(STD_FLAGS) \
	    --extern rustv_modules=build/librustv_modules.rlib --extern rustv_audio=build/librustv_audio.rlib \
	    --extern rustv_parquet=build/librustv_parquet.rlib --extern rustv_lantern=build/librustv_lantern.rlib $< -o $@

sdk-linux: build/rustv-linux-sdk.tar.gz

build/rustv-linux-sdk.tar.gz: VERSION LICENSE README.md $(SDK_GUIDES) $(GITBOX_PORT_FILES) tools/package_backend.py tools/release_sources.py tools/check_staged_sdk.py build/rustv-import build/sdk.version build/cargo_build.py build/sdk-deps.list build/rustv-linux-driver build/rustv-linker build/librustv_sdk.so
	python3 tools/package_backend.py

.PHONY: sdk-linux-full
sdk-linux-full: build/rustv-linux-full-sdk.tar.gz

build/rustv-linux-full-sdk.tar.gz: build/rustv-linux-sdk.tar.gz tools/package_engines.py tools/document-engines/Dockerfile
	python3 tools/package_engines.py

.PHONY: check-sdk-linux-full
check-sdk-linux-full: sdk-linux-full
	python3 tests/full_sdk.py build/rustv-linux-full-sdk.tar.gz
