# SPDX-License-Identifier: GPL-3.0-only
"""Shared accounting for compiler and program heap measurements."""
import json


FIELDS = {"allocations": "tbk", "bytes": "tb", "peak": "gb"}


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
    totals = dict.fromkeys(FIELDS, 0)
    for row in report["pps"]:
        for label, field in FIELDS.items():
            value = row.get(field) if isinstance(row, dict) else None
            if type(value) is not int or value < 0:
                raise ValueError(f"invalid DHAT heap counter {field}")
            totals[label] += value
    return totals
