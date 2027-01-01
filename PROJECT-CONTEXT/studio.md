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
receipt require `rustv-ide`, `rustv-mcp` and `rustv-mcp.sha256`. Stage the
[MCP helper](projects.md#project-settings-and-assistant-tools) alone with
`make stage-mcp STUDIO_KIT=build/kit`. Install GTK 3, GtkSourceView 4 and WebKitGTK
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
account or test mode in the shipped executable is required. The
unoptimized test entry point and nested scenarios can exhaust an
8 MiB stack. The recipe raises only the test shell’s soft stack limit
when necessary. Keep `G_DEBUG=fatal-criticals make check-ide-desktop`
in the local verification pass to catch GTK type errors.

The development build with the Graphite theme opened Sky Parade with
`rustv ide --assistant "Sky Parade"` from the directory containing the
project. The window appeared and took focus. Startup coverage leaves
tab transitions, the starter grid, larger review images, Settings and
terminal interactions to the desktop tests. Run `make check-ide-desktop`
with GTK 3 VTE installed, then check the missing-library path without it.
Verify split focus, a background close and Ctrl+Shift+backslash from
both the editor and terminal on a desktop keyboard.

## Contracts to preserve

- [RustV's mark](../docs/assets/mark.svg) appears in the README, manual and
  exported web players. [Studio's mark](../tools/ide/rustv-studio.svg)
  uses the same outline with a Run cutout and mint stroke. Keep it beside
  `symbols.rv` so `embed_text` can bundle it without a parent path. Match
  the paths in the [horizontal logos](../docs/assets/logos/README.md)
  when editing either icon. The offline README needs both icons and the
  logo guide in `mk/inputs.mk` and `tools/package_backend.py`.
- `symbols.rv` writes fixed SVGs into the private asset directory. The
  window switcher and project home button use the full-color
  `rustv-studio` icon. The browser and file tree keep the home symbol.
  `linux/widgets.rv` asks GTK for `rustv-*-symbolic` icons with a system
  fallback. GTK recolors fills, so the strokes form a mask. Check
  `test_studio_symbols` and inspect both scales with `GDK_SCALE=1` and
  `GDK_SCALE=2`. Avoid forcing an icon theme or writing to the user icon cache.
- `layout.rv` shares `toolbar_actions` between project setup and resize.
  Start compact before GTK measures the window. A full toolbar can force
  the window wider than the monitor before the first resize event. Check
  `panel_checks` and leave room for Restart and Stop when showing the
  Quick Open hint. Reproduce the small display with
  `xvfb-run -a -s '-screen 0 900x680x24' build/lantern-developer/rustv ide examples/invoice.rv`.
- Use `code_output` for each `code_preview` target, including New file.
  A plain output widget accepts a source buffer but cannot show source
  line numbers. `linux/widgets.rv` tracks presented sheets in order.
  Read focus in the top sheet since GTK retains focus per window.
- Keep GTK calls on the main thread. Signal handlers enqueue actions.
  `linux/jobs.rv` moves subprocess pipes off the UI thread. The editor
  uses Unicode character offsets, LSP uses UTF-16, and packet length is
  in bytes. `protocol.rv` is the conversion boundary. `refactor.rv` preflights
  the entire workspace edit and opens any missing tabs before applying
  spans. Recheck all affected buffers and disk versions at Apply. The
  designer uses a separate temporary package for analysis because its
  sources are compiled independently from the generated app. Keep the
  TempDir guard alive and use `DesignSources.files.root` for all I/O and
  URIs. The compiler canonicalizes unopened siblings. Run the desktop
  suite with `TMPDIR` set to a directory symlink to exercise F12.
- In `linux/editor.rv`, refresh the syntax class next to the edit before
  signaling a typed character or single Backspace. Highlighting normally
  waits for idle and can lag behind a quote or comment. Insert and delete
  signals precede `changed`. Arm the request there so `schedule` dirties
  the overlay before `service_events` can send it. `completions.rv` starts
  requests immediately for members, calls and two-character prefixes.
  Keep the LSP order in `filter_menu`, moving the exact label to the
  top when the prefix grows. Test `trim_end` followed by `TrIM` in
  `completion_context_checks` so this agrees with a fresh request.
  Keep one trigger through initialization. A hover on the first open
  file warms the server’s SDK catalog outside the interactive query slot.
  `waiting_for_help` requests a short poll interval in `rv_next_event`.
  Yield between expensive paints only while waiting for a reply. Linked
  previews need GTK to finish adjusting both columns before layout checks.
- `line_prefix` reads only the current line up to the caret. Convert the
  column to UTF-16 there. When initialization advertises
  `experimental.rustvCaseInsensitiveCompletion`, send the caret position
  so the server can filter before serializing. Older SDKs need the start of
  the identifier. Ctrl+Space promotes an existing request or list. Enter stays passive on automatic lists. Reuse only the active
  document’s popover controls after dismissal. `after_layout` tracks
  the caret during animated scrolling. A visible GTK popover can stay
  unmapped off screen, so check mapping before intercepting keys. See
  `completion_context_checks` for a fast reply during a long jump.
  `continued_word` verifies both sides of the edit on
  replies and acceptance, including extra imports. Skip repeat lookups
  only while the exact failed prefix continues in the same source.
- For `int.` and similar bare types, accept only a core function whose
  replacement starts at the receiver and ends at the requested UTF-16
  position. Use the original snapshot for offsets if the user kept typing.
  Older SDKs need a second query at the receiver after an empty response.
  Keep that fallback limited to visible core functions on an unshadowed
  type or constructor. Run `G_DEBUG=fatal-criticals make check-ide-desktop`.
  See `tests/programs/ide/protocol.rv`, `receiver_checks` and
  `retry_completions` in the desktop tests.
- GTK mutates a buffer before its change event reaches Studio. The
  `source_revision` serial in `tools/ide/linux/editor.rv` advances even
  inside grouped edits and on reopening a path. `server.rv` compares the
  serial with the last LSP version before forced requests. A delayed
  notification for the same revision needs no second `didChange`.
  `overlay_current` also rejects stale diagnostics and edit checks. Keep
  the immediate completion and sibling-edit cases in `make check-ide-desktop`
  free of a preliminary event pump.
- `completion_edits` in `tools/ide/protocol.rv` validates a second shape
  for dotted enum choices. Require kind 20, a single span from the dot
  to the requested position and exactly `::` plus the advertised name.
  Keep the typed prefix for filtering, and replace the dot in the same
  undo step. See `test_variant_completion_edits` and `mcp_completion_owners`.
- `Completion.owner` reads `data.rustvSdkOwner` on SDK fields and variants.
  Validate the canonical name in `mcp.rv` before Ctrl+M. Never interpret
  arbitrary field names or local variants as SDK paths. Keep keyboard focus
  and the untouched prefix in `mcp_completion_owners` in the desktop suite.
- The Types group requests `textDocument/inlayHint` on demand and turns
  UTF-16 endpoints into checked Quick Open destinations in `locator.rv`.
  See `completion_checks` in the desktop suite.
- `palette.rv` displays `commands.rv` actions and terminal choices in
  a sheet so provider events can keep draining. Keep the displayed
  action order stable. On an empty query, rank recent choices and safe
  navigation actions first. `quick_view.rv` abbreviates file descriptions
  only after ranking by the complete path. Check the session, run or job on
  activation and dispatch through the regular action handlers.
  `sheet_keys` adds GTK clicked accelerators. Target actual buttons
  in that sheet and install the bindings after creating those buttons.
  The search field handles plain Enter. Ctrl+Enter activates Choose.
  `palette_checks` covers paging, stale choices and Quick Open.
  `terminal_checks` covers switching from terminal lists to Commands.
- Quick Open routes live compiler results by request ID in `server.rv`
  and `quick_open.rv`. Validate `locator.rv` destinations against the
  preview and reread unopened files before visiting them. Reuse editor
  buffers, including hidden tabs. Preserve the caret until Open and add
  references only on Attach. `quick_checks` and `large_review_checks`
  in the desktop suite cover navigation and actual on-screen positions.
  The preview can load before the scroll finishes. `wait_preview_row`
  waits for the destination in Quick Open or both comparison panes.
  In `linux/editor.rv`, count distinct GTK frames in `locate_preview`.
  Pending input can drain many events with the previous buffer’s line
  heights. `large_review_checks` replaces a short preview while draft
  notifications are queued. Run `make check-ide-desktop` on Linux.
- `problems.rv` retains the compiler message and range used for Quick
  Fix. Resolve related locations through `editor_member`. Never forward a
  foreign URI. `problem_panel.rv` groups by file and position, renders
  32 rows at once and associates row actions with job, publication and
  index. `problem_status` updates Home, the status bar and the Problems
  badge from the same unfiltered reports and server state. Never infer
  readiness from the displayed text. Selection follows the exact message,
  code and range. `server.rv` coalesces redraws for each message batch. See
  `tests/programs/ide/problems.rv`, `problem_panel_checks` and `edit_checks`.
- `server.rv` starts `lsp --stdio --for installed` because Run builds
  with the selected SDK even for a loopback web app. This also checks
  proposed edits against the installed profile. `mcp_api_item` shows
  the same optional SDK warning in ranked results and shared previews.
  Run `make check-ide-desktop` with a command kit and a full kit to
  exercise the `bigdecimal.Rounding` lookup and proposed import.
- `lint_runner.rv` schedules `rustv lint --json` independently of the LSP.
  The CLI reads saved sources. Drop warnings and any manual lint summary
  as soon as inputs become dirty. Only replace an announced status while
  it is still current. Keep the full failure in Output and show its first
  line with a project-relative path in Problems and the status bar.
  Cancel on project switches and compare stamps in a worker before publishing.
  Keep compiler errors first under the Problems cap.
  `lint.rv` converts one-based scalar columns and checks project membership.
  An absolute compiler path can contain a directory symlink. Resolve it
  only on a miss and accept only canonical keys in the captured member
  map. Keep using the original project-relative name for all reads.
  The CLI supplies fixability flags without replacement spans. Preview
  only verified edits through `refactor.rv` and preflight again at Apply.
  Run `make check-ide-desktop` for `tests/programs/ide/lint.rv` and
  `lint_checks` with the SDK, real buffers and a stale file.
- `mcp_client.rv` runs the [SDK tools](projects.md) over newline-delimited
  JSON-RPC. Start with `--no-project`. Only **Read setting names** starts
  a project session. Disconnect when leaving Environment. To avoid repeating
  cold startup on every Ctrl+M, keep only the idle SDK process, identity,
  negotiated features and request counter for 60 seconds after a successful
  lookup. Never keep a draft marker, query, response or project session.
  Release on Ctrl+D, project change or exit. Keep tool calls serialized,
  skip obsolete results and never print replies or stderr in Output.
  `mcp.rv` resolves import aliases and checks the advertised query and
  guide schemas. Preserve prefix search for older SDKs. Validate imports
  and public fields before attachment. Ctrl+M on a code block requests
  `rustv/sdkReferences`. Match the reply to both editor selection endpoints
  and the current text. Only the resolved SDK names enter MCP. Commas use
  `rustv_api.names` when advertised. Verify both ordered response lists
  before exposing Select all. A miss or invalid query must not retain
  selectable rows. See `mcp_block_checks` and `test_exact_mcp_batch`.
  Construct setting snapshots only from
  a valid name, presence state and template flag. `mcp_actions.rv` can
  hand a snapshot to chat drafts without changing provider permissions.
  Preserve the inline `@name` until the original, unchanged draft receives
  a result. See `mentions.rv`, `chat_targets.rv` and `mcp_draft_checks`.
  For an SDK enum, `mcp_api_item` preserves the optional match example
  in the preview and snapshot. Older servers may omit it. Check the
  highlighted variant with `mcp_completion_owners`.
  Keep the ordered API and guide snapshots in `McpPanel.picks`. The
  selection survives searches, never enters `IdleSdk` and stays separate
  from Environment and `@sdk`. In `mcp_send` validate the entire draft
  before consuming its marker. `mcp_selection_checks` exercises an
  overfull draft, distinct chat destinations and a Unicode marker.
  `make check-ide-desktop` covers protocol and redaction cases in
  `tests/programs/ide/mcp.rv` and real SDK lookups in `mcp_checks`.
- `@sdk` is a Codex-only chat permission. `context.rv` requires the exact
  Studio-authored reference. Bind the generated command to review and
  queue checks in `chat.rv`. `assistant.rv` passes one process-local MCP
  server with an absolute SDK command, SDK working directory, `--no-project`
  and two allowed tools. Preserve the rustup home and toolchain selection
  so the MCP child can use the compiler matching the kit libraries.
  A missing required server must fail visibly. `activity.rv` pairs generic
  Codex events and nested lookups by ID. Show only counts and recognized
  guide titles from structured results. Keep raw tool data out of Chat.
  Run `make check-ide-desktop` for `sdk_chat_checks` and tool stream fixtures.
  These checks use no provider account.
- Design opens `layout.form` directly. `canvas.rv` and `form_layout.rv`
  share the source buffer and its undo history with Code. Preview property
  drafts locally. Before applying, check the original text, rebuild through
  `std forms` and use `document_changes` for one undo. Keep choice rows and
  fields bounded on screen. `edit_review.rv` checks form proposals before
  manual or automatic application, including partial selections. The
  `form-designer` command runs the independent project-owned designer in a
  private display. Keep it available for customized projects.
  `canvas_outline.rv` temporarily replaces Properties so jobs keep
  running while the user browses. Keep the 24 visible results and the
  32-field preview independent of the inspector draft. Match by original
  index, never caption. Recheck the buffer when accepting a result.
  In `canvas_properties.rv`, use `PropertyIssue` to route validation to
  a control. Snapshot mounted choices before switching pages. Ignore
  delayed input signals for the same failed draft. The starred choice
  follows its position through moves while keys are still being edited.
  See `test_canvas_outline`, `test_inspector_choices` and desktop
  `outline_checks`, `choice_page_checks` and `canvas_checks`.
- F6 uses `form_trial.rv` and `std forms` to test an immutable layout
  without saving or invoking callbacks. `trial_view.rv` renders at most
  24 fields per group. Only page transitions validate. `trial_run.rv`
  records the exact LF buffer hash as the run source. F8 draws just the
  test surface, including visible answers. Ctrl+L attaches the definition
  from that run, never the answer. See `trial_checks` in the desktop suite.
- `home.rv` renders the active project inside the welcome page. File
  links carry relative names. Use `reopen_tab` with a requested name to
  retain newer entries in the stack. Home activity reads Studio state
  in `update_layout`. Do not start a job or read a source file just to
  render the page. See `test_home_order` and desktop `home_checks`.
- `new_source.rv` supplies previews for `create_file.rv`. Never create
  directories while typing. On confirmation check the folder and file
  against Explorer’s exclusions, use `fs.checked_join` again after
  creating directories and publish via `fs.create_text`. A copy must
  still match the tab, including line endings. Only a generated root
  `layout.form` enters Design. Check `test_new_project_files` and
  desktop `creation_checks`.
- `finder.rv` scopes a tab search with buffer marks in `linux/editor.rv`.
  Keep those marks independent of the changing selection and clear them
  on tab switches and reload. The editor review takes up to 200 matches
  directly from GtkSourceView to preserve its Unicode and word rules.
  Validate both offset units against the same snapshot in `editor_hits`.
  Recheck the tab and disk before applying or attaching a local diff.
  See `test_find_in_selection` and desktop `finder_checks`.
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
  `activate_file` updates the status path for tab cycling and paging as
  well as direct opens. `tabs.rv` reorders documents and recreates only
  the strip. `update_tabs` mounts it in the mode header for one document
  and in a scroll area for several. Let GTK shorten the inline title once.
  Use `tab_caption` only in the scrolling strip. Pins form
  the leading group. Store just path, Unicode caret, pin state and slot
  for up to 24 closes per project. Always reread on reopen, even after
  Discard. Exercise the buffer lifetime with `background_tab_checks`.
- `explorer.rv` caches `navigation.rv` rows for the current filter and
  folder only. Keep full relative paths in actions and use the folder
  only to scope the tree. Indent the row contents so the whole row stays
  clickable. GTK shortens long names in the middle to retain extensions.
  `file_label` keeps the highlighted match separate so it stays visible.
  Render one 180-row page around the selected file. An explicit reveal
  may temporarily leave the scoped filter.
  Check `tests/programs/ide/navigation.rv` and `explorer_checks` in the
  desktop suite. Also drag tabs on both sides of a pin and to Assistant.
- `panels.rv` keeps the requested split direction separate from the
  allocated orientation. Settle GTK after changing axes so the old
  height cannot scale a new horizontal position. Then settle the new
  position before measuring a drag. `navigation.rv` stores each
  proportion separately. To check, resize from 1440 to 760 and back
  with Assistant and Split open. The original divider must return.
  Keep hidden terminals and chats mounted. `notebook.rv` saves panel and
  focus state after freezing the app and restores it before an optional
  handoff to Assistant. See `test_responsive_split_sizes`, `panel_checks`
  and the web review in `record_frame`. Test both orientations by hand.
  Keep Ctrl+F6 and Ctrl+Shift+F6 available inside a PTY or live preview.
  In `linux/widgets.rv`, check the actual mapped control before moving
  focus. Give icon buttons a short action before tooltip shortcuts and
  use `control_name` for fields with separate instructions. Reapply
  conversation names when `threads.rv` exchanges the text widgets.
- `external.rv` samples the active file stamp. `reconcile.rv` and
  `merge_review.rv` work in line ranges of the last saved version. Reload
  and merge preserve undo. Save is a separate checked write. Do not
  recycle choices if the base, interval or either replacement changed.
- `preferences.rv` validates optional records for older `studio.json`
  files. Workspace density belongs to the frame. Editor spacing applies
  equally to wrapped and physical lines in the sample and the tabs.
  `settings_fields.rv` merges only changed fields under the state
  directory lock. Keep the live window’s approval policy independent
  of values another window stored. Never persist individual grants.
  `settings.rv`, `settings_view.rv` and `settings_summary.rv` stage edits,
  recent path removal and chat resets until Apply. Treat a draft as a
  preview. In particular, a new chat default must never edit a running
  request. In `settings_summary.rv`, scope pending resets by chat ID
  and unqueue actions by both chat and parent job. Drop expired actions
  as jobs finish. Never write these choices to the preferences file.
  Address individual controls by the field key in Commands and the
  pending summary. Keep recent rows mounted until Apply so a reviewer
  can restore a single path. The rail and summary use `settings_count`.
  Keep inline Undo in a fixed slot so changing a value never moves
  nearby controls. Test the catalog, links and
  concurrent writes in
  `tests/programs/ide/settings.rv` and the UI in `settings_checks`.
- `themes.rv` supplies the Workspace samples, named colors for `studio.css`
  and a `studio.xml` scheme per built-in theme. Only `theme_choices` IDs
  enter asset names. Missing or unknown preferences use Midnight.
  `settings.rv` previews the draft in this window and restores the saved
  theme on close. Only Apply commits the field. In `linux/widgets.rv`,
  replace the GTK provider and recolor existing source buffers, text
  tags and terminals in place to preserve undo history and shell state.
  Recolor open comparisons in `linux/paired.rv` as a clock change can
  occur while a review sheet is open.
  GTK 3 reads `placeholder_text_color` for entry hints. Give trial fields
  their own provider so they stay legible on the form’s fixed white
  background. Keep app content independent. Exercise new text and
  surface pairs in `test_studio_theme_contrast` in `tests/programs/ide/settings.rv`
  (4.5:1 minimum). Run `make check-ide-desktop` for this test, `theme_checks`
  and `terminal_checks`.
- TimeShifting is opt-in. Keep `Preferences.theme` as the fixed choice
  and `time_shifting` as a separate switch. A sample click turns it off.
  `theme_schedule` drives both the Settings strip and `theme_period`.
  In `main.rv`, throttle reads with monotonic time, then ask GLib for
  the local hour in `linux/dates.rv` so a suspended window catches up.
  Pass only the saved preferences and Settings draft to `time_shifting`
  in `settings_fields.rv` to avoid cloning Studio on every tick. The
  draft wins until Apply or Discard. Clock ticks never write preferences.
  Run `make check-ide-desktop` for `test_studio_time_shifting`
  and `time_shifting_checks`, including overnight and backward jumps.
- `terminal.rv` manages independent project shells in the bottom panel.
  `linux/terminal.rv` loads VTE 2.91 (GTK 3, 0.70+) only on request.
  Check dynamic function signatures against the GTK 3 VTE headers or
  `Vte-2.91.typelib`. `terminal_patterns_use_vte` exercises both regex
  constructors and the pointer-returning unref when VTE is installed.
  Keep `ansi_palette` limited to the first 16 slots and match its
  background to `.studio-pty`. Use VTE’s asynchronous child watch
  and keep session numbers unique
  across projects to reject late callbacks, and keep shell keys out
  of editor dispatch. Each split uses one paned widget with a stable ID.
  Keep a permanent child in each GTK scroll viewport. Rebuild terminal
  and chat tab buttons inside `term-range` and `threads-range`. Moving
  a tab leaves its session in place. Restart preserves the group and replaces
  one child with a fresh ID. Bind tab menu actions to that child ID.
  Never reparent a live VTE to move focus, or copy scrollback into
  Output or chat. Pass the checked starting directory directly to VTE.
  VTE offers a candidate token on Ctrl+click. `links.rv` checks the
  current project list and `jumps.rv` shares the same line navigation
  with Output and chat. Prompt when a shell’s starting folder and the
  project root both match. See `test_project_source_links`.
  `paste.rv` checks the target again on a clipboard callback and before
  an edited paste. Preserve the reviewed text across clipboard changes.
  `tests/programs/ide/shells.rv` covers session transitions and approval
  scope. `terminal_checks` uses the desktop test binary as a PTY child.
  Keep terminals visible during runs and restore the panel after F8.
  In Split, remember the opening pane, then resolve a live focus
  target when hiding the terminal. A web server can be replaced while
  the PTY owns the keyboard. Exercise both origins in `asset_checks`.
  Test Ctrl+grave, Ctrl+Shift+U and Ctrl+Shift+P in the actual web view.
  `navigation.rv` measures the panel including its divider, so repeated
  restores retain the same height. A background exit marks just that tab.
- `line_jump.rv` shares the Quick Open address syntax in `locator.rv`.
  Resolve locations against the current GTK line index in character
  units. Preview with a temporary tag. Selecting the initial address
  in GTK takes PRIMARY. `linux/editor.rv` releases ownership and keeps
  both marks before focusing the entry. Restore both scroll axes on Esc. Only Enter or Go records a history
  location. Keep `test_inline_line_addresses` and `line_jump_checks`
  aligned with Quick Open. Check horizontal scrolling by hand.
- `runner.rv` keeps the project command and app jobs separate. Build,
  display and app phases reset the bounded trace in `launch.rv`. Keep
  the first and most recent lines from just that phase. `launch_panel.rv`
  offers the excerpt for manual review in the chat picker on failure.
  Never reconstruct arguments for it. The Stop menu snapshots job and
  phase identity. Shift+F5 still stops both. Cover the trace with
  `tests/programs/ide/launch.rv` and the controls with `launch_checks`.
- `rebuild.rv` owns a pending compiler while `runner.rv` retains the
  web server, WebKit view and run ID until compilation succeeds. A
  failed or canceled build leaves that run reviewable. If the server
  exits first, promote the pending compiler to the foreground. Stop,
  changing projects and trying a form must also release the compiler.
  Test with `rebuild_checks`, including an F8 draft during handover.
- Desktop previews use authenticated Xvfb and forward input to the app.
  In `linux/display.rv`, Form Studio needs a painted first frame. A
  slow startup can exceed the three-second grace period for intentionally
  solid-color apps. Keep the timeout for ordinary desktop runs only.
  Check `first_paint_before_review` or delay the first designer frame
  with `time.sleep(5300)` in a temporary web form project.
- In Auto, scan RustV imports and calls, skipping comments and quoted
  examples. A false desktop match can wait forever for a window even
  after the app prints its URL. Run `test_auto_target_uses_rustv_tokens`
  or add a comment mentioning `use lantern` to a copy of Fieldbook.
  Web previews use an explicit loopback origin from a complete stdout
  line. `project.rv` ignores an oversized line through its newline.
  `record_run_mode` corrects the stored run when Auto discovers a URL
  or an HTTP command exits successfully without publishing one. Keep
  the target selection from launch. For both paths try
  `examples/web/print_quote.rv` with and without `serve` in Arguments.
  Top-level navigation and typed routes stay on the launched origin,
  including scheme. Keep default ports 80 and 443 consistent with
  WebKit. Use `examples/web/room_desk.rv` and its `serve` and `https`
  modes to exercise both schemes. A first-load failure shows Retry
  and Output without stale dimensions. In a short split, size the
  recovery actions to the space in `screens` and keep the explanation
  in the title tooltip. A broken link after a load leaves
  the previous form in place. Block captures until a new page loads.
  A preview is not a sandbox for application code.
- The input field belongs to Preview so the active server keeps its
  input pipe after it prints a URL. In `runner.rv` retain an unsent line
  when hiding the field or canceling a rebuild. Clear it on EOF or when
  releasing the run. Check `server_input_checks` and send `reload` to
  Room Desk in HTTPS mode through the address menu.
- In `browser.rv`, `browser_escape` cancels form replay first, then
  dismisses the focused input or size field before the route or search
  behind it. Let WebKit handle Esc in the page when no such bar needs
  it. Use `resume_focus` to restore the insertion point and `focus` for
  a fresh Ctrl+L or Ctrl+F. Exercise `server_input_checks` and
  `route_checks`. In a live preview, put the caret inside a route, open
  size controls with Ctrl+Shift+M, press Esc and type one letter.
- `browser.rv` sizes WebKit on both axes within the pane. Keep the
  route and page search bars the same height as the navigation bar.
  `linux/web.rv` checks the run, document, address and allocation during
  capture. A committed, drawn page is usable while HTML is streaming.
  WebKit sends FINISHED even after failure, so require a new STARTED
  after a failure. Deliver page events ahead of drafts and sheets.
  Notes record the viewport in CSS pixels and omit query and fragment.
  Pins use the PNG’s physical pixels. Check `stream_checks`, `route_checks`,
  `web_search_checks` and `web_checks`. To repeat the manual checks,
  run a local form with a redirect and a link using `target="_blank"`,
  disconnect a route, retry it and compare F8 at both display scales.
- `web_reload.rv` handles opted-in asset saves. Keep this per open
  project and separate from saves during F5. Only reload a known main
  resource GET. In `linux/web.rv`, hold the exact WebKit decision on
  a possible form replay. Resolve it once on approval or dismissal and
  ignore it when the view is removed. Check `asset_checks` for CSS
  caching and POST counts at the RustV handler. `form_replay` covers
  the native decision. Also exercise Ctrl+F5 and Esc by hand.
- F12 in Preview opens WebKit developer tools. `linux/widgets.rv` routes
  inspector input separately from editor and page shortcuts. `linux/web.rv`
  attaches the frontend to the bottom panel so a phone-size viewport can
  use the full panel and the screenshot stays page-only. Match callbacks
  to the live view. Close the inspector before removing that view.
  `close_draft` must allocate the restored toolbar before positioning the
  divider. Otherwise every F8 can shrink the panel. Exercise
  `web_tools_checks` in `make check-ide-desktop`.
- `notebook.rv` freezes the current surface before opening the draft.
  `reviews.rv` publishes the note record and its PNG together. Run and
  note numbers are local to the project and run respectively. Rebuild
  `review.md` from the records. Never use a path supplied in a note to
  open an image. Keep annotations out of the PNG. `gallery.rv` and
  `archive.rv` limit thumbnail work to the visible page and search note
  metadata without decoding every PNG. A web capture must use the web
  widget itself so a phone-width capture never includes side gutters.
- `gallery.rv` orders IDs newest first across pages. `review_browser.rv`
  shares that order between the card list and the saved photo controls.
  `notebook.rv` changes the layout of mounted cards in place. Keep the
  screenshot queue, annotations and selection when switching sizes.
  Both layouts reuse one 2× thumbnail per visible card (at most six).
  Keep the smaller defaults in `render_miniature` for approval sheets.
  Preserve `large_images` when reloading history or starting an F8 draft.
  Local `#3` identifies a note, while `archive.rv` uses it for a run.
  Keep selections scoped to the current run. Preserve them across
  filters and manual refresh, discard resolved notes and use exact pins
  for the chat picker. A launch finishing behind a saved frame updates
  the run selector without swapping that frame’s controls. Cover paging,
  search and selection in `test_review_gallery` and `run_gallery_checks`.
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
  subsets before applying a single undoable edit. In `progress.rv`, finish
  validation before publishing success or releasing a queue. An explicit
  empty edit with a summary is a reply. Invalid edits must keep queued
  drafts and stay out of history. See `edit_outcome_checks`.
  `edit_check.rv` issues `rustv/checkEdit` on request in Review edit.
  Keep its request ID separate from `Service.query`. Invalidate on
  selection changes, stale open versions or server restarts. A repair
  draft attaches the selected substitutions and comparison as snapshots,
  pins the target and clears remembered approval. `repair_payload` keeps
  the summary only on a full selection. A narrower retry replaces both
  attachments and preserves the typed prompt. Keep it unsent and
  preserve the original proposal. Keep the source and report boxed during
  polling and use bounded `issue_context` text for each side of the
  comparison. Test `test_edit_check_report` and
  `proposal_check_tests` with `make check-ide-desktop`.
  Studio requests `includeFix`. In `proposals.rv` convert the returned
  UTF-16 span against the proposal, then locate it wholly inside one
  selected replacement using scalar lengths. Revalidate all replacements
  against the original. `reviewed_revision` serves both Side by side
  and explicit application. Keep the correction button separate so a
  stale click cannot apply the failed original. Exercise
  `test_checked_correction` and `proposal_correction_checks`.
  Opt-in Edit policy **Apply if clean** reuses this check. In
  `checked_apply.rv` keep the request ID, deadline, open versions and
  source stamps with the sending chat, including when it moves into a
  background slot. Scan off the UI thread before and after a successful
  check. Trigger `schedule` immediately when inserting an edit so a
  second completion in the same event loop sees the dirty overlay.
  Manual review retires the request. Keep errors for Draft fix and
  leave timeouts or changed inputs for review. Exercise the subprocess,
  desktop and LSP together in `checked_apply_checks`.
  Agent mode can write to
  disk. When static assets could exhaust a file or byte limit, use
  `snapshot_order` from `project.rv` to put the active file and entry
  ahead of those assets in both the local Agent baseline and run history.
  See `test_large_web_snapshots`. `changes.rv` watches the snapshot’s
  parent folders and refreshes Inspector. Keep the line alignment and final before/after list bounded.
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
  `progress.rv` reserves one of three public rows for a provider checklist.
  Preserve its original size when showing the first 48 items. Keep
  the quiet indicator tied to timestamps for both events and received
  bytes. See `tests/programs/ide/activity.rv` and `timeline_checks`.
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
  after successful thumbnail verification.
- `threads.rv`, `chat_manager.rv` and `background.rv` keep up to six
  concurrent requests per project window. ID zero is the visible chat.
  `navigation.rv` keeps a separate tab order. Replace zero with the
  former chat’s new hidden slot on switch, and replace the resumed
  slot with zero. The task list still puts the current chat first.
  Selecting comparison text can take PRIMARY. Restore the original
  draft selection only if that chat and its draft still match.
  Keep the tab row mounted across job updates. Empty tabs can have
  explicit configuration. Preserve them until closed. Compare explicit
  references with `Conversation.submitted` from the last successful
  launch for Drafts and the leave warning. Avoid comparing the resolved
  prompt, which contains expanded file contents and implicit notes.
  See `test_chat_tab_order`, `test_unsent_references` and `chat_tab_checks`.
  Keep the active result unread until Assistant is visible without a
  sheet on top. Ctrl+Alt+U uses the visual tab order. Keep task
  excerpts in the chat list and take them only from a completed reply
  or accepted edit summary. A stopped request alone adds no unread
  badge. Check hidden success, failure, edit and stop paths in
  `parallel_chat_checks`. Poll other jobs into their own hidden views.
  `transfer_chat` moves all three views together, preserving the reader,
  draft undo history and selection. Only the visible memo owns the
  placeholder. A background send clears its hidden draft too. See
  `chat_history_checks`. Restore toggles without sending synthetic edits. By default switching clears remembered scope. An
  explicit one-time follow-up keeps its own approved key and policy.
  Never read the active composer for a queued background request.
  `chat_compare.rv` reads the launched request’s public answer and
  activity. Hold each pane during selection. Attach an exact quote only
  on an explicit action and clear the destination queue on a change.
  `chat_files.rv` captures the displayed file versions per pane. Update
  them with the text, including after Freeze. `Monitor.revision` tracks
  repeated writes between provider events. Compare matching paths in
  `dual_view.rv` from those snapshots. Never reread the live tab or
  attribute observed disk changes to a single writer. Exercise this
  with `test_parallel_chat_versions` and `parallel_watcher_checks`.
  `chat_targets.rv` validates all destinations before changing any.
  Resolve pins in saved and visible drafts, but preserve each sent
  packet. Use the job’s chat ID to hold just the selected queues if a
  reply finishes with the chooser open. `chat_target_checks` covers
  full destinations, duplicate drops, cancellation and resolved pins.
  `references.rv` handles focused log selections for Ctrl+L, the native
  context menu and @. `named_snapshot` distinguishes different contents
  at the same line numbers. Keep the excerpt frozen while the chooser
  stays open, even as output arrives. See `output_checks` and `test_output_snapshot_labels`.
  Register shortcut groups together. A unique row index in the heading
  ID prevents duplicate widgets if a group is split.
- Agent jobs share one project. Warn on overlap, include other writer
  job IDs in local approval scope only and rescan against each job’s
  initial file list. Another job may have refreshed Explorer. Use the
  sent policy for background Auto apply and recheck both versions.
  Exercise `parallel_chat_checks` and `parallel_watcher_checks` under
  `make check-ide-desktop`.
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
  A worker can finish before GTK gives the columns their first width.
  Keep both width checks inside the deadline in `await_pair`.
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
