COMPILER_SOURCES := bootstrap/compiler.rs bootstrap/diagnostics.rs bootstrap/source_diagnostics.rs bootstrap/json.rs bootstrap/assets.rs bootstrap/launch.rs bootstrap/web.rs web/entry.rs docs/tutorials/glow.rv bootstrap/synchronous.rs bootstrap/abi.rs bootstrap/abi_runtime.rs bootstrap/abi_bytes.rs bootstrap/abi_arrays.rs bootstrap/abi_memory.rs bootstrap/abi_slices.rs bootstrap/scalar.rs bootstrap/pure.rs bootstrap/exit_status.rs native/engine.rs native/canvas.rs core/lantern_math.rv stdlib/modules/math.rs stdlib/modules/text.rs stdlib/modules/decimal.rs stdlib/modules/text_segments.rs stdlib/modules/text_storage.rs bootstrap/parser.rs bootstrap/reads.rs bootstrap/signatures.rs bootstrap/tables.rs bootstrap/mutations.rs bootstrap/runtime.rs bootstrap/value_types.rs bootstrap/collections.rs bootstrap/maps.rs bootstrap/map_serde.rs bootstrap/slices.rs bootstrap/sorting.rs bootstrap/seed_executor.rs VERSION
COMPILER_SOURCES += bootstrap/declarations.rs bootstrap/flow.rs bootstrap/calls.rs bootstrap/literals.rs bootstrap/interpolation.rs bootstrap/patterns.rs bootstrap/pattern_types.rs bootstrap/list_patterns.rs bootstrap/pattern_matrix.rs bootstrap/coverage.rs bootstrap/inference.rs bootstrap/semantic_types.rs bootstrap/collection_literals.rs bootstrap/sets.rs stdlib/modules/seq.rs
COMPILER_SOURCES += core/lantern_collision.rv core/lantern_rect.rv core/lantern_grid.rv core/lantern_mesh.rv core/lantern_movement.rv core/tween.rv
COMPILER_SOURCES += core/lantern_camera.rv
COMPILER_SOURCES += bootstrap/playground_export.rs bootstrap/workspace.rs $(wildcard bootstrap/workspace/*.rs) bootstrap/frontend.rs bootstrap/type_report.rs bootstrap/incremental.rs bootstrap/lockfile.rs bootstrap/format.rs
COMPILER_SOURCES += bootstrap/testing.rs bootstrap/benchmark.rs bootstrap/test_assertions.rs bootstrap/source_sites.rs bootstrap/test_coverage.rs bootstrap/test_hits.rs bootstrap/named_arguments.rs
COMPILER_SOURCES += bootstrap/sdk.rs bootstrap/update.rs install.sh install.ps1
COMPILER_SOURCES += bootstrap/watch.rs bootstrap/play.rs bootstrap/preview_tests.rs web/preview.html $(wildcard bootstrap/starter_tests/*.rv)
COMPILER_SOURCES += bootstrap/modules.rs bootstrap/symbols.rs bootstrap/methods.rs bootstrap/implementations.rs bootstrap/function_values.rs bootstrap/constraints.rs bootstrap/supertraits.rs bootstrap/obligations.rs
COMPILER_SOURCES += bootstrap/type_aliases.rs bootstrap/layout.rs bootstrap/standard_types.rs bootstrap/type_requirements.rs bootstrap/catalog_index.rs bootstrap/standard.api bootstrap/records.api bootstrap/library_types.api
COMPILER_SOURCES += bootstrap/syntax_seed.rs
COMPILER_SOURCES += bootstrap/dependencies.rs bootstrap/ir.rs bootstrap/expression_ir.rs bootstrap/locals.rs bootstrap/integers.rs bootstrap/clauses.rs bootstrap/cleanup.rs bootstrap/closure_types.rs bootstrap/generics.rs bootstrap/trait_types.rs bootstrap/associated_types.rs bootstrap/recovery.rs
COMPILER_SOURCES += $(wildcard bootstrap/lsp/*.rs) bootstrap/lsp/catalog.api bootstrap/lsp/reference.css bootstrap/lsp/reference.js
COMPILER_SOURCES += core/lantern_clock.rv core/lantern_rhythm.rv
COMPILER_SOURCES += core/lantern_scene.rv core/lantern_motion.rv core/lantern_animation.rv
COMPILER_SOURCES += core/lantern_burst.rv core/lantern_sparks.rv
COMPILER_SOURCES += core/lantern_terrain.rv core/editing.rv stdlib/modules/editing_types.rs
COMPILER_SOURCES += core/unicode.rv
COMPILER_SOURCES += core/graph.rv stdlib/modules/graph_types.rs
COMPILER_SOURCES += core/algorithms.rv core/parallel.rv core/streams.rv
COMPILER_SOURCES += core/binary.rv stdlib/modules/binary_types.rs
COMPILER_SOURCES += core/ranges.rv stdlib/modules/ranges_types.rs
COMPILER_SOURCES += core/iter.rv stdlib/modules/iter_types.rs
COMPILER_SOURCES += core/matrix.rv stdlib/modules/matrix_types.rs
COMPILER_SOURCES += core/numeric.rv stdlib/modules/numeric_types.rs
COMPILER_SOURCES += core/stats.rv stdlib/modules/stats_series.rs
COMPILER_SOURCES += core/grid.rv stdlib/modules/grid_types.rs
COMPILER_SOURCES += core/collections.rv stdlib/modules/collections_types.rs
COMPILER_SOURCES += core/history.rv stdlib/modules/history_types.rs
COMPILER_SOURCES += core/music.rv core/notes.rv stdlib/modules/music_types.rs
COMPILER_SOURCES += core/geo.rv core/pcm.rv stdlib/modules/geo_types.rs stdlib/modules/pcm_types.rs
COMPILER_SOURCES += core/resample.rv stdlib/modules/resample_types.rs
COMPILER_SOURCES += stdlib/modules/seeded.rs
COMPILER_SOURCES += stdlib/modules/ip.rs
COMPILER_SOURCES += bootstrap/byte_search.rs stdlib/modules/bytes.rs stdlib/modules/byte_runs.rs stdlib/modules/byte_segments.rs
COMPILER_SOURCES += bootstrap/spelling.rs bootstrap/constants.rs
COMPILER_SOURCES += bootstrap/operations.rs stdlib/modules/error.rs stdlib/modules/option_values.rs stdlib/modules/result_values.rs core/option.rv core/result.rv
COMPILER_SOURCES += bootstrap/starters.rs bootstrap/exercises.rs $(wildcard examples/lantern/*.rv examples/lantern/*.json)
COMPILER_SOURCES += $(wildcard docs/tutorials/*.rv docs/tutorials/*.json docs/tutorials/ferry/* docs/tutorials/post/*)
COMPONENTS := $(sort $(wildcard compiler/*.rv))
STAGE1 := build/scanner.rs
STAGE2 := build/scanner-stage2.rs
LIBRARIES := librustv_std.rlib librustv_modules.rlib librustv_audio.rlib librustv_parquet.rlib
SDK_LIBS := $(LIBRARIES) librustv_lantern.rlib librustv_visual_check.rmeta librustv_visual_check.rlib
SDK_GUIDES := stdlib/sdl.lock $(wildcard stdlib/sdl/LICENSE*.txt) $(sort $(wildcard docs/*.md docs/api/*.md docs/assets/*.png docs/tutorials/*.rv docs/tutorials/*/* docs/tutorials/*.json examples/*.rv examples/embedded/*.rv examples/embedded/*.rs examples/embedded/*.c examples/lantern/*.rv examples/lantern/*.json))
STD_FLAGS := --extern rustv_std=build/librustv_std.rlib -L build -L build/stdlib-deps
GITBOX_PORT_FILES := $(wildcard ports/gitbox/*.rv ports/gitbox/examples/*.rv ports/gitbox/gui/*.rv ports/gitbox/gui/*.desktop ports/gitbox/gui/icons/hicolor/*/apps/*.png ports/gitbox/storage/*.rs ports/gitbox/storage/*.rv ports/gitbox/compat/src/*.rs ports/gitbox/compat/tests/*.rs) ports/gitbox/compat/build.rs ports/gitbox/compat/Cargo.toml ports/gitbox/compat/Cargo.lock ports/gitbox/compat/README.md ports/gitbox/LICENSE stdlib/packages/gitbox_storage/Cargo.toml
# Track only the bootstrap files included by stdlib/lib.rs and runtime.rs.
# A frontend edit still regenerates the RustV modules below.
RUNTIME_SOURCES := $(addprefix bootstrap/,runtime.rs system.rs texture.rs inflate.rs png.rs json.rs glb.rs \
    seed_executor.rs scalar.rs pure.rs value_types.rs map_serde.rs collections.rs sets.rs maps.rs slices.rs sorting.rs exit_status.rs)
SDK_INPUTS := $(RUNTIME_SOURCES) $(wildcard ports/gitbox/storage/*.rs stdlib/packages/*/Cargo.toml stdlib/packages/*/*.rs) $(wildcard stdlib/*.rs stdlib/*/*.rs stdlib/*/Cargo.toml native/*.rs native/*.c) \
              native/Cargo.toml stdlib/Cargo.toml stdlib/Cargo.lock stdlib/modules/lfs_sync.sh stdlib/modules/lfs_ssh.py stdlib/modules/desktop.py stdlib/modules/desktop_tray.py tools/build_std.py tools/prepare_libgit2.py $(wildcard tools/patches/libgit2-*.patch)

RUST_HOST := $(shell rustc -vV | sed -n 's/^host: //p')
VENDOR_INPUTS := tools/vendor_sdk.py stdlib/Cargo.lock tools/rust-import/Cargo.lock playground/Cargo.lock \
                 tools/portable-driver/Cargo.lock ports/gitbox/compat/Cargo.lock stdlib/vendor/graphics.lock stdlib/vendor/crates.txt \
                 $(wildcard stdlib/vendor/receipts.sha256 stdlib/vendor/*.crate)
IMPORT_INPUTS := $(wildcard tools/rust-import/src/*.rs) tools/rust-import/Cargo.toml tools/rust-import/Cargo.lock

# Verify the shared source tree once for both Cargo builds. Repeated builds
# which only compile .rv applications do not walk the source tree.
CORE_MODULES := $(addprefix build/,$(addsuffix .rs,algorithms binary collections csv editing geo glob graph grid history io iter matrix music numeric option parallel pcm ranges resample result stats streams test time tween unicode))
build/vendor.toml: $(VENDOR_INPUTS) $(IMPORT_INPUTS) $(SDK_INPUTS) build/toolchain.id $(CORE_MODULES) build/gitbox_research.rs build/gitbox_training_text.rs
	python3 tools/vendor_sdk.py --prepare
	touch $@

SDK_INPUTS += $(VENDOR_INPUTS) build/vendor.toml
build/rustv-import: $(IMPORT_INPUTS) build/toolchain.id build/vendor.toml
	CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-Ctarget-feature=+crt-static" cargo build --locked --offline --config build/vendor.toml \
	    --manifest-path tools/rust-import/Cargo.toml --release --target $(RUST_HOST) --target-dir build/rust-import-target
	@set -eu; \
	staged=$$(mktemp "$(@D)/.rustv-import.XXXXXXXX"); \
	trap 'rm -f "$$staged"' EXIT; \
	install -m 755 build/rust-import-target/$(RUST_HOST)/release/rustv-import "$$staged"; \
	mv -f "$$staged" "$@"

.PHONY: bootstrap compiler sdk bench check-bootstrap FORCE
.DEFAULT_GOAL := bootstrap
SDK_HELPERS := build/cargo_build.py build/native_pack.py build/native_pack.rv
bootstrap: build/rustv0 build/rustv-import build/sdk.version $(SDK_HELPERS)
compiler: build/rustv build/rustv-import build/sdk.version $(SDK_HELPERS)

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

build/rustv1: $(COMPILER_SOURCES) $(STAGE1)
	$(call compile_stage,)

DRIVER_LIBS = $(foreach name,sha2 rustix,--extern $(name)=build/$(filter stdlib-deps/lib$(name)-%.rlib,$(file <build/sdk-deps.list)))
build/rustv-linux-driver: $(COMPILER_SOURCES) bootstrap/build_reuse.rs $(STAGE1) build/sdk-deps.list
	$(call compile_stage,, -C opt-level=2 -C target-feature=+crt-static --cfg bundled_driver -L dependency=build/stdlib-deps $(DRIVER_LIBS))

build/rustv-linker: bootstrap/linux_linker.rs build/toolchain.id
	$(call compile_staged,rustc --edition=2021 -C target-feature=+crt-static $<)

build/rustv2: $(COMPILER_SOURCES) $(STAGE2)
	$(call compile_stage,-stage2)

define compile_stage
$(call compile_staged,RUSTV_SCANNER_RS="$(abspath build/scanner$(1).rs)" \
rustc --edition=2021 $(2) --cfg rv_scanner bootstrap/compiler.rs)
endef

# Preserve a generated file's timestamp when a compiler change leaves its
# contents unchanged. The sidecar records when its inputs were last checked.
# Timestamp at the start so a concurrent source edit remains newer.
define emit_source
@set -eu; checked="$@.checked"; \
if test -f "$@" && test -f "$$checked"; then \
    stale=; \
    for input in $^; do if test "$$input" -nt "$$checked"; then stale=yes; break; fi; done; \
    if test -z "$$stale"; then exit 0; fi; \
fi; \
work=$$(mktemp -d "$(@D)/.$(@F).XXXXXXXX"); \
trap 'rm -rf "$$work"' EXIT; \
trap 'exit 1' HUP INT TERM; \
: > "$$work/started"; \
$(if $(2),$(2); )\
$(1) -o "$$work/$(@F)"; \
$(if $(3),$(3); )\
if ! cmp -s "$$work/$(@F)" "$@"; then \
    touch -r "$$work/started" "$$work/$(@F)"; \
    mv -f "$$work/$(@F)" "$@"; \
fi; \
mv -f "$$work/started" "$$checked"
endef

$(CORE_MODULES): build/%.rs: core/%.rv build/rustv0 Makefile
	$(call emit_source,build/rustv0 emit-module $(filter %.rv,$^))

build/music.rs: core/notes.rv

build/checksum.rs: core/checksum.rv build/rustv0 Makefile
	$(call emit_source,build/rustv0 emit-sync --slices $<)

SDL_KERNELS := $(sort $(wildcard stdlib/sdl/src/*.rv)) core/mesh.rv core/ink.rv core/stamp.rv
SDL_SUPPORT := $(wildcard stdlib/sdl/adapter/* stdlib/sdl/cmake/*) stdlib/sdl.lock $(wildcard stdlib/sdl/LICENSE*.txt) tools/rustv_sdl.py
build/sdl_slices.rs: $(SDL_KERNELS) $(SDL_SUPPORT) build/rustv0 Makefile
	$(call emit_source,build/rustv0 emit-sync --slices $(SDL_KERNELS),python3 tools/rustv_sdl.py)

SDK_INPUTS += tools/sdk_packages.py
SDK_PACKAGES := $(patsubst stdlib/packages/%/Cargo.toml,build/packages/lib%.rlib,$(wildcard stdlib/packages/*/Cargo.toml)) \
	build/packages/gitbox_storage.sha256
