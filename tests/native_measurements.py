# SPDX-License-Identifier: GPL-3.0-only
"""A change in host speed can reverse the ratio of separate medians."""
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from bench_native import STARTUP, invoke, oracle, paired_reduction


def compare(current, reference):
    samples = {key: [{"cpu_ms": value} for value in values] for key, values in
               (("RustV", current), ("Reference", reference))}
    return paired_reduction(samples, "cpu_ms")


for count in (1, 33, 487):
    for seed in (1, 12, 707):
        for case in ("list", "callback", "push", "forward", "deque", "priority"):
            assert oracle(case, count, seed) == sum(range(seed, seed + count))
        for case in ("text", "forward_text"):
            assert oracle(case, count, seed) == len(str(seed) * count)

assert compare([5, 10, 15, 20, 25], [10, 10, 10, 10, 10]) == {
    "p25": -100, "median": -50, "p75": 0, "pairs": 5, "faster": 1}
assert compare([10, 0, 2], [20, 8, 0]) == {
    "p25": 50, "median": 50, "p75": 50, "pairs": 1, "faster": 1}
assert compare([0, 1], [1, 0]) is None
# Median times of 80 ms and 40 ms suggest a slowdown. Four of the five
# matched measurements actually reduced time by 20 percent.
assert compare([8, 32, 80, 160, 200], [10, 40, 100, 200, 5]) == {
    "p25": 20, "median": 20, "p75": 20, "pairs": 5, "faster": 4}
for name, output in STARTUP.items():
    with patch("bench_native.subprocess.check_output", return_value=output) as run:
        _, times = invoke("app", name, 1, 1)
        run.assert_called_once_with(["app"] if name == "empty" else ["app", name], timeout=180)
        assert times["wall_ms"] >= 0
    with patch("bench_native.subprocess.check_output", return_value=output + b"extra"):
        try:
            invoke("app", name, 1, 1)
        except ValueError:
            pass
        else:
            raise AssertionError("startup benchmark accepted extra output")
print("Paired measurements, timer resolution and startup output checks passed")
