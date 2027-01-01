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
CHECKS = ROOT / "tests/programs/compute/tensors.rv"


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def verify_trace(path, name):
    observed = path.read_text(errors="replace")
    assert not re.search(r'openat\(.*(/dev/dri/|libvulkan|libcuda\.|libOpenCL|'
                         r'libshaderc|\.spv"|/icd.d/|absent.json)|'
                         r'execve\("([^"]*/)?(cargo|glslc|nvcc|glslangValidator|llvm-spirv[^"]*|clang-\d+)"',
                         observed, re.IGNORECASE), name
    if name == "application":
        assert "libcompute.rlib" in observed
    if name in ("plain", "editor"):
        assert "libcompute.rlib" not in observed and "libsdl3_sys.rlib" not in observed


def check(base, devices, trace, work, sdk):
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

    def run(*command, enabled=False, fail=False, log=None):
        args = list(command)
        if trace and log:
            path = work / (log + ".log")
            args = ["strace", "-f", "-qq", "-s", "2048", "-e", "trace=openat,execve", "-o", path, *args]
        process = subprocess.run(args, cwd=work, env=env if enabled else offline, text=True,
                                 capture_output=True, timeout=180)
        passed = process.returncode > 0 if fail else process.returncode == 0
        assert passed, (command, process.returncode, process.stdout, process.stderr)
        if trace and log:
            verify_trace(path, log)
        return process.stderr if fail else process.stdout

    run(isolated / "rustv", "check", "--fast", EXAMPLE, log="editor")
    assert "E0308" in run(isolated / "rustv", "check", "--fast", invalid, fail=True)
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
    for backend in ("vulkan", "opencl"):
        failure = run(executable, backend, fail=True)
        assert backend in failure.lower() and "panicked" not in failure, failure

    run(driver, "build", "--sdk-only", "-O", CHECKS, "-o", executable)
    for backend in ["auto", "cpu", *devices]:
        expected = "cpu" if backend == "auto" else backend
        output = run(executable, backend, enabled=backend in devices)
        assert output.startswith(f"passed {expected} on "), output
        print(output.strip())
    print("Verified compiler-only checks, offline links, strict selection and identical ordinary binaries")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", type=Path, default=ROOT / "build/standalone-sdk")
    parser.add_argument("--sdk", type=Path, default=SDK)
    parser.add_argument("--trace", action="store_true", help="check build and CPU dependencies with strace")
    parser.add_argument("devices", nargs="*", metavar="vulkan|opencl|opencl-cpu")
    args = parser.parse_args()
    if args.trace and not shutil.which("strace"):
        parser.error("--trace requires strace")
    with tempfile.TemporaryDirectory(prefix="RustV compute ") as tmp:
        check(args.base.resolve(), args.devices, args.trace, Path(tmp), args.sdk.resolve())


if __name__ == "__main__":
    main()
