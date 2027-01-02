# Studio desktop workflow

[main.rv](main.rv) replaces only Studio’s entry point. It pumps the
native event loop against temporary projects and uses its own executable
as a local assistant and PTY child. No connected provider is needed.

Run `make check-ide-desktop` from the repository root. Each completed
workflow prints a success line.

## Workspace

- **Home.** Open an empty folder, inspect the nine starters in wide
  and narrow windows, return
  to a draft, inspect activity and reopen a specific older pinned tab
  from the expanded list after a disk change.
- **Language server.** Check name and member suggestions, import insertion,
  normal Enter behavior, active arguments and inferred types in unsaved code.
  Exercise rapid input near comments, Ctrl+Space during startup, cancellation,
  case-insensitive retries, Backspace after a typo and one-step undo of
  `int.` conversions. Keep local bindings and aliases intact. Check a UTF-16
  column after an emoji and a menu arriving mid-scroll on a long jump.
- **MCP.** Look up a completion, retry with a working SDK, page and change
  prefixes, inspect a guide, opt in to project setting names and verify
  a result reaches the chosen draft without starting a provider. Cancel
  an inline lookup, edit a draft and choose a different chat to check
  that only the intended text is removed.
- **Lint.** Check saved RustV files, preview a warning fix in a tab and
  reject results after a source change.
- **Problems.** Check current-file filtering, paging, related compiler
  locations, navigation, filtered attachment previews and rejection of
  old row actions. Also use a real diagnostic for compiler and AI edits.
- **Panels.** Check both split directions, focus and restore, a temporary
  sidebar on a narrow window, resetting sizes and returning from a
  screenshot draft. Cycle between visible panes in both directions.
  Also try divider drags and Ctrl+F6 from a terminal and a live app by
  hand. Check button names in a narrow window with a screen reader.
- **New file.** Try a scoped destination, cancel, copy a newer tab,
  preserve line endings, create nested directories, reject a concurrent
  file and open the new form in Design.
- **Files.** Check tab pinning, drag actions, keyboard moves, closing
  saved tabs, reopening after a disk edit and switching projects. Browse
  distant rows in a nested project and return to a scoped file filter.
  Repeat a physical drag to each half of a tab on a desktop.
- **Terminal.** With GTK 3 VTE 0.70+ installed, check PTY output, working
  folders, splits, reordering, closing a background tab, restart, panel
  sizing, exit indicators, literal search and source jumps. A line reader
  checks paste cancellation and edits after the clipboard changes.
  Without VTE, check the installation guidance.
- **Settings.** Exercise section navigation, direct links, pending edits,
  category counts, per-path undo, cancellation, compact layout, editor
  line spacing, applying, shortcut search, new-chat defaults,
  approval retention, per-chat resets and stale queue actions.
- **Color themes.** Preview each palette with an unsaved selection.
  Check Undo, Discard, retry after a failed save, startup, reset and
  editor undo history. Check the Midnight default, TimeShifting across
  local clock changes, draft isolation and switching back to a fixed
  theme. Preserve selection in a comparison and in a VTE terminal.
- **Navigation.** Search Commands by category, page from the keyboard,
  open a named session, reject a stale click or action and switch among
  Terminal, Commands and Quick Open.
  Check inline line previews, selection and scroll restoration, range
  jumps, unsaved previews, cross-file definitions, references, project
  symbols, delayed jumps, changed files and scrolling to distant rows.
- **Find.** Check selection boundaries, recent queries, review limits,
  exclusion, cursor movement, rejecting a changed tab and closing the
  restricted search when switching tabs.
- **Editing.** Exercise project rename, guarded edits, restore and stale
  merge choices. Replace across filtered files and check literal edits,
  keyboard selection, diff attachments, concurrent updates, grouped undo
  and redo before and after saving. Large edits cover early Enter, paging,
  match limits, tab groups and background buffer lifetimes.
- **Comparisons.** Compare the exact file versions from each review.
  Search both columns across pages, step through changes, fold and expand
  lines, reject actions from hidden pages and close during alignment.

## Assistant

