# SPDX-License-Identifier: GPL-3.0-only
# Native and WebAssembly Lantern engine targets.

# The ordinary compiler stays offline and needs neither native submodule.
# Restrict the default to Lantern targets so docs-only builds stay independent.
LANTERN_SOURCE = $(or $(strip $(LANTERN_ENGINE_DIR)),$(CURDIR)/stdlib/lantern)
.PHONY: lantern-bindings compiler-lantern compiler-lantern-direct compiler-lantern-serde sdk-linux-lantern \
    check-lantern check-lantern-direct check-lantern-serde
# Keep the native record ABI paired with its visual binding. Both profiles
# use the same locked engine and SDL source tree.
compiler-lantern: compiler
compiler-lantern-direct: direct-sdk
compiler-lantern-serde: serde-sdk
# A verified SDK refresh only needs the generated engine inputs. Keep
# that list here so every installer follows additions to native/visual.
lantern-bindings: build/sound.rs build/light_pass.rs build/lantern_api.rs $(VISUAL_MODULES) $(LANTERN_TESTS)/contacts_device.rs
compiler-lantern compiler-lantern-direct compiler-lantern-serde: lantern-bindings \
    tools/build_lantern.py tools/rustv_sdl.py tools/game_sources.py stdlib/lantern.lock \
    stdlib/sdl.lock
	python3 tools/build_lantern.py "$(LANTERN_SOURCE)" \
	    $(patsubst compiler-lantern-%,--%-records,$(filter compiler-lantern-%,$@)) $(LANTERN_BINDING_TESTS)

# Keep the optional game archive outside the base command SDK. This kit
# uses the same RustV-SDL build, with local records and command libraries.
# Project importers and visual archives reference a specific command
# library. Keep all profile-specific outputs separate when switching kits.
GAME_PROFILE := standalone
ifeq ($(RUSTV_SERVICE_SDK),1)
GAME_PROFILE := service
ifeq ($(RUSTV_SYSTEM_GIT),1)
GAME_PROFILE := developer
compiler-lantern-standalone: compiler-os-standalone compiler-arduino-standalone
endif
endif
COMMAND_GAME := build/lantern-$(GAME_PROFILE)

.PHONY: developer-lantern check-developer-lantern
developer-lantern:
	$(MAKE) RUSTV_SERVICE_SDK=1 RUSTV_SYSTEM_GIT=1 compiler-lantern-standalone

check-developer-lantern:
	$(MAKE) RUSTV_SERVICE_SDK=1 RUSTV_SYSTEM_GIT=1 check-lantern-standalone
	build/lantern-developer/rustv run tests/programs/lantern/developer.rv -- build/lantern-developer

# Build the verifier separately from the kit. Its expected hashes and the
# project license travel with it, even when the installation is relocated.
DEVELOPER_GAME := build/lantern-developer
KIT_COMPILER := $(DEVELOPER_GAME)/rustv
KIT_CHECKS := tools/command_profile.rv tools/kit/catalog.rv tools/kit/prepare.rv
KIT_INSTALL := tools/kit/catalog.rv tools/kit/install.rv
include mk/ide.mk
.PHONY: developer-kit developer-kit-manual check-developer-kit
developer-kit-manual: docs
developer-kit developer-kit-manual: ide $(KIT_CHECKS) $(KIT_INSTALL) tools/kit/embedded.rv tools/kit/guide.md $(PROJECT_NOTICES)
	@set -eu; work=$$(mktemp -d build/.developer-kit.XXXXXXXX); \
	trap 'rm -rf "$$work"' EXIT; trap 'exit 1' HUP INT TERM; \
	cp build/toolchain.id stdlib/lantern.lock stdlib/sdl.lock VERSION $(PROJECT_NOTICES) tools/kit/embedded.rv tools/kit/guide.md "$$work"; \
	$(KIT_COMPILER) run $(KIT_CHECKS) -- $(DEVELOPER_GAME) "$$work" $(if $(filter developer-kit-manual,$@),build/site); \
	$(KIT_COMPILER) build -O $(KIT_INSTALL) "$$work/embedded.rv" -o "$$work/rustv-kit"; \
	mv -f "$$work/rustv-kit" build/$(if $(filter developer-kit-manual,$@),rustv-kit-manual,rustv-kit)

