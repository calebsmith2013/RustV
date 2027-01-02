# SPDX-License-Identifier: GPL-3.0-only
"""Link the portable input runner with private native RustV adapters."""
import json
import os
from pathlib import Path
import re
import subprocess

import contract_coverage

BLOCKING = "stdlib.blocking_dispatch"
TIMERS = "stdlib.timer_dispatch"
REPLAY = "stdlib.replay_dispatch"
SERIAL = "stdlib.serial_dispatch"
SYSTEM = "stdlib.system_handles"
WIN_HOST = "stdlib.windows_host"
WIN_POLICIES = {
    "windows_arguments": ("cli/windows_arguments",),
    "fs_lexical": ("fs/fs_lexical",),
    "glob_walk": ("fs/glob_walk", "fs/glob_cursor"),
    "console_window": ("io/io_read", "io/io_prefix"),
}
COMMAND = "stdlib.command_host"
COMMAND_PIPE = "tests/contracts/command_pipe.rv"
COMMAND_CORE = ("core/desktop/desktop_messages.rv", "core/json/json_string.rv", "core/json/json_path.rv")
RUNTIME = "stdlib.runtime_dispatch"
TEXTURE = "stdlib.texture_planes"
PLATFORM = "stdlib.platform_verifier"
APPLE_AUTHORITY = "tests/contracts/authority_apple.rv"
WINDOWS_AUTHORITY = "tests/contracts/authority_windows.rv"
TRUST_PEER = "core/http/trust_peer.rv"
PROVIDERS = "stdlib.service_providers"
PROVIDER_IO = "stdlib/modules/net/socket_io.rv"
CHANNEL = "stdlib.channel_errors"
VALUES = "stdlib.host_values"
HOST_URL = "stdlib.host_url"
SERVICE = "stdlib.service_host"
WATCH = "stdlib.watch_host"
SHELL_CALLS = "tests/contracts/service_shell_calls.rv"
WINDOWS_TIMER = "tests/contracts/service_windows.rv"
APPLE_CALLS = "tests/contracts/watch_apple_calls.rv"
WINDOWS_WATCH_CALLS = "tests/contracts/watch_windows_calls.rv"
FALLBACKS = "stdlib.host_fallbacks"
PARQUET = "stdlib.parquet_records"
GIT_TRANSPORT = "stdlib.git_transport_host"
SYSTEM_GIT = "stdlib.git_system"
SYSTEM_SQLITE = "stdlib.sqlite_system"
AWS_LC = "stdlib.aws_lc"
BYTE_INPUT = "stdlib.byte_input"
RECORD_MACROS = "stdlib.record_macros"
SHARED = "stdlib.shared_runtime"
RECORD_TRAITS = "stdlib.record_traits"
PIN_PROJECTIONS = "stdlib.pin_projections"
IDENTIFIER = "stdlib.identifier"
ASYNC_MACROS = "stdlib.async_macros"
ASYNC_BYTES = "stdlib.async_bytes"
FLOAT_TEXT = "stdlib.float_text"
BYTE_MATCHES = "stdlib.byte_matches"
INTEGER_TEXT = "stdlib.integer_text"
ONCE_VALUE = "stdlib.once_value"
SESSIONS = "stdlib.tls_sessions"
SESSION_POLICY = tuple(sorted(p for p in contract_coverage.docs_api.sdk_packages.CORE_PATHS.values()
                              if p.startswith("core/net/session_")))
CERTIFICATES = "stdlib.certificate_checks"
CERT_POLICY = ("core/time/civil_calendar.rv",
               *sorted(p for p in contract_coverage.docs_api.sdk_packages.CORE_PATHS.values()
                       if p.startswith("core/net/cert_")))
CERT_DATA = tuple("tests/contracts/stdlib/certs/" + name
                  for name in ("root.der", "issuer.der", "peer.der", "clear.der", "revoked.der", "message.sig"))
TLS_PROVIDER = "stdlib.tls_provider"
TLS_COMPARE = "stdlib.tls_compare"
SECRET_MEMORY = "stdlib.secret_memory"
PKI = "stdlib.pki_types"
SQLITE_DRIVER = "stdlib/sqlite_driver/lib.rv"
GIT_EXPORTS = "stdlib.git_exports"
GIT_CALLS = "tests/contracts/git_calls.rv"
HISTORY = "stdlib.git_history_host"
JSON_DIRECT = "stdlib.json_direct"
JSON_SERDE = "stdlib.json_serde"
JSON_HOST = "stdlib.json_host"
JSON_SCAN = ("bytes/utf8_decode", "json/json_string", "json/json_path", "json/json_scan",
             "json/json_raw", "json/json_pages", "json/json_stream", "json/json_value",
             "text/decimal_parse", "json/json_numbers", "json/json_parse", "json/json_typed",
             "json/json_access", "json/json_compact", "json/json_binding", "json/json_groups")
JSON_DECIMAL = ("text/decimal_parse", "text/decimal_shortest", "csv/csv_float")
RECORD_API = "stdlib/record_api/lib.rv"
MACRO_BRIDGE = ("core/runtime/macro_tokens.rv", "stdlib/runtime/macro_input.rv")
SHARED_KERNELS = ("runtime/shared_dispatch", "runtime/shared_signals", "runtime/shared_stream",
                  "runtime/ready_tasks", "runtime/timer_queue", "runtime/pin_fields",
                  "runtime/async_entry", "bytes/buffer_window")
SHARED_LIBS = (("bytes", ASYNC_BYTES), ("tokio_macros", ASYNC_MACROS),
               ("pin_project_lite", PIN_PROJECTIONS))
RECORD_KERNELS = ("record_signatures", "record_limits")
RECORD_CHECKS = ("record_channels", "record_access")
RECORD_FORMATS = {
    RECORD_MACROS: ("record_derive.rs", ("runtime/record_derive",)),
    INTEGER_TEXT: ("integer_digits.rs", ("json/integer_digits",)),
    BYTE_MATCHES: ("matching_bytes.rs", ("bytes/byte_search", "bytes/matching_bytes")),
    FLOAT_TEXT: ("float_digits.rs", JSON_DECIMAL),
}
JSON_ENCODER = ("json/json", "runtime/record_values", "runtime/record_adapter", "json/json_encode")
JSON_HOST_SUPPORT = {
    "json_source_host.rs": "stdlib/modules/json/source.rv",
    "json_pages_host.rs": "stdlib/modules/json/pages.rv",
    "json_input.rs": "stdlib/modules/json/input.rv",
    "json_output.rs": "stdlib/modules/json/output.rv",
}
JSON_SUPPORT = {
    "json_source_host.rs": "stdlib/modules/json/source.rv",
    "json_pages_host.rs": "stdlib/modules/json/pages.rv",
    "record_nodes_host.rs": "stdlib/modules/json/nodes.rv",
    "json_typed.rs": "stdlib/modules/json/typed.rv",
}
JSON_API = "stdlib/modules/json/api.rv"
CODECS = "stdlib.codec_streams"
GIT_STREAM_TEST = "tests/contracts/git_stream_fixture.rv"
METRICS = "stdlib.metric_adapters"
SOCKET = "stdlib.socket_io"
RETRY = "stdlib.socket_retry"
READY = "stdlib.socket_ready"
TEMPORARY = "stdlib.temporary_handles"
TEMPORARY_FIXTURES = {
    "temporary_devices.rs": "tests/contracts/temporary_devices.rv",
    "temporary_platform.rs": "tests/contracts/temporary_platform.rv",
}
PIPES = "stdlib.pipe_jobs"
PIPE_QUEUE = "stdlib.pipe_queue"
UNIX_HOST = "stdlib.unix_host"
FILE_WORKERS = "stdlib.file_workers"
CONNECT = "stdlib.connect_host"
WINDOWS_POLL = "stdlib.windows_poll"
WINDOWS_FILES = "stdlib.windows_files"
WINDOWS_LAYOUT = "stdlib/modules/platform/windows_security.rv"
WINDOWS_CALLS = "tests/contracts/windows_calls.rv"
PRIVATE = "stdlib.private_files"
BSD = "stdlib.bsd_watch"
BSD_QUEUE = "tests/contracts/bsd_queue.rv"
DEVICES = {
    PIPE_QUEUE: "pipe_device", UNIX_HOST: "unix_device", PRIVATE: "private_device", BSD: "bsd_device",
    WINDOWS_POLL: "windows_poll_device", WINDOWS_FILES: "windows_files_device",
    SYSTEM: "system_devices", WATCH: "watch_device", SERVICE: "service_windows",
    PLATFORM: "platform_device",
    PROVIDERS: "openssl_device", SYSTEM_GIT: "git_system_device", SYSTEM_SQLITE: "sqlite_system_device",
    AWS_LC: "aws_lc_device",
    BYTE_INPUT: "byte_input_device",
    RECORD_MACROS: "record_macros_device",
    SHARED: "shared_runtime_device",
    RECORD_TRAITS: "record_traits_device",
    PIN_PROJECTIONS: "pin_projections_device",
    IDENTIFIER: "identifier_device",
    ASYNC_MACROS: "async_macros_device",
    ASYNC_BYTES: "async_bytes_device",
    FLOAT_TEXT: "float_text_device",
    JSON_HOST: "json_host_device",
    BYTE_MATCHES: "byte_matches_device",
    INTEGER_TEXT: "integer_text_device",
    ONCE_VALUE: "once_value_device",
    SESSIONS: "session_device",
    CERTIFICATES: "certificate_device",
    TLS_PROVIDER: "tls_provider_device",
    TLS_COMPARE: "tls_compare_device",
    SECRET_MEMORY: "secret_memory_device",
    PKI: "pki_device",
    WIN_HOST: "windows_host_device", CONNECT: "connect_device",
}
PRIVATE_IO = ("core/io/io_prefix.rv", "core/io/io_send.rv")
PRIVATE_SUPPORT = {
    "read_prefix.rs": "stdlib/modules/io/read_prefix.rv",
    "output_blocks.rs": "stdlib/modules/io/output_blocks.rv",
}
LOCAL = "stdlib.local_frames"
LOCAL_SUPPORT = {
    "local_completion.rs": "tests/contracts/local_completion.rv",
    "task_clock.rs": "stdlib/modules/task/task_clock.rv",
    "task_gate.rs": "stdlib/modules/task/task_gate.rv",
}
LOCAL_STATE = ("core/runtime/task_state.rv", "core/runtime/task_schedule.rv", "core/runtime/task_queue.rv")
COLUMNS = "stdlib.csv_columns"
PCM = "stdlib.pcm_output"
WEB = "stdlib.web_adapters"
WEB_AUTH = "stdlib.web_auth"
BROWSER_COMPARISON = "core/hash/hash_equal.rv"
BROWSER_PROBES = {name: BROWSER_COMPARISON + "/" + name
                  for name in ("_browser_words", "_browser_equal")}
