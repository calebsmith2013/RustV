# SPDX-License-Identifier: GPL-3.0-only
"""Build a native driver with a precompiled, portable SDK for one or more targets."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
from project_notices import copy_project_notices
import subprocess
import tempfile
import tomllib

import lantern_interface
import platform_runtime
import rustv_sdl
import sdk_packages
import sqlite_source
from sdk_packages import core_source
import vendor_sdk
import prepare_aws_lc


ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
SUFFIX = ".exe" if os.name == "nt" else ""
LIBRARIES = {"rustv_std", "rustv_modules"}
# Primary emit-module targets. The full SDK also builds the HTTP server
# and SQL Server. Check both lists in tests/compiler/generated_sources.py.
CORE_MODULES = (
    "algorithms", "arduino", "atlas", "autodiff", "avi", "bigdecimal", "binary", "buffer", "calendar",
    "case", "cbor", "cli", "collections", "crc", "cron", "crypto", "csv_file", "cuid", "datagrid",
    "db", "decimal", "devices", "devicetree", "diff", "disk", "docopt", "dotenv", "dsp", "editing",
    "elf", "encoding", "env", "error_context", "fat", "firmware", "forms", "fs", "fs_stream",
    "fuzzy", "geo", "git_exchange", "glob", "graph", "grid", "hdf5", "history", "html", "http_client", "http_stream",
    "humanize", "ids", "initrd", "io", "iter", "json", "json_records", "layout", "log", "math",
    "matrix", "modbus", "mqtt", "multiboot", "multipart", "music", "mysql", "navigation", "net",
    "neural", "numeric", "object_id", "option", "packed", "packet", "parallel", "parquet", "pcm",
    "pe", "physics", "plot", "postgres", "psf", "random", "random_native", "ranges", "regex",
    "resample", "result", "safetensors", "semver", "sensors", "seq", "sketch", "source", "sse",
    "stats", "stats_table", "streams", "strokes", "syntax_tree", "tar", "task", "tensor",
    "terminal", "test", "time", "tokenizer", "toml", "tracing", "transformer", "tween", "uefi",
    "ui", "unicode", "url", "uuid", "uuid_native", "vision", "webapp", "wire",
)


def build_driver(output, env, host, stage):
    """Compile the bootstrap directly for the host, even for a foreign SDK."""
    command = ["rustc", "--edition=2021", "--target", host, "--crate-name", "rustv_portable_driver"]
    linker = env.get("CARGO_TARGET_" + host.upper().replace("-", "_") + "_LINKER")
    if linker:
        command += ["-C", f"linker={linker}"]
    if stage in ("seed", "stage1"):
        command += ["--cfg", "portable_sdk", "-Copt-level=2", "-Cstrip=debuginfo"]
        if stage == "stage1":
            command += ["--cfg", "rv_scanner", "--cfg", "rv_prebuilt"]
    elif stage != "bootstrap":
        raise ValueError(f"unknown compiler stage {stage}")
    # Keep the same cache policy as the rest of the host build. Separate
    # the two compiler configurations even when they target the same host.
    if env.get("CARGO_INCREMENTAL") == "1":
        cache = BUILD / "portable-driver" / host / stage
        command += ["-C", f"incremental={cache}"]
    subprocess.run([*command, "bootstrap/compiler.rs", "-o", output], cwd=ROOT, env=env, check=True)


def build_seed(seed, generated, env, host):
    """Use the Rust bootstrap to translate the portable seed's RustV digest."""
    bootstrap = generated / ("bootstrap" + SUFFIX)
    build_driver(bootstrap, env, host, "bootstrap")
    translate = source_emitter(bootstrap, generated, env)
    translate("seed_digests", sdk_packages.SHA256_SOURCES, "emit-sync")
    build_driver(seed, env, host, "seed")


def build_drivers(sdk, target, host, version, *, headless=False):
    commit = next(line.split()[1] for line in version.splitlines() if line.startswith("commit-hash: "))
    env = dict(os.environ, RUSTV_PORTABLE_TARGET=target, RUSTV_PORTABLE_HOST=host,
               RUSTV_RUSTC_COMMIT=commit)
    env.pop("RUSTV_TARGET_DIR", None)
    env.pop("RUSTV_INCREMENTAL_DIR", None)
    seed = sdk / ("rustv0" + SUFFIX)
    # Keep generated sources together for the importer and host libraries.
    generated = BUILD / "portable-generated" / host
    generated.mkdir(parents=True, exist_ok=True)
    build_seed(seed, generated, env, host)
    translate = source_emitter(seed, generated, env)
    generate_frontend(translate)
    generate_library(generated, translate, headless=headless,
                     prepare_importer=lambda: install_importer(sdk, host, env))
    build_driver(sdk / ("rustv1" + SUFFIX), env, host, "stage1")
    shutil.copy2(sdk / ("rustv1" + SUFFIX), sdk / ("rustv" + SUFFIX))
    return env


def source_emitter(seed, generated, env):
    """Generate modules beside one another and expose their paths to Cargo."""
    env["RUSTV_CORE_DIR"] = str(generated)

    def translate(name, sources, *mode):
        output = generated / (name + ".rs")
        if mode == ("project", "lower"):
            with output.open("wb") as target:
                subprocess.run([seed, *mode, *sources], cwd=ROOT, env=env, stdout=target, check=True)
        else:
            subprocess.run([seed, *mode, *sources, "-o", output], cwd=ROOT, env=env, check=True)
        env["RUSTV_" + name.upper() + "_RS"] = str(output)

    return translate


def manifest_sources():
    return [core_source(name) for name in (
        "toml", "civil_calendar", "toml_scalars", "toml_input", "toml_document", "toml_edit",
    )] + [ROOT / "tools/rust-import/dependency.rv"]


def generate_frontend(translate):
    """Sources used by the compiler and the minimal native runtime."""
    translate("scanner", sorted((ROOT / "compiler").glob("*.rv")), "emit-sync", "--inline")
    translate("manifest", manifest_sources(), "emit-sync", "--use-runtime", "crate::scanner")
    translate("sdk_image", [], "--emit-embedded-sdk")
    translate("mount_table", [core_source("mount_table")], "emit-sync")
    translate("unix_open", [core_source("unix_open")], "emit-sync", "--inline")
    translate("publish_policy", [core_source("temporary_unix"), core_source("unix_open")], "emit-sync", "--inline")


