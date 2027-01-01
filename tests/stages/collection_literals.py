# SPDX-License-Identifier: GPL-3.0-only
"""Check ordered literal semantics, local name resolution and comprehensions."""
from pathlib import Path
import subprocess
import tempfile

from module_examples import ROOT, STAGES, program, run

with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    source = ROOT / "tests/programs/language/collection_literals.rv"
    program(work, source, "read 1\nread 2\nread 1\nread 3\n4 5 11\n")
    formatted = work / "formatted.rv"
    for stage in STAGES:
        assert run(work, ROOT / "tests/programs/language/collection_literals_json.rv", stage) == "5 3 2\n"
        text = subprocess.check_output([stage, "fmt", "--stdout", source], text=True)
        assert 'map<text, int>["x" => b[0]]' in text and "list<int>[7; 3]" in text
        formatted.write_text(text, encoding="utf-8")
        assert subprocess.check_output([stage, "fmt", "--stdout", formatted], text=True) == text
        subprocess.run([stage, "check", formatted], check=True)
    invalid = work / "invalid.rv"
    for expr, error in [
        ("map<int>[]", "expected ,, got >"),
        ("array<int>()", "expected [, got ("),
        ("set<int>(0)", "expected ), got 0"),
        ("map<text, list<int>>[for i in 0..3 { i }, 1]", "expected ] after a map comprehension"),
        ('map["x", 1]', "expected => between a map key and its value"),
        ('map["x" =>]', "expected an expression before ]"),
        ("set[..]", "expected a set expression after .."),
        ("map[..]", "expected a map expression after .."),
        ("set[for n in [1] { n }, 2]", "expected ] after a set comprehension"),
        ("map[for i in 0..3 { i }]", "a map comprehension needs a (key, value) pair"),
        ("map[for i in 0..3 { (i,i,i) }]", "a map comprehension needs a (key, value) pair"),
        ('map<text, int>[for i in 0..3 { ("x", false) }]', "expected `int`, found `bool`"),
        ("map[1.0 => 2]", "expected a totally ordered type"),
        ("set[for v in [1f64] { some(v) }]", "expected a totally ordered type"),
        ("map<(int, f32), bool>()", "expected a totally ordered type"),
        ("set<list<f32>>[]", "expected a totally ordered type"),
        ("set[1, false]", "expected `int`, found `bool`"),
        ("list<int>[false]", "expected `int`, found `bool`"),
        ('map[1 => "yes", 2 => false]', "expected `text`, found `bool`"),
        ('map["x" => 3, ..set[3]]', "expected `map<"),
        ("set[1, ..[2, 3]]", "expected `set<"),
    ]:
        invalid.write_text("fn main() { let a = " + expr + "; }", encoding="utf-8")
        for flags in ([], ["--fast"]):
            diagnostics = []
            for stage in STAGES:
                result = subprocess.run([stage, "check", *flags, invalid], text=True, capture_output=True, timeout=45)
                assert result.returncode == 1 and error in result.stderr, (expr, stage, flags, result.stderr)
                diagnostics.append(result.stderr)
            assert len(set(diagnostics)) == 1, diagnostics
print("Collection literals, comprehensions, spread order, formatting and 21 native and fast diagnostics passed")
