"""Exercise native PNG decoding with independently constructed images."""
import binascii
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import zlib

ROOT = Path(__file__).resolve().parents[2]


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", binascii.crc32(kind + data))


def fixture(color, samples, **kwargs):
    header = struct.pack(">IIBBBBB", 2, 1, 8, color, 0, 0, 0)
    compressor = zlib.compressobj(level=kwargs.get("level", 6), strategy=kwargs.get("strategy", 0))
    encoded = compressor.compress(b"\0" + samples) + compressor.flush()
    if kwargs.get("bad_adler"):
        encoded = encoded[:-1] + bytes([encoded[-1] ^ 1])
    fields = [chunk(b"IHDR", header)]
    if "palette" in kwargs:
        fields.append(chunk(b"PLTE", kwargs["palette"]))
    if "alpha" in kwargs:
        fields.append(chunk(b"tRNS", kwargs["alpha"]))
    fields.extend([chunk(b"IDAT", encoded[:3]), chunk(b"IDAT", encoded[3:]), chunk(b"IEND", b"")])
    return b"\x89PNG\r\n\x1a\n" + b"".join(fields)


subprocess.run(["make", "-s", "build/texture_pixels.rs", "build/runtime_texture_adapter.rs",
                "build/texture_png.rs", "build/runtime_png_adapter.rs",
                "build/tests/media/png_decode.rs"], cwd=ROOT, check=True)
