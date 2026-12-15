# SPDX-License-Identifier: GPL-3.0-only
"""Check graphs against all simple paths, cycles and colorings on three vertices."""
from itertools import groupby, pairwise, permutations, product
from pathlib import Path
from tempfile import TemporaryDirectory

from library_reference import run_reference
from module_examples import ROOT, STAGES, program, run

NODES = range(3)


def digits(seq):
    return "".join(map(str, seq))


def pairs(seq):
    return ",".join(map(digits, sorted(seq)))


def check(mask, row):
    edges = {divmod(i, 3) for i in range(9) if mask >> i & 1}
    paths = [p for size in range(1, 4) for p in permutations(NODES, size)
             if set(pairwise(p)) <= edges]
    cycles = [digits(p + (p[0],)) for p in paths if (p[-1], p[0]) in edges]
    reach = {(p[0], p[-1]) for p in paths}
    closure = {(i, j) for i, k in reach for j in NODES if (k, j) in edges}
    incoming = [sum(b == i for a, b in edges) for i in NODES]
    outgoing = [sum(a == i for a, b in edges) for i in NODES]
    expected = ["3", str(len(edges)), digits(i for i in NODES if not incoming[i]),
                digits(i for i in NODES if not outgoing[i]),
                digits(i for i in NODES if not (incoming[i] or outgoing[i])),
                digits(incoming), digits(outgoing), pairs(closure),
                pairs((a, b) for a, b in edges if a != 1 and b != 1)]
    witness = row.split("|")[len(expected)]
    if cycles:
        assert witness in cycles, (mask, witness, cycles)
        expected.extend([witness, "-", "-", "-"])
    else:
        # The last prerequisite finishes one round before a vertex starts.
        depth = {i: max(len(p) for p in paths if p[-1] == i) for i in NODES}
        groups = groupby(sorted(NODES, key=depth.get), key=depth.get)
        longest = min(paths, key=lambda p: (-len(p), p))
        indirect = {(p[0], p[-1]) for p in paths if len(p) > 2}
        expected.extend(["-", ",".join(digits(g) for _, g in groups), digits(longest), pairs(edges - indirect)])
    colors = next((c for c in product(range(2), repeat=3) if all(c[a] != c[b] for a, b in edges)), None)
    expected.append(",".join(digits(i for i in NODES if colors[i] == c) for c in (0, 1)) if colors else "-")
    owner = {i: digits(j for j in NODES if (i, j) in reach and (j, i) in reach) for i in NODES}
    contracted = {f"{owner[a]}-{owner[b]}" for a, b in edges if owner[a] != owner[b]}
    expected.extend([",".join(sorted(set(owner.values()))), ",".join(sorted(contracted))])
    for start in NODES:
        # The first shortest path to a vertex determines its position in BFS.
        ordered = sorted((p for p in paths if p[0] == start), key=lambda p: (len(p), p))
        shortest = {}
        for p in ordered:
            shortest.setdefault(p[-1], len(p) - 1)
        expected.append(digits(i for i in NODES if (i, start) in edges))
        expected.append(",".join(digits(g) for _, g in groupby(shortest, key=shortest.get)))
        expected.append(digits(i for i, distance in shortest.items() if distance <= 1))
        for target in NODES:
            nearest = min((len(p) - 1 for p in paths if p[0] in (start, 1) and p[-1] == target), default=9)
            expected.extend([str(nearest), "y" if target in shortest else "n"])
    for i, (got, want) in enumerate(zip(row.split("|"), expected, strict=True)):
        assert got == want, (mask, edges, i, got, want)


with TemporaryDirectory(prefix="RustV graph analysis ") as tmp:
    work = Path(tmp)
    program(work, ROOT / "tests/graph_analysis.rv", "graph analysis ok\n")
    rows = run(work, ROOT / "tests/graph_analysis_matrix.rv").splitlines()
    assert len(rows) == 512
    for mask, row in enumerate(rows):
        check(mask, row)
    run_reference(STAGES[-1], work, "graph", {
        "Count connections": "4 steps, 2 edges\ntest needs 1, build feeds 2\nbuild\nbuild docs\ndocs lint test\ndocs\n",
        "Compare two networks": "4 stops, 4 links\n3 shared stops with 1 link in common\na to c\n",
        "Find the nearest starting point": "0 b\n1 a, c\n2 d\nb a c\nnearest 1\n",
        "Schedule dependencies": "fetch lint\nparse\nsave\nfetch then parse then save\n3 required edges, 4 reachable pairs\n",
        "Explain circular dependencies": "a to b to a\na + b\nc\na c / b\n",
    })
print("Graph analysis passed 512 path and coloring comparisons, a 4,097-node chain and five reference programs")
