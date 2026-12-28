# RustV documentation

Browse the [API guides by task](api.md) or use the [searchable API index](index.html#api) after building the site. Each call has its own link, signature, import, description and worked example. Start with [writing a compressed archive](api/archive.md) or [reading a station log](sequences.md).

Read the [getting started guide](getting-started.md), [design principles](principles.md), [language reference](language.md), [collections walkthrough](collections.md) and [standard API](standard.md). Explore [command-line development](cli.md), [visual development](lantern.md), [art and project files](lantern-assets.md), [music with Lantern](lantern-music.md), [Lantern for the web](lantern-web.md), [RustV-SDL](sdl.md), [system interfaces](system.md), [Rust imports](rust-import.md), [C and C++ libraries](native.md) and [the native toolchain](toolchain.md). Try the [command-line recipes](ports.md), query a [SQLite snapshot](sqlite.md), or serve a page over [loopback HTTP](local-http.md). See [portable SDKs](portable-sdk.md) for cross-compilation.

[Open RustV Studio](studio.md) to edit, run and review an app with screenshot-backed notes and optional AI assistance on Linux.

[Build a local CSV dashboard](web-forms.md) with file uploads, charts and a resumable event feed.

[Build text models](text-models.md) with byte pair tokenization, trainable embeddings and ranked sampling.

[Train an image classifier](learning.md) and draw on a pad that runs the model in Lantern.

The [kernel guide](kernels.md) builds a freestanding x86-64 UEFI program and boots it in QEMU.

The [Arduino and firmware guide](boards.md) shows how to compile a board program, [read a Modbus station](boards.md#read-a-register-station) and send a serial capture to a local MQTT broker.

## Find an example

Press `/` or Ctrl + K (Command + K on a Mac) to search the interactive site. Choose **Examples** to find a worked program or **Types** to look up a record and its fields. The up and down arrows move between results, including across pages. Press Enter to follow the selected link and Escape to dismiss the search.

Try `returns:archive.Writer` to find constructors and `takes:archive.Writer` for operations on an open writer. **Run here** executes a browser example in place. **Playground** opens the editor with the program and its supporting files. Open **Reading view** for printing or offline reading without JavaScript.

Choose **Worked examples** in the API index to browse programs by task. Search for `uses:seq.map` or combine calls with `uses:archive.file uses:archive.finish`. The same queries work in the site search. Calls written with an import alias are indexed under the original module name.

The download button above a complete program saves `main.rv` or a ZIP containing the source and its supporting files. To keep edits, download from the playground instead. To reopen a browser project from either edition, choose **Files** in the playground, then **Open a RustV project ZIP**. Extract native projects before building them with the SDK.

## Build a local copy

Use Python 3.11 or later with `markdown-it-py`, Node.js 20 or later, Rust, GNU Make and the matching `wasm32-unknown-unknown` standard library. If the target is absent, `make docs-toolchain` reads the local rustc distribution manifest, checks the target archive's SHA-256 and installs it into `build/`.

```sh
make docs-toolchain
make docs
python3 -m http.server --bind 127.0.0.1 --directory build/site 8080
```

Open [the local site](http://127.0.0.1:8080/) or open `build/site/index.html` directly in a browser. The same offline site is in `build/rustv-docs.zip`. The build includes local fonts and notices for the fonts and WebAssembly dependencies. No build target deploys a site, creates a tag or makes a release.

## Read and print offline

Choose **Reading view** in a guide or open `build/site/read/index.html`.
This edition works with JavaScript disabled. It includes a linked contents
page, the guides and source examples, a [list of tutorial programs](playground.md#follow-the-lessons)
with sample input and output, and a single page of API signatures you can search
with your browser's Find command. Choose a call name for its description and
example. Choose a type for its fields, then expand the list below the fields
to find the calls that accept or return it. Use **Download source** to save a program as
`main.rv`. For examples with embedded files, **Download project** keeps
the source and supporting files together in a zip. Extract it before building.
The Lantern gallery includes still frames, source files and downloadable
replays where available. Open **Interactive view** to run a lesson or
use the full search.

To save a chapter as a PDF, use the browser's Print command. The print
layout wraps code and removes the navigation. Keep the extracted site
directory together to preserve relative links, fonts and illustrations.
The build checks links from the original Markdown. `make check-docs` also
checks the generated HTML links and code samples inside the offline zip.

## Run lessons from an installation

Run `make sdk-linux-playground` after setting up the [documentation
toolchain](#build-a-local-copy) to put the Linux compiler, browser editor
and HTML exporter in one archive. Extract
`build/rustv-linux-playground-sdk.tar.gz`, open `site/index.html`, and try
[Sky Parade](index.html#play/parade). You can also
[export a game from the terminal](lantern-web.md#export-from-the-terminal)
with the included `rustv1`.

The Linux SDK includes the guide sources, `docs/tutorials/lessons.json`, the tutorial programs and stand-alone `examples/*.rv` files. Build a lesson directly from the SDK, or check them all from a matching RustV checkout.

```sh
"$RUSTV_SDK/rustv1" build "$RUSTV_SDK/docs/tutorials/contrast.rv" -o contrast
./contrast
python3 tools/check_staged_sdk.py "$RUSTV_SDK" --all-lessons
```

The checker runs each supported lesson with its sample input and compares stdout, stderr and the exit code. Native visual lessons require the [engine-enabled SDK](lantern.md). For [color and palettes](color.md), the terminal and browser examples can run independently of the native engine.

## Build an offline game pack

Try **Paint a koi**, **Write a tune** or **Spin stars** in the interactive
[Lantern gallery](index.html#gallery). Each shortcut opens an editor.
Choose **Apply & run** to try a change and see it in the RustV source.
An edited draft stays local. Shared links always open the source for review
before you run it.

Open the [Lantern gallery](index.html#gallery) in the manual to play each lesson in the editor. The site generates a preview from the lesson itself. A game’s `gallery` entry in `tutorials/lessons.json` sets its display order, title, topic, short introduction and frame number. If the lesson has an example recording, that recording drives the preview.

In a game lesson, choose **Add sample tests** under [Project tests](playground.md#run-project-tests).
These files come from the same templates as `rustv new --lantern --with-tests`.
Choose **Run tests** to check your edits, or **Download** to keep the project.

Run `make lantern-starters` to build the manual and export every game through
the playground. This path needs the [documentation toolchain](#build-a-local-copy)
and works without a Lantern SDK. Extract `build/RustV-Lantern-starters.zip`
and open `index.html`, or open a game's HTML file on its own. Choose **Save
RustV source** or **Save RustV project** in the game to keep a copy to edit.
The `source` folder also holds the original programs, assets and example
recordings. With Playwright installed, run
`node tests/browser/lantern_gallery.cjs --playground` to test the extracted archive in
Chromium and Firefox.

To compile each game to WebAssembly, build the site with `make docs` and run the following in the source checkout with the Lantern Web SDK.

```sh
python3 tools/build_lantern_gallery.py --sdk /path/to/sdk
node tests/browser/lantern_gallery.cjs
```

Open `build/lantern-gallery/index.html` to play or extract `build/RustV-Lantern-games.zip` on another machine. The archive includes game sources, assets and example recordings. This pack uses the compiled LanternEngine. Check the [engine notice](lantern.md#engine-source-and-licensing) in the pack’s `README.txt`. The manual uses the teaching interpreter and remains separate.

## Check standalone games

Use `rustv1 web --playground` to [export a game from the terminal](lantern-web.md#export-from-the-terminal).
After building the manual and compiler, run `python3 tests/sdk/playground_export.py`
to compare every exported gallery game byte for byte with the editor's output.

Run `node tests/browser/project_browser.cjs /path/to/sdk` with Playwright, Chromium and Firefox to check [Star Ferry](index.html#play/ferry) through attachment editing, ZIP downloads, HTML export, reimport and a desktop preview.

Run `node tests/browser/source_tabs.cjs /path/to/sdk` to check a multi-file project's source tabs, diagnostics, ZIP download, native execution and offline player. This test also works with the portable SDK.

Run `node tests/browser/completion_browser.cjs` for keyboard and touch interaction with [call suggestions](playground.md#find-a-call-while-editing). The test opens the built manual offline in both browsers. `node tests/browser/completion.cjs` checks name resolution and edits without a browser.

The [Lantern web guide](lantern-web.md) covers the two export paths. With a matching Web SDK, run `python3 tests/sdk/web_target.py /path/to/sdk --browser` to compare the application modules against native frames and play the generated HTML offline in Chromium and Firefox. `node tests/browser/docs_browser.cjs` separately checks exporting and reopening the playground interpreter.

## Maintain the guides

Edit the Markdown files here. Add new pages to the navigation in `tools/build_docs.py`. Keep repository links relative to the guide. The generator checks headings and copies linked source examples for offline reading. Document each new standard module in the reference and add a test that calls it through RustV.

Mark RustV snippets with `rustv` and Rust host code with `rust`. The
interactive guide and reading view label both languages. Only RustV
blocks get links to RustV calls and matching lessons.

For a complete program in a chapter, start the code fence with
`rustv playground id=escaped-text`. Choose a unique, stable ID so bookmarks
survive edits. Append `assets=ferry` to include the files from that lesson.
Use `args=-n2 Sam` at the end to supply sample command arguments. Put
quotes around an argument containing spaces.
Both editions offer a download, and the interactive chapter links to the
playground. If the program prints text, follow its source with the exact
output in a `text` fence, as in the [station log](sequences.md#build-a-stop-report).
The playground also shows this sample under **Original output**. Keep
the setup in the paragraph immediately before the program and a suggested
edit or explanation in the first paragraph after it. The editor displays
these paragraphs under **About this example** and the examples index
includes them in searches.
Add the expected output to `guide_outputs` in `tests/sdk/docs.py` to check it
against both the compiler and the browser.
If a chapter repeats an existing lesson verbatim, use a plain `rustv`
fence. Both editions link to that lesson and reuse its project files.

Write API guides in `docs/api/<module>.md`. Follow [the archive guide](api/archive.md) for the structure. Use one page title and introduction, then a second-level heading for each task. Explain the setup and expected behavior, followed by a fenced `rustv` example. Add a third-level heading for each call demonstrated by the example. Put the exact name in inline code and start its description with a short sentence for search results. Register a new module in `GROUPS` in `tools/docs_guides.py` and link to it from [the guide directory](api.md#browse-by-task).

For modules imported with `use std`, also link the module name in the [standard library tables](standard.md) to its API guide. The offline checks compare those links with the compiler's module list.

Mark an example `rustv playground` when the whole program can run in the worker. To include an existing tutorial’s project files, append `assets=ferry` or the appropriate lesson ID. Keep browser calls together so every supported call has a runnable example. If the initial run prints text, put its exact standard output in a `text` fence immediately after the source, as in [the sequence guide](api/seq.md).

After the source and any output, you can add a short exercise or a verification step. Tell the reader what to change and how to recognize the result. These paragraphs appear below the program in both editions. In the playground, **About this example** keeps the explanation and exercise together below the editor. Give each new program its own task heading.

For an example that imports a Cargo dependency, use a fence such as `rustv cargo=rust_url`. The name selects the directory under `examples/` that supplies `Cargo.toml` and `Cargo.lock`. The project ZIP includes both files and the exact `main.rv` shown on the page.

The build checks coverage against the compiler and SDK exports, runs the browser programs and verifies printed samples before replacing the local site and ZIP. If an import or language feature is missing, run `make docs` to rebuild the matching browser compiler. `make check-docs` also checks recorded input, native results and the reading edition.

Give each new public type a third-level heading in [API types and fields](api-types.md). Explain how to obtain a value and list each public field as inline code, such as `int width`. The generator checks the field names and types against the source and checks that every type in a call signature has a destination.

To check changes to the compiler or API guides, run `make compiler` and
`python3 tests/sdk/docs_api.py --from-source --check`. This reads the current
Markdown and attached files using the manual generator. It works with
the documentation Python dependencies and leaves the website untouched.
Add `-j 1` on machines with limited memory.

To compare the seed compiler and the two generated stages, run
`make compiler build/rustv2` and `python3 tests/sdk/docs_api.py --from-source --stages`.
This compares the generated modules, callbacks, C headers and slice bindings
byte for byte. Each stage type-checks examples that import SDK packages
or Rust crates, since these imports require a complete project.

Omit `--from-source` to check the built manual. With `--check`, the
compiler type-checks Lantern examples against the core SDK interface.
`make check-docs-api` runs the full build. These checks never run native
examples. The Rust interop example uses the locked `examples/rust_url`
project and needs its Cargo dependencies cached locally.

For native game builds and host callback checks, set `RUSTV_LANTERN_SDK`
to a matching SDK directory or run `make compiler-lantern`. Without it,
the full build checks games using the public interface and emits the
host callbacks. The host callbacks themselves need the engine’s Rust types.

The [playground guide](playground.md) links every lesson. Update the starter sources and `tutorials/lessons.json` together. The browser gets its syntax and token positions from the compiler in `playground/wasm/frontend.rv`. Runtime operations live in `playground/*.js`. The [WebAssembly bridge](../playground/wasm/bridge.rv) calls SDK functions compiled from RustV's [playground manifest](../playground/Cargo.toml). Run `make check-docs` to compare the lessons with native builds and test the worker limits. Run `make check-lantern` after [initializing the engine and SDL submodules](lantern.md#build-the-development-sdk) for the native drawing and window checks.

The comparison harness uses Node.js 20 or later. With Playwright, Chromium and Firefox installed, run `node tests/browser/docs_browser.cjs` to exercise keyboard navigation, diagnostics, saved files, overlays, drawing and phone layouts. The browser test opens the same build from disk and under a temporary loopback `/RustV/` path.

Run `node tests/browser/sprites_browser.cjs` to check painting, undo, source edits, PNG downloads and touch layouts with Chromium and Firefox.
Run `node tests/browser/tiles_browser.cjs` to paint and flood fill a map, check transparent PNGs and run the edited program offline.

Run `node tests/browser/targets.cjs` to check project guidance across the playable
examples. Run `node tests/browser/targets_browser.cjs` to check source selections,
local commands and narrow screens.

For [function exercises](playground.md#practice-with-function-checks),
run `node tests/browser/lesson_checks.cjs` in the worker and
`python3 tests/compiler/lesson_checks.py` on extracted projects. Run
`node tests/browser/challenges_browser.cjs` to test hints, tracing, saved progress
and project downloads in Chromium and Firefox.

Run `node tests/browser/trace.cjs` to verify the history and profile. With Playwright, run `node tests/browser/trace_browser.cjs` to exercise source navigation, live frame stepping, errors and phone layouts.

Run `node tests/browser/creative_browser.cjs` to open each gallery tool, repaint the
koi, stamp both sides of the pond, save a print and revisit a draft.

Run `node tests/browser/melody_browser.cjs` to play a score, check the stereo
WAV, edit a chord on a phone and undo changes across tracks.

Run `node tests/browser/lens_browser.cjs` to play Moon Lens with two simulated
fingers. Run `node tests/browser/typing_browser.cjs` to type a name, save and
watch the recording, and edit the name again in the downloaded game.

Run `node tests/browser/tune_browser.cjs` to edit a sketch, download its changed
source, cancel and undo changes, then adjust a 64-bit value on a narrow
touch screen. Run `node tests/browser/completion_browser.cjs` to check local
definitions, import suggestions, signature help and spelling fixes.

Run `node tests/browser/docs_read_browser.cjs` for the script-free pages, print
layout, section navigation, downloads and search keyboard controls in both browsers.
