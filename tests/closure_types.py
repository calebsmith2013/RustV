# SPDX-License-Identifier: GPL-3.0-only
"""Resolve nested generic parameters supplied after a closure."""
from pathlib import Path
import subprocess
import tempfile

from module_examples import ROOT, STAGES, program

INVALID = [
    ('let f = |x: int| x + 1; let n = f("a");', 'E0308'),
    ('let f = |x: Row| x.name; let n = f(7);', 'E0308'),
    ('let f = |x| x.name; let n = f(7);', 'E0609'),
    ('let f = |x| x.item.len; let n = f(Cell(Row("hi")));', 'E0609'),
    ('let f = |x| x.item.name; let a = f(Cell(Row("hi"))); let b = f(Cell(3));', 'E0308'),
    ('let f = |x: Cell<_>| x.item.name; let a = f(Cell(1));', 'E0609'),
    ('let f = |x: _| x;', 'E0282'),
    ('let f = |x: Bad| x;', 'unknown type'),
    ('let f = |x:| 3;', 'expected identifier'),
    ('let f: fn(int)->int = |x: text| 2;', 'E0308'),
]

with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    source = ROOT / "tests/closure_types.rv"
    program(work, source, "fern a fern\n")
    for stage in STAGES:
        subprocess.run([stage, "fmt", "--check", source], check=True, timeout=15)
        test = work / "example.rv"
        for snippet, message in INVALID:
            test.write_text("struct Row(text name); struct Cell<T>(T item); fn main() { "
                            + snippet + " }", encoding="utf-8")
            result = subprocess.run([stage, "check", "--fast", test],
                                    capture_output=True, text=True, timeout=20)
            assert result.returncode and message in result.stderr, (stage, snippet, result.stderr)
        # A backend-only Send error must still identify the expression,
        # including when earlier inferred arguments changed byte offsets.
        test.write_text("struct Cell<T>(T item);\n"
                        "fn probe<T>(Cell<T> data) -> T {\n"
                        "    let add = |x| x + 1; let value = add(3);\n"
                        "    let take = |x| x.item; take(data)\n"
                        "}\nfn main() {}\n", encoding="utf-8")
        result = subprocess.run([stage, "build", test, "-o", work / "bad"],
                                capture_output=True, text=True, timeout=60)
        assert result.returncode and "example.rv:4:16:" in result.stderr, (stage, result.stderr)
print("later callback uses, nested generics, typed patterns and diagnostics ok")
