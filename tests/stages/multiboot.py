# SPDX-License-Identifier: GPL-3.0-only
"""Compare std multiboot with an independent Multiboot2 codec on every compiler stage.

The layouts follow GRUB's include/multiboot2.h: little-endian fields, tags on
8-byte boundaries and a framebuffer tag with a 16-bit reserved field.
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
use std multiboot as mb;

fn ints(list<int> values) -> text { text_join([for v in values { f"{v}" }], ",") }

fn info_row(bytes data) -> result<text> {
    let info = mb.parse(data)?;
    let mut parts = ["ok"];
    for t in mb.tags(info) { push(parts, f"T {t.kind} {encoding.hex(t.body)}"); }
    if let some(line) = mb.command_line(info) { push(parts, f"C {line}"); }
    if let some(name) = mb.loader_name(info) { push(parts, f"L {name}"); }
    for m in mb.modules(info) {
        push(parts, f"M {m.start} {m.end} {m.command} {encoding.hex(mb.module_tag(m)?.body)}");
    }
    if let some(basic) = mb.basic_memory(info) { push(parts, f"B {basic.lower} {basic.upper}"); }
    let map = mb.memory_map(info);
    for r in map { push(parts, f"R {r.address} {r.size} {r.kind}"); }
    push(parts, f"MT {encoding.hex(mb.memory_map_tag(map)?.body)}");
    if let some(fb) = mb.framebuffer(info) {
        let shade = if let ok(value) = mb.color(fb, 255, 128, 7) { f"{value}" } else { "none" };
        push(parts, f"F {fb.address} {fb.pitch} {fb.width} {fb.height} {fb.bpp} {fb.kind} {ints(fb.channels)} {ints(fb.palette)} {shade} {encoding.hex(mb.framebuffer_tag(fb)?.body)}");
    }
    if let some(table) = mb.rsdp(info) { push(parts, f"A {encoding.hex(table)}"); }
    if let some(table) = mb.efi_system_table(info) { push(parts, f"S {table}"); }
    if let some(base) = mb.load_base(info) { push(parts, f"X {base}"); }
    push(parts, f"E {encoding.hex(mb.encode(mb.tags(info))?)}");
    ok(text_join(parts, "|"))
}

fn header_row(bytes image) -> result<text> {
    let h = mb.find_header(image)?;
    let mut parts = [f"ok {h.offset} {h.architecture}"];
    for t in h.tags { push(parts, f"T {t.kind} {t.optional} {encoding.hex(t.body)}"); }
    push(parts, f"E {encoding.hex(mb.encode_header(h.architecture, h.tags)?)}");
    ok(text_join(parts, "|"))
}

fn main() -> result<unit> {
    loop {
        let some(row) = io.read_line()? else { break; };
        let data = encoding.unhex(row[2..])?;
        let outcome = if row[0..1] == "I" { info_row(data) } else { header_row(data) };
        match outcome {
            ok(line) { print(line); }
            err(problem) { print("error"); }
        }
    }
    ok(())
}
'''

HEADER_MAGIC = 0xE85250D6


def pad8(data, fill=0):
    return data + bytes([fill]) * (-len(data) % 8)


def info_tag(kind, body, fill=0):
    return pad8(struct.pack("<II", kind, 8 + len(body)) + body, fill)


def encode_info(tags, *, fill=0, reserved=0, slack=b"", trailing=b""):
    body = b"".join(info_tag(kind, data, fill) for kind, data in tags) + struct.pack("<II", 0, 8) + slack
    return struct.pack("<II", 8 + len(body), reserved) + body + trailing


def module_body(start, end, line):
    return struct.pack("<II", start, end) + line.encode() + b"\0"


def mmap_body(regions, step=24):
    return struct.pack("<II", step, 0) + b"".join(
        struct.pack("<QQII", a, s, k, 0) + b"\xee" * (step - 24) for a, s, k in regions)


def framebuffer_body(address, pitch, width, height, bpp, kind, channels, palette):
    body = struct.pack("<QIIIBBH", address, pitch, width, height, bpp, kind, 0)
    if kind == 0:
        body += struct.pack("<H", len(palette)) + b"".join(rgb.to_bytes(3, "big") for rgb in palette)
    elif kind == 1:
        body += bytes(channels)
    return body


def color(kind, channels, palette, rgb):
    if kind == 1:
        value = 0
        for i, part in enumerate(rgb):
            shift, width = channels[2 * i], channels[2 * i + 1]
            if width > 32 or shift > 63 or shift + width > 64:
                return "none"
            value |= ((part * ((1 << width) - 1) + 127) // 255) << shift
        return str(value)
    if kind == 0 and palette:
        def distance(entry):
            return sum((((entry >> (16 - 8 * j)) & 255) - rgb[j]) ** 2 for j in range(3))
        return str(min(range(len(palette)), key=lambda i: (distance(palette[i]), i)))
    return "none"


def model_info(tags):
    """The rows the client prints for a valid boot information structure."""
    rows = ["ok"] + [f"T {kind} {body.hex()}" for kind, body in tags]
    first = {}
    for kind, body in tags:
        first.setdefault(kind, body)
    if 1 in first:
        rows.append("C " + first[1].split(b"\0")[0].decode())
    if 2 in first:
        rows.append("L " + first[2].split(b"\0")[0].decode())
    for kind, body in tags:
        if kind == 3:
            start, end = struct.unpack_from("<II", body)
            line = body[8:].split(b"\0")[0].decode()
            rows.append(f"M {start} {end} {line} {module_body(start, end, line).hex()}")
    if 4 in first:
        rows.append("B %d %d" % struct.unpack_from("<II", first[4]))
    regions = []
    if 6 in first:
        step = struct.unpack_from("<I", first[6])[0]
        for at in range(8, len(first[6]), step):
            regions.append(struct.unpack_from("<QQI", first[6], at))
    rows += [f"R {a} {s} {k}" for a, s, k in regions]
    rows.append("MT " + mmap_body(regions).hex())
    if 8 in first:
        body = first[8]
        address, pitch, width, height, bpp, kind = struct.unpack_from("<QIIIBB", body)
        channels, palette = [], []
        if kind == 0:
            count = struct.unpack_from("<H", body, 24)[0]
            palette = [int.from_bytes(body[26 + 3 * i:29 + 3 * i], "big") for i in range(count)]
        elif kind == 1:
            channels = list(body[24:30])
        canonical = framebuffer_body(address, pitch, width, height, bpp, kind, channels, palette)
        rows.append(f"F {address} {pitch} {width} {height} {bpp} {kind} {','.join(map(str, channels))} "
                    f"{','.join(map(str, palette))} {color(kind, channels, palette, (255, 128, 7))} {canonical.hex()}")
    if 15 in first or 14 in first:
        rows.append("A " + first.get(15, first.get(14)).hex())
    if 12 in first:
        rows.append("S %d" % struct.unpack_from("<Q", first[12])[0])
    elif 11 in first:
        rows.append("S %d" % struct.unpack_from("<I", first[11])[0])
    if 21 in first:
        rows.append("X %d" % struct.unpack_from("<I", first[21])[0])
    rows.append("E " + encode_info(tags).hex())
    return rows


def random_info(rng):
    tags = []
    words = ["console=ttyS0", "root=/dev/vda", "quiet", "init=/sbin/init", "fb=on", "näive", ""]
    for _ in range(rng.randrange(0, 12)):
        kind = rng.choice([1, 2, 3, 3, 4, 5, 6, 8, 11, 12, 14, 15, 17, 21, 33])
        if kind in (1, 2):
            body = " ".join(rng.sample(words, rng.randrange(0, 4))).encode() + b"\0"
            body += b"\0" * rng.randrange(0, 3)
        elif kind == 3:
            start = rng.randrange(0, 1 << 31)
            body = module_body(start, start + rng.randrange(0, 1 << 20), rng.choice(words))
        elif kind == 4:
            body = struct.pack("<II", rng.randrange(640), rng.randrange(1 << 32))
        elif kind == 6:
            regions = []
            for _ in range(rng.randrange(0, 6)):
                address = rng.randrange(0, 1 << 52) & ~0xFFF
                regions.append((address, rng.randrange(0, 1 << 40), rng.randrange(1, 6)))
            regions.append(((1 << 64) - 4096, 4096, 2))
            body = mmap_body(regions, rng.choice([24, 24, 32]))
        elif kind == 8:
            fbkind = rng.randrange(3)
            channels = [16, 8, 8, 8, 0, 8] if rng.random() < 0.5 else [11, 5, 5, 6, 0, 5]
            palette = [rng.randrange(1 << 24) for _ in range(rng.randrange(0, 6))]
            body = framebuffer_body(rng.randrange(1 << 48), 4096, 1024, 768, rng.choice([8, 16, 32]), fbkind,
                                    channels if fbkind == 1 else [], palette if fbkind == 0 else [])
            body += b"\0" * rng.randrange(0, 3)
        elif kind in (11, 21):
            body = struct.pack("<I", rng.randrange(1 << 32))
        elif kind == 12:
            body = struct.pack("<Q", rng.randrange(1 << 64))
        elif kind == 14:
            body = b"RSD PTR " + bytes(rng.randrange(256) for _ in range(12))
        elif kind == 15:
            body = b"RSD PTR " + bytes(rng.randrange(256) for _ in range(28))
        else:
            body = bytes(rng.randrange(256) for _ in range(rng.randrange(0, 20)))
        tags.append((kind, body))
    return tags


def invalid_infos():
    good = encode_info([(1, b"quiet\0")])
    yield good[:15]
    yield struct.pack("<II", 8, 0) + good[8:]                       # total below 16
    yield struct.pack("<II", len(good) + 8, 0) + good[8:]           # total beyond the data
    yield struct.pack("<II", 16, 0) + struct.pack("<II", 1, 8)      # no end tag
    yield struct.pack("<II", 24, 0) + struct.pack("<II", 0, 16) + b"\0" * 8   # long end tag
    yield struct.pack("<II", 24, 0) + struct.pack("<II", 1, 4) + struct.pack("<II", 0, 8)
    yield struct.pack("<II", 24, 0) + struct.pack("<II", 1, 20) + struct.pack("<II", 0, 8)
    yield encode_info([(1, b"quiet")])                              # unterminated string
    yield encode_info([(2, b"\xff\xfe\0")])                         # not UTF-8
    yield encode_info([(3, struct.pack("<II", 0, 1))])              # module without a string
    yield encode_info([(3, module_body(10, 9, "x"))])               # module ends before it starts
    yield encode_info([(4, struct.pack("<I", 640))])
    yield encode_info([(6, struct.pack("<II", 20, 0) + b"\0" * 20)])
    yield encode_info([(6, struct.pack("<II", 28, 0) + b"\0" * 28)])
    yield encode_info([(6, mmap_body([(0, 4096, 1)])[:-8])])       # partial entry
    yield encode_info([(6, mmap_body([((1 << 64) - 4096, 8192, 1)]))])
    yield encode_info([(8, framebuffer_body(0, 4, 1, 1, 32, 1, [16, 8, 8, 8, 0, 8], [])[:29])])
    yield encode_info([(8, framebuffer_body(0, 4, 1, 1, 8, 0, [], [1, 2])[:30])])
    yield encode_info([(8, framebuffer_body(0, 4, 1, 1, 8, 3, [], []))])
    yield encode_info([(8, b"\0" * 23)])
    yield encode_info([(12, b"\0" * 7)])
    yield encode_info([(15, b"RSD PTR " + b"\0" * 27)])


def header_tag(kind, flags, body):
    return pad8(struct.pack("<HHI", kind, flags, 8 + len(body)) + body)


def encode_header(arch, tags, *, flags_extra=0, end_size=8, checksum_delta=0, slack=b""):
    body = b"".join(header_tag(kind, flag | flags_extra, data) for kind, flag, data in tags)
    body += struct.pack("<HHI", 0, 0, end_size) + b"\0" * (end_size - 8) + slack
    length = 16 + len(body)
    checksum = (-(HEADER_MAGIC + arch + length) + checksum_delta) & 0xFFFFFFFF
    return struct.pack("<IIII", HEADER_MAGIC, arch, length, checksum) + body


def random_header(rng):
    tags = []
    for _ in range(rng.randrange(0, 7)):
        kind = rng.choice([1, 2, 3, 4, 5, 6, 7, 9, 10, 77])
        words = {1: rng.randrange(0, 6), 2: 4, 3: 1, 4: 1, 5: 3, 6: 0, 7: 0, 9: 1, 10: 4}.get(kind, 0)
        body = b"".join(struct.pack("<I", rng.randrange(1 << 32)) for _ in range(words))
        if kind == 77:
            body = bytes(rng.randrange(256) for _ in range(rng.randrange(0, 13)))
        tags.append((kind, rng.randrange(2), body))
    return rng.choice([0, 4]), tags


def model_header(offset, arch, tags):
    rows = [f"ok {offset} {arch}"] + [f"T {k} {'true' if f else 'false'} {b.hex()}" for k, f, b in tags]
    return rows + ["E " + encode_header(arch, tags).hex()]


def place(rng, header, offset, size):
    image = bytearray(rng.randrange(256) for _ in range(size))
    image[offset:offset + len(header)] = header
    return bytes(image)


def invalid_headers(rng):
    arch, tags = 0, [(3, 0, struct.pack("<I", 0x100000))]
    header = encode_header(arch, tags)
    yield b"\0" * 64
    yield place(rng, header, 4, 128)                              # not 8-byte aligned
    yield place(rng, header, 32768, 33000)                        # after the search window
    yield place(rng, header, 32760, 33000)                        # runs past the window
    yield encode_header(arch, tags, checksum_delta=1)
    yield encode_header(1, tags)                                  # unknown architecture
    yield encode_header(arch, tags, end_size=16)
    yield header[:8] + struct.pack("<II", 16, (-(HEADER_MAGIC + 16)) & 0xFFFFFFFF) + header[16:]
    broken = struct.pack("<HHI", 3, 0, 4)                         # tag shorter than its header
    yield struct.pack("<IIII", HEADER_MAGIC, 0, 32, (-(HEADER_MAGIC + 32)) & 0xFFFFFFFF) + broken + struct.pack("<HHI", 0, 0, 8)
    no_end = header_tag(3, 0, b"\0" * 4)
    yield struct.pack("<IIII", HEADER_MAGIC, 0, 32, (-(HEADER_MAGIC + 32)) & 0xFFFFFFFF) + no_end


def test(folder):
    rng = random.Random(0xE85250D6)
    source = folder / "multiboot.rv"
    program = folder / ("multiboot" + SUFFIX)
    source.write_text(CLIENT, encoding="utf-8")
    cases = []
    for k in range(300):
        tags = random_info(rng)
        style = k % 4
        data = encode_info(tags, fill=0xAA if style == 1 else 0, reserved=7 if style == 2 else 0,
                           slack=b"\0" * 8 if style == 3 else b"", trailing=b"\xff" * (k % 9))
        cases.append(("I " + data.hex(), model_info(tags)))
    for k in range(200):
        arch, tags = random_header(rng)
        offset = 8 * rng.randrange(0, 64)
        header = encode_header(arch, tags, flags_extra=2 if k % 5 == 0 else 0, slack=b"\0" * 8 * (k % 3 == 1))
        image = place(rng, header, offset, offset + len(header) + rng.randrange(0, 64))
        if k % 4 == 0 and offset >= 8:
            # A decoy magic with a wrong checksum is skipped, as GRUB does.
            image = image[:offset - 8] + struct.pack("<II", HEADER_MAGIC, 0) + image[offset:]
        cases.append(("H " + image.hex(), model_header(offset, arch, tags)))
    bad = ["I " + data.hex() for data in invalid_infos()] + ["H " + data.hex() for data in invalid_headers(rng)]
    rows = "".join(row + "\n" for row, _ in cases) + "".join(row + "\n" for row in bad)
    for driver in STAGES:
        subprocess.run([driver, "build", source, "-o", program], check=True, timeout=300)
        output = subprocess.check_output([program], input=rows, encoding="utf-8", timeout=120).splitlines()
        assert len(output) == len(cases) + len(bad), (driver.name, len(output))
        for (row, expected), line in zip(cases, output):
            assert line.split("|") == expected, (driver.name, row[:80], expected, line)
        for row, line in zip(bad, output[len(cases):]):
            assert line == "error", (driver.name, row[:120], line)
        print(driver.name, len(cases), "structures matched and", len(bad), "invalid structures were rejected")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        test(Path(tmp).resolve())
