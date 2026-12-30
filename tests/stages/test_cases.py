# SPDX-License-Identifier: GPL-3.0-only
"""Reproduce a property failure through the native test runner."""
from pathlib import Path
import re
import subprocess
import tempfile

from library_reference import run_reference
from module_examples import ROOT, STAGES


def suite(driver, source, success=True):
    result = subprocess.run([driver, "test", source], text=True, encoding="utf-8",
                            capture_output=True, timeout=180)
    assert (result.returncode == 0) == success, result
    return result.stdout + result.stderr


with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    failed = work / "reducers.rv"
    failed.write_text('''use std test;
fn test_age() -> result<unit> {
    test.integers(42, 100, 1000, |n| n < 17)
}
fn test_labels() -> result<unit> {
    test.table([("a", 1), ("b", 0), ("c", 3)], |n| {
        if n != 0 { return err(f"got {n}"); }
        ok(())
    })
}
fn test_z() -> bool { true }
''', encoding="utf-8")
    baseline = None
    for i, driver in enumerate(STAGES):
        module = work / f"test{i}.rs"
        subprocess.run([driver, "emit-module", ROOT / "core/test/test.rv", "-o", module],
                       timeout=60, check=True)
        good = suite(driver, ROOT / "tests/programs/runtime/test_cases.rv")
        assert "3 passed, 0 failed" in good, good
        output = suite(driver, failed, False)
        assert "1 passed, 2 failed" in output and "ok  test_z" in output, output
        assert "case 0 (a): got 1\ncase 2 (c): got 3" in output, output
        assert "Running 3 tests" in output, output
        assert "FAILED  test_age (defined at " in output, output
        assert "FAILED  test_labels (defined at " in output, output
        assert "test suite failed" in output, output
        for args, success, message in [
            (["--list", "--filter", "age"], True, "test_age  "),
            (["--list", "--filter", "missing"], False, "no cases matched"),
            (["--coverage", "--filter", "missing"], False, "no cases matched"),
            (["--filter", "test_z"], True, "Running 1 test"),
        ]:
            run = subprocess.run([driver, "test", failed, *args], capture_output=True, text=True,
                                 encoding="utf-8", timeout=180)
            assert (run.returncode == 0) == success, run
            assert message in run.stdout + run.stderr, run
            assert "test_labels" not in run.stdout, run
        match = re.search(r"seed 42, case (\d+) \(trial (\d+)\): failed for 17 \(original (\d+)\)", output)
        assert match and int(match[3]) >= 17, output
        record = module.read_bytes(), match[0]
        if baseline is None:
            baseline = record
        assert record == baseline
    run_reference(STAGES[-1], work, "test", {
        "Check rows of data": "rows passed\n",
        "Generate repeatable inputs": "draws passed\n",
        "Reduce a counterexample": "first rejected value 37\n",
    })
print("Parameterized tests, seeded properties, failure reduction and replay passed")
