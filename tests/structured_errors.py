# SPDX-License-Identifier: GPL-3.0-only
"""Trace error origins through real files, nested calls and library aliases."""
import os
from pathlib import Path
import subprocess
import tempfile

from library_reference import run_reference
from module_examples import ROOT, STAGES, SUFFIX, program

with tempfile.TemporaryDirectory(prefix="RustV traced chains ") as directory:
    work = Path(directory)
    helper = work / "référence file.rv"
    main = work / "main.rv"
    expression = '    let label = "雪🌲"; e.trace(e.trace(e.capture(err::<int>("bad")), label), "outer")'
    helper.write_bytes(('use std error as e;\r\nfn fail() -> result<int, e.Error> {\r\n' +
                        expression + '\r\n}\r\n').encode("utf-8"))
    main.write_text("""use std error;
fn main() -> result<unit> {
    let err(problem) = fail() else { return err("success"); };
    print(error.report(problem));
    ok(())
}
""", encoding="utf-8")
    outer = expression.index("e.trace") + 1
    inner = expression.rindex("e.trace") + 1
    expected = f"outer at {helper.name}:3:{outer}: 雪🌲 at {helper.name}:3:{inner}: bad\n"
    emitted = work / "trace.rs"
    executable = work / ("check" + SUFFIX)
    invalid = work / "bad.rv"
    invalid.write_text("""use std error;
fn wrong() -> result<int> { error.capture(parse_int("1")) }
fn broken() -> bool { error.here().line }
fn typo() -> text { error.here().sourc }
""", encoding="utf-8")
    for driver in STAGES:
        proc = subprocess.run([driver, "check", "--fast", "--lib", invalid],
                              env=dict(os.environ, PATH=""), capture_output=True, text=True)
        assert proc.returncode == 1 and "error.Error" in proc.stderr, proc
        assert "expected `bool`, found `int`" in proc.stderr and "did you mean `source`?" in proc.stderr, proc.stderr
        for inputs in [(helper, main), (main, helper)]:
            subprocess.run([driver, "emit-module", *inputs, "-o", emitted], check=True)
            code = emitted.read_text(encoding="utf-8")
            assert "__RUSTV_ERROR_SITES" in code and work.name not in code
            subprocess.run([driver, "build", *inputs, "-o", executable], check=True)
            assert subprocess.check_output([executable], encoding="utf-8", timeout=30) == expected
    program(work, ROOT / "tests/structured_errors.rv", "explain\n[quantity] missing at items.csv:4:7\n")
    run_reference(STAGES[-1], work, "error", {
        "Keep an error code and input position":
            "count at 12,4\nReading orders\n  caused by [count] Missing count at orders.csv:12:4\n",
        "Follow an error through a program": "2\nReading count\nExpected digits\nExpected digits\n",
        "Cross a text error boundary": "Orders: Import: No rows\n7\n",
    })
print("Typed chains preserve source positions, Unicode columns, nested causes and snapshots")
