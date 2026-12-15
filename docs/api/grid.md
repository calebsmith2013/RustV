# Work with a rectangular grid

Import `std grid` for a game board, a table of readings or a picture made of
tiles. A `grid.Grid<T>` stores one list, going left to right across each
row. The top left is `(0, 0)`. The first coordinate is the column, the
second is the row.

Try the [tile painter](../lantern-sketch.md#paint-connected-tiles) for a
small interactive board. [Jelly Jam](../index.html#play/jelly) combines
flood fill with undo, sound and three puzzles. To turn a grid of numbers
into a sprite, [recolor a butterfly](lantern.md#recolor-a-butterfly).

## Give each seat a name

Click **Run** to see the seating plan. Try adding a seat to only the
second row. The constructor will tell you which row has the wrong width.

```rustv playground
use std grid;

fn main() -> result<unit> {
    let seats = grid.from_rows([["Jo", "Li", "Mo"], ["Ada", "Eve", "Ted"]])?;
    if let some(back) = grid.row(seats, 1) {
        print(text_join(back, ", "));
    }
    if let some(aisle) = grid.column(seats, 0) {
        print(text_join(aisle, " and "));
    }
    print("Rows");
    for row in grid.rows(seats)? { print(text_join(row, " ")); }
    print("Columns");
    for pair in grid.columns(seats)? { print(text_join(pair, " / ")); }
    if let some(next) = grid.with_cell(seats, 1, 0, "Sam") {
        print(option_unwrap_or(grid.get(next, 1, 0), "missing"));
        print(seats.cells[1]);
    }
    ok(())
}
```

```text
Ada, Eve, Ted
Jo and Ada
Rows
Jo Li Mo
Ada Eve Ted
Columns
Jo / Ada
Li / Eve
Mo / Ted
Sam
Li
```

### `grid.from_rows`

Build a rectangle from a list of equally long rows. Reject an empty list, an empty row or a change in width. The error uses the zero-based row number.

### `grid.row`

Read a row from left to right. Return `none()` for a missing row or an invalid grid.

### `grid.column`

Read a column from top to bottom. Return `none()` for a missing column or an invalid grid.

### `grid.rows`

Return all rows from top to bottom, each in left-to-right order.
Passing the result to `grid.from_rows` restores the grid. An invalid
grid returns an error. See how to [print a pattern](#print-a-border-with-one-stamp).

### `grid.columns`

Return all columns from left to right, each in top-to-bottom order.
The first group in the seating plan is `["Jo", "Ada"]`. An invalid
grid returns an error.

### `grid.get`

Read a value by column and row. Return `none()` outside the grid or if its shape is invalid. A grid of optional values gives two levels of absence. For example, `some(none())` means an existing seat is empty.

### `grid.with_cell`

Return a grid with one replacement, or `none()` if that position is invalid. An earlier copy retains its cells. Use `grid.with_cells` to change a whole selection together.

## Find and light the lamps

Find the first lamp on a dark street, then light every lamp in one edit.
Change one `"o"` to `"."` and watch which lamp comes first.

```rustv playground
use std grid;

fn main() -> result<unit> {
    let street = grid.from_rows([[".", "o", "."], ["o", ".", "o"]])?;
    if let some(p) = grid.find(street, |item| item == "o") {
        print(f"First lamp at {p.x},{p.y}");
    }
    let lamps = grid.positions(street, |item| item == "o");
    let some(lit) = grid.with_cells(street, lamps, "*") else { return err("Missing lamp"); };
    for y in 0..lit.height {
        if let some(row) = grid.row(lit, y) { print(text_join(row, "")); }
    }
    ok(())
}
```

```text
First lamp at 1,0
.*.
*.*
```

### `grid.find`

Stop at the first value for which the callback returns true. Read rows from top to bottom, left to right within a row. Return `none()` for no match or an invalid board.

### `grid.positions`

Return the coordinates of every matching value in row order. An invalid grid gives an empty list without calling the predicate.

### `grid.with_cells`

Replace each listed cell with one value. Repeated positions are fine. An empty selection keeps the original board. An invalid board or any missing position gives `none()`.

## Move between coordinates and list indices

A tiny map has two rows of three tiles. Print the position of each lit
tile. The [filtered loop](../language.md#select-items-with-for-let) keeps
each tile's original index.

```rustv playground
use std grid as g;

fn main() -> result<unit> {
    let map = g.from_cells(3, [0, 1, 0, 0, 0, 1])?;
    for let i, 1 in map.cells {
        let some(p) = g.cell(map, i) else { continue; };
        print(f"Tile {i} at {p.x},{p.y}");
    }
    let corner = g.Cell(2, 1);
    if let some(i) = g.index(map, corner.x, corner.y) {
        print(f"Corner {i}");
    }
    let broken = g.Grid(3, 3, map.cells);
    if !g.valid(broken) { print("Missing a row"); }
    ok(())
}
```

```text
Tile 1 at 1,0
Tile 5 at 2,1
Corner 5
Missing a row
```

### `grid.from_cells`

Use an existing flat list and derive its height. The width must be positive and the list must contain at least one complete row with no leftover cells.

### `grid.Cell`

Create a pair of column and row coordinates. The pair has no board attached. Pass its `x` and `y` to `grid.index` or `grid.get` to check bounds. Cells work as [graph nodes](graph.md) and set elements. They sort by `x` first, then `y`. To follow the grid’s row order instead, sort by the cell index.

### `grid.index`

Return `some(y * width + x)` when both coordinates are in bounds on a valid grid. Otherwise return `none()`. An extra column never spills into the next row.

### `grid.cell`

Return the coordinates of a flat list index. Return `none()` if the index or the grid is invalid.

### `grid.Grid`

Construct a record directly from width, height and cells. This leaves the dimensions unchecked. Prefer `from_cells` or `from_rows` when reading someone else's data.

### `grid.valid`

Check for positive dimensions and exactly one value per cell. The check takes constant time and handles dimensions whose product would overflow.

## Count neighboring tiles

Place a piece in the upper left corner and compare the moves of a rook and a king
when each can move just one square. Change the position to `(1, 1)` to
try the center.

```rustv playground
use std grid;

fn main() -> result<unit> {
    let board = grid.filled(3, 3, "empty")?;
    let edges = grid.neighbors4(board, 0, 0);
    let around = grid.neighbors8(board, 0, 0);
    print(f"Rook {list_len(edges)}, king {list_len(around)}");
    for p in around { print(f"{p.x},{p.y}"); }
    ok(())
}
```

```text
Rook 2, king 3
1,0
0,1
1,1
```

### `grid.filled`

Start with the same value in every cell. The dimensions and allocation checks are the same as for `grid.generate`. Values follow the usual [copy rules](../principles.md#preserve-ordinary-values), including shared handles.

### `grid.neighbors4`

Return valid edge neighbors in right, left, down, up order. This is the tie order of [Lantern routes](lantern.md#route-around-a-blocked-cell). Return an empty list when the starting position is invalid.

### `grid.neighbors8`

Start with the edge neighbors. Append valid diagonals in top-left, top-right, bottom-left, bottom-right order. There is no wrapping at the edges.

## Update a whole board at once

Start with three cells in a row. A new cell grows beside exactly three
living neighbors. A living cell survives with two or three. Count first,
then use the same counts for every update. The row turns into a column.
Run the same two operations on `next` to turn it back.

```rustv playground
use std grid;

fn grow(int cell, int neighbors) -> int {
    if neighbors == 3 || (cell == 1 && neighbors == 2) { 1 } else { 0 }
}

fn main() -> result<unit> {
    let row = grid.from_rows([[0, 0, 0], [1, 1, 1], [0, 0, 0]])?;
    let counts = grid.neighbor_counts(row, 1)?;
    let next = grid.zip_with(row, counts, grow)?;
    for y in 0..next.height {
        if let some([a, b, c]) = grid.row(next, y) { print(f"{a} {b} {c}"); }
    }
    ok(())
}
```

```text
0 1 0
0 1 0
0 1 0
```

### `grid.neighbor_counts`

Return a grid of integers with the original dimensions. Each count is
the number of surrounding cells equal to the supplied value. Include
diagonals, skip the center and stop at the edges. A one-cell board
gives a count of zero. An invalid board returns an error.

### `grid.zip_with`

Combine corresponding cells in row order. Both grids must be valid and
have matching widths and heights. If either check fails, the function
returns an error before calling `combine`. The two inputs and the result
can each have a different cell type.

## Draw a continuous path

A quick drag can skip several tiles between frames. Join the last position
to the new one, then paint all the cells together. Swap the two endpoints
and run it again. The same tiles light up in either direction.

```rustv playground
use std grid;

fn main() -> result<unit> {
    let paper = grid.filled(7, 4, ".")?;
    let path = grid.line(paper, grid.Cell(0, 3), grid.Cell(6, 0));
    let some(ink) = grid.with_cells(paper, path, "*") else { return err("Bad path"); };
    for y in 0..ink.height {
        if let some(row) = grid.row(ink, y) { print(text_join(row, "")); }
    }
    ok(())
}
```

```text
.....**
...**..
.**....
*......
```

### `grid.line`

Return the cells along a straight line, in order, including both endpoints.
Each step moves one cell horizontally, vertically or diagonally. Equal
endpoints give one cell. An invalid grid or either endpoint outside the
grid gives an empty list. See how [Tiny Terrarium](../index.html#play/terrarium)
uses the line to draw a whole row with a single stroke.

## Find a path around walls

A straight line would run into the hedge. Mark the shortest walk from
the top left to the top right with stars. Try opening a gap by replacing
the first `"#"` with `"."`.

```rustv playground
use std grid;

fn main() -> result<unit> {
    let park = grid.from_rows([
        [".", "#", ".", "."],
        [".", ".", ".", "#"],
    ])?;
    let gate = grid.Cell(3, 0);
    let start = grid.Cell(0, 0);
    let some(routes) = grid.routes_for(park, gate, |tile| tile == "#") else {
        return err("The gate is blocked");
    };
    if let some(n) = grid.distance(routes, start) { print(f"{n} steps"); }
    if let some(first) = grid.next_step(routes, start) { print(f"{first.x},{first.y}"); }
    let some(walk) = grid.path(routes, start) else { return err("No path"); };
    let some(marked) = grid.with_cells(park, walk, "*") else { return err("Outside"); };
    for y in 0..marked.height {
        if let some(row) = grid.row(marked, y) { print(text_join(row, "")); }
    }
    ok(())
}
```

```text
5 steps
0,1
*#**
***#
```

### `grid.routes_for`

Supply a grid of any cell type, a destination and a test that returns
`true` for a wall. The board and coordinates are checked first. On
a valid board with an in-bounds goal, the test runs once per cell in
row order. An invalid board, missing goal or blocked goal gives `none()`.
For screen coordinates, see [Lantern tile paths](lantern.md#trace-a-walk-on-a-board).

### `grid.distance`

Look up the fewest moves to the goal, counting each horizontal or
vertical step as one. The goal has distance zero. A wall, an unreachable
cell or a point outside the grid gives `none()`.

### `grid.next_step`

Return the next cell of a shortest walk, or the goal itself if already
there. Ties favor east, west, south, then north. If a wall appears under
a walker it can still step off onto a reachable neighbor. With no way
out or an invalid start, return `none()`.

### `grid.path`

Collect the walk in order, including both endpoints. A walk from the
goal has one cell. Return `none()` if no step can reach the goal or
the start lies outside the grid.

## Share a destination

A search from the destination gives the distances for every walker. A
wall down the middle of this map leaves only the right side connected
to the exit.

```rustv playground
use std grid;

fn main() -> result<unit> {
    let walls = grid.from_rows([[false, true, false], [false, true, false]])?;
    let some(field) = grid.routes_to(walls, grid.Cell(2, 0)) else { return err("Exit"); };
    let saved = grid.Routes(field.goal, field.distances);
    for x in 0..3 {
        if let some(n) = grid.distance(saved, grid.Cell(x, 1)) {
            print(f"Column {x} has distance {n}");
        } else {
            print(f"Column {x} is closed");
        }
    }
    ok(())
}
```

```text
Column 0 is closed
Column 1 is closed
Column 2 has distance 1
```

### `grid.routes_to`

Search a boolean grid with `true` for each wall. The same validation
and movement rules apply as for `grid.routes_for`. Reuse the result
until the walls or goal change.

### `grid.Routes`

Keep a goal and its grid of distances together. The constructor accepts
the supplied values directly. A search puts zero at the goal and `~0`
where there is no route. Use `grid.distance` to handle these cells with
an option.

## Paint a connected island

A paint bucket changes just the matching cells that can be reached by
crossing an edge. The island at the bottom right touches the others only
at a corner. Change the middle dot in the last row to `"o"` to join it.

```rustv playground
use std grid;

fn main() -> result<unit> {
    let coast = grid.from_rows([["o", "o", "."], [".", "o", "."], [".", ".", "o"]])?;
    let land = grid.region(coast, 0, 0);
    print(f"Island size {list_len(land)}");
    let some(painted) = grid.flood_fill(coast, 0, 0, "*") else {
        return err("Pick a cell on the map");
    };
    for y in 0..painted.height {
        if let some(line) = grid.row(painted, y) { print(text_join(line, "")); }
    }
    ok(())
}
```

```text
Island size 3
**.
.*.
..o
```

### `grid.region`

Collect cells equal to the starting value and connected through edges. Visit the starting cell first, then each successive distance in breadth-first order using `neighbors4`. Each cell appears once. An invalid start gives an empty list. The cell type must support equality.

### `grid.flood_fill`

Replace the entire region with one value. Return `none()` for an invalid start. Choosing the original value succeeds and leaves the grid unchanged. Keep the original in [a history](history.md) for undo.

## Count islands of each color

The two coral islands touch only at the corners. They stay separate.
Change the bottom middle tile to `"coral"` and run again.

```rustv playground
use std grid;

fn main() -> result<unit> {
    let reef = grid.from_rows([
        ["coral", "coral", "sea"],
        ["sea", "coral", "sea"],
        ["coral", "sea", "sea"]
    ])?;
    for group in grid.regions(reef) {
        let p = group[0];
        if let some(kind) = grid.get(reef, p.x, p.y) {
            print(f"{kind} covers {list_len(group)}");
        }
    }
    ok(())
}
```

```text
coral covers 3
sea covers 4
sea covers 1
coral covers 1
```

### `grid.regions`

Split a board into nonempty groups of equal cells joined along edges. Groups appear in order of their first cell, scanning across each row. Within each group the order matches `grid.region` at that first cell. Every cell belongs to exactly one group. An invalid board gives an empty list.

## Copy a rectangular patch

Copy a pattern two columns to the right. The source and destination
can overlap because `crop` takes a snapshot.

```rustv playground
use std grid;

fn main() -> result<unit> {
    let cloth = grid.from_rows([["A", "B", "A", ".", "."], ["B", "A", "B", ".", "."]])?;
    let some(patch) = grid.crop(cloth, 0, 0, 3, 2) else { return err("Bad selection"); };
    let some(next) = grid.paste(cloth, 2, 0, patch) else { return err("Patch does not fit"); };
    for y in 0..next.height {
        if let some(row) = grid.row(next, y) { print(text_join(row, "")); }
    }
    ok(())
}
```

```text
ABABA
BABAB
```

### `grid.crop`

Copy a rectangle starting at column `x`, row `y`. The width and height count cells. Return `none()` for an empty rectangle, a missing edge or an invalid grid.

### `grid.paste`

Place a patch with its top left at `(x, y)`. Return a new grid only when both grids are valid and the whole patch fits. The original values stay available for another paste or for [undo](history.md).

## Print a border with one stamp

Draw half a border in a little square of fabric. Cut away the extra
space and flip a copy to make the second half. The last column of the
second stamp falls off the fabric. Try moving it one space to the left.

```rustv playground
use std grid;

fn main() -> result<unit> {
    let lines = [".....", ".##..", "..#..", "..##.", "....."];
    let drawing = grid.from_rows([for line in lines { [for ch in line { ch }] }])?;
    let some(stamp) = grid.trim(drawing, |ch| ch == "#") else { return err("Empty stamp"); };
    let mirror = grid.flipped(stamp, true, false)?;
    let cloth = grid.filled(7, 3, "-")?;
    let left = grid.overlay(cloth, 1i64, 0i64, stamp, |ch| ch != ".")?;
    let both = grid.overlay(left, 5i64, 0i64, mirror, |ch| ch != ".")?;
    for row in grid.rows(both)? { print(text_join(row, "")); }
    ok(())
}
```

```text
-##---#
--#---#
--##-##
```

The two [list comprehensions](../language.md#collect-a-loop-into-a-list)
turn each line into a row of characters. Change `5i64` to `-1i64`
to hang the mirrored stamp over the left edge. Replace the last callback
with `|_| true` to copy the dots as well.

### `grid.trim`

Keep the smallest rectangle containing all cells that pass the test.
Gaps inside the rectangle remain. The test sees every cell once in row
order. Return `none()` for an invalid grid or when no cell passes.

### `grid.flipped`

Set `horizontal` to exchange left and right, or `vertical` to exchange
top and bottom. Both together give a half turn. The dimensions stay the
same. An invalid grid returns an error.

### `grid.overlay`

Place the top left of a patch at signed coordinates `x` and `y`.
A negative offset starts outside the board. The test runs once per
visible patch cell, from left to right and top to bottom. A true result
copies that cell. A false result leaves the board visible through it.
A patch entirely off the board leaves the board unchanged. An invalid
board or patch returns an error. For a patch that must fit in full,
use [`grid.paste`](#copy-a-rectangular-patch).

## Turn a tiny picture

Make an L, turn it a quarter turn clockwise and exchange its rows and
columns. Try changing `1` to `3` in the call to `rotated` for a turn in
the opposite direction.

```rustv playground
use std grid;

fn show(grid.Grid<text> picture) {
    for y in 0..picture.height {
        if let some(line) = grid.row(picture, y) { print(text_join(line, "")); }
    }
}

fn main() -> result<unit> {
    let shape = grid.generate(3, 2, |x, y| x == 0 || y == 1)?;
    let picture = grid.map_indexed(shape, |x, y, on| {
        if on { "#" } else { "." }
    })?;
    show(picture);
    print("Turn");
    show(grid.rotated(picture, 1)?);
    print("Transpose");
    show(grid.transpose(picture)?);
    ok(())
}
```

```text
#..
###
Turn
##
#.
#.
Transpose
##
.#
.#
```

### `grid.generate`

Call `make(x, y)` once per cell in row order, with `x` changing fastest. Both dimensions must be positive. Overflow or an unallocatable list returns an error before the first callback. The playground also has [resource limits](../playground.md#understand-the-browser-target).

### `grid.map_indexed`

Call `change(x, y, value)` in row order to build a grid of the same dimensions. The result may use another cell type. An invalid grid gives an error before any callback runs.

### `grid.rotated`

Turn the contents clockwise by a whole number of quarter turns. Only the remainder after division by four matters. Odd turns exchange width and height. An invalid grid gives an error.

### `grid.transpose`

Exchange the axes of a valid grid. The value at `(x, y)` moves to `(y, x)`. Return an error if the dimensions disagree with the cells.
