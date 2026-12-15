# SPDX-License-Identifier: GPL-3.0-only
"""Compare structural operators with independent native type checking."""
from itertools import product
import json
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from module_examples import STAGES

HEADER = """struct Plain(int n);
eq struct Equal<T>(T value);
copy struct Point(int x, int y);
enum Choice { Yes, No }
eq enum Message<T> { Empty, Full(T) }
ord enum Rank<T> { Empty, Full(T) }
ord struct Key<T>(T value);
type Handler = fn(int) -> int;
type Group = list<option<Plain>>;
"""
KINDS = ["int", "f32", "f64", "text", "bytes", "unit", "bool", "Plain", "Point",
         "Choice", "Equal<int>", "Equal<Plain>", "Message<int>", "Message<Plain>",
         "Rank<int>", "Rank<f64>", "Rank<Plain>", "Key<f32>", "Key<text>", "Key<Plain>",
         "Group", "Handler", "set<int>", "map<int, int>", "map<int, Plain>"]
CONTAINERS = ["{}", "list<{}>", "option<{}>", "result<int, {}>", "(int, {})", "box<{}>"]
OPERATORS = ["==", "!=", "<", "<=", ">", ">="]


def backend(rows):
    # Use the embedding path with host types left open. Feed its Rust source
    # to rustc, using the name of each enclosing function to identify errors.
    source.write_text(HEADER + "\n".join(rows))
    host = work / "raw.rs"
    subprocess.run([STAGES[-1], "emit-sync", source, "-o", host], check=True, timeout=45)
    cases = {}
    current = None
    for line, text in enumerate(host.read_text().splitlines(), start=1):
        match = re.search(r"fn rv_probe(\d+)\(", text)
        if match:
            current = int(match[1])
        cases[line] = current
    result = subprocess.run(["rustc", "--edition=2021", "--emit=metadata", "--crate-type=lib",
                             "-A", "warnings", "--error-format=json", host, "-o", work / "raw.rmeta"],
                            capture_output=True, encoding="utf-8", timeout=120)
    assert result.returncode == 1, result
    failures = set()
    for line in result.stderr.splitlines():
        record = json.loads(line)
        if record["level"] != "error" or not record["spans"]:
            continue
        assert record["code"]["code"] == "E0369", record
        key = next(span["line_start"] for span in record["spans"] if span["is_primary"])
        assert cases[key] is not None, record
        failures.add(cases[key])
    assert 0 < len(failures) < len(rows)
    return failures


def check(code):
    source.write_text(HEADER + code)
    answers = []
    for driver in STAGES:
        result = subprocess.run([driver, "check", "--lib", "--fast", "--json", source],
                                env=dict(os.environ, PATH=""), capture_output=True,
                                timeout=45, encoding="utf-8")
        assert result.returncode in (0, 1), result
        answers.append(json.loads(result.stdout)["diagnostics"])
    assert all(answer == answers[0] for answer in answers), answers
    return answers[0]


with TemporaryDirectory(prefix="RustV compare ") as folder:
    work = Path(folder)
    source = work / "operators.rv"
    rows = []
    for kind, outer, op in product(KINDS, CONTAINERS, OPERATORS):
        ty = outer.format(kind)
        rows.append(f"fn probe{len(rows)}({ty} a, {ty} b) -> bool {{ a {op} b }}")
    expected = backend(rows)
    # The compiler limits reports per file. Each batch stays below the cap.
    actual = set()
    for start in range(0, len(rows), 16):
        for issue in check("\n".join(rows[start:start + 16])):
            assert issue["code"] == "E0369", issue
            index = start + issue["location"]["line"] - HEADER.count("\n") - 1
            actual.add(index)
    assert expected == actual, ([rows[i] for i in expected - actual], [rows[i] for i in actual - expected])
    issue, = check("fn example(Group a, Group b)->bool { a != b }")
    assert "`Plain` inside `list<option<Plain>>`" in issue["message"] and "`eq`" in issue["help"][0], issue
    assert not check("""fn present(option<Plain> a) -> bool { a != none() && none() != a }
fn empty(option<Handler> value) -> bool { value == ((none())) || (none()) == value }
fn same() -> bool { ((none())) == (none()) }
fn numbers<T: number>(list<T> a, list<T> b) -> bool { a <= b }
fn values<T: eq>(box<list<T>> a, box<list<T>> b) -> bool { a == b }
fn order<T: ord>(option<T> a, option<T> b) -> bool { a > b }
""")
    issue, = check("fn stored(){ let value: option<Plain> = (none()); let test = (value) == value; }")
    assert issue["code"] == "E0369", issue
    issue, = check("fn missing(){ let a = ((none())); let v = a == (none()); }")
    assert issue["code"] == "E0282", issue
    # A trait named compare must never discharge an internal operator rule.
    trait = "trait compare { fn n(self) -> int; } fn by<T: compare>(T v) {} "
    issue, = check(trait + "fn test(){ by(42); }")
    assert "int: compare" in issue["message"], issue
    issue, = check(trait + "fn test<T: ord>(T x){ by(x); }")
    assert "T: ord + compare" in issue["message"], issue
    issue, = check(trait + "fn test<T: compare>(T x) -> bool { x < x }")
    assert "T: compare + ord" in issue["message"], issue
    for op, bound in [("==", "eq"), ("<", "ord")]:
        issue, = check(f"fn compare<T>(list<option<T>> a, list<option<T>> b)->bool {{a {op} b}}")
        assert issue["code"] == "E0277" and f"T: {bound}" in issue["message"], issue
print(f"RustV and rustc agree on {len(rows)} comparisons, including {len(expected)} rejections")
