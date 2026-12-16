# SPDX-License-Identifier: GPL-3.0-only
"""Check the structural hash bound, including declarations and imported keys."""
import json
import os
import re
import subprocess
from tempfile import TemporaryDirectory
from pathlib import Path

from module_examples import ROOT, STAGES, program


def check(source, expected=None, extra=()):
    probe = work / "probe.rv"
    probe.write_text(source, encoding="utf-8")
    messages = set()
    for driver in STAGES:
        run = subprocess.run([driver, "check", "--fast", "--lib", "--json", probe, *extra],
                             text=True, capture_output=True, env=dict(os.environ, PATH=""), timeout=30)
        assert run.returncode == int(expected is not None) and not run.stderr, (source, run)
        messages.add(run.stdout)
    issues = json.loads(next(iter(messages)))["diagnostics"]
    assert len(messages) == 1, (source, messages)
    if expected:
        assert any(expected in issue["message"] for issue in issues), (source, issues)


with TemporaryDirectory(prefix="RustV hash keys ") as temp:
    work = Path(temp)
    fixture = ROOT / "tests/hash_keys.rv"
    program(work, fixture, "hash keys ok\n")
    check(subprocess.check_output([STAGES[-1], "fmt", "--stdout", fixture], text=True))
    check("use std hash; hash struct Item(text word); fn code(Item a) -> int { hash_code(a) }")
    check("trait Key: hash {} hash enum Tag { A, B } impl Key for Tag {} fn code<T: Key>(T a) -> int { hash_code(a) }")
    check("hash ord copy struct Point(int x); fn key(Point x) -> int { hash_code(x) }")
    for source in (
        "hash struct Bad(option<f64> f);",
        "type Number = f32; hash enum Bad { Test(array<Number, 3>) }",
        "struct Row(int n); hash struct Bad(Row r);",
        "hash struct Key<T>(T x); fn test(Key<f32> k) { hash_code(k); }",
        "ord enum Tag { A } fn test(Tag n) { hash_code(n); }",
        "eq struct Value(int n); fn test(map<int, Value> x) { hash_code(x); }",
        "fn test() { hash_code([some(5.0)]); }",
        "hash struct X(fn(int) -> int callback);",
        "trait Key: hash {} eq struct Item(int n); impl Key for Item {}",
    ):
        check(source, "hashable type")
    check("fn key<T: eq>(T value) { hash_code(value); }", "declare `T: hash`")
    check("fn key<T: hash>(T a, T b) -> bool { a < b }", "ord")
    check("hash struct Key(int n); fn test(set<Key> keys) {}", "totally ordered")
    check("fn bad<T: hash + float>() {}", "float cannot be combined")
    check("trait Key: hash {} trait Invalid: Key + float {}", "float cannot be combined")
    check("hash hash enum Key { A }", "duplicate hash modifier")
    check("hash fn value() {}", "hash requires a struct or enum")
    check("trait hash {}", "reserved trait name hash")
    other = work / "keys.rv"
    other.write_text("module keys; pub hash copy struct Name(int n);", encoding="utf-8")
    check("use local keys; fn code(keys.Name n) -> int { hash_code(n) }", extra=[other])
    page = (ROOT / "docs/api/core.md").read_text(encoding="utf-8")
    example, expected = re.search(r"## Hash equal values.*?```rustv\n(.*?)```\n\n```text\n(.*?)```",
                                  page, re.S).groups()
    source = work / "doc.rv"
    source.write_text(example, encoding="utf-8")
    program(work, source, expected)
print("Hash equality, structural bounds, imports, inference and rejection checks passed")
