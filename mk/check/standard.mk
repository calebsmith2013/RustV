# SPDX-License-Identifier: GPL-3.0-only
# Standard library and SDK conformance.

# Test the actual native device backends. These checks
# never submit audio to a physical device. Keep the ALSA config relative
# because ALSA treats whitespace in an absolute path as a separator.
.PHONY: check-audio-device
build/audio_device_test.rs: tests/contracts/pcm_drivers.rv build/rustv-import $(GENERATOR_RULES)
	$(call emit_source,build/rustv-import --project lower $<,,,stdout)

build/device-test/librustv_audio_device.rlib: bootstrap/native_library.rs build/rustv_audio_device.rs $(PCM_DRIVERS) build/toolchain.id
	@mkdir -p "$(@D)"
	$(call compile_staged,RUSTV_CORE_DIR="$(abspath build)" CARGO_PKG_NAME=rustv_audio_device rustc --edition=2021 \
	    -Dunsafe_op_in_unsafe_fn --crate-type=lib --crate-name=rustv_audio_device $<)

build/test-audio-device: build/audio_device_test.rs build/device-test/librustv_audio_device.rlib
	$(call compile_staged,rustc --edition=2021 --test $< --extern rustv_audio_device=$(word 2,$^))

check-audio-device: build/test-audio-device tests/programs/media/alsa.conf
	cd tests/programs/media && ALSA_CONFIG_PATH=./alsa.conf ../../../build/test-audio-device

# Exercise embedding without adding a Rust executor to the installed SDK.
build/rustv_modules_test_task_pool_host.rs: tests/programs/concurrency/task_pool.rv build/rustv-native $(GENERATOR_RULES) mk/check/standard.mk
	$(call emit_source,build/rustv-native $<,,,stdout)

# Both suites compile TLS dependencies even without a previous SDK build.
.PHONY: prepare-check-provider
prepare-check-provider: build/vendor.toml
	python3 tools/prepare_aws_lc.py

.PHONY: check-task-host
check-task-host: prepare-check-provider $(CORE_MODULES) $(SDK_SUPPORT) \
    build/rustv_modules_test_task_pool_host.rs build/tests/concurrency/poll_pair.rs
	RUSTV_CORE_DIR="$(abspath build)" cargo test --locked --offline --config build/vendor.toml \
	    --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p rustv_std --features shared-runtime --lib
	RUSTV_CORE_DIR="$(abspath build)" RUSTV_GLOB_RS="$(abspath build/glob.rs)" \
	    RUSTV_TIME_RS="$(abspath build/time.rs)" cargo test --locked --offline --config build/vendor.toml \
	    --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p rustv_modules \
	    --no-default-features --features host-runtime --test task_pool_host

.PHONY: check-local-http-package
check-local-http-package: prepare-check-provider $(CORE_MODULES) $(SDK_SUPPORT)
	RUSTV_CORE_DIR="$(abspath build)" RUSTV_GLOB_RS="$(abspath build/glob.rs)" \
	    RUSTV_TIME_RS="$(abspath build/time.rs)" cargo test --locked --offline --config build/vendor.toml \
	    --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p local_http

# Build private writer tests only for development. The regular SDK and
# the release archive have no runtime dependency on test sources.
build/parquet_writer_tests.rs: tests/contracts/parquet_partial.rv build/rustv-import $(GENERATOR_RULES)
	$(call emit_source,build/rustv-import --project lower $<,,,stdout)

build/test-parquet-writer: build/parquet_writer_tests.rs build/librustv_parquet.rlib
	$(call compile_staged,RUSTV_CORE_DIR="$(abspath build)" CARGO_PKG_NAME=rustv_parquet rustc \
	    --edition=2021 --test --crate-name rustv_parquet -Aunused -Anonstandard_style -Funsafe-code \
	    --extern rustv_std=build/librustv_std.rlib --extern rustv_modules=build/librustv_modules.rlib \
	    --extern rustv_temp=build/stdlib-deps/librustv_temp.rlib --extern zstd=build/stdlib-deps/libzstd.rlib \
	    --extern snap=build/stdlib-deps/libsnap.rlib -L build/stdlib-deps -L build bootstrap/native_library.rs)

