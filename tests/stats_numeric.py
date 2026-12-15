# SPDX-License-Identifier: GPL-3.0-only
"""Compare paired samples, ranks, quantiles and fitted lines with Python."""
from bisect import bisect_left, bisect_right
import math
import statistics as st
import tempfile
from pathlib import Path

from library_reference import run_reference
from module_examples import ROOT, STAGES, run


def ranks(data):
    ordered = sorted(data)
    return [(bisect_left(ordered, v) + 1 + bisect_right(ordered, v)) / 2 for v in data]


def check_samples(work):
    results = run(work, ROOT / "tests/stats_cases.rv").splitlines()
    assert len(results) == 128, len(results)
    for seed, result in enumerate(results, 1):
        n = 8 + seed % 17
        x = [(seed + 3 * i * i + 5 * i) % 17 - 9 for i in range(n)]
        y = [(seed * i + i * i + 2) % 19 - 8 for i in range(n)]
        w = [(i + seed) % 5 for i in range(n)]
        q = st.quantiles(x, n=10, method="inclusive")
        slope, intercept = st.linear_regression(x, y)
        rmse = math.sqrt(st.fmean((b - slope * a - intercept) ** 2 for a, b in zip(x, y)))
        expected = [
            st.mean(x), sum(a * b for a, b in zip(x, w)) / sum(w), q[1], q[4], q[8],
            st.variance(x), st.stdev(y), st.covariance(x, y), st.correlation(x, y),
            st.correlation(ranks(x), ranks(y)), intercept, slope, rmse, st.mean(x[-5:]),
            (y[1] - st.mean(y)) / st.stdev(y),
        ]
        for i, (got, want) in enumerate(zip(map(float, result.split()), expected, strict=True)):
            assert math.isclose(got, want, rel_tol=1e-12, abs_tol=1e-12), (seed, i, got, want)


with tempfile.TemporaryDirectory(prefix="RustV statistics ") as tmp:
    work = Path(tmp)
    for driver in STAGES:
        result = run(work, ROOT / "tests/stats_numeric.rv", driver)
        assert result == "line 9 -2 sample 2\n", (driver, result)
    check_samples(work)
    run_reference(STAGES[-1], work, "stats", {
        "Choose a typical value": "sum 40 mean 8 trimmed 3 weighted 2\n",
        "Describe a distribution": "p90 19.6 median 3 iqr 2 mad 1\nrank 2.5 counts 2 2 1\n",
        "Scale and compare samples": "variance 1 spread 2 z 1\ncovariance -2 r -1 ranks -1\n",
        "Fit a trend line": "slope -2 predicted 1 error 0\n",
        "Track a changing signal": "window 6.5 smoothed 6\n",
    })
print("Sample statistics, 1,920 independent comparisons and reference examples passed")
