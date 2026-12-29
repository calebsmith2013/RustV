# SPDX-License-Identifier: GPL-3.0-only
"""Compare std psf with an independent PC Screen Font codec on every compiler stage.

The layouts follow kbd's psf.h: PSF1 has a 4-byte header and a UCS-2 table,
PSF2 a 32-byte little-endian header and a UTF-8 table. Each table entry lists
single characters, then sequences that start with 0xfffe or 0xfe, and ends
with 0xffff or 0xff.
"""
from pathlib import Path
import random
import struct
import subprocess
import tempfile

from module_examples import STAGES, SUFFIX

CLIENT = r'''
use std encoding;
use std io;
use std psf;
use std text;

fn points(text value) -> text { text_join([for c in text.codepoints(value) { encoding.hex_int(c) }], ",") }

fn row(bytes data, text probe) -> result<text> {
    let font = psf.parse(data)?;
    let n = psf.glyph_count(font);
    let mut parts = [f"ok {psf.version(font)} {psf.width(font)} {psf.height(font)} {n} {psf.has_unicode(font)}"];
    let mut glyphs = list<text>();
    for g in 0..n { push(glyphs, encoding.hex(option_unwrap_or(psf.glyph(font, g), hex""))); }
    push(parts, text_join(glyphs, ""));
    let mut table = list<text>();
    for g in 0..n { push(table, text_join([for v in psf.unicode(font, g) { points(v) }], ";")); }
    push(parts, text_join(table, "/"));
    let mut found = list<text>();
    for c in text.codepoints(probe) {
        let one = option_unwrap_or(text.from_codepoint(c), "");
        push(found, match psf.lookup(font, one) { some(g) { f"{g}" } none() { "-" } });
    }
    push(parts, text_join(found, ","));
    push(parts, text_join(psf.render(font, probe, "#", "."), "/"));
    let last = option_unwrap_or(psf.row(font, n - 1, psf.height(font) - 1), 0);
    push(parts, f"{last} {psf.pixel(font, n - 1, 0, 0)} {is_none(psf.row(font, n, 0))}");
    push(parts, encoding.hex(psf.encode(font)?));
    push(parts, match psf.encode_psf1(font) { ok(data) { encoding.hex(data) } err(problem) { "none" } });
    let again = psf.parse(psf.encode(font)?)?;
    let built = psf.make(psf.width(font), psf.height(font),
        [for g in 0..n { option_unwrap_or(psf.glyph(font, g), hex"") }],
        if psf.has_unicode(font) { [for g in 0..n { psf.unicode(font, g) }] } else { list<list<text>>() })?;
    push(parts, f"{psf.encode(again)? == psf.encode(font)?} {built == again}");
    ok(text_join(parts, "|"))
}

fn main() -> result<unit> {
    loop {
        let some(line) = io.read_line()? else { break; };
        let fields = text_split(line, " ");
        let data = encoding.unhex(fields[0])?;
        let probe = encoding.text(encoding.unhex(fields[1])?)?;
        match row(data, probe) {
            ok(value) { print(value); }
            err(problem) { print("error"); }
        }
    }
    ok(())
}
'''

BMP = [0x20, 0x41, 0x61, 0x3F, 0xE9, 0x2500, 0x2588, 0x3B1, 0xFFFD, 0x20AC, 0x1E9E, 0xFB01, 0x7F]
WIDE = BMP + [0x1F600, 0x10348, 0x1D11E, 0x10FFFF]


def row_bytes(width):
    return (width + 7) // 8


def canonical(table):
    return [[v for v in e if len(v) == 1] + [v for v in e if len(v) > 1] for e in table]


def random_table(rng, count, pool):
    table = []
    for _ in range(count):
        singles = [chr(rng.choice(pool)) for _ in range(rng.choice([0, 0, 1, 1, 2, 3]))]
        seqs = ["".join(chr(rng.choice(pool)) for _ in range(rng.choice([1, 2, 2, 3])))
                for _ in range(rng.choice([0, 0, 0, 1, 2]))]
        table.append((singles, seqs))
    return table


