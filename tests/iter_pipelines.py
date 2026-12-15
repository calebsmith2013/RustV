# SPDX-License-Identifier: GPL-3.0-only
"""Lazy pipelines, effect order, fallible consumers and independent comparisons."""
from itertools import groupby, pairwise, zip_longest
from pathlib import Path
import random
from tempfile import TemporaryDirectory

from library_reference import run_reference
from module_examples import ROOT, STAGES, program, run


def compare(work):
    source = work / "comparison.rv"
    rng = random.Random(0x6A1)
    inputs = [[rng.randrange(8) for _ in range(n)] for n in range(33)]
    source.write_text("""use std iter as it;
fn show(list<int> values) {
    let mut line = "items";
    for n in values { line = f"{line} {n}"; }
    print(line);
}
fn main() -> result<unit> {
    let rows: list<list<int>> = ROWS;
    for raw in rows {
        let values = it.from_list(raw);
        show(it.collect(it.dedup(values)));
        show(it.collect(it.dedup_by(values, |n| n % 3)));
        show(it.unique_by(values, |n| n % 3));
        show(it.collect(it.intersperse(values, 10)));
        show(it.collect(it.take(it.cycle(values), 19)));
        show([for (x, y) in it.pairwise(values) { x * 10 + y }]);
        for k in 0..9 {
            let (head, tail) = it.split_at(values, k);
            show(head);
            show(it.collect(tail));
            show(it.collect(it.step_by(values, k)));
            show(it.collect(it.flatten(it.windows(values, k))));
            let right = it.range(10, 10 + k);
            show(it.collect(it.interleave(values, right)));
            let mut sums = list<int>();
            for (left, other) in it.zip_longest(values, right) {
                let x = if let some(a) = left { a } else { 100 };
                let y = if let some(b) = other { b } else { 1000 };
                push(sums, x + y);
            }
            show(sums);
        }
    }
    if it.count(it.dedup(it.repeat_n(9, 20000))) != 1 { return err("long run"); }
    if it.first(it.step_by(it.repeat(3), 1000000000)) != some(3) { return err("prefetch"); }
    ok(())
}
""".replace("ROWS", str(inputs)), encoding="utf-8")
    expected = []

    def append(seq):
        expected.append("items" + "".join(f" {n}" for n in seq))

    for row in inputs:
        append(key for key, _ in groupby(row))
        append(next(group) for _, group in groupby(row, key=lambda n: n % 3))
        first = {}
        for n in row:
            first.setdefault(n % 3, n)
        append(first.values())
        append(item for i, n in enumerate(row) for item in ([10, n] if i else [n]))
        append((row * 19)[:19])
        append(x * 10 + y for x, y in pairwise(row))
        for k in range(9):
            append(row[:k])
            append(row[k:])
            append(row[::k] if k else [])
            append(n for start in range(len(row) - k + 1) for n in row[start:start+k])
            right = range(10, 10 + k)
            append(n for pair in zip_longest(row, right) for n in pair if n is not None)
            append((a if a is not None else 100) + (b if b is not None else 1000)
                   for a, b in zip_longest(row, right))
    actual = run(work, source).splitlines()
    for i, (got, want) in enumerate(zip(actual, expected, strict=True)):
        assert got == want, (i, got, want)
    return len(expected)


with TemporaryDirectory(prefix="RustV pipelines ") as tmp:
    work = Path(tmp)
    program(work, ROOT / "tests/iter_pipelines.rv",
            "begin\npull 1\npull 2\npull 3\npull 1\npull 2\npull 1\npull 2\npull 3\nend\npull 9\npipelines ok\n")
    count = compare(work)
    run_reference(STAGES[-1], work, "iter", {
        "Generate a repeating or evolving sequence": "red, blue, red\ngo go\n1\n2\n4\n6\n3\n1\n",
        "Choose a stopping point": "2 used\n0 = 3\n1 = 5\n2 = 7\n30/40/50\n",
        "Compare neighboring values": "1 to 3\n3 to 2\n2 to 4\n4 to 1\n3 runs\n4 triples\n2 groups\n",
        "Combine streams of different lengths": "8\n10\n3 rows\na x b\n",
        "Search and summarize a finite stream": "first 7 at 2\n2 low, 2 high\n2 even\n2 to 7, last 3\n",
        "Stop a pipeline at the first error": "too large: 4\n2 even\nrow 3, row 4, row 5\n",
        "Visit and reduce items": "read 1\ngot 1\nlimit\nproduct 6\nsum 6\n",
    })
print(f"Lazy and fallible pipelines passed exact pull counts, {count} comparisons and seven reference programs")
