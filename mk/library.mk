# SPDX-License-Identifier: GPL-3.0-only
# Translate RustV sources and assemble the native SDK.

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
$(1) $(if $(filter stdout,$(4)),>,-o) "$$work/$(@F)"; \
$(if $(3),$(3); )\
if ! cmp -s "$$work/$(@F)" "$@"; then \
    touch -r "$$work/started" "$$work/$(@F)"; \
    mv -f "$$work/$(@F)" "$@"; \
fi; \
mv -f "$$work/started" "$$checked"
endef

# A generated module keeps its short name when its source moves into a
# family directory. Resolve just the primary file here. Extra inputs below
# are listed in translation order.
CORE_FILES := $(wildcard core/*.rv core/*/*.rv core/*/*/*.rv)
ifneq ($(words $(CORE_FILES)),$(words $(sort $(notdir $(CORE_FILES)))))
duplicate_core_files := $(foreach name,$(sort $(notdir $(CORE_FILES))),\
    $(if $(word 2,$(filter %/$(name),$(CORE_FILES))),$(filter %/$(name),$(CORE_FILES))))
$(error Duplicate RustV source name in $(strip $(duplicate_core_files)))
endif
# A partial source tree can still use unrelated rules. A missing primary
# becomes a missing prerequisite only if its target is actually requested.
core_file = $(basename $(notdir $(1))).rv
core_source = $(or $(filter %/$(call core_file,$(1)),$(CORE_FILES)),core/$(call core_file,$(1)))

$(foreach target,$(CORE_MODULES),$(eval $(target): $(call core_source,$(target))))
$(CORE_MODULES): build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-module --sdk-module $(basename $(notdir $@)) $(filter %.rv,$^))

build/crypto.rs: core/crypto/encoding_aes.rv
build/math.rs: core/math/elementary.rv core/math/angles.rv core/text/math_text.rv
build/sensors.rs: core/arduino/sensors_trace.rv
build/db.rs: core/database/db_schema.rv core/database/db_schema_order.rv
build/mssql.rs: core/database/mssql/tds_rpc.rv core/database/mssql/tds_rows.rv core/database/db_client.rv core/database/mssql/tds_session.rv core/database/mssql/tds_login.rv core/database/mssql/tds_values.rv
build/mysql.rs: core/database/db_client.rv core/database/db_text_protocol.rv core/database/mysql/mysql_auth.rv core/database/mysql/mysql_rows.rv
build/postgres.rs: core/database/db_client.rv core/database/db_text_protocol.rv core/database/postgres/postgres_auth.rv
build/music.rs: core/music/notes.rv
build/json.rs: core/runtime/record_values.rv core/runtime/record_adapter.rv core/json/json_encode.rv
build/source.rs: compiler/scanner.rv compiler/integers.rv compiler/escapes.rv compiler/names.rv
build/arduino.rs: core/arduino/arduino_records.rv core/arduino/arduino_blocks.rv core/arduino/arduino_control.rv \
    core/arduino/arduino_avr.rv core/arduino/arduino_pins.rv
build/modbus.rs: core/modbus/modbus_gateway.rv
build/net.rs: core/net/net_tls.rv core/net/net_socket.rv core/net/net_lifetime.rv core/net/websocket_io.rv core/net/net_tds.rv
build/http.rs: core/http/http_store.rv core/http/http_serve.rv core/http/http_tls.rv
build/git_exchange.rs: core/git/git_route.rv
build/http_client.rs: core/http/http_cursor.rv
build/http_stream.rs: core/time/civil_calendar.rv core/time/utc.rv core/http/http_date.rv core/http/http_content.rv \
    core/http/http_response.rv core/http/http_tus.rv
PARQUET_FORMAT := core/parquet/parquet_layout.rv core/parquet/parquet_ipc.rv core/parquet/parquet_plain.rv \
    core/parquet/parquet_footer.rv
PARQUET_FORMAT += core/parquet/parquet_compact.rv core/parquet/parquet_hint.rv core/parquet/parquet_types.rv \
    core/parquet/parquet_schema.rv core/parquet/parquet_catalog.rv
PARQUET_FORMAT += core/time/civil_calendar.rv core/time/utc.rv core/parquet/parquet_temporal.rv core/parquet/parquet_decode.rv \
    core/parquet/parquet_levels.rv core/parquet/parquet_pages.rv core/parquet/parquet_values.rv \
    core/parquet/parquet_rows.rv core/parquet/parquet_project.rv core/parquet/parquet_storage.rv
build/parquet.rs: $(PARQUET_FORMAT)
build/physics.rs: core/physics/physics_contacts.rv core/physics/physics_solver.rv
build/initrd.rs: core/initrd/cpio.rv
build/disk.rs: core/uefi/disk_tables.rv
build/fat.rs: core/uefi/fat_tables.rv
build/uefi.rs: core/uefi/uefi_serial.rv core/uefi/uefi_ata.rv core/uefi/uefi_virtio.rv core/uefi/uefi_io.rv core/uefi/uefi_timer.rv \
    core/uefi/uefi_events.rv core/uefi/uefi_fault.rv core/uefi/uefi_link.rv
build/forms.rs: core/forms/forms_review.rv core/forms/forms_design.rv core/forms/forms_pages.rv core/forms/forms_draft.rv
build/datagrid.rs: core/datagrid/datagrid_edits.rv
build/safetensors.rs: core/json/json_literal.rv
build/webapp.rs: core/webapp/webapp_service.rv core/webapp/webapp_coding.rv core/webapp/webapp_json.rv core/webapp/webapp_document.rv core/webapp/webapp_room.rv \
    core/json/json_string.rv core/json/json_literal.rv
build/ui.rs: core/ui/ui_view.rv core/ui/ui_overlay.rv core/ui/ui_canvas.rv core/ui/ui_input.rv core/ui/ui_display.rv
build/autodiff.rs: core/tensor/autodiff_ops.rv core/tensor/autodiff_recurrent.rv core/autodiff/autodiff_lora.rv
build/transformer.rs: core/transformer/transformer_lora.rv core/transformer/transformer_batch.rv
build/tensor.rs: core/tensor/tensor_quantized.rv core/tensor/tensor_spatial.rv core/tensor/tensor_views.rv core/tensor/tensor_sparse.rv core/tensor/tensor_attention.rv core/tensor/tensor_vectors.rv
build/random.rs: core/random/random_host.rv

# Translations that need an explicit source order, mode or runtime.
SEEDED_SOURCES := core/random/random_draw.rv core/random/seeded.rv
build/seeded.rs: $(SEEDED_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $(SEEDED_SOURCES))

UTC_SOURCES := core/time/civil_calendar.rv core/time/utc.rv
TIME_SOURCES := $(UTC_SOURCES) core/time/zone_lookup.rv core/time/clock_read.rv
build/time.rs: $(TIME_SOURCES) core/time/zone_offsets.bin
TOML_TREE_SOURCES := core/time/civil_calendar.rv core/toml/toml_scalars.rv core/toml/toml_input.rv core/toml/toml_document.rv \
    core/toml/toml_edit.rv core/toml/toml_tables.rv core/runtime/record_values.rv core/toml/toml_value.rv \
    core/toml/toml_codec.rv
TOML_SOURCES := $(TOML_TREE_SOURCES) core/runtime/record_adapter.rv core/toml/toml_records.rv
build/toml.rs: $(TOML_SOURCES)
FILE_TIME_SOURCES := $(UTC_SOURCES) core/fs/entry_times.rv
PREFIX_SOURCE := core/io/io_prefix.rv
UNIX_OPEN_SOURCE := core/fs/unix_open.rv
METRIC_SOURCES := core/system/metric_text.rv $(PREFIX_SOURCE) $(UNIX_OPEN_SOURCE)
IO_READ_SOURCES := core/io/io_read.rv $(PREFIX_SOURCE)
DIRECTORY_SOURCES := core/fs/directory_batch.rv core/fs/entry_times.rv $(PREFIX_SOURCE) $(UNIX_OPEN_SOURCE)
build/file_time.rs: $(FILE_TIME_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $(FILE_TIME_SOURCES))

build/directory_batch.rs: $(DIRECTORY_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $(DIRECTORY_SOURCES))

IDENTITY_SOURCES := core/fs/file_identity.rv core/fs/temporary_unix.rv $(UNIX_OPEN_SOURCE)
build/file_identity.rs: $(IDENTITY_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $(IDENTITY_SOURCES))

build/tree_walk.rs: core/fs/tree_walk.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $<)

CLI_HELPERS := $(sort $(wildcard core/cli/cli_*.rv))
build/url.rs: core/url/url_address.rv
build/tracing.rs: core/json/json_string.rv
build/cli.rs: $(CLI_HELPERS)
build/cuid.rs: core/ids/cuid_state.rv core/hash/sha3.rv
build/uuid_native.rs: core/uuid/uuid.rv core/ids/uuid_clock.rv

DIGEST_SOURCES := core/hash/digest_blocks.rv core/hash/sha1.rv core/hash/sha1_api.rv core/ids/uuid_digest.rv \
    core/hash/sha256.rv core/hash/sha256_api.rv core/crypto/auth.rv
