# SPDX-License-Identifier: GPL-3.0-only
"""Check lazy pulling, persistent tails and ordinary loops with std iter in scope."""
from itertools import accumulate
from pathlib import Path
import subprocess
import tempfile

from library_reference import run_reference
from module_examples import ROOT, STAGES, program, run

with tempfile.TemporaryDirectory(prefix="RustV iter ") as tmp:
    work = Path(tmp)
    program(work, ROOT / "tests/iter.rv", "start\npull 1\npull 2\npull 3\nstop\nlazy iterators ok\n")
    run_reference(STAGES[-1], work, "iter", {
        "Take the first few matches": "0 4\n1 16\n2 36\nnext page\n",
        "Build a source": "Names\nJune\nKai\nLee\nKai guest\nLee guest\n",
        "Generate values from state": "marker 99\n12\n6\n3\n1\n",
        "Search and stop early": "first 4\nthird 6\nfound 8\ninside\n",
        "Transform and batch items": "batch 4\nbatch 2\nin order\n",
        "Accumulate results": "2\n5\n9\n3 items cost 9\nover budget\n",
    })

    source = work / "slices.rv"
    source.write_text("""use std iter;
fn main() -> result<unit> {
    let double: iter.Mapper<int, int> = |n| n * 2;
    let total: iter.Reducer<int, int> = |a, b| a + b;
    for length in 0..16 {
        let items: iter.Iter<int> = iter.map(iter.range(0, length), double);
        for start in 0..18 {
            for width in 0..6 {
                let page = iter.take(iter.skip(items, start), width);
                let mut out = "";
                for n in iter.scan(page, 0, total) { out = f"{out} {n}"; }
                print(f"page{out}");
            }
        }
    }
    let long = iter.range(0, 20001);
    if iter.first(iter.filter(long, |n| n >= 20000)) != some(20000) ||
       iter.nth(long, 20000) != some(20000) { return err("long prefix"); }
    ok(())
}
""", encoding="utf-8")
    expected = []
    for length in range(16):
        data = list(range(0, 2 * length, 2))
        for start in range(18):
            for width in range(6):
                expected.append("page" + "".join(f" {n}" for n in accumulate(data[start:start + width])))
    assert run(work, source).splitlines() == expected

    for driver in STAGES:
        for call, message in (
            ("iter.range(4)", "expects 2"),
            ("iter.map::<int>(iter.empty::<int>(), |n| n)", "expects 2 type"),
        ):
            source.write_text(f"use std iter;\nfn main() {{ let x = {call}; }}\n", encoding="utf-8")
            result = subprocess.run([driver, "emit-module", source, "-o", work / "items.rs"],
                                    capture_output=True, text=True, timeout=30)
            assert result.returncode and message in result.stderr, (driver, result)
print("Lazy pulls, snapshots, ordinary loops, 1,728 slices and six iterator reference examples passed")
