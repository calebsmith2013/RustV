# SPDX-License-Identifier: GPL-3.0-only
"""Check the typed local-store path against independent register updates."""
from pathlib import Path
import random
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program


def oracle(path, seed):
    rng = random.Random(seed)
    mask = (1 << 64) - 1
    values = [rng.getrandbits(64) for _ in range(8)]
    statements = ["fn main() -> result<unit> {"]
    for i, v in enumerate(values):
        statements.append(f"let mut r{i} = {v};")
    expected = []
    for _ in range(48):
        for op in ("=", "^=", "=", "|=", "&=", "<<=", ">>=", "="):
            i, j = rng.choices(range(len(values)), k=2)
            a, b = values[i], values[j]
            values[i] = {
                "=": b, "^=": a ^ b, "|=": a | b, "&=": a & b,
                "<<=": (a << (b % 64)) & mask, ">>=": a >> (b % 64),
            }[op]
            statements.append(f"r{i} {op} r{j};")
        k = rng.randrange(len(values))
        v = rng.getrandbits(64)
        statements.append(f"r{k} = {v};")
        values[k] = v
        statements.append('print(f"{r0} {r1} {r2} {r3} {r4} {r5} {r6} {r7}");')
        expected.append(" ".join(map(str, values)) + "\n")
    path.write_text("\n".join([*statements, "ok(())", "}"]), encoding="utf-8")
    return "".join(expected)


with TemporaryDirectory(prefix="RustV instructions ") as tmp:
    work = Path(tmp)
    program(work, ROOT / "tests/instructions.rv", "14 second! 5\n")
    case = work / "ops.rv"
    program(work, case, oracle(case, 1827))
    for snippet, message in (
        ('let mut a = 1; let b = "b"; a = b;', "expected `int`, found `text`"),
        ("let a = 1; let b = 2; a = b;", "cannot modify immutable binding a"),
        ("let mut a = [1]; let b = [false]; a = b;", "expected `int`, found `bool`"),
    ):
        case.write_text(f"fn main() {{ {snippet} }}", encoding="utf-8")
        for stage in STAGES:
            for args in (["check", "--fast", case], ["emit-sync", case, "-o", work / "bad.rs"]):
                r = subprocess.run([stage, *args], text=True, capture_output=True, timeout=30)
                assert r.returncode == 1 and message in r.stderr, (stage, snippet, r)

print("Checked typed stores, snapshots, diagnostics and 384 randomized register updates")