check-developer-kit: developer-kit
	$(KIT_COMPILER) test $(KIT_CHECKS) tests/programs/lantern/kit_receipts.rv
	@set -eu; work=$$(mktemp -d build/.developer-install.XXXXXXXX); \
	trap 'rm -rf "$$work"' EXIT; trap 'exit 1' HUP INT TERM; \
	build/rustv-kit install $(DEVELOPER_GAME) "$$work/new kit"; \
	mv "$$work/new kit" "$$work/moved kit"; \
	build/rustv-kit verify "$$work/moved kit"; \
	"$$work/moved kit/rustv" ide --help; \
	python3 tests/sdk/studio_mcp.py "$$work/moved kit"; \
	"$$work/moved kit/rustv" test examples/shape_classifier.rv; \
	"$$work/moved kit/rustv" run tests/programs/lantern/developer.rv -- "$$work/moved kit"; \
	if build/rustv-kit install $(DEVELOPER_GAME) "$$work/moved kit"; then exit 1; fi; \
	printf '\n' >> "$$work/moved kit/sdk.version"; \
	if build/rustv-kit verify "$$work/moved kit"; then exit 1; fi

.PHONY: compiler-lantern-standalone check-lantern-standalone
build/$(GAME_PROFILE)-visual/librustv_lantern.rlib: build/lantern.rs $(STANDALONE)/librustv_std.rlib \
    $(STANDALONE)/librustv_modules.rlib mk/lantern.mk
	@mkdir -p "$(@D)"
	$(call compile_staged,rustc $(STANDALONE_FLAGS) -A unused -A nonstandard_style \
	    --crate-name rustv_lantern $(STANDALONE_LINK) $<)

# The compiler locates its project importer beside its own executable.
# Give the game build an isolated pair so it never selects a Cargo-built
# importer left over from a full SDK build in the same tree.
build/$(GAME_PROFILE)-native/rustv1: build/rustv1
	@mkdir -p "$(@D)"
	@install -m 755 "$<" "$@"

build/$(GAME_PROFILE)-native/rustv-import: tools/native_project.rv $(NATIVE_BUILDER) $(STANDALONE)/rustv \
    $(STANDALONE)/sdk.version mk/lantern.mk
	@mkdir -p "$(@D)"
	$(call compile_staged,$(STANDALONE)/rustv build -O $(NATIVE_BUILDER) $<)

.PHONY: check-native-builder
check-native-builder: standalone-sdk build/rustv2 build/native_builder.rs
	$(STANDALONE)/rustv test $(NATIVE_BUILDER) tools/native_project.rv \
	    tests/programs/interop/native_builder.rv tests/programs/interop/native_tree.rv
	@set -eu; out=$$(mktemp -d build/.native-stages.XXXXXXXX); trap 'rm -rf "$$out"' EXIT; \
	    for driver in build/rustv1 build/rustv2; do \
	        "$$driver" emit-sync --inline $(NATIVE_BUILDER) -o "$$out/stage.rs"; \
	        cmp build/native_builder.rs "$$out/stage.rs"; \
	    done

# The full project importer is an independent oracle. This optional
# comparison is deliberately outside the Cargo-free command build.
.PHONY: compare-native-builder
compare-native-builder: standalone-sdk build/rustv-native build/rustv-import
	$(STANDALONE)/rustv run tests/programs/interop/native_projection.rv -- build/rustv-native build/rustv-import

compiler-lantern-standalone: standalone-sdk lantern-bindings build/$(GAME_PROFILE)-visual/librustv_lantern.rlib \
    build/$(GAME_PROFILE)-native/rustv1 build/$(GAME_PROFILE)-native/rustv-import \
    tools/command_profile.rv tools/lantern_commands.rv tools/build_lantern.py tools/rustv_sdl.py tools/game_sources.py \
    stdlib/lantern.lock stdlib/sdl.lock
	python3 tools/build_lantern.py "$(LANTERN_SOURCE)" --standalone "$(STANDALONE)" \
	    --command-profile "$(GAME_PROFILE)" $(LANTERN_BINDING_TESTS)

check-lantern-standalone: LANTERN_BINDING_TESTS := --test
check-lantern-standalone: compiler-lantern-standalone check-native-builder
	$(COMMAND_GAME)/rustv run tests/programs/interop/native_host.rv -- $(COMMAND_GAME)/rustv1
	$(COMMAND_GAME)/rustv run tests/programs/lantern/sdk_profile.rv -- $(COMMAND_GAME) $(GAME_PROFILE)
	$(COMMAND_GAME)/rustv test tools/command_profile.rv tools/lantern_commands.rv tests/programs/lantern/command_install.rv
	$(COMMAND_GAME)/rustv run tests/programs/packages/standalone.rv
	$(COMMAND_GAME)/rustv test examples/database/lending.rv
	@set -eu; store=$$(mktemp -d); trap 'rm -rf "$$store"' EXIT; \
	    unset RUSTV_LANTERN_REPLAY RUSTV_LANTERN_PREVIEW_FILE RUSTV_LANTERN_RECORD; \
	    RUSTV_STORAGE_DIR="$$store" RUSTV_DESK_TEST="$$store" $(COMMAND_GAME)/rustv test \
	    examples/lantern/print_studio.rv tests/programs/lantern/print_studio_save.rv
	$(COMMAND_GAME)/rustv test examples/lantern/tern_atlas.rv
	$(COMMAND_GAME)/rustv test examples/lantern/night_pass.rv
	$(COMMAND_GAME)/rustv build --lantern-host tests/programs/lantern/checkpoint.rv --test -o $(COMMAND_GAME)-test
	$(COMMAND_GAME)-test
	python3 tests/sdk/lantern.py $(COMMAND_GAME)

