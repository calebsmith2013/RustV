# SPDX-License-Identifier: GPL-3.0-only
"""Check structured control flow with a small exhaustive branch oracle."""
from itertools import product
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program


def run(stage, code, valid, reason=None, *, native=False):
    source.write_text(code)
    args = [stage, "check", "--lib"]
    env = dict(os.environ, RUSTV_RAW_ERRORS="1")
    if not native:
        args.extend(["--fast", "--json"])
        env["PATH"] = ""
    result = subprocess.run([*args, source], cwd=work, env=env, timeout=45,
                            capture_output=True, encoding="utf-8")
    assert result.returncode == (0 if valid else 1), (code, result)
    if native:
        return
    data = json.loads(result.stdout)
    assert data["ok"] == valid
    if reason:
        assert any(reason in row["message"] for row in data["diagnostics"]), (code, data)
    return data


def check(body, valid, reason=None, output="int", *, backend=False):
    code = f"fn sample(bool n) -> {output} {{ {body} }}\n"
    results = [run(driver, code, valid, reason) for driver in STAGES]
    assert all(row == results[0] for row in results), (code, results)
    if backend:
        run(STAGES[-1], code, valid, native=True)


missing = "can finish without a value"
fallback = "else block of a let binding must exit"
unit = "found `unit`"
integer = "found `int`"
with TemporaryDirectory(prefix="RustV control paths ") as tmp:
    work = Path(tmp)
    source = work / "flow.rv"
    program(work, ROOT / "tests/control_paths.rv", "21 22 4 16\n")

    for good in [
        "if n { return 1; } 2", "while true { if n { return 2; } }",
        "while true { loop {break;} continue; }", "loop { break 4; }",
        "loop { if n { return 3; } continue; };", "for i in 0..4 {return i;} 4",
        "let some(x) = some(1) else { loop {} }; x",
        "let some(x) = some(1) else { if n {return 2;} else {return 3;} }; x",
        "let f: fn(int) -> int = |v| {if n {return v;} 3}; f(1)",
        "let _ = try option { return 2; };",
        "let x = if n { return 1; } else { return 2; };",
        "return 1; let x = 2;", "if n {2} else {3}; return 4;",
        "let some(x) = some(4) else { loop { loop {break;} } }; x",
    ]:
        check(good, True, backend=True)
    for body, reason in [
        ("", missing), ("let x = 1;", missing), ("1;", missing),
        ("if n { return 1; }", unit), ("if n {1} else {2};", missing),
        ("if n { return 3; } else { let x = 1; }", missing),
        ("while n { return 4; }", missing), ("for i in 0..3 { return i; }", missing),
        ("while true { if n { break; } }", missing), ("loop { break; }", unit),
        ("loop { break 3; };", missing), ("let _ = try option { let x = some(3)?; return x; };", missing),
        ("let f: fn(int) -> int = |x| { let i = x; }; 1", missing),
        ("let g: fn() -> int = || {return 4;};", missing),
        ("let some(x) = some(1) else { 4 }; x", fallback),
        ("let some(x) = some(1) else { if n {return 3;} }; x", fallback),
        ("let some(x) = some(1) else { while true {break;} }; x", fallback),
        ("let some(x) = some(1) else { let f: fn() -> int = || {return 3;}; }; x", fallback),
        ("let x: option<int> = try option { let inner = 3; }; 2", missing),
        ("let x = n && loop { return 3; };", missing),
        ("let x = n || loop { return 3; };", missing),
        ("let x = n && n == loop { return 3; };", missing),
        ("match n { true { return 2; } false { let x = 1; } }", missing),
    ]:
        check(body, False, reason, backend=True)
    for bad in ["while n { 2 }", "for i in 1..3 { 4 }", "loop { 2 }",
                "if n { 4 } else { 5 } let x=3;", "loop { break 3; } let x=3;",
                "match n { true { 2 } false { 3 } } let x=3;"]:
        check(bad, False, integer, "unit", backend=True)

    # A branch that always exits supplies the bottom type. A branch that
    # reaches its final expression can supply int or implicit unit.
    kinds = {"return 1;": "exit", "loop {}": "exit", "3": "int", "let x = 1;": "unit"}
    total = 0
    for a, b, c in product(kinds, repeat=3):
        for expression in [
            f"if n {{ {a} }} else if !n {{ {b} }} else {{ {c} }}",
            f"match n {{ true if n {{ {a} }} true {{ {b} }} false {{ {c} }} }}",
        ]:
            produced = {kinds[a], kinds[b], kinds[c]} - {"exit"}
            check(expression, produced <= {"int"})
            check(expression + ";", not produced)
            check(expression + "; 4", len(produced) <= 1)
            total += 3

print(f"Control paths passed native and synchronous output, backend comparisons and {total} branch cases")
