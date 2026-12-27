# SPDX-License-Identifier: GPL-3.0-only
# Manual, offline playground, examples and editor extension.

.PHONY: vsix
vsix:
	python3 tools/package_extension.py

.PHONY: docs-toolchain docs lantern-starters check-docs check-docs-api
docs-toolchain:
	python3 tools/build_web_frontend.py --fetch

docs: build/rustv-frontend.wasm build/rustv0
	python3 tools/build_docs.py

lantern-starters: docs
	python3 tools/build_lantern_gallery.py --playground

.PHONY: check-web-builder
check-web-builder: build/rustv0
	build/rustv0 project lower web/sdk_build.rv > build/test-web-builder.rs
	rustc --edition=2024 --test build/test-web-builder.rs -o build/test-web-builder
	build/test-web-builder

check-docs: docs compiler check-web-builder
	python3 tools/target_matrix.py --playground build/site/compiled/playground.json
	rustc --edition=2021 --test tests/programs/lantern/polygons.rs -o build/test-polygons
	build/test-polygons
	python3 tests/sdk/docs_read.py
	node tests/browser/sprites.cjs
	node tests/browser/tiles.cjs
	node tests/browser/targets.cjs
	node tests/browser/browser_fixtures.cjs
	python3 tests/sdk/language_programs.py --playground
	node tests/browser/typed_json.cjs
	node tests/browser/tuples.cjs
	node tests/browser/loop_values.cjs
	node tests/browser/try_blocks.cjs
	node tests/browser/collection_literals.cjs
	node tests/browser/map_operations.cjs
	node tests/browser/type_aliases.cjs
	node tests/browser/type_arguments.cjs
	node tests/browser/named_arguments.cjs
	node tests/browser/playground_tests.cjs
	node tests/browser/lantern_starters.cjs
	node tests/browser/editor_games.cjs
	node tests/browser/melody.cjs
	node tests/browser/completion.cjs
	node tests/browser/tune.cjs
	node tests/browser/docs_api.cjs
	node tests/browser/local_modules.cjs
	node tests/browser/generic_bounds.cjs
	node tests/browser/pattern_captures.cjs
	node tests/browser/trace.cjs
	node tests/browser/lesson_checks.cjs
	python3 tests/compiler/lesson_checks.py
	python3 tests/compiler/exercises.py
	python3 tests/sdk/playground_export.py
	node tests/browser/web_console.cjs build/rustv1
	python3 tests/sdk/docs.py
	node tests/browser/lantern_raster.cjs

check-docs-api: docs compiler
	node tests/browser/docs_api.cjs
	python3 tests/sdk/docs_api.py

ifneq ($(strip $(LANTERN_ENGINE_DIR)),)
check-docs check-docs-api: compiler-lantern
endif