def generate_runtime(translate, prepare_importer):
    """Build the same executor, prelude and callbacks even for the core-only SDK."""
    # Generate the importer inputs before the first project lower. The
    # importer has its own runtime, independent of the compiler scanner.
    translate("native_builder", sorted((ROOT / "tools/native").glob("*.rv")), "emit-sync", "--inline")
    translate("import_manifest", [*manifest_sources(),
                                  ROOT / "tools/rust-import/pack.rv",
                                  ROOT / "tools/rust-import/workspace.rv",
                                  ROOT / "compiler/project_manifest.rv",
                                  ROOT / "tools/rust-import/schema.rv"], "emit-sync")
    translate("library_archive", sdk_packages.LIBRARY_ARCHIVE_SOURCES, "emit-sync")
    translate("compression", sdk_packages.COMPRESSION_SOURCES, "emit-sync", "--slices")
    prepare_importer()
    for name, source in sdk_packages.RUNTIME_HOST.items():
        translate(name, [source], "project", "lower")
    translate("task_blocking", [ROOT / "stdlib/modules/task/task_blocking.rv"], "project", "lower")
    translate("task_budget", [ROOT / "stdlib/modules/task/task_budget.rv"], "project", "lower")
    translate("task_children", [ROOT / "stdlib/modules/task/task_children.rv"], "project", "lower")
    translate("task_serial", [ROOT / "stdlib/modules/task/task_serial.rv"], "project", "lower")
    translate("task_timers", [ROOT / "stdlib/modules/task/task_timers.rv"], "project", "lower")
    translate("task_session", [ROOT / "stdlib/modules/task/task_session.rv"], "project", "lower")
    translate("task_replay", [ROOT / "stdlib/modules/task/task_replay.rv"], "project", "lower")
    translate("texture_pixels", [core_source("texture_channels"), core_source("texture_ppm")],
              "emit-sync", "--inline")
    translate("texture_png", [core_source(name) for name in (
        "deflate", "inflate", "raster_binary", "raster_png_blocks", "texture_png", "texture_write",
    )], "emit-sync", "--inline")
    translate("runtime_documents", [ROOT / "compiler/driver_json.rv", core_source("task_snapshot"),
                                    core_source("glb_file"), core_source("glb_mesh"), core_source("glb_vertex")],
              "emit-sync", "--inline")
    translate("ready_tasks", [core_source("ready_tasks")], "emit-sync", "--inline")
    translate("timer_queue", [core_source("timer_queue")], "emit-sync", "--inline")
    translate("blocking_jobs", [core_source("blocking_jobs")], "emit-sync", "--inline")
    translate("clock_session", [core_source("clock_session")], "emit-sync", "--inline")
    translate("child_jobs", [core_source("child_jobs")], "emit-module")


