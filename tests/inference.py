# SPDX-License-Identifier: GPL-3.0-only
"""Semantic diagnostics must precede code generation, even with no host on PATH."""
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import STAGES, program


def check(work, source, expected, extra=None):
    path = work / "input.rv"
    path.write_bytes(source.replace("\n", "\r\n").encode("utf-8"))
    sources = [path]
    if extra:
        other = work / "other.rv"
        other.write_text(extra, encoding="utf-8")
        sources.append(other)
    reports = []
    for stage in STAGES:
        for operation in ("emit-module", "emit-sync", "check"):
            target = work / "unchanged.rs"
            target.write_text("keep", encoding="utf-8")
            command = [stage, operation, *sources]
            if operation != "check":
                command.extend(["-o", target])
            run = subprocess.run(command, capture_output=True, text=True, timeout=20,
                                 env=dict(os.environ, PATH="", RUSTV_RAW_ERRORS="0"))
            assert run.returncode and "panicked" not in run.stderr, (command, run.stderr)
            assert target.read_text(encoding="utf-8") == "keep"
            for fragment, wanted, found in expected:
                index = source.index(fragment)
                row = 1 + source.count("\n", 0, index)
                col = index - source.rfind("\n", 0, index)
                detail = f"input.rv:{row}:{col}: error[E0308]: expected `{wanted}`, found `{found}`"
                assert detail in run.stderr, (command, detail, run.stderr)
            assert run.stderr.count("error[E0308]") == len(expected), run.stderr
            reports.append(run.stderr)
    assert len(set(reports)) == 1, reports
    return reports[0]


