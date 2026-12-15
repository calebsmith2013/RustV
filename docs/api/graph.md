# Search and order graphs

Use `std graph` for dependency lists, transport links and other unweighted networks. Keys can be any [totally ordered type](../language.md). Each edit returns a new graph. A saved graph or search keeps its earlier state. For rectangular boards with walls, see [grid routes](grid.md#find-a-path-around-walls).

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
