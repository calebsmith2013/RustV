# SPDX-License-Identifier: GPL-3.0-only
"""Check typed layouts against struct and arbitrary-width signed integers against int.to_bytes."""
from pathlib import Path
from random import Random
import struct
from tempfile import TemporaryDirectory

from library_reference import run_reference
from module_examples import ROOT, STAGES, program


CHECK = """use std binary as b;
use std bytes;

fn matches<T: send + eq>(b.Layout<T> layout, T value, bytes data) -> bool {
    let ok(packed) = b.write_layout(layout, value) else { return false; };
    let ok(decoded) = b.read_layout(b.reader(data), layout) else { return false; };
    packed == data && decoded.value == value && is_ok(b.finish(decoded.rest))
}

fn main() -> result<unit> {
"""
FINISH = """
    if is_ok(b.pack_twos(-129i64, 1, false)) || is_ok(b.pack_twos(128i64, 1, true)) ||
        is_ok(b.pack_twos(0i64, 0, true)) || is_ok(b.pack_twos(1i64, 9, true)) {
        return err("signed overflow");
    }
    let prefix = b.feed(b.frame_decoder(0), hex"808080808080808080");
    for digit in 0..256 {
        let last = option_ok_or(bytes.from_octets([digit]), "byte")?;
        let err(e) = b.finish_stream(b.feed(prefix, last)) else { return err("accepted invalid frame"); };
        let expected = if digit == 0 { b.Error(9, "overlong") } else if digit == 1 {
            b.Error(0, "limit")
        } else { b.Error(9, "overflow") };
        if e != expected { return err("tenth byte"); }
    }
    print("fields ok");
    ok(())
}
"""


def integers(rng, bits, signed):
    lo = -(1 << (bits - 1)) if signed else 0
    hi = (1 << (bits - signed)) - 1
    return [lo, -1 if signed else 1, 0, hi] + [rng.randint(lo, hi) for _ in range(12)]


def oracle():
    rng = Random(7303)
    lines = [CHECK]
    count = 0
    for code, ty in zip("BbHhIiQqfd", ("u8", "i8", "u16", "i16", "u32", "i32", "int", "i64", "f32", "f64"), strict=True):
        bits = struct.calcsize("<" + code) * 8
        if code in "fd":
            values = [0, -1, 3.125, -1024.5] + [rng.uniform(-1e4, 1e4) for _ in range(12)]
        else:
            values = integers(rng, bits, code.islower())
        for order in ("<", ">") if bits > 8 else ("<",):
            flag = ("true" if order == "<" else "false") if bits > 8 else ""
            suffix = "" if ty == "int" else ty
            rows = [f'({n}{suffix}, hex"{struct.pack(order + code, n).hex()}")' for n in values]
            count += len(rows)
            lines.append(f'    for (v, raw) in [{", ".join(rows)}] {{')
            lines.append(f'        if !matches(b.{ty}_layout({flag}), v, raw) {{ return err("{ty} {order}"); }}')
            lines.append('    }')
    rows = []
    for width in range(1, 9):
        for n in integers(rng, width * 8, True):
            for order, flag in (("little", "true"), ("big", "false")):
                data = n.to_bytes(width, order, signed=True)
                rows.append(f'({n}i64, {width}, {flag}, hex"{data.hex()}")')
    lines.append(f'    for (v, width, little, raw) in [{", ".join(rows)}] {{')
    lines.append('''        let ok(packed) = b.pack_twos(v, width, little) else { return err("pack"); };
        let ok(field) = b.twos(b.reader(raw), width, little) else { return err("twos"); };
        if field.value != v || packed != raw { return err("encoding"); }
    }''')
    lines.append(FINISH)
    return "\n".join(lines), count + len(rows)


with TemporaryDirectory(prefix="RustV wire layouts ") as folder:
    work = Path(folder)
    program(work, ROOT / "tests/binary_layouts.rv", "binary layouts ok\n")
    source = work / "reference.rv"
    code, count = oracle()
    source.write_text(code, encoding="utf-8")
    program(work, source, "fields ok\n")
    run_reference(STAGES[-1], work, "binary", {
        "Choose field types": "fields ok\n",
        "Describe a fixed record": "258 -2\n",
        "Feed chunks to a decoder": "1 2\nred\n",
    })
print(f"{count} typed and signed fields, 256 length endings, stream splits and layout examples passed")
