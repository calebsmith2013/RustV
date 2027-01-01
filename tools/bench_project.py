# SPDX-License-Identifier: GPL-3.0-only
"""Compare native builds of one generated 100-file application against a previous SDK."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
from statistics import median
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]

# Optional probe for SDKs that resolve rustc on PATH. Keep rustup and the
# linker inside the measurement. This wrapper's startup is outside rustc_ms
# but inside total wall time, so compare like-for-like runs.
PROBE = """#!/usr/bin/env python3
import os, subprocess, sys, time
start = time.perf_counter_ns()
status = subprocess.call([os.environ["BENCH_RUSTC"], *sys.argv[1:]])
elapsed = time.perf_counter_ns() - start
workers = next((arg.split("=")[1] for arg in sys.argv if arg.startswith("-Zthreads=")), "0")
with open(os.environ["BENCH_LOG"], "a") as log:
    print(elapsed, workers, file=log)
sys.exit(status)
"""


def project(path):
    path.mkdir()
    # One record and one method per library file. Call each from the
    # application so every input contributes to the observable answer.
    for i in range(1, 100):
        (path / f"gauge{i:02}.rv").write_text(f"""struct Gauge{i}(int value);
impl Gauge{i} {{
    fn adjusted(self, int by = {i}) -> int {{ self.value + by }}
}}
fn read{i}(int n) -> int {{ Gauge{i}(n).adjusted() }}
""", encoding="utf-8")
    body = "".join(f"    total += read{i}(10);\n" for i in range(1, 100))
    (path / "main.rv").write_text(
        'fn main() {\n    let mut total = 0;\n' + body + '    print(int_text(total));\n}\n',
        encoding="utf-8")
    sources = sorted(path.glob("*.rv"))
    assert len(sources) == 100
    return hashlib.sha256(b"".join(p.read_bytes() for p in sources)).hexdigest()


def worker(args):
    # Each process has one compiler child. RUSAGE_CHILDREN includes waited
    # descendants. On Linux this is the largest individual peak, not a sum.
    try:
        import resource
    except ImportError:
        resource = None
    env = os.environ.copy()
    env.pop("RUSTV_FORCE_REBUILD", None)
    start = time.perf_counter_ns()
    subprocess.run(args, env=env, stdout=subprocess.PIPE, check=True, timeout=600)
    elapsed = (time.perf_counter_ns() - start) / 1e6
    peak = cpu = None
    if resource and sys.platform in ("linux", "darwin"):
        usage = resource.getrusage(resource.RUSAGE_CHILDREN)
        peak = usage.ru_maxrss
        cpu = round((usage.ru_utime + usage.ru_stime) * 1000, 3)
        if sys.platform == "darwin":
            peak /= 1024
    print(json.dumps({"ms": round(elapsed, 3), "cpu_ms": cpu, "peak_kib": peak}))


def trial(driver, optimize, time_rustc=False):
    with tempfile.TemporaryDirectory(dir=ROOT / "build", prefix="native-project-") as folder:
        scratch = Path(folder)
        source = scratch / "application"
        digest = project(source)
        program = scratch / ("gauges.exe" if os.name == "nt" else "gauges")
        command = [sys.executable, __file__, "--worker", driver, "build"]
        if optimize:
            command.append("-O")
        command.extend(["--incremental-dir", scratch / "cache", source, "-o", program])
        env = os.environ.copy()
        if time_rustc:
            rustc = shutil.which("rustc")
            if os.name != "posix" or not rustc:
                raise RuntimeError("--time-rustc requires a system rustc on POSIX")
            probe = scratch / "rustc"
            probe.write_text(PROBE, encoding="utf-8")
            probe.chmod(0o700)
            log = scratch / "rustc.log"
            env.update(BENCH_RUSTC=rustc, BENCH_LOG=str(log),
                       PATH=os.pathsep.join((str(scratch), env["PATH"])))
        run = {}
        for phase in ("cold", "warm", "edited"):
            if phase == "edited":
                target = source / "gauge50.rv"
                data = target.read_text(encoding="utf-8")
                assert data.count("= 50") == 1
                target.write_text(data.replace("= 50", "= 51"), encoding="utf-8")
            metrics = json.loads(subprocess.check_output(command, timeout=620, env=env))
            if time_rustc:
                rows = log.read_text().splitlines() if log.exists() else []
                if len(rows) != 1:
                    raise RuntimeError(f"{driver} {phase}: expected one rustc on PATH, observed {len(rows)}")
                elapsed, workers = map(int, rows[0].split())
                metrics.update(rustc_ms=round(elapsed / 1e6, 3), requested_threads=workers)
                log.unlink()
            actual = subprocess.check_output([program], timeout=30).strip()
            expected = b"5941" if phase == "edited" else b"5940"
            if actual != expected:
                raise RuntimeError(f"{driver} {phase} produced {actual!r}, expected {expected!r}")
            metrics["executable_bytes"] = program.stat().st_size
            run[phase] = metrics
        return digest, run


def compare(drivers, optimize, samples, time_rustc=False):
    data = [dict(version=subprocess.check_output([path, "--version"], text=True).strip(),
                 samples=[]) for path in drivers]
    digest = None
    for i in range(samples):
        order = range(len(drivers))
        for index in reversed(order) if i % 2 else order:
            current, metrics = trial(drivers[index], optimize, time_rustc)
            if digest is not None and digest != current:
                raise RuntimeError("benchmark input changed between trials")
            digest = current
            data[index]["samples"].append(metrics)
    for entry in data:
        samples = entry["samples"]
        entry["median"] = {phase: {
            key: None if row[key] is None else median(s[phase][key] for s in samples)
            for key in row} for phase, row in samples[0].items()}
    return {"files": 100, "input_sha256": digest, "host": [platform.system(), platform.machine()],
            "optimized_application": optimize, "drivers": data}


def main():
    if sys.argv[1:2] == ["--worker"]:
        return worker(sys.argv[2:])
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compilers", type=Path, nargs="+")
    parser.add_argument("--samples", type=int, default=5)
    parser.add_argument("--time-rustc", action="store_true",
                        help="time the POSIX system rustc including linking (requested_threads 0 means default)")
    parser.add_argument("-O", "--optimize", action="store_true")
    args = parser.parse_args()
    if args.samples < 1:
        parser.error("choose at least one sample")
    (ROOT / "build").mkdir(exist_ok=True)
    paths = [path.resolve() for path in args.compilers]
    print(json.dumps(compare(paths, args.optimize, args.samples, args.time_rustc), indent=2))


if __name__ == "__main__":
    main()
