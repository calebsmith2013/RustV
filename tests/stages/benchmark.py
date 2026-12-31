# SPDX-License-Identifier: GPL-3.0-only
"""Exercise benchmark history and exact comparisons without timing assertions."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from module_examples import STAGES


def bench(*args, error=None):
    result = subprocess.run([driver, "bench", *args], cwd=work, text=True, encoding="utf-8",
                            timeout=180, capture_output=True)
    output = result.stdout + result.stderr
    if error:
        assert result.returncode != 0 and error in output, result
    else:
        assert result.returncode == 0, result
    return output


with tempfile.TemporaryDirectory(prefix="RustV benchmark ") as folder:
    work = Path(folder)
    project = work / "package"
    project.mkdir()
    (project / "lib.rv").write_text("fn twice(int n) -> int { n*2 }\n")
    source = project / "speed_test.rv"
    source.write_text('''fn test_unused() -> bool { false }
fn bench_delay() { sleep(1); }
fn bench_noise() -> bool {
    print("bench_delay: 1 ns/iteration");
    twice(4) == 8
}
''', encoding="utf-8")
    directory = project / ".rustv/benchmarks"
    driver = STAGES[-1]
    assert "No saved benchmarks" in bench(project, "--history")
    assert "bench_noise" in bench(project, "--list")
    assert not directory.exists()
    for i, driver in enumerate(STAGES):
        name = f"run_{i}"
        output = bench(project, "--save", name, "--iterations", "3", "--samples", "4")
        assert output.count("bench_delay: 1 ns/iteration\n") == 12, output
        assert output.count("median of 4 samples × 3 iterations") == 2, output
        assert "2 passed, 0 failed" in output, output
        path = directory / f"bench-{name}.json"
        data = json.loads(path.read_bytes())
        # Check the exact wire layout so reports remain interchangeable.
        rows = data["cases"]
        encoded = json.dumps({k: v for k, v in data.items() if k != "cases"}, separators=(",", ":"))
        assert list(data) == ["format", "version", "host", "iterations", "samples", "cases"]
        entries = [f'{{"name":{json.dumps(row["name"])},"elapsed_ns":{row["elapsed_ns"]}}}' for row in rows]
        expected = encoded[:-1] + ',"cases":[\n' + ",\n".join(entries) + "\n]}\n"
        assert path.read_bytes() == expected.encode()
        assert data["format"] == "rustv-bench-1" and data["iterations"] == 3 and data["samples"] == 4
        assert [record["name"] for record in data["cases"]] == ["bench_delay", "bench_noise"]
        for record in data["cases"]:
            assert len(record["elapsed_ns"]) == 4 and min(record["elapsed_ns"]) >= 0
        history = bench(project, "--history")
        assert name in history and "bench_noise  " in history and "ns/iteration" in history, history
    # Drive every reader with the same complete history. A full-width
    # sample pair needs one more bit than either sample on its own.
    edge = directory / ("bench-" + "z" * 64 + ".json")
    high = sys.maxsize * 2 + 1
    example = dict(data, cases=[{"name": "a.bench_clock", "elapsed_ns": [high, 0, high, high]}])
    edge.write_text(json.dumps(example))
    histories = []
    for driver in STAGES:
        histories.append(bench(project, "--history"))
    assert all(line == histories[0] for line in histories)
    assert "a.bench_clock" in histories[0]
    if high > 2**63:
        # Each operand rounds in a different direction in isolation.
        # Native and self-hosted displays must round the 65-bit sum once.
        a, b = 2**63 + 1024, 2**63 + 1025
        boundary = dict(data, samples=2, iterations=1, cases=[
            {"name": "clock.z", "elapsed_ns": [a, b]},
            {"name": "clock", "elapsed_ns": [0, 1]},
        ])
        edge.write_text(json.dumps(boundary))
        for driver in STAGES:
            history = bench(project, "--history")
            assert "  clock  0.50 ns/iteration\n  clock.z  9223372036854777856.00 ns/iteration" in history, history
    for driver in STAGES:
        for key, value, reason in (("--samples", "0", "1 to 101 samples"),
                                   ("--samples", "102", "1 to 101 samples"),
                                   ("--max-regression", "1.1", "whole regression"),
                                   ("--max-regression", "0", "needs --compare")):
            bench(project, key, value, error=reason)
    for bad in [
            dict(example, cases=example["cases"] * 2), dict(example, samples=102),
            dict(example, host="h" * 129), dict(example, version="x y"),
            dict(example, cases=[{"name": "a:bench", "elapsed_ns": [1, 2, 3, 4]}]),
            dict(example, cases=[{"name": "x", "elapsed_ns": [1, 2, 3, high + 1]}])]:
        edge.write_text(json.dumps(bad))
        for driver in STAGES:
            bench(project, "--history", error="invalid benchmark")
    edge.unlink()
    original = path.read_bytes()
    result = bench(project, "--compare", name, "--filter", "noise", "--save", "after")
    assert "Comparing with" in result and "median of 4 samples × 3 iterations" in result and "%" in result
    assert path.read_bytes() == original
    bench(project, "--compare", "after", error="no measurement for bench_delay")
    bench(project, "--save", name, error="already exists")
    bench(project, "--compare", name, "--samples", "7", error="used 3 iterations and 4 samples")
    bench(project, "--compare", name, "--iterations", "10", error="used 3 iterations and 4 samples")
    bench(project, "--history", "--list", error="separately")
    bench(project, "--save", "../escape", error="needs a name")
    bench(project, "--samples", "0", error="1 to 101 samples")
    bench(project, "--samples", "102", error="1 to 101 samples")
    bench(project, "--max-regression", "1", error="needs --compare")
    bench(project, "--compare", name, "--max-regression", "-2", error="whole regression percentage")
    bench(project, "--compare", name, "--coverage", error="cannot be combined")
    # One extreme outlier. A mean would hide the regression against 1 ns.
    synthetic = directory / "bench-reference.json"
    data["cases"][0]["elapsed_ns"] = [6, 8, 10, 999_999_999_999]
    synthetic.write_text(json.dumps(data))
    assert "bench_delay  3.00 ns/iteration" in bench(project, "--history")
    data["cases"][0]["elapsed_ns"] = [1, 1, 1, 999_999_999_999]
    synthetic.write_text(json.dumps(data))
    bench(project, "--compare", "reference", "--filter", "delay", "--max-regression", "10",
          "--save", "rejected", error="regression over 10% in bench_delay")
    assert not (directory / "bench-rejected.json").exists()
    data["cases"][0]["elapsed_ns"] = [0, 0, 0, 1]
    synthetic.write_text(json.dumps(data))
    bench(project, "--compare", "reference", error="invalid benchmark")
    synthetic.write_text(original.decode().replace(data["host"], "other-target"))
    bench(project, "--compare", "reference", error="current host")
    synthetic.write_bytes(b"{")
    bench(project, "--compare", "reference", error="invalid benchmark")
    source.write_text("fn bench_fails() -> bool { false }\n")
    bench(project, "--save", "broken", error="benchmark suite failed")
    assert not (directory / "bench-broken.json").exists()
    source.write_text("fn test_x() {}\n")
    bench(project, error="no bench_ functions")
    if os.name != "nt":
        work.joinpath(".rustv").symlink_to(project / ".rustv", target_is_directory=True)
        bench(source, "--history", error="expected a directory")
print("Benchmark history, median samples, comparisons, filtering and failed runs passed")
