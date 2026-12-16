# SPDX-License-Identifier: GPL-3.0-only
"""Check qualified library types, aliases, arity, spans and host boundaries."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

from catalog_types import specialize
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
    definitions, errors = [], []
    for line in (ROOT / "bootstrap/library_types.api").read_text(encoding="utf-8").splitlines():
        if line.startswith("#"):
            continue
        module, name, params, *comparison = line.split("\t")
        if module == "lantern":
            imports.add("use lantern as lib_lantern;")
        elif module in modules:
            imports.add(f"use std {module} as lib_{module};")
        else:
            continue  # Host, native ABI and SDK bindings have separate checks.
        arguments = ""
        if params != "-":
            names = (p.split(":")[0].split("=")[0] for p in params.split(","))
            args = [specialize(module, p, alias=f"lib_{module}") for p in names]
            arguments = "<" + ", ".join(args) + ">"
        reference = f"lib_{module}.{name}{arguments}"
        if comparison:
            kind, = comparison
            assert kind in {"ord", "eq", "none"}
            for op, allowed in [("==", kind != "none"), ("<", kind == "ord")]:
                dest = definitions if allowed else errors
                dest.append(f"fn compare_{len(dest)}({reference} x) -> bool {{ x {op} x }}")
        if comparison == ["ord"]:
            reference = f"set<{reference}>"
        definitions.append(f"fn accept_{len(definitions)}({reference} value) {{}}")
    assert len(definitions) > 200
    # The compiler reports up to 20 independent errors. Keep these probes
    # in small groups so one extra diagnostic cannot mask a missing one.
    prefix = sorted(imports)
    rejected = []
    for first in range(0, len(errors), 16):
        batch = errors[first:first + 16]
        rejected.append(("\n".join(prefix + batch), range(len(prefix) + 1, len(prefix) + 1 + len(batch))))
    return "\n".join(prefix + definitions), sum(s.startswith("fn accept_") for s in definitions), rejected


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
    source, count, rejected = inventory(STAGES[0])
    # The engine import makes both namespaces visible. The native views
    # and engine handles are available only in host modules.
    embedded = ["use native as raw;", "use lantern engine as game;", "fn vector(lantern.Vec3 v) {}"]
    for line in (ROOT / "bootstrap/library_types.api").read_text(encoding="utf-8").splitlines():
        if line.startswith("#"):
            continue
        owner, name, params, *_ = line.split("\t")
        if owner in {"engine", "native"}:
            module = "raw" if owner == "native" else "game"
            assert params == "-"
            embedded.append(f"fn take_{len(embedded)}({module}.{name} v) {{}}")
    host_count = len(embedded) - 3
    assert host_count > 20
    embedded.extend(['fn ascii() -> raw.View { b"tag" }', 'fn hex_bytes() -> raw.View { hex"F00D" }',
                     'fn table() -> raw.View { raw.table_u32(1, 2) }'])
    for stage in STAGES:
        for case in (source, valid):
            issues = report(stage, path, case)
            assert not issues, (stage, issues[:3])
        for text, lines in rejected:
            issues = report(stage, path, text)
            assert [i["location"]["line"] for i in issues] == list(lines), (stage, issues)
            assert all(i["code"] == "E0369" for i in issues), issues
        issues = report(stage, path, invalid)
        assert len(issues) == len(expected), (stage, issues)
        for issue, (token, code, message) in zip(issues, expected, strict=True):
            span = issue["location"]
            assert invalid.encode()[span["start"]:span["end"]].decode() == token, issue
            assert (issue["code"], issue["message"]) == (code, message), issue
        assert issues[0]["help"] == ["did you mean `stats.Summary`?"], issues[0]
        issue, = report(stage, path, "fn read(lantern.Vec3 v) {}")
        assert issue["code"] == "E0433" and "use lantern;" in issue["help"][0], issue
        assert issue["location"]["column"] == 9, issue
        command = [stage, "emit-sync", path, "-o", path.with_suffix(".rs")]
        path.write_text("\n".join(embedded), encoding="utf-8")
        subprocess.run(command, check=True, timeout=40)
        for ty, reason in (("lantern.Vec33", "unknown type `lantern.Vec33`"),
                           ("game.Camra", "unknown type `engine.Camra`"),
                           ("raw.View<int>", "native.View expects 0 type arguments")):
            path.write_text("\n".join(embedded[:2]) + f"\nfn read({ty} value) {{}}", encoding="utf-8")
            bad = subprocess.run(command, capture_output=True, text=True, timeout=40)
            assert bad.returncode == 1 and reason in bad.stderr, bad
        for expression in ('b"tag"', 'hex"F00D"', 'raw.table_i16(1)'):
            path.write_text(f"use native as raw; fn owned() -> bytes {{ {expression} }}", encoding="utf-8")
            bad = subprocess.run(command, text=True, capture_output=True, timeout=40)
            assert bad.returncode == 1 and "expected `bytes`, found `native.View`" in bad.stderr, bad
        # A host can reuse a library's name without sharing its types.
        path.write_text("use host as stats; fn f(stats.Custom value) {}", encoding="utf-8")
        subprocess.run(command, check=True, timeout=40)
print(f"Checked {count + host_count} library and host types, defaults, imports and diagnostic spans")