HOST_MANIFEST := build/packages/host-libraries.txt
HOST_RLIBS = $(addprefix build/stdlib-deps/,$(filter %.rlib,$(file <$(HOST_MANIFEST))))
GITBOX_STORAGE_MODULES := research binary checkouts
GITBOX_STORAGE_RS := $(addprefix build/gitbox_,$(addsuffix .rs,$(GITBOX_STORAGE_MODULES)))

$(GITBOX_STORAGE_RS): build/gitbox_%.rs: ports/gitbox/storage/%.rv build/rustv0 Makefile
	$(call emit_source,build/rustv0 emit-module $<)

build/gitbox_training_text.rs: ports/gitbox/training_text.rv build/rustv0 Makefile
	$(call emit_source,build/rustv0 emit-module $<)

SDK_ARTIFACTS := $(addprefix build/,$(LIBRARIES)) $(SDK_PACKAGES) $(HOST_MANIFEST) build/sdk-deps.list
$(SDK_ARTIFACTS) &: $(SDK_INPUTS) build/sdl_slices.rs build/checksum.rs $(CORE_MODULES) $(GITBOX_STORAGE_RS) build/gitbox_training_text.rs
	@set -eu; started=$$(mktemp build/.sdk-start.XXXXXXXX); \
	trap 'rm -f "$$started"' EXIT; \
	python3 tools/build_std.py; \
	for output in $(SDK_ARTIFACTS); do test -f "$$output"; done; \
	touch -c -r "$$started" $(SDK_ARTIFACTS)

