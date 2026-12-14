# Save progress and preferences

Use `std storage` for a few settings or a game's high score. Give your application a stable namespace such as `"comet-club"` and each value a key. The values are ordinary text. Anyone who can read the saved file or the page's browser storage can read them. Keep secrets out of these saves.

## Remember a player

Save a display name and an empty note. A missing slot gives `none()`. An empty string gives `some("")`. Read the keys in alphabetical order and remove the two demonstration slots before leaving.

```rustv playground
use std storage;

fn main() -> result<unit> {
    let app = "rustv.demo.player";
    storage.save(app, "player", "Val")?;
    storage.save(app, "note", "")?;
    for key in storage.keys(app)? {
        if let some(value) = storage.load(app, key)? {
            print(f"{key} = [{value}]");
        }
        storage.remove(app, key)?;
    }
    print(f"{list_len(storage.keys(app)?)} slots left");
    return ok(());
}
```

```text
note = []
player = [Val]
0 slots left
```

### `storage.save`

Create or replace a value. Namespaces and keys use 1 through 64 lowercase ASCII letters, digits, dots, dashes or underscores. Begin with a letter or digit. Each value can occupy up to 32 KiB of UTF-8 text. One namespace holds up to 128 slots and 128 KiB of keys and values. A storage session in memory or in a browser has a combined budget of 128 KiB across up to 16 namespaces.

### `storage.load`

Read a value by namespace and key. Check the outer `result` for invalid names, damaged data or file access errors. The inner `option` tells you whether there was a saved value.

### `storage.keys`

Return the keys in a namespace, sorted by name. This list is a snapshot. Removing a slot while iterating leaves the list intact.

### `storage.remove`

Remove one slot. Return `true` when the slot existed and `false` if it was already absent.

## Beat a high score

Submit three runs and show the best so far. A real game can keep the same key between runs. This example clears its own score so that you can repeat the exercise.

```rustv playground
use std storage;

fn main() -> result<unit> {
    let app = "rustv.demo.scores";
    let board = if storage.persistent() { "personal" } else { "practice" };
    storage.remove(app, board)?;
    for points in [12, 8, 27] {
        let best = storage.best(app, board, points)?;
        print(f"Score {points}, best {best}");
    }
    storage.remove(app, board)?;
    return ok(());
}
```

```text
Score 12, best 12
Score 8, best 12
Score 27, best 27
```

### `storage.best`

Keep the larger of the submitted `int` and the saved score. A new board starts with the submitted value. A value that cannot be read as an unsigned integer gives an error. On the desktop, the whole comparison and update runs under the namespace's file lock, including when two programs submit scores together.

### `storage.persistent`

Check which storage mode the program started with. A persistent session can still encounter a full disk, browser quota or permission error. Handle the results of the individual calls.

- Native programs save under `rustv-saves` in the user's data directory. RustV uses `XDG_DATA_HOME` or `~/.local/share` on Linux, `~/Library/Application Support` on macOS and `LOCALAPPDATA` on Windows. Set `RUSTV_STORAGE_DIR` to an absolute path to choose a different parent.
- A standalone [Lantern web game](../lantern-web.md) can store progress in the current browser for that page's origin and path. Successful frame updates publish changed values. Keep the same path to find existing saves. If a second window changes the data or the browser refuses a write, the player displays a warning. Moving the HTML elsewhere does not transfer any saved progress.
- Playground runs, native frame captures, recordings and replays start with empty temporary storage. Their changes stay in memory. A browser that blocks access to local storage also uses temporary saves.

## Upgrade a save

Use a separate slot for each adventure. Load with the highest version your game understands. Decode older data before you write a new version. An optional field lets this game read saves made before it counted stars.

```rustv playground
use std storage;
use std json;

json struct Trip(int level, option<int> stars);

fn main() -> result<unit> {
    let game = "maple-demo";
    storage.save_versioned(game, "trip", 1, "{\"level\":2}")?;
    if let some(save) = storage.load_versioned(game, "trip", 2)? {
        let old: Trip = json.decode(save.data)?;
        let next = Trip(old.level, some(3));
        storage.save_versioned(game, "trip", 2, json.encode_record(next)?)?;
        print(f"Upgraded version {save.version} at level {old.level}");
    }
    storage.remove(game, "trip")?;
    return ok(());
}
```

```text
Upgraded version 1 at level 2
```

### `storage.load_versioned`

Read a [versioned save](../api-types.md#storagesave). A missing slot returns `ok(none())`. A malformed envelope or a version above `supported` returns an error. Inspect `version` before decoding `data` into a record. Reading alone never upgrades a slot.

### `storage.save_versioned`

Store one JSON value with its schema version. An invalid payload, a damaged envelope or an existing higher version leaves the slot unchanged. The 32 KiB limit includes the JSON wrapper. Desktop writers check the previous version while holding the namespace lock. Ordinary `storage.save` slots keep their original text format. Use a new key when migrating plain text to a versioned slot.
