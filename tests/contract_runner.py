# SPDX-License-Identifier: GPL-3.0-only
"""Exercise contract discovery, failed runs and single-input replay."""
from argparse import Namespace
from contextlib import redirect_stderr, redirect_stdout
from io import BytesIO, StringIO
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import contracts
import contract_coverage
import contract_kernels
import contract_sites
import contract_winhttp
import contract_compute
import contract_winldap
import contract_windows
import contract_services
import stdlib_progress

report = contracts.catalog()
ldap_kit = report["winldap"]
assert contract_winldap.SOURCES <= report["file_ids"].keys()
assert {body.rsplit("/", 1)[0] for body in ldap_kit["bodies"]} == contract_winldap.SOURCES
host_hits = contract_winldap.selected(ldap_kit, "host")
wine_hits = contract_winldap.selected(ldap_kit, "win64")
assert set(host_hits) < set(wine_hits) < set(ldap_kit["bodies"])
assert "stdlib/windows/directory/policy_rules.rv/_policy_collect" in host_hits
assert "stdlib/windows/directory/checks.rv/Fake.query" in host_hits
assert "stdlib/windows/directory/example.rv/main" in wine_hits
assert "stdlib/windows/directory/winldap.rv/Session.connect" not in wine_hits
directory_report = dict(source_id=ldap_kit["source_id"], targets={"host": host_hits})
for targets in ({"host": host_hits}, {"host": host_hits, "win64": wine_hits}):
    current = dict(directory_report, targets=targets)
    assert contract_winldap.validate(current, ldap_kit) == current
for bad in (None, dict(directory_report, source_id="older"),
            *(dict(directory_report, targets=m) for m in (
                {}, {"win64": wine_hits}, {"host": host_hits[:-1]}, {"host": wine_hits},
                {"host": host_hits, "unknown": host_hits}, {"host": host_hits, "win64": host_hits},
                {"host": host_hits, "win64": ldap_kit["bodies"]}))):
    try:
        contract_winldap.validate(bad, ldap_kit)
    except ValueError:
        continue
    raise AssertionError("accepted invalid directory coverage")

native = report["windows_native"]
assert contract_windows.SOURCES <= report["file_ids"].keys()
assert {body.rsplit("/", 1)[0] for body in native["bodies"]} == contract_windows.SOURCES
assert set(native["shared_with_winldap"]) == contract_winldap.SOURCES & contract_windows.SOURCES
assert "stdlib/windows/tables.rv" in native["shared_with_winldap"]
assert "stdlib/windows/winhttp.rv" not in contract_windows.SOURCES
required = sorted(contract_windows.REQUIRED)
windows_report = dict(source_id=native["source_id"], target=contract_windows.TARGET, hits=required)
assert contract_windows.validate(windows_report, native) == windows_report
for bad in (None, dict(windows_report, source_id="old"), dict(windows_report, target="host"),
            *(dict(windows_report, hits=hits) for hits in (
                None, [], required[:-1], required[::-1], required + required[-1:], required + [None],
                sorted(required + ["stdlib/windows/winhttp.rv/Handle.drop"])))):
    try:
        contract_windows.validate(bad, native)
    except ValueError:
        continue
    raise AssertionError("accepted invalid native Windows coverage")

compute = report["compute"]
assert contract_compute.SOURCES <= report["file_ids"].keys()
assert {key.rsplit("/", 1)[0] for key in compute["bodies"]} == contract_compute.SOURCES
for devices in ([], ["opencl-cpu"], ["vulkan"], ["opencl", "vulkan"]):
    hits = contract_compute.selected(compute, devices)
    proof = dict(source_id=compute["source_id"], devices=devices, hits=hits)
    assert contract_compute.validate(proof, compute) == proof
    assert ("stdlib/compute/geometry.rv/dispatch_grid" in hits) == bool(devices)
    for name in ("buffers", "pair"):
        assert (f"stdlib/compute/lib.rv/{name}" in hits) == bool(devices)
    for name in ("upload_f32", "apply_f32", "download_f32", "shape", "reshape", "Allocation.drop",
                 "node", "view", "add", "graph_f32", "replay_f32"):
        assert f"stdlib/compute/lib.rv/{name}" in hits
    for name in ("graph_size", "graph_slot", "graph_plan"):
        assert f"stdlib/compute/graph.rv/{name}" in hits
    for name in ("record", "submit_graph", "replay"):
        assert f"stdlib/compute/replay.rv/{name}" in hits
    assert ("stdlib/compute/vulkan.rv/Gpu.encode" in hits) == ("vulkan" in devices)
    assert ("stdlib/compute/opencl.rv/Device.enqueue" in hits) == any(d.startswith("opencl") for d in devices)
    assert ("stdlib/compute/geometry.rv/buffer_sizes" in hits) == bool(devices)
    assert "stdlib/compute/geometry.rv/plan" in hits
    assert "stdlib/compute/cpu_rows.rv/cpu_finish" in hits
    assert "stdlib/compute/cpu_rows.rv/cpu_add" in hits
    for name in ("run", "upload", "download", "retire"):
        assert (f"stdlib/compute/vulkan.rv/Gpu.{name}" in hits) == ("vulkan" in devices)
        assert (f"stdlib/compute/opencl.rv/Device.{name}" in hits) == any(d.startswith("opencl") for d in devices)
    assert "stdlib/compute/cpu_rows.rv/cpu_rows" in hits
    for name in ("providers", "select_provider", "transfer_f32"):
        assert f"stdlib/compute/execution.rv/{name}" in hits
    for bad in [None, {}, dict(proof, devices=["unknown"]), dict(proof, devices=[[]]),
                dict(proof, source_id=""), dict(proof, hits=hits[1:]), dict(proof, hits=hits + ["extra"])]:
        try:
            contract_compute.validate(bad, compute)
        except ValueError:
            continue
        raise AssertionError("accepted invalid compute coverage")
assert hits == compute["bodies"]

services = report["service_clients"]
assert contract_services.SOURCES <= report["file_ids"].keys()
assert services["bodies"] and len(services["bodies"]) == len(set(services["bodies"]))
assert {key.rsplit("/", 1)[0] for key in services["bodies"]} == contract_services.SOURCES
complete = dict(source_id=services["source_id"], hits=services["bodies"])
assert contract_services.validate(complete, services) == complete
for invalid in [None, {}, dict(complete, source_id=""), dict(complete, hits=complete["hits"][1:]),
                dict(complete, hits=complete["hits"] + ["extra"]),
                dict(complete, hits=complete["hits"] + complete["hits"][:1])]:
    try:
        contract_services.validate(invalid, services)
    except ValueError:
        pass
    else:
        raise AssertionError("accepted invalid optional client report")
assert re.fullmatch("[0-9a-f]{64}", report["source_id"])

# Platform evidence is optional for SDK work, but a supplied file must
# cover the exact client, helper inventory, compiler stage and input plan.
kit = report["winhttp"]
assert not kit.get("proof") and kit["client"] and kit["support"]
assert {key.rsplit("/", 1)[0] for key in kit["client"] + kit["support"]} == contract_winhttp.SOURCES
assert contract_winhttp.SOURCES <= report["file_ids"].keys()
android = report["android_http"]
assert not android.get("proof") and android["client"] and android["support"]
assert {key.rsplit("/", 1)[0] for key in android["client"] + android["support"]} == contract_winhttp.ANDROID_SOURCES
assert contract_winhttp.ANDROID_SOURCES <= report["file_ids"].keys()
assert set(contract_winhttp.ANDROID_JAVA) <= report["file_ids"].keys()
assert "stdlib/android/trust.rv/Frame.verify" in android["client"]
assert not contract_winhttp.ANDROID_SOURCES & contract_winhttp.SOURCES
last = str(contracts.MAX_INT)
observed = {name: last for name in kit["client"]}
proof = dict(mode="win64", stage=2, source_id=kit["source_id"], hits=sorted(kit["client"] + kit["support"]),
             first_inputs=observed, seed=last, trials=2, count=2, replay=None,
             from_input=str(contracts.MAX_INT - 1), from_draw=None)


def checked_kit(data):
    return contract_winhttp.validate(data, kit, 2, contracts.trial_sequence)


assert checked_kit(proof) == proof
jvm = dict(proof, mode="jvm", source_id=android["source_id"], hits=sorted(android["client"] + android["support"]),
           first_inputs=dict.fromkeys(android["client"], last))
assert contract_winhttp.validate(jvm, android, 2, contracts.trial_sequence) == jvm
for delta in (dict(mode="win64"), dict(mode="host"), dict(stage=1), dict(source_id="a"*64),
              dict(hits=jvm["hits"][:-1]), dict(first_inputs={}), dict(first_inputs=observed)):
    try:
        contract_winhttp.validate(dict(jvm, **delta), android, 2, contracts.trial_sequence)
    except ValueError:
        pass
    else:
        raise AssertionError(f"accepted invalid Android report {delta}")
portable = contract_winhttp.client_names(kit, "host")
assert portable and portable < set(kit["client"])
simulation = dict(proof, mode="host", hits=sorted(portable | set(kit["support"])),
                  first_inputs=dict.fromkeys(portable, last))
assert checked_kit(simulation) == simulation
with patch.object(contract_winhttp.shutil, "which", return_value=None):
    assert contract_winhttp.mode_for("auto", "rustc", "wine") == "host"
    try:
        contract_winhttp.mode_for("win64", "rustc", "wine")
    except ValueError as error:
        assert "requires" in str(error)
    else:
        raise AssertionError("silently simulated a required Win64 run")
with patch.object(contract_winhttp.shutil, "which", return_value="/test"), \
        patch.object(contract_winhttp.subprocess, "run", side_effect=subprocess.CalledProcessError(1, [])):
    try:
        contract_winhttp.mode_for("auto", "rustc", "runner")
    except subprocess.CalledProcessError:
        pass
    else:
        raise AssertionError("silently simulated a failed compiler command")
assert checked_kit(dict(proof, from_input=None, replay=last, count=1))
client = kit["client"][0]
for delta in (dict(mode="jvm"), dict(mode="unknown"), dict(mode="host"), dict(stage=1), dict(stage=True),
              dict(source_id="0"*64), dict(seed=42),
              dict(seed=str(1 << 64)), dict(from_input=last), dict(from_draw="0"),
              dict(count=1), dict(trials=False), dict(replay=last), dict(hits=proof["hits"][:-1]),
              dict(hits=proof["hits"] + [client]), dict(hits=[None]),
              dict(first_inputs={k: v for k, v in observed.items() if k != client}),
              dict(first_inputs={**observed, client: "0"}), dict(first_inputs={**observed, client: 1}),
              dict(first_inputs={**observed, "unknown": last})):
    try:
        checked_kit(dict(proof, **delta))
    except ValueError:
        pass
    else:
        raise AssertionError(f"accepted invalid Win64 report {delta}")


# Full checks gather their own platform result unless one was supplied.
# Exercise the actual input selection without invoking a compiler here.
def check_platform_run(require_all, supplied=None, supplied_jvm=None):
    def measured(options, _work, inputs, _root):
        assert list(inputs) == [str(contracts.MAX_INT - 1), last]
        return dict(jvm if options.mode == "jvm" else simulation)

    args = Namespace(require_all=require_all, strict=True, suites=[], winhttp_report=supplied,
                     android_http_report=supplied_jvm, service_report=None, compute_report=None,
                     winldap_report=None, windows_report=None,
                     json=True, cases=2, stage=2, seed=contracts.MAX_INT, replay=None, from_draw=None,
                     from_input=contracts.MAX_INT - 1, report=None, list=False, measure_stdlib=True,
                     sdk_coverage=True)
    initial = dict(suites=report["suites"][:1], missing=[], winhttp=dict(kit), android_http=dict(android),
                   winldap=dict(report["winldap"]), windows_native=dict(report["windows_native"]),
                   service_clients=dict(report["service_clients"]), compute=dict(report["compute"]))
    with patch.object(contracts, "catalog", return_value=initial), \
            patch.object(contract_winhttp, "execute", side_effect=measured) as platform, \
            patch.object(contract_coverage, "measure"), patch.object(contracts, "execute", return_value=True), \
            redirect_stdout(StringIO()):
        assert contracts.run(args, None, ROOT) == 0
    assert platform.call_count == (sum(p is None for p in (supplied, supplied_jvm)) if require_all else 0)
    assert initial["android_http"].get("proof") == (jvm if require_all or supplied_jvm else None)
    return initial["winhttp"].get("proof")


assert check_platform_run(False) is None
assert check_platform_run(True) == simulation
assert "Missing Android JNI checks on a host JVM" in contracts.coverage_gaps(dict(android_http=android))
assert "Missing Win64 check or host simulation" in contracts.coverage_gaps(dict(winhttp=kit))
assert "Missing Win64 check or host simulation" not in contracts.coverage_gaps(dict(winhttp=dict(kit, proof=simulation)))


marker = (contract_coverage.MARK + client + "\n").encode()
trace = b"RustV trial 4\n" + marker + b"RustV trial 5\nRustV trials done\n"
assert contract_winhttp.events(marker) == ({client}, {})
assert contract_winhttp.events(trace, ("4", "5")) == ({client}, {client: "4"})
for broken in (trace.split(b"RustV trials done")[0], trace.replace(b"4", b"6"), trace + trace,
               trace.replace(b"RustV trial 5\n", b""), b"RustV trials done\n"):
    try:
        contract_winhttp.events(broken, ("4", "5"))
    except ValueError:
        pass
    else:
        raise AssertionError("accepted incomplete Win64 input trace")
with tempfile.TemporaryDirectory(dir=ROOT / "build") as tmp:
    result = Path(tmp) / "kit.json"
    contract_winhttp.write_report(result, proof)
    assert check_platform_run(True, result) == proof
    jvm_result = Path(tmp) / "android.json"
    contract_winhttp.write_report(jvm_result, jvm)
    assert check_platform_run(True, result, jvm_result) == proof
    assert check_platform_run(True, None, jvm_result) == simulation
    assert contract_winhttp.read_report(result, kit, 2, contracts.trial_sequence) == proof
    try:
        contract_winhttp.write_report(result, {})
    except FileExistsError:
        pass
    else:
        raise AssertionError("overwrote a previous Win64 result")
    result.write_bytes(b" " * (1024 * 1024 + 1))
    try:
        contract_winhttp.read_report(result, kit, 2, contracts.trial_sequence)
    except ValueError as error:
        assert "1 MiB" in str(error)
    else:
        raise AssertionError("read an oversized Win64 result")

# A file new to this checkout has no old coverage sites to match against.
# Keep current declarations and explicitly linked inputs in the catalog.
inputs_by_suite = {suite["name"]: set(suite["input_files"]) for suite in report["suites"]}
for inputs in inputs_by_suite.values():
    assert "tests/contracts/support.rv" in inputs
    assert inputs <= report["file_ids"].keys(), inputs - report["file_ids"].keys()
