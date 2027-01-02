# SPDX-License-Identifier: GPL-3.0-only
# Source inventories shared by the compiler, runtime and SDK.

PROJECT_NOTICES := LICENSE RUNTIME-EXCEPTION.md CREDITS.md
COMPILER_SOURCES := bootstrap/compiler.rs bootstrap/diagnostics.rs bootstrap/source_diagnostics.rs bootstrap/json.rs bootstrap/json_document.rs \
    bootstrap/assets.rs bootstrap/launch.rs bootstrap/snapshot_file.rs bootstrap/game_host.rs bootstrap/work.rs bootstrap/web.rs bootstrap/web_entry.rs \
    docs/tutorials/glow.rv bootstrap/emit_options.rs bootstrap/synchronous.rs bootstrap/abi.rs bootstrap/abi_runtime.rs bootstrap/abi_bytes.rs \
    bootstrap/native_intrinsics.api bootstrap/abi_arrays.rs bootstrap/abi_memory.rs bootstrap/abi_slices.rs bootstrap/scalar.rs bootstrap/pure.rs \
    bootstrap/exit_status.rs bootstrap/lantern/engine.rs bootstrap/lantern/canvas.rs core/lantern/lantern_math.rv \
    bootstrap/parser.rs bootstrap/reads.rs bootstrap/signatures.rs bootstrap/tables.rs bootstrap/mutations.rs \
    bootstrap/runtime.rs bootstrap/value_types.rs bootstrap/collections.rs bootstrap/maps.rs bootstrap/map_serde.rs \
    bootstrap/slices.rs bootstrap/sorting.rs bootstrap/seed_executor.rs VERSION
