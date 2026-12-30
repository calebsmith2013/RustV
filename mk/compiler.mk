# SPDX-License-Identifier: GPL-3.0-only
# Offline dependency preparation and staged compiler builds.

# Verify the shared source tree once for both Cargo builds. Repeated builds
# which only compile .rv applications do not walk the source tree.
build/vendor.toml: $(VENDOR_INPUTS) $(IMPORT_INPUTS) $(SDK_INPUTS) build/toolchain.id $(CORE_MODULES) \
    build/gitbox_research.rs build/gitbox_training_text.rs
	python3 tools/vendor_sdk.py --prepare
	touch $@

SDK_INPUTS += $(VENDOR_INPUTS) build/vendor.toml
build/rustv-import: $(IMPORT_INPUTS) build/toolchain.id build/vendor.toml
	RUSTV_CORE_DIR="$(abspath build)" \
	CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-Ctarget-feature=+crt-static" cargo build --locked --offline --config build/vendor.toml \
	    --manifest-path tools/rust-import/Cargo.toml --release --target $(RUST_HOST) --target-dir build/rust-import-target
	@set -eu; \
	staged=$$(mktemp "$(@D)/.rustv-import.XXXXXXXX"); \
	trap 'rm -f "$$staged"' EXIT; \
	install -m 755 build/rust-import-target/$(RUST_HOST)/release/rustv-import "$$staged"; \
	mv -f "$$staged" "$@"

# Use the newly built importer to check each source that precedes it.
# The executable never reads the seed or its own source at run time.
.PHONY: check-import-seed
bootstrap compiler direct-sdk serde-sdk build/rustv-linux-driver: | check-import-seed
check-import-seed: build/rustv-import
	@set -eu; for part in build entry src/project_headers src/project_syntax; do \
	    build/rustv-import --project lower "tools/rust-import/$$part.rv" | \
	        cmp "bootstrap/importer/$${part##*/}.rs" -; \
	done

