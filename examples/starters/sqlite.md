# Lending cupboard

Use the built-in SQLite packages to record stock changes in a local file.
Run the following commands in order in a fresh project.

```sh
rustv test
rustv run -- stock.db init
rustv run -- stock.db add "Canvas bag"
rustv run -- stock.db take "Canvas bag"
rustv run -- stock.db list
```

The test uses a temporary database. The run commands share `stock.db`.
Add schema changes in `start`, keep paired changes together in
`move_stock` and edit `stock` to change the report. Try taking an item
with no remaining stock and check the report again.
