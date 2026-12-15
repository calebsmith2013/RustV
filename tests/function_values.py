# SPDX-License-Identifier: GPL-3.0-only
"""Stored functions work across value boundaries without borrowing the caller."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program


with TemporaryDirectory(prefix="RustV functions ") as folder:
    work = Path(folder)
    source = ROOT / "tests/function_values.rv"
    program(work, source, "42 start increment 7\n")
    sample = work / "main.rv"
    funcs = work / "helpers.rv"
    funcs.write_text("""module numbers;
pub fn plus(int n) -> fn(int) -> int { |v| v + n }
pub fn neg(bool value) -> bool { !value }
""", encoding="utf-8")
    sample.write_text("""use local numbers as math;
use std seq;
use std option;
fn apply(int n, fn(int) -> int f) -> int { f(n) }
fn make(int n) -> fn(int) -> int { print("function"); math.plus(n) }
fn read() -> int { print("argument"); 6 }
fn main() {
    let invert = math.neg;
    let xs = seq.map([1, 2, 3], math.plus(10));
    let yes = invert(false);
    let plus = math.plus(4);
    let selected = apply(5, option.unwrap_or_else(some(plus), || plus));
    if selected != 9 { print("optional callback failed"); }
    let total = apply(f: make(3), n: read());
    print(f"{xs[1]} {yes} {total}");
    let report: fn(int) -> unit = |n| { print(f"job {n}"); };
    spawn report(total);
}
""", encoding="utf-8")
    formatted = work / "fmt" / "main.rv"
    formatted.parent.mkdir()
    for stage in STAGES:
        text = subprocess.check_output([stage, "fmt", "--stdout", source], text=True)
        formatted.write_text(text, encoding="utf-8")
        assert subprocess.check_output([stage, "fmt", "--stdout", formatted], text=True) == text
        subprocess.run([stage, "check", formatted], check=True)
        app = work / "functions"
        subprocess.run([stage, "build", sample, funcs, "-o", app], check=True)
        assert subprocess.check_output([app], text=True) == "function\nargument\n12 true 9\njob 9\n"
    for fragment, error in [
        ("fn bad(fn() -> int f) -> fn() -> int { || f() }", "cannot capture borrowed callback f"),
        ("fn bad() { let mut n = 3; let f = || { n += 1; n }; }", "cannot modify immutable binding n"),
        ("fn bad() { let f: fn(int) -> int = |x| x; f(); }", "1 argument"),
        ("fn bad() -> fn(int) -> int { |x| missing }", "unknown value missing"),
        ("fn bad() -> fn(int) int { |x| x }", "expected -, got int"),
        ("fn bad() -> fn(int) -> int { |x| true }", "expected `int`, found `bool`"),
    ]:
        sample.write_text(fragment + "\nfn main() {}", encoding="utf-8")
        errors = []
        for stage in STAGES:
            result = subprocess.run([stage, "check", sample], text=True, capture_output=True, timeout=60)
            assert result.returncode and error in result.stderr and "main.rv:1:" in result.stderr, (fragment, result)
            errors.append(result.stderr)
        assert len(set(errors)) == 1, errors
    print("Stored functions, returned closures, snapshots, higher-order calls and diagnostics passed")
