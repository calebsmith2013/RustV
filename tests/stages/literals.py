# SPDX-License-Identifier: GPL-3.0-only
"""Check escaped strings and decimal literals in all three compilers."""
import os
from pathlib import Path
import subprocess
import tempfile

from module_examples import ROOT, STAGES, SUFFIX

cases = [
    (r'"\x0"', "expected two hex digits"),
    (r'"\xg0"', "expected two hex digits"),
    (r'"\x80"', r"\x escapes are ASCII only"),
    (r'"\xff"', r"\x escapes are ASCII only"),
    (r'"\x雪1"', "expected two hex digits"),
    (r'"\u{D_F_F_F}"', "invalid Unicode scalar value"),
    (r'"\u{11_0000}"', "invalid Unicode scalar value"),
    (r'"\u{000_0_0_0_0}"', "expected one to six hex digits"),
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

# The first escape error takes priority even without a closing quote.
inputs = [(token, message, ";\n}\n") for token, message in cases]
inputs.extend((token, message, "") for token, message in [
    ('"abc\\', "invalid escape"),
    (r'"abc\z', "invalid escape"),
    (r'"abc\x', "expected two hex digits"),
    (r'"abc\xA', "expected two hex digits"),
    (r'"abc\u', r"expected \u{...}"),
    (r'"abc\u{', "unterminated Unicode escape"),
    (r'"abc\u{1_2', "unterminated Unicode escape"),
    (r'"abc\u{11_0000}', "invalid Unicode scalar value"),
    (r'"abc\u{10ffff}', "unterminated string"),
])

with tempfile.TemporaryDirectory() as folder:
    module = Path(folder) / "literals.rs"
    bad = Path(folder) / "invalid.rv"
    generated = set()
    for stage, driver in enumerate(STAGES):
        source = ROOT / "tests/programs/language/literals.rv"
        program = Path(folder) / f"literals-{stage}{SUFFIX}"
        subprocess.run([driver, "emit-module", source, "-o", module], check=True)
        generated.add(module.read_bytes())
        subprocess.run([driver, "build", source, "-o", program], check=True)
        assert subprocess.check_output([program]).decode() == "雪🦀\n"
        for token, message, suffix in inputs:
            prefix = '    let s = "雪"; let v = '
            bad.write_text("fn main() {\n" + prefix + token + suffix, encoding="utf-8")
            result = subprocess.run([driver, "emit-module", bad, "-o", module], capture_output=True, text=True)
            column = len(prefix) + (2 if token.startswith('b"') else 1)
            assert result.returncode and f":2:{column}: {message}" in result.stderr, (
                driver, token, result.stderr)
    assert len(generated) == 1, "bootstrap stages disagree on literal values"
    steps = Path(folder) / f"escape-steps{SUFFIX}"
    # Integer suffix recognition also uses the scanner's digit predicate.
    subprocess.run([STAGES[-1], "emit-sync", ROOT / "compiler/scanner.rv",
                    ROOT / "compiler/integers.rv", ROOT / "compiler/escapes.rv", "-o", module], check=True)
    reference = ROOT / "tests/programs/text/escape_steps.rv"
    probes = {subprocess.check_output([driver, "project", "lower", reference], timeout=60)
              for driver in STAGES}
    assert len(probes) == 1, "compiler stages disagree on the escape reference"
    probe = Path(folder) / "escape_steps.rs"
    probe.write_bytes(probes.pop())
    probe.with_name("seed.rs").write_bytes((ROOT / "bootstrap/literals.rs").read_bytes())
    subprocess.run(["rustc", "--edition=2021", "-O", "-C", "overflow-checks=yes",
                    probe, "-o", steps], check=True, timeout=90,
                   env=dict(os.environ, RUSTV_ESCAPES=str(module)))
    subprocess.run([steps], check=True, timeout=30)
print(f"All compiler stages matched on literal values and {len(inputs)} invalid inputs")
