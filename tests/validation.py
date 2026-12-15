# SPDX-License-Identifier: GPL-3.0-only
"""Result and option branches, cleanup order and all ternary rows of length 0–6."""
from itertools import product
from pathlib import Path
from tempfile import TemporaryDirectory

from library_reference import run_reference
from module_examples import ROOT, STAGES, program, run


def reference(row):
    good = [(i, i) for i, n in enumerate(row) if not n]
    bad = [(i, n) for i, n in enumerate(row) if n]
    present = ",".join(f"{i}={n}" for i, n in good)
    failures = ",".join(f"{i}={n}" for i, n in bad)
    missing = ",".join(str(i) for i, _ in bad)
    values = ",".join(str(n) for _, n in good)
    errors = ",".join(str(n) for _, n in bad)
    first = str(good[0][1]) if good else "-"
    return "|".join((values, present, missing, first, present, failures,
                     "err" + errors if bad else "ok" + values,
                     "err" + failures if bad else "ok" + values,
                     "ok" + first if good else "err" + errors))


with TemporaryDirectory(prefix="RustV validation ") as tmp:
    work = Path(tmp)
    program(work, ROOT / "tests/validation.rv",
            "value 2\nvalue 5\nerror 9\nwork 5\nrelease 5\nwork 0\nrelease 0\n"
            "work 5\nbroken 5\nwork 0\nbroken 0\nvalidation ok\n")
    rows = [digits[::-1] for n in range(7) for digits in product(range(3), repeat=n)]
    actual = run(work, ROOT / "tests/validation_matrix.rv").splitlines()
    for row, got in zip(rows, actual, strict=True):
        expected = reference(row)
        assert got == expected, (row, got, expected)
    run_reference(STAGES[-1], work, "option", {
        "Use an optional setting": "Requested 4\nTable for 4\nFits\nNo deposit\n",
        "Combine optional sources": "tea\n5\nhot\n",
        "Keep absence separate from a failed check": "21\nInvalid number\n",
        "Locate gaps in a batch": "Ada\nAda, Bo\n1 Ada\n3 Bo\nMissing 0\nMissing 2\n",
    })
    run_reference(STAGES[-1], work, "result", {
        "Inspect either branch": "Price 7\nmissing\nTotal 14\nUnavailable\n",
        "Validate related values": "3 at 8 costs 24\nBoth fields failed\n",
        "Report every invalid row": "Row 0 is zero\nRow 2 is zero\nzero, zero\n1 valid, 2 invalid\n8\n",
        "Release a resource on either outcome": "Closed\n1 failure\n",
    })
print(f"Option and result passed callback order, cleanup, {len(rows)} batches and eight reference programs")
