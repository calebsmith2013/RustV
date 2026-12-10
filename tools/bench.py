"""Measure native executable builds and Linux scheduler resource use."""

import statistics
import subprocess
import tempfile
import time
from pathlib import Path

root = Path(__file__).resolve().parents[1]
compiler = root / "build/rustv1"
with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    hello = work / "hello.rv"
    hello.write_text('fn main() { print("hello"); }')
    binary = work / "app"
    for source in [
        hello,
        root / "examples/tasks.rv",
        root / "examples/word_count.rv",
        root / "ports/geometry.rv",
    ]:
        samples = []
        for _ in range(8):
            start = time.perf_counter()
            subprocess.run([compiler, "build", source, "-o", binary], check=True)
            samples.append((time.perf_counter() - start) * 1000)
        print(
            f"{source.name:18} {statistics.median(samples[1:]):6.1f} ms median",
            flush=True,
        )
    subprocess.run(
        [compiler, "build", root / "tests/task_stress.rv", "-o", binary], check=True
    )
    start = time.perf_counter()
    with subprocess.Popen([binary], stdout=subprocess.PIPE, text=True) as child:
        threads = rss = 0
        while child.poll() is None:
            if time.perf_counter() - start > 20:
                child.kill()
                raise TimeoutError("task stress program exceeded 20 seconds")
            try:
                status = Path(f"/proc/{child.pid}/status").read_text()
            except FileNotFoundError:
                break
            for line in status.splitlines():
                if line.startswith("Threads:"):
                    threads = max(threads, int(line.split()[1]))
                if line.startswith("VmRSS:"):
                    rss = max(rss, int(line.split()[1]))
            time.sleep(0.005)
        stdout, _ = child.communicate(timeout=10)
        lines = stdout.splitlines()
        assert (
            child.returncode == 0 and "busy done" in lines and "started" in lines
        ), lines
        (delay,) = [int(line) for line in lines if line.isdigit()]
    print(
        f"2000 timers + busy task: {time.perf_counter()-start:.3f} s, peak sampled {threads} threads, {rss} KiB RSS, 100 ms timer fired after {delay} ms"
    )
