# SPDX-License-Identifier: GPL-3.0-only
"""Check omitted arguments in RustV, generated modules and synchronous programs."""
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program, run

with TemporaryDirectory(prefix="RustV defaults ") as directory:
    work = Path(directory)
    source = ROOT / "tests/default_arguments.rv"
    program(work, source, "read 3\nread 1\nread 2\nread 6\n123 456 5\n")
    project = work / "modules"
    project.mkdir()
    (project / "main.rv").write_text("""use local pricing as p;
fn tax() -> int { 100 }
fn main() {
    let value = p.total(30, tip: 7);
    print(f"{value}");
    spawn p.report();
}
""", encoding="utf-8")
    (project / "prices.rv").write_text("""module pricing;
fn tax() -> int { 5 }
pub fn total(int base, int extra = tax(), int tip = 0) -> int { base + extra + tip }
pub fn report(text message = "done") { print(message); }
""", encoding="utf-8")
    formatted = work / "formatted.rv"
    invalid = work / "bad.rv"
    for stage in STAGES:
        assert run(work, project, stage) == "42\ndone\n"
        text = subprocess.check_output([stage, "fmt", "--stdout", source], text=True)
        formatted.write_text(text, encoding="utf-8")
        assert subprocess.check_output([stage, "fmt", "--stdout", formatted], text=True) == text
        subprocess.run([stage, "check", formatted], check=True, timeout=60)
    cases = [
        ("fn f(int n = ) {}", "expected a default value for n"),
        ("fn f(int n = m, int m = 0) {}", "unknown value m"),
        ("fn f(int n = n) {}", "unknown value n"),
        ('fn f(int n = "bad") {}', 'expected `int`, found `text`'),
        ("fn f(fn(int) -> int g = f) {}", "callback parameters cannot have default values"),
        ("fn f(int a, int b = 1) { f(); }", "missing argument a"),
        ("fn f(int a = 3, int b) { f(7); }", "missing argument b"),
        ("fn f(int a = 3) { f(1, a: 2); }", "argument a was supplied more than once"),
        ("fn f(int a = 3) { f(1, 2); }", "expects 1 argument, got 2"),
    ]
    for fragment, message in cases:
        invalid.write_text(fragment + "\nfn main() {}", encoding="utf-8")
        errors = set()
        for stage in STAGES:
            result = subprocess.run([stage, "check", invalid], capture_output=True, text=True, timeout=45)
            assert result.returncode and message in result.stderr, (stage, fragment, result.stderr)
            assert "bad.rv:1:" in result.stderr and "panicked" not in result.stderr, result.stderr
            errors.add(result.stderr)
        assert len(errors) == 1, (fragment, errors)
    print("Parameter defaults, dependent values, callback forwarding, modules and diagnostics passed")