build/digests.rs: $(DIGEST_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $(DIGEST_SOURCES))

HTTP_POLICY := core/time/civil_calendar.rv core/http/http_link.rv core/http/http_request.rv core/http/http_date.rv \
    core/http/http_retry.rv core/http/trust_peer.rv
build/http_policy.rs: $(HTTP_POLICY) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $(HTTP_POLICY))

build/bytes.rs: $(BYTE_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $(BYTE_SOURCES))

ZIP_SOURCES := core/compression/zip_layout.rv core/compression/zip_writer.rv core/compression/zip_reader.rv
SYNTAX_SOURCES := core/bytes/utf8_decode.rv core/syntax/syntax_lexer.rv core/syntax/syntax_arena.rv \
    core/syntax/syntax_repair.rv core/syntax/syntax_machine.rv core/syntax/syntax_walk.rv \
    core/syntax/syntax_engine.rv core/syntax/syntax_languages.rv core/syntax/syntax_external.rv \
    core/syntax/syntax_cpp.rv core/syntax/syntax_rust.rv core/syntax/syntax_script.rv core/syntax/syntax_python.rv \
    core/syntax/syntax_strings.rv
SYNTAX_TABLES := core/syntax/syntax_java.bin core/syntax/syntax_go.bin core/syntax/syntax_c.bin \
    core/syntax/syntax_cpp.bin core/syntax/syntax_rust.bin core/syntax/syntax_javascript.bin \
    core/syntax/syntax_typescript.bin core/syntax/syntax_tsx.bin core/syntax/syntax_python.bin
build/syntax_machine.rs: $(SYNTAX_SOURCES) $(SYNTAX_TABLES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(SYNTAX_SOURCES))

PARQUET_NUMBER_SOURCES := core/text/decimal_parse.rv core/text/decimal_shortest.rv core/parquet/parquet_number.rv
build/parquet_number.rs: $(PARQUET_NUMBER_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(PARQUET_NUMBER_SOURCES))

build/local_page.rs: core/http/local_page.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline core/http/local_page.rv)

build/local_listener.rs: core/http/local_listener.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-module $<)

build/host_counters.rs: core/system/host_counters.rv $(METRIC_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $< $(METRIC_SOURCES))

build/volume_roots.rs: core/system/volume_roots.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $<)

build/windows_counters.rs: core/system/windows_counters.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $<)

build/clock_state.rs: core/system/clock_state.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $<)

build/mount_table.rs: core/system/mount_table.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $<)

build/pressure_scope.rs: core/system/pressure_scope.rv $(METRIC_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $< $(METRIC_SOURCES))

build/aws_lc_build.rs: core/system/native_tools.rv core/system/aws_lc_build.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

build/pki_names.rs: core/net/pki_names.rv core/url/url_address.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

build/pki_pem.rs: core/net/pki_pem.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $<)

build/integer_digits.rs: core/json/integer_digits.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $<)

build/matching_bytes.rs: core/bytes/byte_search.rv core/bytes/matching_bytes.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

build/float_digits.rs: core/text/decimal_parse.rv core/text/decimal_shortest.rv core/csv/csv_float.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

build/buffer_window.rs: core/bytes/buffer_window.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

build/async_entry.rs: core/runtime/async_entry.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

build/identifier_ranges.rs: core/unicode/identifier_ranges.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

build/macro_tokens.rs: core/runtime/macro_tokens.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

build/pin_fields.rs: core/runtime/pin_fields.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

build/record_signatures.rs: core/runtime/record_signatures.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

build/record_limits.rs: core/runtime/record_limits.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

build/record_derive.rs: core/runtime/record_derive.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

build/input_cursor.rs: core/bytes/input_cursor.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $<)

build/aws_lc_errors.rs: core/system/aws_lc_errors.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

build/git_build.rs: core/system/native_tools.rv core/git/git_build.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

build/sqlite_build.rs: core/system/native_tools.rv core/database/sqlite_build.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

build/sqlite3.c: tools/sqlite_source.py tools/vendor_sdk.py stdlib/sqlite_driver/sqlite3.c.xz
	python3 tools/sqlite_source.py

build/sqlite_policy.rs: core/database/sqlite_policy.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $<)

build/zip_writer.rs: $(ZIP_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $(ZIP_SOURCES))

LIBRARY_ARCHIVE_SOURCES := $(ZIP_SOURCES) core/hash/digest_blocks.rv core/hash/sha256.rv core/hash/sha256_api.rv \
    core/compression/library_archive.rv
build/import_manifest.rs: $(IMPORT_DOCUMENTS) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $(IMPORT_DOCUMENTS))

build/library_archive.rs: $(LIBRARY_ARCHIVE_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $(LIBRARY_ARCHIVE_SOURCES))

COMPRESSION_SOURCES := core/compression/checksum.rv core/compression/deflate.rv core/compression/inflate.rv core/compression/gzip_write.rv \
    core/compression/gzip_read.rv core/compression/lzma2.rv core/compression/xz.rv core/compression/xz_write.rv
build/compression.rs: $(COMPRESSION_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --slices $(COMPRESSION_SOURCES))

GIT_BYTES := core/bytes/utf8_decode.rv core/git/git_wildmatch.rv core/git/git_text.rv core/git/git_varint.rv core/git/git_sort.rv core/git/git_queue.rv core/git/git_zstream.rv core/git/git_delta.rv core/git/git_delta_write.rv core/git/git_runs.rv core/git/git_vector.rv core/git/git_lines.rv core/git/git_filters.rv core/git/git_oid.rv core/git/git_buffers.rv core/git/git_strings.rv core/git/git_codecs.rv core/git/git_escape.rv core/git/git_trailers.rv core/time/civil_calendar.rv core/git/git_date_words.rv core/git/git_date_parse.rv core/git/git_signatures.rv core/git/git_settings.rv core/git/git_config_events.rv core/git/git_refspec.rv core/git/git_mailmap.rv core/git/git_pool.rv core/git/git_allocation.rv core/git/git_runtime.rv core/git/git_index_map.rv core/git/git_options.rv core/git/git_values.rv core/git/git_backend.rv core/git/git_divergence.rv core/git/git_utility.rv core/git/git_reflog.rv core/git/git_refdb.rv core/git/git_fetchhead.rv
build/git_bytes.rs: $(GIT_BYTES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(GIT_BYTES))

build/git_http.rs: core/git/git_http.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --slices $<)

GIT_ZLIB := core/compression/checksum.rv core/compression/deflate.rv core/compression/inflate.rv \
    core/compression/zlib_read.rv core/compression/zlib_write.rv

build/git_zlib.rs: $(GIT_ZLIB) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --slices $(GIT_ZLIB))

ZSTD_SOURCES := core/compression/zstd_tables.rv core/compression/zstd_write.rv core/compression/zstd_bits.rv \
    core/compression/zstd_literals.rv core/compression/zstd_read.rv core/compression/zstd_checksum.rv \
    core/compression/zstd_frame.rv core/compression/zstd_pages.rv
IO_WRITE_SOURCES := core/io/io_write.rv core/io/io_send.rv
BLOCK_IO_SOURCES := $(PREFIX_SOURCE) core/io/io_send.rv
build/block_io.rs: $(BLOCK_IO_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $(BLOCK_IO_SOURCES))

build/zstandard.rs: $(ZSTD_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --slices $(ZSTD_SOURCES))

build/snappy.rs: core/compression/snappy.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --slices $<)

build/checksum.rs: core/compression/checksum.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --slices $<)

HASH_VALUES := core/hash/hash.rv core/hash/blake3.rv core/hash/blake3_compress.rv core/hash/blake3_files.rv core/hash/hash_files.rv
HASH_SOURCES := $(HASH_VALUES) core/hash/hash_equal.rv
build/hash.rs: $(HASH_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(HASH_SOURCES))

COLOR_SOURCES := core/color/color.rv core/color/color_spaces.rv core/color/color_gradient.rv core/color/color_distance.rv \
    core/color/color_names.rv core/color/color_terminal.rv core/color/color_parse.rv core/color/color_format.rv \
    core/random/random_draw.rv core/color/color_palette.rv
build/color.rs: $(COLOR_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $(COLOR_SOURCES))

UNICODE_SOURCES := core/bytes/utf8_decode.rv core/unicode/unicode_properties.rv core/unicode/unicode_grapheme.rv \
    core/unicode/unicode_words.rv core/unicode/unicode_sentences.rv core/unicode/unicode_views.rv \
    core/unicode/unicode_width.rv core/unicode/unicode_columns.rv core/unicode/unicode_normalize.rv
UNICODE_TABLES := core/unicode/unicode_graphemes.bin core/unicode/unicode_words.bin core/unicode/unicode_widths.bin \
    core/unicode/unicode_forms.bin core/unicode/unicode_mappings.bin
build/unicode_text.rs: $(UNICODE_SOURCES) $(UNICODE_TABLES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --export-runtime $(UNICODE_SOURCES))

