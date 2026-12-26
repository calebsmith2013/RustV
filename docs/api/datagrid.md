# Browse a virtual table

Keep the records in your application and give `std datagrid` a count. It stores column geometry and a few positions. A million rows and a dozen rows take the same space in the widget. Only fetch or format the interval reported by `window`. Read positions in display order and use your own identifier to keep a pinned item across a sort or a filter.

[Signal Desk](../../examples/lantern/signal_desk.rv) combines a search form, a table, a detail chart, a [review of pending edits](#review-a-batch-of-changes) and CSV clipboard support. Use [Lantern](lantern.md#browse-a-table) to supply input and draw the result or drive the grid with [UI events](ui.md) without a window.

## Format visible rows

Give every column a [track](layout.md). This example uses a fixed index and a flexible value. The head consumes one row. A 16-pixel scrollbar strip is always reserved at the right, so adding records never changes the column widths.

```rustv playground
use std datagrid as d;
use std layout as l;

fn main() -> result<unit> {
    let columns = [d.Column("Row",l.fixed(84),false),d.Column("Value",l.flex(50,1),true)];
    let grid = d.create(l.Rect(10,20,300,100),25,columns,1000000)?;
    let end = d.offset(grid,1000000);
    let view = d.window(end);
    let heads = d.headers(end);
    let fields = d.columns(end);
    let name = fields[1].title;
    let width = heads[1].width;
    print(f"{name} column, {width} pixels");
    for i in view.first..view.end { print(int_text(i)); }
    ok(())
}
```

```text
Value column, 200 pixels
999997
999998
999999
```

### `datagrid.Column`

Supply a title, a layout track and whether the user can sort by this column. Include room for the heading and an indicator.

### `datagrid.create`

Supply a valid rectangle, a common height for headers and body rows, 1 to 256 columns and a row count. Use a height of at least two pixels and leave room for the heading and one complete row. Reject tracks that do not fit and zero-width columns. A zero row count is valid. The new grid starts without focus or selection.

### `datagrid.columns`

Return the column descriptions in display order.

### `datagrid.headers`

Return the header rectangles, one per column. Fixed tracks may leave unused space at the right. Column widths stay the same down the table.

### `datagrid.window`

Return the visible interval `first..end`, dimensions and scrollbar geometry. Rows start at zero. Bottom padding below the last complete row never receives a hit. The thumb fills its track when all rows fit.

### `datagrid.offset`

Move a given row to the top where possible. Clamp the position so a full last page remains visible. Moving the viewport explicitly cancels pointer capture.

## Move a selection

A selection is a rectangle with a fixed anchor and a moving end. The active end determines what Enter opens. In a clipboard handler iterate the row interval, take the matching column slice and give it to [csv.row](csv.md). Keep a separate limit on how much data to copy when the source can be very large.

```rustv playground
use std datagrid as d;
use std layout as l;
use std ui;

fn main() -> result<unit> {
    let fields = [d.Column("Time",l.flex(48,1),false),d.Column("Depth",l.flex(48,1),false)];
    let grid = d.create(l.Rect(0,0,200,96),24,fields,40)?;
    let start = d.select(d.focus(grid,true),d.Cell(2,0),false)?;
    let block = d.select(start,d.Cell(4,1),true)?;
    let area = option_ok_or(d.selected(block),"empty selection")?;
    let next = d.step(block,ui.key(ui.Key::Enter));
    let open = option_ok_or(d.opened(next),"nothing opened")?;
    let here = option_ok_or(d.active(next),"no active cell")?;
    print(f"{d.includes(area,d.Cell(3,0))}");
    print(f"{open == here && d.focused(next)}");
    print(f"{is_none(d.active(d.clear(next)))}");
    ok(())
}
```

```text
true
true
true
```

### `datagrid.Cell`

Identify a row and column, both zero based. These are display coordinates. Check them against the current record order before using them as indices.

### `datagrid.select`

Select a cell and reveal it. Pass true to extend from the previous anchor. Without an anchor, either choice selects a single cell. Reject a position outside the dataset.

### `datagrid.selected`

Read the selected rectangle. The end positions are exclusive even when the user drags left or up.

### `datagrid.includes`

Check whether a selection contains the given cell.

### `datagrid.active`

Return the moving end of the selection. It can be outside the viewport after a scroll.

### `datagrid.clear`

Drop the selection and cancel capture. Keep keyboard focus, sort order and scroll position.

### `datagrid.focus`

Set keyboard focus and release any pointer capture. Blurring a grid preserves its selection.

### `datagrid.focused`

Check whether keyboard commands apply to this grid.

### `datagrid.opened`

Read the Enter or Space action for this step. Without a selection, the first press selects the top left visible cell. Handle an action before delivering another event.

## Drag and scroll

A press selects a cell. Drag over other cells to extend the rectangle. Dragging the thumb scrolls without changing the active item. Clicking the track outside the thumb moves a page. Watch for the end of capture even when the pointer leaves the table.

```rustv playground
use std datagrid as d;
use std layout as l;
use std ui;

fn main() -> result<unit> {
    let cols = [d.Column("Message",l.flex(72,1),true)];
    let grid = d.create(l.Rect(8,8,240,100),25,cols,300)?;
    let press = d.step(grid,ui.pointer(22,36,true,true,false));
    let end = d.step(press,ui.pointer(22,80,false,false,true));
    print(f"{d.captured(press) && !d.captured(end)}");
    print(f"{d.hovered(end) == d.hit(end,22,80)}");
    let cell = option_ok_or(d.bounds(end,d.Cell(1,0)),"cell hidden")?;
    print(int_text(cell.y));
    let next = d.page(end,true,false);
    let back = d.scroll(next,false,1);
    let short = d.resize(back,l.Rect(0,0,230,100),25,4)?;
    print(int_text(d.window(short).first));
    ok(())
}
```

```text
true
true
58
1
```

### `datagrid.step`

Process one UI event. Press inside to focus or outside to blur. Feed held and release samples while dragging. Escape clears the selection and cancels capture. Arrow keys move the active cell. Home and End move along a row. Set the event's `word` flag to jump to an edge and `shift` to extend. The All key selects the full table. Tab and Shift+Tab traverse cells and leave focus at either end. Empty grids retain focus until explicitly blurred.

### `datagrid.hit`

Return the displayed cell at this point. Headers, empty space, the track and the right and bottom edges return none.

### `datagrid.bounds`

Return the pixel rectangle for a visible data cell. A cell outside the viewport or dataset has no box.

### `datagrid.hovered`

Read the data cell beneath the latest pointer sample.

### `datagrid.captured`

Check for a heading press, range drag or captured scrollbar thumb.

### `datagrid.page`

Move the selection and viewport by one screen of complete rows. The first flag chooses forward or backward, the second extends a selection. Stop at the first or last row.

### `datagrid.scroll`

Move the viewport by a row count, down for true and up for false. Use this when adapting a custom scroll control. The selection stays in place.

### `datagrid.resize`

Recompute the geometry and clamp the viewport after a size or count change. Cancel capture. A selection that no longer fits is cleared. Clear it explicitly if surviving positions refer to different records.

## Apply an ordering

Press and release on the same sortable header to cycle through ascending, descending and source order. A focused cell also accepts Control+Space. The table records a request. Reorder the data or query the backing store only when that request changes.

```rustv playground
use std datagrid as d;
use std layout as l;

fn main() -> result<unit> {
    let column = d.Column("Score",l.flex(88,1),true);
    let grid = d.create(l.Rect(0,0,180,96),24,[column],3)?;
    let high = d.sort(grid,some(d.Sort(0,true)))?;
    let by = option_ok_or(d.sorting(high),"no order")?;
    let names = ["Ana","Bea","Sam"];
    for i in d.order([7,9,9],by.descending) { print(names[i]); }
    ok(())
}
```

```text
Bea
Sam
Ana
```

### `datagrid.Sort`

Supply a column index and a descending flag. Use none for source order.

### `datagrid.sort`

Request an order explicitly. Reject unknown or unsortable columns. Changing the sort key or direction clears the selection and returns to the first page.

### `datagrid.sorting`

Read the current sort request. When using a row index, derive every new permutation from the same source order to keep ties predictable.

### `datagrid.order`

Return the permutation of input positions for ascending or descending keys. Keys must implement `ord`. Ties keep their input order in both directions. This optional helper sorts all keys in memory. Use a backing index instead for an unbounded source.

## Edit a row across a sort

Use a stable application key such as a record ID for each row. Pass the cell's original text with each revision. The edit store survives resorting independently of the viewport.

```rustv playground
use std datagrid as d;
use std layout as l;

fn main() -> result<unit> {
    let stock = d.create(l.Rect(0, 0, 180, 100), 20,
        [d.Column("Units", l.flex(32, 1), true)], 500)?;
    let pending = d.edits(stock, 10)?;
    let typed = d.revise(pending, "apples", 0, "3", "-1", none())?;
    let first = option_ok_or(d.draft(typed, "apples", 0), "missing")?;
    let blocked = d.reject_edit(typed, first, "Enter a positive count")?;
    let fixed = d.revise(blocked, "apples", 0, "3", "12", none())?;
    let current = d.cancel_edit(fixed, first);
    let rows = d.drafts(current);
    let sorted = d.sort(stock, some(d.Sort(0, true)))?;
    let shown = d.resume_edit(sorted, current, rows[0], 410, "apples")?;
    if !d.focused(shown) { return err("focus"); }
    let (rest, write) = d.commit_edit(current, rows[0], "apples", "3")?;
    if let some(change) = write { print(change.row + " " + change.value); }
    if list_len(d.drafts(rest)) != 0 { return err("pending"); }
    ok(())
}
```

```text
apples 12
```

### `datagrid.edits`

Reserve room for 1 to 4,096 active cells with the grid's column definitions. The number of rows does not affect storage. Keep one sequence for each grid.

### `datagrid.revise`

Stage the full replacement text and an optional error. Supply a nonblank row key of up to 1,024 bytes, the zero-based column, original text and new text of up to 16,384 bytes each. A message must be nonblank and at most 4,096 bytes. These values must be single-line UTF-8 without control characters. Each revision replaces that cell's message and advances the counter. Changing the original requires cancelling the old draft first.

### `datagrid.draft`

Look up the current revision by row key and column. An unedited cell gives `none()`.

### `datagrid.drafts`

List all active cells in the lexical order of their decimal column, a colon and row key. This order is independent of the current sort and scroll position.

### `datagrid.reject_edit`

Attach an issue to the revision a validator actually inspected. Ignore a stale reply. Fetch the updated revision before acting on the rejected draft.

### `datagrid.cancel_edit`

Use on Escape. Remove the specified revision if still current. The original record stays in the application.

### `datagrid.resume_edit`

After a sort or reload, supply the current row number and its actual key. Verify the columns, key, revision and row bounds before focusing and revealing the cell.

### `datagrid.commit_edit`

Use on Enter. Supply the actual key and current value from the underlying store. A changed record or outstanding issue fails the commit. Retain the returned edit state before applying the optional change. An old request or unchanged value gives no write. For external storage, compare the original value again in the write transaction.

## Review a batch of changes

Use a single review when several cells must change together. Give each `CellValue` the same row key and zero-based column as its draft. The order of the values can differ from the order in the review.

```rustv playground
use std datagrid as d;
use std layout as l;

fn main() -> result<unit> {
    let grid = d.create(l.Rect(0, 0, 180, 100), 20,
        [d.Column("Units", l.flex(32, 1), true)], 2)?;
    let stock = [d.CellValue("pears", 0, "7"), d.CellValue("apples", 0, "3")];
    let edits = d.edits(grid, 2)?;
    let take = d.revise(edits, "pears", 0, "7", "5", none())?;
    let give = d.revise(take, "apples", 0, "3", "5", none())?;
    let batch = d.review(give)?;
    let expected = d.Change("apples", 0, "3", "5");
    if d.changes(batch)[0] != expected { return err("unexpected change"); }
    for item in d.changes(batch) {
        print(item.row + " " + item.before + " -> " + item.after);
    }
    let (saved, updated, undo) = d.apply_batch(give, batch, stock)?;
    let (_, restored, _) = d.apply_batch(saved, undo, updated)?;
    if restored != stock { return err("undo failed"); }
    print(restored[0].value);
    ok(())
}
```

```text
apples 3 -> 5
pears 7 -> 5
7
```

### `datagrid.CellValue`

Describe one stored value by its stable row key, zero-based column and current text. A sort can change the visible row number without changing this key. Pass the latest values in the order you want to keep.

### `datagrid.Change`

Describe a single proposed replacement with a row key, column, previous text and new text. Constructing a `Change` creates a data record. To apply edits, obtain a batch from `datagrid.review`.

### `datagrid.review`

Freeze the current edits for confirmation. A message on any draft blocks review. At least one cell must change. The returned `Batch` includes the revision of the entire edit store. Typing and then restoring the same text still requires a new review.

### `datagrid.changes`

List just the changed cells in draft order. Each `Change` gives the row key, column, original text (`before`) and replacement (`after`). Show this list when asking for confirmation.

### `datagrid.apply_batch`

Pass the latest edit state, the reviewed batch and the current values. Every changed key must occur exactly once with its original text. Other entries pass through. A failure leaves the inputs intact. Success returns the cleared edit state, the updated values in input order and an inverse batch. Use `d.apply_batch(saved, undo, updated)` to undo. The next inverse will redo the change.

Keep the latest state and values together. A later edit invalidates the inverse. A batch cannot detect a caller restoring an old state or a concurrent write elsewhere. To persist to a database, compare every original and write the replacements in the same transaction. Publish the new state only after that transaction succeeds.

[Signal Desk](../../examples/lantern/signal_desk.rv) shows how to keep drafts through a sort, review hidden rows and recover from a failed save.

## Compare concurrent edits

Two people open an inventory count of seven pears. One enters five
while the other saves eight. Show all three numbers so the person
reviewing the correction can decide. Another row can change without
needing a decision. If both people enter the same count, there is
nothing to resolve or undo.

```rustv playground
use std datagrid as d;
use std layout as l;

fn main() -> result<unit> {
    let grid = d.create(l.Rect(0,0,180,100),20,[d.Column("Units",l.flex(32,1),true)],2)?;
    let edits = d.revise(d.edits(grid,2)?,"pears",0,"7","5",none())?;
    let latest = [d.CellValue("pears",0,"8"),d.CellValue("apples",0,"11")];
    let comparison = d.reconcile(edits,d.review(edits)?,latest)?;
    let pear = d.conflicts(comparison)[0];
    print(pear.row + " began at " + pear.original);
    print("My count " + pear.proposed + ", saved count " + pear.saved);
    let answers = [d.Resolution(pear,true)];
    let (clean,updated,undo) = d.resolve_batch(edits,comparison,answers,latest)?;
    print("After approval " + updated[0].value);
    let (unused,restored,redo) = d.apply_batch(clean,option_ok_or(undo,"missing undo")?,updated)?;
    if restored != latest { return err("another change was lost"); }
    print("After undo " + restored[0].value);
    ok(())
}
```

```text
pears began at 7
My count 5, saved count 8
After approval 5
After undo 8
```

### `datagrid.reconcile`

Compare a reviewed batch with current values. The edit state must still
match the review. Supply exactly one current value for each changed cell.
A changed row can move or be hidden by a filter. Its stable key must still
be present. The same call works for an inverse batch during undo or redo.

### `datagrid.conflicts`

Return cells where the saved text differs from both the original and
the proposed text, in review order. The comparison also remembers changed
cells that did not need a decision.

### `datagrid.Resolution`

Pair the exact conflict shown to the user with a choice. Pass `true`
to keep the local proposal or `false` to retain the saved value.

### `datagrid.resolve_batch`

Supply one answer per conflict, in any order. An empty list works when
there are no conflicts. Duplicate, missing or stale answers fail. The
function also rechecks the edit state and every compared cell, including
matching edits. Unrelated values pass through in the supplied order.

Keep the returned edit state, values and optional inverse together. An
undo restores the value displaced by each local write. Keeping every
saved value can leave no writes, in which case the inverse is `none()`.

For a file, read a versioned snapshot and use
[`storage.replace_versioned`](storage.md#save-only-if-the-record-is-current) when
saving. If someone changes the file after comparison, discard the
candidate result, keep the drafts and compare again. See the
[Signal Desk example](../lantern.md#inspect-rows-in-a-virtual-table).
