# SPDX-License-Identifier: GPL-3.0-only
"""Check heap accounting without requiring a profiler in normal test runs."""
from pathlib import Path
import json
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from profile_frontend import heap

with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp) / "heap.json"
    report = {"mode": "heap", "dhatFileVersion": 2, "pps": [
        {"tb": 80, "tbk": 4, "mb": 70, "gb": 10},
        {"tb": 90, "tbk": 3, "mb": 90, "gb": 80},
    ]}
    path.write_text(json.dumps(report), encoding="utf-8")
    assert heap(path) == dict(allocations=7, bytes=170, peak=90)
    report["mode"] = "copy"
    path.write_text(json.dumps(report), encoding="utf-8")
    try:
        heap(path)
    except ValueError:
        pass
    else:
        raise AssertionError("accepted a DHAT copy report")

print("Heap operation totals and live memory at global peak passed")
