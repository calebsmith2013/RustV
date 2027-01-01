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
    if name in ("application", "loupe"):
        assert "libcompute.rlib" in observed
    if name in ("plain", "editor"):
        assert "libcompute.rlib" not in observed and "libsdl3_sys.rlib" not in observed


def verify_pocl_trace(path):
    """Check actual driver traffic for the three-pass fixture, independent of Output."""
    assert path.is_file(), "PoCL did not write an event trace"
    calls, writes, passes = [], [], 0
    for line in path.read_text().splitlines():
        if " | queued | " not in line:
            continue
        if " | ndrange_kernel | " in line:
            passes += 1
        elif " | write_buffer | " in line:
            writes.append(int(re.search(r"\bsize=(\d+)", line)[1]))
        elif " | read_buffer | " in line:
            calls.append((writes, passes, int(re.search(r"\bsize=(\d+)", line)[1])))
            writes, passes = [], 0
    # See chain() in tensors.rv. Only the input and a status word go up
    # on a warm call. Replacing 37 biases adds exactly one 148-byte write.
    expected = [([124, 1520], 3, 100), ([124], 3, 100), ([124, 148], 3, 100)]
    assert any(calls[i:i + 3] == expected for i in range(len(calls))), calls
    print("Verified cold, warm and changed-bias transfers in the PoCL event trace")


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

    def run(*command, enabled=False, fail=False, log=None, events=None):
        args = list(command)
        if trace and log:
            path = work / (log + ".log")
            args = ["strace", "-f", "-qq", "-s", "2048", "-e", "trace=openat,execve", "-o", path, *args]
        environment = env if enabled else offline
        if events:
            environment = dict(environment, POCL_TRACING="text", POCL_TRACING_OPT=str(events))
        process = subprocess.run(args, cwd=work, env=environment, text=True,
                                 capture_output=True, timeout=180)
        passed = process.returncode > 0 if fail else process.returncode == 0
        assert passed, (command, process.returncode, process.stdout, process.stderr)
        if trace and log:
            verify_trace(path, log)
        return process.stderr if fail else process.stdout

    run(base / "rustv", "test", ROOT / "stdlib/compute/geometry.rv",
        ROOT / "tests/programs/compute/buffers.rv")
    run(isolated / "rustv", "check", "--fast", EXAMPLE, log="editor")
    for compiler, present in ((base / "rustv", False), (driver, True)):
        report = json.loads(run(compiler, "capabilities", "--json", "compute.run_f32"))
        entry, = report["entries"]
        assert entry["targets"] == ["full"] and entry["installed"] is present, entry
    assert "E0308" in run(isolated / "rustv", "check", "--fast", invalid, fail=True)
    diagnostic = run(isolated / "rustv", "check", "--fast", bad_steps, fail=True)
    assert "E0308" in diagnostic and "compute.Step" in diagnostic, diagnostic
    issue = run(base / "rustv", "build", "--sdk-only", EXAMPLE, "-o", executable, fail=True)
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
    run(driver, "build", "--sdk-only", "-O", CHAINS, "-o", executable)
    for backend in ["cpu", *devices]:
        output = run(executable, backend, enabled=backend in devices)
        assert output.startswith("passed 160 chains on "), output
        print(output.strip())
    run(driver, "build", "--sdk-only", "-O", MARKS, INK, "-o", executable)
    for backend in ["cpu", *devices]:
        output = run(executable, backend, enabled=backend in devices)
        assert output.splitlines()[1:] == [
            "64 correct clean marks in 2 passes, reused false",
            "4096 correct damaged marks in 2 passes, reused true",
        ], output
        print(output.strip())
    run(driver, "build", "--sdk-only", "-O", *LOUPE, "-o", executable, log="loupe")
    for backend in ["cpu", *devices]:
        output = run(executable, backend, enabled=backend in devices)
        lines = output.splitlines()
        assert len(lines) == 5 and lines[0].startswith(backend + " on "), output
        assert lines[1] == "32768 subpixels in 3 passes, reused true", output
        # Each pixel in the 128 masks uses 25 samples and four border
        # flags. Only the four subpixels and one status word per batch return.
        cells = 128 * 8 * 8
        up, down = (0, 0) if backend == "cpu" else (4 * (cells * 29 + 1), 4 * (cells * 4 + 1))
        assert lines[-1] == f"uploaded {up} bytes, downloaded {down} bytes", output
        print(output.strip())
    print("Verified compiler-only checks, offline links, strict selection and identical ordinary binaries")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", type=Path, default=ROOT / "build/standalone-sdk")
    parser.add_argument("--sdk", type=Path, default=SDK)
    parser.add_argument("--trace", action="store_true", help="check build and CPU dependencies with strace")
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
