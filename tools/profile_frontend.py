# SPDX-License-Identifier: GPL-3.0-only
"""Count heap operations, peak live bytes and user instructions for RustV translation."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

from bench_frontend import BUILD, ROOT, workloads
from profile_counters import counted, dhat, heap


def translation(command, output, *, instructions=False, expected=None):
    # A successful exit without fresh output must never reuse a previous
    # workload's translation or the bytes from the warmup.
    output.unlink(missing_ok=True)
    metrics = {}
    if instructions:
        _, metrics["instructions"] = counted(command, timeout=300)
    else:
        subprocess.run(command, check=True, env={**os.environ, "LC_ALL": "C"}, timeout=300)
    if not output.is_file():
        raise ValueError("missing translation under profiling")
    metrics["sha256"] = hashlib.sha256(output.read_bytes()).hexdigest()
    if expected is not None and metrics["sha256"] != expected:
        raise ValueError("translation changed under profiling")
    return metrics


def sample(label, driver, inputs, folder, args):
    output = folder / "generated.rs"
    command = [driver, "emit-module", *inputs, "-o", output]
    result = translation(command, output)
    sha = result["sha256"]
    if not args.no_heap:
        profile = folder / "allocations.json"
        profile.unlink(missing_ok=True)
        translation(dhat(command, profile), output, expected=sha)
        result.update(heap(profile))
        if args.keep:
            shutil.copyfile(profile, args.keep / (label.replace(" ", "-") + ".dhat.json"))
    if args.instructions:
        counts = [translation(command, output, instructions=True, expected=sha)["instructions"]
                  for _ in range(args.instructions)]
        result.update(instructions=statistics.median(counts), samples=counts)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path)
    parser.add_argument("--reference", type=Path)
    parser.add_argument("--compiler-sources", type=Path, default=ROOT / "compiler")
    parser.add_argument("--output", type=Path, default=BUILD / "profile-frontend.json")
    parser.add_argument("--links", type=int, default=4000)
    parser.add_argument("--instructions", type=int, default=0, metavar="ROUNDS")
    parser.add_argument("--no-heap", action="store_true", help="run only the instruction counter")
    parser.add_argument("--keep", type=Path, help="directory for detailed heap profiles")
    args = parser.parse_args()
    if args.instructions < 0 or args.links < 0 or (args.no_heap and not args.instructions):
        parser.error("provide nonnegative counts and enable at least one measurement")
    for enabled, name in [(args.instructions, "perf"), (not args.no_heap, "valgrind")]:
        if enabled and shutil.which(name) is None:
            parser.error(f"{name} is required for this measurement")
    if args.no_heap and args.keep:
        parser.error("--keep requires heap profiling")
    BUILD.mkdir(exist_ok=True)
    if args.keep:
        args.keep.mkdir(exist_ok=True, parents=True)
    drivers = {"current": args.compiler.resolve()}
    if args.reference:
        drivers["reference"] = args.reference.resolve()
    rows = []
    with tempfile.TemporaryDirectory(dir=BUILD) as tmp:
        for case, sources in workloads(Path(tmp), args.compiler_sources, args.links):
            row = {"workload": case}
            digest = hashlib.sha256()
            for path in sources:
                digest.update(path.name.encode() + b"\0" + hashlib.sha256(path.read_bytes()).digest())
            row["input_sha256"] = digest.hexdigest()
            for key, driver in drivers.items():
                try:
                    row[key] = sample(key + "-" + case, driver, sources, Path(tmp), args)
                except ValueError as error:
                    parser.error(f"{case} {key}: {error}")
                metrics = "  ".join(f"{name} {value:,}" for name, value in row[key].items()
                                    if name not in ("sha256", "samples"))
                print(f"{case:22} {key:10} {metrics}", flush=True)
            rows.append(row)
    totals = {}
    for key in drivers:
        totals[key] = {name: sum(row[key][name] for row in rows)
                       for name in ("allocations", "bytes", "instructions") if name in rows[0][key]}
    if args.reference:
        for metric, current in totals["current"].items():
            if totals["reference"][metric]:
                pct = 100 * (1 - current / totals["reference"][metric])
                print(f"{metric} reduction {pct:+.2f}%")
    versions = {key: subprocess.check_output([driver, "--version"], text=True).strip()
                for key, driver in drivers.items()}
    args.output.write_text(json.dumps(dict(versions=versions, runs=rows, totals=totals), indent=2) + "\n")


if __name__ == "__main__":
    main()
