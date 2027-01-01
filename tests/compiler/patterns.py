"""Execution and diagnostics for literal matches, let-else and fallible main."""
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]


def check(stage, work):
    app = work / "app"
    source = work / "program.rv"
    subprocess.run([stage, "build", ROOT / "tests/programs/language/patterns.rv", "-o", app], check=True)
    for inputs, status, lines, error in [
        ([], 7, [], ""),
        (["0"], 0, ["read", "zero", "counted"], ""),
        (["1"], 11, ["read", "many", "counted"], ""),
        (["2"], 12, ["read", "many", "counted"], ""),
        (["3"], 13, ["read", "many", "counted"], ""),
        (["18446744073709551615"], 25, ["read", "many", "counted"], ""),
        (["bad"], 1, ["read"], "Error: expected a number\n"),
    ]:
        run = subprocess.run([app, *inputs], text=True, capture_output=True, timeout=10)
        assert (run.returncode, run.stderr) == (status, error), run
        # A child may finish before or after the parent prints.
        output = run.stdout.splitlines()
        output.remove("joined")
        assert output == lines, run

    source.write_text('fn main() -> result<unit> { parse_int("9")?; return ok(()); }')
    subprocess.run([stage, "build", source, "-o", app], check=True)
    subprocess.run([app], check=True)
    subprocess.run([stage, "build", ROOT / "tests/programs/language/alternatives.rv", "-o", app], check=True)
    actual = subprocess.check_output([app], text=True, timeout=15)
    assert actual.splitlines() == ["read", "9", "9", "agree", "4", "other", "first",
                                   "first", "second", "2", "9"], (stage, actual)
    actual = subprocess.check_output([stage, "run", ROOT / "tests/programs/language/pattern_captures.rv"], text=True, timeout=60)
    assert actual.splitlines() == ["teal-teal", "other", "5 from 3", "6 = 6", "3 with 2 left",
                                   "autumn", "3 in true", "whole"], (stage, actual)
    actual = subprocess.check_output([stage, "run", ROOT / "examples/pattern_captures.rv"], text=True, timeout=60)
    assert actual.splitlines() == ["Comets opened with 3 and played 2 more games", "Bonus for 3", "Bonus for 5"]
    subprocess.run([stage, "build", ROOT / "tests/programs/types/sparse_records.rv", "-o", app], check=True)
    subprocess.run([app], check=True, timeout=15)
    subprocess.run([stage, "build", ROOT / "tests/programs/language/filter_loops.rv", "-o", app], check=True)
    actual = subprocess.check_output([app], text=True, timeout=15)
    assert actual == "once\n2 Pip / 4 Rae\n", (stage, actual)
    result = subprocess.run([stage, "build", ROOT / "tests/programs/language/list_patterns.rv", "-o", app],
                            text=True, capture_output=True, check=True)
    assert not result.stderr, result.stderr
    actual = subprocess.check_output([app], text=True, timeout=15)
    assert actual == "7 8\nonce\nguard 1\nguard 2\npairs\n", (stage, actual)
    subprocess.run([stage, "build", ROOT / "tests/programs/language/list_spread.rv", "-o", app], check=True)
    actual = subprocess.check_output([app], text=True, timeout=15)
    assert actual == "one 0\npair 1\none 3\npair 4\none 6\n", (stage, actual)
    subprocess.run([stage, "build", ROOT / "tests/programs/language/comprehensions.rv", "-o", app], check=True)
    actual = subprocess.check_output([app], text=True, timeout=15)
    assert actual == "bound 0\nbound 6\nread 2\nread bad\ncollected\n", (stage, actual)
    subprocess.run([stage, "build", ROOT / "tests/programs/language/let_chains.rv", "-o", app], check=True)
    actual = subprocess.check_output([app], text=True, timeout=15)
    assert actual == "read 1\nread 2\nread 3\nread end\nlit\nbool\nor\nread 5\nready\n", (stage, actual)
    subprocess.run([stage, "build", ROOT / "tests/programs/language/nested_patterns.rv", "-o", app], check=True)
    actual = subprocess.check_output([app], text=True, timeout=15)
    assert actual.splitlines() == ["label", "base", "read", "read", "read", "snow",
                                   "right", "left", "ready"], actual
    actual = subprocess.check_output([stage, "run", ROOT / "tests/programs/types/typed_patterns.rv"], text=True, timeout=60)
    assert actual.splitlines() == ["Basil found 15", "Basil", "3 and 2 more", "Moon", "go", "1", "2",
                                   "once", "Won 4", "letter"], (stage, actual)
    # A nested arm and guard must be lowered once, even when alternatives
    # compare different strings in the same position.
    for guard in (False, True):
        expr = 'probe()'
        for _ in range(14):
            test, body = (f" if {expr}", "true") if guard else ("", expr)
            expr = f'match some("a") {{ some("a") | some("b"){test} {{ {body} }} _ {{ false }} }}'
        source.write_text('fn probe() -> bool { return true; } fn main() { let value = ' + expr + '; }')
        target = work / "factored.rs"
        subprocess.run([stage, "emit-module", source, "-o", target], check=True, timeout=10)
        # Count the call in main. A direct scalar body and its async entry
        # point also mention the function name before the match.
        main = target.read_text().split("fn rv_main()", 1)[1]
        assert main.count("rv_probe(") == 1 and target.stat().st_size < 20_000
    # First create thousands of disjoint spans, then bridge their gaps in
    # reverse order. The one remaining interval reaches the largest int.
    even = list(range(0, 4096, 2))
    digits = " | ".join(map(str, even + [n+1 for n in reversed(even)]))
    source.write_text("fn main() { match 1 { " + digits + " {} 4096..=0xffffffffffffffff {} } }")
    subprocess.run([stage, "emit-module", source, "-o", target], check=True, timeout=10)
    # A variant with one payload must also merge ranges as they arrive.
    # Comparing every arm with every earlier pattern here grows quadratically.
    wrapped = " | ".join("N::Value(" + n + ")" for n in digits.split(" | "))
    source.write_text("enum N { Value(int) } fn main() { match N::Value(1) { " +
                      wrapped + " {} N::Value(4096..=0xffffffffffffffff) {} } }")
    subprocess.run([stage, "emit-module", source, "-o", target], check=True, timeout=10)
    bad = [
        ('if let some(n) | none() = some(2) {}', "must bind the same names"),
        ('let [x] | [x, y] = [1] else { return; };', "must bind the same names"),
        ('while let 1 | 1 = 2 {}', "duplicate or unreachable"),
        ('let [a, a] = [1, 2] else { return; };', "duplicate binding a"),
        ('if let [a, ..a] = [1] {}', "duplicate binding a"),
        ('if let [..a, ..b] = [1] {}', "only one .."),
        ('let row = [..];', "expected a list expression after .."),
        ('let row = [0, .., 2];', "expected a list expression after .."),
        ('let row = [..[1, 2]; 3];', "a repeated list needs one value"),
        ('let row = [1, 2; 3];', "a repeated list needs one value"),
        ('if let [a] = [1] { a += 1; }', "immutable binding a"),
        ('for [a, b] in [[1, 2]] {}', "for pattern must always match"),
        ('match [1] { [] {} [_, _, ..] {} }', "list match has a gap"),
        ('match [1] { [1, ..] {} [1, 2] {} _ {} }', "duplicate or unreachable"),
        ('match [1] { [.., 1] {} [2, 1] {} _ {} }', "duplicate or unreachable"),
        ('match [1] { [] {} [_, ..] {} _ {} }', "duplicate or unreachable"),
        ('match [1] { [x] | [a, b] {} _ {} }', "same names"),
        ('match some([1]) { some([]) {} none() {} }', "list match has a gap"),
        ('match 1 { Pair::{x: [1], ..} {} }', "fallback for the remaining fields"),
        ('match [1] { true {} [1] {} _ {} }', "expected a matching"),
        ('match some(2) { some(2) {} none() {} }', "final _ arm"),
        ('match some(false) { some(true) {} none() {} }', "bool matches"),
        ('match some(some(2)) { some(some(_)) {} none() {} }', "match requires"),
        ('match some(2) { some(_) {} some(2) {} none() {} }', "duplicate or unreachable"),
        ('match some(2) { some(2..=3) {} some(0x3) {} _ {} }', "duplicate or unreachable"),
        # Guarded alternatives compare named fields independently of source
        # order, without losing the positions of nested list literals.
        ('match Pair::{x: 0, y: ["q"]} { Pair::{x: _, y: ["q", ..]} | Pair::{y: ["q", ..], x: _} if true {} _ {} }',
         "duplicate or unreachable"),
        ('match [1] { [.., 0x1] | [.., 1] if true {} _ {} }', "duplicate or unreachable"),
        ('match 2 { 0..3 {} 0..=2 {} _ {} }', "duplicate or unreachable"),
        ('match 2 { 0..5 {} 5..=9 {} 1..8 {} _ {} }', "duplicate or unreachable"),
        ('match 2 { 4..=9 | 0..4 | 2..=7 {} _ {} }', "duplicate or unreachable"),
        ('match 2 { 0..2 {} 3..=4 {} 2 {} 0..5 if true {} _ {} }', "duplicate or unreachable"),
        ('match some(2) { some(2..=4) {} some(0..2) {} some(0..=4) {} _ {} }', "duplicate or unreachable"),
        ('match some(true) { some(true) {} some(false) {} some(_) {} none() {} }', "duplicate or unreachable"),
        ('match 0 { 0..18446744073709551615 {} }', "final _ arm"),
        ('match 0 { 0..=18446744073709551615 if true {} 1 {} }', "final _ arm"),
        ('match 0i64 { -9223372036854775808i64..0i64 {} 1i64..=9223372036854775807i64 {} }', "final _ arm"),
        ('match 2 { 1 | 1 if false {} _ {} }', "duplicate or unreachable"),
        ('match -1i64 { -3i64..0 {} _ {} }', "same integer type"),
        ('match 2 { 2..2 {} _ {} }', "empty integer range"),
        ('match 2 { 5..=1 {} _ {} }', "empty integer range"),
        ('for some(n) in [some(1)] {}', "for pattern must always match"),
        ('for some(n) in [some(1)] {}', "Use for let"),
        ('for let n, some(n) in [some(1)] {}', "duplicate binding n"),
        ('for let some(n) in [some(1)] { n += 1; }', "immutable binding n"),
        ('for let some(n) in [some(1)] {} print(int_text(n));', "unknown value n"),
        ('for let n, 2 in 0..3 {}', "integer range loop takes one binding"),
        ('let xs = [for i in 0..4 { i }]; print(int_text(i));', "unknown value i"),
        ('let xs = [for x in [1] if let some(y) = some(x) { y }]; print(int_text(y));', "unknown value y"),
        ('let xs = [for n in [2] if n > 0 { n += 1; n }];', "immutable binding n"),
        ('let xs = [for some(x) in [some(1)] { x }];', "Use for let"),
        ('let xs = [for x in [1] { x }, 2];', "expected ] after a list comprehension"),
        ('if let some(x) = some(1) && let some(x) = some(x) {}', "duplicate binding x"),
        ('if let some(n) = some(1) && n > 0 { n += 1; }', "immutable binding n"),
        ('if true && let some(x) = some(1) {} else { print(int_text(x)); }', "unknown value x"),
        ('while let some(x) = some(1) && x < 2 { break; } print(int_text(x));', "unknown value x"),
        ('if let some(n) = some(1) && n == 2 || n == 1 {}', "put || in parentheses"),
        ('if true || false && let some(x) = some(1) {}', "put || in parentheses"),
        ('for Pair::{x: true, ..} in [1] {}', "for pattern must always match"),
        ('for x, Pair::{x, ..} in [1] {}', "duplicate binding x"),
        ('for Pair::{x, ..} in [1] { x = 3; }', "immutable binding x"),
        ('for Pair::{x, ..} in [1] {} print(int_text(x));', "unknown value x"),
        ('let 1..=2 = 1;', "expected else"),
        ('match ok(2) { ok(some(a)) | ok(none()) {} _ {} }', "same names"),
        ('if let some(Pair::{x, y: x}) = value {}', "duplicate binding x"),
        ('if let Pair::{x: _, x: _} = value {}', "duplicate field x"),
        ('if let Pair::{.., x} = value {}', "must be last"),
        ('let pair = Pair::{x: 2, x: 3};', "duplicate field x"),
        ('let pair = Pair::{missing};', "unknown value missing"),
        ('let x = 1; let p = Pair::{..x, x};', "base value must be last"),
        ('let x = 1; let p = Job::Done::{..x};', "only records"),
        ('let x = 1; let p = lantern.DayPhase::Dawn::{..x};', "only records"),
        ('let some(some(n)) = some(some(1)) else { return; }; n = 2;', "immutable binding n"),
        ('if let some(some(s)) = some(some(1)) {} else { print(int_text(s)); }', "unknown value s"),
        ('match some(1) { ' + 'some(' * 100 + 'v' + ')' * 100 + ' {} _ {} }', "pattern nesting"),
        ('let x = if true { 1 } else if false { 2 };', "expected else"),
        ('let n = if let some(x) = some(1) { x } else if x > 0 { 1 } else { 0 };', "unknown value x"),
        ('let n = if false { 0 } else if let some(x) = some(1) { x } else { x };', "unknown value x"),
        ('let some(x) = some(2) else { print(int_text(x)); return; };', "unknown value x"),
        ('let some(x) = some(x) else { return; };', "unknown value x"),
        ('let some(x) = some(2) else { return; }; x += 1;', "immutable binding x"),
        ('let x = 0; let some(x) = some(2) else { return; };', "duplicate binding x"),
        ('let mut some(x) = some(2) else { return; };', "let-else bindings are immutable"),
        ('match 9 { 0o10 {} 8 {} _ {} }', "duplicate or unreachable"),
        ('match 9 { 9 {} }', "final _ arm"),
        ('match -1i64 { -1i64 {} }', "final _ arm"),
        ('match -1i64 { -0xffi64 | -255i64 {} _ {} }', "duplicate or unreachable"),
        ('match 0i64 { -0i64 {} 0i64 {} _ {} }', "duplicate or unreachable"),
        ('match -1i64 { -1 {} _ {} }', "i64 suffix"),
        ('match -1i64 { -1i64 {} 0 {} _ {} }', "matching literal"),
        ('match true { true {} }', "bool matches"),
        ('match "abc" { "ab" {} 2 {} _ {} }', "matching literal"),
        ('match "a" { "a" {} _ {} "b" {} }', "duplicate or unreachable"),
        (r'match "a" { "\x61" {} "\u{61}" {} _ {} }', "duplicate or unreachable"),
        ('match 8 { 0o10 | 8 {} _ {} }', "duplicate or unreachable"),
        ('match 1 { 1 {} 1 | 2 if true {} _ {} }', "duplicate or unreachable"),
        ('match true { true if true {} false {} }', "bool matches"),
        ('match some(2) { some(n) if n == 2 {} none() {} }', "match requires"),
        ('match some(2) { some(n) | none() {} }', "same names"),
        ('let n = 2; match some(2) { none() | some(n) {} }', "same names"),
        ('match "y" { "y" | _ {} }', "wildcard"),
        ('match 2 { 2 | "a" {} _ {} }', "matching literal"),
        ('match "a" { "a" if x {} _ {} }', "unknown value x"),
        ('match 2 { 1..=5 as n {} 2 {} _ {} }', "duplicate or unreachable match arm"),
        ('match some(2) { some(n) as n {} _ {} }', "duplicate binding n"),
        ('match 3 { 3 as _ {} _ {} }', "expected a binding name after as"),
        ('match 3 { 3 as a as b {} _ {} }', "only one as binding"),
        ('match 3 { 1 as a | 2 as b {} _ {} }', "must bind the same names"),
        ('match 3 { 3 as a {} _ {} } print(int_text(a));', "unknown value a"),
    ]
    for body, message in bad:
        source.write_text("fn main() { " + body + " }")
        run = subprocess.run([stage, "emit-module", source, "-o", work / "out.rs"],
                             text=True, capture_output=True)
        assert run.returncode and message in run.stderr, (stage, body, run)
    for body in ['let some(x) = some(1) else { print("bad"); };',
                 'match 2 { "two" {} _ {} }', 'let n = 2i64 + 3;', 'let n = -1i64 << 2i64;',
                 'for n in -1i64..2 {}', 'let invalid = [1, 2][-1i64];']:
        source.write_text("fn main() { " + body + " }")
        run = subprocess.run([stage, "build", source, "-o", app], capture_output=True)
        assert run.returncode, body


with tempfile.TemporaryDirectory() as tmp:
    for n in range(3):
        check(ROOT / "build" / f"rustv{n}", Path(tmp))
