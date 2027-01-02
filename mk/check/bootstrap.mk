# SPDX-License-Identifier: GPL-3.0-only
# Stage comparison, compiler integration and host probes.

.PHONY: check-scalar-roots
check-scalar-roots: build/rustv2 build/rustv-import
	build/rustv2 emit-sync --slices tests/programs/math/root_function.rv -o build/root_library.rs
	build/rustv2 project lower tests/programs/math/root_compare.rv >build/root_compare.rs
	rustc --edition=2024 -O -Dwarnings build/root_compare.rs -o build/check-square-roots
	build/check-square-roots

.PHONY: bootstrap-report
bootstrap-report: build/rustv2
	python3 tools/bootstrap_report.py

.PHONY: check-database-migrations
check-database-migrations: compiler build/rustv2
	python3 tests/stages/database/migrations.py build/rustv2

.PHONY: check-project-tools
check-project-tools: compiler build/rustv2
	build/rustv2 project lower tests/stages/project/console.rv >build/check_project_console.rs
	rustc --edition=2021 -Dwarnings build/check_project_console.rs -o build/check-project-console
	build/rustv2 test tools/project/files.rv tools/project/env.rv tools/project/keys.rv tools/project/screen.rv tests/stages/project/env_test.rv
	build/rustv2 test tools/project/files.rv tools/project/mcp.rv tools/project/rpc.rv tests/stages/project/mcp_test.rv
	build/rustv2 test tools/project/db_main.rv tools/project/db_history.rv tests/stages/project/db_test.rv
	@set -eu; work=$$(mktemp -d build/.project-tools.XXXXXXXX); \
	trap 'rm -rf "$$work"' EXIT; \
	build/check-project-console build/rustv2 "$$work/console"; \
	build/rustv1 new "$$work/demo"; \
	printf '%s\n' synthetic_fixture | build/rustv1 env --project "$$work/demo" --set DEMO_KEY; \
	test "$$(build/rustv2 env --project "$$work/demo" --example)" = DEMO_KEY=; \
	build/rustv2 mcp --stdio --project "$$work/demo" < tests/stages/project/requests.jsonl > "$$work/replies"; \
	build/rustv1 run tests/stages/project/replies.rv -- "$$work/replies"

# The standalone adapters share no dependencies with the application runtime.
build/snappy_tests.rs: tests/programs/formats/snappy.rv build/rustv-import $(GENERATOR_RULES)
	$(call emit_source,build/rustv-import --project lower $<,,,stdout)

build/test-snappy: build/snappy_tests.rs build/snappy.rs build/snap.rs build/snap_raw.rs
	$(call compile_staged,RUSTV_CORE_DIR="$(abspath build)" rustc --edition=2021 -O -C overflow-checks=yes --test $<)

.PHONY: check-codecs
check-codecs: build/test-snappy build/git_zlib.rs build/git_http.rs build/zstandard.rs build/block_io.rs $(CODEC_ADAPTERS)
	build/test-snappy
	python3 tests/library/zstandard.py
	python3 tests/library/git_zlib.py

# The example uses a native RustV host in both the SDK and a separate
# Rust application. Keep the generated includes together under build/.
.PHONY: check-embedded-motion
check-embedded-motion: build/rustv1 build/rustv-native examples/embedded/host.rv \
    examples/embedded/caller.rv examples/embedded/motion.rv
	@set -eu; work=$$(mktemp -d build/.motion.XXXXXXXX); \
	trap 'rm -rf "$$work"' EXIT; trap 'exit 1' HUP INT TERM; \
	for item in host caller; do build/rustv-native "examples/embedded/$$item.rv" >"$$work/$$item.rs"; done; \
	build/rustv1 emit-sync examples/embedded/motion.rv -o "$$work/motion.rs"; \
	rustc --edition=2024 -Dwarnings "$$work/caller.rs" -o "$$work/demo"; \
	test "$$("$$work/demo")" = "2.0"; \
	rustc --edition=2024 -Dwarnings --test "$$work/caller.rs" -o "$$work/test"; \
	"$$work/test"

check-bootstrap: check-embedded-motion

# Build each native RustV test source just once. Preserve its directory
# depth for relative bootstrap and generated includes.
build/tests/%.rs: tests/programs/%.rv build/rustv-native $(GENERATOR_RULES) mk/check/bootstrap.mk
	@mkdir -p $(@D)
	$(call emit_source,build/rustv-native $<,,,stdout)

# These host checks only use the seed, generated RustV modules and the
# native builder. Keep them runnable before the hosted SDK is available.
BOOTSTRAP_FIXTURES := runtime/catalog_index runtime/driver_json runtime/emit_options \
    formats/digest_driver media/ppm media/light_pass
.PHONY: check-bootstrap-fixtures
check-bootstrap-fixtures: $(addprefix build/tests/,$(addsuffix .rs,$(BOOTSTRAP_FIXTURES))) \
    $(STAGE1) build/digests.rs build/light_pass.rs build/runtime_texture_adapter.rs build/texture_pixels.rs
	rustc --edition=2021 --test build/tests/runtime/catalog_index.rs -o build/test-catalog-index
	build/test-catalog-index
	rustc --edition=2021 --cfg rv_scanner --test build/tests/runtime/catalog_index.rs -o build/test-catalog-rows
	build/test-catalog-rows
	rustc --edition=2021 --test build/tests/runtime/driver_json.rs -o build/test-driver-json
	build/test-driver-json
	rustc --edition=2021 --test build/tests/runtime/emit_options.rs -o build/test-emit-options
	build/test-emit-options
	RUSTV_CORE_DIR="$(abspath build)" rustc --edition=2021 --test build/tests/media/ppm.rs -o build/test-ppm
	build/test-ppm
	rustc --edition=2021 --test build/tests/media/light_pass.rs -o build/test-light-pass
	build/test-light-pass
	RUSTV_CORE_DIR="$(abspath build)" rustc --edition=2021 --cfg rv_scanner --test build/tests/formats/digest_driver.rs -o build/test-digest-driver
	build/test-digest-driver

check-bootstrap: check-bootstrap-fixtures

.PHONY: check-app-starters
check-app-starters: compiler build/rustv2
	build/rustv1 run tests/programs/runtime/starters.rv -- build/rustv0 build/rustv1 build/rustv2

.PHONY: check-native-imports
check-native-imports: compiler build/rustv2
	build/rustv1 run tests/programs/interop/native_imports.rv -- build/rustv0 build/rustv1 build/rustv2

