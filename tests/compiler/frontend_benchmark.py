# SPDX-License-Identifier: GPL-3.0-only
"""Exercise translation timing without relying on the speed of a CI machine."""
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
from bench_edits import replay
from check_edit_latency import compare, misses
import bench_project
from bench_frontend import embedded_inputs, measure, startup_inputs, translate
from compare_frontend import editor, timings

wait = subprocess.Popen.wait
waits = []


def blocking_wait(self, timeout=None):
    waits.append(timeout)
    return wait(self, timeout)


with ThreadPoolExecutor(max_workers=1) as worker, patch.object(subprocess.Popen, "wait", blocking_wait):
    def run(body, timeout=15):
        translate([sys.executable, "-c", body], worker, timeout)

    run("pass")
    assert waits and all(value is None for value in waits), waits
    try:
        run("raise SystemExit(23)")
    except subprocess.CalledProcessError as failure:
        assert failure.returncode == 23
    else:
        raise AssertionError("compiler failure was ignored")
    try:
        run("import time; time.sleep(20)", timeout=0.05)
    except subprocess.TimeoutExpired as failure:
        assert failure.timeout == 0.05
    else:
        raise AssertionError("compiler timeout was ignored")
    run("pass")

with TemporaryDirectory() as tmp, patch("bench_frontend.translate") as checked:
    work = Path(tmp)
    inputs = list(startup_inputs(work))
    assert len(inputs) == 5 and len({sources[0].name for _, sources in inputs}) == 5
    earlier = work / "old"
    current = work / "new"
    rows = measure(inputs, [current], 2, work, None, earlier, startup=True)
    assert [row["workload"] for row in rows] == [name for name, _ in inputs]
    assert all(row["input_bytes"] > 0 and "generated_bytes" not in row for row in rows)
    assert all(set(row["median_ms"]) == {"new", "reference"} for row in rows)
    calls = [args.args[0] for args in checked.call_args_list]
    assert len(calls) == 3 * len(inputs) * 2
    for i, (_, sources) in enumerate(inputs):
        commands = [cmd for cmd in calls if cmd[1:] == ["check", "--fast", *sources]]
        pair = [earlier, current] if i % 2 else [current, earlier]
        assert [command[0] for command in commands] == pair + pair[::-1] + pair
    for i in range(3):
        start = i * len(inputs) * 2
        order = calls[start:start + len(inputs) * 2:2]
        assert [cmd[3:] for cmd in order] == [sources for _, sources in inputs[i:] + inputs[:i]]

    def emit(command, _):
        driver, _, source, _, output = command
        output.write_bytes(driver.name.encode() + source.read_bytes())

    checked.side_effect = emit
    rows = measure(inputs, [current], 1, work, None, earlier)
    for row, (_, sources) in zip(rows, inputs):
        assert row["generated_bytes"] == sources[0].stat().st_size + len(current.name)
        assert row["sha256"] != row["reference"]["sha256"]
    try:
        measure(inputs, [current, work / "other"], 1, work, None, earlier)
    except SystemExit as failure:
        assert "Inconsistent current output" in str(failure)
    else:
        raise AssertionError("different output from a current compiler went unnoticed")

    checked.reset_mock()
    cases = list(embedded_inputs())
    assert {name for name, _ in cases} >= {"webapp", "ui", "math", "tensor", "text", "lantern"}
    rows = measure(cases, [current], 1, work, None, earlier, embedded=True)
    assert len(checked.call_args_list) == len(cases) * 4
    assert all(call.args[0][1] == "emit-sync" for call in checked.call_args_list)
    assert all(row["generated_bytes"] > 0 and row["reference"]["generated_bytes"] > 0 for row in rows)

    # A zero exit code without output must not count a stale warmup.
    written = set()

    def warmup_only(command, waiter):
        output = command[-1]
        if output not in written:
            written.add(output)
            emit(command, waiter)

    checked.side_effect = warmup_only
    try:
        measure(inputs, [current], 1, work, None)
    except SystemExit as failure:
        assert "Missing output" in str(failure)
    else:
        raise AssertionError("a measured round reused stale output")

# Compare the measured output hashes even when the drivers generate
# different translations. Use fixed times so machine load cannot matter.
def reject(function, *args):
    try:
        function(*args)
    except ValueError:
        return
    raise AssertionError("inconsistent benchmark reports were accepted")