build/lantern.rs: $(wildcard core/lantern*.rv) core/texture_pixel.rv build/rustv0 Makefile
	$(call emit_source,build/rustv0 emit-module $(filter %.rv,$^),,\
	    (echo 'use rustv_std::prelude::*;'; cat "$$work/$(@F)") > "$$work/header"; mv "$$work/header" "$$work/$(@F)")

build/librustv_lantern.rlib: build/lantern.rs build/librustv_std.rlib build/librustv_modules.rlib
	$(call compile_staged,rustc --edition=2021 -A unused -A nonstandard_style --crate-type=rlib --crate-name rustv_lantern $(STD_FLAGS) --extern rustv_modules=build/librustv_modules.rlib $<)

$(SDK_HELPERS): build/%: tools/%
	mkdir -p build
	cp $< $@

build/sdk.version: Makefile $(SDK_PACKAGES) $(HOST_MANIFEST) $(addprefix build/,$(SDK_LIBS)) build/toolchain.id
	@set -eu; version=$$(mktemp "$(@D)/.sdk.version.XXXXXXXX"); \
	trap 'rm -f "$$version"' EXIT; \
	(cat build/toolchain.id; if rustc -Zthreads=2 --print cfg >/dev/null 2>&1; then echo parallel-frontend; fi; sha256sum $(SDK_PACKAGES) $(HOST_MANIFEST) $(HOST_RLIBS) $(addprefix build/,$(SDK_LIBS))) > "$$version"; \
	chmod 644 "$$version"; mv -f "$$version" "$@"

