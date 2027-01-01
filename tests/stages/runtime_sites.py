# SPDX-License-Identifier: GPL-3.0-only
"""Native RustV stacks, opt-out, bounded live snapshots and queue wakeups."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

from module_examples import STAGES, SUFFIX

ENV = {k: v for k, v in os.environ.items() if k not in ("RUSTV_TASK_SNAPSHOT", "RUSTV_RAW_ERRORS", "RUST_BACKTRACE")}


def build(driver, body, *options):
    main.write_text("use local metrics;\nfn main() {\n" + body + "\n}\n", encoding="utf-8")
    compiled = subprocess.run([driver, "build", *options, project, "-o", app],
                              capture_output=True, text=True, timeout=180, env=ENV)
    assert compiled.returncode == 0, compiled.stderr


def crash(*expected, raw=False):
    env = {**ENV, "RUSTV_RAW_ERRORS": "1"} if raw else ENV
    run = subprocess.run([app], capture_output=True, text=True, timeout=20, env=env)
    assert run.returncode != 0 and all(marker in run.stderr for marker in expected), run
    if raw:
        assert "called from" not in run.stderr and "panicked at" in run.stderr, run
    else:
        assert "panicked at" not in run.stderr and str(project) not in run.stderr, run
    return run.stderr


def open_snapshot(deadline):
    while True:
        try:
            return snapshot.open(encoding="utf-8")
        except FileNotFoundError:
            if time.monotonic() >= deadline:
                raise
        except PermissionError:
            # Only retry opening a Windows handle during replacement.
            if os.name != "nt" or time.monotonic() >= deadline:
                raise
        time.sleep(.01)


def snapshot_when(predicate):
    deadline = time.monotonic() + 60
    last = None
    while time.monotonic() < deadline:
        if proc.poll() is not None:
            raise AssertionError(proc.communicate())
        if snapshot.exists():
            with open_snapshot(deadline) as reader:
                data = reader.read()
            assert "secret" not in data and "payload" not in data and str(work) not in data
            last = json.loads(data)
            if predicate(last):
                return last
        time.sleep(.02)
    raise AssertionError(last)


def snapshot_display(driver, path):
    """Compare the seed and compiled components with an immutable sample."""
    site = dict(file="λ\nwork.rv", line=2, column=3, function="step\tone")
    sample = dict(schema=1, pid=7, finished=False, omitted=4294967295, tasks=[
        dict(id=1, parent=None, wait=None),
        dict(id=2, parent=1, spawn=site, wait=dict(
            operation="send\nline", milliseconds=99, site=None, queued=0, capacity=3)),
        dict(id=3, parent=2, spawn=None, wait=dict(
            operation="sleep", milliseconds=0, site=site)),
    ])
    data = ("  " + json.dumps(sample, ensure_ascii=False) + "\r\n").encode()
    path.write_bytes(data)
    assert subprocess.check_output([driver, "tasks", "--json", path], env=ENV) == data
    lines = subprocess.check_output([driver, "tasks", path], env=ENV, encoding="utf-8").splitlines()
    expected = [
        "RustV process 7 (running)  3 live tasks  4294967295 omitted",
        "task 1  root",
        "  no recorded wait",
        r"task 2  parent 1  spawned at λ\nwork.rv:2:3 in step\tone",
        r"  send\nline  99 ms  queue 0/3  at unknown source",
        "task 3  parent 2  spawned at unknown source",
        r"  sleep  0 ms  at λ\nwork.rv:2:3 in step\tone",
    ]
    assert lines == expected, (driver, lines)

    # Both output modes consume the same bounded byte stream. Use a
    # non-ASCII name to keep character counts distinct from byte lengths.
    limit = 8 * 1024 * 1024
    bounded = data.ljust(limit, b" ")
    path.write_bytes(bounded)
    assert subprocess.check_output([driver, "tasks", "--json", path], env=ENV) == bounded
    shown = subprocess.check_output([driver, "tasks", path], env=ENV, encoding="utf-8")
    assert shown.splitlines() == expected, driver
    for payload, reason in ((bounded + b" ", b"task snapshot exceeds 8 MiB"),
                            (b'{"schema":2}', b"unknown task snapshot version")):
        path.write_bytes(payload)
        for flags in ([], ["--json"]):
            refused = subprocess.run([driver, "tasks", *flags, path], env=ENV, capture_output=True)
            assert refused.returncode and not refused.stdout and reason in refused.stderr, (
                driver, flags, refused.returncode, refused.stdout[:128], refused.stderr[:128])

    # JSON output passes through future row layouts. Human display
    # validates fields in order and streams the same prefix in every stage.
    extension = dict(schema=1, pid=2, omitted=0, tasks=[{}])
    path.write_bytes(json.dumps(extension).encode()+b"\r\n")
    assert subprocess.check_output([driver, "tasks", "--json", path], env=ENV) == path.read_bytes()
    def reject(value, reason, prefix=b""):
        path.write_bytes(json.dumps(value).encode())
        p = subprocess.run([driver, "tasks", path], capture_output=True, env=ENV, timeout=10)
        assert p.returncode and reason in p.stderr, (driver, p.stderr)
        assert p.stdout.replace(b"\r\n", b"\n")==prefix, (driver, p.stdout)
    reject(extension, b"missing finished")
    reject(dict(extension, finished=False), b"missing id", b"RustV process 2 (running)  1 live tasks  0 omitted\n")
    bad = dict(id=3, parent=None, wait=dict(operation="send", milliseconds=4, site=None, capacity=1))
    reject(dict(extension, finished=True, tasks=[bad]), b"missing queued",
           b"RustV process 2 (finished)  1 live tasks  0 omitted\ntask 3  root\n")
    reject(dict(extension, omitted=-1), b"expected unsigned integer")
    reject(dict(extension, pid=1 << 64), b"expected unsigned integer")
    reject(dict(extension, tasks={}), b"expected JSON array")

    sample.update(finished=True, omitted=0, tasks=[])
    path.write_bytes(json.dumps(sample).encode())
    lines = subprocess.check_output([driver, "tasks", path], env=ENV, text=True).splitlines()
    assert lines == ["RustV process 7 (finished)  0 live tasks  0 omitted"], (driver, lines)


with tempfile.TemporaryDirectory(prefix="RustV task sites ") as tmp:
    work = Path(tmp)
    project = work / "example"
    project.mkdir()
    (project / "RustV.toml").write_text('[package]\nname = "sampling"\n')
    main = project / "main.rv"
    app = work / ("sample" + SUFFIX)
    (project / "metrics.rv").write_text("""module metrics;
