# Lend equipment with SQLite

[The lending app](lending.rv) tracks a small equipment cupboard. Use a
new file in an existing private folder. From the repository root, build
the [standalone kit](../../docs/toolchain.md#use-packages-in-a-standalone-command)
with system SQLite, or use `build/rustv` from the full SDK.

```sh
make standalone-sdk
build/standalone-sdk/rustv build examples/database/lending.rv -o build/lending
build/lending build/cupboard.db init
build/lending build/cupboard.db add "Field tripod"
build/lending build/cupboard.db take "Field tripod"
build/lending build/cupboard.db list
```

The list shows up to 100 labels in order. After these commands it shows
one item with no copies available and two movements.

```json
[{"available":0,"label":"Field tripod","movements":2}]
```

Run `take` a second time to see the row-count check reject the withdrawal.
Use `add` to return an item or add another copy. Repeating `init` leaves
an existing file alone. Each label is a bound value. The application owns
the SQL and checks the database header before writing.

The [writer](../../docs/api/sqlite_store.md) commits the stock change
and the history entry together. A [snapshot](../../docs/api/sqlite.md)
reads the resulting counts. Run the test with a temporary database.

```sh
build/standalone-sdk/rustv test examples/database/lending.rv
```
