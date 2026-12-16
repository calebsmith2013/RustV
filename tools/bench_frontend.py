# SPDX-License-Identifier: GPL-3.0-only
"""Measure translation without native code generation, linking or package downloads."""
import argparse
from concurrent.futures import ThreadPoolExecutor, TimeoutError
import hashlib
import json
from pathlib import Path
import statistics
import subprocess
import tempfile
import time

try:
    import resource
except ImportError:  # Windows still records monotonic elapsed time.
    resource = None


ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"


def linked_variables(count):
    # Delay the first concrete payload until the very end. Re-reading
    # the first variable exposes a linear chain of unresolved aliases.
    return ("fn linked() {\n"
            + "".join(f"let mut v{i} = none();\n" for i in range(count))
            + "".join(f"v{i} = v{i + 1};\n" for i in range(count - 1))
            + "".join(f"v0 = v{i};\n" for i in range(1, count))
            + "v0 = some(5);\n}\n")


def startup_inputs(work):
    # Each workload uses a fresh process. Keep these checks separate from
    # the larger translation benchmarks so startup remains visible.
    for label, program in [
        ("prelude", 'fn main() { print("hello"); }'),
        ("library", 'use std text; fn main() { print(text.trim("  hello ")); }'),
        ("generic callback", 'use std seq; fn main() { print(int_text(list_len(seq.map([1, 2], |x| x + 3)))); }'),
        ("named argument", 'use std text; fn main() { print(text.trim(value: "  hello ")); }'),
        ("record field", 'use std stats; fn main() -> result<unit> { print(int_text(stats.summarize([2f64])?.count)); ok(()) }'),
    ]:
        path = work / (label.replace(" ", "-") + ".rv")
        path.write_text(program + "\n", encoding="utf-8")
        yield label, [path]


def workloads(work, compiler_sources=ROOT / "compiler", links=0):
    files = sorted(compiler_sources.glob("*.rv"))
    if not files:
        raise SystemExit(f"No RustV compiler inputs in {compiler_sources}")
    yield "compiler", files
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
    if links:
        source = work / "linked.rv"
        source.write_text(linked_variables(links), encoding="utf-8")
        yield f"{links} linked variables", [source]


def child_cpu():
    if resource is None:
        return 0
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    return usage.ru_utime + usage.ru_stime


def generated_metrics(data):
    return dict(generated_bytes=len(data), sha256=hashlib.sha256(data).hexdigest(),
                clones=data.count(b"Clone::clone("), pins=data.count(b"Box::pin("))


def translate(command, waiter, timeout=120):
    # On POSIX a timed subprocess wait can poll at 50 ms intervals. Block
    # on process exit in a reusable worker and time out the future instead.
    with subprocess.Popen(command) as child:
        try:
            code = waiter.submit(child.wait).result(timeout=timeout)
        except TimeoutError:
            child.kill()
            raise subprocess.TimeoutExpired(command, timeout) from None
        if code:
            raise subprocess.CalledProcessError(code, command)


def measure(inputs, drivers, repetitions, work, waiter, reference=None, *, startup=False):
    # Warm the whole suite once. Rotate the first input and first driver
    # independently so each case spans the same changes in CPU frequency.
    cases = list(inputs)
    entries = [(d.name, d) for d in drivers]
    if reference:
        entries.append(("reference", reference))
    samples = [({}, {label: [] for label, _ in entries}, {label: [] for label, _ in entries})
               for _ in cases]
    for iteration in range(repetitions + 1):
        for offset in range(len(cases)):
            index = (iteration + offset) % len(cases)
            name, sources = cases[index]
            expected, wall, cpu = samples[index]
            for step in range(len(entries)):
                label, driver = entries[(iteration + index + step) % len(entries)]
                output = work / f"{index}-{label}.rs"
                command = ([driver, "check", "--fast", *sources] if startup else
                           [driver, "emit-module", *sources, "-o", output])
                if not startup:
                    output.unlink(missing_ok=True)
                before = child_cpu()
                started = time.monotonic_ns()
                translate(command, waiter)
                elapsed = time.monotonic_ns() - started
                used = child_cpu() - before
                if not startup:
                    if not output.is_file():
                        raise SystemExit(f"Missing output for {name} from {driver}")
                    generated = output.read_bytes()
                    group = "reference" if label == "reference" else "current"
                    if expected.setdefault(group, generated) != generated:
                        raise SystemExit(f"Inconsistent {group} output for {name} from {driver}")
                if iteration:
                    wall[label].append(elapsed / 1_000_000)
                    cpu[label].append(used * 1000)
    return [summarize(name, sources, *sample) for (name, sources), sample in zip(cases, samples)]