COMPILER_SOURCES += bootstrap/capabilities.rs bootstrap/capabilities.api bootstrap/standalone.api
COMPILER_SOURCES += bootstrap/console.rs tools/console.rv compiler/names.rv compiler/fields.rv
DATABASE_TOOL_SOURCES := $(wildcard tools/project/db_*.rv)
COMPILER_SOURCES += bootstrap/project_tools.rs $(filter-out $(DATABASE_TOOL_SOURCES),$(wildcard tools/project/*.rv))
COMPILER_SOURCES += bootstrap/bundle.rs bootstrap/bundle_input.rs bootstrap/bundle_scope.rs compiler/bundle_paths.rv tools/application_image.rv tools/application_dependencies.rv \
    tools/application_archive.rv core/compression/zip_layout.rv $(PROJECT_NOTICES) core/color/LICENSE.color.txt core/math/LICENSE.math.txt \
    core/syntax/LICENSE.syntax.txt core/unicode/LICENSE.unicode.txt core/net/LICENSE.roots.txt core/time/LICENSE.zones.txt
COMPILER_SOURCES += bootstrap/api.rs tools/api_diff.rv compiler/scanner.rv compiler/integers.rv compiler/bound_proof.rv
COMPILER_SOURCES += bootstrap/declarations.rs bootstrap/constructor_checks.rs bootstrap/flow.rs bootstrap/calls.rs \
    bootstrap/literals.rs bootstrap/interpolation.rs bootstrap/patterns.rs bootstrap/pattern_types.rs \
    bootstrap/list_patterns.rs bootstrap/pattern_matrix.rs bootstrap/coverage.rs bootstrap/inference.rs \
    bootstrap/semantic_types.rs bootstrap/shape_adapter.rs bootstrap/collection_literals.rs bootstrap/sets.rs \
    core/seq/seq.rv
COMPILER_SOURCES += core/lantern/lantern_collision.rv core/lantern/lantern_rect.rv core/lantern/lantern_grid.rv \
    core/lantern/lantern_mesh.rv core/lantern/lantern_movement.rv core/tween/tween.rv
COMPILER_SOURCES += core/lantern/lantern_camera.rv
COMPILER_SOURCES += bootstrap/playground_export.rs bootstrap/workspace.rs $(wildcard bootstrap/workspace/*.rs) \
    bootstrap/frontend.rs bootstrap/type_report.rs bootstrap/incremental.rs bootstrap/lockfile.rs \
    bootstrap/package_scope.rs bootstrap/library.rs compiler/escapes.rv \
    bootstrap/format.rs
COMPILER_SOURCES += bootstrap/testing.rs bootstrap/test_time.rs bootstrap/benchmark.rs bootstrap/test_assertions.rs \
    bootstrap/source_sites.rs bootstrap/test_coverage.rs bootstrap/test_hits.rs bootstrap/named_arguments.rs
COMPILER_SOURCES += bootstrap/sdk.rs bootstrap/update.rs install.sh install.ps1
COMPILER_SOURCES += bootstrap/watch.rs bootstrap/play.rs bootstrap/preview_tests.rs web/preview.html $(wildcard \
    bootstrap/starter_tests/*.rv)
COMPILER_SOURCES += bootstrap/modules.rs bootstrap/symbols.rs bootstrap/methods.rs bootstrap/implementations.rs \
    bootstrap/function_values.rs bootstrap/constraints.rs bootstrap/supertraits.rs bootstrap/obligations.rs
COMPILER_SOURCES += bootstrap/type_aliases.rs bootstrap/layout.rs bootstrap/layout_bindings.rs bootstrap/standard_types.rs \
    bootstrap/type_requirements.rs bootstrap/catalog_index.rs bootstrap/standard.api bootstrap/records.api \
    bootstrap/library_types.api
COMPILER_SOURCES += bootstrap/syntax_seed.rs bootstrap/driver_seed.rs bootstrap/benchmark_seed.rs bootstrap/check_options.rs
COMPILER_SOURCES += bootstrap/dependencies.rs bootstrap/ir.rs bootstrap/expression_ir.rs bootstrap/locals.rs bootstrap/local_table.rs \
    bootstrap/integers.rs bootstrap/clauses.rs bootstrap/cleanup.rs bootstrap/closure_types.rs bootstrap/generics.rs \
    bootstrap/trait_types.rs bootstrap/associated_types.rs bootstrap/recovery.rs
COMPILER_SOURCES += $(wildcard bootstrap/lsp/*.rs) bootstrap/lsp/catalog.api bootstrap/lsp/reference.css \
    bootstrap/lsp/reference.js

# RustV implementations and type declarations embedded in the compiler.
COMPILER_SOURCES += core/lantern/lantern_clock.rv core/lantern/lantern_rhythm.rv
COMPILER_SOURCES += core/lantern/lantern_scene.rv core/lantern/lantern_motion.rv core/lantern/lantern_animation.rv
COMPILER_SOURCES += core/lantern/lantern_burst.rv core/lantern/lantern_sparks.rv
COMPILER_SOURCES += core/lantern/lantern_terrain.rv core/editing/editing.rv
COMPILER_SOURCES += core/unicode/unicode.rv
COMPILER_SOURCES += core/graph/graph.rv
COMPILER_SOURCES += core/tracing/tracing.rv core/json/json_string.rv
COMPILER_SOURCES += core/algorithms/algorithms.rv core/parallel/parallel.rv core/streams/streams.rv
COMPILER_SOURCES += core/avi/avi.rv core/bigdecimal/bigdecimal.rv core/calendar/calendar.rv core/case/case.rv
COMPILER_SOURCES += core/cbor/cbor.rv core/crc/crc.rv core/cron/cron.rv
COMPILER_SOURCES += core/devicetree/devicetree.rv core/diff/diff.rv core/fuzzy/fuzzy.rv
COMPILER_SOURCES += core/humanize/humanize.rv core/multiboot/multiboot.rv core/packet/packet.rv
COMPILER_SOURCES += core/psf/psf.rv core/semver/semver.rv core/sketch/sketch.rv
COMPILER_SOURCES += core/tar/tar.rv
COMPILER_SOURCES += core/binary/binary.rv
COMPILER_SOURCES += core/ranges/ranges.rv
COMPILER_SOURCES += core/iter/iter.rv
COMPILER_SOURCES += core/matrix/matrix.rv
COMPILER_SOURCES += core/initrd/initrd.rv core/initrd/cpio.rv
COMPILER_SOURCES += core/physics/physics.rv core/physics/physics_contacts.rv core/physics/physics_solver.rv
COMPILER_SOURCES += core/autodiff/autodiff.rv core/tensor/autodiff_ops.rv core/tensor/autodiff_recurrent.rv core/autodiff/autodiff_lora.rv
COMPILER_SOURCES += core/safetensors/safetensors.rv core/json/json_literal.rv
COMPILER_SOURCES += core/multipart/multipart.rv
COMPILER_SOURCES += core/sse/sse.rv
COMPILER_SOURCES += core/parquet/parquet.rv core/packed/packed.rv
COMPILER_SOURCES += core/sensors/sensors.rv core/arduino/sensors_trace.rv
COMPILER_SOURCES += core/decimal/decimal.rv
COMPILER_SOURCES += core/datagrid/datagrid.rv core/datagrid/datagrid_edits.rv
COMPILER_SOURCES += core/tokenizer/tokenizer.rv
COMPILER_SOURCES += core/transformer/transformer.rv core/transformer/transformer_lora.rv core/transformer/transformer_batch.rv
COMPILER_SOURCES += core/http_stream/http_stream.rv core/time/civil_calendar.rv core/time/utc.rv core/http/http_date.rv \
    core/http/http_content.rv core/http/http_response.rv core/http/http_tus.rv
COMPILER_SOURCES += core/dsp/dsp.rv
COMPILER_SOURCES += core/plot/plot.rv
COMPILER_SOURCES += core/strokes/strokes.rv core/syntax/syntax_tree.rv
COMPILER_SOURCES += core/vision/vision.rv
COMPILER_SOURCES += core/atlas/atlas.rv
COMPILER_SOURCES += core/fat/fat.rv core/uefi/fat_tables.rv
COMPILER_SOURCES += core/disk/disk.rv core/uefi/disk_tables.rv
COMPILER_SOURCES += core/buffer/buffer.rv
COMPILER_SOURCES += core/elf/elf.rv
COMPILER_SOURCES += core/pe/pe.rv
COMPILER_SOURCES += core/uefi/uefi.rv core/uefi/uefi_serial.rv core/uefi/uefi_ata.rv core/uefi/uefi_virtio.rv core/uefi/uefi_io.rv \
    core/uefi/uefi_timer.rv core/uefi/uefi_events.rv core/uefi/uefi_fault.rv core/uefi/uefi_link.rv
COMPILER_SOURCES += core/arduino/arduino.rv core/arduino/arduino_records.rv core/arduino/arduino_blocks.rv \
    core/arduino/arduino_control.rv core/arduino/arduino_avr.rv core/arduino/arduino_pins.rv core/arduino/avr_settings.rv
COMPILER_SOURCES += core/firmware/firmware.rv
COMPILER_SOURCES += core/source/source.rv
COMPILER_SOURCES += core/modbus/modbus.rv core/modbus/modbus_gateway.rv
COMPILER_SOURCES += core/mqtt/mqtt.rv
COMPILER_SOURCES += core/wire/wire.rv
COMPILER_SOURCES += core/devices/devices.rv
COMPILER_SOURCES += core/encoding/encoding.rv core/bytes/encoding_sync.rv
COMPILER_SOURCES += core/html/html.rv
COMPILER_SOURCES += core/webapp/webapp.rv core/webapp/webapp_service.rv core/webapp/webapp_coding.rv \
    core/webapp/webapp_json.rv core/webapp/webapp_document.rv core/webapp/webapp_room.rv core/json/json_string.rv
COMPILER_SOURCES += core/ui/ui.rv core/ui/ui_view.rv core/ui/ui_overlay.rv core/ui/ui_canvas.rv core/ui/ui_input.rv core/ui/ui_display.rv
COMPILER_SOURCES += core/layout/layout.rv
COMPILER_SOURCES += core/forms/forms.rv core/forms/forms_review.rv core/forms/forms_design.rv core/forms/forms_pages.rv core/forms/forms_draft.rv
COMPILER_SOURCES += core/navigation/navigation.rv
COMPILER_SOURCES += core/neural/neural.rv
COMPILER_SOURCES += core/tensor/tensor.rv core/tensor/tensor_quantized.rv core/tensor/tensor_spatial.rv core/tensor/tensor_views.rv core/tensor/tensor_sparse.rv core/tensor/tensor_attention.rv core/tensor/tensor_vectors.rv
COMPILER_SOURCES += core/numeric/numeric.rv
COMPILER_SOURCES += core/stats/stats.rv core/stats/stats_series.rv
COMPILER_SOURCES += core/grid/grid.rv
COMPILER_SOURCES += core/collections/collections.rv
COMPILER_SOURCES += core/hdf5/hdf5.rv core/history/history.rv
COMPILER_SOURCES += core/music/music.rv core/music/notes.rv
COMPILER_SOURCES += core/geo/geo.rv core/pcm/pcm.rv
COMPILER_SOURCES += core/resample/resample.rv
COMPILER_SOURCES += core/random/random.rv core/random/random_draw.rv core/random/seeded.rv
COMPILER_SOURCES += core/math/math.rv core/math/elementary.rv core/math/angles.rv core/text/math_text.rv core/url/url.rv core/url/url_address.rv
COMPILER_SOURCES += $(wildcard core/native/native_*.rv) \
    core/compression/deflate.rv core/compression/inflate.rv core/raster/raster_binary.rv core/raster/raster_png_blocks.rv \
    core/raster/raster_photo_blocks.rv $(wildcard core/raster/jpeg/*.rv core/raster/webp/*.rv)
COMPILER_SOURCES += core/text/text.rv core/text/text_case.rv core/text/text_views.rv core/text/text_segments.rv core/text/text_ranges.rv core/text/text_storage.rv core/text/decimal_parse.rv \
    core/text/decimal_shortest.rv core/text/text_decimal.rv core/text/unicode_case.bin \
    core/unicode/LICENSE.unicode.txt
BYTE_SOURCES := core/bytes/bytes.rv core/bytes/byte_search.rv core/bytes/byte_runs.rv core/bytes/byte_segments.rv \
    core/bytes/utf8_decode.rv core/bytes/utf8_text.rv core/bytes/utf8_convert.rv
COMPILER_SOURCES += $(BYTE_SOURCES)
# The seed compiler emits synchronous modules before the native importer exists.
VALUE_SEEDS := zip_members bounds_host error_host host_sha256_stream byte_storage byte_segments byte_pairs text_storage text_segments \
    iter_types seq_types stats_types text_types
COMPILER_SOURCES += $(addprefix bootstrap/values/,$(addsuffix .rs,$(VALUE_SEEDS)))
COMPILER_SOURCES += bootstrap/spelling.rs bootstrap/constants.rs bootstrap/constant_bridge.rs bootstrap/lengths.rs \
    bootstrap/record_rules.rs
COMPILER_SOURCES += bootstrap/operations.rs core/runtime/error_context.rv core/error/error.rv \
    core/option/option.rv core/result/result.rv
COMPILER_SOURCES += tools/form_studio/layout.form $(wildcard tools/form_studio/*.rv tools/form_studio/designer/*.rv)
COMPILER_SOURCES += $(wildcard examples/starters/*.md) examples/web/harbor.rv examples/shape_classifier.rv \
    examples/database/lending.rv examples/iot/panel_meter.rv examples/os/boot_card.rv examples/arduino/blink.rv
COMPILER_SOURCES += bootstrap/starters.rs bootstrap/exercises.rs $(wildcard examples/lantern/*.rv \
    examples/lantern/*.json)
COMPILER_SOURCES += $(wildcard docs/tutorials/*.rv docs/tutorials/*.json docs/tutorials/ferry/* docs/tutorials/post/*)

# Bindings to generated RustV types are absent from the independent seed.
STAGED_COMPILER_SOURCES := $(COMPILER_SOURCES) bootstrap/closure_bindings.rs bootstrap/trace_binding.rs
STAGED_COMPILER_SOURCES += bootstrap/database.rs $(DATABASE_TOOL_SOURCES)

# RustV components translated during bootstrap.
COMPONENTS := $(sort $(wildcard compiler/*.rv))
MANIFEST_SOURCES := core/toml/toml.rv core/time/civil_calendar.rv core/toml/toml_scalars.rv \
    core/toml/toml_input.rv core/toml/toml_document.rv core/toml/toml_edit.rv tools/rust-import/dependency.rv
IMPORT_DOCUMENTS := $(MANIFEST_SOURCES) tools/rust-import/pack.rv tools/rust-import/workspace.rv \
	compiler/project_manifest.rv tools/rust-import/schema.rv
STAGE1 := build/scanner.rs
STAGE2 := build/scanner-stage2.rs

# Files shipped in the development SDK.
LIBRARIES := librustv_std.rlib librustv_modules.rlib librustv_audio.rlib librustv_parquet.rlib
SDK_LIBS := $(LIBRARIES) librustv_lantern.rlib librustv_visual_check.rmeta librustv_visual_check.rlib
SDK_GUIDES := $(PROJECT_NOTICES) core/color/LICENSE.color.txt core/math/LICENSE.math.txt core/syntax/LICENSE.syntax.txt core/unicode/LICENSE.unicode.txt \
    core/net/LICENSE.roots.txt core/time/LICENSE.zones.txt stdlib/sdl.lock $(wildcard stdlib/sdl/LICENSE*.txt) $(sort $(wildcard docs/*.md \
    docs/api/*.md docs/assets/*.png docs/tutorials/*.rv docs/tutorials/*/* docs/tutorials/*.json examples/*.rv \
    examples/ai/*.rv examples/ai/*.safetensors examples/ai/*.json examples/arduino/*.rv examples/os/*.rv \
    examples/os/*.rvp examples/iot/*.rv examples/web/*.rv examples/embedded/*.rv \
    examples/embedded/*.c examples/lantern/*.rv examples/lantern/*.json))
SDK_GUIDES += $(wildcard examples/lantern/*.rvat)
SDK_GUIDES += docs/assets/mark.svg tools/ide/rustv-studio.svg docs/assets/logos/README.md $(wildcard docs/assets/logos/*.svg)
STD_FLAGS := --extern rustv_std=build/librustv_std.rlib -L build -L build/stdlib-deps
GITBOX_PORT_FILES := $(wildcard ports/gitbox/*.rv ports/gitbox/examples/*.rv ports/gitbox/gui/*.rv \
    ports/gitbox/gui/*.desktop ports/gitbox/gui/icons/hicolor/*/apps/*.png ports/gitbox/storage/host/*.rv \
    ports/gitbox/storage/*.rv ports/gitbox/compat/*.rv ports/gitbox/compat/src/*.rv ports/gitbox/compat/tests/*.rv) \
    ports/gitbox/compat/Cargo.toml ports/gitbox/compat/Cargo.lock \
    $(wildcard ports/gitbox/README.md ports/gitbox/*/README.md ports/gitbox/*/*/README.md \
    ports/gitbox/gui/icons/hicolor/README.md ports/gitbox/gui/icons/hicolor/*/README.md \
    ports/gitbox/gui/icons/hicolor/*/apps/README.md) ports/gitbox/LICENSE stdlib/packages/gitbox_storage/Cargo.toml

# The bundled compiler, standalone tools and SDK share one system interface.
SYSTEM_BINDINGS := build/rustv_sys.rs $(addprefix build/rustv_sys_,$(addsuffix .rs,attributes linux open publish space))

# Track only the bootstrap files included by native_runtime.rs and runtime.rs.
# A frontend edit still regenerates the RustV modules below.
RUNTIME_SOURCES := $(addprefix bootstrap/,native_runtime.rs runtime.rs snapshot_file.rs system.rs \
    seed_executor.rs scalar.rs pure.rs value_types.rs map_serde.rs collections.rs sets.rs maps.rs slices.rs \
    sorting.rs exit_status.rs)
SDK_INPUTS := $(RUNTIME_SOURCES) $(wildcard stdlib/packages/*/Cargo.toml \
    stdlib/packages/*/*.rs) $(wildcard stdlib/*/Cargo.toml) \
    native/Cargo.toml stdlib/Cargo.toml stdlib/Cargo.lock \
    tools/build_std.py tools/prepare_libgit2.py $(wildcard tools/patches/libgit2-*.patch)
SDK_INPUTS += $(wildcard stdlib/git_driver/*.tar.xz) stdlib/git_driver/NOTICE.txt \
    stdlib/git_driver/zlib.h stdlib/git_driver/rustv_git_http.h stdlib/git_driver/rustv_git_regex.h
SDK_INPUTS += tools/prepare_aws_lc.py stdlib/aws_lc_driver/aws-lc.tar.xz \
    stdlib/aws_lc_driver/NOTICE.txt stdlib/aws_lc_driver/configuration.txt
SDK_INPUTS += bootstrap/native_test.rs bootstrap/native_host_test.rs bootstrap/native_build.rs

# Offline dependencies for the host and the importer.
RUST_HOST := $(shell rustc -vV | sed -n 's/^host: //p')
VENDOR_INPUTS := tools/vendor_sdk.py web/Cargo.lock web/console/Cargo.lock stdlib/Cargo.lock \
    tools/rust-import/Cargo.lock playground/Cargo.lock \
    ports/gitbox/compat/Cargo.lock stdlib/vendor/graphics.lock stdlib/vendor/crates.txt stdlib/vendor/retired.sha256 \
    $(wildcard stdlib/vendor/receipts.sha256 stdlib/vendor/*.crate)
IMPORT_INPUTS := $(wildcard tools/rust-import/src/*.rv bootstrap/importer/*.rs) \
    tools/rust-import/build.rv tools/rust-import/entry.rv tools/rust-import/Cargo.toml \
    tools/rust-import/Cargo.lock bootstrap/json.rs
IMPORT_INPUTS += build/import_manifest.rs build/native_builder.rs
LIBRARY_CODEC := bootstrap/library_files.rs bootstrap/values/zip_members.rs build/library_archive.rs build/compression.rs
IMPORT_INPUTS += $(LIBRARY_CODEC) bootstrap/values/host_sha256_stream.rs

# Modules built by the shared emit-module rule in mk/library.mk.
CORE_MODULES := $(addprefix build/,$(addsuffix .rs,algorithms arduino atlas autodiff avi bigdecimal binary buffer calendar case cbor cli collections crc cron \
    crypto csv_file cuid datagrid db decimal devices devicetree diff disk docopt dotenv dsp editing elf encoding \
    env error_context fat firmware forms fs fs_stream fuzzy geo git_exchange glob graph grid hdf5 history html http http_client \
    http_stream humanize ids initrd io iter json json_records layout log math matrix modbus mqtt mssql multiboot \
    multipart music mysql navigation net neural numeric object_id option packed packet parallel parquet pcm pe \
    physics plot postgres psf random random_native ranges regex resample result safetensors semver sensors seq \
    sketch source sse stats stats_table streams strokes syntax_tree tar task tensor terminal test time tokenizer \
    toml tracing transformer tween uefi ui unicode url uuid uuid_native vision webapp wire))
