# SPDX-License-Identifier: GPL-3.0-only
"""Construct PNG scanlines independently with Python's zlib and verify SDK output."""
import struct
import zlib

from module_examples import run

SIGNATURE = b"\x89PNG\r\n\x1a\n"
ADAM7 = [(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4),
         (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)]


def word(x):
    return struct.pack(">I", x)


def chunk(tag, data):
    return word(len(data)) + tag + data + word(zlib.crc32(tag + data))


def predict(method, row, previous, i, stride):
    left = row[i-stride] if i >= stride else 0
    above = previous[i] if previous else 0
    corner = previous[i-stride] if previous and i >= stride else 0
    target = left + above - corner
    closest = min((left, above, corner), key=lambda v: abs(v - target))
    return (0, left, above, (left + above) // 2, closest)[method]


def samples(values, depth):
    if depth == 16:
        return b"".join(struct.pack(">H", v) for v in values)
    if depth == 8:
        return bytes(values)
    out = bytearray((len(values) * depth + 7) // 8)
    for i, value in enumerate(values):
        pos = i * depth
        out[pos // 8] |= value << (8 - depth - pos % 8)
    return out


def fixture(kind, depth, interlaced, w=9, h=7):
    channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[kind]
    stride = (channels * depth + 7) // 8
    header = struct.pack(">IIBBBBB", w, h, depth, kind, 0, 0, interlaced)
    png = SIGNATURE + chunk(b"IHDR", header)
    peak = (1 << depth) - 1
    palette = [bytes([k, 255-k, k ^ 55]) for k in range(peak+1)] if kind == 3 else []
    if kind == 3:
        png += chunk(b"PLTE", b"".join(palette)) + chunk(b"tRNS", b"\0\x80")
    elif kind in (0, 2):
        png += chunk(b"tRNS", bytes(2 * channels))

    def pixel(x, y):
        i = x + w*y
        return [(i * (73 + c*4927)) & peak for c in range(channels)]

    def rgba(p):
        if kind == 3:
            return palette[p[0]] + bytes([{0: 0, 1: 128}.get(p[0], 255)])
        values = [(255 * v + peak // 2) // peak for v in p]
        rgb = values[:3] if channels >= 3 else [values[0]]*3
        a = values[-1] if kind in (4, 6) else 255 * bool(any(p))
        return bytes(rgb + [a])

    expected = b"".join(rgba(pixel(x, y)) for y in range(h) for x in range(w))
    raw = bytearray()
    for sx, sy, dx, dy in ADAM7 if interlaced else [(0, 0, 1, 1)]:
        if sx >= w:
            continue
        previous = None
        for y in range(sy, h, dy):
            row = samples([v for x in range(sx, w, dx) for v in pixel(x, y)], depth)
            method = (y + kind) % 5
            raw.append(method)
            raw.extend((v - predict(method, row, previous, i, stride)) % 256 for i, v in enumerate(row))
            previous = row
    compressed = zlib.compress(raw, 9 if interlaced else 0)
    if interlaced:
        png += chunk(b"IDAT", compressed[:1]) + chunk(b"IDAT", b"")
        compressed = compressed[1:]
    return png + chunk(b"IDAT", compressed) + chunk(b"IEND", b""), expected


def read_pixels(png, w, h, channels):
    kind = {3: 2, 4: 6}[channels]
    assert png.startswith(SIGNATURE)
    data = bytearray()
    pos = len(SIGNATURE)
    tags = []
    while pos < len(png):
        n = int.from_bytes(png[pos:pos+4], "big")
        tag = png[pos+4:pos+8]
        body = png[pos+8:pos+8+n]
        assert chunk(tag, body) == png[pos:pos+12+n]
        pos += 12 + n
        tags.append(tag)
        if tag == b"IHDR":
            assert body == struct.pack(">IIBBBBB", w, h, 8, kind, 0, 0, 0)
        if tag == b"IDAT":
            data.extend(body)
    assert tags[0] == b"IHDR" and tags[-1] == b"IEND"
    raw = zlib.decompress(data)
    stride = 1 + w * channels
    assert len(raw) == h * stride
    output = bytearray()
    previous = None
    for at in range(0, len(raw), stride):
        row = bytearray()
        for i, v in enumerate(raw[at+1:at+stride]):
            row.append((v + predict(raw[at], row, previous, i, channels)) % 256)
        output.extend(row)
        previous = row
    return bytes(output)


def check_png(work):
    lines = ["use std raster;", "use std encoding;", "fn main() -> result<unit> {"]
    modes = {0: [1, 2, 4, 8, 16], 2: [8, 16], 3: [1, 2, 4, 8], 4: [8, 16], 6: [8, 16]}
    cases = [fixture(k, d, a) for k in modes for d in modes[k] for a in (0, 1)]
    cases += [fixture(3, 1, 1, 1, 1), fixture(6, 16, 1, 2, 3)]
    for data, _ in cases:
        lines.append(f'    print(encoding.hex(image_bytes(raster.decode(hex"{data.hex()}")?)));')
    header = SIGNATURE + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 3, 0, 0, 0))
    end = chunk(b"IEND", b"")
    table = chunk(b"PLTE", b"\0\0\0")
    good = zlib.compress(b"\0\0")
    bodies = [zlib.compress(p) for p in (b"\0\x01", b"\x05\0", b"\0", b"\0\0\0")]
    bodies.append(good[:-1] + bytes([good[-1] ^ 1]))
    bad = [header + table + chunk(b"IDAT", s) + end for s in bodies]
    bad += [header + chunk(b"IDAT", good) + end,
            header + table + word(0xffffffff) + b"IDAT" + end,
            header + table + chunk(b"IDAT", good[:1]) + chunk(b"tEXt", b"test\0ok")
            + chunk(b"IDAT", good[1:]) + end]
    for i, data in enumerate(bad):
        lines.append(f'    if is_ok(raster.decode(hex"{data.hex()}")) {{ return err("bad PNG {i}"); }}')
    rgba = bytes(range(256)) * 3
    lines.append(f'    print(encoding.hex(raster.encode(image_rgba(16,12,hex"{rgba.hex()}")?,"png")?));')
    # Cover unaligned RGB rows, repeated values and every possible byte.
    rgb = bytes(range(256)) * 3 + bytes((17, 17, 17))
    opaque = b"".join(rgb[i:i+3] + b"\xff" for i in range(0, len(rgb), 3))
    sizes = [(1, 257), (257, 1), (17, 15)]
    for width, height in sizes:
        pixels = opaque[:4 * width * height]
        lines.append(f'    print(encoding.hex(raster.encode(image_rgba({width},{height},hex"{pixels.hex()}")?,"png-rgb")?));')
    # A gradient larger than 16 KiB uses the RGB dynamic Huffman block.
    lines.append('    let ramp = [for i in 0..(129*103) { (i%129)*0x01010100+255 }];')
    lines.append('    print(encoding.hex(raster.encode(image_from_pixels(129,103,ramp)?,"png-rgb")?));')
    lines.append('    let narrow = image_from_pixels(1,16384,[0x325064ff;16384])?;')
    lines.append('    print(encoding.hex(raster.encode(narrow,"png-rgb")?));')
    lines.append('    let checker = [for i in 0..(336*480) { if (i%336+i/336)%2==0 { 0x325064ff } else { 0x335267ff } }];')
    lines.append('    print(encoding.hex(raster.encode(image_from_pixels(336,480,checker)?,"png-rgb")?));')
    lines.extend(["    ok(())", "}"])
    source = work / "png.rv"
    source.write_text("\n".join(lines), encoding="utf-8")
    actual = run(work, source).splitlines()
    assert len(actual) == len(cases) + 4 + len(sizes)
    for i, (_, expected) in enumerate(cases):
        assert bytes.fromhex(actual[i]) == expected, i
    assert read_pixels(bytes.fromhex(actual[len(cases)]), 16, 12, 4) == rgba
    for (w, h), line in zip(sizes, actual[len(cases)+1:len(cases)+1+len(sizes)]):
        assert read_pixels(bytes.fromhex(line), w, h, 3) == rgb[:3 * w * h]
    ramp = bytes.fromhex(actual[-3])
    assert ramp[43] & 7 == 5
    assert read_pixels(ramp, 129, 103, 3) == bytes(i // 3 for i in range(129 * 3)) * 103
    narrow = bytes.fromhex(actual[-2])
    assert narrow[43] & 7 == 5 and len(narrow) < 12000
    assert read_pixels(narrow, 1, 16384, 3) == bytes((50, 80, 100)) * 16384
    checker = bytes.fromhex(actual[-1])
    assert checker[43] & 7 == 3 and len(checker) < 10000
    assert read_pixels(checker, 336, 480, 3) == b"".join(
        bytes((50, 80, 100)) if (x + y) % 2 == 0 else bytes((51, 82, 103))
        for y in range(480) for x in range(336))
    print(f"PNG passed {len(cases)} decoded images, {len(bad)} malformed inputs and independent RGB and RGBA zlib readback")
