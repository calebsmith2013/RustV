# Give an edit an undo button

Import `std history` to keep earlier versions of a value. The same code
works with text, lists and your own records, including a game's state.
Store the data needed to draw the scene. A Lantern frame is a shared
drawing surface, so saving the handle would keep drawing into the same frame.

Try [Pocket Pixels](../index.html#play/pocket) to see how one drag becomes
a single edit, even when it changes many pixels.

## Step through the names of a boat

Save one state per edit. Try reducing the limit to one. The second undo
will stay on Pip, the oldest name the history still remembers.

```rustv playground
use std history as h;

fn main() {
    let mut boat = h.start("Fin", 2);
    boat = h.record(boat, "Pip");
    boat = h.record(boat, "Kite");
    if h.can_undo(boat) { boat = h.undo(boat); }
    print(boat.current);
    boat = h.undo(boat);
    print(boat.current);
    if h.can_redo(boat) { boat = h.redo(boat); }
    print(boat.current);
}
```

```text
Pip
Fin
Pip
```

### `history.start`

Start with a current value and room for up to `limit` earlier states. A limit of zero keeps only the current value. The lists start empty even for a large limit.

### `history.record`

Save the outgoing value, set the new current value and clear redo. The oldest state drops out when the history reaches its limit. Recording an equal value still counts as an edit.

### `history.can_undo`

Return whether an earlier value is available. Use this to enable an undo button.

### `history.undo`

Step back one value and keep the outgoing value for redo. At the beginning, return the history unchanged.

### `history.can_redo`

Return whether a later value is available on this branch.

### `history.redo`

Step forward one value. At the end, return the history unchanged.

## Keep a redo after an unchanged edit

Here a brush returns to the previous size. Confirming the same size keeps
the option of going forward. Change `4` to `5` in the call to
`record_if_changed` to start a different branch.

```rustv playground
use std history;

fn main() {
    let brush = history.Timeline([2], 4, [8], 3);
    let next = history.record_if_changed(brush, 4);
    let saved = history.clear(history.redo(next));
    print(f"Brush {saved.current}");
    print(f"{list_len(saved.past)} earlier sizes");
}
```

```text
Brush 8
0 earlier sizes
```

### `history.Timeline`

Construct a [timeline](../api-types.md#historytimeline) from two stacks, the current value and a limit. The last item on each stack is next. Keep the combined number of saved states within the limit when restoring a snapshot. Use `history.start` for a new history.

### `history.record_if_changed`

Record a different value. An equal value leaves both stacks untouched. The value must support equality, for example an `eq struct`.

### `history.clear`

Discard both stacks while keeping the current value and the limit.

## Check a move before saving it

Both callbacks receive the current value. A failed edit returns its
original error. The earlier history remains available.

```rustv playground
use std history as h;

fn spend(int coins) -> result<int> {
    if coins < 3 { return err("Need three coins"); }
    ok(coins - 3)
}

fn main() -> result<unit> {
    let start = h.start(1, 8);
    let found = h.edit(start, |coins| coins + 4);
    let paid = h.try_edit(found, spend)?;
    if let err(reason) = h.try_edit(paid, spend) { print(reason); }
    print(f"Left {paid.current}");
    let before = h.undo(paid);
    print(f"Before {before.current}");
    ok(())
}
```

```text
Need three coins
Left 2
Before 5
```

### `history.edit`

Call the supplied function once and record its return value as one edit.

### `history.try_edit`

Record the callback's successful value or return its error. The caller chooses the error type. External effects of the callback are outside the saved history.