use std test;

fn lookup(list<int> data, int i) -> int {
    data[i]
}
pub fn read(int index) -> int {
    lookup([32, 1], index)
}
pub fn count(int value) -> int {
    value + 2 * value
}
pub fn fail() {
    sleep(1);
    test.expect(false, "child panic");
}
pub fn divide(int value) -> int {
    17 / value
}
pub fn deep(int remaining) {
    if remaining == 0 {
        test.expect(false, "depth marker");
        return;
    }
    deep(remaining-1);
}
struct Gauge(int value);
impl Gauge {
    fn divided(self, int divisor = 0) -> int { self.value / divisor }
}
pub fn via_record(int n) -> int { Gauge(n).divided() }
""")
    for driver in STAGES:
        snapshot_display(driver, work / "recorded tasks.json")
        for options in ([], ["-O"]) if driver == STAGES[-1] else ([],):
            build(driver, "    print(int_text(metrics.read(7)));", *options)
            crash("metrics.rv:5:9", "metrics.lookup", "called from metrics.rv:8:",
                  "metrics.read", "called from main.rv:3:", "bounds")
            crash("bounds", raw=True)
            build(driver, "    print(int_text(metrics.count(18446744073709551615)));", *options)
            crash("metrics.rv:11:15", "metrics.count", "overflow", "called from main.rv:3:")
            build(driver, "    print(int_text(metrics.divide(0)));", *options)
            crash("metrics.rv:18:8", "metrics.divide", "zero", "called from main.rv:3:")
            build(driver, "    print(int_text(metrics.via_record(7)));", *options)
            crash("Gauge.divided", "zero", "metrics.via_record", "called from main.rv:3:")
            build(driver, "    spawn metrics.fail();", *options)
            crash("metrics.rv:15:", "metrics.fail", "child panic", "spawned at main.rv:3:5")
            crash("child panic", raw=True)
            build(driver, "    metrics.deep(68);", *options)
            report = crash("depth marker", "innermost frames unavailable)", "last known frame")
            assert report.count("  called from ") == 63 and "  spawned at " not in report, report

    # The trace writer must quote file names before the inspector decodes them.
    gate = work / ("writer.rv" if os.name == "nt" else 'sample"writer.rv')
    gate.write_text("""use std io;