def psf1_table(table):
    out = bytearray()
    for singles, seqs in table:
        for c in singles:
            out += struct.pack("<H", ord(c))
        for s in seqs:
            out += struct.pack("<H", 0xFFFE) + b"".join(struct.pack("<H", ord(c)) for c in s)
        out += struct.pack("<H", 0xFFFF)
    return bytes(out)


def psf2_table(table):
    out = bytearray()
    for singles, seqs in table:
        out += "".join(singles).encode()
        for s in seqs:
            out += b"\xfe" + s.encode()
        out += b"\xff"
    return bytes(out)


def model(version, width, height, glyphs, table, probe):
    count = len(glyphs)
    entries = canonical([singles + seqs for singles, seqs in table]) if table is not None else []
    index = {}
    for g, e in enumerate(entries):
        for v in e:
            index.setdefault(v, g)

    def lookup(ch):
        if table is not None:
            return index.get(ch)
        return ord(ch) if ord(ch) < count else None

    span = row_bytes(width)

    def bits(g, y):
        data = glyphs[g][y * span:(y + 1) * span]
        return int.from_bytes(data, "big") >> (span * 8 - width)

    missing = next((g for g in (lookup("\ufffd"), lookup("?")) if g is not None), 0)
    picks = [lookup(c) if lookup(c) is not None else missing for c in probe]
    render = ["".join("#" if (bits(g, y) >> (width - 1 - x)) & 1 else "." for g in picks for x in range(width))
              for y in range(height)]
    flag = table is not None
    stride = height * span
    psf2 = struct.pack("<8I", 0x864AB572, 0, 32, int(flag), count, stride, height, width) + b"".join(glyphs)
    psf2 += psf2_table([([v for v in e if len(v) == 1], [v for v in e if len(v) > 1]) for e in entries]) if flag else b""
    psf1 = "none"
    if width == 8 and count in (256, 512) and all(ord(c) <= 0xFFFD for e in entries for v in e for c in v):
        seq = any(len(v) > 1 for e in entries for v in e)
        # kbd writes one table mode. A sequence table also carries single characters.
        table_mode = 4 if seq else 2 if flag else 0
        mode = (1 if count == 512 else 0) | table_mode
        psf1 = (bytes([0x36, 0x04, mode, height]) + b"".join(glyphs) + (
            psf1_table([([v for v in e if len(v) == 1], [v for v in e if len(v) > 1]) for e in entries])
            if flag else b"")).hex()
    last = bits(count - 1, height - 1)
    corner = (bits(count - 1, 0) >> (width - 1)) & 1 == 1
    return [
        f"ok {version} {width} {height} {count} {str(flag).lower()}",
        b"".join(glyphs).hex(),
        "/".join(";".join(",".join(f"{ord(c):x}" for c in v) for v in e) for e in (entries if flag else [[]] * count)),
        ",".join("-" if lookup(c) is None else str(lookup(c)) for c in probe),
        "/".join(render),
        f"{last} {str(corner).lower()} true",
        psf2.hex(),
        psf1,
        "true true",
    ]


def random_probe(rng, pool):
    return "".join(chr(rng.choice(pool)) for _ in range(rng.randrange(1, 5)))


def random_psf1(rng):
    count = rng.choice([256, 512])
    height = rng.randrange(1, 20)
    glyphs = [bytes(rng.randrange(256) for _ in range(height)) for _ in range(count)]
    table = random_table(rng, count, BMP) if rng.random() < 0.7 else None
    mode = (1 if count == 512 else 0)
    if table is not None:
        # Also exercise permissive reads of fonts with both table flags set.
        mode |= rng.choice([2, 4, 6])
    data = bytes([0x36, 0x04, mode, height]) + b"".join(glyphs)
    if table is not None:
        data += psf1_table(table)
    data += bytes(rng.randrange(256) for _ in range(rng.choice([0, 0, 3])))
    probe = random_probe(rng, BMP)
    return data, probe, model(1, 8, height, glyphs, table, probe)


