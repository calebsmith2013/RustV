# SPDX-License-Identifier: GPL-3.0-only
"""Check all three-by-three binary matrices with exact arithmetic."""
from fractions import Fraction
from pathlib import Path
import tempfile

from library_reference import run_reference
from module_examples import ROOT, STAGES, program, run


def determinant(cells):
    a, b, c, d, e, f, g, h, i = cells
    return a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)


def check_cases(work):
    results = run(work, ROOT / "tests/matrix_cases.rv").splitlines()
    assert len(results) == 512 + 64, len(results)
    for mask, line in enumerate(results[:512]):
        cells = [(mask >> i) & 1 for i in range(9)]
        det = determinant(cells)
        if not det:
            assert line == "singular", (cells, line)
            continue
        expected = [det]
        for j in range(3):
            replaced = cells.copy()
            replaced[j::3] = [2, -3, 7]
            expected.append(Fraction(determinant(replaced), det))
        assert list(map(Fraction, line.split())) == expected, (cells, line, expected)

    for seed, line in enumerate(results[512:], start=1):
        samples = [(k * k + 11 * k * seed + seed) % 31 for k in range(9)]
        slope = Fraction(sum((k - 4) * y for k, y in enumerate(samples)), 60)
        intercept = Fraction(sum(samples), 9) - 4 * slope
        got = list(map(float, line.split()))
        assert len(got) == 2 and abs(got[0] - intercept) < 1e-10 and abs(got[1] - slope) < 1e-10, (
            seed, got, intercept, slope)


with tempfile.TemporaryDirectory(prefix="RustV matrix ") as tmp:
    work = Path(tmp)
    program(work, ROOT / "tests/matrix.rv", "det -4 fit 0.90 0.90\n")
    check_cases(work)
    run_reference(STAGES[-1], work, "matrix", {
        "Build and inspect a matrix": "2 rows by 3 columns\n4 5 6\n",
        "Combine matrices": "14 32\n32 77\n",
        "Measure vectors": "length 5\ndot 11\n",
        "Solve for unknowns": "2 3 -1\ndeterminant -4\n",
        "Fit an overdetermined system": "intercept 0.9 slope 0.9\n",
    })
print("Matrix operations, 512 exact systems, 64 scaled fits and reference examples passed")
