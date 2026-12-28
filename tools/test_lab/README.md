# Test Lab

Run `make test-lab` at the RustV repository root to explore the current
catalog and its test results. See [Run the contract tests](../../docs/contract-tests.md)
for filtering, replay, measurement, exports and the local access model.

- `main.rv` loads the assets and starts the local service or writes an
  offline report. `server.rv` handles the session, queue and history.
- `model.rv` validates saved runs. `directory.rv` reads the compiler,
  editor and target tables. `evidence.rv` links tests to function names
  and specific reviewed assertions. Reports supply observations.
  `verify.rv` checks selected suites, an area, a complete run or a set of three stages.
  Its single-stage checks also drive **Release checks** on each report.
  Use [the three-stage command](../../docs/contract-tests.md#verify-a-full-run-or-compare-three-stages)
  to compare inputs and platform modes across reports.
- `domains.rv` defines the exact finite inputs shown in the report and
  verifies evidence for [each loop](../../docs/contract-tests.md#verify-exhaustive-checks).
- `view.rv` and `compare.rv` render reports. The browser files handle
  layout, search, keyboard controls and interaction with the server.

## Review a check

Read the assertion in `tests/contracts/`. In `checks.tsv` enter one
tab-separated row per test case with its category, exact suite, exact
case name, space-separated target names and a short statement of the
property tested. Include only functions whose behavior the case actually
checks. Keep calls used to prepare inputs or expected values out of the
list. The case must reference each target directly or through a helper.

`make check-contracts` checks the complete manifest against the current
catalog and exercises mismatches, stale reports and partial results.
Use **Refresh suites** after editing the manifest. Test Lab also reads it
at startup, after a run and on each verification or export. If a refresh
fails, correct the file and refresh again. Run
`python3 tests/test_lab.py --browser` with Playwright and Chromium to
verify the live and offline controls.

Use [`--verify-suites`](../../docs/contract-tests.md#verify-selected-suites) for a
focused report. Expand **Safety checks** in a suite to see its reviewed
assertions, linked functions and missing trial hits.

Use `build/contracts/test-lab --verify-checks compiler REPORT.json`
to require a current source identifier, a passing case and an input
trial hit for each named function in every reviewed compiler check.
The inventory comes from the checkout. A missing suite or a new
function without a review fails verification. See the
[command guide](../../docs/contract-tests.md#verify-reviewed-checks)
for running and saving a suitable report.

Run `build/contracts/test-lab --verify-inputs [--focused] REPORT.json`
to [check every test case](../../docs/contract-tests.md#verify-every-test-case)
for an input sequence and every referenced function for a hit during
that test’s trials. Use `--focused` for selected suites. The same check
runs for every stage in `--verify-release`. On live and saved reports,
**Release checks** shows **Inputs per test** for the displayed suites.
Choose **Review fixed examples** or **Review missed calls** when a gap
appears to open the corresponding tests.

Run `build/contracts/test-lab --verify-compiler REPORT.json` for a
[measured compiler run](../../docs/contract-tests.md#verify-compiler-trials).
Choose **Review trial gaps** in the report to see which lines and
outcomes the input trials missed. **Add to selection** includes suites
for matching functions on all pages. **Copy command** uses the saved
input settings for those suites.

To check one or more functions in a saved report, run
`build/contracts/test-lab --verify-coverage AREA FUNCTION... REPORT.json`.
[Choose the measurement](../../docs/contract-tests.md#verify-individual-functions)
that matches the implementation you exercised.

Use `build/contracts/test-lab --verify-full REPORT.json` for a complete
run. Supply three report paths to check stages 0, 1 and 2 together with
matching input settings and per-case counts. The [full run guide](../../docs/contract-tests.md#verify-a-full-run-or-compare-three-stages)
includes the commands for collecting all three reports. Use
`--verify-stage-calls` with those three paths to also compare the functions
reached during each property's trials. Differences include indirect calls
and can reflect timing, particularly in network tests. The command
lists up to twelve differences. In the linked HTML reports, expand
**Trial calls varied across stages** to search every pair and copy a
rerun command for the matching suites across all pages.

For a [focused comparison](../../docs/contract-tests.md#compare-selected-suites-across-stages),
pass `--focused` immediately after `--verify-stage-calls` or
`--export-stages`. Collect three measured reports for the same suites
and inputs. Each page shows the number of selected suites.
