# SPDX-License-Identifier: GPL-3.0-only
# Local commands that need neither a host executor nor an external crate.
# Keep this graph independent from the native and portable release kits.
# Native service applications can opt in to Linux system libraries.
# Keep their linked objects and manifest separate from the command kit.
ifeq ($(RUSTV_SERVICE_SDK),1)
STANDALONE := build/service-sdk
STANDALONE_PROFILE := rustv_service_sdk
ifeq ($(RUSTV_SYSTEM_GIT),1)
STANDALONE := build/developer-sdk
STANDALONE_PROFILE += --cfg rustv_system_git
endif
else
STANDALONE := build/standalone-sdk
STANDALONE_PROFILE := rustv_command_sdk
endif
STANDALONE_DEPS := $(STANDALONE)/stdlib-deps
STANDALONE_FLAGS := --edition=2021 --crate-type=rlib -Cdebuginfo=0 -Copt-level=1
STANDALONE_SHARED := $(patsubst shared_module!(%);,%,$(filter shared_module!%,$(file <stdlib/modules/shared_modules.rv)))
STANDALONE_MODULES := $(sort $(STANDALONE_SHARED) bytes color compression csv db desktop document encoding env error glob hash http ids io iter json log math net parallel \
    random seq stats storage syntax task terminal test text time toml unicode url uuid xml \
    archive audio cli docopt dotenv fs parquet process qr raster regex sdl service streams system wav)
STANDALONE_GENERATED := shared_modules $(STANDALONE_SHARED) bytes error error_context iter math \
    seeded random random_native random_stream seq unicode unicode_host unicode_text encoding url url_scope native_core \
    task task_state task_cache task_buffer task_error task_gate task_worker task_clock task_signal \
    task_channels task_set task_jobs task_pool csv csv_format_host stats stats_series stats_columns stats_table \
    stats_host stats_population series_host table_host \
    color color_host env glob glob_walk ids object_id cuid parallel syntax_tree syntax_machine time uuid_native digests xml log xml_host
STANDALONE_GENERATED += $(VALUE_HOSTS) $(MODULE_HOSTS)
STANDALONE_GENERATED += net_command net_host tcp_stream socket_io windows_poll websocket
STANDALONE_GENERATED += desktop document hash_command
STANDALONE_GENERATED += http_command http_server http_listener http_client http_policy
STANDALONE_GENERATED += command_modules db env_host syntax_host test test_checks test_host url_host
# Use the same frame codec on both hosts. TLS needs the full provider.
build/net_command.rs: core/net/net.rv core/net/net_socket.rv core/net/net_lifetime.rv core/net/websocket_io.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-module --sdk-module net $(filter %.rv,$^))

# Only the full HTTP server includes the TLS entry points.
build/http_command.rs: core/http/http.rv core/http/http_store.rv core/http/http_serve.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-module --sdk-module http $(filter %.rv,$^))

# The full hash target also links the constant-time comparison provider.
build/hash_command.rs: $(HASH_VALUES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $(HASH_VALUES))

ifeq ($(RUSTV_SERVICE_SDK),1)
STANDALONE_MODULES := $(sort $(STANDALONE_MODULES) crypto mssql mysql postgres vault)
STANDALONE_GENERATED := $(filter-out net_command http_command hash_command,$(STANDALONE_GENERATED))
STANDALONE_GENERATED += net http hash hash_compare crypto mssql mysql postgres vault \
    openssl_crypto openssl_tls openssl_stream openssl_identity trust_paths cert_policy
build/trust_paths.rs: core/net/trust_paths.rv build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync --inline $<)

# Provider sources are required only by this profile. A full SDK uses its
# own TLS and cryptography providers on all supported platforms.
build/openssl_%.rs: stdlib/modules/openssl/%.rv build/rustv-native $(GENERATOR_RULES)
	$(call emit_source,build/rustv-native $<,,,stdout)
endif

# The developer kit adds the existing repository and LFS drivers. Keep
# the system ABI out of both the hosted and ordinary service builds.
ifeq ($(RUSTV_SERVICE_SDK)$(RUSTV_SYSTEM_GIT),11)
STANDALONE_MODULES := $(sort $(STANDALONE_MODULES) git lfs)
STANDALONE_GENERATED += git_tree git_history git_exchange lfs_checkout
endif