def random_psf2(rng):
    width = rng.choice([1, 5, 8, 9, 12, 16, 17, 32, 33, 64])
    height = rng.randrange(1, 33)
    count = rng.randrange(1, 300)
    stride = height * row_bytes(width)
    span = row_bytes(width)
    glyphs = []
    for _ in range(count):
        g = bytearray()
        for _ in range(height):
            value = rng.getrandbits(width) << (span * 8 - width)
            # Padding bits are kept exactly as stored.
            if rng.random() < 0.2:
                value |= rng.getrandbits(span * 8 - width) if span * 8 > width else 0
            g += value.to_bytes(span, "big")
        glyphs.append(bytes(g))
    table = random_table(rng, count, WIDE) if rng.random() < 0.7 else None
    header = 32 + 4 * rng.choice([0, 0, 0, 2])
    data = struct.pack("<8I", 0x864AB572, 0, header, int(table is not None), count, stride, height, width)
    data += b"\0" * (header - 32) + b"".join(glyphs)
    if table is not None:
        data += psf2_table(table)
    data += bytes(rng.randrange(256) for _ in range(rng.choice([0, 0, 5])))
    probe = random_probe(rng, WIDE)
    return data, probe, model(2, width, height, glyphs, table, probe)


def psf2(width=8, height=2, count=1, flags=0, version=0, header=32, stride=None, body=None):
    stride = height * row_bytes(width) if stride is None else stride
    data = struct.pack("<8I", 0x864AB572, version, header, flags, count, stride, height, width)
    return data + (b"\x80" * (count * stride) if body is None else body)


def invalid():
    yield b""
    yield b"\x36\x05\x00\x08" + b"\0" * 2048
    yield b"\x36\x04\x00"
    yield b"\x36\x04\x08\x08" + b"\0" * 2048
    yield b"\x36\x04\x00\x00"
    yield b"\x36\x04\x00\x08" + b"\0" * 2047
    yield b"\x36\x04\x02\x01" + b"\0" * 256 + b"\xff\xff" * 255
    yield b"\x36\x04\x02\x01" + b"\0" * 256 + struct.pack("<HH", 0xD800, 0xFFFF) + b"\xff\xff" * 255
    yield b"\x36\x04\x06\x01" + b"\0" * 256 + struct.pack("<HH", 0xFFFE, 0xFFFF) + b"\xff\xff" * 255
    yield psf2()[:31]
    yield psf2(version=1)
    yield psf2(flags=2)
    yield psf2(header=31)
    yield psf2(header=4096)
    yield psf2(width=0, stride=2)
    yield psf2(width=65)
    yield psf2(height=0, stride=1)
    yield psf2(height=257)
    yield psf2(count=0)
    yield psf2(stride=3)
    yield psf2(count=3, body=b"\0" * 5)
    yield psf2(count=2, flags=1, body=b"\0" * 4 + b"a\xff" + b"b")
    yield psf2(flags=1, body=b"\0" * 2 + b"\xc3\x28\xff")
    yield psf2(flags=1, body=b"\0" * 2 + b"a\xfe\xff")
    yield psf2(count=65537, body=b"")


def test(folder):
    rng = random.Random(0x864AB572)
    source = folder / "psf.rv"
    program = folder / ("psf" + SUFFIX)
    source.write_text(CLIENT, encoding="utf-8")
    cases = [random_psf1(rng) for _ in range(60)] + [random_psf2(rng) for _ in range(240)]
    bad = list(invalid())
    rows = "".join(f"{data.hex()} {probe.encode().hex()}\n" for data, probe, _ in cases)
    rows += "".join(f"{data.hex()} 41\n" for data in bad)
    for driver in STAGES:
        subprocess.run([driver, "build", source, "-o", program], check=True, timeout=300)
        output = subprocess.check_output([program], input=rows, encoding="utf-8", timeout=300).splitlines()
        assert len(output) == len(cases) + len(bad), (driver.name, len(output))
        for (data, probe, expected), line in zip(cases, output):
            got = line.split("|")
            assert got == expected, (driver.name, data[:40].hex(), probe,
                                     [(i, a[:120], b[:120]) for i, (a, b) in enumerate(zip(expected, got)) if a != b])
        for data, line in zip(bad, output[len(cases):]):
            assert line == "error", (driver.name, data[:64].hex(), line)
        print(driver.name, len(cases), "fonts matched and", len(bad), "invalid fonts were rejected")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        test(Path(tmp).resolve())