for suite_name, required in {
    "stdlib.math_f32": {"core/math/angles.rv", "core/math/elementary.rv"},
    "stdlib.compression": {"core/compression/compression.rv", "stdlib/modules/compression/adapter.rv",
                           "stdlib/modules/compression/gzip_memory.rv", "core/compression/codec_buffers.rv"},
    "stdlib.codec_buffers": {"core/compression/codec_buffers.rv"},
    "compiler.operations": {"compiler/operations.rv"},
    "compiler.native_builder": {"tools/native/calls.rv", "tools/native/headers.rv",
                                "tools/native/lower.rv", "tools/native/tokens.rv"},
    "stdlib.net_tls": {"tests/contracts/tls_peer.rv"},
    "stdlib.codec_streams": {"tests/contracts/codec_fixture.rv", "core/io/io_send.rv",
                             "tests/contracts/git_stream_fixture.rv", "core/compression/zlib_read.rv",
                             "core/compression/zlib_write.rv", "core/git/git_http.rv",
                             "core/io/io_prefix.rv", "core/compression/zstd_frame.rv",
                             "core/compression/snappy.rv", *contract_coverage.CODEC_ADAPTERS.values()},
    "stdlib.channel_errors": {"stdlib/modules/task/task_error.rv", "tests/contracts/channel_fixture.rv"},
    "stdlib.host_values": {"stdlib/modules/test/adapter.rv", "tests/contracts/values_fixture.rv",
                           "core/error/error.rv", "core/math/elementary.rv"},
    "stdlib.host_url": {"tests/contracts/url_fixture.rv", "stdlib/host_url/lib.rv"},
    "stdlib.byte_input": {"tests/contracts/byte_input_fixture.rv", "tests/contracts/byte_input_device.rv",
                          "stdlib/byte_input/lib.rv", "core/bytes/input_cursor.rv"},
    "stdlib.shared_runtime": {"tests/contracts/shared_runtime_fixture.rv",
                               "tests/contracts/shared_runtime_device.rv", "tests/contracts/shared_jobs.rv",
                               "tests/contracts/shared_io_checks.rv", "core/runtime/shared_dispatch.rv",
                               "core/runtime/shared_signals.rv", "core/runtime/shared_stream.rv",
                               "core/runtime/ready_tasks.rv", "core/runtime/timer_queue.rv",
                               "core/bytes/buffer_window.rv", "stdlib/async_bytes/lib.rv",
                               "stdlib/async_macros/lib.rv", "stdlib/pin_projections/lib.rv",
                               "core/runtime/macro_tokens.rv", "stdlib/runtime/macro_input.rv",
                               *contracts.contract_adapters.SOURCES["stdlib.shared_runtime"].values()},
    "stdlib.record_traits": {"tests/contracts/record_traits_fixture.rv", "tests/contracts/record_traits_device.rv",
                             "tests/contracts/record_access.rv", "tests/contracts/record_channels.rv",
                             "tools/record_build.rv", "core/runtime/record_limits.rv",
                             "core/runtime/record_signatures.rv", "stdlib/record_traits/lib.rv",
                             "stdlib/record_traits/record_de.rv"},
    "stdlib.record_macros": {"tests/contracts/record_macros_fixture.rv", "tests/contracts/record_macros_device.rv",
                           "stdlib/record_api/lib.rv", "stdlib/record_macros/lib.rv", "core/runtime/record_derive.rv",
                           "core/runtime/macro_tokens.rv", "stdlib/runtime/macro_input.rv",
                            "tests/contracts/record_expansion.rv"},
    "stdlib.pin_projections": {"tests/contracts/pin_projections_fixture.rv", "tests/contracts/pin_projections_device.rv",
                           "stdlib/pin_projections/lib.rv", "core/runtime/pin_fields.rv",
                           "core/runtime/macro_tokens.rv", "stdlib/runtime/macro_input.rv",
                            "tests/contracts/projection_expansion.rv"},
    "stdlib.identifier": {"tests/contracts/identifier_fixture.rv", "tests/contracts/identifier_device.rv",
                           "stdlib/identifier/lib.rv", "core/unicode/identifier_ranges.rv",
                          "core/unicode/unicode_identifiers.bin"},
    "stdlib.async_macros": {"tests/contracts/async_macros_fixture.rv", "tests/contracts/async_macros_device.rv",
                           "stdlib/async_macros/lib.rv", "core/runtime/async_entry.rv",
                           "core/runtime/macro_tokens.rv", "stdlib/runtime/macro_input.rv",
                            "tests/contracts/async_expansion.rv"},
    "stdlib.async_bytes": {"tests/contracts/async_bytes_fixture.rv", "tests/contracts/async_bytes_device.rv",
                           "stdlib/async_bytes/lib.rv", "core/bytes/buffer_window.rv"},
    "stdlib.float_text": {"tests/contracts/float_text_fixture.rv", "tests/contracts/float_text_device.rv",
                          "stdlib/float_text/lib.rv", "core/csv/csv_float.rv",
                          "core/text/decimal_parse.rv", "core/text/decimal_shortest.rv"},
    "stdlib.byte_matches": {"tests/contracts/byte_matches_fixture.rv", "tests/contracts/byte_matches_device.rv",
                            "stdlib/byte_matches/lib.rv", "core/bytes/byte_search.rv", "core/bytes/matching_bytes.rv"},
    "stdlib.integer_text": {"tests/contracts/integer_text_fixture.rv", "tests/contracts/integer_text_device.rv",
                            "stdlib/integer_text/lib.rv", "core/json/integer_digits.rv"},
    "stdlib.once_value": {"tests/contracts/once_value_fixture.rv", "tests/contracts/once_value_device.rv",
                             "stdlib/once_value/lib.rv"},
    "stdlib.tls_sessions": {"tests/contracts/session_fixture.rv", "tests/contracts/session_device.rv",
                             *contracts.contract_adapters.SESSION_POLICY,
                             *contracts.contract_adapters.SOURCES["stdlib.tls_sessions"].values()},
    "stdlib.certificate_checks": {"tests/contracts/certificate_fixture.rv", "tests/contracts/certificate_device.rv",
                                  "core/net/distrusted_spki.bin", *contracts.contract_adapters.CERT_POLICY,
                                  *contracts.contract_adapters.CERT_DATA,
                                  *contracts.contract_adapters.SOURCES["stdlib.certificate_checks"].values()},
    "stdlib.session_flow": {"core/net/session_flow.rv", "core/net/session_limits.rv"},
    "stdlib.session_wire": {"core/net/session_wire.rv", "core/net/session_credentials.rv",
                            "core/net/session_hello.rv", "core/net/session_extensions.rv",
                            "core/net/session_tickets.rv", "core/net/session_retry.rv",
                            "core/net/session_negotiation.rv"},
    "stdlib.cert_policy": {"core/net/distrusted_spki.bin", *contracts.contract_adapters.CERT_POLICY,
                           "tests/contracts/stdlib/certs/peer.der", "tests/contracts/stdlib/certs/issuer.der",
                           "tests/contracts/stdlib/certs/revoked.der"},
    "stdlib.tls_provider": {"tests/contracts/tls_provider_fixture.rv", "tests/contracts/tls_provider_device.rv",
                            "core/net/tls_material.rv", "core/net/hpke_schedule.rv", "core/net/tls_groups.rv",
                            "core/net/tls_frames.rv",
                            "core/net/tls_keys.rv",
                            "tests/contracts/tls_records.rv", "tests/contracts/tls_signers.rv",
                            *contracts.contract_adapters.SOURCES["stdlib.tls_provider"].values()},
    "stdlib.tls_compare": {"tests/contracts/tls_compare_fixture.rv", "tests/contracts/tls_compare_device.rv",
                             "stdlib/tls_compare/lib.rv"},
    "stdlib.secret_memory": {"tests/contracts/secret_memory_fixture.rv", "tests/contracts/secret_memory_device.rv",
                             "stdlib/secret_memory/lib.rv"},
    "stdlib.pki_types": {"tests/contracts/pki_fixture.rv", "tests/contracts/pki_device.rv",
                         "core/net/pki_names.rv", "core/net/pki_pem.rv", "core/url/url_address.rv",
                         "stdlib/pki_types/lib.rv", "stdlib/pki_types/alg_id.rv", "stdlib/pki_types/bundle.rv",
                         "stdlib/pki_types/containers.rv", "stdlib/pki_types/server.rv"},
    "stdlib.windows_host": {"tests/contracts/windows_host_fixture.rv", "tests/contracts/windows_host_device.rv",
                            "stdlib/modules/platform/windows_arguments.rv", "stdlib/modules/fs/fs_lexical.rv",
                            "stdlib/modules/fs/glob.rv", "stdlib/modules/fs/fs_paths.rv",
                            "stdlib/modules/fs/tree_walk.rv", "stdlib/modules/terminal/terminal.rv",
                            "stdlib/modules/identifiers/ids.rv", "core/cli/windows_arguments.rv",
                            "core/fs/fs_lexical.rv", "core/fs/glob_walk.rv", "core/fs/glob_cursor.rv",
                            "core/io/io_read.rv", "core/io/io_prefix.rv"},
    "stdlib.command_host": {"tests/contracts/command_fixture.rv", "tests/contracts/command_pipe.rv",
                            "stdlib/modules/command/system.rv", "stdlib/modules/command/cli.rv",
                            "core/system/system.rv", "core/desktop/desktop_messages.rv",
                            "core/json/json_string.rv", "core/json/json_path.rv",
                            "core/io/io_prefix.rv", "core/io/io_send.rv",
                            "stdlib/modules/io/read_prefix.rv", "stdlib/modules/io/output_blocks.rv"},
    "stdlib.watch_host": {"tests/contracts/watch_device.rv", "tests/contracts/watch_fixture.rv",
                          "stdlib/modules/fs/watch_poll.rv", "stdlib/modules/fs/watch_linux.rv",
                          "stdlib/modules/fs/inotify.rv", "stdlib/modules/fs/watch_events.rv",
                          "core/fs/watch_snapshot.rv", "core/fs/inotify.rv", "core/fs/fsevents.rv",
                          "stdlib/modules/fs/watch_apple.rv", "tests/contracts/watch_apple_calls.rv",
                          "stdlib/modules/fs/watch_windows.rv", "tests/contracts/watch_windows_calls.rv",
                          "core/fs/watch_windows.rv"},
    "stdlib.service_host": {"tests/contracts/service_fixture.rv", "stdlib/modules/service/service.rv",
                            "tests/contracts/service_windows.rv", "tests/contracts/service_shell_calls.rv",
                            "stdlib/modules/platform/service_windows_login.rv",
                            "stdlib/modules/platform/service_shell.rv",
                            "stdlib/modules/json/source.rv", "core/runtime/service_json.rv",
                            "core/runtime/service_policy.rv", "core/service/service.rv"},
    "stdlib.host_fallbacks": {"tests/contracts/fallback_fixture.rv", "stdlib/modules/desktop/desktop.rv",
                              "stdlib/modules/command/system.rv", "stdlib/modules/io/io_adapter.rv",
                              "stdlib/modules/terminal/terminal.rv", "stdlib/modules/identifiers/ids.rv",
                              "stdlib/modules/platform/admin_unavailable.rv"},
    "stdlib.system_handles": {"tests/contracts/system_fixture.rv", "tests/contracts/system_devices.rv",
                              *contract_coverage.SYSTEM_ADAPTERS.values()},
    "stdlib.runtime_dispatch": {"tests/contracts/runtime_fixture.rv", "tests/contracts/runtime_probes.rv",
                                "stdlib/prelude/prelude.rv", "stdlib/prelude/serial.rv",
                                "stdlib/prelude/parallel.rv", "stdlib/runtime/trace.rv",
                                "stdlib/runtime/unix.rv", "stdlib/runtime/callbacks.rv",
                                "stdlib/runtime/executor.rv", "core/fs/unix_open.rv"},
    "stdlib.parquet_records": {"tests/contracts/parquet_fixture.rv"},
    "stdlib.texture_planes": {"tests/contracts/texture_fixture.rv", "stdlib/runtime/texture_adapter.rv",
                              "stdlib/runtime/png_adapter.rv", "core/runtime/texture_channels.rv",
                              "core/runtime/texture_png.rv", "core/runtime/texture_write.rv"},
    "stdlib.git_exports": {"tests/contracts/git_export_fixture.rv"},
    "stdlib.git_transport_host": {"tests/contracts/git_transport_fixture.rv",
                                  "stdlib/modules/git/git.rv", "stdlib/modules/git/git_public.rv",
                                  "stdlib/modules/git/lfs.rv", "core/git/git_transport.rv",
                                  "core/url/url_transport.rv"},
    "stdlib.sqlite_system": {"tests/contracts/sqlite_system_fixture.rv", "tests/contracts/sqlite_system_device.rv",
                             "stdlib/sqlite_driver/lib.rv", "stdlib/sqlite_driver/system.rv"},
    "stdlib.git_system": {"tests/contracts/git_system_fixture.rv", "tests/contracts/git_system_device.rv",
                          "stdlib/modules/git/git_system.rv"},
    "stdlib.platform_verifier": {"tests/contracts/platform_fixture.rv", "tests/contracts/platform_device.rv",
                                 "tests/contracts/authority_windows.rv", "stdlib/modules/http/http_windows.rv",
                                 "tests/contracts/authority_apple.rv", "core/http/trust_peer.rv",
                                 "stdlib/modules/http/http_verifier.rv", "stdlib/modules/http/http_apple.rv"},
    "stdlib.service_providers": {"tests/contracts/openssl_fixture.rv", "tests/contracts/openssl_device.rv",
                                 "stdlib/modules/net/socket_io.rv", "stdlib/modules/openssl/crypto.rv",
                                 "stdlib/modules/hash/crypto_keys.rv",
                                 "core/net/distrusted_spki.bin", *contracts.contract_adapters.CERT_POLICY,
                                 "core/net/trust_paths.rv",
                                 "stdlib/modules/openssl/identity.rv", "stdlib/modules/openssl/stream.rv",
                                 "stdlib/modules/openssl/tls.rv"},
    "stdlib.git_history_host": {"tests/contracts/git_history_fixture.rv",
                                "stdlib/modules/git/git_history.rv", "core/git/git_records.rv",
                                "core/io/io_prefix.rv", "stdlib/modules/io/read_prefix.rv"},
    "stdlib.metric_adapters": {"tests/contracts/metric_fixture.rv", "tests/contracts/metric_devices.rv",
                               "core/system/host_counters.rv", "core/system/volume_roots.rv",
                               "core/system/windows_counters.rv", *contract_coverage.METRIC_ADAPTERS.values()},
    "stdlib.socket_io": {"stdlib/modules/net/socket_io.rv", "tests/contracts/socket_fixture.rv"},
    "stdlib.socket_retry": {"stdlib/modules/net/net_host.rv", "tests/contracts/socket_retry_fixture.rv"},
    "stdlib.socket_ready": {"stdlib/modules/platform/socket_ready.rv", "stdlib/modules/net/tcp_stream.rv",
                            "tests/contracts/socket_ready_fixture.rv"},
    "stdlib.json_direct": {
        "tests/contracts/record_fixture.rv", "core/json/json_encode.rv", "core/json/json_binding.rv",
        "core/json/json_groups.rv", "core/json/json_scan.rv", "core/runtime/record_adapter.rv",
        "stdlib/modules/json/record_binding.rv", "stdlib/modules/json/record_collections.rv",
        "stdlib/modules/json/record_pages.rv", "stdlib/modules/json/api.rv", "stdlib/modules/json/value.rv",
    },
    "stdlib.json_host": {"tests/contracts/json_host_fixture.rv", "tests/contracts/json_host_device.rv",
                         "stdlib/json_host/lib.rv", "stdlib/json_host/json_host_value.rv", "core/json/json_scan.rv",
                         "stdlib/modules/json/input.rv", "stdlib/modules/json/output.rv",
                         "stdlib/record_api/lib.rv", "stdlib/record_macros/lib.rv", "core/runtime/record_derive.rv",
                         "core/runtime/macro_tokens.rv", "stdlib/runtime/macro_input.rv",
                         "stdlib/float_text/lib.rv", "stdlib/integer_text/lib.rv", "stdlib/byte_matches/lib.rv"},
    "stdlib.json_serde": {
        "stdlib/json_host/lib.rv", "stdlib/json_host/json_host_de.rv",
        "stdlib/record_api/lib.rv", "stdlib/record_macros/lib.rv", "core/runtime/record_derive.rv",
        "core/runtime/macro_tokens.rv", "stdlib/runtime/macro_input.rv",
        "stdlib/float_text/lib.rv", "core/csv/csv_float.rv",
        "stdlib/byte_matches/lib.rv", "core/bytes/byte_search.rv", "core/bytes/matching_bytes.rv",
        "stdlib/integer_text/lib.rv", "core/json/integer_digits.rv",
        "tests/contracts/serde_fixture.rv", "core/json/json_encode.rv", "core/json/json_binding.rv",
        "stdlib/modules/json/api.rv", "stdlib/modules/json/events.rv", "stdlib/modules/json/serde.rv",
        "stdlib/modules/json/input.rv", "stdlib/modules/json/output.rv", "stdlib/modules/json/tree.rv",
        "stdlib/modules/json/record_field.rv", "stdlib/modules/json/record_values.rv",
    },
    "stdlib.csv_columns": {"stdlib/modules/csv/csv_typed.rv", "tests/contracts/csv_columns_fixture.rv"},
    "stdlib.bsd_watch": {"tests/contracts/bsd_fixture.rv", "tests/contracts/bsd_device.rv",
                         "tests/contracts/bsd_queue.rv", "stdlib/modules/fs/watch_bsd.rv",
                         "stdlib/modules/fs/kqueue.rv", "core/fs/watch_snapshot.rv"},
    "stdlib.file_workers": {"tests/contracts/file_worker_fixture.rv", "core/hash/hash_files.rv",
                            "stdlib/modules/hash/hash_files.rv"},
    "stdlib.connect_host": {"tests/contracts/connect_fixture.rv", "tests/contracts/connect_device.rv",
                            "stdlib/modules/platform/tcp_open_windows.rv",
                            "stdlib/modules/platform/tcp_connect_worker.rv",
                            "stdlib/modules/platform/unix_connect_worker.rv"},
    "stdlib.windows_poll": {"tests/contracts/windows_poll_fixture.rv", "tests/contracts/windows_poll_device.rv",
                            "stdlib/modules/platform/windows_poll.rv"},
    "stdlib.windows_files": {"tests/contracts/windows_files_fixture.rv", "tests/contracts/windows_files_device.rv",
                             "tests/contracts/windows_calls.rv", "stdlib/modules/platform/windows_security.rv",
                             "stdlib/modules/platform/windows_private.rv", "stdlib/modules/vault/vault.rv",
                             "core/fs/fs_write.rv"},
    "stdlib.private_files": {"tests/contracts/private_fixture.rv", "tests/contracts/private_device.rv",
                             "stdlib/modules/platform/private_state_windows.rv",
                             "stdlib/modules/io/read_prefix.rv", "stdlib/modules/io/output_blocks.rv",
                             "core/fs/fs_write.rv", "core/io/io_prefix.rv", "core/io/io_send.rv"},
    "stdlib.unix_host": {"stdlib/modules/platform/unix_process.rv", "stdlib/modules/platform/unix_host.rv",
                         "stdlib/modules/platform/unix_poll.rv",
                         "tests/contracts/unix_device.rv", "tests/contracts/unix_fixture.rv"},
    "stdlib.pipe_queue": {"stdlib/modules/platform/windows_pipe.rv",
                          "tests/contracts/pipe_device.rv", "tests/contracts/pipe_queue_fixture.rv"},
    "stdlib.pipe_jobs": {"stdlib/modules/platform/pipe_jobs.rv", "tests/contracts/pipe_fixture.rv"},
    "stdlib.local_frames": {
        "tests/contracts/local_fixture.rv", "tests/contracts/local_completion.rv",
        "stdlib/modules/net/local_frames.rv", "stdlib/modules/net/local_socket_windows.rv",
        "stdlib/modules/net/local_socket_unavailable.rv", "core/io/io_frame.rv", "core/io/io.rv",
        "stdlib/modules/task/task_gate.rv", "stdlib/modules/task/task_clock.rv",
        "core/runtime/task_state.rv", "core/runtime/task_schedule.rv", "core/runtime/task_queue.rv"},
    "stdlib.temporary_handles": {
        "tests/contracts/temporary_fixture.rv", "tests/contracts/temporary_devices.rv",
        "tests/contracts/temporary_platform.rv", "core/fs/file_identity.rv",
        "core/fs/temporary_unix.rv", "core/fs/unix_open.rv",
        *contracts.contract_adapters.SOURCES[contracts.contract_adapters.TEMPORARY].values()},
    "stdlib.web_auth": {"stdlib/modules/hash/auth.rv", "stdlib/modules/hash/hash.rv",
                        "tests/contracts/web_auth_fixture.rv", "core/crypto/auth.rv", "core/hash/hash_equal.rv"},
    "stdlib.web_adapters": {"stdlib/modules/color/adapter.rv", "stdlib/modules/raster/adapter.rv",
                            "stdlib/modules/sdl/stream.rv", "tests/contracts/web_stream.rv",
                            "tests/contracts/web_media.rv", "tests/contracts/web_fixture.rv"},
    "stdlib.io_frame": {"core/io/io_frame.rv", "core/io/io.rv"},
    "stdlib.playback": {"tests/contracts/playback_host.rv"},
    "stdlib.pcm_output": {"stdlib/audio/lib.rv", "core/audio/audio.rv", "core/audio/audio_device.rv",
                          "stdlib/audio_device/lib.rv", "stdlib/audio_device/unavailable.rv",
                          "stdlib/audio_device/alsa.rv", "stdlib/audio_device/audio_queue.rv",
                          "stdlib/audio_device/wave_out.rv", "tests/contracts/pcm_fixture.rv",
                          "tests/contracts/pcm_device.rv", "tests/contracts/pcm_drivers.rv",
                          "tests/contracts/pcm_stream.rv", "tests/contracts/pcm_alsa.rv"},
    "stdlib.tree_walk": {"core/fs/tree_walk.rv", "tests/contracts/tree_host.rv"},
    "stdlib.arduino_settings": {"core/arduino/avr_settings.rv"},
    "lantern.clock": {"core/lantern/lantern_clock.rv"},
    "kernel.git_http": {"core/git/git_http.rv", "tests/contracts/kernel_host.rv"},
    "kernel.zstandard": {"core/compression/zstd_frame.rv", "tests/contracts/kernel_host.rv"},
    "kernel.records": {"tests/contracts/packed_kernel.rv", "tests/contracts/packed_reference.rv"},
}.items():
    assert required <= inputs_by_suite[suite_name], required - inputs_by_suite[suite_name]
standard = contract_coverage.standard_functions()
assert set().union(*standard.values()) == {
    name for group in stdlib_progress.functions().values() for name in group["rustv"]}
assert report["stdlib"] and report["compiler"] and report["kernels"] and report["lantern_exports"]
# SDK packages retain their own imports and do not inflate the public std count.
sdk_calls = contract_coverage.package_functions()
public_sdk = set().union(*sdk_calls.values())
assert report["sdk_exports"] == len(public_sdk) and not public_sdk.intersection(report["missing"])
assert report["stdlib"] == sum(map(len, contract_coverage.standard_functions().values()))
for suite_name, groups in {"stdlib.compression": ("gzip", "zip_writer"),
                           "stdlib.filesystem": ("temp_space", "directory_tree"),
                           "stdlib.sdk_metrics": ("host_metrics", "volume_metrics", "windows_metrics",
                                                  "pressure_metrics", "clock_metrics"),
                           "stdlib.sdk_records": ("directory_reader", "file_metadata", "local_http",
                                                  "sqlite", "sqlite_store")}.items():
    package_suite, = contracts.select(report["suites"], [suite_name])
    for package in groups:
        assert sdk_calls[package] <= set(package_suite["calls"])
        assert f"stdlib/packages/{package}/lib.rv" in package_suite["input_files"]
    assert set(package_suite["calls"]) & public_sdk == set().union(*(sdk_calls[p] for p in groups))
assert not [name for name in report["missing"]
            if name.startswith(("compiler.", "kernel.", "lantern."))], report["missing"]
# Multiple SDL suites exercise one public module. A missing registration
# would still execute the tests but leave the calls unattributed.
sdl_suites = [s for s in report["suites"] if s["name"].startswith("stdlib.sdl_")]
assert sdl_suites and all(s["calls"] and set(s["properties"]) == set(s["cases"]) for s in sdl_suites)
assert {fn for s in sdl_suites for fn in s["calls"]} == contract_coverage.standard_functions()["sdl"]
# The SQL Server policy case directly tests the socket upgrade as well
# as each public way of opening a database session.
tds, = contracts.select(report["suites"], ["stdlib.mssql"])
assert {"net.tcp_start_tds_tls", "mssql.connect_tls", "mssql.query_tls", "mssql.transaction_tls"} <= {
    site["name"] for site in tds["references"]["test_mssql_tls_policy"]
}
routes, = contracts.select(report["suites"], ["lantern.routes"])
assert {"lantern.grid_neighbor", "lantern.routes_for"} <= set(routes["calls"])
assert "test_lantern_neighbors" in routes["cases"]
fields, = contracts.select(report["suites"], ["kernel.fields"])
assert "kernel.native.put_bits" in fields["calls"]
assert "test_kernel_bit_fields" in fields["cases"]
checksums, = contracts.select(report["suites"], ["kernel.checksum"])
assert {"kernel.adler32", "kernel.adler32_append", "kernel.crc32", "kernel.crc32_append"} <= set(checksums["calls"])
# Distinguish identically named wrapper, native and SDK probes.
partial = [dict(results=dict(case=dict(hits=["kernel.native.adler32", "kernel.crc32_append", "hash.crc32"])))]
assert contract_kernels.source_hits(contracts.ROOT, partial) == {
    "core/native/native_checksum.rv/adler32", "core/compression/checksum.rv/crc32_append",
}
outputs = {output.name: sources for output, sources in contract_coverage.inputs()}
assert outputs["runtime_contract_probes.rs"] == ["tests/contracts/runtime_probes.rv"]
for name, path in contract_coverage.SYSTEM_ADAPTERS.items():
    assert outputs[name] == [path] and name in contract_coverage.STANDALONE_OUTPUTS
assert outputs["rustv_std.rs"] == ["stdlib/lib.rv"]
assert outputs["rustv_sdk.rs"] == ["stdlib/sdk.rv"]
assert outputs["rustv_sqlite_build.rs"] == ["tools/sqlite_build.rv"]
assert outputs["sqlite_build.rs"] == ["core/system/native_tools.rv", "core/database/sqlite_build.rv"]
assert outputs["native_archive.rs"] == ["tools/native_archive.rv"]
assert outputs["host_git_system.rs"] == ["stdlib/modules/git/git_system.rv"]
assert "host_git_system.rs" in contract_coverage.STANDALONE_OUTPUTS
assert outputs["rustv_git.rs"] == ["stdlib/git_driver/lib.rv"]
assert outputs["rustv_git_build.rs"] == ["tools/git_build.rv"]
assert outputs["git_build.rs"] == ["core/system/native_tools.rv", "core/git/git_build.rv"]
assert outputs["aws_lc_build.rs"] == ["core/system/native_tools.rv", "core/system/aws_lc_build.rv"]
assert outputs["aws_lc_errors.rs"] == ["core/system/aws_lc_errors.rv"]
assert outputs["input_cursor.rs"] == ["core/bytes/input_cursor.rv"]
assert outputs["untrusted.rs"] == ["stdlib/byte_input/lib.rv"]
assert {"input_cursor.rs", "untrusted.rs"} <= contract_coverage.STANDALONE_OUTPUTS
assert outputs["record_derive.rs"] == ["core/runtime/record_derive.rv"]
for suite in ("stdlib.record_macros", "stdlib.json_serde", "stdlib.json_host", "stdlib.record_traits"):
    assert contracts.contract_adapters.trait_sources() <= inputs_by_suite[suite]
for name in ("shared_dispatch", "shared_signals", "shared_stream"):
    assert outputs[name + ".rs"] == [f"core/runtime/{name}.rv"]
    assert name + ".rs" in contract_coverage.STANDALONE_OUTPUTS
for target, source in contracts.contract_adapters.SOURCES["stdlib.shared_runtime"].items():
    assert outputs[target] == [source]
    assert target in contract_coverage.STANDALONE_OUTPUTS
for name in ("record_limits", "record_signatures"):
    assert outputs[name + ".rs"] == [f"core/runtime/{name}.rv"]
    assert name + ".rs" in contract_coverage.STANDALONE_OUTPUTS
for target, source in contracts.contract_adapters.SOURCES["stdlib.record_traits"].items():
    assert outputs[target] == [source]
    assert target in contract_coverage.STANDALONE_OUTPUTS
assert outputs["serde.rs"] == ["stdlib/record_api/lib.rv"]
assert "serde.rs" in contract_coverage.STANDALONE_OUTPUTS
assert outputs["serde_derive.rs"] == ["stdlib/record_macros/lib.rv"]
assert {"record_derive.rs", "serde_derive.rs"} <= contract_coverage.STANDALONE_OUTPUTS
assert outputs["macro_tokens.rs"] == ["core/runtime/macro_tokens.rv"]
assert outputs["runtime_macro_input.rs"] == ["stdlib/runtime/macro_input.rv"]
assert {"macro_tokens.rs", "runtime_macro_input.rs"} <= contract_coverage.STANDALONE_OUTPUTS
assert outputs["pin_fields.rs"] == ["core/runtime/pin_fields.rv"]
assert outputs["pin-project-lite.rs"] == ["stdlib/pin_projections/lib.rv"]
assert {"pin_fields.rs", "pin-project-lite.rs"} <= contract_coverage.STANDALONE_OUTPUTS
assert outputs["identifier_ranges.rs"] == ["core/unicode/identifier_ranges.rv"]
assert outputs["unicode-ident.rs"] == ["stdlib/identifier/lib.rv"]
assert {"identifier_ranges.rs", "unicode-ident.rs"} <= contract_coverage.STANDALONE_OUTPUTS
assert outputs["async_entry.rs"] == ["core/runtime/async_entry.rv"]
assert outputs["tokio-macros.rs"] == ["stdlib/async_macros/lib.rv"]
assert {"async_entry.rs", "tokio-macros.rs"} <= contract_coverage.STANDALONE_OUTPUTS
assert outputs["codec_buffers.rs"] == ["core/compression/codec_buffers.rv"]
assert outputs["buffer_window.rs"] == ["core/bytes/buffer_window.rv"]
assert outputs["pkg_bytes.rs"] == ["stdlib/async_bytes/lib.rv"]
assert {"buffer_window.rs", "pkg_bytes.rs"} <= contract_coverage.STANDALONE_OUTPUTS
assert outputs["float_digits.rs"] == ["core/text/decimal_parse.rv", "core/text/decimal_shortest.rv",
                                       "core/csv/csv_float.rv"]
assert outputs["zmij.rs"] == ["stdlib/float_text/lib.rv"]
assert {"float_digits.rs", "zmij.rs"} <= contract_coverage.STANDALONE_OUTPUTS
assert outputs["serde_json.rs"] == ["stdlib/json_host/lib.rv"]
assert outputs["json_host_scan.rs"] == [f"core/{stem}.rv" for stem in contracts.contract_adapters.JSON_SCAN]
assert {"json_host_scan.rs", *contracts.contract_adapters.SOURCES["stdlib.json_host"]} <= (
    contract_coverage.STANDALONE_OUTPUTS)
assert outputs["matching_bytes.rs"] == ["core/bytes/byte_search.rv", "core/bytes/matching_bytes.rv"]
assert outputs["memchr.rs"] == ["stdlib/byte_matches/lib.rv"]
assert {"matching_bytes.rs", "memchr.rs"} <= contract_coverage.STANDALONE_OUTPUTS
assert outputs["integer_digits.rs"] == ["core/json/integer_digits.rv"]
assert outputs["itoa.rs"] == ["stdlib/integer_text/lib.rv"]
assert {"integer_digits.rs", "itoa.rs"} <= contract_coverage.STANDALONE_OUTPUTS
assert outputs["once_cell.rs"] == ["stdlib/once_value/lib.rv"]
assert "once_cell.rs" in contract_coverage.STANDALONE_OUTPUTS
assert outputs["tls_session.rs"] == list(contracts.contract_adapters.SESSION_POLICY)
assert "tls_session.rs" in contract_coverage.STANDALONE_OUTPUTS
for target, source in contracts.contract_adapters.SOURCES["stdlib.tls_sessions"].items():
    assert outputs[target] == [source]
    assert target in contract_coverage.STANDALONE_OUTPUTS
assert outputs["cert_policy.rs"] == list(contracts.contract_adapters.CERT_POLICY)
assert "cert_policy.rs" in contract_coverage.STANDALONE_OUTPUTS
for target, source in contracts.contract_adapters.SOURCES["stdlib.certificate_checks"].items():
    assert outputs[target] == [source]
    assert target in contract_coverage.STANDALONE_OUTPUTS
assert outputs["tls_material.rs"] == ["core/net/tls_material.rv", "core/net/hpke_schedule.rv", "core/net/tls_groups.rv", "core/net/tls_frames.rv", "core/net/tls_keys.rv"]
assert "tls_material.rs" in contract_coverage.STANDALONE_OUTPUTS
for target, source in contracts.contract_adapters.SOURCES["stdlib.tls_provider"].items():
    assert outputs[target] == [source]
    assert target in contract_coverage.STANDALONE_OUTPUTS
assert outputs["subtle.rs"] == ["stdlib/tls_compare/lib.rv"]
assert "subtle.rs" in contract_coverage.STANDALONE_OUTPUTS
assert outputs["zeroize.rs"] == ["stdlib/secret_memory/lib.rv"]
assert "zeroize.rs" in contract_coverage.STANDALONE_OUTPUTS
wipe = set(contract_coverage.definitions(ROOT / "stdlib/secret_memory/lib.rv"))
assert {"array.u8.N.zeroize", "slice.u8.zeroize", "list.zeroize", "Box.zeroize"} <= wipe
assert outputs["pki_names.rs"] == ["core/net/pki_names.rv", "core/url/url_address.rv"]
assert outputs["pki_pem.rs"] == ["core/net/pki_pem.rv"]
assert outputs["rustls-pki-types.rs"] == ["stdlib/pki_types/lib.rv"]
for leaf in ("server", "alg_id", "bundle", "containers"):
    assert outputs[f"pki_{leaf}.rs"] == [f"stdlib/pki_types/{leaf}.rv"]
    assert f"pki_{leaf}.rs" in contract_coverage.STANDALONE_OUTPUTS
assert {"rustls-pki-types.rs", "pki_names.rs", "pki_pem.rs"} <= contract_coverage.STANDALONE_OUTPUTS
addresses = set(contract_coverage.definitions(ROOT / "stdlib/pki_types/server.rv"))
assert {"Ipv4Addr.From.u8.4.from", "Ipv4Addr.From.net.Ipv4Addr.from",
        "Ipv6Addr.From.u16.8.from", "Ipv6Addr.From.net.Ipv6Addr.from"} <= addresses
