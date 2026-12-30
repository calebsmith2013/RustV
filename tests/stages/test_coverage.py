# SPDX-License-Identifier: GPL-3.0-only
"""Check RustV coverage against source lines, isolated cases and LCOV files."""
from pathlib import Path
import os
import subprocess
import tempfile

from module_examples import STAGES


def invoke(driver, *args, error=None):
    result = subprocess.run([driver, "test", *args], cwd=work, capture_output=True,
                            text=True, encoding="utf-8", timeout=180)
    text = result.stdout + result.stderr
    if error is None:
        assert result.returncode == 0, text
    else:
        assert result.returncode and error in text, text
    return text


def records(path):
    data = {}
    for record in path.read_text(encoding="utf-8").strip().split("end_of_record"):
        if not record.strip():
            continue
        name, file, *hits, total, covered = record.strip().splitlines()
        assert name == "TN:RustV" and file.startswith("SF:"), record
        branches = [line for line in hits if line.startswith("BRDA:")]
        found, taken = hits[-2:]
        assert found == f"BRF:{len(branches)}" and taken == f"BRH:{sum(b.split(',')[-1] not in ('0', '-') for b in branches)}", record
        hits = [hit for hit in hits if hit.startswith("DA:")]
        lines = {int(k): int(v) for k, v in (hit[3:].split(",") for hit in hits)}
        assert len(lines) == len(hits) and total == f"LF:{len(hits)}", record
        assert covered == f"LH:{sum(n > 0 for n in lines.values())}", record
        source = Path(file[3:])
        assert source.is_absolute() and source.is_file(), source
        data[source.resolve()] = lines
    return data