def generate_library(generated, translate, *, prepare_importer, headless=False):
    """Shared portable and native library inputs, in dependency order."""
    generate_runtime(translate, prepare_importer)
    for stem in ("shared_dispatch", "shared_signals", "shared_stream"):
        translate(stem, [core_source(stem)], "emit-sync", "--inline")
    translate("codec_buffers", [core_source("codec_buffers")], "emit-sync")
    translate("compression_api", [core_source("compression")], "emit-module")
    translate("compression_host", [ROOT / "stdlib/modules/compression/adapter.rv"], "project", "lower")
    translate("gzip_memory", [ROOT / "stdlib/modules/compression/gzip_memory.rv"], "project", "lower")
    for package in sdk_packages.NATIVE_PACKAGES:
        translate("pkg_" + package, [ROOT / "stdlib/packages" / package / "lib.rv"], "project", "lower")
    translate("rustv_temp_tests", [ROOT / "tests/programs/temporary/handles.rv"], "project", "lower")
    translate("rustv_temp_test_entropy", [ROOT / "tests/programs/temporary/entropy.rv"], "project", "lower")
    translate("socket_pair_tests", [ROOT / "tests/programs/runtime/socket_pair_tests.rv"], "project", "lower")
    for tests in sorted((ROOT / "tests/programs/packages").glob("*_tests.rv")):
        translate("pkg_" + tests.stem, [tests], "project", "lower")
    for stem, source in sdk_packages.PACKAGE_SUPPORT.items():
        translate(stem, [ROOT / source], "project", "lower")
    for name in ("engine", "canvas"):
        translate("host_" + name, [ROOT / "native/synchronous" / (name + ".rv")], "project", "lower")
        embedded = ROOT / "bootstrap/lantern" / (name + ".rs")
        if embedded.read_bytes() != (generated / ("host_" + name + ".rs")).read_bytes():
            raise RuntimeError(f"stale engine seed {embedded.name}, see bootstrap/lantern/README.md")
    calendar = [ROOT / "core/time/civil_calendar.rv", ROOT / "core/time/utc.rv"]
    translate("file_time", sdk_packages.FILE_TIME_SOURCES, "emit-sync")
    translate("directory_batch", sdk_packages.DIRECTORY_SOURCES, "emit-sync")
    for name in ("host_counters", "pressure_scope"):
        translate(name, [core_source(name), *sdk_packages.METRIC_SOURCES], "emit-sync")
    translate("file_identity", sdk_packages.IDENTITY_SOURCES, "emit-sync")
    for name, source in sdk_packages.TEMPORARY_HOST.items():
        translate(name, [source], "project", "lower")
    for name in ("tree_walk", "volume_roots", "windows_counters", "clock_state"):
        translate(name, [core_source(name)], "emit-sync")
    for name in CORE_MODULES:
        sources = [core_source(name)]
        if name == "cli":
            sources.extend(sorted((ROOT / "core/cli").glob("cli_*.rv")))
        if name == "crypto":
            sources.append(core_source("encoding_aes"))
        if name == "cuid":
            sources.extend([ROOT / "core/ids/cuid_state.rv", ROOT / "core/hash/sha3.rv"])
        if name == "url":
            sources.append(ROOT / "core/url/url_address.rv")
        if name == "uuid_native":
            sources.extend([ROOT / "core/uuid/uuid.rv", ROOT / "core/ids/uuid_clock.rv"])
        if name == "json":
            sources.extend(core_source(part) for part in ("record_values", "record_adapter", "json_encode"))
        if name == "toml":
            sources.append(ROOT / "core/time/civil_calendar.rv")
            sources.extend(ROOT / f"core/toml/toml_{part}.rv" for part in ("scalars", "input", "document", "edit", "tables"))
            sources.extend(core_source(part) for part in (
                "record_values", "toml_value", "toml_codec", "record_adapter", "toml_records",
            ))
        if name == "tracing":
            sources.append(ROOT / "core/json/json_string.rv")
        if name == "time":
            sources.extend(calendar)
            sources.append(ROOT / "core/time/zone_lookup.rv")
            sources.append(ROOT / "core/time/clock_read.rv")
        if name == "random":
            sources.append(ROOT / "core/random/random_host.rv")
        if name == "git_exchange":
            sources.append(ROOT / "core/git/git_route.rv")
        if name == "http_client":
            sources.append(ROOT / "core/http/http_cursor.rv")
        if name == "net":
            sources.append(ROOT / "core/net/net_tls.rv")
            sources.append(ROOT / "core/net/net_socket.rv")
            sources.append(ROOT / "core/net/net_lifetime.rv")
            sources.append(ROOT / "core/net/websocket_io.rv")
            sources.append(ROOT / "core/net/net_tds.rv")
        if name == "tensor":
            sources.append(ROOT / "core/tensor/tensor_quantized.rv")
            sources.append(ROOT / "core/tensor/tensor_spatial.rv")
            sources.append(ROOT / "core/tensor/tensor_views.rv")
            sources.append(ROOT / "core/tensor/tensor_sparse.rv")
            sources.append(ROOT / "core/tensor/tensor_attention.rv")
            sources.append(ROOT / "core/tensor/tensor_vectors.rv")
        if name == "autodiff":
            sources.append(ROOT / "core/tensor/autodiff_ops.rv")
            sources.append(ROOT / "core/tensor/autodiff_recurrent.rv")
            sources.append(ROOT / "core/autodiff/autodiff_lora.rv")
        if name == "transformer":
            sources.append(ROOT / "core/transformer/transformer_lora.rv")
            sources.append(ROOT / "core/transformer/transformer_batch.rv")
        if name == "disk":
            sources.append(ROOT / "core/uefi/disk_tables.rv")
        if name == "fat":
            sources.append(ROOT / "core/uefi/fat_tables.rv")
        if name == "uefi":
            sources.append(ROOT / "core/uefi/uefi_serial.rv")
            sources.append(ROOT / "core/uefi/uefi_ata.rv")
            sources.append(ROOT / "core/uefi/uefi_virtio.rv")
            sources.append(ROOT / "core/uefi/uefi_io.rv")
            sources.append(ROOT / "core/uefi/uefi_timer.rv")
            sources.append(ROOT / "core/uefi/uefi_events.rv")
            sources.append(ROOT / "core/uefi/uefi_fault.rv")
            sources.append(ROOT / "core/uefi/uefi_link.rv")
        if name == "forms":
            sources.append(ROOT / "core/forms/forms_review.rv")
            sources.append(ROOT / "core/forms/forms_design.rv")
            sources.append(ROOT / "core/forms/forms_pages.rv")
            sources.append(ROOT / "core/forms/forms_draft.rv")
        if name == "modbus":
            sources.append(ROOT / "core/modbus/modbus_gateway.rv")
        if name == "datagrid":
            sources.append(ROOT / "core/datagrid/datagrid_edits.rv")
        if name == "webapp":
            sources.append(ROOT / "core/webapp/webapp_service.rv")
            sources.append(ROOT / "core/webapp/webapp_coding.rv")
            sources.append(ROOT / "core/webapp/webapp_json.rv")
            sources.append(ROOT / "core/webapp/webapp_document.rv")
            sources.append(ROOT / "core/webapp/webapp_room.rv")
            sources.append(ROOT / "core/json/json_string.rv")
        if name in ("safetensors", "webapp"):
            sources.append(ROOT / "core/json/json_literal.rv")
        if name == "ui":
            sources.append(ROOT / "core/ui/ui_view.rv")
            sources.append(ROOT / "core/ui/ui_overlay.rv")
            sources.append(ROOT / "core/ui/ui_canvas.rv")
            sources.append(ROOT / "core/ui/ui_input.rv")
            sources.append(ROOT / "core/ui/ui_display.rv")
        if name == "initrd":
            sources.append(ROOT / "core/initrd/cpio.rv")
        if name == "sensors":
            sources.append(ROOT / "core/arduino/sensors_trace.rv")
        if name == "physics":
            sources.append(ROOT / "core/physics/physics_contacts.rv")
            sources.append(ROOT / "core/physics/physics_solver.rv")
        if name == "http_stream":
            sources.append(ROOT / "core/time/civil_calendar.rv")
            sources.append(ROOT / "core/time/utc.rv")
            sources.append(ROOT / "core/http/http_date.rv")
            sources.append(ROOT / "core/http/http_content.rv")
            sources.append(ROOT / "core/http/http_response.rv")
            sources.append(ROOT / "core/http/http_tus.rv")
        if name == "parquet":
            sources.extend(core_source(part) for part in
                           ("parquet_layout", "parquet_ipc", "parquet_plain", "parquet_footer",
                            "parquet_compact", "parquet_hint", "parquet_types",
                            "parquet_schema", "parquet_catalog",
                            "civil_calendar", "utc", "parquet_temporal",
                            "parquet_decode", "parquet_levels", "parquet_pages",
                            "parquet_values", "parquet_rows", "parquet_project",
                            "parquet_storage"))
        if name == "arduino":
            sources.extend([ROOT / "core/arduino/arduino_records.rv", ROOT / "core/arduino/arduino_blocks.rv", ROOT / "core/arduino/arduino_control.rv", ROOT / "core/arduino/arduino_avr.rv", ROOT / "core/arduino/arduino_pins.rv"])
        if name == "source":
            sources.extend(ROOT / "compiler" / part for part in ("scanner.rv", "integers.rv", "escapes.rv", "names.rv"))
        if name == "math":
            sources.append(ROOT / "core/math/elementary.rv")
            sources.append(ROOT / "core/math/angles.rv")
            sources.append(ROOT / "core/text/math_text.rv")
        if name == "db":
            sources.extend([core_source("db_schema"), core_source("db_schema_order")])
        if name in ("mysql", "postgres"):
            sources.extend([core_source("db_client"), core_source("db_text_protocol"), core_source(f"{name}_auth")])
        if name == "mysql":
            sources.append(core_source("mysql_rows"))
        if name == "music":
            sources.append(ROOT / "core/music/notes.rv")
        translate(name, sources, "emit-module", "--sdk-module", name)
    unicode_sources = [ROOT / "core/bytes/utf8_decode.rv"]
    unicode_sources += [ROOT / f"core/unicode/unicode_{part}.rv" for part in
                        ("properties", "grapheme", "words", "sentences", "views", "width", "columns", "normalize")]
    translate("unicode_text", unicode_sources, "emit-sync", "--export-runtime")
    translate("fs_read", [ROOT / "core/fs/fs_read.rv"], "emit-sync", "--use-runtime", "crate::fs_read")
    translate("io_read", [core_source("io_read"), core_source("io_prefix")], "emit-sync", "--use-runtime", "crate::io::read")
    translate("io_write", [core_source("io_write"), core_source("io_send")], "emit-sync", "--use-runtime", "crate::io::publish")
    translate("io_frame", [ROOT / "core/io/io_frame.rv"], "emit-sync", "--use-runtime", "crate::native_core::rustv")
    translate("error", [ROOT / "core/error/error.rv"], "emit-sync", "--use-runtime", "crate::error")
    urls = ("unicode_properties", "url_address", "url_parts", "url_number", "url_punycode",
            "url_idna", "url_host", "url_path", "url_value", "url_transport", "url_scope")
    translate("url_scope", [core_source(name) for name in urls], "emit-sync", "--use-runtime",
              "crate::unicode::shared::rustv")
    translate("tls_session", sorted((ROOT / "core/net").glob("session_*.rv")), "emit-sync", "--inline")
    translate("cert_policy", [core_source("civil_calendar"), *sorted((ROOT / "core/net").glob("cert_*.rv"))],
              "emit-sync", "--inline")
    translate("tls_material", [core_source("tls_material"), core_source("hpke_schedule"), core_source("tls_groups"), core_source("tls_frames"), core_source("tls_keys")], "emit-sync", "--inline")
    translate("tls_io", [core_source("tls_io"), core_source("web_roots"), core_source("trust_paths")], "emit-sync", "--inline")
    for binding in ("session", "unix", "windows"):
        translate(f"terminal_{binding}", [ROOT / f"native/terminal/{binding}.rv"], "project", "lower")
    translate("task_signal", [ROOT / "stdlib/modules/task/task_signal.rv"], "project", "lower")
    translate("task_set", [ROOT / "stdlib/modules/task/task_set.rv"], "project", "lower")
    translate("task_buffer", [ROOT / "stdlib/modules/task/task_buffer.rv"], "project", "lower")
    translate("task_gate", [ROOT / "stdlib/modules/task/task_gate.rv"], "project", "lower")
    translate("task_channels", [ROOT / "stdlib/modules/task/task_channels.rv"], "project", "lower")
    translate("task_jobs", [ROOT / "stdlib/modules/task/task_jobs.rv"], "project", "lower")
    translate("task_pool", [ROOT / "stdlib/modules/task/task_pool.rv"], "project", "lower")
    translate("task_cache", [ROOT / "stdlib/modules/task/task_cache.rv"], "project", "lower")
    translate("task_worker", [ROOT / "stdlib/modules/task/task_worker.rv"], "project", "lower")
    translate("task_clock", [ROOT / "stdlib/modules/task/task_clock.rv"], "project", "lower")
    translate("test_host", [ROOT / "stdlib/modules/test/adapter.rv"], "project", "lower")
    translate("task_error", [ROOT / "stdlib/modules/task/task_error.rv"], "project", "lower")
    translate("storage_host", [ROOT / "stdlib/modules/storage/adapter.rv"], "project", "lower")
    translate("command_modules", [ROOT / "stdlib/modules/command_modules.rv"], "project", "lower")
    for name in ("env", "syntax", "url"):
        translate(name + "_host", [ROOT / "stdlib/modules" / name / "adapter.rv"], "project", "lower")
    for part in ("adapter", "api", "events", "input", "model", "output",
                 "record_binding", "record_collections", "record_field", "record_pages", "record_values",
                 "replay", "serde", "tree", "typed", "value"):
        translate("json_" + part, [ROOT / "stdlib/modules/json" / (part + ".rv")], "project", "lower")
    translate("shared_modules", [ROOT / "stdlib/modules/shared_modules.rv"], "project", "lower")
    for name, adapter in (
            ("csv_format_host", "csv/format.rv"),
            ("csv_stream_host", "csv/stream.rv"),
            ("json_source_host", "json/source.rv"),
            ("record_nodes_host", "json/nodes.rv"),
            ("toml_values", "toml/values.rv"),
            ("json_snapshot_host", "json/snapshot.rv"),
            ("json_pages_host", "json/pages.rv"),
            ("json_stream_host", "json/stream.rv"),
            ("docopt_host", "docopt/adapter.rv"),
            ("stats_host", "stats/adapter.rv"),
            ("stats_population", "stats/population.rv"),
            ("series_host", "stats/series.rv"),
            ("table_host", "stats/table.rv"),
            ("unicode_host", "unicode/adapter.rv"),
            ("wav_host", "wav/adapter.rv"),
            ("archive_host", "archive/adapter.rv"),
            ("xml_host", "xml/adapter.rv"),
    ):
        translate(name, [ROOT / "stdlib/modules" / adapter], "project", "lower")
    for folder in ("adapters", "tasks"):
        for test in sorted((ROOT / "tests/programs/runtime" / folder).glob("*.rv")):
            translate("host_" + test.stem, [test], "project", "lower")
    for test in ("socket_io", "tcp_stream"):
        translate("host_" + test, [ROOT / "tests/programs/runtime/modules" / (test + ".rv")], "project", "lower")
    translate("rustv_modules_test_portable", [ROOT / "tests/programs/runtime/modules/portable.rv"], "project", "lower")
    for name in ("frame", "trust"):
        translate("android_" + name, [ROOT / "stdlib/android" / (name + ".rv")], "project", "lower")
    translate("rustv_modules", [ROOT / "stdlib/modules/lib.rv"], "project", "lower")
    translate("http_component", [ROOT / "stdlib/http_component.rv"], "project", "lower")
    translate("standalone", [ROOT / "stdlib/modules/standalone.rv"], "project", "lower")
    for name, source in sdk_packages.MODULE_HOST.items():
        translate(name, [source], "project", "lower")
    for name, source in sdk_packages.VALUE_HOST.items():
        translate(name, [source], "project", "lower")
        if name in sdk_packages.VALUE_SEEDS:
            seed = ROOT / "bootstrap/values" / (name + ".rs")
            if seed.read_bytes() != (generated / seed.name).read_bytes():
                raise RuntimeError(f"stale value seed {seed.name}, see bootstrap/values/README.md")
    translate("hash_compare", [ROOT / "stdlib/modules/hash/hash_compare.rv"], "project", "lower")
    translate("socket_ready", [ROOT / "stdlib/modules/platform/socket_ready.rv"], "project", "lower")
    translate("unix_process", [ROOT / "stdlib/modules/platform/unix_process.rv"], "project", "lower")
    translate("unix_poll", [ROOT / "stdlib/modules/platform/unix_poll.rv"], "project", "lower")
    for part in ("windows_poll", "windows_private", "windows_security"):
        translate(part, [ROOT / "stdlib/modules/platform" / (part + ".rv")], "project", "lower")
    translate("unix_host", [ROOT / "stdlib/modules/platform/unix_host.rv"], "project", "lower")
    translate("pipe_jobs", [ROOT / "stdlib/modules/platform/pipe_jobs.rv"], "project", "lower")
    for module, names in (("net", ("net_host", "socket_io", "tcp_stream", "tls_client", "tls_identity")), ("http", ("http_listener", "http_server"))):
        for name in names:
            translate(name, [ROOT / "stdlib/modules" / module / (name + ".rv")], "project", "lower")
    websocket = ("digest_blocks", "sha1", "websocket_upgrade", "websocket_frame")
    translate("websocket", [core_source(name) for name in websocket], "emit-sync")
    translate("stats_series", [ROOT / "core/stats/stats_series.rv"], "emit-sync", "--use-runtime",
              "crate::unicode::shared::rustv")
    scanner = ("utf8_decode", "json_string", "json_path", "json_scan", "json_raw", "json_pages", "json_stream", "storage", "storage_list",
               "json_value", "decimal_parse", "json_numbers", "json_parse", "json_typed", "json_access", "json_compact",
               "json_binding", "json_groups", "desktop_messages", "vault_json", "service_json",
               "replay_input", "replay_schema", "replay_checks", "replay_output", "replay_ticks",
               "storage_output", "worker_messages")
    host_scan = scanner[:scanner.index("desktop_messages")]
    translate("json_host_scan", [core_source(name) for name in host_scan if name not in ("storage", "storage_list")],
              "emit-sync", "--inline")
    translate("json_scan", [core_source(name) for name in scanner], "emit-sync", "--use-runtime",
              "crate::native_core::rustv")
    csv_sources = ("csv", "csv_columns", "byte_integer", "csv_cursor", "decimal_parse", "decimal_shortest", "csv_float", "csv_input", "csv_output")
    regex = ["byte_search", "utf8_decode", "regex_template", "regex_unicode", "regex_ranges", "regex_escape",
             "regex_class", "regex_groups", "regex_parse", "regex_program", "regex_assert", "regex_search",
             "regex_filter", "regex_runs", "regex_git", "regex_api", "regex_rewrite"]
    translate("regex_template", [core_source(name) for name in regex], "emit-sync", "--inline")
    translate("csv", [core_source(name) for name in csv_sources], "emit-sync", "--inline")
    digests = ("digest_blocks", "sha1", "sha1_api", "uuid_digest", "sha256", "sha256_api", "auth")
    translate("digests", [core_source(name) for name in digests], "emit-sync")
    translate("http_policy", [core_source(name) for name in
                              ("civil_calendar", "http_link", "http_request", "http_date", "http_retry", "trust_peer")], "emit-sync")
    colors = ("color", "color_spaces", "color_gradient", "color_distance", "color_names", "color_terminal", "color_parse", "color_format", "random_draw", "color_palette")
    translate("color", [core_source(name) for name in colors], "emit-sync")
    translate("color_host", [ROOT / "stdlib/modules/color/adapter.rv"], "project", "lower")
    translate("seeded", [ROOT / "core/random/random_draw.rv", ROOT / "core/random/seeded.rv"], "emit-sync")
    translate("bytes", [core_source(name)
                        for name in ("bytes", "byte_search", "byte_runs", "byte_segments", "utf8_decode", "utf8_text", "utf8_convert")], "emit-sync")
    translate("checksum", [ROOT / "core/compression/checksum.rv"], "emit-sync", "--slices")
    translate("task_state", [ROOT / "core/runtime/task_state.rv", ROOT / "core/runtime/task_schedule.rv", ROOT / "core/runtime/task_queue.rv"], "emit-sync", "--inline")
    translate("hash", [core_source(name) for name in ("hash", "blake3", "blake3_compress", "blake3_files", "hash_files", "hash_equal")],
              "emit-sync", "--inline")
    translate("local_page", [ROOT / "core/http/local_page.rv"], "emit-sync", "--inline")
    translate("local_listener", [core_source("local_listener")], "emit-module")
    syntax = ("utf8_decode", "syntax_lexer", "syntax_arena", "syntax_repair", "syntax_machine",
              "syntax_walk", "syntax_engine", "syntax_languages",
              "syntax_external", "syntax_cpp", "syntax_rust", "syntax_script", "syntax_python", "syntax_strings")
    translate("syntax_machine", [core_source(x) for x in syntax], "emit-sync", "--inline")
    translate("parquet_number", [core_source(part) for part in
              ("decimal_parse", "decimal_shortest", "parquet_number")], "emit-sync", "--inline")
    sqlite_source.prepare(generated)
    translate("sqlite_policy", [core_source("sqlite_policy")], "emit-sync")
    translate("sqlite_build", [core_source("native_tools"), core_source("sqlite_build")], "emit-sync", "--inline")
    translate("aws_lc_build", [core_source("native_tools"), core_source("aws_lc_build")], "emit-sync", "--inline")
    translate("pki_names", [core_source("pki_names"), core_source("url_address")], "emit-sync", "--inline")
    translate("pki_pem", [core_source("pki_pem")], "emit-sync", "--inline")
    translate("integer_digits", [core_source("integer_digits")], "emit-sync", "--inline")
    translate("matching_bytes", [core_source("byte_search"), core_source("matching_bytes")], "emit-sync", "--inline")
    translate("float_digits", [core_source(stem) for stem in ("decimal_parse", "decimal_shortest", "csv_float")],
              "emit-sync", "--inline")
    translate("buffer_window", [core_source("buffer_window")], "emit-sync", "--inline")
    translate("async_entry", [core_source("async_entry")], "emit-sync", "--inline")
    translate("identifier_ranges", [core_source("identifier_ranges")], "emit-sync", "--inline")
    translate("macro_tokens", [core_source("macro_tokens")], "emit-sync", "--inline")
    translate("pin_fields", [core_source("pin_fields")], "emit-sync", "--inline")
    for stem in ("record_signatures", "record_limits"):
        translate(stem, [core_source(stem)], "emit-sync", "--inline")
    translate("record_derive", [core_source("record_derive")], "emit-sync", "--inline")
    translate("input_cursor", [core_source("input_cursor")], "emit-sync", "--inline")
    translate("aws_lc_errors", [core_source("aws_lc_errors")], "emit-sync", "--inline")
    translate("zip_writer", sdk_packages.ZIP_SOURCES, "emit-sync")
    zstd = ("tables", "write", "bits", "literals", "read", "checksum", "frame", "pages")
    for name, source in (("snap", "snap/lib"), ("snap_raw", "snap/raw"),
                         ("zstd", "zstd/lib"), ("zstd_stream", "zstd/stream"),
                         ("zstd_blocks", "zstd/block_io"), ("zstd_bulk", "zstd/bulk"),
                         ("io_input_blocks", "modules/io/input_blocks"),
                         ("io_output_blocks", "modules/io/output_blocks")):
        translate(name, [ROOT / "stdlib" / (source + ".rv")], "project", "lower")
    translate("block_io", [core_source("io_prefix"), core_source("io_send")], "emit-sync")
    translate("zstandard", [ROOT / f"core/compression/zstd_{name}.rv" for name in zstd], "emit-sync", "--slices")
    translate("snappy", [ROOT / "core/compression/snappy.rv"], "emit-sync", "--slices")
    translate("native_core", [ROOT / "core/native/native_core.rv"], "emit-sync", "--export-runtime")
    translate("test_checks", [ROOT / "core/test/test_assertions.rv", ROOT / "core/test/test_fixtures.rv",
                              ROOT / "core/test/test_schedule.rv"], "emit-sync",
              "--use-runtime", "crate::native_core::rustv")
    translate("document", [ROOT / "core/document/document.rv"], "emit-sync",
              "--use-runtime", "crate::native_core::rustv")
    translate("desktop", [ROOT / "core/desktop/desktop.rv"], "emit-sync",
              "--use-runtime", "crate::native_core::rustv")
    translate("process", [ROOT / "core/runtime/process_io.rv", ROOT / "core/process/process.rv"], "emit-sync",
              "--use-runtime", "crate::native_core::rustv")
    translate("service", [ROOT / "core/runtime/service_policy.rv", ROOT / "core/service/service.rv"], "emit-sync",
              "--use-runtime", "crate::native_core::rustv")
    stats = ("stats_columns", "table_summary", "decimal_parse", "byte_integer", "stats_fields")
    translate("stats_columns", [core_source(name) for name in stats], "emit-sync",
              "--use-runtime", "crate::native_core::rustv")
    translate("glob_walk", [ROOT / "core/fs/glob_walk.rv", ROOT / "core/fs/glob_cursor.rv"],
              "emit-sync", "--use-runtime", "crate::native_core::rustv")
    for name in ("archive", "csv_index", "fsevents", "fs_lexical", "fs_paths", "fs_write", "inotify", "json_snapshot", "random_stream", "system", "vault", "wav", "watch_queue", "watch_snapshot", "watch_windows", "windows_arguments", "xml"):
        translate(name, [core_source(name)], "emit-sync", "--use-runtime",
                  "crate::native_core::rustv")
    if not headless:
        generate_graphics(generated, translate)


