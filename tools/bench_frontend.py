# SPDX-License-Identifier: GPL-3.0-only
"""Measure translation without native code generation, linking or package downloads."""
import argparse
import hashlib
import json
from pathlib import Path
import statistics
import subprocess
import tempfile
import time


ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"


def workloads(work):
    yield "compiler", sorted((ROOT / "compiler").glob("*.rv"))
    headers = work / "headers.rv"
    headers.write_text(
        "use std text as strings; use std seq; use std collections; use std math;\n"
        "type Key<T> = (text, T);\n" +
        "".join(f"""fn collect_{i}<A: ord, B>(list<Key<A>> rows, fn(A) -> B transform) -> list<Key<B>> {{
    seq.map(rows, |(name, value)| (strings.trim(name), transform(value)))
}}
""" for i in range(256)), encoding="utf-8")
    yield "generic headers", [headers]
    comparisons = work / "comparisons.rv"
    comparisons.write_text(
        "struct Reading(text name, (int, int) span);\n" +
        "".join(f"""fn compare_{i}(Reading a, Reading b) -> bool {{
    a.name == b.name && a.name != "unused" && a.span.0 < b.span.1 && b.span.1 >= {i}
}}
""" for i in range(384)), encoding="utf-8")
    yield "comparisons", [comparisons]


def measure(name, sources, drivers, repetitions, work):
    # Interleave stages. Prime each one before timing and always read back
    # the output to check that all measured translations produce the same code.
    expected = None
    samples = {driver: [] for driver in drivers}
    for iteration in range(repetitions + 1):
        for offset in range(len(drivers)):
            driver = drivers[(iteration + offset) % len(drivers)]
            output = work / (driver.name + ".rs")
            started = time.monotonic_ns()
            subprocess.run([driver, "emit-module", *sources, "-o", output], check=True, timeout=120)
            elapsed = time.monotonic_ns() - started
            generated = output.read_bytes()
            if expected is None:
                expected = generated
            if generated != expected:
                raise SystemExit(f"{name} differs between {drivers[0].name} and {driver.name}")
            if iteration:
                samples[driver].append(elapsed)
    times = {driver.name: round(statistics.median(ns) / 1_000_000, 3) for driver, ns in samples.items()}
    row = dict(workload=name, input_bytes=sum(path.stat().st_size for path in sources),
               generated_bytes=len(expected), sha256=hashlib.sha256(expected).hexdigest(),
               clones=expected.count(b"Clone::clone("), pins=expected.count(b"Box::pin("),
               median_ms=times)
    print(f"{name:18} {row['clones']:6} clones  {row['pins']:5} pins  " +
          "  ".join(f"{key} {ms:8.3f} ms" for key, ms in times.items()), flush=True)
    return row


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--repetitions", type=int, default=5)
    cli.add_argument("--output", type=Path, default=BUILD / "bench-frontend.json")
    cli.add_argument("drivers", type=Path, nargs="*", default=[BUILD / f"rustv{i}" for i in range(3)])
    args = cli.parse_args()
    if args.repetitions < 1:
        cli.error("--repetitions must be positive")
    drivers = [path.resolve() for path in args.drivers]
    if len({path.name for path in drivers}) != len(drivers):
        cli.error("choose drivers with distinct file names")
    with tempfile.TemporaryDirectory(dir=BUILD) as tmp:
        work = Path(tmp)
        results = [measure(name, sources, drivers, args.repetitions, work)
                   for name, sources in workloads(work)]
    report = dict(version=(ROOT / "VERSION").read_text().strip(), repetitions=args.repetitions, runs=results)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(args.output)


if __name__ == "__main__":
    main()