# Exercise the installed applications and their independent editor.
.PHONY: check-form-studio
check-form-studio: compiler-lantern
	build/lantern-local/rustv1 test tools/form_studio/designer/*.rv tests/programs/lantern/form_studio.rv
	build/rustv1 test tools/form_studio/web.rv tools/form_studio/events.rv tests/programs/lantern/form_studio_web.rv
	build/rustv1 run tests/programs/lantern/form_studio_cli.rv -- build/lantern-local/rustv1

# Keep both installations on the same game, rendering and save checks.
check-lantern check-lantern-direct check-lantern-serde: LANTERN_BINDING_TESTS := --test
check-lantern-serde: LANTERN_CHECK_KIT := build/lantern-serde
check-lantern-serde: compiler-lantern-serde
check-lantern-direct: LANTERN_CHECK_KIT := build/lantern-direct
check-lantern-direct: compiler-lantern-direct
check-lantern: LANTERN_CHECK_KIT := build/lantern-local
check-lantern: compiler-lantern check-form-studio
check-lantern check-lantern-direct check-lantern-serde:
	$(LANTERN_CHECK_KIT)/rustv1 run tests/programs/lantern/sdk_profile.rv -- $(LANTERN_CHECK_KIT) $(if $(filter check-lantern-serde,$@),serde,direct)
	$(if $(filter check-lantern-serde,$@),python3 tests/library/json_snapshots.py,python3 tests/sdk/direct_records.py) $(LANTERN_CHECK_KIT)
	python3 tests/sdk/lantern_build.py "$(LANTERN_SOURCE)" $(LANTERN_CHECK_KIT)
	python3 tests/sdk/sdl_sources.py
	python3 tests/sdk/launch.py $(LANTERN_CHECK_KIT)
	python3 tests/sdk/lantern.py $(LANTERN_CHECK_KIT)
	$(LANTERN_CHECK_KIT)/rustv1 build --lantern-host tests/programs/lantern/checkpoint.rv --test -o $(LANTERN_CHECK_KIT)-checkpoint-test
	$(LANTERN_CHECK_KIT)-checkpoint-test
	$(LANTERN_CHECK_KIT)/rustv1 test examples/lantern/tern_atlas.rv
	$(LANTERN_CHECK_KIT)/rustv1 test examples/ai/flags.rv examples/ai/flag_lab.rv
	$(LANTERN_CHECK_KIT)/rustv1 test examples/lantern/trace_scope.rv
	$(LANTERN_CHECK_KIT)/rustv1 test examples/lantern/reef_roll.rv
	$(LANTERN_CHECK_KIT)/rustv1 test examples/lantern/petal_post.rv
	$(LANTERN_CHECK_KIT)/rustv1 test examples/ai/loupe.rv examples/ai/loupe_view.rv
	$(LANTERN_CHECK_KIT)/rustv1 test examples/ai/ribbons.rv examples/ai/ribbon_samples.rv examples/ai/windpost.rv

sdk-linux-lantern: $(LINUX_SDK_INPUTS) check-lantern
	python3 tools/package_backend.py --lantern

# Opt-in cross compiler. Desktop-only builds need no WebAssembly sysroot.
.PHONY: compiler-lantern-web check-lantern-web sdk-linux-lantern-web
compiler-lantern-web: compiler-lantern
	python3 tools/build_lantern_web.py "$(LANTERN_SOURCE)"

check-lantern-web: check-lantern compiler-lantern-web docs
	python3 tests/sdk/worker_build.py
	node tests/browser/typed_json.cjs build/lantern-local
	node tests/browser/web_console.cjs build/lantern-local/rustv1 --compiled
	node tests/browser/station_console.cjs build/lantern-local/rustv1
	node tests/browser/voice_parity.cjs
	python3 tests/compiler/diagnostics.py build/lantern-local
	python3 tests/sdk/web_target.py build/lantern-local --compare-playground

sdk-linux-lantern-web: $(LINUX_SDK_INPUTS) check-lantern-web
	python3 tools/package_backend.py --lantern --web
