# SPDX-License-Identifier: GPL-3.0-only
# Language, platform, example, interop and application tests.

.PHONY: check-layout
ifneq ($(wildcard .git),)
check: check-layout
endif
check-layout: compiler
	python3 tests/sdk/project_terms.py
	build/rustv1 test tools/repository/guides.rv tools/repository/annotations.rv tools/repository/tests.rv
	build/rustv1 test tools/repository/editions.rv
	build/rustv1 run tools/repository/guides.rv tools/repository/annotations.rv tools/repository/main.rv

.PHONY: check-language
check-language: compiler build/rustv2
	python3 tests/stages/language_guide.py
	sh tests/programs/language/control_flow.sh
	python3 tests/sdk/target_parity.py
	python3 tests/compiler/index_writes.py
	python3 tests/stages/collection_literals.py

build/system_probes.rs: tests/programs/runtime/probes.rv build/rustv-import $(GENERATOR_RULES)
	$(call emit_source,build/rustv-import --project lower $<,,,stdout)

.PHONY: check-system
check-system: compiler build/system_probes.rs
	python3 tests/library/system.py
	RUSTV_CORE_DIR="$(abspath build)" rustc --edition=2021 --test build/system_probes.rs \
	    -L dependency=build/stdlib-deps --extern rustv_sys=build/$(filter stdlib-deps/librustv_sys-%.rlib,$(file <build/sdk-deps.list)) -o build/test-probes
	build/test-probes

check-examples: compiler
	build/rustv1 run examples/invoice.rv > build/invoice.actual
	printf 'Subtotal 17.35\nTax 1.43\nTotal 18.78\nShare 1 is 9.39\nShare 2 is 4.70\nShare 3 is 4.69\n' | cmp - build/invoice.actual
	build/rustv1 run examples/sensor_peaks.rv > build/sensor-peaks.actual
	printf 'freezer -14 above limit\nhumidity 45 within limit\n' | cmp - build/sensor-peaks.actual
	build/rustv1 build examples/station_report.rv -o build/station-report
	build/station-report > build/station-report.actual
	printf 'lake 1\npine 2\nhill missing\n' | cmp - build/station-report.actual
	build/rustv1 build tests/programs/media/images.rv -o build/test-images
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

check-interop: compiler
	python3 tests/sdk/native_pack_python.py build
	python3 tests/sdk/native_project.py build/rustv1
	python3 tests/sdk/native_test.py build
	python3 tests/sdk/native_pack.py build
	python3 tests/interop/native_libraries.py build
	python3 tests/sdk/native_pack_verification.py build
	python3 tests/interop/native_library_copies.py build
	python3 tests/sdk/sdk_only.py build/rustv0 build/rustv1
	python3 tests/sdk/native_compact.py build
	python3 tests/interop/rust_import.py build/rustv-import build/rustv1
	python3 tests/interop/rust_import_numeric.py build/rustv-import build/rustv1
	python3 tests/interop/rust_import_paths.py build/rustv-import build/rustv1
	python3 tests/interop/rust_import_control.py build/rustv-import build/rustv1
	python3 tests/interop/rust_import_records.py build/rustv-import build/rustv1
	python3 tests/interop/rust_import_bytes.py build/rustv-import build/rustv1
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