URL_SOURCES := core/unicode/unicode_properties.rv core/url/url_address.rv core/url/url_parts.rv \
    core/url/url_number.rv core/url/url_punycode.rv core/url/url_idna.rv core/url/url_host.rv core/url/url_path.rv \
    core/url/url_value.rv core/url/url_transport.rv core/url/url_scope.rv
build/url_scope.rs: $(URL_SOURCES) core/url/url_idna.bin core/url/url_mappings.bin build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::unicode::shared::rustv $(URL_SOURCES))

# Standalone page packages and shared short-I/O adapters are native RustV.
build/git_stream.rs: stdlib/git_driver/stream.rv
build/snap.rs: stdlib/snap/lib.rv
build/snap_raw.rs: stdlib/snap/raw.rv
build/zstd.rs: stdlib/zstd/lib.rv
build/zstd_stream.rs: stdlib/zstd/stream.rv
build/zstd_blocks.rs: stdlib/zstd/block_io.rv
build/zstd_bulk.rs: stdlib/zstd/bulk.rv
build/io_input_blocks.rs: stdlib/modules/io/input_blocks.rv
build/io_output_blocks.rs: stdlib/modules/io/output_blocks.rv
CODEC_ADAPTERS := build/git_stream.rs build/snap.rs build/snap_raw.rs build/zstd.rs build/zstd_stream.rs build/zstd_blocks.rs \
    build/zstd_bulk.rs build/io_input_blocks.rs build/io_output_blocks.rs

