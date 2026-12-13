# Read a station log

A route starts at Lake, stops at Pine and returns to Lake. A sensor reports twice during the first stop and drops one reading. Count the reports at each stop and show the time since the first reading. Keep the original row numbers so you can find each stop in the log.

## Decide what counts as a stop

Each data row has a minute and a station name. A line starting with `#` at the beginning of the log belongs to the header. Number the data rows from one, including damaged rows. The first two names differ in case and spacing, but both identify Lake.

| Row | Input | What to keep |
| --- | --- | --- |
| 1 | `10,Lake` | Start a stop at Lake. |
| 2 | `14, LAKE` | Add a second report to the same stop. |
| 3 | `-` | Skip the damaged row. |
| 4 | `16,Pine` | Start a stop at Pine. |
| 5 | `21,Lake` | Start a new stop at Lake. |

Use [`seq.chunk_by`](index.html#api/seq.chunk_by) when a change of name starts a stop. If you want a daily total for each station across every stop, use [`seq.count_by`](index.html#api/seq.count_by).

## Build a stop report

Run this program, then look for row 4 in the output. Each stop lists its first row, the normalized station name and the number of reports. The final line tracks every valid reading after the first, including the second reading at Lake.

```rustv playground id=station-log
use std seq;
use std text;

struct Visit(int row, int minute, text station);

fn comment(text line) -> bool {
    return text.starts_with(line, "#");
}

fn parse_visit(int index, text line) -> option<Visit> {
    let ok(parts) = text.split_once(line, ",") else { return none(); };
    let ok(minute) = parse_int(text.trim(parts[0])) else { return none(); };
    let name = text.lower(text.trim(parts[1]));
    if name == "" { return none(); }
    return some(Visit(index + 1, minute, name));
}

fn key(Visit v) -> text { return v.station; }
fn reversed(Visit a, Visit b) -> bool { return b.minute < a.minute; }
fn gap(Visit a, Visit b) -> int { return b.minute - a.minute; }
fn add(int total, int n) -> int { return total + n; }

fn main() {
    let lines = ["# route B", "10,Lake", "14, LAKE", "-", "16,Pine", "21,Lake"];
    let rows = seq.drop_while(lines, comment);
    let visits = seq.filter_map_indexed(rows, parse_visit);
    if list_len(visits) == 0 {
        print("No visits");
        return;
    }
    if list_contains(seq.pairwise(visits, reversed), true) {
        print("Check the time order");
        return;
    }
    for stop in seq.chunk_by(visits, key) {
        let first = stop[0];
        print(f"row {first.row} | {first.station} | {list_len(stop)}");
    }
    let gaps = seq.pairwise(visits, gap);
    let elapsed = seq.scan(gaps, 0, add);
    if list_len(elapsed) > 0 {
        let times = text_join(seq.map(elapsed, int_text), ", ");
        print(f"elapsed minutes | {times}");
    }
}
```

```text
row 1 | lake | 2
row 4 | pine | 1
row 5 | lake | 1
elapsed minutes | 4, 6, 11
```

## Keep the row numbers

[`seq.drop_while`](index.html#api/seq.drop_while) removes the leading header. [`seq.filter_map_indexed`](index.html#api/seq.filter_map_indexed) then hands each remaining row to `parse_visit` with its zero-based index. Returning `none()` for row 3 leaves the index of Pine unchanged. Adding one inside `parse_visit` makes Pine row 4.

The parser uses [`text.split_once`](index.html#api/text.split_once) for a simple, unquoted format. Missing commas, invalid minutes and blank names all skip a row. For fields with quotes or embedded line breaks, [decode CSV records](data.md#read-fields-as-bytes) before transforming them.

When a missing report is allowed but a bad minute must stop the import,
use [`seq.try_filter_map_indexed`](api/seq.md#report-the-first-broken-row).
Return `ok(none())` for a deliberate gap and `err(f"Check row {i + 1}")`
for a damaged report. The callback sees each original index, including
the positions of skipped rows.

## Check the clock

[`seq.pairwise`](index.html#api/seq.pairwise) passes consecutive visits to a callback. First check for decreasing timestamps so subtraction is safe for unsigned `int` values. With minutes `10, 14, 16, 21`, the second pass computes gaps of `4, 2, 5`.

[`seq.scan`](index.html#api/seq.scan) starts with a total of zero and saves the result of each addition. That gives `4, 6, 11`. The initial zero stays out of the result. A single visit has no gaps, so the program omits the elapsed time line.

## Change the input

Open the playground and try these edits one at a time. Restore the original input between runs.

- Change `16,Pine` to `16,Lake`. All four usable reports now belong to one stop. The elapsed times stay the same.
- Change `16,Pine` to `12,Pine`. The minute falls from 14 to 12, so the program prints `Check the time order`.
- Replace the list with `["# route B", "-", "bad,Lake", "12, "]`. The parser rejects all three rows and the program prints `No visits`.

Continue with [grouping and transforming lists](api/seq.md) or [counting valid weather reports](collections.md#count-valid-reports).