def generate_graphics(generated, translate):
    for name in ("qr", "raster"):
        translate(name + "_host", [ROOT / f"stdlib/modules/{name}/adapter.rv"], "project", "lower")
    translate("raster_filters", [ROOT / "stdlib/modules/raster/filters.rv"], "project", "lower")
    raster = ("raster", "raster_resize", "raster_format", "raster_qoi",
              "raster_binary", "raster_photo_blocks", "raster_photo",
              "raster_png_blocks", "raster_png", "raster_png_write", "raster_farbfeld", "raster_tga",
              "raster_pnm", "raster_dds", "raster_hdr", "raster_ico",
              "raster_gif", "raster_palette", "raster_gif_write", "raster_jpeg",
              "raster_jpeg_layout", "raster_jpeg_lossless", "raster_jpeg_tables", "raster_jpeg_dct", "raster_jpeg_scan",
              "raster_jpeg_pixels", "raster_jpeg_write", "raster_tiff", "raster_tiff_layout",
              "raster_lzw", "raster_tiff_write", "raster_webp", "raster_webp_prefix",
              "raster_webp_lossless", "raster_webp_transform", "raster_webp_codes", "raster_webp_write",
              "raster_vp8", "raster_vp8_modes", "raster_vp8_tables", "raster_vp8_frame",
              "raster_vp8_predict", "raster_vp8_transform", "raster_vp8_filter", "raster_vp8_pixels",
              "raster_exr", "raster_exr_header", "raster_exr_layout", "raster_exr_zip",
              "raster_exr_write", "raster_piz", "raster_exr_huffman", "raster_exr_b44",
              "raster_dwa", "raster_dwa_rules", "raster_dwa_groups", "raster_dwa_dct",
              "raster_avif", "raster_avif_boxes", "raster_av1_headers", "raster_av1_stream",
              "raster_av1_tiles", "raster_av1_transform", "raster_av1_coefficients", "raster_av1_range",
              "raster_av1_tables", "inflate", "deflate", "checksum",
              "gzip_read", "raster_svg", "raster_svg_colors", "raster_svg_css",
              "raster_svg_curve", "raster_svg_dashes", "raster_svg_draw", "raster_svg_edges",
              "raster_svg_filter", "raster_svg_filter_blend", "raster_svg_filter_blur", "raster_svg_filter_lighting",
              "raster_svg_filter_matrix", "raster_svg_filter_noise", "raster_svg_filter_pass", "raster_svg_filter_pixels",
              "raster_svg_filter_samples", "raster_svg_gradient", "raster_svg_layers", "raster_svg_markers",
              "raster_svg_matrix", "raster_svg_numbers", "raster_svg_paint", "raster_svg_palette",
              "raster_svg_path", "raster_svg_pattern", "raster_svg_scan", "raster_svg_shape",
              "raster_svg_stroke", "raster_svg_styles", "raster_svg_tokens", "raster_svg_xml")
    translate("raster", [core_source(name) for name in raster], "emit-sync", "--inline")
    qr = ("qr", "qr_data", "qr_ecc", "qr_grid", "qr_repair", "qr_decode",
          "qr_threshold", "qr_finder", "qr_groups", "qr_project", "qr_scan")
    translate("qr", [core_source(name) for name in qr], "emit-sync", "--inline")
    rustv_sdl.verify()
    kernels = sorted((rustv_sdl.PORT / "src").glob("*.rv"))
    kernels.extend(core_source(name) for name in ("mesh", "ink", "stamp"))
    api = [ROOT / "core/sdl" / f"sdl_{name}.rv" for name in (
        "time", "controls", "stream", "audio", "audio_stream", "audio_frames",
        "draw", "index", "pixels", "image", "blit")]
    translate("sdl_api", [*api, *kernels], "emit-sync", "--inline")
    for source in sorted((ROOT / "stdlib/modules/sdl").glob("*.rv")):
        translate("sdl_host_" + source.stem, [source], "project", "lower")
    translate("lantern", list(sdk_packages.lantern_sources()), "emit-module")
    items = (generated / "lantern.rs").read_bytes()
    (generated / "lantern.rs").write_bytes(b"use rustv_std::prelude::*;\n" + items)
    translate("lantern_api", sorted((ROOT / "native/lantern").glob("*.rv")), "emit-module")
    for source in lantern_interface.bindings(ROOT):
        translate("visual_" + source.stem, [source], "project", "lower")
    interface = lantern_interface.interface(ROOT, generated)
    (generated / "interface.rs").write_text("\n".join(interface), encoding="utf-8")


