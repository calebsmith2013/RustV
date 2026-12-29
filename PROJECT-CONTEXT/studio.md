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
  in bytes. `protocol.rv` is the conversion boundary. `refactor.rv` preflights
  the entire workspace edit and opens any missing tabs before applying
  spans. Recheck all affected buffers and disk versions at Apply. The
  designer uses a separate temporary package for analysis because its
  sources are compiled independently from the generated app.
- Design opens `layout.form` directly. `canvas.rv` and `form_layout.rv`
  share the source buffer and its undo history with Code. Preview property
  drafts locally. Before applying, check the original text, rebuild through
  `std forms` and use `document_changes` for one undo. Keep choice rows and
  fields bounded on screen. `edit_review.rv` checks form proposals before
  manual or automatic application, including partial selections. The
  `form-designer` command runs the independent project-owned designer in a
  private display. Keep it available for customized projects.
- F6 uses `form_trial.rv` and `std forms` to test an immutable layout
  without saving or invoking callbacks. `trial_view.rv` renders at most
  24 fields per group. Only page transitions validate. `trial_run.rv`
  records the exact LF buffer hash as the run source. F8 draws just the
  test surface, including visible answers. Ctrl+L attaches the definition
  from that run, never the answer. See `trial_checks` in the desktop suite.
- `search.rv` records character and byte offsets. File masks narrow
  the background search before the scan limit. `replacements.rv` validates
  just the listed hits on a worker. `replace_review.rv` freezes their order
  and reuses the compiler edit preflight. `project_undo.rv` keeps the latest
  multi-tab batch in memory. Skip manually restored tabs and reject all
  on a newer edit. Test with `tests/programs/ide/replacements.rv`,
  `project_replace_checks` and `large_review_checks` in the desktop suite.
- Keep project edits responsive up to the search limit. The tab strip in
  `editor.rv` follows the selected tab. `linux/editor.rv` keeps the original
  source buffer and undo state even before first display. Create a view only
  on activation. Grouped edits suppress redundant Studio change signals and
  explicitly sync the server, queued request, search and dirty badges.
  Exercise the buffer lifetime with `background_tab_checks`.
- `external.rv` samples the active file stamp. `reconcile.rv` and
  `merge_review.rv` work in line ranges of the last saved version. Reload
  and merge preserve undo. Save is a separate checked write. Do not
  recycle choices if the base, interval or either replacement changed.
- `preferences.rv` stores view options and a bounded recent list outside
  the project. Merge only the changed setting under the state lock.
  Search workers use unsaved buffers and recheck a hit before using it.
- `runner.rv` runs the actual compiler output. Desktop previews use
  authenticated Xvfb and forward input to the app. Web previews load
  an explicit loopback origin from a complete stdout line. A preview
  is not a sandbox for application code.
- `notebook.rv` freezes the current surface before opening the draft.
  `reviews.rv` publishes the note record and its PNG together. Run and
  note numbers are local to the project and run respectively. Rebuild
  `review.md` from the records. Never use a path supplied in a note to
  open an image. Keep annotations out of the PNG. `gallery.rv` and
  `archive.rv` limit thumbnail work to the visible page and search note
  metadata without decoding every PNG. A web capture must use the web
  widget itself so a phone-width capture never includes side gutters.
- `callouts.rv` validates the optional `marks` field. `annotations.rv`
  handles drawing tools, shot-local undo and numbered lines. Only
  `linux/marks.rv` draws the overlay. Preserve `OriginalEvidence` encoding
  for unmarked records so saved retest links survive the schema change.
  Include coordinates in both text-only and image approvals. Run
  `test_numbered_screenshot_marks` and the desktop suite. Reset composer
  undo on programmatic draft changes so it cannot expose a different draft.
- `retest.rv` takes a second frame before changing the layout or reuses
  the exact F8 draft. `linux/comparison.rv` shares one camera and compares
  decoded pixels for equal sizes. The optional `prior` and `proof` fields
  in a note identify immutable evidence separately from resolution. Lock
  runs in ID order and publish the new image before updating the prior
  note. Report a subsequent failure as a warning to avoid duplicate saves.
  Agent context follows explicit selections only. Keep large sheet records
  boxed in `Studio` so unoptimized event chains fit a normal process stack.
- `chat.rv` and `context.rv` hold approval scopes and conversation in
  memory. A project cannot grant itself permission. `models.rv` keeps
  model names and effort separate and queries Ollama's model list
  only on a picker request. Use net and http_stream so the portable
  IDE works without the optional HTTP component.
  LSP declarations attach the returned signature. The range covers
  just the name. `proposals.rv` validates ordered, unique
  matches against the exact original buffer and revalidates checked
  subsets before applying a single undoable edit. Agent mode can write to
  disk. `changes.rv` watches the snapshot’s parent folders and refreshes
  Inspector. Keep the line alignment and final before/after list bounded.
  `restore.rv` computes inverse edits on a worker using captured text
  from modified files. Keep added and removed files read-only. Reuse
  `replace_review.rv` for selection, preflight every selected disk and
  buffer version and apply only to tabs. A stale unchecked file must
  not block its siblings. See `tests/programs/ide/restore.rv` and
  `restore_checks` in the desktop suite.
