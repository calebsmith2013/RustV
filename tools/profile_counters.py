# SPDX-License-Identifier: GPL-3.0-only
"""Shared allocation and instruction counters for compiler and native benchmarks."""
import json
import os
import subprocess


HEAP_METRICS = {"allocations": "tbk", "bytes": "tb", "peak": "gb"}


def dhat(command, output):
    # Percent escapes in Valgrind filenames have a special meaning.
    filename = str(output).replace("%", "%%")
    return ["valgrind", "--quiet", "--tool=dhat", f"--dhat-out-file={filename}", *command]


def heap(path):
    try:
        report = json.loads(path.read_bytes())
    except (OSError, ValueError) as error:
        raise ValueError(f"cannot read the DHAT report at {path}: {error}") from error
    if (not isinstance(report, dict) or report.get("mode") != "heap"
            or report.get("dhatFileVersion") != 2 or not isinstance(report.get("pps"), list)):
        raise ValueError("expected a Valgrind DHAT v2 heap report")
    # gb counts every site's live bytes at the same global high water mark.
    # Summing per-site maxima would overstate actual peak usage.
    totals = dict.fromkeys(HEAP_METRICS, 0)
    for row in report["pps"]:
        for label, field in HEAP_METRICS.items():
            value = row.get(field) if isinstance(row, dict) else None
            if type(value) is not int or value < 0:
                raise ValueError(f"invalid DHAT heap counter {field}")
            totals[label] += value
    return totals


def counted(args, *, timeout=180):
    # Keep the child's stdout for the same answer checks as timed runs.
    # Count user code only. Do not scale partial samples or bill the
    # counter process's own CPU time to the program.
    try:
        result = subprocess.run(
            ["perf", "stat", "--no-scale", "-x,", "-e", "instructions:u", "--", *args],
            env=dict(os.environ, LC_ALL="C"), capture_output=True, timeout=timeout)
    except FileNotFoundError as error:
        raise ValueError("--instructions needs Linux perf on PATH") from error
    report = result.stderr.decode("utf-8", errors="replace").strip()
    rows = [line.split(",") for line in report.splitlines()]
    events = [row for row in rows if len(row) >= 3 and row[2] == "instructions:u"]
    if result.returncode or len(events) != 1 or len(events[0]) < 5 or not events[0][0].isdecimal():
        raise ValueError(f"perf did not report a single instruction count for {args[0]}\n{report}")
    value, _, _, _, coverage = events[0][:5]
    try:
        complete = float(coverage) == 100
    except ValueError:
        complete = False
    if int(value) == 0 or not complete:
        raise ValueError(f"incomplete instruction count for {args[0]}\n{report}")
    return result.stdout, int(value)
