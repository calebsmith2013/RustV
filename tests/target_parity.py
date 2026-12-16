# SPDX-License-Identifier: GPL-3.0-only
"""An independent model for native, embedded and compiled WebAssembly targets."""
from collections import deque
import os
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory


def joined(values):
    return ",".join(map(str, values))


def transcript():
    state, table, history, bits = 314159, {}, deque(maxlen=7), set()
    rows = []
    faults = set()
    for i in range(384):
        state = (1664525 * state + 1013904223) % 2**32
        group, shift = (state >> 16) % 19, ((state >> 12) % 71) % 8
        raw = state % 256
        left = ((raw << shift) | (raw >> (8 - shift))) & 255
        right = left * 29 % 256
        number = raw - 128
        divisor = -1 if number == -128 else group - 9
        if divisor == 0:
            outcome = f"zero@{i}"
            faults.add("zero")
        elif number == -128 and divisor == -1:
            outcome = f"overflow@{i}"
            faults.add("overflow")
        else:
            # Division of two signed values truncates toward zero.
            outcome = f"v{min(127, int(number / divisor) + 17)}"
        old = table.get(group, 999)
        if state & 256:
            table[group] = i
        else:
            table.pop(group, None)
        evicted = history[0] if len(history) == history.maxlen else 999
        history.append(group)
        bits.symmetric_difference_update({state % 131})
        span = str(group) if group <= 3 else "short@3"
        rows.append(f"{i} {left} {right} {number >> shift} {outcome} {old} {evicted} "
                    f"{len(bits)} {span} [{joined(table)}]")
    assert faults == {"zero", "overflow"}
    rows.append(f"{joined(history)} {joined(sorted(bits))}")
    return "\n".join(rows) + "\n"


PIPELINE = "rows 3, initial keys 0\nrows 1, initial keys 0\nbad tag\n"
FAILURE = Path(__file__).with_name("target_failure.rv")
CLEANUP = b"close input\nfinish\n"
MESSAGE = b"Error: record short at 2\n"


def native_error(driver, work):
    result = subprocess.run([driver, "run", FAILURE], cwd=work, capture_output=True, timeout=180)
    assert (result.returncode, result.stdout, result.stderr) == (1, CLEANUP, MESSAGE), result


def embedded_error(driver, work):
    source = work / "failure.rs"
    subprocess.run([driver, "emit-sync", FAILURE, "-o", source], check=True, timeout=60)
    with source.open("a", encoding="utf-8") as file:
        file.write('\nfn main() { assert_eq!(rustv::rv_main().unwrap_err(), "record short at 2"); }\n')
    app = work / ("failure.exe" if os.name == "nt" else "failure")
    subprocess.run(["rustc", "--edition=2021", "-A", "warnings", source, "-o", app], check=True, timeout=120)
    assert subprocess.check_output([app], timeout=30) == CLEANUP


if __name__ == "__main__":
    from module_examples import program, STAGES
    with TemporaryDirectory(prefix="RustV target semantics ") as tmp:
        program(Path(tmp), Path(__file__).with_suffix(".rv"), transcript())
        program(Path(tmp), Path(__file__).with_name("target_pipeline.rv"), PIPELINE)
        for driver in STAGES:
            native_error(driver, Path(tmp))
            if len(STAGES) == 3:
                embedded_error(driver, Path(tmp))
    print("384 arithmetic, collection, binary and error transitions matched the Python model")
    print("Streaming records, associated keys and deferred snapshots matched on both exit paths")
