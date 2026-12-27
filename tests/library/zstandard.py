# SPDX-License-Identifier: GPL-3.0-only
"""Exercise streaming Zstandard across independently implemented codecs."""

import os
from pathlib import Path
import random
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
BUILD = ROOT / "build"


def examples():
    yield b""
    yield b"a" * 131072
    yield b"".join(f'{{"index":{i},"message":"data {i % 41}"}}\n'.encode() for i in range(19000))
    rng = random.Random(31)
    noise = rng.randbytes(123457)
    yield noise + b"!".join([noise, noise[::-1], noise] * 2)
    yield bytes(rng.choices(range(19), weights=range(1, 20), k=400013))


def exchange(directory, binary, program):
    for plain in examples():
        source = directory / "plain"
        source.write_bytes(plain)
        for level in (1, 5, 12, 19):
            subprocess.run([program, "-q", "-f", "--check", f"-{level}", source,
                            "-o", directory / f"input-{level}"], check=True, timeout=60)
        subprocess.run([binary, "--ignored", "reference_frames"], cwd=directory,
                       check=True, timeout=60)
        for name in ("written-1", "written-3", "page"):
            output = subprocess.check_output([program, "-qdc", directory / name],
                                             timeout=60)
            assert output == plain


with tempfile.TemporaryDirectory(dir=BUILD) as tmp:
    work = Path(tmp)
    exe = work / ("zstandard.exe" if os.name == "nt" else "zstandard")
    env = dict(os.environ, RUSTV_CORE_DIR=str(BUILD))
    source = work / "zstandard_tests.rs"
    importer = BUILD / ("rustv-import.exe" if os.name == "nt" else "rustv-import")
    with source.open("wb") as output:
        subprocess.run([importer, "--project", "lower", ROOT / "tests/programs/formats/zstandard.rv"],
                       stdout=output, check=True, cwd=ROOT, timeout=60)
    subprocess.run(["rustc", "--edition=2021", "--test", "-O", "-C", "overflow-checks=yes",
                    source, "-o", exe], env=env, check=True, timeout=180)
    subprocess.run([exe], cwd=work, check=True, timeout=60)
    if program := shutil.which("zstd"):
        exchange(work, exe, program)
        print("RustV and zstd exchanged raw, repeated, compressed and multi-block frames")
    else:
        print("Install zstd to also compare both implementations")
