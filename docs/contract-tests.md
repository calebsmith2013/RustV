# Run the RustV contract tests

Use a source checkout with the [compiler build prerequisites](toolchain.md#bootstrap).
Run these commands at the repository root. The runner uses the native SDK
beside the selected compiler. Rebuild after changing a standard library body.
The compiler embeds the text sources used by the Unicode module.
If coverage reports a mismatch in `unicode_text.rs`, rebuild the
compiler stages and SDK together before retrying.

```sh
make compiler build/rustv2
python3 tools/contracts.py --list
python3 tools/contracts.py --strict
python3 tools/contracts.py compiler language --stage 2
python3 tools/contracts.py stdlib.bytes stdlib.encoding --seed 781273 --cases 1024
python3 tools/contracts.py kernel.fields kernel.heap --stage 2 --cases 256
python3 tools/contracts.py lantern --stage 2 --cases 256
```

Run `make check-contracts` to build the SDK, check the runner, test the
dashboard and run the complete inventory on stage 2. This saves a report
in `build/contracts/index.html`, including when a completed run has
failing tests. The [Linux service provider tests](#check-the-linux-service-and-git-providers)
require OpenSSL 3 on Linux.

Use `make check-contracts CONTRACT_FLAGS=--require-all` to have Test Lab
[verify the full report](#verify-reviewed-checks) after a passing run.
It checks the current catalog, the named trials for each function and
the [Windows](#check-the-standalone-win64-client) and
[Android](#check-the-android-client-on-a-linux-jvm) kits. Windows uses a
host simulation where Win64 support is unavailable. Android needs a
Linux JDK or a matching saved report.
If the sources change during the run, review the saved report, rebuild
and rerun the check.

## Use Test Lab

Run `make test-lab` and open the full address printed by the terminal.
The [RustV server](../tools/test_lab/main.rv) listens on the local
loopback interface. Keep the session link private. Anyone with access
to the local service and its key can run tests. Stop it with Ctrl+C.

Open [Exhaustive checks](#verify-exhaustive-checks) to see which input
ranges were checked in full.

Use **Functions** to look up a call without knowing its suite. Press
`/` to search by name, parameter, return type or target. Choose a module
or select a family such as **SDK** or **Lantern**. For example, search
for `postgres.connect`, open the signature and select a reviewed check
to see its test. Use **Clear filters** to start another search.

The **Suites** view counts functions in the standard library, compiler,
kernels and Lantern. **With input checks** shows which functions have
generated inputs in every named check. With a report for the current
sources, **Verified this run** counts the functions that passed all of
those checks in the report. Choose an area to see which functions still
need verification. A complete area opens its entire list. Choose the
total to browse **Tracked · All areas**.

Choose **Tracked · Standard library**, **Tracked · Compiler**,
**Tracked · Kernels** or **Tracked · Lantern** for a progress summary.
Select a module to narrow the counts. Search and status filters affect
the rows and leave the summary visible. **Reviewed functions** have at
least one linked assertion. **All checks use inputs** excludes a function
if any of its checks uses only fixed examples. **Verified this run**
also requires every named case and suite to pass and every case to
reach that function during an input trial. A dash means there is no
report for the current sources. Use **Needs verification** to find
functions that lack this evidence, including those without a review.

Read the three columns separately.

- **Direct tests** counts cases that name the function, including calls
  through a local test helper. One failed case marks the row failed.
  Some passing cases with others unrun give a partial result.
- **Execution** shows hits recorded by the runner, including indirect
  calls. A trial hit came from an input trial. **No hit recorded** also
  covers runs without probes. Enable measurement in **Configure** to
  collect evidence for library bodies.
- **Safety** covers the specific assertions listed under **Safety**.
  Filter by category to inspect input validation, resource limits,
  security, integrity or concurrency checks. **No safety check** finds
  functions that still need review. **Missing trial evidence** finds
  functions with at least one reviewed case that lacks a trial hit.
  A passing result describes the
  tested inputs and conditions. It cannot certify arbitrary programs
  or prove the absence of vulnerabilities.

To find bounds checks in **Functions**, choose **Tracked · Standard
library** and change **All review categories** to **Limits**. Choose
**No review in category** to see functions without a check tagged
**Limits**. Some tests check bounds as part of another category. Open a
row to read the assertions before deciding what to add.

The summary counts functions in the selected area and module. A function
with three matching checks counts once. Each row shows how many checks
use generated inputs, reached that function during a trial and passed
with both kinds of evidence. **All passed with trial hits** requires all
matching checks to meet those conditions. The **Safety** column still
covers every category. Use **Add to selection** or **Copy command** to
run the suites that call the matching functions.

In **Safety**, search for `test_kernel_wave_seek_limits` to inspect
the signed stream bound. Input 4 leaves only three bytes for the four-byte
WAVE tag. Search for `test_mssql_table_limits` to compare the row and
cell limits. Open a check to see its test, the functions it covers and
the result for the selected run.

In **Safety**, use **All input types** to show **Fixed examples**
or **Generated inputs**. The catalog identifies the type before a run.
Older catalogs without a list of properties show **Unknown type**.
To find generated checks that still need measurements, combine
**Generated inputs** with **No trial data**. Choose **Not run** to
limit the list to pending checks. A dash in the input column means
the report has no positive input count.

**Trial hits** counts reviewed cases per function in **Functions** and
named functions per case in **Safety**. For example, if a case checks two
functions and only one ran during an input trial, choose **Some functions
hit** to find it. A hit in another case cannot fill that gap. **No functions
hit** means probes recorded no trial hit for the named functions. **No
trial data** includes fixed examples, unmeasured cases and unrun tests.
A failing trial can still record a hit.

In **Functions**, choose **Passed with all trial hits** to find functions
that passed every reviewed check and ran in each corresponding trial
set. **Needs trial review** includes functions with no checks, missing
trial hits or a check that has yet to pass.

Use **Add to selection** or **Copy command** above the list to include
all matching suites across pages. In **Functions** these are the suites that directly
reference a matching function. In **Safety** they are the suites
that contain a matching check. A suite appears once and runs in full. The actions
are disabled if no current suite matches. Offline reports support
copying the command.

The index uses the current checkout. A report with a different or
missing source identifier can still be inspected under **Suites**.
Its results do not count towards the current function or safety totals.
Offline HTML keeps the index and checks captured at export time.
Use **Suites** to configure or run tests.

Before a run, Test Lab labels cases as **Property** or **Fixed example**.
Use **All properties** to find suites where every test takes generated
inputs. **Has examples** finds suites with at least one fixed example.
**Trial gaps** shows measured suites where an input trial has yet to reach
a named function. **Case gaps** opens individual tests whose inputs
missed a function they reference. Another test in the same suite may
have reached it. Select the highlighted name for the call site and the
results from other tests. Reports without trial hit lists or source
references cannot show these gaps.

With **Has examples** or **Case gaps** selected, use **Next case** or
the back arrow to step through matching tests across the visible suites.
**View case** opens a single match. **Copy list** gives you one
`suite/test` per line with any missed function names in separate
tab-delimited columns. You can paste this list into a spreadsheet.
Reviewing cases leaves the checkboxes for your next run unchanged.

Search for a module, function or test name. Select a row to inspect its
test cases and direct calls. Check the boxes for the suites to run.
Selections survive filtering. **Run all** runs the entire catalog when
there is no selection. **Run failed** uses the report you are viewing.
Use **Configure** to choose a stage, seed, trial count and **Batch limit (s)**.
The limit covers compilation and execution of one group of suites. It
defaults to 420 seconds in Test Lab. Choose 1 to 3,600 seconds. For a
large measured run try 1,200 seconds. Preparing the separate SDK can
take additional time.

Choose **All stages** in **Compiler stage** to run 0, 1 and 2 in order.
Test Lab uses the same suite selection and inputs for each stage.
One request reserves the runner until the sequence ends. Failed tests and
coverage gaps still produce a report, so the next stage can run.
If the runner stops without a valid report, earlier results stay available.
Choose a stage button when the sequence finishes to view its report.
Use **Compare with** to compare stages. Check **Sources** because each
stage takes its own snapshot. **Replay** beside a failure uses the recorded
stage. To replay on all three, set **Replay input** and choose **All stages**.

Test Lab accepts up to 10,000 trials per property. Leave the three
optional input fields empty to include the 22 fixed boundary inputs
before the random draws. To skip the boundaries, use one field.

- **First draw** starts at a zero-based index in the seeded sequence.
- **First input** runs consecutive integers starting at the given value.
  The seed has no effect on these inputs.
- **Replay input** repeats a single value.

During a run, follow the number of finished and failed suites, total
elapsed time and time in the current batch. Select **Current batch** to
see the suite names when several run together. A batch counts toward
completion once its results are available. **Reviewing results** includes
checking coverage and saving the report.

Expand **Preview inputs** to regenerate values from a run's settings.
Choose a boundary input, a draw index or a value in a consecutive range.
The preview shows the
unsigned decimal value used for replay and its hexadecimal form.
**Copy input** copies the decimal value. **Copy replay** uses the
suite open in the inspector. In a live session **Use as replay** loads
the settings without starting a run. Check your suite selection before
starting. A preview cannot tell you whether a failed test reached that
input. Use the attempted input count and failure detail for that.

After a run, **Load next range** prepares the next draws or consecutive
values with the same seed, stage, time limit and measurement setting.
It keeps your current suite selection. Review the settings before running
again. The last range stops at the largest unsigned 64-bit value. The
button disappears there, on replays and on reports with more than 10,000
trials.

Select **Measure standard library and Lantern execution** to build a
separate SDK with runtime probes. Allow time for the first Cargo build.
For finer detail, choose **Include SDK, direct source and kernel coverage by function**.
This also enables entry measurement. Both the live and offline views
show SDK coverage. Direct source and kernel tests each have a separate
section when selected.

Choose **Configure** and **Run full check** to run every suite with
measurement and the requirements of `--require-all`. This uses your stage,
seed and trial settings and leaves the current selection intact. A single
replay input or a short range can leave required functions or branches untested.
Check the trial counts on **Compiler lines** and **Compiler branches**.
A line or outcome reached only by a fixed example still leaves a gap.
If all cases pass but coverage falls short, expand **Unmet requirements**.
Choose **Review compiler gaps** to show only functions missed in trials
and open the first gap. **Review missing calls** and **Review source gaps**
take you to the source list. Search for a file, function or probe name
across all groups. Each group displays up to 50 entries per page.
Use the arrows or choose a range to see more. **Clear** restores the
first page of every group. Select a function or helper to see the
suites that exercise it and copy a command to run them. Some files
have several entries under **Shared across targets**. For example,
`glob.paths` opens tests that use the SDK, and `core/glob/glob.rv/paths`
opens the copy tested with a scripted cursor. Each name shows its own
tests and recorded inputs.
**Copy full check** copies the command for the displayed full run, including
its timeout. **Copy run** includes the suites from a partial run, even
when filters hide some of them. The **Tests passed** card counts the
property inputs actually tried across all cases.

In the live runner, **Load run** replaces the current selection with
the suites from a partial run and restores its settings. **Load full
check settings** keeps your manual selection. Choose **Run full check**
when ready to run every suite. Loading settings never starts a job.
If a suite has left the catalog or a run exceeds 10,000 trials, use
the copied command to review the stored settings.

Open **Batch times** to find the longest groups in a recorded run.
Each time includes compilation, shared fixtures and tests for the group.
The overall time also includes work outside those groups. Expand a batch
to see failures and open individual suites. When all its suites are still
available, **Add to selection** selects the group for a new run and
**Copy command** uses the saved run settings. Older reports without
timings omit this section.

Expand the **reached** count beside a case to see the measured functions
it entered. Search for a name such as `compiler.direct_calls` or
`core/json/json_path.rv/_diagnostic` to highlight matching cases. Compiler
and kernel runs include these details automatically. For the standard
library and Lantern, enable measurement. Direct calls show which names
appear in the suite source. A measured hit can also come from a call
inside another function. Each case shows how many property inputs it
tried. With measurement enabled, the expanded case groups functions under
**During input trials** and **Outside trials only**. A function that runs
both during setup and inside the property appears in the first group.
For a failed property, use **Replay** to repeat the failing input.

Choose a function under **Direct calls** or in an expanded test to see
its exact name across all suites in the report. For example,
`safetensors.read` and `safetensors.read_slice` have separate lists.
**Input trials** means the test reached the function inside a property.
**Outside trials** covers setup, final checks and fixed examples.
**Phase unknown** marks hits from reports that omit this detail.

**First input** gives the first recorded trial value that reached this
function in a passing test. Use **Replay** to run the named suite on
that value, even if you opened the function from a different suite.
In an offline report, **Copy replay** copies the command. An archived
suite that is no longer available still shows the value. A single-input
replay skips earlier trials, so it may reach different code if the test
keeps state. Failed tests keep their separate failure replay.

In JSON, the optional `first_inputs` list follows the same order as
`trial_hits`. Each entry is a decimal string or `null` when the driver
could record a hit without the active input.

Test Lab lists a source file and line for each test that names the
function. If the reference is inside a local helper, the location
includes its name. **Source only** means there is no recorded hit in
that test. The location is a starting point for review. A test may
enter the function at a different call site.

Search by name or source file in any **coverage by function** section.
The compiler, SDK, direct source and kernel sections have independent filters.
The list shows partial coverage first, then untouched and complete functions.
A complete function has hits on every measured line and branch outcome in
this run. Choose **Show coverage gaps** for the uncovered lines and
outcomes. For example, `12:5 if false` means the false branch at line 12,
column 5 was never taken. Test Lab matches labels by the full source path,
so a test and implementation may have the same filename. If a source has
more than one branch summary or column labels are unavailable, the report
shows the line and zero-based LCOV block and arm instead. Locations
belong to the source snapshot in the report.

Open **Named functions** when a report lists missing calls or hits.
Functions without a direct test in the catalog need a new check. A
function named by a selected suite can still lack a measured hit, for
example when a condition skips the call. A focused run can also leave
functions outside its selection untested. Use the search box to narrow
these groups by name, then choose a function to see its tests.

The heading of each measured function list counts functions that reached
every measured line and outcome during input trials. Choose **Review
trial gaps** beside it to show the remaining functions, starting with
the ones with the most missed outcomes.

Choose **Missed in trials** to find functions with at least one line or
outcome missing from input trials, or **Full in trials** to see those
with every measured line and outcome reached. Sort by **Most missed lines**
or **Most missed outcomes** to review the largest gaps first. Both sorts
use trial counts when present. Older reports without both measurements
use overall hits and omit the two trial filters.

Choose **Browse** in a coverage section to search its source files.
Files with more missed outcomes come first. Missed lines break ties.
The progress bar counts functions where every measured line and outcome
was reached. It uses input trials when both measurements are available.
The same file can appear separately under SDK and Direct source.

Choose a file to see its functions across all pages. This clears the
section’s function search and status filter. Use **All files** to
leave the file while keeping the current search and filter.

To choose suites for a group of functions, search by name or choose a
status such as **Missed in trials**. You can also narrow a selected file
this way. **Add to selection** includes all runnable suites that name
or reached a matching function on any page. **Copy command** uses those
same suites and the recorded input settings. If no suite applies, the
buttons disappear. Changing a filter leaves earlier selections intact.

Each section shows up to 50 functions at a time. Choose a range or use
the arrows beside it to turn the page. Changing the search, filter or
order returns to the first matching page. Function details remain
available across pages, including hits from another section.

For a measured run, choose **Outside trials only** to find functions
where setup, final checks or fixed examples reached additional lines
or outcomes. A function can be complete across all tests and still
appear in this filter. Expand its gaps for both lists. Rebuild all
three compiler stages for trial outcome counts. Older reports may have
only the number of lines reached in trials.

Select a suite name to inspect it. **Add to selection** keeps any suites
you already checked. **Copy command** uses the recorded settings and
includes every related suite still in the current catalog. Both actions
exclude archived suites. A run executes every case in the chosen suites.

In a measured report, **Direct calls** counts functions reached during
trials by a test that references them. A dashed outline marks a function
without a matching trial in this suite. The expanded source summary
lists functions with no match across all suites.
For example, `stdlib.filesystem` calls `fs.read_range_stamped` on a copy.
It checks byte ranges that start inside a UTF-8 character, an extra byte
past the end and a stale stamp after replacing the copy.

Test Lab runs one job at a time. It keeps the six most recent reports
in memory and saves the latest one in `build/contracts/last.json` and
`build/contracts/index.html`. The saved HTML opens offline. It can filter tests, show
diagnostics and copy replay commands. Open the live runner to start a
new job. Review failures for local paths or sensitive test data before
sharing a report.

**Sources** shows the first 12 digits of the selected run’s `source_id`.
The full value is in the JSON report. Test Lab compares the run with the
catalog loaded at startup, after a run, on manual refresh or at export.
In the live runner, choose **Refresh suites** beside the suite count to
reload the tests and [review checklist](../tools/test_lab/checks.tsv)
without starting a run. Your current report, comparison, filters and
selections for suites that still exist stay in place. If discovery or
checklist parsing fails, Test Lab keeps the previous list and marks
its source match as unknown. Fix the error and refresh again.
Refreshing does not rebuild the SDK.

**Sources differ**
means a RustV source or test changed. The report keeps its original totals.
You can still inspect a removed suite and its failing inputs. **Run failed**
skips these archived suites. Rebuild the SDK and restart Test Lab after
an SDK change. An offline page retains the comparison made at export.

When the suite lists differ, expand **Tests or calls changed** to see
added and removed test names, calls and tests reclassified as properties
or fixed examples. A full check also identifies new suites. A partial run
only compares suites it recorded. Edits inside an existing test can change
the source identifier without changing these lists. Use **Add to selection**
to include the affected suites alongside your other choices or **Copy command**
to run just those suites with the recorded settings.

When both snapshots include file fingerprints, expand **files changed**
to see each edited, added or removed file. Even a partial run records
`file_ids` for the full source snapshot. This catches changes inside
function bodies that leave the lists of tests and calls unchanged. If a run
predates the move of `stdlib/modules/command/bindings.list` to
`stdlib/modules/bindings.list`, Test Lab can still open it. The file
comparison shows the old path as removed and the new path as added.

The source list also includes the native adapter generator in
`tools/native/*.rv` and its build shim, `bootstrap/native_builder.rs`.
Changes to either can affect multiple SDK modules. Repeat the full SDK
run after a generator change. A report from before these files were
tracked will show them as added.

Expand a path to see suggested suites. Test Lab uses the current test
files, declarations of directly named functions, shared fixtures and
functions reached in the selected run. Use **Add to selection** for
one path or the whole list, or **Copy command** to repeat the original
settings. Each suite appears once in the command. Suggestions can miss
new code and unmeasured dependencies. **No suite identified** means that
these records did not identify a current suite. Run the full check before
release. Older reports still show **Sources differ** without the file list.

To browse the current tests offline, run `build/contracts/test-lab --export-catalog`
and open `build/contracts/catalog.html`. This replaces the previous catalog
and keeps the last saved run. In **Safety**, filter by input type to see
which checks use generated inputs or fixed examples. Select suites and use
**Copy command** to run them in your checkout. Each check in the catalog shows as
pending. Open a saved report to see results.

To keep a named JSON result, choose a new file in an existing directory.
Exporting it replaces the latest saved report.

```sh
python3 tools/contracts.py stdlib.math --stage 2 --report build/contracts/math-run.json
build/contracts/test-lab --export build/contracts/math-run.json
```

## Verify exhaustive checks

Expand **Exhaustive checks** in Test Lab. Each card describes the inputs
visited by one test. Choose a function to open its declaration and tests,
or **Open stdlib.finite** to select the suite in the browser. To collect
evidence, run that suite with **Measure standard library and Lantern
execution** enabled. You can also use the command line.

```sh
make compiler build/rustv2 build/contracts/test-lab
run=$(mktemp -d build/contracts/finite.XXXXXX)
python3 tools/contracts.py stdlib.finite --stage 2 --measure-stdlib --report "$run/result.json"
build/contracts/test-lab --verify-domains "$run/result.json"
build/contracts/test-lab --export "$run/result.json"
```

The [eight tests](../tests/contracts/stdlib/finite.rv) check 218,887
combinations. Each loop checks its final count. A mismatch, failed
assertion or early error fails the case.

| Inputs | Combinations | Expected behavior |
| --- | ---: | --- |
| Two bytes, each from 0 through 255 | 65,536 | `bytes.valid_utf8` accepts two ASCII characters or one valid two-byte scalar. `bytes.plain_utf8` also filters controls. |
| One function byte and one exception byte | 65,536 | `modbus.exception` accepts functions 1 through 127 and numbers 1 through 255. The reply preserves both and sets the high bit of the function. |
| Two ordered rectangles and one point on a 5 × 5 grid | 32,400 | For each rectangle, x and y run from 0 through 2 and width and height from 1 through 2. `layout.contains` agrees with painted pixels. `layout.hit` selects the last painted rectangle. |
| One interior character in a header name or value for a client or server | 512 | `http.set_header` and `http.with_header` apply the field rules at that position for all 128 ASCII characters. No request leaves the process. |
| Six samples of two encoder lines at 1, 2 or 4 edges per step | 12,288 | `devices.rotate` counts steps in either direction, cancels reversed edges and reports a jump across two phases. |
| Two sparse images at addresses `0xfffffffc` through `0xffffffff` and page widths 1, 2 or 4 | 19,683 | Each byte can be absent, zero or 255. With 255 as the fill, `firmware.changed_pages` emits only modified pages in address order and preserves untouched bytes. |
| Tensor shapes from 1 × 1 × 1 through 3 × 3 × 3 in all six axis orders | 10,692 | Try every coordinate triple with entries 0 through 3, an empty index and a four-zero index. Reads and writes agree on bounds. An update preserves the original tensor. |
| Two memo lines with 85 possible second lines, six start offsets, four rows and six columns | 12,240 | The first line is 月. The second contains up to three scalars drawn from A, β, 雪 and 🌱. `ui.line_index` counts scalars, clamps to line ends and returns `none()` on overflow. |

The memo check first reads both lines from a form. It then sets the
second line's start to 2, 7 or one of the four largest unsigned integers.
Rows are 0, 1, 2 and the maximum integer. Columns run from 0 through 4
and also include the maximum integer.

Each generated Modbus trial also checks a legal pair against zero and
out-of-range values for each field. The HTTP trial builds a new request
and reply with the input number and checks both ASCII and non-ASCII
characters locally.

The loops run before the generated inputs, including on a replay.
Changing `--cases` affects only the generated trials. The verifier requires
the current source files, all eight reviews, a complete passing suite and a
recorded trial hit on each listed function in its own case. A passing
report covers the stated bounds on that build. Longer byte strings, other
geometries and complete HTTP messages need separate tests.

## Verify reviewed checks

Before a full run, check that every listed function has a reviewed test
with generated inputs. Each command reads the current `checks.tsv` from
the checkout. After an edit, rerun the command or use **Refresh suites**
in a running Test Lab.

```sh
make build/contracts/test-lab
build/contracts/test-lab --verify-catalog
```

The command lists missing reviews and names any reviewed test that
lacks an input property or a reference to its target. It leaves saved
reports untouched. Extra fixed examples are welcome. A catalog check
cannot show which functions actually ran. Use a measured report for that.
`make check-contracts` runs this check first when `CONTRACT_FLAGS`
includes `--require-all`.

Save one measured run in a new file and check it against the current
catalog. Test Lab accepts JSON reports up to 32 MiB. It checks the file
size before decoding the report, including any trailing whitespace.

```sh
make build/rustv2 build/contracts/test-lab
python3 tools/contracts.py compiler --stage 2 --cases 512 --seed 1210137 --sdk-coverage --timeout 1200 --report build/contracts/compiler-run.json
build/contracts/test-lab --verify-checks compiler build/contracts/compiler-run.json
```

Choose `compiler`, `stdlib`, `kernel` or `lantern` to verify a whole area.
Use `stdlib.MODULE` to check one standard library module. To find the
suites that contain its reviewed checks, ask Test Lab before running tests.

```sh
build/contracts/test-lab --suites-for stdlib.fs stdlib.time
```

The command prints one suite name per line, sorted and without duplicates.
Pass those names to `tools/contracts.py`. You can combine modules and whole
areas. A missing test, a missing direct reference or a review without an
input trial stops the command before it prints a partial list. The list
covers reviewed checks. A full run also exercises internal helpers and the
core language.

For example, the checks for `math` span five suites. Two adapter suites check bit
counts when testing metric field counts and time limits.

```sh
python3 tools/contracts.py stdlib.math stdlib.math_bytes stdlib.math_f32 stdlib.metric_adapters stdlib.unix_host --stage 2 --cases 512 --seed 1212137 --sdk-coverage --timeout 1200 --report build/contracts/math-run.json
build/contracts/test-lab --verify-checks stdlib.math build/contracts/math-run.json
```

To check several modules or areas together, list each name once before
the report path. Test Lab reads the file once and prints results in the
order given. A failed check causes a nonzero exit even if later modules
pass. Each module still needs its own trial evidence.

Use `--review-progress` with the same area names to count functions at
each step. Omit the report to inspect the tests before running them.
With a report the command counts verified functions and allows partial
results. Use `--verify-checks` when incomplete verification should fail.

```sh
build/contracts/test-lab --review-progress stdlib
build/contracts/test-lab --review-progress stdlib.math build/contracts/math-run.json
```

Test Lab looks up functions by their module name. Leaving out
`stdlib.math_f32` makes this verification fail even if every test in
`stdlib.math` passed. Each function needs at least one reviewed check.
Every applicable check must pass in a passing suite and exercise each
named function during an input trial. A fixed example or a call in
another case cannot supply the hit. The command exits with an error
if the sources differ, required results are missing or a review is
incomplete. It reports the first twelve problems and leaves the saved
HTML unchanged.

### Verify selected suites

In **Suites**, choose a row and expand **Safety checks**. A reviewed
check describes a specific behavior and links the functions it tests.
Select a name to open that function. A passing example can still be
missing a trial hit. The panel identifies the case and function when
that happens. A report from older sources keeps its historical results
without credit toward the current checks.

To review just the two audio suites on the command line, start with a
new report path.

```sh
make build/contracts/test-lab
python3 tools/contracts.py kernel.samples kernel.resampling --stage 2 \
    --cases 512 --seed 312561 --report build/contracts/audio-trials.json
build/contracts/test-lab --verify-suites kernel.samples kernel.resampling \
    build/contracts/audio-trials.json
```

The command checks every case in each selected suite against the current
test plan. A reviewed case must directly reference each named function
and reach it during its own input trials. Each suite needs at least one
reviewed check. Missing cases, incomplete input sequences, stale source
data and unmeasured checks fail the command. For library suites, include
`--sdk-coverage` when collecting the report to measure calls.

A focused review covers the selected suites and their listed assertions.
Use `--verify-checks` for an entire module or area and `--verify-full`
for the complete inventory. These commands read reports without replacing
the current dashboard. Passing trials show what ran on those inputs.
They cannot establish safety for every possible input.

### Verify individual functions

Use `--verify-coverage` to check the paths through a function as you
add input trials. Measure the run and read the report from the same
checkout. For example, check the SDK implementation of a display
capture and the separately compiled implementation in the same run.

```sh
python3 tools/contracts.py stdlib.desktop --stage 2 --sdk-coverage \
    --cases 256 --timeout 1200 --report build/contracts/display.json
build/contracts/test-lab --verify-coverage sdk desktop.virtual desktop.snapshot \
    build/contracts/display.json
build/contracts/test-lab --verify-coverage direct core/desktop/desktop.rv/snapshot \
    build/contracts/display.json
```

Choose `compiler`, `sdk`, `direct` or `kernel` and copy one or more
exact function names from that section of the report. Each function
must have a recorded call during an input trial. The trials together
must reach every measured line and take every branch outcome in that
implementation. An example alone cannot close a gap. Test Lab prints
the counts and returns a failure status if a function is missing or a
path remains untested.

The command checks the saved suite selection and its expected inputs.
Use `--verify-suites` as well to check which tests made the calls
promised by the reviewed assertions. Neither command replaces the
release check.

### Verify every test case

To find fixed examples and functions reached only during setup, save
a measured run and check it against the same checkout.

```sh
python3 tools/contracts.py stdlib.watch_queue stdlib.watch_snapshot --stage 2 \
    --cases 256 --sdk-coverage --timeout 1800 --report build/contracts/watch.json
build/contracts/test-lab --verify-inputs --focused build/contracts/watch.json
```

Use `--focused` for a selection. Omit it to require every suite in the
catalog. Test Lab checks the source, suite plans, results and input
counts. Each test must run at least one complete input sequence. Each
named function it references, including calls through test helpers,
must appear in that test’s trial hits. The count is per test and
function. A private helper test can run inputs without referencing a
public function.

A failed check lists the test names and the source lines of missed
calls. Open the report in Test Lab and choose **Case gaps** to review
them. This checks the inputs recorded in the report. A replay covers
one input. Use a full run for release verification.

### Verify compiler trials

To check the compiler while working on a single stage, run the whole
`compiler` group with measurement enabled. Use the same checkout for
both commands.

```sh
python3 tools/contracts.py compiler --stage 2 --measure-stdlib --timeout 1200 \
    --report build/contracts/compiler-only.json
build/contracts/test-lab --verify-compiler build/contracts/compiler-only.json
```

This also works with a larger report that includes the compiler.
Test Lab checks every compiler suite, each property's input sequence
length and the reviewed calls for every listed compiler function. It
also requires at least one input in each compiler test and a trial hit
in that test for each of its referenced functions. The diagnostic names
the function, test and source line. It requires input trials to reach
all measured compiler lines and branch
outcomes. It lists functions with gaps even if fixed examples reached
those paths. Open the same report in Test Lab and choose **Review trial
gaps** in the compiler section to see the missed locations.

Every compiler case includes generated inputs. For example, run
`python3 tools/contracts.py compiler.headers compiler.literals compiler.syntax --seed 1643137 --cases 256`
to check header recovery, byte escapes and pattern depth. The tests check
the value returned on success and the position or diagnostic on refusal.
Use `--replay` with the reported input to repeat the same checks.

The compiler group includes the [native adapter generator](../tools/native/README.md).
Run `python3 tools/contracts.py compiler.native_builder --stage 2 --cases 256`
to focus on its source transformations. The tests check byte offsets around
multibyte names, nested delimiters, truncated literals, declaration order,
type ranges and receiver precedence. Replay input 3 to put three
attributes before each named variant. Compare the exact byte ranges
of the named fields and tuple arguments. A block used to calculate a
variant value must stay outside those ranges, even if it declares a
second enum. The tests compare exact output bytes and
check that overlapping edits return an error. The generated text stays
in memory. Use `make check-native-builder` to compare the generated
builder across compiler stages.

Run `python3 tools/contracts.py compiler.driver_json compiler.exercises --stage 2 --cases 256`
for the driver's input checks. Replay `128` and `129` to compare JSON
values at and beyond the nesting limit. The [document tests](../tests/contracts/compiler/driver_json.rv)
check encoded length, both ends of the supplementary Unicode range, duplicate
keys after decoding and the exact error for malformed input. The
[exercise tests](../tests/contracts/compiler/exercises.rv) also check which
files the compiler requests when a lesson is missing or invalid, and when a
spelling hint must be suppressed.

### Measure native Windows applications

Use `make check-windows-coverage` with the [native Win64 tools](portable-sdk.md#build-a-native-windows-application),
MinGW resource compiler and Wine. This builds a separate instrumented copy
of `rustv_windows`, links its [application tests](../tests/windows/README.md)
and records function entries in `build/windows-coverage.json`.

```sh
make check-windows-coverage
python3 tools/contracts.py --list --windows-report build/windows-coverage.json --report build/windows-catalog.json
```

The `windows_native` section lists public modules, all registered bodies
and source files shared with the directory kit. Only the functions entered
by this target appear in `proof.hits`. The report is tied to the sources,
checks, resources, build recipe and instrumentation. Optional, interactive
and machine-dependent functions can remain unmeasured. Attach a separate
`--winldap-report` in the same invocation for the offline directory checks.

### Measure the Windows directory kit

Use `make check-winldap-host-coverage` to test the [directory library](../stdlib/windows/directory/README.md)
with its scripted session. The report in `build/winldap-host-coverage.json`
lists the functions entered on the host. With the GNU Win64 target, MinGW
and Wine you can also check Windows layouts, response codes and the example's
rejection of an invalid controller. Both runs stay offline.

```sh
make check-winldap-coverage
python3 tools/contracts.py --stage 2 --sdk-coverage --winldap-report build/winldap-coverage.json --report build/coverage.json
```

The report keeps separate host and Win64 results. The command lists
unmeasured functions, including live WinLDAP calls and local Windows
policy history. The SDK's own coverage excludes this standalone kit.
Changing its sources, tests, build recipe or probes invalidates the report.

### Measure the optional Linux compute kit

Start with `make check-compute-coverage` to measure the CPU provider in
a temporary copy of the [Linux compute kit](toolchain.md#build-a-linux-compute-sdk).
The report lists the functions reached and the devices used. A CPU run
leaves optional device code, buffer sizing and the shared device grid unverified.

On a host with Vulkan and an OpenCL CPU implementation, run

```sh
make check-compute-coverage COMPUTE_DEVICES="vulkan opencl-cpu"
python3 tools/contracts.py stdlib.tensor --stage 2 --compute-report build/compute-coverage.json
```

Use `opencl` for an OpenCL GPU. The test always runs the CPU provider.
Changing the compute sources, kernels or fixtures invalidates the report.
The regular SDK and the installed compute package remain unchanged.

### Check the standalone Win64 client

Windows and Android clients share a source kit. A full check
(`--require-all`) builds both transports with the selected compiler stage
and uses the SDK run's seed, boundaries and generated inputs. Test Lab
shows each transport separately from SDK function and line counts.
A focused SDK run leaves them pending unless you supply reports. The
Android check needs a Linux JDK or a saved report from a Linux host.

```sh
make check-winhttp-contracts
WINHTTP_MODE=host python3 tools/contract_winhttp.py --stage 2 --replay 0
WINHTTP_MODE=win64 python3 tools/contract_winhttp.py --stage 2 --seed 1519137 --cases 256
```

- The default mode is `auto`. With the GNU Win64 target, MinGW linker
  and Windows runner available, it executes a Windows binary. Set
  `WINHTTP_BACKEND` to the backend compiler and `WINHTTP_RUNNER` to
  the Wine executable if needed. Use `win64` to require that path.
  A failed build or test fails the check.
- When Windows support is absent, the host simulation runs the same
  builder, example, portable client and input checks. A RustV loopback
  transport replaces the WinHTTP calls. The panel marks those functions
  **Win64 only**. The simulation cannot test Windows handles or TLS.
- Each trial checks a normalized host, address and header byte limits,
  deadlines, UTF-8 boundaries and response lengths. The local server
  checks the POST body and request path. Replies with and without a
  length header must fit exactly at four bytes and fail at three.
  Open **Win64 source kit** in Test Lab to copy a replay command.

Test Lab shows **Verification pending** when a catalog or an incomplete
run lists the kit without a result. Exporting a full pass with a pending
kit fails and leaves the previous review page intact. You can still open
older reports that predate the kit.

To reuse a platform run, save a new file with
`python3 tools/contract_winhttp.py --stage 2 --report build/contracts/windows.json`
and pass `--winhttp-report build/contracts/windows.json` to
`tools/contracts.py`. The file must match the stage and source kit.
Its input settings stay visible even if they differ from the SDK run.

### Check the Android client on a Linux JVM

Run the [Android client](../stdlib/android/README.md) against a local
HTTP server. The transport opens Java connections through JNI. Test Lab
lists Android functions under **Android JNI source kit** and counts the
shared queue, URL policy and builder once in the Windows panel.

```sh
make check-android-http-contracts
python3 tools/contract_winhttp.py --mode jvm --stage 2 --replay 0
python3 tools/contract_winhttp.py --mode jvm --stage 2 --report build/contracts/android.json
```

If `javac` is outside your search path, set `JAVA_HOME` to a Linux JDK.
The runner loads `lib/server/libjvm.so` and enables checked JNI calls.
The full SDK [trust adapter](../stdlib/android/trust.rv) also needs
OpenSSL and the JDK tools `javac` and `keytool`. The runner creates a
temporary trust store and exercises both Android overloads against a
real Java trust manager. The Android API classes are host fixtures.
Check the application on a device for network security configuration.
Use `--android-http-report build/contracts/android.json` to attach a
previous run. The first input for each client function has a replay
button. Use an Android emulator or device to check SDL thread attachment,
application permissions, platform trust and app lifecycle.

Use `make check-release-contracts` for a measured stage 2 run with
both clients. Set `WINHTTP_MODE=win64` to require Windows execution.
To verify existing full reports, use `build/contracts/test-lab
--verify-release` with one report or all three stages. The SDK and both
clients must include fixed boundaries and generated inputs. Each client
must use the same mode, seed and number of draws across stages.

### Verify a full run or compare three stages

Open **Release checks** on a live or saved report to see seven checks
for the displayed stage. Confirm that the sources and input definitions
match the catalog. Check the input range, SDK measurements, Windows
client, Android JNI and full suite. A replay can reproduce a failure
but cannot meet the range check.

**Inputs per test** counts the cases and named calls in the selected
suites. If it finds a gap, choose **Review fixed examples** or **Review
missed calls** to open the first matching test. **Next case** moves
through the remaining matches. Your suite selection stays in place.
The [same check](#verify-every-test-case) applies to every case in
each report passed to `--verify-release`.

A host simulation covers the portable Windows client. A Win64 executable
also exercises the Windows implementation. The JNI run uses a host JVM.
Check Android lifecycle and trust on a device separately. The results
describe the inputs and code paths exercised. They cannot establish
safety for inputs outside the checked domains.

Use a new report path for each run. The following commands check the
same sources and inputs with all three stages.

```sh
make build/rustv2 build/contracts/test-lab
(
    set -e
    for stage in 0 1 2; do
        python3 tools/contracts.py --stage "$stage" --require-all --sdk-coverage \
            --seed 1304137 --cases 256 --timeout 2400 \
            --report "build/contracts/full-$stage.json"
    done
    build/contracts/test-lab --verify-full build/contracts/full-0.json \
        build/contracts/full-1.json build/contracts/full-2.json
)
```

To check just one stage, run
`build/contracts/test-lab --verify-full build/contracts/full-2.json`.
Test Lab requires a passing full check, every named trial and every test
case in the current catalog. This includes language suites and tests of
private helpers that have no public function to look up. Each property
must report a whole number of passes through its input sequence.

Supply three files in any order to require each stage once. Test Lab
also checks that they used matching input settings and reported the
same input count for every case. A passing check describes the recorded
runs. It does not establish correctness on every possible input.

For a stricter comparison, run

```sh
build/contracts/test-lab --verify-stage-calls build/contracts/full-0.json \
    build/contracts/full-1.json build/contracts/full-2.json
```

This performs the full checks and compares the set of functions reached
during each property's trials, including helpers. It ignores fixed examples,
call order, frequency and which input first reached each function. On a
difference it exits with an error and lists up to twelve test and function
pairs with the stages that reached them. Open **Trial calls varied across
stages** on any linked offline page to see every pair, 50 per page.
Search by suite, test or function. Choose a row to open its test on the
current stage. **Copy command** includes each runnable suite matching
the search once, across all pages, with this stage's input settings.

Where the report records a first input, **Copy replay** copies a command
for that suite, input and compiler stage. It uses the timeout, seed and
coverage settings of the report that recorded the call. Search for a
decimal input to find other differences first observed on that input.
The first input is evidence of a call. A timing-dependent difference
may disappear on replay.
Operations that depend on scheduling or time can take different paths even
with the same inputs.

To review all three stages offline, choose a new directory and pass
the same full reports in any order.

```sh
build/contracts/test-lab --export-stages build/contracts/stages \
    build/contracts/full-2.json build/contracts/full-0.json build/contracts/full-1.json
```

Open `build/contracts/stages/index.html`. Choose **Stage 0**, **Stage 1**
or **Stage 2** to see its tests, functions and safety checks. Stage 2
opens first and compares against stage 1. Stage 1 compares against stage 0.
Keep the three HTML files together if you move the directory.

The command applies the same checks as `--verify-full` before saving
the pages. It leaves existing directories and the last saved run intact.

### Compare selected suites across stages

To investigate a difference, repeat just the affected suites. For
example, collect new reports for the HTTP tests and open the comparison
in `build/contracts/http-review/index.html`.

```sh
(
    set -e
    for stage in 0 1 2; do
        python3 tools/contracts.py stdlib.http --stage "$stage" --sdk-coverage \
            --seed 1608137 --cases 192 --timeout 1200 \
            --report "build/contracts/http-$stage.json"
    done
    build/contracts/test-lab --export-stages --focused build/contracts/http-review \
        build/contracts/http-0.json build/contracts/http-1.json build/contracts/http-2.json
    build/contracts/test-lab --verify-stage-calls --focused \
        build/contracts/http-0.json build/contracts/http-1.json build/contracts/http-2.json
)
```

Both commands require matching sources, selected suites, test plans,
input settings and counts. All selected tests must pass, including
fixed examples. Select at least one property and measure its calls on
every stage. The export shows call differences even when the last
command would fail. A focused comparison makes no claim about omitted
suites or release readiness. For full reports, omit `--focused`.

## Measure bundled SDK packages

A measured SDK retains its own copy of the host URL library in
`stdlib-deps`. Its `packages/host-libraries.txt` identifies the exact
file used for that run. The copy stays valid when a second measurement
rebuilds the library in the shared Cargo cache.

Test Lab lists the native RustV exports of fourteen `use sdk` packages. In
**Browse**, search for `gzip.decompress` to jump to its tests. In the
library coverage view, open `stdlib/packages/gzip/lib.rv` to see which
functions ran. Use the same steps for the other packages.

| Package | What the reviewed trials check |
| --- | --- |
| [gzip](api/gzip.md) | Member checksums, truncated streams and the total decoded byte limit |
| [zip_writer](api/zip_writer.md) | ZIP directory offsets, ambiguous names and extraction limits |
| [temp_space](api/temp_space.md) | Path identity and cleanup after the last handle goes away |
| [directory_tree](api/directory_tree.md) | Rejected batch sizes leave a traversal ready to resume |
| [directory_reader](api/directory_reader.md) | Paths and metadata share a bounded cursor. Samples honor a byte limit. |
| [file_metadata](api/file_metadata.md) | Missing entries and directories remain distinct from regular files. |
| [local_http](api/local_http.md) | A loopback request receives one reply. Callers can repeat shutdown. |
| [sqlite](api/sqlite.md) | A reader sees one committed header and bounded set of rows. |
| [sqlite_store](api/sqlite_store.md) | An unexpected row count rolls back all changes in the transaction. |
| [clock_metrics](api/clock_metrics.md) | Unsynchronized status and a clock fault both override a successful query. |
| [host_metrics](api/host_metrics.md) | Physical, swap, core and tick counters stay within their reported totals. |
| [pressure_metrics](api/pressure_metrics.md) | Unselected controllers remain absent. Each sampled file has a byte limit. |
| [volume_metrics](api/volume_metrics.md) | The same root never occurs twice, including after a reverse walk. |
| [windows_metrics](api/windows_metrics.md) | A disabled group stays empty even when another group returns data. |

[Live observations](../tests/contracts/stdlib/sdk_metrics.rv) use the current machine.
The [adapter test](../tests/contracts/stdlib/metric_adapters.rv) supplies repeatable
Windows and Darwin records inside the test process, including failed queries,
growing tables and malformed lengths. These samples exercise the real conversion
code and resource cleanup. Run the [native package checks](../tests/programs/packages/README.md)
on each target to verify its OS bindings.

Build Test Lab and measure these packages together.

```sh
make compiler build/rustv2 build/contracts/test-lab
python3 tools/contracts.py stdlib.filesystem stdlib.compression stdlib.sdk_records \
    stdlib.sdk_metrics stdlib.metric_adapters \
    --stage 2 --cases 128 --sdk-coverage --timeout 3600 \
    --report build/contracts/packages.json
build/contracts/test-lab --verify-checks stdlib.gzip stdlib.zip_writer \
    stdlib.temp_space stdlib.directory_tree stdlib.directory_reader stdlib.file_metadata \
    stdlib.local_http stdlib.sqlite stdlib.sqlite_store stdlib.clock_metrics \
    stdlib.host_metrics stdlib.pressure_metrics stdlib.volume_metrics stdlib.windows_metrics \
    build/contracts/packages.json
```

The JSON field `sdk_exports` counts public package functions separately
from `stdlib`. Older reports omit it. An explicit call in a test counts
toward discovery. The review step also requires execution during the named
trial. A passing trial establishes the stated behavior for the tested inputs.

### Check the Linux service and Git providers

Run `python3 tools/contracts.py stdlib.service_providers stdlib.git_system stdlib.sqlite_system --stage 2 --seed 1643137 --cases 256 --sdk-coverage --timeout 1800`.
The service test requires Linux with `openssl`, `libssl.so.3` and
`libcrypto.so.3`. The full suite includes this test. Its TLS peers
exchange bytes through in-memory queues using a temporary certificate.
Replay 4 for a 16,384-byte payload or 5 for one extra byte. The test
checks short reads and writes, bytes outside the read window and EOF.

The Git test runs nine version, thread support and startup scenarios on
every input. It counts how often each provider call runs, including after
a failed initialization. On Linux, if the loader finds `libgit2.so.1.9`,
the test also checks startup against that library.

The SQLite test checks the copy token on every host. With a thread-safe
system SQLite 3.37 or newer on Linux, macOS or Windows, it runs an in-memory
query and changes the original parameter before reading the result. It
checks empty text, Unicode and embedded NUL bytes.

## Compare test results

Choose the run to inspect under **Recent runs**. Test Lab compares it
with the next older run by default. Use **Compare with** to pick another
run from the same session or choose **No comparison**. Changing the
run you inspect restores the default. Choosing a baseline leaves your
suite selections and saved reports intact.

Open **Test changes** and choose a test under **Now failing**,
**Now passing** or **Still failing** to inspect the result. This clears
the filters and preserves your suite selections. The saved HTML keeps
the comparison with the previous run. Restarting the server without
arguments restores the latest JSON report.

To reopen saved runs, pass one to six JSON reports, newest first.

```sh
build/contracts/test-lab --open build/contracts/full-2.json \
    build/contracts/full-1.json build/contracts/full-0.json
```

The first file opens with the second as its comparison. Choose another
pair from **Recent runs** and **Compare with**. Opening these files
leaves both the originals and the last saved run intact. A new run
joins the front of the list and updates the latest saved report.

Before a run leaves the six-run history, select it and choose **Save
HTML** to download a self-contained report with the comparison on
screen. Choose **No comparison** first to omit that comparison.
**Save JSON** downloads the displayed run alone, including its exact
replay inputs, so you can use it as a baseline later. Downloads leave
the server’s saved files unchanged. Review diagnostics before sharing
reports since they can include input text and local paths.

**Trial coverage changed** counts passing tests that reached different
sets of functions during their input trials. Both runs must have
recorded trial hits and at least one input for that test. Select
**Measure standard library and Lantern execution** for both runs to
compare trial calls in compiler and standard library tests. Expand the
comparison and check **Baseline only** and **Current only** under
each test. Select a function to see where the current run reached it.
A removed call can also reflect a rename, a new seed or a changed test.

**Trial locations changed** compares functions that input trials reached
in both runs on the same source snapshot. Expand **Test changes** to
see which lines and branch outcomes only one run reached.
A location reached only in a fixed example still counts as missed by
trials. Results combine all tests in each run, so check the selected
suites, seed and draw range when investigating a change. Select the
function name to inspect its current coverage. Test Lab counts compiler,
SDK, direct source and kernel measurements separately.

Choose **Copy command** to rerun suites with a changed result or a
different set of functions reached. This uses the displayed run’s
settings. In the live dashboard, **Add to selection** preserves the
suites you already selected. Neither control includes archived suites
or a test whose only change is the order of the recorded calls.

To compare two saved reports offline, keep both JSON files and run

```sh
build/contracts/test-lab --export build/contracts/current.json \
    --baseline build/contracts/previous.json
```

The comparison pairs results by suite and test name. A timeout can
leave a test without a result. A skipped or renamed test has no pair.
Review the suite diagnostics and full check separately. A test can
change from passing to failing because its inputs changed. Check the
stage, seed, draw range and source identifiers before drawing conclusions.
The source identifiers cover the selected RustV inputs to the runner
and cannot establish that two native builds are identical.

## Run from a terminal

Each suite lives under `tests/contracts` and uses the
[shared test helpers](../tests/contracts/support.rv). The native
test runner starts every `test_` function in a fresh process. The suite
runs in a temporary directory under `build/contracts`. The runner copies
the tests and RustV sources in `compiler`, `core` and `stdlib` before discovering
the cases. The copy includes the lock file, licenses and tools for offline
SDL source verification. You can run it without initializing the optional
RustV-SDL submodule. Edits during a run take effect on the next run. Rebuild the SDK
after editing the library. A compile error, failed assertion, panic,
timeout, duplicate, missing or unexpected result fails the command.
Use `--timeout 300` for a five-minute budget per compile-and-test batch.
The `stdlib.parquet`, `stdlib.parquet_nested` and `stdlib.parquet_pages`
suites each get a separate batch. Repeated file operations in one of
these suites cannot consume another suite's time budget.
For kernels the deadline applies separately to emission, compilation and
each case.

If the deadline expires during a named property, look for **Timed out
during** in the batch error. Test Lab offers a replay for the last input
the runner saw in that test. A busy machine can also cause a timeout.
Rerun the original batch with more time before drawing conclusions. The
batch still fails and the interrupted test contributes no coverage.

The source identifier covers the relative paths and contents of those
RustV files, the Unicode tables and the tests, including the
[buffer adapter](../tests/contracts/kernel_host.rv). Uncommitted edits
count. The identifier excludes the compiler binary, generated SDK and
build flags.

Run `python3 tools/contracts.py stdlib.git_exports --stage 2 --cases 128`
to verify Gitbox export eligibility against a private local history. Before
fetching, the checkout has a commit that no remote-tracking reference can
reach. After fetching its descendant, either configured address must match
and the exported tip must still agree. The test never deletes a checkout.

Each generated input reopens the checkout and fetches from the local
origin. A second fetch with a mismatched origin must be refused, and
both open handles must still report the original commit.

Run `python3 tools/contracts.py stdlib.git stdlib.test --stage 2 --cases 256 --seed 761399`
to check Git and the assertion library. The [Git tests](../tests/contracts/stdlib/git.rv)
read a temporary repository with known file names and tree sizes.
The traversal tests vary one of six limits at a time. The two files and a
directory need three entries, one level below the root, three bytes for
the longest path and five bytes for all paths. The larger tree needs 57
bytes and the two trees together need 86. A smaller limit must produce
the expected entry or traversal error. The largest unsigned limit must
still give the same two files.

Each local update starts with a private copy of the checkout. Its
upstream goes from missing to one commit ahead, then matches the local
branch. An edit between fetch and update must survive the refusal. After
a clean update, a second plan based on the old commit must fail.
The branch with no commits gets one untracked file. A report one byte
short must omit the entire row and mark the output as truncated.

Replay 5 in `stdlib.git` for two transient failures followed by a
permanent error. Replay 11 to check the combined message after three
transient failures and an unsuccessful fallback. The test records the
retry delays and messages using callbacks without contacting a server.

```sh
python3 tools/contracts.py stdlib.git --stage 2 --cases 256 --seed 1268137 \
    --sdk-coverage --timeout 1200 --report build/contracts/git-review.json
build/contracts/test-lab --verify-checks stdlib.git build/contracts/git-review.json
```

Replay input 0 to compare two fetch plans. One specifies the expected
origin and one uses the configured remote. Both must report `behind`
and leave HEAD unchanged. Applying either plan must advance HEAD and
a third fetch must report `up_to_date`.

The `test_git_workspace_refusals` trials compare matching and mismatched
origins on a dirty checkout. A second checkout starts one commit behind.
Each trial creates a local file after fetching, then checks that applying
the plan preserves the file and leaves the branch unchanged. After the
trials, a clean update must publish both files and reject a stale plan.
The remote is a temporary directory on disk.
The worktree trials check which registrations the reader resolves and
opens. A missing registration skips both steps. A stale path skips the
open, and a later valid checkout must still appear. The name tests
compare 11-, 12- and 13-byte IDs and count symbolic lookups. For a report
with two one-byte paths, a 13-byte budget must skip the second row's
conflict query. A 14-byte budget must admit it exactly once.

The tree reader tests also check a 20-byte object ID ending at the
largest offset. Each shorter ID must fail before the reader copies
the name or ID. The snapshot tests read files under a Unicode directory.
For example, four invalid bytes decode to four replacement characters
occupying twelve UTF-8 bytes. A four-byte limit must admit the file and
a three-byte limit must reject it.

The commit tests try each sign with the full input and compare acceptance
against the signed 64-bit range. Only a negative sign may precede the
magnitude 9,223,372,036,854,775,808.

In `test_mirror_references` each input adds a stale branch to a separate
bare backup. Mirroring must remove that branch and preserve the source
commit at both ends, even on a repeated input.

Run `python3 tools/contracts.py stdlib.git --stage 2 --cases 128 --seed 1092371 --sdk-coverage --timeout 1200`.
In `test_git_local_transport` a loopback server answers Git discovery
requests with HTTP 404. The test confirms that response before starting
the trials. Clone and fetch must stop after one attempt.
A failed clone must leave the parent directory empty so a local clone
can use the same path. A failed fetch must preserve the checked-out
files and commit. Requests with a different scheme or path must stop
before transfer.

A RustV stand-in for the history process checks the argument list, timeout and
byte budget before returning complete or clipped records. The
[assertion tests](../tests/contracts/stdlib/test.rv) compare each floating-point
tolerance with the next smaller representable value. The runner supplies
UTF-8, empty and binary fixtures. On POSIX it also creates a link to a
file outside the fixture directory, still inside the temporary workspace.

`test_lfs_checkout_validation_order` gives the [LFS entry points](../tests/contracts/stdlib/lfs.rv)
a temporary directory with a regular `.git` file. Invalid phases, SSH
addresses and HTTPS grants must fail before checkout inspection. Valid
plans must reach the Git directory check and leave the fixture unchanged.
Run `python3 tools/contracts.py stdlib.lfs --stage 2 --seed 1102139 --cases 256`.

Run `python3 tools/contracts.py stdlib.sensors --stage 2 --seed 18446744073709551615 --cases 4096`
to check [sensor readings](../tests/contracts/stdlib/sensors.rv) without
hardware. A linear calibration gives exact reference values across the
20-bit input range. The tests check skipped pressure and humidity
readings, required temperature data, invalid calibration coefficients
and the nearest temperature steps inside and outside the DS18B20 range.

To exercise every eight-bit alarm code, run
`python3 tools/contracts.py stdlib.sensors --stage 2 --from-input 0 --cases 256`.
The tests check signed alarms and the temperature step across zero at
each resolution. They compare the raw humidity counts immediately below
and above both SHT4x cutoffs and verify the first failing checksum when
both words are damaged. For BMP280 and BME280 they check read lengths,
reserved bytes and overlong calibration blocks.

Run `python3 tools/contracts.py stdlib.mqtt_session stdlib.parquet_nested stdlib.crypto stdlib.vault --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
Compare the same MQTT publication in a new session and one with a
full queue. For an all-or-nothing vault merge, input 0 pairs a valid
1,024-byte name with one byte too many. Check that the file bytes are
unchanged before retrying the valid name on its own. Merging the
same value again must report zero changes.

Run `python3 tools/contracts.py stdlib.mqtt stdlib.mqtt_session --stage 2 --seed 231772 --cases 512`
to exercise [MQTT sessions](../tests/contracts/stdlib/mqtt_session.rv)
without a network. The tests supply broker replies and timestamps,
compare reconnect writes in order, and check that repeated releases do
not deliver a message twice. They fill all 256 slots in each direction,
test the combined 8 MiB budget, then check exactly how much space each
acknowledgement releases. The [packet tests](../tests/contracts/stdlib/mqtt.rv)
build expected bytes independently and exercise Unicode topic levels,
length prefixes, reserved flags, the 65,535-byte field limit and the
one-MiB body limit. They check up to 4,096 subscription entries per
packet and 4,096 complete packets per read.

Run `python3 tools/contracts.py stdlib.mqtt --stage 2 --from-input 0 --cases 7`
to exercise both sides of the 127-byte remaining-length limit for
a single-byte length field. Each input also splits a publication,
resumes the decoder and checks a receipt and disconnect in the
same read. The session tests reconnect with both an incoming and an
outgoing QoS 2 publication pending and repeat a release.

Replay `0` and `1` in `test_mqtt_identifier_rollover` for both sides of
the identifier wrap. The client keeps identifier 1 in flight or releases
it before sending 65,535. The next request must skip any live identifier.
`test_mqtt_malformed_fields` splits frames inside the header or body and
checks that both decoding paths return the same error. A rejected QoS
byte must leave the saved prefix usable.

In `test_mqtt_edited_publication`, a caller changes a parsed packet
before passing it to the client. Every invalid change must fail before
any acknowledgement or delivery. Replay `0`, `1` and `2` in
`test_mqtt_edited_payload_limit` to count the UTF-8 topic and any
identifier against the 1 MiB packet body limit for each delivery level.

Run `python3 tools/contracts.py stdlib.test stdlib.tracing stdlib.error stdlib.source stdlib.buffer stdlib.regex stdlib.regex_budget --stage 2 --cases 256 --seed 1282137 --sdk-coverage`
to check the test runner and its input and output limits. The [runner tests](../tests/contracts/stdlib/test.rv)
seed a failure after one to seven successful draws. They compare its
index, value and reason with the expected draw. Replay `0` to put a
smaller failure exactly at reduction attempt 4,096, then just beyond it.
Only the first may change the saved counterexample.

Run `python3 tools/contracts.py stdlib.source stdlib.syntax --stage 2 --from-input 0 --cases 256`.
The [source tests](../tests/contracts/stdlib/source.rv) check punctuation
inside quoted strings and nested arguments, control characters in names
and binary integers at their caller-supplied limits. The [syntax tests](../tests/contracts/stdlib/syntax.rv)
vary declaration counts, byte limits and indentation. They check the
end of a class, expression or literal against the next sibling. Source inputs
0 through 3 also check the Unicode scalar values immediately outside
the surrogate range and reject both ends of that range.

Run `python3 tools/contracts.py stdlib.regex_budget --stage 2 --from-input 0 --cases 16`
to compare case-insensitive byte ranges against every byte and check
the exact bytes left after deleting matches. The Unicode tests also
check the byte offsets around K and ſ with Unicode mode on and off.

Run `python3 tools/contracts.py stdlib.regex stdlib.toml stdlib.json_limits stdlib.csv_records stdlib.xml --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
The byte replacement test keeps the invalid byte and compares the
expanded capture with the original digits. The XML test checks the
element name, text, entity reference, empty child and closing tag in
order. Two more reads must both return `none()`.

Run `python3 tools/contracts.py stdlib.regex --stage 2 --from-input 0 --cases 256`
to visit each byte with ASCII digit, whitespace and word classes and
their complements. The [regex tests](../tests/contracts/stdlib/regex.rv)
also compare short and negated Unicode classes, match control characters
and check error positions for text and byte patterns after multibyte prefixes.

Run `python3 tools/contracts.py stdlib.regex stdlib.regex_budget --stage 2 --cases 1024 --seed 678124 --sdk-coverage`
to check regular expressions. The [replacement tests](../tests/contracts/stdlib/regex_budget.rv)
compare capture expansion with known strings, including multibyte
characters and arbitrary bytes. They exercise joins around 512 pieces
and require the browser engine to reject an output one byte past its
128 KiB budget. In-memory readers and writers fail at selected records.
The test checks the exact number of calls before processing stops.

Replay `0` to filter all 256 byte values through the 14 ASCII classes
and their complements. The tests compare the directly linked engine and
the SDK with a separate byte classifier. They also check Unicode scalar
escapes, zero-width word boundaries and byte offsets for Greek captures.
A collection limit of zero returns no matches. A replacement limit of
zero replaces all matches.

Run `python3 tools/contracts.py stdlib.docopt --stage 2 --cases 1024 --seed 673257`
for [usage patterns](api/docopt.md). The [parser tests](../tests/contracts/stdlib/docopt.rv)
generate command groups, aliases, repeated values and default arguments.
They compare spelling suggestions with an independent Unicode edit distance,
check the exact output of help and version requests and reject incomplete
patterns without exiting the test process.

Run `python3 tools/contracts.py stdlib.graph stdlib.grid stdlib.strokes --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
Each input closes a chain of two to five nodes and checks that the
longest path query rejects the cycle. The grid test removes one cell
before rotation. The stroke test resamples a stroke at three
positions and checks which timestamp survives a pause at the turn.

Each standard library module has its own suite. For example, the
[graph tests](../tests/contracts/stdlib/graph.rv) compare paths against
distances computed independently on five nodes. For acyclic graphs they
enumerate the 31 nonempty subsequences of a fixed node order, discard
paths with missing edges and use the rest to predict the longest path,
the distance from either of two sources and which edges are redundant.
They also restore a search with an impossible distance or a broken
predecessor chain. Replay `18446744073709551615` for a complete acyclic
graph and `0` for the empty edge set. Use `--from-input 0 --cases 81` to
check complete graphs on zero through eight vertices, including repeated
edges, loops and every prefix of the vertex list. Another trial closes a
chain into a ring and checks the length and every step of the cycle.

```sh
python3 tools/contracts.py stdlib.graph --stage 2 --cases 1024 --seed 1240137 --sdk-coverage --timeout 1200 --report build/contracts/graph.json
build/contracts/test-lab --verify-checks stdlib.graph build/contracts/graph.json
```

The [grid tests](../tests/contracts/stdlib/grid.rv) use a nine-cell board.
The low nine bits select walls. The next part of the input selects the
goal modulo nine. An independent adjacency table supplies the tie order.
Eight rounds of distance updates suffice for every simple path. The
test checks paths from all nine starting cells, including the case
where a wall appears under the walker. An invalid goal or an oversized
board must be rejected before the cell predicate runs.

One-row and one-column cases check the last cell after every rotation,
clipped overlays and mismatched grid lengths. A wall across a single
row separates an unreachable start from the wall itself. An actor on
the wall can step off toward the goal. A cell behind the wall has no
route.

The [range tests](../tests/contracts/stdlib/ranges.rv) place a gap between
two long spans. They check both sides of the gap and the exclusive
end without enumerating the spans. A restored index with a missing
offset or a rank that would wrap must return `none()`.

In `test_range_last_gap`, try an opening ending near the largest offset.
A request for the entire gap must succeed. One more position must fail.
The coverage histogram also has to add two disconnected spans without
losing the last position. `test_range_last_item` checks the difference
between gathering past the end of a list and removing a clipped range.

```sh
python3 tools/contracts.py stdlib.grid stdlib.ranges --stage 2 --cases 256 --seed 1255137 --sdk-coverage --timeout 1200 --report build/contracts/grid-ranges.json
build/contracts/test-lab --verify-checks stdlib.grid stdlib.ranges build/contracts/grid-ranges.json
```

The [stream tests](../tests/contracts/stdlib/streams.rv) supply readers that
return one byte at a time or exceed the requested size. They check
pending bytes at a buffer threshold and file contents before and after
a commit or discard. They also assemble a writer with an invalid capacity
or a byte count that disagrees with its parts. A shared counter must stay
at zero when the writer refuses to drain. Reader checks include an offset
past the end, a 16 MiB request and the first byte over the limit.
File tests use temporary directories. Generated
inputs are reproducible. OS-provided values and worker completion
order can vary, so the corresponding tests
check the allowed range of results.

The [multipart tests](../tests/contracts/stdlib/multipart.rv) construct an
upload independently of the encoder. They compare each fragment with the
original bytes and account for framing, the preamble and the epilogue in
the total size. Use
`python3 tools/contracts.py stdlib.multipart --replay 0 --timeout 420`
to encode a 64 MiB body and reject an extra byte. Run
`python3 tools/contracts.py stdlib.multipart --cases 256 --seed 1013511`
to check generated headers. These
exercise the 32-parameter cap, duplicate names, quoted strings, control
characters and unsupported field encodings. A partial header must
produce no data. Both parsing modes must return the same error.

The [event stream tests](../tests/contracts/stdlib/sse.rv)
vary UTF-8 splits and line endings, check when an ID becomes visible and
count inherited IDs against the 16 MiB output limit. Restarting midway
through a block must keep the last complete ID and retry delay. A mix of
one-byte and two-byte characters must fit the 8,192-byte ID limit exactly.

The generated [HTTP header cases](../tests/contracts/stdlib/http_request.rv)
check exact transport and credential names, lookalike prefixes and
quoted link parameters. The [download tests](../tests/contracts/stdlib/http_content.rv)
compare multipart bytes in request order, including payloads that collide
with every candidate boundary. They reject short and long reads and
check file slices, conditional requests and worker counts on loopback.
Run `python3 tools/contracts.py stdlib.event_feed --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
An event containing multibyte text must fit the history exactly at
its encoded length. Appending a second event one byte too large must
preserve the original frame and its byte count.

Run `python3 tools/contracts.py stdlib.http_content stdlib.sse --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
In `test_download_range_validator`, input 0 checks three ways of
writing the same timestamp in `If-Range`. All three must return the
same suffix with status 206. Input 1 moves the timestamp one second
later and expects the complete body with status 200. The event
stream tests also check that an invalid retry delay leaves the last
valid interval intact.

Run `python3 tools/contracts.py stdlib.http_request stdlib.http_content --stage 2 --seed 801233 --cases 512`.

The [HTTP codec tests](../tests/contracts/stdlib/http_stream.rv) split
requests inside fields, chunks and trailers. They compare responses with
the expected wire bytes and check the field, header, date and body limits.
The [HTTPS tests](../tests/contracts/stdlib/https.rv) run with two temporary local
authorities. Run `python3 tools/contracts.py stdlib.https --stage 2 --cases 32`
with OpenSSL on your path. The tests exercise identity limits, certificate
rotation with an open session, worker responses, uploads and handshake
deadlines. They leave system trust settings unchanged.
In `test_https_rotate`, replay 0 for a wrong method and 1 for a missing
path. Check the 404 status, seven-byte body, media type and declared
length while an earlier connection remains usable.

The [server tests](../tests/contracts/stdlib/http.rv) use local loopback.
They compare the bytes received with the counts of completed, rejected and
failed connections. A producer that returns an error must leave the final
chunk absent. A local echo server returns the original JSON bytes. The
client checks the exact byte limit and a one-byte shortfall, consumes a
binary prefix, then decodes the remaining record. An invalid reading must
name the failing array index. The [HTML cases](../tests/contracts/stdlib/html.rv) check
escaped page fragments, exact progress values, finite meter ranges and
chart coordinates. The `test_html_numeric_controls` trials check the
switch from number and range inputs to text above 9,007,199,254,740,991.
They verify the exact decimal value, disabled fields and invalid drafts.
Other cases check 128-byte names, duplicate attributes, date errors,
checkbox state and leading newlines in a memo. Run
`python3 tools/contracts.py stdlib.multipart stdlib.sse stdlib.http stdlib.http_stream stdlib.html --cases 256`.

Run `python3 tools/contracts.py stdlib.csv stdlib.document --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
The [CSV reader trials](../tests/contracts/stdlib/csv.rv) check a
quoted newline, doubled quotes and an unterminated last line. The
flexible reader must return the short row and then stay at EOF.
Both PDF and FictionBook markers have to fit completely in their
first 1,024 and 16,384 bytes respectively.

Run `python3 tools/contracts.py stdlib.document --stage 2 --cases 128 --seed 934100 --sdk-coverage`.
The [document trials](../tests/contracts/stdlib/document.rv) use a
callback to check the exact 64 MiB input and 32 MiB output limits.
Replay 0 and 1 for input size, and 2 and 7 for UTF-8 output size.
Other trials place a PDF signature across the end of the 1,024-byte
search window and check the timeout sent to the worker. The public
entry points run against an empty directory.

Replay 2 and 3 in `stdlib.document` to compare a 120,000 ms timeout
with one just above it. Both must pass exactly 120,000 ms to the
converter callback. A partial, altered or shifted ZIP signature must
stop the call. The tests also compare ZIP signatures in MOBI and AZW
files with lengths of 68 and 69 bytes.

Use `--from-input 0 --cases 8` to check every subset of the three
converters in `test_document_installation`. With no converters, the inventory must
remain unread. A nonempty selection reads it once and keeps exactly
the first twelve characters. A shorter value must fail.

Run `python3 tools/contracts.py stdlib.identity --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
The [identity tests](../tests/contracts/stdlib/identity.rv) simulate a file
changing between publication attempts. They check that the replacement
survives and no destination appears. A separate check forces name
collisions and verifies the handle returned for the available name.

Run `python3 tools/contracts.py stdlib.audio stdlib.desktop stdlib.desktop_input stdlib.identity --stage 2 --cases 256 --seed 1643137`
for device and file checks. On Linux the [display fixture](../tools/contract_engines.py)
returns a 15-byte capture. Reading it with a 14-byte budget must fail.
Clipboard tests simulate Wayland and X11 separately and together to
check helper order, whitespace and the first reported error.

Run `python3 tools/contracts.py stdlib.desktop --stage 2 --cases 128 --seed 934100 --sdk-coverage`.
A failed capture must preserve the previous file byte for byte. On
Linux the test runner installs a private display fixture. The first
input opens a virtual session, resumes one and checks the framebuffer
arguments. Any single replay runs all three modes. The fixture checks
the command, exchanges events and sends a fixed capture payload.
It never opens a display device.

On Linux, `python3 tests/stages/engine_calls.py` checks each compiler
stage against a temporary SDK. It checks a missing converter, output
limits, timeouts and whether a failed screenshot leaves the old file intact.

The [desktop tests](../tests/contracts/stdlib/desktop_input.rv) use
in-memory replacements for the clipboard and notification services. They
check the exact text passed on, host errors, NUL characters, blank titles
and UTF-8 byte limits. Replay input 0 for a 1 MiB clipboard value and
one byte over. The simulated Linux sessions try the next tool only when
the first is missing. A read error from an installed tool must reach
the caller. The public clipboard read runs only on Linux with no display.

The [virtual-time tests](../tests/contracts/stdlib/test_schedule.rv) check
the 80-byte event name limit and the order of the callbacks. A failed
trace read must leave the clock untouched. A successful replay must
advance it once by the recorded amount, even if the request differs.

```sh
python3 tools/contracts.py stdlib.system stdlib.desktop_input stdlib.test_schedule stdlib.test --stage 2 --seed 1180137 --cases 256 --sdk-coverage --timeout 1200
```

The [archive](../tests/contracts/stdlib/archive.rv) and
[filesystem](../tests/contracts/stdlib/filesystem.rv) cases check what
remains after a failed operation. An invalid link must leave the old
archive intact. A copy one byte over budget must leave no partial tree.
Each nested folder counts against the entry limit. The tests repeat the
copy one entry short and at the exact limit with a UTF-8 name, an empty
folder and either an empty file or a file containing its own name.
The [compression cases](../tests/contracts/stdlib/compression.rv) check
repeated blocks against exact and one-byte-short output limits. Run
`python3 tools/contracts.py stdlib.archive stdlib.filesystem stdlib.compression --seed 6630 --cases 128`.

Run `python3 tools/contracts.py stdlib.platform stdlib.archive --stage 2 --cases 256 --seed 970312 --sdk-coverage --timeout 1200`.
The [record tests](../tests/contracts/stdlib/platform.rv) check
512-byte tar headers and padding without writing files. Replay `0`
and `1` for the largest octal size and the first binary size. These
tests also check that a multibyte name is never cut within a character
and that the long name and link records precede the member header.

The [integer checks](../tests/contracts/stdlib/math.rv) determine which
signed operations fit before comparing the ordinary, checked and
saturating results. They include division by zero, the smallest signed
integer divided by −1 and shifts either side of the word width. The
[decimal checks](../tests/contracts/stdlib/text.rv) compare the full
formatted string for known inputs and check the bit pattern after
parsing a generated finite number. They vary the sign and the digits
after an exact midpoint between adjacent floats. Integer powers of ten
exercise the exact decimal conversion even with `--cases 1`. Run both with
`python3 tools/contracts.py stdlib.math stdlib.text --seed 738126 --cases 2048`.

Run `python3 tools/contracts.py stdlib.math_bytes --stage 2 --from-input 0 --cases 65536`
to try every pair of byte values. The [byte checks](../tests/contracts/stdlib/math_bytes.rv)
compare signed and unsigned results, including division by zero and the
unrepresentable quotient of −128 divided by −1. Use `stdlib.math` with
`--from-input 0 --cases 2098` for every finite positive power of two in
both floating-point formats.

Run `python3 tools/contracts.py stdlib.math --stage 2 --seed 1017553 --cases 1024`.
The [floating-point tests](../tests/contracts/stdlib/math.rv) divide
integers by eight to obtain exact fractions. For either sign of the
divisor, compare the result with an integer remainder scaled by the
same factor. A negative exact multiple must produce negative zero.
When converting to single precision, check the two doubles adjacent
to a tie as well as the tie itself.

Run `python3 tools/contracts.py stdlib.math stdlib.decimal stdlib.numeric --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
The [math tests](../tests/contracts/stdlib/math.rv) feed the same signed
inputs to checked and saturating operations. When a result overflows,
the test checks which endpoint it reaches. The complex number tests
compare a square with the real and imaginary parts computed separately.

Run `python3 tools/contracts.py stdlib.numeric --stage 2 --seed 1184137 --cases 1024 --sdk-coverage --timeout 1200`.
The [numerical tests](../tests/contracts/stdlib/numeric.rv) record the
order and number of calls made by each integration rule. Replay `0`
to see adaptive integration exhaust five samples and complete the same
integral with nine. Other checks construct a dividend from known factors
and a bounded remainder, test signed zero on both sides of the negative
real axis, and scale a quadratic by the smallest positive and largest
finite doubles. Both roots must still fit.

The tests also scale a 3–4–5 triangle and check real and imaginary
components near the range limits. For a polynomial with one nonzero
term, the degree and coefficients determine the exact derivative and
integral. The tests use degrees zero through 32, cancel the leading
term and check that division by the resulting zero polynomial fails.

Run `python3 tools/contracts.py stdlib.math stdlib.math_f32 compiler.literals language.integers --stage 2 --cases 512 --seed 1182137 --sdk-coverage --timeout 1200`.
The [word conversions](../tests/contracts/stdlib/math.rv) compare raw
words with values built by signed arithmetic and exact binary fractions.
The [language trials](../tests/contracts/language/integers.rv) pop a
value from a list inside the cast, then check the remaining list. Replays
also test malformed type names in both operand positions and preserve NaN
payloads through nested casts.

To check inverse sine and cosine, run
`python3 tools/contracts.py stdlib.math --stage 2 --seed 1533137 --from-draw 0 --cases 4096`.
Each input tests both signs and samples around 1/2, √(1/2) and the
ends of the domain. The angles coincide at √(1/2). A separate
power series checks the two results within four representable steps.
Zero and the endpoints must match exactly. Values just outside the
domain must return NaN. Use `--replay 0` to include both signed zeros
and the endpoints.

Run `python3 tools/contracts.py stdlib.math_f32 stdlib.dsp stdlib.pcm stdlib.plot stdlib.stats --stage 2 --cases 256 --seed 1643137`
to check both sides of a quarter turn, the response of a one-sample
delay and the levels of an impulse in one audio channel. The plot
tests check the first index of repeated high and low values, even
when larger peaks fall just outside the window. The statistics tests
swap the requested column order before submitting a short row.

Run `python3 tools/contracts.py stdlib.math stdlib.math_f32 --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
Replay input 0 in `test_math_power_classes` for signed zero, infinity
and NaN. A quiet NaN raised to zero must give one. A signaling NaN
in the same expression must give a quiet NaN. The trials also compare
the bit pattern of eight raised to the nearest double approximation
of two thirds with the representable value just below four.

Run `python3 tools/contracts.py stdlib.math stdlib.math_f32 --stage 2 --seed 1051537 --cases 512 --sdk-coverage --timeout 1200`.
The [single-precision trials](../tests/contracts/stdlib/math_f32.rv)
compare the result with a series evaluated in double precision near zero.
They allow one representable step from the rounded value. Replay `0`
for all 279 integer exponents from −150 through 128, including exact
subnormal results, the tie at zero and overflow to infinity.
Replay `0` in `test_f32_scalar_root` to check both signs and all 256
exponent fields. The native test calls the freestanding RustV square
root directly. For a finite positive input, the returned float must
match the hosted result and the input must lie between the squares of
the two neighboring midpoints. Each square is exact in binary64.

In [the word tests](../tests/contracts/stdlib/math.rv), each bit moves
to an independently calculated position. The distance check maps signed
integers into unsigned order so the distance between the extremes fits.
The floating-point comparisons include both signs and distinguish
signaling and quiet NaNs by the encoded bits. Replay `0` for the
adjacent single-precision inputs that give the last finite exponential
and the first infinity, or the last positive result and the first zero.
Try `--replay 4095` to check the far end of each input window.

The [signed](../tests/contracts/language/widths.rv) and
[unsigned](../tests/contracts/language/integers.rv) tests check all
65,536 byte pairs for each type. Wider arithmetic gives the expected
checked, saturating, wrapping and overflowing results. Generated 8-,
16- and 32-bit inputs cover both division conventions and zero divisors.
For 64-bit inputs, the tests multiply four 16-bit digits per operand
to check both halves of the product and signed and unsigned overflow.

The byte tests also vary the shift count through the largest `int`,
check out-of-range shifts and rotate the bits back into place.
Run `python3 tools/contracts.py language.integers language.widths --stage 2 --from-input 0 --cases 256`
for consecutive byte inputs.

The [nested write tests](../tests/contracts/language/updates.rv)
compare each edit with a flat reference buffer and check the order of
index and value expressions. Invalid replacements and a failed `?`
must leave the destination intact. Run all three suites with
`python3 tools/contracts.py language.integers language.widths language.updates --cases 4096 --seed 1008001`.

Check the compiler's choice of operations alongside their runtime effects
with `python3 tools/contracts.py compiler.assignments compiler.mutations language.updates --cases 512 --seed 1558137`.
The runtime cases trace each index and operand for all eleven assignment
operators. They also check inserts and replacements that read from the
same list, appending text to itself, and guarded counters at zero and
`MAX_INT`. A failed lookup in a later operand must skip the write and
the remaining expressions. The compiler checks inject an error at each operand
and count how many the compiler requested.

Run `python3 tools/contracts.py language.bits language.guards --stage 2 --seed 748537 --cases 1024`
to check shifts and bit masks. The [bit tests](../tests/contracts/language/bits.rv)
use doubling and division to predict the result for all eight integer
types. They check expression and assignment forms, sign extension and
the effect on a saved copy of the list. A byte read produces an `int`.
Shifting it is legal, but storing a result greater than 255 must stop
the child process with a byte-range diagnostic.

Run `python3 tools/contracts.py stdlib.collections --stage 2 --cases 256 --seed 1217137`
for [collection tests](../tests/contracts/stdlib/collections.rv). The bitset
trials check the last bit before a word boundary, the first bit after it
and the unused bits of the final word. The map trials check which duplicate
is removed and where a reinserted key appears after compaction.
Use `--from-input 0 --cases 55` to replay the collection limits. The
checks follow every hash chain across growth and compaction, shrink
a deque after rotating it and compare multimap groups before and after
removing a repeated value. A failing map operation must stop invoking
its callback at the first error.
Run `python3 tests/stages/rings.py` for an independent model. On Linux
this also checks that an invalid index in a huge request returns `none()`
under a memory limit.

Use `python3 tools/contracts.py stdlib.seq stdlib.iter --cases 1024`
for unequal inputs, stable ordering of tied keys and callbacks that
must stop at the first error. The lazy iterator tests count input
requests, including requests that return the end of a stream.
In `test_iterator_decisive_value`, a read past the answer fails even if
the final result is right. In `test_sequence_run_order`, distinct values
share keys in separate runs. The tests compare `chunk_by` with adjacent
slices and `group_by` with every matching position in the full input.

Run `python3 tools/contracts.py stdlib.seq --stage 2 --from-input 0 --cases 486`
for every pair of lengths in the zip trials and every pair of merge
lengths at six shared keys. The [sequence tests](../tests/contracts/stdlib/seq.rv)
distinguish an absent input from an element containing `none()`.
Zero widths and strides must fail for every input size. A list too long
to index or too large to represent in bytes must fail before invoking
the generator. The tests check the order of forward and reverse visits, compare
intermediate accumulator values and limit the number of partition probes
to the number of times the input length can be halved before reaching zero.
Choose **Limits** for the `seq` module in **Functions** to review those
checks alongside allocation, window size and early return tests.

Run `python3 tools/contracts.py language.iteration --stage 2 --cases 4096 --seed 1086239`.
In `test_language_iterator_lifetime`, replay 0 for an empty source and
18446744073709551615 for a nonempty source read to the end. The test
records each source evaluation, iterator call, poll and deferred cleanup.
A comprehension must stop polling at `break`. The other iterator tests
remove and insert map entries while visiting the original keys, and check
that text offsets stay on scalar boundaries while byte offsets advance
one by one.

The [structured error tests](../tests/contracts/stdlib/error.rv) build
chains of up to 16 layers with empty and repeated codes, Unicode filenames
and positions up to the largest unsigned integer. They compare every
layer, the nearest match and the exact bytes in both report formats.
Wrapping a missing file error must preserve the system code and call the
description once. Nested traces check the exact line and Unicode column
of each call and leave the original cause unchanged.

The [task inspector test](../tests/contracts/stdlib/task_inspection.rv)
runs alone with a new snapshot file. It fills one queue with `try_send`
and checks that one more value would not fit. It checks both queue lengths
and capacities while one worker waits to send and another waits to receive.
It waits until a later snapshot reports a longer wait for both workers,
then checks delivery in order after both resume. Run
`python3 tools/contracts.py stdlib.task_inspection --stage 2`.

The [environment tests](../tests/contracts/stdlib/env.rv) run in a separate
process with known missing, empty and multiline values. They insert NUL
and equal signs into keys. On POSIX they also check that distinct paths
with invalid UTF-8 stay distinct and have no text value. The separate
[default directory test](../tests/contracts/stdlib/env_default.rv)
removes `TMPDIR` in its child process. It checks that the native directory
stays stable, resolves to `/tmp` on Linux and preserves generated child
names. It uses path operations without creating those files.

```sh
python3 tools/contracts.py stdlib.env stdlib.env_default stdlib.error --stage 2 --seed 1187137 --cases 512
```

The [record tests](../tests/contracts/language/records.rv) read older
field names in JSON, CSV and TOML. They compare the exact output of
the migrated record, distinguish missing values from explicit empty
ones and reject repeated, unknown or out-of-range fields. Run
`python3 tools/contracts.py compiler.record_metadata compiler.syntax language.records`
to test both the compiler helpers and their behavior in a compiled program.

Run `python3 tools/contracts.py stdlib.toml --stage 2 --seed 1108117 --cases 256`.
`test_toml_create_paths` checks the exact bytes after creating a key in
a document with a byte order mark or CRLF line endings. `test_toml_inline_edits`
reopens nested JSON edits under quoted or empty keys. `test_toml_replace_tables`
checks whether an edit targets one array item or replaces the table.
Missing indices and invalid values must leave the original text intact.
`test_toml_query_recovery` compares escaped path segments with keys
built from individual characters. It rejects malformed suffixes and a
129th step, then restores one entry without changing a neighboring key.

Use `python3 tools/contracts.py stdlib.structured_text --stage 2 --seed 1577137 --cases 512`
to mutate a TOML document with multibyte text and both LF and CRLF endings.
For this input family the editable and dynamic readers must agree on
acceptance. An error must identify a line in the input and a column no
further than one scalar past that line. For valid documents the test adds
a literal key containing dots, reopens the result and checks the new
value. Removing that key from each reader's output must recover all the
other values. The original document must still render byte for byte.

Use `python3 tools/contracts.py stdlib.toml --stage 2 --from-input 0 --cases 1440 --timeout 2400`
to cover every UTC offset from `-23:59` through `+23:59`. The JSON view
normalizes `-00:00` to `+00:00` while the original text stays intact.
The [TOML tests](../tests/contracts/stdlib/toml.rv) also check the exact
line and column reported for missing delimiters after Unicode keys, and
the order of sibling tables when a parent is declared after its children.

The [pointer tests](../tests/contracts/stdlib/json.rv) escape each key
independently before joining the path. They check an empty path, an empty
key, invalid escapes and strings such as `~01` that decode only once.
A failed typed read must report the key and array index where it failed.
For example, a map can take a list of pairs, so a malformed first pair
must point to element zero.

The [JSON limit tests](../tests/contracts/stdlib/json_limits.rv) split
surrogate pairs at different byte offsets and check which bytes remain
after each read. They also check signed zero, exponent overflow, field
removal and edits at the 127-container limit. Reads on local variables
must agree with reads on newly parsed values. Run
`python3 tools/contracts.py stdlib.json_limits stdlib.json --stage 2 --cases 1536`.

To check all 45 public JSON functions, save a report and ask Test Lab
to verify the calls made by each reviewed test. Choose a new filename
for each run.

```sh
python3 tools/contracts.py stdlib.json stdlib.json_limits stdlib.json_roundtrip \
    stdlib.structured_text stdlib.state_files --stage 2 --seed 1258137 \
    --cases 256 --sdk-coverage --timeout 1200 --report build/contracts/json-review.json
build/contracts/test-lab --verify-checks stdlib.json build/contracts/json-review.json
```

`test_json_retry_positions` consumes one record, splits the unread bytes
and retries a failed typed read. Both successful paths must agree on the
next byte and report the same absolute position for a malformed record.

The [command tests](../tests/contracts/stdlib/cli.rv) compare both version
flags with the expected display name, message, stream and exit status.
They also mix attached values, separate values, empty tags and switches
after `--`. A value beginning with a dash must stay intact when its
option allows it. Repeating a count flag must stop at 255.
Try `python3 tools/contracts.py stdlib.cli --stage 2 --cases 256 --seed 1010023`.
The tests compare complete diagnostics when an option is misspelled or
belongs to a child command. They also try the suggested `--` escape and
check that the parser returns the original filename.

Run `python3 tools/contracts.py stdlib.cli --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
Try both `copy` and `cp` with a Unicode filename, a destination that
starts with a dash after `--`, or conflicting file and standard input
options. The tests check the parsed paths and make sure a hidden flag
stays out of all five shell completion scripts.

The [CLI tests](../tests/contracts/stdlib/cli.rv) also check how short
and long help handle empty sections and an unmatched brace. They check
the last available choice, report the full exit status and keep hidden
options out of the manual and all five shell completion formats.

Compare diagnostics from the parser, manual generator and shell completion
generators and verify all 57 command-line functions in Test Lab.

```sh
python3 tools/contracts.py stdlib.cli --stage 2 --cases 384 --seed 1181137 --sdk-coverage --timeout 1200 --report build/contracts/cli.json
build/contracts/test-lab --verify-checks stdlib.cli build/contracts/cli.json
```

The tests check when a line containing a wide character wraps and compare
option ordering before and after sorting. They verify that file completion
works in all five shells and that a text option with a path hint still
returns text. The cases include duplicate aliases, invalid
defaults, conflicting options and a later modifier that fixes an earlier
setting. They also check the exit status and output stream for nested help.
On POSIX, `python3 tests/sdk/sdk_cli.py` supplies native arguments with
invalid UTF-8. A file option must preserve every byte, even after a short
or long option prefix. Text and numeric options must reject those bytes.

[Terminal tests](../tests/contracts/stdlib/terminal.rv) check the escape
sequence for mixed-case hex channels, leading plus signs and invalid bytes
at each position. Run
`python3 tools/contracts.py stdlib.cli stdlib.terminal --from-draw 0 --cases 128`.

The [disk](../tests/contracts/stdlib/disk.rv) and
[FAT](../tests/contracts/stdlib/fat.rv) properties build small images in
memory. They compare padded sectors and file ranges with the input bytes.
Run `python3 tools/contracts.py stdlib.fat --cases 256 --seed 776197` to
check a FAT12 chain stored in the order 2, 4, 3. The tests set those
links independently of the writer and compare reads across both breaks.
They also fill the last cluster, add one excess byte, check the 255-unit
UTF-16 name limit and damage long names next to a second file. A damaged
name must leave both short names and file contents intact.
In [disk tests](../tests/contracts/stdlib/disk.rv), check a generated
partition ending at the last usable sector, an overlap and a one-sector
overrun. The recovery test changes one bit of either GPT partition
array before applying the same change to its mirror. The FAT tests
split a Unicode character across two long-name records, read through a
fragmented FAT16 chain and check both FAT32 table choices. In
`test_fat_active_copy` use `--replay 0` for the first table and
`--replay 1` for the second.

The [FAT32 sector tests](../tests/contracts/stdlib/fat_info.rv) also check
the free count, next available cluster, signatures and reserved bytes
when the volume has one free cluster or none.
The [boot archive tests](../tests/contracts/stdlib/initrd.rv) and
[kernel tests](../tests/contracts/kernel/initrd.rv) read hand-built cpio
records so a mistake in the writer cannot mask a reader error. They cover
mixed-case hexadecimal fields, parent paths, name collisions, truncated
records and nonzero data after the trailer. Replay input 0 of
`stdlib.initrd` for the 32 MiB archive limit, including header and trailer
alignment. To exercise both readers, run

```sh
python3 tools/contracts.py stdlib.initrd kernel.initrd --stage 2 --seed 1167137 --cases 384 --sdk-coverage --timeout 1200
```

Run `python3 tools/contracts.py stdlib.initrd stdlib.elf stdlib.pe stdlib.uefi --stage 2 --from-input 0 --cases 256 --timeout 1800`
to check 255-byte path components, four-byte archive alignment, all
eight bits of an ELF32 relocation type and the last complete 32-bit
pointer in a PE section. The PE reader also checks whether a range
ends on the last byte with file data or crosses into padding. The
archive test reads a nested file and rejects a read of its parent
directory. The [UEFI tests](../tests/contracts/stdlib/uefi.rv)
also check source line records and memory reservations. Inputs 0 to
19 place the end of a boot resource on both sides of the page boundaries
for the flat and paged layouts.

The [board tests](../tests/contracts/stdlib/arduino.rv) decode generated
register writes to check SPI and I²C speeds and EEPROM addresses. They also
decode the upper limit of each array and EEPROM comparison. The tests
distinguish a direct access that must stop on failure from an optional
read that must return an absent value.

The [AVR instruction tests](../tests/contracts/stdlib/arduino_math.rv)
compile small sketches and decode the instructions that compute each
result. They compare 16-bit checked, saturating and wrapping operations
with wider integer arithmetic. They also simulate empty and ready serial
ports and a clock tick between loads, check interrupt vectors, and reject
unexpected memory accesses. The `let … else` sketches check both paths.
A failed pattern must return before any store. A successful pattern
writes the expected two bytes to SRAM.

The [AVR interpreter](../tests/contracts/stdlib/arduino_math.rv) also
checks both bytes of every store during arithmetic and array updates.
Replay inputs 0 through 4 in `stdlib.arduino_math` for addition,
subtraction, multiplication, division and remainder. The first three
wrap on `u16` and halt on an out-of-range index result. A zero divisor
must halt before the store in both modes. For an indexed update,
reading a second array element must preserve the destination address
and the old value, even when both indices select the same element.

The record sketches swap fields, copy fixed arrays and restore a saved
record. The test checks the address and value of each store, including
temporary copies. It rejects reads from unwritten memory and checks the
largest record that fits beside the return address. The assignment tests
compare the line, column and message for 18 invalid forms. Replay
`python3 tools/contracts.py stdlib.arduino_math --replay 5` for a type
mismatch, an invalid empty array and extra tokens after an array. Run `make check-arduino`
for full programs in QEMU.

```sh
python3 tools/contracts.py stdlib.disk stdlib.fat stdlib.fat_info stdlib.initrd kernel.initrd --cases 256
python3 tools/contracts.py stdlib.arduino stdlib.arduino_math --seed 35781 --cases 256
```

The [statistics tests](../tests/contracts/stdlib/stats_series.rv) choose
the even significand for the median of two adjacent floating-point values.
They include subnormal numbers, values near overflow and samples on both
sides of the 32-element selection threshold. A separate check doubles
a constant series to reach the largest population count. The next addition
or merge must return an error and preserve the series. Moving windows use
integer offsets from 2⁵² to check variance independently of the rounded mean.
The [column tests](../tests/contracts/stdlib/stats_columns.rv) rank raw
bytes by counting how many keys should precede each one. They include
empty fields, invalid UTF-8, duplicate selections and ties. A rejected
batch must leave the counts intact, and later updates must leave earlier
snapshots unchanged. Mixed integer and fractional columns check how the
zero option affects means and variance while leaving the median and
extrema unchanged. A column with an overflowing sum or variance must
report an error while numeric and retain the original fields if it
later widens to text or bytes.

Use `test_stats_worker_batches` to check summaries of 1,023, 1,024 and
1,025 rows with five selected columns. The results must preserve the
order of repeated selections, and an overflow in the last column
must produce the same error for one worker and for several. Run on
a host with two or more available CPUs to exercise parallel batches.

The [sample tests](../tests/contracts/stdlib/stats_inputs.rv) vary the
payload of a nonfinite value, move large readings through a window
and check the result after they leave. Replay `0` to recover a single
unit after two larger terms cancel. The weighted trials also cancel
unequal products and test both sides of the overflow boundary.
The independent Python check converts binary64 readings and weights
to exact fractions, then compares the bits of each sum, mean, weighted
mean and complete moving window, including the sign of underflow.

```sh
python3 tools/contracts.py stdlib.stats stdlib.stats_inputs stdlib.stats_series stdlib.stats_columns --stage 2 --seed 171114 --cases 1024
python3 tests/stages/stats_numeric.py
```

Run `python3 tools/contracts.py stdlib.autodiff stdlib.neural stdlib.recurrent stdlib.tensor --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
With identity weights, the predicted class has one more unit of score
than the other classes. The classifier checks the mean loss against
the number of correct predictions. The gradient tests check that
detaching a result blocks its derivative and that a perfect match to
the target gives zero loss and input gradient.

Run `python3 tools/contracts.py stdlib.tensor stdlib.autodiff --stage 2 --from-input 0 --cases 32`
to check the last valid tensor coordinates, the first class outside a
table and draws on exact sampling boundaries. The [gradient
checks](../tests/contracts/stdlib/autodiff.rv) also compare the sum of
repeated row contributions and verify that a rejected seed shape leaves
the recorded values usable for another backward pass.

The [autodiff tests](../tests/contracts/stdlib/autodiff.rv) compare
derivatives with finite differences and exact dot-product gradients.
They check clipping and restore Adam checkpoints from lossless files.
They also assemble checkpoints by hand to test missing fields, equal-size
moments with the wrong shape, invalid step counters and nonzero initial
moments. Run `python3 tools/contracts.py stdlib.autodiff --stage 2 --replay 0`
to restore 4,096 names sharing 16,777,216 logical elements. The next
name and the next element must each be rejected.

Run `python3 tools/contracts.py stdlib.lora stdlib.image_models stdlib.matrix stdlib.qr stdlib.stats_columns --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
In `test_minimize_frozen`, a frozen square root at zero must allow a
step on the trainable term even though its own derivative is undefined.
`test_stats_table_capacity` reads the last selected column from both
table constructors and checks that the next index fails. QR inputs 0
through 3 fill a version 1 symbol at each correction level. One more
byte must change the width from 21 to 25 modules.
For the matrix power check, the top right entry must equal the product
of the two entries above the main diagonal times `k * (k - 1) / 2`.
Input 2 gives the first nonzero value. A matrix with one entry at the
largest finite value must survive power one and fail at power two.

Run `python3 tools/contracts.py stdlib.image_models --stage 2 --from-input 0 --cases 85`
to check [depthwise filters](../tests/contracts/stdlib/image_models.rv)
with 255-byte graph names. Each input varies how many characters fit in
the shared prefix. The test compares forward values with a grouped
convolution and checks individual image and filter derivatives. It also
rejects duplicate inputs and names one byte over the limit.

Run `python3 tools/contracts.py stdlib.recurrent stdlib.neural --stage 2 --from-input 0 --cases 128`
to compare whole sequences with split scans in both directions.
The [recurrent checks](../tests/contracts/stdlib/recurrent.rv) change the
first padded input and check that neither the output nor the carried
state changes. The dense classifier checks count correct predictions
and each entry in the confusion matrix independently.

Run `python3 tools/contracts.py stdlib.neural --cases 1024 --seed 827098`
for the [dense network tests](../tests/contracts/stdlib/neural.rv).
For a single hidden unit they calculate the input and parameter
derivatives directly. A separate check pairs shuffled rows with their
labels and compares each optimizer step with a complete epoch, including
a short final batch. The tests assemble model and optimizer records
from little-endian words. They check signed zero, invalid moments,
nonfinite values, counter exhaustion and the 8,192-byte packing boundary.

### Review model and statistics checks

The following run covers 275 public functions across seven modules. The
[graph checks](../tests/contracts/stdlib/autodiff.rv) repeat a seeded
dropout pass and compare the retained values and gradients with the
expected scale. A second test joins up to 256 copies of a single input
and checks that each copy contributes exactly once to its derivative.
The [network tests](../tests/contracts/stdlib/neural.rv) check that a
checkpoint taken before the first update restores the original model.

```sh
python3 tools/contracts.py stdlib.autodiff stdlib.autodiff_sparse stdlib.matrix stdlib.neural \
    stdlib.lora stdlib.quantized stdlib.recurrent stdlib.spatial stdlib.stats \
    stdlib.stats_columns stdlib.stats_inputs stdlib.stats_series \
    stdlib.tensor stdlib.tensor_quantized stdlib.tensor_views \
    stdlib.tensor_sparse stdlib.transformer stdlib.safetensors \
    --stage 2 --seed 1262137 --cases 256 --sdk-coverage --timeout 1200 \
    --report build/contracts/models.json
build/contracts/test-lab --verify-checks stdlib.autodiff stdlib.matrix \
    stdlib.neural stdlib.safetensors stdlib.stats stdlib.tensor \
    stdlib.transformer build/contracts/models.json
```

Run `python3 tools/contracts.py stdlib.matrix --stage 2 --cases 256 --seed 2029137`
to check the last element of each row and column, invalid dimensions,
permutation errors and singular systems. The [power test](../tests/contracts/stdlib/matrix.rv)
uses a matrix that swaps two coordinates. Its powers alternate exactly
between the identity and the swap, even at the largest exponent.

Run `python3 tools/contracts.py stdlib.tensor --cases 2048` for generated
tensor checks. The [tests](../tests/contracts/stdlib/tensor.rv) compare
batched products with individual dot products, check image borders and
pooling windows, and vary the number of attention heads. The attention
inputs produce weights proportional to small integers or their squares.
This lets the test calculate the expected result without using softmax.

The [SafeTensors checks](../tests/contracts/stdlib/safetensors.rv) verify
UTF-8 byte limits, tensor sizes, slice boundaries and rounding on either
side of a tie in both 16-bit floating-point formats.
Run `python3 tools/contracts.py stdlib.safetensors --stage 2 --cases 256 --seed 844991 --sdk-coverage --timeout 1200`
to check escaped names, metadata and tensor directories. The tests reject
duplicate decoded keys, bad surrogate pairs and incomplete byte ranges.
They compare little-endian samples across the 8,192-byte output buffer and
check both signs at the transition from zero to the smallest subnormal
and from the largest finite number to overflow.

Run `python3 tools/contracts.py stdlib.tensor_quantized --stage 2 --from-input 0 --cases 256`.
This checks every possible byte as a single eight-bit weight, a pair of
four-bit weights and a single four-bit weight with padding. For example,
`0x10` represents two valid four-bit codes but has a nonzero padding
nibble when the row ends after its first weight. The SafeTensors tests
also check which error is returned when a header describes missing data
on either side of the 256 MiB limit.

The model command includes the sparse autodiff suite for its tensor
and graph checks. The LoRA suite contributes to both `autodiff` and
`transformer` in the module report.

The [adapter tests](../tests/contracts/stdlib/lora.rv) compare gradients
for two uses of the same projection with central differences of a scalar
loop. They test ranks up to the smaller matrix dimension and one step
beyond it. Each training trial compares the logits from the merged
model with the adapter predictions. A full checkpoint must restore
the optimizer step while a weights file starts at step zero. The
archive trials check truncated files, extra bytes and model identifiers
at the 255-byte UTF-8 limit.

```sh
python3 tools/contracts.py stdlib.lora --stage 2 --cases 192 --seed 1463137
```

Run `python3 tools/contracts.py stdlib.paged_decoder --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
For a single token every attention head must return its value row.
The decoder tests vary the model seed and prompt, then check that
an invalid batch leaves the original scores available.

Run `python3 tools/contracts.py stdlib.vision stdlib.transformer --stage 2 --from-input 0 --cases 24`.
The [image tests](../tests/contracts/stdlib/vision.rv) check a two-pixel
ramp, a crop with discarded margins and the difference between
four- and eight-neighbor connectivity. They also report an error from
the final partial tile. The decoder trials fork a shared prompt, compare
each branch with fresh scores and check the first maximum at each
greedy step. A full cache must stay usable after a rejected append.

Run `python3 tools/contracts.py stdlib.transformer --stage 2 --cases 1024 --seed 908485`
for the [decoder properties](../tests/contracts/stdlib/transformer.rv).
They check generation length, stop tokens, per-class loss and optimizer
state. The archive checks compare every matrix shape and byte range
before loading the weights again. The size tests count parameters at
the exact limit and check that one more context position is rejected.
Run `python3 tools/contracts.py stdlib.tensor stdlib.transformer --stage 2 --cases 256 --seed 1073139 --sdk-coverage --timeout 1200`.
In `test_tensor_expansion_limits`, replay 0 for outputs over 16,777,216
elements and 2 for an embedding that would raise the rank from 32 to 33.
In `test_tensor_probability_limits`, replay 1 and 2 for consecutive
floating-point draws just below and exactly at a half.

The model tests rebuild valid SafeTensors containers with a single change.
Replay 6 in `test_transformer_quantized_bounds` for a missing code table.
Replay 11, 12 or 13 for a reserved code, a nonzero padding nibble or
a zero scale. These three pass directory inspection and fail when the
weights are decoded. The original model must still load.
The same `test_transformer_quantized_bounds` trials compare the restored
embedding with its saved codes and scales. After a refused generation,
the final context slot must still accept the top token from the dense
model and yield matching logits. An empty request must leave a full
cache unchanged.
Run `python3 tools/contracts.py stdlib.tensor stdlib.transformer --stage 2 --cases 256 --seed 1080129`.
In `test_transformer_selected_outputs`, each of two sequences starts
with an empty cache. Compare the selected positions in both rows with
independent prefix predictions. Empty, reversed, duplicate or out-of-range
positions must fail, as must labels missing a batch row. After invalid
sampling requests, the same input must still produce the original scores.

Run `python3 tools/contracts.py stdlib.autodiff stdlib.safetensors --cases 1024`.

In `test_spatial_pixels_and_averages`, each group of four channels
becomes a two-by-two image. The average of its pixels should give
one quarter of the output gradient back to each input. In
`test_spatial_padding_only` the filter sees only padding. Both the
output and the gradient must stay zero even at the largest strides.

Run `python3 tools/contracts.py stdlib.spatial --stage 2 --seed 821771 --cases 2048`
to check the [image operations](../tests/contracts/stdlib/spatial.rv)
and their gradients. A filter with a single 1 isolates one coefficient
in a grouped convolution. When the same scalar is both the input and
the filter, its gradient must include both contributions.
The pooling test counts the windows containing
each pixel, including border pixels that no window covers. The shuffle
test checks the address of every channel in a tile. It also passes
incomplete tiles and scale factors above the size limit.

The [tensor view checks](../tests/contracts/stdlib/tensor_views.rv) compare sliced, reversed and broadcast positions with original storage. They also scatter derivatives and try one byte less than the output needs. The [sparse checks](../tests/contracts/stdlib/tensor_sparse.rv) compare weights and feature gradients with two dense matrix products. A separate case stores a single edge in a matrix too large to materialize. Run `python3 tools/contracts.py stdlib.tensor_views stdlib.tensor_sparse --stage 2 --cases 512`.

The [quantization trials](../tests/contracts/stdlib/quantized.rv) read
four-bit and eight-bit weights from individual samples and reject
reserved codes, invalid padding and extra bytes. They check the shape
and size of archived projections, compare packed and dense output scores
and fill the token cache to its limit. The
[packed tensor tests](../tests/contracts/stdlib/tensor_quantized.rv)
check each byte of a row with 8,191, 8,192 or 8,193 bytes. A final
partial byte must have a zero high nibble. The tests also check that
binary32 scale conversion rejects overflow and underflow to zero. Two
small tensors can require more than 16,777,216 output elements. When
that happens, the projection must fail and leave the original weights
usable. Run
`python3 tools/contracts.py stdlib.quantized stdlib.tensor_quantized stdlib.transformer --stage 2 --seed 72334 --cases 256`.

The [physics checks](../tests/contracts/stdlib/physics.rv) compare elapsed
ticks with an integer clock, check adjacent floating-point values at input
limits and verify cast order when two objects are hit at the same time.
They fill a world to 4,096 bodies and 4,096 joints, remove entries and
refill both slots. Run `python3 tools/contracts.py stdlib.physics --cases 512`.
Each input also checks the contact point in a rotated block’s local
coordinates, the speed at a disc’s edge after an impulse, and the
effect of changing a sensor mask. Removing either of two resting
bodies must end their contact exactly once.
For a quick check, use `python3 tools/contracts.py stdlib.physics --stage 2 --cases 3 --seed 1080129`.
In `test_physics_tick_limits`, replay 0 checks 1,048,576 overlapping
horizontal ranges, 1 checks 8,192 simultaneous sensor contacts and 2
checks 32,768 ordered events in a single tick. Each trial also checks
one over its limit, then retries with a valid world. Longer runs vary
both directions of spin, the number of subdivisions and the joint
parameters. The impulse tests compare a single closing corner with
a separating or locked square.
In `test_physics_integrated_limits` gravity can put a body exactly at
the speed limit or one unit beyond it. If a position would leave the
world on the second half of a tick, reversing the velocity and retrying
that half must advance exactly one tick. Two discs with overlapping
bounds must produce no contact until their centers are ten units apart.

The face tests start a disc inside each side of a box and end a sweep
exactly on its boundary. A sweep that stops an eighth of a unit short
must miss. In `test_physics_corner_casts`, the disc touches a rounded
corner at the same point as a stationary tangent disc. For two boxes,
the reported point must be the midpoint of the shared edge, even when
only the ends touch. The rotated cases press one vertex into the floor
and check that swapping the boxes reverses the normal.

Run `python3 tools/contracts.py stdlib.layout stdlib.navigation --stage 2 --cases 256 --seed 1643137`
to test weighted paths, blocked corners and [layout](../tests/contracts/stdlib/layout.rv)
at the largest coordinate. The layout tests construct tracks that
fit exactly, remove one pixel and check which visible row owns each
pixel after a scroll.

Run `python3 tools/contracts.py stdlib.navigation --stage 2 --seed 1108117 --cases 512`.
Replay `0` in `test_navigation_bounds` for the last allowed cell and a
board one cell over the limit. A malformed route must also fail when
passed to waypoint smoothing. `test_navigation_sight_lines` places one
wall on a small board and checks every target. A ray that touches the
wall at a corner is blocked. A visible wall can be the target itself.

Run `python3 tools/contracts.py stdlib.text language.guards --stage 2 --cases 256 --seed 983645 --sdk-coverage --timeout 1200`.
Each generated string carries its own expected bytes, code points and
escaped spelling. Check the same cuts against the string, a nested
view and a builder. Compare borrowed reads with calls on a fresh
builder view. Replay `0` for the smallest repeat count whose
product with the three-byte character `雪` exceeds an unsigned integer.
The runner expects that operation to stop the child process.

The [runtime guard tests](../tests/contracts/language/guards.rv)
start child processes to try invalid reads and writes, malformed UTF-8
boundaries and arithmetic errors. Generated checks also vary which byte
of a multibyte character is cut, which nested row receives a write and
which operands overflow a generic eight-bit addition. Each check requires
the expected exit status and diagnostic. A crash, timeout or unexpected success fails the
case. Valid controls must continue normally.

Run `python3 tools/contracts.py language.guards --stage 2 --seed 2033137 --cases 256`
to check how byte operations reject a zero width. `chunks`,
`chunks_exact`, `windows` and `contains_window` must stop even for an
empty input. The search must also reject a zero width before comparing
it with a nonempty needle. Widths one through three are valid controls
on the same three-byte input.

Run `python3 tools/contracts.py language.guards --stage 2 --from-input 0 --cases 9`
for all nine arithmetic paths. The child prints a marker each time it
reads an operand. The parent checks the exact order, which reads were
skipped and whether the expression produced an answer. Replay `7` to
check that a multiplication overflow prevents the next division.

## Mutate byte inputs

```sh
python3 tools/contracts.py compiler.scanner language.mutations stdlib.bytes stdlib.encoding --stage 2 --seed 8734546178 --from-draw 4294966890 --cases 4096 --timeout 900
python3 tools/contracts.py stdlib.bytes --stage 2 --replay 18446744073709551615
```

Run `python3 tools/contracts.py stdlib.bytes stdlib.grid stdlib.iter stdlib.csv --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
The byte trials allow a missing end only for an exclusive range.
The iterator trials request a positive number of values from an empty
cycle. The grid trials report the first row with an extra cell. The
CSV tests vary the final index entry from one to seven bytes and
check that a single empty field survives both line endings.

Run `python3 tools/contracts.py stdlib.bytes stdlib.binary stdlib.ranges stdlib.iter stdlib.unicode stdlib.text_decimal --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
Try replay 0 to check that taking zero items leaves the source
iterator untouched. The [range tests](../tests/contracts/stdlib/ranges.rv)
place a span against the maximum endpoint. A request for the entire
span must fit and a request for one more item must fail.

Use `python3 tools/contracts.py stdlib.bytes --stage 2 --from-input 0 --cases 65`
to cover every input length from zero to 64 in the [iterator tests](../tests/contracts/stdlib/bytes.rv).
They traverse each window and chunk sequence twice. Other cases check
overlaps, empty separators and one-based line ranges, including a final
carriage return with and without a newline.

Use `fuzz_limit(limit,|value| check(value))` inside `trials` to
check a numeric boundary. For a limit of eight the callback receives
7, 8 and 9 in that order. At zero it receives only 0 and 1. At
`MAX_INT` it stops at the maximum. The helper passes numbers to
your callback, so you can check large lengths without allocating
buffers of those sizes. Return an error to stop at the first failure
and include both the limit and the candidate in the diagnostic.

Run `python3 tools/contracts.py language.mutations compiler.source_sites stdlib.adapters stdlib.binary stdlib.ranges --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
These tests check a newline in the compiler's source map, the last
byte of a UTF-8 scalar, the largest integer that fits each binary
field width and the space left after a range's starting offset.

Inside a `trials` callback, call `fuzz_bytes(original,n,|data| check(data))`.
The [RustV helper](../tests/contracts/support.rv) inserts a delimiter,
inserts malformed UTF-8 and appends arbitrary bytes. With a nonempty
fixture it also truncates, deletes or repeats a span, flips a bit and
inverts a span. Fixtures can contain up to 4,096 bytes. Each result
adds at most 16 bytes. Check the unmodified fixture separately.

A failure includes the edit and its byte offset in the original input.
Replay the reported trial value to repeat the same edits in the same
order. The report counts the trial once, even when it runs all eight
edits. The scanner checks source ranges and Unicode columns. The byte
and encoding tests check replacement characters and Base64 padding
against independent decoders. UTF-8 trials check the byte offset and
length of the first invalid sequence, distinguish a truncated suffix and
verify the exact replacement text. Replay input 0 of `stdlib.bytes` to
try every second byte after E0, ED, F0 and F4. The `stdlib.adapters`
test checks each read in a window ending at `MAX_INT` and confirms that
the next position stays within the window.

```sh
python3 tools/contracts.py stdlib.adapters stdlib.bytes stdlib.encoding stdlib.regex_budget --stage 2 --seed 1167137 --cases 512 --sdk-coverage --timeout 1200
```

## Check syntax trees

```sh
python3 tools/contracts.py stdlib.syntax stdlib.syntax_inputs --stage 2 --seed 413431 --cases 512
```

Replay `0` to exercise all nine languages. The [generated programs](../tests/contracts/stdlib/syntax_inputs.rv)
include a nest of calls next to an unrelated call. The test changes the
visible fields on a node and checks that it still reads the original
text and children, without crossing into its sibling. It also tries
every byte limit in a comment containing multibyte characters.

Run `python3 tools/contracts.py stdlib.syntax stdlib.syntax_inputs --stage 2 --cases 256 --seed 1186137 --sdk-coverage --timeout 1200`.
Replay `0` in `stdlib.syntax_inputs` to check that the two backslashes
in `r'\\'` form the body and that only the final quote belongs to
`string_end`. The Python cases also vary quote width, nested format
expressions, escaped braces, byte strings and line endings. They check
the following call and its line number after a damaged string.

Run `python3 tools/contracts.py stdlib.syntax_inputs --stage 2 --from-input 0 --cases 68`
to exercise each C++ raw delimiter length up to 16 characters. Longer
delimiters should produce an error node. Python trials check the line
numbers of continued assignments and the first call outside the block.

Run `python3 tools/contracts.py stdlib.syntax_inputs --stage 2 --cases 256 --seed 939369 --sdk-coverage`.
The Rust scanner must keep the dot in `1._next()` or `9.追加()`
with the method name. The same test checks ranges and decimal values,
including exponents and precision suffixes. The other cases truncate
a literal, cut strings inside a UTF-8 character and check the exact
line numbers of escapes. Remove one hash from a raw string and check
the first error span. Restore it to check the full literal, line range
and nested documentation comment.

Replay `254` for a Rust raw string with 255 hashes. An almost matching
delimiter inside the string must stay in the content. JavaScript trials
put a line break before `in` or `instanceof`, then an identifier starting
with `in`. They check both arms of a conditional after a Unicode line
separator. `test_script_comment_breaks` checks both HTML comment markers
and a line comment followed by a block comment. The scanner must keep a
binary operator with the previous expression and start a new statement
for a prefix increment. TypeScript trials distinguish an optional
parameter from a conditional with a decimal value. Other trials check
TSX indentation, template escapes, truncated substitutions and NUL bytes.

Other trials remove a span of source and insert a broken token, a NUL
or a line break. Every repaired child must fit its parent, and a text
query must return a complete UTF-8 prefix within the requested limit.

## Check Unicode normalization and text limits

```sh
python3 tools/contracts.py stdlib.unicode stdlib.text stdlib.text_decimal --stage 2 --seed 1344137 --cases 512 --sdk-coverage --timeout 1200
RUSTV_FROM_INPUT=0 RUSTV_CASES=11172 build/rustv2 test tests/contracts/support.rv tests/contracts/stdlib/unicode.rv --filter test_unicode_hangul_forms
```

The second command checks all 11,172 modern Hangul syllables.
[The normalization tests](../tests/contracts/stdlib/unicode.rv) also
put combining marks in descending order and check that marks of equal
class keep their order. A ligature can have the same compatibility
form as two letters and still be canonically distinct. The UTF-16
cases insert a broken pair after a prefix whose byte, code unit and
scalar lengths differ. The error position must count code units.

Run `python3 tools/contracts.py stdlib.text --stage 2 --from-input 0 --cases 35`
to check every base from 2 through 36. For each base, the parser must
accept the unsigned maximum and reject the next number. The same suite
checks truncation at every byte in a string of mixed-width characters,
retained views, case mappings that expand to several characters, and
splits with empty fields. It checks both direct loops and saved
iterators for code points, lines and words.

Run `python3 tools/contracts.py stdlib.host_values --stage 2 --cases 256 --sdk-coverage --timeout 1200`
to check [borrowed views and host values](../tests/contracts/stdlib/host_values.rv).
A prefix and a trailing marker surround a nine-byte view of three
characters. The test checks every byte, each valid scalar start, the
continuation bytes, the end, past the end, an empty view and the largest
input index. It also checks equality across backing stores, the display
of split pairs and assertion values, and the first observation in a
default statistics series.

Run `python3 tools/contracts.py stdlib.text --stage 2 --from-input 0 --cases 65`
to try all 65 control characters. The [text tests](../tests/contracts/stdlib/text.rv)
compare short and long search lists, including invalid scalar values.
They check repeated and overlapping delimiters, marker truncation,
mixed indentation and escaping an existing HTML entity. Replay input
`1` to check a 4,096-digit field and rejection of one extra digit of
padding.

In `test_text_case_mapping`, the lowercase form of Greek capital sigma
depends on nearby letters. The tests insert combining marks, apostrophes,
soft hyphens and joiners on both sides. A NUL ends the word. Lowercasing
one character at a time always gives ordinary sigma. Replay input `0`
for 257 ignored characters on each side. Other checks split acronyms
next to digits and dotted capital I, which becomes two characters.

## Check display columns

```sh
python3 tools/contracts.py stdlib.terminal stdlib.unicode stdlib.csv --stage 2 --cases 128 --seed 909131 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.unicode --stage 2 --replay 0
```

The [terminal tests](../tests/contracts/stdlib/terminal.rv) check the color
code for every name and bright variant. They reject control characters
and trailing bytes. The runner sets a CI service variable to `0`
and checks that both output streams support basic colors. Run
`python3 tests/stages/terminal_detection.py` to check the 35 service
variables individually. It checks empty and zero values, similar names,
explicit overrides and terminal attachment.

The [Unicode tests](../tests/contracts/stdlib/unicode.rv)
assemble lines from cells with known widths. They check the exact prefix,
remainder, shortened marker and wrapped lines, including a view inside a
larger string. Replay zero to test the 16 MiB padding limit.

[CSV](../tests/contracts/stdlib/csv.rv) counts printable scalars at tab
stops. Joined emoji can therefore take more columns in a CSV field than
in `unicode.width`. One malformed byte switches that field to its byte
length. Adjacent fields still use their own width rules.

## Check identifier encodings

Run `python3 tools/contracts.py stdlib.ids stdlib.uuid stdlib.random stdlib.hash --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
Each draw shortens an ObjectID, extends a ULID and changes one
character in a CUID. The tests also check that a generated sequence
increases, that namespace names and numeric UUIDs agree and that
streamed and mapped files produce identical digest bytes.

Run `python3 tools/contracts.py stdlib.ids stdlib.ids_sequence --stage 2 --from-input 0 --cases 275`.
The [identifier tests](../tests/contracts/stdlib/ids.rv) set one bit at
a time and check the byte, printed digit and timestamp. They also check
the order of length and character errors, including multibyte text.

The [sequence tests](../tests/contracts/stdlib/ids_sequence.rv) hold
the clock still or move it backwards. A ULID must stop when all ten
suffix bytes are full. An ObjectId wraps its three-byte counter without
changing the five process bytes. The NanoID tests feed descending bytes
through all alphabet widths from 2 to 128, check the 65,536-character
limit and interrupt a refill after a single usable symbol.

## Check JSON numbers and record boundaries

```sh
python3 tools/contracts.py stdlib.structured_text --stage 2 --replay 17212244852232635858 --sdk-coverage
python3 tools/contracts.py stdlib.json_roundtrip stdlib.structured_text --stage 2 --seed 72334 --cases 1024 --sdk-coverage --timeout 1200
```

The replay duplicates digits inside a JSON ID. The resulting integer
exceeds 64 bits. The [record tests](../tests/contracts/stdlib/structured_text.rv)
require the reader to recover the same value after encoding it. They
also split the edited bytes into chunks and check the offset, the
remaining bytes and the result of reading a complete document. Other
edits change a result tag, a CSV field, a quote or a record terminator.

The [direct record tests](../tests/contracts/stdlib/json_direct.rv)
run the RustV binding even when the installed SDK uses Serde. They read
one record from text, a value tree and pages of 1 to 17 bytes. They check
missing, duplicate and unknown fields, unsigned integer overflow and
trailing input. Each write must preserve the exact prefix that fits,
even if it ends inside a UTF-8 character. Bytes on either side of the
destination and any unused space must remain unchanged.

```sh
python3 tools/contracts.py stdlib.json_direct --stage 2 --cases 256 --sdk-coverage --timeout 1200
```

The [Serde tests](../tests/contracts/stdlib/json_serde.rv) use the matching
pair of libraries from a Serde host SDK. With the default SDK, Test Lab
builds only those optional targets and their dependencies offline under
`build/contracts/records`. The installed SDK stays unchanged.
The tests compare records decoded
from bytes, a tree and the packed representation. They also check
typed map keys, missing variant payloads and signed and unsigned 128-bit
integers at their exact decimal limits. A large integer goes straight
to a typed reader so no floating-point conversion can round it first.

```sh
python3 tools/contracts.py stdlib.json_direct stdlib.json_serde --stage 2 --cases 256 --sdk-coverage --timeout 1200
```

Run `python3 tools/contracts.py stdlib.state_files stdlib.json_serde --stage 2 --from-input 0 --cases 23`
to read the same record across page widths of 1 through 23 bytes. Each
read must handle an omitted optional field, reject a missing final brace
and stop a second value from entering the record. The [field tests](../tests/contracts/stdlib/state_files.rv)
check where an ignored field ends and whether the decoder reaches the
next field. A malformed array still has to fail even when the record
doesn't use it.

Run `python3 tools/contracts.py stdlib.json stdlib.json_roundtrip --stage 2 --cases 256 --seed 1643137`
to check error columns after numbers of varying widths, a trailing
comma in a tuple, and escaped strings around 8 KiB. For a decimal
exactly halfway between two binary64 values, the test appends up to
1,024 zeros and then a single `1`. Only the final digit should move
the value past the midpoint.

The [number tests](../tests/contracts/stdlib/json_roundtrip.rv) check
the bits of halfway values, subnormals and negative zero, and reject
overflow. A direct `f32` read rounds the input digits once. A real
already in a `json.Value` rounds from the stored `f64`. We test both
paths because they can give different answers. The same [short
program](../tests/programs/formats/json_numbers.rv) runs on the native compiler, compiled
WebAssembly and playground targets in `tests/sdk/language_programs.py`.

`test_json_integer_widths` checks integer inputs near a binary32 rounding
midpoint, including the adjacent integers on each side. It predicts the
result bits with integer arithmetic, then compares the text, byte, tree,
pointer and stream readers. The stream must leave the next token intact.

## Check Parquet pages

Run `python3 tools/contracts.py stdlib.parquet stdlib.parquet_pages --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
Replay 0, 1 and 2 in `stdlib.parquet` to check when a second row
group becomes necessary. Each case reads the final rows, attempts
a write with a Boolean in an integer column and reads the last good
row again. Other cases compare null lists, empty lists and lists
containing nulls at packed Boolean byte boundaries.

Run the reader against files built independently of the writer.

```sh
python3 tools/contracts.py stdlib.parquet stdlib.parquet_pages --stage 2 --seed 759415 --cases 256
```

Run `python3 tools/contracts.py stdlib.parquet stdlib.parquet_storage --stage 2 --seed 1293137 --cases 128 --sdk-coverage --timeout 1200`
to exercise deeply nested files. The [row tests](../tests/contracts/stdlib/parquet.rv)
write and read 127 JSON containers including the outer row. A duplicate
field or an extra level must leave the previous file unchanged. Lists can
use two physical levels, so the [schema tests](../tests/contracts/stdlib/parquet_storage.rv)
also check the reader's separate limit of 256 nodes below the root.
They check paths, leaf positions and the error at level 257.

The [page tests](../tests/contracts/stdlib/parquet_pages.rv) build
one-column files in memory. They compare finite float values bit for
bit, including negative zero and subnormals. Infinities and NaNs must
read back as JSON null. Other columns exercise unsigned integers,
fixed binary data, decimal scale and intervals where days and time
have different signs. The tests also decode half floats, decimal values
up to 32 bytes wide and dictionary indices. They compare delta-encoded
lengths with the actual byte strings, reject a truncated suffix and check
that a V2 page's row and null counts agree with the decoded values.

Check how inspection and projected reads handle column metadata with
`python3 tools/contracts.py stdlib.parquet_pages --stage 2 --from-input 0 --cases 168 --timeout 2400`.
The location test moves a single unsigned 64-bit value across offsets
63 and 64, where the compact encoding grows by a byte. Its page ends
exactly at the footer. The test changes only the metadata and checks
that both operations report the expected error for each of 24 cases,
including a wrong column path, a negative length and a data page
starting just outside the declared chunk.

The footer trials check both file versions with UTF-8, absent and binary
property values. Replay `23` in `test_parquet_footer_fields` for two
columns that each fit the available space but exceed it together. In
`test_parquet_schema_fields`, inputs `11` and `15` encode the same width
of 2,147,483,648 in different integer types. Both inspection and projected
reads must identify where the width was rejected.

The page checks also compare a single projected row with the same row
from the complete page. They cover split byte streams, plain and delta
lengths, UTF-8 dictionaries and signed decimal values. A Boolean page
with three values must ignore its padding bits and reject an incorrect
run length. Replay `0` in `test_parquet_dictionary_window` to read the
last row from a long run. Expanding all 65,537 copies of its 4 KiB value
would exceed the 256 MiB limit and must fail.

Run `python3 tools/contracts.py stdlib.parquet_pages --stage 2 --seed 1090457 --cases 96 --sdk-coverage --timeout 1200`.
Replay `0` in `test_parquet_julian_columns` for the last nanosecond
before the Unix epoch and `1` for midnight. Clock tests reject a negative
value or a full day. Calendar tests check both endpoints and the first
day beyond each one. Decimal tests vary the sign and width from 1 to 32
bytes, then try 0 and 33 bytes. The Arrow metadata tests keep the same
physical data and check how its interpretation changes with the schema.

Replay `0` to truncate the file, request a page at the largest offset
and try invalid writes over an existing file. Both the original bytes
and the saved row must survive. The generated inputs also cover duplicate
and missing columns, zero page sizes and impossible footer lengths.
Duplicate names must fail whether the field permits nulls or requires a value.

Run `python3 tools/contracts.py stdlib.parquet_nested --stage 2 --seed 559061 --cases 256`
to check [nested row windows](../tests/contracts/stdlib/parquet_nested.rv).
The tests distinguish null lists, empty lists and null elements, then
compare a selection of rows and columns with the expected JSON. A small
file made with PyArrow exercises maps, nanosecond durations, two time
zones and delta-encoded integers. Running the tests needs no PyArrow
installation.

Run `python3 tools/contracts.py stdlib.parquet_metadata --stage 2 --cases 1024 --seed 719283`
to check [compact Thrift and Arrow metadata](../tests/contracts/stdlib/parquet_metadata.rv)
in memory. The tests read signed and unsigned limits, shrink the node
budget by one and compare 32 levels of nesting with 33. They mutate the
record bytes and reparse each accepted record without its suffix.
Arrow tests cover offset direction, dictionary widths and time units.
Replay `0` and `1` for lists of 14 and 15 items, where the count
moves from the header into a separate integer.

Use `--from-input 0 --cases 32` to cross eight decimal precisions with
four requested widths. Both the logical annotation and the older
converted type must yield the expected width, digits and scale. The
[metadata tests](../tests/contracts/stdlib/parquet_metadata.rv) also
check date, interval and timestamp units. A missing required field,
truncated Arrow descriptor or invalid dictionary width must return an
error. Replay `7` to check all eight offsets of a field vector whose
last target ends exactly at the input limit.

Run `python3 tools/contracts.py stdlib.parquet_storage --stage 2 --seed 529416 --cases 4096`
for the [shard checks](../tests/contracts/stdlib/parquet_storage.rv).
They rebuild the writer’s fields from compact metadata and Arrow hints,
compare every leaf path and reject incomplete schemas. A separate test
changes one typed value in a nested row. Replay `9223372036854775808`
to compare the smallest signed 64-bit integer with its neighbor.

Use `--from-input 0 --cases 150` with `stdlib.parquet_storage` to check
list and map schemas. The same repeated Boolean can represent a legacy
list or an element in an explicit list. The tests preserve the extra
record layer for `array` and `v_tuple` under a parent named `v`. They
check dictionary key widths, fixed-size list lengths, map key and value
paths, and whether the map declares its keys sorted. The error cases
change individual fields and links and check the resulting diagnostics.

Run `python3 tools/contracts.py stdlib.parquet_records --stage 2 --cases 128 --seed 24255`
to [copy records](../tests/contracts/stdlib/parquet_records.rv) from one
file into two row groups. The [storage fixture](../tests/contracts/parquet_fixture.rv)
checks field identity, repeated and missing text columns, the application
property and both records after reopening. It rejects partial rows and
foreign schemas before checking totals. A nonempty destination must keep
its original contents. Replay `9223372036854775808` to copy a signed
minimum alongside a null text field. Run `make check-parquet-host` for
the separate [interrupted stream test](../tests/contracts/parquet_partial.rv).

Run `python3 tools/contracts.py stdlib.parquet_levels --stage 2 --cases 2048 --seed 69038`
to check [packed levels and page sizes](../tests/contracts/stdlib/parquet_levels.rv).
The tests read one bit at a time to check both packing orders. They mix
repeated and packed levels, vary the last group’s padding and cross
32-value and 128-value delta boundaries. Replay `0` for an index page
at the size limit, another one byte over and a level offset past the
end of a required column.

## Check form validation

Run all five suites together to verify the named checks for the forms module.

```sh
python3 tools/contracts.py stdlib.forms stdlib.forms_design stdlib.forms_pages stdlib.forms_draft stdlib.forms_review --stage 2 --from-input 0 --cases 112 --sdk-coverage --timeout 1200 --report build/contracts/forms.json
build/contracts/test-lab --verify-checks stdlib.forms build/contracts/forms.json
```

The sweep tests six controls at their limits, disables one at a time
and checks the exact submitted pairs. It also splits a design at every
field, checks retained values when navigating back and rejects incomplete
merge decisions. Replay input 0 for the 257th edit in a 256-step history
and the first rule and message beyond their 4,096-rule and 4,096-byte limits.

Run `python3 tools/contracts.py stdlib.forms --stage 2 --cases 512 --seed 913658 --sdk-coverage`.
Use `--replay 0` for the 4,096-field and 4,096-choice limits. The same
input checks a 262,144-character string of multibyte text, then adds
one character. Field names have a separate 128-byte limit.

Run `python3 tools/contracts.py stdlib.forms_draft stdlib.forms_design stdlib.forms_pages stdlib.forms_review --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
The form tests encode and restore a design of exactly 1 MiB and
check both reading and writing one byte more. The draft trials use
scopes of 256 and 257 bytes. They also replay a choice against a
record changed by a second editor and expect a new review.

Run `python3 tools/contracts.py stdlib.forms_draft stdlib.forms_pages stdlib.forms_review --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
The [recovery tests](../tests/contracts/stdlib/forms_draft.rv) edit a
title or note locally, then change the saved account. Restoring the draft
must keep that new account. If both sides changed the same count, compare
the conflicts before and after saving the draft and check the final list
of changed fields.

The draft tests keep invalid values editable. A malformed date, number,
toggle or choice must produce a field issue, block submission through
`forms.pairs` and prevent a commit. Disabled fields must stay out of the
submitted pairs. Changing only how line breaks are encoded in a memo
must preserve any application error.

Run `python3 tools/contracts.py stdlib.forms_pages --stage 2 --cases 512 --seed 1520137`
to follow a two-page form through validation, Back, correction and
submission. Each input moves the desktop panel and checks the hit
areas. A failed cross-field rule must return to the page containing
the invalid field. HTML rendering rejects a changed field definition
even when all field names still match.

Run `python3 tools/contracts.py stdlib.forms_draft --stage 2 --cases 512`
to compare the undo window with independent snapshots at every step.
Replays retain invalid values and the redo cursor. Changing a disputed
field after review must invalidate the old answer. Truncated drafts,
oversized rows, changed control kinds and duplicate answers are errors.

## Check pending edits and typed requests

```sh
python3 tools/contracts.py stdlib.forms_review stdlib.ui_input stdlib.datagrid_edits --stage 2 --cases 512
python3 tools/contracts.py stdlib.webapp_service stdlib.http_service --stage 2 --cases 512
```

Run `python3 tools/contracts.py stdlib.ui_input --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
The [panel trials](../tests/contracts/stdlib/ui_input.rv) type a
multibyte character, check disabled actions in the accessibility
tree and move a form through a resize with a pending edit. Replay
`18446744073709551615` to request the largest scroll offset on
both axes. Each offset must stop at the pane's own limit.

Run `python3 tools/contracts.py stdlib.datagrid_edits stdlib.ui_view --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
The [edit tests](../tests/contracts/stdlib/datagrid_edits.rv) resume a
draft under both sort directions. Replay the largest input to move the
window past its final valid start. It must show the final four rows
and keep the selection. The panel tests disable a captured button at
different scroll positions and check that its neighbor gets no click.

Run the linked UI, form and HTTP cases together to check the complete
flow, from an edit to a typed request and a response over loopback.

```sh
python3 tools/contracts.py stdlib.datagrid stdlib.datagrid_edits stdlib.forms stdlib.forms_review stdlib.html stdlib.ui stdlib.ui_canvas stdlib.ui_input stdlib.ui_view stdlib.webapp stdlib.webapp_service stdlib.http stdlib.http_service stdlib.http_content stdlib.http_fetch stdlib.http_store stdlib.http_stream stdlib.http_tus --stage 2 --cases 256 --seed 1243137 --sdk-coverage --timeout 1200 --report build/contracts/web-run.json
for module in datagrid forms html ui webapp http http_stream; do
    build/contracts/test-lab --verify-checks "stdlib.$module" build/contracts/web-run.json || exit 1
done
```

In Test Lab, open `test_grid_drafts` to see how a second editor can
reuse a revision number without gaining control of the first draft.
The key, value and validation message limits count UTF-8 bytes.
`test_webapp_client_boundaries` fills an 80-byte body with a field name,
six percent-encoded four-byte characters and three ASCII letters. One
more letter still fits the field but exceeds the request budget.
Both the client and the receiving service must reject it.

The [review tests](../tests/contracts/stdlib/forms_review.rv) change a
value twice, then submit the old approval after the new decision.
[Grid checks](../tests/contracts/stdlib/datagrid_edits.rv) deliver
validation after a sort and consume a revision twice. Only one write can
emerge. Batch tests also change a value after review, supply duplicate
or missing cells and try undo after a later edit. A successful undo
must restore every value even when the caller reorders the rows.

Comparison tests mix competing, matching and independent changes and
require a decision for each conflict. An undo must restore exactly the
values displaced by the local edits. `make check-lantern` also runs
[Signal Desk](../tests/programs/lantern/signal_desk_save.rv) against a
temporary save directory. It writes a second version between reading and
saving, then verifies that the stale write preserves both the newer file
and the pending edits.

[Panel checks](../tests/contracts/stdlib/ui_input.rv) vary both
ends of the selection around multibyte text and check focus changes
against the visible errors.

Replay 0 through 7 in `test_ui_control_edges` to place two adjacent
buttons over a field near each end of the coordinate range. The shared
edge belongs to the right button. Disabling a button must leave its
rectangle inactive even when a field is underneath.

Run `python3 tools/contracts.py stdlib.webapp stdlib.webapp_service --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
The service trials mix one-byte and four-byte characters in a
512-byte response description. Adding one byte must fail. The
request and reply tests also send the same incomplete JSON object
to both readers. Neither may accept the fields it has read so far.

Run `python3 tools/contracts.py stdlib.webapp_service stdlib.http_service --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
Each generated POST goes to a fresh loopback listener. A single replay
also tries an oversized list, duplicate keys and a negative code. The
server must reject each bad order and accept the next valid order.

The [service trials](../tests/contracts/stdlib/webapp_service.rv)
compare generated titles and versions with the OpenAPI output. They
check content encoding at 8,192 and 8,193 bytes and count each enclosing
object and array against the document budget. In
[`test_http_service_documents`](../tests/contracts/stdlib/http_service.rv),
replay `0` and `1` to send the original and replacement JSON bodies
over loopback. The reply must reflect the selected body.

In `test_webapp_service_binding`, a number sign in a query value must
travel as `%23`. The receiver rejects a raw fragment delimiter. Replay
`0` to check an 8,192-byte query and one extra byte after encoding.
The declaration tests also check method and form compatibility, matching
capture names and the 512-byte title and 128-byte version limits.

The [request generator](../tests/contracts/stdlib/webapp_service.rv)
checks that every constructed request binds to the same typed values.
The [listener tests](../tests/contracts/stdlib/http_service.rv) send
valid requests, ambiguous content fields, duplicate parameters and
invalid UTF-8 through a real loopback connection. Origin rejection is
checked during call construction, before any network I/O.

Run `python3 tools/contracts.py stdlib.http_fetch stdlib.http_service --stage 2`
to check connection reuse and routing on loopback. One peer accepts two
requests on a single connection. The client has exactly enough room for
each reply, including an empty body or multibyte text. The peer checks
its own 8,192-byte request header limit and stops on early EOF. Service
tests check the response body and `Allow` header for a missing route,
a method mismatch and an `OPTIONS` request.

## Check web request limits

```sh
python3 tools/contracts.py stdlib.webapp --stage 2 --seed 318447 --cases 256 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.webapp --replay 0
```

The generated cases build a link at the 8,192-byte path limit, try an
extra byte and confirm a reserved path cannot be used for a wildcard
route. They also compare suffix ranges and exclusive ends at maximum
length. For form submissions they check a Unicode value at its scalar
limit, an extra character and an extra copy of the same field.

The [request tests](../tests/contracts/stdlib/webapp.rv) compare route
selection across method, path and registration order. They check the
encoded length of a path before decoding, preserve repeated query fields
and distinguish missing values from empty ones. Replay `0` to exercise
the largest route and query tables and the 8,192-byte header boundary.

For header parsing, the trials generate matching offers with different
weights and quoted separators. They insert control characters and
Unicode whitespace at token boundaries. A malformed tag must never
match. A malformed byte range requests the whole representation.

Run `python3 tools/contracts.py stdlib.webapp stdlib.http_cache --stage 2 --cases 128 --sdk-coverage --timeout 3600`
to check the [precompressed schedule](api/http.md#serve-precompressed-content).
The [header tests](../tests/contracts/stdlib/webapp.rv) compare integer
weights against the chooser, including aliases, wildcards and rejected
offers. The [server tests](../tests/contracts/stdlib/http_cache.rv) collect
plain and gzip bytes over two connections and issue a third request with
a generated condition. They compare strong tags, ranges, lengths, error
responses and `Vary`, including repeated header lines. Use `--from-input 0
--cases 18` to replay every request shape in order.

Run `python3 tools/contracts.py stdlib.http stdlib.http_cursor stdlib.http_request stdlib.http_serve --stage 2 --cases 128 --seed 948181 --sdk-coverage --timeout 1200`
to test a three-connection server. The first request fills the byte
limit exactly and must return its original bytes and the captured label,
even after reassignment outside the handler. The next exceeds the
limit by one byte and must get an empty 413 response. The final handler
returns a private error. The client must receive an empty 500 response
and the server must finish without cancellation.
The `language.diagnostics` suite also checks inline and stored handlers,
borrowed callbacks, invalid capture writes, arity and result types.
The direct tests vary how many bytes a reader returns at once and
check which error survives when a worker fails during shutdown.
Run `python3 tools/contracts.py stdlib.http_cursor stdlib.http_serve --stage 2 --seed 948181 --cases 512 --sdk-coverage`.
Check the order of wake and discard callbacks on close and which
diagnostic wins when both the address and size limit are invalid.

Run `python3 tools/contracts.py stdlib.http --stage 0 --seed 897482 --cases 256 --sdk-coverage --timeout 1200`.
The loopback tests compare the exact bytes and headers of a partial
response, including cases where a conditional request takes precedence
over a range. They also check that a client with one connection slot can
open a new event stream after a decoder error.

The first input on a shared server starts the worker and makes a small
GET to check its status and body before sending the generated request.
An unsuccessful startup fails the test. Test Lab counts that input once,
including the worker startup in the list of calls it reached.

Use `--replay 0` for a seven-byte read in `test_stream_history_fanout`.
One reader waits while another requests events with an expired cursor.
The test checks the order, contents and final cursor at both readers.

Use `--replay 0` for a form body of exactly one MiB, `--replay 1` for
one byte over the form limit and `--replay 2` for one byte over the
listener limit. The last case sends only the headers and expects HTTP
413 before the body. Stream and upload tests distinguish clients that
leave a connection idle from those that end a request early.

## Check resumable uploads

```sh
python3 tools/contracts.py stdlib.http_tus stdlib.http_store stdlib.http --stage 2 --cases 64 --seed 740091 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.http_tus --stage 2 --replay 18446744073709551615
```

The [protocol checks](../tests/contracts/stdlib/http_tus.rv) round-trip
sizes and offsets through HTTP headers. They check the maximum integer,
a decimal one higher, repeated length fields and the exact upload limit
without allocating a body of that size.

The [storage checks](../tests/contracts/stdlib/http_store.rv) use a fresh
temporary directory for each input. An incomplete first write must leave
the offset and a deferred length untouched. A stale retry and a one-byte
overrun must leave the last successful receipt valid. The test downloads
the complete bytes, reads a range across two parts and requests a range
beginning just past the final byte.

Run `python3 tools/contracts.py stdlib.http_content stdlib.http_tus stdlib.http_store --stage 2 --from-input 0 --cases 24`.
Even and odd inputs swap which of two upload clients finishes first.
Both start at offset zero. After the winner commits, the other client
and a stale retry must receive 409. The downloaded file must contain
exactly the winner’s bytes.

The [download cases](../tests/contracts/stdlib/http_content.rv) check
HEAD and conditional requests, partial reads, and a file replaced with
one of the same size. An old reader must stop and a fresh reader must
return the requested range from the new file.

On a loopback listener, the [upload tests](../tests/contracts/stdlib/http.rv)
check whether the body, refusal and completion callbacks ran. A declared
length over the limit must stop before the handler. Valid worker and
timeout limits with a cancelled token must return zero counts, even on
an unlimited listener. Invalid limits still return an error.

## Check database result limits

Run `python3 tools/contracts.py stdlib.postgres stdlib.mssql stdlib.websocket stdlib.lfs --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
In `test_postgres_session`, replay input 0 to compare a complete result
containing 7 with a shortened reply. In `test_mssql_api`, a 257-byte
key and an array in place of an object must fail validation before a
request is sent. The WebSocket and LFS tests use local fixtures.

Run the database tests with local fixtures. They need no database server
or credentials.

```sh
python3 tools/contracts.py stdlib.db stdlib.db_schema stdlib.db_budget stdlib.postgres stdlib.mysql stdlib.mssql --stage 2 --seed 1168137 --cases 256 --sdk-coverage --timeout 1200
```

The [schema contracts](../tests/contracts/stdlib/db_schema.rv) check dialect-specific SQL, foreign key dependencies, index limits and inverses across files. Run `make check-database-migrations` to exercise the installed command in a temporary project. It uses SQLite and needs no credentials.

The [PostgreSQL](../tests/contracts/stdlib/postgres.rv) and
[MySQL](../tests/contracts/stdlib/mysql.rv) peers reject a TLS upgrade
and check which bytes the client sent before disconnecting. The MySQL
transaction test checks fixed boundaries and bound application statements.
It rejects status flags that would allow a batch to start outside a
transaction, continue after an implicit commit or report success while
the transaction is still open. The three server drivers also check
affected-row guards before issuing a commit.
The [mutual TLS checks](../tests/contracts/stdlib/https.rv) create
temporary client identities. They exercise missing, untrusted and
server-only certificates, server certificate replacement, handshake
deadlines and database endpoint mismatches. An accepted client must read
exactly `ready` followed by EOF. The test keeps that connection open until
the server task finishes. For a live login, bound query
and transaction use the [database fixtures](../tests/stages/database/README.md#verify-client-certificates).

```sh
python3 tools/contracts.py stdlib.https stdlib.mysql stdlib.postgres --stage 2 --cases 64 --sdk-coverage --timeout 2400
```

The [TCP checks](../tests/contracts/stdlib/net.rv) verify that old handles
stay closed after a failed upgrade. They also pause a read partway through
a length field or the payload. The peer must still receive a reply. A retry
using the other read mode must recover the original bytes and leave the next
frame intact, even after a receive limit one byte too small.

Run `python3 tools/contracts.py stdlib.net stdlib.https --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
Input 0 exercises a complete WebSocket upgrade, a text message and
a close frame on loopback. A timed UDP read and an immediate poll
must both return no data before an empty datagram arrives. In
`test_https_mutual`, compare inputs 0, 2 and 4 for an absent, stale
and matching client identity after replacement.

Run `python3 tools/contracts.py stdlib.net --stage 2 --cases 256 --seed 1643137 --timeout 1200`
to repeat the loopback exchanges. The port reuse check closes aliases,
binds the original address again and verifies that the old handles remain
closed. Idle listeners and UDP sockets must release their ports immediately.
After canceling a pending accept, the poll thread has up to 1,023 ms of
scheduled retry delays to release its last reference.

Run `python3 tools/contracts.py stdlib.socket_io stdlib.socket_retry stdlib.socket_ready --stage 2 --from-input 0 --cases 289 --sdk-coverage`
to cover all pairs of buffer lengths from zero through 16 bytes. The
[in-memory writer](../tests/contracts/socket_fixture.rv) returns a pending
poll, a short write and a broken pipe. Its scalar counterpart must stop
at the first nonempty slice, flush before shutdown and reject another
write. The reader fills every byte it borrows. The test checks that
cancellation, an error and end of stream preserve the existing prefix.
A successful read may add only the number of bytes it reports.

The [retry tests](../tests/contracts/stdlib/socket_retry.rv) exercise the
portable path even on systems that support socket readiness. The first
128 inputs cover both transfer directions, success and refusal, an
optional wait, and zero to three interruptions on either side of the
wait. Both tests use in-memory transports.

The [readiness test](../tests/contracts/stdlib/socket_ready.rv) supplies a
scripted Windows polling interface to the RustV queue. It checks a failed
startup, a successful retry and reuse of the same queue after interrupted
polls. A separate loopback exchange uses the installed TCP transport. It
sends two buffers with empty slices between them, shuts down the write
side twice and requires the peer to receive exactly the concatenated
bytes. Another write must report a broken pipe. Before the transfer,
dropping a polled fallback wait and completing a second wait must each
release their reference to the socket.

Run `python3 tools/contracts.py stdlib.pipe_jobs --stage 2 --cases 256 --seed 1643137`
to exercise the RustV pipe queue on any host. The [pipe trials](../tests/contracts/stdlib/pipe_jobs.rv)
compare the exact bytes submitted for writes up to 16,385 bytes. They
check the 8,192-byte cap, shorter completions, connection failures
and repeated close. A pending read keeps its buffer when a wait is
cancelled. Only the newest waiter should wake. Both the Windows poller
and the pipe completion interface use in-process simulations.

Run `python3 tools/contracts.py stdlib.pipe_queue --stage 2 --from-input 0 --cases 100`
to exercise the [Windows completion queue](../tests/contracts/stdlib/pipe_queue.rv)
itself with scripted platform calls. The test pairs ten read sizes with
ten write sizes, from zero through 65,537 bytes. Each trial delivers the
write completion, a cancellation and the read completion in that order.
It checks both buffers, the transferred counts, which ticket receives
each result and whether references are released after completion.
These checks can run on any host. They do not test the Windows kernel.

Run `python3 tools/contracts.py stdlib.local_frames --stage 2 --from-input 0 --cases 162`
to check the [local connection tests](../tests/contracts/stdlib/local_frames.rv).
They send a line in short writes and compare each byte, including the
newline. When the limit is one byte too small for a CRLF line, a
retry with the exact allowance must still read the line. Invalid UTF-8
must leave the next line intact. The test also checks a pending accept,
transfer errors and an input relay that uses a generated byte stream.
It leaves your terminal input untouched.

[Local TLS trials](../tests/contracts/stdlib/net_tls.rv) require the OpenSSL
command to create a one-day test certificate. The runner starts a
[RustV server](../tests/contracts/tls_peer.rv) on IPv4 loopback, gives the
client a disposable trust anchor and removes the files after the batch.
It leaves the machine's trust settings alone. Tests exchange up to 64 KiB
over direct TLS 1.3 and the TDS 7.4 handshake with TLS 1.2, reject a wrong
name or unknown issuer, and read the final frame after closing the writer.
The two native RustV socket adapters have per-trial function probes. Their
lowering supplies no line or branch counters, so those totals exclude them.

```sh
python3 tools/contracts.py stdlib.net stdlib.net_lifetime stdlib.tls_io stdlib.net_tls stdlib.net_tds stdlib.tds_session stdlib.db stdlib.mysql stdlib.postgres stdlib.mssql --stage 2 --sdk-coverage --timeout 2400
```

Run the [optional database checks](../tests/stages/database/) separately
for real server handshakes and SQL execution.

The [SQLite trials](../tests/contracts/stdlib/sqlite.rv) check 192
combinations of action, access mode, trigger origin and database origin.
The first four edge inputs cover both flags for each of 12 actions in
snapshot, schema, upgrade and write mode. A separate test passes numeric
action codes 0 through 33 into the classifier.
They compare signed integers and finite floating-point bindings by bit
pattern and check the budget for a comma between two rows. These tests
run against the shared RustV policy code without opening a database.

```sh
python3 tools/contracts.py stdlib.sqlite --stage 2 --seed 1325137 --cases 768 --sdk-coverage --timeout 1200
```

The [configuration tests](../tests/contracts/stdlib/db.rv) check port,
timeout, parameter and UTF-8 name limits. They quote 63-byte identifiers
with each dialect and reject a 64th byte. To review the configuration functions
alongside the [dotenv](../tests/contracts/stdlib/dotenv.rv) and
[vault](../tests/contracts/stdlib/vault.rv) checks, run

```sh
python3 tools/contracts.py stdlib.db stdlib.vault stdlib.dotenv --stage 2 \
    --cases 128 --seed 1285137 --sdk-coverage --timeout 2400 \
    --report build/contracts/configuration.json
build/contracts/test-lab --verify-checks stdlib.db stdlib.vault stdlib.dotenv \
    build/contracts/configuration.json
```

The runner uses synthetic values and temporary storage. A 128-byte
dotenv key must work in memory and from a file. An extra byte must
fail in both. The vault test uses a 1,024-byte name and checks the
stored file byte for byte after a rejected edit.

The [budget tests](../tests/contracts/stdlib/db_budget.rv) charge column
names once and count the marker and UTF-8 bytes for each cell. They
check an exact fit, one byte short and a second result using the
remaining budget.

Run `python3 tools/contracts.py stdlib.postgres_bytes --cases 128` to
check the driver's fixed-width operation in isolation. The test passes
synthetic byte arrays of length 0 through 33 and accepts only pairs of
32-byte buffers. It requires no database or login.

The [PostgreSQL tests](../tests/contracts/stdlib/postgres.rv) generate
column descriptions and rows with null, empty and multibyte fields.
Replay input 0 for the 1,024-column and 1,024-byte label limits.
The [MySQL tests](../tests/contracts/stdlib/mysql.rv) use a loopback
connection to verify the commands the client sends. A malformed metadata
or row terminator must close the stream before the next command.

The PostgreSQL fixture truncates replies at a generated byte position.
Both PostgreSQL and MySQL tests send a payload, close one copy of the
connection and check that the peer sees end of stream. A second close
must leave every copy unusable. SQL Server tests split a reply into
three pieces and change the session identifier in the middle piece.

To review the 45 database protocol and TOML functions together, run

```sh
python3 tools/contracts.py stdlib.postgres stdlib.mysql stdlib.mssql stdlib.toml \
    --cases 128 --seed 1287137 --sdk-coverage --timeout 2400 \
    --report build/contracts/protocols.json
build/contracts/test-lab --verify-checks stdlib.postgres stdlib.mysql stdlib.mssql \
    stdlib.toml build/contracts/protocols.json
```

The binary row tests put a known byte after each numeric, temporal or
variable-width field. If the decoder consumes too many or too few bytes,
the next value changes or the row fails. The tests compare signed and
unsigned limits, finite floating-point bits and six-digit fractions.
They also reject reserved null bits, invalid lengths and truncated cells.
Replay input 0 to check 1,024 columns and one more. Each of the six
metadata names gets its own 1,024-byte limit.

```sh
python3 tools/contracts.py stdlib.mysql --stage 2 --seed 1190137 --cases 512
```

Run `python3 tools/contracts.py stdlib.mysql stdlib.test stdlib.ready_tasks stdlib.platform --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
Replay 2 and 3 to compare 250 and 251 bytes in a MySQL string. Replay
6 and 7 for 65,535 and 65,536 bytes. The trials inspect the prefix
before reading back the value. A truncated string or an extra trailing
byte must fail. The same command checks that reading test fixtures as
bytes preserves embedded zeros and CRLF line endings.

The [SQL Server tests](../tests/contracts/stdlib/mssql.rv) build TDS packets
and check decoded numbers, null cells, UTF-16 values and packet order.
The SQL API test reserves a loopback address. It checks cursor decoding
and invalid size and key errors before starting the HTTP server. It then
checks the requests and responses with the live server.
The [negotiation tests](../tests/contracts/stdlib/net_tds.rv) simulate PRELOGIN
directories and fragmented TLS flights. A refusing loopback peer checks that
no LOGIN7 follows a failed upgrade. The [session tests](../tests/contracts/stdlib/tds_session.rv)
check UTF-16 login offsets, acknowledgements, transaction changes and socket reads.
Use [the opt-in database fixtures](../tests/stages/database/) to test a real
certificate, parameter binding, large values, commit and rollback.
Replay input 0 of `test_mssql_table_limits` for 1,024 columns and
262,144 cells, or input 1 for 65,536 rows. Both cases try one extra row.
Input 0 of `test_mssql_envelope_limits` checks the 32,768-packet and
16 MiB limits separately. The API tests use a loopback listener to check
escaped cursors, the 4 MiB request body limit and failures with a dummy token.
Replay input `0` in `test_mssql_request_bounds` for the transport error.
A separate local peer must receive data before closing the connection.
The API must return exactly `SQL API transport failed`.

```sh
python3 tools/contracts.py stdlib.mssql stdlib.net_tds stdlib.tds_session --stage 2 --seed 1176137 --cases 256 --sdk-coverage --timeout 1200
```

## Check HTTP response boundaries

Run the listener, retry and response tests together to check both
uses of the shared calendar. Each suite can also run on its own.

```sh
python3 tools/contracts.py stdlib.http_listener stdlib.http_retry stdlib.http --stage 2 --cases 256 --seed 834150 --sdk-coverage --timeout 1200
```

The [listener tests](../tests/contracts/stdlib/http_listener.rv) feed
request bytes in fragments, test the loopback host and port and check
the 16 KiB request header, 64-field and 16 MiB page limits. Shutdown tests
cover a worker that already exited, an interrupted join and repeated
shutdown. The [native test](../tests/programs/packages/local_http_tests.rv)
drops the first caller before the worker returns its error. The
[response tests](../tests/contracts/stdlib/http.rv) try every ASCII
byte in header names and values and check which status codes allow a body.
To check real connections, run `python3 tests/library/http_server.py build/rustv2`
and `python3 tests/library/local_http.py build/rustv2` with a full SDK.

Run `python3 tools/contracts.py stdlib.http_fetch --stage 2 --cases 256 --seed 468654`
to check the [HTTP client](../tests/contracts/stdlib/http_fetch.rv)
on a loopback listener. The response ends in a three-byte character.
Replay `0` for the retrying client, `1` for a relative redirect and
`2` for invalid UTF-8. Strict decoding must fail, text download must
replace the broken sequences and byte download must preserve them.
Replay `7` to check a final 404 with a zero-byte budget and a timeout
that cannot fit in milliseconds. Replay `0` in the same suite to check
redirection chains of 10, 11, 50 and 51 hops against the text and
byte download limits. The listener stays on loopback. Query trials send
the original and edited requests through one client. They check escaped
bytes, the reported content length and whether the original query survives.

Run `python3 tools/contracts.py stdlib.http_fetch --stage 2 --from-input 0 --cases 256`
to cover every header byte from 128 to 255. An opaque first value must
hide a later value of the same name during a single-value lookup.
Framing fields must reject opaque bytes. The retry tests simulate an
early close, a body one byte short and a 503 response. They check each
request and the final reply, including an empty body after the last
429. One excess byte must stop a download even with retries left.
This check runs with and without a declared content length.
The first retry interval that cannot fit in milliseconds must fail
before a wait, regardless of how the preceding request failed.

For streaming request bodies, run both sides of a transfer.

```sh
python3 tools/contracts.py stdlib.http_stream stdlib.http --stage 2 --cases 128 --seed 414151
```

The decoder test varies the cut points and checks each piece against
the original upload. Trailers become available only after the last
chunk. Repeat with one byte less than the required budget to check
rejection. The loopback test sends fixed-length and chunked bodies
and checks the callbacks and worker counts. Replay `3` for a rejected
length or `7` for a failing finish callback. The client must receive
the correct status without private error details.

```sh
python3 tools/contracts.py stdlib.http_stream --stage 2 --seed 957581 --cases 256 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.http_stream --replay 0
python3 tools/contracts.py stdlib.http_stream --replay 1
```

Run `python3 tools/contracts.py stdlib.http_stream --stage 2 --replay 0`
to compare the length fields `1, 01` and `01, 01`. Only the second
pair has matching decimal spellings. An end of stream before the
declared length must fail. For a body framed by connection close, the
same end of stream must finish the body at the observed byte count.

The [response tests](../tests/contracts/stdlib/http_stream.rv) split
messages at generated positions, join the fragments and compare the
body and unconsumed bytes with the originals. They check premature EOF,
HEAD, CONNECT, protocol switches, repeated lengths and forbidden bodies.
Changing public progress fields must fail on both the next read and EOF.

Replay `0` reaches 16 interim responses, the 32 KiB header and trailer
budgets and 65,536 nonempty chunks. Replay `1` uses 1 KiB size lines to
fill exactly 1 MiB of chunk framing, then adds a single byte. These cases
use byte buffers and require no server.

## Check clock conversions

Run `python3 tools/contracts.py stdlib.clock_read --stage 2 --cases 128 --seed 1134137`.
The [clock trials](../tests/contracts/stdlib/clock_read.rv) check all 16
bytes of a nanosecond timestamp. `test_clock_full_width` multiplies by
hand in base 65,536, carrying between words. A millisecond result that
doesn't fit in 64 bits must produce an error for wall time. Replays `0`,
`1` and `2` cover consecutive second values at that boundary. The live
clock check only assumes ordering for the monotonic clock. `test_read_clocks`
calls `time.sleep` with a zero, one or two millisecond delay inside the
generated trial. It checks for early wakeups without imposing an upper
bound on scheduler latency. The direct `sleep_ms` test uses the same
short delays. It also supplies simulated clock readings one millisecond
before the end of a full timer interval, exactly at that interval and
at the requested deadline.

Run `python3 tools/contracts.py stdlib.clock_virtual stdlib.clock_read --stage 2 --cases 512 --seed 1339137`.
The [virtual timer tests](../tests/contracts/stdlib/clock_virtual.rv)
run in a separate process with a paused scheduler. Input `7` requests
one millisecond beyond the largest signed 32-bit timer interval. In the
second test, the clock advances to one millisecond past the deadline.
Input `15` advances across four complete intervals. The sleeper must
return without adding the missed intervals again. Use `--replay 15`
to repeat that pair of cases. A direct `rustv test` invocation needs
`--virtual-time`. Each trial checks for the paused clock before waiting.

## Check time zone boundaries

```sh
python3 tools/contracts.py stdlib.time stdlib.time_zones stdlib.clock_read stdlib.clock_virtual --stage 2 --seed 1228137 --cases 512 --sdk-coverage --timeout 1200 --report build/contracts/time.json
build/contracts/test-lab --verify-checks stdlib.time build/contracts/time.json
```

The [calendar tests](../tests/contracts/stdlib/time.rv) anchor the
calculation at midnight on February 29, 2000. They generate signed
offsets and fractions, including digits beyond millisecond precision,
and compare the exact Unix timestamp. Replay 0 for a fractional tail
of 4,096 digits. The formatter tests compare the final `Z` from
`format_rfc3339` with the explicit `+00:00` from `format_utc`.

The shared formatter also handles times before 1970. Replay 0 checks
that subtracting one nanosecond borrows a second and that subtracting
it from the first instant of year zero fails.

The [time zone tests](../tests/contracts/stdlib/time_zones.rv) subtract
a generated offset from a known local clock, then check the formatted
date, fractional seconds and suffix. The first and last seconds of local
years 0000 and 9999 can fall outside those years in UTC.

The named cases use the bundled 2025b data. They compare offsets one
second before and at each selected transition. Examples include the
half-hour change on Lord Howe Island and the date skipped in Apia.
The tests also check the offset at each signed 64-bit timestamp limit.

## Check network and message limits

The socket and WebSocket suites use loopback. The URL, multipart,
server-sent event and serial frame tests work on local inputs.

```sh
python3 tools/contracts.py stdlib.net stdlib.websocket stdlib.url \
    stdlib.url_inputs stdlib.multipart stdlib.sse stdlib.wire \
    --stage 2 --seed 1274137 --cases 256 --sdk-coverage --timeout 2400 \
    --report build/contracts/network.json
build/contracts/test-lab --verify-checks stdlib.net stdlib.url \
    stdlib.multipart stdlib.sse stdlib.wire build/contracts/network.json
```

Run `python3 tools/contracts.py stdlib.wire stdlib.sensor_trace --stage 2 --cases 256 --seed 1643137`
to check one or two full 254-byte COBS runs, interrupted SLIP escapes
and chunks that split a sensor sample. The [recording tests](../tests/contracts/stdlib/sensor_trace.rv)
compare both channels with the original values and check the number
of missing samples after a malformed packet and a duplicate.

The wire tests feed an oversized COBS or SLIP frame in pieces and
require the next frame to arrive intact. Replay input 0 to check both
limits on a single read. The decoder accepts one MiB of input or
4,096 empty COBS frames and rejects one extra byte or frame. The same
input also tests server-sent events whose repeated ID fills the output
budget. Splitting delivery across two reads must allow the last event.

```sh
python3 tools/contracts.py stdlib.wire --stage 2 --from-input 0 --cases 254
```

In [the packet tests](../tests/contracts/stdlib/wire.rv), these inputs
cover every COBS block length from 1 to 254 data bytes. A truncation
and a zero inside the block produce different errors. Input 0 also
checks a 65,535-byte SLIP payload that doubles in size when escaped.
The stream tests stop exactly at the buffer limit, add one more byte,
then send a short checksum, a wrong checksum and a valid packet. Check
that only the last packet arrives and that each discarded frame counts
once.

## Check URL normalization and transport fields

Run `python3 tools/contracts.py stdlib.color stdlib.text stdlib.url --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
The [URL tests](../tests/contracts/stdlib/url.rv) vary ports from 0
through 65,535 and reject values above the limit. They check the output
after removing dot segments and encoding spaces, then resolve a relative
reference that ends with `?#`. Both empty markers must survive a second
parse.

```sh
python3 tools/contracts.py stdlib.url stdlib.url_inputs stdlib.url_policy --stage 2 --seed 763981 --cases 512 --sdk-coverage
python3 tools/contracts.py stdlib.url_inputs stdlib.url_policy --replay 0
```

These tests parse records locally and never send a request. The
[public trials](../tests/contracts/stdlib/url_inputs.rv) mutate text
and delimiters, compare alternate numeric host spellings and check
that serialized URLs parse back to the same record. They exercise
Unicode domains, empty query and fragment fields, file drives and
path component boundaries in pagination links.

Each IPv6 prefix from 0 through 128 has a fixed example. Generated
cases check all 128 bits of both endpoints. Changing a single bit
inside the prefix must move the address outside the block. A changed
host bit keeps it inside. The tests also compare subnet containment
in both directions and reject malformed decimal prefixes.

The URL adapter checks how each component appears after parsing.
A file URL with three slashes has an empty authority. A custom
scheme followed by one slash has no authority. An opaque data URL
must retain the final space before `?` as `%20`.

The [policy tests](../tests/contracts/stdlib/url_policy.rv) pass
the real RustV parser and transport helpers the same NFC normalization
used by the native adapter. They check user field escaping and
WebSocket host, port and TLS selection. Replay `0` to compare labels
at the scalar and Punycode byte limits with labels one unit too large.

## Check TCP and UDP

Run `python3 tools/contracts.py stdlib.net stdlib.net_lifetime --stage 2 --cases 256 --seed 962745 --sdk-coverage --timeout 1200`.
Replay `2` to start three tasks for each of TCP accept, TCP read
and UDP receive on loopback. Each task signals readiness before it
waits. Closing one handle must release only that group, each with
the error `socket closed`. The TCP peer stays open throughout.
The [socket write tests](../tests/contracts/stdlib/net_lifetime.rv)
split both headers and payloads into short writes. They check that a stalled
or failed write stops immediately and that flush or shutdown follows the
last byte. A native writer that accepts one byte at a time checks the
original operating system error survives a partial write.

The [read tests](../tests/contracts/stdlib/net_lifetime.rv) also simulate
short reads, early EOF and a read interrupted between the header and
payload. Run `python3 tests/library/net.py` for a loopback retry of an
8,193-byte message after a smaller receive limit rejected its header.

Run `python3 tools/contracts.py stdlib.net stdlib.websocket --stage 2`
for loopback checks. The [socket tests](../tests/contracts/stdlib/net.rv)
compare complete messages against explicit network-order headers,
preserve rejected prefixes and cover empty datagrams, orderly EOF and
closed handles. They require no external service. The port trials use
numeric loopback addresses. Rejected read lengths must leave the
queued first byte intact. After a client finishes writing it must still
receive the complete reply. Replay `0` to check the 65,507-byte UDP
limit on a closed handle without sending a large datagram.

```sh
python3 tools/contracts.py stdlib.net stdlib.websocket --stage 2 --seed 182713 --cases 256 --sdk-coverage --timeout 1200
```

## Check WebSocket handshakes and frames

```sh
python3 tools/contracts.py stdlib.websocket stdlib.websocket_io --stage 2 --seed 328735 --cases 512 --sdk-coverage
python3 tools/contracts.py stdlib.websocket --replay 0
```

The [write and receive tests](../tests/contracts/stdlib/websocket_io.rv)
start with a partially written control reply. They check each write offset
and the final flush before another packet begins. A valid close is
delivered even if writing the reply fails. A failed pong ends the read.

The [WebSocket tests](../tests/contracts/stdlib/websocket.rv) use
temporary IPv4 loopback ports. The client and server exchange text,
binary data and a close frame. A separate local peer builds masked
fragments byte by byte, splits a Unicode scalar and checks the exact
pong and close responses. The peer also checks the response to a
rejected upgrade. A failed read or timeout cannot stand in for the
expected protocol error.

Replay `0` for the 64 KiB handshake, the header count limit and a
65,536-byte binary echo. Generated trials also check nonminimal
lengths, continuation order and the 4 MiB aggregate limit. The test
declares oversized frames without sending a large body.

## Check retry dates and delays

```sh
python3 tools/contracts.py stdlib.http_request stdlib.http_retry --stage 2 --seed 725642 --cases 512 --sdk-coverage
```

The [client pool cases](../tests/contracts/stdlib/http_request.rv)
check both sides of the 90-second expiry boundary and choose the newest
matching socket. They check how many entries must be evicted, then
simulate a series of failed probes before a clean socket or an empty
pool. The [local peer](../tests/stages/http_client.py) counts requests
on each connection to verify reuse.

The [response cursor tests](../tests/contracts/stdlib/http_cursor.rv)
simulate a stale pooled socket and a header split across several reads.
Only an empty GET or HEAD can reconnect before the first response byte.
A partial status line or malformed header must never replay the request. Body reads
consume buffered input before asking for more. The native cancellation
test suspends after a CR in the chunk header, resumes with LF and checks
that the body arrives once and the connection returns to the pool. A
zero byte budget must still allow the final delimiter. The connection
stays out of the pool until the decoder consumes it.

The [retry tests](../tests/contracts/stdlib/http_retry.rv) use fixed
Unix day counts and generated clock readings. They check all three HTTP
date formats, the retry parser's two-digit year window of 1970 through
2069 and the last second of year 9999. They also vary the weekday, digit
count, time separators and leap days.

A rate-limited 403 with no `Retry-After` uses the reset timestamp when
available. The trials check the 30-second limit and give the parser
conflicting headers. In the all-errors policy the tests compare decimal
and date delays on both sides of the six-hour cap. The
[link tests](../tests/contracts/stdlib/http_request.rv) also try empty
targets, unmatched brackets and incomplete relation parameters. These
suites run without a network connection.

## Check file limits and replacement

```sh
python3 tools/contracts.py stdlib.fs stdlib.fs_bounds stdlib.fs_stream stdlib.fs_lexical stdlib.filesystem stdlib.private_files stdlib.bsd_watch --stage 2 --seed 1221137 --cases 128 --sdk-coverage --timeout 1200 --report build/contracts/files.json
build/contracts/test-lab --verify-checks stdlib.fs build/contracts/files.json
python3 tools/contracts.py stdlib.fs_policy --stage 2 --seed 72342 --cases 1024 --sdk-coverage
```

Build Test Lab with `make build/contracts/test-lab` before checking the report.
In `test_resolved_paths`, the prefix before a zero byte names a real file.
The malformed name must fail to resolve and leave that file intact.
The [stream tests](../tests/contracts/stdlib/fs_stream.rv) check empty and
oversized queues, the 16 MiB block limit and an invalid UTF-8 line between two
valid ones. The reader must stop after returning the error.

The [file tests](../tests/contracts/stdlib/fs_bounds.rv) create temporary
directories, compare native paths with UTF-8 listings and read files at
their exact size and one byte below it. A stale stamp must fail. A search
across a 64 KiB boundary must return the first matching byte offset.
Failed creations and invalid modes must leave the previous bytes intact.

`test_fs_locked_stamps` checks file and directory locks, compares digests
with the original bytes, then changes the length and removes the file.
Stamps from each previous version must fail. `test_fs_watcher_delivery`
registers a directory twice and checks two edits through the event and
boolean interfaces. On Linux it also checks that a failed replacement
leaves the original watch active. Other platforms run delivery checks
on inputs `0` through `2` to keep polling time bounded.

Run `python3 tools/contracts.py stdlib.fs_lexical --stage 2 --cases 4096 --seed 1107139`.
`test_fs_component_prefixes` builds paths from known components and
checks the exact spelling left after stripping each prefix. The names
include dots, a zero byte and multibyte text. `test_fs_verbatim_components`
checks the Windows join plan on every host. It counts how many directories
remain after parent steps and checks which original path supplies each
piece. `test_fs_wide_boundaries` cuts a UTF-16 name at every unit. The
reader must stop at the cut, even when checking a surrogate pair.
These tests never open a path.

The [callback tests](../tests/contracts/stdlib/fs_policy.rv) use the RustV
functions from the file reader, directory display and replacement code.
The tests supply lengths and offsets without allocating huge buffers.
They check both sides of the largest representable search window, reject
incorrect byte counts and simulate failures at inspection, staging,
publication and directory sync. The display tests vary UTF-8 name sizes
independently of the number of entries.

Use `python3 tools/contracts.py stdlib.fs_policy --stage 2 --from-input 0 --cases 272`
to cover all 256 combinations of publication settings, destination
state and callback failures. The tests count calls to each step. A
failed check must stop publication, and a failed sync after removal
must never trigger a second deletion. The directory tests check empty
lists through 16 entries and all eight combinations of file type flags.
A read error, even at the final read, must return no partial list.
If a file blocks directory creation, stop at that path. Retry an
interrupted existence check but preserve the first permanent error.

The [directory walker](../tests/contracts/stdlib/tree_walk.rv) reads
up to 18 levels from scripted directory streams. Each stream returns
a read error followed by a file. The tests check depth, sibling order,
skipped entries and the ten-stream limit. Input `10` uses one entry per
page at depth 11. Replay `0` to change the root from a directory to a
file between observations. Copy trials check the exact budget and
one entry or one byte too little.

Run `python3 tools/contracts.py stdlib.tree_walk --from-input 0 --cases 90`.

The separate `stdlib.fs` tests use real file watches. On Linux, a full
inotify watch quota can cause a watch to fail with a space error even
when the test directory has free disk space.

Run `python3 tools/contracts.py stdlib.fs stdlib.filesystem --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
Replay input 0 in `test_watch_roots` to clear a watch, reject a missing
root and try again. Both readers must receive an edit. In
`test_staged_update_conflict`, input 0 returns the old value and input
1 supplies a new one. Neither may replace a competing update. The next
write must reject one byte over the limit and accept the exact size.

Run `python3 tools/contracts.py stdlib.filesystem --stage 2 --seed 916357 --cases 128 --sdk-coverage --timeout 1200`
for real files under temporary directories. The tests compare a walk at
depth zero with a nested walk, then try scoped reads and copies one byte
below the file size and at the exact limit. A failed copy must leave the
destination absent. The [tree copy test](../tests/contracts/stdlib/filesystem.rv)
compares the published bytes and digest with the original input.
It then replaces the copy with a file one byte longer. The old stamp
and read budget must both fail.

Run `python3 tools/contracts.py stdlib.private_files --stage 2 --from-input 0 --cases 27`
to check [Windows private file handling](../tests/contracts/stdlib/private_files.rv)
on any host. A simulated file records how many bytes the reader consumes
when the allowance is too small. The test checks empty files, one-byte
reads and both sides of the 8,192-byte buffer boundary. It also checks
that owner or file type mismatches stop access and that a failed write,
sync or rename leaves the previous contents intact.

Run `python3 tools/contracts.py stdlib.windows_files stdlib.windows_poll --stage 2 --from-input 0 --cases 256 --sdk-coverage --timeout 1200`
on any host to exercise the Windows adapters with simulated system calls.
The [file tests](../tests/contracts/stdlib/windows_files.rv) check
UTF-16 paths, file and pipe ownership, access list entries, handle cleanup
and the exact number of bytes copied from a synthetic reply. The
[poll tests](../tests/contracts/stdlib/windows_poll.rv) check the control
connection, read and write events, simultaneous wakeups, errors and the
result length for zero through 64 sources. No Windows accounts, sockets
or data protection services are used. These tests cover the adapter
logic only.

Run `python3 tools/contracts.py stdlib.temporary_handles --stage 2 --from-input 0 --cases 416`
to exercise the [temporary file test](../tests/contracts/stdlib/temporary_handles.rv).
It writes two generated byte strings, checks the cursor between writes
and reads back with a one-byte allowance past the expected end. The
normal and staged paths must return exactly the joined bytes and leave
no entries behind. Simulated platform calls check UTF-16 termination,
embedded NUL rejection, file information fallback, short device reads
and request sizes on both sides of 256 and 512 bytes.

Directory tests keep a second handle and check that a failed publication
leaves it usable. A successful keep, discard or publication must consume
both handles. The staged text trials alternate which pending creation
wins, try a stale replacement and removal, then check for leftover files.

## Check JSON snapshot pages

```sh
python3 tools/contracts.py stdlib.state_files stdlib.json_roundtrip --stage 2 --cases 128 --seed 153791 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.json_roundtrip --stage 2 --replay 2
```

The [snapshot tests](../tests/contracts/stdlib/json_roundtrip.rv) write
a raw Zstandard block with a known JSON spelling. Replay 0, 1 or 2 for
a UTF-8 character, escaped quote or surrogate pair split at 64 KiB.
Replay 7 puts a character at the start of the second 8 KiB slice.
Replay 8 checks that the writer moves a whole emoji to that slice.
The tests verify exact byte budgets and retain the previous file after
a rejected replacement. For malformed records, the text and snapshot
decoders must agree on the error category, line and byte column.

In `test_json_result_pages`, replay 4 or 5 to split an escaped result
tag across pages, 6 to split a number or 7 to split an emoji. A valid
`Err` must decode as data. A truncated frame, an extra key or a budget
one byte too small must fail the read. The companion
`test_binding_result_limits` in `stdlib.state_files` checks the RustV
reader at depths 126 and 127 and counts visits to the payload when
the input stops between tokens.

The [state file tests](../tests/contracts/stdlib/state_files.rv) label
token endings before splitting the input into pages. They compare
the writer's output with independently assembled JSON and check that a
failed write skips sync. Each test uses synthetic records.

## Check Lantern recordings

```sh
python3 tools/contracts.py stdlib.state_files --stage 2 --cases 256 --seed 1216137
python3 tools/contracts.py stdlib.state_files --stage 2 --replay 0
python3 tools/contracts.py stdlib.state_files --stage 2 --replay 1
```

The [replay tests](../tests/contracts/stdlib/state_files.rv) compare the
25 positional fields with a named frame built independently. They check
the exact text emitted by the writer, including focus and click flags.
A counter verifies that the reader stops before decoding the first item
past a list limit. `test_replay_field_types` checks each of the 25 frame,
14 contact, four controller and four header fields by name and by position.
Use `--from-input 0 --cases 47` to replace every field once. Malformed
records must identify the field, line and UTF-8 byte column. The writer
must omit zero motion and inactive flags, preserve focus changes and
write a canceled pen contact with its release flag.

Each trial rotates a 128-key table and swaps the controller buttons
independently. It checks key positions 0, 63, 64 and 127 and verifies
that a held input does not repeat a press. The helper test also supplies
index 128 and an unknown name directly. Both must leave the keyboard
words unchanged, and repeating a key must set its bit only once.

Replay 0 checks the 2 MiB input limit and a key table of 129 names.
A group of 128 must round-trip. The writer must reject the next name
and contact IDs above 4,294,967,295 even for a frame captured directly.
Replay 1 checks 36,000 frames and one extra frame. A separate check
splits the 36,000-tick budget across two frames and tries to exceed it.

## Check timer and vault state

```sh
python3 tools/contracts.py stdlib.service stdlib.service_state stdlib.vault stdlib.state_files --stage 2 --cases 256 --seed 410779 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.service_state --stage 2 --replay 3
python3 tools/contracts.py stdlib.vault --stage 2 --replay 0
```

The [timer host](../tests/contracts/stdlib/service_state.rv) records the
order of operations without starting processes, sleeping or installing
login items. Replay 3 to see the checks for restoring a prior schedule,
link and login bytes after launch fails. The [public timer tests](../tests/contracts/stdlib/service.rv)
exercise invalid names, deadline calculations and argument escaping.

Run `python3 tools/contracts.py stdlib.windows_arguments --stage 2 --cases 128 --seed 934100 --sdk-coverage`
to test Windows shortcuts on any host. The tests compare each description
with the expected prefix and name, check the UTF-8 byte count and pass
the quoted arguments through the Windows parser. Each field must survive
as its original UTF-16 units, including isolated surrogates. Only the
final terminator can be zero.

The [vault tests](../tests/contracts/stdlib/vault.rv) use a temporary data
home. Each generated transaction must either publish all requested
changes or leave the file untouched. Replay zero for the longest name
and value, a one-byte excess and an eight-MiB payload in the Unix v1
file layout. The layout check uses synthetic bytes for every field.

The [JSON tests](../tests/contracts/stdlib/state_files.rv) build expected
spellings for generated strings, count escaped UTF-8 bytes and check
missing, duplicate and mistyped schedule fields. When a mutated document
is accepted, encoding and reading it again must preserve every value.

## Check task logs and tracing

```sh
python3 tools/contracts.py stdlib.log stdlib.tracing --stage 2 --cases 512 --seed 52961 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.tracing --stage 2 --replay 18446744073709551615
```

The [log test](../tests/contracts/stdlib/log.rv) captures stderr from
a second invocation of the same test. It checks every message, level,
task label and line ending, and requires stdout to stay empty. The inputs
include empty messages, NULs, combining characters and text resembling
a second task label.

Run `python3 tools/contracts.py stdlib.clock_read stdlib.task stdlib.env stdlib.dotenv stdlib.streams stdlib.tracing --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
Each input runs a callback on a live task and checks that cancellation
suppresses the next call. It also checks the 16-byte clock reading,
replaces a value at the dotenv key limit and reads back streamed bytes
through a buffer of the selected capacity.

The [tracing tests](../tests/contracts/stdlib/tracing.rv) compare nested
filters, reject malformed targets, and parse each emitted JSON object.
They check parent and child IDs through the largest integer and compare
the closing duration with the difference between the supplied timestamps.
An event or close before the start must fail even when output is disabled.

## Check option and result callbacks

```sh
python3 tools/contracts.py stdlib.option stdlib.result --stage 2 --seed 1226137 --cases 256 --sdk-coverage --timeout 1200 --report build/contracts/values.json
build/contracts/test-lab --verify-checks stdlib.option build/contracts/values.json
build/contracts/test-lab --verify-checks stdlib.result build/contracts/values.json
```

Each generated value goes through all eight presence patterns in the
[option tests](../tests/contracts/stdlib/option.rv). A triple only exists
when all three inputs are present. The [result tests](../tests/contracts/stdlib/result.rv)
give each input a distinct error and check which one survives. They also
check that the opposite callback stays unused when mapping or inspecting
a result. The cleanup tests count acquisitions, uses and releases, including
a failed operation followed by a failed release.

Use `python3 tools/contracts.py stdlib.option stdlib.result stdlib.error --stage 2 --from-input 0 --cases 140`
to replay the index and range limits. The tests use the final valid
position, one past it and `MAX_INT`. An absent endpoint skips a slice.
A reversed range with valid endpoints must still release the resource.
The [error tests](../tests/contracts/stdlib/error.rv) check the exact
output length for up to 129 causes and messages up to 4,097 bytes long.

## Check task limits and cleanup

Use `python3 tools/contracts.py stdlib.task --stage 2 --from-input 0 --cases 96`
to run the [task checks](../tests/contracts/stdlib/task.rv) with consecutive
inputs. They distinguish a stored `none()` from a missing cache entry,
an empty group and a closed channel. They check pending counts after
each read, worker indices and callback counts at cancellation.

```sh
python3 tools/contracts.py stdlib.task stdlib.task_policy --stage 2 --cases 512 --seed 511049 --sdk-coverage
python3 tools/contracts.py stdlib.task_policy --replay 18446744073709551615
```

The [channel error tests](../tests/contracts/stdlib/channel_errors.rv)
pass a value without `Clone` or `Debug` through failed deliveries. They
check that the sender recovers the original allocation and diagnostics
report the reason without examining the message. Run
`python3 tools/contracts.py stdlib.channel_errors --stage 2`.

The [task tests](../tests/contracts/stdlib/task.rv) fill bounded queues,
close them and drain both through `select`. Either ready queue can win.
Values must arrive once, in order within each queue. Trials also compare
cache operations with an ordered list, reject stale slot publications,
count retry calls and reuse pools and groups after a child fails.

In `test_task_cancel_group_and_reuse` each submitted worker signals that
it has started before the test cancels the group twice. The test requires
the group to drain both cancelled jobs and return only the next result.

Run `python3 tools/contracts.py stdlib.task --stage 2 --cases 128 --seed 934100 --sdk-coverage`
for paired integer and text channels. Cancellation and a zero timeout
must leave both values queued. With two ready inputs, successive polls
must alternate, and closing one side must leave the other usable.
Run `python3 tools/contracts.py stdlib.task --stage 2 --from-input 0 --cases 49`
to close both sides with every pair of lengths from zero to six.
Each wait with a zero timeout or cancelled token must preserve the
buffered messages and the next turn. A wait with the maximum timeout
must return the next message immediately, then report closure once
both buffers are empty.
The timed send tests fill queues of one to eight messages and check
the exact order after both an immediate refusal and a timeout.

Replay 0 checks a pool of 4,096 workers with a counter in place of
the launcher. Requests for zero workers or 4,097 workers must fail
before a single launch. The cancellation tests check that a local
token skips the ancestor lookup and a child makes exactly one lookup.

The [policy tests](../tests/contracts/stdlib/task_policy.rv) supply
machine limits and completed jobs directly to RustV. Replay the largest
integer to exercise revision exhaustion, delays near overflow and
a cache with a huge declared capacity but only a few keys. The tests
walk both cache chains after each operation. Every allocated slot must
belong to exactly one chain. Injecting a second error during group
cleanup checks that the first error reaches the caller and that the
group stops collecting values after cancellation.

Replay 3 in `stdlib.task_policy` to check the last available task slot.
Completing a child must make exactly one slot available again. The
tests also count delivery attempts when a channel accepts a value,
reports no room or closes. A blocking send and an immediate send can
report different results but each must try the callback only once.

Run `python3 tools/contracts.py stdlib.ready_tasks --stage 2 --from-input 0 --cases 1296`
for every order of four child-task events, including repeats. The
[scheduler tests](../tests/contracts/stdlib/ready_tasks.rv) model a
wake, a poll start, a pending poll, a finished poll, cancellation and
release completion. While cleanup is in progress, a second cancellation
or late poll must leave the original worker in charge.
Every input also generates 100 events. When the parent drops a running
child, its polling worker must release it once. A late wake or poll
start must leave a finished child alone.

Run `python3 tools/contracts.py stdlib.serial_dispatch --stage 2 --from-input 0 --cases 4 --sdk-coverage`
to exercise the [worker](../tests/contracts/serial_fixture.rv) in each
of four states. The child cancels itself during a poll, with and without
a wake request. It then either suspends or returns a value. In every
case the parent must observe one release, receive a cancellation and
be able to invoke the saved waker after joining.

## Check host adapters

Run these suites with the SDK you want to check.

```sh
python3 tools/contracts.py stdlib.host_values stdlib.host_url stdlib.host_fallbacks \
    stdlib.windows_host stdlib.command_host stdlib.watch_host stdlib.service_host \
    stdlib.git_history_host stdlib.git_exports stdlib.git_transport_host \
    stdlib.connect_host stdlib.file_workers stdlib.runtime_dispatch stdlib.windows_files \
    --stage 2 --seed 1643137 --cases 256 \
    --sdk-coverage --timeout 1200
```

The [value checks](../tests/contracts/stdlib/host_values.rv) compare UTF-8
views, shared builder snapshots, error context and reversed clamp limits
with the installed library. The [URL checks](../tests/contracts/stdlib/host_url.rv)
compare component spelling and relative references at port limits and
with empty queries and fragments. The fallback checks require unsupported
operations to report their documented errors or absent values.

| Suite | What runs |
| --- | --- |
| `windows_host` | Scripted command lines, wildcard matches, UTF-16 paths and terminal sizes, including unpaired surrogates and failed size queries |
| `command_host` | Desktop command arguments and short pipe writes in memory. No notifications or clipboard changes |
| `watch_host` | Real directory polling, a simulated watch tree and scripted macOS and Windows events, including cancellation and rescan |
| `service_host` | A temporary timer directory, 65,536 and 65,537 byte files, worker replies and Windows shortcut cleanup. No system service is installed |
| `git_history_host` | Bounded reads, clipped log records and non-UTF-8 paths. A read may consume one extra byte to detect clipping |
| `git_exports` | Temporary local repositories, including a check that a tree object cannot stand in for a commit |
| `connect_host` | IPv4 and IPv6 ports through 65,535, pending and completed connections, and local worker errors |
| `file_workers` | Split writes compared with the installed encoders, complete file bytes and closed worker queues just below, at and above a page |
| `runtime_dispatch` | Shared and serial application output, exit status and task identity. The runner also checks the output lines on a single replay |
| `windows_files` | Missing and malformed records, successful writes and a denied write that must leave the simulated device unchanged |
| `git_transport_host` | Clone and fetch arguments, unavailable tools and cleanup after simulated transport calls. All files and processes are in memory |

Simulations check the library's handling of each device response. Run
the native platform tests separately to verify the operating system calls.

## Check filesystem adapters

Run `make check-system` for real filesystem queries. On Unix the test moves
an open directory and puts a different file at its old path. The next
read through the directory handle must return the original bytes.
Linux also checks a size query, a short output slice, replacement and a
zero-length extended attribute on filesystems that support them.

Run `python3 tools/contracts.py stdlib.system_handles --stage 2 --cases 256
--sdk-coverage` for generated byte strings, Unicode names, counter values
and failed system calls. Replay one input with `--replay 0` in place of
`--cases 256`. The test checks the bytes on each side of an output slice
and verifies that a rejected write leaves the previous value intact.

The [test device](../tests/contracts/system_devices.rv) supplies scripted
Unix, Linux and Windows calls to the [adapter functions](../native/system/).
Its coverage records function execution. The real host checks and platform
layout tests supply separate evidence about the operating system interface.

## Check application entry points and callback state

Run `python3 tools/contracts.py stdlib.runtime_dispatch --stage 2 --cases 64 --sdk-coverage`.
The [contract](../tests/contracts/stdlib/runtime_dispatch.rv) sends each input
through a direct function, a stored function and its clone. A callback then
borrows the same accumulator twice. Three increments and two additions must
increase the input by eight. A nested task must retain its own diagnostic ID
across a suspension and return control to the original task. A separate
borrowed update enters the native driver and returns a value to its
caller. The test checks two complete source locations in one diagnostic.

The [fixture](../tests/contracts/runtime_fixture.rv) starts a trace writer in
the test directory. The final snapshot must mark the session finished and
contain no remaining tasks. On Linux and macOS, it checks reading a nested
file and rejecting empty and parent paths. The Linux check also verifies a
directory handle before opening a child. Run a single failing input again
with `python3 tools/contracts.py stdlib.runtime_dispatch --stage 2 --replay 0`,
replacing `0` with the input reported by the runner.

## Check hash snapshots and file ranges

```sh
python3 tools/contracts.py stdlib.hash --stage 2 --seed 164913 --cases 512 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.hash --replay 0
python3 tools/contracts.py stdlib.hash --replay 1
```

The [hash tests](../tests/contracts/stdlib/hash.rv) compare snapshots,
reader positions and worker results with independent BLAKE3 reference
bytes. They check key lengths around 32 bytes, output windows across
byte 65,536 and through the largest `int` offset, empty reads and
requests above the 16 MiB output limit. Replay `0` for a 327,691-byte
file and `1` for a one-byte prefix followed by two 64 KiB blocks.
With a prefix shorter than one 64 KiB block, a full block of worker
input can end at byte 131,072. A worker can take that block only if
there is more input. The generated tests compare both readers on a
range of total input lengths around this boundary.

Reusing a file name also checks that a shorter replacement leaves
no bytes from the previous input.

## Check glob prefixes

```sh
python3 tools/contracts.py stdlib.glob stdlib.glob_collect stdlib.platform --stage 2 --seed 1154137 --cases 512 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.platform --replay 0
```

The [platform tests](../tests/contracts/stdlib/platform.rv) use a directory
in memory to check Windows drive names, Unicode network shares, slash
styles and inaccessible subdirectories on any host. A prefix from the
host counts bytes. The glob walker counts Unicode scalars. Replay `0`
supplies a byte position inside a character to both the cursor and the
command-line matcher. Neither may produce a match. A failed read in a
subdirectory must leave later siblings available to the cursor.

The [glob tests](../tests/contracts/stdlib/glob.rv) track all prefixes
that can match after each rule. They compare `glob.matches_segments`
with a byte model and `glob.paths` with a Unicode model over temporary
files. Replay `0` for each character class on its own. Repeated `**/`
components must preserve order and return each matching path once.

The [collector tests](../tests/contracts/stdlib/glob_collect.rv) run
`paths` with a cursor that can fail on open or after 0 to 32 matches.
They check the exact error and reject reads past the terminal event.

## Check partition tables

Use one report to review the eight modules that read disk images,
object files, boot archives and firmware. The storage checks also need
the session suite.

```sh
python3 tools/contracts.py stdlib.disk stdlib.elf stdlib.fat stdlib.firmware \
    stdlib.initrd stdlib.pe stdlib.storage stdlib.storage_session stdlib.uefi \
    --stage 2 --seed 1265137 --cases 256 --sdk-coverage --timeout 1200 \
    --report build/contracts/boot-storage.json
build/contracts/test-lab --verify-checks stdlib.disk stdlib.elf stdlib.fat \
    stdlib.firmware stdlib.initrd stdlib.pe stdlib.storage stdlib.uefi \
    build/contracts/boot-storage.json
```

The FAT checks read through the end of a fragmented file and reject
one extra byte. ELF tests vary the byte order and section table bounds.
The UEFI linker must reject a different machine, an incomplete file or
a symbol that only shares the entry point's prefix.

Run `python3 tools/contracts.py stdlib.disk --stage 2 --cases 128 --seed 1084379`.
The [image tests](../tests/contracts/stdlib/disk.rv) use memory buffers.
They vary sector sizes from 512 through 4,096 bytes and reverse the
slot order of adjacent MBR partitions. The last extent ends at the
image boundary. Moving one start back one sector must fail.

In `test_disk_copy_selection`, replay 0 for a pair of valid, conflicting
GPTs and 1 for recovery after losing the backup header. Replay 15 to see
a table dimension error alongside a backup extent error. Replays 0 to 2
also check labels of exactly 36 UTF-16 units using different mixes of
one-unit and two-unit characters.

## Check firmware images

Run `python3 tools/contracts.py stdlib.firmware --stage 2 --cases 256 --seed 1080129`.
The [firmware tests](../tests/contracts/stdlib/firmware.rv) work in memory.
They compare segmented and linear Intel HEX addresses, build records
with independent checksums and check both sides of the 521-byte line
limit. The UF2 tests check each header field and the zero padding. They
accept reversed blocks and reject duplicate indices and overlapping data.

In `test_firmware_page_edits`, replay 0 for 256 sparse pages of 64 KiB
each and the first page beyond that budget. Replay 1 for a HEX file one
byte over 48 MiB and 2 for a UF2 file one block over 32 MiB.

## Check device signals

Run the sensor, device, physics, Modbus, MQTT and Arduino checks together.
The tests use simulated messages and inspect compiled firmware bytes.
They require no attached boards or broker.

```sh
python3 tools/contracts.py stdlib.sensors stdlib.sensor_trace stdlib.devices \
    stdlib.physics stdlib.modbus stdlib.mqtt stdlib.mqtt_session \
    stdlib.arduino stdlib.arduino_compile stdlib.arduino_math stdlib.arduino_settings \
    --stage 2 --seed 1269137 --cases 256 --sdk-coverage --timeout 2400 \
    --report build/contracts/devices.json
build/contracts/test-lab --verify-checks stdlib.sensors stdlib.devices \
    stdlib.physics stdlib.modbus stdlib.mqtt stdlib.arduino build/contracts/devices.json
```

Add `stdlib.firmware` to include sparse flash updates, reordered UF2
blocks and Intel HEX records that cross a 64 KiB boundary. The tests
read through the last byte in a 32-bit address space and reject a
read that extends one byte farther. The [sensor trials](../tests/contracts/stdlib/sensors.rv)
vary calibration and check the skipped sample marker separately on
each pressure and temperature channel.

At 256 outstanding MQTT messages, a publication without acknowledgment
must leave all slots occupied. One acknowledgment allows exactly one
more tracked message. Modbus requests may end at register 65,535.
The next register, a zero wire count and a truncated request must fail.

Run `python3 tools/contracts.py stdlib.devices --stage 2 --cases 1024 --seed 967973`.
A one-shot timer must fire once and stay idle until restarted. A held
button must report at most 4,294,967,295 ticks even through another
clock wrap. The [device tests](../tests/contracts/stdlib/devices.rv)
generate forward steps, reversals and skips on both encoder lines.
Replay `0` for a 4,096-point calibration curve and one point too many.

## Check Modbus frames

```sh
python3 tools/contracts.py stdlib.modbus --stage 2 --cases 512 --seed 239551 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.modbus --stage 2 --replay 0
python3 tools/contracts.py stdlib.arduino stdlib.arduino_math --stage 2 --cases 256 --seed 239551 --sdk-coverage --timeout 1200
```

The [Modbus tests](../tests/contracts/stdlib/modbus.rv) run on byte
strings and an in-memory bank. They require no serial device or TCP
listener. They pack expected replies directly from bits and register
values, check masked and overlapping writes, and compare all four
tables after a refused operation. The serial tests split a frame across
idle periods and supply a new one after a bad checksum or excessive gap.
Replay zero to check the 65,536-entry register limit and the TCP decoder
limits of 4,096 frames and one MiB per read.

Run `python3 tools/contracts.py stdlib.arduino stdlib.arduino_math stdlib.arduino_compile --stage 2 --cases 256 --seed 1181137 --sdk-coverage --timeout 1200`.
The [board compiler trials](../tests/contracts/stdlib/arduino_compile.rv)
vary whitespace and check the line and column of rejected code. They also
decode the instructions for each byte of a UTF-8 serial literal and
measure the program after the linker adds its final returns. The AVR
tests trace every write as a record passes through the same helper
twice. Replay `0` to check that the interpreter rejects a stack one byte
too short and catches missing or extra calls.

Run `python3 tools/contracts.py stdlib.arduino_compile --stage 2 --cases 128 --seed 1472137`
to check wiring suggestions on all four boards. The trials compare
compiler and planner diagnostics when PWM competes with either or
both clock declarations. They compile the suggested fix and check
its flash and RAM budgets. Bus trials verify which I²C pins also
serve as analog inputs and when an SPI select pin can be driven
without a conflict. Serial trials check that both pins point to the
first serial call. They distinguish configuring a pin as an input
from reading it and verify the last digital pin and the first invalid
one. A later invalid pin must preserve an earlier Timer1 diagnostic.

Use `python3 tools/contracts.py stdlib.arduino_compile --stage 2 --from-input 0 --cases 60`
to visit all PWM pins on each board. Check the timer, the remaining
pins and the suggested alternative for each conflicting use.

Replay `0` for a 128 KiB sketch ending in a UTF-8 comment, `1` for
32,768 tokens and `2` for 128 functions. Each test also adds one
more byte, token or declaration. The serial tests set the receive and
transmit flags separately and count the bytes read by the program.

The [Arduino tests](../tests/contracts/stdlib/arduino.rv) check baud
divisors, double speed and frame format in five register writes. The
[AVR interpreter](../tests/contracts/stdlib/arduino_math.rv) runs generated
sketches with two nested `update_crc` calls. It compares the final word
with a bit-by-bit computation using the low byte of each operand.

Run `python3 tools/contracts.py stdlib.arduino --stage 2 --from-input 0 --cases 4`
to include all four targets. Generated sketches vary call depth, ADC
channel, array length, UART format and state size. Tests read the reset
sequence and compare the reported stack size to the call chain. Another
sketch checks that enabling the timer clock rejects conflicting PWM pins
and still allows a pin on a different timer.

### Check settings after an interrupted write

```sh
python3 tools/contracts.py stdlib.arduino_settings --from-input 0 --cases 25 --sdk-coverage --timeout 600
python3 tools/contracts.py stdlib.arduino_settings --replay 24
```

The [settings tests](../tests/contracts/stdlib/arduino_settings.rv) link
the [board library](../core/arduino/avr_settings.rv) with a private
104-byte simulated EEPROM. The nine functions appear under direct source
coverage. A separate encoder checks the layout and checksum of each
24-byte record.

Input `0` damages the write that clears the destination marker. Input
`24` damages the final write that marks it complete. At every step the
writer must stop immediately and a fresh load must return the previous
settings. The retry starts from the damaged image. The tests also check
empty chips, unchanged values, corrupt records, the last usable slot and
generation wrap from 65,535 to zero. This simulates failed byte updates.
It does not measure power loss or wear on a physical device.

## Check sensor recordings

```sh
python3 tools/contracts.py stdlib.sensor_trace --stage 2 --cases 256 --seed 164639 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.sensor_trace --replay 0
```

The [recording trials](../tests/contracts/stdlib/sensor_trace.rv)
assemble ADC samples, checksums and SLIP escapes independently of the
board encoder. They split a packet between reads, damage a packet
between good ones and check both channels. The streaming reader reports
each kind of damage and recovers. The file reader rejects the same input.

Input `0` checks the 1 MiB recording limit, the 49,152-byte export
limit and the 66,000-byte text limit. Input `1` sends 4,096 packets
in a single read. Adding a duplicate to that read exceeds the budget.
Sending it in the next read succeeds and reports the duplicate.

## Check history, files and workers

Run these checks together on Linux to review 75 functions in 14 modules.
The display uses a private test program. The clipboard test runs without
a desktop session. Other platforms can run individual suites but skip
the Linux display and clipboard cases.

In `stdlib.desktop`, replay 0, 1 and 2 to put the newline one byte
before, at and one byte beyond the one-MiB limit. Each line ends
with a four-byte character followed by the newline. The [display
tests](../tests/contracts/stdlib/desktop.rv) check the exact keyboard
and pointer arguments. A failed capture or invalid PNG signature must
request the failure reason once and skip the save callback.

```sh
python3 tools/contracts.py stdlib.history stdlib.editing stdlib.parallel stdlib.archive \
    stdlib.xml stdlib.system stdlib.glob stdlib.document stdlib.lfs stdlib.docopt \
    stdlib.log stdlib.terminal stdlib.service stdlib.desktop stdlib.platform \
    stdlib.service_state --stage 2 --cases 128 --seed 1290137 --sdk-coverage \
    --timeout 2400 --report build/contracts/workers.json
build/contracts/test-lab --verify-checks stdlib.history stdlib.editing stdlib.parallel \
    stdlib.archive stdlib.xml stdlib.system stdlib.glob stdlib.document stdlib.lfs \
    stdlib.docopt stdlib.log stdlib.terminal stdlib.service stdlib.desktop \
    build/contracts/workers.json
```

The [history test](../tests/contracts/stdlib/history.rv) moves a cursor
through a list and compares it with both undo and redo stacks after
each edit. The [editing test](../tests/contracts/stdlib/editing.rv)
replaces a selection in both directions. A paste containing only control
characters must leave the text and selection unchanged.

The [archive test](../tests/contracts/stdlib/archive.rv) rejects a bad
member after staging a valid one. Every copy of the writer must refuse
further appends and publication, and the original file must survive.
The [parallel iterator test](../tests/contracts/stdlib/parallel.rv)
closes the worker pool before consuming a filter. It expects one error,
an empty tail and no callback.

## Check standard streams and temporary paths

```sh
python3 tools/contracts.py stdlib.env stdlib.process stdlib.text stdlib.io stdlib.crypto stdlib.encoding --stage 2 --cases 128 --seed 1207137 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.env stdlib.io --stage 2 --replay 1
```

The [I/O tests](../tests/contracts/stdlib/io.rv) use redirected
descriptors. They check EOF and invalid seeks through aliases, then
compare child output containing a zero byte and multibyte text at the
exact capture limit and one byte short. Replays 0 through 2 also check
that a local socket can receive a line after an empty read times out.

On Linux and macOS the [environment tests](../tests/contracts/stdlib/env.rv)
pass an empty, non-Unicode or literal temporary path to a child. The
parent must keep its original directory. The text suite checks all 25
Unicode whitespace characters and their neighbors. The provider tests
check request and response lengths, including the 16 MiB random byte
limit at input 0.

## Check partial host counters

Run `python3 tools/contracts.py stdlib.host_counters --stage 2 --cases 384 --seed 1332137`.
The [counter tests](../tests/contracts/stdlib/host_counters.rv) parse
generated observations in memory. A missing swap total makes the free
count unknown. A missing free count preserves the total. A CPU time
sum of exactly the largest unsigned integer must succeed. Adding one
more tick must fail. A malformed core identifier must preserve the
model name while leaving the core count unknown.

## Check Linux pressure samples

Run `python3 tools/contracts.py stdlib.pressure_scope --stage 2 --seed 1325137 --cases 768 --sdk-coverage --timeout 1200`.
The [pressure tests](../tests/contracts/stdlib/pressure_scope.rv) supply
process and mount records in memory. They check the 4,096-line scan
limit, which 16 mounts survive a tie, and whether each selected directory
contains the exact process ID. A missing membership record after sampling
must discard the entire observation.

## Check child processes

```sh
python3 tools/contracts.py stdlib.process --stage 2 --seed 711013 --cases 256 --sdk-coverage --timeout 1200
```

The [process trials](../tests/contracts/stdlib/process.rv) use a copy
of the test program as the child. A draw chooses one action, such as
returning a UTF-8 argument, finishing without a newline or echoing a
line through a pipe. Capture limits count bytes. Only a decimal number
varies in the shell test. Other arguments pass directly to the child.

Run `python3 tools/contracts.py stdlib.process stdlib.unix_host --stage 2 --sdk-coverage --replay 0`
to check the child log and the [Unix callbacks](../tests/contracts/stdlib/unix_host.rv).
The SDK keeps coverage logging out of the interval between fork and
exec. A separate fixture runs the session and descriptor callbacks
with simulated successes and errors. It also checks that the largest
signed 32-bit wait reaches the poller and larger values are rejected
before the call.
The same fixture checks input and cancellation independently when a
descriptor hangs up. It checks that a write requests `POLLOUT`, waits
without a timeout and propagates the poller's error.

Replay `1` in `test_process_merged` to split a two-byte character at the
line limit. The following line must still read `next`. In
`test_process_detached_log` inputs `0`, `1`, `2` and `7` set the rotation
limit just below the previous length, at it, just above it and at zero.
Only the first should rotate the file. Windows checks that a refused
launch leaves no new log.

`test_process_log_refusal` blocks a log rotation with a directory and
checks that the previous bytes survive. Replays `0`, `1` and `2` also
run a background child on non-Windows hosts and compare both files
one byte below, at and above the rotation threshold. The launch plan
checks keep arbitrary arguments, including zero bytes, inside the test.
Replay `63` for invalid UTF-8, `127` for child failure, `65535` for a
65,537-byte line followed by another record and `65536` for an empty pipe.

For a prompt that ends without a newline, run
`python3 tools/contracts.py stdlib.io --stage 2 --seed 1393137 --from-draw 0 --cases 96 --sdk-coverage --timeout 2400`.
Open `test_io_prompt_eof` in Test Lab. Its first input,
`16676212159154118799`, writes a UTF-8 prompt before calling
`io.write_line`. The measured call and source locations should still
appear in the trial results.

Run `python3 tools/contracts.py stdlib.process --stage 1 --seed 828383 --sdk-coverage --replay 1`
to check the captured output with probes enabled. The parent reports
coverage. Child copies with arguments return their own output, including
diagnostics. The tests compare these streams without removing any lines.

Replay `0` for a 65,536-byte line ending in a newline and an equally
long unterminated line. The tests check the truncation marker, discard
errors and whether the writer closes before the parent waits.

## Check stream and filter bounds

```sh
python3 tools/contracts.py stdlib.io_policy stdlib.io stdlib.output_steps --stage 2 --seed 843155 --cases 256 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.dsp stdlib.dsp_frames --stage 2 --seed 837956 --cases 1024 --sdk-coverage
```

The [stream tests](../tests/contracts/stdlib/io_policy.rv) supply callbacks
to the same RustV functions used by the file and terminal drivers. They
try short exact reads, oversized replies, interrupted requests and skips
past the requested distance. The same loop handles exact reads and short
final blocks, including a final request smaller than the available buffer.
The tests also check for reads beyond the delimiter and whether the
next record can be read after a failed one. Limits on UTF-8 lines count bytes.
The [scoped file tests](../tests/contracts/stdlib/io.rv) check open failures,
nested callback errors, recovery on the next write and aliases retained
after close. The original file must survive a failed write, even when
the callback flushed new bytes before returning the error.
In `test_file_open_errors` each trial first opens a missing file. The
structured error must retain the system code. Then the test creates the
file with up to 128 bytes, reads a byte beyond its budget and checks the
cursor. Seeking to the beginning and reading with the exact limit must
recover all bytes. Replay `0` for an empty file and `128` for the longest.

Run `python3 tools/contracts.py stdlib.io stdlib.fs_stream stdlib.fs_bounds --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
`test_io_lines` compares line numbers with byte offsets for text
containing a blank line and a multibyte character. Input 0 reads one
byte at a time. In `test_fs_search_windows`, input 2 puts the first
letter of `BC` at offset 65,535. Search must find the earliest match,
even when its prefix and suffix fall in different blocks.

Run `python3 tools/contracts.py stdlib.io stdlib.io_frame --stage 2 --seed 1065161 --cases 256 --sdk-coverage --timeout 1200`.
The runner supplies closed standard input. `test_io_relay_eof` binds a
fresh local endpoint, polls it before connecting and sends a UTF-8 line
before starting the relay. Replay `1` for a read limit one byte short.
Replay `0` to read the whole line and observe EOF. A second bind must
leave the active listener in place. The companion
[`io_frame` tests](../tests/contracts/stdlib/io_frame.rv) simulate
interrupted transfers, invalid read and write counts, a disconnect
after a partial write and a busy endpoint that disappears during retry.
Input `0` checks a reported size of `MAX_INT` without allocating it.
For `test_local_output_limits`, replay `0` to leave one byte at the end
of a virtual frame or `8191` to leave 8,192. Each input checks an exact
write, a zero count, one byte too many and `MAX_INT`. The writer must
stop after the second callback even when the count would wrap the offset.

The [filter tests](../tests/contracts/stdlib/dsp.rv) vary sample rates,
frequencies, channel counts and gains. For a two-sample moving average,
they compute each channel’s output directly from neighboring samples.
They also check frequency response, invalid coefficients, single-precision
output range and overflow in both passes of a zero-phase filter. The
[frame-count tests](../tests/contracts/stdlib/dsp_frames.rv) pass
lengths directly to the RustV helper. This covers the 16,777,216-sample
limit and checks padding without allocating a large signal.

The [playback tests](../tests/contracts/stdlib/playback.rv) pass silent
frames through the RustV playback loop into an in-memory device. They
count samples even when a frame spans reads or a write completes only
part of a buffer. They check fallback formats and devices, slot order,
truncated frames, upsampling and downsampling. Interrupted reads and
writes must return the original error even on the final partial buffer.
A simulated clock tests the 30-second limit for stalled writes and
drains without real delays.

The [output trials](../tests/contracts/stdlib/pcm_output.rv) encode a WAV
file with two through eight channels, run the actual decoder and playback
worker and compare every submitted byte with the file's sample data.
A [capture device](../tests/contracts/pcm_device.rv) rejects the default
output, stalls once, accepts up to 127 frames at a time and delays the
final drain. Separate fixtures exercise [ALSA recovery](../tests/contracts/pcm_alsa.rv)
and [Windows and Apple buffer ownership](../tests/contracts/pcm_drivers.rv).
The device and worker copies record source entries separately from the
SDK. These checks require no physical speakers. Replaying a trial tests
the simulated interfaces. Run `make check-audio-device` to also link the
host driver and exercise the ALSA null device on Linux.

```sh
python3 tools/contracts.py stdlib.audio stdlib.playback stdlib.pcm_output stdlib.wav --stage 2 --cases 512 --seed 293129 --sdk-coverage --timeout 1200
```

## Check WAV headers

```sh
python3 tools/contracts.py stdlib.wav --stage 2 --cases 256 --seed 711013 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.dsp stdlib.pcm stdlib.wav stdlib.resample \
    stdlib.music --stage 2 --seed 1277137 --cases 256 --sdk-coverage \
    --timeout 2400 --report build/contracts/audio.json
build/contracts/test-lab --verify-checks stdlib.dsp stdlib.pcm stdlib.wav \
    stdlib.resample stdlib.music build/contracts/audio.json
python3 tests/stages/wav_read.py
python3 tests/stages/wav_codec.py
```

The [WAV trials](../tests/contracts/stdlib/wav.rv) construct format and
metadata chunks independently of the writer. They check odd-length
metadata with and without a pad, valid bits in a wider container,
fractional channel widths and partial frames. The rate test reads a
one-Hz frame, then clears both rate fields. Both readers must reject
the edited file even though the byte rate still equals the frame size
times the sample rate. Separate fixtures check the format tag, subtype,
precision and both signed PCM16 clipping limits.

The combined run checks 52 functions in five modules. It also exercises
filter state across blocks, nonfinite samples, invalid transform lengths,
resampling at the largest 32-bit dimension and the score parser's
8,192-byte input limit.

The writer tests check
the last rate that fits the byte-rate field and the first one that
overflows it, including a 32,767-channel file with no samples.

Replay `0` for a header declaring 2,147,483,647 samples without a
payload. The metadata reader reports the declared count. Decoding
must fail at the first short block without allocating the full result.

## Check panel controls and panes

```sh
python3 tools/contracts.py stdlib.ui stdlib.ui_input stdlib.ui_view --stage 2 --seed 637468 --cases 256 --sdk-coverage --timeout 1200
```

Run `python3 tools/contracts.py stdlib.ui stdlib.strokes --stage 2 --cases 256 --seed 1643137`
to check selection in both drag directions, pointer capture beyond a
clipped slider, release after cancellation and opening a sixteenth
dialog. The stroke trials follow a stationary pressure ramp tick by
tick and compare clipped points with their expected pressure and time,
including when the pen moves from right to left.

The [panel trials](../tests/contracts/stdlib/ui.rv) drive keyboard and
pointer events without a display. They check that disabled controls
block clicks, lost capture cancels an action, and a selection still
indexes Unicode scalars after wrapping or replacing the form. Type
into a focused field while it is out of view. After replacing the panel,
check the field contents and hit target as well as the scroll positions
of both panes.
The [input trials](../tests/contracts/stdlib/ui_input.rv) disable a held
button and enable it again before release. Check that a fresh press is
required and that a disabled default submit ignores Enter. The
[view trials](../tests/contracts/stdlib/ui_view.rv) repeat the sequence
over an overlapping button inside a scrolled pane.

For wide sliders the expected position comes from integer addition
with a carry. For nested panes the trial checks how many pixels each
pane consumes and returns a dragged scrollbar to the original position.
Input `0` also builds 128 adjacent panes and 16 nested levels, then
checks that one more pane or level fails.

Desktop trials check that only the front dialog receives input, closing
it restores the previous focus, and popup choices last for one event.
They exercise the 700 ms search timeout and a clock that moves backwards.
Replay `0` to test the limits of 16 dialogs and 4,096 menu commands.

## Check stroke timing and limits

```sh
python3 tools/contracts.py stdlib.strokes --stage 2 --seed 44817 --cases 512 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.strokes --replay 0
```

The [stroke trials](../tests/contracts/stdlib/strokes.rv) check timestamps
on paths drawn in either direction. A sample at a given distance, a hit
at that position and a cut through it must agree. The expected tick
comes from integer arithmetic. For equally spaced samples, the test
carries leftover ticks from one interval to the next.

Input `0` includes a five-tick stroke sampled three tenths of the way
along it. The expected time is tick 2. It also divides the full 64-bit
tick range into thirds and checks the 65,536-point limit on a stationary
press. A second stationary stroke alternates pressure 3,072 times. When
the simplifier reaches its work limit it must preserve the entire tail.
Other inputs vary pauses, pressure, clipping bounds and invalid
coordinates, including values one floating-point step beyond a limit.

## Check PCM levels and media previews

```sh
python3 tools/contracts.py stdlib.pcm stdlib.html --stage 2 --seed 651118 --cases 2048 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.pcm stdlib.html --replay 0
```

The [level tests](../tests/contracts/stdlib/pcm.rv) place a single peak
before, among and after quiet values. They also alternate the signs of
samples of equal magnitude. The resulting RMS must match that magnitude
exactly. Replay `0` checks three lengths that previously rounded outside
the bin and verifies the final frame at 65,536 columns.

The same suite mixes opposite large samples around a much smaller
one. It changes their order and checks the part that remains after
removing each channel's mean. For halfway cases it adds or subtracts
the smallest positive `f32`. This tests rounding in both directions,
including the first result that would overflow. Input `0` also checks
a transform of 1,048,577 samples and a spectrogram that would require
more than 1,048,576 bins.

The [preview tests](../tests/contracts/stdlib/html.rv) compute SVG stroke
positions in integer sixteenths and check clipping and label escaping.
Replay `0` also checks the 4,096-column display limit, 64 caption tracks,
128-byte language tags and 8,192-byte local addresses.

Run `python3 tools/contracts.py stdlib.html --stage 2 --cases 256 --seed 1643137`
to check the same generated URL in a link, an image and a page
stylesheet. Form tests compare the submitted form with the rejected
copy, including the text and target of the field error. Media tests
check the selected subtitle, the fallback link and both ends of each
clipped stereo column.

## Check color parsing and rotations

```sh
python3 tools/contracts.py stdlib.color stdlib.color_input stdlib.palette --stage 2 --cases 512 --seed 453189
python3 tools/contracts.py stdlib.color_input --replay 0
```

The [input tests](../tests/contracts/stdlib/color_input.rv) mutate
color spellings, check channel and opacity bounds and compare equivalent
angles. Successful parses must produce a finite hue and luminance and
survive a round trip through hexadecimal RGBA. Trial `0` visits every
terminal palette slot. Other trials sample the palette, expand short
hexadecimal values by hand, try malformed exponent and separator
sequences and rotate colors by arbitrary floating-point bit patterns.

Run `python3 tools/contracts.py stdlib.color --from-input 0 --cases 256`
to compare compact and spaced output in all ten formats across every
alpha byte. The [color tests](../tests/contracts/stdlib/color.rv) also
check a fractional opacity that rounds to one. The terminal trials
combine foreground, background, bold, italic and underline, check the
exact escape sequence and require a final reset after the original text.

The same run checks all 216 colors of the fixed terminal cube, both
ends of its gray ramp and the choice of white or black text at gray
levels 117 and 118. For each opacity byte, white over opaque black
must give that byte in every output channel.

The gradient tests sample exact stops and their closest floating-point
neighbors, then compare the results with a linear search through the
original stops. They also check the range of each channel, neutral colors,
half turns, invalid color spaces and nonfinite positions. Run
`python3 tools/contracts.py stdlib.color --stage 2 --from-input 0 --cases 12`
for both reference pairs in RGB, HSL, Lab, LCh, OkLab and OkLCh.

To check color ordering, run
`python3 tools/contracts.py stdlib.color --stage 2 --seed 872120 --cases 512`.
The [palette property](../tests/contracts/stdlib/color.rv) compares each
candidate with every color already chosen. Replay `0` for the largest
fixed palette and all 60 snapshots of a two-color search. The optimizer
uses system entropy, so the chosen swatch can change on replay. Each
snapshot must still preserve the fixed swatch, identify a valid pair and
report the correct distance.

## Check plot limits

```sh
python3 tools/contracts.py stdlib.plot --stage 2 --seed 571250 --cases 512 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.plot --replay 2
```

The [plot trials](../tests/contracts/stdlib/plot.rv) compare visible
statistics with two passes over integer samples and project discontinuous
signals into narrow displays. They also check drags past either edge,
triggers that must stop at gaps and logarithmic marks that nearly coincide.

Inputs `0` and `1` check the 1,048,576-point and crossing limits, then
add one more output. Input `2` checks the 16,777,216-sample limit and
one extra sample. These cases can need several hundred MiB. To explore
smaller cases separately, use `--from-draw 0 --cases 256` for generated
values without the fixed edge inputs.

Replay `2` also checks the root mean square of 79 readings. Only one
magnitude differs, by four binary64 steps. The result must stay within
the observed magnitudes and at least as large as the absolute mean.

## Review graphics and geometry together

Use both input suites when checking pixels and model outputs. The
same report can verify the layout, projection and selection operations
used alongside them.

```sh
python3 tools/contracts.py stdlib.atlas stdlib.vision stdlib.layout \
    stdlib.plot stdlib.strokes stdlib.tween stdlib.navigation stdlib.geo \
    stdlib.qr stdlib.algorithms stdlib.atlas_inputs stdlib.vision_inputs \
    --stage 2 --seed 1273137 --cases 256 --sdk-coverage --timeout 2400 \
    --report build/contracts/graphics.json
build/contracts/test-lab --verify-checks stdlib.atlas stdlib.vision \
    stdlib.layout stdlib.plot stdlib.strokes stdlib.tween stdlib.navigation \
    stdlib.geo stdlib.qr stdlib.algorithms build/contracts/graphics.json
```

The layout checks place rectangles against the largest integer
coordinate and try moving one edge past it. The geography checks use
both poles, invalid tile addresses and distances that overflow. In the
selection tests each new maximum goes in the middle. This forces a run
of uneven partitions before checking the selected rank and the original
list.

## Check sprite atlases and vision inputs

Run both groups with the same seed to compare a failing input across stages.

```sh
python3 tools/contracts.py stdlib.atlas_inputs stdlib.vision_inputs --stage 2 --cases 512 --seed 608441
```

Use `stdlib.atlas` to check [sheet packing](../tests/contracts/stdlib/atlas.rv).
The tests vary the position and alpha value of a single visible pixel,
split a diagonal into separate components, check placement of tied
sprites in row order and compare a full sheet with one column removed.

The [sprite tests](../tests/contracts/stdlib/atlas_inputs.rv) reconstruct
grid cells, distinguish connected diagonals from isolated pixels and
look up packed frames through the directory. The [vision tests](../tests/contracts/stdlib/vision_inputs.rv)
check channel counts, normalization and the placement of cropped or
padded pixels after restoring a mask. Single-row boxes give an independent
way to calculate overlaps and check prediction order and matching.
Alpha trials check rounding, clipping and hidden colors at zero opacity.
Tile tests label each input pixel and each part of an enlarged pixel.
They check callback order, margins, the shape of the result and the exact
point where a callback error or a change in channel count must stop processing.

`test_vision_mixed_scales` shrinks one axis and enlarges the other.
It checks individual samples against a small grid using nearest centers,
bilinear weights and equal subpixels for area averaging. Replay `0` to
check accepted and rejected counts at 65,536 separated components and
65,536 detections. The prediction limit counts boxes after filtering.

## Check QR codes

Run `python3 tools/contracts.py stdlib.qr --stage 1 --cases 128 --seed 923670 --sdk-coverage --timeout 1200`.
Run `python3 tools/contracts.py stdlib.qr --stage 2 --from-input 0 --cases 48`
to check both version fields, image dimensions and decoded bytes across
versions 7 to 10 at every correction level. This covers the first version
with explicit version bits and the wider byte count at version 10.
Replay `0` to check alignment pattern spacing in version 32.

The [QR tests](../tests/contracts/stdlib/qr.rv) build a new image from
the individual modules of an encoded symbol. A perspective transform
varies the module size across the page. Some inputs also rotate the
page by a quarter turn. The reader must return the original bytes and
find no symbols in a crop only 20 pixels wide or high.

The [payload tests](../tests/contracts/stdlib/qr_payload.rv) combine
numeric groups, alphanumeric pairs, Shift JIS pairs, ECI designators and
raw bytes. They compare the decoded bytes before and after a terminator,
then check the exact errors for missing bits and unsupported modes.
Run `python3 tools/contracts.py stdlib.qr_payload --stage 2 --from-input 0 --cases 65`
to check every read width from 0 through 64 bits.

The capacity tests check 7,089 digits and 2,953 binary bytes at the
lowest correction level, then one extra in each case. They also vary
the last payload that fits version 1 at each correction level, inspect
inverted pixels and decode reflected images.

The layout checks derive the first overflowing margin and scale from
the symbol width. They check the raster, SVG and terminal renderers
before any large allocation.

## Check image formats

```sh
python3 tools/contracts.py stdlib.raster stdlib.raster_png stdlib.raster_qoi --stage 2 --seed 44756 --cases 256 --sdk-coverage --timeout 1200
```

Run `python3 tools/contracts.py stdlib.raster_farbfeld stdlib.raster_ico stdlib.raster_hdr --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`.
The [farbfeld test](../tests/contracts/stdlib/raster_farbfeld.rv) checks
the exact two bytes for each color and alpha sample. The three readers
must return the same pixels with and without a format hint. Try
`--from-input 0 --cases 8` for every cut inside a farbfeld pixel.

Run `python3 tools/contracts.py stdlib.raster_hdr --stage 2 --from-input 0 --cases 2048`
to check both Radiance RGBE encodings. The [HDR tests](../tests/contracts/stdlib/raster_hdr.rv)
build their own rows and compare the entire RGBA image in both axis
orders and all four directions. They check short packets, repeat counts
that cross the end of a row and malformed resolution lines.

Run `python3 tools/contracts.py stdlib.raster_gif stdlib.raster_pnm stdlib.raster_tiff stdlib.raster_jpeg stdlib.raster_webp stdlib.raster_vp8 --stage 2 --cases 256 --seed 1643137`
for image format boundaries. The [GIF tests](../tests/contracts/stdlib/raster_gif.rv)
reorder palette entries and compare every pixel. In binary Netpbm, a
line break or `#` after the header can be a sample. The TIFF tests
insert a PackBits no-op between two literal runs and check where each
sample lands after rotation. The WebP tests compare color and alpha
separately, including fully transparent pixels.

Run `python3 tools/contracts.py stdlib.raster stdlib.raster_jpeg stdlib.raster_png stdlib.raster_qoi stdlib.raster_svg_input --stage 2 --cases 192 --seed 1292137 --sdk-coverage --timeout 1200 --report build/contracts/raster-review.json`.
Use `build/contracts/test-lab --verify-checks stdlib.raster build/contracts/raster-review.json`
to review all 16 raster functions. The [pixel tests](../tests/contracts/stdlib/raster.rv)
check each destination against the original image. They recompute
alpha-weighted averages for clipped blur windows and partial blocks.
For nearest sampling, replay `0` to test both axes at the width limit
and `7` to test a center exactly between source pixels.

Run `python3 tools/contracts.py stdlib.raster --stage 2 --seed 209036 --cases 256`
to check 32-bit BMP files. The [bitmap property](../tests/contracts/stdlib/raster.rv)
compares the header and each stored BGRA pixel with the original RGBA
image. Changing the sign of the height must reverse the decoded rows.
A partial row, missing pixel block or excessive width must fail.

Run `python3 tools/contracts.py stdlib.raster_pnm stdlib.raster_tga --stage 1 --seed 857545 --cases 256 --sdk-coverage --timeout 1200`
for [Netpbm](../tests/contracts/stdlib/raster_pnm.rv) and
[TGA](../tests/contracts/stdlib/raster_tga.rv). The Netpbm trials compare
packed rows and grayscale bytes against known colors, vary sample depth
and check all six supported PAM tuple types. TGA trials vary the palette
origin, index width, row and column directions and interleave passes.
Compare each packet with the expected bytes, including two matching
pixels on opposite sides of a row boundary.

The [PNG trials](../tests/contracts/stdlib/raster_png.rv) assemble
scanlines, palettes and chunks without using the encoder under test.
They check all seven interlace passes, row padding, split image data
and the exact inflated byte count. A transparent color has to match
before a 16-bit sample is reduced to eight bits. Invalid cases include
corrupt checksums and malformed chunks with valid checksums.

The [texture tests](../tests/contracts/stdlib/texture_planes.rv) compare
RGBA bytes with individual pixels, cropped rectangles, renderer words
and decoded PNGs. They check that an edit leaves the original intact.
Repeat the block checks with
`python3 tools/contracts.py stdlib.raster_png --stage 2 --from-input 0 --cases 3`.
Input 0 stops one byte short of a full block, 1 fills it and 2 starts a
second block. The tests compute expected row data and block lengths
independently for RGB and RGBA. Run `lantern.textures` and `lantern.models`
for PPM samples that start with whitespace or `#`, malformed files and
reuse of a path after a rejected load.

The [kernel PNG checks](../tests/contracts/kernel/png.rv) use the same row code with caller-owned memory. They compare round trips, test independently compressed 16-bit samples and distinguish an invalid filter from a bad checksum. They also check short buffers, overlapping windows and untouched guard bytes.

The [interlaced fixtures](../tests/contracts/kernel/png_chunks.rv)
check every pixel after all seven Adam7 passes. They use packed samples,
nonzero padding, partial palette transparency and transparent colors.
They also test the last legal pixel count, reject a scratch buffer one
byte too short and check malformed chunks with valid checksums.
Run `python3 tools/contracts.py kernel.png kernel.png_chunks kernel.png_deflate --stage 2 --seed 1300137 --cases 384`.

Use `--from-input 0 --cases 32` with `kernel.png_deflate` to move the
sample through 32 buffer offsets. A single grayscale row uses literal
codes from one to 15 bits. The test checks all 64 pixels, the reported
scratch size and rejection of a 255-byte output buffer. A second case checks an empty dynamic
block with just one end marker. Flipping that bit must reject the block
before any pixel is written. Restoring it yields the following stored row.

The [JPEG and WebP kernel checks](../tests/contracts/kernel/photo.rv)
compare libjpeg scan variants, transparent palette colors, a separate
alpha plane and an offset first frame. The three-group WebP sample needs
a larger scratch allocation after reading its entropy map. Check the
advertised retry size, short buffers, overlap and boundary guards with
`python3 tools/contracts.py kernel.photo --stage 2`.

Measure the shared image helpers through the native API with the
following suites. The second command uses the PowerPC64 test setup
described under [Check byte order on PowerPC64](#check-byte-order-on-powerpc64).

```sh
python3 tools/contracts.py kernel.png kernel.png_deflate kernel.photo kernel.photo_color kernel.photo_transform --stage 2 --cases 512 --seed 1250137 --sdk-coverage --timeout 1200
python3 tests/sdk/kernel_byte_order.py kernel.png kernel.png_deflate kernel.photo kernel.photo_color kernel.photo_transform --stage 2 --cases 128 --seed 1250137
```

- [PNG DEFLATE tests](../tests/contracts/kernel/png_deflate.rv) vary stored
  rows and compare a dynamic Huffman stream with a known pixel formula.
  They recalculate the outer CRC so truncated blocks, excess output and
  broken checksums reach the decompressor.
- [JPEG color tests](../tests/contracts/kernel/photo_color.rv) check
  subsampled chroma, all seven lossless predictors and a reversible
  nine-bit color transform. They check the workspace required for a
  padded frame, zero runs at the last coefficient and restart markers
  across both sequential and progressive scans. Replay `0` in
  `test_kernel_photo_scan_limit` to compare 512 and 513 scans. A
  same-length comment in place of an earlier scan brings the file
  back within the limit without moving the final correction.
  The [scan tests](../tests/contracts/kernel/photo_scans.rv)
  check prediction after a restart counter wraps, interleaved RGB,
  reversible RGBA, YCbCr, CMYK and YCCK. For baseline JPEG, replay
  `test_kernel_photo_ink` with inputs 3, 4 and 5 to compare normal CMYK,
  inverted CMYK and neutral YCCK with full intensity. Inputs 0, 1 and 2
  must produce black with opaque alpha. The tests check 9- to 16-bit Huffman
  codes and progressive scans that skip whole bands of coefficients. They
  verify each pixel as a scan refines a horizontal wave and adds a vertical
  one. Separate cases reach −32,768 and 32,767, reject a correction beyond
  the signed range and check all three scan parameters in a sequential image.
  Repeated components, out-of-range samples, zero quantizers and
  short scans must fail.
- [WebP tests](../tests/contracts/kernel/photo_transform.rv) check cropped
  VP8 blocks, packed palette rows, signed color multipliers and the
  fourteen VP8L predictors. Raw and compressed opacity planes must
  agree with the expected filter output without changing RGB. The
  [VP8 grid](../tests/contracts/kernel/photo_grid.rv) compares all 48
  crops with reference checksums from libwebp.

Run both groups on x64 and PowerPC64, or replay the complete crop set
in input order.

```sh
python3 tools/contracts.py kernel.photo kernel.photo_color kernel.photo_transform kernel.photo_grid kernel.photo_scans --stage 2 --seed 1329137 --cases 256 --sdk-coverage --timeout 1200
python3 tests/sdk/kernel_byte_order.py kernel.photo kernel.photo_color kernel.photo_transform kernel.photo_grid kernel.photo_scans --stage 2 --seed 1329137 --cases 256
python3 tools/contracts.py kernel.photo_grid --stage 2 --from-input 0 --cases 48
```

The [QOI trials](../tests/contracts/stdlib/raster_qoi.rv) predict
individual samples from the opcodes, including color differences
that wrap, indexed pixels and repeated runs. Only the payload goes
through the byte mutator. Every accepted edit must produce the declared
dimensions and survive a second encode and decode with identical pixels.

```sh
python3 tools/contracts.py stdlib.raster_dds stdlib.raster_gif stdlib.raster_ico --stage 2 --seed 173611 --cases 1024 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.raster_jpeg stdlib.raster_tiff --stage 2 --seed 740337 --cases 512 --sdk-coverage --timeout 1200
```

The [DDS tests](../tests/contracts/stdlib/raster_dds.rv) read clipped
blocks with known colors and alpha values. They also check both channel
orders, padding and forced opacity for legacy and DX10 rows. A stride
one byte too small and a missing final pixel byte must each fail.
The [GIF tests](../tests/contracts/stdlib/raster_gif.rv) check all four
interlace passes and the transition from an exact palette to weighted
color averages. A two-pixel frame checks the local color table,
transparency across comments and plain text, and clear pixels outside
the frame. The [icon tests](../tests/contracts/stdlib/raster_ico.rv)
compare each bitmap row with its transparency mask across byte and word
boundaries, including a width of 256 encoded as zero. They check
three-byte palettes at 1, 4 and 8 bits per pixel, RGB565 masks inside
or after a bitmap header, and directory entries with competing depths
and dimensions. Use `--from-input 0 --cases 120` with `stdlib.raster_ico`
to include ties, short masks and a damaged entry alongside a valid one.

For predictive JPEG, the [hosted suite](../tests/contracts/stdlib/raster_jpeg.rv)
uses the same RGB source in interleaved and separate scans, at eight and
sixteen bits, and in FFmpeg's nine-bit reversible form. The [kernel
suite](../tests/contracts/kernel/photo.rv) generates complete grayscale
streams and checks the point transform, the sign of each difference and
the special 16-bit category against the source samples.

Run `python3 tools/contracts.py stdlib.raster_jpeg --stage 2 --from-input 0 --cases 126`
to cross the seven predictors with point shifts from zero to eight and
both orders of two restart intervals. Predictions can be negative or
exceed 255 before adding the difference. The tests check every output
byte and reject an extra byte before a restart or the end of a scan.

To check predictive colors, run
`python3 tools/contracts.py stdlib.raster_jpeg --stage 2 --from-input 0 --cases 256`.
The tests build complete one-pixel images. Reversible color must preserve
the original red, green, blue and alpha bytes. Ordinary and inverted
CMYK must give the same pixel. With neutral chroma, YCbCr must produce
gray and YCCK must scale the gray by the black component.

The [JPEG tests](../tests/contracts/stdlib/raster_jpeg.rv) insert comments
in progressive and sequential files, check grayscale ramps and mutate
scan data between a fixed header and the end marker. A second fixture
checks full and half resolution in each direction. The expected green
and blue samples at a block edge are 128, 144, 176 and 192 when the
channel is subsampled.

The reader tests start from a valid gray pixel and damage one marker,
table or scan. Automatic detection and the explicit JPEG reader must
agree on the error. The progressive cases check signed coefficient
limits and the last allowed scan. Each coefficient has its own band.
A valid 512-scan image becomes too long when one more refinement is
inserted. Run `python3 tools/contracts.py stdlib.raster_jpeg --stage 2 --from-input 0 --cases 26`
to try every edit in `test_jpeg_reader_errors`.

The [TIFF tests](../tests/contracts/stdlib/raster_tiff.rv)
check all eight orientations, compressed strips, shared JPEG tables and
BigTIFF tiles. They edit the upper half of 64-bit fields while preserving
the lower half, so accepting a truncated offset fails the test.
The `test_tiff_partial_blocks` trials clip a 16×16 JPEG tile at both
edges and check a final strip with just one row. Replay `0` to check
that an oversized compressed block is rejected before allocating space.
The other trials cover 1-, 2- and 4-bit indices, row padding, palette
lengths, alpha conversion, CMYK and short or overlong PackBits runs.

Use `--from-input 0 --cases 72` with `stdlib.raster_tiff` to check
invalid types and zero counts on 17 directory fields in both byte
orders. The tests call both `decode` and `decode_as`. In
`test_tiff_tile_budgets` a one-row image needs four, eight or sixteen
tiles. Making each tile one pixel narrower forces an extra column.
The tests check the offset and length counts, then the padded pixel
limit. Empty blocks keep the fixture small even at the limit.

Run both WebP suites to check lossless and lossy inputs.

```sh
python3 tools/contracts.py stdlib.raster_webp stdlib.raster_vp8 --stage 2 --seed 275891 --cases 256 --sdk-coverage --timeout 1200
```

The [lossless tests](../tests/contracts/stdlib/raster_webp.rv) assemble
3 × 3 images for all 14 prediction modes and compare all nine pixels
with reference values from `dwebp`. They also vary color multipliers,
palette packing, prefix codes and the length of padded RIFF chunks.
A row ending exactly at the last available bit must decode. Extending
the row by one literal must fail. In this one-row fixture a copy may overlap
its source but must stay inside the decoded image.
Inputs `0`, `1` and `2` exercise matches just below, at and above the
writer's 4,096-pixel limit. No external decoder is needed to run the tests.

The [VP8 tests](../tests/contracts/stdlib/raster_vp8.rv) build four
versions of a generated transparency channel and check the decoded
color and alpha bytes. They place a frame at different positions on a
larger canvas and check every pixel, including the transparent border.
When a changed partition still decodes, its dimensions, byte count
and opaque alpha must agree with the frame header. In
`test_vp8_partitions`, the input selects two, four or eight token
partitions. Each group of 16 rows has a known gray value. The decoder
must resume each partition at the correct position when it returns to
that partition. The tests distinguish a short size table, a short header
and a short partition.

```sh
python3 tools/contracts.py stdlib.raster_webp stdlib.raster_vp8 --stage 2 --cases 256 --seed 1335137 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.raster_vp8 --stage 2 --from-input 0 --cases 21
```

Run all three OpenEXR suites together.

```sh
python3 tools/contracts.py stdlib.raster_exr stdlib.raster_piz stdlib.raster_dwa --stage 2 --seed 567456 --cases 256 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.raster_exr --replay 0
```

The [OpenEXR trials](../tests/contracts/stdlib/raster_exr.rv) check
scanline offsets, individual half-float values, reordered tiles,
multipart files, RLE runs and PXR24 difference planes. Replay `0`
to exercise the full 16-bit PIZ alphabet. The [PIZ and B44 trials](../tests/contracts/stdlib/raster_piz.rv)
move the display window and compare the pixels on both sides of its
boundary. The [DWA trials](../tests/contracts/stdlib/raster_dwa.rv)
check all 130 pixels of a reference frame and reject invalid coding
rules, section sizes and coefficient counts.

Use the [AVIF trials](../tests/contracts/stdlib/raster_avif.rv) to check
item offsets, box sizes, sequence headers and frame lengths. The tests
change RGB and alpha separately and compare the compressed items. Replay
`1` and `2` for wide and tall reference images, or `7` for level changes
through the 16,384-pixel edge limit. Replay `0` takes longer. It checks
both tile lengths on an image large enough to need a sizing pass.

```sh
python3 tools/contracts.py stdlib.raster_avif --stage 2 --replay 0 --timeout 1200
```

To sample the sizing path without the fixed cases, run
`python3 tools/contracts.py stdlib.raster_avif --stage 2 --seed 1393137 --from-draw 0 --cases 96 --sdk-coverage --timeout 2400`.
The case reuses the encoded image across draws. It checks the lengths
and checksums of the left and right tiles separately for color and alpha.
Run `python3 tools/contracts.py stdlib.raster_avif --stage 2 --from-input 2048 --cases 2 --timeout 2400`
to check the top and bottom tiles. Both images contain the same color.
Only the second has an alpha stream.

Check the SVG reader and renderer together.

```sh
python3 tools/contracts.py stdlib.raster_svg stdlib.raster_svg_input stdlib.raster_svg_geometry stdlib.raster_svg_filters stdlib.raster_svg_pixels --stage 2 --cases 256 --seed 734515 --sdk-coverage --timeout 1200
python3 tools/contracts.py stdlib.raster_svg_input stdlib.raster_svg_filters stdlib.raster_svg_pixels --replay 0
```

The [small scenes](../tests/contracts/stdlib/raster_svg.rv) compare
every pixel on an 8 by 4 canvas. Where two opaque shapes overlap inside
one half-opacity group, the result must still have alpha 128. A filter
that shifts the whole shape past an edge must leave the canvas clear.
A missing closing tag and a group that refers back to itself must both
fail before the complete document is decoded again.

The [reader tests](../tests/contracts/stdlib/raster_svg_input.rv)
construct SVGZ members, change XML bytes and distinguish encoded
characters from literal whitespace in IDs. The color test compares
rendered swatches with `color.named()`. Replay `0` to check all 148
names, invalid suffixes and same-length misses. The same input tests 8 MiB
documents and a single extra byte in both raw and compressed form.
The [geometry tests](../tests/contracts/stdlib/raster_svg_geometry.rv)
compare transformed coordinates, gradient colors, reflected control
points and repeated references. Run
`python3 tools/contracts.py stdlib.raster_svg_geometry --stage 2 --from-input 0 --cases 108`
for all nine alignments on wide and tall grids, with `meet`, `slice` and
`none`, each with and without `defer`. Eight distinct colors reveal which
cell covers each output pixel. The dash test checks the offset through
an odd pattern, then checks solid strokes for invalid lengths, all-zero
lists and the first entry beyond the 1,024-length limit.

The arc test compares a path with radii too small to reach its endpoint
against an exact half ellipse. It checks both sweep directions and
keeps pixels outside the selected half transparent. Zero and extremely
small horizontal radii must yield the straight chord.

The mask test intersects a clip path, mask contents and mask region.
It checks the result after translation in both user space and bounding
box units. The nesting test compares one through six nested masks with
a plain rectangle and checks the error returned for a seventh mask.

In `test_svg_paint_order_and_alpha`, compare
both sides of a rectangle edge. The other trials check marker positions,
scaled strokes, clipping rules and the difference between luminance
and alpha masks. Each generated `switch` should render only the first
eligible branch, with percentages relative to the symbol instance.
In `test_svg_object_patterns`, two descriptions of the same pattern
must produce identical pixels. The tests shift the pattern origin
and clip the painted rectangle at the image boundary. Replay `0` in
`test_svg_pattern_limits` to check the thirteenth nested pattern, a
tile one pixel over its surface budget and a width of 16,385.

Run `python3 tools/contracts.py stdlib.raster_svg_filters --stage 2 --from-input 0 --cases 16`
to compare the same color matrix in sRGB and linear light. The trials
also vary the width and height of a rectangle and check fractional
offsets, clipped regions and an empty filter at every output pixel.

The [filter tests](../tests/contracts/stdlib/raster_svg_filters.rv)
check the resulting pixels, including erosion and dilation against
a direct scan of the sample rectangle. Check saturation, hue rotation
and luminance to alpha against integer weights. Matrices with 19 or
21 coefficients leave the input color unchanged. Replay `0` in the
[pixel tests](../tests/contracts/stdlib/raster_svg_pixels.rv) to
check every pair of channel and alpha bytes before the final conversion
back to straight RGBA. This suite also checks curve interpolation and
perpendicular vectors using coordinates with exact binary fractions.

## Check XML events

Run `python3 tools/contracts.py stdlib.xml stdlib.xml_input --stage 2 --cases 128 --seed 882093 --sdk-coverage`.
The file tests share a cursor across a 32 KiB read boundary. They check the
next event after an unterminated reference or invalid UTF-8 in text and end
tags. The element reader accepts fragments, including a complete start tag
with no matching end tag at EOF.

The direct tests feed the same document in one block and in chunks of
1 to 23 bytes. They compare every event and its value with an explicit
list. Delimiters inside quotes, comments and processing instructions in
a document type declaration must stay inside it. A failed read in the
middle of a token must return the original error once and stop reading.

## Check CSV records

```sh
python3 tools/contracts.py stdlib.csv stdlib.csv_records --stage 2 --seed 48167 --cases 1024 --timeout 1200 --sdk-coverage
python3 tools/contracts.py stdlib.csv_records --stage 2 --replay 0
```

Run `python3 tools/contracts.py stdlib.csv_columns --stage 2 --from-input 0 --cases 192 --sdk-coverage`
to check all 192 combinations of four field names, twelve scalar types
and the optional and default flags. The [column test](../tests/contracts/stdlib/csv_columns.rv)
reads the field order from a compiled CSV record. It also runs the
constructor separately to check each field’s name, kind, integer width,
sign and flags. Only this second call counts toward trial coverage.

The [record tests](../tests/contracts/stdlib/csv_records.rv) check all
eight integer widths at their limits and one value beyond, including
the exact record and field reported on failure. They vary column order,
aliases, missing and empty cells, invalid UTF-8 and the quoting policy.
The writer checks compare exact bytes in memory and on disk before
reading the records back. Replay inputs `0`, `1` and `2` place the end of
an escaped row just below, at and just above the 16 KiB block boundary.
The next row must remain intact. Failed writes through a second handle
must close the writer for both handles and leave the previous file
unchanged, even after the writer has flushed a large row to staging.

In `test_csv_buffered_index_output`, a field contains a multibyte
character, a zero byte, an invalid UTF-8 byte, a comma, a quote and a
newline. The test varies the prefix near 8 and 16 KiB. It checks the
exact bytes after quoting, the start of the second row and the record
count. Reading the index must succeed with 24 bytes and fail with 23.

Run `python3 tools/contracts.py stdlib.csv_cursor stdlib.csv_records --stage 2 --cases 256 --seed 1395137`.
In the [cursor tests](../tests/contracts/stdlib/csv_cursor.rv), a failed
refill must discard an unfinished field and report the error once. An
indexed seek can start a new sequence. Replay `0` for a lookup at 64 MiB
and one byte over. Replay `1` for a 4 MiB batch that must stop before
reading the next row. The typed tests read through two handles, switch
between byte and text fields, and check which row follows a failed read.

## Check buffer fills and edits

Run `python3 tools/contracts.py stdlib.buffer --stage 2 --from-input 0 --cases 64`
to check alignment at every power of two that fits in an unsigned word.
Run `python3 tools/contracts.py stdlib.buffer stdlib.packed stdlib.sdl_stream --stage 2 --cases 256 --seed 1643137`
to compare a split replacement with an integer patch, check a writer
before and after its last byte, and repeat a seek on read-only and
writable streams. A write one byte past the fixed capacity must stop
at the end and preserve the original read-only contents.

The [buffer tests](../tests/contracts/stdlib/buffer.rv) move a patch
across a 4,096-byte page. They compare every byte after the edit, check
empty edits at the end and reject a source or destination past it. Both
byte orders must fit exactly in the remaining space after padding.
A failed write must preserve the earlier writer. The tests also branch
from one writer into two byte orders, move overlapping ranges in both
directions and check the maximum output after removing and replacing
different numbers of bytes.

Run `python3 tools/contracts.py stdlib.buffer stdlib.packed --stage 2 --from-input 0 --cases 256`
to include every signed field width. Packed record trials compare writes
to adjoining bit ranges with one write to the full field. They check
the surrounding bits, signed complements and the error location for
overlapping fields.

## Check binary streams

Run `python3 tools/contracts.py stdlib.binary --stage 2 --from-input 0 --cases 256`
to try every possible tenth byte of a 64-bit variable-length integer.
Only `1` finishes a canonical ten-byte encoding. The tests check every
shorter prefix, both byte orders for fixed-width integers, and the first
record delivered when its final byte arrives. They compute the maximum
layout size without allocating that much memory.

Run `python3 tools/contracts.py stdlib.binary --stage 2 --cases 512 --seed 1051537 --sdk-coverage`.
The [binary tests](../tests/contracts/stdlib/binary.rv) split malformed
lengths at every byte and compare the reported offsets in whole and
incremental reads. They check short fields, inconsistent fragment sizes,
the last valid stream offset and errors from custom layouts.
`test_binary_restored_limit` uses a saved header and a limit one byte
below the payload size. The smaller limit must reject the record.
Restoring the original decoder must still return the complete payload.

## Check packed records

```sh
python3 tools/contracts.py stdlib.source stdlib.packed language.packed kernel.records --stage 2 --cases 4096
python3 tools/contracts.py language.packed kernel.records --replay 18446744073709551615
python3 tools/contracts.py stdlib.numeric stdlib.packed stdlib.random \
    stdlib.tokenizer stdlib.hash --stage 2 --seed 1279137 --cases 256 \
    --sdk-coverage --timeout 2400 --report build/contracts/values.json
build/contracts/test-lab --verify-checks stdlib.numeric stdlib.packed \
    stdlib.random stdlib.tokenizer stdlib.hash build/contracts/values.json
```

The [layout tests](../tests/contracts/stdlib/packed.rv) vary signed
widths, array lengths, offsets and fields sharing a byte. Generated
cases compare aligned writes with `buffer.patch`, check the padding
reserved by nested records and verify the combined limit of 32
record definitions, including dependencies. A separate layout accepts 48
fields and another accepts 128 scalar values. Adding one more must fail.
The final legal edit changes byte 127 and leaves byte 128 untouched.

The combined run also checks polynomial identities, weighted draws
against explicit slots, noise at a period of 2³² and digest windows at
the last addressable byte. The [tokenizer tests](../tests/contracts/stdlib/tokenizer.rv)
feed the first byte of a restricted UTF-8 sequence, reject a continuation
and resume from the same prefix with the nearest valid byte.

Run `python3 tools/contracts.py stdlib.tokenizer --stage 2 --cases 256 --seed 1643137`.
The tests truncate serialized dictionaries, split text between tokens
and retry a rejected feed on the same decoder. They check which bytes
each merged token spans. The capacity tests also read generated IDs
from a 65,536-entry vocabulary and inspect the halves of a 4,096-byte
piece in a vocabulary holding 16 MiB of bytes.

The [source tests](../tests/contracts/stdlib/source.rv) check which names
can be used as fields. Replay input `0` to check the last accepted byte
and first rejection at 4 MiB of input, 262,144 tokens and 16 MiB of
rewritten output. Edits count every retained prefix, gap and suffix.
Each input also tests a 256-byte integer, an extra digit, mismatched
delimiters, empty arguments and quoted names next to real identifiers.

The other two suites compile fresh readers and
writers from the [same declaration](../tests/contracts/packed_fixture.rv).
They compare every byte with an [independent calculation](../tests/contracts/packed_reference.rv),
including padding, unclaimed bits and bytes outside the record.

Use `language.packed` for a hosted program and `kernel.records` for a
native buffer. The native test checks that a bad final element cannot
change even the first byte. Use `kernel.packed` for SDL pixel formats.

## Check ELF and archive records

```sh
python3 tools/contracts.py stdlib.elf stdlib.buffer stdlib.pe stdlib.uefi --stage 2 --cases 512 --seed 192389 --sdk-coverage --timeout 1200
```

The [ELF trials](../tests/contracts/stdlib/elf.rv) build 32-bit records
in both byte orders independently of the 64-bit writers. They check the
last four addresses in the 32-bit address space, counts and indices
stored in the null section, and sign extension of relocation addends.
The tests distinguish structural errors from invalid symbol and
relocation records that are checked only on request.
The load tests place two segments in reverse order and check the sorted
plan against a 12-byte budget. They reject overlapping ranges, writable
code, misaligned addresses and entry points in uninitialized data.
The 64-bit tests keep zero-fill sections symbolic, compare REL records
with explicit-addend RELA records and check the last valid offset of
each section. Replay `0` to check 4,096-byte UTF-8 section names
and an executable that would exceed the 128 MiB output limit by one byte.

Archive trials separate padding in a BSD inline name from a leading
zero byte in the member. They also check GNU name offsets and reject
duplicate nonempty name tables, truncated members and malformed names. Replay
`0` to check the 4,096-byte inline name limit. All records stay in memory.

## Check gzip limits

```sh
python3 tools/contracts.py stdlib.compression --stage 2 --cases 512 --seed 823581 --sdk-coverage
python3 tools/contracts.py stdlib.compression --stage 2 --replay 0
```

The [gzip tests](../tests/contracts/stdlib/compression.rv) pack the bits of
dynamic and fixed Huffman blocks directly. They compare decoded bytes
with the input literals, check each output limit and distinguish truncated
streams from invalid codes. The inputs include missing distance codes,
reserved symbols and repeat counts that run past the alphabet.

Replay zero for 65,535-byte names, comments and extra data. One more
byte in the name or comment must return a length error. Other trials
change header and data checksums, alter the recorded size and join two
members so a stored block follows a highly compressed member. The same
output budget applies to both, including when the decoder needs a
larger destination.

## Check ZIP records

```sh
python3 tools/contracts.py stdlib.zip_layout stdlib.compression --stage 2 --cases 512 --seed 175253 --sdk-coverage --timeout 1200
```

The [record tests](../tests/contracts/stdlib/zip_layout.rv) compare each
field with a known offset in local headers, central directory entries
and ZIP64 end records. Synthetic sizes reach the 64-bit limit without
allocating the corresponding files.

The [writer tests](../tests/contracts/stdlib/compression.rv) follow each
directory offset, check names and wrap each compressed body in a gzip
envelope to verify the original bytes, checksum and size. They check
duplicate and invalid names, the 65,535-byte UTF-8 limit, and separate
budgets for input and output.

Run the [reader and library tests](../tests/contracts/stdlib/library_archive.rv)
with the SDK and its shared helpers together.

```sh
python3 tools/contracts.py stdlib.compression stdlib.library_archive stdlib.zip_layout stdlib.digest_bytes stdlib.websocket --stage 2 --cases 128 --seed 404143 --sdk-coverage --timeout 1200
```

These trials build ZIP records directly, including every combination of
ZIP64 size, stored size, offset and disk fields. The reader must return
the original bytes in directory order, even when the records on disk are
in another order. Rejections cover overlapping offsets, short descriptors,
directories on several disks, non-file entries and over-budget output.

The library tests compare the manifest, lockfile, dependency and ordered
file checksums. They also build archives with a valid outer checksum and
missing or stale file checksums. The catalog is checked at 4,096 files
and 128 MiB and one file or byte beyond. The writer needs room for one
more file to hold the checksums. For 4,095 requested files the first read
can start. For 4,096 it must never start. Two archives contain a UTF-8
manifest of 65,536 and 65,537 bytes respectively. The SDK must decompress
both. Only the first can reach the manifest parser.

## Check the shared stream helpers

Run `python3 tools/contracts.py stdlib.io kernel.zstandard --stage 2 --cases 48 --seed 1445137 --sdk-coverage`.
The SDK records calls to the shared read and write loops. The standalone
Zstandard build uses the same loops without recording a second copy.
The Zstandard tests measure the compression code separately.

## Check compression kernels

The [Git response trials](../tests/contracts/kernel/git_http.rv) split
headers and chunk boundaries across reads, pause before the first body
byte, and check for premature EOF and unexpected framing fields. Run
`python3 tools/contracts.py kernel.git_http --stage 2 --cases 256`.

The [zlib trials](../tests/contracts/kernel/git_zlib.rv) split Huffman
tables and overlapping copies across calls, check partial flushes and
leave the next Git object unread. They also compare prefix reads with
the corresponding bytes from a complete DEFLATE block.

Run `make check-codecs` to build the native RustV [Snappy](../tests/programs/formats/snappy.rv)
and [Zstandard](../tests/programs/formats/zstandard.rv) tests. When a `zstd`
command is installed, the test exchanges frames in both directions. The
[stream trials](../tests/contracts/stdlib/codec_streams.rv) compare joined
bytes with decoded frames across skippable markers. They also check the
unwritten byte after each Snappy output and the prefix left by a failed
Zstandard page. Run `python3 tools/contracts.py stdlib.codec_streams --stage 2 --cases 128`.

```sh
python3 tools/contracts.py kernel.git_zlib kernel.snappy kernel.zstandard --stage 2 --cases 1024 --seed 917338 --sdk-coverage
python3 tools/contracts.py kernel.snappy --replay 1
```

The [Snappy trials](../tests/contracts/kernel/snappy.rv) build literal
and copy tags independently of the encoder. They check overlapping
copies, partial lengths, invalid history offsets and the number of
bytes written. Inputs `0` and `1` check the last three-byte literal
length and the first four-byte one using about 48 MiB per trial.
Other inputs check both sides of 64 KiB.

Replay cases 0 through 7 in `kernel.zstandard` to check both symbols of
a two-symbol distribution for literal lengths, offsets and match lengths.
`test_kernel_zstd_sequence_tables` builds the codes by hand, then reuses
all three tables with different literals in the next block. Input 5
copies from four bytes back. Input 13 copies from eight bytes back.
`test_kernel_zstd_invalid_tables` checks the first value past each
alphabet, truncated probability codes, missing tables and invalid
accuracy logs. Each bad block must return error 5 with intact guards.
Replay `0`, `1` and `2` in `test_kernel_zstd_invalid_tables` to check
zero runs that use all the remaining symbols or skip beyond the end.
In both cases the distribution is missing states.

Run `python3 tools/contracts.py kernel.zstandard --stage 2 --from-input 0 --cases 65`
to check payloads of zero through 64 bytes. Each input splits an ascending
byte sequence into two raw blocks. The test compares a complete frame
with one missing the last byte of its checksum and checks the guards
around the output.

Run `python3 tools/contracts.py kernel.zstandard --from-input 0 --cases 48`
to move the start of a 1 KiB window through eight positions.
`test_kernel_zstd_history` checks the decoded bytes after three successive
matches, including copies that overlap their own output. Replay `0` and
`1` for the initial repeated distances of four and eight bytes, or `3`
for a reference exactly one window back. `test_kernel_zstd_match_limits`
checks rejected distances, short and excess offset bits, missing
literals and invalid counts. Each rejection must return error 5.

The [Zstandard trials](../tests/contracts/kernel/zstandard.rv) decode
a frame made by the `zstd` command and compare its content with an
independent byte sequence. They also exercise the streaming and
page interfaces around the 128 KiB block boundary. Modified data can
still be a valid stream. In that case the tests check reported lengths,
input consumption and guard bytes around the buffers.

Run `python3 tools/contracts.py kernel.zstd_literals --stage 2 --from-input 0 --cases 256`
for small [Huffman tables](../tests/contracts/kernel/zstd_literals.rv)
with independently computed entries. Every truncated table must fail.
Replays 6 and 7 move the end marker across a byte boundary. For four
streams, inputs 0 through 6 request six through twelve output bytes.
The last stream can have no payload and still needs its end marker.
An incorrect stream length must leave the bytes beyond the requested
output untouched.
Replay 15 for a 128 KiB raw section and a run of the same length.
The decoder must consume the exact section, leave the following byte
alone and reject a budget one byte too small.

Use **Kernel coverage by function** in Test Lab to inspect these codecs.
The SDK uses standalone codec libraries. The kernel suites compile
the same RustV sources with measurement enabled.

## Compare browser message authentication with the SDK

Run `python3 tools/contracts.py stdlib.web_auth --stage 2 --cases 192`.
The test sends the same generated keys and messages through the native SDK
and a separately compiled copy of the browser adapter. It compares HMAC
tags and derived bytes, then checks that a changed message or a tag with the
wrong length fails verification. The host fixture checks the RustV comparison used by
browser workers. It changes each byte in turn and counts how many words
and trailing bytes the comparison visits.

Add `--sdk-coverage` to record which browser-specific functions ran.
Look for `_browser_equal` and `_browser_words` under `source_only`.
Those calls do not count toward native SDK execution or line coverage.
The result covers those inputs and the host execution of the browser
adapter. It makes no claim about timing behavior or browser performance.

## Check browser adapters and packed pixels

```sh
python3 tools/contracts.py stdlib.web_adapters --stage 2 --from-draw 0 \
    --cases 512 --seed 1518137 --sdk-coverage --timeout 1200
```

This host test selects the browser branches in a private build of the
RustV adapters. It runs without a browser, window or audio device.
Test Lab lists the browser-only functions with a `wasm.` prefix.
The test checks these behaviors for each input.

- Decode a borrowed one-pixel QOI image and reject an incomplete pixel.
  Check both color formatting traits and the missing entropy result.
- Hold the 24 MiB stream budget across clones, then recover exactly the
  charge when the final owner closes. A reservation fills the unused
  part of the budget so each trial needs only a small allocation.
- Compare indexed pixels, clipped copies and textured tiles across RGBA
  bytes and packed ARGB words. Reject short buffers and check both
  dimensions of a rotated image before allocating its output.
- Expand a signed mono WAVE sample to two identical floating-point
  channels. Check the eight-byte destination and a one-byte shortfall.

## Check SDL input and output limits

All eight suites use memory buffers. No display or audio device is required.

```sh
python3 tools/contracts.py stdlib.sdl stdlib.sdl_stream stdlib.sdl_time stdlib.sdl_controls \
    stdlib.sdl_drawing stdlib.sdl_index stdlib.sdl_pixels stdlib.sdl_audio \
    --stage 2 --seed 732951 --cases 512 --sdk-coverage --timeout 1200 --report build/contracts/sdl.json
build/contracts/test-lab --verify-checks stdlib.sdl build/contracts/sdl.json
```

The [stream tests](../tests/contracts/stdlib/sdl_stream.rv) compare each
write with an independently spliced byte buffer. Fixed-width writes must
leave the buffer and cursor untouched if the word would cross the end.
[Clock tests](../tests/contracts/stdlib/sdl_time.rv) check calendar
boundaries, counters and elapsed time. [Controller tests](../tests/contracts/stdlib/sdl_controls.rv)
cover bindings, random rolls, byte checksums and color transfer.

The [drawing tests](../tests/contracts/stdlib/sdl_drawing.rv) check
individual pixels after clipping, copying, scaling and texture mapping.
They calculate vertex colors in both windings. Where two triangles share
an edge, every pixel must receive exactly one layer of translucent ink.
[Indexed colors](../tests/contracts/stdlib/sdl_index.rv) and
[pixel layouts](../tests/contracts/stdlib/sdl_pixels.rv) exercise
non-byte-aligned rows, padded strides and odd-sized video planes.
Replay `0` for the drawing batch and mesh limits.

The [audio tests](../tests/contracts/stdlib/sdl_audio.rv) check byte
order, complete sample frames, channel maps, WAVE headers and streaming
buffer limits in memory. They compare PCM and float bytes, widen packed
24-bit samples, and decode G.711 and ADPCM blocks against reference values.
An invalid predictor after valid blocks must fail the entire read.
To reproduce the partial-sample check, run
`python3 tools/contracts.py stdlib.sdl_audio --stage 2 --replay 0`.
A one-byte suffix is invalid for a 16-bit sample even at zero gain.

## Check interrupt routing

Run `python3 tools/contracts.py kernel.acpi kernel.clock kernel.fault stdlib.uefi --stage 2 --seed 816144 --cases 256`.
The [ACPI cases](../tests/contracts/kernel/acpi.rv) vary trigger mode,
polarity and the signal number, then recalculate table checksums. They
reject competing routes, reserved encodings and out-of-range selectors.
Two-bank tests vary capacities and processor IDs, probe every pin, and
reject gaps, aliases and stale slots. Use [the dual-controller probe](kernels.md#check-a-machine-with-two-controllers)
for independent readback against paused QEMU hardware.
The [paging checks](../tests/contracts/kernel/fault.rv) walk both device
pages, their neighbours and guarded stacks. The [loader cases](../tests/contracts/stdlib/uefi.rv)
resolve every vector in the image and inspect the acknowledgement
sequence for each controller.

Run the [QEMU checks](kernels.md#route-interrupts-through-the-io-apic)
to exercise actual delivery in a disposable guest. The timer-only image
uses the firmware mappings. The keyboard image switches to guarded
tables, receives a key and resumes the timer.

## Check native and SDL kernels

The [SDL module tests](../tests/contracts/stdlib/sdl.rv) exercise all 73
public calls. They compare streamed and whole-buffer conversions, direct
and indexed pixels, independent drawing operations, clocks and shared
stream cursors. They use memory buffers and never open a device.

Run `python3 tools/contracts.py stdlib.sdl --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 1800`
to check all 73 calls in the adapter suite alone. Trials compare UTC
dates with midnight, swap stereo channels twice, check full-volume
mixing against clipped sample sums, repack RGB565 words and choose the
first matching palette entry. In Test Lab use **Case gaps** to check
whether any call ran only during setup.

```sh
python3 tools/contracts.py kernel --stage 2 --cases 1024
python3 tools/contracts.py kernel.boot --replay 18446744073709551615
```

To check every native and SDL kernel function in Test Lab, write a new
measured report and verify it against the current catalog.

```sh
python3 tools/contracts.py kernel --stage 2 --sdk-coverage --cases 256 --seed 1295137 --timeout 1200 --report build/contracts/kernel-review.json
build/contracts/test-lab --verify-checks kernel build/contracts/kernel-review.json
```

The checks include [stale heap handles](../tests/contracts/kernel/heap.rv),
[work queue tickets](../tests/contracts/kernel/work.rv), [buffer capacities](../tests/contracts/kernel/io.rv)
and [image row bounds](../tests/contracts/kernel/surface.rv). The
[packed record](../tests/contracts/kernel/records.rv) and
[typed region](../tests/contracts/kernel/typed.rv) tests exercise language
operations directly. They have their own test results in **Suites**.
A kernel function can pass its named checks while some of its branches
remain untested. Review those separately under **Kernel coverage by function**.

To check [VirtIO reads](../tests/contracts/kernel/virtio.rv) through a
ring index wrap, run the following command. The tests compare the queue
before and after rejected requests and check the boundary between sector
numbers and exit codes.

```sh
python3 tools/contracts.py kernel.virtio --stage 2 --seed 1316137 --cases 384 --sdk-coverage --timeout 1200
```

### Check byte order on PowerPC64

On Linux, install QEMU user-mode emulation with `qemu-ppc64` on the
search path and the `powerpc64-unknown-linux-musl` standard library for
your Rust toolchain. For a rustup installation use
`rustup target add powerpc64-unknown-linux-musl`.

```sh
python3 tests/sdk/kernel_byte_order.py --stage 2 --cases 128 --seed 1154137
python3 tests/sdk/kernel_byte_order.py kernel.ata kernel.partitions kernel.fat kernel.fault --replay 0
python3 tests/sdk/kernel_byte_order.py kernel.virtio --stage 2 --cases 256 --seed 1324137
```

The [big-endian check](../tests/sdk/kernel_byte_order.py) runs the same
RustV properties and edge inputs as the host. The compiler and record
generator run locally. Only the statically linked test adapter runs under
QEMU. Use `--emulator` for a different path to QEMU or `--sysroot` for
a separate Rust sysroot containing the PowerPC64 target libraries.

`test_kernel_mbr_raw_fields` and `test_kernel_ata_sector_bytes` read
literal byte sequences at varying alignments. Disk and x64 records stay
little-endian on both targets. SDL native pixel formats and private
scratch storage follow the executing machine. Some interfaces, including
the EFI boot handoff, require a little-endian host. Keep the host runs
for those paths.

### Check SDL inputs and WAVE streams

Use the SDL groups to check input handling, text, file names and rendering
without starting a window or opening devices.

Run `python3 tools/contracts.py kernel.console kernel.samples --stage 2 --cases 512 --seed 1473137 --from-draw 0`.
The [sample tests](../tests/contracts/kernel/samples.rv) expand signed
16-bit PCM in place, then contract it in the same buffer. They check
every sample, including the two limits, and the unused bytes following
the shorter output. Other trials cover signed bytes, clipped 32-bit
outputs, half steps and transfers missing their last byte.

The [console tests](../tests/contracts/kernel/console.rv) split a UTF-8
symbol across two writes. They compare the resulting pixels with
reference rows at two scales. Replay inputs 0 through 55 to cover
all 14 symbols at both scales, including the micro sign, Greek mu
and the four arrow directions.

Run `python3 tools/contracts.py kernel.resampling kernel.packed --stage 2 --cases 1024 --seed 1482137`.
The audio tests compare both stereo channels with the original signed
mono samples at equal rates. At twice the sample rate, they start
at each valid half-frame offset and compare the output from a cached
filter with the corresponding part of the whole clip. The [packed pixel tests](../tests/contracts/kernel/packed.rv)
check where alpha and unused bytes go on odd and even rows. Short
buffers must leave the destination unchanged. Each input also checks
all four color and alpha tint settings across seven integer copy and
blend modes. In multiply mode the generated blitter rounds down each
product separately. The general blitter rounds down the sum. Replay
`0` to see both rules applied to the same four pixels. The generated
path must also preserve the destination when blend flags conflict.

Run `python3 tools/contracts.py kernel.frames --stage 2 --seed 1537137 --cases 512`.
The [frame checks](../tests/contracts/kernel/frames.rv) vary widths from
1 to 8 and heights from 1 to 33. They reject an extra or missing video
byte before any write. For odd sizes they check the final pair of chroma
samples. Grayscale must survive a change between full-range BT.601 and
BT.709. The HDR check changes the six padding bits in each P010 word
and verifies the three ten-bit output channels.

Run `python3 tools/contracts.py kernel.frames --stage 2 --cases 512 --seed 1576137`
to check the RGB converters. The tests reject one byte too few or too many
on either side and check that unknown formats and transfer functions leave
the destination untouched. For RGB565 they calculate each packed word and
expand the high bits back into the low bits of each channel. Identical
formats must preserve NaN payloads, infinities, signed zero and the spare
byte of XRGB. For black pixels, alpha must survive the trip from sRGB to
HDR10 and back even when the format moves it to another byte.

Run `python3 tools/contracts.py kernel.presentation --stage 2 --seed 1616137 --cases 1024`
for [rotation tests](../tests/contracts/kernel/presentation.rv).
The quarter-turn test follows every source pixel through the flips
and turns, including the last byte of a row with no trailing padding.
It checks short input and output buffers before comparing the pixels.
The nearest-sample test rotates a seven-by-seven grid into a larger
square and checks the untouched corners as well as the sampled colors.

Run `python3 tools/contracts.py kernel.scale --stage 2 --seed 1627137 --cases 512`
to check [image scaling](../tests/contracts/kernel/scale.rv). The tests
compare every byte of the scaled pixels and verify that row padding
stays intact. They also check both input and output sizes one byte
below the minimum. At 190× zoom, fixed-point rounding delays the first
color change by one pixel. The tests check 189× and 191× as well.

Run `python3 tools/contracts.py kernel.render --stage 2 --seed 1539137 --cases 1024`.
The [sprite trials](../tests/contracts/kernel/render.rv) check all seven
blend modes with the exact visible pixel budget and one pixel less.
Replay `0` for a negative half-pixel position and `12` for the last
column. A sprite outside the frame should produce an empty plan with
no error. A rejected sprite must also clear its crop, window and tint.

Run `python3 tools/contracts.py kernel.samples kernel.resampling --stage 2 --cases 512 --seed 312561`.
The [downmix test](../tests/contracts/kernel/samples.rv) checks each stereo
channel against a wider calculation. The [resampling test](../tests/contracts/kernel/resampling.rv)
sends a pulse train through one of up to eight channels. It compares scalar
and NEON accumulation, checks the fractional phase and requires silence in
every other channel. Both exercise portable kernels on the host. Run the
native ARM64 SDL tests separately to check selection of these paths.

Run `python3 tools/contracts.py kernel.wave --stage 2 --cases 1024 --seed 1128177`.
The [WAVE trials](../tests/contracts/kernel/wave.rv) feed one header at a
time, vary the available byte count and check the requested file position.
They check padding after an odd chunk and distinguish a missing frame count
from a count of zero. The ADPCM cases count whole frames in partial blocks
and check that guard bytes beyond the destination stay unchanged.
Replay `0` in `test_kernel_wave_format_errors` for zero channels or `11`
for a block declaring more frames than it can hold.

`test_kernel_wave_seek_limits` starts a stream close to the largest
signed 64-bit file offset. With input `4` only three bytes remain after
the RIFF header. The reader must return a terminal range error before it
requests the four-byte WAVE tag. Input `5` leaves exactly four bytes,
and input `13` also leaves room for the next eight-byte chunk header.

```sh
python3 tools/contracts.py kernel.sdl_policy kernel.sdl_devices kernel.sdl_paths kernel.sdl_text kernel.sdl_graphics --stage 2 --cases 1024 --seed 892747
```

The [text tests](../tests/contracts/kernel/sdl_text.rv) compare aligned
substring searches with an exhaustive scan and check partial Unicode
writes. Replay `0` in `kernel.sdl_text` to exercise every page of the
Unicode 15.1 default case-folding table that changes a character.
The [graphics tests](../tests/contracts/kernel/sdl_graphics.rv)
distinguish SDL's 32-bit texture queries from checked transfer sizes.
They compare each panel pixel with a separate coordinate calculation
and check row padding and both ends of the output buffer.

Run `python3 tools/contracts.py kernel.render --stage 2 --cases 4096 --seed 1023157`
for the [batch renderer](../tests/contracts/kernel/render.rv). It checks
seven named blend modes, half-pixel rounding, non-finite coordinates
and the exact cost of clipped lines and rectangles. Overlapping boxes
count each write, including the second one to the same pixel.
Rejected batches must leave every destination byte untouched.

Run `python3 tools/contracts.py kernel.drawing --stage 2 --cases 4096 --seed 1023157`.
The [drawing tests](../tests/contracts/kernel/drawing.rv) compare each channel
of RGBA and RGB565 pixels after one and two writes. They also check short
buffers, unsupported formats, row padding and clipped or repeated endpoints.
Use `--replay 0` to check all 2,401 ordered pairs of endpoints on a 7×7 grid.
The reference rounds the exact position at each step along the longer axis,
including ties in both directions.

Run `python3 tools/contracts.py kernel.rle --stage 2 --cases 4096 --seed 932471`
for SDL sprites. The tests compute each red, green and blue channel
separately, compare the packed 16-bit pixels and verify both transparent
gaps and row padding. They also truncate the output buffer, change row
offsets and run lengths, and check that validation rejects a malformed
row before painting any pixels.

Run `python3 tools/contracts.py kernel.blit kernel.blit_bounds kernel.color --stage 2 --cases 1024 --seed 687301`.
The [conversion tests](../tests/contracts/kernel/blit.rv) compare channel
order and values in 18 array formats and four packed 10-bit formats.
They compute the expected blend using integer fractions before comparing
the floating-point output. The [bounds tests](../tests/contracts/kernel/blit_bounds.rv)
check the sRGB table at 255, 256 and 257 pixels, a palette cache at
2,047 and 2,048 bytes, HDR transfer and malformed format records.
Rejected formats must leave output and cache bytes untouched.

Run `python3 tools/contracts.py kernel.blit kernel.synth --stage 2 --from-input 0 --cases 256`
to check all 32 SDL feature combinations with eight sets of RLE hints.
The trials distinguish an unsupported pixel format, a missing palette
and a usable fallback. The same run checks pitch spelling against
integer key numbers for all seven letters in octaves 0 through 8.
The parser must reject letters outside A through G, invalid accidentals
and inputs with high bits set.

```sh
python3 tools/contracts.py kernel.video kernel.alpha kernel.bmp --stage 2 --seed 471179 --cases 1024
```

Replay `0` in the [video tests](../tests/contracts/kernel/video.rv)
for all 64 pairs of planar, interleaved, packed and P010 formats.
The reference assigns channel values by coordinate. It checks the last
pair on odd rows, vertical chroma averaging and every byte of padding.
The same replay checks all 55 combinations of five color spaces
and eleven RGB layouts in `test_kernel_video_colors`. Generated frames
vary the stride, luma and chroma. The decoder must preserve padding
between rows and leave the entire output untouched when the source or
destination is one byte short. P010 samples use the upper ten bits
of each word. Changes to the low six bits must leave the colors intact.

Run `python3 tools/contracts.py kernel.video --stage 2 --from-input 0 --cases 3`
to encode red, green and blue squares as NV12. Each trial compares the
luma and both chroma values in five color spaces. With either buffer one
byte short, the conversion must fail and leave the output untouched.

Replay `0` in `kernel.video` to patch a crop starting at (1, 1) in
all eight layouts. The reference updates each pixel and the chroma
samples it shares. The rest of the frame, including row padding, must
stay unchanged. The [packed tests](../tests/contracts/kernel/packed.rv)
copy RGB565 rows in reverse order. They skip a pixel that matches
the color key and copy a neighbor that differs by one bit.

```sh
python3 tools/contracts.py kernel.video kernel.packed --stage 2 --cases 512 --seed 1468137 --from-draw 0
```

The [alpha tests](../tests/contracts/kernel/alpha.rv) check channel
rounding, color keys and palette remapping with reversed source rows.
The [BMP tests](../tests/contracts/kernel/bmp.rv) check short headers,
overlapping masks, invalid dimensions and both 4-bit and 8-bit compressed
rows. Replay `0` and `1` for maximum-length literal packets. For a
packed row with a missing palette entry, the decoder must stop before
writing the affected pixel or any later byte.

Use `python3 tools/contracts.py kernel.checksum kernel.blocks --stage 2 --seed 623901 --cases 2048`
to test the exported Adler-32 and CRC-32 slice functions and their native
implementations. The [slice tests](../tests/contracts/kernel/checksum.rv)
check published vectors, empty chunks, 64-bit starting values and splits
at arbitrary byte boundaries. They accumulate Adler-32 one byte at a time
and compare CRC-32 with the separate SDL implementation.

Select **Kernels** in Test Lab to review these suites. Each test is a
RustV slice function. The runner compiles the selected tests with
`emit-sync --slices` and runs each case in its own process. The
[native RustV adapter](../tests/contracts/kernel_host.rv) supplies fresh
storage, checks both ends of each writable buffer and reports the failing
input. A test can use byte, u32, f32 or f64 buffers. The workspace and
diagnostic buffer have separate guards. The tests need no display,
audio device or firmware.

Run `python3 tools/contracts.py kernel.fields kernel.typed --stage 2 --from-input 0 --cases 513`
to exercise all 513 byte input lengths, including an empty buffer and
a partial last word. The [input generator](../tests/contracts/kernel_support.rv)
writes the least significant byte first on every host. A short destination
must remain unchanged.

Run `python3 tools/contracts.py stdlib.uefi --stage 2 --cases 256 --seed 967973 --sdk-coverage --timeout 1200`.
Compare a linked object with an archive containing unrelated members
and a local function of the same name. The linker must select the
global function. Replay `0` to check a 255-byte UTF-8 entry name and
a zero-fill section that exceeds the image budget. The tests read
relocations in the resulting PE file without booting the image.
A second set varies one ELF field at a time, including relocation
targets at the first absent section and at the largest 32-bit index.

Use `python3 tools/contracts.py stdlib.uefi kernel.fault --stage 2 --cases 512 --seed 120119`
to check firmware symbol tables. The [linker tests](../tests/contracts/stdlib/uefi.rv)
compare binary search with a scan of the expected function ranges.
They verify the offsets, label lengths, line numbers and padding in the
generated image. Replay `0` for the 16,384-declaration limit. The
[fault tests](../tests/contracts/kernel/fault.rv) read the records from
memory without starting a virtual machine.

The [audio tests](../tests/contracts/kernel/channels.rv) play a single
impulse into each input channel of a memory buffer. They check which
speakers receive the signal for all 64 pairs of layouts from mono to
eight channels. They then predict the mixed samples of a generated frame
and compare the result when source, destination and scratch share storage.
The mixer must leave the output and scratch buffers untouched when
the input and output layouts are identical or the requested layout
has nine channels. The test tries all four settings of the two
arithmetic flags.

The same frames go through the RustV ARM64 mixer on every host. For
the 4.1 to quad conversion, the last two frames use 0.75 on the right
and −0.75 on the bass channel. Rounding the bass product first changes
the last bit of the result. The test checks that bit for both frames
with separate buffers and again with a shared buffer.

Separate checks cover exact output lengths, invalid maps, silent speakers
and a scratch buffer one byte too short. Run
`python3 tools/contracts.py kernel.channels kernel.samples --stage 2 --seed 317582 --cases 1024`.

The [pixel format tests](../tests/contracts/kernel/masks.rv) use the
letters and widths in each of 29 names to calculate its channel masks.
For example, the red field in `bgra5551` has five bits starting above
the alpha bit. Independent pixel and color inputs check expansion and
packing separately. Other cases cover byte-order aliases, float arrays,
palette changes, invalid widths, short buffers and unaligned writes.
Run `python3 tools/contracts.py kernel.masks kernel.formats kernel.frames --stage 2 --seed 7844581 --cases 1024`.

The [frame tests](../tests/contracts/kernel/frames.rv) generate RGB and
4:2:0 patches and check every destination byte. They cover short final
rows, odd origins, separate bottom-up planes and incomplete uploads
that must leave the destination unchanged. The
[color tests](../tests/contracts/kernel/color.rv) reconstruct samples
from luma weights and the full and limited code ranges. The
[pointer tests](../tests/contracts/kernel/pointer.rv) follow stylus
contact through hover, pressure, button changes and deferred departure.

```sh
python3 tools/contracts.py kernel.color kernel.pointer kernel.frames --stage 2 --seed 1177137 --cases 1024 --sdk-coverage --timeout 1200
```

The [event tests](../tests/contracts/kernel/events.rv) check the categories
of all 106 standard SDL event codes, adjacent gaps, user events, polling
and window state changes. The [control tests](../tests/contracts/kernel/controls.rv)
cover all 512 scancode positions, keypad translation, modifier lookup
order and all 44 gamepad names. They exercise bindings at the 20-byte and
128-byte field limits, signed axis endpoints, button releases and
partially written rows. Run
`python3 tools/contracts.py kernel.events kernel.controls --stage 2 --seed 82795 --cases 1024`.

The [serial editor model](../tests/contracts/kernel/serial_editor.rv)
keeps one stack of characters on each side of the cursor. Each input
selects 48 edits, including Unicode insertion, movement and deletion.
The model compares the exact text and byte cursor after every key.
An unfinished key or character must leave the visible text unchanged.
The capacity tests check both buffer limits, a multibyte character with
one byte too little room and recovery after cancellation. Run
`python3 tools/contracts.py kernel.serial kernel.serial_editor --stage 2 --seed 91288 --cases 1024`.

The [bit-field tests](../tests/contracts/kernel/fields.rv) check each
changed bit and both neighboring ranges. The [frame tests](../tests/contracts/kernel/frames.rv)
compare an exact workspace with a buffer one byte too short. The
[boot tests](../tests/contracts/kernel/boot.rv) build synthetic memory
maps and check which pages can be allocated. Run
`python3 tools/contracts.py kernel.paging kernel.pages --stage 2` to check
[page table edits](../tests/contracts/kernel/pages.rv), including failed
operations that must preserve the entire table, permission changes and
the unmapped stack guard. These tests exercise the
algorithms through checked slices. Use the platform checks for the host
bindings, hardware interfaces and complete images.

Run `python3 tools/contracts.py kernel.delivery kernel.work kernel.mailbox --cases 1024`
to check [job and mailbox delivery](../tests/contracts/kernel/delivery.rv)
before a wait, during it and after timeout. A repeated signal can wake a
worker once for several messages. The test checks every message's tag,
length, bytes and position and verifies that a stale handle cannot
control a new occupant of a full queue.

Every kernel run measures entry into public native functions and exports
from the SDL, compression, rendering and audio sources. The JSON `kernel` object
reports these entries separately from helpers and from the standard
library inventory. An unselected suite can account for missing entries.

Use `python3 tools/contracts.py kernel --stage 2 --sdk-coverage --cases 256 --timeout 720`
for line and branch counts. Expand **Kernel coverage by function** in
Test Lab and search for `native_fields.rv` or `stdlib/sdl/src/`.
The JSON `kernel_coverage` section has the same fields as `sdk_coverage`.
All kernel calls run inside input trials. Shared files can also appear
in the SDK section, with independent results.

The compiler embeds RustV native helpers when it is built. The runner
compares them with the frozen sources before executing a kernel test.
If they differ, run `make compiler build/rustv2` and repeat the test.
The same rebuild updates older compilers that lack this check.

## Check Lantern without a display

Run `python3 tools/contracts.py lantern.clock lantern.textures lantern.timelines --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
The clock trials check the last valid beat before overflow, including a
step of 1,024 beats. Texture trials vary which pixel returns a value
outside the RGBA range and verify that the original pixels are intact.
The animation tests queue a second clip and check which frame appears
when a later choice replaces it.

Run `python3 tools/contracts.py lantern.movement lantern.collision lantern.terrain lantern.projection lantern.vectors lantern.routes --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
The moving rectangle must stop after eight contacts and return the
unused time. The same trials reject negative durations and a bad
second wall. A reflection with a tiny nonzero horizontal normal
must flip only the horizontal velocity. A zero normal leaves both
components unchanged. Screen picks exclude the right and bottom edges,
and an incomplete grid row must never yield a path.

Run `python3 tools/contracts.py lantern.particles --stage 2 --from-draw 0 --cases 512 --seed 1499137`
to check spark counts and radii, particle colors and clock limits. The
[particle tests](../tests/contracts/lantern/particles.rv) check both the
head and tail against the canvas bounds, including a particle that
returns to the edge while its tail is still outside.

For [scrollable forms](api/ui.md#scroll-a-form), run
`python3 tools/contracts.py stdlib.ui stdlib.ui_view --stage 2 --seed 318629 --cases 1024`.
The [pane tests](../tests/contracts/stdlib/ui_view.rv) check how much
wheel movement reaches a parent, where a scrollbar thumb lands, and
whether returning to the grab point restores the exact original offset.
They also check disabled controls, replacement by name, the smallest
scrollable size, and the limits of 128 panes and 64-bit coordinates.

Run `python3 tools/contracts.py stdlib.ui --stage 2 --from-input 0 --cases 342`
to place a menu at each possible anchor height on the test desktop.
The test holds the first command down and compares releases from
the same state. A plain release chooses the command. Adding Tab or
Shift+Tab dismisses it and moves focus forward or backward. Escape keeps focus
in place. A release on the right edge only drops capture, while a
new press there closes the menu.

Run `python3 tools/contracts.py stdlib.datagrid stdlib.ui_canvas --stage 2 --cases 256 --seed 1643137`
for [grid](../tests/contracts/stdlib/datagrid.rv) and canvas boundaries.
The grid tests release the pointer just outside a header and beyond
the scrollbar. They also check that shrinking a table removes the
active cell when its row disappears. In the canvas tests a split pane
must fit both minimum sizes and the divider, reject one pixel less
and restore the original position when resized back.

Run `python3 tools/contracts.py stdlib.ui_canvas --stage 2 --seed 428651 --cases 2048`
to check aspect ratios and pointer positions after resizing. The
[canvas tests](../tests/contracts/stdlib/ui_canvas.rv) center a source
pixel, change the window and check that it still lands under the
pointer. They also check the last legal screen column and reject a
window that would wrap past it.

Run `python3 tools/contracts.py stdlib.ui_canvas --stage 2 --seed 1196137 --cases 1024`
for keyboard and drag sequences. Each shifted arrow should move as far as
16 single steps, stopping at an edge or a pane minimum. Escape should
restore the position before the drag. A lost button state ends the drag
at the last observed position. Zooming outside the image should use its
midpoint even at the largest screen coordinate.

Run the `lantern` area to check the RustV module built from
`core/lantern/lantern.rv`, `core/lantern/lantern_*.rv` and `core/lantern/texture_pixel.rv`. The
[movement tests](../tests/contracts/lantern/movement.rv) compare a
reflected path with the distance traveled across a row of rooms.
The [terrain tests](../tests/contracts/lantern/terrain.rv) check both
crossings of a ridge and the endpoints of a ray.

```sh
python3 tools/contracts.py lantern.routes lantern.movement --seed 314 --cases 1024
python3 tools/contracts.py lantern.models lantern.textures --replay 18446744073709551615
python3 tools/contracts.py lantern --stage 2 --measure-stdlib
```

The [model](../tests/contracts/lantern/models.rv) and
[texture](../tests/contracts/lantern/textures.rv) suites build their
own triangle, palettes, PNG and PPM files in temporary storage. The PPM
test writes the same generated image in plain and binary formats and
compares dimensions, channel order and opaque alpha at every pixel.
Invalid pixel and vertex access must stop a child process with the expected
diagnostic. The asset guard test also truncates a generated GLB or changes
one bit of a PNG signature. After the child rejects the file, the parent
writes valid files at the same paths, loads both and checks every color
channel of the embedded and standalone textures.

Run `python3 tools/contracts.py lantern --stage 2 --cases 96 --seed 1294137 --sdk-coverage --timeout 1200 --report build/contracts/lantern-review.json`
to measure every Lantern suite. Use `build/contracts/test-lab --verify-checks lantern build/contracts/lantern-review.json`
to match the 127 functions against named checks. The JSON `lantern_exports` count comes from the core module.
With measurement enabled, `lantern` reports its executed functions and
missing names. These tests require no window or downloaded assets.
The optional engine bindings under `native/lantern` are separate.

## Check binary models

```sh
python3 tools/contracts.py stdlib.glb --stage 2 --from-input 0 --cases 12
python3 tools/contracts.py stdlib.glb --stage 2 --seed 1643137 --cases 256
```

The first command covers each combination of index width and padding.
Run `python3 tools/contracts.py language.callbacks compiler.calls --stage 2 --replay 7`
to compare a declared function with a local closure of the same name.
A bare callback argument picks the declaration. Parentheses select the
stored value. A callback parameter takes precedence inside its own function.

The [GLB tests](../tests/contracts/stdlib/glb.rv) build a triangle with
interleaved positions, texture coordinates and colors. They compare
position bits, normalized samples and the byte range of the embedded
image. Invalid indices and image ranges that include an extra byte
must fail. The second command also checks full-width inputs, including
the last representable eight-byte range. The declaration tests rebuild
chunk sizes after each edit so a broken length cannot mask an incorrect
index, a missing field or the wrong JSON type.

## Measure the standard library

```sh
make check-contracts CONTRACT_FLAGS=--measure-stdlib
python3 tools/contracts.py stdlib.bytes --stage 2 --measure-stdlib
```

The first command checks the entire inventory and updates the offline
report. The second measures just the selected suite. Both use a native
source build with the locked dependencies from the SDK build. The runner
uses the stage 0 compiler and the build recipes to generate the measured
modules from the run’s source copy. This includes edits that leave the
function signatures unchanged. It adds entry counters to these modules
under `build/contracts/probe`. The normal SDK stays unchanged. The first run
can use several gigabytes of disk space. Later runs reuse the Cargo cache.
Each run copies its compiled dependencies before testing, so a second
build can replace its own artifacts while the first run finishes.

### Inspect SDK lines and branches

```sh
python3 tools/contracts.py stdlib.ui_view --stage 2 --sdk-coverage --replay 255
make check-contracts CONTRACT_FLAGS="--require-all --sdk-coverage"
```

The first command measures one input. The second saves a full offline
report. Expand **SDK coverage by function**, search for `ui.view_scroll`
or `ui_view.rv`, and open **Show coverage gaps** on a partial result.
Check the source location and the outcome that was missed. Choose the
function name to find related tests and copy a command to rerun them.

`--sdk-coverage` includes `--measure-stdlib`. The JSON `sdk_coverage`
object contains totals and a `functions` list. Each entry reports the
executable lines and outcomes of `if`, `?` and `match`. Check `hit` and
`taken` for the run as a whole and `trial_lines` and `trial_taken`
for the portion reached during input trials. The measured SDK writes
trial markers directly to stderr so logging an input cannot start a
worker that would appear in that input's results. Actual background
work can still run across a trial boundary. Several probes on the
same source line count as one line. Repeated calls and embedded copies
of a module also count once.

These figures cover RustV code in the measured native SDK and Lantern.
A platform helper may be exercised only by a separate source test and
still appear untouched in the SDK. Kernel tests also run separately.

Try `python3 tools/contracts.py stdlib.regex_budget --stage 2 --sdk-coverage --seed 678124`.
Expand **Direct source coverage by function** and search for
`core/regex/regex_rewrite.rv/_rewrite`. Selecting that function shows the
results for both builds. The separate test program can pass a byte
budget directly to the replacement engine. It can reach outcomes
that the public native API cannot request.

The optional JSON `direct_coverage` object has the same fields as
`sdk_coverage`. It covers only the source files or fragments linked
into the selected test programs, excluding test fixtures. A helper
can appear in both builds, so adding their counts would overstate
coverage. Gaps in SDK, direct source or kernel line and branch counts
do not fail `--require-all`. The
full check still requires the compiler lines and outcomes, body
entries and named calls described below.

### Interpret function entries

Each hit means a test entered that function at least once, directly or
through another function. The report separates tracked public entries from
additional bodies such as internal helpers and platform-specific code.
A focused run still compares hits with the full inventory. Unselected
modules normally appear among the missing names.

In a JSON report, each measured case has a `hits` list under
`suites[].results`. With `--measure-stdlib`, `trial_hits` lists the
subset entered during at least one input trial. By default that includes
the 22 boundary values and the generated inputs. A range only counts its
selected draws and a replay only counts the requested input.
The runner matches compiler and directly linked source lines to their
enclosing functions and checks the per-test
counts against [LCOV](toolchain.md#measure-line-coverage). A missing or
inconsistent count fails the batch. A function can appear in several
cases and contributes once to the corresponding total.

Expand **RustV functions reached** to review coverage by source. This
count includes private helpers and methods, such as the default
`Writer.flush` and the separate `Output.flush` file operation. A trait
requirement without a body adds no entry. The runner scans RustV files
under `core`, `stdlib` and `compiler` independently of the build lists.
In the JSON `sources` object, `unassigned` lists bodies without probes,
`missing` lists probed bodies no selected test reached and `examples_only`
lists bodies reached only outside input trials. The `trial_executed`
count excludes setup, final assertions outside a trial and fixed examples.
Trial coverage records the union of hits across inputs. Use a single
`--replay` to see what one input reaches. Older reports without
`trial_executed` distinguish whole test cases only.

If two native functions in the same file have the same name, the report
can include their module paths. For example, `json.parse` and `glb.parse`
in the GLB adapter have separate counts. A call to one earns no credit
for the other. Indented implementations also show the receiver name,
so a comparison with an older report can show a renamed method.

Some native adapters record function entry without finer locations.
Test Lab matches a public package name such as `directory_reader.open` to an
entry when the report records a hit and lists the call and its package
source. A package listed only as an input gets no credit.
The note under the bars gives their count. They contribute to
**RustV functions reached** and stay out of the line, outcome and
complete-function totals.

When every function has measurements, **Input trial coverage** shows
the lines and branch outcomes reached during trials. The last bar counts
functions where trials reached every measured line and outcome. A shared
function can reach one branch in an SDK test and another in a direct
test. This view counts each location once. Use the separate target views
to check what each copy did. Older reports with ambiguous branch locations
can show just the line count.

The JSON `trial_calls` object counts distinct entries listed by the
selected suites. Each suite’s `references` map lists source locations by
test case. The runner follows names of local helpers, including callbacks
passed as arguments. An entry counts when a test references it and
reaches it during an input trial. Another test in the same suite can
reach the same entry without satisfying that requirement.

An optimized read can skip a function body. For example, the compiler can lower
`bytes.len(data)` to a direct buffer read. The bytes suite also measures
`bytes.len` on a newly joined buffer to exercise the SDK entry.

A function shared across targets counts once here. For example, both the standard
library and the boot kernel must run the shared CPIO reader. In new reports,
`sources.targets` maps a source name in `missing`, `examples_only` or
`shared` to the probe names used for test lookup. When the only probe
has the same name as the source, the report omits that mapping.

Some test programs also link library source files directly. Suites
that share such a file run in the same test program. This keeps one
set of coverage counters for the shared code. For example, the
standalone adapters and regular expression tests both use the UTF-8
decoder. To check both, run

```sh
python3 tools/contracts.py stdlib.adapters stdlib.regex_budget --stage 2 --seed 1166137 --cases 128 --sdk-coverage
```

The [playback checks](../tests/contracts/stdlib/playback.rv) use an
[in-memory device](../tests/contracts/playback_host.rv) and the
[platform checks](../tests/contracts/stdlib/platform.rv) provide a
directory in memory. They can exercise Windows path rules on
Linux and check sample conversion without playing sound. The
[temporary-file checks](../tests/contracts/stdlib/identity.rv) simulate
collisions, failed opens and replacement between publication attempts
through a [local host module](../tests/contracts/identity_host.rv).
The [palette checks](../tests/contracts/stdlib/palette.rv) compare a
proposed color change with a full search for the closest pair. The
[watcher checks](../tests/contracts/stdlib/fs.rv) compare directory
coverage with a tree model. The [queue tests](../tests/contracts/stdlib/watch_queue.rv)
compare individual and coalesced reads with a FIFO. Replay `0`, `1`, `2`
or `3` in `test_watch_queue_sequences` to start with 255 through 258
events. Later bursts mix both readers with repeated overflows. A full
queue must request a rescan without building the discarded event.

The [snapshot tests](../tests/contracts/stdlib/watch_snapshot.rv) mix
modifications and renames. Use `--replay 2` for exactly 256 edits and
`--replay 3` for a single rescan in place of 257 edits. The platform
fixtures split a Linux event batch around removal of a watched tree,
change nested macOS registrations and truncate the second name in a
Windows rename. These simulations run on every host.

Run `python3 tools/contracts.py stdlib.bsd_watch --stage 2 --from-input 0 --cases 49`
for the [BSD watcher checks](../tests/contracts/stdlib/bsd_watch.rv).
The same inputs exercise two simulated kernel interfaces on any host.
They cover seven file kinds in snapshots of up to 513 entries. Only
eligible files and directories in a snapshot of at most 512 entries
should produce a path hint. Failed registration falls back to polling.

Run `make check-watch-events` to exercise the [native watcher tests](../tests/programs/storage/watch_events.rv).
They cancel a waiting reader before or after a notification arrives.
The next reader must wake and receive the notification exactly once.
Both readers try individual and coalesced reads.

The [notification checks](../tests/contracts/stdlib/inotify.rv)
simulate events arriving in separate batches, including a rescan
between a move and its destination. The [Windows records](../tests/contracts/stdlib/watch_windows.rv)
check chained UTF-16 names and padding. The [macOS filters](../tests/contracts/stdlib/fsevents.rv)
check the depth of a watch and the priority of rescan events. These
tests run on any host and do not exercise the platform's native driver.
The [target adapters](../tests/contracts/stdlib/adapters.rv) check the
embedded UTF-8 conversions and the playground byte reader and CRC-32
implementation with `python3 tools/contracts.py stdlib.adapters`.
The JSON `library.source_only` list identifies helpers whose only hit came from
these direct source tests or a checked kernel slice. A hit on a native
routine and a hit on a wrapper with the same name count separately.
Public entry counts always require a hit in the instrumented SDK.
Run these suites through the Python runner so it includes their inputs.

## Check saved data

```sh
python3 tools/contracts.py stdlib.storage stdlib.storage_session --stage 2 --seed 985101 --cases 64
python3 tools/contracts.py stdlib.storage_session --stage 2 --seed 404984 --cases 4096
```

Both suites use the public [storage API](api/storage.md). Run them through
Test Lab or the contract runner so they have a private save directory.
The [disk tests](../tests/contracts/stdlib/storage.rv) check file-backed
writes, including multibyte values at the 32 KiB slot limit and the last
byte of a 128 KiB namespace. The version and JSON wrapper count toward
the slot limit.

The disk tests also install a damaged file in the private directory.
Failed loads, saves and removals must leave every byte intact. The same
slot must become readable when the file is repaired.

Run `python3 tools/contracts.py stdlib.state_files --stage 2 --cases 48`
to check the [snapshot reader](../tests/contracts/stdlib/state_files.rv)
with nested session data and single-namespace files. The tests count
decoded UTF-8 bytes, compare exact output and check the first byte,
slot or namespace over each limit.

The same tests export one application from a two-application session
and read it back in isolation. They reject duplicate application and slot
names even when the second spelling uses a JSON escape. They check the
specific parsing error and the error visible to callers restoring a session.

Run `python3 tools/contracts.py stdlib.storage stdlib.storage_session stdlib.service --stage 2 --cases 256 --seed 1643137 --sdk-coverage --timeout 3600`.
Replay `0` to fill a versioned save to exactly 32 KiB and check that
an extra byte leaves it intact. In memory, each input replaces a
selected slot at capacity, frees it and uses the space for another
key. The timer checks use a one-year limit of 31,536,000 seconds.

The [session tests](../tests/contracts/stdlib/storage_session.rv) run
separately in the same temporary storage mode that a game recording uses.
Use this suite for larger trial counts. It checks scores, malformed and
older saves, 128 slots per namespace and the combined byte limit across
16 namespaces. Failed writes must leave the previous value readable.
Check `storage.replace_versioned` in both modes. Change only a schema
version, replace `1e1` with `10` and delete the slot between reading
and writing. All three edits invalidate the first writer's expectation.
On disk, a change in JSON whitespace alone also makes a backup stale.
The session tests check names at 64 and 65 bytes. A duplicated name can
use a literal letter and its JSON escape. The reader must reject the
entire backup even if the duplicate is in a different namespace.
Run `python3 tests/stages/storage.py` to have thirteen separate processes
try to claim one empty disk slot. Exactly one should report success.

## Repeat a failure

Each property checks 22 fixed inputs, including zero, power-of-two
boundaries and the largest unsigned integer, then 64 generated inputs
by default. Choose 1 through 100,000 with `--cases`. Trial *i* receives
`random.int_at(seed, i)` and the default seed is 42. Input values use
the full unsigned 64-bit range. Data generators keep allocations small
even when testing large declared sizes and offsets.

To resume a seed, use `--from-draw INDEX`. The first command below runs
the boundary inputs and draws 0 through 127. The second continues with
draws 128 through 255. Use `--from-draw 0` to measure the generated
inputs alone from the start.

```sh
python3 tools/contracts.py stdlib.bytes --seed 42 --cases 128
python3 tools/contracts.py stdlib.bytes --seed 42 --from-draw 128 --cases 128
```

For example, run
`python3 tools/contracts.py stdlib.csv stdlib.datagrid stdlib.webapp --stage 2 --seed 1393137 --from-draw 0 --cases 96 --sdk-coverage`.
The CSV test seeks to a valid row before trying the generated index.
A failed seek must leave that row readable. The grid pages forward
from its last row without wrapping. The web tests preserve a one-byte
range even when its start has hundreds of leading zeros. Keep a normal
run as well for the largest allocations and exact capacity limits.

Use `--from-input VALUE` to give every property `--cases` consecutive
integers beginning at that value. This skips the fixed boundaries and
the random draws. For example, run all 512 wall patterns at all nine
goal positions, all 1,024 acyclic graphs in the five-node model, or
the final three unsigned values.

```sh
python3 tools/contracts.py stdlib.grid --stage 2 --from-input 0 --cases 4608
python3 tools/contracts.py stdlib.graph --stage 2 --from-input 0 --cases 1024
python3 tools/contracts.py stdlib.bytes kernel.color --from-input 18446744073709551613 --cases 3
```

Use only one of `--from-draw`, `--from-input` and `--replay`. A draw
index selects a position in a seeded sequence. A replay takes a single
input value. The first and last indices or input values must fit unsigned
64-bit integers. The JSON report stores `from_draw` or `from_input` as
a decimal string. Fixed examples outside properties still run. Each
report describes a single run, including when `--require-all` checks a
range.

The runner checks the exact order of the boundary values and calculates
the expected seeded values independently. A passing property must finish
the sequence. It may split that sequence into batches or repeat it in full
for different implementations. For example, the CSV tests exercise both
file and memory indexes. A replay checks the requested input each time.

The `inputs` field of each case result counts attempts, including repeated
values, boundary inputs and the input that failed. A single replay
contributes one attempt per property. If a later assertion fails after the
property finishes, the report leaves the replay input empty.

Copy the replay command printed on failure. It preserves the compiler
stage, seed, timeout and SDK measurement setting. A replay from a full
check measures only the selected suite. For example, this exercises the
largest callback input index in the compiler's type checker.

```sh
python3 tools/contracts.py compiler.inference --replay 18446744073709551615
```

Replay supplies that input to every property in the selected suite.
Fixed assertions outside properties still run. You can also use
`build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/bytes.rv`
to run a self-contained module directly. Add `compiler/*.rv` when testing
compiler code.

## Control compiler fuzz runs

Use `--jobs` to set the number of workers. The runner keeps at most
twice that many cases in flight and reports results in seed order. If a
case fails, it cancels queued work and lets active checks finish.
`--native` retains distinct accepted programs for a final type check.
The fuzzer never executes those programs.

On a busy machine, use `--timeout` to set a limit of 1 to 3600 seconds
for each compiler command. The defaults are 10 seconds for frontend
checks and code generation and 60 seconds for a native type check.
A timeout fails the run. Replay the reported seed separately with the
same mode and `--cases 1`.

```sh
python3 tests/compiler/compiler_fuzz.py --fields --native --jobs 2 --seed 3065000 --cases 5000 --timeout 120
python3 tests/compiler/compiler_fuzz.py --fields --native --jobs 1 --seed 3069502 --cases 1
```

## Check token offsets

```sh
python3 tools/contracts.py compiler.scanner --stage 2 --from-draw 0 --seed 1720418 --cases 256
```

The [scanner tests](../tests/contracts/compiler/scanner.rv) record the
expected byte ranges while building the input. They check that an
invalid byte inside a line comment leaves the next token intact. Outside
a comment, a truncated character or an unexpected byte must stop the
scan at that byte, even if another token follows.

## Check emitted error locations

```sh
python3 tools/contracts.py compiler.source_sites language.source_sites --stage 2 --seed 1528137 --cases 256
```

Each generated module contains zero to seven calls to `error.here`.
The selected compiler must emit the correct source basename, line
and Unicode column for each call. A comment or string containing the
same spelling must leave the table unchanged. The test also checks
the index at each call and rejects a temporary directory in the output.

Use `--replay 0` for a module without a table and `--replay 7` for seven calls.
The compiler tests also submit duplicate byte offsets and walk
backwards from the end of a buffer. Positions must appear in the
original request order.

## Check type diagnostics

```sh
python3 tools/contracts.py compiler.inference compiler.type_diagnostics --stage 2 --seed 1193137 --cases 512
python3 tools/contracts.py compiler.inference --stage 2 --replay 18446744073709551615
```

The [inference tests](../tests/contracts/compiler/inference.rv) construct
shared and cyclic types. Each unresolved variable should be reported
once. A literal takes priority over the enclosing call, and ties preserve
the original request order. The replay passes the largest possible
argument index directly to the message formatter. The test adds one
digit by digit to check its one-based spelling.

The [display tests](../tests/contracts/compiler/type_diagnostics.rv)
double a shared type at each level. A budget one visit short must stop
expansion. Exactly enough visits must produce the entire type. When
two fields differ, the comparison checks which pair the diagnostic
identifies and whether the labels describe the outer or inner types.

## Check type parsing

```sh
python3 tools/contracts.py compiler.type_inputs compiler.types compiler.headers --stage 2 --cases 1024 --seed 413688
python3 tools/contracts.py compiler.type_inputs --replay 4294967296
```

The [type generators](../tests/contracts/compiler/type_inputs.rv) put
each declaration after a variable number of tokens. They check the
emitted type, callback arity and the exact position of the next token.
Shortened declarations check which earlier parameters survive an error.
Array checks distinguish the 32-bit unsigned length limit from the
64-bit input used to generate each test. The nesting tests consume
exactly 96 levels and check the diagnostic one level further.

The [type count tests](../tests/contracts/compiler/types.rv) exercise
the full unsigned range without allocating a type list of that size.
The source generator builds calls and references with up to 128 type
arguments. A comma inside a tuple, callback or array belongs to that
argument. Each stage must reject the same invalid call, print the
expected count and highlight the closing bracket. An empty list points
to the opening bracket. Valid programs must emit identical code.
Run `python3 tests/compiler/compiler_fuzz.py --arguments --native --seed 0 --cases 1024`
or replay a single generated file with `--seed 24 --cases 1`.

The fuzzer also constructs valid bindings for `some`, `none`, `ok` and
`err` with nested types, function values and optional trailing commas.
`--native` asks the final driver to type-check each distinct accepted
program. It batches only programs with identical imports and never runs
the generated code.

Use `python3 tools/contracts.py language.diagnostics --stage 2 --seed 481553 --cases 1024`
for the [RustV generator](../tests/contracts/language/diagnostics.rv).
It checks direct calls and function references to `seq.map` and
`seq.try_map`, including aliases. A Unicode string before each call
lets the test check both byte offsets and character columns.

## Check enum constructors and spelling hints

```sh
python3 tools/contracts.py compiler.constructors compiler.constructor_inputs --stage 2 --seed 83401 --cases 1024
python3 tools/contracts.py language.diagnostics --stage 2 --replay 7
python3 tests/compiler/compiler_fuzz.py --constructors --native --seed 0 --cases 340
```

The [RustV tests](../tests/contracts/compiler/constructor_inputs.rv) give
the compiler field names in a different order from their source locations.
They count every lookup, including empty tables, tied locations and omitted
fields in rest patterns. They also check argument counts through the largest
`int` and the first variant missing from a match.

For spelling suggestions, replacing two characters with letters absent from
the original name takes exactly two edits. The test uses these known costs
to rank every prefix of a scope. Duplicate imports keep the same best name.
Distinct names at the same distance suppress a hint until a closer name
appears. An exact match always suppresses the hint.

The [source tests](../tests/contracts/language/diagnostics.rv) check
structured errors, hints, byte ranges and columns after Unicode text.
Replay input `7` for a misspelling equally close to `title` and `table`
where `title` was already supplied. The only suggestion should be `table`.
The cross-stage fuzzer also compares emitted code and sends accepted
programs to the native type checker. Each block of 34 seeds exercises
all constructor, pattern and match cases with different payloads.

## Check compiler budgets and retries

```sh
python3 tools/contracts.py compiler.control compiler.deferred_reads compiler.types compiler.reads --stage 2 --seed 1210137 --cases 512 --sdk-coverage --timeout 1200
```

The [pattern trials](../tests/contracts/compiler/control.rv) repeat
identical rows across as many as 48 axes. With one visit too few the
search must stop without a candidate. With enough visits it must return
the first missing tuple and the exact remaining budget.

The [retry tests](../tests/contracts/compiler/deferred_reads.rv)
resolve the last projection, remove a missing field and then retry the
remaining reads. The pending index must point into the shorter list.
Other trials truncate callback types and assignments at every token
and check how many tokens the compiler consumed. Reusing an input
after an append must prevent the compiler from moving that input.

## Check callback cycles and trait requirements

Run `python3 tools/contracts.py compiler.callbacks compiler.bounds --stage 2 --cases 256 --seed 2071137 --measure-stdlib --timeout 1800`.
The [callback tests](../tests/contracts/compiler/callbacks.rv) close
part of a call chain into a cycle and check exactly which functions
belong to it. Replay `18446744073709551615` for the 1,025-node chain.
They also truncate each token sequence and check how the compiler
forwards mutable callbacks and read-only callbacks.

The [trait tests](../tests/contracts/compiler/bounds.rv) declare
parents after children and check all 64 bits of inherited requirements.
A self-reference must identify just the cycle. The tests also check
diagnostic positions for missing and repeated associated types and
stop at the first incompatible bound.

## Check declaration types and bounds

```sh
python3 tools/contracts.py compiler.shapes compiler.shape_inputs --stage 2 --seed 937154 --cases 1024
python3 tools/contracts.py compiler.shape_inputs --replay 0
python3 tests/compiler/compiler_fuzz.py --shapes --native --seed 0 --cases 288
```

The [RustV generator](../tests/contracts/compiler/shape_inputs.rv)
builds tokens and an expected type tree together. It checks the end
position, argument count, imported names and associated bindings.
It then cuts and edits the tokens and checks that every returned
position stays within the input. Replay `0` for a complete declaration
at the recursion limit and a second one just beyond it.

The stage comparison generates complete files containing nested local,
aliased and standard library types. It checks the message and location
of each failed bound, including two identical arguments at different
positions. Accepted files must emit the same code across stages.
Use `--seed 9 --cases 1` to replay a repeated invalid argument.

## Check statement and expression parsing

```sh
python3 tools/contracts.py compiler.statements compiler.primaries compiler.syntax --stage 2 --seed 112030 --cases 512
```

The [statement tests](../tests/contracts/compiler/statements.rv) vary the
starting position of a binding or loop exit. They check the next token
and diagnostic for each form. Nested indices can contain a complete
assignment operator while the outer index is still open.

The [expression tests](../tests/contracts/compiler/primaries.rv) check what
happens when a local has the name of a collection constructor. For example,
`list < n` can be a comparison while `list<int>()` constructs a list.
The tests also compare the emitted text of byte literals in native
and hosted code, including empty literals and incomplete hex pairs.

## Check comparisons and compiler limits

Run `python3 tools/contracts.py compiler.syntax compiler.control compiler.operators --stage 2 --from-input 0 --cases 257`.
This visits every possible last byte of a shift operator and the
separate end marker. The tests also compare complete and truncated
record declarations, check cleanup order at exact scope boundaries,
and verify forwarding through 257 arguments. In a folded sum, changing
one input by one must leave exactly the final overflowing addition
for runtime evaluation.

```sh
python3 tools/contracts.py compiler.operators compiler.headers compiler.inference compiler.match_coverage \
    --stage 2 --cases 96 --seed 1393137 --from-draw 0
```

The [operator tests](../tests/contracts/compiler/operators.rv) check
equality and inequality with an empty option on either side. They repeat
each comparison inside `&&` and check where the closing parenthesis goes.
The [range tests](../tests/contracts/compiler/match_coverage.rv) include
identical endpoints on both sides of zero.

The [header tests](../tests/contracts/compiler/headers.rv) leave out the
name before a type parameter list. The following function must still
belong to the module. The [inference tests](../tests/contracts/compiler/inference.rv)
use the last possible zero-based argument index. The diagnostic must
print `18446744073709551616` and keep the suggested binding.

## Check folded constants

```sh
python3 tools/contracts.py compiler.constants language.diagnostics --stage 2 --cases 128 --seed 583512 --timeout 1200
python3 tools/contracts.py language.diagnostics --stage 2 --replay 18446744073709551615
```

Run `python3 tools/contracts.py compiler.constants --stage 2 --from-input 0 --cases 70`
to cover each nesting depth through 64 and each name length from one
through 70. The [constant tests](../tests/contracts/compiler/constants.rv)
check where the error points when a name uses the last available level.
They also check both signs of zero, subnormal and finite endpoints for
both float widths, and overflow of signed integers at all four widths.

The [RustV source generator](../tests/contracts/language/diagnostics.rv)
checks forward references, both shift directions and bitwise complements
for all eight integer types. Each declaration compares the folded value
with an expected integer computed using division and multiplication.
If the comparison fails, a division by zero must surface. Separate cases
require that same diagnostic when evaluation reaches the division.

The last line varies by input. It checks valid expressions, overflow,
short-circuit evaluation, unknown names, dependency cycles and type
errors. A multibyte label precedes the expression so the diagnostic must
use the right byte range and character column. Before generated trials
the test checks all 160 combinations of eight types and twenty final
expressions. Replay skips the sweep.

## Check generated arithmetic programs

```sh
python3 tools/contracts.py compiler.operators compiler.literals language.programs --stage 2 --seed 10021 --cases 1536
python3 tools/contracts.py language.programs --stage 2 --replay 18446744073709551615
python3 tools/contracts.py language.conditions --stage 2 --cases 8192 --seed 4194263
python3 tools/contracts.py language.conditions --stage 2 --replay 767
```

The [expression tests](../tests/contracts/compiler/expressions.rv) give
the exact opening, operator and closing text for each of 19 operations.
They check each piece before checking the assembled expression. Prefixes
include null bytes and Unicode so the test detects dropped or repeated
bytes. The constant tests check signedness independently for each width.

The same suite builds chains of fields, methods, calls, indexes and
`?` operators. In `test_compiler_postfix_bounds`, each step must
start at the expected token and stop before the next binary operator.
An invalid start must fail without calling the reader. After the first
failure, no more suffixes may run. The parser must keep the original
message and cap an out-of-range position at the end of input.

```sh
python3 tools/contracts.py compiler.expressions compiler.operators compiler.constants compiler.syntax --stage 2 --cases 512 --seed 1199137
```

In **Test Lab**, search **Safety** for `test_compiler_operator_fragments`
to see the five formatting functions this case checks. Try
`test_compiler_stale_headers` to inspect a shortened input whose saved
token indexes no longer fit.

The [operator checks](../tests/contracts/compiler/operators.rv) predict the
parentheses and checked operations for generated token sequences by recursively
splitting at the weakest operator. They also generate assignments to
nested fields and indices, truncate each split assignment operator and
check the number of tokens consumed in an expression. Each draw pairs
two identical non-shift tokens with `=`. Neither the operator reader
nor the assignment parser should accept `& & =` as a shift update.
Each input also checks the `&& let` condition separator. An identifier
such as `let42` after `&&` should leave a regular Boolean operator.
Run `python3 tools/contracts.py compiler --stage 2 --cases 256 --seed 833762 --sdk-coverage --timeout 1200`
to check generated coverage across the compiler.
The [literal checks](../tests/contracts/compiler/literals.rv)
also vary interpolation fields, padding and alignment. Generated cases
include zero-padded decimals, operator cursors at the largest valid
offset and tuple indices just past the last field, even when you skip
the 22 fixed inputs.

The [program test](../tests/contracts/language/programs.rv) builds and runs
48 expressions with three to eight operands using the selected compiler and
SDK. These expressions use a fixed grammar, decimal constants and nine
operators. Boundary and generated inputs select the expression and supply its
variable operands through numeric command-line arguments in groups of at
most 512. Each input has its own expected result, calculated by evaluating
one precedence level at a time. The test compares both the value and the
sequence of operand calls, so a duplicated, skipped or reordered call fails
even if the final number is correct. Replaying an input selects the same
expression and operands.

The same program includes 48 expressions that combine constant arithmetic
and comparisons with runtime operands. Each expression reconstructs a
number from its quotient and remainder, rotates it within 8, 16, 32 or 64
bits, then combines it with the input using XOR. Shift counts include the
width, one past it and the largest integer. The test compares the output
with a bit-by-bit rotation and checks which Boolean operand ran.

Run `python3 tools/contracts.py language.programs --stage 2 --from-input 0 --cases 96`
to try both Boolean results for each expression. The [compiler tests](../tests/contracts/compiler/operators.rv)
also check that the last product and sum that fit each width fold to the
right value and type. The first overflowing operation must stay unfolded.

The [Boolean test](../tests/contracts/language/conditions.rv) compiles
the five ways of grouping four operands and the same expression without
parentheses. It tries all eight combinations of `&&` and `||` with negations.
A normal run first checks all 48 forms against 16 truth assignments, then
runs the boundary and generated inputs. For input `n`, `n % 48` selects
the form and the low four bits of `n / 48` set the operands.

Each input runs once with an error at each of the four operand positions
and once without errors. A separate model reduces pairs of values and
tracks the calls that short-circuit evaluation should make. The test checks
their exact order, the first propagated error or final value and a single
deferred cleanup before the result. Replay one input to skip the initial
sweep. Inputs 0 through 767 reproduce every case in that sweep.

## Check SDK catalog ranges

Run `python3 tools/contracts.py compiler.catalog compiler.catalog_ranges --stage 2 --cases 512 --seed 1087549`.
The [range tests](../tests/contracts/compiler/catalog_ranges.rv) split
each declaration into fields, then compare names, bounds and defaults
with the byte ranges passed to the compiler callbacks. Inputs include
empty fields, repeated separators, multibyte names and embedded zeros.
The signature tests find the first use of each implicit type among all
26 uppercase letters. They also try truncated inputs and arbitrary bytes.
Replay 18446744073709551615 for the largest argument count.

`test_catalog_target_prefixes` changes one namespace byte at a time
and checks every cut through the item marker. `test_catalog_column_cuts`
varies the byte limit across both separators. `test_catalog_pivot_partition`
walks both subtrees returned by each pivot. The result must include each
data row exactly once and exclude blank and comment lines, including
when the midpoint falls inside a multibyte character.

Run `python3 tools/contracts.py compiler.declarations --stage 2 --replay 0`
to check all 32 combinations of text and math imports, runtime ownership
and emitted references. [The dependency test](../tests/contracts/compiler/declarations.rv)
checks the exact sequence of symbol scans. Replay `30` for a private
module that imports both and still uses text. The compiler should skip
the fixed-point scan once it finds a text reference.

`test_callback_emission_ranges` compares the emitted argument list for
native, borrowed and forwarded callbacks. Each trial checks the empty
tuple and the required comma after a single argument, even when the
generated arity is larger. Replay `18446744073709551615` to check a
256-argument callback in the same trial.
`test_catalog_callback_bounds` checks the first and last uppercase ASCII
letters, nonletters, empty names and a signature whose part count equals
the largest `int`. The compiler should skip all constructor fields.
Run `python3 tools/contracts.py compiler.callbacks compiler.catalog --stage 2 --cases 256 --seed 1113271 --measure-stdlib`.

## Check direct calls with scalar arguments

Run `python3 tools/contracts.py compiler.control --stage 2 --cases 256 --seed 1019603`.
The [signature tests](../tests/contracts/compiler/control.rv) pass a
callback that describes each argument and the return type. They check
flat tuples of one to eight fields, replace each field in turn with
an unsupported type and reject a ninth field. A member function, the
entry point and incomplete numeric bounds must be rejected before
the callback reads any types.

Run `python3 tools/contracts.py language.generics --stage 2 --from-input 0 --cases 13`
to check how stored closures use inherited trait methods. One type reads
both indices from the start. A second overrides one method to count from
the end. Both must keep their original values when the caller changes
the list and return `none()` for an index outside it.

Run `python3 tools/contracts.py language.generics --stage 2 --cases 1024 --seed 1022479`
to compare stored functions with calls by name. The
[generic tests](../tests/contracts/language/generics.rv) also rotate
eight- and nine-field tuples and check every returned field. Use
`python3 tests/stages/direct_calls.py` to verify which calls use a
synchronous entry across all compiler stages.

## Check collection readers and callback names

```sh
python3 tools/contracts.py compiler.literal_bounds compiler.literals language.generics --stage 2 --seed 1254137 --cases 512
python3 tests/stages/collection_literals.py
python3 tests/compiler/compiler_fuzz.py --collections --native --seed 1400000 --cases 1024
python3 tools/contracts.py language.diagnostics language.iteration --stage 2 --cases 128 --seed 1266137 --timeout 1200
```

The collection fuzzer generates 32 forms of list, map and set expressions.
It predicts errors and byte ranges before asking the compiler, compares
the emitted code of accepted programs and uses `--native` to type-check
each distinct accepted sample. Repeat a failing program by using its seed
with `--cases 1`.

Use `test_language_literal_keys` to check that the fast checker rejects a
floating-point key inside nested collections and accepts a floating-point
map value. For runtime behavior, `test_language_literal_spreads` compares
sorted keys with a row-by-row scan. It checks which write survives a
duplicate, removes entries from a copy and verifies the original contents.

Run `python3 tools/contracts.py language.iteration compiler.literals compiler.literal_bounds --stage 2 --cases 1024 --seed 1573137`
to check the parser and compiled literals together. The RustV test
`test_language_literal_order` traces a map key, its value, a spread,
and another pair. It stops at each position in turn and checks the
reported error, the number of operands evaluated and the unchanged
destination. List and set spreads repeat the check, including duplicate
items and a successful assignment.

The [collection tests](../tests/contracts/compiler/literal_bounds.rv)
give each reader a token position. A successful read must advance and
stay within the stream. The tests try returning the original position,
skipping past the end and stopping partway through a fixed array length.
They also pass empty, spread and extra operands to the array builder.
A repeated array requires exactly one ordinary value. An empty array
without a repeat is valid.

The [callback test](../tests/contracts/language/generics.rv) gives a
local function and a declaration the same name. In a direct call or a
callback argument the bare name selects the declaration. Parentheses
select the stored local. A callback parameter takes precedence inside
its function. The two functions return different high bits on every
input, even when the other bits agree.

## Check closure captures

```sh
python3 tools/contracts.py language.callbacks language.generics compiler.closures compiler.callbacks --stage 2 --cases 1024 --seed 1334137 --sdk-coverage --timeout 1200
python3 tests/compiler/compiler_fuzz.py --callbacks --native --seed 1601600 --cases 3200
```

The [RustV tests](../tests/contracts/language/callbacks.rv) change a
list after saving an indexer, then read both versions at valid and
out-of-range positions. Another callback stops a traversal on an error.
Only successful reads may produce a write, and both lists must still
accept changes when the call returns. The worker test checks that
each job gets an independent row with the original prefix.

In the compiler fuzzer, each even seed gives a valid program. The next
seed changes its captures, parameter types or call. The stages must
agree on the error and its exact byte range, including after multibyte
characters. Use `--seed 1601600 --cases 2` to compare a borrowed callback
with an attempt to save it. The fuzzer compares emitted code and asks
the native compiler to type-check the accepted programs.

## Check byte lengths of temporary strings

Run `python3 tools/contracts.py compiler.borrowed --stage 2 --replay 0`
to exercise the [read helpers](../tests/contracts/compiler/borrowed.rv)
with a missing expression, an extra argument and a valid nested call.
The compiler can borrow a named field directly. For a temporary string
it must evaluate the expression once. Run `python3 tests/stages/buffer_reads.py`
to compare the emitted code and the result on all three stages.

## Check evaluation order in buffer reads

Run `python3 tools/contracts.py language.read_order --stage 2 --cases 256 --seed 1210137`.
Repeat with stages 0 and 1 after changing how the compiler evaluates
arguments. The [order tests](../tests/contracts/language/read_order.rv)
record nested calls and check the byte length of a temporary string
containing a zero byte and multibyte characters. A skipped operand
must leave the log unchanged.

The second case replaces a string or byte buffer while evaluating the
next argument. A predicate must use the original value. An indexed read
returns the original byte or the sentinel `256` outside its bounds.
The replacement must still take effect exactly once.

Run `python3 tools/contracts.py compiler.subscripts language.read_order --stage 2 --cases 512 --seed 1554137`
to compare emitted expressions with runtime behavior. The tests change
the list while computing each endpoint and check which values the slice
keeps. They also change a list of records while reading a field or
comparing an element. For text, the last byte of a multibyte character
is a valid inclusive end. Every cut inside that character must fail a
checked read.

## Check task reports

```sh
python3 tools/contracts.py compiler.task_report --stage 2 --from-draw 0 --cases 256 --seed 1643137
python3 tests/stages/runtime_sites.py
```

The [formatter trials](../tests/contracts/compiler/task_report.rv) combine
Unicode names, literal escapes and words such as `at` and `in`. They compare
the complete output for the largest integer counters and distinguish a
missing queue from both `0/0` and a full queue.

The [driver checks](../tests/stages/runtime_sites.py) run `tasks` and
`tasks --json` on a snapshot padded to exactly 8 MiB. The formatted lines
must stay the same and JSON output must retain every byte of padding.
Adding one byte or supplying an unknown schema must produce a diagnostic,
a failing exit status and no output on stdout.

## Check project discovery

Run `python3 tools/contracts.py compiler.project_fields --stage 2 --cases 256 --measure-stdlib --timeout 1800`.
The [project tests](../tests/contracts/compiler/project_fields.rv) feed
the compiler manifest fields separated by NUL bytes. They distinguish an
explicitly empty dependency path from a missing one and check the final
field with and without a trailing separator.

The tests record which entry points and directories the compiler asks
about. They check that a zero search budget makes no queries, that a
manifest on a repository boundary wins and that the search stops at
the first match even with the largest budget. They also truncate both
test filename suffixes at every byte and check the 96-byte project name
limit with a mix of ASCII and Unicode characters.

Run `python3 tools/contracts.py compiler.project_manifest compiler.project_fields --stage 2 --cases 256 --measure-stdlib --timeout 1800`
to check both ends of the manifest protocol. The [manifest tests](../tests/contracts/compiler/project_manifest.rv)
start with the tree produced by the TOML reader. They check that a
parent precedes its children, that workspace members keep their order
up to 256 entries, and that dependencies appear in name order. They
also check which field the compiler identifies when it rejects an empty
or malformed value. A separate set of tests checks how the resulting
byte stream is read back.

Run `python3 tools/contracts.py compiler.project_graph compiler.project_lock compiler.project_manifest --stage 2 --cases 256 --seed 2080137 --measure-stdlib --timeout 1800`
to test local dependencies, lockfiles and program manifests.
The [graph tests](../tests/contracts/compiler/project_graph.rv) check
the 64-level, 256-package and 1,024-source limits and add a conflicting
alias on the last edge. The [lockfile tests](../tests/contracts/compiler/project_lock.rv)
truncate the header at every byte, compare Unix and Windows line endings
and stop at a chosen read error. The [manifest tests](../tests/contracts/compiler/project_manifest.rv)
check program name collisions, host settings, reserved device names
and each digit of an archived dependency folder.

For the [offline library planner](../tests/contracts/compiler/library_plan.rv),
run `python3 tools/contracts.py compiler.library_plan --stage 2 --cases 256 --seed 2074137 --measure-stdlib --timeout 1800`.
The tests check the 80-byte version limit, notice filenames and the
transition from four-digit dependency numbers to five. They substitute
a visible delimiter for the quoting function to check every field in
the relocated manifest. The inventory checks keep spaces in paths and
compare every prefix of the expected file list.

## Check runtime selection

```sh
python3 tools/contracts.py compiler.entrypoints --stage 2 --from-input 0 --cases 5280 \
    --measure-stdlib --timeout 1200 \
    --report build/contracts/entrypoints.json
build/contracts/test-lab --verify-suites compiler.entrypoints build/contracts/entrypoints.json
```

The [entry point tests](../tests/contracts/compiler/entrypoints.rv)
check `--native-host`, `--sdl-host` and `--lantern-host` with and
without `--test` and an output flag. Inputs 0 through 3 exercise all
four combinations. Each trial checks the exact argument count, both
neighboring counts and the largest unsigned count.

Check [portable build options](../tests/contracts/compiler/portable_options.rv)
and [target packs](../tests/contracts/compiler/portable_packs.rv) with a
consecutive range of inputs. The tests check every missing operand,
preserve original argument positions after an opaque OS argument and
reject a second target without an output directory. They also verify
which archives the linker requests, when it stops and how it limits
parallel work for empty, small and large target lists.

The program manifest tests check both forms of the last field. A missing
value is an error. A second NUL after the key supplies an empty value.
The selected programs must stay in manifest order even if a request is
repeated. The job tests check the exact number of workers and links just
below, at and just above the budget for another parallel program. The
largest counts are arithmetic inputs. The tests start no build workers.

```sh
python3 tools/contracts.py compiler.portable_options compiler.portable_packs \
    --stage 2 --from-input 0 --cases 256 --measure-stdlib --timeout 1200 \
    --report build/contracts/portable-build.json
build/contracts/test-lab --verify-suites compiler.portable_options compiler.portable_packs build/contracts/portable-build.json
```

Replay `0` in `compiler.portable_cache` for all 256 cache flag combinations.
Each generated trial also changes one flag at a time from the only mask
that permits translation reuse. The manifest tests count the callbacks
before a missing, incomplete or unknown field, including the empty input.
For a consecutive input run across the portable suites, use
`python3 tools/contracts.py compiler.portable_cache compiler.portable_export compiler.portable_runtime --stage 2 --from-input 0 --cases 256`.
The [export tests](../tests/contracts/compiler/portable_export.rv) stop
at the first missing target and check which files travel with the kit.
The [runtime tests](../tests/contracts/compiler/portable_runtime.rv)
follow the same manifest through export, cache selection and linking.
They compare the order and number of file checks, including an error
partway through the inventory and an empty filename at the end.

Run `python3 tools/contracts.py compiler.entrypoints compiler.dispatch --stage 2 --from-input 0 --cases 256`
to exercise all eight selection bits. The tests check the list of SDK
archives, flag order, the eight-thread ceiling and how often the driver
reads SDK features. [Target checks](../tests/contracts/compiler/dispatch.rv)
compare short, full and oversize target lists in plain text and JSON.
Only the first five columns can add target names. The same sweep checks
U+0000 through U+00FF at the start and end of target identifiers and counts
version file reads for SDK manifests with missing or duplicate fields.
The command SDK checks distinguish reserved feature names from longer
names that share a prefix. They vary the engine and package flags, check
which Lantern modules remain available and compare the complete message
that tells a caller how to install the full SDK.
The [crate tests](../tests/contracts/compiler/dispatch.rv) try the same
characters in crate names and version suffixes. The generated directories
contain up to nine variants of the same version. Once the name is ambiguous,
each exact file suffix must still select just its own archive.

The [import trials](../tests/contracts/compiler/entrypoints.rv) combine
33 local adapters, five modules that can start parallel work and four
services. The 5,280 inputs vary three embedded flags independently.
A worker import changes the prelude selected for a standalone program.
A service or a partial `encoding` import requires the full SDK in any
position. These programs also run on RustV workers. Embedded programs
keep the host scheduler. The tests check the SDK path separately. For example,
`process` needs the path even when the program remains standalone.

## Check compiler scans and record layouts

```sh
python3 tools/contracts.py compiler.transfers compiler.reads compiler.dispatch compiler.record_metadata --stage 2 --cases 512 --seed 1223137
python3 tests/stages/schema_migration.py
```

The [transfer tests](../tests/contracts/compiler/transfers.rv) move the
closing token across each scan limit. A final match can close 384 tokens
after its subject. An index can close 16 tokens after the opening bracket.
The field scan examines offsets 0 through 127 after the declaration.
The [comparison tests](../tests/contracts/compiler/reads.rv) try the
first absent token, the following token and the largest integer.

Run `python3 tools/contracts.py compiler.reads language.storage --stage 2 --cases 256 --seed 1386137`.
In `test_compiler_read_cutoffs`, the compiler may borrow up to 64 stable
pieces of a text join. Replacing a piece or separator with a call must
preserve the values already read. The [runtime tests](../tests/contracts/language/storage.rv)
replace list elements while building the pieces and replace the list
itself while evaluating the separator. Each callback must run once,
in order, even for an empty list.

Run `python3 tools/contracts.py language.storage --stage 2 --cases 1024 --seed 1677137`
to check two sequences of 40 edits per input. `test_list_edit_trace`
compares the live list and its previous snapshot with an eight-slot
array. Invalid replacements at the new length, one beyond it and
`MAX_INT` must return `none()` and leave every element intact.
`test_ordered_edits` uses one bit per key to track map and set
membership. It checks every predecessor after each change, including
keys that store `none()`. Replay a failing input to repeat the entire
sequence from its initial state.

Run `python3 tools/contracts.py language.storage --stage 2 --from-input 0 --cases 136`
to check byte slices of length zero through sixteen. `test_byte_view_edits`
changes the next byte during iteration. It checks that the loop visits
the original values and that earlier chunk and window views still
produce the original bytes on a second pass. It also checks `byte_replace`
with invalid values and indices, including `MAX_INT`.

The [import tests](../tests/contracts/compiler/dispatch.rv) count every
lookup in a graph with repeated roots, shared dependencies and a cycle.
Each name must be requested once, in traversal order. With no roots
there must be no lookups.

The loop source test checks the iterator forms of `text.lines`,
`text.codepoints`, `bytes.first_lines` and `bytes.line_range` on every
input. A local name, a different module, an existing iterator or a
generated prefix, suffix or insertion must keep its original target.
Run `python3 tools/contracts.py compiler.dispatch --stage 2 --seed 1597137 --cases 512`.

The [record tests](../tests/contracts/compiler/record_metadata.rv)
supply different numbers of generic names and bounds to the reader
and writer. They check that aliases map to the same position, an
absent optional field uses its default and an absent required field
reports the correct name or index. The migration test runs compiled
programs against earlier and later record layouts.

## Check arguments beside enum variants

Run `python3 tools/contracts.py compiler.reads --stage 2 --cases 1024 --seed 1131137`.
The [argument tests](../tests/contracts/compiler/reads.rv) move a local
before and after an enum variant in the argument list. The compiler can
consume the local if no other argument reads it. A quoted name is just
text. Using the same local in a payload requires the original value.
The trials also check the returned token index after adding a prefix and
try every cut through the variant and the closing tokens.

`test_compiler_literal_byte_offsets` checks the emitted read of a
quoted literal with a simple offset. A missing offset, extra argument
or call with possible side effects must keep the ordinary call path.

## Check named and default arguments

```sh
python3 tools/contracts.py compiler.parameters language.calls --stage 2 --seed 871702 --cases 1024
python3 tools/contracts.py language.calls --stage 2 --replay 18446744073709551615
```

Run `python3 tests/compiler/compiler_fuzz.py --calls --native --seed 18100000 --cases 190`
to compare call diagnostics across all three compiler stages. Every 19
consecutive seeds cover three valid call forms and sixteen invalid ones.
The fuzzer mixes positional prefixes, reordered labels, omitted defaults
and nested calls. It checks duplicate, missing and misspelled arguments,
type errors and labels on records, builtins and closures. Multibyte text
precedes each error so a character offset cannot pass as a byte offset.
Use the failing seed with `--cases 1` to replay it.

The [call test](../tests/contracts/language/calls.rv) compiles all 261
ways to pass one required argument and any subset of four optional
arguments by name. Each explicit argument records when it runs. The
omitted defaults use earlier parameters and record their own calls.
The test compares the order, the first propagated error, entry into
the function body, deferred cleanup and the returned bytes.

A normal run checks 2,610 fixed inputs before the boundary and random
inputs. Replay any input to skip that sweep. For input `n`, `n % 261`
selects the written order and `(n / 261) % 10` selects an error.
Positions 0 through 4 affect explicit arguments, 5 through 8 affect
defaults and 9 leaves the call error free. An error on a skipped
expression must have no effect. Inputs 0 through 2,609 reproduce the
entire sweep.

## Check exact decimal arithmetic

```sh
python3 tools/contracts.py stdlib.decimal --stage 2 --from-input 0 --cases 390
python3 tools/contracts.py stdlib.decimal --stage 2 --seed 1542137 --from-draw 0 --cases 1024 --sdk-coverage --timeout 1200
```

The first command visits every scale from 0 through 38 and every discarded
digit from 0 through 9. The [tests](../tests/contracts/stdlib/decimal.rv)
compare division, rescaling and multiplication against integer quotients
and remainders for both signs. They check the last accepted byte of a
decimal, the first excess byte and what happens when a carry needs a
39th digit. For a payment split, they check exactly who gets each extra
unit, including ties. The second command repeats the checks on seeded
inputs and measures the library code they exercise.

## Check decimal input and output

```sh
python3 tools/contracts.py stdlib.text_decimal --stage 2 --seed 8735112 --cases 2048 --sdk-coverage
```

The [decimal tests](../tests/contracts/stdlib/text_decimal.rv) build exact
reference digits with integer arithmetic. They cover short inputs,
coefficients that exceed the parser's retained digits, signed underflow,
overflow and trailing junk. A digit just beyond a binary midpoint checks
that rounding uses the whole input. Compare the returned bits, including
the sign of zero, at both single and double precision.

For plain decimal output the tests try successively longer prefixes and
check the nearest candidates against the two exact rounding boundaries.
For fixed and scientific output they round the full digit string to the
requested precision, checking ties, carries and output length. A request
for more than 20 decimal places or a nonfinite input must return an error.
Replay inputs 1 and 7 to reach the longest fixed and scientific outputs
at 20 places. The negative maximum magnitude needs 331 bytes in fixed
format. The negative least subnormal needs 28 in scientific format.
The tests count bytes both directly and through a callback.

## Check ranges and formatted text

```sh
python3 tools/contracts.py language.ranges language.formatting --stage 2 --seed 3482130 --cases 2048
python3 tools/contracts.py language.ranges language.formatting --stage 1 --replay 18446744073709551615
```

The [range tests](../tests/contracts/language/ranges.rv) build a reference
sequence with a known length and a `while` loop. They compare exclusive,
inclusive and descending ranges across all eight integer widths, including
equal endpoints, signed minima and the last representable value. Two loops
span the full 64-bit domain and break after at most 31 values.

The [formatting tests](../tests/contracts/language/formatting.rv) compute
digits by repeated division. They check signs, base prefixes and padding,
including a 1,024-scalar field filled with four-byte characters. Integer
arithmetic predicts ties to even for fixed-point and percentage output
using exact eighths in both floating-point widths.

Both suites record evaluation order. An error in a bound or a field must
propagate unchanged and prevent later expressions from running.

## Check tuple fields and method calls

```sh
python3 tests/compiler/compiler_fuzz.py --projections --native --seed 1900000 --cases 2112
python3 tools/contracts.py language.updates --stage 2 --seed 1374137 --cases 512
```

The first command compares all three compilers on tuples with two to
twelve fields. An even seed generates a valid program. The next seed
tests a related error. The compilers must agree on the message and
the exact source bytes, including inside formatted strings. The final
compiler also type-checks each distinct accepted program.

The [RustV tests](../tests/contracts/language/updates.rv) update
`.10` and `.1.0` on the same value and check the saved copy.
A call like `item.fields.pick::<int>(a,b)` uses the method on
`fields`. A failed lookup before that call must skip both arguments.

## Check nested error handling

Run `python3 tools/contracts.py language.control language.diagnostics --stage 2 --from-input 0 --cases 128 --timeout 1200`.
In `test_language_nested_propagation`, inputs 0 through 15 choose every
combination of four valid and invalid list lookups. Input 16 uses an
empty list. The test checks the returned value or error, the failing
index and the order of callback and block cleanup. The last lookup
can still return `none()` after the inner result has failed.

`test_language_double_propagation` checks that `??` unwraps two layers
and leaves the following assignment untouched on failure.
`test_language_propagation_diagnostics` checks 16 pairs of programs for
each of eight payload types. In each pair the compiler must accept the
valid program and point to the exact `?` in its invalid partner, even
when the first `?` in a chain is valid. The generator checks both byte
offsets and character columns after multibyte text.

## Check pattern matching and diagnostics

```sh
python3 tools/contracts.py compiler.match_arms language.patterns --stage 2 --seed 1276137 --cases 512 --timeout 1200
python3 tools/contracts.py language.patterns language.diagnostics --stage 2 --cases 192
python3 tools/contracts.py language.diagnostics --stage 2 --replay 1
```

The [field reader tests](../tests/contracts/compiler/pattern_items.rv)
generate records that mix shorthand fields with `some`, `ok` and `err`
patterns. They check the position of each field, the capture on the
child and the separate capture after the closing brace. The truncation
test checks all twelve proper prefixes of a field sequence, including
a trailing comma and a final `..`. Replay `11` to start eleven tokens
into the input.

Run `python3 tools/contracts.py compiler.pattern_items --from-input 0 --cases 84`.

Run `python3 tests/compiler/compiler_fuzz.py --pattern-bounds --native --seed 1710000 --cases 1536`
to compare all three compilers on integer patterns. Each group of twelve
seeds starts with the same integer type and split point. The first six
cover the domain using literals, named constants, alternatives or a
guard. The others check empty or reversed ranges, mismatched types,
an oversized endpoint, an invalid negation and a gap behind a guard.
Use the exact seed with `--cases 1` to replay a program.

The [language trials](../tests/contracts/language/patterns.rv) execute
signed and unsigned matches at all four word sizes. The expected class
comes from the raw bits. Run
`python3 tools/contracts.py language.patterns --from-input 0 --cases 65536 --timeout 1500`
to exercise every 8- and 16-bit input. Run the normal generated trials too
for boundary values near the larger integer limits.

Run `python3 tests/compiler/compiler_fuzz.py --patterns --native --seed 1500000 --cases 1440`
to compare source programs with a known missing case. For each group of
four seeds, the fuzzer generates a complete match, removes one arm,
restores it with a guard and finally adds a wildcard. The middle two
must report the exact missing pattern and point to `match`, even after
a multibyte string. The accepted programs must produce identical code
across stages and pass native type checking. Replay any one program
with its seed and `--cases 1`.

Run `python3 tools/contracts.py compiler.match_history compiler.match_product compiler.match_coverage --stage 2 --seed 2020137 --cases 256 --timeout 1500`
to test the bounds used while checking patterns. Each input leaves one
integer missing from the full unsigned range. A guarded arm must leave
the gap open. An unconditional arm fills it, even at zero or the largest
integer. Other trials vary the final list item, the number of nested
tuples, row and field counts, and the number of declared variants.
The tests check the resulting indices and the text of the first
missing pattern when the diagnostic path ends early.

The [RustV column test](../tests/contracts/compiler/match_products.rv)
leaves one integer, variant and Boolean combination uncovered. It checks
the reported values, runs the search one step short of its budget and
then fills the gap. Run
`python3 tools/contracts.py compiler.match_products compiler.match_columns compiler.matrices language.patterns --stage 2 --seed 1314137 --cases 1024`.

The nested test pairs `option<result<bool,bool>>` with a Boolean.
Each input selects one subset of the ten possible pairs at a single
byte value. The test checks the first missing pattern in declaration
order, adds the missing cases and requires a complete match. Run all
1,024 subsets with the following command.

```sh
python3 tools/contracts.py compiler.match_products compiler.match_product --stage 2 --from-input 0 --cases 1024
```

The [pattern cases](../tests/contracts/language/patterns.rv) record guard
calls in order and compare the selected value with a left-to-right search.
They also check list captures after mutation and compare signed ranges
with checked integer conversions. For `[first, "end"]`, the guard should
run once on a matching pair and stay silent on empty, short or longer
lists and on pairs with a different final string. Editing the list
afterward must preserve the captured text.
The [compiler checks](../tests/contracts/compiler/match_arms.rv)
inspect the generated length and element tests and check that a list
cannot match through the direct renderer.

Run `python3 tools/contracts.py compiler.match_coverage compiler.match_ranges compiler.match_arms language.patterns --stage 2 --seed 1303137 --cases 512 --timeout 1200`
to check [payload matching](../tests/contracts/compiler/match_coverage.rv).
For each arity from zero through eight the test starts with a pattern
that accepts any payload of a chosen variant. It replaces one position
at a time with a string literal. The original arm covers the narrower
arm, and the narrower arm must leave other strings available.

Run `python3 tools/contracts.py language.variants language.diagnostics compiler.syntax --seed 46462 --cases 512`
to check [enum keys and payloads](../tests/contracts/language/variants.rv).
Named fields use declaration order for comparisons, even when passed in
reverse. Generated declarations also check combinations of `copy`, `ord`
and `hash`, repeated modifiers and the requirement that `eq` stand alone.

The [RustV generator](../tests/contracts/language/diagnostics.rv)
checks source files with `check --fast --lib --json`. Replay `0` in
`test_language_operand_diagnostics` for 20 pairs of programs. One
parameter type changes in each pair. The checker must accept the
original and point to the expected token in the changed program.
These cases include callback argument counts, tuple fields, formatting,
iteration, indexing and propagation with `?`.

For integer matches the checker
must accept complete byte ranges and distinguish gaps, empty ranges
and unreachable arms. The test checks the message, line, Unicode column
and UTF-8 byte span. Replay input `1` creates ten independent errors
and expects recovery to stop at eight. The generated files stay in a
temporary directory and are never executed.

Generated JSON and CSV declarations also combine Unicode aliases with
defaults and strict decoding. Replay input `2` for a duplicate name and
`10` for a default of the wrong type. The diagnostic must select the
second alias or the declared type. Each file puts a multibyte character
across byte 1024 to test position lookup with both LF and CRLF endings.

The same suite tries nested type arguments in fields, callbacks, return
types, aliases and trait bounds. A generic record can take an argument.
A type parameter already names a complete type. The checker must flag
`T<int>` with `E0109` on `T`, even in a `where` clause. Replay the original
generated declaration on all three stages with
`python3 tests/compiler/compiler_fuzz.py --declarations --native --seed 20572935 --cases 1`.

## Compare type inference across compiler stages

```sh
python3 tests/compiler/compiler_fuzz.py --inference --native --seed 900000 --cases 384
python3 tests/compiler/compiler_fuzz.py --inference --seed 900094 --cases 1
```

The fuzzer builds small programs around empty lists, option and result
literals, generic calls and stored functions. Later uses through aliases
can supply a missing type. The generator predicts which programs should
compile and checks the emitted code across stages. `--native` adds a
native type check for each distinct accepted program. It never runs the
generated code.

For a rejected program, the test checks the diagnostic code, message,
help, byte range, line and Unicode column. A concrete mismatch should
take priority over an unrelated unresolved type. Seed 900094 creates
65 unresolved variables. The first 64 should get one diagnostic each,
even when an enclosing generic call depends on the same variable.
Use seeds 900190, 900382 and 900286 for 63, 64 and 80 variables.

## Compare numeric literals across compiler stages

```sh
python3 tools/contracts.py compiler.floats compiler.literals compiler.tables --stage 2 --cases 1024
python3 tests/compiler/compiler_fuzz.py --floats --native --seed 0 --cases 10000
```

The [RustV tests](../tests/contracts/compiler/floats.rv) check that
the numeric reader stays within the supplied bytes. Replay
`python3 tools/contracts.py compiler.floats --replay 14107186579627998266`
to check a decimal point after an incomplete suffix. Replay `0` to
try every possible pair of bytes following `f`. The tests also compare
emitted literals with exact multiples of one eighth. The
[table checks](../tests/contracts/compiler/tables.rv) compare signed
and unsigned bounds with bit masks, test the final representable
cursor position and reject misplaced exponent separators even when a
caller supplies the token directly. The second command mutates digits,
separators, precision suffixes and exponents. It compares
diagnostics and the code emitted for each accepted program across stages.
The native checker type-checks batches of accepted functions. The mutation
fuzzer never runs the mutated source. To reproduce a difference use the seed in
the reported source comment with `--cases 1`.

## Check native record layouts

Run `python3 tools/contracts.py compiler.abi --stage 2 --from-input 0 --cases 9`
to cover all nine pairs of PNG and photo prefixes. The test requests
each adapter separately and both together. It then registers either
name or both as built-ins and checks which adapters remain necessary.

Run `python3 tools/contracts.py compiler.abi --stage 2 --cases 512 --seed 918808`.
Use `--from-input 0 --cases 33` to check each parameter count from
zero through 32. The tests compare entire C declarations and wrappers,
including the explicit empty argument list, parameter order and the
one-byte boolean result. For each read-only or writable window they
check the element type, the 64-bit array count and how adding a final
borrowed parameter changes the returned lifetime.

The depth test constructs a chain of records with a scalar at the leaf
and compares the C declarations in dependency order. Reusing the same
root as an argument and result must emit each record just once.
Replay inputs 0, 1 and 2 for 127, 128 and 129 levels. The last one must
stop at the first unsupported record and name it in the diagnostic.

## Check package imports

Run `python3 tests/compiler/compiler_fuzz.py --imports --native --seed 0 --cases 2000`.
Each input exercises four source files. The fuzzer checks the location
and text of each error, including which names can appear in suggestions.
For accepted programs it compares emitted Rust between compiler stages.
The native check type-checks accepted samples without running them.
Use `--seed 9 --cases 1` for a misspelling of a private function.

Run `python3 tools/contracts.py compiler.module_names compiler.module_binding --stage 2 --cases 256 --seed 955310`.
The tests supply each prefix of an import through a callback that
indexes only that prefix. They check where UTF-8 module names end,
which private names can appear in suggestions and whether each edit
fits the original token list. Replay 0 to check empty input, too many
interfaces, a missing declaration and a deletion at the end of a file.

Run `python3 tools/contracts.py language.diagnostics --stage 2 --from-input 0 --cases 7`
to check owned HTTP callbacks, borrowed captures, mutation, arity and
return types. Each check compiles a handler without opening a listener.
The tests compare character columns with byte offsets after Unicode text.

Run `python3 tools/contracts.py compiler.package_scope language.diagnostics --stage 2 --cases 128 --seed 886405 --sdk-coverage`.
The resolver tests compare the modules it visits with reachability in a
small graph. They include cycles and self references and check the byte
ranges replaced when exported names collide.

The language test creates local packages that export the same module and
type names. It checks that qualified imports select the intended types
and that ambiguous imports, unknown dependencies and private field access
report the right source file and exact token span. Use
`python3 tools/contracts.py language.diagnostics --stage 2 --replay 0 --sdk-coverage`
to repeat the ambiguous import case with a measured SDK.

## Check field visibility across modules

```sh
python3 tools/contracts.py language.diagnostics --stage 2 --seed 819973 --cases 256
python3 tools/contracts.py language.diagnostics --replay 0
python3 tests/compiler/compiler_fuzz.py --fields --native --seed 0 --cases 270
```

The [RustV generator](../tests/contracts/language/diagnostics.rv)
writes three files. A record and its methods share a module. A client
in another module can call public methods, read public fields and update
them directly. The client cannot construct a record that has private
fields or read, write or bind a hidden field. Replay `0` to check the
location reported for a constructor with explicit type arguments.

The stage comparison uses 27 operations per cycle. It varies payloads,
module aliases and generic arguments. Rejected programs must identify
the expected field or constructor at the correct UTF-8 byte offset
and character column. Accepted programs must produce identical generated
code across stages. `--native` also type-checks accepted programs in
batches. Use the failing seed with `--cases 1` to repeat one case.

## Compare record schemas across compiler stages

```sh
python3 tools/contracts.py compiler.record_metadata language.records --stage 2 --cases 1024
python3 tests/compiler/compiler_fuzz.py --records --native --seed 0 --cases 10000
```

The [record contracts](../tests/contracts/language/records.rv) read
old JSON, CSV and TOML data. They check that an omitted field gets its
default and that an explicit null, empty string or false value survives.
They also check output names, unknown fields and unsigned integer bounds.

The compiler check varies field order, aliases, optional defaults, type
parameters and strictness. Seeds divisible by 11 generate valid declarations.
All three compilers must accept them and emit identical code. Each remaining
case changes one field and must produce the expected diagnostic, with valid
UTF-8 positions. The native checker type-checks groups of up to 16 accepted
records. To replay a declaration, use its seed with `--cases 1`.

## Read the evidence

- A selector names an area such as `language` or a suite such as `stdlib.text`. An unknown selector stops the command before it copies sources or writes a report.
- `--list --json` reports cases, source files, explicit function calls and missing names. Each suite’s `properties` list identifies test cases that request input trials. Discovery uses the same module registry and export rules as the [migration inventory](../tools/stdlib_progress.py). It counts public `std` functions with RustV bodies, including those using host operations. Constructors, prelude built-ins, private helpers, engine bindings and SDK packages are outside that count. See [bundled package coverage](#measure-bundled-sdk-packages) for the separate SDK inventory.
- Compiler suites link the current `compiler/*.rv` sources into the test program. The runner reads native LCOV data and reports executed compiler lines, branch outcomes and functions with no line hit. A direct call in a test file is a source reference. It does not measure the paths inside an installed library.
- `--strict` checks the full inventory and fails on missing direct calls, compiler functions with no line hit or kernel exports with no entry hit. Adding `--measure-stdlib` also requires an execution hit on each tracked public RustV standard library and core Lantern function. Use `--list --strict` for a source-only check. With `--json`, seeds and replay inputs are decimal strings to preserve all 64 bits.
- The source inventory includes RustV's Lantern bindings and the SDL slices in `stdlib/sdl/src`. Initializing the separate `stdlib/lantern` and `stdlib/rustv-sdl` repositories leaves the inventory and run fingerprint unchanged.
- `make check-contracts CONTRACT_FLAGS=--require-all` enables both checks and requires at least one input trial to reach every RustV body in the source inventory. Input trials must cover every measured helper, compiler line and reported branch outcome. Each named entry must run during a trial in a test that references it. A hit alone does not establish correctness or safety on other inputs.
- Reports from `--require-all` include `full_check.passed` for the combined outcome and `full_check.gaps` for unmet coverage requirements. The `full_check.require_compiler_trials` flag identifies runs that require compiler line and branch coverage during trials. The `full_check.require_case_references` flag identifies checks that match references and hits in the same test. Earlier saved checks retain their original result. Check individual suite results for failed cases. The `timeout` field records the per-batch budget in seconds.
- Also run the [stage comparisons](toolchain.md#bootstrap) and the [randomized frontend checks](../tests/compiler/compiler_fuzz.py) with `python3 tests/compiler/compiler_fuzz.py --native --seed 0 --cases 5500`. Review contracts when a port changes. Passing tests cover the inputs exercised by the suite.