# Translate repository adapters before the full SDK or importer exists.
# The command-line shim provides file I/O only. The source transform builds
# with the same inline runtime as the compiler's other RustV components.
NATIVE_BUILDER := $(sort $(wildcard tools/native/*.rv))
build/native_builder.rs: $(NATIVE_BUILDER) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(NATIVE_BUILDER))

build/rustv-native: bootstrap/native_builder.rs build/native_builder.rs build/toolchain.id mk/compiler.mk
	$(call compile_staged,RUSTV_NATIVE_BUILDER="$(abspath build/native_builder.rs)" \
	    rustc --edition=2021 -C opt-level=2 $<)

# The seed can emit engine modules before the adapter generator exists.
# Compare its projections against the freshly lowered RustV sources.
ENGINE_HOSTS := build/host_engine.rs build/host_canvas.rs
$(ENGINE_HOSTS): build/host_%.rs: native/synchronous/%.rv build/rustv-native $(GENERATOR_RULES)
	$(call emit_source,build/rustv-native $<,,,stdout)

.PHONY: check-engine-seed
bootstrap compiler direct-sdk serde-sdk build/rustv-linux-driver: | check-engine-seed
check-engine-seed: $(ENGINE_HOSTS)
	cmp bootstrap/lantern/engine.rs build/host_engine.rs
	cmp bootstrap/lantern/canvas.rs build/host_canvas.rs

# Standalone rustc can build the seed before the RustV importer is available.
# Later stages verify the exported WebAssembly ABI from its canonical source.
build/host_web_entry.rs: web/runtime/entry.rv build/rustv-native $(GENERATOR_RULES)
	$(call emit_source,build/rustv-native $<,,,stdout)

.PHONY: check-web-seed
bootstrap compiler direct-sdk serde-sdk build/rustv-linux-driver: | check-web-seed
check-web-seed: build/host_web_entry.rs
	cmp bootstrap/web_entry.rs build/host_web_entry.rs

.PHONY: check-value-seeds
bootstrap compiler direct-sdk serde-sdk build/rustv-linux-driver: | check-value-seeds
check-value-seeds: $(addprefix build/,$(addsuffix .rs,$(VALUE_SEEDS)))
	@set -eu; for name in $(VALUE_SEEDS); do \
	    cmp "bootstrap/values/$$name.rs" "build/$$name.rs"; \
	done

build/rustv: build/rustv1
	ln -sfn rustv1 "$@"

build/toolchain.id: FORCE
	@mkdir -p build
	@set -eu; id=$$(mktemp "$(@D)/.toolchain.XXXXXXXX"); \
	trap 'rm -f "$$id"' EXIT; \
	rustc -vV > "$$id"; chmod 644 "$$id"; \
	cmp -s "$$id" "$@" || mv -f "$$id" "$@"

# Running the docs and native builds together can start two identical
# rustc invocations. Give each linker its own object files, then install
# only a completed file. A failed build leaves the last one usable.
# Date the output at the start of the job. An edit made during codegen
# or linking must still be newer than the result on the next invocation.
define compile_staged
@set -eu; staged=$$(mktemp -d "$(@D)/.$(@F).XXXXXXXX"); \
trap 'rm -rf "$$staged"' EXIT; \
trap 'exit 1' HUP INT TERM; \
: > "$$staged/started"; \
$(1) -o "$$staged/$(@F)"; \
touch -r "$$staged/started" "$$staged/$(@F)"; \
mv -f "$$staged/$(@F)" "$@"
endef

build/rustv0: $(COMPILER_SOURCES) build/toolchain.id
	$(call compile_staged,rustc --edition=2021 bootstrap/compiler.rs)

$(STAGE1): $(COMPONENTS) build/rustv0
	$(call compile_staged,build/rustv0 emit-sync --inline $(COMPONENTS))

$(STAGE2): $(COMPONENTS) build/rustv1
	$(call compile_staged,build/rustv1 emit-sync --inline $(COMPONENTS))

# Reuse the scanner's synchronous text runtime and the SDK's TOML parser.
build/manifest.rs: $(MANIFEST_SOURCES) build/rustv0
	$(call compile_staged,build/rustv0 emit-sync --use-runtime crate::scanner $(MANIFEST_SOURCES))

build/manifest-stage2.rs: $(MANIFEST_SOURCES) build/rustv1
	$(call compile_staged,build/rustv1 emit-sync --use-runtime crate::scanner $(MANIFEST_SOURCES))

# The two stages independently lower the complete embedded library. Its
# bodies are part of the compiler binary, never read from a user project.
build/sdk_image.rs: build/rustv0
	$(call compile_staged,build/rustv0 --emit-embedded-sdk)

build/sdk_image-stage2.rs: build/rustv1
	$(call compile_staged,build/rustv1 --emit-embedded-sdk)

build/rustv1 build/rustv2 build/rustv-linux-driver: $(LIBRARY_CODEC)
build/rustv1 build/rustv2: bootstrap/sdk_digest.rs build/digests.rs

build/rustv1: $(STAGED_COMPILER_SOURCES) $(STAGE1) build/manifest.rs build/sdk_image.rs
	$(call compile_stage,)

# The bundled compiler needs the system adapter before the SDK exists.
build/driver-sys/librustv_sys.rlib: $(SYSTEM_BINDINGS) build/publish_policy.rs build/toolchain.id
	@mkdir -p "$(@D)"
	$(call compile_staged,RUSTV_CORE_DIR="$(abspath build)" rustc --edition=2021 \
	    -C target-feature=+crt-static --crate-name rustv_sys --crate-type=rlib build/rustv_sys.rs)

build/publish_policy.rs: core/fs/temporary_unix.rv core/fs/unix_open.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

build/unix_open.rs: core/fs/unix_open.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $<)

build/rustv-linux-driver: export RUSTV_CORE_DIR := $(abspath build)
build/rustv-linux-driver: $(STAGED_COMPILER_SOURCES) bootstrap/build_reuse.rs bootstrap/sdk_digest.rs \
    build/host_sha256_stream.rs $(STAGE1) build/manifest.rs build/sdk_image.rs build/digests.rs build/unix_open.rs build/driver-sys/librustv_sys.rlib
	$(call compile_stage,, -C opt-level=2 -C target-feature=+crt-static --cfg bundled_driver --extern rustv_sys=build/driver-sys/librustv_sys.rlib)

build/rustv-linker: bootstrap/linux_linker.rs build/toolchain.id
	$(call compile_staged,rustc --edition=2021 -C target-feature=+crt-static $<)

build/rustv2: $(STAGED_COMPILER_SOURCES) $(STAGE2) build/manifest-stage2.rs build/sdk_image-stage2.rs
	$(call compile_stage,-stage2)

define compile_stage
$(call compile_staged,RUSTV_SCANNER_RS="$(abspath build/scanner$(1).rs)" \
RUSTV_CORE_DIR="$(abspath build)" \
RUSTV_MANIFEST_RS="$(abspath build/manifest$(1).rs)" \
RUSTV_SDK_IMAGE_RS="$(abspath build/sdk_image$(1).rs)" \
rustc --edition=2021 $(2) --cfg rv_scanner --cfg rv_prebuilt bootstrap/compiler.rs)
endef
