# SPDX-License-Identifier: GPL-3.0-only
"""Exercise the optional compute kit with the hardware selected by the caller."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
SDK = ROOT / "build/compute-sdk"
EXAMPLE = ROOT / "examples/ai/compute.rv"
SIGNAL = ROOT / "examples/ai/compute_resident.rv"
GRAPH = ROOT / "examples/ai/compute_graph.rv"
GRAPHS = ROOT / "tests/programs/compute/graphs.rv"
RESIDENT = ROOT / "tests/programs/compute/resident.rv"
MARKS = ROOT / "examples/ai/compute_marks.rv"
INK = ROOT / "examples/ai/ink.rv"
LOUPE = [ROOT / "examples/ai" / name for name in ("compute_loupe.rv", "loupe.rv", "loupe_samples.rv")]
CHECKS = ROOT / "tests/programs/compute/tensors.rv"
CHAINS = ROOT / "tests/programs/compute/chains.rv"


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def verify_trace(path, name):
    observed = path.read_text(errors="replace")
    assert not re.search(r'openat\(.*(/dev/dri/|libvulkan|libcuda\.|libOpenCL|'
                         r'libshaderc|\.spv"|/icd.d/|absent.json)|'
                         r'execve\("([^"]*/)?(cargo|glslc|nvcc|glslangValidator|llvm-spirv[^"]*|clang-\d+)"',
                         observed, re.IGNORECASE), name
    if name in ("application", "marks", "loupe", "signal", "resident", "graph", "graphs"):
        assert "libcompute.rlib" in observed
    if name in ("plain", "editor"):
        assert "libcompute.rlib" not in observed and "libsdl3_sys.rlib" not in observed


def pocl_events(path, *, copies=False):
    """Read actual host transfers and dispatches, independent of compute.Output."""
    assert path.is_file(), "PoCL did not write an event trace"
    events = []
    for line in path.read_text().splitlines():
        if " | queued | " not in line:
            continue
        if " | ndrange_kernel | " in line:
            events.append(("dispatch", 0))
        elif copies and " | copy_buffer | " in line:
            events.append(("copy", int(re.search(r"\bsize=(\d+)", line)[1])))
        elif " | write_buffer | " in line or " | read_buffer | " in line:
            direction = "write" if " | write_buffer | " in line else "read"
            events.append((direction, int(re.search(r"\bsize=(\d+)", line)[1])))
    return events


def verify_resident_trace(path):
    # One input and three dispatches. Reusing the filter between calls must
    # only carry the error word through device copies. Download both branches.
    kernel = [("copy", 4), ("dispatch", 0), ("copy", 4)]
    expected = ([("write", 24), ("write", 12)] + kernel + kernel
                + [("write", 4)] + kernel + [("read", 24), ("read", 24)])
    events = pocl_events(path, copies=True)
    assert events == expected, events
    print("Verified two independent branches with no intermediate host transfers in the PoCL trace")


def verify_graph_trace(path):
    # Each signal starts with a fresh upload. Only the first replay writes
    # the four distinct weight values. No path returns samples to the host.
    kernel = [("copy", 4), ("dispatch", 0), ("copy", 4)]
    outputs = kernel * 4 + [("read", 24)] * 2
    expected = [("write", 24), ("write", 16)] + outputs + [("write", 24)] + outputs
    events = pocl_events(path, copies=True)
    assert events == expected, events
    copies = [re.search(r"MEM ID FROM (\d+) .*MEM ID TO (\d+)", line).groups()
              for line in path.read_text().splitlines() if " | copy_buffer | queued | " in line]
    pools = []
    for start in (0, 8):
        # All three downstream paths read exactly the first path's output.
        first, shared, a, left, b, peaks, c, right = copies[start:start + 8]
        assert shared[1] == a[0] == b[0] == c[0], copies
        pool = {first[0], shared[1], left[1], peaks[1], right[1]}
        assert len(pool) == 5, copies
        pools.append(pool)
    assert pools[0] == pools[1], copies
    print("Verified shared input, weight reuse and five recycled buffers across replays in the PoCL trace")


def verify_iteration_trace(path):
    # iterate() runs first. Hold step 64 while the remaining steps run.
    kernel = [("copy", 4), ("dispatch", 0), ("copy", 4)]
    expected = [("write", 1040), ("write", 4)] + kernel * 128 + [("read", 1040)] * 2
    events = pocl_events(path, copies=True)[:len(expected)]
    assert events == expected, events
    copies = [re.search(r"MEM ID FROM (\d+) .*MEM ID TO (\d+)", line).groups()
              for line in path.read_text().splitlines() if " | copy_buffer | queued | " in line]
    # Two copies per step via the shared status buffer. The input slot of
    # each step is the previous output. Saving a checkpoint costs one slot.
    sources = [pair[0] for pair in copies[:256:2]]
    targets = [pair[1] for pair in copies[1:256:2]]
    assert sources[1:] == targets[:-1] and all(a != b for a, b in zip(sources, targets))
    assert len(set(targets[:64])) == 2 and len(set(targets)) == 3, targets
    assert targets[63] not in targets[64:]
    print("Verified three resident buffers for 128 steps with a retained checkpoint in the PoCL trace")


def three_pass(writes, read):
    return [("write", size) for size in writes] + [("dispatch", 0)] * 3 + [("read", read)]


def verify_pocl_trace(path):
    # See chain() in tensors.rv. Only the input and a status word go up
    # on a warm call. Replacing 37 biases adds exactly one 148-byte write.
    events = pocl_events(path)
    expected = three_pass([124, 1520], 100) + three_pass([124], 100) + three_pass([124, 148], 100)
    assert any(events[i:i + len(expected)] == expected for i in range(len(events))), events
    print("Verified cold, warm and changed-bias transfers in the PoCL event trace")


def verify_loupe_trace(path):
    # Three matrices and two biases go up once. Shape changes must
    # neither resend them nor download either intermediate matrix.
    parameters = 29 * 108 + 108 + 108 * 12 + 12 + 12 * 4
    expected = []
    for pixels in (1, 5, 5, 128 * 8 * 8):
        writes = [4 * (pixels * 29 + 1)]
        if not expected:
            writes.append(4 * parameters)
        expected.extend(three_pass(writes, 4 * (pixels * 4 + 1)))
    events = pocl_events(path)
    assert events == expected, events
    print("Verified one Loupe weight upload and one readback per prediction in the PoCL event trace")


def check(base, devices, trace, work, sdk, pocl_trace=False):
    manifest = json.loads((sdk / "compute.json").read_text())
    providers = set(manifest["providers"])
    assert "cpu" in providers
    assert set(manifest["spirv_sha256"]) == providers - {"cpu"}
    for name, expected in manifest["archives"].items():
        assert digest(sdk / name) == expected, name
    assert (sdk / "stdlib-deps/libsdl3_sys.rlib").exists() == ("vulkan" in providers)
    assert not (base / "packages/libcompute.rlib").exists()
    assert digest(sdk / "rustv") == digest(base / "rustv")
    driver = sdk / "rustv"
    isolated = work / "compiler only"
    isolated.mkdir()
    shutil.copy2(driver, isolated / "rustv")
    executable = work / "test"
    cpu = work / "plain.rv"
    cpu.write_text('fn main() { print("ordinary"); }\n')
    invalid = work / "invalid.rv"
    invalid.write_text('use sdk compute; fn main() { let session = compute.open(2); }\n')
    bad_steps = work / "bad_steps.rv"
    bad_steps.write_text('use sdk compute; use std tensor; fn main() -> result<unit> {\n'
                         '    let session = compute.open("cpu")?; let x = tensor.filled([1], 1f64)?;\n'
                         '    let out = await_rust(compute.run_f32(session, x, [x]))?; ok(())\n}\n')
    bad_input = work / "bad_input.rv"
    bad_input.write_text('use sdk compute; use std tensor; fn main() -> result<unit> {\n'
                         '    let x = tensor.filled([1], 1f64)?;\n'
                         '    let out = await_rust(compute.apply_f32(x, [compute.relu()]))?; ok(())\n}\n')
    bad_nodes = work / "bad_nodes.rv"
    bad_nodes.write_text('use sdk compute; fn main() -> result<unit> {\n'
                         '    let g = await_rust(compute.graph_f32([1], [compute.relu()], [1]))?; ok(())\n}\n')
    bad_graph = work / "bad_graph.rv"
    bad_graph.write_text('use sdk compute; use std tensor; fn main() -> result<unit> {\n'
                         '    let s = compute.open("cpu")?; let t = tensor.filled([1], 1f64)?;\n'
                         '    let x = await_rust(compute.upload_f32(s, t))?;\n'
                         '    let out = await_rust(compute.replay_f32(x, [compute.relu()]))?; ok(())\n}\n')
    installed = work / "installed.rv"
    installed.write_text('use sdk compute; fn main() { for name in compute.installed() { print(name); } }\n')

    env = {k: v for k, v in os.environ.items() if k not in (
        "RUSTV_SDK", "RUSTV_RUNTIME_SDK", "RUSTV_INCREMENTAL_DIR", "RUSTV_FORCE_REBUILD")}
    env.setdefault("SDL_VIDEO_DRIVER", "offscreen")
    env.setdefault("POCL_MAX_PTHREAD_COUNT", "4")
    missing = work / "absent.json"
    empty = work / "empty"
    empty.mkdir()
    offline = dict(env, VK_DRIVER_FILES=str(missing), VK_ICD_FILENAMES=str(missing),
                   OCL_ICD_VENDORS=str(empty), OCL_ICD_FILENAMES=str(missing))
    if trace:
        # Count launches at the PATH boundary. Failed PATH searches and
        # rustup's handoff to the toolchain also appear in strace.
        probe = work / "bin" / "rustc"
        probe.parent.mkdir()
        probe.write_text('#!/bin/sh\necho rustc >> "$TEST_RUSTC_LOG"\nexec "$TEST_RUSTC" "$@"\n')
        probe.chmod(0o755)
        launches = work / "rustc.log"
        compiler_env = dict(offline, TEST_RUSTC=shutil.which("rustc"), TEST_RUSTC_LOG=str(launches),
                            PATH=str(probe.parent) + os.pathsep + env["PATH"])

    def run(*command, enabled=False, fail=False, log=None, events=None):
        args = list(command)
        if trace and log:
            path = work / (log + ".log")
            args = ["strace", "-f", "-qq", "-s", "2048", "-e", "trace=openat,execve", "-o", path, *args]
        environment = env if enabled else offline
        count_rustc = trace and len(command) > 1 and command[1] in ("build", "check")
        if count_rustc:
            environment = compiler_env
            launches.write_text("")
        if events:
            environment = dict(environment, POCL_TRACING="text", POCL_TRACING_OPT=str(events))
        process = subprocess.run(args, cwd=work, env=environment, text=True,
                                 capture_output=True, timeout=180)
        passed = process.returncode > 0 if fail else process.returncode == 0
        assert passed, (command, process.returncode, process.stdout, process.stderr)
        if count_rustc:
            expected = 1 if command[1] == "build" and not fail else 0
            count = len(launches.read_text().splitlines())
            assert count == expected, (command, f"expected {expected} rustc launches, saw {count}")
        if trace and log:
            verify_trace(path, log)
        return process.stderr if fail else process.stdout

    run(base / "rustv", "test", ROOT / "stdlib/compute/geometry.rv",
        ROOT / "stdlib/compute/graph.rv", ROOT / "tests/programs/compute/buffers.rv")
    if (base / "sdk-deps.list").is_file():
        assert not (sdk / "standalone.modules").exists()
        index = (base / "sdk-deps.list").read_text().splitlines()
        assert (sdk / "sdk-deps.list").read_text().splitlines() == sorted([*index, *manifest["archives"]])
        for name in index:
            assert digest(sdk / name) == digest(base / name), name
        run(base / "rustv", "test", ROOT / "tools/compute_clients.rv", ROOT / "tests/programs/compute/client_index.rv")
        run(driver, "build", "--sdk-only", ROOT / "tests/programs/compute/clients.rv", "-o", executable)
        assert run(executable).strip() == "passed compute and service clients"
        print("Verified the host dependency index and linked compute with bcrypt and HS256")
    run(isolated / "rustv", "check", "--fast", EXAMPLE, log="editor")
    run(isolated / "rustv", "check", "--fast", SIGNAL, log="editor")
    run(isolated / "rustv", "check", "--fast", GRAPH, log="editor")
    for compiler, present in ((base / "rustv", False), (driver, True)):
        for name in ("run_f32", "upload_f32", "apply_f32", "download_f32", "shape", "reshape",
                     "node", "view", "add", "graph_f32", "replay_f32"):
            report = json.loads(run(compiler, "capabilities", "--json", f"compute.{name}"))
            entry, = report["entries"]
            assert entry["targets"] == ["full"] and entry["installed"] is present, entry
    assert "E0308" in run(isolated / "rustv", "check", "--fast", invalid, fail=True)
    diagnostic = run(isolated / "rustv", "check", "--fast", bad_steps, fail=True)
    assert "E0308" in diagnostic and "compute.Step" in diagnostic, diagnostic
    diagnostic = run(isolated / "rustv", "check", "--fast", bad_input, fail=True)
    assert "E0308" in diagnostic and "compute.Resident" in diagnostic, diagnostic
    for path, kind in ((bad_nodes, "compute.Node"), (bad_graph, "compute.Graph")):
        diagnostic = run(isolated / "rustv", "check", "--fast", path, fail=True)
        assert "E0308" in diagnostic and kind in diagnostic, diagnostic
    issue = run(base / "rustv", "build", "--sdk-only", EXAMPLE, "-o", executable, fail=True)
    if (base / "sdk-deps.list").is_file():
        assert "package compute is missing from the installed SDK" in issue, issue
    else:
        assert "compute" in issue and ("not installed" in issue or "unavailable" in issue), issue
    run(base / "rustv", "build", "--sdk-only", cpu, "-o", executable)
    control = digest(executable)
    executable.unlink()
    run(driver, "build", "--sdk-only", cpu, "-o", executable, log="plain")
    assert run(executable).strip() == "ordinary"
    assert control == digest(executable), "ordinary executable changed after installing compute"

    # Checking the installed list must work without any usable drivers.
    run(driver, "build", "--sdk-only", installed, "-o", executable)
    names = run(executable, log="listing").splitlines()
    expected = providers | ({"opencl-cpu"} if "opencl" in providers else set())
    assert sorted(names) == sorted(expected), names
    run(driver, "build", "--sdk-only", EXAMPLE, "-o", executable, log="application")
    output = run(executable, "cpu", log="cpu")
    assert output.count("product 22.0 28.0 49.0 64.0") == 2 and "reused true" in output
    assert "scores 0.0 14.0 in 2 passes" in output
    for backend in ("vulkan", "opencl"):
        failure = run(executable, backend, fail=True)
        assert backend in failure.lower() and "panicked" not in failure, failure

    run(driver, "build", "--sdk-only", "-O", CHECKS, "-o", executable)
    for backend in ["auto", "cpu", *devices]:
        expected = "cpu" if backend == "auto" else backend
        events = work / "pocl.log" if pocl_trace and backend == "opencl-cpu" else None
        output = run(executable, backend, enabled=backend in devices, events=events)
        assert output.startswith(f"passed {expected} on "), output
        if events:
            verify_pocl_trace(events)
        print(output.strip())
    run(driver, "build", "--sdk-only", "-O", SIGNAL, "-o", executable, log="signal")
    for backend in ["cpu", *devices]:
        events = work / "signal.log" if pocl_trace and backend == "opencl-cpu" else None
        output = run(executable, backend, enabled=backend in devices, events=events,
                     log="cpu-signal" if backend == "cpu" else None)
        up, down = (0, 0) if backend == "cpu" else (40, 48)
        assert output.splitlines()[1:] == [
            "smoothed twice 1.0 4.0 6.0 4.0 1.0",
            "peaks after one pass 0.0 1.0 5.0 1.0 0.0",
            f"reused true, uploaded {up} bytes, downloaded {down} bytes",
        ], output
        if events:
            verify_resident_trace(events)
        print(output.strip())
    run(driver, "build", "--sdk-only", "-O", RESIDENT, "-o", executable, log="resident")
    for backend in ["cpu", *devices]:
        events = work / "iteration.log" if pocl_trace and backend == "opencl-cpu" else None
        output = run(executable, backend, enabled=backend in devices, events=events)
        assert output.startswith(f"passed resident tensors on {backend} ("), output
        if events:
            verify_iteration_trace(events)
        print(output.strip())
    run(driver, "build", "--sdk-only", "-O", GRAPH, "-o", executable, log="graph")
    for backend in ["cpu", *devices]:
        events = work / "pocl-graph.log" if pocl_trace and backend == "opencl-cpu" else None
        output = run(executable, backend, enabled=backend in devices, events=events,
                     log="cpu-graph" if backend == "cpu" else None)
        up = 0 if backend == "cpu" else 16
        assert output.splitlines()[1:] == [
            "4 dispatches, 4 slots",
            "smoothed twice 1.0 4.0 6.0 4.0 1.0",
            "boosted peaks 0.0 5.0 13.0 5.0 0.0",
            f"replay reused false, uploaded {up} bytes, downloaded 0 bytes",
            "smoothed twice 2.0 8.0 12.0 8.0 2.0",
            "boosted peaks 0.0 13.0 29.0 13.0 0.0",
            "replay reused true, uploaded 0 bytes, downloaded 0 bytes",
        ], output
        if events:
            verify_graph_trace(events)
        print(output.strip())
    run(driver, "build", "--sdk-only", "-O", GRAPHS, "-o", executable, log="graphs")
    for backend in ["cpu", *devices]:
        output = run(executable, backend, enabled=backend in devices)
        assert output.startswith(f"passed graphs on {backend} ("), output
        print(output.strip())
    run(driver, "build", "--sdk-only", "-O", CHAINS, "-o", executable)
    for backend in ["cpu", *devices]:
        output = run(executable, backend, enabled=backend in devices)
        assert output.startswith("passed 160 chains on "), output
        print(output.strip())
    run(driver, "build", "--sdk-only", "-O", MARKS, INK, "-o", executable, log="marks")
    for backend in ["cpu", *devices]:
        output = run(executable, backend, enabled=backend in devices)
        assert output.splitlines()[1:] == [
            "64 correct clean marks in 2 passes, reused false",
            "4096 correct damaged marks in 2 passes, reused true",
        ], output
        print(output.strip())
    run(driver, "build", "--sdk-only", "-O", *LOUPE, "-o", executable, log="loupe")
    for backend in ["cpu", *devices]:
        events = work / "pocl-loupe.log" if pocl_trace and backend == "opencl-cpu" else None
        output = run(executable, backend, enabled=backend in devices, events=events)
        if events:
            verify_loupe_trace(events)
        lines = output.splitlines()
        assert len(lines) == 5 and lines[0].startswith(backend + " on "), output
        assert lines[1] == "32768 subpixels in 3 passes, reused true", output
        # Each pixel in the 128 masks uses 25 samples and four border
        # flags. Only the four subpixels and one status word per batch return.
        cells = 128 * 8 * 8
        up, down = (0, 0) if backend == "cpu" else (4 * (cells * 29 + 1), 4 * (cells * 4 + 1))
        assert lines[-1] == f"uploaded {up} bytes, downloaded {down} bytes", output
        print(output.strip())
    if trace:
        print("Verified one rustc launch per successful build and none for fast checks or a missing package")
    print("Verified compiler-only checks, offline links, strict selection and identical ordinary binaries")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", type=Path, default=ROOT / "build/standalone-sdk")
    parser.add_argument("--sdk", type=Path, default=SDK)
    parser.add_argument("--trace", action="store_true", help="count rustc launches and check build and CPU dependencies with strace")
    parser.add_argument("--pocl-trace", action="store_true", help="verify host transfers on a PoCL CPU device")
    parser.add_argument("devices", nargs="*", metavar="vulkan|opencl|opencl-cpu")
    args = parser.parse_args()
    if args.trace and not shutil.which("strace"):
        parser.error("--trace requires strace")
    if args.pocl_trace and "opencl-cpu" not in args.devices:
        parser.error("--pocl-trace requires the opencl-cpu backend")
    with tempfile.TemporaryDirectory(prefix="RustV compute ") as tmp:
        check(args.base.resolve(), args.devices, args.trace, Path(tmp), args.sdk.resolve(), args.pocl_trace)


if __name__ == "__main__":
    main()