sdk: compiler build/sdk-deps.list
	tar -C build -czf build/rustv-sdk.tar.gz rustv rustv1 rustv-import sdk.version $(notdir $(SDK_HELPERS)) $(SDK_LIBS) -T build/sdk-deps.list -C .. VERSION LICENSE README.md $(SDK_GUIDES) $(GITBOX_PORT_FILES)

bench: compiler
	python3 tools/bench.py

.PHONY: bench-native bench-updates bench-startup
bench-native: compiler
	python3 tools/bench_native.py

bench-updates: compiler
	python3 tools/bench_native.py --updates

bench-startup: compiler
	python3 tools/bench_native.py --startup

.PHONY: bench-frontend
bench-frontend: build/rustv2
	python3 tools/bench_frontend.py

.PHONY: vsix
vsix:
	python3 tools/package_extension.py

.PHONY: docs-toolchain docs lantern-starters check-docs check-docs-api
docs-toolchain:
	python3 tools/build_web_frontend.py --fetch

WEB_SDK_SOURCES := native/polygons.rs native/replay_format.rs native/clips.rs build/sound.rs $(wildcard playground/*.rs) playground/Cargo.toml playground/Cargo.lock $(addprefix stdlib/modules/,cli.rs color.rs csv_format.rs decimal.rs docopt.rs hash.rs qr.rs raster.rs raster_filters.rs sdl.rs sdl_bitmap.rs sdl_stream.rs sdl_audio_stream.rs sdl_wave.rs sdl_mesh.rs sdl_draw.rs sdl_index.rs sdl_pixels.rs sdl_stamp.rs stats.rs stats_series.rs storage.rs toml.rs toml_document.rs uuid.rs) bootstrap/texture.rs
WEB_SDK_SOURCES += $(addprefix stdlib/modules/,bytes.rs byte_runs.rs byte_segments.rs ip.rs) build/grid.rs
WEB_SDK_SOURCES += native/light_pass.rs build/light_pass.rs
build/light_pass.rs: core/light_pass.rv build/rustv0 Makefile
	$(call emit_source,build/rustv0 emit-sync --slices $<)

build/sound.rs: core/sound.rv core/notes.rv build/rustv0 Makefile
	$(call emit_source,build/rustv0 emit-sync --slices $(filter %.rv,$^))

LANTERN_API := $(sort $(wildcard native/lantern/*.rv))
build/lantern_api.rs: $(LANTERN_API) build/rustv0 Makefile
	$(call emit_source,build/rustv0 emit-module $(LANTERN_API))

# Public types for checks and a fail-on-use interface for isolated tests.
# Keep the private generation directory out of the SDK's library checksums.
build/librustv_visual_check.rmeta build/librustv_visual_check.rlib &: tools/lantern_interface.py $(wildcard native/*.rs) build/lantern_api.rs build/librustv_lantern.rlib Makefile
	@set -eu; \
	work=$$(mktemp -d "$(@D)/.rustv-interface.XXXXXXXX"); \
	trap 'rm -rf "$$work"' EXIT; \
	python3 tools/lantern_interface.py > "$$work/interface.rs"; \
	cp build/lantern_api.rs "$$work/"; \
	rustc --edition=2021 --crate-type=lib --crate-name rustv_visual_check --emit=metadata,link $(STD_FLAGS) \
	    --remap-path-prefix "$$work=build/rustv-interface" \
	    --extern rustv_modules=build/librustv_modules.rlib --extern rustv_lantern=build/librustv_lantern.rlib \
	    "$$work/interface.rs" --out-dir "$$work"; \
	mv -f "$$work/librustv_visual_check.rmeta" "$(@D)/"; \
	mv -f "$$work/librustv_visual_check.rlib" "$(@D)/"

build/lantern_art.rs: core/lantern_art.rv core/lantern_math.rv core/lantern_burst.rv core/lantern_sparks.rv build/rustv0 Makefile
	$(call emit_source,build/rustv0 emit-module $(filter %.rv,$^))

build/rustv-frontend.wasm: $(COMPILER_SOURCES) $(STAGE1) $(WEB_SDK_SOURCES) build/lantern_art.rs build/sdl_slices.rs build/checksum.rs build/vendor.toml tools/build_web_frontend.py
	python3 tools/build_web_frontend.py

docs: build/rustv-frontend.wasm build/rustv0
	python3 tools/build_docs.py

lantern-starters: docs
	python3 tools/build_lantern_gallery.py --playground

check-docs: docs compiler
	rustc --edition=2021 --test tests/polygons.rs -o build/test-polygons
	build/test-polygons
	python3 tests/docs_read.py
	node tests/sprites.cjs
	node tests/tiles.cjs
	node tests/targets.cjs
	node tests/browser_fixtures.cjs
	node tests/typed_json.cjs
	node tests/tuples.cjs
	node tests/loop_values.cjs
	node tests/try_blocks.cjs
	node tests/collection_literals.cjs
	node tests/map_operations.cjs
	node tests/type_aliases.cjs
	node tests/type_arguments.cjs
	node tests/named_arguments.cjs
	node tests/playground_tests.cjs
	node tests/lantern_starters.cjs
	node tests/editor_games.cjs
	node tests/melody.cjs
	node tests/completion.cjs
	node tests/tune.cjs
	node tests/docs_api.cjs
	node tests/local_modules.cjs
	node tests/generic_bounds.cjs
	node tests/pattern_captures.cjs
	node tests/trace.cjs
	node tests/lesson_checks.cjs
	python3 tests/lesson_checks.py
	python3 tests/exercises.py
	python3 tests/playground_export.py
	node tests/web_console.cjs build/rustv1
	python3 tests/docs.py
	node tests/lantern_raster.cjs

check-docs-api: docs compiler
	node tests/docs_api.cjs
	python3 tests/docs_api.py

ifneq ($(strip $(LANTERN_ENGINE_DIR)),)
check-docs check-docs-api: compiler-lantern
endif

# The standalone probe harness exercises internal C adapter failure paths.
build/librustv_sys.rlib: native/sys.rs native/statvfs.c build/toolchain.id
	$(CC) -std=c99 -O2 -c native/statvfs.c -o build/rvstat.o
	$(AR) rcs build/librvstat.a build/rvstat.o
	rustc --edition=2021 --crate-type=rlib --crate-name rustv_sys -L native=build native/sys.rs -o $@

.PHONY: bootstrap-report
bootstrap-report: build/rustv2
	python3 tools/bootstrap_report.py

check-bootstrap: compiler build/rustv2 build/sound.rs build/light_pass.rs build/lantern_api.rs bootstrap-report
	build/rustv2 emit-module $(LANTERN_API) -o build/lantern_api-stage2.rs
	cmp build/lantern_api.rs build/lantern_api-stage2.rs
	@set -e; for module in $(GITBOX_STORAGE_MODULES); do \
		build/rustv2 emit-module ports/gitbox/storage/$$module.rv -o build/gitbox_$$module-stage2.rs; \
		cmp build/gitbox_$$module.rs build/gitbox_$$module-stage2.rs; \
	done
	build/rustv2 emit-module ports/gitbox/training_text.rv -o build/gitbox_training_text-stage2.rs
	cmp build/gitbox_training_text.rs build/gitbox_training_text-stage2.rs
	build/rustv2 build ports/gitbox/training_text.rv tests/gitbox_training_text.rv -o build/test-gitbox-training-text
	build/test-gitbox-training-text
	build/rustv2 emit-module core/tween.rv -o build/tween-stage2.rs
	cmp build/tween.rs build/tween-stage2.rs
	build/rustv2 emit-module core/unicode.rv -o build/unicode-stage2.rs
	cmp build/unicode.rs build/unicode-stage2.rs
	build/rustv2 emit-module core/editing.rv -o build/editing-stage2.rs
	cmp build/editing.rs build/editing-stage2.rs
	build/rustv2 emit-module core/graph.rv -o build/graph-stage2.rs
	cmp build/graph.rs build/graph-stage2.rs
	build/rustv2 emit-module core/algorithms.rv -o build/algorithms-stage2.rs
	cmp build/algorithms.rs build/algorithms-stage2.rs
	build/rustv2 emit-module core/binary.rv -o build/binary-stage2.rs
	cmp build/binary.rs build/binary-stage2.rs
	build/rustv2 emit-module core/ranges.rv -o build/ranges-stage2.rs
	cmp build/ranges.rs build/ranges-stage2.rs
	build/rustv2 emit-module core/io.rv -o build/io-stage2.rs
	cmp build/io.rs build/io-stage2.rs
	build/rustv2 emit-module core/iter.rv -o build/iter-stage2.rs
	cmp build/iter.rs build/iter-stage2.rs
	build/rustv2 emit-module core/matrix.rv -o build/matrix-stage2.rs
	cmp build/matrix.rs build/matrix-stage2.rs
	build/rustv2 emit-module core/numeric.rv -o build/numeric-stage2.rs
	cmp build/numeric.rs build/numeric-stage2.rs
	build/rustv2 emit-module core/streams.rv -o build/streams-stage2.rs
	cmp build/streams.rs build/streams-stage2.rs
	build/rustv2 emit-module core/parallel.rv -o build/parallel-stage2.rs
	cmp build/parallel.rs build/parallel-stage2.rs
	build/rustv2 emit-module core/option.rv -o build/option-stage2.rs
	cmp build/option.rs build/option-stage2.rs
	build/rustv2 emit-module core/result.rv -o build/result-stage2.rs
	cmp build/result.rs build/result-stage2.rs
	build/rustv2 emit-module core/stats.rv -o build/stats-stage2.rs
	cmp build/stats.rs build/stats-stage2.rs
	build/rustv2 emit-module core/test.rv -o build/test-stage2.rs
	cmp build/test.rs build/test-stage2.rs
	build/rustv2 emit-module core/grid.rv -o build/grid-stage2.rs
	cmp build/grid.rs build/grid-stage2.rs
	build/rustv2 emit-module core/collections.rv -o build/collections-stage2.rs
	cmp build/collections.rs build/collections-stage2.rs
	build/rustv2 emit-module core/history.rv -o build/history-stage2.rs
	cmp build/history.rs build/history-stage2.rs
	build/rustv2 emit-module core/music.rv core/notes.rv -o build/music-stage2.rs
	cmp build/music.rs build/music-stage2.rs
	build/rustv2 emit-module core/geo.rv -o build/geo-stage2.rs
	cmp build/geo.rs build/geo-stage2.rs
	build/rustv2 emit-module core/pcm.rv -o build/pcm-stage2.rs
	cmp build/pcm.rs build/pcm-stage2.rs
	build/rustv2 emit-module core/resample.rv -o build/resample-stage2.rs
	cmp build/resample.rs build/resample-stage2.rs
	python3 tests/aliases.py
	python3 tests/local_modules.py
	python3 tests/lsp.py --catalog
	python3 tests/import_paths.py
	python3 tests/type_parser.py
	python3 tests/tuples.py
	python3 tests/type_aliases.py
	python3 tests/type_arguments.py
	python3 tests/named_arguments.py
	python3 tests/default_arguments.py
	python3 tests/methods.py
	python3 tests/receiver_types.py
	python3 tests/associated.py
	python3 tests/traits.py
	python3 tests/where_clauses.py
	python3 tests/generic_traits.py
	python3 tests/associated_types.py
	python3 tests/trait_defaults.py
	python3 tests/supertraits.py
	python3 tests/user_iteration.py
	python3 tests/function_values.py
	python3 tests/closure_types.py
	python3 tests/library_functions.py
	python3 tests/library_catalog.py
	python3 tests/signatures.py
	python3 tests/symbols.py
	python3 tests/staged_build.py
	python3 tests/frontend_benchmark.py
	python3 tests/frontend_profile.py
	python3 tests/source_compatibility.py
	python3 tests/reproducible.py
	python3 tests/incremental.py
	python3 tests/value_calls.py
	python3 tests/direct_calls.py
	python3 tests/invocations.py
	python3 tests/native_measurements.py
	python3 tests/borrowed_reads.py
	python3 tests/value_transfers.py
	python3 tests/buffer_reads.py
	python3 tests/indexed_reads.py
	python3 tests/declarations.py
	python3 tests/binary_expressions.py
	python3 tests/operator_order.py
	python3 tests/instructions.py
	python3 tests/folding.py
	python3 tests/bit_updates.py
	python3 tests/widths.py
	python3 tests/arrays.py
	python3 tests/syntax.py
	python3 tests/generic_bounds.py
	python3 tests/spelling.py
	python3 tests/generic_bodies.py
	python3 tests/numeric_bounds.py
	python3 tests/type_requirements.py
	python3 tests/obligations.py
	python3 tests/fast_check.py
	python3 tests/sdk_signatures.py
	python3 tests/type_report.py
	python3 tests/source_diagnostics.py
	python3 tests/recovery.py
	python3 tests/compiler_fuzz.py --native
	python3 tests/compiler_fuzz.py --native --declarations
	python3 tests/standard_records.py
	python3 tests/library_types.py
	python3 tests/standard_calls.py
	python3 tests/standard_labels.py
	python3 tests/edit_sessions.py
	python3 tests/literals.py
	python3 tests/constants.py
	python3 tests/interpolation.py
	python3 tests/format_fields.py
	python3 tests/patterns.py
	python3 tests/pattern_coverage.py
	python3 tools/standard_signatures.py
	rustc --edition=2021 --test tests/catalog_index.rs -o build/test-catalog-index
	build/test-catalog-index
	python3 tests/inference.py
	python3 tests/inference_holes.py
	python3 tests/inference_graphs.py
	python3 tests/comparisons.py
	python3 tests/control_paths.py
	python3 tests/defer.py
	python3 tests/layouts.py
	python3 tests/boxed_values.py
	python3 tests/synchronous.py
	python3 tests/inline_modules.py
	python3 tests/host_functions.py
	python3 tests/native_library.py
	python3 tests/assets.py build/rustv2
	build/rustv2 emit-sync --slices $(SDL_KERNELS) -o build/sdl_slices-stage2.rs
	cmp build/sdl_slices.rs build/sdl_slices-stage2.rs
	build/rustv2 emit-sync --slices core/sound.rv core/notes.rv -o build/sound-stage2.rs
	cmp build/sound.rs build/sound-stage2.rs
	build/rustv2 emit-sync --slices core/light_pass.rv -o build/light_pass-stage2.rs
	cmp build/light_pass.rs build/light_pass-stage2.rs
	rustc --edition=2021 --test tests/light_pass.rs -o build/test-light-pass
	build/test-light-pass
	build/rustv2 emit-sync --slices core/checksum.rv -o build/checksum-stage2.rs
	cmp build/checksum.rs build/checksum-stage2.rs
	python3 tests/launch.py
	python3 tests/projects.py
	python3 tests/workspaces.py
	python3 tests/locks.py
	python3 tests/format.py
	python3 tests/test_runner.py
	python3 tests/test_cases.py
	python3 tests/test_coverage.py
	python3 tests/benchmark.py
	python3 tests/inspection.py
	python3 tests/project_docs.py
	python3 tests/lantern_tests.py
	build/rustv1 test tests/lantern_menu.rv
	python3 tests/sdk_commands.py
	python3 tests/runtime_inputs.py
	python3 tests/runtime_selection.py
	python3 tests/sdk_package_list.py
	python3 tests/installer_download.py
	python3 tests/release_archives.py
	python3 tests/watch.py
	python3 tests/records.py
	python3 tests/diagnostics.py
	build/rustv1 build ports/geometry.rv -o build/geometry
	build/geometry
	build/rustv2 build examples/word_count.rv -o build/stage2-word-count
	build/stage2-word-count "pear apple pear" > build/stage2.actual
	printf 'apple,1\npear,2\n' | cmp - build/stage2.actual

.PHONY: check-language
check-language: compiler build/rustv2
	python3 tests/language_guide.py
	sh tests/control_flow.sh
	python3 tests/target_parity.py
	python3 tests/index_writes.py
	python3 tests/collection_literals.py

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
	build/rustv1 run examples/sensor_peaks.rv > build/sensor-peaks.actual
	printf 'freezer -14 above limit\nhumidity 45 within limit\n' | cmp - build/sensor-peaks.actual
	build/rustv1 build examples/station_report.rv -o build/station-report
	build/station-report > build/station-report.actual
	printf 'lake 1\npine 2\nhill missing\n' | cmp - build/station-report.actual
	build/rustv1 build tests/images.rv -o build/test-images
	build/test-images
	build/rustv1 build examples/movement.rv -o build/movement
	build/movement > build/movement.actual
	printf '3.0\n2.0\n' | cmp - build/movement.actual
	build/rustv1 build examples/word_count.rv -o build/word_count
	build/word_count "pear apple pear" > build/word-count.actual
	printf 'apple,1\npear,2\n' | cmp - build/word-count.actual
	build/word_count "роза　pear  роза" > build/word-count.actual
	printf 'pear,1\nроза,2\n' | cmp - build/word-count.actual
	build/word_count "ro,jo　Apple ro,jo" > build/word-count.actual
	printf 'Apple,1\n"ro,jo",2\n' | cmp - build/word-count.actual
	build/rustv1 build examples/tasks.rv -o build/tasks
	build/tasks

.PHONY: check-standard check-interop
check-standard: compiler build/rustv0 build/rustv2
	@set -eu; for stage in 0 1; do \
		build/rustv$$stage build tests/report_values.rv -o build/test-report-values; \
		build/test-report-values; \
		build/rustv$$stage build tests/parquet_browser.rv -o build/test-parquet-browser; \
		build/test-parquet-browser; \
		build/rustv$$stage build tests/geo.rv -o build/test-geo; \
		build/test-geo; \
		build/rustv$$stage build tests/pcm.rv -o build/test-pcm; \
		build/test-pcm; \
		build/rustv$$stage build tests/resample.rv -o build/test-resample; \
		build/test-resample; \
		build/rustv$$stage build tests/seeded.rv -o build/test-seeded; \
		build/test-seeded > build/seeded.actual; \
		printf 'seeded\n' | cmp - build/seeded.actual; \
		build/rustv$$stage build tests/outcomes.rv -o build/test-outcomes; \
		build/test-outcomes > build/outcomes.actual; \
		printf 'fallback\noutcomes\n' | cmp - build/outcomes.actual; \
		build/rustv$$stage build tests/editing.rv -o build/test-editing; \
		build/test-editing; \
		build/rustv$$stage build tests/grid.rv -o build/test-grid; \
		build/test-grid > build/grid.actual; \
		printf '6 cells, 3 islands\n' | cmp - build/grid.actual; \
		build/rustv$$stage build tests/history.rv -o build/test-history; \
		build/test-history > build/history.actual; \
		printf 'two 16\n' | cmp - build/history.actual; \
		build/rustv$$stage build tests/music.rv -o build/test-music; \
		build/test-music > build/music.actual; \
		printf 'G4+B4 ~ | . ~ F4\n' | cmp - build/music.actual; \
		build/rustv$$stage build tests/tween.rv -o build/test-tween; \
		build/test-tween > build/tween.actual; \
		printf 'curves\n' | cmp - build/tween.actual; \
		build/rustv$$stage build tests/seq.rv -o build/test-seq; \
		build/rustv$$stage build tests/callbacks.rv -o build/test-callbacks; \
		build/test-callbacks > build/callbacks.actual; \
		printf 'Table 1 SKY, Table 2 PIP\n' | cmp - build/callbacks.actual; \
		build/test-seq > build/seq.actual; \
		printf '1\n2\n3\n1\n2\n3\n1\n2\n1\n2\n1\n2\n1\n' | cmp - build/seq.actual; \
		build/rustv$$stage build tests/seq_async.rv -o build/test-seq-async; \
		build/test-seq-async > build/seq-async.actual; \
		printf '1\n2\n3\ndone\n' | cmp - build/seq-async.actual; \
	done
	build/rustv1 build tests/sdl.rv -o build/test-sdl
	build/test-sdl
	build/rustv1 build tests/sdl_streams.rv -o build/test-streams
	build/test-streams
	build/rustv1 build tests/sdl_time.rv -o build/test-sdl-time
	build/test-sdl-time
	rustc --edition=2021 --test tests/mesh.rs -o build/test-mesh
	build/test-mesh
	rustc --edition=2021 --test tests/stamp.rs $(STD_FLAGS) --extern rustv_modules=build/librustv_modules.rlib -o build/test-stamp
	build/test-stamp
	rustc --edition=2021 --test stdlib/modules/watch.rs $(STD_FLAGS) \
	    --extern notify=build/$$(grep '^stdlib-deps/libnotify-' build/sdk-deps.list) \
	    --extern tokio=build/$$(grep '^stdlib-deps/libtokio-' build/sdk-deps.list) -o build/test-watch-events
	build/test-watch-events
	python3 tests/lantern_package.py
	python3 tests/generated_sources.py
	python3 tests/vendor_sources.py
	python3 tests/standard.py
	python3 tests/queue_values.py
	python3 tests/queue_storage.py
	python3 tests/ordered_collections.py
	python3 tests/rings.py
	python3 tests/hash_tables.py
	python3 tests/algorithms.py
	python3 tests/hash_keys.py
	python3 tests/ordered_types.py
	python3 tests/graph.py
	python3 tests/graph_analysis.py
	python3 tests/ranges.py
	python3 tests/binary.py
	python3 tests/binary_layouts.py
	python3 tests/integer_math.py
	python3 tests/iter.py
	python3 tests/iter_pipelines.py
	python3 tests/validation.py
	python3 tests/matrix.py
	python3 tests/numeric.py
	python3 tests/stream_traits.py
	python3 tests/stats_numeric.py
	python3 tests/stats_windows.py
	python3 tests/outcomes.py
	python3 tests/structured_errors.py
	python3 tests/json_stream.py
	python3 tests/csv_typed.py
	python3 tests/text_storage.py
	python3 tests/unicode.py
	python3 tests/frequency.py
	python3 tests/raster_filters.py
	python3 tests/storage.py
	python3 tests/scene_motion.py
	python3 tests/desktop_actions.py
	python3 tests/task_channels.py
	python3 tests/parallel.py
	rustc --edition=2021 --test tests/task_pool.rs $(STD_FLAGS) --extern rustv_modules=build/librustv_modules.rlib \
	    --extern tokio=build/$$(grep '^stdlib-deps/libtokio-' build/sdk-deps.list) -o build/test-task-pool
	build/test-task-pool
	python3 tests/sqlite_snapshot.py build/rustv0 build/rustv1
	python3 tests/sqlite_store.py build/rustv0 build/rustv1
	python3 tests/local_http.py build/rustv0 build/rustv1
	cargo test --locked --offline --config build/vendor.toml --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p clock_metrics -p directory_reader -p file_metadata -p host_metrics -p volume_metrics -p pressure_metrics -p windows_metrics
	@set -e; for stage in 0 1 2; do \
		build/rustv$$stage build --sdk-only tests/clock_metrics.rv -o build/test-clock-metrics; \
		build/test-clock-metrics; \
		build/rustv$$stage build --sdk-only tests/directory_reader.rv -o build/test-directory-reader; \
		build/test-directory-reader; \
		build/rustv$$stage build --sdk-only tests/file_metadata.rv -o build/test-file-metadata; \
		build/test-file-metadata; \
		build/rustv$$stage build --sdk-only tests/host_metrics.rv -o build/test-host-metrics; \
		build/test-host-metrics; \
		build/rustv$$stage build --sdk-only tests/volume_metrics.rv -o build/test-volume-metrics; \
		build/test-volume-metrics; \
		build/rustv$$stage build --sdk-only tests/pressure_metrics.rv -o build/test-pressure-metrics; \
		build/test-pressure-metrics; \
		build/rustv$$stage build --sdk-only tests/windows_metrics.rv -o build/test-windows-metrics; \
		build/test-windows-metrics; \
		build/rustv$$stage build --sdk-only tests/gzip.rv -o build/test-gzip; \
		build/test-gzip; \
	done
	python3 tests/sdk_cli.py
	python3 tests/module_targets.py
	python3 tests/synchronous_ip.py
	python3 tests/synchronous_utf16.py
	python3 tests/checksums.py
	python3 tests/http_server.py
	python3 tests/http_client.py
	python3 tests/streams.py
	python3 tests/file_streams.py
	python3 tests/io_scopes.py
	python3 tests/file_ops.py
	python3 tests/net.py
	python3 tests/crypto.py
	python3 tests/data.py
	python3 tests/terminal.py
	build/rustv0 build tests/qr.rv -o build/test-qr-seed
	build/test-qr-seed
	build/rustv1 build tests/qr.rv -o build/test-qr
	build/test-qr
	build/rustv0 build tests/color.rv -o build/test-color-seed
	build/test-color-seed
	build/rustv1 build tests/color.rv -o build/test-color
	build/test-color
	build/rustv0 build tests/identifiers.rv -o build/test-ids-seed
	timeout 20 build/test-ids-seed
	build/rustv1 build tests/identifiers.rv -o build/test-ids
	timeout 20 build/test-ids
	build/rustv0 build tests/toml_document.rv -o build/test-toml-seed
	build/test-toml-seed
	build/rustv1 build tests/toml_document.rv -o build/test-toml
	build/test-toml
	build/rustv1 build examples/toml_query.rv -o build/toml-query
	build/toml-query > build/toml-query.actual
	printf 'demo\n# settings\n[app]\nname = "Lantern" # shown in the window\n' | cmp - build/toml-query.actual
	build/rustv1 build examples/byte_view.rv -o build/byte-view
	printf 'xRV\377' | NO_COLOR=1 build/byte-view -s1 -c3 > build/byte-view.actual
	printf '00000001 52 56 FF\n' | cmp - build/byte-view.actual
	printf 'xRV\377' | NO_COLOR=1 build/byte-view --offset 1 --length 256 > build/byte-view.actual
	printf '00000001 52 56 FF\n' | cmp - build/byte-view.actual
	@for option in --length=0 --bytes=257; do \
	    NO_COLOR=1 build/byte-view "$$option" build/missing-input 2> build/byte-view.err && exit 1; \
	    test $$? -eq 2 && grep -Fq '1..=256' build/byte-view.err || exit 1; \
	done
	build/rustv1 build examples/replace.rv -o build/replace
	printf 'draft draft\ndraft' | build/replace > build/replace.actual
	printf 'ready draft\nready' | cmp - build/replace.actual
	build/rustv1 build examples/music_catalog.rv -o build/music_catalog
	build/music_catalog > build/music_catalog.actual
	printf '"Cello, live",https://example.org/music/cello.wav\n' | cmp - build/music_catalog.actual

check-interop: compiler
	python3 tests/native_project.py build/rustv1
	python3 tests/native_pack.py build
	python3 tests/sdk_only.py build/rustv0 build/rustv1
	python3 tests/rust_import.py build/rustv-import build/rustv1
	python3 tests/rust_import_numeric.py build/rustv-import build/rustv1
	python3 tests/rust_import_paths.py build/rustv-import build/rustv1
	python3 tests/rust_import_control.py build/rustv-import build/rustv1
	python3 tests/rust_import_records.py build/rustv-import build/rustv1
	python3 tests/rust_import_bytes.py build/rustv-import build/rustv1
	build/rustv1 check examples/rust_url/main.rv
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
	@test -x "$(GITBOX_REFERENCE_CLI)" || { echo "Set GITBOX_REFERENCE_CLI to the reference executable" >&2; exit 1; }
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

LINUX_SDK_INPUTS := VERSION LICENSE README.md $(SDK_GUIDES) $(GITBOX_PORT_FILES) $(wildcard stdlib/packages/*/*/tests.rs) tools/package_backend.py tools/lantern_package.py tools/release_sources.py tools/check_staged_sdk.py build/rustv-import build/sdk.version $(SDK_HELPERS) build/sdk-deps.list build/rustv-linux-driver build/rustv-linker build/librustv_sdk.so
build/rustv-linux-sdk.tar.gz: $(LINUX_SDK_INPUTS)
	python3 tools/package_backend.py

