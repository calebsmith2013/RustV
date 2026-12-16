# SPDX-License-Identifier: GPL-3.0-only
"""A change in host speed can reverse the ratio of separate medians."""
from pathlib import Path
from subprocess import CompletedProcess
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

# A counted run must check the child's answer and reject partial counters.
event = b"12345,,instructions:u,200001,100.00,,\n"
with patch("bench_native.subprocess.run", return_value=CompletedProcess([], 0, b"42\n", event)) as run:
    answer, metrics = invoke("app", "calls", 17, 3, instructions=True)
    assert answer == 42 and metrics == {"instructions": 12345}
    assert "--no-scale" in run.call_args.args[0]
    assert run.call_args.args[0][-5:] == ["--", "app", "calls", "17", "3"]
    assert run.call_args.kwargs["env"]["LC_ALL"] == "C"
for status, report, output in (
    (1, b"counter unavailable", b""),
    (1, event, b""),
    (0, b"<not counted>,,instructions:u,0,0.00,,", b""),
    (0, event + event, b""),
    (0, event + b"123,,instructions:u", b""),
    (0, event.replace(b"100.00", b"invalid"), b""),
    (0, event.replace(b"100.00", b"60.00"), b""),
    (0, event.replace(b"12345", b"0"), b""),
    (0, event.replace(b"instructions:u", b"cycles:u"), b""),
    (0, event, b"extra output"),
):
    with patch("bench_native.subprocess.run", return_value=CompletedProcess([], status, output, report)):
        try:
            invoke("app", "empty", 1, 1, instructions=True)
        except ValueError:
            pass
        else:
            raise AssertionError((status, report, output))
samples = {"RustV": [{"instructions": 10}], "Reference": [{"instructions": 20}]}
change = paired_reduction(samples, "instructions")
assert change["median"] == 50 and change["fewer"] == 1 and "faster" not in change

# Even a program with no heap requests can be compared with an earlier run.
for key in ("allocations", "bytes", "peak"):
    samples = {"RustV": [{key: 0}], "Reference": [{key: 32}]}
    assert paired_reduction(samples, key) == {
        "pairs": 1, "fewer": 1, "p25": 100, "median": 100, "p75": 100}
    samples["Reference"][0][key] = 0
    assert paired_reduction(samples, key) is None

profile = Path("program%1.json")
metrics = dict(allocations=2, bytes=26, peak=20)
with patch("bench_native.heap", return_value=metrics) as read:
    with patch("bench_native.subprocess.check_output", return_value=b"42\n") as run:
        assert invoke("app", "calls", 17, 3, profile=profile) == (42, metrics)
        read.assert_called_once_with(profile)
        assert run.call_args.args[0] == ["valgrind", "--quiet", "--tool=dhat",
                                         "--dhat-out-file=program%%1.json", "app", "calls", "17", "3"]
        assert run.call_args.kwargs["env"]["LC_ALL"] == "C"
    with patch("bench_native.subprocess.check_output", return_value=b"unexpected"):
        try:
            invoke("app", "empty", 1, 1, profile=profile)
        except ValueError:
            pass
        else:
            raise AssertionError("heap benchmark accepted unexpected output")
print("Paired measurements, timer resolution, instruction counts, heap profiles and startup outputs passed")
