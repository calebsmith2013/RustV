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
    for name, sources in inputs:
        row = measure(name, sources, [current], 2, work, None, earlier, startup=True)
        assert row["input_bytes"] > 0 and "generated_bytes" not in row
        assert set(row["median_ms"]) == {"new", "reference"}
        calls = [args.args[0] for args in checked.call_args_list]
        assert [command[0] for command in calls] == [current, earlier, earlier, current, current, earlier]
        assert all(command[1:] == ["check", "--fast", *sources] for command in calls)
        checked.reset_mock()

print("Frontend waits, compiler errors, timeouts and fresh source checks passed")