.PHONY: check-parquet-host
check-parquet-host: build/test-parquet-writer
	$<

.PHONY: check-watch-events
check-watch-events: compiler build/tests/storage/watch_events.rs build/tests/storage/watch_linux.rs
	RUSTV_CORE_DIR="$(abspath build)" rustc --edition=2021 --test build/tests/storage/watch_events.rs $(STD_FLAGS) \
	    --extern rustv_modules=build/librustv_modules.rlib -o build/test-watch-events
	build/test-watch-events

.PHONY: check-stamp
check-stamp: compiler build/tests/media/stamp.rs
	rustc --edition=2021 --test build/tests/media/stamp.rs $(STD_FLAGS) --extern rustv_modules=build/librustv_modules.rlib -o build/test-stamp
	build/test-stamp

check-standard: check-stamp
.PHONY: check-native-paths
check-native-paths: compiler build/tests/storage/native_paths.rs
	rustc --edition=2021 --test build/tests/storage/native_paths.rs $(STD_FLAGS) --extern rustv_modules=build/librustv_modules.rlib -o build/test-native-paths
	build/test-native-paths

.PHONY: check-standard check-interop
check-standard: compiler check-serde-sdk build/rustv0 build/rustv2 check-render-slices check-audio-device check-parquet-host check-watch-events check-native-paths
	python3 tests/stages/seeded.py
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/compression.rv
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/hdf5.rv
	@set -eu; for stage in 0 1; do \
		build/rustv$$stage build tests/programs/runtime/report_values.rv -o build/test-report-values; \
		build/test-report-values; \
		build/rustv$$stage build tests/programs/network/url_scope.rv -o build/test-url-scope; \
		build/test-url-scope; \
		build/rustv$$stage build tests/programs/formats/parquet_browser.rv -o build/test-parquet-browser; \
		build/test-parquet-browser; \
		build/rustv$$stage build tests/programs/formats/compression_buffers.rv -o build/test-compression-buffers; \
		build/test-compression-buffers; \
		build/rustv$$stage build tests/programs/math/geo.rv -o build/test-geo; \
		build/test-geo; \
		build/rustv$$stage build tests/programs/media/pcm.rv -o build/test-pcm; \
		build/test-pcm; \
		build/rustv$$stage build tests/programs/media/resample.rv -o build/test-resample; \
		build/test-resample; \
		build/rustv$$stage build tests/programs/language/outcomes.rv -o build/test-outcomes; \
		build/test-outcomes > build/outcomes.actual; \
		printf 'fallback\noutcomes\n' | cmp - build/outcomes.actual; \
		build/rustv$$stage build tests/programs/text/editing.rv -o build/test-editing; \
		build/test-editing; \
		build/rustv$$stage build tests/programs/collections/grid.rv -o build/test-grid; \
		build/test-grid > build/grid.actual; \
		printf '6 cells, 3 islands\n' | cmp - build/grid.actual; \
		build/rustv$$stage build tests/programs/collections/history.rv -o build/test-history; \
		build/test-history > build/history.actual; \
		printf 'two 16\n' | cmp - build/history.actual; \
		build/rustv$$stage build tests/programs/media/music.rv -o build/test-music; \
		build/test-music > build/music.actual; \
		printf 'G4+B4 ~ | . ~ F4\n' | cmp - build/music.actual; \
		build/rustv$$stage build tests/programs/lantern/tween.rv -o build/test-tween; \
		build/test-tween > build/tween.actual; \
		printf 'curves\n' | cmp - build/tween.actual; \
		build/rustv$$stage build tests/programs/collections/seq.rv -o build/test-seq; \
		build/rustv$$stage build tests/programs/language/callbacks.rv -o build/test-callbacks; \
		build/test-callbacks > build/callbacks.actual; \
		printf 'Table 1 SKY, Table 2 PIP\n' | cmp - build/callbacks.actual; \
		build/test-seq > build/seq.actual; \
		printf '1\n2\n3\n1\n2\n3\n1\n2\n1\n2\n1\n2\n1\n' | cmp - build/seq.actual; \
		build/rustv$$stage build tests/programs/concurrency/seq_async.rv -o build/test-seq-async; \
		build/test-seq-async > build/seq-async.actual; \
		printf '1\n2\n3\ndone\n' | cmp - build/seq-async.actual; \
	done
	build/rustv1 build tests/programs/media/sdl.rv -o build/test-sdl
	build/test-sdl
	build/rustv1 build tests/programs/media/sdl_pixels.rv -o build/test-sdl-pixels
	build/test-sdl-pixels
	build/rustv1 build tests/programs/media/sdl_streams.rv -o build/test-streams
	build/test-streams
	build/rustv1 build tests/programs/media/sdl_time.rv -o build/test-sdl-time
	build/test-sdl-time
	python3 tests/sdk/lantern_package.py
	python3 tests/compiler/generated_sources.py
	python3 tests/sdk/vendor_sources.py
	python3 tests/library/standard.py
	python3 tests/stages/audio.py
	python3 tests/stages/queue_values.py
	python3 tests/stages/queue_storage.py
	python3 tests/stages/ordered_collections.py
	python3 tests/stages/rings.py
	python3 tests/stages/hash_tables.py
	python3 tests/stages/bigdecimal.py
	python3 tests/stages/cbor.py
	python3 tests/stages/crc.py
	python3 tests/stages/devicetree.py
	python3 tests/stages/elf_symbols.py
	python3 tests/stages/merge3.py
	python3 tests/stages/multiboot.py
	python3 tests/stages/packet.py
	python3 tests/stages/psf.py
	python3 tests/stages/tar.py
	python3 tests/stages/algorithms.py
	python3 tests/stages/hash_keys.py
	python3 tests/stages/ordered_types.py
	python3 tests/stages/graph.py
	python3 tests/stages/graph_analysis.py
	python3 tests/stages/ranges.py
	python3 tests/stages/binary.py
	python3 tests/stages/binary_layouts.py
	python3 tests/stages/integer_math.py
	python3 tests/stages/decimal_text.py
	python3 tests/stages/iter.py
	python3 tests/stages/iter_pipelines.py
	python3 tests/stages/validation.py
	python3 tests/stages/matrix.py
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/tensor.rv tests/contracts/stdlib/tensor_quantized.rv tests/contracts/stdlib/spatial.rv tests/contracts/stdlib/neural.rv
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/avi.rv
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/autodiff.rv tests/contracts/stdlib/recurrent.rv tests/contracts/stdlib/safetensors.rv tests/contracts/stdlib/tokenizer.rv
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/transformer.rv
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/paged_decoder.rv
	build/rustv1 check --fast examples/ai/ink.rv examples/ai/learn_ink.rv
	build/rustv1 test examples/ai/ink.rv examples/ai/ink_test.rv
	build/rustv1 check --fast examples/ai/loupe.rv examples/ai/loupe_samples.rv examples/ai/learn_loupe.rv
	build/rustv1 check --fast examples/ai/loupe.rv examples/ai/enlarge.rv
	build/rustv1 test examples/ai/loupe.rv examples/ai/loupe_samples.rv examples/ai/loupe_test.rv
	build/rustv1 test examples/ai/tokens.rv
	build/rustv1 check --fast examples/ai/flags.rv examples/ai/flag_samples.rv examples/ai/learn_flags.rv
	build/rustv1 check --fast examples/ai/flags.rv examples/ai/flag_samples.rv examples/ai/tune_flags.rv
	build/rustv1 check --fast examples/ai/flags.rv examples/ai/ask_flags.rv
	build/rustv1 check --fast examples/ai/flags.rv examples/ai/flag_samples.rv examples/ai/compact_flags.rv
	build/rustv1 test examples/ai/flags.rv examples/ai/flag_samples.rv examples/ai/flags_test.rv
	build/rustv1 check --fast examples/ai/ribbons.rv examples/ai/ribbon_samples.rv examples/ai/learn_ribbons.rv
	build/rustv1 test examples/ai/ribbons.rv examples/ai/ribbon_samples.rv examples/ai/ribbons_test.rv
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/navigation.rv tests/contracts/stdlib/layout.rv tests/contracts/stdlib/forms.rv tests/contracts/stdlib/forms_review.rv tests/contracts/stdlib/forms_design.rv tests/contracts/stdlib/forms_pages.rv tests/contracts/stdlib/forms_draft.rv
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/strokes.rv
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/atlas.rv
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/vision.rv
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/plot.rv
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/dsp.rv
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/dotenv.rv
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/db.rv tests/contracts/stdlib/db_schema.rv tests/contracts/stdlib/postgres.rv tests/contracts/stdlib/mysql.rv tests/contracts/stdlib/mssql.rv
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/ui.rv tests/contracts/stdlib/ui_input.rv tests/contracts/stdlib/ui_canvas.rv tests/contracts/stdlib/datagrid.rv tests/contracts/stdlib/datagrid_edits.rv
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/devices.rv tests/contracts/stdlib/wire.rv tests/contracts/stdlib/modbus.rv tests/contracts/stdlib/modbus_gateway.rv tests/contracts/stdlib/mqtt.rv tests/contracts/stdlib/sensors.rv tests/contracts/stdlib/sensor_trace.rv
	build/rustv1 check --fast examples/iot/climate_log.rv
	build/rustv1 test examples/iot/trace_report.rv
	build/rustv1 test examples/iot/panel_meter.rv
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/source.rv tests/contracts/stdlib/firmware.rv tests/contracts/stdlib/arduino.rv
	build/rustv1 check --fast --lib examples/arduino/light_probe.rv
	build/rustv1 check --fast --lib examples/arduino/trace.rv
	build/rustv1 check --fast --lib examples/arduino/meter.rv
	build/rustv1 check --fast --lib examples/arduino/register_bank.rv
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/buffer.rv tests/contracts/stdlib/elf.rv tests/contracts/stdlib/pe.rv tests/contracts/stdlib/uefi.rv tests/contracts/stdlib/disk.rv tests/contracts/stdlib/fat.rv tests/contracts/stdlib/initrd.rv tests/contracts/stdlib/packed.rv tests/contracts/stdlib/decimal.rv
	build/rustv1 check --fast examples/os/compile.rv
	build/rustv1 check --fast examples/os/inspect.rv
	python3 tests/stages/numeric.py
	python3 tests/stages/stream_traits.py
	python3 tests/stages/stats_numeric.py
	python3 tests/stages/stats_windows.py
	python3 tests/stages/outcomes.py
	python3 tests/stages/structured_errors.py
	python3 tests/stages/detailed_errors.py
	python3 tests/stages/json_stream.py
	python3 tests/sdk/direct_records.py build
	python3 tests/stages/csv_typed.py
	python3 tests/stages/schema_migration.py
	python3 tests/stages/text_storage.py
	python3 tests/stages/unicode.py
	python3 tests/stages/frequency.py
	python3 tests/stages/raster_filters.py
	python3 tests/stages/storage.py
	python3 tests/stages/scene_motion.py
	python3 tests/stages/desktop_actions.py
	python3 tests/stages/engine_calls.py
	python3 tests/stages/task_channels.py
	python3 tests/stages/task_deadlines.py
	rustc --edition=2021 --test bootstrap/snapshot_file.rs -o build/test-snapshot-file
	build/test-snapshot-file
	python3 tests/stages/runtime_sites.py
	python3 tests/stages/parallel.py
	$(MAKE) check-task-host
	python3 tests/library/sqlite_snapshot.py build/rustv0 build/rustv1
	python3 tests/library/sqlite_store.py build/rustv0 build/rustv1
	build/rustv2 test tests/programs/packages/sqlite_migrations.rv
	python3 tests/library/local_http.py build/rustv0 build/rustv1
