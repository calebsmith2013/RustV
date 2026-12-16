# SPDX-License-Identifier: GPL-3.0-only
"""Measure native loops, updates and short programs, checking every answer."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import statistics
import subprocess
import tempfile
from time import perf_counter_ns

from heap_profile import FIELDS as HEAP_METRICS, dhat, heap

try:
    import resource
except ImportError:
    resource = None

ROOT = Path(__file__).resolve().parents[1]
KERNEL = ROOT / "tools/kernels/native"
CASES = ("arithmetic", "calls", "indexed", "records", "fields")
UPDATES = ("push", "list", "deque", "priority", "callback", "forward", "text", "forward_text")

STARTUP = {
    "empty": b"",
    "print": b"RustV\n",
    "burst": b"".join(f"{n}\n".encode("ascii") for n in range(200)),
    "timer": b"awake\n",
}


def advance(value):
    value ^= (value << 13) & 0xffffffff
    value ^= value >> 17
    return value ^ ((value << 5) & 0xffffffff)


def oracle(name, count, seed):
    if name in {"text", "forward_text"}:
        return count * len(str(seed))
    if name in UPDATES:
        return count * seed + count * (count - 1) // 2
    if name in {"arithmetic", "calls"}:
        for _ in range(count):
            seed = advance(seed)
        return seed
    size = 131072 if name == "indexed" else 4096
    table = []
    for _ in range(size):
        seed = advance(seed)
        if name == "indexed":
            table.append(seed)
        elif name == "fields":
            table.append(seed + int(str(seed).startswith("1")))
        else:
            table.append(seed + len(str(seed)))
    total = 0
    for _ in range(count):
        seed = advance(seed)
        total += table[seed & (size - 1)]
    return total


def cpu_ms():
    if resource:
        usage = resource.getrusage(resource.RUSAGE_CHILDREN)
        return (usage.ru_utime + usage.ru_stime) * 1000


def counted(args):
    # Keep the child's stdout for the same answer checks as timed runs.
    # Count user code only. Do not scale partial samples or bill the
    # counter process's own CPU time to the program.
    try:
        result = subprocess.run(
            ["perf", "stat", "--no-scale", "-x,", "-e", "instructions:u", "--", *args],
            env=dict(os.environ, LC_ALL="C"), capture_output=True, timeout=180)
    except FileNotFoundError as error:
        raise ValueError("--instructions needs Linux perf on PATH") from error
    report = result.stderr.decode("utf-8", errors="replace").strip()
    rows = [line.split(",") for line in report.splitlines()]
    events = [row for row in rows if len(row) >= 5 and row[2] == "instructions:u"]
    if result.returncode or len(events) != 1 or not events[0][0].isdigit():
        raise ValueError(f"perf did not report a single instruction count for {args[0]}\n{report}")
    value, _, _, _, coverage = events[0][:5]
    if int(value) == 0 or float(coverage) != 100:
        raise ValueError(f"incomplete instruction count for {args[0]}\n{report}")
    return result.stdout, {"instructions": int(value)}


def invoke(binary, case, count, seed, instructions=False, *, profile=None):
    if case in STARTUP:
        args = [binary] if case == "empty" else [binary, case]
    else:
        args = [binary, case, str(count), str(seed)]
    if instructions:
        answer, metrics = counted(args)
    elif profile is not None:
        # Keep profiling separate from the timed runs. The program must
        # produce exactly the same answer under the heap profiler.
        answer = subprocess.check_output(dhat(args, profile), env=dict(os.environ, LC_ALL="C"), timeout=300)
        metrics = heap(profile)
    else:
        cpu = cpu_ms()
        start = perf_counter_ns()
        answer = subprocess.check_output(args, timeout=180)
        metrics = {"wall_ms": (perf_counter_ns() - start) / 1e6}
        if cpu is not None:
            metrics["cpu_ms"] = cpu_ms() - cpu
    if case in STARTUP:
        if answer != STARTUP[case]:
            raise ValueError(f"{case} produced unexpected output {answer!r}")
        return hashlib.sha256(answer).hexdigest(), metrics
    return int(answer), metrics


def median(samples, key):
    return round(statistics.median(sample[key] for sample in samples), 3)


def paired_reduction(samples, key):
    """Compare adjacent rounds before combining measurements from a busy machine."""
    changes = []
    for current, before in zip(samples["RustV"], samples["Reference"], strict=True):
        # Zero allocations are a valid result. Zero time can mean the
        # CPU timer could not resolve a short run.
        if (current[key] > 0 or key in HEAP_METRICS) and before[key] > 0:
            changes.append(100 * (1 - current[key] / before[key]))
    if not changes:
        return None
    quartiles = (statistics.quantiles(changes, n=4, method="inclusive")
                 if len(changes) > 1 else changes * 3)
    better = "fewer" if key == "instructions" or key in HEAP_METRICS else "faster"
    return {"pairs": len(changes), better: sum(value > 0 for value in changes),
            "p25": round(quartiles[0], 3), "median": round(quartiles[1], 3),
            "p75": round(quartiles[2], 3)}


def measure(options, work):
    rustc = os.environ.get("RUSTC", "rustc")
    compilers = {
        "RustV": [options.driver, "build", "-O", KERNEL.with_suffix(".rv")],
        "Rust": [rustc, "--edition=2021", "-Copt-level=3", "-Coverflow-checks=yes",
                 "-Cstrip=debuginfo", KERNEL.with_suffix(".rs")],
        "C": [os.environ.get("CC", "cc"), "-std=c11", "-O3", KERNEL.with_suffix(".c")],
    }
    if options.updates or options.startup:
        source = KERNEL.with_name("updates.rv" if options.updates else "startup.rv")
        compilers = {"RustV": [options.driver, "build", "-O", source]}
    if options.reference:
        compilers["Reference"] = [options.reference, *compilers["RustV"][1:]]
    report = {
        "system": platform.system(), "machine": platform.machine(),
        "count": options.count, "rounds": options.rounds, "seed": options.seed,
        "compilers": {}, "cases": {},
    }
    if options.startup:
        del report["count"], report["seed"]
    if options.instructions:
        report["event"] = "instructions:u"
    elif options.heap:
        report["event"] = "dhat:heap"
    binaries = {}
    for label, command in compilers.items():
        binary = work / (label + (".exe" if os.name == "nt" else ""))
        subprocess.run([*command, "-o", binary], check=True, timeout=240)
        version = subprocess.check_output([command[0], "--version"], text=True).splitlines()[0]
        metadata = {"version": version, "flags": command[1:-1], "size": binary.stat().st_size,
                    "source_sha256": hashlib.sha256(command[-1].read_bytes()).hexdigest()}
        if command[-1].suffix == ".rv":
            output = work / "translated.rs"
            subprocess.run([command[0], "emit-module", command[-1], "-o", output], check=True)
            generated = output.read_text(encoding="utf-8")
            metadata.update(pins=generated.count("Box::pin("), clones=generated.count("Clone::clone("))
        report["compilers"][label] = metadata
        binaries[label] = binary
    labels = list(binaries)
    if options.heap:
        columns, width, spec, better = tuple(HEAP_METRICS), 18, "18,.1f", "fewer"
    elif options.instructions:
        columns, width, spec, better = ("instructions",), 18, "18,.0f", "fewer"
    else:
        columns = ("cpu_ms" if resource else "wall_ms",)
        width, spec, better = 13, "13.3f", "faster"
    unit = "short programs" if options.startup else f"{options.count:,} iterations, including startup"
    rounds = "1 round" if options.rounds == 1 else f"{options.rounds} rounds"
    summary = "allocations, bytes allocated, peak live bytes" if options.heap else columns[0]
    print(f"Median {summary}, {rounds} of {unit}")
    pad = 27 if options.heap else 14
    heading = f"{'case':{pad}}" + "".join(f"{label:>{width}}" for label in labels)
    print(heading + (f"    paired reduction      {better}" if options.reference else ""))
    cases = STARTUP if options.startup else UPDATES if options.updates else CASES
    for case in cases:
        if not options.startup:
            # Large timing inputs would require millions of Python operations.
            expected = oracle(case, 113, options.seed)
            for label, binary in binaries.items():
                short, _ = invoke(binary, case, 113, options.seed)
                if short != expected:
                    raise ValueError(f"{case} {label} gave {short}, expected {expected}")
        samples = {label: [] for label in labels}
        checksum = oracle(case, options.count, options.seed) if options.updates else None
        for turn in range(-1, options.rounds):
            offset = turn % len(labels)
            for label in labels[offset:] + labels[:offset]:
                profile = None
                if options.heap and turn >= 0:
                    profile = work / f"{case}-{label.lower()}-{turn + 1}.dhat.json"
                answer, metrics = invoke(binaries[label], case, options.count, options.seed,
                                         options.instructions, profile=profile)
                if checksum is None:
                    checksum = answer
                if answer != checksum:
                    raise ValueError(f"{case} {label} gave {answer}, expected {checksum}")
                if profile and options.keep:
                    shutil.copyfile(profile, options.keep / profile.name)
                if turn >= 0:
                    samples[label].append(metrics)
        medians = {label: {key: median(runs, key) for key in runs[0]} for label, runs in samples.items()}
        row = {"checksum": checksum, "median": medians, "samples": samples}
        if options.reference:
            row["paired_reduction_pct"] = {
                key: paired_reduction(samples, key) for key in medians["RustV"]
            }
        report["cases"][case] = row
        for metric in columns:
            title = f"{case} {metric}" if options.heap else case
            line = f"{title:{pad}}" + "".join(format(medians[label][metric], spec) for label in labels)
            if options.reference:
                if pairs := row["paired_reduction_pct"][metric]:
                    line += f"  {pairs['median']:+17.1f}%  {pairs[better]:>6}/{pairs['pairs']}"
                else:
                    line += "    zero reference" if options.heap else "    below timer resolution"
            print(line, flush=True)
    if "arithmetic" in cases and report["cases"]["arithmetic"]["checksum"] != report["cases"]["calls"]["checksum"]:
        raise ValueError("helper and inline computations differ")
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("driver", type=Path, nargs="?", default=ROOT / "build/rustv1")
    parser.add_argument("--reference", type=Path, help="second RustV driver using its adjacent libraries")
    parser.add_argument("--rounds", type=int)
    metric = parser.add_mutually_exclusive_group()
    metric.add_argument("--instructions", action="store_true",
                        help="count user instructions with Linux perf in place of timing")
    metric.add_argument("--heap", action="store_true",
                        help="measure allocation count, allocated bytes and peak live bytes with Valgrind DHAT")
    parser.add_argument("--keep", type=Path, help="save individual --heap reports in this directory")
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--updates", action="store_true",
                       help="measure RustV list, queue and text accumulation, including forwarded calls and callbacks")
    modes.add_argument("--startup", action="store_true",
                       help="time short RustV commands, console writes and a timer in fresh processes")
    parser.add_argument("--count", type=int)
    parser.add_argument("--seed", type=int)
    parser.add_argument("--output", type=Path)
    options = parser.parse_args()
    if options.keep and not options.heap:
        parser.error("--keep requires --heap")
    if options.heap and not shutil.which("valgrind"):
        parser.error("--heap requires Valgrind with DHAT on PATH")
    if options.instructions and platform.system() != "Linux":
        parser.error("--instructions needs Linux perf")
    if options.startup and (options.seed is not None or options.count is not None):
        parser.error("--startup uses fixed inputs, omit --seed and --count")
    if options.seed is None:
        options.seed = 314159
    if options.rounds is None:
        options.rounds = 1 if options.heap else (24 if options.startup else 9)
    if options.count is None:
        options.count = 16_000 if options.updates else 5_000_000
    if options.output is None:
        label = "startup" if options.startup else "updates" if options.updates else "native"
        if options.instructions:
            label += "-instructions"
        elif options.heap:
            label += "-heap"
        options.output = ROOT / f"build/bench-{label}.json"
    if not (1 <= options.count <= 1_000_000_000 and 1 <= options.seed < 2**32 and options.rounds > 0):
        parser.error("use 1..10^9 iterations, a nonzero 32-bit seed and positive rounds")
    options.output.parent.mkdir(parents=True, exist_ok=True)
    if options.keep:
        options.keep.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        try:
            report = measure(options, Path(tmp))
        except ValueError as error:
            parser.error(str(error))
    options.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
