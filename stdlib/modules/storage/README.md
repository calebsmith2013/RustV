# Store application data

[The native RustV adapter](adapter.rv) gives the [slot and schema rules](../../../core/storage/README.md) a private file or a session snapshot. Native programs keep a namespace locked while reading, applying a checked change and publishing it. A failed operation leaves the original record in place.

The [browser worker](../../../web/runtime/saves.rv) validates the launch data and accepts replacements between game updates. The [page host](../../../web/player.js) owns the browser storage handles, publication locks and draft downloads. Preview, recording and replay sessions stay separate.

For [draft files](../../../docs/api/storage.md#inspect-a-downloaded-draft),
`adapter.rv` runs the same checked decoder used by the browser worker.
Only `backup` reads live slots. The other backup operations use their input
arguments alone.

Start with [the storage guide](../../../docs/api/storage.md). Run `python3 tests/stages/storage.py` for native file updates and `node tests/browser/storage_tabs.cjs` for concurrent browser saves.