BROWSER = frozenset((WEB, WEB_AUTH))
HOST = {
    BLOCKING: "tests/contracts/blocking_fixture.rv",
    TIMERS: "tests/contracts/timer_fixture.rv",
    REPLAY: "tests/contracts/replay_fixture.rv",
    SERIAL: "tests/contracts/serial_fixture.rv",
    SYSTEM: "tests/contracts/system_fixture.rv",
    RUNTIME: "tests/contracts/runtime_fixture.rv",
    TEXTURE: "tests/contracts/texture_fixture.rv",
    PLATFORM: "tests/contracts/platform_fixture.rv",
    PROVIDERS: "tests/contracts/openssl_fixture.rv",
    CHANNEL: "tests/contracts/channel_fixture.rv",
    VALUES: "tests/contracts/values_fixture.rv",
    HOST_URL: "tests/contracts/url_fixture.rv",
    WIN_HOST: "tests/contracts/windows_host_fixture.rv",
    COMMAND: "tests/contracts/command_fixture.rv",
    SERVICE: "tests/contracts/service_fixture.rv",
    WATCH: "tests/contracts/watch_fixture.rv",
    FALLBACKS: "tests/contracts/fallback_fixture.rv",
    PCM: "tests/contracts/pcm_fixture.rv",
    PARQUET: "tests/contracts/parquet_fixture.rv",
    GIT_TRANSPORT: "tests/contracts/git_transport_fixture.rv",
    SYSTEM_GIT: "tests/contracts/git_system_fixture.rv",
    SYSTEM_SQLITE: "tests/contracts/sqlite_system_fixture.rv",
    AWS_LC: "tests/contracts/aws_lc_fixture.rv",
    BYTE_INPUT: "tests/contracts/byte_input_fixture.rv",
    RECORD_MACROS: "tests/contracts/record_macros_fixture.rv",
    SHARED: "tests/contracts/shared_runtime_fixture.rv",
    RECORD_TRAITS: "tests/contracts/record_traits_fixture.rv",
    PIN_PROJECTIONS: "tests/contracts/pin_projections_fixture.rv",
    IDENTIFIER: "tests/contracts/identifier_fixture.rv",
    ASYNC_MACROS: "tests/contracts/async_macros_fixture.rv",
    ASYNC_BYTES: "tests/contracts/async_bytes_fixture.rv",
    FLOAT_TEXT: "tests/contracts/float_text_fixture.rv",
    JSON_HOST: "tests/contracts/json_host_fixture.rv",
    BYTE_MATCHES: "tests/contracts/byte_matches_fixture.rv",
    INTEGER_TEXT: "tests/contracts/integer_text_fixture.rv",
    ONCE_VALUE: "tests/contracts/once_value_fixture.rv",
    SESSIONS: "tests/contracts/session_fixture.rv",
    CERTIFICATES: "tests/contracts/certificate_fixture.rv",
    TLS_PROVIDER: "tests/contracts/tls_provider_fixture.rv",
    TLS_COMPARE: "tests/contracts/tls_compare_fixture.rv",
    SECRET_MEMORY: "tests/contracts/secret_memory_fixture.rv",
    PKI: "tests/contracts/pki_fixture.rv",
    GIT_EXPORTS: "tests/contracts/git_export_fixture.rv",
    HISTORY: "tests/contracts/git_history_fixture.rv",
    SOCKET: "tests/contracts/socket_fixture.rv",
    RETRY: "tests/contracts/socket_retry_fixture.rv",
    READY: "tests/contracts/socket_ready_fixture.rv",
    TEMPORARY: "tests/contracts/temporary_fixture.rv",
    PIPES: "tests/contracts/pipe_fixture.rv",
    PIPE_QUEUE: "tests/contracts/pipe_queue_fixture.rv",
    UNIX_HOST: "tests/contracts/unix_fixture.rv",
    FILE_WORKERS: "tests/contracts/file_worker_fixture.rv",
    CONNECT: "tests/contracts/connect_fixture.rv",
    WINDOWS_POLL: "tests/contracts/windows_poll_fixture.rv",
    WINDOWS_FILES: "tests/contracts/windows_files_fixture.rv",
    PRIVATE: "tests/contracts/private_fixture.rv",
    BSD: "tests/contracts/bsd_fixture.rv",
    LOCAL: "tests/contracts/local_fixture.rv",
    COLUMNS: "tests/contracts/csv_columns_fixture.rv",
    JSON_DIRECT: "tests/contracts/record_fixture.rv",
    JSON_SERDE: "tests/contracts/serde_fixture.rv",
    CODECS: "tests/contracts/codec_fixture.rv",
    METRICS: "tests/contracts/metric_fixture.rv",
    WEB: "tests/contracts/web_fixture.rv",
    WEB_AUTH: "tests/contracts/web_auth_fixture.rv",
}
STREAM = "tests/contracts/web_stream.rv"
MEDIA = "tests/contracts/web_media.rv"
PCM_FIXTURES = {
    "device_test.rs": "tests/contracts/pcm_device.rv",
    "pcm_drivers.rs": "tests/contracts/pcm_drivers.rv",
    "pcm_callbacks.rs": "tests/contracts/pcm_alsa.rv",
}
METRIC_FIXTURES = {
    "metric_devices.rs": "tests/contracts/metric_devices.rv",
    "metric_cpu_windows.rs": "tests/contracts/metric_cpu_windows.rv",
    "metric_cpu_macos.rs": "tests/contracts/metric_cpu_macos.rv",
    "metric_pdh.rs": "tests/contracts/metric_pdh.rv",
}
METRIC_SUPPORT = {
    "pkg_host_metrics.rs": "stdlib/packages/host_metrics/lib.rv",
    "pkg_volume_metrics.rs": "stdlib/packages/volume_metrics/lib.rv",
    "pkg_windows_metrics.rs": "stdlib/packages/windows_metrics/lib.rv",
    "host_metrics_linux.rs": "stdlib/packages/host_metrics/linux.rv",
    "volume_metrics_linux.rs": "stdlib/packages/volume_metrics/linux.rv",
    "sample_text.rs": "stdlib/modules/io/sample_text.rv",
    "read_prefix.rs": "stdlib/modules/io/read_prefix.rv",
}
METRIC_KERNELS = ("host_counters", "volume_roots", "windows_counters")
PCM_STREAM = "tests/contracts/pcm_stream.rv"
PCM_CORE = ("core/audio/audio.rv", "core/audio/audio_device.rv")
SOURCES = {
    PCM: {
        "playback.rs": "stdlib/audio/lib.rv",
        "mock/device.rs": "stdlib/audio_device/lib.rv",
        "pcm_disabled.rs": "stdlib/audio_device/unavailable.rv",
        "pcm_alsa.rs": "stdlib/audio_device/alsa.rv",
        "pcm_audio_queue.rs": "stdlib/audio_device/audio_queue.rv",
        "pcm_wave_out.rs": "stdlib/audio_device/wave_out.rv",
    },
    TIMERS: {"timers.rs": "stdlib/modules/task/task_timers.rv"},
    REPLAY: {"timers.rs": "stdlib/modules/task/task_timers.rv",
             "budget.rs": "stdlib/modules/task/task_budget.rv",
             "replay.rs": "stdlib/modules/task/task_replay.rv"},
    BLOCKING: {"blocking.rs": "stdlib/modules/task/task_blocking.rv"},
    # Run the SDK entry point itself. There is no separately lowered copy.
    SERIAL: {},
    SYSTEM: contract_coverage.SYSTEM_ADAPTERS,
    RUNTIME: {},
    TEXTURE: {},
    PLATFORM: {f"host_http_{stem}.rs": f"stdlib/modules/http/http_{stem}.rv"
               for stem in ("verifier", "apple", "windows")},
    PROVIDERS: {f"openssl_{stem}.rs": f"stdlib/modules/openssl/{stem}.rv"
                for stem in ("crypto", "identity", "stream", "tls")} | {
                    "host_crypto_keys.rs": "stdlib/modules/hash/crypto_keys.rv"},
    CHANNEL: {"errors.rs": "stdlib/modules/task/task_error.rv"},
    VALUES: {"display.rs": "stdlib/modules/test/adapter.rv"},
    HOST_URL: {"host_url.rs": "stdlib/host_url/lib.rv"},
    WATCH: {name + ".rs": f"stdlib/modules/fs/{stem}.rv" for name, stem in (
        ("watch_poll", "watch_poll"), ("watch_linux", "watch_linux"), ("watch_apple", "watch_apple"),
        ("host_inotify", "inotify"), ("watch_change", "watch_events"),
        ("host_watch_windows", "watch_windows"))},
    WIN_HOST: {"wide_arguments.rs": "stdlib/modules/platform/windows_arguments.rv",
               "wide_paths.rs": "stdlib/modules/fs/fs_lexical.rv",
               "wide_glob.rs": "stdlib/modules/fs/glob.rv",
               "shown.rs": "stdlib/modules/fs/fs_paths.rv",
               "label.rs": "stdlib/modules/fs/tree_walk.rv",
               "console.rs": "stdlib/modules/terminal/terminal.rv",
               "machine.rs": "stdlib/modules/identifiers/ids.rv"},
    COMMAND: {"command_host.rs": "stdlib/modules/command/system.rv",
              "argument_host.rs": "stdlib/modules/command/cli.rv"},
    SERVICE: {"timer_host.rs": "stdlib/modules/service/service.rv",
              "timer_windows.rs": "stdlib/modules/platform/service_windows_login.rv",
              "host_service_shell.rs": "stdlib/modules/platform/service_shell.rv",
              "timer_json.rs": "stdlib/modules/json/source.rv"},
    FALLBACKS: {
        "unavailable.rs": "stdlib/modules/platform/admin_unavailable.rv",
        "absent_dimensions.rs": "stdlib/modules/terminal/terminal.rv",
        "absent_name.rs": "stdlib/modules/identifiers/ids.rv",
        "absent_terminal.rs": "stdlib/modules/io/io_adapter.rv",
        "absent_notify.rs": "stdlib/modules/command/system.rv",
        "absent_desktop.rs": "stdlib/modules/desktop/desktop.rv",
    },
    # The typed row API is part of the SDK. No separately linked copy.
    PARQUET: {},
    SYSTEM_GIT: {"git_system.rs": "stdlib/modules/git/git_system.rv"},
    SYSTEM_SQLITE: {"sqlite_system.rs": "stdlib/sqlite_driver/system.rv"},
    AWS_LC: {"aws_lc_driver.rs": "stdlib/aws_lc_driver/lib.rv"},
    BYTE_INPUT: {"untrusted.rs": "stdlib/byte_input/lib.rv"},
    RECORD_MACROS: {"serde_derive.rs": "stdlib/record_macros/lib.rv"},
    SHARED: {stem + ".rs": path for stem, path in contract_coverage.docs_api.sdk_packages.PACKAGE_SUPPORT.items()
             if path.startswith("stdlib/shared_runtime/")},
    RECORD_TRAITS: {stem + ".rs": path for stem, path in contract_coverage.docs_api.sdk_packages.PACKAGE_SUPPORT.items()
                    if path.startswith("stdlib/record_traits/") or path == "tools/record_build.rv"},
    PIN_PROJECTIONS: {"pin-project-lite.rs": "stdlib/pin_projections/lib.rv"},
    IDENTIFIER: {"unicode-ident.rs": "stdlib/identifier/lib.rv"},
    ASYNC_MACROS: {"tokio-macros.rs": "stdlib/async_macros/lib.rv"},
    ASYNC_BYTES: {"pkg_bytes.rs": "stdlib/async_bytes/lib.rv"},
    FLOAT_TEXT: {"zmij.rs": "stdlib/float_text/lib.rv"},
    JSON_HOST: {stem + ".rs": path for stem, path in contract_coverage.docs_api.sdk_packages.PACKAGE_SUPPORT.items()
                if path.startswith("stdlib/json_host/")},
    BYTE_MATCHES: {"memchr.rs": "stdlib/byte_matches/lib.rv"},
    INTEGER_TEXT: {"itoa.rs": "stdlib/integer_text/lib.rv"},
    ONCE_VALUE: {"once_cell.rs": "stdlib/once_value/lib.rv"},
    SESSIONS: {stem + ".rs": path for stem, path in contract_coverage.docs_api.sdk_packages.PACKAGE_SUPPORT.items()
               if path.startswith("stdlib/tls_sessions/")},
    CERTIFICATES: {stem + ".rs": path for stem, path in contract_coverage.docs_api.sdk_packages.PACKAGE_SUPPORT.items()
                   if path.startswith("stdlib/certificate_checks/")},
    TLS_PROVIDER: {stem + ".rs": path for stem, path in contract_coverage.docs_api.sdk_packages.PACKAGE_SUPPORT.items()
                   if path.startswith("stdlib/tls_provider/")},
    TLS_COMPARE: {"subtle.rs": "stdlib/tls_compare/lib.rv"},
    SECRET_MEMORY: {"zeroize.rs": "stdlib/secret_memory/lib.rv"},
    PKI: {"rustls-pki-types.rs": "stdlib/pki_types/lib.rv",
          "pki_server.rs": "stdlib/pki_types/server.rv",
          "pki_alg_id.rs": "stdlib/pki_types/alg_id.rv",
          "pki_containers.rs": "stdlib/pki_types/containers.rv",
          "pki_bundle.rs": "stdlib/pki_types/bundle.rv"},
    GIT_TRANSPORT: {"git_lfs.rs": "stdlib/modules/git/lfs.rv",
                    "git_names.rs": "stdlib/modules/git/git.rv",
                    "git_engine.rs": "stdlib/modules/git/git_public.rv"},
    GIT_EXPORTS: {},
    HISTORY: {"history_records.rs": "stdlib/modules/git/git_history.rv"},
    SOCKET: {"wire.rs": "stdlib/modules/net/socket_io.rv"},
    PIPES: {"pipe_jobs.rs": "stdlib/modules/platform/pipe_jobs.rv"},
    PIPE_QUEUE: {"windows_pipe.rs": "stdlib/modules/platform/windows_pipe.rv"},
    FILE_WORKERS: {"pages.rs": "stdlib/modules/hash/hash_files.rv"},
    CONNECT: {f"{part}.rs": f"stdlib/modules/platform/{part}.rv"
              for part in ("tcp_open_windows", "tcp_connect_worker", "unix_connect_worker")},
    WINDOWS_POLL: {"windows_poll.rs": "stdlib/modules/platform/windows_poll.rv"},
    WINDOWS_FILES: {"windows_private.rs": "stdlib/modules/platform/windows_private.rv",
                    "store.rs": "stdlib/modules/vault/vault.rv"},
    PRIVATE: {"private_state.rs": "stdlib/modules/platform/private_state_windows.rv"},
    BSD: {"host_kqueue.rs": "stdlib/modules/fs/kqueue.rv",
          "watch_bsd.rs": "stdlib/modules/fs/watch_bsd.rv"},
    UNIX_HOST: {stem + ".rs": "stdlib/modules/platform/" + stem + ".rv"
                for stem in ("unix_process", "unix_host", "unix_poll")},
    LOCAL: {f"host_{stem}.rs": f"stdlib/modules/net/{stem}.rv" for stem in
            ("local_socket_windows", "local_socket_unavailable", "local_frames")},
    COLUMNS: {"csv_column.rs": "stdlib/modules/csv/csv_typed.rv"},
    RETRY: {"fallback.rs": "stdlib/modules/net/net_host.rv"},
    READY: {"socket_ready.rs": "stdlib/modules/platform/socket_ready.rv",
            "tcp_wait.rs": "stdlib/modules/net/tcp_stream.rv"},
    JSON_DIRECT: {f"json_{stem}.rs": f"stdlib/modules/json/{stem}.rv" for stem in
                  ("record_binding", "record_collections", "record_pages", "value", "model")},
    JSON_SERDE: {f"json_{stem}.rs": f"stdlib/modules/json/{stem}.rv" for stem in
                 ("events", "input", "model", "output", "record_field", "record_values", "serde",
                  "tree", "typed", "value")},
    CODECS: contract_coverage.CODEC_ADAPTERS,
    METRICS: contract_coverage.METRIC_ADAPTERS,
    TEMPORARY: {stem + ".rs": path.relative_to(contract_coverage.ROOT).as_posix()
                for stem, path in contract_coverage.docs_api.sdk_packages.TEMPORARY_HOST.items()},
    WEB_AUTH: {
        "host_auth.rs": "stdlib/modules/hash/auth.rv",
        "host_hash.rs": "stdlib/modules/hash/hash.rv",
    },
    WEB: {
        "color_host.rs": "stdlib/modules/color/adapter.rv",
        "raster_host.rs": "stdlib/modules/raster/adapter.rv",
        "raster_filters.rs": "stdlib/modules/raster/filters.rv",
        **{f"sdl_host_{name}.rs": f"stdlib/modules/sdl/{name}.rv" for name in
           ("adapter", "audio_stream", "bitmap", "index", "mesh", "stamp", "stream", "wave")},
    },
}


