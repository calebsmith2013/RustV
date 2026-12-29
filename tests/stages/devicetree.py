# SPDX-License-Identifier: GPL-3.0-only
"""Compare std devicetree with an independent codec for flattened devicetree blobs."""
from pathlib import Path
import random
import struct
import subprocess
import tempfile

from module_examples import STAGES, SUFFIX

CLIENT = r'''
use std devicetree as dt;
use std encoding;
use std io;

fn main() -> result<unit> {
    loop {
        let some(row) = io.read_line()? else { break; };
        match dt.parse(encoding.unhex(row)?) {
            ok(tree) {
                let h = dt.header(tree);
                let mut parts = [f"ok {h.version} {h.boot_cpu}"];
                for r in dt.reserved(tree) { push(parts, f"R {r.address} {r.size}"); }
                for e in dt.entries(tree) {
                    push(parts, f"N {e.path}");
                    for p in e.properties { push(parts, f"P {p.name} {encoding.hex(p.value)}"); }
                }
                let copy = dt.encode(dt.entries(tree), dt.reserved(tree), h.boot_cpu)?;
                push(parts, f"E {encoding.hex(copy)}");
                print(text_join(parts, "|"));
            }
            err(problem) { print("error"); }
        }
    }
    ok(())
}
'''

BEGIN, END_NODE, PROP, NOP, END = 1, 2, 3, 4, 9


def pad4(data):
    return data + b"\0" * (-len(data) % 4)


def encode(nodes, reserve, cpu, *, version=17, nops=False, reverse_strings=False, share=False, trailing=b""):
    """Write the tree in document order. nodes is a list of (path, [(name, value)])."""
    children = {}
    for path, _ in nodes:
        if path != "/":
            children.setdefault(path.rsplit("/", 1)[0] or "/", []).append(path)
    props = dict(nodes)
    order = []

    def walk(path):
        order.append(path)
        for child in children.get(path, []):
            walk(child)
    walk("/")
    names = []
    for path in order:
        for name, _ in props[path]:
            if name not in names:
                names.append(name)
    if reverse_strings:
        names.reverse()
    table, offsets = b"", {}
    for name in names:
        # Reuse a suffix of an earlier name when possible, as dtc can.
        raw = name.encode() + b"\0"
        at = table.find(raw) if share else -1
        if at < 0:
            at = len(table)
            table += raw
        offsets[name] = at
    body = bytearray()
    rng = random.Random(len(nodes))

    def nop():
        if nops and rng.random() < 0.3:
            body.extend(struct.pack(">I", NOP))

    def emit(path):
        nop()
        name = "" if path == "/" else path.rsplit("/", 1)[1]
        body.extend(struct.pack(">I", BEGIN) + pad4(name.encode() + b"\0"))
        for name, value in props[path]:
            nop()
            body.extend(struct.pack(">III", PROP, len(value), offsets[name]) + pad4(value))
        for child in children.get(path, []):
            emit(child)
        nop()
        body.extend(struct.pack(">I", END_NODE))

    emit("/")
    body.extend(struct.pack(">I", END))
    head = 40 if version >= 17 else 36
    rsv = b"".join(struct.pack(">QQ", a, s) for a, s in reserve) + b"\0" * 16
    start = 40 if head == 40 else 40  # keep the reservation block 8-byte aligned
    structure = start + len(rsv)
    strings = structure + len(body)
    total = strings + len(table)
    fields = [0xd00dfeed, total, structure, strings, start, version, 16, cpu, len(table)]
    if version >= 17:
        fields.append(len(body))
    header = struct.pack(">" + "I" * len(fields), *fields)
    header += b"\0" * (start - len(header))
    return header + rsv + bytes(body) + table + trailing


