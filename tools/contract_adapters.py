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
RUNTIME = "stdlib.runtime_dispatch"
CHANNEL = "stdlib.channel_errors"
VALUES = "stdlib.host_values"
PARQUET = "stdlib.parquet_records"
GIT_EXPORTS = "stdlib.git_exports"
JSON_DIRECT = "stdlib.json_direct"
JSON_SERDE = "stdlib.json_serde"
JSON_SCAN = ("bytes/utf8_decode", "json/json_string", "json/json_path", "json/json_scan",
             "json/json_raw", "json/json_pages", "json/json_stream", "json/json_value",
             "text/decimal_parse", "json/json_numbers", "json/json_parse", "json/json_typed",
             "json/json_access", "json/json_compact", "json/json_binding", "json/json_groups")
JSON_DECIMAL = ("text/decimal_parse", "text/decimal_shortest", "csv/csv_float")
JSON_ENCODER = ("json/json", "runtime/record_values", "runtime/record_adapter", "json/json_encode")
JSON_SUPPORT = {
    "json_source_host.rs": "stdlib/modules/json/source.rv",
    "json_pages_host.rs": "stdlib/modules/json/pages.rv",
    "record_nodes_host.rs": "stdlib/modules/json/nodes.rv",
    "json_typed.rs": "stdlib/modules/json/typed.rv",
}
JSON_API = "stdlib/modules/json/api.rv"
CODECS = "stdlib.codec_streams"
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
    SYSTEM: "system_devices",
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
BROWSER = frozenset((WEB, WEB_AUTH))
HOST = {
    BLOCKING: "tests/contracts/blocking_fixture.rv",
    TIMERS: "tests/contracts/timer_fixture.rv",
    REPLAY: "tests/contracts/replay_fixture.rv",
    SERIAL: "tests/contracts/serial_fixture.rv",
    SYSTEM: "tests/contracts/system_fixture.rv",
    RUNTIME: "tests/contracts/runtime_fixture.rv",
    CHANNEL: "tests/contracts/channel_fixture.rv",
    VALUES: "tests/contracts/values_fixture.rv",
    PCM: "tests/contracts/pcm_fixture.rv",
    PARQUET: "tests/contracts/parquet_fixture.rv",
    GIT_EXPORTS: "tests/contracts/git_export_fixture.rv",
    SOCKET: "tests/contracts/socket_fixture.rv",
    RETRY: "tests/contracts/socket_retry_fixture.rv",
    READY: "tests/contracts/socket_ready_fixture.rv",
    TEMPORARY: "tests/contracts/temporary_fixture.rv",
    PIPES: "tests/contracts/pipe_fixture.rv",
    PIPE_QUEUE: "tests/contracts/pipe_queue_fixture.rv",
    UNIX_HOST: "tests/contracts/unix_fixture.rv",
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
    CHANNEL: {"errors.rs": "stdlib/modules/task/task_error.rv"},
    VALUES: {"display.rs": "stdlib/modules/test/adapter.rv"},
    # The typed row API is part of the SDK. No separately linked copy.
    PARQUET: {},
    GIT_EXPORTS: {},
    SOCKET: {"wire.rs": "stdlib/modules/net/socket_io.rv"},
    PIPES: {"pipe_jobs.rs": "stdlib/modules/platform/pipe_jobs.rv"},
    PIPE_QUEUE: {"windows_pipe.rs": "stdlib/modules/platform/windows_pipe.rv"},
    WINDOWS_POLL: {"windows_poll.rs": "stdlib/modules/platform/windows_poll.rv"},
    WINDOWS_FILES: {"windows_private.rs": "stdlib/modules/platform/windows_private.rv"},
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


def files(name):
    if name in DEVICES:
        paths = {HOST[name], *SOURCES[name].values(), f"tests/contracts/{DEVICES[name]}.rv"}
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
        return {HOST[name], JSON_API, *SOURCES[name].values(), *JSON_SUPPORT.values(), *kernels}
    if name == CODECS:
        kernels = {f"core/compression/{stem}.rv" for group in contract_coverage.CODEC_MODULES.values()
                   for stem in group}
        return {HOST[name], *SOURCES[name].values(), *kernels, "core/io/io_prefix.rv", "core/io/io_send.rv"}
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
    if guard and not masked[:start].rstrip().endswith(guard):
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
    code, count = re.subn(r'(?m)^( *)((?:unsafe )?extern )', r'\1#[cfg(any())]\n\1\2', code)
    if count != expected:
        raise ValueError(f"unexpected platform bindings in {file}")
    return code


def temporary_variants(output, file, code):
    """Exercise off-target functions, keeping probes on the originals."""
    # Only declarations of external platform calls are disabled. The
    # fixture supplies their signatures, extension methods and results.
    variants = {
        "rustv_temp_anonymous.rs": {"named_only.rs": ("named_only",)},
        "rustv_temp_named.rs": {"wide.rs": ("wide",)},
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
        pattern = rf"stdlib-deps/lib{re.escape(crate)}-[\da-f]+\.rlib"
        libraries = [sdk / name for name in deps if re.fullmatch(pattern, name)]
    else:
        libraries = list((sdk / "stdlib-deps").glob(f"lib{crate}-*.rlib"))
    if not libraries:
        return None
    library, = libraries
    return library


def record_libraries(root, sdk, run):
    """Use the host kit as a pair, or build only the optional test dependencies."""
    crates = ("serde", "serde_json")
    selected = {name: dependency(sdk, name) for name in crates}
    if any(selected.values()):
        if not all(selected.values()):
            raise ValueError("incomplete Serde host SDK")
        return [arg for name, file in selected.items() for arg in ("--extern", f"{name}={file}")]

    # Direct-record SDKs ship neither library. Keep these two Cargo targets
    # in the test cache and use only files reported for this invocation.
    events = run("cargo", "build", "--offline", "--locked", "--config", root / "build/vendor.toml",
                 "--manifest-path", root / "stdlib/Cargo.toml", "--target-dir", root / "build/contracts/records",
                 "--config", "profile.dev.opt-level=0", "-p", "serde", "-p", "serde_json",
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

    run(driver, "emit-module", root / "tests/contracts/support.rv", root / suite["source"], "-o", "contract.rs")
    (work / "main.rs").write_text(lower(HOST[name]), encoding="utf-8")
    output = work
    flags = []
    # Exercise the embedding path only when the SDK provides it. Normal
    # kits can run all three fixtures directly on the RustV scheduler.
    if name in (TIMERS, BLOCKING, SERIAL) and (runtime := dependency(sdk, "tokio")):
        flags += ["--extern", f"tokio={runtime}", "--cfg", 'feature="shared-runtime"']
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
    if name == PRIVATE:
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
            flags += record_libraries(contract_coverage.ROOT, sdk, run)
        child["RUSTV_CORE_DIR"] = str(work)

        def kernels(parts):
            return (root / f"core/{stem}.rv" for stem in parts)

        run(driver, "emit-sync", "--inline", *kernels(JSON_DECIMAL), "-o", "csv.rs")
        run(driver, "emit-module", *kernels(JSON_ENCODER), "-o", "json.rs")
        run(driver, "emit-sync", *kernels(JSON_SCAN), "-o", "json_scan.rs")
        for file, source in JSON_SUPPORT.items():
            if file in SOURCES[name]:
                continue  # Lower this one with source probes below.
            code = lower(source)
            if file == "json_source_host.rs":
                # The scanner subset excludes the storage session policies.
                code = code.replace("pub(super) use crate::storage::{rv_assigned, rv_disk_host, "
                                    "rv_locked, rv_session_backed};", "")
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
            record += api[api.index("pub(crate) fn read_record", end):]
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
        standalone = [*contract_coverage.CODEC_MODULES, "block_io.rs"]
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
        child["RUSTV_CORE_DIR"] = str(output)
        # Use the browser build's pinned provider and feature selection.
        # This runs the browser adapter on the host, without a wasm sysroot.
        from build_web_frontend import worker_provider
        provider = worker_provider()
        equality = output / "libconstant_time_eq.rlib"
        run("rustc", "--crate-name=constant_time_eq", "--crate-type=rlib", "--edition=2021",
            "--cfg", 'feature="std"', provider / "src/lib.rs", "-o", equality)
        flags = ["--cfg", "rustv_test_browser", "--extern", f"constant_time_eq={equality}"]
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
        if name == COLUMNS:
            code = runtime_column(code)
        if measured:
            browser = name in BROWSER
            symbols = (["column"] if name == COLUMNS else
                       contract_coverage.definitions(root / source, include_browser=browser))
            keys = {key: source + "/" + key for key in symbols}
            code = contract_coverage.instrument_native(code, keys, include_browser=browser)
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
        if name in (PIPE_QUEUE, PRIVATE, WINDOWS_POLL) or file == "unix_process.rs":
            code = disable_bindings(code, file)
        if name == VALUES:
            # Check the private scalar formatter without deliberately failing
            # a test. The view, split and statistics types come from the SDK.
            code = native_body(code, "display")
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
    if name in DEVICES:
        stem = DEVICES[name]
        (output / f"{stem}.rs").write_text(lower(f"tests/contracts/{stem}.rv"), encoding="utf-8")
    if name == TEMPORARY or name in DEVICES:
        stem = DEVICES.get(name, "temporary_devices")
        crate = "rustv_" + stem
        device = work / f"lib{crate}.rlib"
        features = ["--cfg", 'feature="full"'] if name == WINDOWS_FILES else []
        run("rustc", "--edition=2021", f"--crate-name={crate}", "--crate-type=rlib", *features,
            "-Dunsafe-op-in-unsafe-fn", "-C", "overflow-checks=yes",
            "--extern", f"rustv_std={sdk}/librustv_std.rlib", "-L", sdk, "-L", sdk / "stdlib-deps",
            output / f"{stem}.rs", "-o", device)
        flags.extend(["--extern", f"{crate}={device}"])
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