def trait_sources():
    return {*SOURCES[RECORD_TRAITS].values(), *(f"core/runtime/{stem}.rv" for stem in RECORD_KERNELS)}


def direct_hits(name, hits):
    """Separate a fixture's own probes from calls into the linked SDK."""
    prefixes = tuple(path + "/" for path in SOURCES[name].values())
    direct = {key for key in hits if key.startswith(prefixes)}
    if name == WEB_AUTH:
        direct.update(hits.intersection(BROWSER_PROBES.values()))
    return direct


def files(name):
    if name == WEB_AUTH:
        return {HOST[name], *SOURCES[name].values(), BROWSER_COMPARISON}
    if name == GIT_TRANSPORT:
        return {HOST[name], *SOURCES[name].values(), "core/git/git_transport.rv", "core/url/url_transport.rv"}
    if name == FILE_WORKERS:
        return {HOST[name], *SOURCES[name].values(), "core/hash/hash_files.rv"}
    if name == HISTORY:
        return {HOST[name], *SOURCES[name].values(), "core/git/git_records.rv",
                "core/io/io_prefix.rv", PRIVATE_SUPPORT["read_prefix.rs"]}
    if name == COMMAND:
        return {HOST[name], *SOURCES[name].values(), COMMAND_PIPE, *COMMAND_CORE, "core/system/system.rv",
                *PRIVATE_IO, *PRIVATE_SUPPORT.values()}
    if name == SERVICE:
        return {HOST[name], *SOURCES[name].values(), *(f"core/{stem}.rv" for stem in JSON_SCAN),
                "core/runtime/service_json.rv", "core/runtime/service_policy.rv", "core/service/service.rv",
                WINDOWS_TIMER, SHELL_CALLS}
    if name in DEVICES:
        paths = {HOST[name], *SOURCES[name].values(), f"tests/contracts/{DEVICES[name]}.rv"}
        if name == PLATFORM:
            paths.update((APPLE_AUTHORITY, WINDOWS_AUTHORITY, TRUST_PEER))
        if name == PROVIDERS:
            paths.update((PROVIDER_IO, "core/net/trust_paths.rv", *CERT_POLICY, "core/net/distrusted_spki.bin"))
        if name == SYSTEM_SQLITE:
            paths.add(SQLITE_DRIVER)
        if name == SESSIONS:
            paths.update(SESSION_POLICY)
        if name == CERTIFICATES:
            paths.update((*CERT_POLICY, "core/net/distrusted_spki.bin", *CERT_DATA))
        if name == TLS_PROVIDER:
            paths.update(("core/net/tls_material.rv", "core/net/hpke_schedule.rv", "core/net/tls_groups.rv",
                          "core/net/tls_frames.rv",
                          "core/net/tls_keys.rv",
                          "tests/contracts/tls_records.rv", "tests/contracts/tls_signers.rv"))
        if name == AWS_LC:
            paths.add("core/system/aws_lc_errors.rv")
        if name == BYTE_INPUT:
            paths.add("core/bytes/input_cursor.rv")
        if name in (SHARED, ASYNC_MACROS, RECORD_MACROS, PIN_PROJECTIONS, JSON_HOST):
            paths.update(MACRO_BRIDGE)
        if name == SHARED:
            paths.update(f"core/{stem}.rv" for stem in SHARED_KERNELS)
            for _, adapter in SHARED_LIBS:
                paths.update(SOURCES[adapter].values())
            paths.update(("tests/contracts/shared_jobs.rv", "tests/contracts/shared_io_checks.rv"))
        if name == RECORD_MACROS:
            paths.update((RECORD_API, "tests/contracts/record_expansion.rv"))
        if name in (RECORD_MACROS, RECORD_TRAITS, JSON_HOST):
            paths.update(trait_sources())
        if name == RECORD_TRAITS:
            paths.update(f"tests/contracts/{stem}.rv" for stem in RECORD_CHECKS)
        if name == PIN_PROJECTIONS:
            paths.update(("core/runtime/pin_fields.rv","tests/contracts/projection_expansion.rv"))
        if name == IDENTIFIER:
            paths.update(("core/unicode/unicode_identifiers.bin", "core/unicode/identifier_ranges.rv"))
        if name == ASYNC_MACROS:
            paths.update(("core/runtime/async_entry.rv","tests/contracts/async_expansion.rv"))
        if name == ASYNC_BYTES:
            paths.add("core/bytes/buffer_window.rv")
        if name == JSON_HOST:
            paths.update(JSON_HOST_SUPPORT.values())
            paths.add(RECORD_API)
            paths.update(f"core/{stem}.rv" for stem in JSON_SCAN)
            for adapter, (_, parts) in RECORD_FORMATS.items():
                paths.update(SOURCES[adapter].values())
                paths.update(f"core/{stem}.rv" for stem in parts)
        if name in RECORD_FORMATS:
            paths.update(f"core/{stem}.rv" for stem in RECORD_FORMATS[name][1])
        if name == PKI:
            paths.update(("core/net/pki_names.rv", "core/net/pki_pem.rv", "core/url/url_address.rv"))
        if name == WIN_HOST:
            paths.update(f"core/{stem}.rv" for group in WIN_POLICIES.values() for stem in group)
        if name == WATCH:
            paths.update(("core/fs/watch_snapshot.rv", "core/fs/inotify.rv", "core/fs/fsevents.rv",
                          "core/fs/watch_windows.rv", APPLE_CALLS, WINDOWS_WATCH_CALLS))
        if name == BSD:
            paths.update(("core/fs/watch_snapshot.rv", BSD_QUEUE))
        if name == WINDOWS_FILES:
            paths.update(("core/fs/fs_write.rv", WINDOWS_LAYOUT, WINDOWS_CALLS))
        if name == PRIVATE:
            paths.update(("core/fs/fs_write.rv", *PRIVATE_IO, *PRIVATE_SUPPORT.values()))
        return paths
    if name == LOCAL:
        return {HOST[name], *SOURCES[name].values(), *LOCAL_SUPPORT.values(), *LOCAL_STATE,
                "core/io/io_frame.rv", "core/io/io.rv"}
    if name == TEXTURE:
        return {HOST[name], "stdlib/runtime/texture_adapter.rv", "stdlib/runtime/png_adapter.rv",
                *(f"core/runtime/texture_{part}.rv" for part in ("channels", "png", "write"))}
    if name == RUNTIME:
        return {HOST[name], "tests/contracts/runtime_probes.rv", "core/fs/unix_open.rv",
                *(f"stdlib/runtime/{stem}.rv" for stem in ("callbacks", "executor", "unix", "trace")),
                *(f"stdlib/prelude/{stem}.rv" for stem in ("prelude", "serial", "parallel"))}
    if name == TEMPORARY:
        return {HOST[name], *SOURCES[name].values(), *TEMPORARY_FIXTURES.values(),
                "core/fs/file_identity.rv", "core/fs/temporary_unix.rv", "core/fs/unix_open.rv"}
    if name == REPLAY:
        return {HOST[name], *SOURCES[name].values(), "core/runtime/ready_tasks.rv", "core/runtime/timer_queue.rv"}
    if name == TIMERS:
        return {HOST[name], *SOURCES[name].values(), "core/runtime/timer_queue.rv"}
    if name == PCM:
        return {HOST[name], *SOURCES[name].values(), *PCM_CORE, *PCM_FIXTURES.values(), PCM_STREAM}
    if name == METRICS:
        kernels = {f"core/system/{stem}.rv" for stem in METRIC_KERNELS}
        return {HOST[name], *SOURCES[name].values(), *METRIC_SUPPORT.values(), *METRIC_FIXTURES.values(),
                *kernels, "core/system/metric_text.rv", "core/io/io_prefix.rv", "core/fs/unix_open.rv"}
    if name in (JSON_DIRECT, JSON_SERDE):
        kernels = {f"core/{stem}.rv" for stem in (*JSON_SCAN, *JSON_DECIMAL, *JSON_ENCODER)}
        if name == JSON_SERDE:
            kernels.update(SOURCES[JSON_HOST].values())
            kernels.update(MACRO_BRIDGE)
            kernels.add(RECORD_API)
            kernels.update(trait_sources())
            for adapter, (_, parts) in RECORD_FORMATS.items():
                kernels.update(SOURCES[adapter].values())
                kernels.update(f"core/{stem}.rv" for stem in parts)
        return {HOST[name], JSON_API, *SOURCES[name].values(), *JSON_SUPPORT.values(), *kernels}
    if name == GIT_EXPORTS:
        return {HOST[name], GIT_CALLS}
    if name == CODECS:
        kernels = {f"core/compression/{stem}.rv" for group in contract_coverage.CODEC_MODULES.values()
                   for stem in group}
        return {HOST[name], *SOURCES[name].values(), *kernels, GIT_STREAM_TEST, "core/git/git_http.rv", "core/io/io_prefix.rv", "core/io/io_send.rv"}
    if name == BLOCKING:
        return {HOST[name], *SOURCES[name].values(), "core/runtime/blocking_jobs.rv"}
    return {HOST[name], *SOURCES[name].values()} | ({STREAM, MEDIA} if name == WEB else set())