# Native RustV implements comparison, sockets, TLS and HTTP. Lowering writes
# to stdout, so use the same staging and change detection as emit-module.
build/task_signal.rs: stdlib/modules/task/task_signal.rv
build/task_set.rs: stdlib/modules/task/task_set.rv
build/task_buffer.rs: stdlib/modules/task/task_buffer.rv
build/task_gate.rs: stdlib/modules/task/task_gate.rv
build/task_channels.rs: stdlib/modules/task/task_channels.rv
build/task_jobs.rs: stdlib/modules/task/task_jobs.rv
build/task_pool.rs: stdlib/modules/task/task_pool.rv
build/task_cache.rs: stdlib/modules/task/task_cache.rv
build/task_worker.rs: stdlib/modules/task/task_worker.rv
build/task_clock.rs: stdlib/modules/task/task_clock.rv
build/task_blocking.rs: stdlib/modules/task/task_blocking.rv
build/task_timers.rs: stdlib/modules/task/task_timers.rv
build/task_session.rs: stdlib/modules/task/task_session.rv
build/task_replay.rs: stdlib/modules/task/task_replay.rv
build/test_host.rs: stdlib/modules/test/adapter.rv
build/task_budget.rs: stdlib/modules/task/task_budget.rv
build/task_children.rs: stdlib/modules/task/task_children.rv
build/task_serial.rs: stdlib/modules/task/task_serial.rv
build/task_error.rs: stdlib/modules/task/task_error.rv
# Package entry points are separate from similarly named core kernels.
RUSTV_PACKAGES := $(notdir $(patsubst %/lib.rv,%,$(sort $(wildcard stdlib/packages/*/lib.rv))))
PACKAGE_ADAPTERS := $(addprefix build/pkg_,$(addsuffix .rs,$(RUSTV_PACKAGES)))
PACKAGE_TESTS := $(patsubst tests/programs/packages/%.rv,build/pkg_%.rs,$(sort \
    $(wildcard tests/programs/packages/*_tests.rv)))
$(PACKAGE_ADAPTERS): build/pkg_%.rs: stdlib/packages/%/lib.rv
$(PACKAGE_TESTS): build/pkg_%_tests.rs: tests/programs/packages/%_tests.rv
build/entry_stamp.rs: stdlib/packages/file_metadata/stamp.rv
build/read_prefix.rs: stdlib/modules/io/read_prefix.rv
build/sqlite_binding.rs: stdlib/packages/sqlite/binding.rv
build/rustv_git.rs: stdlib/git_driver/lib.rv
build/git_vector.rs: stdlib/git_driver/vector.rv
build/git_lines.rs: stdlib/git_driver/lines.rv
build/git_filters.rs: stdlib/git_driver/filters.rv
build/git_oid.rs: stdlib/git_driver/oid.rv
build/git_buffers.rs: stdlib/git_driver/buffers.rv
build/git_strings.rs: stdlib/git_driver/strings.rv
build/git_calendar.rs: stdlib/git_driver/calendar.rv
build/git_signatures.rs: stdlib/git_driver/signatures.rv
build/git_refspec.rs: stdlib/git_driver/refspec.rv
build/git_mailmap.rs: stdlib/git_driver/mailmap.rv
build/git_pool.rs: stdlib/git_driver/pool.rv
build/git_allocation.rs: stdlib/git_driver/allocation.rv
build/git_lifetime.rs: stdlib/git_driver/lifetime.rv
build/git_index_map.rs: stdlib/git_driver/index_map.rv
build/git_options.rs: stdlib/git_driver/options.rv
build/git_values.rs: stdlib/git_driver/values.rv
build/git_backend.rs: stdlib/git_driver/backend.rv
build/git_divergence.rs: stdlib/git_driver/divergence.rv
build/git_utility.rs: stdlib/git_driver/utility.rv
build/git_reflog.rs: stdlib/git_driver/reflog.rv
build/git_refdb.rs: stdlib/git_driver/refdb.rv
build/git_fetchhead.rs: stdlib/git_driver/fetchhead.rv
build/rustv_git_build.rs: tools/git_build.rv
PACKAGE_ADAPTERS += build/rustv_git.rs build/git_vector.rs build/git_lines.rs build/git_filters.rs build/git_oid.rs build/git_buffers.rs build/git_strings.rs build/git_calendar.rs build/git_signatures.rs build/git_refspec.rs build/git_mailmap.rs build/git_pool.rs build/git_allocation.rs build/git_lifetime.rs build/git_index_map.rs build/git_options.rs build/git_values.rs build/git_backend.rs build/git_divergence.rs build/git_utility.rs build/git_reflog.rs build/git_refdb.rs build/git_fetchhead.rs build/rustv_git_build.rs
build/rustv_sqlite.rs: stdlib/sqlite_driver/lib.rv
build/sqlite_system.rs: stdlib/sqlite_driver/system.rv
build/rustv_sqlite_build.rs: tools/sqlite_build.rv
build/rustls-pki-types.rs: stdlib/pki_types/lib.rv
build/pki_server.rs: stdlib/pki_types/server.rv
build/pki_bundle.rs: stdlib/pki_types/bundle.rv
build/pki_alg_id.rs: stdlib/pki_types/alg_id.rv
build/pki_containers.rs: stdlib/pki_types/containers.rv
PACKAGE_ADAPTERS += build/rustls-pki-types.rs build/pki_server.rs build/pki_bundle.rs build/pki_alg_id.rs build/pki_containers.rs
build/zeroize.rs: stdlib/secret_memory/lib.rv
PACKAGE_ADAPTERS += build/zeroize.rs
build/subtle.rs: stdlib/tls_compare/lib.rv
PACKAGE_ADAPTERS += build/subtle.rs
build/once_cell.rs: stdlib/once_value/lib.rv
PACKAGE_ADAPTERS += build/once_cell.rs
build/itoa.rs: stdlib/integer_text/lib.rv
PACKAGE_ADAPTERS += build/itoa.rs
build/memchr.rs: stdlib/byte_matches/lib.rv
PACKAGE_ADAPTERS += build/memchr.rs
build/zmij.rs: stdlib/float_text/lib.rv
PACKAGE_ADAPTERS += build/zmij.rs
build/serde_json.rs: stdlib/json_host/lib.rv
JSON_HOST_PARTS := error raw number value index macros de
JSON_HOST_ADAPTERS := $(addprefix build/json_host_,$(addsuffix .rs,$(JSON_HOST_PARTS)))
$(JSON_HOST_ADAPTERS): build/%.rs: stdlib/json_host/%.rv
PACKAGE_ADAPTERS += build/serde_json.rs $(JSON_HOST_ADAPTERS)
build/pkg_bytes.rs: stdlib/async_bytes/lib.rv
PACKAGE_ADAPTERS += build/pkg_bytes.rs
build/tokio.rs: stdlib/shared_runtime/lib.rv
SHARED_RUNTIME := shared_engine shared_runtime shared_task shared_budget shared_time shared_sync shared_io shared_fs shared_select
SHARED_ADAPTERS := $(addprefix build/,$(addsuffix .rs,$(SHARED_RUNTIME)))
$(SHARED_ADAPTERS): build/%.rs: stdlib/shared_runtime/%.rv
PACKAGE_ADAPTERS += build/tokio.rs $(SHARED_ADAPTERS)
build/tokio-macros.rs: stdlib/async_macros/lib.rv
PACKAGE_ADAPTERS += build/tokio-macros.rs
build/unicode-ident.rs: stdlib/identifier/lib.rv
PACKAGE_ADAPTERS += build/unicode-ident.rs
build/pin-project-lite.rs: stdlib/pin_projections/lib.rv
PACKAGE_ADAPTERS += build/pin-project-lite.rs
build/serde_core.rs: stdlib/record_traits/lib.rv
build/serde_core_build.rs: tools/record_build.rv
RECORD_TRAITS := record_ser record_de record_inputs record_read_values record_write_values
RECORD_ADAPTERS := $(addprefix build/,$(addsuffix .rs,$(RECORD_TRAITS)))
$(RECORD_ADAPTERS): build/%.rs: stdlib/record_traits/%.rv
PACKAGE_ADAPTERS += build/serde_core.rs build/serde_core_build.rs $(RECORD_ADAPTERS)
build/serde.rs: stdlib/record_api/lib.rv
PACKAGE_ADAPTERS += build/serde.rs
build/serde_derive.rs: stdlib/record_macros/lib.rv
PACKAGE_ADAPTERS += build/serde_derive.rs
build/untrusted.rs: stdlib/byte_input/lib.rv
PACKAGE_ADAPTERS += build/untrusted.rs
build/rustv_tls.rs: stdlib/tls_sessions/lib.rv
SESSION_ADAPTERS := $(patsubst stdlib/tls_sessions/%.rv,build/%.rs,$(wildcard stdlib/tls_sessions/session_*.rv))
$(SESSION_ADAPTERS): build/%.rs: stdlib/tls_sessions/%.rv
PACKAGE_ADAPTERS += build/rustv_tls.rs $(SESSION_ADAPTERS)
build/rustls-webpki.rs: stdlib/certificate_checks/lib.rv
CERT_ADAPTERS := $(patsubst stdlib/certificate_checks/%.rv,build/%.rs,$(wildcard stdlib/certificate_checks/certificate_*.rv))
$(CERT_ADAPTERS): build/%.rs: stdlib/certificate_checks/%.rv
PACKAGE_ADAPTERS += build/rustls-webpki.rs $(CERT_ADAPTERS)
build/aws-lc-rs.rs: stdlib/tls_provider/lib.rv
TLS_PROVIDER := $(patsubst stdlib/tls_provider/%.rv,build/%.rs,$(wildcard stdlib/tls_provider/provider_*.rv))
$(TLS_PROVIDER): build/%.rs: stdlib/tls_provider/%.rv
PACKAGE_ADAPTERS += build/aws-lc-rs.rs $(TLS_PROVIDER)
build/aws-lc-sys.rs: stdlib/aws_lc_driver/lib.rv
build/aws-lc-sys_build.rs: tools/aws_lc_build.rv
PACKAGE_ADAPTERS += build/aws-lc-sys.rs build/aws-lc-sys_build.rs
build/native_archive.rs: tools/native_archive.rv
build/rustv_host_url.rs: stdlib/host_url/lib.rv
PACKAGE_ADAPTERS += build/entry_stamp.rs build/read_prefix.rs build/sqlite_binding.rs build/rustv_sqlite.rs build/sqlite_system.rs build/rustv_sqlite_build.rs build/rustv_host_url.rs build/native_archive.rs
build/host_metrics_linux.rs: stdlib/packages/host_metrics/linux.rv
build/host_metrics_macos.rs: stdlib/packages/host_metrics/macos.rv
build/host_metrics_observed.rs: stdlib/packages/host_metrics/observed.rv
build/host_metrics_unsupported.rs: stdlib/packages/host_metrics/unsupported.rv
build/host_metrics_windows.rs: stdlib/packages/host_metrics/windows.rv
build/pressure_metrics_linux.rs: stdlib/packages/pressure_metrics/linux.rv
build/pressure_metrics_scope.rs: stdlib/packages/pressure_metrics/scope/directory.rv
build/sample_text.rs: stdlib/modules/io/sample_text.rv
build/volume_metrics_linux.rs: stdlib/packages/volume_metrics/linux.rv
build/volume_metrics_macos.rs: stdlib/packages/volume_metrics/macos.rv
build/volume_metrics_windows.rs: stdlib/packages/volume_metrics/windows.rv
build/windows_metrics_sample.rs: stdlib/packages/windows_metrics/sample/counters.rv
build/windows_metrics_windows.rs: stdlib/packages/windows_metrics/windows.rv
PACKAGE_ADAPTERS += build/host_metrics_linux.rs build/host_metrics_macos.rs build/host_metrics_observed.rs \
    build/host_metrics_unsupported.rs build/host_metrics_windows.rs build/pressure_metrics_linux.rs \
    build/pressure_metrics_scope.rs build/sample_text.rs build/volume_metrics_linux.rs \
    build/volume_metrics_macos.rs build/volume_metrics_windows.rs build/windows_metrics_sample.rs \
    build/windows_metrics_windows.rs
SDK_INPUTS += bootstrap/native_package.rs

# Native Cargo roots have the package name. Sibling platform drivers
# resolve beside that root in each build's own generated directory.
build/rustv_audio.rs: stdlib/audio/lib.rv
build/rustv_audio_device.rs: stdlib/audio_device/lib.rv
PCM_DRIVERS := build/pcm_alsa.rs build/pcm_audio_queue.rs build/pcm_wave_out.rs build/pcm_unavailable.rs
$(PCM_DRIVERS): build/pcm_%.rs: stdlib/audio_device/%.rv
build/storage_host.rs: stdlib/modules/storage/adapter.rv
build/shared_modules.rs: stdlib/modules/shared_modules.rv
NATIVE_ADAPTERS := $(CODEC_ADAPTERS) build/shared_modules.rs build/hash_compare.rs build/task_buffer.rs build/task_blocking.rs build/task_timers.rs build/task_budget.rs build/task_children.rs build/task_serial.rs build/task_clock.rs build/task_worker.rs build/task_gate.rs build/task_cache.rs build/task_pool.rs build/task_jobs.rs build/task_channels.rs build/task_error.rs build/task_set.rs build/task_signal.rs build/socket_ready.rs build/pipe_jobs.rs build/net_host.rs build/socket_io.rs build/tcp_stream.rs build/tls_client.rs build/tls_identity.rs \
    build/http_listener.rs build/http_server.rs
build/http_listener.rs build/http_server.rs: build/%.rs: stdlib/modules/http/%.rv
build/hash_compare.rs: stdlib/modules/hash/hash_compare.rv
build/socket_ready.rs: stdlib/modules/platform/socket_ready.rv
NATIVE_ADAPTERS += build/task_session.rs build/task_replay.rs build/test_host.rs
NATIVE_ADAPTERS += build/windows_private.rs build/windows_security.rs
build/windows_private.rs build/windows_security.rs: build/%.rs: stdlib/modules/platform/%.rv
NATIVE_ADAPTERS += build/unix_process.rs build/unix_poll.rs build/unix_host.rs build/windows_poll.rs
build/unix_process.rs build/unix_poll.rs build/unix_host.rs build/windows_poll.rs: build/%.rs: stdlib/modules/platform/%.rv
build/pipe_jobs.rs: stdlib/modules/platform/pipe_jobs.rv
build/net_host.rs build/socket_io.rs build/tcp_stream.rs build/tls_client.rs build/tls_identity.rs: build/%.rs: stdlib/modules/net/%.rv
# Nested host adapters retain the same output names on all SDK targets.
# The file list is also read by tools/sdk_packages.py for portable kits.
MODULE_LIST := stdlib/modules/bindings.list
MODULE_INPUTS := $(addprefix stdlib/modules/,$(file <$(MODULE_LIST)))
MODULE_HOSTS := $(addprefix host_,$(basename $(notdir $(MODULE_INPUTS))))
MODULE_BINDINGS := $(addprefix build/,$(addsuffix .rs,$(MODULE_HOSTS)))
$(foreach src,$(MODULE_INPUTS),$(eval build/host_$(notdir $(basename $(src))).rs: $(src) $(MODULE_LIST)))
MODULE_FIXTURES := $(sort $(wildcard tests/programs/runtime/adapters/*.rv tests/programs/runtime/tasks/*.rv) \
    tests/programs/runtime/modules/tcp_stream.rv tests/programs/runtime/modules/socket_io.rv)
MODULE_TESTS := $(addprefix build/host_,$(addsuffix .rs,$(basename $(notdir $(MODULE_FIXTURES)))))
$(foreach src,$(MODULE_FIXTURES),$(eval build/host_$(notdir $(basename $(src))).rs: $(src)))
build/rustv_sys.rs: native/system/sys.rv
$(filter-out build/rustv_sys.rs,$(SYSTEM_BINDINGS)): build/rustv_sys_%.rs: native/system/%.rv
NATIVE_ADAPTERS += $(SYSTEM_BINDINGS)

# All targets load the same RustV runtime modules. Keep test bodies out
# of the standalone library prerequisites.
RUNTIME_INPUTS := $(sort $(wildcard stdlib/runtime/*.rv stdlib/prelude/*.rv))
RUNTIME_BINDINGS := build/rustv_std.rs $(addprefix build/runtime_,$(addsuffix .rs,$(basename $(notdir $(RUNTIME_INPUTS)))))
EXECUTOR_FIXTURES := tests/programs/runtime/executor
RUNTIME_TESTS := $(patsubst $(EXECUTOR_FIXTURES)/%.rv,build/runtime_test_%.rs,$(wildcard $(EXECUTOR_FIXTURES)/*.rv))
$(foreach src,$(RUNTIME_INPUTS),$(eval build/runtime_$(notdir $(basename $(src))).rs: $(src)))
$(RUNTIME_TESTS): build/runtime_test_%.rs: $(EXECUTOR_FIXTURES)/%.rv
build/runtime_contract_probes.rs: tests/contracts/runtime_probes.rv
build/rustv_std.rs: stdlib/lib.rv
build/rustv_sdk.rs: stdlib/sdk.rv
build/zip_members.rs: stdlib/packages/zip_writer/member.rv
NATIVE_ADAPTERS += $(RUNTIME_BINDINGS) $(RUNTIME_TESTS) build/runtime_contract_probes.rs build/rustv_sdk.rs build/zip_members.rs
build/http_component.rs: stdlib/http_component.rv
build/android_frame.rs: stdlib/android/frame.rv
build/android_trust.rs: stdlib/android/trust.rv
NATIVE_ADAPTERS += build/android_frame.rs build/android_trust.rs
build/rustv_modules.rs: stdlib/modules/lib.rv
build/standalone.rs: stdlib/modules/standalone.rv
build/rustv_modules_test_portable.rs: tests/programs/runtime/modules/portable.rv
NATIVE_ADAPTERS += $(MODULE_BINDINGS) $(MODULE_TESTS) build/http_component.rs build/rustv_modules.rs build/rustv_modules_test_portable.rs build/standalone.rs

# Native, standalone and browser programs share the value adapters.
VALUE_HOSTS := bounds_host error_host host_sha256_stream byte_host byte_pairs byte_search_host byte_storage byte_segments text_values text_storage \
    text_segments iter_host seq_host streams_host iter_types seq_types streams_types text_types stats_types \
    random_adapter seeded_host random_stream_host regex_text regex_replace
VALUE_BINDINGS := $(addprefix build/,$(addsuffix .rs,$(VALUE_HOSTS)))
NATIVE_ADAPTERS += $(VALUE_BINDINGS)
build/host_sha256_stream.rs: stdlib/modules/hash/sha256_stream.rv
build/bounds_host.rs: stdlib/modules/math/bounds.rv
build/error_host.rs: stdlib/modules/error/error_host.rv
build/byte_host.rs: stdlib/modules/bytes/adapter.rv
build/byte_pairs.rs: stdlib/modules/bytes/byte_pairs.rv
build/byte_search_host.rs: stdlib/modules/bytes/byte_search.rv
build/byte_storage.rs: stdlib/modules/bytes/byte_storage.rv
build/byte_segments.rs: stdlib/modules/bytes/byte_segments.rv
build/text_values.rs: stdlib/modules/text/values.rv
build/text_storage.rs: stdlib/modules/text/text_storage.rv
build/text_segments.rs: stdlib/modules/text/text_segments.rv
build/iter_host.rs: stdlib/modules/types/iter.rv
build/seq_host.rs: stdlib/modules/types/seq.rv
build/streams_host.rs: stdlib/modules/types/streams.rv
build/iter_types.rs: stdlib/modules/types/iter_types.rv
build/seq_types.rs: stdlib/modules/types/seq_types.rv
build/streams_types.rs: stdlib/modules/types/streams_types.rv
build/text_types.rs: stdlib/modules/types/text_types.rv
build/stats_types.rs: stdlib/modules/types/stats_types.rv
build/random_adapter.rs: stdlib/modules/random/adapter.rv
build/seeded_host.rs: stdlib/modules/random/seeded.rv
build/random_stream_host.rs: stdlib/modules/random/random_stream.rv
build/regex_text.rs: stdlib/modules/regex/regex_text.rv
build/regex_replace.rs: stdlib/modules/regex/replace.rv

build/csv_format_host.rs: stdlib/modules/csv/format.rv
build/csv_stream_host.rs: stdlib/modules/csv/stream.rv
JSON_BINDINGS := adapter api events input model output record_binding \
    record_collections record_field record_pages record_values replay serde tree typed value
JSON_ADAPTERS := $(addprefix build/json_,$(addsuffix .rs,$(JSON_BINDINGS)))
$(JSON_ADAPTERS): build/json_%.rs: stdlib/modules/json/%.rv
NATIVE_ADAPTERS += $(JSON_ADAPTERS)
build/json_source_host.rs: stdlib/modules/json/source.rv
build/record_nodes_host.rs: stdlib/modules/json/nodes.rv
build/toml_values.rs: stdlib/modules/toml/values.rv
build/json_snapshot_host.rs: stdlib/modules/json/snapshot.rv
build/json_pages_host.rs: stdlib/modules/json/pages.rv
build/json_stream_host.rs: stdlib/modules/json/stream.rv
NATIVE_ADAPTERS += build/csv_format_host.rs build/csv_stream_host.rs build/json_source_host.rs build/record_nodes_host.rs \
    build/toml_values.rs build/json_snapshot_host.rs build/json_pages_host.rs build/json_stream_host.rs
build/terminal_session.rs: native/terminal/session.rv
build/terminal_unix.rs: native/terminal/unix.rv
build/terminal_windows.rs: native/terminal/windows.rv
NATIVE_ADAPTERS += build/terminal_session.rs build/terminal_unix.rs build/terminal_windows.rs

build/docopt_host.rs: stdlib/modules/docopt/adapter.rv
build/stats_host.rs: stdlib/modules/stats/adapter.rv
build/stats_population.rs: stdlib/modules/stats/population.rv
build/series_host.rs: stdlib/modules/stats/series.rv
build/table_host.rs: stdlib/modules/stats/table.rv
build/unicode_host.rs: stdlib/modules/unicode/adapter.rv
build/wav_host.rs: stdlib/modules/wav/adapter.rv
build/archive_host.rs: stdlib/modules/archive/adapter.rv
build/xml_host.rs: stdlib/modules/xml/adapter.rv
NATIVE_ADAPTERS += build/docopt_host.rs build/stats_host.rs build/stats_population.rs build/series_host.rs \
    build/table_host.rs build/unicode_host.rs build/wav_host.rs build/archive_host.rs build/xml_host.rs
# Shared between native programs, compiled games and the Playground.
SDL_ADAPTERS := $(patsubst stdlib/modules/sdl/%.rv,build/sdl_host_%.rs,$(sort $(wildcard stdlib/modules/sdl/*.rv)))
$(SDL_ADAPTERS): build/sdl_host_%.rs: stdlib/modules/sdl/%.rv
build/rustv_parquet.rs: stdlib/parquet/lib.rv
build/parquet_browser.rs: stdlib/parquet/browser.rv
build/parquet_writer.rs: stdlib/parquet/writer.rv
build/parquet_storage_adapter.rs: stdlib/parquet/storage.rv
NATIVE_ADAPTERS += build/rustv_parquet.rs build/parquet_browser.rs build/parquet_writer.rs build/parquet_storage_adapter.rs
build/command_modules.rs: stdlib/modules/command_modules.rv
build/env_host.rs: stdlib/modules/env/adapter.rv
build/syntax_host.rs: stdlib/modules/syntax/adapter.rv
build/url_host.rs: stdlib/modules/url/adapter.rv
NATIVE_ADAPTERS += build/command_modules.rs build/env_host.rs build/syntax_host.rs build/url_host.rs
build/color_host.rs: stdlib/modules/color/adapter.rv
build/compression_host.rs: stdlib/modules/compression/adapter.rv
build/gzip_memory.rs: stdlib/modules/compression/gzip_memory.rv
build/codec_buffers.rs: core/compression/codec_buffers.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $<)
build/compression_api.rs: core/compression/compression.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-module $<)
build/raster_host.rs: stdlib/modules/raster/adapter.rv
build/raster_filters.rs: stdlib/modules/raster/filters.rv
build/qr_host.rs: stdlib/modules/qr/adapter.rv
IMAGE_ADAPTERS := build/color_host.rs build/qr_host.rs build/raster_host.rs build/raster_filters.rs
NATIVE_ADAPTERS += build/storage_host.rs
NATIVE_ADAPTERS += $(SDL_ADAPTERS) $(IMAGE_ADAPTERS) build/rustv_audio.rs build/rustv_audio_device.rs $(PCM_DRIVERS)
# The command SDK and older SQLite kits use the same temporary entry policy.
TEMP_HOST := build/rustv_temp.rs $(addprefix build/rustv_temp_,$(addsuffix .rs,anonymous identity named unix publish entropy getentropy))
TEMP_TESTS := build/rustv_temp_tests.rs build/rustv_temp_test_entropy.rs
build/rustv_temp_publish.rs: native/system/publish.rv
build/rustv_temp.rs: stdlib/temporary/lib.rv
build/rustv_temp_anonymous.rs build/rustv_temp_identity.rs build/rustv_temp_named.rs \
    build/rustv_temp_unix.rs: build/rustv_temp_%.rs: stdlib/temporary/%.rv
build/rustv_temp_entropy.rs build/rustv_temp_getentropy.rs: build/rustv_temp_%.rs: stdlib/modules/random/%.rv
build/rustv_temp_tests.rs: tests/programs/temporary/handles.rv
build/rustv_temp_test_entropy.rs: tests/programs/temporary/entropy.rv
NATIVE_ADAPTERS += $(TEMP_HOST) $(TEMP_TESTS)
.PHONY: temporary-sources
temporary-sources: build/file_identity.rs $(TEMP_HOST) $(TEMP_TESTS)

build/socket_pair_tests.rs: tests/programs/runtime/socket_pair_tests.rv
NATIVE_ADAPTERS += $(PACKAGE_ADAPTERS) $(PACKAGE_TESTS) build/socket_pair_tests.rs
NATIVE_ADAPTERS += build/compression_host.rs build/gzip_memory.rs
$(NATIVE_ADAPTERS): build/rustv-native $(GENERATOR_RULES)
	$(call emit_source,build/rustv-native $(filter %.rv,$^),,,stdout)

TLS_SESSION := $(sort $(wildcard core/net/session_*.rv))
build/tls_session.rs: $(TLS_SESSION) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(TLS_SESSION))

CERT_POLICY := core/time/civil_calendar.rv $(sort $(wildcard core/net/cert_*.rv))
build/cert_policy.rs: $(CERT_POLICY) core/net/distrusted_spki.bin build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(CERT_POLICY))

TLS_MATERIAL := core/net/tls_material.rv core/net/hpke_schedule.rv core/net/tls_groups.rv core/net/tls_frames.rv core/net/tls_keys.rv
build/tls_material.rs: $(TLS_MATERIAL) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

TLS_IO_SOURCES := core/net/tls_io.rv core/net/web_roots.rv core/net/trust_paths.rv
build/tls_io.rs: $(TLS_IO_SOURCES) core/net/web_roots.bin build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(TLS_IO_SOURCES))

WEBSOCKET_SOURCES := core/hash/digest_blocks.rv core/hash/sha1.rv core/net/websocket_upgrade.rv \
    core/net/websocket_frame.rv
build/websocket.rs: $(WEBSOCKET_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $(WEBSOCKET_SOURCES))

build/texture_pixels.rs: core/runtime/texture_channels.rv core/runtime/texture_ppm.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

TEXTURE_PNG := core/compression/deflate.rv core/compression/inflate.rv core/raster/raster_binary.rv \
    core/raster/raster_png_blocks.rv core/runtime/texture_png.rv core/runtime/texture_write.rv
build/texture_png.rs: $(TEXTURE_PNG) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(TEXTURE_PNG))

RUNTIME_DOCUMENTS := compiler/driver_json.rv core/runtime/task_snapshot.rv core/runtime/glb_file.rv core/runtime/glb_mesh.rv core/runtime/glb_vertex.rv
build/runtime_documents.rs: $(RUNTIME_DOCUMENTS) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(RUNTIME_DOCUMENTS))

build/blocking_jobs.rs: core/runtime/blocking_jobs.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $<)

SHARED_POLICIES := shared_dispatch shared_signals shared_stream
SHARED_KERNELS := $(addprefix build/,$(addsuffix .rs,$(SHARED_POLICIES)))
$(SHARED_KERNELS): build/%.rs: core/runtime/%.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(filter %.rv,$^))

build/ready_tasks.rs: core/runtime/ready_tasks.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $<)

build/timer_queue.rs: core/runtime/timer_queue.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $<)

build/clock_session.rs: core/runtime/clock_session.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $<)

build/child_jobs.rs: core/runtime/child_jobs.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-module $<)

TASK_STATE := core/runtime/task_state.rv core/runtime/task_schedule.rv core/runtime/task_queue.rv
build/task_state.rs: $(TASK_STATE) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(TASK_STATE))

build/stats_series.rs: core/stats/stats_series.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::unicode::shared::rustv $<)

build/fs_read.rs: core/fs/fs_read.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::fs_read $<)

build/io_read.rs: $(IO_READ_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::io::read $(IO_READ_SOURCES))

build/io_write.rs: $(IO_WRITE_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::io::publish $(IO_WRITE_SOURCES))

build/io_frame.rs: core/io/io_frame.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::native_core::rustv $<)

build/error.rs: core/error/error.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::error $<)

JSON_SCAN_SOURCES := core/bytes/utf8_decode.rv core/json/json_string.rv core/json/json_path.rv \
    core/json/json_scan.rv core/json/json_raw.rv core/json/json_pages.rv core/json/json_stream.rv core/storage/storage.rv \
    core/runtime/storage_list.rv core/json/json_value.rv core/text/decimal_parse.rv core/json/json_numbers.rv \
    core/json/json_parse.rv core/json/json_typed.rv core/json/json_access.rv core/json/json_compact.rv \
    core/json/json_binding.rv core/json/json_groups.rv \
    core/desktop/desktop_messages.rv core/runtime/vault_json.rv core/runtime/service_json.rv \
    core/runtime/replay_input.rv core/runtime/replay_schema.rv core/runtime/replay_checks.rv \
    core/runtime/replay_output.rv core/runtime/replay_ticks.rv core/runtime/storage_output.rv core/runtime/worker_messages.rv
# The native JSON host shares the scanner without SDK storage or application services.
JSON_HOST_SOURCES := $(filter core/bytes/% core/json/% core/text/%,$(JSON_SCAN_SOURCES))
build/json_host_scan.rs: $(JSON_HOST_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(JSON_HOST_SOURCES))

build/json_scan.rs: $(JSON_SCAN_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::native_core::rustv $(JSON_SCAN_SOURCES))

REGEX_TEMPLATE_SOURCES := core/bytes/byte_search.rv core/bytes/utf8_decode.rv core/regex/regex_template.rv \
    core/regex/regex_unicode.rv core/regex/regex_ranges.rv core/regex/regex_escape.rv core/regex/regex_class.rv \
    core/regex/regex_groups.rv core/regex/regex_parse.rv core/regex/regex_program.rv core/regex/regex_assert.rv \
    core/regex/regex_search.rv core/regex/regex_filter.rv core/regex/regex_runs.rv core/regex/regex_git.rv core/regex/regex_api.rv \
    core/regex/regex_rewrite.rv
build/regex_template.rs: $(REGEX_TEMPLATE_SOURCES) core/regex/unicode_regex.bin build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(REGEX_TEMPLATE_SOURCES))

CSV_SOURCES := core/csv/csv.rv core/csv/csv_columns.rv core/bytes/byte_integer.rv core/csv/csv_cursor.rv core/text/decimal_parse.rv \
    core/text/decimal_shortest.rv core/csv/csv_float.rv core/csv/csv_input.rv core/csv/csv_output.rv
build/csv.rs: $(CSV_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(CSV_SOURCES))

RASTER_SOURCES := core/raster/raster.rv core/raster/raster_resize.rv core/raster/raster_format.rv core/raster/raster_qoi.rv \
    core/raster/raster_binary.rv core/raster/raster_photo_blocks.rv core/raster/raster_photo.rv \
    core/raster/raster_png_blocks.rv core/raster/raster_png.rv core/raster/raster_png_write.rv core/raster/raster_farbfeld.rv \
    core/raster/raster_tga.rv core/raster/raster_pnm.rv core/raster/raster_dds.rv core/raster/raster_hdr.rv \
    core/raster/raster_ico.rv core/raster/raster_gif.rv core/raster/raster_palette.rv \
    core/raster/raster_gif_write.rv core/raster/jpeg/raster_jpeg.rv core/raster/jpeg/raster_jpeg_layout.rv core/raster/jpeg/raster_jpeg_lossless.rv \
    core/raster/jpeg/raster_jpeg_tables.rv core/raster/jpeg/raster_jpeg_dct.rv core/raster/jpeg/raster_jpeg_scan.rv \
    core/raster/jpeg/raster_jpeg_pixels.rv core/raster/jpeg/raster_jpeg_write.rv core/raster/tiff/raster_tiff.rv \
    core/raster/tiff/raster_tiff_layout.rv core/raster/raster_lzw.rv core/raster/tiff/raster_tiff_write.rv \
    core/raster/webp/raster_webp.rv core/raster/webp/raster_webp_prefix.rv core/raster/webp/raster_webp_lossless.rv \
    core/raster/webp/raster_webp_transform.rv core/raster/webp/raster_webp_codes.rv \
    core/raster/webp/raster_webp_write.rv core/raster/webp/raster_vp8.rv core/raster/webp/raster_vp8_modes.rv \
    core/raster/webp/raster_vp8_tables.rv core/raster/webp/raster_vp8_frame.rv \
    core/raster/webp/raster_vp8_predict.rv core/raster/webp/raster_vp8_transform.rv \
    core/raster/webp/raster_vp8_filter.rv core/raster/webp/raster_vp8_pixels.rv core/raster/exr/raster_exr.rv \
    core/raster/exr/raster_exr_header.rv core/raster/exr/raster_exr_layout.rv core/raster/exr/raster_exr_zip.rv \
    core/raster/exr/raster_exr_write.rv core/raster/exr/raster_piz.rv core/raster/exr/raster_exr_huffman.rv \
    core/raster/exr/raster_exr_b44.rv core/raster/exr/raster_dwa.rv core/raster/exr/raster_dwa_rules.rv \
    core/raster/exr/raster_dwa_groups.rv core/raster/exr/raster_dwa_dct.rv core/raster/avif/raster_avif.rv \
    core/raster/avif/raster_avif_boxes.rv core/raster/avif/raster_av1_headers.rv \
    core/raster/avif/raster_av1_stream.rv core/raster/avif/raster_av1_tiles.rv \
    core/raster/avif/raster_av1_transform.rv core/raster/avif/raster_av1_coefficients.rv \
    core/raster/avif/raster_av1_range.rv core/raster/avif/raster_av1_tables.rv core/compression/inflate.rv core/compression/deflate.rv \
    core/compression/checksum.rv core/compression/gzip_read.rv core/raster/svg/raster_svg.rv \
    core/raster/svg/raster_svg_colors.rv core/raster/svg/raster_svg_css.rv core/raster/svg/raster_svg_curve.rv \
    core/raster/svg/raster_svg_dashes.rv core/raster/svg/raster_svg_draw.rv core/raster/svg/raster_svg_edges.rv \
    core/raster/svg/raster_svg_filter.rv core/raster/svg/raster_svg_filter_blend.rv \
    core/raster/svg/raster_svg_filter_blur.rv core/raster/svg/raster_svg_filter_lighting.rv \
    core/raster/svg/raster_svg_filter_matrix.rv core/raster/svg/raster_svg_filter_noise.rv \
    core/raster/svg/raster_svg_filter_pass.rv core/raster/svg/raster_svg_filter_pixels.rv \
    core/raster/svg/raster_svg_filter_samples.rv core/raster/svg/raster_svg_gradient.rv \
    core/raster/svg/raster_svg_layers.rv core/raster/svg/raster_svg_markers.rv core/raster/svg/raster_svg_matrix.rv \
    core/raster/svg/raster_svg_numbers.rv core/raster/svg/raster_svg_paint.rv core/raster/svg/raster_svg_palette.rv \
    core/raster/svg/raster_svg_path.rv core/raster/svg/raster_svg_pattern.rv core/raster/svg/raster_svg_scan.rv \
    core/raster/svg/raster_svg_shape.rv core/raster/svg/raster_svg_stroke.rv core/raster/svg/raster_svg_styles.rv \
    core/raster/svg/raster_svg_tokens.rv core/raster/svg/raster_svg_xml.rv
build/raster.rs: $(RASTER_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(RASTER_SOURCES))

QR_SOURCES := core/qr/qr.rv core/qr/qr_data.rv core/qr/qr_ecc.rv core/qr/qr_grid.rv core/qr/qr_repair.rv \
    core/qr/qr_decode.rv core/qr/qr_threshold.rv core/qr/qr_finder.rv core/qr/qr_groups.rv core/qr/qr_project.rv \
    core/qr/qr_scan.rv
build/qr.rs: $(QR_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(QR_SOURCES))

# The full SDK builds audio in a separate crate.
build/audio.rs: core/audio/audio.rv core/audio/audio_device.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $(filter %.rv,$^))

# Export one private runtime for synchronous standard library modules.
NATIVE_CORE := build/archive.rs build/csv_index.rs build/fsevents.rs build/fs_lexical.rs build/fs_paths.rs build/fs_write.rs \
    build/inotify.rs build/json_snapshot.rs build/random_stream.rs build/system.rs build/vault.rs build/wav.rs \
    build/watch_queue.rs build/watch_snapshot.rs build/watch_windows.rs build/windows_arguments.rs build/xml.rs
GIT_TREE := core/git/git_tree.rv core/git/git_worktrees.rv core/git/git_transport.rv core/git/git_route.rv core/git/git_smart.rv core/git/git_update.rv core/git/git_publish.rv core/git/git_clone.rv core/git/git_pack_write.rv core/git/git_receive.rv core/git/git_fetch.rv core/git/git_backup.rv core/git/git_push.rv core/git/git_install.rv core/git/git_status.rv core/git/git_oid.rv core/git/git_filters.rv core/git/git_changes.rv core/git/git_runs.rv core/git/git_similarity.rv core/git/git_submodules.rv core/git/git_attributes.rv core/git/git_ancestry.rv core/git/git_commit.rv core/git/git_varint.rv core/git/git_index.rv core/git/git_ignore.rv core/git/git_tag.rv core/git/git_wildmatch.rv core/git/git_settings.rv core/git/git_config.rv core/git/git_locations.rv core/git/git_refspec.rv core/git/git_reference.rv core/git/git_revision.rv core/git/git_messages.rv core/time/civil_calendar.rv core/git/git_date_words.rv core/git/git_dates.rv core/git/git_storage.rv core/git/git_delta.rv core/git/git_pack.rv
build/git_tree.rs: $(GIT_TREE) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::native_core::rustv $(GIT_TREE))

LFS_CHECKOUT := core/lfs/lfs_checkout.rv
build/lfs_checkout.rs: $(LFS_CHECKOUT) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::native_core::rustv $(LFS_CHECKOUT))

GIT_HISTORY := core/git/git_records.rv core/git/git_history.rv
build/git_history.rs: $(GIT_HISTORY) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::native_core::rustv $(GIT_HISTORY))

TEST_CHECKS := core/test/test_assertions.rv core/test/test_fixtures.rv core/test/test_schedule.rv
build/test_checks.rs: $(TEST_CHECKS) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::native_core::rustv $(TEST_CHECKS))

build/document.rs: core/document/document.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::native_core::rustv $<)

build/desktop.rs: core/desktop/desktop.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::native_core::rustv $<)

PROCESS_SOURCES := core/runtime/process_io.rv core/process/process.rv
build/process.rs: $(PROCESS_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::native_core::rustv $(PROCESS_SOURCES))

SERVICE_SOURCES := core/runtime/service_policy.rv core/service/service.rv
build/service.rs: $(SERVICE_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::native_core::rustv $(SERVICE_SOURCES))

build/native_core.rs: core/native/native_core.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --export-runtime $<)

STATS_COLUMNS := core/stats/stats_columns.rv core/stats/table_summary.rv core/text/decimal_parse.rv core/bytes/byte_integer.rv \
    core/stats/stats_fields.rv
build/stats_columns.rs: $(STATS_COLUMNS) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::native_core::rustv $(STATS_COLUMNS))

GLOB_WALK_SOURCES := core/fs/glob_walk.rv core/fs/glob_cursor.rv
build/glob_walk.rs: $(GLOB_WALK_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::native_core::rustv $(GLOB_WALK_SOURCES))

$(foreach target,$(NATIVE_CORE),$(eval $(target): $(call core_source,$(target))))
$(NATIVE_CORE): build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --use-runtime crate::native_core::rustv $(filter %.rv,$^))

# Shared SDL kernels and public API.
SDL_KERNELS := $(sort $(wildcard stdlib/sdl/src/*.rv)) core/sdl/mesh.rv core/sdl/ink.rv core/sdl/stamp.rv
SDL_SUPPORT := stdlib/sdl.lock $(wildcard stdlib/sdl/LICENSE*.txt) tools/rustv_sdl.py tools/game_sources.py
build/sdl_slices.rs: $(SDL_KERNELS) $(SDL_SUPPORT) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --slices $(SDL_KERNELS),python3 tools/rustv_sdl.py)

SDL_API := core/sdl/sdl_time.rv core/sdl/sdl_controls.rv core/sdl/sdl_stream.rv core/sdl/sdl_audio.rv \
    core/sdl/sdl_audio_stream.rv core/sdl/sdl_audio_frames.rv core/sdl/sdl_draw.rv core/sdl/sdl_index.rv \
    core/sdl/sdl_pixels.rv core/sdl/sdl_image.rv core/sdl/sdl_blit.rv $(SDL_KERNELS)
build/sdl_api.rs: $(SDL_API) $(SDL_SUPPORT) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(SDL_API),python3 tools/rustv_sdl.py)

# Package inventory, generated helpers and native libraries.
SDK_INPUTS += tools/sdk_packages.py bootstrap/native_library.rs
SDK_PACKAGES := $(patsubst stdlib/packages/%/Cargo.toml,build/packages/lib%.rlib,$(wildcard \
    stdlib/packages/*/Cargo.toml)) build/packages/gitbox_storage.sha256
HOST_MANIFEST := build/packages/host-libraries.txt
GITBOX_STORAGE_MODULES := research binary checkouts metadata receipts
GITBOX_STORAGE_RS := $(addprefix build/gitbox_,$(addsuffix .rs,$(GITBOX_STORAGE_MODULES)))
GITBOX_HOST_MODULES := advertisement binary checkout filter_receipt metadata receipt_json research \
    research_policy shard shard_api
GITBOX_HOST_RS := $(addprefix build/gitbox_host_,$(addsuffix .rs,$(GITBOX_HOST_MODULES)))
GITBOX_CLIENT_MODULES := filter_receipt research_policy shard_api

build/gitbox_storage.rs: ports/gitbox/storage/lib.rv build/rustv-native $(GENERATOR_RULES)
	$(call emit_source,build/rustv-native $<,,,stdout)

$(GITBOX_HOST_RS): build/gitbox_host_%.rs: ports/gitbox/storage/host/%.rv build/rustv-native $(GENERATOR_RULES)
	$(call emit_source,build/rustv-native $<,,,stdout)

$(GITBOX_STORAGE_RS): build/gitbox_%.rs: ports/gitbox/storage/%.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-module $<)

build/gitbox_training_text.rs: ports/gitbox/training_text.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-module $<)