assert outputs["aws-lc-sys.rs"] == ["stdlib/aws_lc_driver/lib.rv"]
assert outputs["aws-lc-sys_build.rs"] == ["tools/aws_lc_build.rv"]
assert {"aws_lc_build.rs", "aws_lc_errors.rs", "aws-lc-sys.rs", "aws-lc-sys_build.rs"} <= contract_coverage.STANDALONE_OUTPUTS
assert {"git_build.rs", "rustv_git_build.rs"} <= contract_coverage.STANDALONE_OUTPUTS
assert "rustv_git.rs" not in contract_coverage.STANDALONE_OUTPUTS
assert "rustv_git/contract-probes" in contract_coverage.PROBE_FEATURES
assert {"native_archive.rs", "rustv_sqlite_build.rs", "sqlite_build.rs"} <= contract_coverage.STANDALONE_OUTPUTS
assert outputs["http_component.rs"] == ["stdlib/http_component.rv"]
assert outputs["hash_compare.rs"] == ["stdlib/modules/hash/hash_compare.rv"]
assert outputs["host_aws_lc.rs"] == ["stdlib/modules/hash/aws_lc.rv"]
assert outputs["host_crypto_keys.rs"] == ["stdlib/modules/hash/crypto_keys.rv"]
assert outputs["http_listener.rs"] == ["stdlib/modules/http/http_listener.rv"]
assert outputs["http_server.rs"] == ["stdlib/modules/http/http_server.rv"]
assert outputs["task_signal.rs"] == ["stdlib/modules/task/task_signal.rv"]
assert outputs["task_set.rs"] == ["stdlib/modules/task/task_set.rv"]
assert outputs["task_buffer.rs"] == ["stdlib/modules/task/task_buffer.rv"]
assert outputs["task_gate.rs"] == ["stdlib/modules/task/task_gate.rv"]
assert outputs["task_channels.rs"] == ["stdlib/modules/task/task_channels.rv"]
assert outputs["task_jobs.rs"] == ["stdlib/modules/task/task_jobs.rv"]
assert outputs["task_pool.rs"] == ["stdlib/modules/task/task_pool.rv"]
assert outputs["task_cache.rs"] == ["stdlib/modules/task/task_cache.rv"]
assert outputs["task_worker.rs"] == ["stdlib/modules/task/task_worker.rv"]
assert outputs["task_clock.rs"] == ["stdlib/modules/task/task_clock.rv"]
assert outputs["task_blocking.rs"] == ["stdlib/modules/task/task_blocking.rv"]
assert outputs["task_budget.rs"] == ["stdlib/modules/task/task_budget.rv"]
assert outputs["task_children.rs"] == ["stdlib/modules/task/task_children.rv"]
assert outputs["task_timers.rs"] == ["stdlib/modules/task/task_timers.rv"]
assert outputs["task_session.rs"] == ["stdlib/modules/task/task_session.rv"]
assert outputs["task_replay.rs"] == ["stdlib/modules/task/task_replay.rv"]
# Keep exported temporary handles in the SDK inventory. A unit test
# compiled by Cargo must never count towards the production library.
for module, source in contract_coverage.docs_api.sdk_packages.TEMPORARY_HOST.items():
    assert outputs[module + ".rs"] == [source.relative_to(contracts.ROOT).as_posix()]
assert outputs["rustv_temp_tests.rs"] == []
assert outputs["rustv_temp_test_entropy.rs"] == []
# Compile test helpers separately. Production discovery deliberately
# includes even unregistered RustV files anywhere in the standard library.
temporary = {path.name for path in contracts.source_files(contracts.ROOT)
             if path.is_relative_to(contracts.ROOT / "stdlib/temporary")}
assert temporary == {"anonymous.rv", "identity.rv", "lib.rv", "named.rv", "unix.rv"}, temporary
for name in ("handles", "entropy"):
    assert (contracts.ROOT / f"tests/programs/temporary/{name}.rv").is_file()
assert outputs["test_host.rs"] == ["stdlib/modules/test/adapter.rv"]
for part in ("adapter", "api", "events", "input", "model", "output",
             "record_binding", "record_collections", "record_field", "record_pages", "record_values",
             "replay", "serde", "tree", "typed", "value"):
    assert outputs[f"json_{part}.rs"] == [f"stdlib/modules/json/{part}.rv"]
assert outputs["ready_tasks.rs"] == ["core/runtime/ready_tasks.rv"]
assert outputs["timer_queue.rs"] == ["core/runtime/timer_queue.rv"]
assert outputs["task_serial.rs"] == ["stdlib/modules/task/task_serial.rv"]
assert outputs["blocking_jobs.rs"] == ["core/runtime/blocking_jobs.rv"]
assert outputs["clock_session.rs"] == ["core/runtime/clock_session.rv"]
assert outputs["child_jobs.rs"] == ["core/runtime/child_jobs.rv"]
assert outputs["task_error.rs"] == ["stdlib/modules/task/task_error.rv"]
assert outputs["net_host.rs"] == ["stdlib/modules/net/net_host.rv"]
assert outputs["socket_io.rs"] == ["stdlib/modules/net/socket_io.rv"]
assert outputs["tcp_stream.rs"] == ["stdlib/modules/net/tcp_stream.rv"]
# Trait defaults, macro forwarding and platform waits are distinct bodies.
wire_bodies = set(contract_coverage.definitions(contracts.ROOT / outputs["socket_io.rs"][0]))
for name in ("is_write_vectored", "poll_write_vectored"):
    assert "AsyncWrite." + name in wire_bodies
    assert "forward_io." + name in wire_bodies
tcp_bodies = set(contract_coverage.definitions(contracts.ROOT / outputs["tcp_stream.rs"][0]))
assert {"wait_for", "fallback_wait"} <= tcp_bodies
# Platform-specific alternatives must never share a hit. Test helpers
# are compiled separately, even when the test is inline in its adapter.
for stem in ("local_input", "local_pipe", "socket_ready", "input_blocks"):
    assert outputs["host_" + stem + ".rs"] == []
assert outputs["host_fs_paths.rs"] == ["stdlib/modules/fs/fs_paths.rv"]


def adapter_bodies(name):
    source, = outputs["host_" + name + ".rs"]
    return set(contract_coverage.definitions(contracts.ROOT / source))


assert {"cell.encode", "cell.decode", "optional_cell.encode", "optional_cell.decode"} <= adapter_bodies("csv_typed")
assert {"cfg.windows.decode", "cfg.not.windows.decode"} <= adapter_bodies("fs_lexical")
assert {key for key in adapter_bodies("system") if key.endswith(".notify")} == {
    "cfg.target_os.linux.notify", "cfg.target_os.macos.notify", "cfg.windows.notify",
    "cfg.not.any.target_os.linux.target_os.macos.windows.notify"}
assert {"open", "probe"} <= adapter_bodies("unix_dial") & adapter_bodies("unix_connect_worker")
assert outputs["socket_ready.rs"] == ["stdlib/modules/platform/socket_ready.rv"]
assert outputs["unix_process.rs"] == ["stdlib/modules/platform/unix_process.rv"]
assert outputs["unix_poll.rs"] == ["stdlib/modules/platform/unix_poll.rv"]
assert outputs["windows_poll.rs"] == ["stdlib/modules/platform/windows_poll.rv"]
for part in ("windows_private", "windows_security"):
    assert outputs[part + ".rs"] == [f"stdlib/modules/platform/{part}.rv"]
assert outputs["unix_host.rs"] == ["stdlib/modules/platform/unix_host.rv"]
assert outputs["pipe_jobs.rs"] == ["stdlib/modules/platform/pipe_jobs.rv"]
assert outputs["tls_client.rs"] == ["stdlib/modules/net/tls_client.rv"]
assert outputs["tls_identity.rs"] == ["stdlib/modules/net/tls_identity.rv"]
# One receiver can implement two traits with the same method name.
color = (contracts.ROOT / "stdlib/modules/color/adapter.rv").read_text(encoding="utf-8")
color_names = {name: "color/" + name for name, _, _ in contract_coverage.native_functions(color)}
assert {"Value.std.fmt.Debug.fmt", "Value.std.fmt.Display.fmt", "Value.eq"} <= color_names.keys()
assert "Value.fmt" not in color_names
assert "rv_entropy" in color_names
raster = (contracts.ROOT / "stdlib/modules/raster/adapter.rv").read_text(encoding="utf-8")
raster_names = {name for name, _, _ in contract_coverage.native_functions(raster)}
assert "decode_bytes" not in raster_names and "rv_decode" in raster_names
stream = (contracts.ROOT / "stdlib/modules/sdl/stream.rv").read_text(encoding="utf-8")
stream_names = {name for name, _, _ in contract_coverage.native_functions(stream)}
assert "Memory.allocate" in stream_names
assert not {"reserve", "release", "Memory.drop"} & stream_names
def browser_only(code):
    native = {name for name, _, _ in contract_coverage.native_functions(code)}
    all_names = {name for name, _, _ in contract_coverage.native_functions(code, include_browser=True)}
    assert native <= all_names
    return all_names - native


assert browser_only(stream) == {"wasm.reserve", "wasm.release", "wasm.Memory.drop"}
assert browser_only(color) == {"wasm.rv_entropy"}
assert browser_only((ROOT / "stdlib/modules/hash/auth.rv").read_text()) == {"wasm.worker"}
assert browser_only((ROOT / "stdlib/modules/hash/hash.rv").read_text()) == {"wasm.rv__secure_compare"}
assert browser_only(raster) == {"wasm.decode_bytes"}
instrumented = contract_coverage.instrument_native(color, color_names)
assert instrumented.index('RustV measured color/rv_entropy"') < instrumented.index('#[cfg(target_family = "wasm")]')
for key in color_names.values():
    assert instrumented.count(contract_coverage.MARK + key + '"') == 1
try:
    contract_coverage.instrument_native(color.replace("std::fmt::Display", "std::fmt::Debug"), color_names)
except ValueError as e:
    assert "Duplicate native adapter body" in str(e)
else:
    raise AssertionError("accepted duplicate formatter")

# GLB has two real parsers in adjacent inline modules. A report must
# point at the parser that ran, even if the modules change order.
glb_source, = outputs["runtime_glb_adapter.rs"]
glb_keys = set(contract_coverage.definitions(ROOT / glb_source))
assert {"json.parse", "glb.parse", "Model.position", "Model.index"} <= glb_keys
assert "parse" not in glb_keys

nested = """use rust native;
pub(crate) mod store {
    pub mod data {
        fn parse() { let text = "}"; }
        impl Record {
            pub fn load(&self) {}
        }
    }
    mod library;
    // mod comment {
    mod config {
        fn parse() {}
        impl Record {
            pub fn load(&self) {}
        }
    }
}
fn parse() {}
fn entry() {}
"""
locations = ["store.data.parse", "store.data.Record.load", "store.config.parse",
             "store.config.Record.load", "parse", "entry"]
assert [key for key, _, _ in contract_coverage.native_functions(nested)] == locations
marked = contract_coverage.instrument_native(nested, {key: key for key in locations},
                                             lambda key: "/*" + key + "*/")
assert marked.count("/*") == len(locations)
for key in locations:
    assert f"{{/*{key}*/" in marked
for broken in [nested.replace("mod config", "mod data"),
               nested.replace("fn parse() {}", "fn parse() {}\nfn parse() {}", 1)]:
    try:
        list(contract_coverage.native_functions(broken))
    except ValueError as error:
        assert "Duplicate native adapter body" in str(error)
    else:
        raise AssertionError("accepted two native bodies in one module")

# Method names repeat across callback implementations. Lowering changes
# parameter order but must preserve each qualified method and its body.
conditional = """use rust native;
#[cfg(test)]
mod tests {
    fn setup() { let sample = "}"; }
    #[test]
    fn hidden() { setup(); }
}
#[test]
fn example() {}
#[cfg(test)]
#[path = "external.rs"]
mod external;
#[cfg(windows)]
fn read() {}
#[cfg(not(windows))]
fn read() {}
fn live() {}
"""
choices = {"cfg.windows.read": "win", "cfg.not.windows.read": "other", "live": "live"}
assert [key for key, _, _ in contract_coverage.native_functions(conditional)] == list(choices)
marked = contract_coverage.instrument_native(conditional, choices)
assert marked.count(contract_coverage.MARK) == 3
assert contract_coverage.MARK not in marked[:marked.index("#[cfg(windows)]")]
# The independent platform report retains its fixed support cases.
support = {key: key for key, _, _ in contract_coverage.native_functions(conditional, include_tests=True)}
assert support.keys() == choices.keys() | {"setup", "hidden", "example"}
with_tests = contract_coverage.instrument_native(conditional, support, include_tests=True)
assert with_tests.count(contract_coverage.MARK) == len(support)

# Logging between fork and exec would leak probe records into the
# detached log. Check the actual callbacks, including the display hook.
callbacks = set()
for path in (ROOT / "stdlib/modules").rglob("*"):
    if path.suffix not in (".rv", ".rs"):
        continue
    raw = path.read_text(encoding="utf-8")
    if "pre_exec" in raw:
        code = contract_coverage.NON_CODE.sub(" ", raw)
        calls = re.findall(r"\.pre_exec\s*\(\s*(?:move\s*\|\|\s*)?crate::unix_process::(\w+)", code)
        assert len(calls) == len(re.findall(r"\.pre_exec\s*\(", code)), path
        callbacks.update(calls)
assert callbacks == {"new_session", "inherit"}
checked = set()
for stem in ("unix_process", "unix_host", "unix_poll"):
    source = f"stdlib/modules/platform/{stem}.rv"
    code = (ROOT / source).read_text(encoding="utf-8")
    names = {k: source + "/" + k for k in contract_coverage.definitions(ROOT / source)}
    sdk = contract_coverage.instrument_native(code, names, contract_coverage.sdk_native_probe)
    fixture = contract_coverage.instrument_native(code, names)
    for name, key in names.items():
        marker = contract_coverage.MARK + key + '"'
        assert marker in fixture and (marker in sdk) == (name not in callbacks)
        if name in callbacks:
            checked.add(key)
assert checked == contract_coverage.PRE_EXEC

# A runtime marker in a const function breaks schema constants. The
# isolated runtime copy changes only the qualifier and gets its own probe.
shape = "pub struct Column { name: &'static str }\n"
constructor = "pub const fn column<T: Cell>(name: &'static str) -> Column { Column { name } }\n"
generic = "fn count<const N: usize>() -> usize { N }\n"
source = shape + constructor + generic
marked = contract_coverage.instrument_native(source, {"column": "schema", "count": "ordinary"})
assert marked.startswith(shape + constructor)
assert marked.count(contract_coverage.MARK) == 1 and contract_coverage.MARK + "ordinary" in marked
runtime = contracts.contract_adapters.runtime_column
copy = runtime(source)
assert copy == shape + constructor.replace("const ", "", 1)
assert contract_coverage.MARK + "schema" in contract_coverage.instrument_native(copy, {"column": "schema"})
for invalid in (source.replace("const ", "", 1), shape + source, source + constructor, shape + generic):
    try:
        runtime(invalid)
    except ValueError:
        pass
    else:
        raise AssertionError("expected one const column constructor and one record")



native = """use rust native;
// fn misleading() { }
impl<T: Read> Action<(u8,), T>
    for Source<T>
{
    async fn rv_invoke(&mut self, u8 n) -> result<T, text> {
        log("}");
        self.get(n)
    }
}
impl Action<(u8,), usize> for Count {
    async fn rv_invoke(&mut self, u8 n) -> result<usize, text> { ok(0) }
}
pub(super) async fn process<T: Read>(&mut [u8; 4] data) -> T { load(data) }
"""
native_names = {name: "stdlib/modules/test.rv/" + name for name in
                ("Source.rv_invoke", "Count.rv_invoke", "process")}
lowered = native.split("\n", 1)[1].replace("u8 n", "n: u8").replace("&mut [u8; 4] data", "data: &mut [u8; 4]")
assert [name for name, _, _ in contract_coverage.native_functions(native)] == list(native_names)
probed = contract_coverage.instrument_native(lowered, native_names)
assert all(probed.count(contract_coverage.MARK + key + '"') == 1 for key in native_names.values())

# A one-line blanket implementation has no methods. Do not use its
# receiver to qualify the free function that happens to follow it.
compact = """trait Wire {}
impl<T: Send> Wire for T {}
type Socket = Box<dyn Wire>;
async fn read_more() { }
impl Reader {
    fn read_more(&self) { if true {
        let close = b'}';
        let _quoted = r#" } " } "#;
    } } }
fn other() { }
macro_rules! empty { () => {{}}; }
fn last() { }
"""
compact_names = {key: key for key in ("read_more", "Reader.read_more", "other", "last")}
assert [key for key, _, _ in contract_coverage.native_functions(compact)] == list(compact_names)
marked = contract_coverage.instrument_native(compact, compact_names)
assert all(marked.count(contract_coverage.MARK + key + '"') == 1 for key in compact_names)

# Trait defaults and forwarding macros may implement the same operation.
# A declaration without a body must not be counted as an implementation.
delegation = """pub(crate) trait Port<T>: Send {
    fn take(&self) -> T;
    fn ready(&self) -> bool { true }
}
macro_rules! forward {
    ($item:ty) => {
        impl Port<u8> for $item {
            fn ready(&self) -> bool { other() }
        }
    };
}
fn ready() -> bool { false }
"""
owners = {"Port.ready": "default", "forward.ready": "wrapper", "ready": "function"}
assert [key for key, _, _ in contract_coverage.native_functions(delegation)] == list(owners)
instrumented = contract_coverage.instrument_native(delegation, owners)
assert all(instrumented.count(contract_coverage.MARK + key + '"') == 1 for key in owners.values())
# In-place rebuilds can leave stale dependencies beside a native SDK.
with tempfile.TemporaryDirectory(dir=ROOT / "build") as tmp:
    sdk = Path(tmp)
    deps = sdk / "stdlib-deps"
    deps.mkdir()
    dependency = contracts.contract_adapters.dependency
    manifest = sdk / "sdk-deps.list"
    for crate in ("tokio", "serde", "serde_json"):
        assert dependency(sdk, crate) is None
        host = deps / f"lib{crate}-abcd.rlib"
        host.touch()
        assert dependency(sdk, crate) == host
        manifest.write_text(f"stdlib-deps/lib{crate}_macros-aaaa.so\n", encoding="utf-8")
        assert dependency(sdk, crate) is None
        (deps / f"lib{crate}-ffff.rlib").touch()
        manifest.write_text(f"stdlib-deps/{host.name}\n", encoding="utf-8")
        assert dependency(sdk, crate) == host
        manifest.unlink()

    direct = deps / "librustv_temp.rlib"
    direct.touch()
    assert dependency(sdk, "rustv_temp") == direct
    (deps / "librustv_temp-aaaa.rlib").touch()
    manifest.write_text("stdlib-deps/librustv_temp.rlib\n", encoding="utf-8")
    assert dependency(sdk, "rustv_temp") == direct
    manifest.unlink()

    # An SDK with direct records has no host pair. Its test dependencies
    # must come from the current Cargo messages, never a stale SDK glob.
    resolve = contracts.contract_adapters.record_libraries
    manifest.write_text("", encoding="utf-8")
    def record_build(*command):
        assert "--offline" in command and "--locked" in command
        assert command.count("-p") == 2
        return "\n".join(json.dumps({
            "reason": "compiler-artifact", "target": {"name": name, "kind": [kind]},
            "filenames": [str(sdk / folder / file)]
        }) for name, kind, folder, file in (
            ("serde", "lib", "records", "libserde.rlib"),
            ("serde_json", "lib", "records", "libserde_json.rlib"),
            ("serde_derive", "proc-macro", "cache", "libserde_derive.so"),
        ))
    flags = resolve(ROOT, sdk, record_build)
    for name in ("serde", "serde_json"):
        assert f"{name}={sdk / 'records' / ('lib' + name + '.rlib')}" in flags
    assert f"dependency={sdk / 'cache'}" in flags
    manifest.write_text("stdlib-deps/libserde-abcd.rlib\n", encoding="utf-8")
    try:
        resolve(ROOT, sdk, None)
    except ValueError as problem:
        assert "incomplete" in str(problem)
    else:
        raise AssertionError("mixed Serde profiles")
    with manifest.open("a", encoding="utf-8") as out:
        out.write("stdlib-deps/libserde_json-abcd.rlib\n")
    flags = resolve(ROOT, sdk, None)
    assert flags == ["--extern", f"serde={deps / 'libserde-abcd.rlib'}",
                     "--extern", f"serde_json={deps / 'libserde_json-abcd.rlib'}"]

# Only the fallback body may run under the simulator. A host-specific
# replacement, a partial block or the next item must not receive credit.
portable_wait = '''async fn on_socket() {
    let end = "}"; // }
    if retry { next(); }
}
'''
gate = "#[cfg(not(any(unix, windows)))]\n// no poll adapter\n"
extract = contracts.contract_adapters.socket_fallback
second = portable_wait.replace("on_socket", "fallback_wait")
joined = gate + portable_wait + gate + second + "fn following() {}\n"
assert extract(joined, "on_socket") == portable_wait
assert extract(joined, "fallback_wait") == second
for invalid in (portable_wait, gate + portable_wait[:-2], gate + portable_wait * 2):
    try:
        extract(invalid, "on_socket")
    except ValueError:
        pass
    else:
        raise AssertionError("ambiguous socket fallback")

# Quoted platform names must match exactly even though native_body masks
# string contents when finding the end of the function.
body = contracts.contract_adapters.native_body
guard = '#[cfg(not(target_os = "linux"))]'
operation = 'fn absent() -> bool { false }\n'
assert body(guard + "\n// target fallback\n" + operation, "absent", guard) == operation
for wrong in (guard.replace("linux", "macos"), "// " + guard, guard + "\n#[cfg(test)]"):
    try:
        body(wrong + "\n" + operation, "absent", guard)
    except ValueError:
        pass
    else:
        raise AssertionError("wrong platform guard selected")

# Require the expected number of binding blocks. Keep the original body, including
# any measurement probes, when the fixture supplies the off-target call.
variants = contracts.contract_adapters.temporary_variants
with tempfile.TemporaryDirectory() as folder:
    binding = '    unsafe extern "C" { fn platform(); }\n'
    for count in (0, 1, 2, 3, 4):
        layout = binding * count + "struct TokenUser;\n"
        try:
            disabled = contracts.contract_adapters.disable_bindings(layout, "windows_security.rs", expected=3)
        except ValueError:
            assert count != 3
        else:
            assert count == 3
            assert disabled == layout.replace(binding, "    #[cfg(any())]\n" + binding)
    for count in (0, 1, 2):
        code = "fn fill() {\n" + binding * count + "    probe();\n}\n"
        try:
            variants(Path(folder), "rustv_temp_getentropy.rs", code)
        except ValueError:
            assert count != 1
        else:
            assert count == 1
            actual = (Path(folder) / "blocks.rs").read_text(encoding="utf-8")
            assert actual == code.replace(binding, "    #[cfg(any())]\n" + binding)
    plain = "fn wide() { probe(); }\n"
    variants(Path(folder), "rustv_temp_publish.rs", plain)
    assert (Path(folder) / "wide.rs").read_text(encoding="utf-8") == plain

for file in ("socket_io", "tcp_stream"):
    source = (ROOT / f"stdlib/modules/net/{file}.rv").read_text()
    methods = {key for key, _, _ in contract_coverage.native_functions(source)}
    if file == "socket_io":
        assert {"AsyncWrite.is_write_vectored", "forward_io.is_write_vectored"} <= methods
    else:
        assert "wait_for" in methods

# Distinguish the two formatting traits and the browser fallback even
# when the declaration order differs. Never assign a probe by position.
traits = """impl std::fmt::Debug for Value {
    fn fmt(&self) { debug() }
}
impl std::fmt::Display for Value {
    fn fmt(&self) { display() }
}
#[cfg(not(target_family = "wasm"))]
fn source() { native() }
#[cfg(target_family = "wasm")]
fn source() { browser() }
"""
named = {"Value.std.fmt.Debug.fmt": "debug", "Value.std.fmt.Display.fmt": "display",
         "source": "native", "wasm.source": "browser"}
assert [item[0] for item in contract_coverage.native_functions(traits, include_browser=True)] == list(named)
flipped = traits.replace("::Debug", "::Later").replace("::Display", "::Debug").replace("::Later", "::Display")
marked = contract_coverage.instrument_native(flipped, named, include_browser=True)
assert marked.index(contract_coverage.MARK + "display") < marked.index(contract_coverage.MARK + "debug")
# Match the two-way conversions, template bodies and optional receivers
# used by record adapters without relying on a common declaration order.
records = """pub trait Pack {
    fn require(&self);
    fn write(&self) { forward() }
}
impl Pack for () {
    fn write(&self) { null() }
}
impl<T: Pack> Pack for option<T> {
    fn write(&self) { present() }
}
impl From<text> for Value {
    fn from(text s) -> Self { string(s) }
}
impl From<std::collections::BTreeMap<text, Value>> for Value {
    fn from(Map m) -> Self { fields(m) }
}
impl From<Value> for serde_json::Value {
    fn from(Value v) -> Self { host(v) }
}
pub unsafe trait Tail {
    fn available(&self) -> bool { self.room()!=0 }
}
unsafe impl Tail for &mut [u8] {
    fn room(&self) -> usize { self.len() }
}
unsafe impl Tail for list<u8> {
    fn room(&self) -> usize { self.capacity()-self.len() }
}
impl<I: Index + ?Sized> Index for &I {
    fn lookup(&self) { (**self).lookup() }
}
macro_rules! primitive {
    ($t:ty) => {
        impl Pack for $t {
            fn write(&self) { emit(self) }
        }
    };
}
"""
record_names = ["Pack.write", "unit.write", "option.write", "Value.From.text.from",
                "Value.From.std.collections.BTreeMap.text.Value.from", "serde_json.Value.from",
                "Tail.available", "slice.u8.room", "list.room",
                "I.lookup", "primitive.write"]