def cargo_events(manifest, directory, env, *options):
    if manifest == "stdlib/Cargo.toml":
        prepare_aws_lc.prepare(ROOT, Path(env["RUSTV_CORE_DIR"]), bundle=False)
    command = ["cargo", "build", "--manifest-path", manifest, "--locked", "--offline",
               "--config", BUILD / "vendor.toml",
               "--message-format=json-render-diagnostics", "--target-dir", directory, *options]
    for line in subprocess.check_output(command, cwd=ROOT, env=env, text=True).splitlines():
        yield json.loads(line)


def portable_packages():
    """Yield explicitly selectable names in a stable order for SDK callers."""
    yield from sorted(sdk_packages.PORTABLE)


def library_options(packages, *, target, data_libs=False, headless=False):
    """Select the same base Cargo features for the kit and any runtime extensions."""
    selected = [arg for name in sorted(packages) for arg in ("-p", name)]
    if not headless:
        selected.extend(["--features", "rustv_modules/graphics"])
    if data_libs:
        selected.extend(["--features", "rustv_modules/portable-data"])
    return selected


def install_libraries(sdk, target, env, packages, *, data_libs=False, headless=False):
    directory = BUILD / "portable-target"
    # Cargo puts final libraries in --target-dir, but may put their
    # dependencies in a separate target-specific build directory.
    roots = [directory / target]
    if env.get("CARGO_BUILD_BUILD_DIR"):
        roots.append((ROOT / env["CARGO_BUILD_BUILD_DIR"]).resolve() / target)
    deps = sdk / "stdlib-deps"
    deps.mkdir()
    versions = {}
    if packages:
        (sdk / "packages").mkdir()
    selected = library_options(packages, target=target, data_libs=data_libs, headless=headless)
    # Cargo reports host build dependencies alongside the target's libraries.
    # Only proc macros run on the host when compiling applications.
    for event in cargo_events("stdlib/Cargo.toml", directory, env, "-p", "rustv_modules",
                              *selected, "--no-default-features", "--target", target):
        if event["reason"] == "build-script-executed" and "-windows-" in target:
            # windows-targets exposes versioned import libraries through
            # rustc-link-search. They are not bundled inside its rlibs.
            for search in event["linked_paths"]:
                if search.startswith("native="):
                    directory_path = Path(search.removeprefix("native="))
                    for pattern in ("libwindows.*.a", "windows.*.lib"):
                        for file in directory_path.glob(pattern):
                            shutil.copy2(file, deps)
        if event["reason"] != "compiler-artifact":
            continue
        name = event["target"]["name"]
        for file in map(Path, event["filenames"]):
            if file.suffix == ".rlib" and any(file.is_relative_to(root) for root in roots):
                if name in LIBRARIES:
                    dest = sdk / f"lib{name}.rlib"
                elif name in packages:
                    dest = sdk / "packages" / f"lib{name}.rlib"
                else:
                    dest = deps / file.name
                    # Cargo's package ID is opaque. Use the declared version
                    # of this exact artifact, without storing source paths.
                    with Path(event["manifest_path"]).open("rb") as manifest:
                        version = tomllib.load(manifest)["package"].get("version")
                    if isinstance(version, str):
                        versions[file.name] = version
            elif "proc-macro" in event["target"]["kind"] and file.suffix in {".dll", ".so", ".dylib"}:
                dest = deps / file.name
            else:
                continue
            shutil.copy2(file, dest)
    with (deps / "rustv-crates.tsv").open("w", encoding="utf-8", newline="\n") as index:
        for file, version in sorted(versions.items()):
            print(file, version, sep="\t", file=index)
    for name in LIBRARIES:
        if not (sdk / f"lib{name}.rlib").is_file():
            raise RuntimeError(f"missing {name} for {target}")
    for name in packages:
        if not (sdk / "packages" / f"lib{name}.rlib").is_file():
            raise RuntimeError(f"missing SDK package {name} for {target}")