SDK_ARTIFACTS := $(addprefix build/,$(LIBRARIES)) $(SDK_PACKAGES) $(HOST_MANIFEST) build/sdk-deps.list
SDK_SUPPORT := build/git_tree.rs build/git_history.rs build/lfs_checkout.rs build/test_checks.rs build/document.rs build/desktop.rs build/process.rs \
    build/service.rs build/stats_series.rs build/fs_read.rs build/io_read.rs build/io_write.rs \
    build/io_frame.rs build/error.rs build/json_scan.rs build/regex_template.rs build/seeded.rs build/color.rs \
    build/csv.rs build/unicode_text.rs build/qr.rs build/raster.rs build/audio.rs build/file_time.rs \
    build/file_identity.rs build/tree_walk.rs build/directory_batch.rs build/http_policy.rs
SDK_SUPPORT += build/sdl_api.rs build/bytes.rs build/checksum.rs build/hash.rs build/compression.rs \
    build/zstandard.rs build/block_io.rs build/snappy.rs build/digests.rs build/native_core.rs
SDK_SUPPORT += build/codec_buffers.rs build/compression_api.rs build/publish_policy.rs $(NATIVE_ADAPTERS)
SDK_SUPPORT += build/sqlite_build.rs build/git_build.rs build/git_zlib.rs build/git_http.rs build/git_bytes.rs
SDK_INPUTS += core/unicode/unicode_identifiers.bin
SDK_SUPPORT += build/aws_lc_build.rs build/aws_lc_errors.rs build/input_cursor.rs
SDK_SUPPORT += $(SHARED_KERNELS)
SDK_SUPPORT += build/record_signatures.rs build/record_limits.rs
SDK_SUPPORT += build/macro_tokens.rs
SDK_SUPPORT += build/integer_digits.rs build/matching_bytes.rs build/pin_fields.rs build/record_derive.rs build/identifier_ranges.rs build/async_entry.rs build/buffer_window.rs build/float_digits.rs build/json_host_scan.rs
SDK_SUPPORT += build/pki_names.rs build/pki_pem.rs
SDK_INPUTS += build/sqlite3.c
SDK_SUPPORT += build/tls_session.rs
SDK_SUPPORT += build/cert_policy.rs
SDK_SUPPORT += build/tls_material.rs
SDK_SUPPORT += build/syntax_machine.rs build/parquet_number.rs build/local_page.rs build/local_listener.rs build/websocket.rs build/tls_io.rs \
    build/texture_pixels.rs build/texture_png.rs build/runtime_documents.rs build/blocking_jobs.rs build/ready_tasks.rs build/timer_queue.rs build/clock_session.rs build/child_jobs.rs build/url_scope.rs build/task_state.rs build/host_counters.rs build/volume_roots.rs build/windows_counters.rs build/clock_state.rs build/mount_table.rs build/unix_open.rs build/pressure_scope.rs build/sqlite_policy.rs build/zip_writer.rs build/stats_columns.rs build/glob_walk.rs \
    $(NATIVE_CORE) $(GITBOX_STORAGE_RS) build/gitbox_training_text.rs build/gitbox_storage.rs $(GITBOX_HOST_RS)
