# SPDX-License-Identifier: GPL-3.0-only
"""Compare collections with Python's deque, ordered keys and stable ordering."""
from collections import deque
from pathlib import Path
import random
import subprocess
import tempfile

from module_examples import ROOT, STAGES, examples, program, run


def reference(work):
    rng = random.Random(19)
    ops = [rng.randrange(4) for _ in range(512)]
    ranks = [rng.randrange(35) for _ in range(384)]
    lines = []
    waiting = deque()
    for i, action in enumerate(ops):
        if action == 0:
            waiting.appendleft(i)
        elif action == 1:
            waiting.append(i)
        elif waiting:
            lines.append(waiting.popleft() if action == 2 else waiting.pop())
    lines.extend(waiting)
    lines.extend(sorted(range(len(ranks)), key=lambda i: -ranks[i]))
    source = work / "reference.rv"
    source.write_text("""use std collections as queue;
fn main() {
    let mut items = queue.deque(list<int>());
    for i, op in OPS {
        if op == 0 { items = queue.push_front(items, i); }
        else if op == 1 { items = queue.push_back(items, i); }
        else {
            let picked = if op == 2 { queue.pop_front(items) } else { queue.pop_back(items) };
            if let some(item) = picked {
                print(int_text(item.value));
                items = item.rest;
            }
        }
    }
    for value in queue.values(items) { print(int_text(value)); }
    let mut jobs: queue.PriorityQueue<int> = queue.priority_queue();
    for i, rank in RANKS { jobs = queue.enqueue(jobs, rank, i); }
    while let some(job) = queue.dequeue(jobs) {
        print(int_text(job.value));
        jobs = job.rest;
    }
}
""".replace("OPS", str(ops)).replace("RANKS", str(ranks)))
    return source, "".join(f"{line}\n" for line in lines)


def ordered_maps(work):
    rng = random.Random(71)
    left = {rng.randrange(140): rng.randrange(20) for _ in range(180)}
    right = {rng.randrange(140): rng.randrange(20) for _ in range(130)}
    merged = dict(left)
    for key, value in right.items():
        merged[key] = merged.get(key, 0) * 100 + value
    changes = [(key, left.get(key, 999), right.get(key, 999)) for key in sorted(left.keys() | right.keys())
               if left.get(key) != right.get(key)]
    expected = "".join(f"{key}={n}\n" for key, n in sorted(merged.items()))
    expected += "".join(f"{key}:{old}/{new}\n" for key, old, new in changes)
    expected += "".join(f"{v}<-{key}\n" for key, v in sorted(left.items(), key=lambda item: (item[1], item[0])))
    def literal(table):
        return "map[" + ", ".join(f"{key} => {n}" for key, n in table.items()) + "]"
    source = work / "tables.rv"
    source.write_text("""use std collections as c;
fn main() {
    let a = LEFT;
    let b = RIGHT;
    let joined = c.merge_with(a, b, |_, x, y| x * 100 + y);
    for key, n in joined { print(f"{key}={n}"); }
    for (key, old, next) in c.changes(a, b) {
        print(f"{key}:{option_unwrap_or(old, 999)}/{option_unwrap_or(next, 999)}");
    }
    for v, keys in c.keys_by_value(a) {
        for key in keys { print(f"{v}<-{key}"); }
    }
}
""".replace("LEFT", literal(left)).replace("RIGHT", literal(right)), encoding="utf-8")
    assert run(work, source) == expected


with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    program(work, ROOT / "tests/collections.rv", "Em, Ari, Mai, Teo\n")
    program(work, ROOT / "tests/pair_operations.rv",
            "seq.zip_exact needs equal lengths, got 3 and 2\n10 3\nduplicate key at entry 2\nb 2\n")
    program(work, ROOT / "tests/map_operations.rv", "read a\nread b\ncombine a\ncombine b\nmerge a\n3 changes\n")
    ordered_maps(work)
    for stage in STAGES:
        assert run(work, ROOT / "tests/sequence_tools.rv", stage) == "Sequences passed\n"
    source, expected = reference(work)
    assert run(work, source) == expected
    for call, hint in [
        ("map_vlaues(map[2 => 4], |_, x| x)", "did you mean `map_values`?"),
        ("map_values(map[2 => 4], |x| x)", "inline callback must take 2 arguments"),
        ("merge_with(map[1 => 2], map[2 => 3], |x, y| x)", "inline callback must take 3 arguments"),
        ("keys_by_value(map[1 => 2.0])", "totally ordered type"),
    ]:
        source = work / "invalid.rv"
        source.write_text("use std collections; fn main() { collections." + call + "; }", encoding="utf-8")
        failure = subprocess.run([STAGES[1] if len(STAGES) > 1 else STAGES[0], "check", source],
                                 text=True, capture_output=True, timeout=45)
        assert failure.returncode and hint in failure.stderr, (call, failure.stderr)
    count = examples(work, "collections", 8)
print(f"List pairs, ordered map operations, deque copies, 512 mixed operations, 384 stable jobs and {count} examples passed")
