# SPDX-License-Identifier: GPL-3.0-only
"""Compare persistent stacks and duplicate-key indexes with Python sequences."""
from pathlib import Path
import random
import tempfile

from library_reference import run_reference
from module_examples import ROOT, STAGES, program, run


def exercise(work):
    rng = random.Random(9321)
    operations = [(rng.randrange(6), rng.randrange(7), rng.randrange(5)) for _ in range(400)]
    stack = []
    groups = {}
    expected = []
    for op, k, v in operations:
        if op == 0:
            stack.append(v)
        elif op == 1:
            if stack:
                expected.append(str(stack.pop()))
        elif op == 2:
            groups.setdefault(k, []).append(v)
        elif op == 3:
            if v in groups.get(k, []):
                groups[k].remove(v)
                if not groups[k]:
                    del groups[k]
        elif op == 4:
            expected.extend(map(str, groups.pop(k, [])))
        elif op == 5:
            groups.setdefault(k, []).extend([v, v])
    expected.extend(map(str, stack))
    expected.extend(f"{k}={v}" for k in sorted(groups) for v in groups[k])
    source = work / "operations.rv"
    source.write_text("""
use std collections as c;

fn main() {
    let mut stack = c.Stack(list<int>());
    let mut groups = c.multimap(list<(int,int)>());
    for (op, k, v) in OPS {
        if op == 0 { stack = c.stack_push(stack, v); }
        if op == 1 {
            if let some((item, rest)) = c.stack_pop(stack) {
                print(int_text(item));
                stack = rest;
            }
        }
        if op == 2 { groups = c.multi_add(groups, k, v); }
        if op == 3 { groups = c.multi_remove(groups, k, v); }
        if op == 4 {
            let (items, remainder) = c.multi_take(groups, k);
            for item in items { print(int_text(item)); }
            groups = remainder;
        }
        if op == 5 { groups = c.multi_extend(groups, k, [v, v]); }
    }
    for item in stack.items { print(int_text(item)); }
    for (key, item) in c.multi_entries(groups) { print(f"{key}={item}"); }
}
""".replace("OPS", str(operations)), encoding="utf-8")
    assert run(work, source).splitlines() == expected


with tempfile.TemporaryDirectory(prefix="RustV ordered ") as tmp:
    work = Path(tmp)
    program(work, ROOT / "tests/ordered_collections.rv", "stack and multimap ok\n")
    exercise(work)
    run_reference(STAGES[-1], work, "collections", {
        "Save and restore a stack": "sent after approved\nreview, corrected\ndraft\n",
        "Keep several values per key": "art, science\nInk, Blue, Ink, Rose\n6 entries\n6 pairs\n",
        "Edit and reverse groups": "B, A\nright\nleft, left, right\n",
    })
print("Stacks and multimaps passed with 400 generated operations and reference examples")
