# SPDX-License-Identifier: GPL-3.0-only
"""Exercise a prepared portable SDK. Run binaries only on a matching host."""

import hashlib
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[1]
SUFFIX = ".exe" if os.name == "nt" else ""


def check_cache_entry(entry, program):
    """Read v1 independently of the driver on both Unix and Windows hosts."""
    blob = entry.read_bytes()
    mode = program.stat().st_mode & 0o777 if os.name == "posix" else 0
    assert blob[64:68] == mode.to_bytes(4, "little")
    assert blob[68:] == program.read_bytes()
    assert blob[32:64] == hashlib.sha256(blob[64:]).digest()
    return blob


def check_target(program, target):
    """Catch accidental host links even if the full set of host rlibs is installed."""
    arch = target.split("-")[0]
    with program.open("rb") as binary:
        header = binary.read(64)
        assert len(header) == 64
        if target.endswith("-apple-darwin") and arch in ("x86_64", "aarch64"):
            cpu = {"x86_64": 0x01000007, "aarch64": 0x0100000C}[arch]
            assert struct.unpack_from("<II", header) == (0xFEEDFACF, cpu)
        elif target.endswith("-unknown-linux-gnu") and arch in ("x86_64", "aarch64"):
            assert header[:6] == b"\x7fELF\x02\x01"
            assert struct.unpack_from("<H", header, 18)[0] == {"x86_64": 62, "aarch64": 183}[arch]
        elif "-pc-windows-" in target and arch in ("x86_64", "aarch64"):
            assert header[:2] == b"MZ"
            binary.seek(struct.unpack_from("<I", header, 60)[0])
            assert binary.read(6) == b"PE\0\0" + struct.pack("<H", {"x86_64": 0x8664, "aarch64": 0xAA64}[arch])


def exercise(sdk):
    lines = (sdk / "sdk.version").read_text(encoding="utf-8").splitlines()
    assert "portable" in lines
    host = next(line.split()[1] for line in lines if line.startswith("host: "))
    target = next(line.split()[1] for line in lines if line.startswith("target: "))
    for stage in ("rustv0", "rustv1"):
        driver = sdk / (stage + SUFFIX)
        with tempfile.TemporaryDirectory(prefix="rustv port ") as directory:
            work = Path(directory)
            program = work / ("app.exe" if "-windows-" in target else "app")
            for case in ("byte_runs.rv", "regex_time.rv"):
                subprocess.run([driver, "build", ROOT / "tests" / case, "-o", program],
                               cwd=work, check=True, timeout=120)
                check_target(program, target)
                if host == target:
                    subprocess.run([program], cwd=work, check=True, timeout=15)
            project = work / "song"
            subprocess.run([driver, "new", "--lantern", "--template", "garden", project],
                           cwd=work, check=True, timeout=15)
            subprocess.run([driver, "check", project], cwd=work, check=True, timeout=120)
            if (sdk / "site/compiled").is_dir():
                html = work / "song.html"
                subprocess.run([driver, "web", "--playground", project, "-o", html],
                               cwd=work, check=True, timeout=120)
                assert html.is_file() and html.stat().st_size > 100_000
            for package in ("host_metrics", "gzip"):
                if not (sdk / f"packages/lib{package}.rlib").exists():
                    continue
                subprocess.run([driver, "build", "--sdk-only", ROOT / f"tests/{package}.rv",
                                "-o", program], cwd=work, check=True, timeout=120)
                check_target(program, target)
                if host == target:
                    subprocess.run([program], cwd=work, check=True, timeout=15)
            before = program.read_bytes()
            rejected = work / "unsupported.rv"
            for item in ("std http", "std git", "std audio", "rust url"):
                rejected.write_text(f"use {item};\nfn main() {{}}\n", encoding="utf-8")
                result = subprocess.run([driver, "build", rejected, "-o", program],
                                        cwd=work, capture_output=True, text=True, timeout=15)
                assert result.returncode != 0 and "portable SDK" in result.stderr, result.stderr
                assert before == program.read_bytes()
                assert not (work / ".rustv").exists()
    print(f"{target} passed ({'executed' if host == target else 'cross-linked'})")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit("usage: python3 tests/portable_sdk.py SDK [SDK ...]")
    for path in sys.argv[1:]:
        exercise(Path(path).resolve())
