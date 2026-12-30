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


DEPENDENCIES = {"gzip": "rustv_std", "clock_metrics": None, "pressure_metrics": "rustv_std",
                "directory_reader": "rustv_std", "file_metadata": "rustv_std",
                "sqlite_store": "libsqlite3_sys"}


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
        for notice in ("LICENSE", "RUNTIME-EXCEPTION.md", "CREDITS.md",
                       "runtime-notices/zig-version.txt", "rust-notices/COPYRIGHT.html"):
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
            if (name == "pressure_metrics" and "-linux-" in target and
                    (file.parent / "VERSION").read_text(encoding="utf-8").strip() == "0.0.2"):
                helper = "stdlib-deps/librustv_linux-002.rlib"
                assert not (file.parent / helper).exists()
                expected.append(f"{digest(manifest.parent / helper)}  {helper}")
            if (name == "sqlite_store" and
                    (file.parent / "VERSION").read_text(encoding="utf-8").strip() == "0.0.2"):
                for library in ("rustv_sqlite", "rustv_temp"):
                    helper = f"stdlib-deps/lib{library}-002.rlib"
                    assert not (file.parent / helper).exists()
                    expected.append(f"{digest(manifest.parent / helper)}  {helper}")
            rlib = f"packages/lib{name}.rlib"
            expected.append(f"{digest(manifest.parent / rlib)}  {rlib}")
            assert not (file.parent / rlib).exists()
        assert lines == expected
        for name in bindings:
            for driver in ("rustv0", "rustv1"):
                program = work / ("roundtrip.exe" if "-windows-" in target else "roundtrip")
                source_file = ROOT / f"tests/programs/packages/{name}.rv"
                if name == "sqlite_store":
                    guide = (ROOT / "docs/api/sqlite_store.md").read_text(encoding="utf-8")
                    source_file = work / "counter.rv"
                    source_file.write_text(guide.split("```rustv\n", 1)[1].split("```", 1)[0],
                                           encoding="utf-8")
                subprocess.run([drivers / (driver + SUFFIX), "build", "--sdk-only", *flags, "--target", target,
                                source_file, "-o", program], cwd=work, env=env,
                               timeout=180, check=True)
                check_target(program, target)
                if host == target:
                    if name == "sqlite_store":
                        database = work / f"counter-{driver}-{target}.sqlite"
                        run_counter = [program, database]
                        assert subprocess.check_output(run_counter, cwd=work, text=True, timeout=20) == "1\n"
                        before = digest(database)
                        repeat = subprocess.run(run_counter, cwd=work, timeout=20, capture_output=True)
                        assert repeat.returncode == 1 and repeat.stderr and digest(database) == before
                    elif name == "directory_reader":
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
    def target(triple):
        (damaged / "sdk.version").write_text(identity + f"target: {triple}\nportable\n", encoding="utf-8")

    target("x86_64-unknown-linux-gnu")
    (damaged / "VERSION").write_text("0.0.0-unsupported\n", encoding="utf-8")
    run(binding, reject, "does not support SDK version", sdk=damaged)
    (damaged / "VERSION").write_text("0.0.2\n", encoding="utf-8")
    if dependency is None:
        # The clock probe uses the system ABI directly. Build the library
        # without any precompiled dependencies, even in a legacy kit.
        host = next(line[6:] for line in identity.splitlines() if line.startswith("host: "))
        target(host)
        standalone = work / "standalone"
        run(binding, standalone, sdk=damaged)
        assert (standalone / "packages/libclock_metrics.rlib").is_file()
        assert not reject.exists() and not list(work.glob(".extended-*"))
        print(f"extended {len(original)} target packs and built the clock reader without precompiled libraries")
        return
    if binding in ("directory_reader", "pressure_metrics"):
        target("x86_64-pc-windows-msvc")
        run(binding, reject, "exactly one precompiled rustv_std", sdk=damaged)
        target("aarch64-apple-darwin")
        run(binding, reject, "exactly one precompiled rustv_std", sdk=damaged)
        target("x86_64-unknown-linux-gnu")
    run(binding, reject, f"exactly one precompiled {dependency}", sdk=damaged)
    deps = damaged / "stdlib-deps"
    deps.mkdir()
    # rustv_std must come from the kit root. Hashed copies in the
    # dependency directory cannot substitute for its public runtime.
    (deps / f"lib{dependency}-one.rlib").touch()
    if binding == "sqlite_store":
        (deps / "librustv_modules-stale.rlib").touch()
        run(binding, reject, "exactly one precompiled rustv_modules", sdk=damaged)
        (damaged / "librustv_modules.rlib").touch()
    if binding in ("pressure_metrics", "directory_reader", "sqlite_store"):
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
