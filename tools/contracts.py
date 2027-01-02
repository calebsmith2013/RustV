# SPDX-License-Identifier: GPL-3.0-only
"""Discover and run RustV contract suites against a source SDK."""
import argparse
from collections import Counter, defaultdict
from contextlib import contextmanager, nullcontext
from copy import copy
from datetime import datetime, timezone
from functools import lru_cache
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time

import contract_coverage
import prepare_libgit2
import contract_sites
import contract_kernels
import contract_adapters
import contract_winhttp
import contract_compute
import contract_winldap
import contract_windows
import contract_services
import docs_api
import lantern_package
from sdk_packages import CORE_PATHS, core_source

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build/contracts"
MAX_INT = (1 << 64) - 1
# Ignore comments and strings when counting explicit calls. Conservatively
# skip interpolations too. Only a call in a module's own suite counts.
NON_CODE = contract_coverage.NON_CODE
CASE = re.compile(r"^fn (test_\w+)\(\)", re.M)
DECLARATION = re.compile(r"^(?:(?:pub|export) )?fn (\w+)\b", re.M)
# Extra suites name their target explicitly. Incidental imports, including
# utilities used to construct test inputs, do not count toward that target.
EXTRA_MODULE_SUITES = {
    "stdlib.arduino_compile": ("arduino",),
    "stdlib.arduino_math": ("arduino",),
    "stdlib.atlas_inputs": ("atlas",),
    "stdlib.color_input": ("color",),
    "stdlib.compression": ("hash", "compression"),
    "stdlib.csv_records": ("csv",),
    "stdlib.db_schema": ("db",),
    "stdlib.filesystem": ("fs",),
    "stdlib.finite": ("bytes", "devices", "firmware", "forms", "http", "layout", "math", "modbus", "tensor", "ui"),
    "stdlib.fs_bounds": ("fs",),
    "stdlib.fs_lexical": ("fs",),
    "stdlib.watch_queue": ("fs",),
    "stdlib.fs_stream": ("fs",),
    "stdlib.net_tls": ("net",),
    "stdlib.git_build": ("git",),
    "stdlib.aws_lc_build": ("crypto",),
    "stdlib.input_cursor": ("bytes",),
    "stdlib.record_derive": ("json",),
    "stdlib.record_signatures": ("json",),
    "stdlib.record_limits": ("json",),
    contract_adapters.SHARED: ("task",),
    contract_adapters.RECORD_TRAITS: ("json",),
    contract_adapters.RECORD_MACROS: ("json",),
    "stdlib.shared_dispatch": ("task",),
    "stdlib.shared_signals": ("task",),
    "stdlib.shared_stream": ("task",),
    "stdlib.cert_policy": ("net",),
    "stdlib.tls_material": ("net",),
    "stdlib.session_flow": ("net",),
    "stdlib.session_wire": ("net",),
    "stdlib.macro_tokens": ("task",),
    "stdlib.pin_fields": ("task",),
    contract_adapters.PIN_PROJECTIONS: ("task",),
    "stdlib.identifier_ranges": ("unicode",),
    contract_adapters.IDENTIFIER: ("unicode",),
    "stdlib.async_entry": ("task",),
    contract_adapters.ASYNC_MACROS: ("task",),
    "stdlib.buffer_window": ("bytes",),
    contract_adapters.ASYNC_BYTES: ("bytes",),
    "stdlib.matching_bytes": ("bytes",),
    contract_adapters.BYTE_MATCHES: ("bytes",),
    "stdlib.integer_digits": ("json",),
    contract_adapters.INTEGER_TEXT: ("json",),
    contract_adapters.FLOAT_TEXT: ("json",),
    contract_adapters.JSON_HOST: ("json",),
    contract_adapters.BYTE_INPUT: ("bytes",),
    contract_adapters.ONCE_VALUE: ("bytes",),
    contract_adapters.SESSIONS: ("net",),
    contract_adapters.CERTIFICATES: ("net",),
    contract_adapters.TLS_PROVIDER: ("net",),
    contract_adapters.TLS_COMPARE: ("bytes",),
    contract_adapters.SECRET_MEMORY: ("bytes",),
    "stdlib.pki_names": ("net",),
    "stdlib.pki_pem": ("net",),
    contract_adapters.PKI: ("net",),
    contract_adapters.GIT_EXPORTS: ("git",),
    contract_adapters.FILE_WORKERS: ("encoding",),
    contract_adapters.TEXTURE: ("raster",),
    contract_adapters.VALUES: ("error", "math", "text"),
    contract_adapters.WIN_HOST: ("unicode",),
    contract_adapters.HOST_URL: ("url",),
    contract_adapters.CHANNEL: ("bytes",),
    contract_adapters.PCM: ("wav",),
    contract_adapters.PARQUET: ("parquet",),
    contract_adapters.CODECS: ("bytes",),
    contract_adapters.METRICS: ("math",),
    "stdlib.env_default": ("env",),
    contract_adapters.SOCKET: ("bytes",),
    contract_adapters.READY: ("bytes",),
    contract_adapters.SYSTEM: ("bytes",),
    contract_adapters.TEMPORARY: ("bytes",),
    contract_adapters.PIPES: ("bytes",),
    contract_adapters.PIPE_QUEUE: ("bytes",),
    contract_adapters.UNIX_HOST: ("math",),
    contract_adapters.PRIVATE: ("fs",),
    contract_adapters.BSD: ("fs",),
    contract_adapters.LOCAL: ("bytes", "encoding"),
    contract_adapters.COLUMNS: ("csv",),
    contract_adapters.WEB: ("bytes",),
    contract_adapters.WEB_AUTH: ("crypto",),
    "stdlib.https": ("http", "net", "mysql", "postgres"),
    "stdlib.http_cache": ("http",),
    "stdlib.http_content": ("http", "http_stream"),
    "stdlib.event_feed": ("sse", "http_stream"),
    "stdlib.http_fetch": ("http",),
    "stdlib.http_service": ("http",),
    "stdlib.http_store": ("http", "http_stream"),
    "stdlib.http_tus": ("http_stream",),
    "stdlib.json_limits": ("json",),
    "stdlib.json_roundtrip": ("json",),
    "stdlib.lzma2_chunks": ("compression",),
    "stdlib.math_bytes": ("math",),
    "stdlib.math_f32": ("math",),
    "stdlib.modbus_gateway": ("modbus",),
    "stdlib.mqtt_session": ("mqtt",),
    "stdlib.mssql": ("mssql", "net"),
    "stdlib.parquet_nested": ("parquet",),
    "stdlib.parquet_pages": ("parquet",),
    "stdlib.lora": ("autodiff", "transformer"),
    "stdlib.paged_decoder": ("tensor", "transformer"),
    "stdlib.quantized": ("tensor", "transformer"),
    "stdlib.raster_farbfeld": ("raster",),
    "stdlib.raster_tga": ("raster",),
    "stdlib.raster_pnm": ("raster",),
    "stdlib.raster_dds": ("raster",),
    "stdlib.raster_hdr": ("raster",),
    "stdlib.raster_ico": ("raster",),
    "stdlib.raster_gif": ("raster",),
    "stdlib.raster_jpeg": ("raster",),
    "stdlib.raster_tiff": ("raster",),
    "stdlib.raster_webp": ("raster",),
    "stdlib.raster_vp8": ("raster",),
    "stdlib.raster_exr": ("raster",),
    "stdlib.raster_piz": ("raster",),
    "stdlib.raster_dwa": ("raster",),
    "stdlib.raster_avif": ("raster",),
    "stdlib.raster_svg": ("raster",),
    "stdlib.raster_svg_filters": ("raster",),
    "stdlib.raster_svg_geometry": ("raster",),
    "stdlib.raster_svg_input": ("raster",),
    "stdlib.raster_png": ("raster",),
    "stdlib.raster_qoi": ("raster",),
    "stdlib.recurrent": ("autodiff",),
    "stdlib.regex_budget": ("regex",),
    "stdlib.sdl_audio": ("sdl",),
    "stdlib.sdl_controls": ("sdl",),
    "stdlib.sdl_drawing": ("sdl",),
    "stdlib.sdl_index": ("sdl",),
    "stdlib.sdl_pixels": ("sdl",),
    "stdlib.sdl_stream": ("sdl",),
    "stdlib.sdl_time": ("sdl",),
    "stdlib.sensor_trace": ("sensors",),
    "stdlib.stats_columns": ("stats",),
    "stdlib.stats_inputs": ("stats",),
    "stdlib.stats_series": ("stats",),
    "stdlib.storage_session": ("storage",),
    "stdlib.structured_text": ("csv", "json", "toml"),
    "stdlib.syntax_inputs": ("syntax",),
    "stdlib.tensor_quantized": ("tensor",),
    "stdlib.tensor_views": ("tensor",),
    "stdlib.tensor_sparse": ("tensor",),
    "stdlib.tensor_vectors": ("tensor", "safetensors"),
    "stdlib.autodiff_sparse": ("tensor", "autodiff"),
    "stdlib.spatial": ("tensor", "autodiff"),
    "stdlib.image_models": ("tensor", "autodiff"),
    "stdlib.text_decimal": ("text",),
    "stdlib.clock_read": ("time",),
    "stdlib.clock_virtual": ("time", "test"),
    "stdlib.time_zones": ("time",),
    "stdlib.ui_input": ("ui",),
    "stdlib.forms_review": ("forms",),
    "stdlib.forms_design": ("forms",),
    "stdlib.forms_draft": ("forms",),
    "stdlib.forms_pages": ("forms", "html", "ui"),
    "stdlib.datagrid_edits": ("datagrid",),
    "stdlib.webapp_room": ("webapp",),
    "stdlib.webapp_service": ("webapp",),
    "stdlib.ui_canvas": ("ui",),
    "stdlib.ui_view": ("ui",),
    "stdlib.url_inputs": ("url",),
    "stdlib.websocket": ("net",),
    "stdlib.vision_inputs": ("vision",),
}
# On-disk saves and temporary preview sessions exercise the same public
# module in separate programs. Preview settings are process-wide.
STORAGE_SUITES = {"stdlib.storage", "stdlib.storage_session"}
# A timeout applies to the entire linked program. Keep the three
# file-heavy Parquet suites independent of one another and their
# neighbors. The metadata suites still share their companion sources.
ISOLATED_SUITES = STORAGE_SUITES | {
    "stdlib.env", "stdlib.env_default", "stdlib.clock_virtual", "stdlib.task_inspection",
    "stdlib.parquet", "stdlib.parquet_nested", "stdlib.parquet_pages",
}
# The embedded and interpreted targets replace a few native operations.
# Count these bodies even on a partial run, separately from SDK exports.
TARGET_SOURCES = {
    "stdlib.adapters": ("encoding_sync", "source_playground", "disk_playground"),
    "stdlib.arduino_settings": ("avr_settings",),
    "stdlib.library_archive": ("library_archive",),
    # The engine recipe runs before the SDK exists. Its direct trials
    # exercise the same source as the native build adapter.
    "stdlib.git_build": ("git_build", "git_text", "git_sort", "git_queue", "git_zstream", "git_delta_write", "git_vector", "git_lines", "git_buffers", "git_strings", "git_codecs", "git_escape", "git_trailers", "git_date_parse", "git_signatures", "git_settings", "git_config_events", "git_refspec", "git_mailmap", "git_pool", "git_allocation", "git_runtime", "git_index_map", "git_options", "git_values", "git_backend", "git_divergence", "git_utility", "git_reflog", "git_refdb", "git_fetchhead"),
    "stdlib.aws_lc_build": ("aws_lc_build", "aws_lc_errors"),
    "stdlib.input_cursor": ("input_cursor",),
    "stdlib.record_derive": ("record_derive",),
    "stdlib.record_signatures": ("record_signatures",),
    "stdlib.record_limits": ("record_limits",),
    "stdlib.shared_dispatch": ("shared_dispatch",),
    "stdlib.shared_signals": ("shared_signals",),
    "stdlib.shared_stream": ("shared_stream",),
    "stdlib.cert_policy": tuple(Path(path).stem for path in contract_adapters.CERT_POLICY[1:]),
    "stdlib.session_flow": ("session_flow", "session_limits"),
    "stdlib.session_wire": ("session_wire", "session_credentials", "session_hello", "session_extensions",
                            "session_tickets", "session_retry", "session_negotiation"),
    "stdlib.tls_material": ("tls_material", "hpke_schedule", "tls_groups", "tls_frames", "tls_keys"),
    "stdlib.macro_tokens": ("macro_tokens",),
    "stdlib.pin_fields": ("pin_fields",),
    "stdlib.identifier_ranges": ("identifier_ranges",),
    "stdlib.async_entry": ("async_entry",),
    "stdlib.buffer_window": ("buffer_window",),
    "stdlib.matching_bytes": ("matching_bytes",),
    "stdlib.integer_digits": ("integer_digits",),
    "stdlib.pki_names": ("pki_names",),
    "stdlib.pki_pem": ("pki_pem",),
    "stdlib.sqlite": ("native_tools", "sqlite_build"),
}
# Link pure sources for helpers which normally run behind platform
# adapters or require very large files. Keep these out of the SDK tally.
PARQUET_METADATA = ("parquet_compact", "parquet_hint", "parquet_types")
# Compile the same transport and token readers for offline transaction
# tests and the aggregate budget check. No host or wire functions are stubbed.
TDS_CLIENT = ("db_client", "tds_rpc", "tds_rows", "tds_session", "tds_login", "tds_values")
COMPANIONS = {
    **TARGET_SOURCES,
    "stdlib.git_build": ("utf8_decode", "git_delta", "git_runs", "git_filters", "git_oid", "civil_calendar", "git_date_words", "git_wildmatch", *TARGET_SOURCES["stdlib.git_build"]),
    "stdlib.cert_policy": ("civil_calendar", *TARGET_SOURCES["stdlib.cert_policy"]),
    # Byte search is already measured in the SDK. Include its masks
    # in this fixture without classifying them as target-only helpers.
    "stdlib.matching_bytes": ("byte_search", *TARGET_SOURCES["stdlib.matching_bytes"]),
    "stdlib.adapters": (*TARGET_SOURCES["stdlib.adapters"], "utf8_decode", "utf8_text"),
    "stdlib.csv_cursor": ("csv", "csv_input", "csv_output", "csv_cursor"),
    "stdlib.db_budget": TDS_CLIENT,
    "stdlib.tds_session": TDS_CLIENT,
    "stdlib.net_tds": ("net_tds",),
    "stdlib.document": ("document",),
    "stdlib.desktop": ("desktop",),
    "stdlib.desktop_input": ("system",),
    "stdlib.digest_bytes": ("digest_blocks", "sha256"),
    "stdlib.dsp_frames": ("dsp",),
    "stdlib.fat_info": ("fat",),
    "stdlib.fs": ("fs",),
    "stdlib.fs_lexical": ("fs_lexical",),
    "stdlib.fs_policy": ("fs_paths", "fs_read", "fs_write"),
    "stdlib.fsevents": ("fsevents",),
    "stdlib.http_listener": ("local_page", "local_listener", "http_stream", "civil_calendar", "utc"),
    "stdlib.http_cursor": ("http_cursor",),
    "stdlib.http_serve": ("http_serve",),
    "stdlib.net_lifetime": ("net_lifetime",),
    "stdlib.websocket_io": ("websocket_io",),
    "stdlib.http_request": ("http_link", "http_request"),
    "stdlib.http_retry": ("civil_calendar", "http_date", "http_retry"),
    "stdlib.directory_batch": ("directory_batch", "entry_times", "unix_open"),
    "stdlib.tree_walk": ("tree_walk",),
    "stdlib.identity": ("file_identity", "temporary_unix", "unix_open"),
    "stdlib.ids_sequence": ("ids", "object_id"),
    "stdlib.inotify": ("inotify",),
    "stdlib.io_policy": ("io_read", "io_prefix"),
    "stdlib.library_archive": (
        *TARGET_SOURCES["stdlib.library_archive"], "zip_layout", "zip_writer", "zip_reader",
        "digest_blocks", "sha256", "sha256_api",
    ),
    "stdlib.math_f32": ("elementary",),
    "stdlib.palette": ("color", "color_spaces", "color_distance", "color_palette"),
    "stdlib.parquet_levels": ("parquet_compact", "parquet_levels", "parquet_pages"),
    "stdlib.parquet_metadata": PARQUET_METADATA,
    "stdlib.parquet_storage": (
        *PARQUET_METADATA, "parquet", "parquet_layout", "parquet_ipc",
        "parquet_schema", "parquet_rows", "parquet_storage",
    ),
    "stdlib.glob_collect": ("glob",),
    "stdlib.platform": ("archive", "glob_walk", "glob_cursor"),
    "stdlib.output_steps": ("io_write", "io_send"),
    "stdlib.io_frame": ("io_frame", "io"),
    "stdlib.random": ("random_stream",),
    "stdlib.qr_payload": ("qr_data", "qr_decode"),
    "stdlib.raster_svg_pixels": (
        "raster_svg_numbers", "raster_svg_colors", "raster_svg_paint", "raster_svg_filter_pixels",
        "raster_svg_matrix", "raster_svg_curve",
    ),
    # Exercise the browser byte budget and inject read/write failures
    # using the actual regex engine, without staging a real file.
    "stdlib.regex_budget": (
        "byte_search", "utf8_decode", "regex_template", "regex_unicode",
        "regex_ranges", "regex_escape", "regex_class", "regex_groups",
        "regex_parse", "regex_program", "regex_assert", "regex_search",
        "regex_filter", "regex_runs", "regex_git", "regex_api", "regex_rewrite",
    ),
    "stdlib.lfs": ("lfs_checkout",),
    # The Git suite calls private object readers as well as the public SDK.
    # Match the API inventory when a reader moves to its own source file.
    "stdlib.git": tuple(path.stem for module, path in docs_api.rustv_sources() if module == "git"),
    "stdlib.hash": ("hash_files",),
    "stdlib.postgres_bytes": ("postgres_auth",),
    "stdlib.process": ("process_io",),
    "stdlib.test": ("test_assertions",),
    "stdlib.test_schedule": ("test_schedule", "clock_session"),
    "stdlib.service": ("service_policy",),
    "stdlib.service_state": ("service_policy", "service"),
    "stdlib.host_counters": ("host_counters", "metric_text", "unix_open"),
    "stdlib.volume_roots": ("volume_roots",),
    "stdlib.windows_counters": ("windows_counters",),
    "stdlib.clock_state": ("clock_state",),
    "stdlib.mount_table": ("mount_table",),
    "stdlib.pressure_scope": ("pressure_scope", "unix_open"),
    "stdlib.sqlite": ("sqlite_policy", *TARGET_SOURCES["stdlib.sqlite"]),
    "stdlib.state_files": ("json_string", "json_scan", "json_raw", "json_typed",
                           "json_value", "json_parse", "json_numbers", "json_path",
                           "json_binding", "json_groups",
                           "replay_input", "replay_schema", "replay_checks", "replay_output", "replay_ticks",
                           "storage", "storage_output", "worker_messages",
                           "service_json", "vault_json", "json_pages", "json_snapshot", "json_compact",
                           "decimal_parse", "decimal_shortest", "csv_float"),
    "stdlib.system": ("desktop_messages", "json_string", "json_path"),
    "stdlib.tls_io": ("tls_io", "web_roots", "trust_paths", "trust_peer"),
    "stdlib.glb": ("glb_file", "glb_mesh", "glb_vertex"),
    "stdlib.ready_tasks": ("ready_tasks",),
    "stdlib.task_snapshot": ("task_snapshot",),
    "stdlib.codec_buffers": ("codec_buffers",),
    "stdlib.timer_queue": ("timer_queue",),
    "stdlib.task_policy": ("task", "task_state", "task_schedule", "task_queue", "blocking_jobs", "child_jobs"),
    "stdlib.url_policy": (
        "unicode_properties", "url", "url_address", "url_parts", "url_number", "url_punycode",
        "url_idna", "url_host", "url_path", "url_value", "url_transport", "url_scope",
    ),
    "stdlib.playback": ("audio", "audio_device", "wav"),
    "stdlib.clock_read": ("clock_read",),
    "stdlib.time": ("civil_calendar", "utc"),
    "stdlib.watch_queue": ("watch_queue",),
    "stdlib.watch_snapshot": ("watch_snapshot",),
    "stdlib.watch_windows": ("watch_windows",),
    "stdlib.websocket": ("digest_blocks", "sha1", "websocket_upgrade", "websocket_frame"),
    "stdlib.vault": ("vault",),
    "stdlib.windows_arguments": ("windows_arguments", "service_policy"),
    "stdlib.xml_input": ("xml",),
    "stdlib.zip_layout": ("zip_layout",),
}
# Qualified host imports can bind to a local RustV module. Include the
# fixture in the build but never count its lines toward source coverage.
HOST_MODULES = {
    "audio_device": "playback_host.rv",
    "file_identity": "identity_host.rv",
    "tree_walk": "tree_host.rv",
    "inotify": "inotify_host.rv",
    "watch_snapshot": "watch_snapshot_host.rv",
}
# Some helpers share a file with host declarations, which require an
# embedded module. Copy complete declarations unchanged, retaining line
# numbers. The suites provide in-memory file and directory operations.
FRAGMENTS = {
    "avr_settings": (("use std math;", "host fn eeprom_size("), ("const SETTINGS_BYTES =", None)),
    "git_history": (("use std bytes as buf;", "host fn query("), ("fn _deadline(", None)),
    "archive": (("use std bytes ", "host fn windows("), ("struct _Field(", "struct Writer(")),
    "audio": (("fn _interpolate(", None),),
    "color_palette": (("use std math;", "host fn entropy("), ("copy struct _Neighbor(", "fn _arrange(")),
    "csv": (("struct Dialect(", "fn encode_rows("),),
    "csv_input": (("use std bytes as buf;", "fn _as_text("),),
    "csv_output": (("fn _control(", "fn _output("), ("fn _width(", "fn _special(")),
    "csv_cursor": (("use std bytes as buf;", "fn read_record("), ("fn lookup(", None)),
    "dsp": (("fn _frames(", "fn process("),),
    # Freestanding sqrt calls _sqrt_single. The native prelude uses
    # its host intrinsic, so link the RustV implementation directly.
    "elementary": (("use std math as raw;", "fn _norm("),),
    "fat": (("use std buffer as b;", "use std text;"), ("eq struct Geometry(", "eq struct Volume("),
            ("fn _field(", "fn _oem("), ("fn _fsinfo(", "fn build(")),
    "fs": (("use std fs;", "host fn install("), ("fn _watch_roots(", "fn watch_paths(")),
    "fs_paths": (("use std text as utf8;", "struct _Status("), ("fn directory(", None)),
    "clock_read": (("use std math;", "host fn wall_clock("), ("fn _wall_ms(", None)),
    "fs_read": (("use std error;", "host fn limit_issue("), ("fn _ceiling(", None)),
    "fs_write": (("copy struct _Prior(", "host fn unix_modes("), ("fn _directory(", None)),
    "fsevents": (("const SCAN =", None),),
    # Link only the fixed-width byte operation. The connection suite
    # exercises the rest of this module with a local PostgreSQL peer.
    "postgres_auth": (("use std bytes as buf;", "use std crypto;"), ("fn _pg_xor(", "fn _pg_salted(")),
    "io": (("enum _Peer<T>", None),),
    # Exercise the browser snapshot reader without linking the host lock or disk adapter.
    "storage": (("use std text as utf8;", "use local slot_list;"),
                ("type _Slots =", "host fn locked"),
                ("fn _name(", "fn _update<"), ("fn _read_slots(", "fn backup("),
                ("fn _save_file(", None)),
    "object_id": (("use std random;", "use std task;"), ("fn _suffix(", "fn object_id(")),
    "io_read": (("use std error;", "host fn invalid_size("), ("const MAX_BYTES =", None)),
    # Share the writer's field constructors and the reader's value
    # types with the storage tests. File handles stay in the SDK.
    "json_compact": (("use std text as utf8;", "host fn float_digits("), ("fn _number(", "enum _Compact "),
                     ("fn _indent_before(", "fn _json_text(")),
    "json_scan": (("use std bytes ", "host fn fragment("), ("struct _Source(", None)),
    "json_raw": (("fn _opening(", "fn raw_array("),),
    "json_typed": (("struct _Read(", "fn _typed_result("), ("fn _typed_open(", "fn _typed_tree("), ("fn _tree_key_number(", None)),
    "json_value": (("eq enum _Node ", "fn is_null("),),
    "json_parse": (("struct _Level(", "fn _parse_row("), ("fn _document(", "fn parse(")),
    "parquet": (("use std json;", "host fn parse_row("), ("enum _Cell ", "enum _Work "),
                ("enum _Part ", "fn _scaled(")),
    "parquet_rows": (("enum _Datum ", "struct _Mark("),),
    # Test packed pixels and control points before the renderer converts
    # the surface back to straight RGBA. Leave native views in the SDK.
    "raster_svg_numbers": (("use std math;", "copy struct _SvNumber("), ("fn _sv_unit(", "fn _sv_diag(")),
    "raster_svg_matrix": (("copy struct _SvPoint(", "copy struct _SvMat("),),
    "raster_svg_curve": (("fn _sv_point(", "fn _sv_scale("),),
    "raster_svg_colors": (("fn _sv_channel(", "fn _sv_hsl("),),
    "raster_svg_paint": (("fn _sv_fraction(", "fn _sv_blend("),),
    "raster_svg_filter_pixels": (("use std math;", "copy struct _SvGrid("),
                                 ("copy struct _SvPixel(", "fn _sv_lut(")),
    "qr_data": (("fn _count_bits(", "fn _cost("),),
    "qr_decode": (("use std bytes as buf;", "fn _sample("), ("fn _read_bits(", "fn _decode(")),
    "regex_api": (("use std bytes ", None),),
    "service": (("use std text as utf8;", "host fn directory("), ("fn _location(", None)),
    "system": (("use std text;", "host fn session("), ("fn _tools(", None)),
    "task": (("fn _worker_limit(", None),),
    "url_idna": (("use std text as utf8;", "host fn nfc("), ("fn _idna_entry(", None)),
    "glob": (("fn paths(text pattern)", None),),
    "glob_walk": (("ord struct Entry(", "host fn joined("), ("enum Rule ", None)),
    "glob_cursor": (("use std text;", None),),
    "io_write": (("use std error;", "host fn problem("), ("fn _plain<", None)),
    "vault": (("use std bytes as buf;", "type _Secrets "), ("fn _magic(", None)),
    "wav": (("use std math;", "host fn source("), ("copy struct Info(", "fn _sample("),
            ("fn _le(", "fn _invalid("), ("fn _signed(", None)),
    # The loopback tests reach the native-view readers and masking code
    # in the SDK. Test message, upgrade and header checks directly too.
    "websocket_upgrade": (("use std bytes ", "use native;"), ("const MAX_UPGRADE", "fn handshake_end("),
                          ("fn _accept(", None)),
    "websocket_frame": (("use std bytes ", "fn inspect("), ("fn header(", "fn mask("),
                        ("struct Decoded(", None)),
    "xml": (("use std bytes ", "fn elements("),),
    "zip_reader": (("use std bytes ", "host fn expand_file("), ("struct _Directory(", None)),
    "zip_writer": (("use std bytes ", "host fn compress_file("), ("struct ZipFile(", None)),
}