# File and record adapters use the same codecs as the full target.
STANDALONE_GENERATED += io io_read io_write io_frame io_input_blocks io_output_blocks read_prefix fs_write \
    terminal terminal_session terminal_unix terminal_windows socket_ready unix_host unix_process unix_poll windows_private windows_security pipe_jobs storage_host \
    csv_file csv_index csv_stream_host json json_scan json_records json_source_host json_stream_host \
    $(addprefix json_,$(JSON_BINDINGS)) json_pages_host json_snapshot json_snapshot_host record_nodes_host toml toml_values \
    compression codec_buffers compression_api compression_host gzip_memory snappy zstandard zstd zstd_stream zstd_bulk zstd_blocks block_io
STANDALONE_GENERATED += archive archive_host cli windows_arguments docopt docopt_host dotenv process regex regex_template \
    tree_walk fs file_time directory_batch fs_paths fs_read fs_lexical fs_stream watch_snapshot watch_queue watch_windows inotify fsevents \
    qr qr_host raster raster_host raster_filters service streams system wav wav_host sdl_api \
    $(patsubst build/%.rs,%,$(SDL_ADAPTERS))
STANDALONE_RUNTIME := texture_pixels texture_png runtime_documents blocking_jobs child_jobs ready_tasks timer_queue task_blocking task_children \
    task_budget task_serial task_timers task_session task_replay clock_session mount_table unix_open
STANDALONE_LIBS := $(STANDALONE_DEPS)/librustv_sys.rlib $(STANDALONE_DEPS)/librustv_temp.rlib \
    $(STANDALONE)/librustv_std.rlib $(STANDALONE)/librustv_modules.rlib
STANDALONE_LIBS += $(STANDALONE_DEPS)/librustv_audio_device.rlib $(STANDALONE)/librustv_audio.rlib \
    $(STANDALONE_DEPS)/libsnap.rlib $(STANDALONE_DEPS)/libzstd.rlib $(STANDALONE)/librustv_parquet.rlib
STANDALONE_LIBS += $(STANDALONE_DEPS)/librustv_sqlite.rlib

# First-party packages use the same RustV entry points as the full SDK.
# Only the listener and database packages need the module library.
# Keep SQLite's system link on the driver so other programs omit it.
COMMAND_PACKAGE_NAMES := $(strip $(file <tools/command-packages.txt))
COMMAND_PACKAGES := $(addprefix $(STANDALONE)/packages/lib,$(addsuffix .rlib,$(COMMAND_PACKAGE_NAMES)))
$(STANDALONE)/packages:
	mkdir -p "$@"

$(COMMAND_PACKAGES): $(STANDALONE)/packages/lib%.rlib: build/pkg_%.rs $(STANDALONE)/librustv_std.rlib \
    mk/standalone.mk build/toolchain.id | $(STANDALONE)/packages
	$(call compile_staged,RUSTV_CORE_DIR="$(abspath build)" rustc $(STANDALONE_FLAGS) \
	    --crate-name $* --extern rustv_std=$(STANDALONE)/librustv_std.rlib \
	    -L dependency=$(STANDALONE) -L dependency=$(STANDALONE_DEPS) $(PACKAGE_LINK) $<)

$(STANDALONE)/packages/libclock_metrics.rlib: build/clock_state.rs
$(STANDALONE)/packages/libdirectory_reader.rlib: build/directory_batch.rs build/entry_stamp.rs build/read_prefix.rs
$(STANDALONE)/packages/libdirectory_tree.rlib: build/host_tree_walk.rs build/tree_walk.rs
$(STANDALONE)/packages/libfile_metadata.rlib: build/entry_stamp.rs build/file_time.rs
$(STANDALONE)/packages/libgzip.rlib: build/gzip_memory.rs build/codec_buffers.rs build/compression.rs
$(STANDALONE)/packages/libhost_metrics.rlib: build/host_counters.rs build/sample_text.rs build/read_prefix.rs \
    build/host_metrics_linux.rs build/host_metrics_macos.rs build/host_metrics_observed.rs \
    build/host_metrics_unsupported.rs build/host_metrics_windows.rs
