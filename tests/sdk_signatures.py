# SPDX-License-Identifier: GPL-3.0-only
"""Check every public SDK package with only the standalone compiler."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES

sys.path.insert(0, str(ROOT / "tools"))
from docs_api import SDK_PACKAGES, collect


def inventory():
    functions, outputs = [], {}
    packages = set()
    for entry in collect():
        if entry["platform"] != "sdk":
            continue
        name = entry["name"]
        packages.add(name.split(".")[0])
        params = ", ".join(f"{ty} arg{i}" for i, ty in enumerate(entry["types"]))
        args = ", ".join(f"{label}: arg{i}" for i, label in reversed(list(enumerate(entry["args"]))))
        invocation = f"{name}({args})"
        if entry.get("awaitRust"):
            invocation = f"await_rust({invocation})"
        local = "value_" + name.replace(".", "_")
        outputs[local] = entry["returns"]
        functions.append(f"fn probe_{local}({params}) {{ let {local} = {invocation}; }}")
    assert packages == set(SDK_PACKAGES) and len(outputs) >= 31
    imports = ["use std json;", *(f"use sdk {package};" for package in sorted(packages))]
    return "\n".join([*imports, *functions]), outputs


def run(*args, error=None):
    result = subprocess.run([driver, *args], cwd=project, env=env, text=True,
                            capture_output=True, timeout=45)
    if error is not None:
        assert result.returncode == 1 and error in result.stderr, (args, error, result)
        return result.stderr
    assert result.returncode == 0 and not result.stderr, (args, result)
    return result.stdout


cases = [
    ('a.opne(path("."))', "did you mean `directory_reader.open`?"),
    ('a.open()', "directory_reader.open expects 1 argument, got 0"),
    ('a.open("wrong")', "expected `path`, found `text`"),
    ('a.next(limit: true, reader: reader)', "expected `int`, found `bool`"),
    ('a.next(limt: 1, reader: reader)', "did you mean `limit`?"),
    ('a.open(path("."))?', "wrap the SDK call in `await_rust(...)`"),
    ('await_rust(h.cpu())', "`await_rust` expects a future"),
    ('page.entires', "did you mean `entries`?"),
    ('list()', "cannot infer type argument"),
]

sample = """use sdk directory_reader as a;
use sdk host_metrics as h;
fn main() -> result<unit> {
    let reader: a.Reader = await_rust(a.open(path(".")))?;
    let page = await_rust(a.next(limit: 1, reader: reader))?;
    let items = page.entries;
    let n = list_len(items);
    let stats = h.topology();
    ok(())
}
"""

source, expected = inventory()
with TemporaryDirectory(prefix="RustV standalone SDK ") as folder:
    project = Path(folder)
    path = project / "source.rv"
    missing = str(project / "unavailable")
    env = dict(os.environ, PATH="", TMPDIR=missing, TEMP=missing, TMP=missing)
    for stage in STAGES:
        driver = project / ("driver" + stage.suffix)
        shutil.copy2(stage, driver)
        path.write_text(source, encoding="utf-8")
        report = json.loads(run("types", "--json", path))
        found = {item["name"]: item["type"] for item in report["bindings"]}
        assert found == expected, (stage, sorted(expected.items() - found.items()), found)
        for name in SDK_PACKAGES:
            fixture = "sqlite_snapshot" if name == "sqlite" else name
            run("check", "--fast", ROOT / f"tests/{fixture}.rv")
        path.write_text(sample, encoding="utf-8")
        report = json.loads(run("types", "--json", path))
        found = {item["name"]: item["type"] for item in report["bindings"]}
        assert found["page"] == "directory_reader.Batch"
        assert found["items"] == "list<directory_reader.Entry>" and found["n"] == "int"
        assert found["stats"] == "host_metrics.Topology"
        for expression, message in cases:
            bad = sample.replace("let n = list_len(items);", f"let n = {expression};")
            path.write_text(bad, encoding="utf-8")
            run("check", "--fast", path, error=message)
        for name, error in [("a.Reaer", "did you mean `directory_reader.Reader`?"),
                            ("int", "expected `int`, found `directory_reader.Reader`")]:
            path.write_text(sample.replace("a.Reader", name), encoding="utf-8")
            run("check", "--fast", path, error=error)
        path.write_text("use rust gzip; fn main() {}", encoding="utf-8")
        run("check", "--fast", path, error="requires a full check")
        assert set(project.iterdir()) == {driver, path}
print(f"Checked {len(expected)} SDK calls, labels and output types across {len(SDK_PACKAGES)} packages")
