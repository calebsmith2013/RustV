# Transform lists in order

Pass a named function or an [inline callback](../language.md#inline-callbacks) such as `seq.map(items, |n| n + 1)`. Each call finishes before the next begins, even if it suspends. The operations read a snapshot and return new values. Use [tasks](task.md) to schedule independent work concurrently.

RustV can infer the types from the input and callback. Use
[explicit type arguments](../language.md#explicit-type-arguments) to specify
an empty input's element type or store a function for later. For example,
`seq.unique::<int>([])` produces an empty `list<int>`. In
`seq.map::<int, text>` the first type is the input item and the second is
the mapped value. Write `seq.map::<_, text>([1, 2], int_text)` to infer the
input type. For `seq.fold::<int, text>` the second type is the accumulator.

[Read a station log](../sequences.md) to combine parsing, grouping and running totals in a single program.

## Compare runs of three turns

Generate five scores from the turn number. Slide a window of three scores
along the list, moving one turn at a time. Use the same function to find
the strongest and weakest runs.

```rustv playground
use std seq;

fn total(list<int> scores) -> int {
    return option_unwrap_or(seq.reduce(scores, |a, b| a + b), 0);
}

fn main() -> result<unit> {
    let scores = seq.generate(5, |i| i * 3 % 7)?;
    let runs = seq.windows(scores, 3)?;
    for run in runs {
        print(f"{run[0]} + {run[1]} + {run[2]} = {total(run)}");
    }
    if let some(best) = seq.max_by(runs, total) { print(f"High {total(best)}"); }
    if let some(low) = seq.min_by(runs, total) { print(f"Low {total(low)}"); }
    return ok(());
}
```

```text
0 + 3 + 6 = 9
3 + 6 + 2 = 11
6 + 2 + 5 = 13
High 13
Low 9
```

Change `seq.generate(5,` to `seq.generate(3,`. Only one window fits, so both the high and low scores are 9. With two turns, the program prints nothing. There is no complete window for either comparison.

### `seq.generate`

Build a list by calling a function with each index from zero up to the
exclusive count. A count of zero produces an empty list without making a
call. A length that cannot be reserved returns an error before the first
call. The playground accepts up to 16,384 items.

### `seq.windows`

Return overlapping lists of exactly the given width. A window wider than
the input produces an empty list. A zero width returns an error. Each
window is a snapshot. For wide windows, memory grows with the number of
items in all the windows. Use `seq.pairwise` to combine immediate neighbors
directly or `seq.chunks` for separate groups.

### `seq.reduce`

Take the first item as the initial value and combine the remaining items
from left to right. Empty input gives `none()`. One item gives `some(item)`
without calling the function. Use `seq.fold` to supply your own initial value.

### `seq.max_by`

Return the first item with the largest ordered key, or `none()` for an
empty list. The key function runs once per item in source order. There is
no need to sort the input.

### `seq.min_by`

Return the first item with the smallest ordered key, or `none()` for an
empty list. Like `seq.max_by`, ties keep the earliest item. Use a key
such as an integer, text, or a list of integers.

## Rearrange a looping melody

Interleave two lines, then read every second note to recover the first
part. Try changing `-1i64` to `1i64` to move the rest to the other end.

```rustv playground
use std seq;

fn main() -> result<unit> {
    let tune = seq.interleave(["C4", "E4", "G4"], ["D4", "B4", "-"]);
    let lead = seq.step_by(tune, 2)?;
    print(text_join(tune, " "));
    print(text_join(seq.rotated(tune, -1i64), " "));
    print(text_join(seq.intersperse(lead, "-"), " "));
    if let some(note) = seq.cycle_at(tune, 8) { print(note); }
    return ok(());
}
```

```text
C4 D4 E4 B4 G4 -
- C4 D4 E4 B4 G4
C4 - E4 - G4
E4
```

### `seq.cycle_at`

Read a repeating list at a zero-based index. An index equal to the
length selects the first item again. An empty list gives `none()`.
This takes constant time and keeps a single copy of the pattern.

### `seq.rotated`

Move the start of a list by a signed distance. Positive values rotate
left and negative values rotate right. The length and the original list
stay the same. Empty lists and complete turns need no copying.

### `seq.step_by`

Keep positions 0, step, twice the step and so on. Zero returns an error.
A step larger than a nonempty input keeps only the first item.

### `seq.interleave`

Alternate items, starting with the left list. When one list runs out,
append all remaining items from the other. Both lists use the same item type.

### `seq.intersperse`

Insert one copy of the separator between each pair of neighbors.
Empty and single-item lists pass through unchanged.

## Find a beat

A sequencer stores one beat number per note. A chord puts several notes
on the same beat. Subtract the first possible insertion index from the
last to count them, even when the beat is silent.

```rustv playground
use std seq;

fn main() {
    let beats = [0, 2, 4, 4, 4, 6];
    for time in [4, 5] {
        let start = seq.lower_bound(beats, time);
        let end = seq.upper_bound(beats, time);
        print(f"Beat {time} has {end - start} notes");
        if let some(i) = seq.binary_search(beats, time) {
            print(f"First note at index {i}");
        }
    }
}
```

```text
Beat 4 has 3 notes
First note at index 2
Beat 5 has 0 notes
```

Keep the list in ascending order. Use [`list_sort`](../index.html#api/list_sort)
once if the input arrives out of order. Each search takes a logarithmic
number of comparisons. Checking the order on every search would require
reading the whole list. For unsorted input, [`seq.position`](../index.html#api/seq.position)
scans from the beginning.

### `seq.binary_search`

Return the first matching index as `some(index)`, or `none()` if the
value is absent. Equal neighbors always resolve to the first one.

### `seq.lower_bound`

Return the first index whose value is at least the target. Inserting at
that index puts the new item before any ties. If all values are smaller
the index is the list length. For an empty list it is zero.

### `seq.upper_bound`

Return the first index whose value is strictly greater than the target,
or the list length. Use this index with `list_insert` to follow any ties.
The half-open range between the two bounds contains exactly the matches.

## Combine two tracks

The left hand plays a chord while the right hand carries the tune.
Both tracks already run in time order. Merge their notes by beat,
then skip the first two beats to start the song in the middle.

```rustv playground
use std seq;

struct Note(int beat, text pitch);

fn main() {
    let left = [Note(0, "C3"), Note(2, "F3"), Note(2, "A3")];
    let right = [Note(1, "E4"), Note(2, "C4"), Note(3, "D4")];
    let song = seq.merge_by(left, right, |note| note.beat);
    let start = seq.partition_point(song, |note| note.beat < 2);
    print(text_join(seq.map(song[start..], |note| note.pitch), " "));

    let beats = seq.merge([0, 2, 2], [1, 2, 3]);
    print(text_join(seq.map(beats, int_text), " "));
}
```

```text
F3 A3 C4 D4
0 1 2 2 2 3
```

Try swapping `left` and `right` in `seq.merge_by`. The C4 now comes before
both chord notes. The order of the two notes from the left hand stays intact.

### `seq.merge`

Combine two ascending lists in linear time. Each item stays in the
result, including repeats. The inputs remain unchanged.

### `seq.merge_by`

Merge two lists in ascending key order. Both inputs must already use
that order. The callback runs once per item from the start of the left
list to its end, then once per item on the right. For equal keys the
left items come first. Each list keeps its own order within a tie.

### `seq.partition_point`

Return the length of a prefix that passes the test. All passing items
must precede all failing ones. This also works for descending scores
with a test such as `|score| score >= 50`. An empty list or a list with
no passing items gives zero. If all pass, the result is the list length.

The callback visits successive midpoints, so it can skip most items.
For a test that may switch back to true, use [`seq.take_while`](../index.html#api/seq.take_while)
to read from the start until the first failure.

## Parse readings and keep useful values

Positive and even numbers pass different tests. A filter keeps the original items, while a callback returning an option can transform a value as it decides whether to keep it.

```rustv playground
use std seq;

fn positive(int n) -> bool { return n > 0; }
fn half_even(int n) -> option<int> {
    if n % 2 == 0 { return some(n / 2); }
    return none();
}
fn main() -> result<unit> {
    let values = seq.try_map(["0", "3", "8", "10"], parse_int)?;
    let live = seq.filter(values, positive);
    let halves = seq.filter_map(live, half_even);
    print(text_join(seq.map(halves, int_text), ", ")); // 4, 5
    return ok(());
}
```

```text
4, 5
```

### `seq.map`

Transform each item with a one-argument callback and collect the results in input order. Every input produces one output, which can have a different type.

### `seq.try_map`

Apply a fallible transform until it returns an error. Success yields all converted values in order. Failure preserves the callback’s error type and skips later elements.

### `seq.filter`

Keep the original elements for which the predicate returns true. Their relative order is preserved.

### `seq.filter_map`

Call a function returning an option, collect the values inside `some` and skip `none`. The output can be shorter and have a different element type.

## Report the first broken row

A blank cell in a score sheet means the player sat out. An unreadable
score needs a correction. Keep the row number even after skipping a blank,
and pass the first error to the caller.

```rustv playground
use std seq;

fn score(int i, text cell) -> result<int> {
    let ok(points) = parse_int(cell) else {
        return err(f"Check row {i + 1}");
    };
    return ok(points);
}
fn main() -> result<unit> {
    let rows = ["8", "", "12"];
    let entries = seq.try_filter_map_indexed(rows, |i, cell| {
        if cell == "" { return ok(none()); }
        let points = score(i, cell)?;
        return ok(some(f"Player {i + 1} scored {points}"));
    })?;
    for entry in entries { print(entry); }
    if let err(message) = seq.try_map_indexed(["8", "?", "12"], score) {
        print(message);
    }
    return ok(());
}
```

```text
Player 1 scored 8
Player 3 scored 12
Check row 2
```

### `seq.try_map_indexed`

Pass the zero-based index and item to a callback returning `result<U, E>`.
Success produces `ok(list)` with one value per row. The first `err` ends
the operation and preserves its payload.

### `seq.try_filter_map_indexed`

Pass the original index and item to a callback returning
`result<option<U>, E>`. Collect each `ok(some(value))`, skip
`ok(none())`, and stop on an error. A skipped row still counts toward
the next index.

## Search as far as necessary

The first lit lamp is marked `"03"`. Keep the original label when it
matters, or get its brightness as a number. Neither search reads the
damaged label at the end. Filtering checks the entire working row.

```rustv playground
use std seq;

fn lit(text label) -> result<bool> {
    return ok(parse_int(label)? > 0);
}
fn brightness(text label) -> result<option<int>> {
    let level = parse_int(label)?;
    if level == 0 { return ok(none()); }
    return ok(some(level));
}
fn show(int level) -> result<unit> {
    if level > 10 { return err("Lamp is too bright"); }
    print(f"Level {level}");
    return ok(());
}
fn main() -> result<unit> {
    let labels = ["0", "03", "?"];
    if let some(label) = seq.try_find(labels, lit)? { print(label); }
    if let some(n) = seq.try_find_map(labels, brightness)? { print(int_text(n)); }
    let row = ["0", "03", "0", "07"];
    print(text_join(seq.try_filter(row, lit)?, ", "));
    let levels = seq.try_filter_map(row, brightness)?;
    return seq.try_for_each(levels, show);
}
```

```text
03
3
03, 07
Level 3
Level 7
```

### `seq.try_find`

Stop on the first `ok(true)` and return `ok(some(item))`. If the test
fails first, return its error. An empty list or no match gives `ok(none())`.

### `seq.try_find_map`

Stop at the first `ok(some(value))` or `err(reason)` and return it
unchanged. Continue past `ok(none())`. Return `ok(none())` if the search
runs out of items.

### `seq.try_filter`

Keep each original item whose test gives `ok(true)`. Return
`ok(items)` in input order or the first error.

### `seq.try_filter_map`

Collect the values from successful `some` results. Returning `ok(none())`
skips one item. An error ends the operation and discards the partial list.

### `seq.try_for_each`

Run a callback returning `result<unit, E>` on each item in turn. A
successful visit may draw a sprite or write a line. An error stops later
visits. Effects from earlier visits remain. An empty list gives `ok(())`.

## Remember which rows need attention

The callback receives the zero-based index first. Add one when displaying row numbers to a person. Filtering keeps the original indices, so the missing readings are still on lines two and four.

```rustv playground
use std seq;

fn label(int index, text reading) -> text {
    return f"{index + 1}. {reading}";
}

fn missing(int index, text reading) -> option<int> {
    if reading == "-" { return some(index + 1); }
    return none();
}

fn main() {
    let rows = ["12", "-", "18", "-"];
    let numbered = seq.map_indexed(rows, label);
    let gaps = seq.filter_map_indexed(rows, missing);
    print(text_join(numbered, " | "));
    print(text_join(seq.map(gaps, int_text), ", "));
}
```

```text
1. 12 | 2. - | 3. 18 | 4. -
2, 4
```

### `seq.map_indexed`

Transform every item using its index and value. The output has the same length and order as the input. The callback can change the item type.

### `seq.filter_map_indexed`

Transform selected items using their original indices. Return `some(value)` to emit a result or `none()` to skip that item. Earlier skips do not change the next index.

## Separate a header from the data

Read leading comment lines, then look for the first integer in the remaining input. The final comment stays in the body because the prefix ends at the first data line. Parsing stops as soon as the program finds `42`.

```rustv playground
use std seq;
use std text;

fn comment(text line) -> bool {
    return text.starts_with(line, "#");
}

fn reading(text line) -> option<int> {
    if let ok(value) = parse_int(line) { return some(value); }
    return none();
}

fn main() {
    let lines = ["# weather", "# north", "-", "42", "# end"];
    let header = seq.take_while(lines, comment);
    let body = seq.drop_while(lines, comment);
    print(text_join(header, " | "));
    print(text_join(body, " | "));
    if let some(first) = seq.find_map(body, reading) {
        print(int_text(first));
    }
}
```

```text
# weather | # north
- | 42 | # end
42
```

### `seq.take_while`

Collect the longest prefix that passes the test. Stop before the first failing item. If the first item fails, the result is empty.

### `seq.drop_while`

Skip the matching prefix. Keep the first failing item and everything after it without further tests. An input that entirely passes gives an empty list.

### `seq.find_map`

Apply a callback until it produces `some(value)`. Return that option immediately. An empty input or a run of only `none()` results gives `none()`.

## Split a trip into batches and stops

A batch has a maximum size. A stop can include any number of consecutive reports from the same station. Pass `text.lower` as the key to match a station across capitalization changes. The two visits to Lake stay separate.

```rustv playground
use std seq;
use std text;

fn main() -> result<unit> {
    let names = ["Lake", "LAKE", "Pine", "Lake", "lake"];
    for batch in seq.chunks(names, 2)? {
        print(text_join(batch, ", "));
    }
    for stop in seq.chunk_by(names, text.lower) {
        print(text_join(stop, " + "));
    }
    return ok(());
}
```

```text
Lake, LAKE
Pine, Lake
lake
Lake + LAKE
Pine
Lake + lake
```

### `seq.chunks`

Split a list into consecutive groups of at most `width` items. Keep the last group even when it is short. Width zero is an error. A positive width with no input gives an empty list of groups.

To process just the complete pairs, try [`for let [a, b]`](../language.md#unpack-a-list).

### `seq.chunk_by`

Start a new group whenever the key changes. Equal keys separated by a different key start distinct groups. Use `seq.group_by` to put all occurrences of the same key together.

## Track elapsed time between checkpoints

Subtract adjacent timestamps to get the duration of each leg. Keep a running total to show time elapsed since the first checkpoint.

```rustv playground
use std seq;

fn duration(int earlier, int later) -> int { return later - earlier; }
fn add(int total, int value) -> int { return total + value; }

fn main() {
    let times = [10, 14, 16, 21];
    let legs = seq.pairwise(times, duration);
    let elapsed = seq.scan(legs, 0, add);
    print(text_join(seq.map(legs, int_text), ", "));
    print(text_join(seq.map(elapsed, int_text), ", "));
}
```

```text
4, 2, 5
4, 6, 11
```

### `seq.pairwise`

Combine consecutive items in their original order. The second item in one pair becomes the first in the next. A list with fewer than two items produces no pairs.

### `seq.scan`

Collect the accumulator after each step. The initial value supplies the first callback’s starting state and does not appear on its own. Use `seq.fold` if only the final state matters.

## Expand and combine rows

Flatten batches, expand each value to two copies, then combine corresponding entries of two lists. The last unpaired entry in the longer list is ignored. The result is `11,21,32`.

```rustv playground
use std seq;

fn twice(int n) -> list<int> { return [n, n]; }
fn plus(int a, int b) -> int { return a + b; }

fn main() {
    let rows = seq.flatten([[1], [2, 3]]);
    let copies = seq.flat_map(rows, twice);
    let totals = seq.zip_with(copies, [10, 20, 30], plus);
    print(text_join(seq.map(totals, int_text), ","));
}
```

```text
11,21,32
```

### `seq.flatten`

Concatenate a list of lists into one list. It removes one nesting level and keeps the order of both the groups and their items.

### `seq.flat_map`

Expand each element to a list and concatenate the results in order. Returning an empty list skips that input.

### `seq.zip_with`

Combine pairs at the same index using a two-argument function. Iteration stops when either list runs out, so the shorter length determines the output size.

## Accumulate a total

The accumulator is the first argument of the callback. Use a fallible step when a malformed value or arithmetic overflow should halt the calculation.

```rustv playground
use std seq;
use std math;

fn add(int total, int n) -> int { return total + n; }
fn checked(int total, int n) -> result<int> {
    return option_ok_or(math.checked_add(total, n), "sum overflow");
}
fn main() -> result<unit> {
    let values = [12, 8, 5];
    print(int_text(seq.fold(values, 0, add)));
    print(int_text(seq.try_fold(values, 0, checked)?));
    return ok(());
}
```

```text
25
25
```

### `seq.fold`

Reduce a list from left to right, starting from `initial`. Each step receives the accumulated state and the next element. Empty input returns the initial state.

### `seq.try_fold`

Accumulate fallible steps, returning the first error immediately. With no input the result is `ok(initial)`.

## Stop at the first match

Use the same predicate to find a value, obtain its position, and decide whether some or all values meet a threshold. Each search stops as soon as it can answer.

```rustv playground
use std seq;

fn high(int n) -> bool { return n > 80; }
fn main() {
    let levels = [20, 95, 99];
    if let some(n) = seq.find(levels, high) { print(int_text(n)); }
    if let some(i) = seq.position(levels, high) { print(int_text(i)); }
    if seq.any(levels, high) && !seq.all(levels, high) { print("mixed"); }
}
```

```text
95
1
mixed
```

### `seq.find`

Return the first element satisfying the predicate, wrapped in `some`. An empty list or no match yields `none()`.

### `seq.position`

Return the zero-based index of the first matching element. Missing matches yield `none()`.

### `seq.any`

Return true on the first passing test. An empty list returns false.

### `seq.all`

Return false on the first failed test. An empty list returns true.

## Group names by normalized spelling

Preserve the first spelling of each name while counting case-insensitive matches. The groups retain input order internally and the map visits keys in sorted order.

```rustv playground
use std seq;
use std text;

fn main() {
    let names = ["Ava", "Bo", "AVA", "Bo"];
    print(text_join(seq.unique(names), ", "));                // Ava, Bo, AVA
    print(text_join(seq.unique_by(names, text.lower), ", ")); // Ava, Bo
    let groups = seq.group_by(names, text.lower);
    let counts = seq.count_by(names, text.lower);
    for key in map_keys(groups) {
        print(text_join([key, int_text(option_unwrap_or(map_get(counts, key), 0))], " "));
    }
}
```

```text
Ava, Bo, AVA
Ava, Bo
ava 2
bo 2
```

### `seq.unique`

Keep the first occurrence of each distinct value, including across nonadjacent repeats. Elements must support a total order. The output follows encounter order.

### `seq.unique_by`

Keep the first original item for each distinct callback key. Keys must be orderable, while the items themselves need no ordering.

### `seq.group_by`

Build an ordered map from each callback key to its matching items. Every list retains its original encounter order.

### `seq.count_by`

Build an ordered map from callback keys to occurrence counts. This stores one count per key without retaining a list of matching items.

## Split a team and pair the players

Choose teams in one pass. Combine the lists all the way to their longer end, including players still waiting for a partner.

```rustv playground
use std seq;

fn pair(option<int> a, option<int> b) -> text {
    if let some(left) = a && let some(right) = b {
        return f"{left} plays {right}";
    }
    return "Waiting for a partner";
}

fn main() {
    let players = [2, 1, 4, 6, 3];
    let teams = seq.partition(players, |n| n % 2 == 0);
    for game in seq.zip_longest(teams.matched, teams.rest, pair) {
        print(game);
    }
    if let some(i) = seq.rposition(players, |n| n > 4) { print(f"Last high seed at {i}"); }
}
```

```text
2 plays 1
4 plays 3
Waiting for a partner
Last high seed at 3
```

### `seq.partition`

Call the predicate once per item from left to right. The [partition](../api-types.md#seqpartition) keeps matching items in `matched` and all others in `rest`. Each list preserves the order of the input.

### `seq.zip_longest`

Pair items at the same position until both lists end. Each argument is an option. The shorter side supplies `none()` when it has run out. For a result limited to the shorter list, use `seq.zip_with`.

### `seq.rposition`

Visit items from right to left. Return the first matching item's original zero-based position and stop, or `none()` if no item matches.

## Tuple operations

`zip` truncates to the shorter input. `zip_exact` checks the lengths before copying. `unzip` returns two lists in the original order. All four operations return snapshots.

```rustv playground
use std seq;

fn main() -> result<unit> {
    let pairs = seq.zip(["a", "b", "c"], [3, 7]);
    let (labels, counts) = seq.unzip(pairs);
    let checked = seq.zip_exact(labels, counts)?;
    for (i, (label, count)) in seq.enumerate(checked) {
        print(f"{i} {label} {count}");
    }
    ok(())
}
```

```text
0 a 3
1 b 7
```

### `seq.enumerate`

Pair each value with its zero-based `int` position. To iterate without storing a second list, use `for index, value in items`.

### `seq.zip`

Return the pair at each shared position. If either input is empty, the output is empty.

### `seq.zip_exact`

Return `ok` with all pairs for inputs of equal length. Otherwise return `err` with both lengths.

### `seq.unzip`

Return a tuple of two lists. Each field keeps its own element type, including when the input list is empty.
