# SPDX-License-Identifier: GPL-3.0-only
"""Lazy parallel operators agree with ordinary ordered Python operations."""
import os
from pathlib import Path
import random
import subprocess
from tempfile import TemporaryDirectory

from library_reference import run_reference
from module_examples import ROOT, STAGES, SUFFIX, run

SAMPLE = """use std task;
use std iter;
use std parallel;
fn main() -> result<unit> {
    let input = VALUES;
    for workers in [1, 2, 3, 8] {
        let pool = task.pool(workers)?;
        for size in 0..65 {
            let rows = iter.take(iter.from_list(input), size);
            let scaled = iter.try_collect(parallel.map(pool, rows, |n| n * 3 + 1))?;
            let kept = iter.try_collect(parallel.filter(pool, rows, |n| n % 5 < 2))?;
            let total = parallel.reduce(pool, rows, |a, b| a + b)?;
            print(text_join([for n in scaled { int_text(n) }], ","));
            print(text_join([for n in kept { int_text(n) }], ","));
            print(int_text(option_unwrap_or(total, 999999)));
        }
        task.close_pool(pool)?;
    }
    ok(())
}
"""


def one_cpu():
    os.sched_setaffinity(0, {min(os.sched_getaffinity(0))})


with TemporaryDirectory(prefix="RustV parallel iterators ") as tmp:
    work = Path(tmp)
    app = work / ("parallel" + SUFFIX)
    rng = random.Random(7007)
    values = [rng.randrange(1000) for _ in range(64)]
    sample = work / "sample.rv"
    sample.write_text(SAMPLE.replace("VALUES", str(values)), encoding="utf-8")
    expected = []
    for size in range(len(values) + 1):
        rows = values[:size]
        expected.extend([",".join(str(n * 3 + 1) for n in rows),
                         ",".join(str(n) for n in rows if n % 5 < 2),
                         str(sum(rows) if rows else 999999)])
    expected *= 4
    for stage in STAGES:
        subprocess.run([stage, "build", ROOT / "tests/parallel.rv", "-o", app],
                       check=True, timeout=150)
        for setup in ([None, one_cpu] if hasattr(os, "sched_setaffinity") else [None]):
            result = subprocess.check_output([app], cwd=work, text=True, timeout=25, preexec_fn=setup)
            assert result == "parallel iterators\n", result
        output = run(work, sample, stage).splitlines()
        assert output == expected, (stage, output[:10], len(output))
    run_reference(STAGES[-1], work, "parallel", {
        "Take a prefix": "0,1,4,9,16\n",
        "Transform selected values": "row 6, row 12\n",
        "Handle a failed batch": "bad row 6\n",
        "Combine adjacent values": "abcde\n",
        "Visit every item": "true\n",
    })
print(f"{len(expected)} ordered results, bounded reads, snapshots, errors and parallel examples passed")
