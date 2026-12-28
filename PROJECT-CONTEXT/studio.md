# RustV Studio

The Linux IDE lives under [tools/ide](../tools/ide/README.md). Read the
[Studio guide](../docs/studio.md) for user actions and limits. The SDK
driver dispatches `rustv ide` to the sibling executable in
`bootstrap/{compiler,sdk}.rs`. Keep this dispatch small so a CLI-only kit
does not require a desktop or link GTK. The first adapter targets Linux.

## Build and verify

`make ide` uses the combined [developer kit](lantern.md). The
[build rules](../mk/ide.mk) emit ordinary RustV as one module and use
`build --native-host` on native RustV in `tools/ide/linux`. Both steps
must use the same compiler and libraries. Use `make stage-ide STUDIO_KIT=build/kit`
after building a Linux portable kit. The package checks and developer
receipt require `rustv-ide`. Install GTK 3, GtkSourceView 4 and WebKitGTK
4.1 before linking. Xvfb and XCB XTEST support embedded desktop windows.

```sh
make check-ide-desktop check-developer-kit
python3 tests/sdk/sdk_package_list.py
make docs
python3 tests/sdk/docs.py
```

The [tests](../tests/programs/ide/README.md) use temporary projects,
a loopback chat fixture and a local executable. The alternate desktop
entry point runs production code under a private display. No cloud
account or test mode in the shipped executable is required.

## Contracts to preserve

- Keep GTK calls on the main thread. Signal handlers enqueue actions.
  `linux/jobs.rv` moves subprocess pipes off the UI thread. The editor
  uses Unicode character offsets, LSP uses UTF-16, and packet length is
  in bytes. `protocol.rv` is the conversion boundary.
- `runner.rv` runs the actual compiler output. Desktop previews use
  authenticated Xvfb and forward input to the app. Web previews load
  an explicit loopback origin from a complete stdout line. A preview
  is not a sandbox for application code.
- `notebook.rv` freezes the current surface before opening the draft.
  `reviews.rv` publishes the note record and its PNG together. Run and
  note numbers are local to the project and run respectively. Rebuild
  `review.md` from the records. Never use a path supplied in a note to
  open an image. Keep comparison pins out of the PNG.
- `chat.rv` and `context.rv` hold approval scopes and conversation in
  memory. A project cannot grant itself permission. `models.rv` keeps
  model names and effort separate and queries Ollama's model list
  only on a picker request. Use net and http_stream so the portable
  IDE works without the optional HTTP component.
  LSP declarations attach the returned signature. The range covers
  just the name. `activity.rv` accepts
  public progress events only. `proposals.rv` validates ordered, unique
  matches against the exact original buffer and revalidates checked
  subsets before applying a single undoable edit. Agent mode can write to
  disk. `changes.rv` watches the snapshot’s parent folders and refreshes
  Inspector. Keep the line alignment and final before/after list bounded.
  Recheck the current file
  before offering restoration. Preserve dirty tabs and concurrent edits.

Live account compatibility depends on provider versions. Verify new
flags against the provider CLI and add synthetic responses to
`tests/programs/ide`. Other desktop platforms need their own adapter
and packaging checks.
