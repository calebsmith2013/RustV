# Work with deques and priority queues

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