def source_files(root):
    # Independent of the module registry. A new file still needs tests
    # even when it has not yet been added to a build or a probe list.
    for folder in ("core", "compiler", "native/system"):
        yield from (root / folder).rglob("*.rv")
    yield from (root / "tools/native").glob("*.rv")
    yield root / "tools/record_build.rv"
    # A recursive checkout adds two entire upstream repositories. Their
    # examples and source copies are absent from RustV source archives.
    # Keep the Lantern modules in core/ and the compiled slices in stdlib/sdl/src.
    stdlib = root / "stdlib"
    for directory, children, files in os.walk(stdlib):
        here = Path(directory)
        if here == stdlib:
            children[:] = [name for name in children if name not in ("lantern", "rustv-sdl")]
        for name in files:
            if name.endswith(".rv"):
                yield here / name


def snapshot_files(root):
    yield from source_files(root)
    # The SDK builds inside this snapshot. Include every embedded table
    # in the source fingerprint as well as the isolated build directory.
    yield from (root / "core").rglob("*.bin")
    # The native adapter generator runs inside the frozen Make build.
    # Edits to its transform must invalidate reports made with older code.
    yield root / "bootstrap/native_builder.rs"
    # Rebuild the host recipe from this copy. A change to the engine
    # itself also invalidates reports with unchanged RustV probe names.
    yield root / "bootstrap/native_build.rs"
    yield root / "tools/sqlite_build.rv"
    yield root / "tools/native_archive.rv"
    yield root / "tools/git_build.rv"
    yield root / "tools/aws_lc_build.rv"
    yield root / "stdlib/aws_lc_driver/aws-lc.tar.xz"
    yield root / "stdlib/aws_lc_driver/configuration.txt"
    yield from prepare_libgit2.inputs(root)
    yield root / "stdlib/sqlite_driver/sqlite3.c.xz"
    yield from (root / "tests/contracts").rglob("*.rv")
    yield from (root / path for path in contract_adapters.CERT_DATA)
    for name in contract_winhttp.ANDROID_JAVA:
        yield root / name
    yield root / "stdlib/modules/bindings.list"


