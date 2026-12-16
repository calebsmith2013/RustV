# SPDX-License-Identifier: GPL-3.0-only
"""Compare repeated frontend timings with optional profiles and editor samples."""
import argparse
from collections import defaultdict
import json
from math import ceil, isfinite
from pathlib import Path
import re
from statistics import median


def positive(number):
    if type(number) not in (int, float) or not isfinite(number) or number <= 0:
        raise ValueError(f"expected a positive measurement, got {number!r}")
    return number


def reduction(before, after):
    return 100 * (1 - positive(after) / positive(before))


def counters(name, metric, before, after):
    # A program can use zero heap blocks. Keep the raw numbers even
    # when the reference is zero and a percentage is undefined.
    if metric == "instructions":
        saved = reduction(before, after)
    else:
        if any(type(value) is not int or value < 0 for value in (before, after)):
            raise ValueError(f"invalid {metric} count for {name}")
        saved = 100 * (1 - after / before) if before else None
    delta = f"{saved:+.2f}% saved" if saved is not None else "zero reference"
    return f"{name:24} {metric:12} {before:,} -> {after:,}  {delta}"


def index(report):
    rows = {row["workload"]: row for row in report["runs"]}
    if not rows or len(rows) != len(report["runs"]):
        raise ValueError("empty or duplicate workloads")
    return rows


def fingerprints(row):
    # A new compiler can change its translation. Compare each compiler's
    # output with its own other runs, and compare the inputs across both.
    values = (row["input_sha256"], row.get("current", row)["sha256"], row["reference"]["sha256"])
    if not all(re.fullmatch("[0-9a-f]{64}", value) for value in values):
        raise ValueError(f"invalid hashes for {row['workload']}")
    return values


def timings(reports, profile=None):
    series = [index(report) for report in reports]
    first = series[0]
    repetitions = positive(reports[0]["repetitions"])
    if any(report["command"] != "emit-module" or report["repetitions"] != repetitions
           for report in reports):
        raise ValueError("use translation reports with the same repetition count")
    drivers = next(iter(first.values()))["median_ms"].keys()
    if "reference" not in drivers or len(drivers) < 2:
        raise ValueError("time both compilers using --reference")
    for rows in series:
        if any(row["median_ms"].keys() != drivers for row in rows.values()):
            raise ValueError("inconsistent timing drivers")
    counts = index(profile) if profile is not None else None
    expected = {name: fingerprints(row) for name, row in first.items()}
    comparisons = series[1:]
    if counts:
        comparisons.append(counts)
    for rows in comparisons:
        if rows.keys() != first.keys():
            raise ValueError("inconsistent workload names")
        for name, row in rows.items():
            if fingerprints(row) != expected[name]:
                raise ValueError(f"{name} input or translation differs between reports")

    def elapsed(rows, key):
        return sum(row["median_ms"][key] for row in rows.values())

    lines = []
    for driver in drivers:
        if driver == "reference":
            continue
        lines.append(f"{driver}   {len(series)} runs of {repetitions} rounds")
        for name in first:
            samples = [rows[name]["median_ms"] for rows in series]
            saved = [reduction(s["reference"], s[driver]) for s in samples]
            lines.append(f"{name:24} time saved {min(saved):+.2f}% to {max(saved):+.2f}%")
        # Compare sums in each run before taking the median. Summing
        # independently chosen best times would favor a noisy workload.
        saved = [reduction(elapsed(rows, "reference"), elapsed(rows, driver)) for rows in series]
        lines.append(f"{'All workloads':24} median time saved {median(saved):+.2f}%")
        lines.append("Each run   " + "  ".join(f"{sample:+.2f}%" for sample in saved))

    if counts:
        pairs = {name: (row["reference"], row["current"]) for name, row in counts.items()}
        samples = [sample for pair in pairs.values() for sample in pair]
        if any("instructions" in sample or "samples" in sample for sample in samples):
            rounds = len(samples[0]["samples"])
            for sample in samples:
                values = sample["samples"]
                if (not rounds or len(values) != rounds
                        or not all(type(n) is int and n > 0 for n in values)
                        or median(values) != sample["instructions"]):
                    raise ValueError("inconsistent instruction samples")
        for metric in ("instructions", "allocations", "bytes", "peak"):
            if not any(metric in sample for sample in samples):
                continue
            before = after = 0
            for name, (old, new) in pairs.items():
                lines.append(counters(name, metric, old[metric], new[metric]))
                before += old[metric]
                after += new[metric]
            if metric != "peak":  # Each workload runs in its own process.
                lines.append(counters("All workloads", metric, before, after))
    return lines


def editor(reports):
    groups = defaultdict(lambda: defaultdict(list))
    for row in reports:
        key = (row["compiler"], row["files"], row["functions"], row["frontend"])
        changes = row["milliseconds"]
        kinds = ("constant", "alias") if row["definitions"] else ("edit", "error", "repair", "signature")
        if set(changes) != {"open", *kinds} or len(changes["open"]) != 1:
            raise ValueError("incomplete editor measurements")
        if len({len(changes[k]) for k in kinds}) != 1 or not changes[kinds[0]]:
            raise ValueError("incomplete editor rounds")
        for kind, values in changes.items():
            groups[key][kind].extend(positive(x) for x in values)
    if not groups:
        raise ValueError("no editor samples")
    lines = []
    for (driver, files, functions, frontend), samples in groups.items():
        mode = "checker only" if frontend else "editor"
        lines.append(f"{driver}   {files} files, {functions} functions per library file, {mode}")
        samples["All edits"] = [x for k, xs in samples.items() if k != "open" for x in xs]
        for kind, values in samples.items():
            ordered = sorted(values)
            p95 = ordered[ceil(len(values) * 0.95) - 1]
            lines.append(f"{kind:12} {len(values):5} samples   median {median(values):.1f} ms  "
                         f"p95 {p95:.1f} ms  max {ordered[-1]:.1f} ms")
    return lines


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("timings", type=Path, nargs="+", help="bench_frontend.py reports with --reference")
    parser.add_argument("--profile", type=Path, help="profile_frontend.py report with --reference")
    parser.add_argument("--edits", type=Path, help="JSON lines from bench_edits.py --json")
    args = parser.parse_args()
    try:
        reports = [json.loads(path.read_text(encoding="utf-8")) for path in args.timings]
        profile = json.loads(args.profile.read_text(encoding="utf-8")) if args.profile else None
        lines = timings(reports, profile)
        if args.edits:
            with args.edits.open(encoding="utf-8") as f:
                lines.extend(editor(json.loads(line) for line in f if line.strip()))
    except (OSError, ValueError, KeyError, TypeError, AttributeError, OverflowError) as error:
        parser.error(f"cannot compare reports ({error})")
    print("\n".join(lines))


if __name__ == "__main__":
    main()