$(STANDALONE)/packages/liblocal_http.rlib: private PACKAGE_LINK := --extern rustv_modules=$(STANDALONE)/librustv_modules.rlib
$(STANDALONE)/packages/liblocal_http.rlib: build/local_listener.rs build/local_page.rs \
    $(STANDALONE)/librustv_modules.rlib
$(STANDALONE)/packages/libpressure_metrics.rlib: private PACKAGE_LINK := --extern rustv_sys=$(STANDALONE_DEPS)/librustv_sys.rlib
$(STANDALONE)/packages/libpressure_metrics.rlib: build/pressure_metrics_linux.rs build/pressure_metrics_scope.rs \
    build/pressure_scope.rs build/sample_text.rs build/read_prefix.rs $(STANDALONE_DEPS)/librustv_sys.rlib
COMMAND_SQLITE := $(STANDALONE)/packages/libsqlite.rlib $(STANDALONE)/packages/libsqlite_store.rlib
$(COMMAND_SQLITE): private PACKAGE_LINK := --extern rustv_modules=$(STANDALONE)/librustv_modules.rlib \
    --extern rustv_sqlite=$(STANDALONE_DEPS)/librustv_sqlite.rlib
$(COMMAND_SQLITE): build/sqlite_binding.rs build/sqlite_policy.rs \
    $(STANDALONE)/librustv_modules.rlib $(STANDALONE_DEPS)/librustv_sqlite.rlib
$(STANDALONE)/packages/libsqlite_store.rlib: private PACKAGE_LINK += --extern rustv_temp=$(STANDALONE_DEPS)/librustv_temp.rlib
$(STANDALONE)/packages/libsqlite_store.rlib: $(STANDALONE_DEPS)/librustv_temp.rlib
$(STANDALONE)/packages/libtemp_space.rlib: private PACKAGE_LINK := --extern rustv_temp=$(STANDALONE_DEPS)/librustv_temp.rlib
$(STANDALONE)/packages/libtemp_space.rlib: $(STANDALONE_DEPS)/librustv_temp.rlib
$(STANDALONE)/packages/libvolume_metrics.rlib: build/volume_roots.rs build/volume_metrics_linux.rs \
    build/volume_metrics_macos.rs build/volume_metrics_windows.rs
$(STANDALONE)/packages/libwindows_metrics.rlib: build/windows_metrics_sample.rs build/windows_metrics_windows.rs \
    build/windows_counters.rs
$(STANDALONE)/packages/libzip_writer.rlib: build/zip_members.rs build/zip_writer.rs build/compression.rs

.PHONY: developer-sdk check-developer-sdk
developer-sdk:
	$(MAKE) RUSTV_SERVICE_SDK=1 RUSTV_SYSTEM_GIT=1 standalone-sdk

check-developer-sdk: developer-sdk
	python3 tests/sdk/standalone.py build/developer-sdk --developer
	python3 tests/library/git_updates.py build/developer-sdk/rustv

.PHONY: service-sdk check-service-sdk
service-sdk:
	$(MAKE) RUSTV_SERVICE_SDK=1 standalone-sdk

check-service-sdk: service-sdk
	python3 tests/sdk/standalone.py build/service-sdk --service

.PHONY: standalone-sdk standalone-libraries check-standalone-sdk
standalone-sdk: $(STANDALONE)/rustv $(STANDALONE)/sdk.version

# Cross builds can check the target libraries without installing a host driver.
standalone-libraries: $(STANDALONE_LIBS) $(COMMAND_PACKAGES) $(STANDALONE)/standalone.modules
$(STANDALONE_LIBS): mk/standalone.mk

check-standalone-sdk: standalone-sdk
	python3 tests/sdk/standalone.py $(STANDALONE)

$(STANDALONE) $(STANDALONE_DEPS):
	mkdir -p "$@"