def model(nodes, reserve, cpu, version=17):
    parts = [f"ok {version} {cpu}"] + [f"R {a} {s}" for a, s in reserve]
    order = []

    def walk(path, children):
        order.append(path)
        for child in children.get(path, []):
            walk(child, children)
    children = {}
    for path, _ in nodes:
        if path != "/":
            children.setdefault(path.rsplit("/", 1)[0] or "/", []).append(path)
    walk("/", children)
    props = dict(nodes)
    for path in order:
        parts.append(f"N {path}")
        parts += [f"P {n} {v.hex()}" for n, v in props[path]]
    return parts


def random_tree(rng):
    words = ["cpu", "memory", "soc", "uart", "plic", "clint", "virtio_mmio", "flash", "pci", "rtc", "test", "gpio-keys"]
    props = ["compatible", "reg", "#address-cells", "#size-cells", "status", "interrupts", "phandle",
             "device_type", "linux,phandle", "clock-frequency", "ranges", "bootargs", "riscv,isa", "x"]
    nodes = [("/", [])]
    for _ in range(rng.randrange(0, 24)):
        parent = rng.choice(nodes)[0]
        if parent.count("/") >= 5 and parent != "/":
            continue
        name = rng.choice(words)
        if rng.random() < 0.7:
            name += f"@{rng.randrange(1 << 40):x}"
        path = ("" if parent == "/" else parent) + "/" + name
        if path in dict(nodes):
            continue
        nodes.append((path, []))
    out = []
    for path, _ in nodes:
        items = []
        for name in rng.sample(props, rng.randrange(0, 5)):
            kind = rng.randrange(4)
            if kind == 0:
                value = b"".join(struct.pack(">I", rng.randrange(1 << 32)) for _ in range(rng.randrange(0, 5)))
            elif kind == 1:
                value = b"".join(rng.choice([b"ns16550a", b"okay", b"riscv-virtio", b""]) + b"\0"
                                 for _ in range(rng.randrange(1, 4)))
            elif kind == 2:
                value = bytes(rng.randrange(256) for _ in range(rng.randrange(0, 11)))
            else:
                value = b""
            items.append((name, value))
        out.append((path, items))
    reserve = [(rng.randrange(1, 1 << 48), rng.randrange(0, 1 << 30)) for _ in range(rng.randrange(0, 3))]
    return out, reserve, rng.randrange(4)