use std task;

fn produce(task.Sender<text> out) -> result<unit> {
    task.send(out, "secret payload")?;
    ok(())
}

fn main() -> result<unit> {
    let queue = task.channel(1)?;
    task.send(queue.sender, "secret")?;
    spawn produce(queue.sender);
    io.read_line()?;
    task.receive(queue.receiver);
    task.receive(queue.receiver);
    io.read_line()?;
    ok(())
}
""")
    snapshot = work / "live tasks.json"
    proc = subprocess.Popen([driver, "run", "--tasks", snapshot, gate], cwd=work, env=ENV,
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    try:
        def blocked(sample):
            return len(sample["tasks"]) == 2 and any(
                (t["wait"] or {}).get("operation") == "task.send" for t in sample["tasks"])

        first = snapshot_when(blocked)
        assert not first["finished"] and first["omitted"] == 0
        root, child = first["tasks"]
        assert root["parent"] is None and child["parent"] == root["id"]
        assert child["spawn"]["line"] == 12 and child["spawn"]["function"] == "main", first
        assert child["spawn"]["file"] == gate.name, first
        wait = child["wait"]
        assert wait["site"]["line"] == 5 and wait["site"]["function"] == "produce", wait
        assert wait["queued"] == wait["capacity"] == 1
        terminal = subprocess.check_output([driver, "tasks", snapshot], text=True)
        assert all(s in terminal for s in ("queue 1/1", "writer.rv:5:", f"spawned at {json.dumps(gate.name)[1:-1]}:12:")), terminal
        again = json.loads(subprocess.check_output([driver, "tasks", "--json", snapshot]))
        assert blocked(again) and again["tasks"][1]["wait"]["milliseconds"] >= wait["milliseconds"]
        # Windows readers can prevent replacement while open. Hold one
        # across three sampling periods and require a fresh sample below.
        with open_snapshot(time.monotonic() + 1) as reader:
            proc.stdin.write("resume\n")
            proc.stdin.flush()
            if os.name == "nt":
                time.sleep(.075)
            assert blocked(json.load(reader))
        open_queue = snapshot_when(lambda s: len(s["tasks"]) == 1)
        assert not blocked(open_queue)
        stdout, stderr = proc.communicate("quit\n", timeout=30)
        assert proc.returncode == 0 and not stdout and not stderr, (stdout, stderr)
        final = json.loads(snapshot.read_text())
        assert final["finished"] and final["tasks"] == [], final
    finally:
        if proc.poll() is None:
            if proc.stdin and not proc.stdin.closed:
                proc.stdin.close()
            proc.wait(timeout=30)
    saved = snapshot.read_bytes()
    rejected = subprocess.run([driver, "run", "--tasks", snapshot, gate], capture_output=True, env=ENV)
    assert rejected.returncode and b"new snapshot file" in rejected.stderr and snapshot.read_bytes() == saved
    no_trace = subprocess.run([driver, "run", gate], cwd=work, text=True, input="a\nb\n", env=ENV,
                              capture_output=True, timeout=180)
    assert no_trace.returncode == 0 and snapshot.read_bytes() == saved, no_trace
print("Native failure frames, raw panics, optimization, parent tasks and live bounded queue waits passed")
