# SPDX-License-Identifier: GPL-3.0-only
"""Verify a portable SDK after moving it, with no external tools on PATH."""

import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from portable_sdk import ROOT, SUFFIX, check_profile, check_target


def check_pack(pack):
    lines = (pack / "sdk.version").read_text(encoding="utf-8").splitlines()
    assert "prebuilt-runtime" in lines
    target = next(line.split()[1] for line in lines if line.startswith("target: "))
    host = next(line.split()[1] for line in lines if line.startswith("host: "))
    assert not (pack / (target + "-cc" + SUFFIX)).exists()
    tracked = {}
    for line in lines:
        digest, _, path = line.partition("  ")
        if path.startswith("runtime/"):
            tracked[path] = digest
    actual = {p.relative_to(pack).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
              for p in pack.glob("runtime/*")}
    assert tracked == actual
    if "linux" in target:
        assert "runtime/Scrt1.o" in actual and "runtime/libc.so" in actual
    if "windows" in target:
        assert "runtime/crt2.obj" in actual and "runtime/windows-lld" + SUFFIX in actual
    return target, host


def exercise(sdk, work):
    if (sdk / "targets").is_dir():
        info = dict(check_pack(pack) for pack in (sdk / "targets").iterdir())
    else:
        info = dict([check_pack(sdk)])
    assert info and not (sdk / "toolchain/zig").exists()
    if any(not t.endswith("-apple-darwin") for t in info):
        assert (sdk / "runtime-notices/zig-version.txt").read_text(encoding="utf-8").strip()
    env = dict(os.environ, PATH="", CARGO_HOME=str(work / "no-cargo"),
               CARGO_NET_OFFLINE="true", ZIG=str(work / "no-zig"),
               ZIG_GLOBAL_CACHE_DIR=str(work / "zig-cache"))
    env.pop("RUSTV_TARGET_DIR", None)
    env.pop("RUSTV_INCREMENTAL_DIR", None)
    for target in info:
        env.pop("CARGO_TARGET_" + target.upper().replace("-", "_") + "_LINKER", None)
    if any(target.endswith("-apple-darwin") for target in info) and not env.get("SDKROOT"):
        env["SDKROOT"] = subprocess.check_output(
            ["xcrun", "--sdk", "macosx", "--show-sdk-path"], text=True).strip()
    for stage in ("rustv0", "rustv1"):
        out = work / (stage + " targets")
        driver = sdk / (stage + SUFFIX)
        if sys.platform == "darwin":
            shortcut = work / (stage + " shortcut")
            shortcut.symlink_to(driver)
            driver = shortcut
        has_host = any(target == host for target, host in info.items())
        packs = [sdk / "targets" / target for target in info] if (sdk / "targets").is_dir() else [sdk]
        check_profile(driver, packs, work, env)
        for flags in (["--quick"], []):
            check = subprocess.run([driver, "doctor", *flags], cwd=work,
                                   env=dict(env, RUSTV_TARGET_DIR=str(work / "absent")),
                                   text=True, capture_output=True, timeout=240)
            assert check.returncode == 0, (check.stdout, check.stderr)
            assert check.stdout.count("prebuilt runtime and LLD") == len(info)
            assert ("compile, link and run" in check.stdout) == (has_host and not flags)
            assert ("no host target" in check.stdout) == (not has_host and not flags)
        for name in ("byte_runs", "regex_time"):
            subprocess.run([driver, "build", "--all-targets", "--out-dir", out,
                            ROOT / "tests" / (name + ".rv"), "-o", name],
                           cwd=work, env=env, check=True, timeout=240, stdout=subprocess.DEVNULL)
            for target, host in info.items():
                program = out / target / (name + (".exe" if "-windows-" in target else ""))
                check_target(program, target)
                if host == target:
                    subprocess.run([program], env=env, cwd=work, timeout=20, check=True)
        print(f"{stage} linked two fixtures for {len(info)} targets with PATH empty")
    assert not (work / "zig-cache").exists()
    assert not (work / "no-cargo").exists()


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: python3 tests/prebuilt_runtime.py SDK")
    with tempfile.TemporaryDirectory(prefix="prebuilt runtime ") as path:
        exercise(Path(sys.argv[1]).resolve(), Path(path))