assert [item[0] for item in contract_coverage.native_functions(records)] == record_names
lowered_records = records.replace("option<T>", "Option<T>").replace("text", "String")
marked_records = contract_coverage.instrument_native(lowered_records, {key: key for key in record_names})
for name in record_names:
    assert marked_records.count(contract_coverage.MARK + name + '"') == 1, name
for wrong in (lowered_records.replace("BTreeMap", "DifferentMap"),
              lowered_records.replace("std::collections::BTreeMap<String, Value>", "String")):
    try:
        contract_coverage.instrument_native(wrong, {key: key for key in record_names})
    except ValueError:
        pass
    else:
        raise AssertionError("accepted missing or duplicate conversion probes")

for duplicate in (traits.replace("Display", "Debug"), traits.replace('#[cfg(target_family = "wasm")]', ""),
                  conditional.replace("#[cfg(windows)]", ""), conditional.replace("not(windows)", "windows")):
    try:
        list(contract_coverage.native_functions(duplicate, include_browser=True))
    except ValueError as error:
        assert "Duplicate native adapter body" in str(error)
    else:
        raise AssertionError("merged duplicate adapter definitions")
for bad in (lowered.replace("Count", "Source"), lowered.replace("process", "other")):
    try:
        contract_coverage.instrument_native(bad, native_names)
    except ValueError:
        pass
    else:
        raise AssertionError("accepted duplicate or stale native methods")
# Zstandard includes a synchronous copy of the SDK's stream helpers.
# Keep their probes in the measured SDK, separate from the slice tests.
assert outputs["block_io.rs"] == ["core/io/io_prefix.rv", "core/io/io_send.rv"]
assert "core/io/io_prefix.rv" in outputs["io_read.rs"]
assert "core/io/io_send.rv" in outputs["io_write.rs"]
for target, group in contract_coverage.CODEC_MODULES.items():
    assert outputs[target] == [contracts.CORE_PATHS[stem] for stem in group]
    suite, = contracts.select(report["suites"], ["kernel." + Path(target).stem])
    public = {"kernel." + name for stem in group for exported, name in
              contract_kernels.DECLARATION.findall(contracts.core_source(stem).read_text()) if exported}
    assert public and public <= set(suite["calls"]), public - set(suite["calls"])
board, = contracts.select(report["suites"], ["stdlib.arduino_compile"])
assert set(board["calls"]) == {"arduino.compile", "arduino.compile_sources", "arduino.plan_pins",
                               "arduino.profile", "arduino.settings_source"}
for case in ("test_board_pin_plan", "test_board_clock_plan", "test_board_bus_plan"):
    assert case in board["properties"]
    assert "arduino.plan_pins" in {site["name"] for site in board["references"][case]}
firmware, = contracts.select(report["suites"], ["stdlib.arduino_settings"])
assert not firmware["calls"] and set(firmware["properties"]) == set(firmware["cases"])
assert contracts.COMPANIONS[firmware["name"]] == ("avr_settings",)
with contracts.git_clone_directory([board], Path.cwd()) as directory:
    assert directory is None
with patch.object(tempfile, "TemporaryDirectory", side_effect=OSError("no shared memory")):
    with contracts.git_clone_directory([{"name": "stdlib.git"}], Path.cwd()) as directory:
        assert directory is None
    with contracts.eeprom_directory([firmware], "fallback") as directory:
        assert directory == "fallback"
    with contracts.eeprom_directory([board], "fallback") as directory:
        assert directory is None
avr, = contracts.select(report["suites"], ["stdlib.arduino_math"])
assert {"arduino.compile", "arduino.profile"} <= set(avr["calls"])
assert {"test_avr_math_results", "test_avr_clock_reads", "test_avr_poll_flags",
        "test_avr_masks_and_logic", "test_avr_interrupt_writes"} <= set(avr["cases"])
byte_suite, = contracts.select(report["suites"], ["stdlib.bytes"])
assert set(byte_suite["calls"]) == standard["bytes"]
for stem, targets in {
    "color_input": {"color.parse", "color.packed_rgba", "color.components"},
    "compression": {"hash.adler32_append", "hash.crc32_append", "compression.gzip", "compression.gunzip",
                    "compression.deflate", "compression.inflate",
                    "compression.snappy", "compression.unsnappy", "compression.snappy_size",
                    "compression.zstd", "compression.unzstd", "compression.zstd_frame_size"},
    "filesystem": {"fs.create_text", "fs.read_range_stamped", "fs.read_text_bounded"},
    "math_f32": {"math.exp", "math.exp_m1", "math.ln", "math.ln_1p", "math.log2", "math.log10",
                 "math.asin", "math.acos", "math.atan2", "math.sin", "math.cos", "math.tan", "math.pow"},
    "channel_errors": {"bytes.concat"},
    "pcm_output": {"wav.encode_pcm16"},
    "socket_io": {"bytes.concat"},
    "socket_ready": {"bytes.concat"},
    "csv_columns": {"csv.columns"},
    "bsd_watch": {"fs.join"},
    "private_files": {"fs.exists", "fs.join", "fs.temporary"},
    "unix_host": {"math.leading_zeros"},
    "pipe_queue": {"bytes.get_range"},
    "pipe_jobs": {"bytes.concat"},
    "local_frames": {"bytes.concat", "encoding.bytes"},
    "system_handles": {"bytes.concat"},
    "temporary_handles": {"bytes.concat"},
    "env_default": {"env.get", "env.path", "env.temp_dir"},
    "codec_streams": {"bytes.concat"},
    "metric_adapters": {"math.count_ones"},
    "web_adapters": {"bytes.join", "bytes.from_octets"},
    "web_auth": {"crypto.hmac_sha256", "crypto.verify_hmac_sha256", "crypto.hkdf_sha256"},
    "time_zones": {"time.zone_offset", "time.format_zoned"},
    "url_inputs": {"url.host", "url.ip", "url.parse", "url.resolve",
                   "url.network", "url.contains_ip", "url.contains_network"},
}.items():
    extra, = contracts.select(report["suites"], ["stdlib." + stem])
    assert targets <= set(extra["calls"]), (stem, targets - set(extra["calls"]))
    # Explicit SDK imports have their own declarations and coverage above.
    assert all(call.partition(".")[0] in contracts.EXTRA_MODULE_SUITES[extra["name"]]
               for call in set(extra["calls"]) - public_sdk), stem
limits, = contracts.select(report["suites"], ["stdlib.json_limits"])
assert {"json.parse", "json.pointer", "json.replace_at", "json.remove_at"} <= set(limits["calls"])
assert all(call.startswith("json.") for call in limits["calls"])
numbers, = contracts.select(report["suites"], ["stdlib.json_roundtrip"])
assert {"json.decode", "json.parse", "json.from_value", "json.read_zstd"} <= set(numbers["calls"])
assert all(call.startswith("json.") for call in numbers["calls"])
records, = contracts.select(report["suites"], ["stdlib.structured_text"])
assert {"json.next", "json.decode_bytes", "csv.decode_rows", "csv.encode_rows"} <= set(records["calls"])
assert {name.split(".")[0] for name in records["calls"]} == {"csv", "json", "toml"}
assert "test_mutated_toml_records" in records["properties"]
assert {"toml.document", "toml.parse", "toml.set_text", "toml.get_json", "toml.render"} <= {
    site["name"] for site in records["references"]["test_mutated_toml_records"]
}
files, = contracts.select(report["suites"], ["stdlib.fs_bounds"])
assert {"fs.checked_join", "fs.find_stamped", "fs.replace_text_exact"} <= set(files["calls"])
assert all(call.startswith("fs.") for call in files["calls"])
policy, = contracts.select(report["suites"], ["stdlib.fs_policy"])
assert {"test_stamped_callback_bounds", "test_directory_display_budget", "test_publish_order"} <= set(policy["properties"])
assert set(contracts.COMPANIONS[policy["name"]]) == {"fs_paths", "fs_read", "fs_write"}
storage, = contracts.select(report["suites"], ["stdlib.state_files"])
assert {"test_storage_restore", "test_storage_restore_bounds", "test_binding_skip_range"} <= set(storage["properties"])
assert {"storage", "storage_output"} <= set(contracts.COMPANIONS[storage["name"]])
disk, = contracts.select(report["suites"], ["stdlib.storage"])
assert "test_storage_damaged_snapshots" in disk["properties"]
timers, = contracts.select(report["suites"], ["stdlib.service_state"])
public, = contracts.select(report["suites"], ["stdlib.service"])
vault, = contracts.select(report["suites"], ["stdlib.vault"])
assert {"test_timer_json_roundtrip", "test_timer_json_refusals", "test_vault_json_budget"} <= set(storage["properties"])
assert {"test_replay_inputs", "test_replay_record_bounds", "test_replay_list_lookahead",
        "test_replay_pointer_limits", "test_replay_size_and_duration", "test_replay_capture_bounds",
        "test_replay_step_layout", "test_replay_header_limits"} <= set(storage["properties"])
assert {"replay_input", "replay_schema", "replay_checks", "replay_output", "json_parse",
        "json_numbers", "json_value", "json_path"} <= set(contracts.COMPANIONS[storage["name"]])
assert {"test_json_page_cuts", "test_json_page_fragments", "test_json_page_atoms",
        "test_json_page_writer", "test_json_snapshot_budget"} <= set(storage["properties"])
assert {"json_scan", "json_raw", "json_typed", "service_json", "vault_json", "json_pages",
        "json_snapshot", "json_compact", "decimal_parse", "decimal_shortest", "csv_float"} <= set(
            contracts.COMPANIONS[storage["name"]])
snapshots, = contracts.select(report["suites"], ["stdlib.json_roundtrip"])
assert {"test_json_snapshot_pages", "test_json_snapshot_positions"} <= set(snapshots["properties"])
assert {"test_timer_control", "test_timer_rollback"} <= set(timers["properties"])
assert set(contracts.COMPANIONS[timers["name"]]) == {"service_policy", "service"}
assert {"test_service_invalid_names", "test_timer_login_arguments"} <= set(public["properties"])
assert {"test_vault_edits", "test_vault_envelope"} <= set(vault["properties"])
# Keep both users of each shared source together even across unrelated suites.
desktop, = contracts.select(report["suites"], ["stdlib.system"])
combined = list(contracts.batches([storage, timers, vault, public, desktop], "stdlib"))
assert [storage, desktop] in combined
assert [timers, public] in combined
assert [vault] in combined
streams, = contracts.select(report["suites"], ["stdlib.io_policy"])
assert {"test_stream_reply_limits", "test_record_budget_limits", "test_stream_record_recovery",
        "test_stream_seek_fallback", "test_stream_prompt_limits", "test_stream_stdin_prefix"} <= set(streams["properties"])
assert contracts.COMPANIONS[streams["name"]] == ("io_read", "io_prefix")
assert {"core/io/io_read.rv", "core/io/io_prefix.rv"} <= set(streams["input_files"])
csv_cursor, = contracts.select(report["suites"], ["stdlib.csv_cursor"])
assert {"test_csv_refill_failure", "test_csv_cursor_budgets"} <= set(csv_cursor["properties"])
assert {"core/csv/csv.rv", "core/csv/csv_input.rv", "core/csv/csv_output.rv",
        "core/csv/csv_cursor.rv"} <= set(csv_cursor["input_files"])
csv_records, = contracts.select(report["suites"], ["stdlib.csv_records"])
assert "test_csv_typed_cursor" in csv_records["properties"]
assert {"csv.headers", "csv.read_record"} <= set(csv_records["calls"])
ids_sequence, = contracts.select(report["suites"], ["stdlib.ids_sequence"])
assert {"test_identifier_carries", "test_identifier_symbol_cycles"} <= set(ids_sequence["properties"])
assert {"core/ids/ids.rv", "core/ids/object_id.rv"} <= set(ids_sequence["input_files"])
qr_payload, = contracts.select(report["suites"], ["stdlib.qr_payload"])
assert {"test_qr_bit_ranges", "test_qr_mixed_payload"} <= set(qr_payload["properties"])
assert {"core/qr/qr_data.rv", "core/qr/qr_decode.rv"} <= set(qr_payload["input_files"])
assets, = contracts.select(report["suites"], ["stdlib.http_cache"])
assert assets["properties"] == ["test_http_cached_variants"]
assert {"http.prepare_asset", "http.cached_reply"} <= set(assets["calls"])
web, = contracts.select(report["suites"], ["stdlib.webapp"])
assert "test_webapp_coding_weights" in web["properties"]
assert "webapp.negotiate_encoding" in web["calls"]
assert "core/webapp/webapp_coding.rv" in web["input_files"]
listener, = contracts.select(report["suites"], ["stdlib.http_listener"])
assert {"test_listener_limits", "test_local_listener_authority", "test_local_page_bounds",
        "test_buffered_protocol_flags", "test_loopback_queue", "test_loopback_serve",
        "test_loopback_poll_order"} <= set(listener["properties"])
retry, = contracts.select(report["suites"], ["stdlib.http_retry"])
assert {"http_stream", "local_page", "local_listener", "utc", "civil_calendar"} == set(contracts.COMPANIONS[listener["name"]])
assert "core/http/local_listener.rv" in listener["input_files"]
# Even selection around the usual eight-program boundary links the
# calendar only once, with the formatting and parsing tests together.
digest, = contracts.select(report["suites"], ["stdlib.digest_bytes"])
upgrade, = contracts.select(report["suites"], ["stdlib.websocket"])
archive, = contracts.select(report["suites"], ["stdlib.library_archive"])
layout, = contracts.select(report["suites"], ["stdlib.zip_layout"])
assert {"test_library_round_trip", "test_library_portable_names", "test_library_catalog",
        "test_zip_directory_order", "test_zip64_extra_fields", "test_zip_directory_limits",
        "test_zip_metadata", "test_zip_streamed_members"} <= set(archive["properties"])
assert {"zip_layout", "zip_reader", "zip_writer", "library_archive", "sha256_api"} <= set(
    contracts.COMPANIONS[archive["name"]])
levels, = contracts.select(report["suites"], ["stdlib.parquet_levels"])
metadata, = contracts.select(report["suites"], ["stdlib.parquet_metadata"])
shards, = contracts.select(report["suites"], ["stdlib.parquet_storage"])
assert {"test_parquet_storage_schema", "test_parquet_storage_cells"} <= set(shards["properties"])
# A slow file operation in one suite cannot spend the other suites'
# deadline. Keep the isolated programs intact across the batch boundary.
columns = contracts.select(report["suites"], [
    "stdlib.parquet", "stdlib.parquet_nested", "stdlib.parquet_pages"])
neighbor, = contracts.select(report["suites"], ["stdlib.bytes"])
separate = list(contracts.batches([neighbor] * 7 + columns + [neighbor], "stdlib"))
assert len(columns) == 3 and all([s] in separate for s in columns)
assert [neighbor] * 8 in separate and len(separate) == 4
groups = list(contracts.batches([files] * 7 + [retry, digest, metadata, listener, upgrade,
                                              levels, shards, layout, archive], "stdlib"))
assert [group for group in groups if metadata in group] == [[metadata, levels, shards]]
assert [group for group in groups if retry in group or listener in group] == [[retry, listener]]
assert [group for group in groups if digest in group] == [[digest, upgrade, layout, archive]]
# A bridge can be absent from the requested suites. Even then, the
# resulting programs must not depend on the order of the selection.
assert [layout, digest] in list(contracts.batches([layout, files, digest], "stdlib"))
adapters, budget = contracts.select(report["suites"], ["stdlib.adapters", "stdlib.regex_budget"])
assert [adapters, budget] in list(contracts.batches([adapters, files, budget], "stdlib"))
assert contracts.companion_groups({"a": ("x",), "b": ("y",), "c": ("x", "y"), "d": ("z",)}) == {
    "a": "a", "b": "a", "c": "a"}
# No second executable should redeclare a measured source, regardless
# of how many unrelated suites have been inserted between its users.
seen = set()
for group in contracts.batches(contracts.select(report["suites"], ["stdlib"]), "stdlib"):
    stems = {stem for suite in group for stem in contracts.COMPANIONS.get(suite["name"], ())}
    assert seen.isdisjoint(stems), (seen & stems, [s["name"] for s in group])
    seen.update(stems)
    # Suites that share a helper also share one top-level namespace.
    # Use the same fragments as the runner, including host declarations.
    if len(group) > 1 and stems:
        with tempfile.TemporaryDirectory() as folder:
            contracts.function_spans(contracts.companion(stem, Path(folder)) for stem in sorted(stems))
calendar, = contracts.select(report["suites"], ["stdlib.time"])
assert {"test_time_millisecond_offsets", "test_time_invalid_instants",
        "test_time_pre_epoch_fractions"} <= set(calendar["properties"])
assert [calendar, retry, listener] in list(contracts.batches([calendar, files, retry, listener], "stdlib"))
paused, = contracts.select(report["suites"], ["stdlib.clock_virtual"])
assert {"test_virtual_timer_intervals", "test_virtual_timer_jumps"} <= set(paused["properties"])
assert [paused] in list(contracts.batches([calendar, paused, listener], "stdlib"))
inspected, = contracts.select(report["suites"], ["stdlib.task_inspection"])
assert list(inspected["properties"]) == ["test_inspected_channels"]
assert [inspected] in list(contracts.batches([calendar, inspected, listener], "stdlib"))
tasks, = contracts.select(report["suites"], ["stdlib.task_policy"])
assert {"test_worker_and_channel_limits", "test_cache_slot_ownership", "test_capped_delays",
        "test_collector_drains_after_failure", "test_queue_rotation_and_revisions"} <= set(tasks["properties"])
assert contracts.COMPANIONS[tasks["name"]] == ("task", "task_state", "task_schedule", "task_queue", "blocking_jobs", "child_jobs")
urls, = contracts.select(report["suites"], ["stdlib.url_policy"])
assert {"test_socket_records", "test_origin_and_user_fields", "test_punycode_scalar_limits"} <= set(urls["properties"])
assert "test_url_invalid_blocks" in urls["properties"]
assert {"url", "url_transport", "url_idna", "url_punycode"} <= set(contracts.COMPANIONS[urls["name"]])
websocket, = contracts.select(report["suites"], ["stdlib.websocket"])
assert {"test_websocket_upgrade", "test_websocket_upgrade_rejections", "test_websocket_headers",
        "test_websocket_message_bounds", "test_websocket_round_trip", "test_websocket_fragments",
        "test_websocket_close_and_refusal"} <= set(websocket["properties"])
assert {"websocket_upgrade", "websocket_frame"} <= set(contracts.COMPANIONS[websocket["name"]])
sizes, = contracts.select(report["suites"], ["stdlib.dsp_frames"])
assert "test_filter_frame_limits" in sizes["properties"]
assert contracts.COMPANIONS[sizes["name"]] == ("dsp",)
filters, = contracts.select(report["suites"], ["stdlib.dsp"])
assert {"test_dsp_generated_responses", "test_dsp_average_reference",
        "test_dsp_generated_bounds", "test_dsp_intermediate_limits"} <= set(filters["properties"])
assert {"dsp.response", "dsp.process_pcm", "dsp.zero_phase"} <= set(filters["calls"])
packed, = contracts.select(report["suites"], ["stdlib.quantized"])
assert {"tensor.quantized_rows", "tensor.quantized_bits", "transformer.decode_quantized",
        "transformer.quantized_cache"} <= set(packed["calls"])
assert {name.split(".")[0] for name in packed["calls"]} == {"tensor", "transformer"}
png, = contracts.select(report["suites"], ["stdlib.raster_png"])
assert {"raster.decode", "raster.decode_as"} <= set(png["calls"])
assert all(call.startswith("raster.") for call in png["calls"])
assert len(contracts.select(report["suites"], ["compiler.inference", "compiler.inference"])) == 1
for suite in report["suites"]:
    assert set(suite["references"]) == set(suite["cases"])
    lines = (ROOT / suite["source"]).read_text(encoding="utf-8").splitlines()
    for sites in suite["references"].values():
        assert len({site["name"] for site in sites}) == len(sites)
        for site in sites:
            assert site["name"] in suite["calls"]
            assert 1 <= site["line"] <= len(lines)
            assert site["name"].split(".")[-1] in lines[site["line"] - 1], site
# A callback passed through two helpers, including a cycle, names a
# function the test never calls directly. Prefer the case's own site.
example = """fn read() { submit(route); }
fn route() { read(); m.fetch(); m.own(); }
fn test_one() { read(); m.own(); }
fn test_two() { m.skip(); }
"""
pattern = (r"\bm\.(\w+)\(", {fn: "mod." + fn for fn in ("fetch", "own", "skip")})
targets, sites = contracts.case_references(example, ["test_one", "test_two"], [pattern])
assert targets == ["mod.fetch", "mod.own", "mod.skip"]
assert sites == {"test_one": [dict(name="mod.fetch", line=2, helper="route"), dict(name="mod.own", line=3)],
                 "test_two": [dict(name="mod.skip", line=4)]}
for bad in [["--cases", "0"], ["--cases", "100001"], ["--replay", "-1"], ["--measure-stdlib"], ["--require-all"],
            ["--progress-json"], ["--from-draw", "-1"], ["--from-draw", "0", "--replay", "0"],
            ["--from-draw", str(contracts.MAX_INT), "--cases", "2"],
            ["--from-draw", str(1 << 64), "--cases", "1"],
            ["--from-input", "-1"], ["--from-input", "0", "--replay", "0"],
            ["--from-input", "7", "--from-draw", "0"],
            ["--from-input", str(contracts.MAX_INT), "--cases", "2"],
            ["--from-input", str(1 << 64), "--cases", "1"],
            ["--seed", str(1 << 64)], ["--timeout", "0"], ["../stdlib"], ["--strict", "compiler"]]:
    proc = subprocess.run([sys.executable, contracts.__file__, "--list", *bad],
                          capture_output=True, timeout=30)
    assert proc.returncode == 2 and b"error:" in proc.stderr, proc

# Unknown selectors must fail without a snapshot or a full catalog scan.
for mode in (["--list"], []):
    for bad_name in ("../stdlib", r"..\stdlib", "stdlib.", "compiler.missing_suite", "unknown"):
        error = StringIO()
        with patch.object(sys, "argv", ["contracts.py", *mode, "language", bad_name]), \
                patch.object(contracts, "catalog", side_effect=AssertionError("scanned catalog")), \
                patch.object(contracts, "snapshot", side_effect=AssertionError("copied SDK")), \
                redirect_stderr(error):
            try:
                contracts.main()
            except SystemExit as exc:
                assert exc.code == 2 and f"unknown suite {bad_name}" in error.getvalue(), error.getvalue()
            else:
                raise AssertionError(f"accepted unknown suite {bad_name}")

# One language program and two standard library batches. A diagnostic
# can look exactly like progress and must stay in the report.
def fake_batch(batch, args, measurement, root):
    for suite in batch:
        passed = suite["name"] != "stdlib.mock_1"
        suite.update(passed=passed, results={"test_fake": dict(passed=passed, trial=None,
                     detail='FAILED stdlib.mock_4\\n{"completed":14}')}, error="")


mock_suites = [dict(name=name, cases=["test_fake"])
               for name in ["language.sample", *(f"stdlib.mock_{i}" for i in range(9))]]
progress = StringIO()
plan = Namespace(json=False, progress_json=True, require_all=False, timeout=12)
measured_batches = dict(suites=mock_suites)
ticks = [0, 999_999, 1_000_000, 2_503_000_000, 2_505_000_000, 2_507_999_999]
with patch.object(contracts, "run_batch", fake_batch), redirect_stdout(progress):
    with patch.object(contracts.time, "monotonic_ns", side_effect=ticks):
        assert not contracts.execute(measured_batches, plan, None)
names = [s["name"] for s in mock_suites]
assert measured_batches["batch_times"] == [
    dict(suites=names[:1], milliseconds=0),
    dict(suites=names[1:9], milliseconds=2502),
    dict(suites=names[9:], milliseconds=2)]
assert [json.loads(line) for line in progress.getvalue().splitlines()] == [
    dict(suites=names[:1], completed=0, failed=0, total=10),
    dict(suites=names[1:9], completed=1, failed=0, total=10),
    dict(suites=names[9:], completed=9, failed=1, total=10),
    dict(suites=[], completed=10, failed=1, total=10)]
assert "FAILED stdlib.mock_4" in mock_suites[2]["results"]["test_fake"]["detail"]

results, detail = contracts.read_results(BytesIO(b"RustV trial 1\nok  test_a\nRustV trial 2\ninterrupted\n"))
assert results["test_a"]["passed"] and "Last input 2" in detail and "interrupted" in detail
assert results["test_a"]["inputs"] == 1
results, detail = contracts.read_results(BytesIO(
    b"RustV trial 2\nRustV trial 8\nRustV trials done\nlater check\nFAILED  test_a\n"
    b"ok  test_b\nRustV trial 7\nFAILED  test_c\n"))
