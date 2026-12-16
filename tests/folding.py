# SPDX-License-Identifier: GPL-3.0-only
"""Cross-check actual emitted constants and retained dynamic operations."""
from pathlib import Path
import random
import re
import subprocess
import tempfile

from module_examples import ROOT, STAGES, program


def cases(seed):
    rng = random.Random(seed)
    for width in (8, 16, 32, 64):
        mask = (1 << width) - 1
        suffix = f"u{width}"
        ty = suffix if width != 64 else "int"
        tail = suffix if width != 64 else ""
        for _ in range(32):
            a, b = rng.randrange(mask + 1), rng.randrange(1, mask + 1)
            c = rng.choice([rng.randrange(200), 0, width, width * 2 + 1, 2**64 - 1])
            x, y = f"0x{a:x}{tail}", f"{b}{tail}"
            shift = c % width
            for source, value in [
                (f"{x} >> {c}", a >> shift),
                (f"{x} << {c}", (a << shift) & mask),
                (f"{x} / {y}", a // b),
                (f"{x} % {y}", a % b),
                (f"({x} | {y}) - {x}", (a | b) - a),
                (f"{x} ^ {y} & {x} | {y}", a ^ b & a | b),
                (f"({x} % {y}) + {x} / {y} * {y}", a),
            ]:
                yield ty, source, f"{value}{suffix}"
            test = f"{x} <= {y} && {x} != {y} || {x} == 0{tail}"
            yield "bool", test, str(a < b or a == 0).lower()


with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    program(work, ROOT / "tests/folding.rv", "left\nright\ncall\n71 22 0\n")
    source = work / "fold.rv"
    samples = list(cases(7))
    source.write_text("".join(f"fn fold_{i}() -> {ty} {{ {expr} }}\n"
                              for i, (ty, expr, _) in enumerate(samples)) + """
fn overflow() -> u8 { 255u8 + 1u8 }
fn underflow() -> int { 0 - 1 }
fn product() -> u16 { 32768u16 * 2u16 }
fn divide() -> int { 2 / 0 }
fn remainder() -> int { 4 % 0 }
fn mixed(int x) -> int { x + 2 * 3 + 4 }
""" + "fn long_chain() -> int { " + " + ".join(["1"] * 6000) + " }\n")
    output = work / "fold.rs"
    bodies = []
    for compiler in STAGES:
        subprocess.run([compiler, "emit-module", source, "-o", output], check=True, timeout=90)
        body = output.read_text()
        bodies.append(body)
        values = dict(re.findall(r"fn (?:__scalar_)?rv_fold_(\d+)\(\) -> \w+ \{\s*([0-9]+u[0-9]+|true|false)\s*\}", body))
        for i, (_, expr, expected) in enumerate(samples):
            assert values.get(str(i)) == expected, (compiler, i, expr, expected, values.get(str(i)))
        for retained in ("RvAdd::rv_plus(255u8,1u8)", "(0u64 - 1u64)", "(32768u16 * 2u16)",
                         "(2u64 / 0u64)", "(4u64 % 0u64)", "rv_plus(p_x,6u64)", "6000u64"):
            assert retained in body, (compiler, retained)
    assert len(set(bodies)) == 1
print(f"Verified {len(samples)} constant results, long chains, overflow and evaluation order")