def install_lantern(pack, target, env):
    """Build Lantern core and the RustV-only interface for checks and isolated tests."""
    generated = Path(env["RUSTV_CORE_DIR"])
    rustc = ["rustc", "--edition=2021", "--target", target, "-L", pack,
             "-L", pack / "stdlib-deps", "--extern", f"rustv_std={pack / 'librustv_std.rlib'}",
             "--extern", f"rustv_modules={pack / 'librustv_modules.rlib'}"]
    library = pack / "librustv_lantern.rlib"
    subprocess.run([*rustc, "-Aunused", "-Anonstandard_style", "--crate-type=rlib",
                    "--crate-name=rustv_lantern", generated / "lantern.rs", "-o", library],
                   env=env, cwd=ROOT, check=True)
    subprocess.run([*rustc, "--crate-type=lib", "--crate-name=rustv_visual_check", "--emit=metadata,link",
                    "--extern", f"rustv_lantern={library}", generated / "interface.rs",
                    "--out-dir", pack], env=env, cwd=ROOT, check=True)


def install_importer(sdk, host, env):
    # Explicitly request the host even if Cargo defaults to a cross target.
    for event in cargo_events("tools/rust-import/Cargo.toml", BUILD / "portable-import",
                              env, "--target", host, "--release"):
        if event.get("executable") and event["target"]["name"] == "rustv-import":
            shutil.copy2(event["executable"], sdk)
            return
    raise RuntimeError("missing native Rust source importer")


