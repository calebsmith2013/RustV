# SPDX-License-Identifier: GPL-3.0-only
"""Check translation and counters without requiring a profiler in normal test runs."""
from pathlib import Path
import json
import sys
import tempfile
from subprocess import CompletedProcess
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from profile_counters import heap
from profile_frontend import translation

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

    out = Path(tmp) / "generated.rs"
    event = b"18,,instructions:u,1200000,100.00,,\n"

    def generate(data, report):
        def run(command, **kw):
            assert not out.exists()
            if data is not None:
                out.write_bytes(data)
            return CompletedProcess(command, 0, b"", report)
        return run

    command = ["driver", "emit-module", "test.rv", "-o", out]
    with patch("profile_frontend.subprocess.run", generate(b"source", b"")):
        baseline = translation(command, out)
    with patch("profile_counters.subprocess.run", generate(b"source", event)):
        assert translation(command, out, instructions=True, expected=baseline["sha256"]) == dict(
            baseline, instructions=18)
    for data, report, expected in (
        (b"source", event.replace(b"100.00", b"40.00"), "incomplete"),
        (b"source", event + event, "single instruction count"),
        (b"changed", event, "translation changed"),
        (None, event, "missing translation"),
    ):
        with patch("profile_counters.subprocess.run", generate(data, report)):
            try:
                translation(command, out, instructions=True, expected=baseline["sha256"])
            except ValueError as error:
                assert expected in str(error), error
            else:
                raise AssertionError(f"accepted invalid measurement {expected}")

print("Heap totals, peak memory, instruction counters and fresh translations passed")
