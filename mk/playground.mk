# SPDX-License-Identifier: GPL-3.0-only
# WebAssembly frontend, shared graphics helpers and Lantern checks.

# Lower the native RustV implementations once, with the same importer as
# the SDK adapters. Keep generated sources separate from the public modules.
VISUAL_MODULES := $(patsubst native/visual/%.rv,build/visual/%.rs,$(wildcard native/visual/*.rv))
$(VISUAL_MODULES): build/visual/%.rs: native/visual/%.rv build/rustv-native $(GENERATOR_RULES) mk/playground.mk
	@mkdir -p $(@D)
	$(call emit_source,build/rustv-native $<,,,stdout)

# Keep the test modules together so the same relative imports work in
# hosted builds, standalone kits and independent renderer checks.
LANTERN_TESTS := build/tests/lantern
$(LANTERN_TESTS)/%.rs: tests/programs/lantern/device/%.rv build/rustv-native $(GENERATOR_RULES) mk/playground.mk
	@mkdir -p $(@D)
	$(call emit_source,build/rustv-native $<,,,stdout)

.PHONY: check-render-fixtures check-render-spans check-render-slices
check-render-fixtures: check-render-spans check-render-slices
check-render-spans: $(LANTERN_TESTS)/polygons.rs build/visual/polygons.rs
	rustc --edition=2021 --test $< -o build/test-polygons
	build/test-polygons

check-render-slices: $(addprefix $(LANTERN_TESTS)/,mesh.rs ink.rs pixels.rs) build/sdl_slices.rs
	rustc --edition=2021 --test $< -o build/test-mesh
	build/test-mesh

# The WebAssembly crate and its nested modules live together so relative
# module paths resolve the same way in every SDK and documentation build.
PLAYGROUND_BINDINGS := $(patsubst playground/wasm/%.rv,build/playground/%.rs,$(sort $(wildcard playground/wasm/*.rv)))
$(PLAYGROUND_BINDINGS): build/playground/%.rs: playground/wasm/%.rv build/rustv-native $(GENERATOR_RULES) mk/playground.mk
	@mkdir -p $(@D)
	$(call emit_source,build/rustv-native $<,,,stdout)

build/browser_saves.rs: web/runtime/saves.rv build/rustv-native $(GENERATOR_RULES) mk/playground.mk
	$(call emit_source,build/rustv-native $<,,,stdout)

WEB_SDK_SOURCES := build/storage_host.rs build/browser_saves.rs build/visual/polygons.rs build/visual/replay_keys.rs build/visual/clips.rs build/sound.rs \
    $(PLAYGROUND_BINDINGS) playground/Cargo.toml playground/Cargo.lock build/host_auth.rs build/host_hash.rs build/host_uuid.rs \
    build/host_cli.rs build/host_windows_arguments.rs build/host_csv_typed.rs \
    build/runtime_texture_adapter.rs build/texture_pixels.rs $(SDL_ADAPTERS) $(IMAGE_ADAPTERS)
WEB_SDK_SOURCES += $(VALUE_BINDINGS) build/cli.rs build/docopt.rs build/grid.rs build/seq.rs
WEB_SDK_SOURCES += build/encoding.rs build/host_encoding.rs build/host_encoding_values.rs build/url.rs build/url_host.rs build/url_scope.rs build/uuid.rs
WEB_SDK_SOURCES += build/visual/light_pass.rs build/light_pass.rs build/csv.rs build/unicode_text.rs build/playground_toml.rs \
    build/color.rs build/qr.rs build/raster.rs
WEB_SDK_SOURCES += build/docopt_host.rs build/stats_population.rs build/series_host.rs build/stats_types.rs build/stats_series.rs
WEB_SDK_SOURCES += build/host_digest_stream.rs build/host_sha256_stream.rs
WEB_SDK_SOURCES += build/runtime_callbacks.rs build/host_error.rs build/error_host.rs build/error_context.rs build/error.rs
WEB_SDK_SOURCES += build/host_math_values.rs build/bounds_host.rs build/math.rs
WEB_SDK_SOURCES += build/tracing.rs
WEB_SDK_SOURCES += build/codec_buffers.rs build/compression_api.rs build/compression_host.rs build/gzip_memory.rs \
    build/compression.rs build/snappy.rs build/zstandard.rs
WEB_SDK_SOURCES += build/csv_format_host.rs build/json_source_host.rs build/record_nodes_host.rs \
    build/toml_values.rs build/json_model.rs build/playground_json.rs
WEB_SDK_SOURCES += build/regex.rs build/regex_template.rs
WEB_SDK_SOURCES += build/random.rs build/seeded.rs
# The worker has a dynamic value model. Native typed record adapters
# belong to the normal SDK and compiled web programs.
build/playground_toml.rs: core/toml/toml.rv $(TOML_TREE_SOURCES) build/rustv0 $(GENERATOR_RULES) mk/playground.mk
	$(call emit_source,build/rustv0 emit-module $(filter %.rv,$^))

PLAYGROUND_JSON := $(JSON_SCAN_SOURCES) playground/reply.rv playground/csv_input.rv
build/playground_json.rs: $(PLAYGROUND_JSON) build/rustv0 $(GENERATOR_RULES) mk/playground.mk
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::unicode::shared::rustv $(PLAYGROUND_JSON))

build/light_pass.rs: core/lantern/light_pass.rv build/rustv0 $(GENERATOR_RULES) mk/playground.mk
	$(call emit_source,build/rustv0 emit-sync --slices $<)

build/sound.rs: core/audio/sound.rv core/music/notes.rv build/rustv0 $(GENERATOR_RULES) mk/playground.mk
	$(call emit_source,build/rustv0 emit-sync --slices $(filter %.rv,$^))

LANTERN_API := $(sort $(wildcard native/lantern/*.rv))
build/lantern_api.rs: $(LANTERN_API) build/rustv0 $(GENERATOR_RULES) mk/playground.mk
	$(call emit_source,build/rustv0 emit-module $(LANTERN_API))

# Public types for checks and a fail-on-use interface for isolated tests.
# Keep the private generation directory out of the SDK's library checksums.
define compile_visual_check
@set -eu; \
	work=$$(mktemp -d "$(@D)/.rustv-interface.XXXXXXXX"); \
	trap 'rm -rf "$$work"' EXIT; \
	python3 tools/lantern_interface.py > "$$work/interface.rs"; \
	cp build/lantern_api.rs "$$work/"; \
	rustc --edition=2021 --crate-type=lib --crate-name rustv_visual_check --emit=metadata,link $(1) \
	    --remap-path-prefix "$$work=build/rustv-interface" \
	    --extern rustv_modules=$(@D)/librustv_modules.rlib --extern rustv_lantern=$(@D)/librustv_lantern.rlib \
	    "$$work/interface.rs" --out-dir "$$work"; \
	mv -f "$$work/librustv_visual_check.rmeta" "$(@D)/"; \
	mv -f "$$work/librustv_visual_check.rlib" "$(@D)/"
endef

build/librustv_visual_check.rmeta build/librustv_visual_check.rlib &: tools/lantern_interface.py $(VISUAL_MODULES) \
    build/lantern_api.rs build/librustv_lantern.rlib $(GENERATOR_RULES) mk/playground.mk
	$(call compile_visual_check,$(STD_FLAGS))

define record_visual_check
$(1)/librustv_visual_check.rmeta $(1)/librustv_visual_check.rlib &: tools/lantern_interface.py $(VISUAL_MODULES) \
    build/lantern_api.rs $(1)/librustv_lantern.rlib $(GENERATOR_RULES) mk/playground.mk
	$$(call compile_visual_check,$$(call record_flags,$(1)))
endef
$(eval $(call record_visual_check,$(DIRECT_KIT)))
$(eval $(call record_visual_check,$(SERDE_KIT)))

build/lantern_art.rs: core/lantern/lantern_art.rv core/lantern/lantern_math.rv core/lantern/lantern_burst.rv \
    core/lantern/lantern_sparks.rv build/rustv0 $(GENERATOR_RULES) mk/playground.mk
	$(call emit_source,build/rustv0 emit-module $(filter %.rv,$^))

build/rustv-frontend.wasm: $(STAGED_COMPILER_SOURCES) $(STAGE1) $(WEB_SDK_SOURCES) build/lantern_art.rs build/sdl_api.rs \
    build/bytes.rs build/checksum.rs build/hash.rs build/digests.rs build/rustv-native web/sdk_build.rv \
    tools/build_web_frontend.py tools/vendor_sdk.py
	python3 tools/build_web_frontend.py
