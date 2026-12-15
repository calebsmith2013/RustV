# SPDX-License-Identifier: GPL-3.0-only
"""Diagnose unsolved value types after all uses, with no backend on PATH."""
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program


def check(code, expected=None, kind="E0282"):
    source.write_text(code, encoding="utf-8")
    baseline = None
    for driver in STAGES:
        result = subprocess.run([driver, "check", "--fast", "--lib", "--json", source],
                                env=dict(os.environ, PATH=""), capture_output=True,
                                timeout=45, encoding="utf-8")
        assert result.returncode == int(expected is not None), (code, driver, result)
        diagnostics = json.loads(result.stdout)["diagnostics"]
        if baseline is None:
            baseline = diagnostics
        assert baseline == diagnostics, (driver, code, diagnostics, baseline)
        if expected:
            assert diagnostics[0]["code"] == kind and expected in diagnostics[0]["message"], (code, diagnostics)
            if kind == "E0282":
                assert diagnostics[0]["help"], diagnostics
        else:
            assert not diagnostics, (code, diagnostics)
    return baseline


with TemporaryDirectory(prefix="RustV inference ") as tmp:
    work = Path(tmp)
    source = work / "case.rv"
    for expr, shape in [
        ("none()", "option<_>"),
        ("none::<list<_>>()", "option<list<_>>"),
        ("ok(3)", "result<int, _>"),
        ("err(true)", "result<_, bool>"),
        ("ok::<_, _>(7)", "result<int, _>"),
        ("try result { 3 }", "result<int, _>"),
        ("[]", "list<_>"),
        ("list<_>()", "list<_>"),
        ("map<text, _>()", "map<text, _>"),
        ("set<_>[]", "set<_>"),
        ("map<_, _>[]", "map<_, _>"),
        ("|entry| entry", "fn(_) -> _"),
        ("box(none())", "option<_>"),
        ("list_len([])", "list<_>"),
        ("if true { none() } else { return; }", "option<_>"),
        ("match true { true { none() } false { none() } }", "option<_>"),
    ]:
        issues = check("fn example(){ let _ = " + expr + "; }", shape)
        assert len(issues) == 1, (expr, issues)
    code = 'fn example(){ print("🌱"); let (a,b) = (none(), 1); let _ = a == none(); }'
    issue, = check(code, "option<_>")
    span = issue["location"]
    assert span["start"] == code.encode().index(b"none") and span["end"] - span["start"] == 4
    for call in ["size()", "size::<_>()", "size::<list<_>>()"]:
        issue, = check(f"fn size<T>() -> int {{ 4 }} fn example() {{ let n = {call}; }}", "type argument 1")
        assert "::<" in issue["help"][0] and "`n`" not in issue["help"][0]
    blank = "fn blank<T>() -> list<T> { list<T>() } "
    issue, = check(blank + "fn f(){ let mut xs = blank(); }", "type argument 1")
    assert "give `xs` a concrete type" in issue["help"][0], issue
    issue, = check(blank + "fn f(){ let count = list_len(blank()); }", "type argument 1")
    assert "`count`" not in issue["help"][0], issue
    issue, = check("fn f(){ let pairs = [(1, none())]; }", "option<_>")
    assert "give `pairs` a concrete type" in issue["help"][0], issue
    check(blank + "fn f(){ let xs: list<text> = blank(); }")
    check("enum Item<T> { Empty, Full(T) } fn f(){ let item=Item::Empty; }", "type argument 1")
    check("fn f(){ let sorted = sorted_by([1], |x| x, true); }", "expected `int`", "E0308")
    check("fn f(){ let sorted = sorted_with([1], |x, y| 0); }", "expected `bool`", "E0308")
    check("fn f(){ let x: list<text> = sorted_by([1], |n| n); }", "expected", "E0308")
    check("fn f(){ let a = none(); let n: int = true; }", "expected `int`", "E0308")
    for expr in ["loop {}", "if true { return; } else { return; }", "[loop {}]",
                 "try option { return; }", "some(loop {})", "none() == none()"]:
        check("fn example(){ let value = " + expr + "; }")
    check("struct sorted_by(int key); fn example(){ let row = sorted_by(4); }")
    check("fn sorted_with(int n)->int { n } fn example(){ let row = sorted_with(4); }")
    check("fn example(){ let mut xs=[]; let ys=xs; push(xs,42); let n=list_len(ys); }")
    check("fn example(){ let f = |v| v; let b = f(true); }")
    program(work, ROOT / "tests/inference_holes.rv", "inferred types ok\n")
print("Unsolved types, constraints from later uses, sorted callbacks and diverging expressions passed")