define collect_sdk
@set -eu; started=$$(mktemp build/.sdk-start.XXXXXXXX); \
	trap 'rm -f "$$started"' EXIT; \
	python3 tools/build_std.py $(1); \
	for output in $(2); do test -f "$$output"; done; \
	touch -c -r "$$started" $(2)
endef

$(SDK_ARTIFACTS) &: $(SDK_INPUTS) $(CORE_MODULES) $(SDK_SUPPORT)
	$(call collect_sdk,,$(SDK_ARTIFACTS))

# Compiler support for Lantern and the SDK build identity.
build/lantern.rs: core/lantern/lantern.rv $(sort $(wildcard core/lantern/lantern_*.rv)) core/lantern/texture_pixel.rv \
    build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-module $(filter %.rv,$^),,\
	    (echo 'use rustv_std::prelude::*;'; cat "$$work/$(@F)") > "$$work/header"; mv "$$work/header" "$$work/$(@F)")

define compile_lantern
$(call compile_staged,rustc --edition=2021 -A unused -A nonstandard_style --crate-type=rlib --crate-name rustv_lantern $(1) --extern rustv_modules=$(@D)/librustv_modules.rlib $<)
endef

build/librustv_lantern.rlib: build/lantern.rs build/librustv_std.rlib build/librustv_modules.rlib
	$(call compile_lantern,$(STD_FLAGS))