assert results["test_a"]["inputs"] == 2 and results["test_a"]["trial"] is None
assert results["test_a"]["detail"] == "later check\nFAILED  test_a"
assert results["test_b"]["inputs"] == 0 and results["test_c"]["trial"] == "7"
results, detail = contracts.read_results(BytesIO(b"FAILED  test_a\nok  test_a\n"))
assert not results["test_a"]["passed"] and "Duplicate" in results["test_a"]["detail"]
incomplete = dict(cases=["test_a"])
contracts.record_results([incomplete], 0, {"test_a": dict(passed=True)}, "", "Missing coverage report")
assert not incomplete["passed"] and "Missing coverage" in incomplete["error"]

# A timeout belongs to the active property only. A replay hint must
# never complete a missing result or credit partial coverage.
prefix = b"RustV property test_first\nRustV trial 7\nRustV trials done\nok  test_first\n"
named = b"RustV property test_next\nRustV trial 7\n"
pending = {}
rows, detail = contracts.read_results(BytesIO(prefix + named + b"Timed out after 9s\n"),
                                      expected=("7",), interrupted=pending)
assert pending == dict(case="test_next", trial="7", inputs=1)
assert list(rows) == ["test_first"] and rows["test_first"]["passed"]
first = dict(cases=["test_first"], properties=["test_first"])
second = dict(cases=["test_next", "test_after"], properties=["test_next", "test_after"])
contracts.record_results([first, second], -9, rows, detail, "Missing coverage report", pending)
assert all(not suite["passed"] and "Timed out during test_next" in suite["error"] for suite in (first, second))
assert "Missing results: test_after, test_next" in second["error"]
assert "Missing coverage report" in second["error"] and "Timed out after 9s" in second["error"]
assert list(first["results"]) == ["test_first"] and list(second["results"]) == ["test_next"]
hint = second["results"]["test_next"]
assert not hint["passed"] and hint["trial"] == "7" and hint["inputs"] == 1 and "hits" not in hint
assert "last input" in hint["detail"]
for suffix in (b"", b"RustV trial 7\n", named + b"RustV trials done\n", named + b"ok  test_next\n",
               named + b"RustV trial 8\n", named.replace(b"trial 7", b"trial 8"),
               named.replace(b"test_next", b"test_first"), named.replace(b"test_next", b"?"),
               named + b"RustV trials done\nRustV trial 7\n"):
    pending = {}
    contracts.read_results(BytesIO(prefix + suffix), expected=("7",), interrupted=pending)
    assert not pending, suffix
# Splitting the input sequence into groups keeps the correct position.
pending = {}
rows, detail = contracts.read_results(BytesIO(named + b"RustV trials done\n" + named.replace(b"7", b"8")),
                                      expected=("7", "8"), interrupted=pending)
assert not rows and pending == dict(case="test_next", trial="8", inputs=2)
rows, _ = contracts.read_results(BytesIO(named + b"RustV trials done\nok  test_wrong\n"), expected=("7",))
assert not rows["test_wrong"]["passed"] and "Property name differs" in rows["test_wrong"]["detail"]

# A complete pass through the input generator may be batched, or
# repeated for multiple adapters. A truncated pass is a failed test
# even when the program returned success.
assert contracts.trial_sequence(0, 2, None)[-2:] == ("16294208416658607535", "7960286522194355700")
assert contracts.trial_sequence(42, 1, "18446744073709551615") == (str(contracts.MAX_INT),)
# Adjacent windows must compose even when the seed arithmetic wraps.
for seed in (0, 42, contracts.MAX_INT):
    left = contracts.trial_sequence(seed, 37, None, 0)
    right = contracts.trial_sequence(seed, 64, None, 37)
    assert left + right == contracts.trial_sequence(seed, 101, None)[22:]
    assert contracts.trial_sequence(seed, 1, None, "0") == left[:1]
    assert contracts.trial_sequence(seed, 3, None, from_input="0") == ("0", "1", "2")
    assert contracts.trial_sequence(seed, 3, None, from_input=contracts.MAX_INT - 2) == (
        "18446744073709551613", "18446744073709551614", "18446744073709551615")
assert contracts.trial_sequence(0, 1, None, contracts.MAX_INT) == ("0",)
with patch.dict(os.environ, RUSTV_REPLAY="99", RUSTV_FROM_DRAW="87", RUSTV_FROM_INPUT="42"):
    window = Namespace(seed=0, cases=1, replay=None, from_draw=None)
    clean = contract_coverage.trial_environment(window)
    assert not {"RUSTV_FROM_INPUT", "RUSTV_FROM_DRAW", "RUSTV_REPLAY"} & clean.keys()
    window.from_draw = 0
    clean = contract_coverage.trial_environment(window)
    assert clean["RUSTV_FROM_DRAW"] == "0" and "RUSTV_REPLAY" not in clean and "RUSTV_FROM_INPUT" not in clean
    window.from_draw, window.from_input = None, 0
    clean = contract_coverage.trial_environment(window)
    assert clean["RUSTV_FROM_INPUT"] == "0" and "RUSTV_REPLAY" not in clean and "RUSTV_FROM_DRAW" not in clean
assert fields["properties"] == fields["cases"]
assert "test_csv_indexed_limits" in contracts.select(report["suites"], ["stdlib.csv"])[0]["properties"]


def traced(markers):
    lines = ["RustV trials done" if value is None else f"RustV trial {value}" for value in markers]
    log = "\n".join([*lines, "ok  test_sample", "ok  test_fixed", ""])
    rows, detail = contracts.read_results(BytesIO(log.encode()), expected=("1", "2", "7"))
    assert rows["test_fixed"]["passed"] and not detail
    return rows["test_sample"]


for markers in ([1, 2, 7, None], [1, None, 2, 7, None], [1, 2, 7, None] * 2):
    row = traced(markers)
    assert row["passed"] and row["inputs"] == markers.count(1) * 3
for markers in ([2, 1, 7, None], [1, 1, 7, None], [1, 2, None], [1, 2, 7], [None],
                [1, 2, 7, 1, 2, 7, None], [1, 2, 7, None, 1, None],
                [1, 2, 1 << 64, None], ["bad"], ["01", 2, 7, None]):
    row = traced(markers)
    assert not row["passed"] and row["trial"] is None and "input" in row["detail"].lower(), row

with tempfile.TemporaryDirectory(dir=ROOT / "build") as tmp:
    build = Path(tmp)
    sdk = build / "measured"
    sdk.mkdir()
    for name in ("rustv0", "rustv2", "rustv-import"):
        (build / name).write_bytes(name.encode())
        (build / name).chmod(0o755)
    contract_coverage.install_driver(build, sdk, 2)
    assert {p.name for p in sdk.iterdir()} == {"rustv2", "rustv-import"}
    for path in sdk.iterdir():
        assert path.read_bytes() == path.name.encode() and os.access(path, os.X_OK)


def verify_sdk_coverage():
    # The driver emits two statements on line 2 and two outcomes there.
    # Re-embedding the same module must not increase the denominator.
    with tempfile.TemporaryDirectory(dir=ROOT / "build") as tmp:
        work = Path(tmp)
        (work / "core").mkdir()
        path = "core/demo.rv"
        (work / path).write_text("fn choose(bool first) -> int {\n    if first { return 8; }\n    9\n}\n",
                                 encoding="utf-8")
        output = work / "demo.rs"
        args = [ROOT / "build/rustv0", "emit-module", path, "-o", output]
        for selected in ("", "core/other.rv", path):
            env = dict(os.environ, RUSTV_CONTRACT_SDK=selected)
            subprocess.run(args, cwd=work, env=env, check=True, timeout=45)
            code = output.read_text(encoding="utf-8")
            assert ("static SDK_SITES:" in code) == (selected == path)
        measure = contract_coverage.Measurement(None)
        coverage = measure.sites = contract_sites.SdkCoverage([path])
        coverage.register(code + "\n" + code)
        names = {"sample.choose": path + "/choose"}
        coverage.index(work, contract_coverage.declaration_lines, names)
        before = coverage.report()
        assert before["missed"] == ["sample.choose"] and before["lines"] == before["branches"] == 2
        assert before["hit"] == before["taken"] == 0
        # Sharing a body does not double its lines and decisions or
        # attribute all its trial data to whichever alias came last.
        shared = contract_sites.SdkCoverage([path])
        shared.register(code + "\n" + code)
        aliases = {**names, "other.choose": path + "/choose"}
        shared.index(work, contract_coverage.declaration_lines, aliases)
        combined = shared.report()
        assert combined["missed"] == [path + "/choose"]
        assert combined["lines"] == combined["branches"] == 2
        log = b"""RustV SDK site 1 core/demo.rv:2
RustV SDK site 1 core/demo.rv:2:5:if:0
RustV trial 7
RustV SDK site 2 core/demo.rv:2
RustV SDK site 2 core/demo.rv:2:5:if:1
RustV SDK site 1 core/demo.rv:3
RustV trials done
ok  test_foo
RustV trial 9
RustV SDK site 2 core/demo.rv:3
"""
        results, detail = contracts.read_results(BytesIO(log), measure)
        assert results["test_foo"]["passed"] and "Last input 9" in detail
        after = coverage.report()
        row, = after["functions"]
        assert row["start"] == 1 and after["lines"] == after["branches"] == 2
        assert after["missed"] == [] and after["hit"] == after["taken"] == 2
        assert after["trial_taken"] == after["trial_lines"] == 1
        assert row["example_lines"] == [3] and row["uncovered"] == row["unobserved"] == []
        assert row["example_outcomes"] == [dict(line=2, column=5, label="if true", block=0, arm=0)]
        for bad in ("2 core/demo.rv:42", "3 core/demo.rv:2", "2 core/demo.rv:2:5:if:2"):
            try:
                contracts.read_results(BytesIO((contract_sites.MARK + bad + "\n").encode()), measure)
                raise AssertionError(bad)
            except ValueError as exc:
                assert "Unknown SDK coverage marker" in str(exc)
        for table in ("", code.replace("[&str; 5]", "[&str; 4]"), code.replace("demo.rv:", "other.rv:")):
            try:
                incomplete = contract_sites.SdkCoverage([path])
                incomplete.register(table)
                incomplete.index(work, contract_coverage.declaration_lines, names)
                raise AssertionError(table)
            except ValueError as exc:
                assert "SDK" in str(exc)
        command = contracts.replay_command("stdlib.sample", Namespace(stage=1, seed=1, sdk_coverage=True,
                                                                       timeout=60), "7", True)
        assert command.endswith("--sdk-coverage --replay 7")


verify_sdk_coverage()

def verify_shared_database_probes():
    # Simulate two compiled copies in reverse declaration order. The same
    # source must supply independent function hits in each module.
    source = "core/database/db_text_protocol.rv"
    drivers = ("postgres", "mysql")
    functions = ("connect_mtls", "query_mtls", "transaction_mtls")
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        sdk = root / "sdk"
        sdk.mkdir()
        (root / "build").mkdir()
        (root / "build/lantern.rs").touch()
        path = root / source
        path.parent.mkdir(parents=True)
        path.write_bytes((ROOT / source).read_bytes())
        code = "".join(f"pub fn rv_{symbol}() {{}}\n" for _, symbol in contract_coverage.sdk_symbols(path))
        pairs = []
        for driver in drivers:
            output = root / "build" / (driver + ".rs")
            output.write_text(code)
            pairs.append((output, [source]))
        measurement = contract_coverage.Measurement(sdk)
        measurement.root = root
        measurement.lantern = {}
        measurement.public = {f"{module}.{name}" for module in drivers for name in functions}
        with patch.object(contract_coverage, "inputs", return_value=pairs), \
                patch.object(contract_coverage, "emit_modules"):
            measurement.generate()
        for module, other in zip(drivers, reversed(drivers)):
            code = (sdk / (module + ".rs")).read_text()
            for name in functions:
                key = module + "." + name
                assert measurement.origins[key] == source + "/" + name
                assert code.count("RustV measured " + key) == 1
            assert "RustV measured " + other + "." not in code


verify_shared_database_probes()


# Only probe the current output, including specialized scalar code. For
# boxed async functions the body runs when polled, after construction.
prelude = 'pub fn rv_identity(x: i32) -> i32 { x }\npub use self::__rustv_prelude::*;\n'
module = prelude + '''pub fn rv_identity(x: i32) -> i32 { x }
pub(crate) fn __scalar_rv_identity(x: i32) -> i32 { x }
pub async fn rv_size() -> usize { 0 }
pub fn rv_defer() -> TaskFuture<usize> { async move { 0 } }
pub fn rv_host() -> usize { 1 }
'''
names = {"identity": "example.identity", "size": "example.size", "defer": "core/example.rv/defer"}
probed = contract_coverage.instrument(module, names)
assert probed.startswith(prelude) and probed.endswith('pub fn rv_host() -> usize { 1 }\n')
assert probed.count('RustV measured example.identity') == 2
assert probed.count('RustV measured example.size') == 1
assert "async move { { static SEEN" in probed and 'RustV measured core/example.rv/defer' in probed
stream = '''#[allow(async_fn_in_trait)] pub trait rv_Writer: Clone + Sized {
async fn rv_write(self) -> Self;
async fn rv_flush(self) -> Self { self }
}
impl<rv_T: rv_Writer> rv_Writer for rv_Buffer<rv_T> {
async fn rv_write(self) -> Self { self }
async fn rv_flush(self) -> Self { self }
}'''
methods = {name: f"core/fixture.rv/{name}" for name in ("Writer.flush", "Buffer.write", "Buffer.flush")}
probed = contract_coverage.instrument(stream, methods)
assert probed.count(contract_coverage.MARK) == 3 and "rv_write(self) -> Self;" in probed
assert all(probed.count(contract_coverage.MARK + name + '"') == 1 for name in methods.values())
try:
    contract_coverage.instrument(module, {"absent": "example.absent"})
except ValueError as error:
    assert "example.absent" in str(error)
else:
    raise AssertionError("accepted a missing generated function")
# A stale bootstrap can embed fewer text sources than the registry
# lists. A namesake in a later module must never satisfy this probe.
text_block = """pub mod text {
mod source_0 {
pub fn rv_wrap() -> usize { 1 }
}
pub use self::source_0::{rv_wrap};
}
"""
sibling = """pub mod other {
mod source_0 {
pub fn rv_wrap() -> usize { 2 }
}
pub use self::source_0::{rv_wrap};
mod source_1 {}
pub use self::source_1::{rv_other};
}
"""
text_names = {"wrap": "text.wrap"}
probed = contract_coverage.instrument_text(text_block + sibling, text_names, 1)
assert probed.endswith(sibling) and probed.count("RustV measured text.wrap") == 1
for stale in (sibling, text_block + sibling, text_block + sibling.removeprefix("pub mod other {\n"),
              text_block.replace("source_0", "source_1") + sibling):
    try:
        contract_coverage.instrument_text(stale, text_names, 2)
        raise AssertionError("accepted stale embedded text")
    except ValueError as exc:
        assert "unicode_text.rs" in str(exc) and "make compiler build/rustv2" in str(exc)

# The inline copy must match the freshly lowered file inside the same
# module, even when a sibling carries the exact text we were looking for.
view = "impl View {\n    pub fn byte_len(&self) -> u64 { self.end - self.start }\n}\n"
adapters = [("text_types.rs", view, {"View.byte_len": "types/View.byte_len"})]
embedded = text_block.replace("mod source_0", view + "mod source_0")
neighbour = sibling.replace("mod source_0", view + "mod source_0")
probed = contract_coverage.instrument_text(embedded + neighbour, text_names, 1, adapters)
assert probed.endswith(neighbour) and probed.count("RustV measured types/View.byte_len") == 1
assert probed.count("RustV measured text.wrap") == 1
for stale in (text_block, embedded.replace("self.end - self.start", "0"), embedded.replace(view, view * 2)):
    try:
        contract_coverage.instrument_text(stale + neighbour, text_names, 1, adapters)
        raise AssertionError("accepted stale or ambiguous embedded view implementation")
    except ValueError as exc:
        assert "text_types.rs" in str(exc) and "make compiler build/rustv2" in str(exc)

# The adapter and SDK both link hash.rs. Only the two browser helpers
# have probes in the fixture. Other hits still belong to the live SDK.
browser_hits = {"core/hash/hash_equal.rv/_browser_equal", "core/hash/hash_equal.rv/_browser_words",
                "stdlib/modules/hash/auth.rv/rv_verify_hmac_sha256"}
hash_hits = browser_hits | {"hash.equal", "core/hash/hash_equal.rv/equal", "crypto.hmac_sha256"}
assert contracts.contract_adapters.direct_hits("stdlib.web_auth", hash_hits) == browser_hits
assert not contracts.contract_adapters.direct_hits("stdlib.web_adapters", hash_hits)

measured = contract_coverage.Measurement(None)
measured.public = {"example.size", "example.identity"}
measured.helpers = {"core/example.rv/defer"}
measured.lantern = {"first": "lantern.first", "last": "lantern.last"}
log = BytesIO(b"RustV trial 7\nRustV measured example.size\nRustV measured example.size\nRustV measured lantern.first\n"
              b"RustV measured core/example.rv/defer\nproblem\nFAILED  test_size\n")
results, detail = contracts.read_results(log, measured)
assert results["test_size"]["trial"] == "7" and results["test_size"]["detail"] == "problem\nFAILED  test_size"
assert results["test_size"]["hits"] == ["core/example.rv/defer", "example.size", "lantern.first"]
assert results["test_size"]["trial_hits"] == results["test_size"]["hits"]
assert "first_inputs" not in results["test_size"]
assert measured.report() == dict(public=2, executed=1, helpers=1, observed=1,
                                 missing=["example.identity"], untouched=[], source_only=[])
assert measured.lantern_report() == dict(public=2, executed=1, missing=["lantern.last"])
measured.source_hits.update(["core/example.rv/defer", "example.identity", "core/extra.rv/f"])
measured.helpers.add("core/extra.rv/f")
assert measured.report()["source_only"] == ["core/extra.rv/f"]
assert measured.report()["executed"] == 1 and measured.report()["observed"] == 2
# A second test reaches the missing function in the same suite but
# never names it. An additional hit in a different suite is also insufficient.
sampled = dict(inputs=1, hits=["other.len", "bytes.len"], trial_hits=["other.len"])
other = dict(inputs=1, hits=["bytes.len"], trial_hits=["bytes.len"])
first = [dict(name="other.len", line=3), dict(name="bytes.len", line=4)]
callers = [dict(calls=["other.len", "bytes.len"], results=dict(first=sampled, indirect=other),
                references=dict(first=first, indirect=[])),
           dict(calls=["other.len"], results=dict(second=other), references=dict(second=first[:1]))]
calls = contracts.trial_calls(callers)
assert calls == dict(total=2, executed=1, missing=["bytes.len"])
callers[1]["calls"].append("bytes.len")
assert contracts.trial_calls(callers) == calls
callers[1]["references"]["second"].append(dict(name="bytes.len", line=7, helper="size"))
assert contracts.trial_calls(callers) == dict(total=2, executed=2, missing=[])
incomplete = dict(coverage=dict(lines=5, hit=4, branches=2, taken=1), lantern=dict(public=1),
                  trial_calls=calls,
                  library=dict(public=2, untouched=["first"]), kernel=dict(public=1, untouched=["second"]),
                  sources=dict(total=3, executed=1, missing=["third"], unassigned=["fourth"],
                               examples_only=["fifth"]))
assert len(contracts.coverage_gaps(incomplete)) == 9
assert "No compiler line or branch measurements during input trials" in contracts.coverage_gaps(incomplete)
assert "No trial hit in a test referencing: bytes.len" in contracts.coverage_gaps(incomplete)
incomplete["trial_calls"] = contracts.trial_calls(callers)
assert "No input trial reached: fifth" in contracts.coverage_gaps(incomplete)
assert len(contracts.coverage_gaps({})) == 6
incomplete["coverage"].update(hit=5, taken=2)
incomplete["sources"].update(executed=3, missing=[], unassigned=[], examples_only=[])
for key in ("library", "kernel"):
    incomplete[key]["untouched"].clear()
# A fixed example reaches the last line and the other branch. Neither
# can substitute for exercising that path with a generated input.
incomplete["coverage"].update(trial_lines=4, trial_taken=1)
assert contracts.coverage_gaps(incomplete) == [
    "Compiler lines during input trials 4/5", "Compiler outcomes during input trials 1/2"]
