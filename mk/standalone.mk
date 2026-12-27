# SPDX-License-Identifier: GPL-3.0-only
# Local commands that need neither a host executor nor an external crate.
# Keep this graph independent from the native and portable release kits.
STANDALONE := build/standalone-sdk
STANDALONE_DEPS := $(STANDALONE)/stdlib-deps
STANDALONE_FLAGS := --edition=2021 --crate-type=rlib -Cdebuginfo=0 -Copt-level=1
STANDALONE_SHARED := $(patsubst shared_module!(%);,%,$(filter shared_module!%,$(file <stdlib/modules/shared_modules.rv)))
STANDALONE_MODULES := $(sort $(STANDALONE_SHARED) archive bytes cli color compression csv db docopt dotenv env error fs glob \
    ids io iter json log math parallel process random regex seq stats storage streams syntax system task terminal \
    text time toml unicode url uuid wav xml)
STANDALONE_GENERATED := shared_modules $(STANDALONE_SHARED) bytes error error_context iter math \
    seeded random random_native random_stream seq unicode unicode_host unicode_text encoding url url_scope native_core \
    task task_state task_cache task_buffer task_error task_gate task_worker task_clock task_signal \
    task_channels task_set task_jobs task_pool csv csv_format_host stats stats_series stats_columns stats_table \
    stats_host stats_types stats_population series_host table_host \
    color color_host env glob glob_walk ids object_id cuid parallel syntax_tree syntax_machine time uuid_native digests xml log xml_host \
    compression compression_api compression_host gzip_memory snappy zstandard \
    block_io zstd zstd_stream zstd_blocks zstd_bulk csv_stream_host csv_index csv_file \
    toml_values record_nodes_host json_snapshot \
    json_snapshot_host json_source_host json_pages_host json_stream_host \
    json json_records json_scan storage_host process tree_walk fs fs_lexical fs_paths fs_read fs_stream fs_write \
    io io_frame io_input_blocks io_output_blocks io_read io_write read_prefix socket_ready pipe_jobs \
    watch_queue watch_windows watch_snapshot inotify fsevents terminal terminal_session terminal_unix terminal_windows toml wav wav_host
STANDALONE_GENERATED += command_modules db env_host syntax_host url_host
STANDALONE_GENERATED += archive archive_host cli windows_arguments docopt docopt_host dotenv \
    regex regex_template streams system
STANDALONE_RUNTIME := blocking_jobs child_jobs ready_tasks timer_queue task_blocking task_children \
    task_budget task_serial task_timers mount_table unix_open
STANDALONE_LIBS := $(STANDALONE_DEPS)/librustv_sys.rlib $(STANDALONE_DEPS)/librustv_temp.rlib \
    $(STANDALONE)/librustv_std.rlib $(STANDALONE)/librustv_modules.rlib

.PHONY: standalone-sdk check-standalone-sdk
standalone-sdk: $(STANDALONE)/rustv $(STANDALONE)/sdk.version

check-standalone-sdk: standalone-sdk
	python3 tests/sdk/standalone.py $(STANDALONE)

$(STANDALONE) $(STANDALONE_DEPS):
	mkdir -p "$@"

$(STANDALONE_LIBS): mk/standalone.mk build/toolchain.id
$(STANDALONE_DEPS)/librustv_sys.rlib: native/sys.rs $(wildcard native/*.rs) | $(STANDALONE_DEPS)
	$(call compile_staged,rustc $(STANDALONE_FLAGS) --crate-name rustv_sys native/sys.rs)

$(STANDALONE_DEPS)/librustv_temp.rlib: $(wildcard stdlib/temporary/*.rs) stdlib/file_identity.rs \
    $(wildcard stdlib/modules/random/*.rs) build/file_identity.rs | $(STANDALONE_DEPS)
	$(call compile_staged,RUSTV_CORE_DIR="$(abspath build)" rustc $(STANDALONE_FLAGS) \
	    --crate-name rustv_temp stdlib/temporary/lib.rs)

$(STANDALONE)/librustv_std.rlib: $(STANDALONE_DEPS)/librustv_sys.rlib $(RUNTIME_SOURCES) \
    stdlib/lib.rs stdlib/callbacks.rs stdlib/executor.rs stdlib/unix.rs stdlib/prelude.rs stdlib/trace.rs \
    $(addprefix build/,$(addsuffix .rs,$(STANDALONE_RUNTIME))) | $(STANDALONE)
	$(call compile_staged,RUSTV_CORE_DIR="$(abspath build)" rustc $(STANDALONE_FLAGS) \
	    --crate-name rustv_std --cfg 'feature="standalone-runtime"' \
	    --extern rustv_sys=$(STANDALONE_DEPS)/librustv_sys.rlib stdlib/lib.rs)

$(STANDALONE)/librustv_modules.rlib: $(STANDALONE)/librustv_std.rlib $(STANDALONE_DEPS)/librustv_temp.rlib \
    $(wildcard stdlib/modules/*.rs $(addsuffix /*.rs,$(addprefix stdlib/modules/,bytes csv fs hash io json net platform random regex stats text types))) \
    stdlib/output_file.rs stdlib/tree_walk.rs \
    $(addprefix build/,$(addsuffix .rs,$(STANDALONE_GENERATED)))
	$(call compile_staged,RUSTV_CORE_DIR="$(abspath build)" RUSTV_GLOB_RS="$(abspath build/glob.rs)" \
	    RUSTV_TIME_RS="$(abspath build/time.rs)" rustc $(STANDALONE_FLAGS) \
	    --crate-name rustv_modules --cfg 'feature="full"' --extern rustv_std=$(STANDALONE)/librustv_std.rlib \
	    --extern rustv_temp=$(STANDALONE_DEPS)/librustv_temp.rlib \
	    -L dependency=$(STANDALONE_DEPS) stdlib/modules/standalone.rs)

$(STANDALONE)/standalone.modules: mk/standalone.mk stdlib/modules/shared_modules.rv | $(STANDALONE)
	@set -eu; out=$$(mktemp "$(@D)/.modules.XXXXXXXX"); trap 'rm -f "$$out"' EXIT; \
	    printf '%s\n' $(STANDALONE_MODULES) > "$$out"; chmod 644 "$$out"; mv -f "$$out" "$@"

$(STANDALONE)/sdk.version: $(STANDALONE_LIBS) $(STANDALONE)/standalone.modules build/toolchain.id
	@set -eu; out=$$(mktemp "$(@D)/.version.XXXXXXXX"); trap 'rm -f "$$out"' EXIT; \
	    (cat build/toolchain.id; sha256sum $(STANDALONE_LIBS) $(STANDALONE)/standalone.modules) > "$$out"; \
	    chmod 644 "$$out"; mv -f "$$out" "$@"

$(STANDALONE)/rustv: build/rustv1 $(STANDALONE)/sdk.version
	@set -eu; out=$$(mktemp "$(@D)/.driver.XXXXXXXX"); trap 'rm -f "$$out"' EXIT; \
	    install -m755 "$<" "$$out"; mv -f "$$out" "$@"
