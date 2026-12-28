# RustV developer kit for Linux

This directory holds a complete local developer installation with LanternEngine,
RustV-SDL, the board and OS tools, and the standard packages.
Keep the directory together when moving it.

Add this directory to your PATH for the current terminal and build a project
outside the installation folder.

```sh
kit="$PWD"
export PATH="$kit:$PATH"
rustv --version
rustv-kit verify "$kit"
cd "$HOME"
rustv new --web harbor
rustv run harbor
```

Use `rustv new --ui` for a desktop form, `--sqlite` for a database app,
`--ai` for a classifier, `--iot` for a board simulator, `--arduino` for
a sketch or `--os` for a UEFI program. Each option takes a new directory
name. Run `rustv new --lantern --list` to browse game projects. Use
`rustv docs` when your kit includes the offline manual.

The kit uses the matching host Rust compiler identified at the start
of `sdk.version`, the system linker and the Linux libraries needed by
your program. The standard RustV packages work without Cargo. The full
SDK supplies optional external tools such as private Git transport helpers.

To check a moved installation, run the original trusted `rustv-kit`
executable with `verify` and the new path. A matching receipt checks file
contents and owner executability. Keep applications, configuration files
and build outputs outside this directory. For an upgrade, install a
matching new kit alongside this one and change PATH after verification.