def source_manifest(root):
    """Record file identities in the same pass as the existing snapshot identifier."""
    digest = hashlib.sha256()
    files = {}
    for path in sorted(snapshot_files(root)):
        name = path.relative_to(root).as_posix()
        content = hashlib.sha256(path.read_bytes()).digest()
        digest.update(name.encode("utf-8") + b"\0")
        digest.update(content)
        files[name] = content.hex()
    return dict(source_id=digest.hexdigest(), file_ids=files)


def source_id(root):
    """Identify a set of sources across checkouts, including uncommitted edits."""
    return source_manifest(root)["source_id"]


def run_directory():
    # LCOV records and branch summaries use resolved source paths.
    # Pass the same paths to the driver for snapshots and direct tests.
    return tempfile.TemporaryDirectory(dir=BUILD.resolve())


def snapshot(destination, source=ROOT):
    """Use the same RustV sources for discovery, attribution and execution."""
    # The measured SDK uses the production recipes. The SDL rule verifies
    # the portable source, guide and license digest without a checkout.
    support = [source / "Makefile", *sorted((source / "mk").rglob("*.mk")),
               source / "stdlib/sdl.lock", source / "stdlib/sdl/README.md", source / "stdlib/sdl/src/README.md",
               source / "tools/rustv_sdl.py", source / "tools/game_sources.py",
               *(source / "stdlib/sdl").glob("LICENSE*.txt")]
    support.extend(path for path in lantern_package.platform_http_inputs(source).values()
                   if path.suffix not in (".rv", ".bin"))
    support.extend(path for path in lantern_package.android_app_inputs(source).values() if path.suffix != ".rv")
    support.extend(contract_services.inputs(source))
    support.extend(contract_compute.inputs(source))
    support.extend(contract_winldap.inputs(source))
    support.extend(contract_windows.inputs(source))
    for path in (*snapshot_files(source), *support):
        copy = destination / path.relative_to(source)
        copy.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path, copy)


def companion(name, work, root=ROOT):
    source = core_source(name, root)
    if name in HOST_MODULES:
        code = source.read_text(encoding="utf-8")
        if code.splitlines().count("use host;") != 1:
            raise ValueError(f"Expected one host import in {source}")
        # In a standalone program the suite supplies functions normally
        # declared by the host. Preserve source lines for coverage.
        code = re.sub(r"^host fn [^\n]+;$", "", code, flags=re.M)
        target = work / source.name
        target.write_text(re.sub(r"^use host;$", "use local host;", code, flags=re.M), encoding="utf-8")
        return target
    if name not in FRAGMENTS:
        return source
    lines = source.read_text(encoding="utf-8").splitlines(keepends=True)
    selected = ["\n"] * len(lines)

    def locate(marker):
        if marker is None:
            return len(lines)
        positions = [i for i, line in enumerate(lines) if line.startswith(marker)]
        if len(positions) != 1:
            raise ValueError(f"Expected one {marker} in {source}")
        return positions[0]

    for start, stop in FRAGMENTS[name]:
        first, last = locate(start), locate(stop)
        if last <= first:
            raise ValueError(f"Invalid declaration range in {source}")
        selected[first:last] = lines[first:last]
    target = work / source.name
    if name == "url_idna":
        # embed_bytes resolves names next to the source fragment.
        for table in ("url_idna.bin", "url_mappings.bin"):
            shutil.copyfile(source.with_name(table), work / table)
    target.write_text("".join(selected), encoding="utf-8")
    return target


def function_spans(paths):
    """Pair function names with the source line intervals used by LCOV."""
    spans = {}
    for path in paths:
        source = path.read_text(encoding="utf-8")
        functions = list(DECLARATION.finditer(source))
        for i, match in enumerate(functions):
            stop = functions[i + 1].start() if i + 1 < len(functions) else len(source)
            name = match[1]
            if name in spans:
                raise ValueError(f"duplicate function {name} in {path}")
            end = source.count("\n", 0, stop) + 1
            if stop == len(source) and not source.endswith("\n"):
                end += 1
            spans[name] = (path, source.count("\n", 0, match.start()) + 1, end)
    return spans


def compiler_sources(root):
    # Test the adapter translator with the other bootstrap components.
    # Name collisions in this shared test unit must fail discovery.
    return [*sorted((root / "compiler").glob("*.rv")), *sorted((root / "tools/native").glob("*.rv"))]


def compiler_functions(root=ROOT):
    return function_spans(compiler_sources(root))


@lru_cache(maxsize=1)
def trial_sequence(seed, count, replay, from_draw=None, from_input=None):
    """Independent reference for support.rv and the slice kernel adapter."""
    if replay is not None:
        return (str(replay),)
    if from_input is not None:
        first = int(from_input)
        return tuple(map(str, range(first, first + count)))
    # Keep the boundary contract independent of the harness so dropping
    # or reordering an edge cannot change both the test and its oracle.
    values = [0, 1, 2, 7, 8, 15, 16, 31, 32, 63, 64, 127, 128, 255, 256,
              65535, 65536, 0xffffffff, 1 << 32, 1 << 63, MAX_INT - 1, MAX_INT]
    if from_draw is not None:
        values = []
        seed = (seed + int(from_draw) * 0x9e3779b97f4a7c15) & MAX_INT
    # Indexed SplitMix64, using Python integers and explicit truncation.
    for _ in range(count):
        seed = (seed + 0x9e3779b97f4a7c15) & MAX_INT
        a = ((seed ^ (seed >> 30)) * 0xbf58476d1ce4e5b9) & MAX_INT
        b = ((a ^ (a >> 27)) * 0x94d049bb133111eb) & MAX_INT
        values.append(b ^ (b >> 31))
    return tuple(map(str, values))


def property_cases(source):
    """Cases directly requesting trials must produce at least one trace."""
    for case in CASE.finditer(source):
        after = DECLARATION.search(source, case.end())
        body = source[case.end():after.start() if after else len(source)]
        if re.search(r"(?<![\w.])(?:trials|trial_group)\s*\(", body):
            yield case[1]


def case_references(source, cases, patterns):
    """Find a source location for each entry a test or local helper names.

    A handler can be passed as a value, as in task.submit(..., handler).
    Follow local names even in that position. The location is a source
    reference. Runtime evidence comes independently from the case trace.
    """
    declarations = list(DECLARATION.finditer(source))
    functions = {decl[1] for decl in declarations}
    calls, helpers = {}, {}
    for index, decl in enumerate(declarations):
        stop = declarations[index + 1].start() if index + 1 < len(declarations) else len(source)
        body = source[decl.end():stop]
        uses = re.findall(r"(?<![\w.])(\w+)\b", body)
        helpers[decl[1]] = sorted(functions.intersection(uses))
        direct = calls[decl[1]] = {}
        for pattern, mapping in patterns:
            for hit in re.finditer(pattern, body):
                name = mapping.get(hit[1])
                if name is not None and name not in direct:
                    direct[name] = 1 + source.count("\n", 0, decl.end() + hit.start())
    references = {}
    for case in cases:
        # Prefer the test's own call over one inside a helper. Visit
        # recursive helpers just once, in order of distance from the case.
        sites = {}
        queue = [case]
        visited = {case}
        for function in queue:
            for name, line in calls[function].items():
                if name not in sites:
                    site = dict(name=name, line=line)
                    if function != case:
                        site["helper"] = function
                    sites[name] = site
            for helper in helpers[function]:
                if helper not in visited:
                    visited.add(helper)
                    queue.append(helper)
        references[case] = [sites[name] for name in sorted(sites)]
    return sorted(set().union(*calls.values())), references


def suite_sources(root, name, calls, owners):
    """Direct declarations and linked test inputs, not transitive dependencies."""
    paths = {owners[call] for call in calls}
    paths.add("tests/contracts/support.rv")
    if name in ("stdlib.glb", "stdlib.task_snapshot"):
        paths.add("compiler/driver_json.rv")
    if name == "stdlib.net_tls":
        paths.add("tests/contracts/tls_peer.rv")
    if name == "stdlib.compression":
        paths.add("core/compression/codec_buffers.rv")
        paths.update(("stdlib/modules/compression/adapter.rv", "stdlib/modules/compression/gzip_memory.rv"))
    if name == "stdlib.cert_policy":
        paths.update(("core/net/distrusted_spki.bin", "tests/contracts/stdlib/certs/peer.der",
                      "tests/contracts/stdlib/certs/issuer.der", "tests/contracts/stdlib/certs/revoked.der"))
    if name in contract_adapters.SOURCES:
        paths.update(contract_adapters.files(name))
    for stem in COMPANIONS.get(name, ()):
        paths.add(core_source(stem, root).relative_to(root).as_posix())
        if stem in HOST_MODULES:
            paths.add("tests/contracts/" + HOST_MODULES[stem])
    if name.startswith("kernel."):
        paths.update(("tests/contracts/kernel_support.rv", "tests/contracts/kernel_host.rv",
                      "core/random/random_draw.rv"))
    if name in ("kernel.records", "language.packed"):
        paths.update(("tests/contracts/packed_fixture.rv", "tests/contracts/packed_reference.rv"))
    if name == "kernel.records":
        paths.add("tests/contracts/packed_kernel.rv")
    return sorted(paths)


def suite_paths(root):
    for path in sorted((root / "tests/contracts").glob("*/*.rv")):
        yield path, f"{path.parent.name}.{path.stem}"


def catalog(root=ROOT):
    owners = {}
    public = contract_coverage.standard_functions(root, owners=owners)
    packages = contract_coverage.package_functions(root, owners=owners)
    compiler = compiler_functions(root)
    owners.update(("compiler." + name, path.relative_to(root).as_posix())
                  for name, (path, _, _) in compiler.items())
    kernels = {name for name, public_fn in contract_kernels.functions(root).items() if public_fn}
    owners.update((key, origin.rsplit("/", 1)[0]) for key, origin in contract_kernels.origins(root).items())
    lantern = contract_coverage.lantern_functions(root, owners=owners)
    frontend = {name: "compiler." + name for name in compiler}
    exports = {name: "kernel." + name for name in kernels}
    suites = []
    seen = set()
    covered = set()
    for path, name in suite_paths(root):
        area = path.parent.name
        source = NON_CODE.sub(lambda m: '""' + "\n" * m[0].count("\n"), path.read_text(encoding="utf-8"))
        cases = (contract_kernels.CASE if area == "kernel" else CASE).findall(source)
        if not cases or not re.fullmatch(r"(stdlib|compiler|language|kernel|lantern)\.[a-z][a-z0-9_]*", name):
            raise ValueError(f"invalid or empty contract suite {path}")
        for case in cases:
            if case in seen:
                raise ValueError(f"duplicate case {case}")
            seen.add(case)
        patterns = []
        if area == "compiler":
            patterns.append((r"(?<![\w.])(\w+)\s*\(", frontend))
        elif area == "kernel":
            patterns.append((r"(?<![\w.])((?:native\.)?\w+)\s*\(", exports))
        elif area == "lantern":
            for alias in re.findall(r"\buse lantern(?: as (\w+))?;", source):
                pattern = rf"\b{alias or 'lantern'}\.(\w+)\s*(?:::<|\()"
                patterns.append((pattern, lantern))
        elif area == "stdlib":
            targets = EXTRA_MODULE_SUITES.get(name, (path.stem,))
            for module, alias in re.findall(r"\buse std (\w+)(?: as (\w+))?;", source):
                if module in targets:
                    pattern = rf"\b{alias or module}\.(\w+)\s*(?:::<|\()"
                    patterns.append((pattern, {fn.split(".", 1)[1]: fn for fn in public.get(module, ())}))
            # A suite can use a package alongside a standard namespace.
            # Look up each spelling only in the family actually imported.
            for package, alias in re.findall(r"\buse sdk (\w+)(?: as (\w+))?;", source):
                if package in packages:
                    pattern = rf"\b{alias or package}\.(\w+)\s*(?:::<|\()"
                    patterns.append((pattern, {fn.split(".", 1)[1]: fn for fn in packages[package]}))
        calls, references = case_references(source, cases, patterns)
        covered.update(calls)
        suites.append(dict(name=name, source=path.relative_to(root).as_posix(),
                           cases=cases, calls=calls, references=references,
                           input_files=suite_sources(root, name, calls, owners),
                           properties=cases if area == "kernel" else list(property_cases(source))))
    std = set().union(*public.values())
    sdk = set().union(*packages.values())
    return dict(suites=suites, stdlib=len(std), sdk_exports=len(sdk), compiler=len(frontend), kernels=len(exports),
                lantern_exports=len(lantern), winhttp=contract_winhttp.catalog(root),
                service_clients=contract_services.catalog(root),
                compute=contract_compute.catalog(root),
                winldap=contract_winldap.catalog(root),
                windows_native=contract_windows.catalog(root),
                android_http=contract_winhttp.catalog(root, android=True), **source_manifest(root),
                boundary_inputs=list(trial_sequence(0, 0, None)),
                missing=sorted((std | sdk | set(frontend.values()) | set(exports.values()) | set(lantern.values())) - covered))


class CoverageTrace(list):
    """Case rows and optional source labels from the driver's branch summary."""

    LABEL = r"(if true|if false|\? continue|\? propagate|match arm \d+)"

    def __init__(self):
        super().__init__()
        self.misses = {}
        self.outcomes = {}
        self.first_inputs = {}

    def locations(self, log):
        # The driver writes LCOV and its summary in the same block and
        # outcome order. Only attach labels for an unambiguous source.
        current = source = None
        for raw in log:
            row = raw.decode("utf-8", "replace").rstrip("\r\n")
            header = re.fullmatch(r"  (.+)  \d+/\d+(?:  missed .*)?", row)
            if header:
                source = Path(header[1]).resolve()
                # A test can have the same basename as its linked source.
                # Resolve both paths as for LCOV and the trial records.
                current = self.misses[source] = [] if source not in self.misses else None
            if source and (row.startswith("    trial outcomes") or re.match(r"    \d+:\d+  example only ", row)):
                self.outcomes.setdefault(source, []).append(row)
            match = re.fullmatch(r"    (\d+):(\d+)  missed " + self.LABEL, row)
            if match and current is not None:
                current.append((int(match[1]), int(match[2]), match[3]))

    def trial_outcomes(self, path, decisions):
        """Return example-only sites, or None for a driver without trial totals."""
        if not self.outcomes:
            return None
        rows = self.outcomes.get(path, [])
        if not rows and not decisions:
            return {}
        summary = rows and re.fullmatch(r"    trial outcomes (\d+)/(\d+)", rows[-1])
        if not summary:
            raise ValueError(f"Missing trial outcomes in {path.name}")
        examples = {}
        for row in rows[:-1]:
            match = re.fullmatch(r"    (\d+):(\d+)  example only " + self.LABEL + r"  (\d+),(\d+)", row)
            if not match:
                raise ValueError(f"Invalid trial outcome in {path.name}")
            line, column, block, arm = map(int, (match[1], match[2], match[4], match[5]))
            key = block, arm
            if not column or key in examples or decisions.get(key) != (line, True):
                raise ValueError(f"Inconsistent trial outcome at {path.name}:{line}")
            examples[key] = dict(line=line, column=column, label=match[3], block=block, arm=arm)
        taken = sum(hit for _, hit in decisions.values())
        if (int(summary[1]), int(summary[2])) != (taken - len(examples), len(decisions)):
            raise ValueError(f"Trial outcomes disagree with LCOV in {path.name}")
        return examples