check-bootstrap: check-codecs check-app-starters check-native-imports check-database-migrations
check-bootstrap: compiler build/rustv2 check-scalar-roots build/sdl_slices.rs build/sound.rs build/light_pass.rs build/lantern_api.rs bootstrap-report check-project-tools
	cmp build/manifest.rs build/manifest-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::scanner $(MANIFEST_SOURCES) -o build/manifest-stage3.rs
	cmp build/manifest-stage2.rs build/manifest-stage3.rs
	cmp build/sdk_image.rs build/sdk_image-stage2.rs
	build/rustv2 --emit-embedded-sdk -o build/sdk_image-stage3.rs
	cmp build/sdk_image-stage2.rs build/sdk_image-stage3.rs
	python3 tests/sdk/release_consistency.py
	build/rustv2 emit-module $(LANTERN_API) -o build/lantern_api-stage2.rs
	cmp build/lantern_api.rs build/lantern_api-stage2.rs
	@set -eu; for source in native/visual/*.rv; do \
		name=$$(basename "$$source" .rv); \
		build/rustv2 project lower "$$source" > "build/visual/$$name-stage2.rs"; \
		cmp "build/visual/$$name.rs" "build/visual/$$name-stage2.rs"; \
	done
	@set -e; for module in $(GITBOX_STORAGE_MODULES); do \
		build/rustv2 emit-module ports/gitbox/storage/$$module.rv -o build/gitbox_$$module-stage2.rs; \
		cmp build/gitbox_$$module.rs build/gitbox_$$module-stage2.rs; \
	done
	build/rustv2 project lower ports/gitbox/storage/lib.rv > build/gitbox_storage-stage2.rs
	cmp build/gitbox_storage.rs build/gitbox_storage-stage2.rs
	@set -e; for module in $(GITBOX_HOST_MODULES); do \
		build/rustv2 project lower ports/gitbox/storage/host/$$module.rv > build/gitbox_host_$$module-stage2.rs; \
		cmp build/gitbox_host_$$module.rs build/gitbox_host_$$module-stage2.rs; \
	done
	build/rustv2 emit-module ports/gitbox/training_text.rv -o build/gitbox_training_text-stage2.rs
	cmp build/gitbox_training_text.rs build/gitbox_training_text-stage2.rs
	build/rustv2 build ports/gitbox/training_text.rv tests/programs/gitbox/gitbox_training_text.rv -o build/test-gitbox-training-text
	build/test-gitbox-training-text
	build/rustv2 emit-module core/tween/tween.rv -o build/tween-stage2.rs
	cmp build/tween.rs build/tween-stage2.rs
	build/rustv2 emit-module --sdk-module tracing core/tracing/tracing.rv core/json/json_string.rv -o build/tracing-stage2.rs
	cmp build/tracing.rs build/tracing-stage2.rs
	build/rustv2 emit-module core/log/log.rv -o build/log-stage2.rs
	cmp build/log.rs build/log-stage2.rs
	build/rustv2 emit-module core/unicode/unicode.rv -o build/unicode-stage2.rs
	cmp build/unicode.rs build/unicode-stage2.rs
	build/rustv2 emit-sync --export-runtime $(UNICODE_SOURCES) -o build/unicode_text-stage2.rs
	cmp build/unicode_text.rs build/unicode_text-stage2.rs
	build/rustv2 emit-module core/url/url.rv core/url/url_address.rv -o build/url-stage2.rs
	cmp build/url.rs build/url-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::unicode::shared::rustv $(URL_SOURCES) -o build/url_scope-stage2.rs
	cmp build/url_scope.rs build/url_scope-stage2.rs
	build/rustv2 emit-sync --inline core/http/local_page.rv -o build/local_page-stage2.rs
	cmp build/local_page.rs build/local_page-stage2.rs
	build/rustv2 emit-module core/http/local_listener.rv -o build/local_listener-stage2.rs
	cmp build/local_listener.rs build/local_listener-stage2.rs
	build/rustv2 emit-sync --inline $(TLS_IO_SOURCES) -o build/tls-io-stage2.rs
	cmp build/tls_io.rs build/tls-io-stage2.rs
	build/rustv2 emit-sync --inline $(TLS_SESSION) -o build/tls-session-stage2.rs
	cmp build/tls_session.rs build/tls-session-stage2.rs
	build/rustv2 emit-sync --inline $(CERT_POLICY) -o build/cert-policy-stage2.rs
	cmp build/cert_policy.rs build/cert-policy-stage2.rs
	build/rustv2 emit-sync --inline $(TLS_MATERIAL) -o build/tls_material-stage2.rs
	cmp build/tls_material.rs build/tls_material-stage2.rs
	build/rustv2 project lower stdlib/modules/shared_modules.rv >build/shared_modules-stage2.rs
	cmp build/shared_modules.rs build/shared_modules-stage2.rs
	@set -eu; for part in $(JSON_BINDINGS); do \
	    build/rustv2 project lower "stdlib/modules/json/$$part.rv" >"build/json_$$part-stage2.rs"; \
	    cmp "build/json_$$part.rs" "build/json_$$part-stage2.rs"; \
	done
	build/rustv2 project lower stdlib/modules/hash/hash_compare.rv >build/hash_compare-stage2.rs
	cmp build/hash_compare.rs build/hash_compare-stage2.rs
	build/rustv2 project lower stdlib/modules/net/net_host.rv >build/net_host-stage2.rs
	cmp build/net_host.rs build/net_host-stage2.rs
	build/rustv2 project lower stdlib/modules/net/socket_io.rv >build/socket_io-stage2.rs
	cmp build/socket_io.rs build/socket_io-stage2.rs
	build/rustv2 project lower stdlib/modules/net/tcp_stream.rv >build/tcp_stream-stage2.rs
	cmp build/tcp_stream.rs build/tcp_stream-stage2.rs
	build/rustv2 project lower stdlib/modules/platform/socket_ready.rv >build/socket_ready-stage2.rs
	cmp build/socket_ready.rs build/socket_ready-stage2.rs
	build/rustv2 project lower stdlib/modules/platform/unix_process.rv >build/unix_process-stage2.rs
	cmp build/unix_process.rs build/unix_process-stage2.rs
	build/rustv2 project lower stdlib/modules/platform/unix_poll.rv >build/unix_poll-stage2.rs
	cmp build/unix_poll.rs build/unix_poll-stage2.rs
	build/rustv2 project lower stdlib/modules/platform/windows_poll.rv >build/windows_poll-stage2.rs
	cmp build/windows_poll.rs build/windows_poll-stage2.rs
	@set -e; for part in windows_private windows_security; do \
	    build/rustv2 project lower "stdlib/modules/platform/$$part.rv" >"build/$$part-stage2.rs"; \
	    cmp "build/$$part.rs" "build/$$part-stage2.rs"; \
	done
	build/rustv2 project lower stdlib/modules/platform/unix_host.rv >build/unix_host-stage2.rs
	cmp build/unix_host.rs build/unix_host-stage2.rs
	build/rustv2 project lower stdlib/modules/platform/pipe_jobs.rv >build/pipe_jobs-stage2.rs
	cmp build/pipe_jobs.rs build/pipe_jobs-stage2.rs
	build/rustv2 project lower stdlib/modules/net/tls_client.rv >build/tls_client-stage2.rs
	cmp build/tls_client.rs build/tls_client-stage2.rs
	build/rustv2 project lower stdlib/modules/net/tls_identity.rv >build/tls_identity-stage2.rs
	cmp build/tls_identity.rs build/tls_identity-stage2.rs
	build/rustv2 project lower stdlib/modules/http/http_listener.rv >build/http_listener-stage2.rs
	cmp build/http_listener.rs build/http_listener-stage2.rs
	build/rustv2 project lower stdlib/modules/http/http_server.rv >build/http_server-stage2.rs
	cmp build/http_server.rs build/http_server-stage2.rs
	build/rustv2 emit-sync $(WEBSOCKET_SOURCES) -o build/websocket-stage2.rs
	cmp build/websocket.rs build/websocket-stage2.rs
	build/rustv2 emit-module core/encoding/encoding.rv -o build/encoding-stage2.rs
	cmp build/encoding.rs build/encoding-stage2.rs
	build/rustv2 emit-module --sdk-module editing core/editing/editing.rv -o build/editing-stage2.rs
	cmp build/editing.rs build/editing-stage2.rs
	build/rustv2 emit-module --sdk-module graph core/graph/graph.rv -o build/graph-stage2.rs
	cmp build/graph.rs build/graph-stage2.rs
	build/rustv2 emit-module --sdk-module bigdecimal core/bigdecimal/bigdecimal.rv -o build/bigdecimal-stage2.rs
	cmp build/bigdecimal.rs build/bigdecimal-stage2.rs
	build/rustv2 emit-module --sdk-module calendar core/calendar/calendar.rv -o build/calendar-stage2.rs
	cmp build/calendar.rs build/calendar-stage2.rs
	build/rustv2 emit-module --sdk-module case core/case/case.rv -o build/case-stage2.rs
	cmp build/case.rs build/case-stage2.rs
	build/rustv2 emit-module --sdk-module cbor core/cbor/cbor.rv -o build/cbor-stage2.rs
	cmp build/cbor.rs build/cbor-stage2.rs
	build/rustv2 emit-module --sdk-module crc core/crc/crc.rv -o build/crc-stage2.rs
	cmp build/crc.rs build/crc-stage2.rs
	build/rustv2 emit-module --sdk-module cron core/cron/cron.rv -o build/cron-stage2.rs
	cmp build/cron.rs build/cron-stage2.rs
	build/rustv2 emit-module --sdk-module devicetree core/devicetree/devicetree.rv -o build/devicetree-stage2.rs
	cmp build/devicetree.rs build/devicetree-stage2.rs
	build/rustv2 emit-module --sdk-module diff core/diff/diff.rv -o build/diff-stage2.rs
	cmp build/diff.rs build/diff-stage2.rs
	build/rustv2 emit-module --sdk-module fuzzy core/fuzzy/fuzzy.rv -o build/fuzzy-stage2.rs
	cmp build/fuzzy.rs build/fuzzy-stage2.rs
	build/rustv2 emit-module --sdk-module humanize core/humanize/humanize.rv -o build/humanize-stage2.rs
	cmp build/humanize.rs build/humanize-stage2.rs
	build/rustv2 emit-module --sdk-module multiboot core/multiboot/multiboot.rv -o build/multiboot-stage2.rs
	cmp build/multiboot.rs build/multiboot-stage2.rs
	build/rustv2 emit-module --sdk-module packet core/packet/packet.rv -o build/packet-stage2.rs
	cmp build/packet.rs build/packet-stage2.rs
	build/rustv2 emit-module --sdk-module psf core/psf/psf.rv -o build/psf-stage2.rs
	cmp build/psf.rs build/psf-stage2.rs
	build/rustv2 emit-module --sdk-module semver core/semver/semver.rv -o build/semver-stage2.rs
	cmp build/semver.rs build/semver-stage2.rs
	build/rustv2 emit-module --sdk-module sketch core/sketch/sketch.rv -o build/sketch-stage2.rs
	cmp build/sketch.rs build/sketch-stage2.rs
	build/rustv2 emit-module --sdk-module tar core/tar/tar.rv -o build/tar-stage2.rs
	cmp build/tar.rs build/tar-stage2.rs
	build/rustv2 emit-module core/algorithms/algorithms.rv -o build/algorithms-stage2.rs
	cmp build/algorithms.rs build/algorithms-stage2.rs
	build/rustv2 emit-module --sdk-module binary core/binary/binary.rv -o build/binary-stage2.rs
	cmp build/binary.rs build/binary-stage2.rs
	build/rustv2 emit-module --sdk-module ranges core/ranges/ranges.rv -o build/ranges-stage2.rs
	cmp build/ranges.rs build/ranges-stage2.rs
	build/rustv2 emit-module core/io/io.rv -o build/io-stage2.rs
	cmp build/io.rs build/io-stage2.rs
	build/rustv2 emit-module core/iter/iter.rv -o build/iter-stage2.rs
	cmp build/iter.rs build/iter-stage2.rs
	build/rustv2 emit-module core/json/json.rv core/runtime/record_values.rv core/runtime/record_adapter.rv core/json/json_encode.rv -o build/json-stage2.rs
	cmp build/json.rs build/json-stage2.rs
	build/rustv2 emit-module core/json/json_records.rv -o build/json_records-stage2.rs
	cmp build/json_records.rs build/json_records-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::native_core::rustv $(GIT_TREE) -o build/git-tree-stage2.rs
	cmp build/git_tree.rs build/git-tree-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::native_core::rustv $(GIT_HISTORY) -o build/git-history-stage2.rs
	cmp build/git_history.rs build/git-history-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::native_core::rustv $(LFS_CHECKOUT) -o build/lfs-checkout-stage2.rs
	cmp build/lfs_checkout.rs build/lfs-checkout-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::native_core::rustv $(TEST_CHECKS) -o build/test-checks-stage2.rs
	cmp build/test_checks.rs build/test-checks-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::native_core::rustv $(PROCESS_SOURCES) -o build/process-stage2.rs
	cmp build/process.rs build/process-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::native_core::rustv core/desktop/desktop.rv -o build/desktop-stage2.rs
	cmp build/desktop.rs build/desktop-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::native_core::rustv core/document/document.rv -o build/document-stage2.rs
	cmp build/document.rs build/document-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::native_core::rustv $(SERVICE_SOURCES) -o build/service-stage2.rs
	cmp build/service.rs build/service-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::native_core::rustv $(JSON_SCAN_SOURCES) -o build/json_scan-stage2.rs
	cmp build/json_scan.rs build/json_scan-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::error core/error/error.rv -o build/error-stage2.rs
	cmp build/error.rs build/error-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::fs_read core/fs/fs_read.rv -o build/fs_read-stage2.rs
	cmp build/fs_read.rs build/fs_read-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::io::read $(IO_READ_SOURCES) -o build/io_read-stage2.rs
	cmp build/io_read.rs build/io_read-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::io::publish $(IO_WRITE_SOURCES) -o build/io_write-stage2.rs
	cmp build/io_write.rs build/io_write-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::native_core::rustv core/io/io_frame.rv -o build/io_frame-stage2.rs
	cmp build/io_frame.rs build/io_frame-stage2.rs
	build/rustv2 emit-module core/runtime/error_context.rv -o build/error_context-stage2.rs
	cmp build/error_context.rs build/error_context-stage2.rs
	build/rustv2 emit-module --sdk-module matrix core/matrix/matrix.rv -o build/matrix-stage2.rs
	cmp build/matrix.rs build/matrix-stage2.rs
	build/rustv2 emit-module --sdk-module fat core/fat/fat.rv core/uefi/fat_tables.rv -o build/fat-stage2.rs
	cmp build/fat.rs build/fat-stage2.rs
	build/rustv2 emit-module --sdk-module atlas core/atlas/atlas.rv -o build/atlas-stage2.rs
	cmp build/atlas.rs build/atlas-stage2.rs
	build/rustv2 emit-module --sdk-module vision core/vision/vision.rv -o build/vision-stage2.rs
	cmp build/vision.rs build/vision-stage2.rs
	build/rustv2 emit-module --sdk-module strokes core/strokes/strokes.rv -o build/strokes-stage2.rs
	cmp build/strokes.rs build/strokes-stage2.rs
	build/rustv2 emit-module core/syntax/syntax_tree.rv -o build/syntax_tree-stage2.rs
	cmp build/syntax_tree.rs build/syntax_tree-stage2.rs
	build/rustv2 emit-sync --inline $(SYNTAX_SOURCES) -o build/syntax_machine-stage2.rs
	cmp build/syntax_machine.rs build/syntax_machine-stage2.rs
	build/rustv2 emit-module --sdk-module plot core/plot/plot.rv -o build/plot-stage2.rs
	cmp build/plot.rs build/plot-stage2.rs
	build/rustv2 emit-module --sdk-module dsp core/dsp/dsp.rv -o build/dsp-stage2.rs
	cmp build/dsp.rs build/dsp-stage2.rs
	build/rustv2 emit-module --sdk-module transformer core/transformer/transformer.rv core/transformer/transformer_lora.rv core/transformer/transformer_batch.rv -o build/transformer-stage2.rs
	cmp build/transformer.rs build/transformer-stage2.rs
	build/rustv2 emit-module --sdk-module http_stream core/http_stream/http_stream.rv core/time/civil_calendar.rv core/time/utc.rv core/http/http_date.rv core/http/http_content.rv core/http/http_response.rv core/http/http_tus.rv -o build/http_stream-stage2.rs
	cmp build/http_stream.rs build/http_stream-stage2.rs
	build/rustv2 emit-module --sdk-module tokenizer core/tokenizer/tokenizer.rv -o build/tokenizer-stage2.rs
	cmp build/tokenizer.rs build/tokenizer-stage2.rs
	build/rustv2 emit-module --sdk-module packed core/packed/packed.rv -o build/packed-stage2.rs
	cmp build/packed.rs build/packed-stage2.rs
	build/rustv2 emit-module core/parquet/parquet.rv $(PARQUET_FORMAT) -o build/parquet-stage2.rs
	cmp build/parquet.rs build/parquet-stage2.rs
	build/rustv2 emit-sync --inline $(PARQUET_NUMBER_SOURCES) -o build/parquet_number-stage2.rs
	cmp build/parquet_number.rs build/parquet_number-stage2.rs
	python3 tests/library/parquet_numbers.py
	build/rustv2 emit-module --sdk-module sensors core/sensors/sensors.rv core/arduino/sensors_trace.rv -o build/sensors-stage2.rs
	cmp build/sensors.rs build/sensors-stage2.rs
	build/rustv2 emit-module --sdk-module datagrid core/datagrid/datagrid.rv core/datagrid/datagrid_edits.rv -o build/datagrid-stage2.rs
	cmp build/datagrid.rs build/datagrid-stage2.rs
	build/rustv2 emit-module --sdk-module decimal core/decimal/decimal.rv -o build/decimal-stage2.rs
	cmp build/decimal.rs build/decimal-stage2.rs
	build/rustv2 emit-module --sdk-module db core/database/db.rv core/database/db_schema.rv core/database/db_schema_order.rv -o build/db-stage2.rs
	cmp build/db.rs build/db-stage2.rs
	build/rustv2 emit-module core/database/mssql/mssql.rv core/database/mssql/tds_rpc.rv core/database/mssql/tds_rows.rv core/database/db_client.rv core/database/mssql/tds_session.rv core/database/mssql/tds_login.rv core/database/mssql/tds_values.rv -o build/mssql-stage2.rs
	cmp build/mssql.rs build/mssql-stage2.rs
	build/rustv2 emit-module core/database/mysql/mysql.rv core/database/db_client.rv core/database/db_text_protocol.rv core/database/mysql/mysql_auth.rv core/database/mysql/mysql_rows.rv -o build/mysql-stage2.rs
	cmp build/mysql.rs build/mysql-stage2.rs
	build/rustv2 emit-module core/database/postgres/postgres.rv core/database/db_client.rv core/database/db_text_protocol.rv core/database/postgres/postgres_auth.rv -o build/postgres-stage2.rs
	cmp build/postgres.rs build/postgres-stage2.rs
	build/rustv2 emit-module --sdk-module sse core/sse/sse.rv -o build/sse-stage2.rs
	cmp build/sse.rs build/sse-stage2.rs
	build/rustv2 emit-module --sdk-module multipart core/multipart/multipart.rv -o build/multipart-stage2.rs
	cmp build/multipart.rs build/multipart-stage2.rs
	build/rustv2 emit-module --sdk-module physics core/physics/physics.rv core/physics/physics_contacts.rv core/physics/physics_solver.rv -o build/physics-stage2.rs
	cmp build/physics.rs build/physics-stage2.rs
	build/rustv2 emit-module --sdk-module safetensors core/safetensors/safetensors.rv core/json/json_literal.rv -o build/safetensors-stage2.rs
	cmp build/safetensors.rs build/safetensors-stage2.rs
	build/rustv2 emit-module --sdk-module autodiff core/autodiff/autodiff.rv core/tensor/autodiff_ops.rv core/tensor/autodiff_recurrent.rv core/autodiff/autodiff_lora.rv -o build/autodiff-stage2.rs
	cmp build/autodiff.rs build/autodiff-stage2.rs
	build/rustv2 emit-module --sdk-module avi core/avi/avi.rv -o build/avi-stage2.rs
	cmp build/avi.rs build/avi-stage2.rs
	build/rustv2 emit-module --sdk-module initrd core/initrd/initrd.rv core/initrd/cpio.rv -o build/initrd-stage2.rs
	cmp build/initrd.rs build/initrd-stage2.rs
	build/rustv2 emit-module --sdk-module disk core/disk/disk.rv core/uefi/disk_tables.rv -o build/disk-stage2.rs
	cmp build/disk.rs build/disk-stage2.rs
	build/rustv2 emit-module --sdk-module buffer core/buffer/buffer.rv -o build/buffer-stage2.rs
	cmp build/buffer.rs build/buffer-stage2.rs
	build/rustv2 emit-module --sdk-module elf core/elf/elf.rv -o build/elf-stage2.rs
	cmp build/elf.rs build/elf-stage2.rs
	build/rustv2 emit-module --sdk-module pe core/pe/pe.rv -o build/pe-stage2.rs
	cmp build/pe.rs build/pe-stage2.rs
	build/rustv2 emit-module --sdk-module uefi core/uefi/uefi.rv core/uefi/uefi_serial.rv core/uefi/uefi_ata.rv core/uefi/uefi_virtio.rv core/uefi/uefi_io.rv core/uefi/uefi_timer.rv core/uefi/uefi_events.rv core/uefi/uefi_fault.rv core/uefi/uefi_link.rv -o build/uefi-stage2.rs
	cmp build/uefi.rs build/uefi-stage2.rs
	build/rustv2 emit-module --sdk-module arduino core/arduino/arduino.rv core/arduino/arduino_records.rv core/arduino/arduino_blocks.rv core/arduino/arduino_control.rv core/arduino/arduino_avr.rv core/arduino/arduino_pins.rv -o build/arduino-stage2.rs
	cmp build/arduino.rs build/arduino-stage2.rs
	build/rustv2 emit-module --sdk-module firmware core/firmware/firmware.rv -o build/firmware-stage2.rs
	cmp build/firmware.rs build/firmware-stage2.rs
	build/rustv2 emit-module --sdk-module source core/source/source.rv compiler/scanner.rv compiler/integers.rv compiler/escapes.rv compiler/names.rv -o build/source-stage2.rs
	cmp build/source.rs build/source-stage2.rs
	build/rustv2 emit-module --sdk-module modbus core/modbus/modbus.rv core/modbus/modbus_gateway.rv -o build/modbus-stage2.rs
	cmp build/modbus.rs build/modbus-stage2.rs
	build/rustv2 emit-module --sdk-module mqtt core/mqtt/mqtt.rv -o build/mqtt-stage2.rs
	cmp build/mqtt.rs build/mqtt-stage2.rs
	build/rustv2 emit-module --sdk-module wire core/wire/wire.rv -o build/wire-stage2.rs
	cmp build/wire.rs build/wire-stage2.rs
	build/rustv2 emit-module --sdk-module devices core/devices/devices.rv -o build/devices-stage2.rs
	cmp build/devices.rs build/devices-stage2.rs
	build/rustv2 emit-module --sdk-module html core/html/html.rv -o build/html-stage2.rs
	cmp build/html.rs build/html-stage2.rs
	build/rustv2 emit-module --sdk-module webapp core/webapp/webapp.rv core/webapp/webapp_service.rv core/webapp/webapp_coding.rv core/webapp/webapp_json.rv core/webapp/webapp_document.rv core/webapp/webapp_room.rv core/json/json_string.rv core/json/json_literal.rv -o build/webapp-stage2.rs
	cmp build/webapp.rs build/webapp-stage2.rs
	build/rustv2 emit-module --sdk-module ui core/ui/ui.rv core/ui/ui_view.rv core/ui/ui_overlay.rv core/ui/ui_canvas.rv core/ui/ui_input.rv core/ui/ui_display.rv -o build/ui-stage2.rs
	cmp build/ui.rs build/ui-stage2.rs
	build/rustv2 emit-module --sdk-module layout core/layout/layout.rv -o build/layout-stage2.rs
	cmp build/layout.rs build/layout-stage2.rs
	build/rustv2 emit-module --sdk-module forms core/forms/forms.rv core/forms/forms_review.rv core/forms/forms_design.rv core/forms/forms_pages.rv core/forms/forms_draft.rv -o build/forms-stage2.rs
	cmp build/forms.rs build/forms-stage2.rs
	build/rustv2 emit-module --sdk-module navigation core/navigation/navigation.rv -o build/navigation-stage2.rs
	cmp build/navigation.rs build/navigation-stage2.rs
	build/rustv2 emit-module core/net/net.rv core/net/net_tls.rv core/net/net_socket.rv core/net/net_lifetime.rv core/net/websocket_io.rv core/net/net_tds.rv -o build/net-stage2.rs
	cmp build/net.rs build/net-stage2.rs
	build/rustv2 emit-module --sdk-module neural core/neural/neural.rv -o build/neural-stage2.rs
	cmp build/neural.rs build/neural-stage2.rs
	build/rustv2 emit-module --sdk-module tensor core/tensor/tensor.rv core/tensor/tensor_quantized.rv core/tensor/tensor_spatial.rv core/tensor/tensor_views.rv core/tensor/tensor_sparse.rv core/tensor/tensor_attention.rv core/tensor/tensor_vectors.rv -o build/tensor-stage2.rs
	cmp build/tensor.rs build/tensor-stage2.rs
	build/rustv2 emit-module --sdk-module numeric core/numeric/numeric.rv -o build/numeric-stage2.rs
	cmp build/numeric.rs build/numeric-stage2.rs
	build/rustv2 emit-module core/streams/streams.rv -o build/streams-stage2.rs
	cmp build/streams.rs build/streams-stage2.rs
	build/rustv2 emit-module core/parallel/parallel.rv -o build/parallel-stage2.rs
	cmp build/parallel.rs build/parallel-stage2.rs
	build/rustv2 emit-module core/option/option.rv -o build/option-stage2.rs
	cmp build/option.rs build/option-stage2.rs
	build/rustv2 emit-module core/result/result.rv -o build/result-stage2.rs
	cmp build/result.rs build/result-stage2.rs
	build/rustv2 emit-module core/ids/ids.rv -o build/ids-stage2.rs
	cmp build/ids.rs build/ids-stage2.rs
	build/rustv2 emit-module core/ids/object_id.rv -o build/object_id-stage2.rs
	cmp build/object_id.rs build/object_id-stage2.rs
	build/rustv2 emit-module core/ids/cuid.rv core/ids/cuid_state.rv core/hash/sha3.rv -o build/cuid-stage2.rs
	cmp build/cuid.rs build/cuid-stage2.rs
	build/rustv2 emit-module core/uuid/uuid.rv -o build/uuid-stage2.rs
	cmp build/uuid.rs build/uuid-stage2.rs
	build/rustv2 emit-module core/ids/uuid_native.rv core/uuid/uuid.rv core/ids/uuid_clock.rv -o build/uuid_native-stage2.rs
	cmp build/uuid_native.rs build/uuid_native-stage2.rs
	build/rustv2 emit-module core/task/task.rv -o build/task-stage2.rs
	cmp build/task.rs build/task-stage2.rs
	build/rustv2 project lower stdlib/modules/task/task_signal.rv >build/task_signal-stage2.rs
	cmp build/task_signal.rs build/task_signal-stage2.rs
	build/rustv2 project lower stdlib/modules/task/task_set.rv >build/task_set-stage2.rs
	cmp build/task_set.rs build/task_set-stage2.rs
	build/rustv2 project lower stdlib/modules/task/task_buffer.rv >build/task_buffer-stage2.rs
	cmp build/task_buffer.rs build/task_buffer-stage2.rs
	build/rustv2 project lower stdlib/modules/task/task_gate.rv >build/task_gate-stage2.rs
	cmp build/task_gate.rs build/task_gate-stage2.rs
	build/rustv2 project lower stdlib/modules/task/task_channels.rv >build/task_channels-stage2.rs
	cmp build/task_channels.rs build/task_channels-stage2.rs
	build/rustv2 project lower stdlib/modules/task/task_jobs.rv >build/task_jobs-stage2.rs
	cmp build/task_jobs.rs build/task_jobs-stage2.rs
	build/rustv2 project lower stdlib/modules/task/task_pool.rv >build/task_pool-stage2.rs
	cmp build/task_pool.rs build/task_pool-stage2.rs
	build/rustv2 project lower stdlib/modules/task/task_cache.rv >build/task_cache-stage2.rs
	cmp build/task_cache.rs build/task_cache-stage2.rs
	build/rustv2 project lower stdlib/modules/task/task_worker.rv >build/task_worker-stage2.rs
	cmp build/task_worker.rs build/task_worker-stage2.rs
	build/rustv2 project lower stdlib/modules/task/task_clock.rv >build/task_clock-stage2.rs
	cmp build/task_clock.rs build/task_clock-stage2.rs
	build/rustv2 project lower stdlib/modules/task/task_blocking.rv >build/task_blocking-stage2.rs
	cmp build/task_blocking.rs build/task_blocking-stage2.rs
	build/rustv2 project lower stdlib/modules/task/task_budget.rv >build/task_budget-stage2.rs
	cmp build/task_budget.rs build/task_budget-stage2.rs
	build/rustv2 project lower stdlib/modules/task/task_children.rv >build/task_children-stage2.rs
	cmp build/task_children.rs build/task_children-stage2.rs
	build/rustv2 project lower stdlib/modules/task/task_serial.rv >build/task_serial-stage2.rs
	cmp build/task_serial.rs build/task_serial-stage2.rs
	build/rustv2 emit-sync --inline core/runtime/blocking_jobs.rv -o build/blocking_jobs-stage2.rs
	cmp build/blocking_jobs.rs build/blocking_jobs-stage2.rs
	build/rustv2 project lower stdlib/modules/task/task_timers.rv >build/task_timers-stage2.rs
	cmp build/task_timers.rs build/task_timers-stage2.rs
	build/rustv2 project lower stdlib/modules/task/task_session.rv >build/task_session-stage2.rs
	cmp build/task_session.rs build/task_session-stage2.rs
	build/rustv2 project lower stdlib/modules/task/task_replay.rv >build/task_replay-stage2.rs
	cmp build/task_replay.rs build/task_replay-stage2.rs
	build/rustv2 project lower stdlib/modules/test/adapter.rv >build/test_host-stage2.rs
	cmp build/test_host.rs build/test_host-stage2.rs
	build/rustv2 emit-sync --inline $(RUNTIME_DOCUMENTS) -o build/runtime_documents-stage2.rs
	cmp build/runtime_documents.rs build/runtime_documents-stage2.rs
	build/rustv2 emit-sync --inline core/runtime/ready_tasks.rv -o build/ready_tasks-stage2.rs
	cmp build/ready_tasks.rs build/ready_tasks-stage2.rs
	build/rustv2 emit-sync --inline core/runtime/timer_queue.rv -o build/timer_queue-stage2.rs
	cmp build/timer_queue.rs build/timer_queue-stage2.rs
	build/rustv2 emit-sync --inline core/runtime/clock_session.rv -o build/clock_session-stage2.rs
	cmp build/clock_session.rs build/clock_session-stage2.rs
	build/rustv2 emit-module core/runtime/child_jobs.rv -o build/child_jobs-stage2.rs
	cmp build/child_jobs.rs build/child_jobs-stage2.rs
	build/rustv2 project lower stdlib/modules/task/task_error.rv >build/task_error-stage2.rs
	cmp build/task_error.rs build/task_error-stage2.rs
	build/rustv2 emit-sync --inline $(TASK_STATE) -o build/task_state-stage2.rs
	cmp build/task_state.rs build/task_state-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::native_core::rustv core/system/system.rv -o build/system-stage2.rs
	cmp build/system.rs build/system-stage2.rs
	build/rustv2 emit-module core/stats/stats.rv -o build/stats-stage2.rs
	cmp build/stats.rs build/stats-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::unicode::shared::rustv core/stats/stats_series.rv -o build/stats_series-stage2.rs
	cmp build/stats_series.rs build/stats_series-stage2.rs
	build/rustv2 emit-module core/stats/stats_table.rv -o build/stats_table-stage2.rs
	cmp build/stats_table.rs build/stats_table-stage2.rs
	build/rustv2 emit-module core/terminal/terminal.rv -o build/terminal-stage2.rs
	cmp build/terminal.rs build/terminal-stage2.rs
	@set -eu; for name in session unix windows; do \
		build/rustv2 project lower native/terminal/$$name.rv >build/terminal_$$name-stage2.rs; \
		cmp build/terminal_$$name.rs build/terminal_$$name-stage2.rs; \
	done
	build/rustv2 emit-module core/toml/toml.rv $(TOML_SOURCES) -o build/toml-stage2.rs
	cmp build/toml.rs build/toml-stage2.rs
	build/rustv2 emit-sync $(SEEDED_SOURCES) -o build/seeded-stage2.rs
	cmp build/seeded.rs build/seeded-stage2.rs
	build/rustv2 emit-module core/random/random.rv core/random/random_host.rv -o build/random-stage2.rs
	cmp build/random.rs build/random-stage2.rs
	build/rustv2 emit-module core/random/random_native.rv -o build/random_native-stage2.rs
	cmp build/random_native.rs build/random_native-stage2.rs
	build/rustv2 emit-module core/seq/seq.rv -o build/seq-stage2.rs
	cmp build/seq.rs build/seq-stage2.rs
	build/rustv2 emit-module core/docopt/docopt.rv -o build/docopt-stage2.rs
	cmp build/docopt.rs build/docopt-stage2.rs
	build/rustv2 emit-module core/dotenv/dotenv.rv -o build/dotenv-stage2.rs
	cmp build/dotenv.rs build/dotenv-stage2.rs
	build/rustv2 emit-module core/cli/cli.rv $(CLI_HELPERS) -o build/cli-stage2.rs
	cmp build/cli.rs build/cli-stage2.rs
	build/rustv2 emit-module core/math/math.rv core/math/elementary.rv core/math/angles.rv core/text/math_text.rv -o build/math-stage2.rs
	cmp build/math.rs build/math-stage2.rs
	build/rustv2 emit-module core/test/test.rv -o build/test-stage2.rs
	cmp build/test.rs build/test-stage2.rs
	build/rustv2 emit-module --sdk-module grid core/grid/grid.rv -o build/grid-stage2.rs
	cmp build/grid.rs build/grid-stage2.rs
	build/rustv2 emit-module --sdk-module hdf5 core/hdf5/hdf5.rv -o build/hdf5-stage2.rs
	cmp build/hdf5.rs build/hdf5-stage2.rs
	build/rustv2 emit-module --sdk-module collections core/collections/collections.rv -o build/collections-stage2.rs
	cmp build/collections.rs build/collections-stage2.rs
	build/rustv2 emit-module --sdk-module history core/history/history.rv -o build/history-stage2.rs
	cmp build/history.rs build/history-stage2.rs
	build/rustv2 emit-module --sdk-module music core/music/music.rv core/music/notes.rv -o build/music-stage2.rs
	cmp build/music.rs build/music-stage2.rs
	build/rustv2 emit-module --sdk-module geo core/geo/geo.rv -o build/geo-stage2.rs
	cmp build/geo.rs build/geo-stage2.rs
	build/rustv2 emit-module --sdk-module pcm core/pcm/pcm.rv -o build/pcm-stage2.rs
	cmp build/pcm.rs build/pcm-stage2.rs
	build/rustv2 emit-module --sdk-module resample core/resample/resample.rv -o build/resample-stage2.rs
	cmp build/resample.rs build/resample-stage2.rs
	python3 tests/compiler/aliases.py
	python3 tests/compiler/local_modules.py
	python3 tests/compiler/lsp.py build/rustv0 --target-only
	python3 tests/compiler/lsp.py --catalog
	python3 tests/compiler/import_paths.py
	python3 tests/compiler/type_parser.py
	python3 tests/stages/tuples.py
	python3 tests/stages/type_aliases.py
	python3 tests/stages/type_arguments.py
	python3 tests/stages/named_arguments.py
	python3 tests/stages/default_arguments.py
	python3 tests/stages/methods.py
	python3 tests/stages/receiver_types.py
	python3 tests/stages/method_checks.py
	python3 tests/stages/associated.py
	python3 tests/stages/traits.py
	python3 tests/stages/where_clauses.py
	python3 tests/stages/generic_traits.py
	python3 tests/stages/associated_types.py
	python3 tests/stages/trait_defaults.py
	python3 tests/stages/supertraits.py
	python3 tests/stages/user_iteration.py
	python3 tests/stages/function_values.py
	python3 tests/stages/closure_types.py
	python3 tests/stages/library_functions.py
	python3 tests/stages/library_catalog.py
	python3 tests/compiler/signatures.py
	python3 tests/stages/symbols.py
	python3 tests/compiler/staged_build.py
	python3 tests/compiler/frontend_benchmark.py
	python3 tests/compiler/frontend_profile.py
	python3 tests/stages/source_compatibility.py
	python3 tests/sdk/reproducible.py
	python3 tests/stages/incremental.py
	python3 tests/compiler/value_calls.py
	python3 tests/stages/direct_calls.py
	python3 tests/stages/invocations.py
	python3 tests/sdk/native_measurements.py
	python3 tests/stages/borrowed_reads.py
	python3 tests/stages/value_transfers.py
	python3 tests/stages/buffer_reads.py
	python3 tests/stages/text_loop_reads.py
	python3 tests/stages/indexed_reads.py
	python3 tests/compiler/declarations.py
	python3 tests/stages/binary_expressions.py
	python3 tests/stages/operator_order.py
	python3 tests/stages/instructions.py
	python3 tests/stages/folding.py
	python3 tests/stages/bit_updates.py
	python3 tests/stages/widths.py
	python3 tests/stages/arrays.py
	python3 tests/stages/const_lengths.py
	python3 tests/stages/syntax.py
	python3 tests/compiler/generic_bounds.py
	python3 tests/stages/spelling.py
	python3 tests/stages/generic_bodies.py
	python3 tests/stages/numeric_bounds.py
	python3 tests/stages/type_requirements.py
	python3 tests/stages/obligations.py
	python3 tests/stages/fast_check.py
	python3 tests/stages/capabilities.py
	python3 tests/stages/sdk_signatures.py
	python3 tests/compiler/stdlib_sources.py
	python3 tests/compiler/type_report.py
	python3 tests/stages/source_diagnostics.py
	python3 tests/stages/recovery.py
	python3 tests/compiler/fuzz_runner.py
	python3 tests/compiler/compiler_fuzz.py --native
	python3 tests/compiler/compiler_fuzz.py --native --declarations
	python3 tests/compiler/compiler_fuzz.py --native --floats
	python3 tests/compiler/compiler_fuzz.py --native --records
	python3 tests/compiler/compiler_fuzz.py --native --arguments
	python3 tests/compiler/compiler_fuzz.py --native --fields
	python3 tests/compiler/compiler_fuzz.py --native --imports
	python3 tests/compiler/compiler_fuzz.py --native --shapes
	python3 tests/compiler/compiler_fuzz.py --native --constructors
	python3 tests/compiler/compiler_fuzz.py --native --calls
	python3 tests/compiler/compiler_fuzz.py --native --callbacks --cases 320
	python3 tests/compiler/compiler_fuzz.py --native --inference
	python3 tests/compiler/compiler_fuzz.py --native --collections
	python3 tests/compiler/compiler_fuzz.py --native --patterns
	python3 tests/compiler/compiler_fuzz.py --native --pattern-bounds
	python3 tests/compiler/compiler_fuzz.py --native --projections --cases 352
	python3 tests/stages/standard_records.py
	python3 tests/stages/library_types.py
	python3 tests/stages/standard_calls.py
	python3 tests/stages/standard_labels.py
	python3 tests/compiler/edit_sessions.py
	python3 tests/stages/literals.py
	python3 tests/compiler/constants.py
	python3 tests/compiler/interpolation.py
	python3 tests/stages/format_fields.py
	python3 tests/compiler/patterns.py
	python3 tests/stages/private_fields.py
	python3 tests/stages/pattern_coverage.py
	python3 tools/standard_signatures.py
	python3 tests/library/png.py
	python3 tests/library/glb.py
	python3 tests/stages/inference.py
	python3 tests/stages/inference_holes.py
	python3 tests/stages/inference_graphs.py
	python3 tests/stages/comparisons.py
	python3 tests/stages/control_paths.py
	python3 tests/stages/defer.py
	python3 tests/stages/layouts.py
	python3 tests/stages/boxed_values.py
	python3 tests/compiler/synchronous.py
	python3 tests/sdk/shared_sync.py
	python3 tests/stages/inline_modules.py
	python3 tests/stages/host_functions.py
	python3 tests/interop/native_library.py
	python3 tests/compiler/assets.py build/rustv2
	build/rustv2 emit-sync --slices $(SDL_KERNELS) -o build/sdl_slices-stage2.rs
	cmp build/sdl_slices.rs build/sdl_slices-stage2.rs
	build/rustv2 emit-sync --inline $(SDL_API) -o build/sdl_api-stage2.rs
	cmp build/sdl_api.rs build/sdl_api-stage2.rs
	@set -eu; for source in stdlib/modules/sdl/*.rv; do \
	    name=sdl_host_$$(basename "$$source" .rv); \
	    build/rustv2 project lower "$$source" >"build/$$name-stage2.rs"; \
	    cmp "build/$$name.rs" "build/$$name-stage2.rs"; \
	done
	build/rustv2 emit-sync --slices core/audio/sound.rv core/music/notes.rv -o build/sound-stage2.rs
	cmp build/sound.rs build/sound-stage2.rs
	build/rustv2 emit-sync --slices core/lantern/light_pass.rv -o build/light_pass-stage2.rs
	cmp build/light_pass.rs build/light_pass-stage2.rs
	build/rustv2 emit-module core/time/time.rv $(TIME_SOURCES) -o build/time-stage2.rs
	cmp build/time.rs build/time-stage2.rs
	build/rustv2 emit-sync $(FILE_TIME_SOURCES) -o build/file_time-stage2.rs
	cmp build/file_time.rs build/file_time-stage2.rs
	build/rustv2 emit-sync $(IDENTITY_SOURCES) -o build/file_identity-stage2.rs
	cmp build/file_identity.rs build/file_identity-stage2.rs
	@set -e; for pair in lib:rustv_temp anonymous:rustv_temp_anonymous identity:rustv_temp_identity \
	    ../../native/system/publish:rustv_temp_publish \
	    named:rustv_temp_named unix:rustv_temp_unix ../modules/random/entropy:rustv_temp_entropy \
	    ../modules/random/getentropy:rustv_temp_getentropy \
	    ../../tests/programs/temporary/handles:rustv_temp_tests \
	    ../../tests/programs/temporary/entropy:rustv_temp_test_entropy; do \
	    build/rustv2 project lower "stdlib/temporary/$${pair%:*}.rv" >"build/$${pair#*:}-stage2.rs"; \
	    cmp "build/$${pair#*:}.rs" "build/$${pair#*:}-stage2.rs"; \
	done
	build/rustv2 emit-sync core/fs/tree_walk.rv -o build/tree_walk-stage2.rs
	cmp build/tree_walk.rs build/tree_walk-stage2.rs
	build/rustv2 emit-sync $(DIRECTORY_SOURCES) -o build/directory_batch-stage2.rs
	cmp build/directory_batch.rs build/directory_batch-stage2.rs
	python3 tests/stages/calendar_time.py
	python3 tests/stages/glob_paths.py
	python3 tests/stages/windows_arguments.py
	build/rustv2 emit-sync $(HTTP_POLICY) -o build/http_policy-stage2.rs
	cmp build/http_policy.rs build/http_policy-stage2.rs
	build/rustv2 emit-module core/http/http.rv core/http/http_store.rv core/http/http_serve.rv core/http/http_tls.rv -o build/http-stage2.rs
	cmp build/http.rs build/http-stage2.rs
	build/rustv2 emit-module core/http/http_client.rv core/http/http_cursor.rv -o build/http_client-stage2.rs
	cmp build/http_client.rs build/http_client-stage2.rs
	python3 tests/stages/http_retry.py
	build/rustv2 emit-sync $(BYTE_SOURCES) -o build/bytes-stage2.rs
	cmp build/bytes.rs build/bytes-stage2.rs
	build/rustv2 project lower tests/programs/text/byte_oracles.rv > build/byte_oracles.rs
	RUSTV_CORE_DIR="$(abspath build)" rustc --edition=2021 -O --test build/byte_oracles.rs -o build/test-byte-search
	build/test-byte-search
	build/rustv2 emit-sync --slices core/compression/checksum.rv -o build/checksum-stage2.rs
	cmp build/checksum.rs build/checksum-stage2.rs
	build/rustv2 emit-sync --inline $(HASH_SOURCES) -o build/hash-stage2.rs
	cmp build/hash.rs build/hash-stage2.rs
	build/rustv2 emit-sync --slices $(COMPRESSION_SOURCES) -o build/compression-stage2.rs
	cmp build/compression.rs build/compression-stage2.rs
	build/rustv2 emit-sync core/compression/codec_buffers.rv -o build/codec_buffers-stage2.rs
	cmp build/codec_buffers.rs build/codec_buffers-stage2.rs
	build/rustv2 emit-module core/compression/compression.rv -o build/compression_api-stage2.rs
	cmp build/compression_api.rs build/compression_api-stage2.rs
	python3 tests/library/compression.py
	build/rustv2 emit-sync --slices $(ZSTD_SOURCES) -o build/zstandard-stage2.rs
	cmp build/zstandard.rs build/zstandard-stage2.rs
	build/rustv2 emit-sync $(BLOCK_IO_SOURCES) -o build/block_io-stage2.rs
	cmp build/block_io.rs build/block_io-stage2.rs
	build/rustv2 emit-sync --slices core/compression/snappy.rv -o build/snappy-stage2.rs
	cmp build/snappy.rs build/snappy-stage2.rs
	build/rustv2 emit-sync core/system/host_counters.rv $(METRIC_SOURCES) -o build/host_counters-stage2.rs
	cmp build/host_counters.rs build/host_counters-stage2.rs
	build/rustv2 emit-sync core/system/volume_roots.rv -o build/volume_roots-stage2.rs
	cmp build/volume_roots.rs build/volume_roots-stage2.rs
	build/rustv2 emit-sync core/system/windows_counters.rv -o build/windows_counters-stage2.rs
	cmp build/windows_counters.rs build/windows_counters-stage2.rs
	build/rustv2 emit-sync core/system/clock_state.rv -o build/clock_state-stage2.rs
	cmp build/clock_state.rs build/clock_state-stage2.rs
	build/rustv2 emit-sync core/system/mount_table.rv -o build/mount_table-stage2.rs
	cmp build/mount_table.rs build/mount_table-stage2.rs
	build/rustv2 emit-sync --inline core/fs/unix_open.rv -o build/unix_open-stage2.rs
	build/rustv2 emit-sync --inline core/fs/temporary_unix.rv core/fs/unix_open.rv -o build/publish_policy-stage2.rs
	cmp build/publish_policy.rs build/publish_policy-stage2.rs
	cmp build/rustv_sys_publish.rs build/rustv_temp_publish.rs
	cmp build/unix_open.rs build/unix_open-stage2.rs
	build/rustv2 emit-sync core/system/pressure_scope.rv $(METRIC_SOURCES) -o build/pressure_scope-stage2.rs
	cmp build/pressure_scope.rs build/pressure_scope-stage2.rs
	build/rustv2 emit-sync core/database/sqlite_policy.rv -o build/sqlite_policy-stage2.rs
	cmp build/sqlite_policy.rs build/sqlite_policy-stage2.rs
	build/rustv2 emit-sync $(ZIP_SOURCES) -o build/zip_writer-stage2.rs
	cmp build/zip_writer.rs build/zip_writer-stage2.rs
	build/rustv2 emit-sync $(LIBRARY_ARCHIVE_SOURCES) -o build/library_archive-stage2.rs
	cmp build/library_archive.rs build/library_archive-stage2.rs
	build/rustv1 emit-sync $(IMPORT_DOCUMENTS) -o build/import_manifest-stage2.rs
	cmp build/import_manifest.rs build/import_manifest-stage2.rs
	build/rustv2 emit-sync $(DIGEST_SOURCES) -o build/digests-stage2.rs
	cmp build/digests.rs build/digests-stage2.rs
	build/rustv2 emit-sync --export-runtime core/native/native_core.rv -o build/native_core-stage2.rs
	cmp build/native_core.rs build/native_core-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::native_core::rustv $(STATS_COLUMNS) -o build/stats_columns-stage2.rs
	cmp build/stats_columns.rs build/stats_columns-stage2.rs
	build/rustv2 emit-sync core/audio/audio.rv core/audio/audio_device.rv -o build/audio-stage2.rs
	cmp build/audio.rs build/audio-stage2.rs
	build/rustv2 emit-sync $(COLOR_SOURCES) -o build/color-stage2.rs
	cmp build/color.rs build/color-stage2.rs
	build/rustv2 emit-module core/csv/csv_file.rv -o build/csv_file-stage2.rs
	cmp build/csv_file.rs build/csv_file-stage2.rs
	build/rustv2 emit-module core/fs/fs.rv -o build/fs-stage2.rs
	cmp build/fs.rs build/fs-stage2.rs
	build/rustv2 emit-module core/fs/fs_stream.rv -o build/fs_stream-stage2.rs
	cmp build/fs_stream.rs build/fs_stream-stage2.rs
	build/rustv2 emit-sync --inline $(CSV_SOURCES) -o build/csv-stage2.rs
	cmp build/csv.rs build/csv-stage2.rs
	build/rustv2 emit-module core/regex/regex.rv -o build/regex-stage2.rs
	cmp build/regex.rs build/regex-stage2.rs
	build/rustv2 emit-sync --inline $(REGEX_TEMPLATE_SOURCES) -o build/regex_template-stage2.rs
	cmp build/regex_template.rs build/regex_template-stage2.rs
	build/rustv2 emit-sync --inline $(QR_SOURCES) -o build/qr-stage2.rs
	cmp build/qr.rs build/qr-stage2.rs
	build/rustv2 emit-sync --inline $(RASTER_SOURCES) -o build/raster-stage2.rs
	cmp build/raster.rs build/raster-stage2.rs
	build/rustv2 emit-sync --use-runtime crate::native_core::rustv $(GLOB_WALK_SOURCES) -o build/glob_walk-stage2.rs
	cmp build/glob_walk.rs build/glob_walk-stage2.rs
	@set -eu; for source in $(foreach target,$(NATIVE_CORE),$(call core_source,$(target))); do \
	    module=$${source##*/}; module=$${module%.rv}; \
	    build/rustv2 emit-sync --use-runtime crate::native_core::rustv "$$source" -o build/$$module-stage2.rs; \
	    cmp build/$$module.rs build/$$module-stage2.rs; \
	done
	python3 tests/sdk/launch.py
	python3 tests/stages/launch_plan.py
	python3 tests/stages/new_project.py
	python3 tests/compiler/projects.py
	python3 tests/sdk/package_namespaces.py
	python3 tests/library/library_archive.py
	python3 tests/stages/station_project.py
	python3 tests/compiler/workspaces.py
	python3 tests/compiler/locks.py
	python3 tests/compiler/format.py
	python3 tests/compiler/test_runner.py
	python3 tests/stages/test_cases.py
	python3 tests/stages/test_coverage.py
	python3 tests/stages/benchmark.py
	python3 tests/stages/inspection.py
	python3 tests/stages/project_docs.py
	python3 tests/stages/api_diff.py
	python3 tests/stages/application_images.py
	python3 tests/stages/application_bundle.py
	python3 tests/stages/console.py
	python3 tests/sdk/lantern_tests.py
	build/rustv1 test tests/programs/lantern/lantern_menu.rv
	python3 tests/sdk/sdk_commands.py
	python3 tests/sdk/runtime_inputs.py
	python3 tests/stages/runtime_selection.py
	build/rustv1 run tests/programs/interop/native_host.rv -- build/rustv0 build/rustv1 build/rustv2
	python3 tests/sdk/sdk_package_list.py
	python3 tests/sdk/installer_download.py
	python3 tests/sdk/release_archives.py
	python3 tests/library/watch.py
	python3 tests/compiler/records.py
	python3 tests/compiler/diagnostics.py
	build/rustv1 build ports/geometry.rv -o build/geometry
	build/geometry
	build/rustv2 build examples/word_count.rv -o build/stage2-word-count
	build/stage2-word-count "pear apple pear" > build/stage2.actual
	printf 'apple,1\npear,2\n' | cmp - build/stage2.actual