def socket_fallback(code, function):
    """Build the real non-polling path without compiling a second network stack."""
    return native_body(code, function, "#[cfg(not(any(unix, windows)))]")


def native_body(code, function, guard=None):
    """Copy exactly one complete function, including any probes."""
    [(start, body)] = [(i, j) for key, i, j in contract_coverage.native_functions(code)
                       if key == function]
    masked = contract_coverage.NON_CODE.sub(lambda m: " " * len(m[0]), code)
    if guard:
        # The mask hides comments and also the quoted values in target_os
        # conditions. Check the original spelling at the last code token.
        end = len(masked[:start].rstrip())
        if not code[:end].endswith(guard):
            raise ValueError(f"expected {guard} before {function}")
    depth = 1
    for i in range(body, len(code)):
        if masked[i] == "{":
            depth += 1
        elif masked[i] == "}":
            depth -= 1
            if not depth:
                return code[start:i + 1] + "\n"
    raise ValueError(f"unclosed function {function}")


def runtime_column(code):
    """Run the same constructor with runtime arguments in the standalone fixture."""
    # Keep the installed SDK const for Record::COLUMNS. Only the separate
    # copy takes a probe. Extract the actual record and function body.
    shape, = re.findall(r"(?m)^pub struct Column\s*\{[^{}]*\}", code)
    constructor = native_body(code, "column")
    if not constructor.startswith("pub const fn column<"):
        raise ValueError("unexpected CSV column declaration")
    return shape + "\n" + constructor.replace("pub const fn ", "pub fn ", 1)


def disable_bindings(code, file, expected=1):
    """Keep the implementation and replace only the expected foreign call declarations."""
    code, count = re.subn(r'(?m)^( *)((?:unsafe )?extern "[^"\n]+" *\{)', r'\1#[cfg(any())]\n\1\2', code)
    if count != expected:
        raise ValueError(f"unexpected platform bindings in {file}")
    return code


def temporary_variants(output, file, code):
    """Exercise off-target functions, keeping probes on the originals."""
    # Only declarations of external platform calls are disabled. The
    # fixture supplies their signatures, extension methods and results.
    variants = {
        "rustv_temp_anonymous.rs": {"named_only.rs": ("named_only",)},
        "rustv_temp_publish.rs": {"wide.rs": ("wide",)},
        "rustv_temp_identity.rs": {"windows_handle.rs": (
            "open_entry_windows", "information_windows", "observe_portable",
            "open_entry_unsupported", "information_unsupported")},
        "rustv_temp_entropy.rs": {"windows_fill.rs": ("fill_windows",), "device_fill.rs": ("fill_device",)},
        "rustv_temp_getentropy.rs": {"blocks.rs": ("fill",)},
    }
    for target, names in variants.get(file, {}).items():
        selected = "".join(native_body(code, key) for key in names)
        if target in ("windows_handle.rs", "windows_fill.rs", "blocks.rs"):
            selected = disable_bindings(selected, file)
        (output / target).write_text(selected, encoding="utf-8")


def dependency(sdk, crate):
    # Local builds can retain dependencies from older SDKs. A measured
    # SDK contains only the exact Cargo artifacts used for that build.
    manifest = sdk / "sdk-deps.list"
    if manifest.is_file():
        deps = manifest.read_text(encoding="utf-8").splitlines()
    else:
        deps = (p.relative_to(sdk).as_posix() for p in (sdk / "stdlib-deps").glob("lib*.rlib"))
    # A workspace build can install a direct package such as rustv_temp
    # without a hash. Cargo's copy for measured builds has a hash suffix.
    pattern = rf"stdlib-deps/lib{re.escape(crate)}(?:-[\da-f]+)?\.rlib"
    libraries = [sdk / name for name in deps if re.fullmatch(pattern, name)]
    if not libraries:
        return None
    library, = libraries
    return library


