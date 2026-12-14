# SPDX-License-Identifier: GPL-3.0-only
"""Exercise a package-only upgrade of an existing kit without Cargo."""

import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from portable_sdk import ROOT, SUFFIX, check_directory_reader, check_file_metadata, check_target


DEPENDENCIES = {"gzip": "flate2", "clock_metrics": "libc", "pressure_metrics": "libc",
                "directory_reader": "libc", "file_metadata": "chrono"}


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def exercise(source, work, bindings, sdk_root=None):
    binding = bindings[0]
    dependency = DEPENDENCIES[binding]
    tool = ROOT / "tools/extend_portable_sdk.py"
    output = work / "extended kit"
    root = sdk_root or source
    original = {p: digest(p) for p in root.rglob("sdk.version")}
    assert original
    env = dict(os.environ, CARGO_NET_OFFLINE="true", CARGO_HOME=str(work / "no-cargo"))
    for name in ("RUSTV_TARGET_DIR", "RUSTV_INCREMENTAL_DIR"):
        env.pop(name, None)
    setup = env.copy()
    if (source / "toolchain").is_dir():
        setup["PATH"] = ""

    def run(package, destination, error=None, sdk=source, extra=(), packs=sdk_root):
        command = [sys.executable, tool, "--sdk", sdk, "--output", destination]
        if packs is not None:
            command.extend(["--sdk-root", packs])
        for name in (package, *extra):
            command.extend(["--package", name])
        result = subprocess.run(command, cwd=work, env=setup, text=True, capture_output=True, timeout=240)
        if error:
            assert result.returncode != 0 and error in result.stderr, result.stderr
        else:
            assert result.returncode == 0, result.stderr

    run(binding, source, "new output")
    run(binding, source / "nested", "new output")
    if sdk_root:
        run(binding, sdk_root / "nested", "new output")
    run("../" + binding, output, "invalid package")
    run("sqlite", output, "normal SDK build")
    assert not output.exists()
    run(binding, output, extra=bindings[1:])
    assert not (work / "no-cargo").exists()
    drivers = output
    flags = []
    if sdk_root:
        drivers = source
        flags = ["--sdk-root", output]
        assert not (output / "toolchain").exists()
        for notice in ("LICENSE", "runtime-notices/zig-version.txt", "rust-notices/COPYRIGHT.html"):
            if (root / notice).is_file():
                assert digest(root / notice) == digest(output / notice)
    for file, checksum in original.items():
        assert digest(file) == checksum
        manifest = output / file.relative_to(root)
        lines = manifest.read_text(encoding="utf-8").splitlines()
        target = next(s.split()[1] for s in lines if s.startswith("target: "))
        host = next(s.split()[1] for s in lines if s.startswith("host: "))
        expected = file.read_text(encoding="utf-8").splitlines()
        for name in bindings:
            rlib = f"packages/lib{name}.rlib"
            expected.append(f"{digest(manifest.parent / rlib)}  {rlib}")
            assert not (file.parent / rlib).exists()
        assert lines == expected
        for name in bindings:
            for driver in ("rustv0", "rustv1"):
                program = work / ("roundtrip.exe" if "-windows-" in target else "roundtrip")
                subprocess.run([drivers / (driver + SUFFIX), "build", "--sdk-only", *flags, "--target", target,
                                ROOT / f"tests/{name}.rv", "-o", program], cwd=work, env=env,
                               timeout=180, check=True)
                check_target(program, target)
                if host == target:
                    if name == "directory_reader":
                        check_directory_reader(program, work)
                    elif name == "file_metadata":
                        check_file_metadata(program, work)
                    else:
                        subprocess.run([program], cwd=work, check=True, timeout=20)
    # Simulate a damaged SDK on a private copy. No partial output is published.
    reject = work / "incomplete"
    run(binding, reject, "already installed", sdk=drivers, extra=bindings[1:],
        packs=output if sdk_root else None)
    assert not reject.exists()
    if sdk_root:
        # The driver must reject a broken pack before the extension tool writes anything.
        manifest = next(output.rglob("sdk.version"))
        (manifest.parent / "librustv_std.rlib").unlink()
        run(binding, reject, "librustv_std.rlib", packs=output)
        assert not reject.exists() and not list(work.glob(".extended-*"))
        print(f"extended {len(original)} external packs with {bindings} and checked both compilers")
        return
    damaged = work / "incompatible"
    damaged.mkdir()
    shutil.copy2(source / ("rustv1" + SUFFIX), damaged)
    shutil.copy2(source / "VERSION", damaged)
    (damaged / "sdk.version").write_text("portable\ntarget: unknown\n", encoding="utf-8")
    # Select the real host backend without copying another toolchain.
    setup["PATH"] = str(source / "toolchain/rust/bin") + os.pathsep + env.get("PATH", "")
    run(binding, reject, "incompatible", sdk=damaged)
    identity = subprocess.check_output(["rustc", "-vV"], env=setup, text=True)
    (damaged / "sdk.version").write_text(identity + "target: fixture\nportable\n", encoding="utf-8")
    (damaged / "VERSION").write_text("0.0.0-unsupported\n", encoding="utf-8")
    run(binding, reject, "does not support SDK version", sdk=damaged)
    (damaged / "VERSION").write_text("0.0.2\n", encoding="utf-8")
    run(binding, reject, f"exactly one precompiled {dependency}", sdk=damaged)
    deps = damaged / "stdlib-deps"
    deps.mkdir()
    (deps / f"lib{dependency}-one.rlib").touch()
    if binding in ("pressure_metrics", "file_metadata", "directory_reader"):
        run(binding, reject, "exactly one precompiled rustv_std", sdk=damaged)
    (deps / f"lib{dependency}-two.rlib").touch()
    run(binding, reject, f"exactly one precompiled {dependency}", sdk=damaged)
    assert not reject.exists()
    assert not list(work.glob(".extended-*"))
    print(f"extended {len(original)} target packs with {bindings} and checked both compilers")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sdk", type=Path, help="portable host kit")
    parser.add_argument("--sdk-root", type=Path, help="extend these external packs with the host kit")
    parser.add_argument("--package", action="append", choices=tuple(DEPENDENCIES),
                        help="repeat to install several packages together (default: gzip)")
    args = parser.parse_args()
    if args.package and len(set(args.package)) != len(args.package):
        parser.error("select each package once")
    with tempfile.TemporaryDirectory(prefix="RustV extend ") as directory:
        exercise(args.sdk.resolve(), Path(directory), args.package or ["gzip"],
                 args.sdk_root.resolve() if args.sdk_root else None)
