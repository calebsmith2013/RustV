# SPDX-License-Identifier: GPL-3.0-only
"""Compare the SDK codec with independent gzip and DEFLATE readers."""
import gzip
import os
from pathlib import Path
import random
import struct
import subprocess
import tempfile
import zlib

ROOT = Path(__file__).resolve().parents[2]


def member(plain, payload, optional=False):
    header = bytes([31, 139, 8, 31 if optional else 0]) + bytes(6)
    if optional:
        header += b"\x04\x00AB\x00\x00name.txt\x00a comment\x00"
        header += struct.pack("<H", zlib.crc32(header) & 65535)
    return header + payload + struct.pack("<II", zlib.crc32(plain), len(plain))


def deflate(data, level=6, strategy=zlib.Z_DEFAULT_STRATEGY, split=False):
    codec = zlib.compressobj(level, zlib.DEFLATED, -15, strategy=strategy)
    start = b""
    if split:
        mid = len(data) // 2
        start = codec.compress(data[:mid]) + codec.flush(zlib.Z_SYNC_FLUSH)
        data = data[mid:]
    return start + codec.compress(data) + codec.flush()


with tempfile.TemporaryDirectory(prefix="gzip codec ", dir=ROOT / "build") as directory:
    work = Path(directory)
    exe = work / ("check.exe" if os.name == "nt" else "check")
    plain = bytes(range(256)) * 281 + b"alphabet" * 8192 + random.Random(20).randbytes(2700)
    (work / "plain").write_bytes(plain)
    coded = deflate(plain)
    assert (coded[0] >> 1) & 3 == 2
    (work / "dynamic").write_bytes(member(plain, coded))
    (work / "fixed").write_bytes(member(plain, deflate(plain, strategy=zlib.Z_FIXED)))
    (work / "stored").write_bytes(member(plain, deflate(plain, 0)))
    (work / "mixed").write_bytes(member(plain, deflate(plain, split=True)))
    for name in ("stored", "fixed", "dynamic", "mixed"):
        payload = (work / name).read_bytes()[10:-8]
        assert zlib.decompress(payload, -15) == plain
        (work / f"raw-{name}").write_bytes(payload)
    (work / "optional").write_bytes(member(plain, coded, optional=True))
    (work / "members").write_bytes(
        gzip.compress(plain[:17]) + gzip.compress(b"") + gzip.compress(plain[17:]))
    (work / "tiny").write_bytes(member(b"abc", deflate(b"abc"), optional=True))
    (work / "cross").write_bytes(gzip.compress(b"aaa") + member(b"aaa", bytes([3, 2, 0])))
    env = dict(os.environ, RUSTV_CORE_DIR=str(ROOT / "build"))
    source = work / "compression_tests.rs"
    importer = ROOT / "build" / ("rustv-import.exe" if os.name == "nt" else "rustv-import")
    with source.open("wb") as output:
        subprocess.run([importer, "--project", "lower", ROOT / "tests/programs/formats/compression.rv"],
                       stdout=output, check=True, cwd=ROOT, timeout=60)
    subprocess.run(["rustc", "--edition=2021", "--test", "-O", "-C", "overflow-checks=yes",
                    source, "-o", exe], env=env, check=True, timeout=180)
    subprocess.run([exe], cwd=work, check=True, timeout=30)
    for level in range(10):
        data = (work / f"level-{level}").read_bytes()
        assert data[:8] == bytes([31, 139, 8, 0, 0, 0, 0, 0])
        assert gzip.decompress(data) == plain
        assert zlib.decompress(data[10:-8], -15) == plain
        decoder = zlib.decompressobj(-15)
        assert decoder.decompress((work / f"raw-{level}").read_bytes()) == plain
        assert decoder.eof and not decoder.unused_data and not decoder.unconsumed_tail

print("RustV and zlib exchanged raw DEFLATE streams and gzip members at levels 0 through 9")
