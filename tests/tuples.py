# SPDX-License-Identifier: GPL-3.0-only
"""Tuple syntax, semantics and source diagnostics across the compiler stages."""
from pathlib import Path
from tempfile import TemporaryDirectory
import subprocess

from module_examples import ROOT, STAGES, program, run

with TemporaryDirectory(prefix="rustv tuples ") as directory:
    work = Path(directory)
    source = ROOT / "tests/tuples.rv"
    program(work, source, "red 12 14 ok\na 4\nb 3\nred 4 8\n10 2\n")
    sample = ROOT / "tests/tuple_json.rv"
    for stage in STAGES:
        assert run(work, sample, stage) == '{"pair":["A",18446744073709551615],"units":[[0],[1]]}\n7 a true\n'
        formatted = subprocess.check_output([stage, "fmt", "--stdout", source], text=True)
        assert "let mut (a, b)" in formatted and "pair.0.1 += pair.1.data.0" in formatted
        again = work / "formatted.rv"
        again.write_text(formatted)
        assert subprocess.check_output([stage, "fmt", "--stdout", again], text=True) == formatted
        subprocess.run([stage, "check", again], check=True)

    invalid = work / "bad.rv"
    for body, message in [
        ("let (n, n) = (2, 3);", "duplicate binding n"),
        ("let v = (3, 4); print(v.01);", "invalid tuple index 01"),
        ("let v = (3, 4); print(v.1_0);", "invalid tuple index 1_0"),
        ("let (x, y, z) = (1, 2);", "tuple"),
        ("let v = (1, 2); print(v.2);", "no field"),
        ("let v: (int, bool) = (3, 4);", "bool"),
        ("let (some(n), _) = (some(2), true);", "expected else"),
        ("let mut (some(n), _) = (some(1), 2) else { return; };", "let-else bindings are immutable"),
        ("let v = match (1, 2) { (a, b) { a } (3, 4) { 0 } };", "unreachable"),
        ("let v = match (1, 2) { (0, _) { 1 } (_, _, _) { 0 } };", "tuple pattern with 2 fields"),
        ("let v = match (true, 3) { (false, _) { 2 } };", "not covered"),
    ]:
        invalid.write_text("fn main() { " + body + " }\n")
        errors = []
        for stage in STAGES:
            failure = subprocess.run([stage, "check", invalid], capture_output=True, text=True)
            assert failure.returncode and message in failure.stderr, (body, stage, failure.stderr)
            errors.append(failure.stderr)
        assert len(set(errors)) == 1, errors

print("Tuple values, updates, patterns, JSON and diagnostics passed")