ifneq ($(filter freebsd netbsd openbsd dragonfly,$(subst -, ,$(RUST_HOST))),)
	$(CC) -std=gnu11 -fsyntax-only tests/programs/runtime/kqueue_layout.c
endif
ifneq ($(or $(findstring -linux-gnu,$(RUST_HOST)),$(findstring -linux-musl,$(RUST_HOST))),)
	$(CC) -std=c11 -fsyntax-only tests/programs/packages/clock_layout.c
	$(CC) -std=c11 -fsyntax-only tests/programs/packages/host_linux.c
	$(CC) -std=c11 -fsyntax-only tests/programs/runtime/space_layout.c
	$(CC) -std=c11 -fsyntax-only tests/programs/packages/pressure_linux.c
	$(CC) -std=c11 -fsyntax-only tests/programs/runtime/inotify_layout.c
endif
ifneq ($(or $(findstring -linux-,$(RUST_HOST)),$(findstring -apple-darwin,$(RUST_HOST))),)
	$(CC) -std=c11 -fsyntax-only tests/programs/packages/temporary_unix.c
	$(CC) -std=c11 -fsyntax-only tests/programs/runtime/unix_process.c
	$(CC) -std=c11 -fsyntax-only tests/programs/runtime/tty_layout.c
endif
ifneq ($(findstring -windows-gnu,$(RUST_HOST)),)
	$(CC) -std=c11 -fsyntax-only tests/programs/packages/host_windows.c
	$(CC) -std=c11 -fsyntax-only tests/programs/packages/performance_layout.c
	$(CC) -std=c11 -fsyntax-only tests/programs/packages/temporary_layout.c
	$(CC) -std=c11 -fsyntax-only tests/programs/runtime/console_layout.c
	$(CC) -std=c11 -fsyntax-only tests/programs/runtime/watch_layout.c
	$(CC) -std=c11 -fsyntax-only tests/programs/runtime/private_layout.c
