"""Check constant folding, positions, patterns and cross-file visibility."""
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]

# The caret marks the exact token that should receive the diagnostic.
invalid = [
    ("const ^9 = 1;", "expected a constant name"),
    ("const A = 1; const ^A = 3;", "duplicate constant A"),
    ("const A = B; const B = ^A;", "cyclic definition of constant A"),
    ("const LILY = 1;\nconst B = ^LIYL + 2;", "did you mean `LILY`?"),
    ("const LIMIT: ^unit = 3;", "constant type must be"),
    ("const VALUE: i64 = ^12;", "expects i64, got int"),
    ("const VALUE = ^-1;", "needs an i64 suffix"),
    ("const VALUE = ^int_text(1);", "cannot call functions"),
    ("const VALUE = ^[3, 5];", "expected a scalar literal"),
    ("const A = 1 + ^;", "expected a scalar literal"),
    ("const A = 2 ^3;", "unexpected token in constant"),
    ("const A = (2 + 3^;", "expected )"),
    ("const A = 3^", "expected ;"),
    ("const A = 1 + 4 ^/ 0;", "division by zero"),
    ("const A = -4i64 ^% 0i64;", "division by zero"),
    ("const A = 2.0 ^/ 0.0;", "non-finite result"),
    ("const A = 1e308f64 ^* 3.0f64;", "non-finite result"),
    ("const A = 0 ^- 1;", "int overflow"),
    ("const A = ~0 ^+ 1;", "int overflow"),
    ("const A = ~0 ^* ~0;", "int overflow"),
    ("const A = 9223372036854775807i64 ^+ 1i64;", "i64 overflow"),
    ("const A = -9223372036854775808i64 ^% -1i64;", "i64 overflow"),
    ("const A = -9223372036854775808i64; const B = ^-A;", "i64 overflow"),
    ("const A = 1 ^+ 2i64;", "cannot apply + to int and i64"),
    ("const A = 2 ^<< 1i64;", "cannot apply <<"),
    ("const A = false && 2 ^+ false;", "cannot apply +"),
    ("const A = true || ^missing;", "unknown constant missing"),
    ("const A = 1; fn main() { ^A = 2; }", "cannot modify constant A"),
    ("const A = 3; fn f(int ^A) {}", "binding A conflicts with a constant"),
    ("const A = 3; fn main() { print(f\"雪 {^unknown}\"); }", "unknown value unknown"),
    ("const A = 3; fn f() { match 3 { A {} ^3 {} _ {} } }", "unreachable"),
    ("const A = 1.0; fn f() { match 1.0 { ^A {} _ {} } }", "cannot be patterns"),
    ("const A = " + "(" * 64 + "^1" + ")" * 64 + ";", "nesting exceeds 64 levels"),
]

with tempfile.TemporaryDirectory() as work:
    here = Path(work)
    main, extra = here / "main.rv", here / "palette.rv"
    app, module = here / "test", here / "out.rs"
    expected = None
    for stage in range(3):
        driver = ROOT / f"build/rustv{stage}"
        program = ROOT / "tests/constants.rv"
        subprocess.run([driver, "emit-module", program, "-o", module], check=True)
        if expected is not None:
            assert module.read_bytes() == expected
        expected = module.read_bytes()
        subprocess.run([driver, "build", program, "-o", app], check=True)
        assert subprocess.check_output([app]).decode() == "Pond 🐸 24 FF22CC\n"
        main.write_text('const TITLE = "Cloud"; fn main() { print(f"{BADGE} {SKY:06X}"); }')
        extra.write_text("const BADGE: text = TITLE; const SKY = 0x48 << 16 | 0x9afe;")
        for files in [(main, extra), (extra, main)]:
            subprocess.run([driver, "build", *files, "-o", app], check=True)
            assert subprocess.check_output([app]) == b"Cloud 489AFE\n"
        extra.write_text("// colors\nconst TITLE = 9;")
        result = subprocess.run([driver, "emit-module", main, extra, "-o", module],
                                capture_output=True, text=True)
        assert result.returncode and "palette.rv:2:7: duplicate constant TITLE" in result.stderr, result
        for marked, expected_error in invalid:
            prefix, _, suffix = marked.partition("^")
            main.write_text(prefix + suffix)
            line, column = prefix.count("\n") + 1, len(prefix.split("\n")[-1]) + 1
            result = subprocess.run([driver, "emit-module", main, "-o", module],
                                    capture_output=True, text=True)
            assert result.returncode == 1 and expected_error in result.stderr, (marked, result.stderr)
            assert f"main.rv:{line}:{column}:" in result.stderr, (marked, result.stderr)
print("Checked constant folding, imports, pattern coverage and diagnostic positions in three stages")
