# SPDX-License-Identifier: GPL-3.0-only
"""Verify widening proofs, narrowing fallbacks and preserved call targets."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program

KINDS = ("u8", "i8", "u16", "i16", "u32", "i32", "int", "i64")


def bounds(kind):
    if kind == "int":
        return 0, 2**64 - 1
    signed = kind[0] == "i"
    size = 2 ** (int(kind[1:]) - signed)
    return -size if signed else 0, size - 1


def literal(kind, value):
    return str(value) + (kind if kind != "int" else "")


def matrix(path):
    entries, tests, inline = [], [], {}
    for source in KINDS:
        lo, hi = bounds(source)
        for dest in KINDS:
            low, high = bounds(dest)
            name = f"cast_{source}_{dest}"
            inline[name] = (low <= lo and hi <= high, dest)
            entries.append(f"fn {name}({source} n) -> option<{dest}> {{ to_{dest}(n) }}")
            for value in sorted({lo, hi, 0, 1, low - 1, high + 1}):
                if not lo <= value <= hi:
                    continue
                want = f"some({literal(dest, value)})" if low <= value <= high else "none()"
                tests.append(f'if {name}({literal(source, value)}) != {want} {{ return err("{name} {value}"); }}')
    path.write_text("\n".join([*entries, "fn main()->result<unit> {", *tests, "ok(())", "}"]))
    return inline, len(tests)


with TemporaryDirectory() as tmp:
    work = Path(tmp)
    program(work, ROOT / "tests/invocations.rv", "input\n255\n")
    code = work / "conversions.rv"
    calls, count = matrix(code)
    program(work, code, "")
    out = work / "generated.rs"
    for driver in STAGES:
        subprocess.run([driver, "emit-module", code, "-o", out], check=True)
        generated = out.read_text()
        for function, (safe, dest) in calls.items():
            body = generated.split(f"fn rv_{function}(", 1)[1].split("\n}", 1)[0]
            assert ("::from(p_n)" in body) == safe, (function, body)
            assert (f"rv_to_{dest}(p_n)" in body) != safe, (function, body)
    code.write_text("""fn to_i16(u8 n) -> option<i16> { some(7i16) }
fn main() -> result<unit> {
    if to_i16(1u8) != some(7i16) { return err("shadowed call"); }
    ok(())
}""")
    program(work, code, "")
print(f"64 conversion paths, {count} boundary inputs, side effects, callbacks and shadowing passed")
