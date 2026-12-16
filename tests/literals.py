# SPDX-License-Identifier: GPL-3.0-only
"""Check escaped strings and decimal literals in all three compilers."""
from pathlib import Path
import subprocess
import tempfile

from module_examples import ROOT, STAGES, SUFFIX

cases = [
    (r'"\x0"', "expected two hex digits"),
    (r'"\xg0"', "expected two hex digits"),
    (r'b"\x80"', r"\x escapes are ASCII only"),
    (r'"\z"', "invalid escape"),
    (r'"\u0041"', "expected \\u{...}"),
    (r'"\u{D800}"', "invalid Unicode scalar value"),
    (r'"\u{110000}"', "invalid Unicode scalar value"),
    ('"no end', "unterminated string"),
    ("1.", "missing fractional digits"),
    ("372.point", "missing fractional digits"),
    ("☃", "unexpected character '☃'"),
    ('"unterminated\n', "unterminated string"),
    ("1e", "missing exponent digits"),
    ("3.14e+f64", "missing exponent digits"),
    ("1e-3_2_f32", "invalid separator"),
    ("9.1_e3", "invalid separator"),
    ("3e-_1", "invalid separator"),
    ("1e39", "f32 exceeds native range"),
    ("1e309f64", "f64 exceeds native range"),
]
cases.extend(('"\\u{' + digits + '}"', "expected one to six hex digits")
             for digits in ("", "zz", "1234567", "_a", "1_", "1__2"))

with tempfile.TemporaryDirectory() as folder:
    module = Path(folder) / "literals.rs"
    bad = Path(folder) / "invalid.rv"
    generated = set()
    for stage, driver in enumerate(STAGES):
        source = ROOT / "tests/literals.rv"
        program = Path(folder) / f"literals-{stage}{SUFFIX}"
        subprocess.run([driver, "emit-module", source, "-o", module], check=True)
        generated.add(module.read_bytes())
        subprocess.run([driver, "build", source, "-o", program], check=True)
        assert subprocess.check_output([program]).decode() == "雪🦀\n"
        for token, message in cases:
            prefix = '    let s = "雪"; let v = '
            bad.write_text("fn main() {\n" + prefix + token + ";\n}\n", encoding="utf-8")
            result = subprocess.run([driver, "emit-module", bad, "-o", module], capture_output=True, text=True)
            column = len(prefix) + (2 if token.startswith('b"') else 1)
            assert result.returncode and f":2:{column}: {message}" in result.stderr, (
                driver, token, result.stderr)
    assert len(generated) == 1, "bootstrap stages disagree on literal values"
print(f"All compiler stages matched on literal values and {len(cases)} invalid inputs")