ZIG_TARGETS = {
    "x86_64-apple-darwin", "aarch64-apple-darwin", "x86_64-pc-windows-gnu",
    "x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu",
    "x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl",
}


def install_zig_wrappers(sdk, target, env, native, *, prebuilt=False):
    # Keep CC, AR and RANLIB together. Some builds index the archive in a
    # separate step. A host ranlib can damage an otherwise valid target archive.
    generated = BUILD / "portable-generated" / target
    generated.mkdir(parents=True, exist_ok=True)
    for tool in ("cc", "ar", "ranlib"):
        wrapper = generated / (f"{target}-{tool}" + SUFFIX)
        shutil.copy2(native, wrapper)
        if tool == "cc" or not prebuilt:
            # Keep a moved Zig kit usable for native projects with C inputs.
            # Prebuilt runtime packs remove the temporary linker after setup.
            shutil.copy2(wrapper, sdk)
        if tool == "cc":
            # Cargo also links target
            # cdylibs (for example zune-jpeg) while preparing the rlibs.
            # Never send host build scripts or proc macros to a foreign linker.
            if target != env["RUSTV_PORTABLE_HOST"]:
                key = "CARGO_TARGET_" + target.upper().replace("-", "_") + "_LINKER"
                # Zig cc cannot forward rustc's -exported_symbols_list.
                # rustc resolves rust-lld from its host sysroot and selects
                # the Mach-O flavor, preserving cdylib export visibility.
                linker = "rust-lld" if target.endswith("-apple-darwin") else str(wrapper)
                if prebuilt and target == "aarch64-unknown-linux-gnu" and key not in env:
                    # Zig 0.14.1 does not accept rustc's Cortex-A53 linker
                    # option through its cc frontend. Preserve it in LLD.
                    shim = generated / ("rust-lld" + SUFFIX)
                    shutil.copy2(native, shim)
                    sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"],
                                                          env=env, text=True).strip())
                    env["RUSTV_SETUP_LLD"] = str(sysroot / "lib/rustlib" / env["RUSTV_PORTABLE_HOST"]
                                                 / "bin" / ("rust-lld" + SUFFIX))
                    env["RUSTV_SETUP_LIBS"] = str(sdk / "runtime")
                    linker = str(shim)
                env.setdefault(key, linker)
        env[tool.upper() + "_" + target.replace("-", "_")] = str(wrapper)


def embed_tools(sdk, host, targets, zig, cargo=False):
    """Copy installed components from a single sysroot, without rustup proxies."""
    tools = sdk / "toolchain"
    sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    manifests = sysroot / "lib/rustlib"
    components = [f"rustc-{host}", *(f"rust-std-{triple}" for triple in sorted({host, *targets}))]
    if cargo:
        components.append(f"cargo-{host}")
    for name in components:
        manifest = manifests / ("manifest-" + name)
        if not manifest.is_file():
            raise RuntimeError(f"--embed-tools needs rustup component manifests, missing {manifest}")
        for line in manifest.read_text(encoding="utf-8").splitlines():
            kind, _, path = line.partition(":")
            relative = Path(path)
            if (kind != "file" or not relative.parts or relative.anchor or ".." in relative.parts
                    or not (sysroot / relative).resolve().is_relative_to(sysroot.resolve())):
                raise RuntimeError(f"unsupported component entry in {manifest}: {line}")
            dest = tools / "rust" / relative
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(sysroot / relative, dest)
    if zig:
        binary = Path(shutil.which(os.environ.get("ZIG", "zig"))).resolve()
        source = binary.parent
        if not (source / "lib/std/std.zig").is_file() or not (source / "LICENSE").is_file():
            raise RuntimeError("embedding Zig needs an unpacked distribution with lib and LICENSE")
        dest = tools / "zig"
        dest.mkdir()
        shutil.copy2(binary, dest / ("zig" + SUFFIX))
        shutil.copy2(source / "LICENSE", dest)
        shutil.copytree(source / "lib", dest / "lib", symlinks=True)


def runtime_targets(use_zig, prebuilt):
    # On ARM64 Linux rustc passes --fix-cortex-a53-843419 to cc even
    # for application links. Zig 0.14.1 only handles it in LLD. Stage
    # Zig's startup and runtime files for that target in both modes.
    return set(use_zig) if prebuilt else use_zig & {"aarch64-unknown-linux-gnu"}


def write_manifest(pack, target, version, *, prebuilt=False, data_libs=False, host_rust=False,
                   headless=False):
    shutil.copy2(ROOT / "VERSION", pack)
    with (pack / "sdk.version").open("w", encoding="utf-8") as manifest:
        manifest.write(version)
        print(f"target: {target}", file=manifest)
        if headless:
            print("headless", file=manifest)
        if data_libs:
            print("data-libs", file=manifest)
        if prebuilt:
            print("prebuilt-runtime", file=manifest)
            if host_rust:
                print("host-toolchain", file=manifest)
        print("portable", file=manifest)
        for file in sorted([*pack.glob("lib*.rlib"), *pack.glob("lib*.rmeta"),
                            *pack.glob("packages/lib*.rlib"), *pack.glob("runtime/*")]):
            with file.open("rb") as source:
                digest = hashlib.file_digest(source, "sha256").hexdigest()
            print(f"{digest}  {file.relative_to(pack).as_posix()}", file=manifest)


