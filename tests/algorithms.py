# SPDX-License-Identifier: GPL-3.0-only
"""Compare a RustV implementation with bisect, itertools and unbounded Python integers."""
from bisect import bisect_left, bisect_right
from itertools import combinations, permutations, product
from math import comb, factorial, perm
from pathlib import Path
from tempfile import TemporaryDirectory

from library_reference import run_reference
from module_examples import ROOT, STAGES, program, run


def line(values):
    return ",".join(map(str, values))


def rows(items):
    return "".join("[" + line(item) + "]" for item in items)


def show(count):
    return count if count < 1 << 64 else "none"


def reference():
    for n in range(7):
        base = range(n)
        for k in range(n + 2):
            yield rows(combinations(base, k))
            yield rows(permutations(base, k))
        yield rows([i for i in base if mask & (1 << i)] for mask in range(1 << n))
        yield rows(sorted(set(permutations(i % 3 for i in base))))
        yield rows(product(base, (2, 1), (4, 3, 5)))
    for n in range(78):
        counts = [show(factorial(n))]
        for k in range(n + 2):
            counts.extend((show(comb(n, k)), show(perm(n, k))))
        yield line(counts)
    state = 81729
    for case in range(256):
        sample = []
        for _ in range(case % 37):
            state = state * 48271 % 2147483647
            sample.append(state % 5 if case % 2 == 0 else (state << 33) | (state * 3))
        yield line(sorted(range(len(sample)), key=sample.__getitem__))
        ordered = sorted(sample)
        yield line(ordered)
        yield line(ordered)
        k = case % 6
        lo, hi = bisect_left(ordered, k), bisect_right(ordered, k)
        yield f"{lo} {hi} {lo if lo < hi else 'none'}"
        data = [x % 3 for x in sample]
        pattern = [(i + case) % 3 for i in range(k)]
        yield line(i for i in range(len(data) + 1) if data[i:i + k] == pattern)


def verify(actual):
    expected = list(reference())
    assert len(expected) == len(actual), (len(expected), len(actual))
    for i, (found, wanted) in enumerate(zip(actual, expected)):
        assert found == wanted, (i, found[:160], wanted[:160])
    return len(expected)


if __name__ == "__main__":
    with TemporaryDirectory(prefix="RustV algorithms ") as folder:
        work = Path(folder)
        program(work, ROOT / "tests/algorithms.rv", "algorithms ok\n")
        count = verify(run(work, ROOT / "tests/algorithm_cases.rv").splitlines())
        run_reference(STAGES[-1], work, "algorithms", {
            "Search a sorted list by key": "1 3\n",
            "Find overlapping matches": "0 2\n",
            "Order and select values": "a b c\n7\n",
            "Count choices before enumerating": "10 20 120\n",
            "Take a prefix of the choices": "red green\nred blue\n",
        })
    print(f"{count} independent search, sort, rank, count and enumeration comparisons passed")