# A self-contained compiler and browser editor. The core-only package keeps
# its existing native build dependencies.
.PHONY: sdk-linux-playground
sdk-linux-playground: $(LINUX_SDK_INPUTS) docs
	python3 tools/package_backend.py --playground

# Selecting an engine is optional. Its pinned manifest controls source packaging.
.PHONY: compiler-lantern sdk-linux-lantern check-lantern
compiler-lantern: compiler build/sound.rs build/light_pass.rs build/lantern_api.rs native/lighting.rs native/light_pass.rs native/clips.rs native/lantern.rs native/contact_stream.rs native/gamepad.rs native/effects.rs native/sprites.rs native/typeface.rs native/widgets.rs native/polygons.rs native/replay.rs native/replay_format.rs tools/build_lantern.py tools/rustv_sdl.py tools/lantern_sdl.cmake stdlib/sdl.lock
	python3 tools/build_lantern.py "$(LANTERN_ENGINE_DIR)" $(LANTERN_BINDING_TESTS)

check-lantern: LANTERN_BINDING_TESTS := --test
check-lantern: compiler-lantern
	python3 tests/lantern_build.py "$(LANTERN_ENGINE_DIR)"
	python3 tests/sdl_sources.py
	python3 tests/launch.py build/lantern-local
	python3 tests/lantern.py build/lantern-local