def record_libraries(root, sdk, run, crates=("serde", "serde_json")):
    """Use one coherent set of libraries from the host kit or the test build."""
    selected = {name: dependency(sdk, name) for name in crates}
    if any(selected.values()):
        if not all(selected.values()):
            raise ValueError("incomplete Serde host SDK")
        return [arg for name, file in selected.items() for arg in ("--extern", f"{name}={file}")]

    # Direct kits omit these libraries. Use the test cache and keep only
    # files reported by this particular invocation.
    events = run("cargo", "build", "--offline", "--locked", "--config", root / "build/vendor.toml",
                 "--manifest-path", root / "stdlib/Cargo.toml", "--target-dir", root / "build/contracts/records",
                 "--config", "profile.dev.opt-level=0", *(part for crate in crates for part in ("-p", crate)),
                 "--message-format=json-render-diagnostics")
    search = set()
    for event in map(json.loads, events.splitlines()):
        if event["reason"] != "compiler-artifact":
            continue
        target = event["target"]
        for filename in event["filenames"]:
            path = Path(filename)
            if path.suffix == ".rlib" or "proc-macro" in target["kind"]:
                search.add(path.parent)
            if target["name"] in crates and path.suffix == ".rlib":
                selected[target["name"]] = path
    if not all(selected.values()):
        raise ValueError("Cargo did not report the Serde test libraries")
    flags = [arg for name, file in selected.items() for arg in ("--extern", f"{name}={file}")]
    return flags + [arg for directory in sorted(search) for arg in ("-L", f"dependency={directory}")]


