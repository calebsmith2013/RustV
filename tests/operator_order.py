# SPDX-License-Identifier: GPL-3.0-only
"""Check the order of every one-, two- and three-operator integer and boolean expression."""
from itertools import product
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import STAGES

# Split at the last weakest operator, independently of the compiler's
# left-to-right reduction algorithm. Ties must group on the left.
precedence = {op: level for level, ops in enumerate((
    ("||",), ("&&",), ("==", "!=", "<", "<=", ">", ">="),
    ("|",), ("^",), ("&",), ("<<", ">>"), ("+", "-"), ("*", "/", "%"),
)) for op in ops}


def group(names, ops):
    if not ops:
        return "p_" + names[0]
    at = min(range(len(ops)), key=lambda i: (precedence[ops[i]], -i))
    left = group(names[:at + 1], ops[:at])
    right = group(names[at + 1:], ops[at + 1:])
    op = ops[at]
    if op == "+":
        return f"RvAdd::rv_plus({left},{right})"
    if op in ("&", "^", "|"):
        right = f"RvInteger::bits({right})"
    if op in ("<<", ">>"):
        direction = "left" if op == "<<" else "right"
        return f"RvInteger::rv_shift_{direction}({left},{right})"
    return f"({left} {op} {right})"


def programs():
    for kind in ("int", "bool"):
        choices = [op for op, level in precedence.items() if (level > 2) == (kind == "int")]
        for size in (1, 2, 3):
            names = "abcd"[:size + 1]
            params = ", ".join(f"{kind} {name}" for name in names)
            for ops in product(choices, repeat=size):
                pieces = [f"{a} {op} " for a, op in zip(names[:-1], ops, strict=True)]
                source = "".join(pieces) + names[-1]
                yield f"({params}) -> {kind} {{ {source} }}", group(names, ops)


with TemporaryDirectory(prefix="RustV operator order ") as tmp:
    source = Path(tmp) / "order.rv"
    output = source.with_suffix(".rs")
    cases = list(programs())
    source.write_text("".join(f"fn reduce_{i}{body}\n" for i, (body, _) in enumerate(cases)))
    baseline = None
    for driver in STAGES:
        subprocess.run([driver, "emit-module", source, "-o", output], check=True, timeout=90)
        data = output.read_text()
        if baseline is None:
            baseline = data
            lines = iter(data.splitlines())
            for body, expected in cases:
                assert expected in lines, (driver, body, expected)
        else:
            assert data == baseline, driver
print(f"Checked operator precedence and associativity for {len(cases)} expressions")
