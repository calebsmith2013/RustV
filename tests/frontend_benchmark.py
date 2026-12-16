# SPDX-License-Identifier: GPL-3.0-only
"""Exercise translation timing without relying on the speed of a CI machine."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from bench_frontend import measure, startup_inputs, translate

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

print("Frontend waits, errors, interleaved workload and driver order, output and fresh checks passed")
