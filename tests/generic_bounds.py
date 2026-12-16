# SPDX-License-Identifier: GPL-3.0-only
"""Generic bounds across the seed, rebuilt compilers and synchronous output."""
from pathlib import Path
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
demo = root / "examples/generic_totals.rv"
expected = "Score: 11\nTeam: Blue Birds\nGap: 12\nGap: 8\nGap: 1.5\nGap: 0.75\n"
more = """
fn scale<T: number + show>(mut T value, T factor) -> text {
    value *= factor;
    value /= factor;
    value -= factor;
    value %= factor;
    value += factor;
    return f"{value}";
}
fn label<T: send + eq + show>(T n, T other) -> text {
    return if n == other { f"{n}" } else { "miss" };
}
enum Tally<T: add> { Combined(T), Empty }
fn merge<T: ord + add>(T x, T y) -> Tally<T> {
    return if x < y { Tally::Combined(x + y) } else { Tally::Empty };
}
fn main() {
    print(scale(7, 2));
    print(label(true, true));
    if let Tally::Combined(v) = merge("a", "b") { print(v); }
}
"""
bad = [
    ("fn a<T: json>(T value) {}", "the json bound requires use std json"),
    ("use std json; fn a<T>(text x) -> result<T> { json.decode(x) }", "declare `T: json`"),
    ("use std json; struct Bag(int n); fn a<T: json>(T x) {} fn main() { a(Bag(1)); }",
     "expected a JSON-compatible type"),
    ("fn a<T: number + number>() {}", "duplicate bound number for T"),
    ("fn a<T: eq + display>() {}", "unknown bound display for T"),
    ("fn a<T: show +>() {}", "expected identifier, got >"),
    ("fn a<T: add + ord +", "unexpected end of file"),
    ("fn a<T>(T x) -> T { x + x }", "declare `T: add`"),
    ("fn a<T>(T x) -> T { x * x }", "declare `T: number`"),
    ('fn a<T>(T x) -> text { f"{x}" }', "declare `T: show`"),
    ("fn a<T: number>(T x) {} fn main() { a(true); }", "the `number` bound requires an integer or float"),
    ("fn a<T: add + show>(T x) {} fn main() { a(false); }", "the `add` bound requires text or numbers"),
    ("fn a<T: show>(T x) {} fn main() { a([1]); }", "interpolation requires text"),
    ('struct Pair<T: number>(T value); fn main() { Pair("no"); }', "the `number` bound requires an integer or float"),
]

with tempfile.TemporaryDirectory() as tmp:
    folder = Path(tmp)
    source = folder / "bounds.rv"
    output = folder / "bounds.rs"
    emitted = []
    for stage in range(3):
        driver = root / "build" / f"rustv{stage}"

        def run(*args):
            return subprocess.check_output([driver, *args], text=True, cwd=folder, timeout=90)

        assert run("run", demo) == expected
        source.write_text(more)
        assert run("run", source) == "3\ntrue\nab\n"
        run("emit-sync", demo, "-o", output)
        emitted.append(output.read_bytes())
        for program, message in bad:
            source.write_text(program)
            result = subprocess.run([driver, "check", "--lib", source], capture_output=True, text=True, timeout=40)
            assert result.returncode == 1 and message in result.stderr, (driver, program, message, result.stderr)
            assert "rv_T" not in result.stderr and "rustv_std::" not in result.stderr, result.stderr
    assert len(set(emitted)) == 1
    with output.open("a") as f:
        f.write("\nfn main() { rustv::rv_main(); }\n")
    exe = folder / "run.exe"
    subprocess.run(["rustc", "--edition=2021", "-A", "warnings", output, "-o", exe], check=True)
    assert subprocess.check_output([exe], text=True) == expected
print("Three stages and a synchronous host agreed on combined generic bounds and compiler hints")