def core_label(path):
    # Direct tests may be built from a temporary copy of a fragment.
    return CORE_PATHS.get(path.stem, f"core/{path.name}")


def coverage_name(path, name, compiler):
    return "compiler." + name if compiler else f"{core_label(path)}/{name}"


def function_coverage(functions, owners, sampled, traces, contents, compiler):
    """Attribute LCOV lines and decisions to their declaring RustV function."""
    rows = {}
    for name, (path, start, _) in functions.items():
        key = coverage_name(path, name, compiler)
        directory = "tools/native/" if path.parent.name == "native" else "compiler/"
        source = directory + path.name if compiler else core_label(path)
        rows[key] = dict(name=key, source=source, start=start, lines=0, hit=0,
                         branches=0, taken=0, uncovered=[], unobserved=[])
        if sampled is not None:
            rows[key].update(trial_lines=0, example_lines=[])
            if getattr(traces, "outcomes", None):
                rows[key].update(trial_taken=0, example_outcomes=[])
    for path, (line_counts, decisions) in contents.items():
        def owner(number):
            key = owners[path].get(number)
            if key is None:
                raise ValueError(f"Coverage outside a function at {path.name}:{number}")
            return rows[key]

        for line, count in line_counts.items():
            item = owner(line)
            item["lines"] += 1
            if count:
                item["hit"] += 1
                if sampled is not None:
                    if (path, line) in sampled:
                        item["trial_lines"] += 1
                    else:
                        item["example_lines"].append(line)
            else:
                item["uncovered"].append(line)
        missing = []
        examples = traces.trial_outcomes(path, decisions) if getattr(traces, "outcomes", None) else None
        for (block, arm), (line, taken) in decisions.items():
            item = owner(line)
            item["branches"] += 1
            if taken:
                item["taken"] += 1
                if sampled is not None and examples is not None:
                    if (block, arm) in examples:
                        item["example_outcomes"].append(examples[block, arm])
                    else:
                        item["trial_taken"] += 1
            else:
                site = dict(line=line, block=block, arm=arm)
                item["unobserved"].append(site)
                missing.append(site)
        labels = getattr(traces, "misses", {}).get(path)
        if labels and [m[0] for m in labels] == [m["line"] for m in missing]:
            for site, (_, column, label) in zip(missing, labels):
                site.update(column=column, label=label)
    return list(rows.values())


def case_coverage(traces, functions, results, compiler):
    """Map each covered source line to the test that reached it and its function."""
    owners = {}
    for name, (path, start, stop) in functions.items():
        key = coverage_name(path, name, compiler)
        owners.setdefault(path, {}).update(dict.fromkeys(range(start, stop), key))
    counts = Counter()
    cases = {case: set() for case in results}
    sampled = {case: set() for case in results}
    first_values = {case: {} for case in results}
    trial_lines = set() if any("trial_hits" in result for result in results.values()) else None
    seen = set()
    prior, covered = None, set()
    for trace in traces:
        kind, _, rest = trace.partition("  ")
        case, _, rest = rest.partition("  ")
        filename, _, ranges = rest.rpartition("  ")
        path = Path(filename)
        if path not in owners:
            continue  # Support functions and the tests themselves.
        if case not in cases or kind not in ("covered", "sampled"):
            raise ValueError(f"Unexpected coverage for {case} in {path.name}")
        last = 0
        end = max(owners[path], default=0)
        lines = set()
        for interval in ranges.split(", "):
            pair = re.fullmatch(r"(\d+)(?:-(\d+))?", interval)
            if not pair:
                raise ValueError(f"Invalid line numbers for {case} in {path.name}")
            first, final = int(pair[1]), int(pair[2] or pair[1])
            if not last < first <= final <= end:
                raise ValueError(f"Invalid coverage range for {case} in {path.name}")
            last = final
            lines.update(range(first, final + 1))
        key = case, path
        if kind == "covered":
            if key in seen:
                raise ValueError(f"Duplicate coverage for {case} in {path.name}")
            seen.add(key)
            prior, covered = key, lines
            counts.update((path, line) for line in lines)
            entries = cases[case]
        else:
            # A trial row must be a subset of the immediately preceding
            # case and file. It never contributes a second hit to LCOV.
            if prior != key or not results[case].get("inputs") or not lines <= covered:
                raise ValueError(f"Unexpected sampled coverage for {case} in {path.name}")
            prior = None
            entries = sampled[case]
            # A live location is a replay hint, never evidence of coverage
            # on its own. Only the driver's sampled row can confirm it.
            if isinstance(traces, CoverageTrace):
                observed, sdk = traces.first_inputs.get(case, ({}, {}))
                for number, (order, value) in observed.get(filename, {}).items():
                    if number in lines and number in owners[path]:
                        key = owners[path][number]
                        # A helper may also run in the SDK. Compare trial
                        # positions, since values need not increase.
                        if key not in sdk or order < sdk[key][0]:
                            first_values[case].setdefault(key, value)
            if trial_lines is not None:
                trial_lines.update((path, line) for line in lines)
        entries.update(owners[path][line] for line in lines if line in owners[path])
    return counts, cases, sampled, owners, trial_lines, first_values


def read_coverage(report, functions, traces, results, compiler, *, detailed=False):
    """Only count lines in the requested files, never the harness."""
    files = {path: set() for path, _, _ in functions.values()}
    counts, cases, sampled, owners, trial_lines, first_values = case_coverage(traces, functions, results, compiler)
    contents = {path: ({}, {}) for path in files}
    lines = branches = hits = taken = 0
    current = None
    for row in report.read_text(encoding="utf-8").splitlines():
        if row.startswith("SF:"):
            path = Path(row[3:]).resolve()
            current = files.get(path)
        elif current is not None:
            if row.startswith("DA:"):
                number, count = map(int, row[3:].split(","))
                line_counts = contents[path][0]
                if number in line_counts:
                    raise ValueError(f"Duplicate LCOV line at {path.name}:{number}")
                line_counts[number] = count
                if counts.pop((path, number), 0) != count:
                    raise ValueError(f"Case coverage disagrees with LCOV at {path.name}:{number}")
                lines += 1
                if count:
                    hits += 1
                    current.add(number)
            elif row.startswith("BRDA:"):
                branch = re.fullmatch(r"BRDA:(\d+),(\d+),(\d+),(-|\d+)", row)
                if not branch:
                    raise ValueError(f"Invalid LCOV branch in {path.name}")
                number, block, arm = map(int, branch.groups()[:3])
                decisions = contents[path][1]
                if (block, arm) in decisions:
                    raise ValueError(f"Duplicate LCOV branch at {path.name}:{number}")
                observed = branch[4] != "-" and int(branch[4]) > 0
                decisions[block, arm] = number, observed
                branches += 1
                taken += observed
        if row == "end_of_record":
            current = None
    if counts:
        raise ValueError("Case coverage contains lines absent from LCOV")
    for case, entries in cases.items():
        row = results[case]
        row["hits"] = sorted(entries.union(row.get("hits", ())))
        if "trial_hits" in row:
            # Keep SDK and direct-source locations paired with their names
            # when merging the two sorted lists. Older drivers do not emit
            # locations, so some entries may have no known replay input.
            inputs = dict(zip(row["trial_hits"], row.get("first_inputs", ())))
            inputs.update(first_values[case])
            row["trial_hits"] = sorted(sampled[case].union(row["trial_hits"]))
            if inputs and row.get("passed"):
                row["first_inputs"] = [inputs.get(key) for key in row["trial_hits"]]
    missed = [name for name, (path, start, end) in functions.items()
              if not any(start <= n < end for n in files.get(path, ()))]
    coverage = dict(lines=lines, hit=hits, branches=branches, taken=taken, missed=sorted(missed))
    if compiler or detailed:
        rows = coverage["functions"] = function_coverage(functions, owners, trial_lines, traces, contents, compiler)
        if trial_lines is not None:
            coverage["trial_lines"] = sum(row["trial_lines"] for row in rows)
            if getattr(traces, "outcomes", None):
                coverage["trial_taken"] = sum(row["trial_taken"] for row in rows)
    return coverage


