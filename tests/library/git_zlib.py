# SPDX-License-Identifier: GPL-3.0-only
"""Compare the private Git and SSH stream ABI with an independent zlib."""
from ctypes import CDLL, POINTER, Structure, c_uint32, c_uint64, c_ubyte
import os
from pathlib import Path
import random
import subprocess
import sys
import tempfile
import zlib

BUILD = Path(__file__).resolve().parents[2] / "build"


class Result(Structure):
    _fields_ = [(name, c_uint64) for name in ("status", "used", "written")]


class Stream:
    def __init__(self, library, mode):
        self.library = library
        self.mode = mode
        size = library.rustv_git_zsize(mode)
        assert 0 < size <= 256 * 1024
        self.state = (c_ubyte * size)()

    def step(self, source, capacity, flush):
        dst = (c_ubyte * (capacity + 1))()
        dst[-1] = 151
        data = (c_ubyte * len(source)).from_buffer_copy(source) if source else None
        value = self.library.rustv_git_zstep(self.mode, self.state, data, len(source),
                                             dst, capacity, flush)
        assert value.used <= len(source) and value.written <= capacity
        assert dst[-1] == 151 and value.status <= 2
        return value.status, value.used, bytes(dst[:value.written])

    def exchange(self, data, chunk, capacity, flush):
        # Keep the unconsumed suffix. A single read may end mid-byte,
        # or drain a match without requiring another input byte.
        at = 0
        out = bytearray()
        while True:
            src = data[at:at + chunk]
            request = flush if at + len(src) == len(data) else 0
            status, used, written = self.step(src, capacity, request)
            at += used
            out.extend(written)
            if status == 1:
                assert flush == 2
                return bytes(out), at
            assert status == 0 and (used or written or flush == 1)
            if flush == 1 and at == len(data) and len(written) < capacity:
                return bytes(out), at
            assert used or written


def check(binary):
    lib = CDLL(binary)
    buf = POINTER(c_ubyte)
    lib.rustv_git_zsize.argtypes = [c_uint32]
    lib.rustv_git_zsize.restype = c_uint32
    lib.rustv_git_zstep.argtypes = [c_uint32, buf, buf, c_uint32, buf, c_uint32, c_uint32]
    lib.rustv_git_zstep.restype = Result
    lib.rustv_git_crc32.argtypes = [c_uint32, buf, c_uint32]
    lib.rustv_git_crc32.restype = c_uint32
    rng = random.Random(8321)
    window = rng.randbytes(32000)
    for payload in (b"", b"one", b"git pack" * 321, window * 3,
                    (b"history" * 40 + rng.randbytes(251)) * 409, rng.randbytes(131071)):
        crc = lib.rustv_git_crc32(0, None, 0)
        for at in range(0, len(payload), 997):
            block = payload[at:at + 997]
            crc = lib.rustv_git_crc32(crc, (c_ubyte * len(block)).from_buffer_copy(block), len(block))
        assert crc == zlib.crc32(payload)
        chunk, capacity = (1, 1) if len(payload) < 3000 else (997, 521)
        for level in (0, 1, 6, 9):
            stream = Stream(lib, level + 1)
            packed, used = stream.exchange(payload, chunk, capacity, 2)
            assert used == len(payload) and zlib.decompress(packed) == payload
            assert stream.step(b"", 1, 2) == (1, 0, b"")
            if level and payload.startswith(b"history"):
                assert len(packed) < len(payload) // 4
            wire = zlib.compress(payload, level)
            value, used = Stream(lib, 0).exchange(wire + b"next", chunk, capacity, 2)
            assert used == len(wire) and value == payload
            damaged = wire[:-1] + bytes([wire[-1] ^ 1])
            assert Stream(lib, 0).step(damaged, len(payload), 2)[0] == 2
            truncated = Stream(lib, 0)
            assert truncated.step(wire[:-1], len(payload) + 1, 2)[0] == 0
            assert truncated.step(wire[-1:], 0, 2) == (1, 1, b"")
    for strategy in (zlib.Z_DEFAULT_STRATEGY, zlib.Z_FIXED, zlib.Z_HUFFMAN_ONLY, zlib.Z_RLE):
        remote = zlib.compressobj(6, zlib.DEFLATED, 15, 8, strategy)
        peer = zlib.decompressobj()
        incoming = Stream(lib, 0)
        outgoing = Stream(lib, 1)
        for i in range(75):
            packet = b"same prefix" * (i + 1) + rng.randbytes(i + 1) + window[:i * 39]
            encoded = remote.compress(packet) + remote.flush(zlib.Z_PARTIAL_FLUSH)
            assert incoming.exchange(encoded, 17, 97, 1) == (packet, len(encoded))
            wire, used = outgoing.exchange(packet, 113, 127, 1)
            assert used == len(packet) and peer.decompress(wire) == packet and not peer.eof
    print("Verified Git checksums and 24 zlib streams, chunked input and 300 SSH packets in both directions")


if __name__ == "__main__":
    if len(sys.argv) == 2:
        check(sys.argv[1])
    else:
        # Load the library in a child so Windows can remove it on exit.
        with tempfile.TemporaryDirectory(dir=BUILD) as folder:
            library = Path(folder) / "streams.dll"
            subprocess.run(["rustc", "--edition=2021", "--crate-type=cdylib", "-Dunsafe-op-in-unsafe-fn",
                            "-Copt-level=2", "-Coverflow-checks=on", BUILD / "git_stream.rs", "-o", library],
                           check=True, cwd=folder, env={**os.environ, "RUSTV_CORE_DIR": str(BUILD)})
            subprocess.run([sys.executable, Path(__file__).resolve(), library], check=True, cwd=folder)
