# RustV Studio

Open a RustV project, try the real app, and press **F8** when you see something you want to change. Studio captures the app before you begin typing. The note, screenshot and any marks stay together under the run that produced them.

Studio is part of the **0.1.0-dev** Linux developer kit and Linux release packaging. For the 0.0.9 downloads, follow the [command-line guide](toolchain.md).

![Sky Parade running in RustV Studio beside its review notes](assets/rustv-studio.png)

## Install the Linux desktop libraries

Use a Linux desktop with GTK 3, GtkSourceView 4, WebKitGTK 4.1, Cairo and XCB. The optional built-in terminal uses [VTE 2.91 for GTK 3](https://gnome.pages.gitlab.gnome.org/vte/gtk3/) version 0.70 or later. Desktop apps, games and the optional project designer also use Xvfb and the XTEST extension. On Debian systems with these packages, install the runtime libraries and desktop test tools together.

```sh
sudo apt-get install libgtksourceview-4-0 libwebkit2gtk-4.1-0 libvte-2.91-0 libxcb1 libxcb-xtest0 xvfb xauth
```

With the [Linux developer kit](toolchain.md#install-a-linux-developer-kit) on PATH, open Studio with `rustv ide`. From a checkout, follow the [combined SDK prerequisites](toolchain.md#combine-lantern-and-the-linux-developer-sdk), then build and run Studio from the repository root.

```sh
make ide
build/lantern-developer/rustv ide
```

Keep `rustv-ide` next to the matching SDK. Set `RUSTV_IDE_COMPILER` to a compiler executable to test a specific build. For a portable SDK, [add Lantern](portable-sdk.md#add-lantern-to-a-release-kit) for desktop projects and games. The compiler and command-line utilities work without a graphical session.

## Try a game or form

The start screen shows all nine project starters. Use **Search** or press **Ctrl+Shift+N** to find one by name. In a narrow window, the grid becomes a list.

1. Choose **Game** on the start screen or press **Ctrl+Shift+N** and pick **Game**. Give the new project a folder name such as `parade`. Studio generates a Lantern game and its tests.
2. Press **F5**. Choose **Preview** to return to the running app after editing. Click the sky to add a light. Press **F8** while the preview is visible.
3. Click the still image to mark a location. Type a specific observation such as “Make the newest light easier to spot against the clouds.” Press **Ctrl+Enter** to save the note with its screenshot.
4. Return to **Code**, change a color and press **F5** again. In **Review**, choose the previous run. Click **Retest** on the note to freeze the new frame. Try **Wipe** to slide between the two images. Choose **Follow up** if more work is needed or **Verify fix** to prepare a verification note. Save the draft when ready.

![Using Wipe to compare two captured Sky Parade frames](assets/rustv-studio-compare.png)

To reopen a folder, a single source file or a project with Assistant visible, use one of these commands.

```sh
rustv ide parade
rustv ide parade/main.rv
rustv ide --assistant parade
```

## Return to project work

Click the **Studio logo** in the upper left or press **Alt+Home**. Home also appears when you close the last tab. Your running app, terminals and chats stay open. Choose **New & recent** to see project starters and recent folders, then **Project** to return.

- **Open tabs** puts the current file and pins first. A dot marks unsaved work. Choose **All** to search the rest.
- **Recently closed** reopens the file from disk with its previous cursor position and pin. Choose an older file without disturbing the order of the others. Expand the list to see up to 24 closed tabs in this project window.
- **Workspace** shows the preview, selected run’s open note count, active chats, terminal sessions and compiler status. **Preview** returns to the app without launching it again. **Next unread** goes to a completed chat.

## Design a form

To add a layout to an existing project, press **Ctrl+N**, choose **Form layout**, use **Project root** and keep `layout.form`. **Create & design** opens the new layout in Design. Use **F6** to try it. This creates the layout alone. To start with a working submit handler, use a form project starter.

Choose **New → Desktop form** or **New → Web form**. Press **Ctrl+4** or click **Design** to open the project's `layout.form` tab as a visual canvas. Studio reads the current buffer, including unsaved edits, without starting the compiler. The canvas shows the form's structure and defaults. Use **F6** for local validation or **F5** to save and run the actual app with its callback.

![Editing the visible captions, stored values and default of a dropdown in Design](assets/rustv-studio-design.png)

1. Drag a control onto the top or bottom half of a field to insert it before or after that field. Clicking a toolbox item inserts it after the selection. On a small screen, use **Add** and switch between **Layout** and **Properties**.
2. Select a control. **F2** focuses its label. Watch the preview change as you type. For a dropdown, use **+** to add a stored value and caption. Click the star to set or clear the default. Right-click the star or use **Alt+Up** and **Alt+Down** while editing an option to move it. The default moves with its option. **Go to default** finds it on another page. Captions can repeat. Each stored value must be unique.
3. **Ctrl+Enter** applies the properties as one tab edit. **Esc** discards pending properties. Selecting another field or saving also applies valid changes. If a property fails validation, Studio highlights the input and opens the relevant option page. Correct the value and apply again, or choose **Reset**. **Ctrl+S** writes the tab to disk. Design and Code share **Ctrl+Z** and **Ctrl+Shift+Z**.
4. Drag a field to reorder it or use **Alt+Up** and **Alt+Down**. **Ctrl+D** duplicates the selection with a fresh key. Choose **Start page** to split before the selection or **Join pages** to remove that boundary. Reordering keeps the number of fields on each page.
5. Select **Rules** to connect fields. A date rule can require the first day to precede the last day. The second field shows the error message. Renaming a key updates the layout's rules. **Events** opens `on_submit` in `events.rv` so you can update your application code separately.

Press **Ctrl+F** or choose **Outline** to browse the form in place of Properties. Filter by **Fields**, **Pages** or **Rules**. You can combine words like `date required` or `page 2`. Use **↑** and **↓** to preview a result in blue. **Page Up** and **Page Down** move through longer lists. Press **Enter** to select a field, visit the start of a page or open a rule. **Esc** returns to your existing draft. In a rule, clicking either field name opens the same list and changes only that part of the draft.

**Ctrl+1** selects the corresponding source rows. **Ctrl+4** follows the source selection back. **Ctrl+L** attaches those rows to Assistant. **Ctrl+I** targets the form tab for a proposed edit. Studio checks that selected replacements produce a readable form before applying them. If the tab changes while you're editing properties, **Reset** reloads the new layout.

The [project designer](toolchain.md#build-a-form-visually) remains available through **Ctrl+Shift+P → Run project designer**. It runs your project's `designer/` program. Save any edits inside that window before stopping it. Studio reloads clean tabs when it stops.

### Test the layout as you design

Press **F6** or choose **Try form**. Studio applies valid properties to the tab and starts a numbered **Form test** in Preview. It reads the current layout without saving, compiling or calling `on_submit`. The controls use Studio's styling. Run the project with **F5** to check its own rendering, event handlers and side effects.

![A local form test with an invalid pair of dates and an inline error](assets/rustv-studio-trial.png)

1. Enter a name and select a workshop. In a date field, press **Alt+Down**. Move by day with Left and Right, by week with Up and Down, or by month with Page Up and Page Down. **Enter** accepts the day. **Esc** keeps the previous text.
2. Set the last day equal to the first. Press **Ctrl+Enter** inside the form. The invalid field gets focus and the rule displays its message. For long dropdowns and repeated captions, the picker searches both captions and stored values. In a longer form, **Continue** checks the current page. **Back** keeps the answers. The final check visits all pages and rules.
3. Press **F8** to capture a note for this run. The screenshot includes visible answers and errors. For a text reference, **Ctrl+L** adds only the active field's definition, including any dropdown choices and defaults. **Ctrl+I** opens Design at that field and prepares a proposed edit.
4. Switch to **Design** with **Ctrl+4** and edit the label. **Ctrl+2** returns to the same test with its answers intact. **Reset** restores this run's defaults. **F6** starts a new run from the edited layout. Save any screenshots you want to keep before restarting.

## Find and edit code

Press **Ctrl+P** to find a file by name or path. Right-click the project name in the top bar for open tabs, commands, project search and symbols. **Ctrl+click** opens Commands directly. Use **Ctrl+T** for a RustV symbol across the project or **Ctrl+Shift+O** for this file’s outline. **Alt+Left** and **Alt+Right** return to places you visited.

### Browse a project

Press **Ctrl+E** to filter Explorer by file name or path. **Up**, **Down**, **Page Up** and **Page Down** move through matches while you type. **Enter** opens the highlighted file and keeps the filter. **Esc** clears it. In the tree, use **Right** to expand a folder or enter it and **Left** to collapse it or select its parent.

Click a folder in the path above the editor or right-click a folder and choose **Focus on this folder**. The Explorer now starts there. The up arrow goes to its parent and the folder heading returns to the project root. **New file** suggests a path in the visible folder. Builds, project search and assistant paths still use the whole project.

Press **Ctrl+Shift+E** to reveal the active tab in Explorer. When the folder path ends with a file name, you can also click that name. Click the return arrow above the tree to restore a previous filter or folder. In large projects, the tree jumps directly to the page with the selected file.

### Create a file or save a copy

Press **Ctrl+N** or right-click a file or folder and choose **New file here…**. Select a blank file, RustV program, module, test, form layout, HTML page or style sheet. **Ctrl+1** through **Ctrl+7** pick a type. The preview shows what will be written. For other web assets, choose **Blank file** and specify an extension such as `.mjs`, `.cjs`, `.js`, `.json`, `.webmanifest`, `.svg` or `.xml`. Changing the type keeps a custom name. Choose the suggested name above the field to use it instead.

Enter a folder such as `src/pages` or choose **Project root**. Press **Enter** in File name or **Ctrl+Enter** to create the file and any missing folders. **Esc** cancels. If Explorer already knows that path, **Open existing** opens the other file. Nothing is overwritten.

**Ctrl+Alt+S** saves a copy in this project. Check the preview for unsaved edits. The original stays open, and Studio preserves its line endings. If the original changes while the dialog is open, cancel and reopen it to preview the latest copy.

### Organize editor tabs

With one file open, its tab sits beside **Code** and **Preview**. Open another file to give the tabs their own scrolling row. Closing back to one file returns its tab to the header. Both positions support the same close button and right-click menu.

Drag a tab to either side of another tab, or use **Ctrl+Shift+Page Up** and **Ctrl+Shift+Page Down**. Right-click and choose **Pin tab** to keep it in the group on the left. A dot marks unsaved work. **Close other saved tabs** and **Close saved tabs to the right** keep pinned and unsaved tabs open. Explicitly closing one tab still asks about unsaved changes.

Use **Ctrl+Alt+O** to search open tabs. **Ctrl+Tab** and **Ctrl+Shift+Tab** cycle in tab order across groups. **Ctrl+Alt+W** reopens the last closed file at its previous position, including its pin. Studio remembers up to 24 closed tabs until you switch projects or exit. It reads the current file from disk, so discarded edits stay discarded.

### Get RustV code suggestions

The **LSP** indicator in the bottom bar shows the RustV language server’s status. Right-click it to restart the server or go to language settings. The server checks open RustV tabs as you edit, including unsaved changes. Studio checks against the SDK it uses for **Run**. If that SDK lacks a module or operation, the suggestion and hover help explain the restriction. Other SDKs can still support the same code.

- Start typing a name. Studio asks for suggestions after two characters. Type a dot after a receiver or `::` after an enum to request members immediately. Keep typing to narrow the list, or press **Backspace** to bring choices back after a typo. Matching ignores case, so typing `text.TR` still finds `trim`. After a dot, Studio brings up to seven recent members of that variable or module to the top. The suggestions come from earlier code in the same tab. Typing the complete name `text.trim` puts it first even if you used `text.trim_end` more recently.
- **Suggest** or **Ctrl+Space** opens the list or keeps the current selection if it’s already open. **↑** and **↓** change the selection. **Tab** accepts it. **Enter** starts a new line unless you requested the list or navigated it. A spinner beside **LSP** indicates a slower request. **Esc** closes the list or cancels the request.
- An item marked **+ import** adds the import and completion in one undo step. Type `webap` in an expression and choose `webapp` to add `use std webapp;`. You can also type `text.tr` and choose `trim` to insert `text.trim` and add `use std text;` if needed.
- With `use std webapp as site;`, type `site.Status::` to see the route outcomes. Type `noT` and press **Tab** to insert `NotFound`. If you type `site.Status.noT`, the suggestion shows that it will replace the dot with `::`. Press **Tab** for `site.Status::NotFound`. **Ctrl+Z** undoes the whole insertion. Press **Ctrl+M** before accepting a variant to review all the choices in MCP.
- For a simple match written with arrows, use **Ctrl+.** on the compiler error. Studio can preview a change from `site.Status.Found => 200,` to `site.Status::Found { 200 }` across adjacent arms of the same enum. Review the preview before applying. If an arm has a block or a more complex expression, use the compiler example to make the change by hand.
- For an upload batch of type `multipart.Batch`, type `batch.pieces[0].part.`. Highlight `filename` and press **Ctrl+M** to inspect `multipart.Part`. Your incomplete expression stays in the editor.
- For a list of `http.Request` records, try `requests[0].` or `list_get(requests, 0)?.` to find `method`, `path`, `query` and `body`. The same fields appear on `req` inside `if let some(req) = list_get(requests, 0) { … }` and on values retrieved from a map with `map_get(by_id, id)?.`.
- If `cache` is a `task.Cache<Session>`, the name in `if let some(room) = task.cache_get(cache, "room") { … }` offers the fields of `Session`. For `let rows = csv.decode::<Reading>(source)?;`, try `rows[0].`. A complete `if` expression can supply the type when all branches return the same record.
- Inside `seq.map(requests, |req| req.path)`, type `req.` to see those request fields. In `seq.map_indexed(requests, |i, req| …)` they appear on the request parameter. For a pair of type `(int, http.Request)`, try `pair.1.` or unpack it with `let (_, req) = pair;` and type `req.`.
- Looking for an integer conversion? Type `int.` to see available core functions such as `parse_int`, `to_int`, and `int_text`. When the list says **Replaces int.**, **Tab** replaces the type and dot along with the typed prefix. For example, accepting `parse_int` in `let count = int.pa` leaves `let count = parse_int`. Type `(` for the parameter hint.
- Type `(` or a comma in a call to see the active parameter. **Ctrl+Shift+Space** opens signature help in the Inspector. **Ctrl+K** inspects a symbol.
- Use **Ctrl+Alt+I** or **Quick Open → Types** to search inferred types in the active file. Select a result to preview its declaration, then press **Enter** to jump to it. If the project has type errors, fix them and press **Ctrl+R** to refresh.
- With an SDK suggestion highlighted, press **Ctrl+M** or click **MCP** to [look up the signature](#browse-the-rustv-sdk-with-mcp) without inserting it.
- Right-click **Suggest** or open **Settings → Editor** to configure automatic suggestions and call hints. Keyboard requests remain available.

![Studio showing text.trim suggestions at the caret, the MCP lookup action and two lint warnings in Problems](assets/rustv-studio-language.png)

### Work through compiler problems

Click the **LSP** indicator or choose **Problems**. The list groups up to 200 reports by file in source order. The badge on **Problems** counts errors and warnings across the project. It stays visible while you filter the list and disappears when the reports clear.

Use **Current file** to follow the active tab. Filter by words in the message, compiler code, file path or related locations. **Esc** clears the text filter.

Studio runs `rustv lint --json` in the background when you open or save a RustV project. **Lint** or **Ctrl+F7** runs it on demand and opens Problems. If RustV files have unsaved changes, the manual command asks before saving all tabs. Automatic lint never saves edits. Turn it off in **Settings → Editor → Code quality**.

Lint warnings have amber or rust-colored underlines. Hover over an underline for the message and fix shortcut. Select **Warnings** to filter the list. Editing a RustV source clears saved warnings until the next check. **Ctrl+.** previews supported fixes for unused imports, bindings and `mut`. **Apply to tab** leaves the change unsaved. Warnings that need a decision offer guidance or an assistant draft.

Use **Up** and **Down** in the filter or click a disclosure arrow to inspect details without moving the editor. Click a related location to go there. **Enter** in the filter opens the selected problem. **F7** and **Shift+F7** visit the next and previous matches, wrapping at the ends. In a side-by-side text comparison those keys move between changes instead.

Choose **Quick fix** to review a compiler edit. **AI edit** prepares a draft for the file. Ctrl+click a diagnostic or drag it to Assistant to attach the report. **Attach…** lets you choose chats. The attachment button beside the filter previews the matching reports across pages. Studio includes the message, code and up to 16 related project locations for each report, with a 32 KiB summary limit. Review the preview for any omitted text.

### Search and edit

- Press **Ctrl+G** or click the cursor position to preview a location in this tab. Use `20` for a line, `20:5` for a column, `20-26` for a range, or `+3` and `-5` for relative movement. Lines and columns start at one. **↑** and **↓** move by one line. **Page Up** and **Page Down** move by ten. **Esc** restores your view without changing the selection. **Enter** jumps, then **Alt+Left** takes you back.
- **Ctrl+Shift+F** searches project text, including unsaved tabs. Choose a match to jump to it. **F4** visits the next result and **Shift+F4** goes back. Search stops at 200 hits or 128 MiB of input. Use a longer query or turn on case or whole-word matching to narrow the results.
- **Ctrl+F** searches the active editor, chat, activity list, console, output or review preview. **Enter** or **F3** finds the next match, **Shift+F3** the previous one. In the editor’s Find field, **Shift+Enter** moves back and **↑** and **↓** recall recent searches. Studio keeps up to 24 searches until you switch projects or exit.
- Use **F2** on a RustV name to preview a rename. **Ctrl+.** requests compiler fixes for a diagnostic. Review the affected files in **Edits**, then apply the changes to tabs. A stale file or editor blocks the batch. **Ctrl+Z** undoes the edits in one tab. **Ctrl+Shift+S** saves all tabs.

### Replace in this tab

Select a few lines and press **Ctrl+H** to search just that block. The highlighted range follows your edits as you move between matches. For part of one line, select the text and use **Ctrl+Alt+F**. Press it again or choose **Whole tab** to remove the limit. **Ctrl+F** and **Ctrl+H** use a short single-line selection as the search term.

- **Tab** moves from Find to the replacement. **Enter** in the second field replaces the selected match and advances. Leave the replacement empty to delete the match.
- **Review…** or **Ctrl+Enter** opens a diff. Check the changes to keep. Press **Ctrl+Enter** again to apply them to the unsaved tab or choose **Attach diff** to add the proposal to a chat draft.
- Restricted searches and replacement reviews show up to 200 matches. Narrow the query or select a smaller block to see others. **All** replaces every occurrence immediately and is available only in a whole-tab search. One **Ctrl+Z** undoes the group.

### Search commands

Press **Ctrl+Shift+P** to search actions, keyboard shortcuts, chats and terminals. Type `settings approval` or the name of a task. Choose **All** or a category with **Ctrl+1** through **Ctrl+7**. Move with the arrow and page keys. Click **Choose** or press **Enter** to run the selected command. Press **Esc** to return. From the terminal list or actions, **Ctrl+Shift+P** opens all commands.

The list stays in place while jobs run. **Ctrl+R** refreshes it. Studio checks the selected action again before running it. With an empty query, recent navigation commands appear first. File, search, chat and review actions follow in an open project. **Ctrl+P** switches to Quick Open. In Quick Open, use **Ctrl+Shift+P** to switch back after attaching or clearing your selections.

### Preview files and collect references

In **Quick Open**, try `main.rv:20`, `main.rv:20:5` or `main.rv:20-26`. Use `:20` for the current file. Lines and columns start at one. **Up**, **Down**, **Page Up** and **Page Down** browse without opening tabs. **Ctrl+F** searches inside the preview and **Alt+Home** returns to the match. Press **Enter** to visit a result or **Esc** to return to your original position. **Ctrl+R** refreshes a changed file.

On a RustV name, use **F12** or **Ctrl+click** to jump, **Alt+F12** or **Ctrl+Shift+click** to peek, and **Shift+F12** to inspect up to 4,096 project references.

- **Ctrl+L** adds the result to the assistant draft. A whole file follows its latest contents. A symbol, a line address or text you select in the preview takes a snapshot.
- **Ctrl+Space** checks a result. You can check several across groups. Use **Selected** to inspect them, then **Enter** to attach only the checked items. **Clear** returns to browsing. No message is sent.

### Replace across project files

Press **Ctrl+Shift+H**. A single-line selection fills in the search. **Tab** and **Shift+Tab** move between the two fields. Use **Aa** for case-sensitive matches or **Word** for whole words. Matching is literal. The default ignores differences in ASCII case. Leave the replacement empty to remove matches.

Click the file filter beside **Word** to narrow the list. For example, `*.rv, web/, !*_test.rv` searches RustV files and the web folder, leaving out those test files. Patterns are case-sensitive. Use a comma between patterns, `*` for any text, `!` for exclusions and `/` for project-relative paths. A trailing slash includes a folder’s contents. **Open tabs** limits the search further. **Reset** clears these filters.

Press **Enter** in the replacement field or click **Review changes**. Only the listed matches can change. Toggle a file or a single match. **Alt+Up** and **Alt+Down** move between matches and **Ctrl+Space** includes or excludes one. **Ctrl+Page Up** and **Ctrl+Page Down** move in groups of 20. Selecting a file includes all its listed matches across pages. **Ctrl+1**, **Ctrl+2** and **Ctrl+3** show the diff, original and result. **Attach diff** puts that file’s proposed changes in your assistant draft without editing anything.

**Ctrl+Enter** applies the checked changes to tabs. Newer edits in any selected file block the whole batch. Undo per tab with **Ctrl+Z**. For the latest multi-file replacement, rename or restore, use **Undo** and **Redo** in the status bar or command palette. Studio skips tabs you already restored and stops if it encounters newer work. Even after a save, undo only changes editor buffers. Switching projects clears the group.

### Work alongside other editors and agents

When a file changes outside Studio, the active tab offers **Compare**. Use it to inspect both versions and choose which one to keep. If both changed, **Merge** combines separate changes automatically. For each conflict, choose **Use editor** (**Ctrl+1**) or **Use disk** (**Ctrl+2**). Press **Ctrl+Enter** to visit the next unresolved conflict or review the result. **Alt+Left** and **Alt+Right** revisit earlier choices.

Open **Diff** or **Result** before applying a merge. If another save arrives, **Recheck** keeps decisions for identical conflicts. Applying updates the tab. Check the result and press **Ctrl+S** to write it. **Ctrl+Z** brings back your draft. If the file disappeared, use **Save copy** to create a new project file.

### Compare text side by side

Choose **Side by side** or press **Ctrl+backslash** while reviewing a file change, a merge, project replacements, a restore, an assistant edit, a code block ready to insert or a change under **Since last send**. Check the headings to see which two versions you’re comparing. For a proposed edit, the result includes only checked changes. **This change** isolates one section, even if you excluded it. The review stays open behind the comparison.

![Two versions of a RustV file with aligned lines and highlighted changes within each line](assets/rustv-studio-diff.png)

- Press **F7** or **Shift+F7** to move between changes. The panes scroll together vertically. The chevrons in the margin follow the selected change. After scrolling elsewhere, click the change counter to return to it.
- **Ctrl+E** folds or expands unchanged lines. Click a folded row to reveal the full text there. The **¶** button or **Ctrl+Shift+W** shows spaces and tabs. Check the column headings for a missing final newline. They describe the line endings in each snapshot. A disk comparison uses the file’s saved line endings. Tab and assistant snapshots can use normalized LF endings.
- **Ctrl+1** searches the left version and **Ctrl+2** searches the right, including folded lines. **Ctrl+F** searches the focused side. Use **F3** and **Shift+F3** for more matches.
- **Ctrl+C** copies the selected visible code, skipping gaps and folded rows. The copy button above a column includes the entire version. **Esc** closes search, then returns to your review with its choices intact.

Studio shows long comparisons in pages of 768 aligned rows. **Ctrl+Page Up** and **Ctrl+Page Down** switch pages. Search, **F7** and the full-version copy buttons work across pages. Studio compares up to 65,536 lines per version. Large changes may show only line highlights. You can always go back to the original review.

### Adjust your workspace

Use **Ctrl+F6** to move through the visible toolbar, Explorer or Search, editor, Preview, bottom panel and right sidebar. **Ctrl+Shift+F6** goes back. A stripe in the theme’s accent color marks the active panel. Hidden panels stay closed. You can leave a running app, web page or terminal this way without stopping it.

Open **Studio settings** with **Ctrl+comma** or the gear in the left rail. Choose a section or use **Ctrl+1** through **Ctrl+7** inside the window. To go straight to one setting, press **Ctrl+Shift+P** in Studio, type a name such as `tab width` or `terminal text size`, and press **Enter**.

Studio starts in **Midnight** (deep blue) unless you have saved a different theme. In **Workspace → Color theme**, you can also choose **Graphite** (the original dark theme), **Grove** (forest green), **Daylight** (cool white) or **Paper** (warm ivory). Select a sample to preview it across the workspace, open tabs and terminals. From the keyboard, search Commands for `color theme`, then use the arrow keys and **Space** to try a sample.

Turn on **TimeShifting** to follow your computer’s local time. Studio switches to **Daylight at 06:00**, **Paper at 12:00**, **Grove at 18:00** and **Midnight at 22:00**. Midnight stays on until 06:00 the next morning. The switch previews the current theme right away, and the schedule continues while you work.

Turn off **TimeShifting** to return to your last manual choice, or select a sample to stop the schedule and use that theme. **Apply** saves your choice on this computer. **Cancel → Discard** restores the previous theme or schedule.

| Section | What you can change |
| --- | --- |
| Workspace | Choose a fixed theme or turn on **TimeShifting**. Turn on **Compact workspace** to fit more files and tools around the editor. Choose which panels open with the next project. Remove individual paths from Recent or turn off **Remember recent projects** to clear the list. Project files stay on disk. |
| Editor | Preview text size, line spacing, line numbers, current-line highlighting, word wrap and tab width. Choose **Tight**, **Standard** or **Relaxed** independently of your workspace spacing. Adjust automatic indentation and member suggestions. |
| Run & review | Choose Preview or split view, a starting web width and which mark tool is selected after F8. Automatic keeps an existing split. |
| Terminal | Select the shell for new tabs. Set text size, scrollback and whether open terminals follow new output. Reducing scrollback can remove older lines. |
| Assistant | Choose a provider and which notes, images and history new chats include by default. Existing drafts keep their own settings. |
| Approvals | Keep a remembered approval in its own chat when switching, preselect exact file versions in approval prompts and manage permissions or queued follow-ups per chat. |
| Shortcuts | Look up a command by name or key combination. **F1** opens the same guide from the main window. |

Each category shows its pending change count. Click the count at the bottom or press **Ctrl+R** to compare old and new values across categories. Select a change to jump to its control, or use **Undo** to drop that change.

- Use the undo arrow beside a control to restore its previous value. **Revert** restores the whole category as you opened it. **Reset section** chooses its defaults.
- In **Workspace**, paths marked **Remove on Apply** stay visible. Click the undo arrow to keep one path. After **Clear list**, choose **Keep all** to restore the list without changing other settings. Removing an entry leaves the project files on disk.
- **Apply** or **Ctrl+Enter** saves and closes. Use **Esc** to cancel. Studio asks before discarding pending changes.

Studio stores these preferences and up to six recent paths in `studio.json` under `$XDG_STATE_HOME/rustv` or `~/.local/state/rustv`. Each window merges its edits with the latest saved values. This file contains no chat text, model names or approvals.

## Work in Terminal

Choose **Terminal** beside **Output** or press **Ctrl+grave** (the backtick key) to open a shell in the project folder. From the editor, **Ctrl+Shift+U** toggles Output. From a shell, choose the **Output** tab or use **Ctrl+Shift+P** and search for **Show output**. Right-click an Explorer folder, file, editor or tab to open a terminal in that folder. The app’s Console stays in Preview. When Studio knows the SDK’s absolute location, new shells put its directory first on `PATH`.

- Click **+** or press **Ctrl+Shift+grave** for another shell. Up to eight stay open per window. Switch with **Ctrl+Page Up** or **Ctrl+Page Down** while the terminal has focus. Use the tab list to find a session by name.
- Right-click a tab to rename it, move it left or right or open another shell in its starting folder. Middle-click to close. Studio asks first if a program is running. Restarting an exited tab keeps its custom name and split position.
- Use **Split** or **Ctrl+Shift+backslash** for a second shell in the same starting folder. The same shortcut moves focus between the panes. Drag the divider, maximize one side or use **Terminal actions** to switch between side-by-side and stacked views. Both panes count toward the eight-session limit.
- **Ctrl+C**, **Ctrl+R**, Tab and Escape go to the running program. Use **Ctrl+Shift+C** to copy, **Ctrl+Shift+V** to paste and **Ctrl+Shift+F** to search. Search is literal and ignores case. **Enter** and **Shift+Enter** move between matches.
- Studio reviews a **Ctrl+Shift+V** paste containing line breaks, including a single trailing Enter. Edit the preview before choosing **Paste**. By default Studio removes final line breaks. Internal line breaks may still run commands. **Esc** cancels. Change this behavior in **Settings → Terminal**. This review also applies to Paste from the menu, Shift+Insert and middle-click.
- **Ctrl+click** a project location such as `src/main.rv:8:3` to open it. For a filename with spaces, select the full location and press **Ctrl+Shift+Enter**. Studio checks the shell’s starting folder and the project root. If both match, choose the file. After changing directories in the shell, use a project-relative or absolute path.
- Select output, then use the attachment button or **Ctrl+Shift+L** to add just that text to an assistant draft. Right-click the selection to choose other chats. Check for private data before sending. Other scrollback stays in the terminal.
- Drag the top edge to resize the panel. Studio remembers that height in the project. **Ctrl+Shift+J** gives it more room or restores its size.
- Start a run with the terminal open to keep it below the preview. F8 temporarily hides it for screenshot notes. A dot on **Output** flags errors while the terminal stays in view. Hover over **Terminal** to check which background sessions finished. Open a marked session to clear its dot.
- **Ctrl+grave** hides the panel and leaves commands running. In Split, the keyboard returns to the pane you opened Terminal from. **Ctrl+Shift+W** closes the selected terminal. An exited tab keeps its output until you close or restart it. **Restart** starts the current default shell in the original folder. Leaving the project disconnects its terminals. Save work in interactive programs first.

## Use Preview

**Run**, **Check**, **Test** and **Build** save edited tabs first. A conflicting disk change stops the save. **Check**, **Test** and **Build** show compiler output below the editor.

Before the first run, **Preview** lets you choose a target, edit arguments, run the app or try a form. As the compiler and app start, the pane shows the current step, elapsed time and recent output. If a launch fails, use **Retry**, open **Output** or jump to the reported source line. Focus mode and an open terminal stay in place until you choose another panel.

The attachment button on a failed launch opens **Attach to chats**. Review the excerpt before choosing drafts. A long log keeps its beginning and end with an omission marker. This excerpt comes from the launch, so a simultaneous check or test won’t appear in it. App and compiler output may include private data.

Right-click **Stop** or use the command palette to stop only the preview or only a concurrent compiler command. **Shift+F5** stops both. Your shells and assistant requests keep running.

Press **Ctrl+Alt+2** to put Code and Preview together. Drag the divider to adjust the split. Studio remembers separate proportions for side-by-side and stacked panes while the project is open. Click the rotate button to change direction. Right-click either split control for **Automatic layout**, **Side by side**, **Top and bottom** or **Equal sizes**. **Ctrl+2** gives Preview the full center area.

Press **F11** or click the focus button to hide the sidebars and bottom panel. The toolbar and rail stay available while your terminals and chats run. Press **F11** again to restore the panels. Opening a panel also leaves focus mode. If the terminal has the keyboard, use the button. Right-click the focus button for **Reset panel sizes**.

Use **Ctrl+Alt+R** to edit arguments for the next run. Quote a value such as `"two words"` to pass it as one argument. Studio passes the strings directly without a shell. It clears the arguments when you change projects and omits them from the run record.

| Target | What to expect |
| --- | --- |
| Auto | Studio looks for Lantern, SDL and HTTP server code in the entry file. It skips comments and quoted text. Override the target for wrappers or unusual entry points. |
| Desktop | The app runs on a private X display. Studio shows the mapped window and forwards keyboard and pointer input. |
| Web | Print the loopback URL on a line by itself, such as `http://127.0.0.1:8080/`. Studio loads it in a fresh WebKitGTK view. Use Back, Forward, Reload or Home. Click the address to copy the full URL, including any query and fragment. |
| Console | Read output and send input lines or EOF. You can capture the visible console after the process exits. |

### Work on a web app

Choose **Web app** from the starters and press **F5** to run Harbor. Its tide gauge sends readings while the page is open. You can take a note as soon as the chart appears. For your own server, print an HTTP or HTTPS address on its own line with an explicit port on `127.0.0.1`, `localhost` or `[::1]`. In **Auto**, Studio recognizes a local URL even if another module starts the server. A command that uses HTTP internally and exits successfully without printing a URL keeps its console results. Choose **Web** to flag a missing URL as a launch error.

For example, [Room Desk](../examples/web/room_desk.rv) runs a short console check by default. Use **Ctrl+Alt+R** to set its program argument to `serve` and press **F5** for the form. For `https`, [configure a local certificate](web-forms.md#run-room-desk-over-https) that WebKit accepts. If WebKit rejects it, fix the certificate and press **Retry**.

When the server reads standard input, right-click the address and choose **Send input to server…**. You can also find this command with **Ctrl+Shift+P**. Press **Enter** to send one line to the running server. For example, send `reload` to Room Desk in HTTPS mode after replacing its certificate files. Check **Output** for the reply. **Esc** hides the field and keeps your unsent line for this run. **EOF** closes standard input until the next run.

Click inside the page or use **Ctrl+2** to give Preview the keyboard.

| Action | Shortcut in the page |
| --- | --- |
| Visit a path such as `/orders?filter=open#today` or paste a full URL from this app | Ctrl+L, then Enter |
| Go back, forward or to the launch URL | Alt+Left, Alt+Right, Alt+Home |
| Find text in the page and step through matches | Ctrl+F, Enter or Shift+Enter |
| Open or close Web Inspector | F12 or Ctrl+Shift+I |
| Toggle Output or Terminal | Ctrl+Shift+U or Ctrl+grave |
| Search Studio commands | Ctrl+Shift+P |
| Reload the page | Ctrl+R |
| Reload without using cached files | Ctrl+F5 or Ctrl+Shift+R |

**Esc** closes the route or search field. If you open the size controls or server input while typing a route or search, press **Esc** in the new field to resume typing where you left off.

A local link that requests a new tab opens in Preview. **Back** returns to the previous page. If a reload or history action could repeat a form submission, choose **Resend** to continue or **Cancel** to keep the page. **Esc** also cancels. In split view, click the editor before using editor shortcuts.

Press **F12** in Preview or choose **Web Inspector** from the address menu. **Web Tools** opens in the bottom panel. Use **Elements** to inspect the page and try CSS changes. Use **Console** to see messages and **Network** to check requests while you reload. Changes made in the inspector belong to the running page. Edit your source files to keep them.

![Fieldbook running in Preview with Web Inspector network requests below and a saved Run 1 screenshot note on the right](assets/rustv-studio-web.png)

Drag the divider for more room. The × on the bottom panel hides the tools and keeps the session open. Choose the **Web Tools** tab to return. **End** closes the inspector. Stopping or replacing the app closes its inspector too. **F8** captures the visible app at its current size, excluding the panel.

For assets your server reads from disk, use **Ctrl+S** in Code and **Ctrl+F5** to reload without recompiling. In Split, the cursor stays in Code. To combine these steps, right-click **Reload** and choose **Reload web assets on save**. Saving changed HTML, CSS, JavaScript, JSON or XML files, including SVG, now reloads the page without cache. This can reset unsent form input. Studio skips automatic reload after a POST and during a build. Turn it off in the same menu. The option resets when you open another project.

Use **F5** for code or embedded assets. While Studio builds a replacement web server, you can keep using the old page and taking notes for its run. If compilation fails, your form input stays in place. Open **Output**, fix the error and press **F5** again. Use the × next to the build status to cancel the rebuild or dismiss its error. **Shift+F5** stops both the server and the pending build. A successful build starts a fresh session at the new launch URL.

Click the size in Preview or press **Ctrl+Shift+M** to try a phone, tablet or laptop layout. You can also enter a width and height from 240 to 4096 pixels, leave either blank to fit, then press **Enter**. **Rotate** swaps the dimensions. **Fit** clears both. Press **Esc** in a field to close the controls. These choices resize the page without reloading it or changing the starting width in Settings.

The size button shows the space the page actually has. If the highlighted size is smaller than requested, enlarge Preview or press **F11** to give it more room. If the first page fails, check **Output** and choose **Retry**. If a later link fails, the last page stays visible while you check the address. **Retry** requests the failed route again. Capture stays unavailable until the next page is ready.

The Web view restricts top-level navigation to the app’s origin. Web pages can still fetch external resources. Project programs run with your operating-system permissions. Use trusted projects. Studio does not provide an execution sandbox for your app.

## Review a run

In **Review**, pick a run and filter by **All**, **Open** or **Resolved**. Click the magnifying glass beside the run details or press **Ctrl+F** with Review focused. Enter words from a note, filename, date or web route. In this field `#3` means note 3 of this run. Press **Enter** to open the first match, **↑** or **↓** to step through the results, and **Esc** in the field to close the search.

Use the picture button beside the run selector to show a larger screenshot above each note. The list button switches back to compact notes. Both views keep your search, checked notes and current screenshot. Switching to the selected notes or changing the filter keeps a matching screenshot open at the same zoom. You can also find **Show larger screenshots** or **Show compact notes** in Commands.

Click a thumbnail or press **F9** to inspect a screenshot. **F9** and **Shift+F9** move forward and back in the filtered list, including across pages. Click the caption under a screenshot to reveal its card. Scroll to zoom toward the pin, drag to pan and press **Ctrl+0** to fit. The source link opens the recorded editor line. Studio warns when the source may have changed. Your app can keep running while you inspect another run.

Press **F8** in Preview to freeze the visible app before typing. Saving or cancelling the draft restores your earlier panel layout, including focus mode. Choosing an assistant action can bring the chat forward. For web apps the PNG contains the visible page, excluding gutters and controls. The note records the local route without the query or fragment and the viewport size in CSS pixels. A high-density display can produce a larger PNG. Pins and marks use the PNG dimensions. Anything visible on the page can still appear in the screenshot. If the page navigates during capture, wait for it to settle and press **F8** again.

### Point out several issues on one screen

![A numbered box around two dates and an arrow pointing to a checkbox on a captured form](assets/rustv-studio-marks.png)

1. Click once with **Pin** (**Alt+1**) to place or move a single point. For several issues, choose **Box** (**Alt+2**) and drag across an area, or **Arrow** (**Alt+3**) and drag toward a target. Each screenshot can hold up to eight numbered marks and one pin.
2. Click a number beside **Describe** to start a line in the note or return to that line. The same number under the screenshot zooms to the mark. Scroll to zoom, use **Shift+drag** to pan while drawing and **Ctrl+0** to fit.
3. Use **Alt+Backspace** and **Alt+Shift+Backspace** to undo and redo marks. **Ctrl+Z** and **Ctrl+Shift+Z** edit the text independently. Hiding marks with **Alt+0** keeps them in the note.
4. **Ctrl+Enter** saves. **Save and attach** also prepares the note for your next message. Use the arrow beside it to save first and choose one or more chats. Canceling that choice keeps the saved note and screenshot. Preview the request to see each mark’s number and coordinates. These details stay in the text even with **Images** off. With **Images** on, the assistant receives the original PNG alongside the text.

### Choose notes for a draft

Check the numbers on up to 16 open notes. The selection survives paging, filtering and refreshing this run. Click the selected count to review just those screenshots, **Show list** to return to the filter or **Clear** to uncheck them. Resolving a checked note removes it from the selection. Changing runs starts a fresh selection.

- **Copy** copies Markdown with relative screenshot links for the checked notes. With no selection it uses the current filter across all pages.
- **Attach** opens the chat picker for the checked notes, or for open matches when searching. Choose one or more drafts and review the outgoing request before sending.
- **Ask Assistant** prepares a request for the run’s open notes. Use **+** on a card for just that note, or the attachment button under a saved screenshot to choose chats.
- **All runs** (**Ctrl+Shift+R**) has a separate search and selection across runs. In that field `#3` means Run #3.

### Compare two screenshots

**Retest** captures the app before opening a comparison. This preserves a responsive web layout at its current width. For a fleeting moment in a game, capture with **F8** first, then choose **Compare with an earlier note** or press **Ctrl+Shift+R**. Select the earlier note. The text, marks and frame in your draft stay together, even if the app exits. For a live comparison, use the play icon beside **Retest**. Sharing space with an earlier screenshot can change the live app’s layout.

- Press **Ctrl+1** or **Ctrl+2** to inspect either frame and **Ctrl+3** to see both. Scroll to zoom, drag to pan both images and press **Ctrl+P** to hide or show pins and numbered marks. **Ctrl+0** resets the view.
- For matching dimensions, **Wipe** (**Ctrl+4**) lets you drag the divider or move it with **Alt+Left** and **Alt+Right**. **Changes** (**Ctrl+5**) highlights differing pixels in orange. Animation, time and input can change pixels independently of an edit.
- **Follow up** links the new screenshot to the earlier note and leaves its status alone. **Verify fix** prepares a draft with **Resolve earlier note on save** checked. You can add details or clear the check. **Save & resolve** records the new screenshot and marks both notes resolved. Use **Reopen** if the issue returns.
- Click a saved link to compare the original frames without running the app again. If both notes are open, **Attach both** adds them to Assistant. It keeps your **Images** choice. Attaching one note never adds the other automatically.

### Keep a local record

Each project has a `.rustv/studio/` directory with a local Git exclusion and a run counter. An example of the first run is shown below.

```text
run-1/
  run.json
  review.md
  note-1/
    note.json
    screen.png
```

The run records its command, target and hashes of up to 256 source files, each up to 2 MiB. In larger projects Studio prioritizes the active file and the program entry point. The note includes the capture time, elapsed time, screenshot dimensions, editor location, resolution state and optional marks in pixels from the top left. Studio verifies the PNG digest when reopening or attaching the image. If capture fails, Studio leaves the note unsaved. Studio draws pins, boxes and arrows over the image when you view it. The saved PNG keeps its original pixels.

Keep the directory private if it contains personal data. A Git exclusion does not remove previously tracked files. Check screenshots, output and source before sharing. Studio stores reviews locally. An assistant runs only after you send a request.

## Work with an assistant

Open **Assistant** with **Ctrl+3**. Use **Ctrl+Z** and **Ctrl+Shift+Z** while writing a message. Changing chats or submitting a message resets that field’s undo history. Pick the provider, enter a model if needed, and choose the level of access. Studio remembers separate model names for each provider until you close the window. Press **Ctrl+Shift+P** and type a few words to search available commands, including assistant actions.

Choose **Effort** under the mode controls to adjust how the model responds. **Default** keeps the provider settings. Codex and Claude can request low, medium, high or extra high effort. Available levels depend on the model. In Ollama, **Quick** requests a direct answer using `think=false`. Return to Default if the installed model or CLI rejects a setting. Each provider keeps its own choice in this window. Changing effort requires fresh approval.

![The assistant reporting a color edit while Inspector shows the live diff](assets/rustv-studio-assistant.png)

The example shows the Codex CLI with local test responses. **Live changes** opens the current diff in **Inspector**. Studio watches the folders in the initial source snapshot and checks for new files again when the request finishes. The expand button gives long answers more room. The document icon beside Copy copies a complete code block. Choose a block if the reply contains several.

| Mode | What happens |
| --- | --- |
| Ask | Get an explanation, review or plan. Studio requests a read-only session from supported CLIs. |
| Edit | Share one editor buffer. Check the target above the message, review **Diff**, **Current** or **Result**, and uncheck any changes you want to skip. Apply selected changes together. Undo them with Ctrl+Z or save with Ctrl+S. |
| Agent | Let Codex or Claude edit files on disk. Save open tabs first. Codex can also run commands. Review the changed files after completion, cancellation or failure. |

If an Edit reply explains why it needs more information or why the code is already correct, Studio shows the explanation as **No changes proposed**. An invalid replacement shows **No edit applied** and leaves any queued follow-up in the draft for review.

### Check an assistant edit

1. Open **Review edit** for a RustV file. Select the replacements you want to keep.
2. Choose **Check** or press **Ctrl+Enter**. The language server checks the current project and the selected changes against the installed SDK. **Proposed** and **Current** show compiler errors, including errors in other unsaved RustV tabs. Neither check changes your files or the live **Problems** list.
3. Return to **Diff** or **Result** to inspect the changes. Changing the selection clears the report. Check again after an external file change. The check uses the compiler frontend. Use the regular project check for custom native packages and run your tests separately.
4. When **Preview fix** appears, the local compiler found one error inside a selected replacement and verified a correction. Inspect the complete corrected diff or open **Side by side**. **Check** returns to the original report. **Apply fixed edit** updates the open tab in one undo step. It sends no message and leaves the file on disk alone.
5. To ask the assistant for help instead, choose **Draft fix** from the original report. It attaches the selected replacements and compiler report to this chat. Studio includes the original summary only when you keep every replacement. Check the revision again before applying it. An error early in a function can hide another error later in the same function. Long reports show the full error count and mark any omitted details. Studio pins the original tab, keeps any text you typed and leaves the message unsent. Review the context before sending. The proposed changes are still available until you apply them, discard them or confirm a new request.

You can choose **Apply anyway** to make corrections in the editor. For an automatic check, choose **Edit → Apply if clean** before sending the request. While **Checking edit** is visible, **Review manually** takes over. You can also continue in another chat.

If the compiler finds errors, open **Review edit**. Even with **Apply if clean**, a local correction always waits for your approval. No follow-up is sent until you send it. A closed tab, a changed source, an unavailable check or a timeout also leaves the edit for review. The check uses the project's open RustV buffers and saved sources. It does not run tests or execute the program.

### Write and reuse prompts

The message field grows as you type. **Ctrl+Alt+M** expands it further. Press **Esc** in the message to restore its size. While a reply is running you can still see progress and choose **Stop**.

1. Type `/` at the start of a line. Try `/review` for notes, `/retest` for a pair of screenshots or `/test` for RustV tests. Choose a suggestion with **Up** or **Down**. **Enter** or **Tab** inserts editable text. **Esc** keeps the literal shortcut.
2. Attach the files or screenshots you want with `@`. The prompt itself adds no references, changes no permissions and sends nothing. Use **Ctrl+Z** to undo insertion.
3. Open **Prompt library** with **Ctrl+Alt+K**. Search, preview and insert at the caret. Selected message text is replaced. Use **New prompt**, **Duplicate**, or **From draft** to make a personal prompt. Select part of the draft first to save just that text.
4. Enter a shortcut like `signup`, a title and your instructions. **Ctrl+S** saves them. Use **F2** to edit a personal prompt, or **Delete** to remove it. Reopen the library to refresh changes from another window.

Studio keeps up to 64 personal prompts across your projects in `studio-prompts.json` alongside [Studio settings](#adjust-your-workspace). It stores the text you explicitly save, including any pasted content. Avoid saving secrets. Each prompt can contain 8 KiB of text.

### Use code from a reply

Click **Open code** above a fenced code block or press **Ctrl+Alt+C** to browse recent blocks in this chat. **Copy code** copies the original. **Attach** adds it to the draft. You can also select part of a reply, then open **Context → Chat** to attach that selection or choose from the last six blocks.

To try code, place the caret in a visible editor or select the text to replace. Open the block and choose **Review**. Check the destination line and **Diff** or **Result**. **Match spacing** can carry over indentation and prevent a duplicate line break. Turn it off to insert the original block.

Use **Insert into tab** or **Replace selection** to make one undoable edit. A change to the target file or its buffer invalidates the preview. You can still copy or attach the code. Inserting a reply never saves or executes the file.

### Attach references

Type `@` at the start of a word in the message. Keep typing to narrow the list, then use the arrow keys and **Enter** to attach a result. **Esc** keeps the literal text. Use **Ctrl+Space** to check several results before pressing Enter.

Choose **+ Context** or press **Ctrl+Shift+A** to see a preview as you browse. Search names, paths or descriptions and use **Up** and **Down** to preview a file, diff, symbol or screenshot. Click a row or press **Ctrl+Space** to check it. The checks survive switching groups and searching again. **Selected** shows all explicit references, including those already in your draft. Uncheck one to remove it. **Reset** restores the original checks. **Cancel** leaves the draft as it was.

![Choosing a RustV file and a verified screenshot in the context picker](assets/rustv-studio-context.png)

For three or more references, **Manage** opens the selected group. You can also remove an attachment with its **×**. The edit target, **Open notes** and **History** have separate controls.

- In a Codex chat, type `@sdk` and press **Enter** to let Codex look up installed APIs and syntax guides during a request. You can also choose **Context → SDK → RustV SDK tools**.
- Type `@webapp.` in a draft and press **Ctrl+M** to [browse matching SDK names](#browse-the-rustv-sdk-with-mcp). If no project reference matches, **Enter** opens **Browse MCP** for a dotted name. Attaching a result to this chat removes the typed reference. **Esc** keeps your text.
- **Ctrl+L** attaches the selection or current file. **Ctrl+I** pins the current file as an edit target and includes your selection. You can now browse other files without changing the destination.
- Drag a file, tab, search result, diagnostic or open note thumbnail to Assistant. Ctrl-click a file or tab to attach it without switching files. Click an attached name to inspect the contents or screenshot.
- **Project symbols** lets you search declarations across files and attach the matching source lines.
- **Declarations** lets you attach one or more signatures from the active RustV file’s outline. Select the source yourself to include a function body.
- **Unsaved changes** includes the diff from the tab’s last saved version. After an Agent request, choose **Diff** to attach a file’s recorded changes.
- **Problems** supplies compiler diagnostics. A compiler quick fix previews local edits. The assistant action on a diagnostic opens the source and prepares a request.
- Select text in **Output**, **Inspector** or the app **Console** and press **Ctrl+L** to attach just that excerpt. Console selections include the run number. Right-click and choose **Attach selection to chats…** to preview the exact text and share it with several drafts. Later output stays out of the selection.
- The **Output** group in **+ Context** lists selected excerpts separately from the last 6,000 characters of Output and Console. Check these for sensitive values before sending.

File references use the latest open buffer, including unsaved changes. Selected lines, output and diagnostics are snapshots. Each file or selection can use up to 128 KiB. A request can use 16 references and 512 KiB of text. Turn off **Open notes** to omit the selected run’s open notes. Attaching individual notes turns it off automatically. Combine notes from several runs and leave **Images** selected to attach the matching PNGs, up to 12 images totaling 16 MiB. Resolved notes stay out of requests.

**History** adds up to three recent exchanges from this chat with the same provider and model, within 32 KiB.

### Browse the RustV SDK with MCP

Press **Ctrl+M** or click **MCP** in the bottom bar or Assistant. Studio opens the [local Model Context Protocol server](toolchain.md#connect-a-local-assistant) in your RustV SDK. You can use it without an AI account. In a RustV tab, select a name or right-click a call and choose **Look up SDK names in RustV MCP**.

Select a block of RustV code and press **Ctrl+M**. The language server resolves SDK names in the selection, including import aliases. Only the resolved names go to the local MCP server. The selector handles up to 64 KiB of code and shows the first eight distinct SDK names in source order. If there are more, narrow the selection. Choose **Select all** (**Ctrl+Shift+Space**) to keep the matches for a draft, then **Ctrl+4** to review them.

You can also paste exact names, such as `http.Request, webapp.query, webapp.single`, into **API**. Commas start an exact, case-sensitive lookup for up to eight names. Studio lists missing names below the results. **Select all** keeps existing selections and adds each match once.

- **API** (**Ctrl+1**) searches installed calls and types. Try `webapp query` or `trim`. Studio ignores case during search and puts the exact spelling first, so `http.Request` finds the record before the `http.request` function. Studio follows import aliases when you look up a name in code. Older SDKs support call prefixes such as `webapp.ro`. Use **Up** and **Down** to select a match, or **Page Up** and **Page Down** to browse pages.
- **Guides** (**Ctrl+2**) lists examples available in your SDK, including imports, errors, projects, tests, configuration, web requests and collections.
- **Environment** (**Ctrl+3**) asks before inspecting a project. **Read setting names** compares `.env` with `.env.example` and shows which names are set, empty or missing. Values and comments stay private. Leaving the tab closes project access.

![RustV MCP showing the installed webapp.room signature and matching calls for webapp.ro](assets/rustv-studio-mcp.png)

**Copy** copies the displayed signature, example or setting status. API results include the import, public fields and enum choices when available. For example, look up `webapp.Status` to see a complete `match` with branches such as `webapp.Status::Found { "Found" }`. The snapshot includes the example and any warning that the installed SDK cannot use the API. **Attach** (**Ctrl+L**) adds a snapshot to the current draft. **Choose chats…** lets you preview it for several drafts. Review setting names before sharing, since they can reveal services you use. Attaching a result leaves the draft unsent and gives the assistant no permission to run tools.

To share several SDK examples at once, choose **Select** or press **Ctrl+Space** on each API or guide. Keep searching across pages or switch between API and Guides. For example, select `http.Request`, `webapp.query`, `webapp.single` and the **Web requests** guide.

Open **Selected** with **Ctrl+4** to review the snapshots. Remove individual entries or choose **Clear all**. When there’s a selection, **Attach** and **Choose chats…** add only the selected items, even if the search highlights another result. Each one gets its own removable chip. The draft still has a limit of 16 references. Attach a setting name separately from **Environment**. Closing the browser discards the selection.

**Use with Codex** adds a tools chip to the current chat. Preview the request before sending. Studio starts the SDK with `--no-project` for that Codex request and enables only `rustv_api` and `rustv_syntax`. The provider’s own file permissions still depend on its mode and configuration. Studio leaves your Codex configuration unchanged.

Remove the chip with **×** to stop offering these tools on future requests. Switching providers also removes it. If Codex cannot start this SDK, check the connection with **Ctrl+M** or remove the chip and attach a signature instead. Activity shows SDK lookups, match counts, guide titles and cached input tokens when the CLI reports them.

Press **Esc** to close the browser. Linux Studio kits ship with a prebuilt MCP helper for faster first lookups. After a successful SDK lookup, Studio keeps the connection ready for up to one minute. Project access always ends when you leave Environment. Use **Ctrl+D** to disconnect immediately and close the browser. Use **Ctrl+R** to reconnect after upgrading the SDK. **Copy config** copies a client configuration for this SDK with `--no-project`, even while you’re viewing setting names.

### Manage chats and agents

Press **Ctrl+Alt+N** for a new chat while the current request continues. You can run up to six chats at once in one project window. For example, leave a Codex task running, ask Claude to review a different file and use Ollama for a local question. Each tab keeps its own model, references, editor target, draft, queue, activity and last sent request. **Ctrl+Z** and **Ctrl+Shift+Z** in the message box follow that draft across switches. Sending clears that draft’s undo history, including when an approved follow-up sends in the background. You can configure each chat before typing a message. Opening a seventh chat brings up the list so you can choose which tab to close. A dot marks a running request and a diamond marks an unread reply.

Chat tabs stay in place while jobs run. Press **Ctrl+Alt+Page Up** or **Ctrl+Alt+Page Down** to switch in tab order. Right-click a tab to move it, rename it, compare it with the current chat or copy its draft. Middle-click an idle tab to close it after confirmation. Closing the active chat selects the next tab or the previous one at the end.

Hover over the Assistant icon or the task count in the status bar for the latest activity and elapsed time. A hidden reply stays marked until you open its chat. Press **Ctrl+Alt+U** or choose **Next unread** in **Chats and agents** to go directly to the latest message. Studio checks the current tab first, then wraps around in tab order.

Press **Ctrl+Alt+H** or click the running count to open **Chats and agents**. Each row shows the current activity or a short excerpt from the completed reply. Applied edits show their summary. Use **All**, **Running**, **Review** or **Drafts** (Ctrl+1 through Ctrl+4). **Drafts** includes unsent messages, queued follow-ups and new attachments, even with an empty message. Find this list from Commands by typing `unsent drafts`. Rename a task, switch to a reply or stop one request. **Stop all** asks for confirmation. Stopping keeps drafts and any changes already written.

To attach a file without switching chats, drag it to the destination tab. Search results and problems work too. For several drafts, right-click a file, a source selection, a note or selected output in a terminal or log and choose **Attach to chats…**. You can also use the arrow beside **Attach** when selecting notes across runs.

- Click recipients or press **Ctrl+1** through **Ctrl+6**, then **Ctrl+Enter**. With no recipients selected, choose **New chat** for a fresh draft. **Esc** closes the chooser.
- Studio checks all recipients before attaching. An updated draft needs fresh approval and loses its queued send. If a reply finishes with its chat selected in the chooser, Studio holds that follow-up as a draft. Other chats can keep working.
- Pinning specific notes turns off **Open notes** in the chosen chats. Each keeps its **Images** setting. Resolving a note removes it from drafts in this window. Already sent requests keep their original record.

To compare providers, click the copy icon beside a chat. Studio takes its draft or last question and current references. Choose a provider and review before sending. The new chat starts without history, approvals or queued actions.

Click **Compare** or press **Ctrl+Alt+B** for two live views. Choose two chats and switch between **Reply**, **Question**, **Activity** and **Changes**. Selecting the other pane’s chat swaps the columns. Click **Freeze** to hold both views while jobs continue. **Resume** catches up. A selection also holds its pane so new text cannot replace what you are reading.

In **Changes**, **In both** lists paths that appear in both panes. Pick a file and choose **Results** or **Starting files**, then click **Compare** or press **Ctrl+backslash**. Use F7 to step through the differences. **Esc** takes you back with the panes intact. A frozen pane keeps its recorded version until you resume it.

A **Proposal** is the full result of an unapplied Edit. **Observed** is a disk snapshot and can include another writer’s changes. **Absent** means the file did not exist at that point. Comparing versions leaves both proposals, your editor tabs and disk alone.

To share a passage, select it and choose a destination under **Attach to**. Click **Attach selection**, then **Open draft** to inspect the reference. With no selection, the button names the displayed text it will attach. A new attachment clears any queued send in that destination and preserves the draft. No request starts automatically.

All agents in this window use **the same project folder**. Give concurrent writers different files when possible. Studio warns when a second Agent will share the folder. Each Changes view compares the project to that task’s starting files, so a change can appear in more than one chat. An approved **Auto apply** edit can finish in the background if its original tab and disk version are still current.

Switching chats clears remembered approvals by default. To keep them in their own chats, open [Settings](#adjust-your-workspace) and choose **Approvals**. Under **This window**, check each chat’s provider, mode, approval policy and queue.

- **Reset** returns that chat to **Preview first** for future requests. A previously approved follow-up keeps its own permission.
- **Unqueue** keeps one follow-up as a draft. Use the checkboxes above the list for all chats. Review individual changes and choose **Apply**. A queued request can start until you apply. Requests already running keep their original permissions.

If you change the selected run, check the included notes before sending. Studio warns about unsent drafts, unread updates and pending edits before clearing chats when you switch projects or close the window. Providers may keep their own records.

### Review and follow a request

Use the preview icon beside Send to inspect the outgoing text. Select a row under **Included** to jump to that exact section, even if names or note numbers repeat. Click a verified thumbnail to inspect the original. Use **Marks** to show or hide annotations. **Esc** returns to the text. **Ctrl+F** searches it. The request is checked again before sending.

After the first send, choose **Since last send** or press **Ctrl+2** in the preview. Select a changed file, review, setting, message or chat history. Switch between **Diff**, **Last sent** and **Current** with **Ctrl+3**, **Ctrl+4** and **Ctrl+5**. **All request text** includes the surrounding instructions. **Show in request** selects the current attachment. **Ctrl+1** returns to the outgoing request. Studio keeps the comparison local.

With the message field focused, **Ctrl+Enter** starts a request or opens its approval. **Chat** shows the conversation and recent public steps. Click a published **Plan** to open the full checklist in Timeline. The fraction counts steps the provider checked off. If the list exceeds 48 steps, Studio labels the part it can show.

**Activity** lists events with elapsed time. Click the warning indicator for details. **Changes** shows source diffs. In a narrow sidebar, hover over either tab for its exact count.

A reply may arrive in chunks or all at once. Studio reports incoming bytes before a public update and usage counts when available. After 15 seconds without an update, the timer and the running chat’s tab turn amber. Check the last status in **Chats and agents** or hover over the timer. The request stays active until it finishes or you choose **Stop**.

While a reply is coming in, type your next message and change its references. The active request stays the same. **Ctrl+Enter** keeps a draft while the assistant is busy. To check what Studio sent, click **Sent request** or press **Ctrl+Alt+P**. Each chat keeps the last request text in this window. Studio checks each screenshot against its original digest before showing it again.

In **Ask**, click **Queue…** or press **Ctrl+Alt+Enter** to review one follow-up. **Queue once** sends it after a successful reply. With **History** checked, the preview marks where the current answer will go. This follow-up includes only the current question and its completed answer, up to 32 KiB. Uncheck **History** to send the draft on its own.

Click **Queued**, press **Ctrl+Alt+Enter** again or edit the message to keep it as a draft. Stopping the first request, an error, a changed attachment or another open review keeps the draft unsent. A queue confirmation always checks exact file contents and screenshots, even with automatic approval enabled. If the first request ends before you confirm, close the preview and send the draft yourself.

Scroll up or select text to pause automatic scrolling. The down arrow highlights as new output arrives. Click it to resume following. Ctrl-click an underlined project reference such as `main.rv:26` to open the location. **Ctrl+Shift+L** lists referenced files. **Stop** cancels the process. The circular arrow restores the previous request for editing.

### Follow tools below the editor

Click the elapsed time or press **Ctrl+Shift+Y** for **Timeline**. Keep editing while a request runs. Filter by **Tools**, **Files** or **Issues**. **Files** shows changes Studio observed on disk. Other processes can also make changes. Select **Plan** if the provider published a checklist.

![Studio showing a sample provider plan while the editor stays open](assets/rustv-studio-timeline.png)

Choose a file row to open a file that is still in the project. Select an operation or warning to locate its entry in **Activity**. Use the magnifier to filter rows and the copy button to copy the visible list. Scroll up to pause following. The down arrow returns to the newest event.

Studio groups notifications by tool ID. The time on the left is relative to the start of the request. Durations on the right measure the interval between notifications in Studio. A dash means there was no separate timing. The timeline keeps the most recent 128 entries and up to 48 published plan steps for the last request in each chat. It shows public status and tool names. Raw shell commands, tool output and private reasoning are excluded.

### Choose approvals

- **Preview first** is the default. Send once or check **Remember approval in this chat** for matching requests. Use **Reset** in the panel to revoke approval.
- **Auto send** asks once for the current context scope. Later sends still require a click or Ctrl+Enter. A queued follow-up has its own one-time confirmation. Reusing a file by name can send updated contents. Changing the provider, model, effort, mode, edit target, history setting or references requires fresh approval.
- **Auto apply** in Edit mode also applies a valid response without another prompt. It requires a matching original buffer. Undo with **Ctrl+Z**. It does not save the file.
- **Apply if clean** in Edit mode applies the entire proposal to a matching RustV tab only when the proposed version has zero compiler errors. Other files and inconclusive checks wait for [review](#check-an-assistant-edit). Undo with **Ctrl+Z** and save separately.
- **Auto review** in Codex Agent mode also delegates tool approval decisions to [Codex automatic review](https://developers.openai.com/codex/cli/reference/). It uses the workspace-write sandbox. Project trust and provider configuration still matter.

To limit approval to the reviewed versions, select **Ask again when files change** beside **Remember approval in this chat**. Studio compares the contents of the edit target and each attached live file, including unsaved changes. A different version brings back the preview and names the change. This check covers files you attach or target for editing. Agent mode can access other files in the workspace.

Click the approval status beside **Reset** to inspect what the next request would include. You can check the scope even before typing a new message. A placeholder marks the empty draft. Close the preview to keep writing.

### Review and restore Agent changes

An Agent request authorizes direct changes. Stopping it leaves completed writes on disk. Studio compares up to 256 existing source files within 8 MiB and looks for new files. The active file and program entry point take priority. Other programs may have changed those files during the request. Use version control for a complete history.

Choose **Review disk changes**. Filter by file or change type and choose **Diff**, **Before** or **After**. **Alt+Left** and **Alt+Right** move between files. **Attach diff** adds the recorded changes for one file to your next message.

To keep part of a change and undo the rest, select a modified file and click **Restore…** or press **Alt+R**.

![A partial restore with selected changes in RustV and CSS](assets/rustv-studio-restore.png)

1. Studio checks the current file’s changes. Other modified files matching your filter start unchecked. Check a file or one section. Use **Alt+Up** and **Alt+Down** to move between sections, **Ctrl+Space** to toggle one and **Ctrl+Page Up** or **Ctrl+Page Down** to change pages.
2. **Diff** shows how the checked sections will change the file. **Recorded** shows the file at the end of the request. **Result** shows the proposed tab. **This change** previews one section, including an excluded one. Use **Ctrl+1** through **Ctrl+4** or open **Side by side** to compare.
3. Choose **Attach selected** to add the proposed restore diffs to your draft without editing anything. To restore instead, press **Ctrl+Enter**. Studio checks all selected files and refuses the batch if any file changed again or has unsaved edits.
4. Inspect the unsaved tabs. Use **Ctrl+Z** in one tab or the group **Undo** button for several files. Save with **Ctrl+S** or **Ctrl+Shift+S**.

Added and removed files remain available for inspection. Restore only edits existing files. A modified file has up to 128 sections. Very long files can appear as one section.

### Set up providers

| Provider | Local setup and behavior |
| --- | --- |
| Codex | Install and sign in to the `codex` CLI. Studio uses [non-interactive execution](https://developers.openai.com/codex/noninteractive/) with JSON events, ephemeral sessions and explicit image arguments. |
| Claude | Install and sign in to the `claude` CLI. Studio uses [streamed CLI output](https://code.claude.com/docs/en/cli-reference), requests Read in Ask and Edit modes and enables file search and writes in Agent mode. Claude reads the selected screenshot paths. |
| Ollama | Run a local server on `127.0.0.1:11434`. Enter a model name or click the list button beside the field to [query the server’s models](https://docs.ollama.com/api/tags). Choose a locally installed model for offline use and an image-capable model for screenshots. Studio uses [streaming chat](https://docs.ollama.com/api/chat). |
| Custom | Set `RUSTV_IDE_AGENT` to a trusted executable before starting Studio. It receives the prompt on standard input, any screenshot paths as separate arguments and the selected model and mode in `RUSTV_IDE_MODEL` and `RUSTV_IDE_MODE`. It runs in the project root. Write the answer to standard output and diagnostics to standard error. |

Credentials stay with the installed provider. A CLI or custom executable may read other project files or send data to its service. Attachment choices control the prompt and images Studio supplies. They cannot restrict the access of a local program. If the CLI reports an unknown option, check its installed version. Use **Output** for additional diagnostics.

## Keyboard shortcuts

| Task | Shortcut |
| --- | --- |
| Search commands | Ctrl+Shift+P |
| Next or previous visible pane | Ctrl+F6, Ctrl+Shift+F6 |
| Focus the work area or restore panels | F11 |
| Project home | Alt+Home |
| Open project, find file, create file | Ctrl+O, Ctrl+P, Ctrl+N |
| Save a copy | Ctrl+Alt+S |
| Save current tab, save all, reload, close tab | Ctrl+S, Ctrl+Shift+S, Ctrl+R, Ctrl+W |
| Find, replace, project search, go to line or range | Ctrl+F, Ctrl+H, Ctrl+Shift+F, Ctrl+G |
| Replace in project, next and previous result | Ctrl+Shift+H, F4, Shift+F4 |
| Next and previous compiler problem | F7, Shift+F7 |
| Compare text in a review, next change, previous change | Ctrl+backslash, F7, Shift+F7 |
| Complete, signature help, hover | Ctrl+Space, Ctrl+Shift+Space, Ctrl+K |
| Browse inferred types, open RustV MCP | Ctrl+Alt+I, Ctrl+M |
| Lint project, preview a quick fix | Ctrl+F7, Ctrl+. |
| Definition, peek, references, outline, format | F12, Alt+F12, Shift+F12, Ctrl+Shift+O, Ctrl+Shift+I |
| Comment, duplicate, move selected lines | Ctrl+/, Ctrl+Shift+D, Alt+Up or Alt+Down |
| Filter Explorer, reveal current file | Ctrl+E, Ctrl+Shift+E |
| Search open tabs, reopen closed tab | Ctrl+Alt+O, Ctrl+Alt+W |
| Move a tab left or right | Ctrl+Shift+Page Up or Page Down |
| Switch tabs, previous tab | Ctrl+Tab, Ctrl+Shift+Tab |
| Check, test, build | Ctrl+Shift+B, Ctrl+Shift+T, Ctrl+B |
| Run, stop project tasks, capture visible preview | F5, Shift+F5, F8 |
| Next or previous saved screenshot in this run | F9, Shift+F9 |
| Pin, draw a box, draw an arrow | Alt+1, Alt+2, Alt+3 |
| Hide or show marks, undo a mark | Alt+0, Alt+Backspace |
| Code, Preview, split, Assistant, Design | Ctrl+1, Ctrl+2, Ctrl+Alt+2, Ctrl+3, Ctrl+4 |
| In Design, edit properties, duplicate, apply | F2, Ctrl+D, Ctrl+Enter |
| Try form, check values, open date picker | F6, Ctrl+Enter, Alt+Down |
| Toggle review panel, explorer, output | Ctrl+J, Ctrl+backslash, Ctrl+Shift+U |
| Toggle terminal, new terminal | Ctrl+grave, Ctrl+Shift+grave |
| Expand or restore the bottom panel | Ctrl+Shift+J |
| Split terminal or focus other pane | Ctrl+Shift+backslash |
| Attach selection, add context, prepare edit | Ctrl+L, Ctrl+Shift+A, Ctrl+I |
| New chat, manage chats and agents, compare two chats | Ctrl+Alt+N, Ctrl+Alt+H, Ctrl+Alt+B |
| Previous or next chat in tab order | Ctrl+Alt+Page Up / Page Down |
| Open next unread chat | Ctrl+Alt+U |
| Prompt library, expand message, insert a prompt | Ctrl+Alt+K, Ctrl+Alt+M, / |
| Inspect last sent request, toggle timeline | Ctrl+Alt+P, Ctrl+Shift+Y |
| Review code from chat | Ctrl+Alt+C |
| Restore modified files in a disk review, inspect one section | Alt+R, Ctrl+4 |
| Save note or send assistant request | Ctrl+Enter |
| Review or cancel an Ask follow-up | Ctrl+Alt+Enter |
| Studio settings, shortcuts | Ctrl+comma, F1 |
