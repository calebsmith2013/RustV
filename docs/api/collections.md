# Work with ordered maps, deques and priority queues

Use [map entries](#ordered-map-entries) to convert between maps and pairs. [Transform values](#transform-map-values), [combine maps](#combine-two-maps) or [compare snapshots](#compare-map-snapshots) while keeping the original maps available.

Use a deque when either end of a sequence can change. Choose a priority queue when the most important item should come out first. Both hold one type of value, including your own records. Every operation returns a new value, so a saved copy still represents the previous state.

## Deal from either end

A deque is a double-ended queue. Build a small deck, draw one card from each end and display the remainder. Keep `deck` to replay the original draw.

```rustv playground
use std collections as c;

fn main() {
    let deck = c.deque(["moon", "star"]);
    let full = c.push_back(c.push_front(deck, "sun"), "comet");
    if let some(first) = c.front(full) { print(f"First card is {first}"); }
    if let some(last) = c.back(full) { print(f"Last card is {last}"); }
    if let some(a) = c.pop_front(full) {
        if let some(b) = c.pop_back(a.rest) {
            print(f"Drew {a.value} and {b.value}");
            print(text_join(c.values(b.rest), ", "));
        }
    }
    print(f"Full deck still has {c.size(full)} cards");
}
```

```text
First card is sun
Last card is comet
Drew sun and comet
moon, star
Full deck still has 4 cards
```

### `collections.deque`

Create a deque with the same order as the input list. Start empty with `c.deque(list<text>())` or another typed list.

### `collections.size`

Count the items on both sides of a deque.

### `collections.values`

Collect a list from front to back.

### `collections.front`

Return the first value, or `none()` when the deque is empty.

### `collections.back`

Return the last value, or `none()` when the deque is empty.

### `collections.push_front`

Return a deque with the new item in front.

### `collections.push_back`

Return a deque with the new item at the back.

### `collections.pop_front`

Take the first item. The optional result has a `value` and the `rest` of the deque. An empty deque returns `none()`.

### `collections.pop_back`

Take the last item. The optional result has the same shape as `pop_front`.

## Keep equal priorities in arrival order

Schedule sounds for a game. Higher priority numbers play first. The two cues at priority 9 keep their insertion order. The queue only compares integer priorities, so the values can be records with no ordering of their own.

```rustv playground
use std collections as c;

struct Cue(text name, int pitch);

fn main() {
    let mut sounds: c.PriorityQueue<Cue> = c.priority_queue();
    sounds = c.enqueue(sounds, 2, Cue("wind", 220));
    sounds = c.enqueue(sounds, 9, Cue("bell", 660));
    sounds = c.enqueue(sounds, 9, Cue("chime", 880));
    print(f"{c.queued(sounds)} sounds");
    if let some(rank) = c.highest(sounds) {
        if let some(cue) = c.peek(sounds) { print(f"Next is {cue.name} at {rank}"); }
    }
    while let some(job) = c.dequeue(sounds) {
        print(f"{job.value.name} at {job.value.pitch} Hz");
        sounds = job.rest;
    }
}
```

```text
3 sounds
Next is bell at 9
bell at 660 Hz
chime at 880 Hz
wind at 220 Hz
```

### `collections.priority_queue`

Create an empty priority queue. A type annotation can supply the item type before the first insertion.

### `collections.enqueue`

Add a value at the given integer priority. A new item goes behind all earlier items with the same priority.

### `collections.queued`

Count the jobs across all priorities. This visits each distinct priority once.

### `collections.highest`

Return the greatest nonempty priority, or `none()` if there are no jobs.

### `collections.peek`

Read the next value without removing it. An empty queue returns `none()`.

### `collections.dequeue`

Take one job. The returned record contains `priority`, `value` and the remaining queue in `rest`. An empty queue returns `none()`.

## Restore a queue from records

You can also construct the records directly to restore a saved queue or prepare an expected result for a test. A deque stores its left side in reverse order. In this example the last item on the left is first in line.

```rustv playground
use std collections as c;

fn main() {
    let line = c.Deque(["Ben", "Ari"], ["Jo"]);
    let next = c.Popped("Zoe", line);
    print(f"After {next.value}");
    print(text_join(c.values(next.rest), ", "));
    let mut groups = map<int, c.Deque<text>>();
    put(groups, 4, line);
    let current = c.Job(7, "Zoe", c.PriorityQueue(groups));
    print(f"{c.queued(current.rest)} still waiting");
}
```

```text
After Zoe
Ari, Ben, Jo
3 still waiting
```

### `collections.Deque`

Combine a reversed left list and a forward right list. For one list in reading order use `deque`.

### `collections.Popped`

Pair a removed item with its remaining deque.

### `collections.PriorityQueue`

Build a queue from a map whose integer keys are priorities and whose values are deques. Empty groups are skipped during selection.

### `collections.Job`

Combine a priority, a value and the remaining priority queue.

## Keep a short history

Keep the last three moves and turn the next player to the front of the queue. Both operations leave the original deque available for undo.

```rustv playground
use std collections as c;

fn main() {
    let mut moves = c.deque(list<text>());
    for step in ["up", "left", "down", "right"] {
        moves = c.remember(moves, step, 3);
    }
    print(text_join(c.values(moves), " "));
    let players = c.rotate(c.deque(["Rio", "Sal", "Ari"]), 4);
    if let some(name) = c.front(players) { print(f"{name} plays next"); }
}
```

```text
left down right
Sal plays next
```

### `collections.remember`

Append a value and keep at most `capacity` items, discarding older entries from the front. A zero capacity returns an empty deque. A smaller capacity also trims an existing history.

### `collections.rotate`

Move the front item to the back `steps` times, skipping full turns. An empty deque stays empty.

## Ordered map entries

An entry is a `(key, value)` tuple. Map keys must support total ordering. The two constructors differ in their treatment of repeated keys.

```rustv playground
use std collections;

fn main() -> result<unit> {
    let rows = [("b", 1), ("a", 2), ("b", 3)];
    let table = collections.from_entries(rows);
    for (key, value) in collections.entries(table) {
        print(f"{key} {value}");
    }
    if let err(message) = collections.try_from_entries(rows) {
        print(message);
    }
    ok(())
}
```

```text
a 2
b 3
duplicate key at entry 2
```

### `collections.entries`

Return a list of pairs sorted by key. Use `for key, value in table` to visit a map directly without collecting its entries.

### `collections.from_entries`

Build a map in input order. Each key retains its last value.

### `collections.try_from_entries`

Build a map with unique keys. The first repeated key returns an error with its zero-based entry index. A failed call exposes no partial map.

## Transform map values

A transform receives each key and value in ascending key order. The result
can hold a different value type. Use a fallible transform to stop as soon
as an input fails validation.

```rustv playground
use std collections as c;

fn main() -> result<unit> {
    let raw = map["west" => "0", "east" => "14"];
    let counts = c.try_map_values(raw, |_, v| parse_int(v))?;
    let labels = c.map_values(counts, |k, n| f"{k}={n}");
    print(text_join(map_values(labels), ", "));
    let active = c.filter_map_values(counts, |_, n| if n > 0 { some(n) } else { none() });
    print(text_join(map_keys(active), ", "));
    ok(())
}
```

```text
east=14, west=0
east
```

### `collections.map_values`

Keep each key and replace its value with the callback's return value.
The built-in `map_values(table)` collects the values into a list.

### `collections.filter_map_values`

Keep a key with its new value for `some(value)`. Leave it out for `none()`.

### `collections.try_map_values`

Collect the successful values under their original keys. On `err(problem)`,
return that error immediately, without exposing a partially built map.

## Combine two maps

Use `collections.update` for one key. For a merge, the callback receives
the key, the left value and the right value. Keys found on only one side
keep their values.

```rustv playground
use std collections as c;

fn main() {
    let base = map["a" => 3, "b" => 2];
    let next = c.update(base, "a", |v| some(option_unwrap_or(v, 0) + 1));
    let incoming = map["c" => 7, "b" => 5];
    let totals = c.merge_with(next, incoming, |_, a, b| a + b);
    for key, value in totals { print(f"{key} {value}"); }
    let strict = c.try_merge_with(base, incoming, |key, _, _| -> result<int> {
        err(f"duplicate {key}")
    });
    if let err(message) = strict { print(message); }
}
```

```text
a 4
b 7
c 7
duplicate b
```

### `collections.update`

Call the function once with `some(old)` or `none()` for an absent key.
Return `some(new)` to insert or replace the entry, or `none()` to remove it.

### `collections.merge_with`

Combine the shared entries in key order. Each callback supplies one replacement value.

### `collections.try_merge_with`

Stop at the first conflict that returns an error. A successful merge
returns `ok(table)`. Both input maps remain available on either outcome.

## Compare map snapshots

A change records a key and its optional values before and after an edit.
Only changed entries appear. To group all keys sharing the same value,
use `collections.keys_by_value`.

```rustv playground
use std collections as c;

fn main() {
    let old = map["a" => 1, "b" => 2];
    let current = map["b" => 4, "c" => 4];
    for (key, before, after) in c.changes(old, current) {
        print(f"{key} {option_unwrap_or(before, 0)} -> {option_unwrap_or(after, 0)}");
    }
    for value, keys in c.keys_by_value(current) {
        let names = text_join(keys, ", ");
        print(f"{value} shared by {names}");
    }
}
```

```text
a 1 -> 0
b 2 -> 4
c 0 -> 4
4 shared by b, c
```

### `collections.changes`

Return `(key, before, after)` tuples in key order. A missing entry appears
as `none()`. A stored empty option appears as `some(none())`. Map values
must support equality.

### `collections.keys_by_value`

Group keys into sorted lists under their values. Both keys and values must
support total ordering.