with tempfile.TemporaryDirectory(prefix="RustV line coverage ") as temp:
    work = Path(temp).resolve()
    package = work / "measure"
    package.mkdir()
    tests = package / "tests"
    tests.mkdir()
    library = work / "other"
    library.mkdir()
    (library / "lib.rv").write_text("fn twice(int x) -> int { x * 2 }\n")
    (package / "RustV.toml").write_text('[dependencies]\nmath = "../other"\n')
    main, module = package / "lib.rv", package / "branch.rv"
    main.write_text('''use local branch;
fn choose(int n) -> int {
    let mut base = 0;
    for i in 0..n {
        base += 1;
    }
    if n == 0 {
        return branch.zero();
    }
    twice(base)
}
fn never() {
    let text = "never";
    print(text);
}
fn test_empty() -> bool { choose(0) == 7 }
fn bench_skip() { never(); }
''', encoding="utf-8")
    module.write_bytes('''module branch;
// 🍎
pub fn zero() -> int {
    let plus: fn(int) -> int = |n|
        n + 1;
    plus(6)
}
fn test_inline() -> bool { zero() == 7 }
'''.replace("\n", "\r\n").encode("utf-8"))
    (package / "numbers_test.rv").write_text("fn test_n() -> bool { choose(4) == 8 }\n")
    (tests / "another.rv").write_text('''fn test_many() {
    for i in 1..10 { choose(i); }
}
fn helper_in_tests() { print("not measured"); }
''')
    report = work / "line counts.info"
    expected = {
        main: {3: 3, 4: 3, 5: 2, 7: 3, 8: 1, 10: 2, 13: 0, 14: 0},
        module: {4: 2, 5: 2, 6: 2},
    }
    baseline = None
    for driver in STAGES:
        result = invoke(driver, package, "--coverage", "--lcov", report, "--min-coverage", "81")
        assert "4 passed" in result and "Total  9/11 lines (81.82%)" in result, result
        assert "lib.rv  6/8  missed 13-14" in result and "other" not in result, result
        assert not any(row.startswith("covered  ") for row in result.splitlines())
        assert records(report) == expected, (report.read_text(), expected)
        summary = result.split("RustV line coverage", 1)[1], report.read_bytes()
        if baseline is None:
            baseline = summary
        assert summary == baseline, summary
        invoke(driver, package, "--min-coverage", "101", error="percentage from 0 to 100")
        invoke(driver, package, "--min-branch-coverage", "-1", error="percentage from 0 to 100")
        result = invoke(driver, package, "--coverage-by-test", "--lcov", report)
        assert sorted(row for row in result.splitlines() if row.startswith("covered  ")) == [
            "covered  branch.test_inline  branch.rv  4-6",
            "covered  test_empty  branch.rv  4-6",
            "covered  test_empty  lib.rv  3-4, 7-8",
            "covered  test_many  lib.rv  3-5, 7, 10",
            "covered  test_n  lib.rv  3-5, 7, 10",
        ], result
        assert records(report) == expected
    driver = STAGES[-1]
    result = invoke(driver, package, "--coverage-by-test", "--filter", "test_inline")
    assert "covered  branch.test_inline  branch.rv  4-6" in result and "covered  test_empty" not in result
    assert "Total  3/11 lines" in result
    result = invoke(driver, package, "--filter", "test_empty", "--min-coverage", "64",
                    "--lcov", report, error="coverage below the required 64%")
    assert "7/11 lines (63.64%)" in result and "missed 5, 10, 13-14" in result, result
    assert records(report)[main] == {3: 1, 4: 1, 5: 0, 7: 1, 8: 1, 10: 0, 13: 0, 14: 0}
    invoke(driver, package, "--coverage", "--list", error="cannot be combined")
    invoke(driver, package, "--coverage", "--bench", error="cannot be combined")
    invoke(driver, package, "--coverage-by-test", "--list", error="cannot be combined")
    invoke(driver, package, "--coverage-by-test", "--bench", error="cannot be combined")
    invoke(driver, package, "--min-coverage", "101", error="0 to 100")
    invoke(driver, package, "--lcov", main, error="aliases source")
    other = work / "important.info"
    other.write_bytes(b"unrelated")
    invoke(driver, package, "--lcov", other, error="not a RustV coverage report")
    assert other.read_bytes() == b"unrelated"
    if os.name != "nt":
        alias = work / "alias.info"
        alias.symlink_to(report)
        invoke(driver, package, "--lcov", alias, error="not a RustV coverage report")
        assert alias.is_symlink()
    invoke(driver, library, "--coverage", error="at least one test")
    explicit = work / "inline.rv"
    explicit.write_text('''use std test;
fn add(int x) -> int { let y = x + 1; y }
fn test_fails() { test.equal(add(0), 2); }
fn test_still_runs() -> bool { add(8) == 9 }
''')
    failed = invoke(driver, explicit, "--lcov", report, error="expected 2, received 1")
    assert "1 passed, 1 failed" in failed and "1/1 lines (100.00%)" in failed, failed
    assert records(report) == {explicit: {2: 2}}, report.read_text()
    explicit.write_text('''use std task;
enum Step { Ready(int), Waiting }
impl Step {
    fn score(self, int factor = 2) -> int {
        match self {
            Step::Ready(n) { n * factor }
            Step::Waiting { 0 }
        }
    }
}
fn totals() -> result<list<int>> {
    let group: task.Group<int> = task.group();
    for i in 0..32 {
        task.submit(group, Step::Ready(i), |job| {
            let points = job.score();
            points + 1
        });
    }
    task.gather(group)
}
fn test_pool() -> result<unit> {
    // A group returns results in completion order. Check every job once.
    let mut values = totals()?;
    if list_len(values) != 32 { return err("wrong job count"); }
    list_sort(values);
    for i in 0..32 {
        if values[i] != i * 2 + 1 { return err("bad result"); }
    }
    ok(())
}
''')
    invoke(driver, explicit, "--lcov", report)
    assert records(report) == {explicit: {5: 1, 6: 1, 7: 0, 12: 1, 13: 1, 14: 1, 15: 1, 16: 1, 19: 1}}
    # A conditional increment on a separate line runs only on a hit.
    explicit.write_text("""fn hits(bool good) -> int {
    let mut n = 0;
    if good {
        n += 1;
    }
    n
}
fn test_hit() -> bool { hits(true) == 1 }
fn test_miss() -> bool { hits(false) == 0 }
""", encoding="utf-8")
    invoke(driver, explicit, "--lcov", report)
    lines = records(report)[explicit]
    assert lines[3] == 2 and lines[4] == 1, lines
    explicit.write_text("""fn route(option<int> input) -> option<int> { let n = input?; let good = if n > 0 { true } else { false }; match good { true { some(n) } false { none() } } }
fn test_success() -> bool { route(some(1)) == some(1) }
fn test_empty() -> bool { route(none()) == none() }
fn test_zero() -> bool { route(some(0)) == none() }
""")
    for driver in STAGES:
        result = invoke(driver, explicit, "--lcov", report, "--filter", "success",
                        "--min-branch-coverage", "51", error="branch coverage below the required 51%")
        assert "1/1 lines" in result and "3/6 branches" in result, result
        assert all("missed " + arm in result for arm in ["? propagate", "if false", "match arm 2"]), result
        assert records(report) == {explicit: {1: 1}}
        branches = [s for s in report.read_text().splitlines() if s.startswith("BRDA")]
        assert branches == [f"BRDA:1,{block},{arm},{1-arm}" for block in range(3) for arm in range(2)], branches
    result = invoke(driver, explicit, "--lcov", report, "--min-branch-coverage", "100")
    assert "6/6 branches" in result and "BRH:6" in report.read_text()
    assert records(report) == {explicit: {1: 3}}
    explicit.write_text("""fn map(result<int> n) -> result<int> {
    defer print("cleanup");
    let x = n?;
    if x == 1 { return ok(10); } else if x == 2 { return ok(20); }
    ok(30)
}
fn test_once() -> bool { map(err("missing")) == err("missing") && map(ok(1)) == ok(10) }
""")
    result = invoke(driver, explicit, "--lcov", report)
    assert result.count("cleanup") == 2 and "3/6 branches" in result, result
    assert report.read_text().count(",-\n") == 2, report.read_text()
    explicit.write_text("fn test_empty() {}\n")
    invoke(driver, explicit, "--coverage", error="no executable RustV lines")
print("Line and branch coverage, missed paths, thresholds, failed tests, project scope and LCOV passed")