first, second = rows[:2]
first["median_ms"] = dict(new=4, reference=2)
second["median_ms"] = dict(new=6, reference=8)
one = dict(runs=[first, second], command="emit-module", repetitions=3)
two = deepcopy(one)
two["runs"][0]["median_ms"]["new"] = 1
two["runs"][1]["median_ms"]["new"] = 4
profile = dict(runs=[dict(workload=row["workload"], input_sha256=row["input_sha256"],
                          current=dict(sha256=row["sha256"], allocations=0, peak=0),
                          reference=dict(sha256=row["reference"]["sha256"], allocations=1, peak=16))
                     for row in reversed(one["runs"])])
lines = timings([one, two], profile)
assert any("median time saved +25.00%" in line for line in lines), lines
assert any("2 -> 0  +100.00%" in line for line in lines), lines
assert not any(line.startswith("All workloads") and "peak" in line for line in lines)
for row in profile["runs"]:
    row["reference"].update(instructions=6, samples=[5, 6, 7])
    row["current"].update(instructions=3, samples=[1, 4, 3])
assert any("12 -> 6  +50.00%" in s for s in timings([one], profile))
for values in ([3], [0, 3, 4], [1, 4, 5]):
    mismatch = deepcopy(profile)
    mismatch["runs"][0]["current"]["samples"] = values
    reject(timings, [one], mismatch)
for key in ("sha256", "input_sha256"):
    mismatch = deepcopy(two)
    mismatch["runs"][0][key] = "f" * 64
    reject(timings, [one, mismatch])
for driver in ("reference", "current"):
    mismatch = deepcopy(profile)
    mismatch["runs"][1][driver]["sha256"] = "f" * 64
    reject(timings, [one, two], mismatch)
reject(timings, [one, dict(two, repetitions=7)])
reject(timings, [one, dict(two, runs=[first])])
reject(timings, [one, dict(two, runs=[first, first])])

sample = dict(compiler="new", files=4, functions=8, frontend=False, definitions=True,
              milliseconds=dict(open=[200], alias=[2, 4], constant=[6, 8]))
body = dict(sample, definitions=False, milliseconds=dict(open=[180], edit=[1], error=[3],
                                                        repair=[5], signature=[7]))
lines = editor([sample, body, dict(sample, frontend=True)])
totals = [line for line in lines if line.startswith("All edits")]
assert len(totals) == 2 and "8 samples" in totals[0] and "4 samples" in totals[1], totals
assert "median 4.5 ms" in totals[0] and "max 8.0 ms" in totals[0], totals
for invalid in ([2], [2, float("nan")], [2, 0]):
    reject(editor, [dict(sample, milliseconds=dict(sample["milliseconds"], alias=invalid))])


def snapshots(kind, files=3, rounds=2):
    frames = list(replay(kind, files, 2, rounds))
    assert len(frames) == rounds + 1
    result = []
    libraries = None
    for packet in frames:
        header, data = packet.split(b"\r\n\r\n", 1)
        assert header == f"Content-Length: {len(data)}".encode()
        pairs = json.loads(data)
        assert all(Path(name).is_absolute() for name, _ in pairs)
        sources = {Path(name).name: text for name, text in pairs}
        assert len(sources) == len(pairs) == files
        main = sources.pop("main.rv")
        assert ("fn sample_0_0" in main) == (files == 1)
        if result:
            assert sources == libraries and main != result[-1]
        else:
            libraries = sources
        result.append(main)
    return result


for files in (1, 3):
    for kind, marker in (("edit", "sample_0_0(2)"), ("signature", "another_1"),
                         ("constant", "COUNT = 2"), ("alias", "array<int, WIDTH>")):
        initial, changed, following = snapshots(kind, files)
        assert marker not in initial and marker in changed and marker not in following
        assert snapshots(kind, files, 0) == [initial]
print("Frontend waits, fresh output, comparisons, editor samples and replay streams passed")

# Do not let the reference or document opening hide a slow edit.
def fake_trial(driver, entry, args):
    assert not args.completions
    kinds = ("constant", "alias") if args.definitions else ("edit", "error", "repair", "signature")
    return {"open": [200.0], **{key: [50.0] * args.rounds for key in kinds}}


with patch("check_edit_latency.trial", fake_trial):
    reports = compare(Path("current"), Path("previous"))
    reports[0]["milliseconds"]["edit"][0] = 60.0
    assert misses(reports, "current", 50) == []
    reports[1]["milliseconds"]["error"][-1] = 50.01
    assert misses(reports, "current", 50) == [("error", 50.01)]

with TemporaryDirectory() as tmp:
    assert bench_project.project(Path(tmp) / "a") == bench_project.project(Path(tmp) / "b")
