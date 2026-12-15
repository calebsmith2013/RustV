# RustV Language Tools

Edit RustV applications and Lantern games in Visual Studio Code. Open any `.rv` file for syntax highlighting. Install a development RustV SDK with the `lsp` command to enable the language tools.

- Complete standard-library and Lantern calls, record fields, enum variants, methods and named arguments. Select a standard function after a module name to insert a missing import. Hover for signatures, nearby comments and playground support. Type a comma inside a call to see the active argument.
- Use **Go to Definition**, **Find All References** and the Outline view across local project files.
- Search across project files with **Go to Symbol in Workspace**. Include a module or type to narrow the results, such as `deliveries.score` or `Stop.score`.
- Use **Rename Symbol** (F2) to review a checked project edit. Matching named arguments and trait implementations follow the declaration. The server checks the edited sources in memory and skips standard APIs and dependency declarations.
- Check unsaved sources for compiler errors, apply spelling and import quick fixes and run **Format Document**.
- Create a Lantern game from a starter, run its tests and preview it from the editor toolbar.

## Start

1. Put `rustv` on PATH or set `rustv.server.path` in user settings to the absolute path of your RustV executable. For a source checkout run `make compiler` and select `build/rustv1`. The compiler includes API completions and signature help.
2. Open a trusted RustV project and a `.rv` file. Try [the local modules example](https://github.com/ktheindifferent/RustV/tree/main/examples/modules) and jump from `day.score` to its definition.
3. After switching compilers choose **RustV: Restart Language Server**. Check the RustV output channel if the compiler is unavailable.

Keep the SDK directory intact. The server uses local files, the manifest reader and the compiler to verify project edits. A matching SDK manual adds descriptions to standard calls. It does not run your program or Cargo build scripts. Check projects with external Rust imports explicitly from a terminal. Syntax highlighting works with the server disabled, including in restricted mode.

## Make a Lantern game

1. Open a trusted folder. In the Command Palette, choose **RustV: New Lantern Game**. You can start with an empty workspace folder.
2. Search for **Pearlight** or a topic such as music. The list comes from your development SDK. Each starter includes tests. Games marked **Demo recording** include `demo.json`.
3. Enter a new folder name. The editor opens `main.rv`. Choose **Play with Tests** to try the game with the offline manual.

For Pearlight, open `harvest_test.rv`, change the expected score and save. Watch the result change in the preview. Undo the edit and save again to see both tests pass.

## Run a project

Save your changes and open a `.rv` file in a trusted project folder. Choose **Run RustV Project** in the editor toolbar or open the Command Palette.

- **RustV: Run Project Tests** runs `rustv test` in the task terminal.
- **RustV: Play Lantern** opens a live browser preview. The matching offline manual is required.
- **RustV: Play Lantern with Tests** shows results beside the game. If there are no tests yet, choose **Add a test** and save `flight_test.rv` beside `main.rv`. Edit the test to see the result without restarting the game.

Each task starts in the active file's directory. RustV selects the package just as it would from a terminal in that directory. The preview prints a loopback address. To reuse a bookmark, set `rustv.preview.port` to a fixed port. To open the URL yourself, disable `rustv.preview.openBrowser`. Stop a session with **Tasks: Terminate Task** or press Ctrl+C in its terminal.

[Project and compiler guide](https://github.com/ktheindifferent/RustV/blob/main/docs/toolchain.md) · [Report an issue](https://github.com/ktheindifferent/RustV/issues) · [GPL-3.0-only](https://github.com/ktheindifferent/RustV/blob/main/LICENSE)
