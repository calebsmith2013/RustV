# Work with spans and coverage

Use `std ranges` for offsets, selections, reservations and other intervals with integer endpoints. A span includes its start and excludes its end. Lengths, indices and endpoints are unsigned `int` values. Supplying the same endpoint twice, or putting the end before the start, gives an empty span.

## Describe a span

A four-byte field starting at offset 10 occupies bytes 10 through 13. Use `from_length` when adding the length could overflow. Use `shift` for a signed adjustment.

```rustv
use std ranges as r;

fn main() -> result<unit> {
    let field = option_ok_or(r.from_length(10, 4), "offset overflow")?;
    let suffix = r.Span(12, 18);
    let some(moved) = r.shift(field, -2i64) else { return err("before start"); };
    let some((head, tail)) = r.split(field, 12) else { return err("split"); };
    let some(common) = r.overlap(field, suffix) else { return err("missing overlap"); };
    if !r.encloses(field, head) || !r.touches(head, tail) || !r.overlaps(field, suffix) {
        return err("check spans");
    }
    print(f"{field.start}..{field.end} has length {r.length(field)}");
    print(f"includes end {r.contains(field, 14)}");
    print(f"moved {moved.start}..{moved.end}, shared {common.start}..{common.end}");
    ok(())
}
```

```text
10..14 has length 4
includes end false
moved 8..12, shared 12..14
```

### `ranges.Span`

Create a half-open span with `start` and `end` fields. The constructor preserves both endpoints as supplied. Spans sort by start, then end. A `map<ranges.Span, text>` can label two spans that start at the same offset.

### `ranges.from_length`

Return a span with a given start and size, or `none` if the end would exceed the largest `int`.

### `ranges.length`

Count the positions covered by the span. Empty spans have length zero.

### `ranges.contains`

Check whether an individual point lies inside a span. The end is excluded.

### `ranges.encloses`

Check whether every position in the inner span belongs to the outer span. Every span encloses an empty span.

### `ranges.overlaps`

Check for at least one shared position. Two touching spans share none.

### `ranges.touches`

Check whether two nonempty spans meet exactly at an endpoint.

### `ranges.overlap`

Return the common nonempty span, or `none` for disjoint or touching inputs.

### `ranges.shift`

Add an `i64` displacement to both endpoints. Return `none` if either one would move outside the range of `int`.

### `ranges.split`

Return the pair of spans on either side of a cut. Cutting at an endpoint leaves one side empty. Return `none` for a cut outside the endpoints.

## Combine selections

A list of spans describes a set of positions. Set operations accept unordered inputs, ignore empty spans and merge touching pieces. Sorting costs time proportional to the number of spans times its logarithm, even for a selection spanning billions of positions.

```rustv
use std ranges as r;

fn show(list<r.Span> spans) {
    print(text_join([for s in spans { f"{s.start}..{s.end}" }], ", "));
}

fn main() {
    let a = [r.Span(9, 11), r.Span(1, 3), r.Span(3, 6)];
    let b = [r.Span(4, 10)];
    show(r.normalize(a));
    show(r.union(a, b));
    show(r.intersection(a, b));
    show(r.subtract(a, b));
    show(r.symmetric_difference(a, b));
    show(r.coalesce(a, 3));
    if let some(outer) = r.bounds(a) {
        print(f"{r.total(a)} positions between {outer.start} and {outer.end}");
    }
}
```

```text
1..6, 9..11
1..11
4..6, 9..10
1..4, 10..11
1..4, 6..9, 10..11
1..11
7 positions between 1 and 11
```

### `ranges.normalize`

Return the minimal list of nonempty spans in start order. Coalesce overlaps, duplicates and adjacency.

### `ranges.union`

Keep positions present in either input.

### `ranges.intersection`

Keep positions present in both inputs.

### `ranges.subtract`

Keep positions of the first input that the second input excludes. A cut can split one span into two.

### `ranges.symmetric_difference`

Keep positions present in exactly one input.

### `ranges.coalesce`

Bridge gaps up to and including the specified length. This can add positions to the selection. A gap limit of zero gives the same result as `normalize`.

### `ranges.bounds`

Return the smallest single span covering the selected positions, including any gaps. No positions gives `none`.

### `ranges.total`

Count distinct selected positions, excluding gaps and counting overlaps once.

## Find time for a task

Suppose a day has twelve slots. List the gaps between bookings, find the earliest three-slot opening and choose the largest possible number of compatible requests.

