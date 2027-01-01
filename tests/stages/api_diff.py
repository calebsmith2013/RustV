# SPDX-License-Identifier: GPL-3.0-only
"""Compare the RustV API checker's classifications with actual client builds."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

from module_examples import ROOT, STAGES, SUFFIX

OLD = """module station;
pub fn remove_me() -> int { 7 }
pub fn offset(int value) -> int { value }
pub fn measure<T: number>(T n) -> int { 1 }
pub trait Metric {
    fn weight(self) -> int { 1 }
}
fn hidden() -> int { 7 }
"""
NEW = """module station;
pub fn offset(int delta) -> int { delta }
pub fn measure<T>(T n) -> int where T: integer { 1 }
pub trait Metric {
    fn weight(self) -> int { 1 }
    fn rank(self) -> int;
}
fn hidden() -> int { 77 }
"""
CLIENTS = {
    "removed": ('fn main() { print(int_text(station.remove_me())); }', "7", "remove_me"),
    "renamed-argument": ('fn main() { print(int_text(station.offset(value: 8))); }', "8", "value"),
    "tighter-bound": ('fn main() { print(int_text(station.measure(0.5f64))); }', "1", "integer"),
    "required-method": ("struct Probe(); impl station.Metric for Probe {}\n"
                        'fn main() { print(int_text(Probe().weight())); }', "1", "rank"),
}


def run(driver, *args, status=0):
    result = subprocess.run([driver, *args], cwd=work, env=env, text=True, capture_output=True,
                            timeout=180)
    assert result.returncode == status, (args, result)
    assert not list(work.glob(".rustv-*")), args
    return result


def report(driver, left, right, status):
    proc = run(driver, "api", "diff", "--json", left, right, status=status)
    assert not proc.stderr, proc
    body = json.loads(proc.stdout)
    assert body["format"] == "rustv-api-diff-v1"
    assert body["status"] == ("compatible", "breaking", "unknown")[status]
    for tag in ("compatible", "breaking", "unknown"):
        assert sum(row["status"] == tag for row in body["changes"]) == body[tag]
    return body


def write(name, data):
    file = work / name
    file.write_text(data, encoding="utf-8")
    return file


with tempfile.TemporaryDirectory(prefix="RustV public APIs ") as tmp:
    work = Path(tmp).resolve()
    env = dict(os.environ, TMPDIR=tmp, TEMP=tmp, TMP=tmp, CARGO_NET_OFFLINE="true")
    old, new = write("old.rv", OLD), write("new.rv", NEW)
    driver = STAGES[-1]
    expected = None
    for stage in STAGES:
        assert "usage: rustv api diff" in run(stage, "api", "--other", "--help").stdout
        for invalid in [("diff", "--json", old, new, "--json"), ("diff", old, "--new"), ("diff", old)]:
            assert "usage: rustv api diff" in run(stage, "api", *invalid, status=1).stderr
        body = report(stage, old, new, 1)
        assert {change["code"] for change in body["changes"]} == CLIENTS.keys(), body
        assert body["breaking"] == 4 and body["unknown"] == 0
        assert expected in (None, body), body
        expected = body
    client = work / "client.rv"
    exe = work / ("probe" + SUFFIX)
    for key, (source, value, problem) in CLIENTS.items():
        client.write_text("use local station;\n" + source + "\n", encoding="utf-8")
        run(driver, "build", client, old, "-o", exe)
        assert subprocess.check_output([exe], text=True, timeout=15).strip() == value, key
        failure = run(driver, "build", client, new, "-o", exe, status=1)
        assert problem in failure.stderr, (key, failure)

    exported = run(driver, "doc", "--json", old).stdout
    initial = write("original.json", exported)
    assert report(driver, initial, new, 1) == expected
    summary = run(driver, "api", "diff", initial, new, status=1).stdout
    assert "4 breaking" in summary and "station.Metric.rank" in summary, summary

    moved = OLD.replace("fn hidden()", "fn completely_private()").replace(
        "offset(int value)", "offset(\n    int value,\n)").replace(
        "measure<T: number>(T n) -> int", "measure<T>(T n) -> int where T: number")
    other = write("renamed.rv", moved)
    assert not report(driver, initial, other, 0)["changes"]
    default = write("default.rv", OLD.replace("fn weight", "fn rank(self) -> int { 3 }\n    fn weight"))
    assert report(driver, old, default, 0)["compatible"] == 1
    required = write("required.rv", OLD.replace("int { 1 }\n}", "int;\n}"))
    assert report(driver, old, required, 1)["changes"][0]["code"] == "required-method"

    # Existing published exports can lack information about trait bodies.
    legacy = json.loads(run(driver, "doc", "--json", default).stdout)
    for item in legacy["items"]:
        item.pop("required", None)
    assert report(driver, old, write("legacy.json", json.dumps(legacy)), 2)["unknown"] == 1
    unsupported = write("different.rv", OLD.replace("offset(int value) -> int", "offset(text value) -> text"))
    assert report(driver, old, unsupported, 2)["unknown"] == 1
    assert report(driver, old, write("bad.json", "{}"), 2)["unknown"] == 1

    project = work / "weather"
    project.mkdir()
    write("weather/RustV.toml", '[package]\nname = "weather"\n')
    write("weather/lib.rv", "use local station;\n")
    write("weather/location.rv", moved)
    assert not report(driver, old, project, 0)["changes"]
    assert not (project / ".rustv").exists()
    run(driver, "lock", project)
    run(driver, "api", "diff", "--locked", old, project)
    # Make sure removing a tuple marker isn't treated as formatting.
    tuple_old = write("tuple.rv", "fn pair(int a) -> (int,) { (a,) }")
    scalar = write("scalar.rv", "fn pair(int a) -> int { a }")
    assert report(driver, tuple_old, scalar, 2)["unknown"] == 1
    for name in ("binary", "graph"):
        module = ROOT / "core" / name / (name + ".rv")
        saved = write(name + ".json", run(driver, "doc", "--json", module).stdout)
        assert not report(driver, saved, module, 0)["changes"]
print("Checked API reports, four real client builds, legacy exports, projects and the binary and graph libraries")
