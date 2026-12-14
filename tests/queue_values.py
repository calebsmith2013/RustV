# SPDX-License-Identifier: GPL-3.0-only
"""Compare collections with Python's deque and stable ordering."""
from collections import deque
from pathlib import Path
import random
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


with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    program(work, ROOT / "tests/collections.rv", "Em, Ari, Mai, Teo\n")
    program(work, ROOT / "tests/pair_operations.rv",
            "seq.zip_exact needs equal lengths, got 3 and 2\n10 3\nduplicate key at entry 2\nb 2\n")
    for stage in STAGES:
        assert run(work, ROOT / "tests/sequence_tools.rv", stage) == "Sequences passed\n"
    source, expected = reference(work)
    assert run(work, source) == expected
    count = examples(work, "collections", 4)
print(f"List pairs, ordered entries, deque copies, 512 mixed operations, 384 stable jobs and {count} examples passed")