$(SDK_HELPERS): build/%: tools/%
	mkdir -p build
	cp $< $@

define sdk_identity
@set -eu; version=$$(mktemp "$(@D)/.sdk.version.XXXXXXXX"); \
	trap 'rm -f "$$version"' EXIT; \
	(cat build/toolchain.id; if rustc -Zthreads=2 --print cfg >/dev/null 2>&1; then echo parallel-frontend; fi; sha256sum $(1) $(2) $(addprefix $(3)/stdlib-deps/,$(filter %.rlib,$(file <$(2)))) $(addprefix $(3)/,$(SDK_LIBS))) > "$$version"; \
	chmod 644 "$$version"; mv -f "$$version" "$@"
endef

build/sdk.version: $(GENERATOR_RULES) $(SDK_PACKAGES) $(HOST_MANIFEST) $(addprefix build/,$(SDK_LIBS)) \
    build/toolchain.id
	$(call sdk_identity,$(SDK_PACKAGES),$(HOST_MANIFEST),build)

# The development compiler uses native records. A relocatable direct kit
# stays available alongside a Serde kit for existing Rust hosts. All three
# share generated sources and matching Cargo intermediates. A profile must
# own its final outputs, installed libraries, checksums and dependency list.
DIRECT_KIT := build/direct-sdk
SERDE_KIT := build/serde-sdk
record_flags = --extern rustv_std=$(1)/librustv_std.rlib -L $(1) -L $(1)/stdlib-deps