def invoke(command, work, env, timeout, measurement=None, traces=None, interrupted=None):
    """Set a deadline for the driver and the test processes it starts."""
    env = contract_coverage.worker_environment(env, timed=True)
    with tempfile.TemporaryFile(dir=work) as log:
        proc = subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=log,
                                stderr=subprocess.STDOUT, cwd=work, env=env,
                                start_new_session=os.name == "posix")
        timed_out = False
        try:
            proc.wait(timeout)
        except BaseException as exc:
            if os.name == "posix":
                try:
                    os.killpg(proc.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
            else:
                proc.kill()
            proc.wait()
            if not isinstance(exc, subprocess.TimeoutExpired):
                raise
            timed_out = True
            log.write(f"\nTimed out after {timeout}s\n".encode())
        log.seek(0)
        expected = None
        if env.get("RUSTV_TRIAL_TRACE") == "1" and "RUSTV_SEED" in env and "RUSTV_CASES" in env:
            expected = trial_sequence(int(env["RUSTV_SEED"]), int(env["RUSTV_CASES"]),
                                      env.get("RUSTV_REPLAY"), env.get("RUSTV_FROM_DRAW"),
                                      env.get("RUSTV_FROM_INPUT"))
        return proc.returncode, read_results(log, measurement, traces, expected,
                                           interrupted if timed_out else None)


def read_results(log, measurement=None, traces=None, expected=None, interrupted=None):
    # Keep the current input and the first one for each measured entry,
    # independent of the size of the random corpus. Retain output from
    # an interrupted test or compiler error even without a status line.
    results = {}
    details = ""
    trial = None
    active = None
    named_group = False
    inputs = 0
    problem = ""
    entries = set()
    first = {}
    locations = {}
    sites = getattr(measurement, "sites", None)
    sdk_hits, sdk_trials = set(), set()
    for raw in log:
        line = raw.decode("utf-8", "replace").rstrip("\r\n")
        # Each probe starts on a fresh line. Empty separators must not
        # evict a failure from the bounded diagnostic buffer.
        if measurement is not None and not line:
            continue
        if line.startswith("RustV line coverage"):
            if isinstance(traces, CoverageTrace):
                traces.locations(log)
            break
        if traces is not None and line.startswith(("covered  ", "sampled  ")):
            traces.append(line)
            continue
        if isinstance(traces, CoverageTrace) and line.startswith("RustV source line "):
            location = re.fullmatch(r"RustV source line ([1-9][0-9]{0,18}) (.+)", line)
            if trial is not None and location:
                locations.setdefault(location[2], {}).setdefault(int(location[1]), (inputs, trial))
            continue
        if sites is not None and line.startswith(contract_sites.MARK):
            sites.record(line.removeprefix(contract_sites.MARK), trial is not None, sdk_hits, sdk_trials)
            continue
        if measurement is not None and line.startswith(contract_coverage.MARK):
            key = line.removeprefix(contract_coverage.MARK)
            entries.add(key)
            if trial is not None:
                first.setdefault(key, (inputs, trial))
            continue
        if line.startswith("RustV property "):
            name = line.removeprefix("RustV property ")
            if named_group or trial is not None or not re.fullmatch(r"test_\w+", name) or active not in (None, name):
                problem = problem or "Invalid property marker"
            else:
                active = name
                named_group = True
            continue
        marker = re.fullmatch(r"RustV trial (\d+)", line)
        status = re.fullmatch(r"(ok|FAILED)  (test_\w+)(?: \(defined at .*)?", line)
        if marker:
            if expected and not problem:
                # A case may run the whole corpus for multiple adapters,
                # or split a single sequence into smaller argument batches.
                index = inputs % len(expected)
                if inputs and index == 0 and trial is not None:
                    problem = f"Extra input at position {inputs + 1}"
                elif marker[1] != expected[index]:
                    problem = f"Input {inputs + 1}: expected {expected[index]}, got {marker[1][:40]}"
            trial = marker[1]
            inputs += 1
        elif line == "RustV trials done":
            if expected and not problem and trial is None:
                problem = "Empty input group"
            # A separate check after the property can still fail. The last
            # successful input would be a misleading replay in that case.
            trial = None
            named_group = False
        elif expected and line.startswith("RustV trial "):
            problem = problem or "Invalid input marker"
        elif status:
            duplicate = status[2] in results
            ok = status[1] == "ok" and not duplicate
            if duplicate:
                details = "Duplicate result for " + status[2] + "\n"
            # A real test failure may stop at any input. Preserve its
            # original message and replay value instead of requiring a suffix.
            if ok and expected:
                if active is not None and active != status[2]:
                    problem = problem or "Property name differs from test result"
                if inputs % len(expected):
                    problem = problem or f"Incomplete input sequence: {inputs % len(expected)}/{len(expected)}"
                if trial is not None:
                    problem = problem or "Missing end of input group"
                if problem:
                    ok = False
                    trial = None
                    details = problem + "\n"
            results[status[2]] = dict(passed=ok, trial=None if ok else trial, inputs=inputs,
                                      detail="" if ok else (details + line)[-4096:])
            if measurement is not None:
                if sites is not None:
                    sites.finish(sdk_hits, sdk_trials)
                measurement.hits.update(entries)
                row = results[status[2]]
                row["hits"] = sorted(entries)
                row["trial_hits"] = sorted(first)
                if ok and first:
                    # Positional decimal strings avoid duplicating tens of
                    # thousands of names or rounding 64-bit inputs in JS.
                    row["first_inputs"] = [first[key][1] for key in row["trial_hits"]]
                if ok and locations and isinstance(traces, CoverageTrace):
                    traces.first_inputs[status[2]] = locations, first
                entries.clear()
                first = {}
            locations = {}
            trial = None
            active = None
            named_group = False
            inputs = 0
            problem = ""
            details = ""
        elif not re.fullmatch(r"Running \d+ tests?", line):
            details = (details + line + "\n")[-4096:]
    if trial is not None:
        details += f"Last input {trial}\n"
        # Only trust a named, still open group in the expected sequence.
        # No status means no completed result or coverage for this case.
        if interrupted is not None and expected and not problem and named_group and active not in results:
            interrupted.update(case=active, trial=trial, inputs=inputs)
    return results, details.strip()


def record_results(suites, code, results, details, coverage_error="", interrupted=None):
    expected = {case for suite in suites for case in suite["cases"]}
    problems = []
    missing = expected - results.keys()
    if missing:
        problems.append("Missing results: " + ", ".join(sorted(missing)))
    if extra := results.keys() - expected:
        problems.append("Unexpected results: " + ", ".join(sorted(extra)))
    pending = interrupted["case"] if interrupted else None
    if pending in missing:
        problems.append(f"Timed out during {pending}")
    if coverage_error:
        problems.append(coverage_error)
    if code and all(row["passed"] for row in results.values()):
        problems.append(f"Runner exited with status {code}")
    if problems and details:
        problems.append(details)
    for suite in suites:
        suite["results"] = {key: results[key] for key in suite["cases"] if key in results}
        # Keep the missing status above. Only the affected suite gets
        # a replay hint, and only for a declared property of that suite.
        if pending in missing and pending in suite.get("properties", ()):
            suite["results"][pending] = dict(
                passed=False, trial=interrupted["trial"], inputs=interrupted["inputs"],
                detail="Batch timed out. This was the last input observed before the timeout.")
        suite["error"] = "\n".join(problems)
        suite["passed"] = not problems and all(row["passed"] for row in suite["results"].values())


def assertion_fixtures(work):
    """Only the private batch directory supplies test.fixture inputs."""
    root = work / "tests" / "fixtures"
    samples = root / "samples"
    samples.mkdir(parents=True)
    for index, value in enumerate(("", "λ\0z\n", "line one\r\nlast")):
        (samples / f"{index}.txt").write_bytes(value.encode("utf-8"))
    (samples / "binary").write_bytes(bytes(range(256)))
    if os.name == "posix":
        target = work / "outside.txt"
        target.write_bytes(b"outside the fixture directory")
        (root / "outside").symlink_to(target)


def git_delta_fixture(root):
    """Add a small REF_DELTA and v1 pack index for an SDK header read."""
    import zlib

    def digest(data):
        return hashlib.sha1(data, usedforsecurity=False).digest()

    def blob(data):
        return digest(f"blob {len(data)}\0".encode("ascii") + data)

    base, target = b"abcdef", b"abcXYZ\n"
    # Copy three bytes at offset zero and insert four bytes.
    delta = bytes([len(base), len(target), 0x90, 3, 4]) + target[3:]
    pack = b"PACK" + (2).to_bytes(4, "big") * 2
    offsets = {blob(base): len(pack)}
    pack += bytes([0x30 | len(base)]) + zlib.compress(base)
    offsets[blob(target)] = len(pack)
    pack += bytes([0x70 | len(delta)]) + blob(base) + zlib.compress(delta)
    name = "pack-" + digest(pack).hex()
    directory = root / "objects/pack"
    (directory / f"{name}.pack").write_bytes(pack + digest(pack))
    index = b"".join(sum(key[0] <= i for key in offsets).to_bytes(4, "big") for i in range(256))
    index += b"".join(offsets[key].to_bytes(4, "big") + key for key in sorted(offsets))
    index += digest(pack)
    (directory / f"{name}.idx").write_bytes(index + digest(index))
    (root.parent / "delta.id").write_bytes(blob(target))


def git_fixture(root, *, driver=False):
    """Write a minimal bare repository with exact tree byte and entry counts."""
    import zlib

    (root / "refs/heads").mkdir(parents=True)
    (root / "objects/pack").mkdir(parents=True)
    (root / "HEAD").write_text("ref: refs/heads/main\n", encoding="ascii")
    (root / "config").write_text("[core]\n\tbare = true\n", encoding="ascii")

    def store(kind, data, repo=root):
        content = f"{kind} {len(data)}\0".encode("ascii") + data
        oid = hashlib.sha1(content, usedforsecurity=False).hexdigest()
        folder = repo / "objects" / oid[:2]
        folder.mkdir(parents=True, exist_ok=True)
        (folder / oid[2:]).write_bytes(zlib.compress(content))
        return bytes.fromhex(oid)

    blob = store("blob", b"hello\n")
    child = store("tree", b"100644 a\0" + blob)
    tree = store("tree", b"40000 d\0" + child + b"100644 z\0" + blob)
    person = "Fixture <person@example.test> 1000000000 +0000"
    def revision(oid, label, parent="", repo=root):
        record = f"tree {oid.hex()}\n{parent}author {person}\ncommitter {person}\n\n{label}\n"
        return store("commit", record.encode("ascii"), repo)

    # An empty parent needs no index. A local fetch brings in the first
    # two files, so both a stale plan and a successful checkout are observable.
    initial = revision(store("tree", b""), "Empty")
    metadata = root.parent / "forward-checkout/.git"
    shutil.copytree(root, metadata)
    (metadata / "refs/heads/main").write_text(initial.hex() + "\n", encoding="ascii")
    (metadata / "config").write_text(
        '[core]\n\tbare = false\n[remote "origin"]\n'
        f'\turl = {root.resolve().as_uri()}\n'
        '\tfetch = +refs/heads/*:refs/remotes/origin/*\n'
        '[branch "main"]\n\tremote = origin\n\tmerge = refs/heads/main\n', encoding="ascii")
    if driver:
        # Give filter and mailmap checks their own checkout. The export
        # eligibility test needs its branch, origin and work tree intact.
        side = root.parent / "adapter-checkout/.git"
        shutil.copytree(metadata, side)
        with (side / "config").open("a", encoding="ascii") as cfg:
            cfg.write("[user]\n\tname = Local User\n\temail = local@example.invalid\n")
        git_delta_fixture(side)
        mapping = store("blob", b"Blob <new> Old <old>\nBlob fallback <old>\n", side)
        snapshot = store("tree", b"100644 .mailmap\0" + mapping, side)
        tip = revision(snapshot, "Mailmap", repo=side)
        (side / "refs/heads/main").write_text(tip.hex() + "\n", encoding="ascii")
    commit = revision(tree, "Fixture", f"parent {initial.hex()}\n")
    (root / "refs/heads/main").write_text(commit.hex() + "\n", encoding="ascii")

    # A complete stateless upload-pack exchange for the same commit.
    # No Git executable, server trust configuration or external network.
    def packet(body):
        return b"%04x" % (len(body) + 4) + body

    records = []
    for item in sorted((root / "objects").glob("??/*")):
        info, data = zlib.decompress(item.read_bytes()).split(b"\0", 1)
        tag = {b"commit": 1, b"tree": 2, b"blob": 3}[info.split()[0]]
        size = len(data)
        byte, size = (tag << 4) | (size & 15), size >> 4
        header = bytearray()
        while size:
            header.append(128 | byte)
            byte, size = size & 127, size >> 7
        header.append(byte)
        records.append(bytes(header) + zlib.compress(data))
    image = b"PACK" + (2).to_bytes(4, "big") + len(records).to_bytes(4, "big") + b"".join(records)
    image += hashlib.sha1(image, usedforsecurity=False).digest()
    tip = commit.hex().encode("ascii")
    remote = b"001e# service=git-upload-pack\n0000"
    remote += packet(tip + b" HEAD\0side-band-64k ofs-delta no-progress object-format=sha1 symref=HEAD:refs/heads/main agent=rustv\n")
    remote += packet(tip + b" refs/heads/main\n") + b"0000"
    (root.parent / "smart-refs").write_bytes(remote)
    backup = b"001f# service=git-receive-pack\n0000"
    backup += packet(b"0" * 40 + b" capabilities^{}\0report-status delete-refs atomic object-format=sha1 agent=rustv\n")
    (root.parent / "push-refs").write_bytes(backup + b"0000")
    report = packet(b"unpack ok\n") + packet(b"ok refs/heads/main\n") + b"0000"
    (root.parent / "push-response").write_bytes(report)
    (root.parent / "smart-response").write_bytes(b"0008NAK\n" + packet(b"\x01" + image) + b"0000")

    # Keep the extra objects out of the abbreviation and empty-index
    # fixtures. A test advances its own copy only after the first clone.
    growing = root.parent / "growing.git"
    shutil.copytree(root, growing)
    nested = store("tree", b"100644 a\0" + blob + b"100644 b\0" + blob, growing)
    before = after = b""
    if sys.platform.startswith("linux"):
        (root.parent / "growing-links").touch()
        before = b"120000 latest\0" + store("blob", b"extra", growing)
        after = b"120000 latest\0" + store("blob", b"z", growing)
    expanded = store("tree", b"40000 d\0" + nested + b"100644 extra\0" + blob + before + b"100644 z\0" + blob, growing)
    tip = revision(expanded, "Added", f"parent {commit.hex()}\n", growing)
    (root.parent / "growing-tip").write_bytes(tip.hex().encode("ascii") + b"\n")
    body = store("blob", b"revised\n", growing)
    changed = store("tree", b"40000 d\0" + nested + b"100644 extra\0" + blob + after + b"100644 z\0" + body, growing)
    edited = revision(changed, "Revised", f"parent {tip.hex()}\n", growing)
    (root.parent / "growing-edit").write_bytes(edited.hex().encode("ascii") + b"\n")
    reduced = store("tree", b"100644 z\0" + body, growing)
    deleted = revision(reduced, "Removed", f"parent {edited.hex()}\n", growing)
    (root.parent / "growing-delete").write_bytes(deleted.hex().encode("ascii") + b"\n")
    # Both directions of a file/directory replacement, including a
    # nested child. Each caller advances the same branch in order.
    deep = store("tree", b"40000 sub\0" + nested, growing)
    directory = store("tree", b"40000 z\0" + deep, growing)
    opened = revision(directory, "Directory", f"parent {deleted.hex()}\n", growing)
    closed = revision(reduced, "File", f"parent {opened.hex()}\n", growing)
    (root.parent / "growing-tree").write_bytes(opened.hex().encode("ascii") + b"\n")
    (root.parent / "growing-file").write_bytes(closed.hex().encode("ascii") + b"\n")

    backup = root.parent / "mirror.git"
    shutil.copytree(root, backup)
    (backup / "refs/heads/obsolete").write_text(initial.hex() + "\n", encoding="ascii")
    (backup / "refs/heads/main").write_text(initial.hex() + "\n", encoding="ascii")

    # A separate working tree has no index and one untracked file. Its
    # local-only remote lets the SDK exercise the preflight checks offline.
    checkout = root.parent / "dirty-checkout"
    shutil.copytree(root, checkout / ".git")
    (checkout / ".git/config").write_text(
        '[core]\n\tbare = false\n[remote "origin"]\n\turl = ../history.git\n', encoding="ascii")
    (checkout / "untracked").write_bytes(b"local\n")

    # An embedded NUL in an ignore file requires the provider scan.
    continued = root.parent / "continued-checkout"
    shutil.copytree(checkout, continued)
    (continued / ".git/info").mkdir(exist_ok=True)
    (continued / ".git/info/exclude").write_bytes(b"absent\0\n")

    # Borrow objects without copying them. The revision cache must serve
    # main and its reflog even next to a non-UTF-8 packed branch name.
    shared = root.parent / "shared-checkout/.git"
    for subdir in ("refs/heads", "objects/info", "logs/refs/heads"):
        (shared / subdir).mkdir(parents=True)
    (shared / "HEAD").write_bytes(b"ref: refs/heads/main\n")
    (shared / "config").write_bytes(b"[core]\n\tbare = false\n[include]\n\tpath = origin.inc\n")
    (shared / "origin.inc").write_bytes(b'[remote "origin"]\n\turl = ../history.git\n')
    (shared / "objects/info/alternates").write_bytes(b"../../../history.git/objects\n")
    oid = commit.hex().encode("ascii")
    (shared / "packed-refs").write_bytes(oid + b" refs/heads/main\n" + oid + b" refs/heads/other-\xff\n")
    (shared / "logs/refs/heads/main").write_text(
        f"{'0' * 40} {initial.hex()} {person}\tcheckout\n"
        f"{initial.hex()} {commit.hex()} {person}\tcommit\n", encoding="ascii")

    # Register both a detached view and a stale entry with no checkout.
    group = root.parent / "linked-checkouts"
    common = group / "primary/.git"
    shutil.copytree(checkout / ".git", common)
    for name in ("linked view", "removed"):
        record = common / "worktrees" / name
        record.mkdir(parents=True)
        target = group / name / ".git"
        (record / "commondir").write_bytes(b"../..\n")
        (record / "HEAD").write_bytes(commit.hex().encode("ascii") + b"\n")
        (record / "gitdir").write_bytes((target.resolve().as_posix() + "\n").encode())
        if name == "linked view":
            target.parent.mkdir()
            target.write_bytes(("gitdir: " + record.resolve().as_posix() + "\n").encode())

    # Keep the index, HEAD and worktree versions of z different. Stage
    # three sides of d/a with identical names to exercise an empty suffix.
    staged = root.parent / "staged-checkout"
    merged = store("blob", b"index\n")
    shutil.copytree(root, staged / ".git")
    (staged / ".git/config").write_bytes(b"[core]\n\tbare = false\n\tignorecase = false\n")
    (staged / "z").write_bytes(b"local\n")
    image = b"DIRC" + (4).to_bytes(4, "big") + (4).to_bytes(4, "big")
    stat = bytes(24) + (0o100644).to_bytes(4, "big") + bytes(12)
    for stage, oid in ((1, blob), (2, merged), (3, blob)):
        suffix = b"d/a" if stage == 1 else b""
        image += stat + oid + (stage << 12 | 3).to_bytes(2, "big") + b"\0" + suffix + b"\0"
    image += stat + merged + b"\0\x01\x03z\0"
    (staged / ".git/index").write_bytes(image + hashlib.sha1(image, usedforsecurity=False).digest())

    # Neither an unregistered filter nor a literal attribute sign
    # needs a native scan. An embedded NUL in an ignore file still
    # exercises the provider with the same unmerged index.
    filtered = root.parent / "filtered-checkout"
    shutil.copytree(staged, filtered)
    (filtered / ".git/info").mkdir(exist_ok=True)
    (filtered / ".git/info/attributes").write_bytes(b"z filter=fixture\n")
    literal = root.parent / "literal-checkout"
    shutil.copytree(filtered, literal)
    (literal / ".git/info/attributes").write_bytes(b"z text=+\n")
    # The live reader accepts whitespace after a loose ID. The bounded
    # revision reader requires an exact ID followed only by a line ending.
    (literal / ".git/refs/heads/main").write_bytes(commit.hex().encode("ascii") + b" \t\r\n")
    (filtered / ".git/info/exclude").write_bytes(b"absent\0\n")

    # Keep the nested checkout on the exact gitlink commit. Its untracked
    # file is the only change visible to the outer repository.
    outer = root.parent / "module-checkout"
    link = revision(store("tree", b"160000 module\0" + initial), "Nested checkout")
    shutil.copytree(root, outer / ".git")
    (outer / ".git/config").write_bytes(b"[core]\n\tbare = false\n")
    (outer / ".git/refs/heads/main").write_text(link.hex() + "\n", encoding="ascii")
    record = bytes(24) + (0o160000).to_bytes(4, "big") + bytes(12) + initial + b"\0\x06module"
    index = b"DIRC" + (2).to_bytes(4, "big") + (1).to_bytes(4, "big") + record.ljust(72, b"\0")
    (outer / ".git/index").write_bytes(index + hashlib.sha1(index, usedforsecurity=False).digest())
    shutil.copytree(metadata, outer / "module/.git")
    (outer / "module/new").write_bytes(b"untracked\n")

    # Keep the two-entry HEAD and the checkout histories unchanged. Return
    # a separate commit for the snapshot reader, with raw bytes as stored.
    samples = [
        ("empty", b""),
        ("invalid", b"\x80\xbf\xc0\xff"),
        ("overlong", b"\xe0\x80\x80\xed\xa0\x80"),
        ("partial", b"\xe2\x82X\xf0\x9f\x8c"),
        ("plain", b"\r\n\xe2\x82\xac"),
        ("🌍", b"A\xf0\x9f\x8c\x8d\0B"),
    ]
    files = b"".join(b"100644 " + name.encode("utf-8") + b"\0" + store("blob", data)
                     for name, data in samples)
    directory = store("tree", files)
    return revision(store("tree", "40000 雪\0".encode("utf-8") + directory), "Byte samples").hex()


def git_clone_directory(suites, work):
    """Keep a second, tiny local source on a different device when available."""
    if sys.platform == "linux" and any(suite["name"] == "stdlib.git" for suite in suites):
        try:
            if Path("/dev/shm").stat().st_dev != Path(work).stat().st_dev:
                return tempfile.TemporaryDirectory(dir="/dev/shm")
        except OSError:
            pass
    return nullcontext(None)


def eeprom_directory(suites, fallback):
    # Verifying each simulated byte requires a separate file commit.
    # Keep the chip in private temporary memory when available. The
    # compiler and its executable still use the usual batch directory.
    if not any(suite["name"] == "stdlib.arduino_settings" for suite in suites):
        return nullcontext(None)
    if sys.platform == "linux":
        try:
            return tempfile.TemporaryDirectory(dir="/dev/shm")
        except OSError:
            pass
    return nullcontext(fallback)


@contextmanager
def local_tls(suites, parent, root, env):
    """Give only the selected test batch fresh, disposable loopback identities."""
    selected = {suite["name"] for suite in suites}
    if not selected.intersection({"stdlib.net_tls", "stdlib.https", contract_adapters.PLATFORM, contract_adapters.PROVIDERS,
                                  contract_adapters.SESSIONS}):
        yield
        return
    import runpy
    import ssl

    create_identity = runpy.run_path(str(ROOT / "tests/sdk/http_component.py"))["tls_peer"]
    if selected.intersection({"stdlib.https", contract_adapters.PLATFORM, contract_adapters.PROVIDERS,
                                  contract_adapters.SESSIONS}):
        server = parent / "https"
        server.mkdir(mode=0o700)
        for label in (("a", "b") if "stdlib.https" in selected else ("a",)):
            folder = server / label
            folder.mkdir(mode=0o700)
            _, ca = create_identity(folder)
            for source, output in ((Path(ca), "authority.der"), (folder / "server.pem", "server.der")):
                (folder / output).write_bytes(ssl.PEM_cert_to_DER_cert(source.read_text(encoding="ascii")))
            subprocess.run(["openssl", "pkcs8", "-topk8", "-nocrypt", "-in", "server.key",
                            "-outform", "DER", "-out", "key.der"], cwd=folder, check=True,
                           capture_output=True, timeout=60)
        env["RUSTV_CONTRACT_HTTPS"] = str(server)
        if contract_adapters.PROVIDERS in selected:
            env["SSL_CERT_FILE"] = str(server / "a" / "ca.pem")
    if "stdlib.net_tls" not in selected:
        yield
        return
    work = parent / "tls"
    work.mkdir(mode=0o700)
    build = ROOT / "build"
    _, ca = create_identity(work)
    authority = work / "authority.der"
    authority.write_bytes(ssl.PEM_cert_to_DER_cert(Path(ca).read_text(encoding="ascii")))
    leaf = work / "server.der"
    leaf.write_bytes(ssl.PEM_cert_to_DER_cert((work / "server.pem").read_text(encoding="ascii")))
    # Use the SDK's already built TLS implementation. The peer links neither
    # the client transport nor the TDS parser under test.
    deps = (build / "sdk-deps.list").read_text(encoding="utf-8").splitlines()
    library, = [build / line for line in deps if re.fullmatch(r"stdlib-deps/librustv_tls(?:-[\da-f]+)?\.rlib", line)]
    app = work / ("peer.exe" if os.name == "nt" else "peer")
    source = work / "peer.rs"
    with source.open("wb") as out:
        subprocess.run([build / "rustv-import", "--project", "lower", root / "tests/contracts/tls_peer.rv"],
                       stdout=out, check=True, timeout=60)
    subprocess.run(["rustc", "--edition=2021", "-Funsafe-code", source, "-L",
                    f"dependency={library.parent}", "--extern", f"rustv_tls={library}", "-o", app],
                   stdout=sys.stderr, check=True, timeout=150)
    with subprocess.Popen([app], cwd=work, stdin=subprocess.PIPE, stdout=sys.stderr) as peer:
        try:
            ready = work / "address"
            deadline = time.monotonic() + 15
            while not ready.exists():
                if peer.poll() is not None or time.monotonic() >= deadline:
                    raise ValueError("TLS loopback peer did not start")
                time.sleep(0.01)
            env.update(RUSTV_CONTRACT_TLS_ADDRESS=ready.read_text(encoding="ascii"),
                       RUSTV_CONTRACT_TLS_CA=str(authority), RUSTV_CONTRACT_TLS_LEAF=str(leaf))
            yield
            if peer.poll() is not None:
                raise ValueError("TLS loopback peer exited during the tests")
        finally:
            peer.stdin.close()
            try:
                peer.wait(timeout=5)
            except subprocess.TimeoutExpired:
                peer.kill()


def run_adapter_batch(suites, args, root, driver, env, measurement):
    suite, = suites
    case, = suite["cases"]
    env["RUSTV_TEST_CASE"] = case
    with run_directory() as tmp:
        work = Path(tmp)
        env["TMPDIR"] = tmp
        try:
            if suite["name"] in (*contract_adapters.BROWSER, contract_adapters.CODECS, contract_adapters.METRICS):
                snapshot(work, root)
            app = contract_adapters.build(work, root, driver, suite, args.timeout, env,
                                          measurement is not None)
        except (OSError, ValueError, subprocess.SubprocessError) as error:
            detail = (getattr(error, "stderr", None) or b"").decode("utf-8", "replace")
            record_results(suites, 1, {}, f"Adapter fixture build failed: {error}\n{detail}")
            return
        # A call through the separately linked adapter proves source
        # coverage. Do not credit it to the SDK's own copy.
        local = copy(measurement)
        if local is not None:
            local.hits = set()
        interrupted = {}
        if suite["name"] == contract_adapters.RUNTIME:
            env["RUSTV_TASK_SNAPSHOT"] = str(work / "runtime-tasks.json")
        if suite["name"] == contract_adapters.GIT_EXPORTS:
            git_fixture(work / "history.git", driver=True)
            env.update(RUSTV_CONTRACT_CALLS=str(work / "adapter-checkout"),
                       GIT_AUTHOR_NAME="Fixture Author", GIT_AUTHOR_EMAIL="author@example.invalid",
                       GIT_COMMITTER_NAME="Fixture Committer", GIT_COMMITTER_EMAIL="committer@example.invalid",
                       GIT_AUTHOR_DATE="1000000000 +0000", GIT_COMMITTER_DATE="1000000001 -0300")
            env["RUSTV_CONTRACT_FORWARD"] = str(work / "forward-checkout")
            env["RUSTV_CONTRACT_ORIGIN"] = (work / "history.git").resolve().as_uri()
        try:
            with local_tls(suites, work, root, env):
                code, (results, details) = invoke([app], work, env, args.timeout, local, interrupted=interrupted)
        except (OSError, ValueError, subprocess.SubprocessError) as error:
            record_results(suites, 1, {}, f"Adapter fixture failed: {error}")
            return
        if local is not None:
            direct = contract_adapters.direct_hits(suite["name"], local.hits)
            measurement.source_hits.update(direct)
            measurement.hits.update(local.hits - direct)
        record_results(suites, code, results, details, interrupted=interrupted)


def run_batch(suites, args, measurement=None, root=ROOT):
    sdk = measurement.sdk if measurement is not None else ROOT / "build"
    driver = sdk / f"rustv{args.stage}"
    tests = root / "tests/contracts"
    command = [driver, "test", tests / "support.rv"]
    if suites[0]["name"] == "stdlib.clock_virtual":
        command.append("--virtual-time")
    compiler = suites[0]["name"].startswith("compiler.")
    if compiler:
        command.extend(compiler_sources(root))
    if any(suite["name"] == "language.packed" for suite in suites):
        command.extend([tests / "packed_fixture.rv", tests / "packed_reference.rv"])
    command.extend(root / suite["source"] for suite in suites)
    env = contract_coverage.trial_environment(args)
    generated = {"language.calls", "language.programs", "language.conditions",
                 "language.diagnostics", "language.packed", "language.source_sites"}
    if any(suite["name"] in generated for suite in suites):
        # Use the selected compiler and SDK for every generated program.
        env["RUSTV_CONTRACT_DRIVER"] = str(driver.resolve())
    env.pop("RUSTV_CONTRACT_PROBES", None)
    if suites[0]["name"] in contract_adapters.SOURCES:
        return run_adapter_batch(suites, args, root, driver, env, measurement)
    if any(suite["name"] == "stdlib.io" for suite in suites):
        # invoke supplies the null device and a private output log.
        env["RUSTV_CONTRACT_STDIO"] = "redirected"
    if any(suite["name"] == "stdlib.env" for suite in suites):
        # Only the test process inherits this data. An empty value is
        # present and two non-Unicode paths must remain distinguishable.
        env.pop("RUSTV_CONTRACT_ABSENT", None)
        env.pop("RUSTV_CONTRACT_OS", None)
        target = {"linux": "linux", "darwin": "macos", "win32": "windows"}.get(sys.platform)
        if target:
            env["RUSTV_CONTRACT_OS"] = target
        env["RUSTV_CONTRACT_BLANK"] = ""
        value = "  a=b\t🌱\n"
        env["RUSTV_CONTRACT_VALUE"] = os.fsdecode(value.encode()) if os.name == "posix" else value
        if os.name == "posix":
            env["RUSTV_CONTRACT_TEMP"] = os.fsdecode(b"TMPDIR=leaf-\xff")
            for i, raw in enumerate((b"leaf-\xff", b"leaf-\xfe", b"leaf-\xff")):
                env[f"RUSTV_CONTRACT_NATIVE_{i}"] = os.fsdecode(raw)
    if any(suite["name"] == "stdlib.terminal" for suite in suites):
        # Isolate color detection from the invoking terminal's preferences.
        for name in ("NO_COLOR", "FORCE_COLOR", "CLICOLOR_FORCE", "CLICOLOR",
                     "TERM", "COLORTERM", "TERM_PROGRAM"):
            env.pop(name, None)
        # Reach the service marker lookup even when the host exports CI=1.
        env.update(CI="false", NODE="", BUILDKITE="0", IGNORE_IS_TERMINAL="1",
                   RUSTV_CONTRACT_TERMINAL="ci")
    coverage = None
    with (run_directory() as tmp, eeprom_directory(suites, tmp) as chip,
          git_clone_directory(suites, tmp) as separate):
        work = Path(tmp)
        if suites[0]["name"] == "stdlib.env_default":
            # Exercise the native fallback in this isolated child alone.
            env.pop("TMPDIR", None)
        else:
            env["TMPDIR"] = tmp
        if suites[0]["name"] == "stdlib.task_inspection":
            # Each process creates its snapshot exclusively.
            env["RUSTV_TASK_SNAPSHOT"] = str(work / "tasks.json")
        if any(suite["name"] == "stdlib.test" for suite in suites):
            assertion_fixtures(work)
            env["RUSTV_CONTRACT_FIXTURES"] = os.name
        if sys.platform.startswith("linux") and any(suite["name"] == "stdlib.system" for suite in suites):
            # Exercise the no-session path without reading a real clipboard.
            for name in ("WAYLAND_DISPLAY", "DISPLAY"):
                env.pop(name, None)
        if any(suite["name"] == "stdlib.desktop" for suite in suites):
            env.pop("RUSTV_CONTRACT_DISPLAY", None)
            if sys.platform == "linux":
                import contract_engines
                display = work / "display SDK"
                contract_engines.install(display)
                env["RUSTV_CONTRACT_DISPLAY"] = str(display)
        if any(suite["name"] == "stdlib.git" for suite in suites):
            # Keep personal URL rewrites, credential helpers and HTTP
            # settings out of the loopback transport tests. Preserve
            # the toolchain that builds the test program.
            profile = work / "git-profile"
            profile.mkdir()
            env.setdefault("RUSTUP_HOME", str(Path.home() / ".rustup"))
            env.setdefault("CARGO_HOME", str(Path.home() / ".cargo"))
            env.update(HOME=str(profile), XDG_CONFIG_HOME=str(profile / ".config"),
                       GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")
            env["RUSTV_CONTRACT_GIT_TEXT"] = git_fixture(work / "history.git")
            # A file URL uses the wire transfer. Only a plain path exercises
            # the local object store copy when hard links cannot be used.
            source = work / "history.git"
            if separate is not None:
                source = shutil.copytree(source, Path(separate) / "origin.git")
            env["RUSTV_CONTRACT_COPY_ORIGIN"] = str(source)
            env["RUSTV_CONTRACT_GIT"] = str(work / "history.git")
            env["RUSTV_CONTRACT_STAGED"] = str(work / "staged-checkout")
            env["RUSTV_CONTRACT_FILTERED"] = str(work / "filtered-checkout")
            env["RUSTV_CONTRACT_LITERAL"] = str(work / "literal-checkout")
            env["RUSTV_CONTRACT_CONTINUED"] = str(work / "continued-checkout")
            env["RUSTV_CONTRACT_MODULE"] = str(work / "module-checkout")
            env["RUSTV_CONTRACT_CHECKOUT"] = str(work / "dirty-checkout")
            env["RUSTV_CONTRACT_SHARED"] = str(work / "shared-checkout")
            env["RUSTV_CONTRACT_LINKED"] = str(work / "linked-checkouts")
            env["RUSTV_CONTRACT_FORWARD"] = str(work / "forward-checkout")
            env["RUSTV_CONTRACT_ORIGIN"] = (work / "history.git").resolve().as_uri()
            env["RUSTV_CONTRACT_BACKUP"] = (work / "mirror.git").resolve().as_uri()
            env["RUSTV_CONTRACT_BACKUP_DIR"] = str(work / "mirror.git")
        if chip is not None:
            env["RUSTV_CONTRACT_EEPROM"] = chip
        if any(suite["name"] == "stdlib.service" for suite in suites):
            # Public tests only submit invalid names. Isolate paths as well
            # in case name validation regresses.
            env.update(XDG_DATA_HOME=tmp, XDG_CONFIG_HOME=tmp, APPDATA=tmp, LOCALAPPDATA=tmp)
        if any(suite["name"] == "stdlib.service_state" for suite in suites):
            env["RUSTV_CONTRACT_SERVICE"] = tmp
        if any(suite["name"] == "stdlib.vault" for suite in suites):
            env.update(XDG_DATA_HOME=tmp, RUSTV_CONTRACT_VAULT=tmp)
        if any(suite["name"] in STORAGE_SUITES for suite in suites):
            # Keep save transactions in the trial directory, even when
            # running the checks from a game preview or a replay.
            for name in ("RUSTV_LANTERN_PREVIEW_FILE", "RUSTV_LANTERN_RECORD", "RUSTV_LANTERN_REPLAY"):
                env.pop(name, None)
            env.update(RUSTV_STORAGE_DIR=tmp, RUSTV_CONTRACT_STORAGE=tmp)
            if any(suite["name"] == "stdlib.storage_session" for suite in suites):
                env["RUSTV_LANTERN_RECORD"] = str(work / "session")
        stems = dict.fromkeys(name for s in suites for name in COMPANIONS.get(s["name"], ()))
        companions = [companion(name, work, root) for name in stems]
        if "glb_file" in stems or "task_snapshot" in stems:
            command.append(root / "compiler/driver_json.rv")
        command.extend(companions)
        command.extend(tests / HOST_MODULES[p.stem] for p in companions if p.stem in HOST_MODULES)
        measure = compiler or (measurement is not None and bool(companions))
        lcov = work / "contracts.info"
        traces = CoverageTrace() if measure else None
        if measure:
            command.extend(["--coverage-by-test", "--lcov", lcov])
            if measurement is not None and measurement.trial_probes:
                env["RUSTV_CONTRACT_PROBES"] = "1"
        interrupted = {}
        with local_tls(suites, work, root, env):
            code, (results, details) = invoke(command, work, env, args.timeout, measurement, traces, interrupted)
        coverage_error = ""
        if measure and not lcov.is_file():
            coverage_error = "Missing coverage report"
        elif measure:
            functions = compiler_functions(root) if compiler else function_spans(companions)
            try:
                hits = read_coverage(lcov, functions, traces, results, compiler,
                                     detailed=not compiler and measurement.detailed)
                if not compiler and measurement.detailed:
                    measurement.record_direct(hits["functions"])
            except ValueError as error:
                coverage_error = f"Inconsistent coverage: {error}"
            else:
                if compiler:
                    coverage = hits
                else:
                    for name in functions.keys() - set(hits["missed"]):
                        measurement.source_hits.add(f"{core_label(functions[name][0])}/{name}")
    record_results(suites, code, results, details, coverage_error, interrupted)
    return coverage


def check_selectors(available, names):
    known = set(available)
    known.update({name.partition(".")[0] for name in known})
    for name in names:
        if name not in known:
            raise ValueError(f"unknown suite {name}")


def select(suites, names):
    check_selectors((s["name"] for s in suites), names)
    selected = []
    for s in suites:
        if not names or s["name"] in names or s["name"].split(".")[0] in names:
            selected.append(s)
    return selected


def companion_groups(companions):
    """Find suites which must link their shared sources in one program."""
    users = defaultdict(list)
    for suite, files in companions.items():
        for stem in files:
            users[stem].append(suite)
    # Use the complete inventory, even for partial runs. An unselected
    # suite can connect two otherwise disjoint sets of companions.
    groups = {}
    for suite in companions:
        if suite in groups:
            continue
        pending = [suite]
        linked = set()
        while pending:
            current = pending.pop()
            if current in linked:
                continue
            linked.add(current)
            for stem in companions[current]:
                pending.extend(users[stem])
        if len(linked) > 1:
            groups.update(dict.fromkeys(linked, suite))
    return groups


def batches(group, area):
    if area != "stdlib":
        if group:
            yield group
        return
    # Companions and their in-memory adapters can use the same unqualified
    # names, such as _end. Keep each host boundary in its own program.
    normal = []
    # Link each shared source once so two programs cannot report
    # separate LCOV counters for the same body.
    owners = companion_groups(COMPANIONS)
    shared = defaultdict(list)
    for suite in group:
        name = suite["name"]
        modules = COMPANIONS.get(name, ())
        if name in owners:
            shared[owners[name]].append(suite)
        elif name in contract_adapters.SOURCES:
            yield [suite]
        # Environment trials inherit non-Unicode values. Virtual timers
        # pause the scheduler. The inspector must own a fresh file.
        elif name in ISOLATED_SUITES or name in TARGET_SOURCES or any(
                module in FRAGMENTS or module in HOST_MODULES for module in modules):
            yield [suite]
        else:
            normal.append(suite)
    yield from shared.values()
    for offset in range(0, len(normal), 8):
        yield normal[offset:offset + 8]


def source_coverage(root, suites, measurement):
    """Count each RustV body once, even if several targets compile it."""
    declared = set()
    origins = measurement.origins.copy()
    origins.update(contract_kernels.origins(root))
    prefix = contract_kernels.source_prefixes(root)
    prefix.update(dict.fromkeys(docs_api.lantern_sources(root), "lantern."))
    prefix.update(dict.fromkeys(compiler_sources(root), "compiler."))
    direct = {core_source(stem, root) for group in TARGET_SOURCES.values() for stem in group}
    web = {source for suite in contract_adapters.BROWSER for source in contract_adapters.SOURCES[suite].values()}
    pcm = set(contract_adapters.SOURCES[contract_adapters.PCM].values())
    direct_native = {*pcm, *contract_adapters.SOURCES[contract_adapters.HOST_URL].values(),
                     *contract_adapters.SOURCES[contract_adapters.PLATFORM].values(),
                     *contract_adapters.SOURCES[contract_adapters.PROVIDERS].values(),
                     *contract_adapters.SOURCES[contract_adapters.SYSTEM_GIT].values(),
                     *contract_adapters.SOURCES[contract_adapters.SYSTEM_SQLITE].values(),
                     *contract_adapters.SOURCES[contract_adapters.AWS_LC].values(),
                     *contract_adapters.SOURCES[contract_adapters.BYTE_INPUT].values(),
                     contract_adapters.RECORD_API, contract_adapters.MACRO_BRIDGE[1],
                     *contract_adapters.SOURCES[contract_adapters.SHARED].values(),
                     *contract_adapters.SOURCES[contract_adapters.RECORD_TRAITS].values(),
                     *contract_adapters.SOURCES[contract_adapters.RECORD_MACROS].values(),
                     *contract_adapters.SOURCES[contract_adapters.PIN_PROJECTIONS].values(),
                     *contract_adapters.SOURCES[contract_adapters.IDENTIFIER].values(),
                     *contract_adapters.SOURCES[contract_adapters.ASYNC_MACROS].values(),
                     *contract_adapters.SOURCES[contract_adapters.ASYNC_BYTES].values(),
                     *contract_adapters.SOURCES[contract_adapters.FLOAT_TEXT].values(),
                     *contract_adapters.SOURCES[contract_adapters.JSON_HOST].values(),
                     *contract_adapters.SOURCES[contract_adapters.BYTE_MATCHES].values(),
                     *contract_adapters.SOURCES[contract_adapters.INTEGER_TEXT].values(),
                     *contract_adapters.SOURCES[contract_adapters.ONCE_VALUE].values(),
                     *contract_adapters.SOURCES[contract_adapters.SESSIONS].values(),
                     *contract_adapters.SOURCES[contract_adapters.CERTIFICATES].values(),
                     *contract_adapters.SOURCES[contract_adapters.TLS_PROVIDER].values(),
                     *contract_adapters.SOURCES[contract_adapters.TLS_COMPARE].values(),
                     *contract_adapters.SOURCES[contract_adapters.SECRET_MEMORY].values(),
                     *contract_adapters.SOURCES[contract_adapters.PKI].values(),
                     *contract_coverage.CODEC_ADAPTERS.values(),
                     *contract_coverage.METRIC_ADAPTERS.values(), *contract_coverage.SYSTEM_ADAPTERS.values()}
    for path in source_files(root):
        file = path.relative_to(root).as_posix()
        # The offline SDK omits the standalone platform kits and the
        # opt-in host packages. New unassigned files still block a full check.
        if (file in contract_winhttp.SOURCES or file in contract_winhttp.ANDROID_SOURCES
                or file in contract_services.SOURCES or file in contract_compute.SOURCES
                or file in contract_winldap.SOURCES or file in contract_windows.SOURCES):
            continue
        for name in contract_coverage.definitions(path, include_browser=True):
            body = f"{file}/{name}"
            if body in declared:
                raise ValueError(f"Duplicate RustV body {body}")
            declared.add(body)
            if path in prefix:
                key = prefix[path] + name
                if origins.setdefault(key, body) != body:
                    raise ValueError(f"Ambiguous source for {key}")
            elif path in direct or file in direct_native or (file in web and name.startswith("wasm.")):
                origins[body] = body
    registered = {}
    for key, body in origins.items():
        registered.setdefault(body, set()).add(key)
    if stale := registered.keys() - declared:
        raise ValueError("Unknown probe source: " + ", ".join(sorted(stale)))
    # Direct copies of public functions use the source name as the
    # probe key. Keep it alongside the SDK spelling for test lookup.
    # A second spelling cannot supply a missing probe or earn a hit.
    for body in measurement.direct.keys() & registered.keys():
        registered[body].add(body)
    reached = set()
    sampled = set()
    for suite in suites:
        for row in suite["results"].values():
            hits = row.get("hits", ())
            bodies = {origins.get(key, key) for key in hits} & registered.keys()
            for key in hits:
                if key in registered:
                    registered[key].add(key)
            reached.update(bodies)
            if row.get("inputs", 0):
                sampled.update({origins.get(key, key) for key in row.get("trial_hits", ())} & bodies)
    missing = registered.keys() - reached
    examples = reached - sampled
    shared = {body for body, keys in registered.items() if len(keys) > 1}
    # Test Lab only needs translations for bodies in the source review.
    targets = {body: sorted(registered[body]) for body in sorted(missing | examples | shared)
               if registered[body] != {body}}
    return dict(total=len(declared), executed=len(reached), missing=sorted(missing),
                unassigned=sorted(declared - registered.keys()),
                trial_executed=len(sampled), examples_only=sorted(examples),
                shared=sorted(shared), targets=targets)


def trial_calls(suites):
    """Credit a listed entry only in a test that references and reaches it."""
    listed = set()
    reached = set()
    for suite in suites:
        names = set(suite["calls"])
        listed.update(names)
        for case, row in suite["results"].items():
            if row.get("inputs", 0):
                linked = {site["name"] for site in suite["references"][case]}
                reached.update(names.intersection(linked, row.get("hits", ()), row.get("trial_hits", ())))
    return dict(total=len(listed), executed=len(reached), missing=sorted(listed - reached))


def coverage_gaps(report):
    """Explain why an otherwise successful measured run is incomplete."""
    gaps = []
    if "winhttp" in report and not report["winhttp"].get("proof"):
        gaps.append("Missing Win64 check or host simulation")
    if "android_http" in report and not report["android_http"].get("proof"):
        gaps.append("Missing Android JNI checks on a host JVM")
    if report.get("missing"):
        gaps.append("No direct call: " + ", ".join(report["missing"]))
    calls = report.get("trial_calls")
    if not calls or not calls["total"]:
        gaps.append("No trial measurements for direct calls")
    elif calls["missing"]:
        gaps.append("No trial hit in a test referencing: " + ", ".join(calls["missing"]))
    coverage = report.get("coverage")
    if not coverage or not coverage["lines"] or not coverage["branches"]:
        gaps.append("No compiler coverage")
    else:
        if coverage["hit"] != coverage["lines"]:
            gaps.append("Compiler lines {hit}/{lines}".format(**coverage))
        if coverage["taken"] != coverage["branches"]:
            gaps.append("Compiler branches {taken}/{branches}".format(**coverage))
        if coverage.get("missed"):
            gaps.append("No compiler hit: " + ", ".join(coverage["missed"]))
        if coverage.get("trial_lines") is None or coverage.get("trial_taken") is None:
            gaps.append("No compiler line or branch measurements during input trials")
        else:
            if coverage["trial_lines"] != coverage["lines"]:
                gaps.append("Compiler lines during input trials {trial_lines}/{lines}".format(**coverage))
            if coverage["trial_taken"] != coverage["branches"]:
                gaps.append("Compiler outcomes during input trials {trial_taken}/{branches}".format(**coverage))
    for area in ("library", "kernel", "lantern"):
        entries = report.get(area)
        label = "Lantern" if area == "lantern" else area
        if not entries or not entries["public"]:
            gaps.append(f"No {label} coverage")
            continue
        if entries.get("missing"):
            gaps.append(f"No {label} hit: " + ", ".join(entries["missing"]))
        if entries.get("untouched"):
            gaps.append(f"No {label} helper hit: " + ", ".join(entries["untouched"]))
    sources = report.get("sources")
    if not sources or not sources["total"]:
        gaps.append("No RustV source inventory")
    else:
        if sources["unassigned"]:
            gaps.append("No probe for: " + ", ".join(sources["unassigned"]))
        if sources["missing"]:
            gaps.append("No test reached: " + ", ".join(sources["missing"]))
        if sources["examples_only"]:
            gaps.append("No input trial reached: " + ", ".join(sources["examples_only"]))
    return gaps


def replay_command(suite, args, trial, measured):
    # A focused replay can use the same SDK without requiring coverage
    # from suites that aren't being run.
    mode = " --measure-stdlib" if measured else ""
    if getattr(args, "sdk_coverage", False):
        mode = " --sdk-coverage"
    return (f"python3 tools/contracts.py {suite} --stage {args.stage} --seed {args.seed} "
            f"--timeout {args.timeout}{mode} --replay {trial}")


def execute(report, args, measurement, root=ROOT):
    success = True
    suites = report["suites"]
    start = time.monotonic()
    progress = getattr(args, "progress_json", False)
    verbose = not args.json and not progress
    completed = failed = 0
    timings = report["batch_times"] = []

    def announce(batch):
        # Emit only suite names and counts on this channel. An assertion
        # message which looks like a status line cannot advance Test Lab.
        if progress:
            print(json.dumps(dict(suites=[s["name"] for s in batch], completed=completed,
                                  failed=failed, total=len(suites))), flush=True)

    if measurement is not None:
        for sources in TARGET_SOURCES.values():
            functions = function_spans(core_source(name, root) for name in sources)
            measurement.helpers.update(f"{core_label(path)}/{name}" for name, (path, _, _) in functions.items())
    for area in ("compiler", "language", "kernel", "lantern", "stdlib"):
        group = [s for s in suites if s["name"].startswith(area + ".")]
        for batch in batches(group, area):
            announce(batch)
            began = time.monotonic_ns()
            if area == "kernel":
                sdk = measurement.sdk if measurement is not None else ROOT / "build"
                kernel = report["kernel"] = contract_kernels.run(batch, args, invoke, root, sdk)
                if measurement is not None:
                    measurement.source_hits.update(contract_kernels.source_hits(root, batch))
                if "coverage" in kernel:
                    paths = report["kernel_coverage"] = kernel.pop("coverage")
                    if verbose:
                        print("Kernel lines {hit}/{lines}, branches {taken}/{branches}".format(**paths))
                        print("During kernel input trials {trial_lines}/{lines} lines, "
                              "{trial_taken}/{branches} outcomes".format(**paths))
                if args.strict and kernel["missing"]:
                    success = False
                if verbose:
                    print("Kernel entries {executed}/{public}, additional bodies {observed}/{helpers}".format(**kernel))
                    if args.strict and kernel["missing"]:
                        print("No kernel hit:", ", ".join(kernel["missing"]))
                coverage = None
            else:
                coverage = run_batch(batch, args, measurement, root)
            # A batch shares compilation, fixtures and collection. Recording
            # its total once keeps it distinct from a per-suite duration.
            timings.append(dict(suites=[s["name"] for s in batch],
                                milliseconds=(time.monotonic_ns() - began) // 1_000_000))
            if coverage:
                report["coverage"] = coverage
                if args.strict and coverage["missed"]:
                    success = False
                if verbose:
                    print("Compiler lines {hit}/{lines}, branches {taken}/{branches}".format(**coverage))
                    if "trial_taken" in coverage:
                        print("During input trials {trial_lines}/{lines} lines, "
                              "{trial_taken}/{branches} outcomes".format(**coverage))
                    if coverage["missed"] and args.strict:
                        print("No compiler line hit:", ", ".join(coverage["missed"]))
            for s in batch:
                for case in s.get("properties", ()):
                    row = s["results"].get(case)
                    if row and row["passed"] and not row.get("inputs"):
                        row.update(passed=False, trial=None, detail=f"No input trials for {case}")
                        s["passed"] = False
                success &= s["passed"]
                completed += 1
                failed += not s["passed"]
                if not verbose:
                    continue
                print("ok    " if s["passed"] else "FAILED", s["name"], flush=True)
                if s["error"]:
                    print(s["error"])
                for case, result in s["results"].items():
                    if not result["passed"]:
                        print(result["detail"])
                        if result["trial"] is not None:
                            print("Replay:", replay_command(s["name"], args, result["trial"], measurement is not None))
    announce([])
    report["timeout"] = args.timeout
    report["seconds"] = round(time.monotonic() - start, 3)
    passed = sum(r["passed"] for s in suites for r in s["results"].values())
    total = sum(len(s["cases"]) for s in suites)
    if verbose:
        print(f'{passed}/{total} tests passed in {report["seconds"]}s, {failed} failed suites')
        inputs = [row["inputs"] for s in suites for row in s["results"].values() if row.get("inputs")]
        total = sum(inputs)
        print(f"{total} property input{'s' if total != 1 else ''} "
              f"across {len(inputs)} test{'s' if len(inputs) != 1 else ''}")
    if measurement is not None:
        library = report["library"] = measurement.report()
        lantern = report["lantern"] = measurement.lantern_report()
        sources = report["sources"] = source_coverage(root, suites, measurement)
        calls = report["trial_calls"] = trial_calls(suites)
        if measurement.sites is not None:
            paths = report["sdk_coverage"] = measurement.sites.report()
            direct = measurement.direct_report()
            if direct:
                report["direct_coverage"] = direct
            if verbose:
                print("SDK lines {hit}/{lines}, branches {taken}/{branches}".format(**paths))
                print("During SDK input trials {trial_lines}/{lines} lines, "
                      "{trial_taken}/{branches} outcomes".format(**paths))
                if direct:
                    print("Direct source lines {hit}/{lines}, branches {taken}/{branches}".format(**direct))
                    if "trial_taken" in direct:
                        print("During direct source trials {trial_lines}/{lines} lines, "
                              "{trial_taken}/{branches} outcomes".format(**direct))
        if args.strict and (library["missing"] or lantern["missing"]):
            success = False
        if verbose:
            print("Listed functions reached during trials by a test referencing them {executed}/{total}".format(**calls))
            print("Lantern entries {executed}/{public}".format(**lantern))
            if lantern["missing"] and args.strict:
                print("No Lantern hit:", ", ".join(lantern["missing"]))
            print("Library entries {executed}/{public}, additional bodies {observed}/{helpers}".format(**library))
            print(f'{len(library["source_only"])} additional bodies reached only through direct source tests')
            print("Unique SDK and compiler RustV bodies {executed}/{total}".format(**sources),
                  f'({len(sources["unassigned"])} without probes)')
            print("During input trials {trial_executed}/{total}".format(**sources),
                  f'({len(sources["examples_only"])} only outside trials)')
            if library["missing"] and args.strict:
                print("No library hit:", ", ".join(library["missing"]))
    if args.require_all:
        gaps = coverage_gaps(report)
        if gaps:
            success = False
            if verbose:
                print("\n".join(gaps))
        report["full_check"] = dict(passed=success, gaps=gaps, require_compiler_trials=True,
                                    require_case_references=True)
    return success


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suites", nargs="*", help="area or suite, e.g. compiler stdlib.bytes")
    parser.add_argument("--list", action="store_true", help="show inventory without running tests")
    parser.add_argument("--strict", action="store_true", help="require all std, kernel, Lantern and compiler functions")
    parser.add_argument("--require-all", action="store_true",
                        help="include --strict --measure-stdlib and require input trials to reach "
                             "all SDK and compiler bodies, all measured compiler lines and branch outcomes, "
                             "and each named entry in a test that references it. Also check the Win64 source "
                             "kit (host simulation if necessary) and Android JNI on a Linux JVM")
    parser.add_argument("--winldap-report", type=Path, metavar="FILE",
                        help="include measured functions from the separate offline directory tests")
    parser.add_argument("--windows-report", type=Path, metavar="FILE",
                        help="include Win64 application library coverage from make check-windows-coverage")
    parser.add_argument("--compute-report", type=Path, metavar="FILE",
                        help="include the measured CPU and device functions from make check-compute-coverage")
    parser.add_argument("--service-report", type=Path, metavar="FILE",
                        help="include verified optional host clients from make check-service-clients")
    parser.add_argument("--winhttp-report", type=Path, metavar="FILE",
                        help="attach separately verified Win64 source kit coverage to a measured run")
    parser.add_argument("--android-http-report", type=Path, metavar="FILE",
                        help="attach separately verified Android HTTP coverage from a Linux JVM")
    parser.add_argument("--measure-stdlib", action="store_true",
                        help="build an isolated SDK with RustV function entry probes")
    parser.add_argument("--sdk-coverage", action="store_true",
                        help="include --measure-stdlib and record lines and branch outcomes "
                             "by function in the private SDK, Lantern, direct source tests and slice kernels")
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--report", type=Path, help="write a new JSON file and keep console progress")
    parser.add_argument("--progress-json", action="store_true",
                        help="with --report, print a JSON line per batch and final suite counts")
    parser.add_argument("--stage", choices=(0, 1, 2), type=int, default=1)
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--cases", type=int, default=64, help="generated trials per property")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--replay", type=int, help="run just this input in each property")
    mode.add_argument("--from-draw", type=int, metavar="INDEX",
                      help="run only generated inputs starting at this zero-based draw, skipping the fixed boundaries")
    mode.add_argument("--from-input", type=int, metavar="VALUE",
                      help="test consecutive input values starting here, skipping random draws and fixed boundaries")
    parser.add_argument("--timeout", type=int, default=180, help="seconds per compile-and-test batch")
    args = parser.parse_args()
    if args.require_all:
        args.strict = args.measure_stdlib = True
    if args.sdk_coverage or args.winhttp_report or args.android_http_report:
        args.measure_stdlib = True
    if not 0 <= args.seed <= MAX_INT or args.replay is not None and not 0 <= args.replay <= MAX_INT:
        parser.error("seed and replay input must fit unsigned 64-bit integers")
    if not 1 <= args.cases <= 100000 or not 1 <= args.timeout <= 3600:
        parser.error("choose 1..100000 cases and 1..3600 seconds")
    if args.from_draw is not None and not 0 <= args.from_draw <= MAX_INT - (args.cases - 1):
        parser.error("first and last draw must fit unsigned 64-bit integers")
    if args.from_input is not None and not 0 <= args.from_input <= MAX_INT - (args.cases - 1):
        parser.error("first and last input must fit unsigned 64-bit integers")
    if args.strict and args.suites:
        parser.error("--strict requires the full inventory")
    if args.measure_stdlib and args.list:
        parser.error("--measure-stdlib requires execution")
    if args.progress_json and (not args.report or args.list or args.json):
        parser.error("--progress-json requires --report without --list or --json")
    if args.report and (os.path.lexists(args.report) or not args.report.parent.is_dir()):
        parser.error("--report needs a new file in an existing directory")
    if not args.list and not (ROOT / "build" / f"rustv{args.stage}").is_file():
        parser.error(f"build/rustv{args.stage} is missing. Run make compiler build/rustv2")
    try:
        # Reject typos before copying or scanning the SDK. select() checks
        # the actual inventory again in case the tree changed meanwhile.
        if args.suites:
            check_selectors((name for _, name in suite_paths(ROOT)), args.suites)
        if args.list:
            return run(args, parser, ROOT)
        BUILD.mkdir(exist_ok=True, parents=True)
        with run_directory() as tmp:
            snapshot(Path(tmp))
            return run(args, parser, Path(tmp))
    except (OSError, ValueError, subprocess.SubprocessError) as exc:
        detail = (getattr(exc, "stderr", None) or b"")
        if isinstance(detail, bytes):
            detail = detail.decode("utf-8", "replace")
        parser.error(str(exc) + ("\n" + detail[-4000:] if detail else ""))


def run(args, parser, root):
    report = catalog(root)
    directory = report["winldap"]
    native = report["windows_native"]
    if args.winldap_report:
        proof = json.loads(args.winldap_report.read_bytes())
        directory["proof"] = contract_winldap.validate(proof, directory)
    if args.windows_report:
        proof = json.loads(args.windows_report.read_bytes())
        native["proof"] = contract_windows.validate(proof, native)
    compute = report["compute"]
    if args.compute_report:
        proof = json.loads(args.compute_report.read_bytes())
        compute["proof"] = contract_compute.validate(proof, compute)
    services = report["service_clients"]
    if args.service_report:
        proof = json.loads(args.service_report.read_bytes())
        services["proof"] = contract_services.validate(proof, services)
    platforms = (("Win64", report["winhttp"], args.winhttp_report),
                 ("Android JNI", report["android_http"], args.android_http_report))
    for _, kit, path in platforms:
        if path:
            kit["proof"] = contract_winhttp.read_report(path, kit, args.stage, trial_sequence)
    try:
        suites = select(report["suites"], args.suites)
    except ValueError as exc:
        parser.error(str(exc))
    report.update(suites=suites, seed=str(args.seed), trials=args.cases, stage=args.stage,
                  version=(ROOT / "VERSION").read_text(encoding="utf-8").strip(),
                  started=datetime.now(timezone.utc).isoformat(timespec="seconds"),
                  replay=None if args.replay is None else str(args.replay))
    if args.from_draw is not None:
        report["from_draw"] = str(args.from_draw)
    if args.from_input is not None:
        report["from_input"] = str(args.from_input)
    success = bool(suites) and not (args.strict and report["missing"])
    if not args.json and not args.progress_json:
        state = "verified" if "proof" in services else "check separately with make check-service-clients"
        reached = compute.get("proof", {}).get("hits", [])
        measured = f'{len(reached)}/{len(compute["bodies"])} functions reached' if reached else (
            "check separately with make check-compute-coverage")
        print(f'{report["stdlib"]} std, {report["sdk_exports"]} SDK package, '
              f'{report["kernels"]} kernel, {report["lantern_exports"]} Lantern '
              f'and {report["compiler"]} compiler functions, '
              f'{len(report["missing"])} without direct calls in the full inventory. '
              f'Optional host clients {len(services["bodies"])} bodies, {state}. '
              f'Optional compute {measured}. Optional WinLDAP {contract_winldap.summary(directory)}. '
              f'Optional native Windows {len(native["modules"])} modules, {contract_windows.summary(native)}',
              flush=True)
        if args.strict and report["missing"]:
            print("Missing:", ", ".join(report["missing"]))
    for label, kit, _ in platforms:
        if args.require_all and "proof" not in kit:
            kit["proof"] = contract_winhttp.measure(args, root, kit, trial_sequence,
                                                     android=kit is report["android_http"])
        if not args.json and not args.progress_json:
            if "proof" in kit:
                print(contract_winhttp.summary(kit, kit["proof"]), flush=True)
            else:
                print(f'Separate {label} kit: {len(kit["client"])} client and {len(kit["support"])} support '
                      'functions, verification pending', flush=True)
    if args.list:
        if not args.json:
            for s in suites:
                print(f'{s["name"]:30} {len(s["cases"]):3} tests, {len(s["calls"]):3} direct calls')
    else:
        context = nullcontext()
        if args.measure_stdlib:
            context = contract_coverage.measure(args.stage, root, args.sdk_coverage)
        with context as measurement:
            success &= execute(report, args, measurement, root)
    if args.report:
        # The dashboard owns a private temporary directory for each run.
        # Exclusive creation also protects an existing file or a symlink.
        try:
            with args.report.open("x", encoding="utf-8") as stream:
                # Keep room for per-function replay inputs in the lab's
                # bounded report reader, even for full 64-bit draws.
                json.dump(report, stream, separators=(",", ":"))
                stream.write("\n")
        except OSError as exc:
            parser.error(str(exc))
    if args.json:
        print(json.dumps(report))
    return 0 if success else 1


if __name__ == "__main__":
    sys.exit(main())
