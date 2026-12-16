# SPDX-License-Identifier: GPL-3.0-only
"""Check heap accounting without requiring a profiler in normal test runs."""
from pathlib import Path
import json
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from heap_profile import heap

with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp) / "heap.json"
    report = {"mode": "heap", "dhatFileVersion": 2, "pps": [
        {"tb": 80, "tbk": 4, "mb": 70, "gb": 10},
        {"tb": 90, "tbk": 3, "mb": 90, "gb": 80},
    ]}
    path.write_text(json.dumps(report), encoding="utf-8")
    assert heap(path) == dict(allocations=7, bytes=170, peak=90)
    path.write_text(json.dumps(dict(report, pps=[])), encoding="utf-8")
    assert heap(path) == dict(allocations=0, bytes=0, peak=0)
    site = report["pps"][0]
    malformed = [None, [], dict(report, mode="copy"), dict(report, dhatFileVersion=1),
                 dict(report, pps=None), dict(report, pps=[site, 0])]
    for field in ("tb", "tbk", "gb"):
        for bad in (True, -1, "20", 1.5, None):
            row = dict(site, **{field: bad})
            if bad is None:
                del row[field]
            malformed.append(dict(report, pps=[site, row]))
    for invalid in [*map(json.dumps, malformed), '{"truncated":']:
        path.write_text(invalid, encoding="utf-8")
        try:
            heap(path)
        except ValueError:
            pass
        else:
            raise AssertionError(f"accepted invalid DHAT report {invalid}")

print("Heap operation totals and live memory at global peak passed")
