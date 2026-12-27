# Browser checks

[docs_api.cjs](docs_api.cjs) exercises published examples and downloads.
[docs_worker.cjs](docs_worker.cjs) checks the playground worker.
[game_storage.cjs](game_storage.cjs) checks snapshot validation in both workers.
[storage_player.cjs](storage_player.cjs) drives two tabs of a real export.
Run `node tests/browser/storage_tabs.cjs` to check the shared page host in
Chromium and Firefox, including simultaneous publication and draft recovery.
[test_lab_browser.cjs](test_lab_browser.cjs) drives the live and offline
Test Lab through the fixtures in [test_lab.py](../test_lab.py).

Build the site with `make docs` before running `node tests/browser/docs_api.cjs`.
Run `python3 tests/test_lab.py --browser` with Playwright and Chromium for
the dashboard. See the [verification guide](../../PROJECT-CONTEXT/verification.md)
for browser prerequisites.