# Parameter 1 is the record profile, parameter 2 the staging directory.
# Keep the Cargo cache setting local to collection. Exporting it to the
# compiler or importer prerequisites would mix independent workspaces.
define record_kit
.PHONY: $(1)-sdk
$(1)-sdk: $(2)/rustv $(2)/rustv1 $(2)/sdk.version \
    $(patsubst build/%,$(2)/%,$(SDK_HELPERS)) $(2)/rustv-import

$(2)/rustv: build/rustv1
	mkdir -p $$(@D)
	cp $$< $$@.new && mv -f $$@.new $$@

$(patsubst build/%,$(2)/%,$(SDK_HELPERS)) $(2)/rustv1 $(2)/rustv-import: $(2)/%: build/%
	mkdir -p $$(@D)
	cp $$< $$@.new && mv -f $$@.new $$@

ifeq ($(origin CARGO_BUILD_BUILD_DIR),undefined)
$(patsubst build/%,$(2)/%,$(SDK_ARTIFACTS)): private export CARGO_BUILD_BUILD_DIR := $(abspath build/cargo)
endif
$(patsubst build/%,$(2)/%,$(SDK_ARTIFACTS)) &: $(SDK_INPUTS) $(CORE_MODULES) $(SDK_SUPPORT)
	$$(call collect_sdk,--$(1)-records,$(patsubst build/%,$(2)/%,$(SDK_ARTIFACTS)))

$(2)/librustv_lantern.rlib: build/lantern.rs $(2)/librustv_std.rlib $(2)/librustv_modules.rlib
	$$(call compile_lantern,$$(call record_flags,$(2)))

$(2)/sdk.version: $(GENERATOR_RULES) $(patsubst build/%,$(2)/%,$(SDK_PACKAGES)) $(2)/packages/host-libraries.txt \
    $(addprefix $(2)/,$(SDK_LIBS)) build/toolchain.id
	$$(call sdk_identity,$(patsubst build/%,$(2)/%,$(SDK_PACKAGES)),$(2)/packages/host-libraries.txt,$(2))
endef
$(eval $(call record_kit,direct,$(DIRECT_KIT)))
$(eval $(call record_kit,serde,$(SERDE_KIT)))

.PHONY: check-direct-sdk check-serde-sdk
check-direct-sdk: direct-sdk
	python3 tests/sdk/direct_records.py $(DIRECT_KIT)

check-serde-sdk: serde-sdk
	python3 tests/library/json_snapshots.py $(SERDE_KIT)
	python3 tests/library/json_compat.py $(SERDE_KIT)
	python3 tests/library/identifier_properties.py
