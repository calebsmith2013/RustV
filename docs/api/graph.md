# Search and order graphs

Use `std graph` for dependency lists, transport links and other unweighted networks. Keys can be any [totally ordered type](../language.md#ordered-records-and-enums), including your own records and enums. For example, `graph.directed([(grid.Cell(0, 0), grid.Cell(1, 0))])` connects two [grid cells](grid.md). Each edit returns a new graph. A saved graph or search keeps its earlier state. For rectangular boards with walls, see [grid routes](grid.md#find-a-path-around-walls).

## Connect and edit nodes

Build a graph from pairs of keys. A directed edge goes from the first key to the second. Repeated edges collapse into one. A key without edges still counts as a node.

```rustv
use std graph as g;

fn main() -> result<unit> {
    let routes = g.directed([("A", "B"), ("B", "C"), ("A", "B")]);
    let stops = g.add_node(routes, "D");
    let full = g.connect(stops, "C", "D");
    let paused = g.disconnect(full, "C", "D");
    let smaller = g.remove_node(full, "C");
    if !g.has_node(paused, "D") || g.has_edge(paused, "C", "D") {
        return err("pause");
    }
    if g.has_node(smaller, "C") || g.neighbors(full, "A") != ["B"] {
        return err("edit");
    }
    let inbound = g.transpose(full);
    if !g.has_edge(inbound, "D", "C") { return err("reverse"); }
    let road = g.undirected([("A", "B")]);
    if !g.has_edge(road, "B", "A") { return err("road"); }
    print(f"{list_len(g.nodes(full))} nodes and {list_len(g.edges(full))} edges");
    ok(())
}
```

### `graph.directed`

Build a graph from a list of source and target pairs. Include both endpoints and keep self-loops.

### `graph.undirected`

Connect each pair in both directions. Later edits change one direction at a time.

### `graph.add_node`

Add an isolated node. Adding an existing node preserves its edges.

### `graph.connect`

Add the directed edge, creating either endpoint if needed.

### `graph.disconnect`

Remove a directed edge while keeping its endpoints. Removing an absent edge leaves the graph unchanged.

### `graph.remove_node`

Delete the node and all edges that enter or leave it.

### `graph.has_node`

Test for a node, including a destination without outgoing edges.

### `graph.has_edge`

Test for the exact directed pair. A missing endpoint gives `false`.

### `graph.nodes`

List each distinct node once in ascending key order.

### `graph.edges`

List directed pairs ordered by source, then target. A two-way connection between different nodes contributes two pairs.

### `graph.neighbors`

List outgoing neighbors in key order. Unknown nodes and nodes without outgoing edges both give an empty list.

### `graph.transpose`

Reverse all edges and keep every node, including isolated ones.

## Reuse a shortest path search

When several trips share a starting point, run one breadth-first search and ask it for each destination. Each edge costs one step. For tied paths the search visits smaller neighboring keys first.

```rustv
use std graph as g;

fn main() -> result<unit> {
    let network = g.directed([("A", "C"), ("C", "D"), ("A", "B"), ("B", "D")]);
    let search = g.routes(network, "A");
    let some(trip) = g.path(search, "D") else { return err("unreachable"); };
    let some(steps) = g.distance(search, "D") else { return err("distance"); };
    if g.shortest_path(network, "D", "A") != none() { return err("direction"); }
    if g.depth_first(network, "A") != ["A", "B", "D", "C"] { return err("walk"); }
    print(text_join(trip, " "));
    print(f"{steps} steps");
    ok(())
}
```

### `graph.routes`

Search outward from a node. The result holds the breadth-first order, predecessor map and distance map. A missing start produces an empty search.

### `graph.distance`

Look up the minimum number of edges. The start has distance zero. An unreachable destination gives `none()`.

### `graph.path`

Reconstruct a shortest path, including both endpoints, from a saved search. Return `none()` if there is no route.

### `graph.shortest_path`

Find one path without keeping the search. A trip from an existing node to itself contains that node alone.

### `graph.depth_first`

Visit each reachable node once, following smaller outgoing keys first. The traversal uses an explicit stack and returns an empty list for a missing start.

## Order dependencies and find cycles

Draw each edge from a prerequisite to the step that needs it. A cycle prevents a complete order. Strongly connected components locate groups whose members can all reach one another.

```rustv
use std graph as g;

fn main() -> result<unit> {
    let steps = g.directed([("fetch", "parse"), ("parse", "save")]);
    print(text_join(g.topological(steps)?, " "));
    let looped = g.connect(steps, "save", "parse");
    if g.components(looped) != [["fetch", "parse", "save"]] { return err("group"); }
    if g.strong_components(looped) != [["fetch"], ["parse", "save"]] {
        return err("cycle members");
    }
    if is_err(g.topological(looped)) { print("cycle"); }
    ok(())
}
```

### `graph.topological`

Choose the smallest available key with no remaining predecessors at each step. Return `err("graph contains a directed cycle")` for any cycle, including a self-loop.

### `graph.components`

Group nodes connected in either direction. Sort members within each group and order groups by their smallest member. Isolated nodes form singleton groups.

### `graph.strong_components`

Group mutually reachable nodes, preserving the same sorted output convention. A singleton can have a self-loop. Check `graph.has_edge` when that distinction matters.

## Work with adjacency maps

Construct a graph from existing outgoing sets or restore a saved search. For fresh data, `graph.directed` and `graph.routes` build these indexes for you.

```rustv
use std graph as g;

fn main() -> result<unit> {
    let mut links = map<int, set<int>>();
    put(links, 7, set_from([8]));
    let network = g.Graph(links);
    let saved = g.routes(network, 7);
    let restored = g.Routes(saved.start, saved.order, saved.previous, saved.distances);
    let some(trip) = g.path(restored, 8) else { return err("route"); };
    print(text_join([for key in trip { int_text(key) }], " "));
    ok(())
}
```

### `graph.Graph`

Wrap a map from node keys to sets of outgoing neighbors. Destinations may omit their own entries. Add an empty set for each isolated node.

### `graph.Routes`

Wrap a start key, visit order, predecessor map and distance map from the same search. Keep the four values together. The constructor does not verify a manually supplied search against a graph.

## Count connections

Count prerequisites and dependents in a build. A step with no edges can start immediately and has no downstream work.

```rustv
use std graph as g;

fn main() {
    let plan = g.add_node(g.directed([("build", "test"), ("build", "lint")]), "docs");
    let inputs = g.in_degrees(plan);
    let outputs = g.out_degrees(plan);
    let reads = option_unwrap_or(map_get(inputs, "test"), 0);
    let writes = option_unwrap_or(map_get(outputs, "build"), 0);
    print(f"{g.node_count(plan)} steps, {g.edge_count(plan)} edges");
    print(f"test needs {reads}, build feeds {writes}");
    print(text_join(g.predecessors(plan, "test"), " "));
    print(text_join(g.sources(plan), " "));
    print(text_join(g.sinks(plan), " "));
    print(text_join(g.isolated(plan), " "));
}
```

```text
4 steps, 2 edges
test needs 1, build feeds 2
build
build docs
docs lint test
docs
```

### `graph.node_count`

Count distinct nodes, including isolated keys and targets absent from the adjacency map.

### `graph.edge_count`

Count directed edges. An ordinary undirected connection contributes two. A self-loop contributes one.

### `graph.in_degrees`

Map every node to the number of edges that end there, including zero counts.

### `graph.out_degrees`

Map every node to the number of edges that start there, including zero counts.

### `graph.predecessors`

List direct inputs of a key in ascending order. A missing key gives an empty list. For repeated queries, transpose the graph once and use `neighbors` on the result.

### `graph.sources`

List nodes with no incoming edges in key order.

### `graph.sinks`

List nodes with no outgoing edges in key order.

### `graph.isolated`

List nodes with neither incoming nor outgoing edges in key order.

## Compare two networks

Use a selection of nodes to restrict a graph. Combining graphs keeps isolated nodes as well as edges.

```rustv
use std graph as g;

fn main() {
    let rail = g.directed([("a", "b"), ("b", "c")]);
    let bus = g.directed([("a", "b"), ("a", "c"), ("c", "d")]);
    let both = g.union(rail, bus);
    let shared = g.intersection(rail, bus);
    let local = g.induced(both, ["a", "c", "missing"]);
    print(f"{g.node_count(both)} stops, {g.edge_count(both)} links");
    print(f"{g.node_count(shared)} shared stops with {g.edge_count(shared)} link in common");
    for (a, b) in g.edges(local) { print(f"{a} to {b}"); }
}
```

```text
4 stops, 4 links
3 shared stops with 1 link in common
a to c
```

### `graph.induced`

Keep the requested nodes that exist and every edge with both endpoints in that selection. Ignore duplicate and missing keys.

### `graph.union`

Keep all nodes and edges from either graph. Duplicate edges occur once.

### `graph.intersection`

Keep the nodes and edges common to both graphs. A shared node can have no shared edges.

## Find the nearest starting point

Reuse a single search for several distance limits. Start a new search from multiple keys to find the closest source for each destination by number of edges.

```rustv
use std graph as g;

fn main() {
    let route = g.undirected([("a", "b"), ("b", "c"), ("c", "d")]);
    let search = g.routes(route, "b");
    for depth, layer in g.layers(search) {
        print(f"{depth} " + text_join(layer, ", "));
    }
    print(text_join(g.within(search, 1), " "));
    let nearest = g.distances_from(route, ["a", "d"]);
    if g.reachable(route, "a", "c") {
        let distance = option_unwrap_or(map_get(nearest, "c"), 0);
        print(f"nearest {distance}");
    }
}
```

```text
0 b
1 a, c
2 d
b a c
nearest 1
```

### `graph.layers`

Group a search by distance, starting with its origin at zero. Preserve breadth-first discovery order in each group. An absent starting point produces no groups.

### `graph.within`

List nodes in discovery order through an inclusive distance limit. A limit of zero keeps only the origin when present.

### `graph.distances_from`

Return a map of minimum distances from any supplied starting key in one breadth-first traversal. Ignore nonexistent or repeated keys. Unreachable nodes have no entry.

### `graph.reachable`

Check whether a path exists. A node can reach itself with zero edges if it exists. For a path that must use at least one edge, check the [transitive closure](#schedule-dependencies).

## Schedule dependencies

An edge means the first task must finish before the second starts. A chain of tasks that each take one unit of time determines the minimum number of rounds when parallelism is unlimited.

```rustv
use std graph as g;

fn main() -> result<unit> {
    let plan = g.directed([("fetch", "parse"), ("parse", "save"), ("fetch", "save"), ("lint", "save")]);
    if !g.is_acyclic(plan) { return err("check dependencies"); }
    for batch in g.topological_layers(plan)? { print(text_join(batch, " ")); }
    print(text_join(g.longest_path(plan)?, " then "));
    let minimal = g.reduction(plan)?;
    let all = g.closure(minimal);
    print(f"{g.edge_count(minimal)} required edges, {g.edge_count(all)} reachable pairs");
    ok(())
}
```

```text
fetch lint
parse
save
fetch then parse then save
3 required edges, 4 reachable pairs
```

### `graph.is_acyclic`

Return true when the directed graph has no cycle. A self-loop is a cycle.

### `graph.topological_layers`

Return rounds of tasks. Each round contains every remaining node whose prerequisites finished in earlier rounds, sorted by key. Fail on a cycle. An empty graph needs zero rounds.

### `graph.longest_path`

Return a path with the most edges in a directed acyclic graph. Choose the lexicographically smallest path on ties. An empty graph gives an empty path. A cycle is an error.

### `graph.reduction`

Remove every edge already implied by a longer path while preserving all nodes and reachability. Requires a directed acyclic graph. Use the original graph to measure direct travel distances.

### `graph.closure`

Add an edge for every pair linked by one or more directed steps. Only nodes on a cycle have a self-edge in the result. The output can grow quadratically. Prefer `reachable` for a single pair.

## Explain circular dependencies

A cycle names specific edges to investigate. Condensing each group of mutually reachable nodes into one vertex gives a graph you can schedule.

```rustv
use std graph as g;

fn main() -> result<unit> {
    let plan = g.directed([("a", "b"), ("b", "a"), ("b", "c")]);
    if let some(looped) = g.cycle(plan) { print(text_join(looped, " to ")); }
    for group in g.topological(g.condensation(plan))? {
        print(text_join(group, " + "));
    }
    if let some((left, right)) = g.bipartition(plan) {
        print(text_join(left, " ") + " / " + text_join(right, " "));
    }
    ok(())
}
```

```text
a to b to a
a + b
c
a c / b
```

### `graph.cycle`

Return the first directed cycle found by depth-first search in key order. The list repeats its first node at the end. A self-loop gives two copies of the same node. Acyclic graphs return `none`.

### `graph.condensation`

Replace each strongly connected component with its sorted list of keys. Collapse duplicate links and discard links internal to a component. The result is always acyclic.

### `graph.bipartition`

Split the nodes into two sorted lists so every edge crosses between lists in either direction. Put the smallest member of each connected component in the first list. A self-loop or odd cycle makes the split impossible and returns `none`.
