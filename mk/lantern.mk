# SPDX-License-Identifier: GPL-3.0-only
# Native and WebAssembly Lantern engine targets.

# The ordinary compiler stays offline and needs neither native submodule.
# Restrict the default to Lantern targets so docs-only builds stay independent.
LANTERN_SOURCE = $(or $(strip $(LANTERN_ENGINE_DIR)),$(CURDIR)/stdlib/lantern)
.PHONY: compiler-lantern compiler-lantern-direct sdk-linux-lantern check-lantern check-lantern-direct
# Keep the native record ABI paired with its visual binding. Both profiles
# use the same locked engine and SDL source tree.
compiler-lantern: compiler
compiler-lantern-direct: direct-sdk
compiler-lantern compiler-lantern-direct: build/sound.rs build/light_pass.rs build/lantern_api.rs native/lighting.rs \
    native/light_pass.rs native/clips.rs native/lantern.rs native/contact_stream.rs native/gamepad.rs \
    native/effects.rs native/sprites.rs native/typeface.rs native/widgets.rs native/polygons.rs native/replay.rs \
    native/replay_format.rs native/replay_keys.rs tools/build_lantern.py tools/rustv_sdl.py tools/game_sources.py stdlib/lantern.lock \
    stdlib/sdl.lock
	python3 tools/build_lantern.py "$(LANTERN_SOURCE)" $(if $(filter compiler-lantern-direct,$@),--direct-records) $(LANTERN_BINDING_TESTS)

# Exercise the installed applications and their independent editor.
.PHONY: check-form-studio
check-form-studio: compiler-lantern
	build/lantern-local/rustv1 test tools/form_studio/designer/*.rv tests/programs/lantern/form_studio.rv
	build/rustv1 test tools/form_studio/web.rv tools/form_studio/events.rv tests/programs/lantern/form_studio_web.rv
	build/rustv1 run tests/programs/lantern/form_studio_cli.rv -- build/lantern-local/rustv1

# Keep both installations on the same game, rendering and save checks.
check-lantern check-lantern-direct: LANTERN_BINDING_TESTS := --test
check-lantern-direct: LANTERN_CHECK_KIT := build/lantern-direct
check-lantern-direct: compiler-lantern-direct
check-lantern: LANTERN_CHECK_KIT := build/lantern-local
check-lantern: compiler-lantern check-form-studio
check-lantern check-lantern-direct:
	$(LANTERN_CHECK_KIT)/rustv1 run tests/programs/lantern/sdk_profile.rv -- $(LANTERN_CHECK_KIT) $(if $(filter check-lantern-direct,$@),direct,serde)
	$(if $(filter check-lantern-direct,$@),python3 tests/sdk/direct_records.py $(LANTERN_CHECK_KIT))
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
