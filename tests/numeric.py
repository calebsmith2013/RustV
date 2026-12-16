# SPDX-License-Identifier: GPL-3.0-only
"""Compare complex operations with cmath and polynomial calculus with rational arithmetic."""
import cmath
from fractions import Fraction
import math
from pathlib import Path
from tempfile import TemporaryDirectory

from library_reference import run_reference
from module_examples import ROOT, STAGES, program, run


def verify(lines):
    assert len(lines) == 1024
    for k in range(1, 513):
        x, y = k % 17 - 8, (k * 13 + 7) % 23 - 11
        u, v = k % 31 + 1, (k * 17 + 5) % 41 - 20
        z = complex(x, y)
        expected = [z / complex(u, v), cmath.sqrt(z), z ** (k % 11), cmath.exp(z), z]
        values = list(map(float, lines[2 * k - 2].split()))
        assert len(values) == 10
        for i, value in enumerate(expected):
            actual = complex(*values[2 * i:2 * i + 2])
            assert cmath.isclose(actual, value, rel_tol=1e-12, abs_tol=1e-12), (k, i, value, actual)
        coefficients = [x * u, x * v + y * u, u + y * v - x, v - y, -1]
        slope = sum(i * c * 2 ** (i - 1) for i, c in enumerate(coefficients) if i)
        area = sum(c * Fraction(3 ** j - (-2) ** j, j) for j, c in enumerate(coefficients, start=1))
        row = list(map(float, lines[2 * k - 1].split()))
        assert row[:-2] == coefficients + [slope], (k, row, coefficients, slope)
        for actual in row[-2:]:
            assert math.isclose(actual, area, rel_tol=1e-12, abs_tol=1e-10), (k, row, area)


with TemporaryDirectory(prefix="RustV numeric ") as folder:
    work = Path(folder)
    program(work, ROOT / "tests/numeric.rv", "numeric ok\n")
    verify(run(work, ROOT / "tests/numeric_cases.rv").splitlines())
    run_reference(STAGES[-1], work, "numeric", {
        "Calculate with complex numbers": "5\n2 1\n",
        "Work with polynomials": "0\n5\n1\n",
        "Integrate a function": "4.000\n4.000\n2.000\n",
    })
print("2,560 complex comparisons, 512 exact polynomials, sampled integrals and reference examples passed")
