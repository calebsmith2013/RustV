# SPDX-License-Identifier: GPL-3.0-only
"""Compare all 512 three-node graphs against independent reference traversals."""
from collections import deque
from itertools import permutations
from pathlib import Path
import tempfile

from module_examples import ROOT, STAGES, program, run
from library_reference import run_reference

NODES = range(3)


def digits(items):
    return "".join(map(str, items))


def groups(edges, strong):
    # Boolean transitive closure, independent of the library's two DFS passes.
    reach = edges | {(i, i) for i in NODES}
    if not strong:
        reach |= {(j, i) for i, j in edges}
    for k in NODES:
        reach |= {(i, j) for i in NODES for j in NODES if (i, k) in reach and (k, j) in reach}
    partition = {digits(j for j in NODES if (i, j) in reach and (j, i) in reach) for i in NODES}
    return ",".join(sorted(partition))


def reference(mask):
    edges = {divmod(i, 3) for i in range(9) if mask >> i & 1}
    order = next((digits(p) for p in permutations(NODES)
                  if all(p.index(i) < p.index(j) for i, j in edges)), "-")
    fields = [groups(edges, False), groups(edges, True), order]
    for start in NODES:
        paths = {}
        queue = deque([(start,)])
        while queue:
            path = queue.popleft()
            i = path[-1]
            if i in paths:
                continue
            paths[i] = digits(path)
            queue.extend((*path, j) for j in NODES if (i, j) in edges)
        visited = []

        def visit(i):
            if i not in visited:
                visited.append(i)
                for j in NODES:
                    if (i, j) in edges:
                        visit(j)

        visit(start)
        fields.extend([digits(paths), digits(visited), *(paths.get(j, "-") for j in NODES)])
    return "|".join(fields)


with tempfile.TemporaryDirectory(prefix="RustV graph ") as tmp:
    work = Path(tmp)
    program(work, ROOT / "tests/graph.rv", "graph ok\n")
    rows = run(work, ROOT / "tests/graph_matrix.rv").splitlines()
    assert len(rows) == 512
    for mask, row in enumerate(rows):
        expected = reference(mask)
        assert row == expected, (mask, row, expected)
    run_reference(STAGES[-1], work, "graph", {
        "Connect and edit nodes": "4 nodes and 3 edges\n",
        "Reuse a shortest path search": "A B D\n2 steps\n",
        "Order dependencies and find cycles": "fetch parse save\ncycle\n",
        "Work with adjacency maps": "7 8\n",
    })
print("Graph examples, snapshots, 512 exhaustive networks and a 2,049-node chain passed")