def summarize(name, sources, expected, wall, cpu):
    times = {label: round(statistics.median(values), 3) for label, values in wall.items()}
    digest = hashlib.sha256()
    for path in sources:
        digest.update(path.name.encode("utf-8") + b"\0" + hashlib.sha256(path.read_bytes()).digest())
    row = dict(workload=name, input_bytes=sum(path.stat().st_size for path in sources),
               input_sha256=digest.hexdigest(), median_ms=times)
    if resource is not None:
        row["cpu_ms"] = {label: round(statistics.median(values), 3) for label, values in cpu.items()}
    summary = f"{name:18} "
    if expected:
        row.update(generated_metrics(expected["current"]))
        if "reference" in expected:
            row["reference"] = generated_metrics(expected["reference"])
        summary += f"{row['clones']:6} clones  {row['pins']:5} pins  "
    print(summary + "  ".join(f"{key} {ms:8.3f} ms" for key, ms in times.items()), flush=True)
    return row


def totals(runs):
    report = {}
    for metric in ("median_ms", "cpu_ms"):
        if metric not in runs[0]:
            continue
        sums = {key: round(sum(row[metric][key] for row in runs), 3) for key in runs[0][metric]}
        report[metric] = sums
        if sums.get("reference"):
            saved = {key: round(100 * (1 - value / sums["reference"]), 2)
                     for key, value in sums.items() if key != "reference"}
            report[metric + "_reduction_percent"] = saved
            print(f"{metric} reduction from reference  " +
                  "  ".join(f"{key} {pct:+.2f}%" for key, pct in saved.items()))
    return report


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--reference", type=Path, help="compare with an earlier compiler executable")
    cli.add_argument("--compiler-sources", type=Path, default=ROOT / "compiler",
                     help="directory of compiler inputs understood by both versions")
    mode = cli.add_mutually_exclusive_group()
    mode.add_argument("--startup", action="store_true",
                      help="measure fresh check --fast processes on five tiny complete programs")
    mode.add_argument("--links", type=int, default=0,
                     help="also check this many linked variables before resolving their element type")
    cli.add_argument("--repetitions", type=int, default=5)
    cli.add_argument("--output", type=Path, default=BUILD / "bench-frontend.json")
    cli.add_argument("drivers", type=Path, nargs="*", default=[BUILD / f"rustv{i}" for i in range(3)])
    args = cli.parse_args()
    if args.links < 0:
        cli.error("--links must be non-negative")
    if args.repetitions < 1:
        cli.error("--repetitions must be positive")
    drivers = [path.resolve() for path in args.drivers]
    if len({path.name for path in drivers}) != len(drivers) or any(d.name == "reference" for d in drivers):
        cli.error("choose distinct driver names other than 'reference'")
    reference = args.reference.resolve() if args.reference else None
    BUILD.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=BUILD) as tmp, ThreadPoolExecutor(max_workers=1) as waiter:
        work = Path(tmp)
        inputs = startup_inputs(work) if args.startup else workloads(work, args.compiler_sources, args.links)
        results = measure(inputs, drivers, args.repetitions, work, waiter, reference, startup=args.startup)
    report = dict(version=(ROOT / "VERSION").read_text().strip(), repetitions=args.repetitions,
                  command="check --fast" if args.startup else "emit-module",
                  runs=results, totals=totals(results))
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(args.output)


if __name__ == "__main__":
    main()
