# Edit a line of text

Import `use std editing;` to handle a single-line field in a game, terminal or editor. The [implementation](../../core/editing.rv) uses Unicode scalar positions. The first position is zero. A selection includes the text between its endpoints. Either endpoint can be on the left.

## Replace a selection

An anchor marks where the selection began. The caret follows the pointer or arrow keys. In this example the user selected a filename stem from right to left. The replacement fits three scalars before the suffix.

```rustv playground
use std editing;

fn main() {
    let name = editing.select("snow.txt", 4, 0);
    let range = editing.ordered(name);
    print(f"Selected {range.anchor} to {range.caret}");
    print(editing.selected(name));
    let next = editing.insert(name, "雪山道中", 7);
    print(next.value);
}
```

```text
Selected 0 to 4
snow
雪山道.txt
```

### `editing.select`

Create a line with two positions, clamping each to the length of the value. Pass the same index twice to place a caret. Use `~0` for the end.

### `editing.ordered`

Return a clamped line with its lower endpoint in `anchor` and upper endpoint in `caret`. Keep the original line for further movement to retain the direction of the selection.

### `editing.selected`

Read the selected text in document order. A collapsed selection returns an empty string.

### `editing.insert`

Insert committed input at the caret or replace the selection. The limit counts Unicode scalars, including the unchanged prefix and suffix. The operation skips control characters and Unicode line and paragraph separators. If nothing can be inserted, the original selection stays intact. Existing text outside the selection is preserved even if it already exceeds the limit.

## Move by words and extend a selection

Use `extend = true` for Shift with an arrow. A word is a run of characters between whitespace. Punctuation in a file name stays with the word.

```rustv playground
use std editing;

fn main() {
    let line = editing.Line("open 星.rv", 0, 0);
    let start = editing.word_boundary(line.value, 0, false);
    let name = editing.navigate(line, editing.Motion::WordRight, false);
    if name.caret == start {
        let highlighted = editing.navigate(name, editing.Motion::End, true);
        print(editing.selected(highlighted));
        print(editing.erase(name, true, true).value);
    }
}
```

```text
星.rv
星.rv
```

### `editing.Line`

Construct a line with a known value, anchor and caret. To clamp positions while loading an older saved selection use `editing.select`.

### `editing.word_boundary`

Find the nearest word start strictly before or after the caret. Set `backwards` to search toward the beginning. If there is no such word, the result is the corresponding end of the line.

### `editing.navigate`

Move using [`editing.Motion`](../api-types.md#editingmotion). Without extension, Left and Right collapse an existing selection to the requested side. A scalar step can move between a base letter and a combining mark. Font shaping and input method composition belong to the application.

### `editing.erase`

Remove a selection and leave the caret at its lower endpoint. With no selection, set `backwards` for Backspace or clear it for Delete. Set `word` to delete through the next word boundary in that direction.