def build(work, root, driver, suite, timeout, env, measured):
    sdk = driver.parent
    name = suite["name"]
    child = contract_coverage.worker_environment(env)

    def run(*command):
        return subprocess.run(command, cwd=work, env=child, capture_output=True,
                              check=True, timeout=timeout).stdout

    def lower(path):
        return run(driver, "project", "lower", root / path).decode("utf-8")

    # Expansion and build processes cannot call into rustv_std.
    # The device forwards their stderr within the current trial.
    def macro_probe(key):
        return f'\n    eprintln!("{contract_coverage.MARK}{key}");\n'

    run(driver, "emit-module", root / "tests/contracts/support.rv", root / suite["source"], "-o", "contract.rs")
    (work / "main.rs").write_text(lower(HOST[name]), encoding="utf-8")
    output = work
    flags = []
    if name == PLATFORM:
        run(driver, "emit-sync", root / TRUST_PEER, "-o", "plan.rs")
    if name == PROVIDERS:
        # Only the Linux service SDK normally links this provider.
        # Reuse its real asynchronous I/O traits without double-counting them.
        child["RUSTV_CORE_DIR"] = str(work)
        (work / "socket_io.rs").write_text(lower(PROVIDER_IO), encoding="utf-8")
        run(driver, "emit-sync", "--inline", *(root / p for p in CERT_POLICY), "-o", "cert_policy.rs")
        run(driver, "emit-sync", "--inline", root / "core/net/trust_paths.rv", "-o", "trust_paths.rs")
    if name == SESSIONS:
        child["RUSTV_CORE_DIR"] = str(work)
        run(driver, "emit-sync", "--inline", *(root / p for p in SESSION_POLICY), "-o", "tls_session.rs")
    if name == CERTIFICATES:
        child["RUSTV_CORE_DIR"] = str(work)
        run(driver, "emit-sync", "--inline", *(root / p for p in CERT_POLICY), "-o", "cert_policy.rs")
        for path in CERT_DATA:
            (work / Path(path).name).write_bytes((root / path).read_bytes())
    if name == TLS_PROVIDER:
        child["RUSTV_CORE_DIR"] = str(work)
        run(driver, "emit-sync", "--inline", root / "core/net/tls_material.rv",
            root / "core/net/hpke_schedule.rv", root / "core/net/tls_groups.rv",
            root / "core/net/tls_frames.rv",
            root / "core/net/tls_keys.rv", "-o", "tls_material.rs")
        for unit in ("tls_records", "tls_signers"):
            (work / f"{unit}.rs").write_text(lower(f"tests/contracts/{unit}.rv"), encoding="utf-8")
    if name == AWS_LC:
        # Use the installed SDK's prefixed symbols and the same error projection.
        child["RUSTV_CORE_DIR"] = child["OUT_DIR"] = str(work)
        (work / "provider.rs").write_text("mod bindings { pub use aws_lc_sys::CRYPTO_library_init; }\n")
        run(driver, "emit-sync", "--inline", root / "core/system/aws_lc_errors.rv", "-o", "aws_lc_errors.rs")
    if name == BYTE_INPUT:
        child["RUSTV_CORE_DIR"] = str(work)
        run(driver, "emit-sync", "--inline", root / "core/bytes/input_cursor.rv", "-o", "input_cursor.rs")
    if name == PIN_PROJECTIONS:
        child["RUSTV_CORE_DIR"] = str(work)
        run(driver, "emit-sync", "--inline", root / "core/runtime/pin_fields.rv", "-o", "pin_fields.rs")
    if name == IDENTIFIER:
        child["CARGO_MANIFEST_DIR"] = str(root / "stdlib/identifier")
        child["RUSTV_CORE_DIR"] = str(work)
        run(driver, "emit-sync", "--inline", root / "core/unicode/identifier_ranges.rv", "-o", "identifier_ranges.rs")
    if name == SHARED:
        child["RUSTV_CORE_DIR"] = str(work)
        for kernel in SHARED_KERNELS:
            run(driver, "emit-sync", "--inline", root / f"core/{kernel}.rv", "-o", Path(kernel).name + ".rs")
        for check in ("shared_jobs", "shared_io_checks"):
            (work / f"{check}.rs").write_text(lower(f"tests/contracts/{check}.rv"), encoding="utf-8")
    if name == ASYNC_MACROS:
        child["RUSTV_CORE_DIR"] = str(work)
        run(driver, "emit-sync", "--inline", root / "core/runtime/async_entry.rv", "-o", "async_entry.rs")
    if name == ASYNC_BYTES:
        child["RUSTV_CORE_DIR"] = str(work)
        run(driver, "emit-sync", "--inline", root / "core/bytes/buffer_window.rv", "-o", "buffer_window.rs")
    build_records = name in (JSON_SERDE, JSON_HOST) and not dependency(sdk, "serde_json")
    if name in (SHARED, ASYNC_MACROS, RECORD_MACROS, PIN_PROJECTIONS) or build_records:
        child["RUSTV_CORE_DIR"] = str(work)
        run(driver, "emit-sync", "--inline", root / MACRO_BRIDGE[0], "-o", "macro_tokens.rs")
        bridge = MACRO_BRIDGE[1]
        code = lower(bridge)
        if measured and name in (ASYNC_MACROS, PIN_PROJECTIONS, RECORD_MACROS):
            keys = {key: bridge + "/" + key for key in contract_coverage.definitions(root / bridge)}
            code = contract_coverage.instrument_native(code, keys, macro_probe)
        (work / "runtime_macro_input.rs").write_text(code, encoding="utf-8")
    if name == RECORD_MACROS or build_records:
        (work / "serde.rs").write_text(lower(RECORD_API), encoding="utf-8")
        for target, path in SOURCES[RECORD_TRAITS].items():
            (work / target).write_text(lower(path), encoding="utf-8")
    if name in (RECORD_TRAITS, RECORD_MACROS) or build_records:
        child["RUSTV_CORE_DIR"] = str(work)
        for stem in RECORD_KERNELS:
            run(driver, "emit-sync", "--inline", root / f"core/runtime/{stem}.rv", "-o", f"{stem}.rs")
    # Direct kits omit Serde. Build its test-only dependencies against the
    # same frozen sources used to exercise each adapter independently.
    for adapter, (kernel, parts) in RECORD_FORMATS.items():
        if name == adapter or build_records:
            child["RUSTV_CORE_DIR"] = str(work)
            run(driver, "emit-sync", "--inline", *(root / f"core/{stem}.rv" for stem in parts), "-o", kernel)
            if build_records:
                for target, path in SOURCES[adapter].items():
                    (work / target).write_text(lower(path), encoding="utf-8")
    if name == JSON_HOST or build_records:
        child["RUSTV_CORE_DIR"] = str(work)
        run(driver, "emit-sync", "--inline", *(root / f"core/{stem}.rv" for stem in JSON_SCAN),
            "-o", "json_host_scan.rs")
        for file, source in JSON_HOST_SUPPORT.items():
            (work / file).write_text(lower(source), encoding="utf-8")
        if name == JSON_HOST:
            # The device is the JSON crate. Link only its dependencies.
            flags += record_libraries(contract_coverage.ROOT, sdk, run, ("serde", "itoa", "memchr", "zmij"))
        else:
            for file, source in SOURCES[JSON_HOST].items():
                (work / file).write_text(lower(source), encoding="utf-8")
    if name == PKI:
        child["RUSTV_CORE_DIR"] = str(work)
        run(driver, "emit-sync", "--inline", root / "core/net/pki_names.rv",
            root / "core/url/url_address.rv", "-o", "pki_names.rs")
        run(driver, "emit-sync", "--inline", root / "core/net/pki_pem.rv", "-o", "pki_pem.rs")
    if name == SYSTEM_SQLITE:
        # Measure the standalone binding directly. The shared driver
        # already has an independent set of probes in the full SDK.
        child["RUSTV_CORE_DIR"] = str(work)
        (work / "sqlite_driver.rs").write_text(lower(SQLITE_DRIVER), encoding="utf-8")
    if name == FILE_WORKERS:
        run(driver, "emit-sync", "--inline", root / "core/hash/hash_files.rv", "-o", "plan.rs")
    if name == HOST_URL and not measured:
        # The host package links only rustv_modules. Ordinary replays use
        # its installed artifact. Only a measured run links a probed copy.
        library = dependency(sdk, "url")
        if library is None:
            raise ValueError("Missing host URL library in SDK")
        flags.extend(("--extern", f"rustv_fixture_url={library}", "--cfg", "linked_host_url"))
    # Exercise the embedding path only when the SDK provides it. Normal
    # kits can run all three fixtures directly on the RustV scheduler.
    if name in (TIMERS, BLOCKING, SERIAL) and (runtime := dependency(sdk, "tokio")):
        flags += ["--extern", f"tokio={runtime}", "--cfg", 'feature="shared-runtime"']
    if name == WIN_HOST:
        child["RUSTV_CORE_DIR"] = str(work)
        # argv expansion shares RvList<PathBuf> with the glob walker.
        runtime = {"glob_walk": ("--export-runtime",),
                   "windows_arguments": ("--use-runtime", "crate::glob::rustv")}
        for output_name, stems in WIN_POLICIES.items():
            run(driver, "emit-sync", *runtime.get(output_name, ()),
                *(root / f"core/{stem}.rv" for stem in stems), "-o", output_name + ".rs")
    if name == WATCH:
        child["RUSTV_CORE_DIR"] = str(work)
        for stem in ("watch_snapshot", "inotify", "fsevents", "watch_windows"):
            run(driver, "emit-sync", root / f"core/fs/{stem}.rv", "-o", stem + ".rs")
        flags.extend(("--extern", f"rustv_temp={dependency(sdk, 'rustv_temp')}"))
    if name == SERVICE:
        child["RUSTV_CORE_DIR"] = str(work)
        run(driver, "emit-sync", root / "core/runtime/service_policy.rv", "-o", "timer_policy.rs")
        run(driver, "emit-sync", *(root / f"core/{stem}.rv" for stem in JSON_SCAN),
            root / "core/runtime/service_json.rv", "-o", "schedules.rs")
        run(driver, "emit-sync", root / "core/runtime/service_policy.rv",
            root / "core/service/service.rv", "-o", "service.rs")
        flags.extend(("--extern", f"rustv_temp={dependency(sdk, 'rustv_temp')}"))
    if name == REPLAY:
        run(driver, "emit-sync", "--inline", root / "core/runtime/ready_tasks.rv",
            "-o", "ready_policy.rs")
    if name in (TIMERS, REPLAY):
        run(driver, "emit-sync", "--inline", root / "core/runtime/timer_queue.rv",
            "-o", "timer_policy.rs")
    if name == BSD:
        child["RUSTV_CORE_DIR"] = str(work)
        policy = (root / "core/fs/watch_snapshot.rv").read_text(encoding="utf-8")
        (work / "vnode.rv").write_text(policy[policy.index("struct _VnodePlan("):], encoding="utf-8")
        run(driver, "emit-sync", "vnode.rv", "-o", "vnode.rs")
    if name in (PRIVATE, WINDOWS_FILES):
        policy = (root / "core/fs/fs_write.rv").read_text(encoding="utf-8")
        (work / "policy.rv").write_text(policy[policy.index("fn _private_entry("):], encoding="utf-8")
        run(driver, "emit-sync", "policy.rv", "-o", "policy.rs")
    if name == WINDOWS_FILES:
        # Use the production layouts with scripted calls instead of linking
        # kernel32, advapi32 and crypt32. No host credentials are accessed.
        child["RUSTV_CORE_DIR"] = str(work)
        layout = disable_bindings(lower(WINDOWS_LAYOUT), WINDOWS_LAYOUT, expected=3)
        (work / "windows_security.rs").write_text(layout + "\n" + lower(WINDOWS_CALLS), encoding="utf-8")
    if name == COMMAND:
        child["RUSTV_CORE_DIR"] = str(work)
        run(driver, "emit-sync", root / "core/system/system.rv", "-o", "system.rs")
        run(driver, "emit-sync", *(root / path for path in COMMAND_CORE), "-o", "messages.rs")
        (work / "pipe.rs").write_text(lower(COMMAND_PIPE), encoding="utf-8")
    if name == HISTORY:
        run(driver, "emit-sync", root / "core/git/git_records.rv", "-o", "records.rs")
        run(driver, "emit-sync", root / "core/io/io_prefix.rv", "-o", "buffers.rs")
        (work / "read_prefix.rs").write_text(lower(PRIVATE_SUPPORT["read_prefix.rs"]), encoding="utf-8")
    if name in (PRIVATE, COMMAND):
        run(driver, "emit-sync", *(root / path for path in PRIVATE_IO), "-o", "buffers.rs")
        for file, source in PRIVATE_SUPPORT.items():
            (work / file).write_text(lower(source), encoding="utf-8")
    if name == LOCAL:
        # Use the shared policies for waits, frame lengths and short writes.
        # Only the three host adapters contribute direct source probes.
        child["RUSTV_CORE_DIR"] = str(work)
        run(driver, "emit-sync", "--inline", *(root / path for path in LOCAL_STATE), "-o", "task_state.rs")
        run(driver, "emit-sync", root / "core/io/io_frame.rv", "-o", "io_frame.rs")
        policy = (root / "core/io/io.rv").read_text(encoding="utf-8")
        (work / "local.rv").write_text(policy[policy.index("enum _Peer<T>"):], encoding="utf-8")
        run(driver, "emit-module", "local.rv", "-o", "pipelines.rs")
        for file, source in LOCAL_SUPPORT.items():
            (work / file).write_text(lower(source), encoding="utf-8")
    if name == TEMPORARY:
        output = work / "build"
        output.mkdir()
        run(driver, "emit-sync", root / "core/fs/file_identity.rv", root / "core/fs/temporary_unix.rv",
            root / "core/fs/unix_open.rv", "-o", output / "file_identity.rs")
        child["RUSTV_CORE_DIR"] = str(output)
        for file, source in TEMPORARY_FIXTURES.items():
            (output / file).write_text(lower(source), encoding="utf-8")
    if name in (JSON_DIRECT, JSON_SERDE):
        # Build each production binding from the same RustV scanner and
        # scalar writer. The latter requires full for both record ABIs.
        flags += ["--cfg", 'feature="full"']
        if name == JSON_SERDE:
            flags += ["--cfg", 'feature="serde-records"']
            # The source snapshot contains RustV fixtures. The pinned Cargo
            # workspace and offline registry live beside the test runner.
            flags += record_libraries(contract_coverage.ROOT, sdk, run, ("serde", "serde_json", "itoa"))
        child["RUSTV_CORE_DIR"] = str(work)

        def kernels(parts):
            return (root / f"core/{stem}.rv" for stem in parts)

        if build_records:
            (work / "csv.rs").write_bytes((work / "float_digits.rs").read_bytes())
        else:
            run(driver, "emit-sync", "--inline", *kernels(JSON_DECIMAL), "-o", "csv.rs")
        run(driver, "emit-module", *kernels(JSON_ENCODER), "-o", "json.rs")
        run(driver, "emit-sync", *kernels(JSON_SCAN), "-o", "json_scan.rs")
        for file, source in JSON_SUPPORT.items():
            if file in SOURCES[name]:
                continue  # Lower this one with source probes below.
            code = lower(source)
            (work / file).write_text(code, encoding="utf-8")
        api = lower(JSON_API)
        # Keep the record selector and both typed includes. The snapshot,
        # replay and stream APIs belong to other fixtures.
        start = api.index('#[path = "json_events.rs"]' if name == JSON_SERDE
                          else "use crate::json_scan::rustv as syntax;")
        end = api.index('#[doc(hidden)]\n#[path = "json_replay.rs"]', start)
        record = api[start:end] + 'include!("json_value.rs");\ninclude!("json_typed.rs");\n'
        record += 'pub(crate) use values::{rv_deserialized, rv_serialized};\n'
        if name == JSON_SERDE:
            # read_record lives in the API file, outside the typed includes.
            reader = api[api.index("pub(crate) fn read_record", end):]
            if measured:
                reader = contract_coverage.instrument_native(reader, {"read_record": JSON_API + "/read_record"})
            record += reader
        (work / "json_records.rs").write_text(record, encoding="utf-8")
    if name == PARQUET:
        flags = ["--extern", f"rustv_parquet={sdk}/librustv_parquet.rlib"]
    if name == BLOCKING:
        run(driver, "emit-sync", "--inline", root / "core/runtime/blocking_jobs.rv",
            "-o", "blocking_policy.rs")
    if name == CODECS:
        # The standalone packages cannot depend on the SDK's test sink.
        # Reuse their real core inputs and instrument only the wrappers.
        output = work / "build"
        standalone = [*contract_coverage.CODEC_MODULES, "git_http.rs", "block_io.rs"]
        contract_coverage.emit_modules(work, [output / file for file in standalone])
        child["RUSTV_CORE_DIR"] = str(output)
    if name == METRICS:
        # The public package calls in sdk_metrics use the real SDK. This
        # separately linked fixture supplies only scripted platform calls.
        output = work / "build"
        contract_coverage.emit_modules(work, [output / (stem + ".rs") for stem in METRIC_KERNELS])
        child["RUSTV_CORE_DIR"] = str(output)
        for file, source in {**METRIC_SUPPORT, **METRIC_FIXTURES}.items():
            (output / file).write_text(lower(source), encoding="utf-8")
    if name == WEB:
        # Re-emit plain cores so this separately linked test never claims
        # SDK lines. Only select the browser conditions in the adapters.
        output = work / "build"
        cores = ("color.rs", "raster.rs", "sdl_api.rs")
        contract_coverage.emit_modules(work, [output / f for f in cores])
        child["RUSTV_CORE_DIR"] = str(output)
        (work / "web_media.rs").write_text(lower(MEDIA), encoding="utf-8")
        flags = ["--cfg", "rustv_test_browser"]
    if name == WEB_AUTH:
        output = work / "build"
        contract_coverage.emit_modules(work, [output / f for f in ("hash.rs", "digests.rs")])
        if measured:
            # Only the browser path uses these functions. Keep the SDK's
            # public entry probes and line counts separate from this copy.
            path = output / "hash.rs"
            code = contract_coverage.instrument(path.read_text(encoding="utf-8"), BROWSER_PROBES)
            path.write_text(code, encoding="utf-8")
        child["RUSTV_CORE_DIR"] = str(output)
        flags = ["--cfg", "rustv_test_browser"]
    if name == PCM:
        # Compile the playback algorithm without duplicating SDK line probes.
        run(driver, "emit-sync", *(root / path for path in PCM_CORE), "-o", "audio.rs")
        child["RUSTV_CORE_DIR"] = str(work)
        # The wrapper imports the scripted device on every host. Compile
        # the real OS adapters separately against the in-process ABI fixtures.
        (work / "mock").mkdir()
        stream = lower(PCM_STREAM)
        for file in ("pcm_alsa.rs", "pcm_audio_queue.rs", "pcm_wave_out.rs", "pcm_unavailable.rs"):
            (work / "mock" / file).write_text(stream, encoding="utf-8")
        for file, source in PCM_FIXTURES.items():
            (work / file).write_text(lower(source), encoding="utf-8")
    for file, source in SOURCES[name].items():
        code = lower(source)
        if name == CODECS and file == "git_stream.rs":
            # The SDK already exports the four C symbols. Keep the fixture's
            # copy private so its probes cannot replace the production driver.
            if code.count("#[no_mangle]\n") != 4:
                raise ValueError("unexpected Git stream exports")
            code = code.replace("#[no_mangle]\n", "")
        if name == PKI and measured:
            # The measured copy calls the runtime probe even for constructors
            # normally usable in constant expressions.
            code = code.replace("pub const fn ", "pub fn ")
        if name == ONCE_VALUE and measured:
            # Instrument the two constructors only in the runtime fixture.
            if code.count("pub const fn new(") != 2:
                raise ValueError("unexpected one-time value constructors")
            code = code.replace("pub const fn new(", "pub fn new(")
        if name == INTEGER_TEXT and measured:
            # Only the measured constructor needs to write a runtime probe.
            if code.count("pub const fn new(") != 1:
                raise ValueError("unexpected integer buffer constructor")
            code = code.replace("pub const fn new(", "pub fn new(")
        if name == ASYNC_BYTES and measured:
            # Only instrumented copies of the static byte constructors need runtime calls.
            if code.count("pub const fn ") != 2:
                raise ValueError("unexpected static byte constructors")
            code = code.replace("pub const fn ", "pub fn ")
        if name == BYTE_INPUT and measured:
            # Only this instrumented copy needs a runtime probe on the constructor.
            if code.count("pub const fn from(") != 1:
                raise ValueError("unexpected byte input constructor")
            code = code.replace("pub const fn from(", "pub fn from(")
        if name == CERTIFICATES and measured and file == "certificate_identities.rs":
            # Only the runtime copy can record calls to the purpose constructors.
            if code.count("pub const fn ") != 4:
                raise ValueError("unexpected certificate purpose constructors")
            code = code.replace("pub const fn ", "pub fn ")
        if name == AWS_LC and measured:
            # Only the instrumented copy can call a runtime probe from this accessor.
            if code.count("pub const fn fips_version()") != 1:
                raise ValueError("unexpected AWS-LC version declaration")
            code = code.replace("pub const fn fips_version()", "pub fn fips_version()")
        if name == COLUMNS:
            code = runtime_column(code)
        if measured:
            browser = name in BROWSER
            symbols = (["column"] if name == COLUMNS else
                       contract_coverage.definitions(root / source, include_browser=browser))
            keys = {key: source + "/" + key for key in symbols}
            if name in (ASYNC_MACROS, PIN_PROJECTIONS, RECORD_MACROS) or file == "serde_core_build.rs":
                code = contract_coverage.instrument_native(code, keys, macro_probe)
            else:
                code = contract_coverage.instrument_native(code, keys, include_browser=browser)
        if name == WINDOWS_FILES and file == "store.rs":
            code = "".join(native_body(code, "cfg.windows." + method, "#[cfg(windows)]")
                           for method in ("restore", "persist"))
        if name == WATCH and file == "watch_change.rs":
            # Keep the event type and the rescan constructor. The test
            # sink records synchronous deliveries without a scheduler.
            code = code[code.index("#[derive(Clone)]"):code.index("pub(crate) struct Events")]
        if name == WATCH and file == "host_watch_windows.rs":
            code = disable_bindings(code, source) + "\n" + lower(WINDOWS_WATCH_CALLS)
        if name == PLATFORM and file == "host_http_windows.rs":
            code = disable_bindings(code, source) + "\n" + lower(WINDOWS_AUTHORITY)
        if name == PLATFORM and file == "host_http_apple.rs":
            code = disable_bindings(code, source, expected=2) + "\n" + lower(APPLE_AUTHORITY)
        if name == WATCH and file == "watch_apple.rs":
            code = disable_bindings(code, source, expected=3) + "\n" + lower(APPLE_CALLS)
        if name == WATCH and file == "host_inotify.rs":
            code = disable_bindings(code, source, expected=1)
            code += '\nuse super::{inotify_init1, inotify_add_watch, inotify_rm_watch};\n'
        if name == SERVICE and file == "host_service_shell.rs":
            code = disable_bindings(code, source, expected=2) + "\n" + lower(SHELL_CALLS)
        if name == SERVICE and file == "timer_json.rs":
            code = "".join(native_body(code, key) for key in
                           ("rv_fragment", "rv_joined"))
        if name == SERVICE and file == "timer_host.rs":
            # Resolve std explicitly in the nested host module as well.
            code = code.replace("mod host {", "mod host {\n    use super::std;", 1)
            # Exercise the other path and reader spellings on the same
            # fake home directory and memory-backed child stream.
            windows = native_body(code, "cfg.windows.worker_input", "#[cfg(windows)]")
            apple = native_body(code, "cfg.target_os.macos.login_path", '#[cfg(target_os = "macos")]')
            (work / "timer_other.rs").write_text(windows + apple, encoding="utf-8")
        if name == BSD:
            if file == "host_kqueue.rs":
                code = disable_bindings(code, file) + "\n" + lower(BSD_QUEUE)
            # Compile both record and filter variants independent of the host.
            check = 'target_os = "netbsd"'
            if check not in code:
                raise ValueError(f"missing NetBSD selector in {file}")
            alias = file.replace(".rs", "_netbsd.rs")
            variant = code.replace(check, "all()").replace("host_kqueue.rs", "host_kqueue_netbsd.rs")
            (output / alias).write_text(variant, encoding="utf-8")
            code = code.replace(check, "any()")
        if name in (PIPE_QUEUE, PRIVATE, WINDOWS_POLL) or file in ("unix_process.rs", "tcp_open_windows.rs"):
            code = disable_bindings(code, file)
        if name == FALLBACKS and file != "unavailable.rs":
            # Match both the qualified symbol and its platform guard.
            # Never run the current host's implementation in this fixture.
            if file == "absent_desktop.rs":
                method = native_body(code, "cfg.not.target_os.linux.SocketDirectory.open",
                                     '#[cfg(not(target_os = "linux"))]')
                code = "impl SocketDirectory {\n" + method + "}\n"
            elif file == "absent_notify.rs":
                code = native_body(code, "cfg.not.any.target_os.linux.target_os.macos.windows.notify",
                                   '#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]')
            else:
                symbol = {"absent_dimensions.rs": "rv_dimensions", "absent_name.rs": "rv_machine_name",
                          "absent_terminal.rs": "rv_secret_line"}[file]
                code = socket_fallback(code, "cfg.not.any.unix.windows." + symbol)
        if name == VALUES:
            # Check the private scalar formatter without deliberately failing
            # a test. The view, split and statistics types come from the SDK.
            code = native_body(code, "display")
        if name == WIN_HOST:
            if file == "wide_arguments.rs":
                code = disable_bindings(code, source)
            elif file == "wide_paths.rs":
                code = native_body(code, "prefix", "#[cfg(windows)]") + native_body(
                    code, "cfg.windows.decode", "#[cfg(windows)]")
            elif file == "wide_glob.rs":
                code = native_body(code, "command_matches", "#[cfg(windows)]")
            elif file in ("console.rs", "machine.rs"):
                key = "rv_dimensions" if file == "console.rs" else "rv_machine_name"
                code = disable_bindings(native_body(code, "cfg.windows." + key, "#[cfg(windows)]"), source)
            else:
                code = native_body(code, {"shown.rs": "rv_shown", "label.rs": "rv_label"}[file])
        if name == FILE_WORKERS:
            # Reuse the transfer loop and cleanup. The fixture supplies
            # page workers with individually closable request and reply queues.
            start = code.index("type Done =")
            end = code.index("#[derive(Clone)]", start)
            code = code[start:end] + "".join(native_body(code, symbol) for symbol in
                                              ("read_more", "stopped", "parallel"))
        if name == SYSTEM_SQLITE:
            (work / "sqlite_token.rs").write_text(native_body(code, "SQLITE_TRANSIENT"), encoding="utf-8")
        if name == SYSTEM_GIT:
            # Each test double owns a fresh copy of the function-local
            # OnceLock. Keep the same measured body and thread flag.
            (work / "git_ready.rs").write_text(code[:code.index("pub type git_object_t")], encoding="utf-8")
        if name == GIT_TRANSPORT:
            # Keep production method bodies and entry probes. The fixture
            # supplies memory-only files, environment and child handles.
            if file == "git_lfs.rs":
                code = (native_body(code, "engine_sandbox") + native_body(code, "ssh_bridge") +
                        "impl Drop for SshBridge {\n" + native_body(code, "SshBridge.drop") + "}\n")
            elif file == "git_names.rs":
                code = ("impl HttpsCredentials {\n" + native_body(code, "HttpsCredentials.store_record") + "}\n" +
                        native_body(code, "pinned") + native_body(code, "selected_ssh_identity"))
            else:
                code = "impl ExternalTransport {\n" + native_body(code, "ExternalTransport.bundled") + "}\n"
        if name == HISTORY:
            # Retain both complete From implementations and their probes.
            # The fixture supplies finite readers without invoking Git.
            begin = code.index("pub type HistoryEntry")
            end = code.rindex("#[derive(Clone)]", begin, code.index("pub struct GrepResult"))
            code = code[begin:end] + native_body(code, "read_bounded")
        if name == COMMAND and file == "argument_host.rs":
            code = native_body(code, "rv_display_raw") + native_body(code, "rv_native_tail")
        if name == COMMAND and file == "command_host.rs":
            # Preserve the cfg-specific probes when exercising all three
            # transports in one build. Each uses only the scripted pipe.
            code = code.replace("mod host {", "mod host {\n    use super::std;", 1)
            for target, functions in (("apple", ("cfg.target_os.macos.notify",)),
                                      ("windows", ("windows_helper", "cfg.windows.notify"))):
                other = "".join(native_body(code, key) for key in functions)
                (work / (target + "_notice.rs")).write_text(other, encoding="utf-8")
        if name == SYSTEM:
            # Keep complete lowered functions and their probe sites. The
            # platform fixture supplies the ABI records and system calls.
            code = "".join(native_body(code, key) for key, _, _ in
                           contract_coverage.native_functions(code))
        if file == "unix_host.rs":
            # Run the real display helpers independently of the
            # host cfg, without the nested includes or unit tests.
            code = "".join(native_body(code, key) for key in ("group", "inherit"))
        if file == "unix_poll.rs":
            code = "".join(native_body(code, key) for key in ("writable", "watch", "wait_readable"))
        if name == TEMPORARY:
            temporary_variants(output, file, code)
        if name == RETRY:
            code = socket_fallback(code, "on_socket")
        elif name == READY and file == "tcp_wait.rs":
            code = socket_fallback(code, "fallback_wait")
        elif name == READY:
            # Exercise the Windows startup path with a scripted poller.
            # Keep the queue, retry logic and their probes intact.
            code = code.replace("#[cfg(unix)]", "#[cfg(any())]")
            code = code.replace("#[cfg(windows)]", "#[cfg(all())]")
        if name in BROWSER:
            code = code.replace('target_family = "wasm"', "rustv_test_browser")
            code = code.replace('target_arch = "wasm32"', "rustv_test_browser")
        if file == "sdl_host_stream.rs":
            code += "\n" + lower(STREAM)
        (output / file).write_text(code, encoding="utf-8")
    if name == SHARED:
        # The test driver uses a different executor. Build a private
        # copy with all host features, using only the SDK's own inputs.
        libraries = []
        for crate, adapter in SHARED_LIBS:
            ((file, path),) = SOURCES[adapter].items()
            (work / file).write_text(lower(path), encoding="utf-8")
            kind = "rlib" if adapter == ASYNC_BYTES else "proc-macro"
            command = ["rustc", "--edition=2021", "--crate-type", kind, "--crate-name", crate, file]
            library = run(*command, "--print=file-names").decode().strip()
            run(*command, "-o", library)
            libraries.extend(("--extern", f"{crate}={work / library}"))
        selected = ("rt", "rt-multi-thread", "time", "test-util", "sync", "io-util", "fs", "macros")
        features = [item for feature in selected for item in ("--cfg", f'feature="{feature}"')]
        run("rustc", "--edition=2021", "--crate-type=rlib", "--crate-name=tokio", "tokio.rs",
            "-Funsafe-code", *features, *libraries, "--extern", f"rustv_std={sdk}/librustv_std.rlib",
            "-L", sdk, "-L", sdk / "stdlib-deps", "-o", "libtokio.rlib")
        flags.extend(("-L", f"dependency={work}"))
    if name == RECORD_TRAITS:
        # Build on the host, even when testing a different portable kit.
        child["OUT_DIR"] = str(work)
        builder = work / ("record-build.exe" if os.name == "nt" else "record-build")
        run("rustc", "--edition=2021", "-Funsafe-code", "serde_core_build.rs", "-o", builder)
        run(builder)
        child["RUSTV_RECORD_BUILD"] = str(builder)
        for stem in RECORD_CHECKS:
            fixture = lower(f"tests/contracts/{stem}.rv")
            (work / f"{stem}.rs").write_text(fixture, encoding="utf-8")
    if name in (ASYNC_MACROS, PIN_PROJECTIONS, RECORD_MACROS):
        # The procedural macro bridge runs inside rustc. Compile the actual
        # shared library here and exercise it from the test process so its
        # probes run during a trial, including the rejected declarations.
        reference = {ASYNC_MACROS: "async_expansion", PIN_PROJECTIONS: "projection_expansion",
                     RECORD_MACROS: "record_expansion"}[name]
        if name == RECORD_MACROS:
            serde = record_libraries(contract_coverage.ROOT, sdk, run, ("serde",))
            child["RUSTV_SERDE"] = serde[1]
            paths = [str(Path(serde[1].split("=", 1)[1]).parent)]
            paths.extend(arg.removeprefix("dependency=") for arg in serde[3::2])
            child["RUSTV_SERDE_DIRS"] = os.pathsep.join(dict.fromkeys(paths))
        (work / f"{reference}.rs").write_text(lower(f"tests/contracts/{reference}.rv"), encoding="utf-8")
        attr = ["rustc", "--edition=2021", "--crate-type=proc-macro",
                "--crate-name=rustv_attributes", "-Funsafe-code", *SOURCES[name]]
        library = run(*attr, "--print=file-names").decode().strip()
        run(*attr, "-o", work / library)
        child["RUSTV_ATTRIBUTES"] = f"rustv_attributes={work / library}"
    if name in DEVICES:
        stem = DEVICES[name]
        (output / f"{stem}.rs").write_text(lower(f"tests/contracts/{stem}.rv"), encoding="utf-8")
    if name == TEMPORARY or name in DEVICES:
        stem = DEVICES.get(name, "temporary_devices")
        crate = "rustv_" + stem
        device = work / f"lib{crate}.rlib"
        features = ["--cfg", 'feature="full"'] if name == WINDOWS_FILES else []
        if name == SHARED:
            features.extend(("-Funsafe-code", "-L", f"dependency={work}", "--extern", f"tokio={work}/libtokio.rlib"))
        if name == RECORD_TRAITS:
            features.extend(("--cfg", 'feature="rc"'))
        if name == JSON_HOST:
            features.extend(("--cfg", 'feature="full"', *flags))
        if name == PLATFORM:
            features.extend(("--extern", f"rustv_tls={dependency(sdk, 'rustv_tls')}"))
        if name == PROVIDERS:
            features.extend(("--cfg", "rustv_service_sdk"))
        if name in (CERTIFICATES, SESSIONS):
            features.extend(("-Funsafe-code", "--extern", f"aws_lc_rs={dependency(sdk, 'aws_lc_rs')}",
                             "--extern", f"pki_types={dependency(sdk, 'rustls_pki_types')}"))
        if name == SESSIONS:
            features.extend(("--extern", f"webpki={dependency(sdk, 'webpki')}"))
        if name in (AWS_LC, PKI, TLS_COMPARE, TLS_PROVIDER):
            features.extend(("--extern", f"aws_lc_sys={dependency(sdk, 'aws_lc_sys')}"))
        if name in (PKI, TLS_PROVIDER, SESSIONS):
            features.extend(("--extern", f"zeroize={dependency(sdk, 'zeroize')}"))
        if name == SYSTEM_SQLITE:
            from ctypes.util import find_library
            import sys
            linked = ((sys.platform == "linux" and find_library("sqlite3") == "libsqlite3.so.0")
                      or (sys.platform == "darwin" and find_library("sqlite3"))
                      or (sys.platform == "win32" and find_library("winsqlite3")))
            if linked:
                features.extend(("--cfg", "rustv_command_sdk", "--cfg", "linked_system_sqlite"))
        if name == SYSTEM_GIT:
            from ctypes.util import find_library
            import sys
            features.extend(("--cfg", "rustv_system_git"))
            if sys.platform == "linux" and find_library("git2") == "libgit2.so.1.9":
                features.extend(("--cfg", "linked_system_git"))
        if name == SERVICE:
            features.extend(("--extern", f"rustv_temp={dependency(sdk, 'rustv_temp')}"))
        run("rustc", "--edition=2021", f"--crate-name={crate}", "--crate-type=rlib", *features,
            "-Dunsafe-op-in-unsafe-fn", "-C", "overflow-checks=yes",
            "--extern", f"rustv_std={sdk}/librustv_std.rlib", "-L", sdk, "-L", sdk / "stdlib-deps",
            output / f"{stem}.rs", "-o", device)
        flags.extend(["--extern", f"{crate}={device}"])
    if name == GIT_EXPORTS:
        # Link the SDK archive, including its own probes. Keep raw pointers
        # in the test library so the host retains its unsafe-code ban.
        device = work / "librustv_git_calls.rlib"
        (work / "git_calls.rs").write_text(lower(GIT_CALLS), encoding="utf-8")
        run("rustc", "--edition=2021", "--crate-name=rustv_git_calls", "--crate-type=rlib",
            "--cfg", "rustv_contract", "-Dunsafe-op-in-unsafe-fn", "-C", "overflow-checks=yes",
            "--extern", f"rustv_git={dependency(sdk, 'rustv_git')}", "-L", sdk, "-L", sdk / "stdlib-deps",
            "git_calls.rs", "-o", device)
        flags.extend(["--extern", f"rustv_git_calls={device}"])
    if name == CODECS:
        # Keep the raw C pointers and exported symbols outside the safe host.
        device = work / "librustv_git_fixture.rlib"
        (work / "git_fixture.rs").write_text(lower(GIT_STREAM_TEST), encoding="utf-8")
        run("rustc", "--edition=2021", "--crate-name=rustv_git_fixture", "--crate-type=rlib",
            "-Dunsafe-op-in-unsafe-fn", "-C", "overflow-checks=yes", "--extern",
            f"rustv_std={sdk}/librustv_std.rlib", "-L", sdk, "-L", sdk / "stdlib-deps",
            "git_fixture.rs", "-o", device)
        flags.extend(["--extern", f"rustv_git_fixture={device}"])
    if name == METRICS:
        device = work / "librustv_metric_devices.rlib"
        run("rustc", "--edition=2021", "--crate-name=rustv_metric_devices", "--crate-type=rlib",
            "--cfg", "rustv_metric_fixture", "-Dunsafe-op-in-unsafe-fn", "-C", "overflow-checks=yes",
            "--extern", f"rustv_std={sdk}/librustv_std.rlib", "-L", sdk, "-L", sdk / "stdlib-deps",
            output / "metric_devices.rs", "-o", device)
        flags.extend(["--extern", f"rustv_metric_devices={device}"])
    if name == PCM:
        # Only the ABI test binary may call unsafe platform functions.
        # Preserve the SDK's prohibition on unsafe playback host code.
        device = work / "librustv_audio_device.rlib"
        run("rustc", "--edition=2021", "--crate-name=rustv_audio_device", "--crate-type=rlib",
            "--cfg", "rustv_pcm_fixture", "-C", "overflow-checks=yes", "--extern",
            f"rustv_std={sdk}/librustv_std.rlib", "-L", sdk, "-L", sdk / "stdlib-deps",
            "device_test.rs", "-o", device)
        flags.extend(["--extern", f"rustv_audio_device={device}"])
    app = work / ("adapters.exe" if os.name == "nt" else "adapters")
    run("rustc", *flags, "--edition=2021", "-Funsafe-code", "-Aunused", "-Anonstandard_style",
        "-C", "overflow-checks=yes",
        "--extern", f"rustv_std={sdk}/librustv_std.rlib", "--extern", f"rustv_modules={sdk}/librustv_modules.rlib",
        "-L", sdk, "-L", sdk / "stdlib-deps", "main.rs", "-o", app)
    return app