```rustv
use std ranges as r;

fn main() {
    let day = r.Span(0, 12);
    let booked = [r.Span(2, 4), r.Span(7, 10)];
    for gap in r.gaps(booked, day) { print(f"free {gap.start}..{gap.end}"); }
    if let some(slot) = r.first_fit(booked, day, 3) {
        print(f"reserve {slot.start}..{slot.end}");
    }
    let offers = [r.Span(0, 6), r.Span(0, 2), r.Span(2, 5), r.Span(5, 9)];
    print(f"{list_len(r.schedule(offers))} requests fit");
}
```

```text
free 0..2
free 4..7
free 10..12
reserve 4..7
3 requests fit
```

### `ranges.gaps`

Return the unoccupied parts of the given bounds in ascending order. Ignore occupied positions outside the bounds.

### `ranges.first_fit`

Return the earliest free span of exactly the requested positive length, or `none` if the size is zero or no opening is large enough.

### `ranges.schedule`

Choose a maximum number of nonempty requests without overlap. Take the earliest finishing request first, choosing the smaller start on ties. When durations or priorities carry different rewards, this count alone may be insufficient.

## Measure simultaneous use

Keep repeated reservations when measuring demand. A coverage band is a maximal stretch with the same positive number of active requests. Starts and ends at the same coordinate take effect together.

```rustv
use std ranges as r;

fn main() -> result<unit> {
    let visits = [r.Span(0, 5), r.Span(2, 4), r.Span(4, 7)];
    let bands = r.coverage(visits);
    if bands[1] != r.Band(2, 5, 2) { return err("peak"); }
    let lengths = r.histogram(visits);
    let busy = r.at_least(visits, 2);
    print(f"peak {r.peak(visits)} over {list_len(bands)} bands");
    print(f"busy {busy[0].start}..{busy[0].end}");
    print(f"{option_unwrap_or(map_get(lengths, 1), 0)} slots with one visitor");
    ok(())
}
```

```text
peak 2 over 3 bands
busy 2..5
4 slots with one visitor
```

### `ranges.Band`

Create a coverage record with `start`, `end` and `count` fields. Bands sort by start, then end, then count. Bands with different counts stay distinct in a set.

### `ranges.coverage`

Sweep the endpoints of the original spans and return ordered bands. Repeated spans increase the active count. Uncovered gaps produce no band.

### `ranges.peak`

Return the maximum simultaneous count, or zero for empty input.

### `ranges.at_least`

Return the normalized spans covered at least the requested number of times. A threshold of zero still selects only covered positions.

### `ranges.histogram`

Map each positive active count to the total length covered by exactly that many spans.

## Index a sparse selection

Build an index once for repeated lookups. It stores one prefix count per normalized span. Each query uses binary search and takes logarithmic time in the number of spans.

```rustv
use std ranges as r;

fn main() {
    let sparse = r.index([r.Span(3, 5), r.Span(1000000000, 1000000003)]);
    let saved = r.Index(sparse.spans, sparse.offsets);
    if let some(i) = r.locate(saved, 1000000001) { print(f"span {i}"); }
    if let some(n) = r.rank(saved, 1000000001) { print(f"offset {n}"); }
    if let some(x) = r.select(saved, 3) { print(f"point {x}"); }
}
```

```text
span 1
offset 3
point 1000000001
```

### `ranges.index`

Normalize a selection and compute the number of points preceding each span. Input order and duplicate positions do not change the index.

### `ranges.Index`

Restore an index from normalized `spans` and matching prefix `offsets`. Use `index` for new data. The constructor does not validate that the two lists describe the same selection.

### `ranges.locate`

Return the zero-based index of the normalized span containing a point, or `none` for an unselected point.

### `ranges.rank`

Return a selected point's zero-based offset among all selected points in ascending order. Gaps give `none`.

### `ranges.select`

Return the absolute position at a zero-based offset, or `none` when it falls outside the selection.

## Select runs in a list

Find contiguous groups of matching items, then reuse the selection on another list. Repeated and overlapping spans never duplicate an item.

```rustv
use std ranges as r;

fn main() -> result<unit> {
    let keep = r.runs([9, 8, 1, 6], |score| score >= 5);
    let names = ["Ada", "Bea", "Cal", "Dee"];
    print(text_join(r.gather(names, keep)?, ", "));
    print(text_join(r.remove(names, keep), ", "));
    ok(())
}
```

```text
Ada, Bea, Dee
Cal
```

### `ranges.runs`

Evaluate a predicate once per item, in order. Return maximal nonempty spans of consecutive matches.

### `ranges.gather`

Collect selected items in input order. A nonempty span extending past the end of the list is an error.

### `ranges.remove`

Collect the items left after removing a selection. Ignore positions beyond the end of the list.