incomplete["coverage"].update(trial_lines=5)
assert contracts.coverage_gaps(incomplete) == ["Compiler outcomes during input trials 1/2"]
incomplete["coverage"].update(trial_taken=2)
assert not contracts.coverage_gaps(incomplete)
incomplete["missing"] = ["new.export"]
incomplete["lantern"]["missing"] = ["lantern.first"]
incomplete["kernel"]["missing"] = ["kernel.native.load"]
incomplete["library"]["missing"] = ["example.size"]
incomplete["coverage"]["missed"] = ["body"]
assert len(contracts.coverage_gaps(incomplete)) == 5
contracts.BUILD.mkdir(exist_ok=True, parents=True)
with contracts.run_directory() as directory:
    work = Path(directory)
    # Run a generated probe before, inside and after the trial. Repeated
    # draws must not expand the log or hide the second entry after setup.
    probe = contract_coverage.instrument("""
pub fn rv_first() {}
pub fn rv_setup() {}
pub fn rv_final() {}
""", {key: f"demo.{key}" for key in ("first", "setup", "final")})
    program = work / "probe.rs"
    # Compile the same probe sink as the SDK so child output is checked
    # against the actual setup and trial logic.
    hooks = subprocess.check_output(
        [ROOT / "build/rustv-import", "--project", "lower", ROOT / "tests/contracts/runtime_probes.rv"],
        text=True, encoding="utf-8")
    program.write_text("""
extern crate self as rustv_std;
pub mod prelude {
    pub mod contract_probes {
""" + hooks + """
    }
    pub fn mark(message: &str) -> bool { contract_probes::observe(message) }
}
""" + probe + """
fn main() {
    if std::env::args_os().nth(1).is_some() {
        use std::sync::atomic::AtomicU8;
        static SITE: AtomicU8 = AtomicU8::new(0);
        rv_first();
        prelude::contract_probes::site(&SITE, "core/demo.rv:1");
        prelude::mark("RustV trial 7");
        rv_first();
        prelude::contract_probes::site(&SITE, "core/demo.rv:1");
        print!("data");
        eprint!("diagnostic");
        return;
    }
    use std::io::Write;
    use std::sync::atomic::AtomicU8;
    static LOCATION: AtomicU8 = AtomicU8::new(0);
    // The same marker decision controls dispatch in the contract SDK.
    assert!(!prelude::mark("test output"));
    assert!(!prelude::mark("RustV trial 18446744073709551616"));
    assert!(prelude::mark("RustV property test_a"));
    assert!(!prelude::contract_probes::active());
    rv_setup();
    print!("prefix");
    std::io::stdout().flush().unwrap();
    rv_first();
    eprintln!("RustV trial 42");
    assert!(prelude::mark("RustV trial 42"));
    assert!(prelude::contract_probes::active());
    assert!(!prelude::mark("RustV trial invalid"));
    assert!(prelude::contract_probes::active());
    print!("雪");
    std::io::stdout().flush().unwrap();
    for _ in 0..1000 { rv_first(); }
    eprint!("prompt");
    prelude::contract_probes::site(&LOCATION, "core/demo.rv:2");
    assert!(prelude::mark("RustV trials done"));
    assert!(!prelude::contract_probes::active());
    eprintln!("RustV trials done");
    rv_first();
    rv_final();
    eprintln!("ok  test_a");
    eprintln!("ok  test_b");
}
""", encoding="utf-8")
    binary = work / ("probe.exe" if sys.platform == "win32" else "probe")
    subprocess.run(["rustc", "--edition=2021", program, "-o", binary], check=True, timeout=60)
    env = dict(os.environ, RUSTV_TEST_CASE="test_a")
    log = subprocess.run([binary], env=env, capture_output=True, check=True, timeout=30).stderr
    assert log.count(b"RustV measured demo.first") == 2, log
    # Use the same merged stream as invoke(). Unfinished writes must
    # neither hide a first hit nor turn a diagnostic into a hit.
    merged = subprocess.run([binary], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            check=True, timeout=30).stdout
    assert merged.splitlines().count(b"RustV measured demo.first") == 2, merged
    assert b"RustV SDK site 2 core/demo.rv:2" in merged.splitlines(), merged
    timed, _ = contracts.read_results(BytesIO(merged), contract_coverage.Measurement(None))
    assert timed["test_a"]["trial_hits"] == ["demo.first"]
    assert timed["test_a"]["first_inputs"] == ["42"]
    # A large group of first hits must leave the failure message intact.
    output = b"request stopped\n" + b"\nRustV measured demo.first\n" * 4096
    output += b"note RustV measured demo.other\nFAILED  test_late\n"
    late, _ = contracts.read_results(BytesIO(output), contract_coverage.Measurement(None))
    assert late["test_late"]["hits"] == ["demo.first"]
    assert late["test_late"]["detail"] == "request stopped\nnote RustV measured demo.other\nFAILED  test_late"
    child = subprocess.run([binary, ""], env=env, capture_output=True, check=True, timeout=30)
    assert (child.stdout, child.stderr) == (b"data", b"diagnostic"), child
    # A program outside the test harness can still report with arguments.
    del env["RUSTV_TEST_CASE"]
    solo = subprocess.run([binary, ""], env=env, capture_output=True, check=True, timeout=30)
    assert solo.stderr.count(b"RustV measured demo.first") == 2, solo
    for phase in (1, 2):
        assert f"RustV SDK site {phase} core/demo.rv:1".encode() in solo.stderr, solo
    rows, detail = contracts.read_results(BytesIO(log), contract_coverage.Measurement(None))
    assert not detail and rows["test_a"]["inputs"] == 1
    assert rows["test_a"]["hits"] == ["demo.final", "demo.first", "demo.setup"]
    assert rows["test_a"]["trial_hits"] == ["demo.first"] and rows["test_b"]["trial_hits"] == []
    assert rows["test_a"]["first_inputs"] == ["42"] and "first_inputs" not in rows["test_b"]
    # Check source attribution independently of the compiler. The last
    # function has no trailing newline and the path includes two spaces.
    example = work / "two  words.rv"
    example.write_text("fn first() {\n    last();\n}\nfn last() { print(\"ok\"); }", encoding="utf-8")
    functions = contracts.function_spans([example])
    lcov = work / "fixture.info"
    lcov.write_text(f"SF:{example}\nDA:2,1\nDA:4,2\nend_of_record\n", encoding="utf-8")
    trace = []
    log = BytesIO((f"RustV measured example.size\nRustV trial 29\nRustV measured example.size\nRustV trials done\n"
                   f"covered  test_a  {example}  2, 4\nsampled  test_a  {example}  4\nok  test_a\n"
                   f"covered  test_b  {example}  4\nok  test_b\n").encode())
    rows, detail = contracts.read_results(log, measured, trace)
    assert not detail and rows["test_b"]["hits"] == []
    stats = contracts.read_coverage(lcov, functions, trace, rows, True)
    assert stats["hit"] == 2 and not stats["missed"]
    assert rows["test_a"]["hits"] == ["compiler.first", "compiler.last", "example.size"]
    assert rows["test_b"]["hits"] == ["compiler.last"]
    assert rows["test_a"]["trial_hits"] == ["compiler.last", "example.size"]
    assert rows["test_a"]["first_inputs"] == [None, "29"]  # Older driver.
    assert rows["test_b"]["trial_hits"] == []
    # Live line markers are hints only. A line outside the sampled set
    # must not provide a replay or add a hit. Take the first sample in
    # execution order, never by numeric value or sorted function name.
    events = contracts.CoverageTrace()
    log = BytesIO((f"RustV measured example.setup\nRustV source line 4 {example}\n"
                   f"RustV trial {contracts.MAX_INT}\nRustV source line 2 {example}\n"
                   f"RustV source line 4 {example}\nRustV trial 0\nRustV source line 4 {example}\n"
                   f"RustV measured example.size\nRustV trial 8\nRustV measured example.size\n"
                   f"RustV trials done\ncovered  test_a  {example}  2, 4\n"
                   f"sampled  test_a  {example}  4\nok  test_a\n"
                   f"RustV trial 9\nRustV source line 4 {example}\nRustV trials done\n"
                   f"covered  test_b  {example}  4\nsampled  test_b  {example}  4\nok  test_b\n").encode())
    with_inputs, notes = contracts.read_results(log, contract_coverage.Measurement(None), events)
    assert not notes
    contracts.read_coverage(lcov, functions, events, with_inputs, True)
    assert with_inputs["test_a"]["trial_hits"] == ["compiler.last", "example.size"]
    assert with_inputs["test_a"]["first_inputs"] == [str(contracts.MAX_INT), "0"]
    assert with_inputs["test_b"]["first_inputs"] == ["9"]
    # A private helper can be reached in the SDK and in a linked copy.
    # Use the first input in execution order for either ordering.
    events = contracts.CoverageTrace()
    log = BytesIO((f"RustV trial 17\nRustV source line 4 {example}\n"
                   f"RustV trial 3\nRustV measured compiler.last\nRustV trials done\n"
                   f"covered  test_a  {example}  2, 4\nsampled  test_a  {example}  4\nok  test_a\n"
                   f"RustV trial 33\nRustV measured compiler.last\n"
                   f"RustV trial 1\nRustV source line 4 {example}\nRustV trials done\n"
                   f"covered  test_b  {example}  4\nsampled  test_b  {example}  4\nok  test_b\n").encode())
    with_inputs, notes = contracts.read_results(log, contract_coverage.Measurement(None), events)
    assert not notes
    contracts.read_coverage(lcov, functions, events, with_inputs, True)
    assert with_inputs["test_a"]["first_inputs"] == ["17"], with_inputs["test_a"]
    assert with_inputs["test_b"]["first_inputs"] == ["33"], with_inputs["test_b"]
    # Coverage uses both driver paths and canonical LCOV paths. Exercise
    # the same snapshot and companion directory creation as a real run.
    linked_build = work / "linked build"
    target_build = work / "real build"
    target_build.mkdir()
    linked_build.symlink_to(target_build, target_is_directory=True)
    with patch.object(contracts, "BUILD", linked_build), contracts.run_directory() as tmp:
        direct_path = Path(tmp) / example.name
        direct_path.write_bytes(example.read_bytes())
        direct_spans = contracts.function_spans([direct_path])
        info = Path(tmp) / "direct.info"
        info.write_text(f"SF:{direct_path.resolve()}\nDA:2,1\nDA:4,1\nend_of_record\n", encoding="utf-8")
        direct_rows = {"test_a": {}}
        direct_trace = [f"covered  test_a  {direct_path}  2, 4"]
        linked_stats = contracts.read_coverage(info, direct_spans, direct_trace, direct_rows, True)
        assert linked_stats["hit"] == 2 and direct_rows["test_a"]["hits"] == ["compiler.first", "compiler.last"]
    first, trial, last = trace
    for bad in [trace[:-1], trace * 2, [first, last.replace("test_b", "test_c")], [first, last + "-"],
                [first, last + "-18446744073709551615"], [first + ", 4", last],
                [trial, first, last], [first, trial, trial, last], [first, trial + "-5", last],
                [first, trial[:-1] + "3", last], trace + [last.replace("covered", "sampled")]]:
        try:
            contracts.read_coverage(lcov, functions, bad, rows, True)
        except ValueError:
            pass
        else:
            raise AssertionError(f"accepted inconsistent case coverage {bad}")
    # LCOV is authoritative. The driver supplies locations in the order
    # of the missed arms. Retain the block and arm if labels are absent.
    notes = contracts.CoverageTrace()
    notes.extend(trace)
    contracts.read_results(BytesIO((
        f"RustV line coverage\n  {example}  2/3  missed 3\n    2:4  missed if false\n"
        "    4:12  missed match arm 1\n    4:12  missed match arm 2\n").encode()), traces=notes)
    lcov_text = (f"SF:{example}\nDA:2,1\nDA:3,0\nDA:4,2\nBRDA:2,0,0,1\nBRDA:2,0,1,0\n"
              "BRDA:4,1,0,-\nBRDA:4,1,1,-\nend_of_record\n")
    lcov.write_text(lcov_text, encoding="utf-8")
    stats = contracts.read_coverage(lcov, functions, notes, rows, True)
    assert (stats["lines"], stats["hit"], stats["branches"], stats["taken"]) == (3, 2, 4, 1)
    a, b = stats["functions"]
    assert a == dict(name="compiler.first", source="compiler/two  words.rv", start=1,
                     lines=2, hit=1, trial_lines=0, example_lines=[2], branches=2, taken=1, uncovered=[3],
                     unobserved=[dict(line=2, block=0, arm=1, column=4, label="if false")])
    assert b["name"] == "compiler.last" and b["trial_lines"] == b["lines"] == b["hit"] == 1
    assert [site["label"] for site in b["unobserved"]] == ["match arm 1", "match arm 2"]
    assert stats["trial_lines"] == 1 and "trial_taken" not in stats
    assert b["example_lines"] == [] and "example_outcomes" not in b
    # A companion has the original core source name even when only a
    # fragment was linked. Never merge these counts into SDK coverage.
    standalone = contract_coverage.Measurement(None, detailed=True)
    assert standalone.direct_report() is None
    linked = {name: dict(inputs=case.get("inputs", 0), trial_hits=[]) for name, case in rows.items()}
    direct = contracts.read_coverage(lcov, functions, notes, linked, False, detailed=True)
    assert linked["test_a"]["trial_hits"] == ["core/two  words.rv/last"]
    left, right = direct["functions"]
    assert left == dict(a, name="core/two  words.rv/first", source="core/two  words.rv")
    assert right == dict(b, name="core/two  words.rv/last", source="core/two  words.rv")
    standalone.record_direct([right])
    for repeated in [[left, right], [left, left]]:
        try:
            standalone.record_direct(repeated)
        except ValueError:
            pass
        else:
            raise AssertionError("accepted duplicate direct coverage")
    assert standalone.direct_report()["functions"] == [right]
    standalone.record_direct([left])
    assert standalone.direct_report() == direct and not standalone.hits
    assert "functions" not in contracts.read_coverage(lcov, functions, notes, linked, False)
    # The optional trial trailer distinguishes fixed examples from hits
    # inside a property. Only outcomes already taken in LCOV are eligible.
    site = "    2:4  example only if true  0,0"
    counts = "    trial outcomes 0/4"

    def trial_report(*locations):
        log = f"RustV line coverage\n  {example}  2/3  missed 3\n" + "\n".join(locations) + "\n"
        outcome_trace = contracts.CoverageTrace()
        outcome_trace.extend(trace)
        contracts.read_results(BytesIO(log.encode()), traces=outcome_trace)
        return contracts.read_coverage(lcov, functions, outcome_trace, rows, True)

    info = trial_report(site, counts)
    assert info["trial_taken"] == 0
    item = info["functions"][0]
    assert item["trial_taken"] == 0 and item["example_outcomes"] == [
        dict(line=2, column=4, label="if true", block=0, arm=0)]
    assert not info["functions"][1]["example_outcomes"]
    sampled = trial_report("    trial outcomes 1/4")
    assert sampled["trial_taken"] == sampled["functions"][0]["trial_taken"] == 1
    assert not sampled["functions"][0]["example_outcomes"]
    # Do not report totals for a phase that an older driver omitted.
    legacy = dict(left, name="core/two  words.rv/old", hit=0, uncovered=[2, 3])
    del legacy["trial_lines"], legacy["example_lines"]
    standalone.record_direct([legacy])
    combined = standalone.direct_report()
    assert combined["missed"] == [legacy["name"]] and "trial_lines" not in combined
    assert all("example_lines" not in row for row in combined["functions"])
    assert left["example_lines"] == [2]
    for inconsistent in [(counts,), (site,), (site, site, counts), (site, counts, counts),
                         (site, "    trial outcomes 1/4"), (site, "    trial outcomes 0/5"),
                         (site.replace("0,0", "0,1"), counts), (site.replace("2:4", "3:4"), counts),
                         (site.replace(":4", ":0"), counts), (site.replace("if true", "bad"), counts)]:
        try:
            trial_report(*inconsistent)
        except ValueError:
            pass
        else:
            raise AssertionError(f"accepted inconsistent trial outcomes {inconsistent}")
    # A test file and a direct source can share a filename and line
    # numbers. Keep each resolved path's labels in its own LCOV order.
    same_leaf = work / "harness" / example.name
    other_log = [f"  {same_leaf}  2/3".encode(), b"    2:9  missed if true",
                 b"    4:2  missed match arm 3", b"    4:2  missed match arm 4"]
    notes.locations(other_log)
    distinct = contracts.read_coverage(lcov, functions, notes, rows, True)
    assert distinct["functions"] == stats["functions"]
    # Matching filenames alone are never sufficient to label a branch.
    foreign = contracts.CoverageTrace()
    foreign.extend(trace)
    foreign.locations(other_log)
    unlabeled = contracts.read_coverage(lcov, functions, foreign, rows, True)
    assert unlabeled["functions"][0]["unobserved"] == [dict(line=2, block=0, arm=1)]
    notes.misses[example.resolve()].pop()
    stale = contracts.read_coverage(lcov, functions, notes, rows, True)
    assert stale["functions"][0]["unobserved"] == [dict(line=2, block=0, arm=1)]
    notes.locations([f"  {example.parent}/./{example.name}  2/3".encode()])
    assert notes.misses[example.resolve()] is None
    for extra in ["DA:3,0", "BRDA:4,1,0,1", "BRDA:2,0,bad,-", "BRDA:50,7,0,0", "DA:5,0"]:
        lcov.write_text(lcov_text.replace("end_of_record", extra + "\nend_of_record"), encoding="utf-8")
        try:
            contracts.read_coverage(lcov, functions, notes, rows, True)
        except ValueError:
            pass
        else:
            raise AssertionError(f"accepted inconsistent LCOV data {extra}")
    # Unlike a workspace build, the probe SDK selects specific packages.
    # The standalone URL adapter provides the host's liburl artifact.
    probe = work / "measured"
    probe.mkdir()
    with patch.object(contract_coverage, "CACHE", work), \
            patch.object(contract_coverage.prepare_aws_lc, "prepare", return_value=(work, [])), \
            patch.object(contract_coverage.prepare_libgit2, "prepare", return_value=(work, [])), \
            patch.object(subprocess, "check_output", side_effect=subprocess.CalledProcessError(1, ["cargo"])) as cargo:
        try:
            contract_coverage.compile_sdk(probe, 2)
        except subprocess.CalledProcessError:
            pass
        else:
            raise AssertionError("ignored failed probe build")
    command = cargo.call_args.args[0]
    selected = {command[i+1] for i, arg in enumerate(command) if arg == "-p"}
    enabled = {feature for i, arg in enumerate(command) if arg == "--features"
               for feature in command[i+1].split(",")}
    assert "rustv_host_url" in selected and "rustv_host_url/std" in enabled

    # Simulate two measured runs sharing a Cargo target directory. An
    # in-place rewrite and a replacement must both leave the first SDK usable.
    lib, plugin = work / "libdependency.rlib", work / "libplugin.so"
    deps = work / "stdlib-deps"
    url = work / "liburl.rlib"
    url.write_bytes(b"host URL")
    named = "liburl-" + hashlib.sha256(url.read_bytes()).hexdigest()[:16] + ".rlib"
    lib.write_bytes(b"first")
    plugin.write_bytes(b"original")
    events = "\n".join(map(json.dumps, [
        dict(reason="compiler-artifact", target=dict(name="dependency"),
             filenames=[str(lib), str(plugin), "ignored.rmeta"]),
        dict(reason="compiler-artifact", target=dict(name="rustv_std"), filenames=["direct.rlib"]),
        dict(reason="compiler-artifact", target=dict(name="url"), features=["std"], filenames=[str(url)]),
        dict(reason="build-finished", success=True),
    ]))
    manifest = contract_coverage.copy_dependencies(events, deps, ["rustv_std"])
    assert manifest == f"records direct\nurl {named}\n"
    url.write_bytes(b"next host")
    assert (deps / named).read_bytes() == b"host URL"
    lib.write_bytes(b"second")
    plugin.unlink()
    assert (deps / lib.name).read_bytes() == b"first"
    assert (deps / plugin.name).read_bytes() == b"original"
    assert len(list(deps.iterdir())) == 3
    # Do not rely on the developer's checkout for test.fixture or Git.
    sandbox = work / "isolated batch"
    contracts.assertion_fixtures(sandbox)
    fixtures = sandbox / "tests/fixtures"
    assert (fixtures / "samples/1.txt").read_bytes() == "λ\0z\n".encode("utf-8")
    assert (fixtures / "samples/binary").read_bytes() == bytes(range(256))
    if os.name == "posix":
        link = fixtures / "outside"
        assert link.is_symlink() and link.resolve() == (sandbox / "outside.txt").resolve()
    assert "git_history" in contracts.COMPANIONS["stdlib.git"]
    for module in contracts.FRAGMENTS:
        src = contracts.core_source(module).read_text(encoding="utf-8").splitlines()
        excerpt = contracts.companion(module, work).read_text(encoding="utf-8").splitlines()
        assert len(src) == len(excerpt) and any(excerpt)
        assert all(not line or line == src[i] for i, line in enumerate(excerpt))
        assert all(not line.startswith("host fn ") for line in excerpt)
        if module == "storage":
            # Snapshot readers compile without namespace locks or versioned saves.
            names = {line[3:].split("(", 1)[0] for line in excerpt if line.startswith("fn ")}
            assert {"_restore", "_backup", "_save_file"} <= names
            assert not names.intersection({"backup", "pack_versioned", "backup_versioned"})
        if module in ("websocket_upgrade", "websocket_frame"):
            assert all("native." not in line and line != "use native;" for line in excerpt)
            target = "fn header(" if module == "websocket_frame" else "fn request("
            assert any(line.startswith(target) for line in excerpt)
    for table in ("url_idna.bin", "url_mappings.bin"):
        assert (work / table).read_bytes() == (ROOT / "core/url" / table).read_bytes()
    for module, fixture in contracts.HOST_MODULES.items():
        original = contracts.core_source(module).read_text(encoding="utf-8")
        adapted = contracts.companion(module, work).read_text(encoding="utf-8")
        lines = adapted.replace("use local host;", "use host;").splitlines()
        assert adapted != original and len(lines) == len(original.splitlines())
        for expected, actual in zip(original.splitlines(), lines):
            if expected.startswith("host fn "):
                assert expected.endswith(";") and not actual
            else:
                assert actual == expected
        assert (ROOT / "tests/contracts" / fixture).is_file()
    dest = work / "report.json"
    command = [sys.executable, contracts.__file__, "--list", "--report", dest]
    # A full export reads every source and suite. Give each full scan the
    # replay budget on busy builders. Simple rejections still get 30 s.
    saved = subprocess.run(command, capture_output=True, timeout=120, check=True)
    recorded = dest.read_text(encoding="utf-8")
    data = json.loads(recorded)
    assert recorded == json.dumps(data, separators=(",", ":")) + "\n"
    assert data["version"] == (ROOT / "VERSION").read_text().strip()
    # The checkout may gain tests during this script. Compare the two
    # outputs of each invocation against the same source inventory.
    assert data["started"].endswith("+00:00") and data["suites"]
    header, platform, mobile, *lines = saved.stdout.decode().splitlines()
    assert "Separate Android JNI kit" in mobile and "verification pending" in mobile
    assert data["android_http"]["client"] and not data["android_http"].get("proof")
    assert "compiler functions" in header
    assert "check separately with make check-service-clients" in header
    assert "check separately with make check-compute-coverage" in header
    assert "check separately with make check-winldap-coverage" in header
    assert "check separately with make check-windows-coverage" in header
    assert data["service_clients"]["bodies"] and "proof" not in data["service_clients"]
    assert data["compute"]["bodies"] and "proof" not in data["compute"]
    assert data["winldap"]["bodies"] and "proof" not in data["winldap"]
    assert data["windows_native"]["bodies"] and "proof" not in data["windows_native"]
    assert "Separate Win64 kit" in platform and "verification pending" in platform
    assert data["winhttp"]["client"] and data["winhttp"]["support"] and not data["winhttp"].get("proof")
    assert [line.split() for line in lines] == [
        [s["name"], str(len(s["cases"])), "tests,", str(len(s["calls"])), "direct", "calls"]
        for s in data["suites"]]
    second = work / "catalog.json"
    exported = subprocess.run([*command[:-1], second, "--json"], capture_output=True, timeout=120, check=True)
    assert json.loads(second.read_bytes()) == json.loads(exported.stdout)
    for existing in (dest, work / "link"):
        if existing != dest:
            existing.symlink_to(dest)
        refused = subprocess.run(command[:-1] + [existing], capture_output=True, timeout=30)
        assert refused.returncode == 2 and b"new file" in refused.stderr, refused
        assert json.loads(dest.read_text(encoding="utf-8")) == data
    # A replay from a running preview must use a fresh on-disk namespace.
    # If the runner inherited its caller's preferences it could write to
    # the preview's directory or quietly exercise only in-memory storage.
    inherited = work / "caller saves"
    inherited.mkdir()
    settings = {key: str(inherited) for key in (
        "RUSTV_STORAGE_DIR", "RUSTV_CONTRACT_STORAGE", "RUSTV_LANTERN_PREVIEW_FILE",
        "RUSTV_LANTERN_RECORD", "RUSTV_LANTERN_REPLAY")}
    storage, session = contracts.select(report["suites"], ["stdlib.storage", "stdlib.storage_session"])
    assert set(session["calls"]) == set(storage["calls"])
    separate = list(contracts.batches([storage, session], "stdlib"))
    assert separate == [[storage], [session]]
    replay = Namespace(stage=1, seed=0, cases=1, replay=contracts.MAX_INT, timeout=120)
    with patch.dict(os.environ, settings):
        for batch in separate:
            contracts.run_batch(batch, replay)
            assert batch[0]["passed"], batch
        assert all(os.environ.get(key) == value for key, value in settings.items())
    assert storage["results"]["test_storage_contract"]["inputs"] == 1
    assert session["results"]["test_storage_envelopes"]["inputs"] == 1
    assert not any(inherited.iterdir())

    # Keep synthetic names and undecodable values in the environment
    # suite's child even if the caller has keys with the same names.
    variables, = contracts.select(report["suites"], ["stdlib.env"])
    other, = contracts.select(report["suites"], ["stdlib.error"])
    defaults, = contracts.select(report["suites"], ["stdlib.env_default"])
    assert list(contracts.batches([variables, defaults, other], "stdlib")) == [[variables], [defaults], [other]]
    settings = {f"RUSTV_CONTRACT_{key}": "inherited" for key in
                ("ABSENT", "BLANK", "VALUE", "NATIVE_0", "NATIVE_1", "NATIVE_2")}
    settings["TMPDIR"] = str(work)
    with patch.dict(os.environ, settings):
        contracts.run_batch([defaults], replay)
        assert defaults["passed"], defaults
        assert defaults["results"]["test_temp_default"]["inputs"] == 1
        contracts.run_batch([variables], replay)
        assert variables["passed"], variables
        assert variables["results"]["test_env_value_boundaries"]["inputs"] == 1
        assert all(os.environ.get(key) == value for key, value in settings.items())

    # Timed test processes must leave the caller's Make jobserver alone.
    job = work / "jobserver.rv"
    job.write_text('''use std env;
fn test_jobserver() -> bool {
    is_none(env.get("MAKEFLAGS")) && is_none(env.get("MFLAGS")) &&
        is_none(env.get("CARGO_MAKEFLAGS")) && env.get("RUSTV_TRIAL_TRACE") == some("1")
}
''', encoding="utf-8")
    flags = dict(MAKEFLAGS="-j2 --jobserver-auth=fifo:unused", MFLAGS="--jobserver-fds=9998,9999",
                 CARGO_MAKEFLAGS="--jobserver-auth=9998,9999")
    probe = dict(name="language.jobserver", source=job, cases=["test_jobserver"])
    with patch.dict(os.environ, flags):
        assert contract_coverage.worker_environment(flags) == {"MAKEFLAGS": flags["MAKEFLAGS"]}
        contracts.run_batch([probe], replay)
        assert probe["passed"], probe
        assert all(os.environ.get(key) == value for key, value in flags.items())

    source = work / "probe.rv"
    source.write_text('''use std test;
fn test_first() -> result<unit> {
    trials(|n| {
        test.expect(n != MAX_INT, "maximum input");
        ok(())
    })
}
fn test_second() -> result<unit> {
    trials(|n| if n == MAX_INT { err("returned reason") } else { ok(()) })
}
fn test_third() -> bool { true }
''', encoding="utf-8")
    suite = dict(name="language.probe", source=source, cases=["test_first", "test_second", "test_third"])
    options = Namespace(stage=1, seed=0, cases=1, replay=None, timeout=90)
    prefix = "python3 tools/contracts.py language.probe --stage 1 --seed 0 --timeout 90"
    for measured_run in (True, False):
        command = contracts.replay_command("language.probe", options, contracts.MAX_INT, measured_run)
        mode = " --measure-stdlib" if measured_run else ""
        assert command == f"{prefix}{mode} --replay 18446744073709551615"
    for replay in [None, contracts.MAX_INT, 7]:
        options.replay = replay
        contracts.run_batch([suite], options)
        assert not suite["error"] and suite["passed"] == (replay == 7), suite
        row = suite["results"]
        assert row["test_third"]["passed"]
        assert row["test_third"]["inputs"] == 0
        assert row["test_first"]["inputs"] == (22 if replay is None else 1)
        if replay != 7:
            assert "maximum input" in row["test_first"]["detail"], row
            assert "returned reason" in row["test_second"]["detail"], row
            assert row["test_first"]["trial"] == row["test_second"]["trial"] == str(contracts.MAX_INT)
    # Neither generated window includes the fixed MAX_INT input. The final
    # valid index for seed zero must still run its single draw (zero).
    options.replay = None
    for first, count in [(0, 3), (contracts.MAX_INT, 1)]:
        options.from_draw, options.cases = first, count
        contracts.run_batch([suite], options)
        assert suite["passed"] and suite["results"]["test_first"]["inputs"] == count, suite
    options.from_draw = None
    for first in (0, contracts.MAX_INT - 2):
        options.from_input, options.cases = first, 3
        contracts.run_batch([suite], options)
        assert suite["passed"] == (first == 0), suite
        for name in ("test_first", "test_second"):
            row = suite["results"][name]
            assert row["inputs"] == 3, row
            if first:
                assert row["trial"] == str(contracts.MAX_INT), row
    options.from_input = None
    options.cases = 1
    # No replay input should be offered for an independent error after
    # the property has already finished, including a single-input replay.
    source.write_text('''fn test_later() -> result<unit> {
    let values = trial_inputs()?;
    trial_group(values[..1], |n| ok(()))?;
    if list_len(values) > 1 { trial_group(values[1..], |n| ok(()))?; }
    err("after inputs")
}
''', encoding="utf-8")
    suite["cases"] = ["test_later"]
    for replay in (None, 99):
        options.replay = replay
        contracts.run_batch([suite], options)
        later = suite["results"]["test_later"]
        assert not later["passed"] and later["trial"] is None
        assert "after inputs" in later["detail"] and later["inputs"] == (23 if replay is None else 1)
    # Check the runner against actual passing programs with incomplete
    # input traces. A property behind a false condition cannot silently
    # become a fixed example.
    source.write_text('''fn test_missing() -> result<unit> {
    if false { return trials(|n| ok(())); }
    ok(())
}
fn test_early() -> result<unit> { trial_group([0], |n| ok(())) }
fn test_wrong() -> result<unit> {
    let mut values = trial_inputs()?;
    values[0] = 8;
    trial_group(values, |n| ok(()))
}
fn test_full() -> result<unit> { trials(|n| ok(())) }
fn test_fixed() -> bool { "trials(" != "" }
''', encoding="utf-8")
    src = contracts.NON_CODE.sub('""', source.read_text(encoding="utf-8"))
    suite["cases"] = contracts.CASE.findall(src)
    suite["properties"] = list(contracts.property_cases(src))
    assert suite["properties"] == suite["cases"][:-1]
    for replay in (None, 0, contracts.MAX_INT):
        args = Namespace(stage=1, seed=contracts.MAX_INT, cases=2, replay=replay, timeout=90,
                         json=True, strict=False, require_all=False)
        assert not contracts.execute(dict(suites=[suite]), args, None)
        rows = suite["results"]
        assert "No input trials" in rows["test_missing"]["detail"]
        assert rows["test_early"]["passed"] == (replay == 0)
        assert "Input 1" in rows["test_wrong"]["detail"]
        assert rows["test_full"]["passed"] and rows["test_full"]["inputs"] == (24 if replay is None else 1)
        assert rows["test_fixed"]["passed"] and not rows["test_fixed"]["inputs"]

    # New cases arriving between discovery and execution only affect
    # the next snapshot. Exercise the drift diagnostics separately.
    first = work / "first"
    frozen = work / "frozen"
    contracts.snapshot(first)
    suite["source"] = "tests/contracts/language/probe.rv"
    source = first / suite["source"]
    source.write_text("fn test_original() -> bool { true }", encoding="utf-8")
    contracts.snapshot(frozen, first)
    rules = sorted(path.relative_to(ROOT) for path in (ROOT / "mk").rglob("*.mk"))
    assert Path("mk/library.mk") in rules
    for path in rules:
        assert (frozen / path).read_bytes() == (ROOT / path).read_bytes()
    generator = [Path("bootstrap/native_builder.rs"),
                 Path("bootstrap/native_build.rs"), Path("tools/sqlite_build.rv"), Path("tools/native_archive.rv"),
                 Path("stdlib/sqlite_driver/sqlite3.c.xz"),
                 Path("tools/git_build.rv"),
                 Path("tools/record_build.rv"),
                 Path("tools/aws_lc_build.rv"), Path("stdlib/aws_lc_driver/aws-lc.tar.xz"),
                 Path("stdlib/aws_lc_driver/configuration.txt"),
                 *(p.relative_to(ROOT) for p in contract_coverage.prepare_libgit2.inputs(ROOT)),
                 *(p.relative_to(ROOT) for p in sorted((ROOT / "tools/native").glob("*.rv")))]
    assert Path("tools/native/lower.rv") in generator
    for path in generator:
        assert (frozen / path).read_bytes() == (ROOT / path).read_bytes()
    # Run the SDL generation prerequisite from the second copy. Neither
    # the working tree nor the optional RustV-SDL submodule is available.
    assert not (frozen / "stdlib/rustv-sdl").exists()
    subprocess.run([sys.executable, "-B", "tools/rustv_sdl.py"], cwd=frozen,
                   check=True, stdout=subprocess.PIPE, timeout=30)
    baseline = contracts.catalog(frozen)
    identity = baseline["source_id"]
    # Keep the aggregate identifier stable for comparisons with older reports.
    expected = hashlib.sha256()
    fingerprints = {}
    for path in sorted(contracts.snapshot_files(frozen)):
        name = path.relative_to(frozen).as_posix()
        content = hashlib.sha256(path.read_bytes()).digest()
        expected.update(name.encode("utf-8") + b"\0" + content)
        fingerprints[name] = content.hex()
    assert identity == expected.hexdigest() and baseline["file_ids"] == fingerprints
    assert contracts.source_id(first) == identity
    (first / "build.log").write_text("outside the source set", encoding="utf-8")
    assert contracts.source_id(first) == identity
    # A recursive checkout and a source archive must measure the same
    # RustV bodies. Submodule examples must not alter the fingerprint.
    for repo in ("lantern", "rustv-sdl"):
        example = first / "stdlib" / repo / "examples/demo.rv"
        example.parent.mkdir(parents=True)
        example.write_text("fn external_example() -> int { 2 }", encoding="utf-8")
        assert example not in set(contracts.source_files(first))
    assert contracts.source_id(first) == identity
    # Check content, including the local bindings and compiled SDL code.
    for relative in ("core/bytes/bytes.rv", "core/unicode/unicode_forms.bin", "core/url/url_idna.bin", "core/url/url_mappings.bin",
                     "core/lantern/lantern_grid.rv", "stdlib/sdl/src/unicode.rv",
                     "stdlib/modules/bindings.list",
                     "tests/contracts/kernel_host.rv",
                     *(path.as_posix() for path in generator), suite["source"]):
        file = first / relative
        original = file.read_bytes()
        file.write_bytes(original + b"\n")
        revision = contracts.source_manifest(first)
        assert revision["source_id"] != identity
        assert revision["file_ids"].keys() == fingerprints.keys()
        assert {key for key in fingerprints if fingerprints[key] != revision["file_ids"][key]} == {relative}
        file.write_bytes(original)
    renamed = source.rename(source.with_name("renamed.rv"))
    moved = contracts.source_manifest(first)
    assert moved["source_id"] != identity and suite["source"] not in moved["file_ids"]
    assert moved["file_ids"][renamed.relative_to(first).as_posix()] == fingerprints[suite["source"]]
    renamed.rename(source)
    assert contracts.source_id(first) == identity
    # Discovery and instrumentation must agree about declarations even
    # when the copied SDK and the live checkout have different exports.
    with (first / "core/bytes/bytes.rv").open("a", encoding="utf-8") as output:
        output.write("\nfn new_export() -> int { 1 }\n")
    changed = contracts.catalog(first)
    assert changed["stdlib"] == baseline["stdlib"] + 1 and "bytes.new_export" in changed["missing"]
    assert "bytes.new_export" in contract_coverage.Measurement(None, first).public
    assert "bytes.new_export" not in contract_coverage.Measurement(None, frozen).public
    assert contracts.catalog(frozen) == baseline and changed["source_id"] != identity
    # A body-only edit has unchanged probe names. The SDK under test
    # must come from this copy even if the normal build is older.
    path = first / "core/bytes/bytes.rv"
    code = path.read_text(encoding="utf-8")
    path.write_text(code.replace("    length(value)\n}", "    424242\n}", 1), encoding="utf-8")
    output = first / "build/bytes.rs"
    codecs = [first / "build" / name for name in contract_coverage.CODEC_MODULES]
    streams = [first / "build" / name for name in ("io_read.rs", "io_write.rs")]
    blocks = first / "build/block_io.rs"
    queues = [first / "build" / name for name in ("ready_tasks.rs", "timer_queue.rs")]
    host = first / "build/tokio.rs"
    sites = contract_sites.SdkCoverage({"core/bytes/bytes.rv", "core/initrd/cpio.rv", *outputs[blocks.name],
                                        *(source for path in queues for source in outputs[path.name])})
    wrappers = [first / "build" / name for name in contract_coverage.CODEC_ADAPTERS]
    sink = first / "tests/contracts/runtime_probes.rv"
    original = sink.read_text(encoding="utf-8")
    sink.write_text(original.replace("RustV trials done", "RustV snapshot done"), encoding="utf-8")
    recorder = first / "build/runtime_contract_probes.rs"
    adapter = first / "tools/native_archive.rv"
    marker = "snapshot SQLite adapter"
    adapter.write_text(adapter.read_text().replace("unsupported MSVC target", marker))
    sqlite = first / "build/native_archive.rs"
    contract_coverage.emit_modules(first, [output, *streams, *codecs, *wrappers, blocks, recorder, sqlite,
                                           host, *queues],
                                   sites, native=True)
    assert marker in sqlite.read_text() and "contract_probes::" not in sqlite.read_text()
    assert marker not in (frozen / "tools/native_archive.rv").read_text()
    adapter.write_bytes((frozen / "tools/native_archive.rv").read_bytes())
    assert (first / "build/native_builder.rs").is_file()
    assert (first / "build/rustv-native").is_file()
    assert "RustV snapshot done" in recorder.read_text(encoding="utf-8")
    assert "RustV snapshot done" not in (frozen / "tests/contracts/runtime_probes.rv").read_text()
    sink.write_text(original, encoding="utf-8")
    # Only the runtime can call its own probe sink. Build the independent
    # copies from the same frozen sources, even under an inherited site list.
    with patch.dict(os.environ, RUSTV_CONTRACT_SDK=" ".join(sorted(sites.files))):
        contract_coverage.isolate_task_host(first, host)
    for queue in queues:
        private = queue.with_name("standalone_" + queue.name)
        assert '"/' + private.name + '"' in host.read_text()
        assert '"/' + queue.name + '"' not in host.read_text()
        assert "contract_probes::" not in private.read_text()
        assert "contract_probes::site" in queue.read_text()
    for sdk_output in [output, *streams]:
        assert "contract_probes::site" in sdk_output.read_text(encoding="utf-8"), sdk_output.name
    for package_output in [*codecs, *wrappers, blocks]:
        assert "contract_probes::" not in package_output.read_text(encoding="utf-8"), package_output.name
    # Compile the actual package without linking rustv_std. A leaked
    # probe would introduce a dependency on the SDK that uses the codec.
    for codec in ("snap", "zstd"):
        subprocess.run(["rustc", "--edition=2021", "--crate-type=lib", "--emit=metadata",
                        "-Funsafe-code", "--crate-name", codec, ROOT / "bootstrap/native_library.rs",
                        "-o", first / f"lib{codec}.rmeta"],
                       env=dict(os.environ, RUSTV_CORE_DIR=str(first / "build"), CARGO_PKG_NAME=codec),
                       check=True, timeout=60)
    body = output.read_text(encoding="utf-8").split("pub fn rv_len(", 1)[1].split("\n}", 1)[0]
    assert "424242" in body
    assert "424242" not in (frozen / "core/bytes/bytes.rv").read_text(encoding="utf-8")
    for entry in ("tests/contracts/kernel_host.rv", "core/native/native_fields.rv", "core/random/random_draw.rv",
                  "tests/contracts/kernel/boot.rv", "core/lantern/light_pass.rv", "core/lantern/lantern_grid.rv",
                  "core/lantern/texture_pixel.rv", "tests/contracts/lantern/routes.rv"):
        assert (frozen / entry).read_bytes() == (ROOT / entry).read_bytes()
    assert contract_kernels.functions(frozen) == contract_kernels.functions(ROOT)
    runtime = frozen / "core/native/native_core.rv"
    assert runtime.is_file() and runtime not in contract_kernels.native_sources(frozen)
    assert runtime in set(contracts.source_files(frozen))
    native = (ROOT / "bootstrap/synchronous.rs").read_text(encoding="utf-8")
    # Scope the inventory to the Rust function, independent of local
    # variable names or whether compiled items need a mutable binding.
    native, end, _ = native.split("fn native_algorithms(", 1)[1].partition("\n}")
    assert end, "missing end of native_algorithms"
    paths = re.findall(r'Path::new\("(core/[^"]+\.rv)"\)', native)
    embedded = re.findall(r'include_str!\("\.\./(core/[^"]+\.rv)"\)', native)
    assert paths == embedded and len(paths) == len(set(paths))
    assert set(contract_kernels.native_sources(frozen)) == {frozen / p for p in paths}
    # The slice prelude also embeds codec helpers. Keep their hit counters
    # separate from the SDK, without expanding the public native API.
    kernels = contract_kernels.functions(frozen)
    assert kernels["native.png_encode"] and kernels["native.photo_decode"]
    assert not kernels["native.deflate"] and not kernels["native.inflate"]
    assert contract_kernels.origins(frozen)["kernel.native.deflate"] == "core/compression/deflate.rv/deflate"
    assert kernels["deflate"] and kernels["inflate"]
    origins = contract_kernels.origins(frozen)
    for name in ("deflate", "inflate", "_symbol", "_stored"):
        assert origins["kernel." + name] == origins["kernel.native." + name]
    assert contract_coverage.lantern_functions(frozen) == contract_coverage.lantern_functions(ROOT)
    # Detect new files outside the build lists. A shared definition has
    # two independent entry probes but contributes just one source body.
    extra = first / "stdlib/new/module.rv"
    extra.parent.mkdir(parents=True)
    extra.write_text('''// fn commented() {}
host fn outside(int n) -> int;
fn future() -> text { "fn literal() {}" }
trait Writer {
    fn write(self) -> Self;
    fn flush(self) -> Self { self }
}
impl<T: Writer> Writer for Buffer<T> {
    fn write(self) -> Self { self }
    fn flush(self) -> Self { self }
}
''', encoding="utf-8")
    assert list(contract_coverage.definitions(extra)) == ["future", *methods]
    extra_copy = work / "new"
    (first / "stdlib/compute/extra.rv").write_text("fn future() {}", encoding="utf-8")
    (first / "stdlib/service_clients/extra.rv").write_text("fn future() {}", encoding="utf-8")
    (first / "stdlib/windows/extra.rv").write_text("fn future() {}", encoding="utf-8")
    (first / "stdlib/windows/directory/extra.rv").write_text("fn unregistered() {}", encoding="utf-8")
    (first / "stdlib/android/extra.rv").write_text("fn future() {}", encoding="utf-8")
    contracts.snapshot(extra_copy, first)
    assert contract_winhttp.catalog(extra_copy, android=True) == android
    assert contract_winhttp.catalog(extra_copy) == kit
    assert contract_services.catalog(extra_copy) == services
    assert contract_compute.catalog(extra_copy) == compute
    assert contract_winldap.catalog(extra_copy) == ldap_kit
    assert contract_windows.catalog(extra_copy) == report["windows_native"]
    for name in ("tests/windows/resources.rc", "tests/windows/env.rv", "mk/windows.mk"):
        fixture = extra_copy / name
        original = fixture.read_bytes()
        fixture.write_bytes(original + b"\n")
        assert contract_windows.catalog(extra_copy)["source_id"] != report["windows_native"]["source_id"]
        fixture.write_bytes(original)
    check_source = extra_copy / "stdlib/windows/directory/checks.rv"
    calls = check_source.read_bytes()
    check_source.write_bytes(calls + b"\n")
    assert contract_winldap.catalog(extra_copy)["source_id"] != ldap_kit["source_id"]
    check_source.write_bytes(calls)
    for path in ("tests/programs/compute/chains.rv", "tests/programs/compute/graphs.rv",
                 "examples/ai/compute_graph.rv", "examples/ai/compute_loupe.rv",
                 "examples/ai/loupe.safetensors"):
        fixture = extra_copy / path
        original = fixture.read_bytes()
        fixture.write_bytes(original + b"\n")
        assert contract_compute.catalog(extra_copy)["source_id"] != compute["source_id"]
        fixture.write_bytes(original)
    (extra_copy / "stdlib/compute/kernels/compute.comp").write_text("// edited", encoding="utf-8")
    assert contract_compute.catalog(extra_copy)["source_id"] != compute["source_id"]
    (extra_copy / "tests/sdk/service_clients.py").write_text("# edited", encoding="utf-8")
    assert contract_services.catalog(extra_copy)["source_id"] != services["source_id"]
    (extra_copy / "stdlib/platform_http/README.md").write_text("different", encoding="utf-8")
    assert contract_winhttp.fingerprint(extra_copy) != kit["source_id"]
    relative = "stdlib/new/module.rv/"
    note = "core/music/notes.rv/note_number"
    paths = "core/glob/glob.rv/paths"
    measured.origins = {note: note, "glob.paths": paths}
    measured.direct[paths] = {}
    sources = contracts.source_coverage(extra_copy,
        [dict(results=dict(a=dict(hits=[note, "kernel.note_frequency"], inputs=0),
                           b=dict(hits=["kernel.note_number", "kernel.note_frequency"], inputs=1,
                                  trial_hits=["kernel.note_number"])))], measured)
    assert sources["executed"] == 2 and note in sources["shared"]
    # Standalone provider files have their own probes. Registering a
    # probe must never count as executing the provider.
    for suite in ("stdlib.git_system", "stdlib.sqlite_system", "stdlib.aws_lc", "stdlib.byte_input",
                  "stdlib.tls_sessions",
                  "stdlib.certificate_checks",
                  "stdlib.tls_provider",
                  "stdlib.pki_types", "stdlib.secret_memory", "stdlib.tls_compare",
                  "stdlib.once_value", "stdlib.integer_text", "stdlib.byte_matches",
                  "stdlib.float_text", "stdlib.json_host", "stdlib.identifier", "stdlib.async_bytes",
                  "stdlib.shared_runtime",
                  "stdlib.async_macros", "stdlib.record_macros", "stdlib.record_traits", "stdlib.pin_projections",
                  "stdlib.platform_verifier", "stdlib.service_providers"):
        for provider in contracts.contract_adapters.SOURCES[suite].values():
            bodies = {f"{provider}/{name}" for name in contract_coverage.definitions(extra_copy / provider)}
            if provider in ("stdlib/pki_types/lib.rv", "stdlib/record_traits/lib.rv",
                             "stdlib/shared_runtime/lib.rv", "stdlib/shared_runtime/shared_select.rv",
                             "stdlib/json_host/json_host_macros.rv"):
                # These files contain only module declarations or macro rules.
                assert not bodies
                continue
            assert bodies and bodies <= set(sources["missing"])
    recipe = {"core/database/sqlite_build.rv/" + name for name in (
        "_sqlite_engine_defines", "_sqlite_engine_options", "_sqlite_engine_outputs")}
    recipe.add("core/system/native_tools.rv/_native_tool_keys")
    assert recipe <= set(sources["missing"])
    trials = [dict(results=dict(build=dict(hits=sorted(recipe), inputs=1, trial_hits=sorted(recipe))))]
    attributed = contracts.source_coverage(extra_copy, trials, measured)
    assert attributed["trial_executed"] == len(recipe)
    assert recipe.isdisjoint(attributed["missing"])
    assert "stdlib/windows/extra.rv/future" in sources["unassigned"]
    assert "stdlib/windows/directory/extra.rv/unregistered" in sources["unassigned"]
    assert not set(ldap_kit["bodies"]).intersection(sources["unassigned"])
    assert "stdlib/android/extra.rv/future" in sources["unassigned"]
    assert "stdlib/service_clients/extra.rv/future" in sources["unassigned"]
    assert "stdlib/compute/extra.rv/future" in sources["unassigned"]
    assert not set(services["bodies"]).intersection(sources["unassigned"])
    assert not set(jvm["hits"]).intersection(sources["unassigned"])
    assert not set(proof["hits"]).intersection(sources["unassigned"])
    assert sources["targets"][note] == [note, "kernel.note_number"]
    assert sources["targets"]["core/music/notes.rv/note_frequency"] == ["kernel.note_frequency"]
    assert paths in sources["shared"] and paths in sources["missing"]
    assert sources["targets"][paths] == [paths, "glob.paths"]
    assert not sources["targets"].keys() & set(sources["unassigned"])
    del measured.direct[paths]
    # The basic measurement has hits but no detailed direct coverage.
    partial = contracts.source_coverage(extra_copy,
        [dict(results=dict(sample=dict(hits=[paths], inputs=1, trial_hits=[paths])))], measured)
    assert partial["targets"][paths] == [paths, "glob.paths"]
    assert partial["executed"] == partial["trial_executed"] == 1
    assert paths not in partial["missing"]
    assert sources["examples_only"] == ["core/music/notes.rv/note_frequency"]
    assert {relative + name for name in ["future", *methods]} <= set(sources["unassigned"])
    assert sources["total"] == 2 + len(sources["missing"]) + len(sources["unassigned"])
    assert not (frozen / "stdlib/new/module.rv").exists()
    measured.origins["unknown"] = "core/removed.rv/body"
    try:
        contracts.source_coverage(frozen, [], measured)
    except ValueError as error:
        assert "removed.rv/body" in str(error)
    else:
        raise AssertionError("accepted a probe with no source body")
    (first / "core/lantern/lantern_probe.rv").write_text("fn unreached() {}", encoding="utf-8")
    assert "lantern.unreached" in contracts.catalog(first)["missing"]
    assert "unreached" not in contract_coverage.lantern_functions(frozen)
    # A target-only function has no generated native SDK body. Credit its
    # own source lines, with a stable denominator even for a partial run.
    direct = contract_coverage.Measurement(ROOT / "build")
    adapters = dict(suites=contracts.select(report["suites"], ["stdlib.adapters"]))
    native = Namespace(stage=1, seed=42, cases=8, replay=None, timeout=90,
                       strict=False, require_all=False, json=True)
    assert contracts.execute(adapters, native, direct, frozen)
    assert adapters["timeout"] == native.timeout
    # The private writer links to the same support.rv as other suites,
    # even without SDK probes. Give it its own build and replay process.
    chosen = contracts.select(report["suites"], [
        "stdlib.blocking_dispatch", "stdlib.serial_dispatch", "stdlib.timer_dispatch",
        "stdlib.runtime_dispatch", "stdlib.system_handles", "stdlib.json_direct", "stdlib.json_serde", "stdlib.json_host",
        "stdlib.replay_dispatch", "stdlib.channel_errors", "stdlib.host_values", "stdlib.host_fallbacks",
        "stdlib.pcm_output", "stdlib.socket_io", "stdlib.socket_retry", "stdlib.socket_ready",
        "stdlib.csv_columns", "stdlib.pipe_jobs", "stdlib.pipe_queue", "stdlib.local_frames",
        "stdlib.unix_host", "stdlib.private_files", "stdlib.bsd_watch", "stdlib.service_host",
        "stdlib.host_url", "stdlib.watch_host", "stdlib.file_workers", "stdlib.connect_host", "stdlib.windows_poll", "stdlib.windows_files",
        "stdlib.windows_host", "stdlib.command_host", "stdlib.git_history_host", "stdlib.git_transport_host",
        "stdlib.git_system", "stdlib.sqlite_system", "stdlib.platform_verifier", "stdlib.service_providers",
        "stdlib.temporary_handles", "stdlib.web_adapters", "stdlib.web_auth", "stdlib.bytes"])
    batches = list(contracts.batches(chosen, "stdlib"))
    assert all(len(group) == 1 for group in batches) and len(batches) == len(chosen)
    jobs, = [s for s in chosen if s["name"] == "stdlib.blocking_dispatch"]
    assert jobs["properties"] == ["test_blocking_queue_order"]
    timers, = [s for s in chosen if s["name"] == "stdlib.timer_dispatch"]
    assert timers["properties"] == ["test_timer_wake"]
    paused, = [s for s in chosen if s["name"] == "stdlib.replay_dispatch"]
    assert paused["properties"] == ["test_paused_driver"]
    serial, = [s for s in chosen if s["name"] == "stdlib.serial_dispatch"]
    assert serial["properties"] == ["test_serial_driver"]
    handles, = [s for s in chosen if s["name"] == "stdlib.system_handles"]
    assert handles["properties"] == ["test_system_handles"]
    runtime, = [s for s in chosen if s["name"] == "stdlib.runtime_dispatch"]
    assert runtime["properties"] == ["test_runtime_dispatch"]
    errors, = [s for s in chosen if s["name"] == "stdlib.channel_errors"]
    assert errors["properties"] == ["test_channel_error_ownership"]
    values, = [s for s in chosen if s["name"] == "stdlib.host_values"]
    assert values["properties"] == ["test_host_values"]
    fallbacks, = [s for s in chosen if s["name"] == "stdlib.host_fallbacks"]
    assert fallbacks["properties"] == ["test_host_fallbacks"]
    service, = [s for s in chosen if s["name"] == "stdlib.service_host"]
    assert service["properties"] == ["test_service_host"]
    watch, = [s for s in chosen if s["name"] == "stdlib.watch_host"]
    assert watch["properties"] == ["test_watch_host"]
    host_url, = [s for s in chosen if s["name"] == "stdlib.host_url"]
    assert host_url["properties"] == ["test_host_url"]
    web, = [s for s in chosen if s["name"] == "stdlib.web_adapters"]
    assert web["properties"] == ["test_web_adapters"]
    tags, = [s for s in chosen if s["name"] == "stdlib.web_auth"]
    assert tags["properties"] == ["test_web_message_tags"]
    wire, = [s for s in chosen if s["name"] == "stdlib.socket_io"]
    assert wire["properties"] == ["test_socket_vector_prefix"]
    replay = Namespace(**{**vars(native), "replay": 0})
    contracts.run_batch([handles], replay, None, frozen)
    assert handles["passed"], handles["error"]
    assert handles["results"]["test_system_handles"]["inputs"] == 1
    streams, = contracts.select(report["suites"], ["stdlib.codec_streams"])
    assert streams["properties"] == ["test_codec_streams"]
    contracts.run_batch([streams], replay, None, frozen)
    assert streams["passed"], streams["error"]
    assert streams["results"]["test_codec_streams"]["inputs"] == 1
    devices, = contracts.select(report["suites"], ["stdlib.metric_adapters"])
    assert devices["properties"] == ["test_metric_adapters"]
    contracts.run_batch([devices], replay, None, frozen)
    assert devices["passed"], devices["error"]
    assert devices["results"]["test_metric_adapters"]["inputs"] == 1
    contracts.run_batch([wire], replay, None, frozen)
    assert wire["passed"], wire["error"]
    assert wire["results"]["test_socket_vector_prefix"]["inputs"] == 1
    retry, = [s for s in chosen if s["name"] == "stdlib.socket_retry"]
    assert retry["properties"] == ["test_socket_retry"]
    contracts.run_batch([retry], replay, None, frozen)
    assert retry["passed"], retry["error"]
    assert retry["results"]["test_socket_retry"]["inputs"] == 1
    ready, = [s for s in chosen if s["name"] == "stdlib.socket_ready"]
    assert ready["properties"] == ["test_socket_ready"]
    assert ready["calls"] == ["bytes.concat"]
    assert [site["name"] for site in ready["references"]["test_socket_ready"]] == ready["calls"]
    contracts.run_batch([ready], replay, None, frozen)
    assert ready["passed"], ready["error"]
    assert ready["results"]["test_socket_ready"]["inputs"] == 1
    columns, = [s for s in chosen if s["name"] == "stdlib.csv_columns"]
    assert columns["properties"] == ["test_csv_column_metadata"]
    contracts.run_batch([columns], replay, None, frozen)
    assert columns["passed"], columns["error"]
    assert columns["results"]["test_csv_column_metadata"]["inputs"] == 1
    bsd, = [s for s in chosen if s["name"] == "stdlib.bsd_watch"]
    assert bsd["properties"] == ["test_bsd_watch"]
    contracts.run_batch([bsd], replay, None, frozen)
    assert bsd["passed"], bsd["error"]
    assert bsd["results"]["test_bsd_watch"]["inputs"] == 1
    private, = [s for s in chosen if s["name"] == "stdlib.private_files"]
    assert private["properties"] == ["test_private_files"]
    contracts.run_batch([private], replay, None, frozen)
    assert private["passed"], private["error"]
    assert private["results"]["test_private_files"]["inputs"] == 1
    host, = [s for s in chosen if s["name"] == "stdlib.unix_host"]
    assert host["properties"] == ["test_unix_host"]
    contracts.run_batch([host], replay, None, frozen)
    assert host["passed"], host["error"]
    assert host["results"]["test_unix_host"]["inputs"] == 1
    for stem in ("windows_poll", "windows_files", "connect_host", "file_workers", "git_transport_host",
                 "windows_host", "command_host", "git_history_host"):
        device, = [s for s in chosen if s["name"] == f"stdlib.{stem}"]
        case = f"test_{stem}"
        assert device["properties"] == [case]
        contracts.run_batch([device], replay, None, frozen)
        assert device["passed"], device["error"]
        assert device["results"][case]["inputs"] == 1
    queue, = [s for s in chosen if s["name"] == "stdlib.pipe_queue"]
    assert queue["properties"] == ["test_pipe_queue"]
    contracts.run_batch([queue], replay, None, frozen)
    assert queue["passed"], queue["error"]
    assert queue["results"]["test_pipe_queue"]["inputs"] == 1
    pipes, = [s for s in chosen if s["name"] == "stdlib.pipe_jobs"]
    assert pipes["properties"] == ["test_pipe_jobs"]
    contracts.run_batch([pipes], replay, None, frozen)
    assert pipes["passed"], pipes["error"]
    assert pipes["results"]["test_pipe_jobs"]["inputs"] == 1
    local, = [s for s in chosen if s["name"] == "stdlib.local_frames"]
    assert local["properties"] == ["test_local_frames"]
    contracts.run_batch([local], replay, None, frozen)
    assert local["passed"], local["error"]
    assert local["results"]["test_local_frames"]["inputs"] == 1
    temporary, = [s for s in chosen if s["name"] == "stdlib.temporary_handles"]
    assert temporary["properties"] == ["test_temporary_bytes"]
    contracts.run_batch([temporary], replay, None, frozen)
    assert temporary["passed"], temporary["error"]
    assert temporary["results"]["test_temporary_bytes"]["inputs"] == 1
    contracts.run_batch([serial], replay, None, frozen)
    assert serial["passed"], serial["error"]
    assert serial["results"]["test_serial_driver"]["inputs"] == 1
    # Check the actual application output as well as the exit codes and
    # closed snapshot checked by the RustV fixture.
    runtime_output = []
    parse_log = contracts.read_results

    def read_runtime(log, *args):
        runtime_output.extend(log.read().decode("utf-8").splitlines())
        log.seek(0)
        return parse_log(log, *args)

    last_input = Namespace(**{**vars(replay), "replay": contracts.MAX_INT})
    with patch.object(contracts, "read_results", side_effect=read_runtime):
        contracts.run_batch([runtime], last_input, None, frozen)
    assert runtime["passed"], runtime["error"]
    assert [line for line in runtime_output if line.startswith(("shared ", "serial "))] == [
        "shared application 51615", "serial application 51615", "serial diagnostic 51615",
    ]
    assert runtime["results"]["test_runtime_dispatch"]["inputs"] == 1
    contracts.run_batch([values], replay, None, frozen)
    assert values["passed"], values["error"]
    assert values["results"]["test_host_values"]["inputs"] == 1
    contracts.run_batch([fallbacks], replay, None, frozen)
    assert fallbacks["passed"], fallbacks["error"]
    assert fallbacks["results"]["test_host_fallbacks"]["inputs"] == 1
    contracts.run_batch([service], replay, None, frozen)
    assert service["passed"], service["error"]
    assert service["results"]["test_service_host"]["inputs"] == 1
    contracts.run_batch([watch], replay, None, frozen)
    assert watch["passed"], watch["error"]
    assert watch["results"]["test_watch_host"]["inputs"] == 1
    contracts.run_batch([host_url], replay, None, frozen)
    assert host_url["passed"], host_url["error"]
    assert host_url["results"]["test_host_url"]["inputs"] == 1
    for codec in ("direct", "serde"):
        binding, = [s for s in chosen if s["name"] == f"stdlib.json_{codec}"]
        case = f"test_json_{codec}_records"
        assert binding["properties"] == [case]
        contracts.run_batch([binding], replay, None, frozen)
        assert binding["passed"], binding["error"]
        assert binding["results"][case]["inputs"] == 1
    contracts.run_batch([paused], replay, None, frozen)
    assert paused["passed"], paused["error"]
    assert paused["results"]["test_paused_driver"]["inputs"] == 1
    pcm, = [s for s in chosen if s["name"] == "stdlib.pcm_output"]
    assert pcm["properties"] == ["test_pcm_output"]
    contracts.run_batch([pcm], replay, None, frozen)
    assert pcm["passed"], pcm["error"]
    assert pcm["results"]["test_pcm_output"]["inputs"] == 1
    records, = contracts.select(report["suites"], ["stdlib.parquet_records"])
    assert records["properties"] == ["test_parquet_records"]
    assert {"parquet.write", "parquet.read_page"} <= set(records["calls"])
    assert all(call.startswith("parquet.") for call in records["calls"])
    contracts.run_batch([records], replay, None, frozen)
    assert records["passed"], records["error"]
    assert records["results"]["test_parquet_records"]["inputs"] == 1
    texture, = contracts.select(report["suites"], ["stdlib.texture_planes"])
    assert texture["properties"] == ["test_texture_planes"]
    assert "raster.decode" in texture["calls"]
    contracts.run_batch([texture], replay, None, frozen)
    assert texture["passed"], texture["error"]
    assert texture["results"]["test_texture_planes"]["inputs"] == 1
    # The ABI check includes a model for hosts without the system Git provider.
    # Keep the Linux service check separate from ordinary SDK requirements.
    from ctypes.util import find_library
    import shutil
    for name in ("git_system", "sqlite_system", "service_providers"):
        fixture, = [s for s in chosen if s["name"] == "stdlib." + name]
        case = "test_" + name
        assert fixture["properties"] == [case]
        if name == "service_providers" and not (
                sys.platform == "linux" and shutil.which("openssl") and find_library("ssl") == "libssl.so.3"):
            continue
        contracts.run_batch([fixture], replay, None, frozen)
        assert fixture["passed"], fixture["error"]
        assert fixture["results"][case]["inputs"] == 1
    exports, = contracts.select(report["suites"], ["stdlib.git_exports"])
    assert exports["properties"] == ["test_git_exports"]
    assert {"git.open", "git.head", "git.fetch_update_at"} <= set(exports["calls"])
    contracts.run_batch([exports], replay, None, frozen)
    assert exports["passed"], exports["error"]
    assert exports["results"]["test_git_exports"]["inputs"] == 1
    assert adapters["library"]["executed"] == 0
    assert adapters["library"]["source_only"] == [
        "core/bytes/encoding_sync.rv/bytes", "core/bytes/encoding_sync.rv/text",
        "core/runtime/source_playground.rv/text_byte_at", "core/uefi/disk_playground.rv/_crc"]
    # Register the embedded archive, board and engine recipe helpers even
    # in a partial run. This adapter batch cannot reach them.
    archive_helpers = {"core/compression/library_archive.rv/" + name
                       for name in contract_coverage.definitions(frozen / "core/compression/library_archive.rv")}
    board_helpers = {"core/arduino/avr_settings.rv/" + name
                     for name in contract_coverage.definitions(frozen / "core/arduino/avr_settings.rv")}
    assert archive_helpers and len(board_helpers) == 9
    git_targets = contracts.TARGET_SOURCES["stdlib.git_build"]
    assert {"git_build", "git_text", "git_sort", "git_queue", "git_zstream"} <= set(git_targets)
    git_helpers = {f"core/git/{stem}.rv/{name}" for stem in git_targets
                   for name in contract_coverage.definitions(frozen / f"core/git/{stem}.rv")}
    assert git_helpers and git_helpers <= set(adapters["sources"]["missing"])
    lc_helpers = {f"core/system/{stem}.rv/{name}" for stem in ("aws_lc_build", "aws_lc_errors")
                  for name in contract_coverage.definitions(frozen / f"core/system/{stem}.rv")}
    assert lc_helpers and lc_helpers <= set(adapters["sources"]["missing"])
    cursor_helpers = {"core/bytes/input_cursor.rv/" + name
                      for name in contract_coverage.definitions(frozen / "core/bytes/input_cursor.rv")}
    assert cursor_helpers and cursor_helpers <= set(adapters["sources"]["missing"])
    integer_helpers = {"core/json/integer_digits.rv/" + name
                       for name in contract_coverage.definitions(frozen / "core/json/integer_digits.rv")}
    assert integer_helpers and integer_helpers <= set(adapters["sources"]["missing"])
    match_helpers = {"core/bytes/matching_bytes.rv/" + name
                     for name in contract_coverage.definitions(frozen / "core/bytes/matching_bytes.rv")}
    assert match_helpers and match_helpers <= set(adapters["sources"]["missing"])
    record_helpers = {"core/runtime/record_derive.rv/" + name
                      for name in contract_coverage.definitions(frozen / "core/runtime/record_derive.rv")}
    assert record_helpers and record_helpers <= set(adapters["sources"]["missing"])
    traits = {f"core/runtime/{stem}.rv/{name}" for stem in ("record_limits", "record_signatures")
              for name in contract_coverage.definitions(frozen / f"core/runtime/{stem}.rv")}
    assert traits and traits <= set(adapters["sources"]["missing"])
    shared = {f"core/runtime/{stem}.rv/{name}" for stem in ("shared_dispatch", "shared_signals", "shared_stream")
              for name in contract_coverage.definitions(frozen / f"core/runtime/{stem}.rv")}
    material = {path + "/" + name for path in outputs["tls_material.rs"]
                for name in contract_coverage.definitions(frozen / path)}
    assert material and material <= set(adapters["sources"]["missing"])
    flow = {f"core/net/{stem}.rv/{name}" for stem in ("session_flow", "session_limits")
            for name in contract_coverage.definitions(frozen / f"core/net/{stem}.rv")}
    assert flow and flow <= set(adapters["sources"]["missing"])
    wire = {f"core/net/{stem}.rv/{name}" for stem in ("session_wire", "session_credentials", "session_hello", "session_extensions",
                            "session_tickets", "session_retry", "session_negotiation")
            for name in contract_coverage.definitions(frozen / f"core/net/{stem}.rv")}
    assert wire and wire <= set(adapters["sources"]["missing"])
    certs = {path + "/" + name for path in contracts.contract_adapters.CERT_POLICY[1:]
             for name in contract_coverage.definitions(frozen / path)}
    assert certs and certs <= set(adapters["sources"]["missing"])
    assert shared and shared <= set(adapters["sources"]["missing"])
    macro_helpers = {"core/runtime/macro_tokens.rv/" + name
                     for name in contract_coverage.definitions(frozen / "core/runtime/macro_tokens.rv")}
    assert macro_helpers and macro_helpers <= set(adapters["sources"]["missing"])
    pin_helpers = {"core/runtime/pin_fields.rv/" + name
                      for name in contract_coverage.definitions(frozen / "core/runtime/pin_fields.rv")}
    assert pin_helpers and pin_helpers <= set(adapters["sources"]["missing"])
    identifier_helpers = {"core/unicode/identifier_ranges.rv/" + name
                      for name in contract_coverage.definitions(frozen / "core/unicode/identifier_ranges.rv")}
    assert identifier_helpers and identifier_helpers <= set(adapters["sources"]["missing"])
    entry_helpers = {"core/runtime/async_entry.rv/" + name
                      for name in contract_coverage.definitions(frozen / "core/runtime/async_entry.rv")}
    assert entry_helpers and entry_helpers <= set(adapters["sources"]["missing"])
    buffer_helpers = {"core/bytes/buffer_window.rv/" + name
                      for name in contract_coverage.definitions(frozen / "core/bytes/buffer_window.rv")}
    assert buffer_helpers and buffer_helpers <= set(adapters["sources"]["missing"])
    pki_helpers = {f"core/net/{stem}.rv/{name}" for stem in ("pki_names", "pki_pem")
                   for name in contract_coverage.definitions(frozen / f"core/net/{stem}.rv")}
    assert pki_helpers and pki_helpers <= set(adapters["sources"]["missing"])
    assert set(adapters["library"]["untouched"]) == (
        archive_helpers | board_helpers | recipe | git_helpers | lc_helpers | cursor_helpers | pki_helpers | integer_helpers |
        match_helpers | buffer_helpers | entry_helpers | identifier_helpers | macro_helpers | pin_helpers | record_helpers | traits | shared | material | certs | wire | flow)
    actual = set().union(*(row["hits"] for row in adapters["suites"][0]["results"].values()))
    # The standalone UTF-8 codec shares three helpers with the SDK. The
    # target-only measurement lacks native probes for these helpers.
    standalone = set(adapters["library"]["source_only"])
    shared = {"core/bytes/utf8_decode.rv/_utf8_read", "core/bytes/utf8_text.rv/_utf8_text",
              "core/bytes/utf8_text.rv/_utf8_fill"}
    assert actual == standalone | shared
    assert adapters["sources"]["executed"] == len(standalone)
    direct.origins.update({name: name for name in shared})
    assert contracts.source_coverage(frozen, adapters["suites"], direct)["executed"] == len(actual)
    # Both macro crates read the same compiler token bridge. Registration
    # alone is insufficient, and the two expansions count as one body.
    bridge = "stdlib/runtime/macro_input.rv/collect_words"
    assert bridge in adapters["sources"]["missing"]
    macros = dict(suites=contracts.select(report["suites"], ["stdlib.record_macros", "stdlib.pin_projections"]))
    assert contracts.execute(macros, native, contract_coverage.Measurement(ROOT / "build"), frozen), macros["suites"]
    for suite in macros["suites"]:
        assert any(bridge in case["trial_hits"] for case in suite["results"].values()), suite["name"]
    assert bridge not in macros["sources"]["missing"] and bridge not in macros["sources"]["unassigned"]
    # A single replay must exercise the actual settings code with the
    # three device operations replaced, including the final commit byte.
    chip = dict(suites=contracts.select(report["suites"], ["stdlib.arduino_settings"]))
    board_measurement = contract_coverage.Measurement(ROOT / "build")
    replay = Namespace(**{**vars(native), "replay": 24})
    assert contracts.execute(chip, replay, board_measurement, frozen), chip["suites"]
    # Ordinary SDKs have per-case coverage. Trial probes require a measured SDK.
    rows = chip["suites"][0]["results"].values()
    assert all(row["inputs"] == 1 for row in rows)
    observed = set().union(*(row["hits"] for row in rows))
    assert board_helpers <= observed
    assert board_helpers <= set(chip["library"]["source_only"])
    # Force the full gate on an intentionally partial inventory. Passing
    # tests alone must not make the report show a successful full check.
    native.require_all = True
    assert not contracts.execute(adapters, native, direct, frozen)
    assert all(suite["passed"] for suite in adapters["suites"])
    assert adapters["full_check"]["passed"] is False and adapters["full_check"]["gaps"]
    assert adapters["full_check"]["require_compiler_trials"] is True
    assert adapters["full_check"]["require_case_references"] is True
    suite = contracts.select(contracts.catalog(frozen)["suites"], ["language.probe"])[0]
    source.write_text("fn test_replaced() -> bool { true }", encoding="utf-8")
    contracts.run_batch([suite], options, root=frozen)
    assert suite["passed"] and list(suite["results"]) == ["test_original"], suite
    contracts.run_batch([suite], options, root=first)
    assert not suite["passed"] and "Missing results: test_original" in suite["error"], suite
    assert "Unexpected results: test_replaced" in suite["error"], suite
    source.write_text("fn test_broken( {", encoding="utf-8")
    contracts.run_batch([suite], options, root=first)
    assert suite["error"] and not suite["passed"], suite
    # The slice ABI has no process or assertion API. Check its failure
    # channel and replay through the same result reader as a native test.
    source = frozen / "tests/contracts/kernel/probe.rv"
    source.write_text('''use native;
export fn test_kernel_probe(int n, native.View data, native.Buffer out,
    native.Buffer work, native.Buffer report) -> int {
    if !native.contains_range(~0, n, 1) { return violation(report, b"end offset"); }
    return 0;
}
''', encoding="utf-8")
    suite, = contracts.select(contracts.catalog(frozen)["suites"], ["kernel.probe"])
    options.replay = None

    def exercise(command, directory, env, timeout, measurement=None):
        # Simulate a cross compiler and emulator without installing either.
        # Their arguments must not reach the RustV driver.
        if command[0] == "rustc":
            assert command[1] == "--target=probe"
            command = [command[0], *command[2:]]
            # Check the guard detector against intentional changes on each
            # side. The test belongs to the translated host, outside the ABI.
            guards = directory / ("guards.exe" if os.name == "nt" else "guards")
            subprocess.run(["rustc", "--edition=2021", "--test", "kernel_host.rs", "-o", guards],
                           cwd=directory, env=env, check=True, timeout=timeout)
            checked = subprocess.run([guards, "--exact", "test_guard_positions"], cwd=directory,
                                     env=env, check=True, timeout=timeout, capture_output=True)
            assert b"1 passed" in checked.stdout
        else:
            assert "--target=probe" not in command
        if command[-1] == "test_kernel_probe":
            assert command[0] == "probe-emulator"
            command = command[1:]
            for first, count in [(0, 3), (contracts.MAX_INT, 1)]:
                selected = dict(env, RUSTV_FROM_DRAW=str(first), RUSTV_CASES=str(count))
                code, (rows, _) = contracts.invoke(command, directory, selected, timeout, measurement)
                result = rows["test_kernel_probe"]
                assert code == 0 and result["passed"] and result["inputs"] == count, result
            for first in (0, contracts.MAX_INT - 2):
                selected = dict(env, RUSTV_FROM_INPUT=str(first), RUSTV_CASES="3")
                code, (rows, _) = contracts.invoke(command, directory, selected, timeout, measurement)
                result = rows["test_kernel_probe"]
                assert (code == 0) == result["passed"] == (first == 0), result
                assert result["inputs"] == 3, result
                if first:
                    assert result["trial"] == str(contracts.MAX_INT) and "end offset" in result["detail"], result
            for n in (7, contracts.MAX_INT):
                replay = dict(env, RUSTV_REPLAY=str(n))
                code, (rows, _) = contracts.invoke(command, directory, replay, timeout, measurement)
                result = rows["test_kernel_probe"]
                assert (code == 0) == result["passed"] == (n == 7), result
                if n != 7:
                    assert result["trial"] == str(n) and "end offset" in result["detail"], result
            return contracts.invoke(command, directory, env, timeout, measurement)
        # Even a one-case probe emits and compiles every slice kernel.
        # Give each compiler the CLI's usual budget and identify failures
        # here, before inspecting the intentionally failing replay below.
        code, payload = contracts.invoke(command, directory, env, 180, measurement)
        assert code == 0, (Path(command[0]).name, payload[1])
        return code, payload

    options.sdk_coverage = True
    kernel = contract_kernels.run([suite], options, exercise, frozen,
                                  rustc_flags=("--target=probe",), runner=("probe-emulator",))
    assert not suite["passed"] and not suite["error"], suite
    assert suite["results"]["test_kernel_probe"]["trial"] == str(contracts.MAX_INT)
    assert suite["results"]["test_kernel_probe"]["hits"] == ["kernel.native.contains_range"]
    assert suite["results"]["test_kernel_probe"]["trial_hits"] == ["kernel.native.contains_range"]
    assert kernel["executed"] == 1 and "kernel.native.contains_range" not in kernel["missing"]
    assert kernel["public"] == report["kernels"] and kernel["untouched"]
    paths = kernel["coverage"]
    assert paths["lines"] >= paths["hit"] == paths["trial_lines"] > 0
    assert paths["branches"] >= paths["taken"] == paths["trial_taken"]
    # The two entry probes for each shared DEFLATE helper refer to
    # one body. Only contains_range ran, so every alias is unvisited.
    origins = contract_kernels.origins(frozen)
    assert len(origins) == kernel["public"] + kernel["helpers"]
    aliases = {key for key, body in origins.items() if key.startswith("kernel.native.")
               and origins.get(key.replace("native.", "", 1)) == body}
    assert {"kernel.native.deflate", "kernel.native.inflate"} <= aliases
    assert len(paths["functions"]) == len(set(origins.values())) == len(origins) - len(aliases)
    keys = {key for key in origins if key in aliases or "kernel.native." + key[7:] in aliases}
    merged = {origins[key] if key in keys else key for key in kernel["missing"] + kernel["untouched"]}
    assert set(paths["missed"]) == merged
    reached, = [item for item in paths["functions"] if item["hit"]]
    assert reached["name"] == "kernel.native.contains_range" and reached["source"].startswith("core/")
    assert any(item["source"].startswith("stdlib/sdl/src/") for item in paths["functions"])
    # Keep the same declarations while changing the embedded source.
    # Even an ordinary run must not label a stale binary with this tree.
    options.sdk_coverage = False
    native = frozen / "core/native/native_fields.rv"
    native.write_text(native.read_text(encoding="utf-8") + "\n// changed\n", encoding="utf-8")
    stale = contract_kernels.run([suite], options, contracts.invoke, frozen)
    assert "embedded kernel differs from core/native/native_fields.rv" in suite["error"], suite
    assert not suite["passed"] and not suite["results"] and not stale["executed"]
    failed = contract_kernels.run([suite], options, lambda *a: (1, ({}, "emission failed")), frozen)
    assert "coverage" not in failed
    assert not suite["passed"] and suite["error"] == "emission failed" and not suite["results"]
print("Contract discovery, invalid inputs, isolation, replay and incomplete runs passed")
