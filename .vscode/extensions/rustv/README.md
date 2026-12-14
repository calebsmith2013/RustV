# RustV Language Tools

Edit RustV applications and Lantern games in Visual Studio Code. Open any `.rv` file for syntax highlighting. Install a development RustV SDK with the `lsp` command to enable the language tools.

- Complete standard-library and Lantern calls, local imports, constants and functions. Hover for signatures, nearby comments and playground support. Type a comma inside a call to see the active argument.
- Use **Go to Definition**, **Find All References** and the Outline view across local project files.
- Check unsaved sources for compiler errors, apply spelling and import quick fixes and run **Format Document**.

## Start

1. Put `rustv` on PATH or set `rustv.server.path` in user settings to the absolute path of your RustV executable. For a source checkout run `make compiler` and select `build/rustv1`. Run `make docs` for the complete offline API catalog.
2. Open a trusted RustV project and a `.rv` file. Try [the local modules example](https://github.com/ktheindifferent/RustV/tree/main/examples/modules) and jump from `day.score` to its definition.
3. After switching compilers choose **RustV: Restart Language Server**. Check the RustV output channel if the compiler is unavailable.

The server uses local files and the SDK's offline manual. It does not run your program or Cargo build scripts. Check projects with external Rust imports explicitly from a terminal. Syntax highlighting works with the server disabled, including in restricted mode.

[Project and compiler guide](https://github.com/ktheindifferent/RustV/blob/main/docs/toolchain.md) · [Report an issue](https://github.com/ktheindifferent/RustV/issues) · [GPL-3.0-only](https://github.com/ktheindifferent/RustV/blob/main/LICENSE)
