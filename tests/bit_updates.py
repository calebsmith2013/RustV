# SPDX-License-Identifier: GPL-3.0-only
"""Compound integer updates, source diagnostics and evaluation order."""
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program


def check(driver, *args, code=0):
    answer = subprocess.run([driver, *args], text=True, capture_output=True, timeout=45)
    assert answer.returncode == code, (args, answer)
    return answer


def oracle(target):
    mask = (1 << 64) - 1
    counts = (0, 1, 2, 31, 32, 62, 63, 64, 65, 127, mask)
    output = []
    source = ["fn main() -> result<unit> {"]
    for signed in (False, True):
        values = (-2**63, -42, -1, 0, 1, 127, 2**63 - 1) if signed else (0, 1, 42, 127, 2**63, mask)
        suffix = "i64" if signed else ""
        spelling = ", ".join(f"{n}{suffix}" for n in values)
        source.extend([
            f"for x in [{spelling}] {{",
            f"  for y in [{spelling}] {{",
            "    let mut a = x; let mut b = x; let mut c = x;",
            "    a &= y; b |= y; c ^= y;",
            '    print(f"{a} {b} {c}");',
            "  }",
            f"  for count in [{', '.join(map(str, counts))}] {{",
            "    let mut a = x; let mut b = x;",
            "    a <<= count; b >>= count;",
            '    print(f"{a} {b}");',
            "  }",
            "}",
        ])
        for x in values:
            for y in values:
                output.append(f"{x & y} {x | y} {x ^ y}\n")
            for n in counts:
                left = (x << (n % 64)) & mask
                if signed and left >= 2**63:
                    left -= 2**64
                output.append(f"{left} {x >> (n % 64)}\n")
    # A propagated absent payload takes its type from the destination.
    for i, op in enumerate(("+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=")):
        source.extend([
            f"let mut cell{i} = [7i64];",
            f"let status{i} = try option {{ cell{i}[0] {op} none()?; 1 }};",
            f'if is_some(status{i}) || cell{i}[0] != 7i64 {{ return err("partial {op}"); }}',
        ])
    target.write_text("\n".join([*source, "ok(())", "}"]), encoding="utf-8")
    return "".join(output)


with TemporaryDirectory(prefix="RustV bit assignments ") as tmp:
    work = Path(tmp)
    fixture = ROOT / "tests/bit_updates.rv"
    program(work, fixture, "bit updates ok\n")
    generated = work / "oracle.rv"
    program(work, generated, oracle(generated))

    invalid = [
        ("let n = 1; n |= 1;", "cannot modify immutable binding n"),
        ("let mut n = 1; n >>= 1i64;", "expected `int`, found `i64`"),
        ("let mut n = 1i64; n ^= 1;", "expected `i64`, found `int`"),
        ("let mut n = true; n &= false;", "bit operations require int or i64"),
        ('let mut n = "hi"; n |= "x";', "bit operations require int or i64"),
        ("let mut n = [1.5]; n[0] <<= 3;", "bit operations require int or i64"),
    ]
    case = work / "probe.rv"
    for stage in STAGES:
        case.write_text("fn main(){let mut n:list<list<int>>=[[6]];n[0][0]>>=1;"
                        "let mut x=-1i64;x&=-4i64;x|=2i64;x^=3i64;x<<=(1+3);"
                        'print(f"{x}");}', encoding="utf-8")
        pretty = check(stage, "fmt", "--stdout", case).stdout
        for text in ("list<list<int>> = [[6]]", "n[0][0] >>= 1", "x &= -4i64", "x |= 2i64",
                     "x ^= 3i64", "x <<= (1 + 3)"):
            assert text in pretty, pretty
        case.write_text(pretty, encoding="utf-8")
        check(stage, "fmt", "--check", case)
        check(stage, "check", "--fast", case)
        case.write_text("fn main(){let mut n=1; n << = 1; n > > = 1; let x=n<<2; let y=x>>1;}",
                        encoding="utf-8")
        pretty = check(stage, "fmt", "--stdout", case).stdout
        assert "n << = 1;" in pretty and "n >>= 1;" in pretty
        assert "n << 2" in pretty and "x >> 1" in pretty
        case.write_text(pretty, encoding="utf-8")
        check(stage, "fmt", "--check", case)
        check(stage, "check", "--fast", case)
        for op in ("&=", "|=", "^=", "<<=", ">>="):
            case.write_text(f'fn main() {{ let mut x = 7; x {op} 2; print(int_text(x)); }}', encoding="utf-8")
            issues = json.loads(check(stage, "lint", "--json", case).stdout)
            assert not issues, (op, issues)
        for snippet, message in invalid:
            case.write_text(f"fn main() {{ {snippet} }}", encoding="utf-8")
            error = check(stage, "check", "--fast", case, code=1)
            assert message in error.stderr, (snippet, error)

print("Checked integer updates, signed shifts, aliasing, early exits, diagnostics and formatting")