def main():
    version = subprocess.check_output(["rustc", "-vV"], text=True)
    host = next(line.split()[1] for line in version.splitlines() if line.startswith("host: "))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release-packages", action="store_true",
                        help="include the packages selected for native release archives")
    parser.add_argument("--target", action="append", metavar="TRIPLE",
                        help="repeat for a multi-target SDK, defaults to the host")
    parser.add_argument("--package", action="append", metavar="NAME", default=[],
                        help="include a portable workspace SDK package")
    parser.add_argument("--data-libs", action="store_true",
                        help="precompile Serde, JSON, Tokio and the RustV SQLite driver for Rust hosts")
    parser.add_argument("--headless", action="store_true",
                        help="omit QR, raster, SDL and Lantern libraries from every target")
    zig = parser.add_mutually_exclusive_group()
    zig.add_argument("--zig", action="store_true", help="use Zig for every selected target")
    zig.add_argument("--prebuilt-runtime", action="store_true",
                     help="use Zig at setup, carry rustc, LLD and prebuilt runtime inputs")
    zig.add_argument("--zig-target", action="append", default=[], metavar="TRIPLE",
                     help="use Zig for this selected target only, repeatable")
    parser.add_argument("--output", type=Path, help="new SDK directory")
    parser.add_argument("--embed-tools", action="store_true",
                        help="copy the rustup backend, target std and any selected Zig distribution")
    parser.add_argument("--embed-cargo", action="store_true",
                        help="include the matching Cargo component with --embed-tools")
    args = parser.parse_args()
    if args.embed_cargo and not (args.embed_tools or args.prebuilt_runtime):
        parser.error("--embed-cargo requires --embed-tools or --prebuilt-runtime")
    packages = set(args.package)
    if args.release_packages:
        packages.update(sdk_packages.RELEASE)
    unknown = packages.difference(portable_packages())
    if unknown:
        parser.error("unavailable portable SDK package(s): " + ", ".join(sorted(unknown)))
    targets = args.target or [host]
    supported = subprocess.check_output(["rustc", "--print", "target-list"], text=True).splitlines()
    if len(set(targets)) != len(targets):
        parser.error("duplicate target")
    for target in targets:
        if target not in supported:
            parser.error(f"unknown Rust target {target!r}")
        libdir = subprocess.check_output(["rustc", "--target", target, "--print", "target-libdir"],
                                         text=True).strip()
        if not any(Path(libdir).glob("libstd-*.rlib")):
            parser.error(f"install the target standard library for {target}")
    if args.prebuilt_runtime and not set(targets) <= platform_runtime.TARGETS.keys():
        parser.error("prebuilt runtimes support x86-64 and ARM64 Linux GNU and macOS, and x86-64 Windows GNU")
    use_zig = set(targets if args.zig or args.prebuilt_runtime else args.zig_target)
    if not use_zig <= set(targets) & ZIG_TARGETS:
        parser.error("each Zig target must be selected and supported by the Zig adapter")
    if use_zig and not shutil.which(os.environ.get("ZIG", "zig")):
        parser.error("install Zig on PATH or set ZIG to its executable")
    runtimes = runtime_targets(use_zig, args.prebuilt_runtime)
    embed = args.embed_tools or args.prebuilt_runtime
    many = len(targets) > 1
    default = host if many else targets[0]
    output = (args.output or BUILD / "portable" / ("multi" if many else default)).absolute()
    if output.exists() or output.is_symlink():
        parser.error(f"choose a new SDK directory, {output} already exists")
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".portable-", dir=output.parent) as directory:
        work = Path(directory)
        sdk = work / "sdk"
        sdk.mkdir()
        vendor_sdk.prepare(BUILD)
        base = build_drivers(sdk, default, host, version, headless=args.headless)
        for name in ("native_pack.py", "native_pack.rv", "native_libraries.py", "native_test.rv"):
            shutil.copy2(ROOT / "tools" / name, sdk / name)
        for folder in ("ai", "arduino", "iot", "os", "web"):
            destination = sdk / "examples" / folder
            destination.mkdir(parents=True)
            for source in (ROOT / "examples" / folder).glob("*.rv"):
                shutil.copy2(source, destination)
        for schema in (ROOT / "examples/os").glob("*.rvp"):
            shutil.copy2(schema, sdk / "examples/os")
        for asset in ("ink.safetensors", "ink_pad.json", "flags.safetensors", "flag_lab.json",
                      "ribbons.safetensors", "windpost.json", "loupe.safetensors"):
            shutil.copy2(ROOT / "examples/ai" / asset, sdk / "examples/ai")
        shutil.copy2(ROOT / "examples/shape_classifier.rv", sdk / "examples")
        copy_project_notices(sdk)
        shutil.copy2(ROOT / "core/color/LICENSE.color.txt", sdk)
        shutil.copy2(ROOT / "core/math/LICENSE.math.txt", sdk)
        shutil.copy2(ROOT / "core/syntax/LICENSE.syntax.txt", sdk)
        shutil.copy2(ROOT / "core/unicode/LICENSE.unicode.txt", sdk)
        shutil.copy2(ROOT / "core/net/LICENSE.roots.txt", sdk)
        shutil.copy2(ROOT / "core/time/LICENSE.zones.txt", sdk)
        if many:
            shutil.copy2(ROOT / "VERSION", sdk)
        if use_zig:
            wrapper = work / ("zig-adapter" + SUFFIX)
            subprocess.run(["rustc", "--edition=2021", "bootstrap/zig.rs", "-o", wrapper],
                           cwd=ROOT, check=True)
        for target in targets:
            pack = sdk / "targets" / target if many else sdk
            pack.mkdir(parents=True, exist_ok=True)
            env = base.copy()
            if target in runtimes:
                platform_runtime.install(pack, target, work, BUILD, ROOT, cargo=args.embed_cargo)
            if target in use_zig:
                install_zig_wrappers(pack, target, env, wrapper, prebuilt=target in runtimes)
            install_libraries(pack, target, env, packages, data_libs=args.data_libs,
                              headless=args.headless)
            if not args.headless:
                install_lantern(pack, target, env)
            if target in runtimes:
                (pack / (target + "-cc" + SUFFIX)).unlink()
                # Test the installed backend, including when the setup host
                # selects its own toolchain for Cargo build scripts.
                base.pop("CARGO_TARGET_" + target.upper().replace("-", "_") + "_LINKER", None)
            write_manifest(pack, target, version, prebuilt=target in runtimes,
                           data_libs=args.data_libs, host_rust=not embed, headless=args.headless)
        if runtimes:
            platform_runtime.install_notices(sdk, runtimes)
        if embed:
            embed_tools(sdk, host, targets, use_zig - runtimes, cargo=args.embed_cargo)
            base.pop("ZIG", None)
            base.pop("ZIG_LIB_DIR", None)
        # Check the same multi-target path used for application builds, but
        # never execute a foreign output. This also prepares the linker cache.
        subprocess.run([sdk / ("rustv1" + SUFFIX), "build", "--all-targets",
                        "--out-dir", work / "smoke", ROOT / "examples/word_count.rv",
                        "-o", "word_count"], env=base, check=True)
        sdk.rename(output)
    print(f"Built {host} driver for {', '.join(targets)} in {output}")


if __name__ == "__main__":
    main()
