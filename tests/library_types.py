# SPDX-License-Identifier: GPL-3.0-only
"""Check qualified library types, aliases, arity, spans and host boundaries."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

from module_examples import ROOT, STAGES


def report(stage, path, source):
    path.write_text(source, encoding="utf-8")
    result = subprocess.run([stage, "check", "--fast", "--lib", "--json", path],
                            env=dict(os.environ, PATH=""), text=True, capture_output=True, timeout=40)
    assert result.returncode in (0, 1), result
    data = json.loads(result.stdout)
    assert data["ok"] == (result.returncode == 0), result
    return data["diagnostics"]


def inventory(driver):
    modules = set(subprocess.check_output([driver, "--modules"], text=True).splitlines())
    imports = set()
    definitions = []
    for line in (ROOT / "bootstrap/library_types.api").read_text(encoding="utf-8").splitlines():
        if line.startswith("#"):
            continue
        module, name, params = line.split("\t")
        if module == "lantern":
            imports.add("use lantern as lib_lantern;")
        elif module in modules:
            imports.add(f"use std {module} as lib_{module};")
        else:
            continue  # Host, native ABI and SDK bindings have separate checks.
        arguments = "" if params == "-" else "<" + ", ".join("int" for _ in params.split(",")) + ">"
        definitions.append(f"fn accept_{len(definitions)}(lib_{module}.{name}{arguments} value) {{}}")
    assert len(definitions) > 200
    return "\n".join([*sorted(imports), *definitions]), len(definitions)


valid = """use std task as jobs;
use std stats as s;
use std graph as g;
use std iter;
type Channel = jobs.Channel;
type NumberStream = iter.Iter<int>;
struct Snapshots(list<s.Summary> rows, jobs.Receiver messages);
fn listen(jobs.Channel<text> channel) -> Channel { channel }
fn send(jobs.Sender sender) -> jobs.Sender<text> { sender }
fn route(g.Graph<(int, text)> graph) {}
fn read(iter.Mapper<int, (int, int)> f, list<iter.Iter<fn(int) -> int>> streams) {}
"""
invalid = """use std stats as s;
use std task;
use std collections as c;
use std iter;
// 🍵 keep locations in original UTF-8 bytes
type Missing = list<s.Sumary>;
struct Data(option<iter.Iter> items);
fn parse(c.MultiMap<int> mapping, s.Series<int> stream) -> task.Channel<int, int> {
    let unused = list<s.Missing>();
    loop {}
}
"""
expected = [
    ("Sumary", "E0412", "unknown type `stats.Sumary`"),
    ("Iter", "E0107", "iter.Iter expects 1 type argument, got 0"),
    ("MultiMap", "E0107", "collections.MultiMap expects 2 type arguments, got 1"),
    ("Series", "E0107", "stats.Series expects 0 type arguments, got 1"),
    ("Channel", "E0107", "task.Channel expects 0 or 1 type argument, got 2"),
    ("Missing", "E0412", "unknown type `stats.Missing`"),
]

with tempfile.TemporaryDirectory(prefix="RustV library types ") as folder:
    path = Path(folder) / "types.rv"
    source, count = inventory(STAGES[0])
    for stage in STAGES:
        for case in (source, valid):
            issues = report(stage, path, case)
            assert not issues, (stage, issues[:3])
        issues = report(stage, path, invalid)
        assert len(issues) == len(expected), (stage, issues)
        for issue, (token, code, message) in zip(issues, expected, strict=True):
            span = issue["location"]
            assert invalid.encode()[span["start"]:span["end"]].decode() == token, issue
            assert (issue["code"], issue["message"]) == (code, message), issue
        assert issues[0]["help"] == ["did you mean `stats.Summary`?"], issues[0]
        # A host can reuse a library's name without sharing its types.
        path.write_text("use host as stats; fn f(stats.Custom value) {}", encoding="utf-8")
        subprocess.run([stage, "emit-sync", path, "-o", path.with_suffix(".rs")],
                       check=True, timeout=40)
print(f"Checked {count} standard and Lantern type names, defaults and six diagnostic spans")
