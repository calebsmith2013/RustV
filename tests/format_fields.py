# SPDX-License-Identifier: GPL-3.0-only
"""Exercise both format parsers and compare complete values against Python."""
from itertools import product
from pathlib import Path
import subprocess
import tempfile

from module_examples import ROOT, STAGES, program, run


def fields():
    for align, width, style in product(("", ">", "·<", ".^"), ("8", "11"), ("+", "#x", "#X", "#o", "#b")):
        flag, base = style[0], style[1:]
        spec = f"{align}{flag}{width}{base}"
        expected = format(42, spec).replace("0X", "0x")
        yield "42", spec, expected
    for align, sign, places in product(("", "·<", "^", ".>"), ("", "+"), ("0", "1", "2")):
        for n in (0.125, -0.5, 1.25):
            spec = f"{align}{sign}10.{places}%"
            yield f"{n}f64", spec, format(n, spec)
    for sign, width in product(("", "+"), ("01", "04", "08")):
        for n in (0.0, -0.125, 0.25):
            spec = f"{sign}{width}.1%"
            yield f"{n}f64", spec, format(n, spec)


with tempfile.TemporaryDirectory(prefix="RustV formats ") as tmp:
    work = Path(tmp)
    source = ROOT / "tests/format_fields.rv"
    program(work, source, "read 0\nread 1\n+12.5% ···12.5%\n")
    formatted = work / "formatted.rv"
    for stage in STAGES:
        formatted.write_bytes(subprocess.check_output([stage, "fmt", "--stdout", source]))
        assert subprocess.check_output([stage, "fmt", "--stdout", formatted]) == formatted.read_bytes()
        assert run(work, formatted, stage) == "read 0\nread 1\n+12.5% ···12.5%\n"

    sample = work / "main.rv"
    cases = list(fields())
    sample.write_text("fn main() {\n" + "".join(
        f'    print(f"{{{value}:{spec}}}");\n' for value, spec, _ in cases
    ) + "}\n", encoding="utf-8")
    rows = run(work, sample).splitlines()
    assert len(rows) == len(cases)
    for row, (value, spec, expected) in zip(rows, cases, strict=True):
        assert row == expected, (value, spec, row, expected)

    for bad, message in [
        ("+", None), ("#x", None), ("#05X", None), ("#b", None),
        ("%", None), ("#", "the # prefix"), ("#05", "the # prefix"),
        ("+x", "the + sign"), ("#03.2", "the # prefix"), ("0", "width must"),
        ("++", "invalid interpolation format"), ("*^04", "either alignment"),
        ("→^1025", "width must"), (".21%", "precision must"), ("%.2", "invalid"),
        ("+++>4", "invalid"), ("#04x$0", "invalid"), (".1%2", "precision needs digits"),
        ("000000000000000004", None), ("." + "0" * 256 + "7%", None),
        ("1" * 10000, "width must"), ("." + "9" * 4096 + "e", "precision must"),
    ]:
        value = "0.5" if bad.endswith("%") else "5"
        sample.write_text('fn main() { print(f"{' + value + ':' + bad + '}"); }\n', encoding="utf-8")
        observed = set()
        for stage in STAGES:
            output = work / "out.rs"
            proc = subprocess.run([stage, "emit-module", sample, "-o", output],
                                  capture_output=True, encoding="utf-8", timeout=20)
            if message:
                assert proc.returncode and message in proc.stderr and f":1:{22 + len(value)}:" in proc.stderr, (bad, proc)
                observed.add(proc.stderr)
            else:
                assert not proc.returncode, (bad, proc)
                observed.add(output.read_text(encoding="utf-8"))
        assert len(observed) == 1, bad
print(f"Signed values, prefixes, Unicode fills, percentages and {len(cases)} format comparisons passed")