$(STANDALONE_LIBS): mk/standalone.mk build/toolchain.id
$(STANDALONE_DEPS)/librustv_sys.rlib: $(SYSTEM_BINDINGS) build/publish_policy.rs | $(STANDALONE_DEPS)
	$(call compile_staged,RUSTV_CORE_DIR="$(abspath build)" rustc $(STANDALONE_FLAGS) \
	    --crate-name rustv_sys build/rustv_sys.rs)

$(STANDALONE_DEPS)/librustv_sqlite.rlib: bootstrap/native_library.rs build/rustv_sqlite.rs build/sqlite_system.rs | $(STANDALONE_DEPS)
	$(call standalone_adapter,rustv_sqlite,--cfg rustv_command_sdk -Dunsafe_op_in_unsafe_fn)

$(STANDALONE_DEPS)/librustv_temp.rlib: bootstrap/native_library.rs $(TEMP_HOST) build/file_identity.rs | $(STANDALONE_DEPS)
	$(call standalone_adapter,rustv_temp)

$(STANDALONE)/librustv_std.rlib: $(STANDALONE_DEPS)/librustv_sys.rlib $(RUNTIME_SOURCES) \
    $(RUNTIME_BINDINGS) \
    $(addprefix build/,$(addsuffix .rs,$(STANDALONE_RUNTIME))) | $(STANDALONE)
	$(call compile_staged,RUSTV_CORE_DIR="$(abspath build)" rustc $(STANDALONE_FLAGS) \
	    --crate-name rustv_std --cfg 'feature="standalone-runtime"' \
	    --extern rustv_sys=$(STANDALONE_DEPS)/librustv_sys.rlib bootstrap/native_runtime.rs)

# Request all operations of the selected modules, including JSON snapshots
# and the software image adapters. This crate has a separate module root
# and links only the local runtime and temporary-file libraries.
$(STANDALONE)/librustv_modules.rlib: $(STANDALONE)/librustv_std.rlib $(STANDALONE_DEPS)/librustv_temp.rlib \
    build/standalone.rs \
    $(addprefix build/,$(addsuffix .rs,$(STANDALONE_GENERATED)))
	$(call compile_staged,RUSTV_CORE_DIR="$(abspath build)" RUSTV_GLOB_RS="$(abspath build/glob.rs)" \
	    RUSTV_TIME_RS="$(abspath build/time.rs)" rustc $(STANDALONE_FLAGS) \
	    --crate-name rustv_modules --cfg $(STANDALONE_PROFILE) --cfg 'feature="full"' --cfg 'feature="graphics"' \
	    --extern rustv_std=$(STANDALONE)/librustv_std.rlib \
	    --extern rustv_temp=$(STANDALONE_DEPS)/librustv_temp.rlib \
	    -L dependency=$(STANDALONE_DEPS) build/standalone.rs)

# Build the same RustV adapters as the hosted SDK. These libraries stay
# separate so a command using neither audio nor Parquet needs only the
# four base libraries. No Cargo registry or host library search path.
STANDALONE_ROOT := bootstrap/native_library.rs
STANDALONE_LINK := --extern rustv_std=$(STANDALONE)/librustv_std.rlib \
    --extern rustv_modules=$(STANDALONE)/librustv_modules.rlib \
    -L dependency=$(STANDALONE) -L dependency=$(STANDALONE_DEPS)

define standalone_adapter
$(call compile_staged,RUSTV_CORE_DIR="$(abspath build)" CARGO_PKG_NAME=$(1) \
    rustc $(STANDALONE_FLAGS) --crate-name $(1) $(2) $(STANDALONE_ROOT))
endef

$(STANDALONE_DEPS)/librustv_audio_device.rlib: $(STANDALONE_ROOT) build/rustv_audio_device.rs \
    $(PCM_DRIVERS) | $(STANDALONE_DEPS)
	$(call standalone_adapter,rustv_audio_device,-Dunsafe_op_in_unsafe_fn)

$(STANDALONE)/librustv_audio.rlib: $(STANDALONE_ROOT) build/rustv_audio.rs build/audio.rs \
    $(STANDALONE)/librustv_modules.rlib $(STANDALONE_DEPS)/librustv_audio_device.rlib
	$(call standalone_adapter,rustv_audio,-Funsafe-code $(STANDALONE_LINK) \
	    --extern rustv_audio_device=$(STANDALONE_DEPS)/librustv_audio_device.rlib)

