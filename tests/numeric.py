# SPDX-License-Identifier: GPL-3.0-only
"""Check complex operations, polynomial calculus and roots against independent references."""
import cmath
from decimal import Decimal, localcontext
from fractions import Fraction
from itertools import product
import math
from pathlib import Path
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory

from library_reference import run_reference
from module_examples import ROOT, STAGES, SUFFIX, program, run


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


def coefficient_sets():
    tiny = math.ulp(0.0)
    scales = (tiny, 3 * tiny, 5e-309, 1e-308, sys.float_info.min, 1.0, 2.0, 5e307, 1e308, sys.float_info.max)
    for a, b, c in product(scales, (0.0, *scales), (0.0, *scales)):
        yield a, b, c
        yield -a, b, c
    # Straddle a repeated root with adjacent coefficients at very different scales.
    for e in range(-1020, 1021, 60):
        scale = math.ldexp(1.0, e)
        a = math.nextafter(scale, math.inf)
        c = 1.0 / scale
        for b in (-2.0, 2.0):
            yield scale, b, c
            yield a, b, math.nextafter(c, 0.0)
            yield a, b, math.nextafter(math.nextafter(c, 0.0), 0.0)


def reference_roots(coefficients):
    # Determine the sign exactly from the binary inputs before rounding the square root.
    x, y, z = map(Fraction, coefficients)
    discriminant = y * y - 4 * x * z
    a, b, c = map(Decimal.from_float, coefficients)
    d = Decimal(discriminant.numerator) / Decimal(discriminant.denominator)
    if d < 0:
        real = -b / (2 * a)
        imag = (-d).sqrt() / abs(2 * a)
        values = (real, imag, real, -imag)
    else:
        q = (-b + d.sqrt() if b < 0 else -b - d.sqrt()) / 2
        values = (q / a, 0, c / q if q else 0, 0)
    roots = tuple(map(float, values))
    return roots if all(map(math.isfinite, roots)) else None


def verify_roots(work):
    # Preserve subnormals and neighbors of repeated roots across the text protocol.
    cases = list(coefficient_sets())
    data = "".join(f"{int.from_bytes(struct.pack('>d', n), 'big')}\n" for row in cases for n in row)
    app = work / ("quadratic" + SUFFIX)
    subprocess.run([STAGES[-1], "build", ROOT / "tests/quadratic_cases.rv", "-o", app], check=True, timeout=180)
    lines = subprocess.check_output([app], input=data, encoding="utf-8", timeout=30).splitlines()
    with localcontext() as context:
        context.prec = 100
        for row, line in zip(cases, lines, strict=True):
            expected = reference_roots(row)
            if expected is None or line == "none":
                assert expected is None and line == "none", (row, expected, line)
                continue
            actual = [struct.unpack(">d", int(s).to_bytes(8, "big"))[0] for s in line.split()]
            for value, ref in zip(actual, expected, strict=True):
                assert math.isclose(value, ref, rel_tol=1e-12, abs_tol=4 * math.ulp(0.0)), (row, expected, actual)
    return len(cases)


with TemporaryDirectory(prefix="RustV numeric ") as folder:
    work = Path(folder)
    program(work, ROOT / "tests/numeric.rv", "numeric ok\n")
    verify(run(work, ROOT / "tests/numeric_cases.rv").splitlines())
    count = verify_roots(work)
    run_reference(STAGES[-1], work, "numeric", {
        "Calculate with complex numbers": "5\n2 1\n",
        "Work with polynomials": "0\n5\n1\n",
        "Integrate a function": "4.000\n4.000\n2.000\n",
    })
print(f"2,560 complex comparisons, 512 exact polynomials, {count:,} quadratic cases, integrals and examples passed")
