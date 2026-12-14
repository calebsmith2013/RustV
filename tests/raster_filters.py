# SPDX-License-Identifier: GPL-3.0-only
"""Check shared image filters against straightforward RGBA calculations."""
from pathlib import Path
import random
import tempfile

from module_examples import ROOT, STAGES, examples, run


def average(tile):
    alpha = sum(p[3] for p in tile)
    a = round_half_up(alpha, len(tile))
    if not a:
        return bytes(4)
    rgb = [round_half_up(sum(p[i] * p[3] for p in tile), alpha) for i in range(3)]
    return bytes([*rgb, a])


def round_half_up(x, denominator):
    return (x + denominator // 2) // denominator


def transformed(pixels, width, height, amount, blur):
    data = bytearray()
    for y in range(height):
        for x in range(width):
            left = x - amount if blur else x - x % amount
            top = y - amount if blur else y - y % amount
            size = 2 * amount + 1 if blur else amount
            tile = [pixels[v * width + u]
                    for v in range(max(top, 0), min(top + size, height))
                    for u in range(max(left, 0), min(left + size, width))]
            data.extend(average(tile))
    return data.hex()


def compare(work):
    rng = random.Random(409)
    lines = ["use std raster;", "use std encoding;", "fn main() -> result<unit> {"]
    expected = []
    for i, (w, h) in enumerate([(1, 8), (7, 1), (3, 7), (11, 13), (16, 9)]):
        pixels = [rng.randbytes(4) for _ in range(w * h)]
        pixels[0] = b"\xff\x00\xff\x00"
        encoded = b"".join(pixels).hex()
        lines.append(f'    let src{i} = image_rgba({w}, {h}, hex"{encoded}")?;')
        for name in ["blur", "pixelate"]:
            for size in [1, 2, 3, 6, 20]:
                lines.append(f"    print(encoding.hex(image_bytes(raster.{name}(src{i}, {size})?)));")
                expected.append(encoded if name == "pixelate" and size == 1 else
                                transformed(pixels, w, h, size, name == "blur"))
    lines.extend(["    return ok(());", "}"])
    file = work / "reference.rv"
    file.write_text("\n".join(lines), encoding="utf-8")
    actual = run(work, file).splitlines()
    assert len(actual) == len(expected)
    for case, (a, b) in enumerate(zip(actual, expected)):
        assert a == b, (case, a, b)


with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    for driver in STAGES:
        assert run(work, ROOT / "tests/filters.rv", driver) == "RGBA filters and overlays\n"
    compare(work)
    count = examples(work, "raster", 5)
print(f"Alpha, saturation limits, clipping, 50 reference filters and {count} raster examples passed")