$(STANDALONE_DEPS)/libsnap.rlib: $(STANDALONE_ROOT) build/snap.rs build/snap_raw.rs build/snappy.rs | $(STANDALONE_DEPS)
	$(call standalone_adapter,snap,-Funsafe-code)

$(STANDALONE_DEPS)/libzstd.rlib: $(STANDALONE_ROOT) build/zstd.rs build/zstd_stream.rs build/zstd_blocks.rs \
    build/zstd_bulk.rs build/block_io.rs build/zstandard.rs build/io_input_blocks.rs build/io_output_blocks.rs | $(STANDALONE_DEPS)
	$(call standalone_adapter,zstd,-Funsafe-code)

$(STANDALONE)/librustv_parquet.rlib: $(STANDALONE_ROOT) build/rustv_parquet.rs build/parquet.rs \
    build/parquet_number.rs build/parquet_browser.rs build/parquet_writer.rs build/parquet_storage_adapter.rs \
    $(STANDALONE)/librustv_modules.rlib $(STANDALONE_DEPS)/libsnap.rlib $(STANDALONE_DEPS)/libzstd.rlib
	$(call standalone_adapter,rustv_parquet,-Funsafe-code -Adead_code -Aunused_imports -Aunused_variables \
	    -Aunused_parens -Aunused_braces -Anonstandard_style $(STANDALONE_LINK) \
	    --extern rustv_temp=$(STANDALONE_DEPS)/librustv_temp.rlib \
	    --extern snap=$(STANDALONE_DEPS)/libsnap.rlib --extern zstd=$(STANDALONE_DEPS)/libzstd.rlib)

$(STANDALONE)/standalone.modules: mk/standalone.mk stdlib/modules/shared_modules.rv | $(STANDALONE)
	@set -eu; out=$$(mktemp "$(@D)/.modules.XXXXXXXX"); trap 'rm -f "$$out"' EXIT; \
	    printf '%s\n' $(STANDALONE_MODULES) > "$$out"; chmod 644 "$$out"; mv -f "$$out" "$@"

$(STANDALONE)/sdk.version: $(STANDALONE_LIBS) $(COMMAND_PACKAGES) $(STANDALONE)/standalone.modules build/toolchain.id tools/command-packages.txt
	@set -eu; out=$$(mktemp "$(@D)/.version.XXXXXXXX"); trap 'rm -f "$$out"' EXIT; \
	    (cat build/toolchain.id; \
	     if rustc -Zthreads=2 --print cfg >/dev/null 2>&1; then echo parallel-frontend; fi; \
	     sha256sum $(STANDALONE_LIBS) $(COMMAND_PACKAGES) $(STANDALONE)/standalone.modules) > "$$out"; \
	    chmod 644 "$$out"; mv -f "$$out" "$@"

$(STANDALONE)/rustv: build/rustv1 $(STANDALONE)/sdk.version
	@set -eu; out=$$(mktemp "$(@D)/.driver.XXXXXXXX"); trap 'rm -f "$$out"' EXIT; \
	    install -m755 "$<" "$$out"; mv -f "$$out" "$@"

# Compute is an optional overlay. Ordinary commands never build device
# bindings, run shader tools or install the extra package.
COMPUTE_BACKENDS ?=
COMPUTE_DEVICES ?=
.PHONY: compute-sdk check-compute
compute-sdk: standalone-sdk build/rustv-import
	python3 tools/build_compute_sdk.py --base "$(STANDALONE)" $(COMPUTE_BACKENDS)

check-compute: compute-sdk
	python3 tests/sdk/compute.py --base "$(STANDALONE)" $(COMPUTE_DEVICES)

.PHONY: check-compute-coverage
check-compute-coverage: standalone-sdk build/rustv-import
	python3 tools/contract_compute.py --base "$(STANDALONE)" --report build/compute-coverage.json $(COMPUTE_DEVICES)