- `activity.rv` decodes public updates. Keep reasoning blocks, raw shell
  arguments and tool output out of chat and timeline rows. `worklog.rv`
  pairs concurrent tools by provider ID, including Claude's separate
  start, input summary and result. Batched events have no duration.
  `timeline_panel.rv` reuses rows across filters. The 128-entry window
  prefers to keep active operations. `linux/follow.rv` compensates for
  removed rows above a paused reader. Exercise turnover and message
  boundaries in `tests/programs/ide/desktop/main.rv`.
- `prompts.rv` validates shortcut names and literal text. Only an explicit
  save writes `studio-prompts.json` in the user state directory. Keep the
  compare and replace under the same directory lock. `prompt_panel.rv`
  reads on startup and refreshes when opened. Recheck the draft before a
  library insert. Slash completion shares the @ menu but never its
  attachment path. A draft change cancels a queued Ask. Test concurrent
  edits in `tests/programs/ide/prompts.rv` and the UI in `prompt_checks`.
- `mentions.rv` matches an inline @ query at the caret. Only an explicit
  choice removes the query. `context_picker.rv` uses the same ranked
  rows. Keep checked IDs, selection text and diff snapshots stable across
  filtering and the agent’s final disk scan. Preview images by run and
  note number, including pins from a different run. Reset and Cancel
  preserve approval. Apply changes as a group and revoke on scope changes.
- `approval.rv` reviews an immutable request. Keep the last launched
  text and note digests in memory per chat. The live draft may change
  during a reply. Never enable approval or sending in the receipt.
  Use the Unicode offsets recorded during construction for jumps and
  local comparisons. Never infer section boundaries
  from user text. Recheck the prompt and attachments at launch even
  after successful thumbnail verification. `threads.rv` keeps six chats
  per open project and always clears the grant on a switch. Move output
  views with their buffers so GTK selection and layout marks stay valid.
- Keep completion timing in the progress strip and Activity. A second
  footer can displace the entire answer above a long draft. The queue
  fixture releases each reply only after its preview has loaded so a
  slow thumbnail cannot change the scenario being tested.
- `outbox.rv` and `followup.rv` keep one queued Ask tied to the current
  provider job. Always review and recheck the exact draft, live sources,
  note metadata and image digests. Only that successful job may supply
  the one pending exchange in History. A stale sheet becomes read-only.
  A stop, error, open review or changed context holds the draft. Never
  chain a queue, grant future approvals or queue Agent or Edit.
- `request_changes.rv` compares the latest receipt and the outgoing
  packet. Strip the known quote wrapper only within the indexed passage
  so file line numbers match the editor. The optional version grant adds
  exact live attachment and edit target contents to the scope. Each
  one-time confirmation checks those versions regardless of the grant.
  Test with `tests/programs/ide/request_changes.rv` and `version_checks`
  in the desktop suite.
- `replies.rv` marks only complete code fences as blocks. The adapter
  reads the current text tags so closing or switching chats drops their
  actions too. `block_panel.rv` holds the target range during a modal
  review. Recheck the tab and file contents. Selecting text in a preview
  can clear the editor’s primary selection on X11. Keep the reviewed
  range and highlight the result with a separate tag. Exercise this in
  `block_checks` and `tests/programs/ide/replies.rv`.
- Side by side is a read-only stack page in the six text reviews.
  `dual_source.rv` uses the exact review inputs and checked proposals.
  `alignment.rv` builds a bounded visual map off-thread. Never drive
  edits from that map. Zero line numbers represent display gaps or folds.
  `linux/paired.rv` preserves original bytes and line numbers for copying.
  Bound GTK layout to 768 aligned rows. For larger maps, search the
  full version in an unmounted buffer with the same row coordinates.
  Keep the parent mounted, its search independent and its actions inactive.
  Check `tests/programs/ide/alignment.rv` and `paired_checks` in the desktop suite.
- A sheet is a transient GTK window. Keep polling jobs, frames and
  diagnostics while it is open. `shortcuts.rv` supplies the main bindings
  and searchable keyboard guide. `linux/follow.rv` follows the final GTK
  scroll range until manual scroll or selection. Avoid setting unchanged
  button labels on every tick because GTK recreates the child widget.
  Reset the context preview adjustment directly. An animated scroll can
  still be pending when the user switches pages and closes the picker.
  Reproduce this path with `G_DEBUG=fatal-criticals make check-ide-desktop`.

Live account compatibility depends on provider versions. Verify new
flags against the provider CLI and add synthetic responses to
`tests/programs/ide`. Other desktop platforms need their own adapter
and packaging checks.
