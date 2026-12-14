# SPDX-License-Identifier: GPL-3.0-only
"""Run RustV tests as a user would, including deliberate case failures."""
from pathlib import Path
import os
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
driver = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "build/rustv").resolve()

with tempfile.TemporaryDirectory(prefix="RustV suite ") as tmp:
    root = Path(tmp)

    def run(*args, error=None, cwd=root, env=None):
        result = subprocess.run([driver, *args], cwd=cwd, text=True, encoding="utf-8",
                                capture_output=True, timeout=120, env=env)
        if error is None:
            assert result.returncode == 0, (args, result)
        else:
            assert result.returncode and error in result.stderr, (args, error, result)
        return result.stdout + result.stderr

    lib = root / "my library"
    run("new", "--lib", lib)
    run("fmt", "--check", lib)
    assert "test_double" in run("test", "--list", lib)
    single = run("test", lib)
    assert "Running 1 test\n" in single and "1 passed, 0 failed" in single, single
    (lib / "lib_test.rv").write_text("fn test_broken_in_dependency(){not_a_call();}")
    (lib / "lib.rv").write_text("fn double(int n) -> int { return 2*n; }\nfn test_dependency()->bool{return false;}\n")
    work = root / "tool"
    work.mkdir()
    (work / "RustV.toml").write_text('[dependencies]\nmaths = "../my library"\n')
    (work / "main.rv").write_text('fn main() { print("only run me in an application"); }\n'
                                 'fn test_inline() -> bool { return double(1) == 2; }\n')
    test = work / "more_test.rv"
    test.write_text('''use std test;
fn test_answer() {
    test.equal(double(21), 42);
    test.not_equal([true, false], [false, true]);
}
fn bench_double() -> bool { return double(3) == 6; }
''')
    sub = work / "tests"
    fixtures = sub / "fixtures"
    fixtures.mkdir(parents=True)
    fixtures.joinpath("greeting.txt").write_bytes(b"hello")
    fixtures.joinpath("raw").write_bytes(b"\xff")
    examples = re.findall(r'^\x60{3}rustv(?: playground[^\n]*)?\n(.*?)^\x60{3}', (ROOT / "docs/api/test.md").read_text(),
                          re.MULTILINE | re.DOTALL)
    for index, source in enumerate(examples):
        (sub / f"example{index}.rv").write_text(source.split("fn main()")[0])
    (work / "inputs.test.rv").write_text('''use std test;
fn test_fixture_paths() {
    test.expect(is_err(test.fixture("../main.rv")), "no parent traversal");
    test.expect(is_err(test.fixture("raw")), "expected utf-8");
    test.expect(is_err(test.fixture("missing")), "missing fixture");
}
''')
    names = run("test", "--list", cwd=fixtures)
    assert "test_dependency" not in names and "bench_" not in names
    assert all(name in names for name in ("test_answer", "test_inline", "test_greeting", "test_score"))
    output = run("test", work)
    assert "5 passed, 0 failed" in output and "only run" not in output, output
    assert "1 passed, 0 failed" in run("test", "--filter", "answ", cwd=sub)
    assert "test_greeting" not in run("test", "--list", test)
    timing = run("test", work, "--bench", "--iterations", "5")
    assert "Running 1 benchmark\n" in timing and "ns/iteration (5 iterations)" in timing, timing
    run("test", "--iterations", "5", work, error="needs --bench")
    run("test", work, "--bench", "--iterations", "0", error="10000000")
    run("test", work, "--filter", "missing", error="no cases matched")
    failures = work / "fails_test.rv"
    failures.write_text('''use std test;
fn test_a_result() -> result<unit> { return err("expected error"); }
fn test_a_false() -> bool { return false; }
fn test_a_code() -> int { return 2; }
fn test_a_assert() { test.equal(2, 3); }
fn test_a_close() { test.close(0.1, 0.9, 0.01); }
fn test_z_later() { print("still running"); }
''')
    result = run("test", work, error="test suite failed")
    for item in ["expected error", "expected 3, received 2", "returned false", "FAILED  test_a_close",
                 "still running", "6 passed, 5 failed", "fails_test.rv:"]:
        assert item in result, result
    assert "fails_test.rv:5:22: expected 3, received 2" in result, result
    assert "fails_test.rv:6:21: expected" in result, result
    assert "FAILED  test_a_assert (defined at " in result, result
    assert "panicked at" not in result, result
    raw = run("test", "--filter", "a_assert", work, error="test suite failed",
              env=dict(os.environ, RUSTV_RAW_ERRORS="1"))
    assert "panicked at" in raw and "expected 3, received 2" in raw, raw
    label = 'checked {values} 雪.rv' if os.name == "nt" else 'checked "{values}" 雪.rv'
    helper = root / label
    helper.write_text('''module checks;
use std test as verify;
pub fn helper() {
    print("🚆"); verify.expect(false, "from helper");
}
fn test_async() { spawn verify.not_equal(2, 2); }
fn test_precise() { verify.close64(1.0f64, 2.0f64, 0.01f64); }
fn test_many() { verify.equal(1, 1); verify.equal(2, 3); }
''', encoding="utf-8")
    suite = root / "external.rv"
    suite.write_text("use local checks;\nfn test_other_file() { checks.helper(); }\n")
    diagnostics = run("test", suite, helper, error="test suite failed")
    for expected in ["4:17: from helper", "6:25: expected different values", "7:21: expected 2",
                     "8:38: expected 3, received 2"]:
        assert f"{label}:{expected}" in diagnostics, diagnostics
    module = root / "example.rs"
    run("emit-module", suite, helper, "-o", module)
    code = module.read_text()
    assert "__RUSTV_TEST_SITES" not in code and "__rustv_assert" not in code, code
    failures.write_text("fn test_wrong(int n) {}")
    run("test", "--list", work, error="without parameters")
    failures.write_text("fn test_inline() {}")
    run("test", "--list", work, error="duplicate test_inline")
    assert "only run me" in run("run", work)
    assert not list(work.glob(".rustv-*"))
    print(driver.name, "passed test discovery, isolation, fixtures, benchmarks and application separation")