endif
ifneq ($(findstring -apple-darwin,$(RUST_HOST)),)
	$(CC) -std=c11 -fsyntax-only tests/programs/packages/mount_layout.c
	$(CC) -std=c11 -fsyntax-only tests/programs/packages/host_layout.c
	$(CC) -std=c11 -fsyntax-only tests/programs/runtime/space_layout.c
endif
	RUSTV_CORE_DIR="$(abspath build)" cargo test --locked --offline --config build/vendor.toml --manifest-path stdlib/Cargo.toml --target-dir build/cargo -p clock_metrics -p directory_reader -p directory_tree -p file_metadata -p host_metrics -p volume_metrics -p pressure_metrics -p windows_metrics -p rustv_temp -p temp_space -p gzip -p zip_writer
	@set -e; for stage in 0 1 2; do \
		build/rustv$$stage build --sdk-only tests/programs/packages/clock_metrics.rv -o build/test-clock-metrics; \
		build/test-clock-metrics; \
		build/rustv$$stage build --sdk-only tests/programs/packages/directory_reader.rv -o build/test-directory-reader; \
		build/test-directory-reader; \
		build/rustv$$stage build --sdk-only tests/programs/packages/directory_tree.rv -o build/test-directory-tree; \
		build/test-directory-tree; \
		build/rustv$$stage build --sdk-only tests/programs/packages/file_metadata.rv -o build/test-file-metadata; \
		build/test-file-metadata; \
		build/rustv$$stage build --sdk-only tests/programs/packages/host_metrics.rv -o build/test-host-metrics; \
		build/test-host-metrics; \
		build/rustv$$stage build --sdk-only tests/programs/packages/volume_metrics.rv -o build/test-volume-metrics; \
		build/test-volume-metrics; \
		build/rustv$$stage build --sdk-only tests/programs/packages/pressure_metrics.rv -o build/test-pressure-metrics; \
		build/test-pressure-metrics; \
		build/rustv$$stage build --sdk-only tests/programs/packages/windows_metrics.rv -o build/test-windows-metrics; \
		build/test-windows-metrics; \
		build/rustv$$stage build --sdk-only tests/programs/packages/temp_space.rv -o build/test-temp-space; \
		build/test-temp-space; \
		build/rustv$$stage build --sdk-only tests/programs/packages/gzip.rv -o build/test-gzip; \
		build/test-gzip; \
	done
	python3 tests/sdk/sdk_cli.py
	python3 tests/stages/module_targets.py
	python3 tests/stages/synchronous_ip.py
	python3 tests/stages/synchronous_tracing.py
	python3 tests/stages/synchronous_utf16.py
	python3 tests/stages/encoding_core.py
	python3 tests/library/checksums.py
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/webapp.rv tests/contracts/stdlib/webapp_room.rv tests/contracts/stdlib/webapp_service.rv tests/contracts/stdlib/http_service.rv tests/contracts/stdlib/http_cache.rv tests/contracts/stdlib/html.rv tests/contracts/stdlib/multipart.rv tests/contracts/stdlib/sse.rv tests/contracts/stdlib/http.rv
	build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/http_stream.rv tests/contracts/stdlib/http_content.rv tests/contracts/stdlib/http_tus.rv tests/contracts/stdlib/http_store.rv
	build/rustv1 check examples/web/fieldbook.rv
	build/rustv1 run examples/web/room_desk.rv
	build/rustv1 run examples/web/print_quote.rv
	build/rustv1 check examples/web/relay.rv
	build/rustv1 test examples/web/harbor.rv
	build/rustv1 test examples/web/shared_notes.rv
	build/rustv1 check examples/web/observe.rv
	build/rustv1 check examples/web/download.rv
	build/rustv1 check examples/web/cached_page.rv
	build/rustv1 test examples/web/receive.rv
	build/rustv1 test examples/web/parcel.rv
	build/rustv1 test examples/web/waypoint.rv
	build/rustv1 test examples/web/carry.rv
	build/rustv1 test examples/web/listening_room.rv
	build/rustv1 test examples/web/cutline.rv
	python3 tests/library/http_server.py
	python3 tests/stages/http_client.py
	python3 tests/library/git_updates.py
	python3 tests/library/git_http.py
	python3 tests/library/streams.py
	python3 tests/library/file_streams.py
	python3 tests/stages/io_scopes.py
	python3 tests/stages/file_ops.py
	python3 tests/library/net.py
	python3 tests/library/tls_client.py
	python3 tests/library/tls_provider.py
	python3 tests/library/crypto.py
	python3 tests/library/vault_files.py build/rustv2
	python3 tests/library/service_schedule.py build/rustv2
	python3 tests/stages/digests.py
	python3 tests/stages/data.py
	python3 tests/stages/xml_stream.py
	python3 tests/stages/csv_index.py
	python3 tests/stages/csv_tabs.py
	python3 tests/stages/wav_codec.py
	python3 tests/stages/wav_read.py
	python3 tests/stages/color_core.py
	python3 tests/library/terminal.py
	python3 tests/stages/terminal_colors.py
	python3 tests/stages/terminal_detection.py
	python3 tests/stages/qr.py
	build/rustv0 build tests/programs/media/color.rv -o build/test-color-seed
	build/test-color-seed
	build/rustv1 build tests/programs/media/color.rv -o build/test-color
	build/test-color
	python3 tests/stages/ulid.py
	python3 tests/stages/object_id.py
	python3 tests/stages/cuid.py
	python3 tests/stages/uuid_values.py
	build/rustv1 build core/ids/uuid_clock.rv tests/programs/text/uuid_clock.rv -o build/test-uuid-clock
	timeout 20 build/test-uuid-clock
	build/rustv1 build core/ids/ids.rv tests/programs/text/ulid_step.rv -o build/test-ulid
	timeout 20 build/test-ulid
	build/rustv1 build core/ids/ids.rv tests/programs/text/nanoid.rv -o build/test-nanoid
	timeout 20 build/test-nanoid
	build/rustv0 build tests/programs/text/identifiers.rv -o build/test-ids-seed
	timeout 20 build/test-ids-seed
	build/rustv1 build tests/programs/text/identifiers.rv -o build/test-ids
	timeout 20 build/test-ids
	python3 tests/stages/toml_queries.py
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
