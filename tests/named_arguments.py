# SPDX-License-Identifier: GPL-3.0-only
"""Named calls preserve evaluation order, generic inference and callback slots."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program, run

with TemporaryDirectory(prefix="RustV named calls ") as directory:
    work = Path(directory)
    source = ROOT / "tests/named_arguments.rv"
    program(work, source, "read 3\nread 1\nread 2\nread 8\ntotal=123 456 24 96\n")
    project = work / "modules"
    project.mkdir()
    (project / "main.rv").write_text("""use local orders as cart;
fn count() -> int { 4 }
fn main() -> result<unit> {
    let value = cart.apply::<int>(f: |a, b| a * b, count: count(), item: 3);
    let reordered = cart.charge(units: 3, count: 2);
    print(f"{value} {reordered}");
    ok(())
}
""", encoding="utf-8")
    (project / "ops.rv").write_text("""module orders;
fn count() -> int { 42 }
pub fn apply<T>(T item, int count, fn(T, int) -> int f) -> int {
    f(item, count)
}
pub fn charge(int count, int units) -> int { count * 10 + units }
""", encoding="utf-8")
    typed = work / "decode.rv"
    typed.write_text("""use std json;
fn pair(text key, int amount) -> text { f"{key} {amount}" }
fn main() -> result<unit> {
    print(pair(amount: json.decode("7")?, key: "ok"));
    ok(())
}
""", encoding="utf-8")
    formatted = work / "formatted.rv"
    child = work / "spawn.rv"
    child.write_text("""fn log(text name, int code) { print(f"{name} {code}"); }
fn main() { spawn log(code: 12, name: "child"); }
""", encoding="utf-8")
    for stage in STAGES:
        text = subprocess.check_output([stage, "fmt", "--stdout", source], text=True)
        assert "bill(plus: |item| item.price + 1" in text and "third: read(3)" in text, text
        formatted.write_text(text, encoding="utf-8")
        assert subprocess.check_output([stage, "fmt", "--stdout", formatted], text=True) == text
        subprocess.run([stage, "check", formatted], check=True, timeout=60)
        assert run(work, project, stage) == "12 23\n"
        assert run(work, child, stage) == "child 12\n"
        assert run(work, typed, stage) == "ok 7\n"

    invalid = work / "invalid.rv"
    for call, error in [
        ("f(thrid: 3, first: 1, second: 2)", "did you mean `third`?"),
        ("f(first: 1, first: 2, third: 3)", "argument first was supplied more than once"),
        ("f(1, first: 2, third: 3)", "argument first was supplied more than once"),
        ("f(third: 3, 1, 2)", "positional arguments must come before named arguments"),
        ("f(second: 2, first: 1)", "missing argument third"),
        ("f(1, 2, third:)", "expected a value for argument third"),
        ('print(value: "ok")', "named arguments need a function declared in RustV source"),
        ("Point(x: 1, y: 2)", "for named record fields"),
    ]:
        invalid.write_text("fn f(int first, int second, int third) {}\nstruct Point(int x, int y);\n"
                           + "fn main() { " + call + "; }\n", encoding="utf-8")
        errors = []
        for stage in STAGES:
            result = subprocess.run([stage, "check", invalid], text=True, capture_output=True, timeout=40)
            assert result.returncode and error in result.stderr, (stage, call, result.stderr)
            assert "invalid.rv:3:" in result.stderr
            errors.append(result.stderr)
        assert len(set(errors)) == 1, errors
    # Backend type errors must point to the original value, including
    # when a temporary holds the first value for a later parameter.
    bad = 'fn main() { print(label(count: "wrong", word: "hi")); }'
    invalid.write_text('fn label(text word, int count) -> text { word }\n' + bad, encoding="utf-8")
    for stage in STAGES:
        result = subprocess.run([stage, "check", invalid], text=True, capture_output=True, timeout=40)
        assert result.returncode and "expected `int`, found `text`" in result.stderr, result
        assert "invalid.rv:2:" + str(bad.index('"wrong"') + 1) + ":" in result.stderr, result
    print("Named calls, local modules, spawned calls, callback inference and 9 diagnostics passed")
