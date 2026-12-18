# Working with collections

Three weather stations send humidity readings. Some readings are missing,
one lies outside the range of a percentage, and one station reports twice
with different capitalization. We want one count per station and a list
of stations without a usable reading.

Follow the three programs in order or [run the finished report](index.html#play/station-report).
These examples use the RustV 0.0.8 compiler and its matching standard library.

## Track each station once

A list records every visit in arrival order. An [ordered set](language.md#ordered-sets)
records whether a station has already reported. Start with an empty set and
use the return value of `set_insert` to print only a station's first visit.

```rustv
fn main() {
    let expected = set_from(["pine", "lake", "hill"]);
    let mut seen = set<text>();
    for name in ["pine", "lake", "pine"] {
        if set_insert(seen, name) { print(name); }
    }
    let missing = set_difference(expected, seen);
    print(text_join(["missing", int_text(set_len(missing))], " "));
    for name in missing { print(name); }
}
```

The output begins with `pine` and `lake` because that is the order of the
first visits. The second visit to `pine` adds nothing. The difference
between the expected and observed sets contains one name, `hill`.

[Add a visit to hill](index.html#play/ordered-sets). Try reversing the
arguments of `set_difference` to find unexpected visitors instead.

## Inspect optional data

A humidity of zero is a real measurement. Store the reading as an
`option<int>` so `none()` can distinguish a gap from `some(0)`.
Use [a record update](language.md#record-updates-and-unpacking) to reuse
the station name when the next measurement arrives.

```rustv
struct Reading(text station, option<int> humidity);

fn describe(Reading reading) -> text {
    return match reading {
        Reading::{humidity: none(), ..} { "no reading" }
        Reading::{station, humidity: some(0..=100)} { station }
        _ { "out of range" }
    };
}

fn main() {
    let station = "hill";
    let first = Reading::{station, humidity: none()};
    let next = Reading::{humidity: some(101), ..first};
    print(describe(first));
    print(describe(next));
}
```

The first pattern handles absence. The second binds the station name only
if the humidity is present and between 0 and 100 inclusive. The wildcard
catches the remaining readings. [Change 101 to 100](index.html#play/readings)
and watch the second line change from `out of range` to `hill`.

## Count valid reports

The report needs only the station name from a valid reading. Return it
inside `some`, then pass the function name `accepted` to `seq.filter_map`.
The resulting list is `["Pine", "lake", "pine"]`.

The next call, `seq.count_by(names, text.lower)`, computes a lowercase
key for each name. The two spellings of pine now contribute to the same
count. A loop over the map prints those counts in key order. Finally,
subtract its keys from the expected stations.

```rustv
// SPDX-License-Identifier: GPL-3.0-only
use std seq;
use std text;

struct Reading(text station, option<int> humidity);

fn accepted(Reading reading) -> option<text> {
    if let Reading::{station, humidity: some(0..=100)} = reading {
        return some(station);
    }
    return none();
}

fn main() {
    let expected = set_from(["hill", "lake", "pine"]);
    let readings = [
        Reading("Pine", some(64)),
        Reading("lake", some(72)),
        Reading("pine", some(67)),
        Reading("hill", none()),
        Reading("hill", some(101)),
    ];
    let names = seq.filter_map(readings, accepted);
    let counts = seq.count_by(names, text.lower);
    for name, count in counts {
        print(text_join([name, int_text(count)], " "));
    }
    let missing = set_difference(expected, set_from(map_keys(counts)));
    for name in missing { print(text_join([name, "missing"], " ")); }
}
```

```text
lake 1
pine 2
hill missing
```

[Try the report](index.html#play/station-report). Replace the missing
reading with `some(70)`. The entry for hill moves to the first line,
and there are no missing stations left to print.

To run the [same source](../examples/station_report.rv) in a checkout,
build the RustV 0.0.8 compiler and compile the example.

```sh
make compiler
build/rustv1 build examples/station_report.rv -o build/station-report
build/station-report
```

## Choosing a collection

For the input `["pine", "pine", "lake", "pine"]`, the result depends
on which information you need to keep.

| Goal | Operation | Result |
| --- | --- | --- |
| Preserve every visit | Keep the original list | `["pine", "pine", "lake", "pine"]` |
| Collapse adjacent repeats | `list_dedup(visits)` on a mutable list | `["pine", "lake", "pine"]` |
| Keep the first visit to each station | `seq.unique(visits)` | `["pine", "lake"]` |
| Check membership and iterate in order | `set_values(set_from(visits))` | `["lake", "pine"]` |
| Count visits per lowercase name | `seq.count_by(visits, text.lower)` | One visit to lake and three to pine |

For a list of records, use `seq.unique_by` to keep the first record for
each key, or `seq.group_by` to retain every record within each group.
The [sequence reference](standard.md#working-with-sequences) also covers
fallible transformations, searches and reductions.

Next, [read a station log](sequences.md) to keep consecutive reports
together and measure the time between readings.