with TemporaryDirectory(prefix="RustV types ") as directory:
    work = Path(directory)
    errors = check(work, '''fn unused() -> int { "oops" }
fn main() {
    if false { print(f"🌙 {size(true)}"); }
    let second: bool = size(3);
    print("ok");
}''', [('"oops"', "int", "text"), ("true", "int", "bool"), ("size(3)", "bool", "int")],
                   "fn size(int n) -> int { n }")
    assert "function defined at " in errors and "other.rv:1:1" in errors
    assert "size(▶true)" in errors, errors
    check(work, '''fn first<T>(T a, T b) -> T { a }
fn reduce<T>(list<T> items, T fallback) -> T { fallback }
fn main() {
    let value = first(4, 5);
    let bad: text = value;
    let wrong = first(true, 9);
    let nested = reduce([1, 2], "bad");
    let options: option<(bool, int)> = some((true, false));
    let mixed = [1, "two", 3];
}''', [("value;", "text", "int"), ("9)", "bool", "int"), ('"bad"', "int", "text"),
       ("some((true", "int", "bool"), ('"two"', "int", "text")])
    check(work, '''struct Gauge(int count);
impl Gauge { fn level(self, int n = "no") -> int { return false; } }
fn main() {
    if 42 { print("never"); }
    let item = Gauge(7);
    let reading = item.level(n: "high");
    let mark = match true { true if 83 { 1 } _ { 0 } };
}''', [('"no"', "int", "text"), ("false;", "int", "bool"), ("42", "bool", "int"),
       ('"high"', "int", "text"), ("83", "bool", "int")])
    check(work, '''fn nested() -> bool { 4 + 3 * 2 }
fn wrong() {
    let mut points = 3;
    points = false;
    points += "three";
}
fn check_flags() {
    let active = 4 < 8;
    if active && 7 { print("never"); }
    let mark: text = 1 + 2 * 3 < 9 && !false || 8 >= 9;
}
fn main() {
    if false { let label = "name" + 3; }
    let bits = 42i64 >> 2i64;
    let flag = !19;
    let pair = 4 * (2 + "x");
}''', [("4 + 3", "bool", "int"), ("false;", "int", "bool"), ('"three"', "int", "text"),
       ("7 {", "bool", "int"), ("1 + 2", "text", "bool"), ("3; }", "text", "int"),
       ("2i64;", "int", "i64"), ("19", "bool", "int"), ('"x"', "int", "text")])
    check(work, """fn bad() {
    let sparse = list<int>[1, false, 3];
    let flags = set<_>[true, 5];
    let lookup = map<text, int>[42 => "wrong", ..set[true]];
    let pairs = map[1 => "x", 2 => false];
    let swapped: map<int, text> = map<text, int>();
    let mut labels = list<text>();
    labels[0] = 99;
    let rows: list<_> = [("pear", 3)];
    let ripe: bool = rows[0].1;
    let hidden: _ = 3;
    let name: text = hidden;
    let wrong = set[2, ..[1, 4]];
    let updates = map<text, _>["n" => 2, "active" => true,];
}
fn main() {}
""", [
        ("false, 3", "int", "bool"), ("5]", "bool", "int"), ("42 =>", "text", "int"),
        ('"wrong"', "int", "text"), ("set[true]", "map<text, int>", "set<bool>"),
        ("false];", "text", "bool"), ("map<text, int>()", "int", "text"),
        ("99;", "text", "int"), ("rows[0]", "bool", "int"), ("hidden;", "text", "int"),
        ("[1, 4]", "set<int>", "list<int>"), ("true,];", "int", "bool"),
    ])
    reads = check(work, """fn passthrough<T>(T x) -> T { x }
fn bad() -> result<int> {
    let mut rows = [[("pear", 9), ("berry", 2)]];
    let word: int = rows[0][1].0;
    let flag: bool = passthrough(rows)[0][0].1;
    rows[0][false].0 = 12;
    rows[0][0].1 += "bad";
    let flat = [6, 7, 8];
    let a: text = flat[1..3];
    let b = flat["a"..=true];
    let c: bool = hex"fe"[0];
    let d: text = passthrough(ok(32))?;
    let pair = (45, "book");
    let e: bool = pair.0;
    let f = pair.2;
    let g = "word"[0];
    let h = 18[..];
    let i = 4?;
    return ok(true);
}
fn main() {}
""", [
        ("rows[0][1].0", "int", "text"), ("passthrough(rows)", "bool", "int"),
        ("false]", "int", "bool"), ("12;", "text", "int"), ('"bad"', "int", "text"),
        ("flat[1..3]", "text", "list<int>"), ('"a"..', "int", "text"), ("true]", "int", "bool"),
        ('hex"fe"', "bool", "int"), ("passthrough(ok(32))", "text", "int"),
        ("pair.0", "bool", "int"), ("ok(true);", "int", "bool"),
    ])
    for fragment, code, message in [
        ("15:18", "E0609", "no field `.2` on `(int, text)`"),
        ("16:19", "E0608", "an index needs a list or bytes"),
        ("17:15", "E0608", "a slice needs a list, bytes or text"),
        ("18:14", "E0277", "`?` expects an option or result"),
    ]:
        assert f"input.rv:{fragment}: error[{code}]: {message}" in reads, reads
    fields = '''fn identity<T>(T value) -> T { value }
fn unused() {
    let enabled = false;
    print(f"📝 {identity(enabled):+} {2.5f64:#x} {3:.1%} {[1]} {some(2)}");
}
fn main() {}'''
    field_source = work / "fields.rv"
    field_source.write_text(fields, encoding="utf-8")
    messages = [
        ("identity(enabled)", "the + sign needs int, i64, f32 or f64, found `bool`"),
        ("2.5f64", "formats need int or i64, found `f64`"),
        ("3:", "precision needs f32 or f64, found `int`"),
        ("[1]", "interpolation requires text, a number or a boolean, found `list<int>`"),
        ("some(2)", "interpolation requires text, a number or a boolean, found `option<int>`"),
    ]
    for driver in STAGES:
        for mode in ("emit-module", "emit-sync", "check"):
            target = work / "unwritten.rs"
            command = [driver, mode, field_source] + ([] if mode == "check" else ["-o", target])
            proc = subprocess.run(command, capture_output=True, encoding="utf-8", timeout=30,
                                  env=dict(os.environ, PATH="", RUSTV_RAW_ERRORS="0"))
            assert proc.returncode and not target.exists(), proc
            assert proc.stderr.count("error[E0277]") == len(messages), proc.stderr
            for word, text in messages:
                col = fields.splitlines()[3].index(word) + 1
                assert any(f"fields.rv:4:{col}:" in line and text in line
                           for line in proc.stderr.splitlines()), proc.stderr

    invalid = work / "operators.rv"
    invalid.write_text("""fn identity<T>(T value) -> T { value }
fn main() {
    let mut flag = false;
    flag += true;
    let other = flag + false;
    let bits = identity(3.0) | 4.5;
    let word = ~"bits";
    let negative = -42;
    let missing = true * true;
}
""", encoding="utf-8")
    for stage in STAGES:
        for mode in ("emit-module", "emit-sync", "check"):
            command = [stage, mode, invalid] + ([] if mode == "check" else ["-o", work / "bad.rs"])
            proc = subprocess.run(command, capture_output=True, text=True, timeout=20,
                                  env=dict(os.environ, PATH="", RUSTV_RAW_ERRORS="0"))
            assert proc.returncode and proc.stderr.count("error[E0277]") == 6, proc.stderr
            for line, message in [(4, "`+=` expects"), (5, "`+` expects"),
                                  (6, "bit operations"), (7, "bit operations"),
                                  (8, "negation requires"), (9, "arithmetic requires")]:
                assert any(f"operators.rv:{line}:" in text and message in text
                           for text in proc.stderr.splitlines()), proc.stderr

    valid = work / "valid.rv"
    valid.write_text('''type Note = text;
fn identity<T>(T value) -> T { value }
fn choose<T>(list<T> items, T otherwise) -> T { otherwise }
fn render(Note value) -> text { value }
fn main() -> result<unit> {
    let size: i64 = ((1i64 << 4) + -1i64) >> 1;
    let mut filled = 2 * 3 + 4 == 10 && size == 7i64;
    filled = !filled || (~1 & 6) == 6;
    if !filled { return err("precedence"); }
    let mut groups = [[("pine", 5)]];
    groups[0][0].1 += 3;
    let row: (text, int) = identity(groups)[0][0];
    let digits: bytes = hex"00aaff"[1..=2];
    let sample: int = digits[0];
    let name: text = identity(ok(row.0))?;
    if row.1 != 8 || sample != 170 || name[..2] != "pi" { return err("projection"); }
    let count: int = identity(5);
    let empty: list<bool> = [];
    let yes: bool = choose(empty, true);
    let more: list<(_, int)> = [("oak", 2), row];
    let first: text = more[0].0;
    let ids: list<int> = [1, ..[2, 3], count];
    let table: map<text, _> = map[..map["oak" => 1], name => count];
    let labels = set<text>[name, ..set["oak"]];
    let words: option<(text, int)> = some((name, count));
    let action: fn(int) -> text = |n| { return f"{name} {n}"; };
    let copy = match some(true) { some(name) { name } none() { false } };
    if yes && copy { print(action(list_len(ids))); }
    ok(())
}''', encoding="utf-8")
    program(work, valid, "pine 4\n")
print("RustV checked returns, calls, nested types, indexing, tuple fields and propagation before host compilation")