sdk-linux-lantern: $(LINUX_SDK_INPUTS) check-lantern
	python3 tools/package_backend.py --lantern

# Opt-in cross compiler. Desktop-only builds need no WebAssembly sysroot.
.PHONY: compiler-lantern-web check-lantern-web sdk-linux-lantern-web
compiler-lantern-web: compiler-lantern
	python3 tools/build_lantern_web.py "$(LANTERN_ENGINE_DIR)"

check-lantern-web: check-lantern compiler-lantern-web docs
	node tests/typed_json.cjs build/lantern-local
	node tests/web_console.cjs build/lantern-local/rustv1 --compiled
	node tests/voice_parity.cjs
	python3 tests/diagnostics.py build/lantern-local
	python3 tests/web_target.py build/lantern-local --compare-playground

sdk-linux-lantern-web: $(LINUX_SDK_INPUTS) check-lantern-web
	python3 tools/package_backend.py --lantern --web

.PHONY: sdk-linux-full
sdk-linux-full: build/rustv-linux-full-sdk.tar.gz

build/rustv-linux-full-sdk.tar.gz: build/rustv-linux-sdk.tar.gz tools/package_engines.py tools/document-engines/Dockerfile
	python3 tools/package_engines.py

.PHONY: check-sdk-linux-full
check-sdk-linux-full: sdk-linux-full
	python3 tests/full_sdk.py build/rustv-linux-full-sdk.tar.gz
