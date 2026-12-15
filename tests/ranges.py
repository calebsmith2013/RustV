# SPDX-License-Identifier: GPL-3.0-only
"""Compare interval algebra with ordinary sets and enumerate feasible schedules."""
from collections import Counter
from itertools import combinations, groupby, pairwise
from pathlib import Path
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program, run
from library_reference import run_reference


def compact(points, gap=0):
    spans = []
    for i in sorted(points):
        if spans and i - spans[-1][1] <= gap:
            spans[-1][1] = i + 1
        else:
            spans.append([i, i + 1])
    return "".join(f"{a}{b}" for a, b in spans)


def fields(a, b):
    left = {i for i in range(6) if (a >> i) & 1}
    right = {i for i in range(6) if (b >> i) & 1}
    combined = left | right
    row = [compact(combined), compact(left & right), compact(left - right),
           compact(left ^ right), compact(set(range(1, 5)) - combined),
           compact(combined, 1), compact(left & right), str(len(combined))]
    bands = []
    start = 0
    for count, items in groupby((i in left) + (i in right) for i in range(6)):
        end = start + len(list(items))
        if count:
            bands.append(f"{start}{end}{count}")
        start = end
    row.append("".join(bands))
    row.append(next((str(i) for i in range(5) if not ({i, i + 1} & combined)), "-"))
    points = sorted(left)
    for i in range(7):
        row.append(str(points.index(i)) if i in left else "9")
        row.append(str(points[i]) if i < len(points) else "9")
    return "|".join(row)


def requests(seed):
    spans = []
    for _ in range(9):
        seed = (seed * 151 + 7) % 8191
        a = seed % 9
        b = a + (seed // 9) % 7
        if b > a:
            spans.append((a, b))
    spans.sort()
    best = max(n for n in range(len(spans) + 1) if any(
        all(y <= z for (_, y), (z, _) in pairwise(combo)) for combo in combinations(spans, n)))
    counts = Counter(i for a, b in spans for i in range(a, b))
    histogram = Counter(counts.values())
    peak = max(counts.values(), default=0)
    return "|".join(map(str, [best, peak] + [histogram[i] for i in range(1, 10)]))


def verify(actual):
    assert len(actual) == 4608, len(actual)
    for i, line in enumerate(actual):
        expected = fields(*divmod(i, 64)) if i < 4096 else requests(i - 4096)
        assert line == expected, (i, line, expected)


with TemporaryDirectory(prefix="RustV spans ") as tmp:
    work = Path(tmp)
    program(work, ROOT / "tests/intervals.rv", "ranges ok\n")
    verify(run(work, ROOT / "tests/interval_matrix.rv").splitlines())
    run_reference(STAGES[-1], work, "ranges", {
        "Describe a span": "10..14 has length 4\nincludes end false\nmoved 8..12, shared 12..14\n",
        "Combine selections": ("1..6, 9..11\n1..11\n4..6, 9..10\n1..4, 10..11\n"
                               "1..4, 6..9, 10..11\n1..11\n7 positions between 1 and 11\n"),
        "Find time for a task": "free 0..2\nfree 4..7\nfree 10..12\nreserve 4..7\n3 requests fit\n",
        "Measure simultaneous use": "peak 2 over 3 bands\nbusy 2..5\n4 slots with one visitor\n",
        "Index a sparse selection": "span 1\noffset 3\npoint 1000000001\n",
        "Select runs in a list": "Ada, Bea, Dee\nCal\n",
    })
print("Interval algebra passed 4,096 set comparisons, 512 scheduling cases and six reference programs")
