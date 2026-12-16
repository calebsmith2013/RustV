# Work with maps, stacks and queues

Use [map entries](#ordered-map-entries) to convert between maps and pairs. [Transform values](#transform-map-values), [combine maps](#combine-two-maps) or [compare snapshots](#compare-map-snapshots) while keeping the original maps available.

Use a [hash map](#keep-keys-in-insertion-order) or [hash set](#combine-hash-sets) when you need insertion order and fast key lookups.

Use a [stack](#save-and-restore-a-stack) for last-in, first-out access or a [multimap](#keep-several-values-per-key) when one key needs several values. See [graphs](graph.md) for relationships between keys.

Use a deque when either end of a sequence can change. Choose a priority queue when the most important item should come out first. Both hold one type of value, including your own records. Every operation returns a new value, so a saved copy still represents the previous state.

For a bounded history, keep the [newest samples in a ring](#keep-the-newest-samples). For flags over a fixed range, use a [packed bitset](#pack-flags-into-words).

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

Return a deque with the new item at the back. In native and compiled web
programs, `items = c.push_back(items, value);` can reuse the storage of an
unshared deque. A copy saved earlier keeps its own order and contents.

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

Move the front item to the back `steps` times, skipping full turns. An empty deque stays empty. Use `values` for the logical order. A rotation can change how the elements are split between `left` and `right`.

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
        print(f"{value} shared by {text_join(keys, ", ")}");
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

## Save and restore a stack

Use the last item as the top of a stack. Keep an earlier value to undo a batch of changes. Popping returns the selected item and the remaining stack together.

```rustv playground
use std collections as c;

fn main() -> result<unit> {
    let saved = c.Stack(["draft"]);
    let edited = c.stack_push(saved, "review");
    let all = c.stack_extend(edited, ["approved", "sent"]);
    let some(top) = c.stack_peek(all) else { return err("empty"); };
    let some((removed, back)) = c.stack_pop(all) else { return err("pop"); };
    if removed != top || c.stack_size(saved) != 1 { return err("snapshot"); }
    let some((old, changed)) = c.stack_replace(back, "corrected") else { return err("replace"); };
    let some(swapped) = c.stack_swap(changed) else { return err("swap"); };
    let some((items, rest)) = c.stack_pop_many(swapped, 2) else { return err("batch"); };
    print(f"{top} after {old}");
    print(text_join(items, ", "));
    print(text_join(rest.items, ", "));
    ok(())
}
```

```text
sent after approved
review, corrected
draft
```

### `collections.Stack`

Wrap a list in bottom-to-top order. Start empty with `c.Stack(list<text>())` when the module alias is `c`.

### `collections.stack_size`

Count the items in the stack.

### `collections.stack_peek`

Return the top item, or `none()` when the stack is empty.

### `collections.stack_push`

Place one value on top of the stack.

### `collections.stack_extend`

Push a list in order. The last value becomes the new top.

### `collections.stack_pop`

Return `some((value, remaining))`, or `none()` on an empty stack.

### `collections.stack_pop_many`

Pop an exact number of items in top-first order. Asking for too many gives `none()`. Zero returns an empty list alongside the unchanged stack.

### `collections.stack_replace`

Exchange the top value for a new one. Return the previous value and updated stack, or `none()` when empty.

### `collections.stack_swap`

Exchange the top two items. Return `none()` when there are fewer than two.

## Keep several values per key

Use an ordered multimap for repeated headers, tags or search results. Keys sort in ascending order. Values within one key keep insertion order and may repeat.

```rustv playground
use std collections as c;

fn main() {
    let books = c.multimap([("science", "Ocean"), ("art", "Ink"), ("science", "Light")]);
    let extra = c.multi_add(books, "art", "Blue");
    let all = c.multi_extend(extra, "art", ["Ink", "Rose"]);
    print(text_join(c.multi_keys(all), ", "));
    print(text_join(c.multi_get(all, "art"), ", "));
    if c.multi_contains(all, "science", "Light") {
        print(f"{c.multi_count(all)} entries");
    }
    let restored = c.MultiMap(all.groups);
    print(f"{list_len(c.multi_entries(restored))} pairs");
}
```

```text
art, science
Ink, Blue, Ink, Rose
6 entries
6 pairs
```

### `collections.MultiMap`

Wrap an existing map of lists. An explicit empty list remains a key until removed. Use `collections.multimap` to build groups from pairs.

### `collections.multimap`

Group pairs by their first element, preserving every second element. Use a typed empty list for an empty multimap.

### `collections.multi_add`

Append one value to the group, creating the key when needed.

### `collections.multi_extend`

Append values in order. An empty list leaves the map unchanged.

### `collections.multi_get`

Return the list for one key. An absent key gives an empty list.

### `collections.multi_contains`

Test for a particular key and value together. Values must support equality.

### `collections.multi_keys`

List the distinct keys in ascending order.

### `collections.multi_count`

Count all values across the groups, including duplicates.

### `collections.multi_entries`

Expand the groups into ordered key and value pairs. Empty groups contribute no pairs.

## Edit and reverse groups

Merge a second index into the first. Drop one occurrence, take a whole group or reverse the relation to find every key associated with a value.

```rustv playground
use std collections as c;

fn main() {
    let a = c.multimap([("left", "A"), ("right", "A")]);
    let b = c.multimap([("left", "B"), ("left", "A")]);
    let all = c.multi_merge(a, b);
    let fewer = c.multi_remove(all, "left", "A");
    let (left, remaining) = c.multi_take(fewer, "left");
    print(text_join(left, ", "));
    print(text_join(c.multi_keys(remaining), ", "));
    print(text_join(c.multi_get(c.multi_invert(all), "A"), ", "));
}
```

```text
B, A
right
left, left, right
```

### `collections.multi_merge`

Append values from the right index after those in the left. Empty incoming groups add no values.

### `collections.multi_remove`

Remove the first matching value from a group, dropping the key when the last value goes. Missing pairs leave the multimap unchanged.

### `collections.multi_take`

Return the entire group and the remaining index. A missing key gives an empty list alongside the original index.

### `collections.multi_invert`

Swap keys and values, preserving repeated pairs. Both types must support ordering. Each new group lists the original keys in ascending order.

## Keep the newest samples

A ring keeps at most `capacity` items in arrival order. Reading index zero gives the oldest item. A push reports the value it displaced. Keeping the earlier ring gives you an independent snapshot.

```rustv
use std collections as c;

fn main() {
    let log = c.ring_extend(c.ring::<text>(3), ["a", "b", "c"]);
    let (removed, next) = c.ring_push(log, "d");
    print(option_unwrap_or(removed, "empty"));
    print(text_join(c.ring_values(next), " "));
    if let some((first, rest)) = c.ring_pop(next) {
        print(first);
        print(text_join(c.ring_values(rest), " "));
    }
    let saved = c.Ring(log.capacity, log.head, log.count, log.slots);
    let small = c.ring_resize(saved, 1);
    print(option_unwrap_or(c.ring_get(small, 0), "empty"));
}
```

```text
a
b c d
b
c d
c
```

### `collections.ring`

Create an empty [ring](../api-types.md#collectionsring) with a maximum number of items. Storage grows as the ring fills.

### `collections.ring_get`

Read an item by age, starting at the oldest. An index at or beyond `count` returns `none()`.

### `collections.ring_push`

Return the displaced item, if any, and the new ring. At capacity zero the incoming item comes straight back. A full ring reuses its oldest slot.

### `collections.ring_pop`

Return the oldest value and the ring with that slot cleared. An empty ring returns `none()`.

### `collections.ring_extend`

Append a list in order. If the input covers the entire window, the operation skips the discarded prefix.

### `collections.ring_values`

Collect the current items from oldest to newest, including when storage wraps.

### `collections.ring_resize`

Change the capacity. Shrinking keeps the newest items. Growing preserves all current items.

### `collections.Ring`

Construct a ring from its storage fields. Prefer `ring` for new buffers. When restoring a snapshot, preserve its capacity, head, count and slots together.

## Pack flags into words

A [bitset](../api-types.md#collectionsbitset) stores one flag per index in the range `0..size`. The operations below use 64 bits per word. Updates return a new value and check the index.

```rustv
use std collections as c;

fn main() -> result<unit> {
    let a = option_ok_or(c.bitset_from(70, [1, 63, 64, 64]), "first")?;
    let b = option_ok_or(c.bit_set(c.bitset(70), 64, true), "second")?;
    let all = option_ok_or(c.bit_union(a, b), "size")?;
    let shared = option_ok_or(c.bit_intersection(a, b), "size")?;
    let extra = option_ok_or(c.bit_difference(a, b), "size")?;
    let diff = option_ok_or(c.bit_xor(a, b), "size")?;
    let restored = c.BitSet(all.size, all.words);
    let next = option_ok_or(c.bit_toggle(restored, 1), "index")?;
    print(f"{c.bit_count(all)} {c.bit_count(shared)} {extra == diff}");
    for index in c.bit_indices(next) { print(int_text(index)); }
    print(f"{c.bit_has(b, 1)} {c.bit_count(c.bit_complement(b))}");
    ok(())
}
```

```text
3 1 true
63
64
false 69
```

### `collections.bitset`

Allocate clear flags for `size` positions. Size zero gives an empty bitset.

### `collections.bitset_from`

Set a list of indices. Repeated indices count once. An out-of-range index returns `none()`.

### `collections.bit_has`

Read a flag. Indices outside the range return `false`.

### `collections.bit_set`

Set or clear one flag. An invalid index returns `none()`.

### `collections.bit_toggle`

Invert one flag or return `none()` for an invalid index.

### `collections.bit_count`

Count the set bits across all words.

### `collections.bit_indices`

Collect set indices in ascending order. Clear bits are skipped.

### `collections.bit_union`

Combine flags set in either input. All two-input bitset operations return `none()` when sizes differ.

### `collections.bit_intersection`

Keep the flags set in both inputs of the same size.

### `collections.bit_difference`

Keep flags set in the left input and clear in the right. The sizes must match.

### `collections.bit_xor`

Keep flags set in exactly one input. The sizes must match.

### `collections.bit_complement`

Flip every flag in the declared range, leaving unused high bits clear.

### `collections.BitSet`

Restore the size and packed words together. The least significant bit of word zero holds index zero. Use the exact number of words and keep all padding bits clear. For checked construction from indices, use `bitset_from`.

## Keep keys in insertion order

A hash map uses [hashable keys](../language.md#hashable-keys). Updating an existing key leaves it in place. Removing a key and inserting it again moves it to the end. Choose a built-in `map` when you need sorted keys or ranges.

```rustv
use std collections as c;

fn main() -> result<unit> {
    let mut stock = c.hash_map::<text, int>();
    stock = c.hash_put(stock, "green", 3);
    stock = c.hash_put(stock, "red", 4);
    stock = c.hash_put(stock, "green", 9);
    print(text_join(c.hash_keys(stock), " "));
    let copy = c.HashMap(stock.count, stock.heads, stock.links, stock.rows);
    let (amount, rest) = c.hash_take(copy, "green");
    print(int_text(option_ok_or(amount, "missing")?));
    let more = c.hash_from([("blue", 3), ("green", 2), ("red", 5)]);
    let compact = c.hash_compact(c.hash_remove(more, "missing"));
    if c.hash_values(rest) != [4] || !c.hash_contains(compact, "green") ||
        c.hash_get(compact, "blue") != some(3) { return err("stock"); }
    let rows = c.hash_entries(compact);
    print(text_join([for (key, _) in rows { key }], " "));
    ok(())
}
```

```text
green red
9
blue green red
```

### `collections.hash_map`

Create an empty [hash map](../api-types.md#collectionshashmap). Use `hash_map::<K, V>()` to provide a key type and value type. Read `table.count` for the number of live keys.

### `collections.hash_from`

Collect key and value pairs. Each key keeps its first position and last value.

### `collections.hash_get`

Look up a key, returning `none()` on a miss. A present key storing `none()` returns `some(none())`. Lookups check equality within one bucket, including when hash codes collide.

### `collections.hash_contains`

Check whether the key has a row, regardless of its value.

### `collections.hash_put`

Insert or replace one entry. Assign the returned table back to the same variable to reuse its storage when possible. Updating a shared snapshot can copy the table.

### `collections.hash_take`

Return the previous value as an option together with the remaining map. A missing key returns `none()` and the unchanged map.

### `collections.hash_remove`

Return a map without the key. Other keys keep their relative positions.

### `collections.hash_entries`

List the live key and value pairs in insertion order. Use these pairs to save or transfer a map and rebuild it with `hash_from`.

### `collections.hash_keys`

List each current key once in insertion order.

### `collections.hash_values`

List the current values in the same order as `hash_keys`, preserving duplicates.

### `collections.hash_compact`

Rebuild the buckets and remove vacant rows without changing insertion order. This takes time proportional to the number of stored rows. Normal updates resize and reclaim space automatically.

### `collections.HashMap`

Reconstruct a snapshot from the count, bucket heads, links and rows of the **same map in this process**. Keep these fields together and unchanged. Bucket positions depend on a process-local hash seed. For external data use `hash_from`.

## Combine hash sets

A [hash set](../api-types.md#collectionshashset) lists distinct values in order of first appearance. The left set determines the order of shared elements.

```rustv
use std collections as c;

fn main() -> result<unit> {
    let first = c.hash_set(["red", "green", "red"]);
    let second = c.hash_set_insert(c.hash_set(["green"]), "blue");
    let saved = c.HashSet(first.entries);
    print(text_join(c.hash_set_values(c.hash_union(saved, second)), " "));
    print(text_join(c.hash_set_values(c.hash_intersection(saved, second)), " "));
    print(text_join(c.hash_set_values(c.hash_difference(saved, second)), " "));
    let rest = c.hash_set_remove(second, "green");
    if c.hash_set_contains(rest, "green") { return err("still present"); }
    print(int_text(c.hash_set_len(second)));
    ok(())
}
```

```text
red green blue
green
red
2
```

### `collections.hash_set`

Collect unique hashable values from a list. Write `hash_set::<text>([])` for an empty set of text.

### `collections.hash_set_insert`

Add a value at the end if absent and return the updated set.

### `collections.hash_set_remove`

Return a set without the value. Removing an absent value leaves the order unchanged.

### `collections.hash_set_contains`

Check membership using the same equality rules as `hash_get`.

### `collections.hash_set_values`

Get the distinct values in insertion order. Save this list to rebuild a set in another process.

### `collections.hash_set_len`

Read the number of distinct values without building a list.

### `collections.hash_union`

Keep the entire left set and append unseen values in their order from the right set.

### `collections.hash_intersection`

Keep values common to both sets, in the order of the left set.

### `collections.hash_difference`

Keep values in the left set that are absent from the right set.

### `collections.HashSet`

Restore the backing map from the `entries` field of a set in the same process. Use `hash_set` for ordinary construction.
