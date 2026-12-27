# graph

Search and order graphs. Import with `use std graph;`.

[API guide](../../docs/api/graph.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Connect and edit nodes | `graph.directed`, `graph.undirected`, `graph.add_node` |
| Reuse a shortest path search | `graph.routes`, `graph.distance`, `graph.path` |
| Order dependencies and find cycles | `graph.topological`, `graph.components`, `graph.strong_components` |
| Work with adjacency maps | `graph.Graph`, `graph.Routes` |
| Count connections | `graph.node_count`, `graph.edge_count`, `graph.in_degrees` |
| Compare two networks | `graph.induced`, `graph.union`, `graph.intersection` |
| Find the nearest starting point | `graph.layers`, `graph.within`, `graph.distances_from` |
| Schedule dependencies | `graph.is_acyclic`, `graph.topological_layers`, `graph.longest_path` |
| Explain circular dependencies | `graph.cycle`, `graph.condensation`, `graph.bipartition` |

## Source files

[`graph.rv`](graph.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.graph`](../../tests/contracts/stdlib/graph.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.graph --stage 2
```