def invalid(rng):
    """Blobs that violate the specification in one place each."""
    good = encode([("/", [("compatible", b"a\0")]), ("/c@1", [("reg", b"\0\0\0\1")])], [], 0)
    word = lambda value: struct.pack(">I", value)
    yield good[:39]
    yield b"\xd0\x0d\xfe\xee" + good[4:]                        # magic
    yield good[:4] + word(len(good) + 4) + good[8:]             # size beyond input
    yield good[:20] + word(15) + good[24:]                      # too old
    yield good[:24] + word(18) + good[28:]                      # newer last-compatible version
    yield good[:16] + word(44) + good[20:]                      # misaligned reservation block
    yield good[:-1]                                             # truncated strings
    root_only = [("/", [])]
    body = struct.pack(">I", BEGIN) + pad4(b"x\0") + struct.pack(">II", END_NODE, END)
    yield replace_body(encode(root_only, [], 0), body)           # named root
    body = struct.pack(">I", BEGIN) + pad4(b"\0") + struct.pack(">I", END)
    yield replace_body(encode(root_only, [], 0), body)           # unclosed root
    body = (struct.pack(">I", BEGIN) + pad4(b"\0") + struct.pack(">I", BEGIN) + pad4(b"a\0") +
            struct.pack(">I", END_NODE) + struct.pack(">III", PROP, 0, 0) + struct.pack(">II", END_NODE, END))
    yield replace_body(encode([("/", [("p", b"")])], [], 0), body)  # property after subnode
    body = (struct.pack(">I", BEGIN) + pad4(b"\0") + struct.pack(">I", BEGIN) + pad4(b"a\0") +
            struct.pack(">I", END_NODE) + struct.pack(">I", BEGIN) + pad4(b"a\0") +
            struct.pack(">III", END_NODE, END_NODE, END))
    yield replace_body(encode(root_only, [], 0), body)           # duplicate sibling
    body = struct.pack(">I", BEGIN) + pad4(b"\0") + struct.pack(">IIIIII", PROP, 0, 0, PROP, 0, 0) + struct.pack(">II", END_NODE, END)
    yield replace_body(encode([("/", [("p", b"")])], [], 0), body)  # duplicate property
    body = struct.pack(">I", BEGIN) + pad4(b"\0") + struct.pack(">III", PROP, 0, 99) + struct.pack(">II", END_NODE, END)
    yield replace_body(encode([("/", [("p", b"")])], [], 0), body)  # name offset outside strings
    body = struct.pack(">I", BEGIN) + pad4(b"\0") + struct.pack(">II", 7, END_NODE) + struct.pack(">I", END)
    yield replace_body(encode(root_only, [], 0), body)           # unknown token
    body = struct.pack(">I", BEGIN) + pad4(b"a/b\0")
    yield replace_body(encode(root_only, [], 0), struct.pack(">I", BEGIN) + pad4(b"\0") + body +
                       struct.pack(">III", END_NODE, END_NODE, END))   # slash in a name
    yield replace_body(encode(root_only, [], 0), struct.pack(">I", BEGIN) + pad4(b"\0") +
                       struct.pack(">IIII", END_NODE, BEGIN, 0, END_NODE) + struct.pack(">I", END))  # second root
    blob = encode(root_only, [], 0)
    yield blob[:16] + word(48) + blob[20:]                      # reservations run into the structure
    yield encode(root_only, [((1 << 64) - 4096, 8192)], 0)      # wrapping reservation


def replace_body(blob, body):
    fields = list(struct.unpack(">10I", blob[:40]))
    structure, strings, strings_size = fields[2], fields[3], fields[8]
    table = blob[strings:strings + strings_size]
    fields[3] = structure + len(body)
    fields[9] = len(body)
    fields[1] = fields[3] + len(table)
    return struct.pack(">10I", *fields) + blob[40:structure] + body + table


def test(folder):
    rng = random.Random(0xd00dfeed)
    source = folder / "devicetree.rv"
    program = folder / ("devicetree" + SUFFIX)
    source.write_text(CLIENT, encoding="utf-8")
    cases = []
    for k in range(400):
        nodes, reserve, cpu = random_tree(rng)
        style = k % 5
        version = 16 if style == 3 else 17
        blob = encode(nodes, reserve, cpu, version=version, nops=style == 1, share=style != 0,
                      reverse_strings=style == 2, trailing=b"\0" * 16 if style == 4 else b"")
        canonical = encode(nodes, reserve, cpu)
        cases.append((blob, model(nodes, reserve, cpu, version), canonical))
    bad = list(invalid(rng))
    rows = "".join(blob.hex() + "\n" for blob, _, _ in cases) + "".join(blob.hex() + "\n" for blob in bad)
    for driver in STAGES:
        subprocess.run([driver, "build", source, "-o", program], check=True, timeout=300)
        output = subprocess.check_output([program], input=rows, encoding="utf-8", timeout=120).splitlines()
        assert len(output) == len(cases) + len(bad), (driver.name, len(output))
        for (blob, expected, canonical), line in zip(cases, output):
            parts = line.split("|")
            assert parts[:-1] == expected, (driver.name, blob.hex(), expected, parts)
            # Writing in first-use string order gives the same bytes as the reference.
            assert parts[-1] == "E " + canonical.hex(), (driver.name, blob.hex(), parts[-1])
        for blob, line in zip(bad, output[len(cases):]):
            assert line == "error", (driver.name, blob.hex(), line)
        print(driver.name, len(cases), "blobs matched and", len(bad), "invalid blobs were rejected")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        test(Path(tmp).resolve())
