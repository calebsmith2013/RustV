# SPDX-License-Identifier: GPL-3.0-only
"""Compare narrow arithmetic to an independent fixed-width Python model."""
import json
from pathlib import Path
import random
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program


def outputs(value, signed, width, count):
    mask = (1 << width) - 1
    top = (1 << (width - 1)) if signed else 0

    def wrap(n):
        return ((n + top) & mask) - top

    n = count % width
    bits = value & mask
    rotated = wrap((bits << n) | (bits >> (width - n)))
    ones = bin(bits).count("1")
    zeros = width - bits.bit_length()
    rev = wrap(int(f"{bits:0{width}b}"[::-1], 2))
    return f"{value} {wrap(~value)} {wrap(value << n)} {value >> n} {rotated} {ones} {zeros} {rev} {bits:x}\n"


def cases(path):
    rng = random.Random(314)
    text = ["""use std math;
fn inspect<T: integer + show>(list<T> values, list<int> counts) {
    for v in values {
        for k in counts {
            let mut a = v;
            let mut b = v;
            a <<= k;
            b >>= k;
            print(f"{v} {~v} {a} {b} {math.rotate_left(v, k)} {math.count_ones(v)} {math.leading_zeros(v)} {math.reverse_bits(v)} {v:x}");
        }
    }
}
fn main() -> result<unit> {"""]
    expected = []
    bad = []
    for width in [8, 16, 32]:
        for signed in [False, True]:
            kind = ("i" if signed else "u") + str(width)
            low = -(1 << (width - 1)) if signed else 0
            high = low + (1 << width) - 1
            counts = [0, 1, width - 1, width, width + 1, 63, 64, (1 << 64) - 1]
            values = [low, low + 1, 0, high - 1, high] + [rng.randint(low, high) for _ in range(10)]
            literals = ", ".join(f"{v}{kind}" for v in values)
            text.append(f"inspect([{literals}], {counts});")
            for v in values:
                for count in counts:
                    expected.append(outputs(v, signed, width, count))
            for representation in (bin(high), hex(high), oct(high)):
                text.append(f'if {representation}{kind} != {high}{kind} {{ return err("radix"); }}')
            text.append(f'if math.abs_diff({high}{kind}, {low}{kind}) != {high-low} {{ return err("diff"); }}')
            bad.extend([
                (f"fn a() {{ let v = {high+1}{kind}; }}", f"{kind} exceeds native range"),
                (f"const A = {high}{kind} + 1{kind};", f"{kind} overflow in constant expression"),
                (f"fn a() {{ let v: {kind} = 0; }}", f"expected `{kind}`, found `int`"),
                (f"fn a({kind} n) {{ match n {{ {low}{kind}..{high}{kind} {{}} }} }}", "integer match has a gap"),
                (f"fn a({kind} n) {{ let v = n >> 1{kind}; }}", "expected `int`"),
            ])
            if signed:
                bad.extend([
                    (f"const A = {low}{kind} / -1{kind};", f"{kind} overflow"),
                    (f"const A = {low-1}{kind};", f"{kind} exceeds native range"),
                ])
    text.append("ok(()) }")
    path.write_text("\n".join(text))
    return "".join(expected), bad


with TemporaryDirectory(prefix="RustV integer widths ") as tmp:
    work = Path(tmp)
    fixture = ROOT / "tests/widths.rv"
    program(work, fixture, "255 -8 1014 0xff\n")
    file = work / "numbers.rv"
    oracle, bad = cases(file)
    program(work, file, oracle)
    for driver in STAGES:
        for snippet, hint in bad:
            file.write_text(snippet)
            run = subprocess.run([driver, "check", "--fast", "--lib", "--json", file],
                                 text=True, capture_output=True, timeout=20)
            assert run.returncode == 1 and hint in json.loads(run.stdout)["diagnostics"][0]["message"], (snippet, run)
        file.write_text("export fn pack(i8 a, u8 b, i16 c, u16 d, i32 e, u32 x) -> u32 { x }")
        header = work / "pack.h"
        subprocess.run([driver, "emit-header", file, "-o", header], check=True)
        assert "uint32_t rv_pack(int8_t p_a, uint8_t p_b, int16_t p_c, uint16_t p_d, int32_t p_e, uint32_t p_x);" in header.read_text()

print(f"Checked six integer widths, {len(oracle.splitlines())} shift and bit cases, {len(bad)} errors and C headers")