with tempfile.TemporaryDirectory(dir=ROOT / "build") as tmp:
    exe = Path(tmp) / "decode"
    subprocess.run(["rustc", "--edition=2021", ROOT / "build/tests/media/png_decode.rs", "-o", exe],
                   env=dict(os.environ, RUSTV_CORE_DIR=str(ROOT / "build")), check=True)
    cases = [
        (0, b"ab", dict(alpha=b"\0b", level=0), b"aaa\xffbbb\0"),
        (2, b"abcdef", dict(alpha=b"\0d\0e\0f", strategy=zlib.Z_FIXED), b"abc\xffdef\0"),
        (3, b"\1\0", dict(palette=b"abcdef", alpha=b"\x80"), b"def\xffabc\x80"),
        (4, b"a\0b\xff", {}, b"aaa\0bbb\xff"),
        (6, b"abcdEFGH", {}, b"abcdEFGH"),
    ]
    for color, samples, options, expected in cases:
        assert subprocess.check_output([exe], input=fixture(color, samples, **options)) == expected
        data = subprocess.check_output([exe, "--encode"], input=fixture(color, samples, **options))
        pos = 8
        payload = bytearray()
        while pos < len(data):
            length, kind = struct.unpack_from(">I4s", data, pos)
            body = data[pos+8:pos+8+length]
            assert chunk(kind, body) == data[pos:pos+12+length]
            if kind == b"IDAT":
                payload.extend(body)
            pos += 12 + length
        assert zlib.decompress(payload) == bytes([0]) + expected
    good = fixture(6, b"12345678")
    for malformed in [good[:-1], good[:-1]+bytes([good[-1]^1]), fixture(6,b"short"),
                      fixture(6,b"123456789"), fixture(6,b"12345678",bad_adler=True),
                      fixture(3,b"\1\0",palette=b"abc")]:
        result = subprocess.run([exe], input=malformed, capture_output=True)
        assert result.returncode == 1, result
    print("5 color formats and 6 malformed PNG cases passed")

    # Construct pass data from source coordinates. Every pass restarts its filters.
    formats = {0: [1, 2, 4, 8, 16], 2: [8, 16], 3: [1, 2, 4, 8], 4: [8, 16], 6: [8, 16]}
    for color, depths in formats.items():
        channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[color]
        for depth in depths:
            limit = 1 << depth
            for width, height in [(1, 1), (11, 13)]:
                for interlace in [0, 1]:
                    def samples(x, y):
                        return [(23*x+11*y+79*c+257*x*y) % limit for c in range(channels)]

                    palette = bytes(i % 256 for i in range(3*limit)) if color == 3 else b""
                    key = samples(0, 0)
                    expected = bytearray()
                    for y in range(height):
                        for x in range(width):
                            raw = samples(x, y)
                            v = [s >> 8 if depth == 16 else s*255//(limit-1) for s in raw]
                            if color == 3:
                                i = raw[0]*3
                                pixel = [*palette[i:i+3], 255]
                            elif color == 0:
                                pixel = [v[0]]*3 + [0 if raw == key else 255]
                            elif color == 2:
                                pixel = v + [0 if raw == key else 255]
                            elif color == 4:
                                pixel = [v[0]]*3 + [v[1]]
                            else:
                                pixel = v
                            expected.extend(pixel)

                    passes = [(0,0,8,8),(4,0,8,8),(0,4,4,8),(2,0,4,4),(0,2,2,4),(1,0,2,2),(0,1,1,2)]
                    raster = bytearray()
                    for ox, oy, dx, dy in passes if interlace else [(0,0,1,1)]:
                        if ox >= width:
                            continue
                        previous = b""
                        for y in range(oy,height,dy):
                            values = [n for x in range(ox,width,dx) for n in samples(x,y)]
                            bits = "".join(format(n, f"0{depth}b") for n in values)
                            bits += "0" * (-len(bits) % 8)
                            row = bytes(int(bits[i:i+8],2) for i in range(0,len(bits),8))
                            raster.append(2)
                            raster.extend((a-b)%256 for a,b in zip(row, previous or bytes(len(row))))
                            previous = row
                    hdr = struct.pack(">IIBBBBB",width,height,depth,color,0,0,interlace)
                    fields = [chunk(b"IHDR",hdr)]
                    if palette:
                        fields.append(chunk(b"PLTE",palette))
                    if color in (0, 2):
                        fields.append(chunk(b"tRNS",b"".join(struct.pack(">H",s) for s in key)))
                    fields.extend([chunk(b"IDAT",zlib.compress(raster)),chunk(b"IEND",b"")])
                    data = b"\x89PNG\r\n\x1a\n" + b"".join(fields)
                    assert subprocess.check_output([exe], input=data) == expected, (color,depth,width,interlace)
    print("60 depth, color, size, and interlace combinations matched the expected RGBA bytes")


    # Compare the entire texture writer with an independent unfiltered,
    # stored-block encoder, including a block ending inside a pixel.
    def stored(head, rows):
        output = bytearray(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", b"\x78\x01"))
        for start in range(0, len(rows), 65535):
            block = rows[start:start+65535]
            n = len(block)
            body = struct.pack("<BHH", start + n == len(rows), n, n ^ 65535) + block
            output.extend(chunk(b"IDAT", body))
        output.extend(chunk(b"IDAT", struct.pack(">I", zlib.adler32(rows))))
        output.extend(chunk(b"IEND", b""))
        return bytes(output)

    for channels, w, h in [(3, 28, 770), (3, 28, 771), (3, 28, 772),
                           (4, 64, 254), (4, 64, 255), (4, 64, 256), (4, 16384, 4)]:
        kind = 2 if channels == 3 else 6
        head = struct.pack(">IIBBBBB", w, h, 8, kind, 0, 0, 0)
        rows = b"".join(b"\0" + bytes((19*x + y) % 256 for x in range(channels*w)) for y in range(h))
        raw = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head)
        data = raw + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")
        assert subprocess.check_output([exe, "--encode"], input=data) == stored(head, rows), (channels, w, h)
    # An all-opaque RGBA file round trips through an RGB texture.
    opaque = fixture(6, b"abc\xffdef\xff")
    rgb = struct.pack(">IIBBBBB", 2, 1, 8, 2, 0, 0, 0)
    assert subprocess.check_output([exe, "--encode"], input=opaque) == stored(rgb, b"\0abcdef")

    def reject(file, reason):
        result = subprocess.run([exe], input=file, capture_output=True)
        assert result.returncode == 1 and reason in result.stderr, (result, reason)

    reject(good[1:], b"invalid PNG signature")
    reject(good[:-1], b"truncated PNG chunk")
    reject(good + b"x", b"unknown or invalid critical PNG chunk")
    reject(good[:29] + bytes([good[29] ^ 1]) + good[30:], b"invalid PNG CRC")
    reject(fixture(6, b"12345678", bad_adler=True), b"invalid zlib checksum")
    reject(fixture(3, b"\1\0", palette=b"abc"), b"PNG palette index out of bounds")
    for w, h in [(0, 1), (1, 16385), (16385, 1), (8192, 8193)]:
        bad = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
        reject(good[:8] + chunk(b"IHDR", bad) + good[33:], b"invalid PNG dimensions")
    # Valid chunk checksums let damaged compressed blocks reach the
    # shared inflater. Keep its public texture diagnostics specific.
    streams = {
        "": b"truncated deflate stream",
        "07": b"reserved deflate block",
        "0100000000": b"invalid stored block",
        "0300": b"incorrect deflate length",
        "05000000": b"incomplete deflate tree",
        "030200": b"invalid deflate copy",
        "1b0300": b"invalid or oversized deflate output",
        "03fe0000": b"invalid deflate distance",
    }
    for body, reason in streams.items():
        stream = bytes.fromhex("7801" + body + "00000000")
        reject(good[:33] + chunk(b"IDAT", stream) + chunk(b"IEND", b""), reason)
    print("Stored-block boundaries, opaque textures and rejected PNG files passed")
