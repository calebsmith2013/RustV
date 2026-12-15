# SPDX-License-Identifier: GPL-3.0-only
"""Compare complete rolling windows to independent, freshly sorted slices."""
import math
from pathlib import Path
import statistics as st
import subprocess
import tempfile

from library_reference import run_reference
from module_examples import ROOT, STAGES, program, run


def compare(lines):
    count = 0
    for seed in range(1, 25):
        n = 17 + seed % 8
        origin = 10**15 if seed % 3 == 0 else 0
        values = [origin + (seed * i + 7 * i * i + seed) % 31 - 15 for i in range(n)]
        for width in range(1, n + 1):
            for start in range(n - width + 1):
                sample = values[start:start + width]
                if width == 1:
                    q = [sample[0]] * 19
                else:
                    q = st.quantiles(sample, n=20, method="inclusive")
                expected = [min(sample), max(sample), st.mean(sample),
                            st.pvariance(sample), st.pstdev(sample),
                            max(sample), q[9], q[17], min(sample), q[1], q[14], q[9]]
                actual = list(map(float, next(lines).split()))
                for j, (got, want) in enumerate(zip(actual, expected, strict=True)):
                    # Decimal probabilities can move a very large center by one ulp.
                    limit = max(1e-11, math.ulp(float(want))) if j >= 5 else 1e-11
                    assert abs(got - want) <= limit, (seed, width, start, j, got, want)
                count += 1
    assert next(lines, None) is None
    return count


def check_native_table(work):
    source = work / "table.rv"
    cases = [(name, "fn f() { sample." + name + "(); }")
             for name in ("table", "histograms", "merge", "accumulate", "ranked", "describe")]
    cases += [("Table", "fn f(list<sample.Table> items) {}"),
              ("Column", "type Row = sample.Column;"),
              ("Frequency", "fn f() { let items = list<sample.Frequency>(); }")]
    for name, body in cases:
        source.write_text("use std stats as sample;\n" + body + "\n", encoding="utf-8")
        errors = []
        for stage in STAGES:
            result = subprocess.run([stage, "emit-sync", source, "-o", work / "table.rs"],
                                    text=True, capture_output=True, timeout=30)
            assert result.returncode != 0, name
            assert f"stats.{name} requires the native table runtime" in result.stderr, result
            errors.append(result.stderr)
        assert len(set(errors)) == 1, errors


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="RustV moving stats ") as tmp:
        work = Path(tmp)
        program(work, ROOT / "tests/stats_windows.rv", "windows 4 median 3 range 7\n")
        output = run(work, ROOT / "tests/stats_window_cases.rv")
        windows = compare(iter(output.splitlines()))
        check_native_table(work)
        run_reference(STAGES[-1], work, "stats", {
            "Measure variation in a moving window": (
                "mean 4 low 1 high 8\nrange 7 first pair 1 to 4\nvariance 1 spread 1\n"
            ),
            "Track moving percentiles": "median 3 upper 5.5 middle half 3.5\n",
        })
    print(f"Rolling statistics, {windows:,} independent windows and reference examples passed")
