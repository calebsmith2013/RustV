# SPDX-License-Identifier: GPL-3.0-only
"""Check seed and RustV syntax trees through their code and source diagnostics."""
from pathlib import Path
import subprocess
import tempfile

from module_examples import program as check_program, run

ROOT = Path(__file__).resolve().parents[1]
stages = [ROOT / "build" / f"rustv{i}" for i in range(3)]
programs = [
    """
fn compute(int n) -> option<int> {
    let mut total = 0;
    for i in 0..n {
        if i == 0 { continue; }
        while true { total += i; break; }
    }
    if total == 0 { return none(); }
    return some(total,);
}
fn use_answer() -> result<int> {
    let some(n) = compute(7) else { return err("empty"); };
    return ok(n);
}
""",
    """
fn consume() {
    let mut data = [[1, 2], [3, 4]];
    let locations = [0, 1];
    data[locations[1]][locations[0]] += 7;
    let list = 3;
    let map = 9;
    let set = 12;
    if list < map && set > 0 {
        let a = list<list<int>>();
        let b = map<text, list<int>>();
        let c = set<int>();
    }
    let b = b"hello";
    let c = hex"526f";
    let d = -9223372036854775808i64;
    let value = ~0;
    let yes = !(1 > 2);
    let unit_value = ();
    return;
}
""",
    """
fn caption(text name, int n) -> text {
    let label = if name == "luna" { "moon" } else { name };
    let suffix = match n { 1 { "star" } _ { "stars" } };
    return f"{label}: {n} {suffix}";
}
fn child() {}
fn fire() {
    spawn child();
    if "a" != "b" { print(caption("a", 1)); }
}
""",
    """
fn borrow_text(text s) -> text { return owned(borrow(s)); }
fn load() -> bytes { return embed_bytes("packet.dat"); }
fn note() -> text { return embed_text("packet.dat",); }
""",
]
# ^ marks the expected error, measured in Unicode scalars even after emoji.
errors = [
    ("fn main() { ^break; }", "break outside a loop"),
    ("fn main() { ^continue; }", "continue outside a loop"),
    ("fn main() { ^break 1; }", "break outside a loop"),
    ("fn main() { while true { ^break 1; } }", "only loop can break with a value"),
    ("fn main() { loop { for i in 0..1 { ^break i; } } }", "only loop can break with a value"),
    ("fn main() { loop { continue ^1; } }", "expected ;, got 1"),
    ("use std seq; fn main() { loop { seq.map([1], |n| { ^break n; }); } }", "break outside a loop"),
    ("fn main() { while true { break ^} }", "expected ;, got }"),
    ("fn main() { let v = ^try { 3 }; }", "choose try option { ... } or try result { ... }"),
    ("fn main() { let v = try result ^3; }", "expected {, got 3"),
    ("fn main() { let v = try option { ^break; }; }", "break outside a loop"),
    ("fn main() { let mut ^; }", "expected identifier"),
    ("fn main() { let mut ^some(x) = none() else { return; }; }", "let-else bindings are immutable"),
    ("fn main() { let text = \"🌿\"; let a = ^; }", "expected an expression before ;"),
    ("fn main() { let missing = none(^1); }", "expected ), got 1"),
    ("fn main() { let wrong = some(^); }", "expected an expression before )"),
    ("fn main() { let wrong = (^,); }", "expected an expression before ,"),
    ("fn main() { let wrong = hex^\"abc\"; }", "hex byte literal requires pairs"),
    ("fn main() { let wrong = -^9223372036854775809i64; }", "i64 exceeds native range"),
    ("fn main() { return (true^; }", "expected ), got ;"),
    ("fn main() { let mut^", "unexpected end of file"),
    ("fn main() { let a = embed_text(^", "unexpected end of file"),
    ("fn main() { while true { continue^", "unexpected end of file"),
    ("fn main() { let value = none(^", "unexpected end of file"),
    ("fn main() { let broken = ^", "unexpected end of file"),
]

with tempfile.TemporaryDirectory() as tmp:
    directory = Path(tmp)
    (directory / "packet.dat").write_bytes(b"rustv")
    source = directory / "input.rv"
    target = directory / "generated.rs"

    loops = ROOT / "tests" / "loop_values.rv"
    check_program(directory, loops, "found 5 at 2, 17 10\n")
    attempts = ROOT / "tests" / "try_blocks.rv"
    check_program(directory, attempts, "15 10 11 2\n")
    for stage in stages:
        assert run(directory, ROOT / "tests/try_blocks_json.rv", stage) == "37 12 true\n"
        text = subprocess.check_output([stage, "fmt", "--stdout", attempts], text=True)
        assert "try option {" in text and "try result {" in text
        source.write_text(text, encoding="utf-8")
        assert subprocess.check_output([stage, "fmt", "--stdout", source], text=True) == text
        subprocess.run([stage, "check", source], check=True)
        formatted = subprocess.check_output([stage, "fmt", "--stdout", loops], text=True)
        assert 'break ("found", item);' in formatted and 'break [10, 20];' in formatted
        source.write_text(formatted, encoding="utf-8")
        assert subprocess.check_output([stage, "fmt", "--stdout", source], text=True) == formatted
        subprocess.run([stage, "check", source], check=True)
        for body, error in [
            ("let n: int = loop { break false; };", "expected `int`, found `bool`"),
            ('let x = loop { if true { break 1; } break "bad"; };', "expected `int`, found `text`"),
            ("let n = loop { 42 };", "expected `unit`, found `int`"),
            ("let v: result<int> = try result { some(3)? };", "try result needs a result before ?"),
            ('let v: option<int> = try option { parse_int("3")? };', "try option needs an option before ?"),
            ("let v = try option { 1? };", "`?` expects an option or result"),
            ("let v = try option { let a = 3; a }; print(int_text(a));", "unknown value a"),
        ]:
            source.write_text("fn main() { " + body + " }", encoding="utf-8")
            result = subprocess.run([stage, "check", source], text=True, capture_output=True)
            assert result.returncode and error in result.stderr, (stage, result.stderr)

    def emit(stage):
        return subprocess.run([stage, "emit-module", source, "-o", target],
                              text=True, capture_output=True, timeout=20)

    for program in programs:
        source.write_text(program, encoding="utf-8")
        outputs = []
        for stage in stages:
            result = emit(stage)
            assert result.returncode == 0, (stage, result.stderr)
            outputs.append(target.read_bytes())
            target.unlink()
        assert len(set(outputs)) == 1, program

    for invalid, message in errors:
        before, after = invalid.split("^")
        source.write_text(before + after, encoding="utf-8")
        location = f"{source}:1:{len(before) + 1}: "
        diagnostics = []
        for stage in stages:
            result = emit(stage)
            assert result.returncode == 1 and location + message in result.stderr, (stage, invalid, result.stderr)
            diagnostics.append(result.stderr)
        assert len(set(diagnostics)) == 1, diagnostics
print(f"Compared primary expressions and statement forms in {len(programs)} modules and {len(errors)} located errors across three stages")
