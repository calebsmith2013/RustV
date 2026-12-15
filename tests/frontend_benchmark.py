# SPDX-License-Identifier: GPL-3.0-only
"""Exercise translation timing without relying on the speed of a CI machine."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import subprocess
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from bench_frontend import translate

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

print("Frontend timing uses blocking waits and handles failed or timed-out compilers")
