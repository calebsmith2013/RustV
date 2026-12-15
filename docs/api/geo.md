# Move a map and find a tile

Import `use std geo;` for calculations with latitude and longitude in degrees.
A view uses a linear scale on both axes. A tile uses Web Mercator and the XYZ
convention. These functions run without a map service or a display. The
[implementation](../../core/geo.rv) is written in RustV.

## Measure a great-circle distance

Latitude comes first. Set the sphere’s radius to 6371 for approximate kilometers, or use a radius of one for a central angle in radians. This example crosses the date line by two degrees.

```rustv playground
use std geo;
use std math;

fn main() {
    let a = geo.Point(0f64, 179f64);
    let b = geo.Point(0f64, -179f64);
    if let some(km) = geo.great_circle(a, b, 6371f64) {
        print(int_text(math.saturating_int64(math.round64(km))));
    }
}
```

```text
222
```

### `geo.great_circle`

Return the shortest distance along a sphere in the same unit as the radius. Longitudes wrap. At the poles, longitude has no effect. Near opposite points the computation uses the distance to the antipode to preserve small differences. A nonfinite input, latitude outside −90 to 90, negative radius or unrepresentable distance yields `none()`.

## Keep a point under the cursor

The view covers four degrees vertically. On a frame twice as wide as it is
tall, it covers eight degrees horizontally. After zooming in, the point under
the cursor stays at the same pixel. A drag moves the map with the pointer.

```rustv playground
use std geo;

fn main() {
    let view = geo.View(geo.Point(40f64, -74f64), 4f64);
    let cursor = geo.Pixel(600f64, 300f64);
    let point = geo.unproject(view, cursor, 800, 400);
    let closer = geo.zoom_at(view, cursor, 0.5f64, 800, 400);
    if geo.project(closer, point, 800, 400) == cursor { print("anchored"); }
    let moved = geo.pan(view, geo.Pixel(100f64, 0f64), 800, 400);
    if geo.bounds(moved, 800, 400) == geo.Bounds(38f64, -79f64, 42f64, -71f64) {
        print("dragged");
    }
}
```

```text
anchored
dragged
```

Reverse the drag by changing `100f64` to `-100f64`. The program still prints `anchored`. To see `dragged` again, move the expected west and east bounds two degrees east, to `-77f64` and `-69f64`.

### `geo.Point`

Construct a point from latitude followed by longitude, both in degrees.

### `geo.Pixel`

Construct a pixel position or a drag vector. Positive x points right and
positive y points down.

### `geo.View`

Choose a geographic center and vertical span in degrees. Supply a positive
finite span. A view can cross the antimeridian without wrapping longitudes.

### `geo.Bounds`

Construct a rectangle from the south, west, north and east edges in that order.

### `geo.bounds`

Compute the visible rectangle from a view and the frame dimensions. An empty
frame returns the center for every edge.

### `geo.project`

Convert a point to a pixel position relative to the top left. Positions
outside the frame remain outside it. A degenerate view returns the origin.

### `geo.unproject`

Convert a pixel position to a geographic point. An empty frame returns
the center of the view.

### `geo.pan`

Move a map by a pixel delta. Dragging right decreases the center longitude.
An empty frame or nonfinite delta leaves the view unchanged.

### `geo.zoom_at`

Scale the vertical span by a factor while keeping the anchor pixel fixed.
The span is limited to 0.003 through 180 degrees. An empty frame, nonfinite
anchor or nonfinite factor leaves the view unchanged.

## Locate the containing tile

Tile columns increase eastward and rows increase southward. Zoom level
zero has one tile. Each subsequent level doubles both dimensions.

```rustv playground
use std geo;

fn main() {
    let some(cell) = geo.tile(geo.Point(0f64, 0f64), 2) else { return; };
    if cell == geo.Tile(2, 2, 2) { print("center tile"); }
    let some(edges) = geo.tile_bounds(cell) else { return; };
    if edges.west == 0f64 && edges.east == 90f64 { print("quarter turn"); }
}
```

```text
center tile
quarter turn
```

### `geo.Tile`

Construct an XYZ tile from a column, row and zoom level. Use `geo.tile_bounds`
to validate a manually constructed tile. A tile works as a map key. Ordering compares `x`, then `y`, then `zoom`, so two zoom levels stay distinct.

### `geo.tile`

Find the containing tile for a finite point and a zoom level from 0 through
31. Points outside the map stop at the nearest edge. The Mercator latitude
limit is about 85.05113 degrees north or south. An invalid zoom level or
nonfinite coordinate returns `none()`.

### `geo.tile_bounds`

Return the geographic edges of a tile, or `none()` for an invalid zoom
level or a row or column outside the grid.