- **Parallel work.** Exercise inactive queues, edits, draft selections,
  copy, rename, jumping to unread replies, excerpts, failed replies
  and stopping one or all jobs.
  Keep draft undo, redo and caret selection across chat switches. Check
  that a background send clears only its own editor history. Exercise
  configured empty tabs, attachment-only drafts, reordering,
  keyboard cycling, the six-tab limit and close warnings. Compare two
  live chats, freeze across a queued follow-up, swap columns and attach
  one passage to a draft. Compare both proposed and observed file changes.
- **File changes.** Two local watchers observe changes while their
  displayed snapshots stay frozen. Refresh one chat and check that the
  other can rescan independently. Restore individual edits, attach groups,
  detect conflicts, handle hidden tabs, preserve CRLF, return to filtered
  results and undo across files.
- **References.** Check inline attachments, slash completion, undoable
  insertion, prompt editing, the expanded composer during a reply,
  editing the next draft, the last sent request, cross-group filters,
  oversized sources, screenshot previews and resetting choices.
  Drop references on specific chats or target several drafts. Check
  cancellation, full drafts, duplicates, held queues and resolving a
  pinned note in two chats. Attach only selected terminal text, freeze
  a streaming log excerpt and keep the Console selection’s run number.
- **Approval and queuing.** Compare an outgoing request with the previous
  send, check a changed file against a version approval and recheck the
  tab before sending. Exercise Ask with and without History, approval
  expiry, edits, cancellation, errors, file changes and screenshot
  mismatch. The driver releases each reply after the preview check so
  CPU load cannot determine whether approval expires.
- **Replies and activity.** Open complete code blocks by their displayed
  tags, preview insertions, attach chat text and reject stale replacements.
  Exercise timeline filtering, expiring rows, overlapping tools, timing,
  the quiet status, narrow counters, opening a published plan with an
  earlier filter and the transition from streaming to the final message.

## Design and review

- **Design.** Check the outline, property drafts during preview, the
  compact toolbox and choosing a field for a rule. Check error focus,
  reordering dropdown defaults across pages, form and rule edits,
  source selection, dragging, undo, assistant
  proposals and external merges.
  Local form tests cover page navigation, leap day, discrete slider
  values, focus, field definitions without answers, an unsaved source
  hash and F8 capture before stopping.
- **Web apps.** Check Auto and Web for a successful HTTP command without a URL.
  Serve a cached stylesheet from disk. Save it in Split and compare
  the visible pixels while another tab is dirty. In `asset_checks`,
  count POST bodies at the RustV server after a save, Cancel and Resend.
  Test Ctrl+R, Ctrl+F5 and Esc manually on a page reached by POST.
  Open Terminal from each side of Split and verify keyboard focus on
  return. With the page focused also try Ctrl+Shift+U and Ctrl+Shift+P.
  Run the generated Harbor starter. Take an F8 note while HTML is still
  streaming, enter a route, reload without cache and find text in the
  page. Open Web Tools at phone width, take a note, check the restored
  page height and reopen the inspector. Check that a failed or canceled
  rebuild keeps the current app and that a successful one never reassigns a
  frozen draft. Try a same-origin link in a new tab and a failed
  connection followed by Retry with a local server. Shrink the stacked
  split with Assistant open. Retry and Output should remain in view.
  Try Room Desk with a trusted local certificate and again without
  that trust. Only the loaded page should allow F8. Use the address
  menu to send `reload` to the HTTPS server and check Output.
  `server_input_checks` sends one line and EOF to a RustV handler.
  Open server input over page search and size controls over a route.
  Press Esc in the new field and check that typing continues at the old
  caret. Press Esc again to return to the page.
- **Preview and evidence.** Check launch feedback, bidirectional target
  selection, retry, isolated Stop actions and attachment review with
  `launch_checks`. Use `run_gallery_checks` to cover in-run filtering,
  large and compact screenshot layouts, selections, advancing on resolve
  and choosing recipients. Run a console project, WebKit with custom
  and rotated sizes, the project designer and a Lantern game. In a temporary
  project's `designer/main.rv`, import `std time` and add `time.sleep(5300);`
  at the start of `frame`. Check that F8 waits until the designer controls
  appear. Check fit, invalid dimensions and simulated load failures.
  Read original PNGs
  and check zoom, numbered marks, note lines, undo, inspection, search,
  linked follow-ups, pixel comparison, F8 drafts after stop, retests,
  verification, cross-run attachments and coordinates in outgoing text.
