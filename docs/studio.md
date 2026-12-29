# RustV Studio

Open a RustV project, try the real app, and press **F8** when you see something you want to change. Studio captures the app before you begin typing. The note, screenshot and any marks stay together under the run that produced them.

Studio is part of the **0.1.0-dev** Linux developer kit and Linux release packaging. For the 0.0.9 downloads, follow the [command-line guide](toolchain.md).

![Sky Parade running in RustV Studio beside its review notes](assets/rustv-studio.png)

## Install the Linux desktop libraries

Use a Linux desktop with GTK 3, GtkSourceView 4, WebKitGTK 4.1, Cairo and XCB. Desktop apps, games and the optional project designer also use Xvfb and the XTEST extension. On Debian systems with these packages, install the runtime libraries and desktop test tools together.

```sh
sudo apt-get install libgtksourceview-4-0 libwebkit2gtk-4.1-0 libxcb1 libxcb-xtest0 xvfb xauth
```

With the [Linux developer kit](toolchain.md#install-a-linux-developer-kit) on PATH, open Studio with `rustv ide`. From a checkout, follow the [combined SDK prerequisites](toolchain.md#combine-lantern-and-the-linux-developer-sdk), then build and run Studio from the repository root.

```sh
make ide
build/lantern-developer/rustv ide
```

Keep `rustv-ide` next to the matching SDK. Set `RUSTV_IDE_COMPILER` to a compiler executable to test a specific build. For a portable SDK, [add Lantern](portable-sdk.md#add-lantern-to-a-release-kit) for desktop projects and games. The compiler and command-line utilities work without a graphical session.

## Try a game or form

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

## Design a form

Choose **New → Desktop form** or **New → Web form**. Press **Ctrl+4** or click **Design** to open the project's `layout.form` tab as a visual canvas. Studio reads the current buffer, including unsaved edits, without starting the compiler. The canvas shows the form's structure and defaults. Use **F6** for local validation or **F5** to save and run the actual app with its callback.

![Editing the visible captions, stored values and default of a dropdown in Design](assets/rustv-studio-design.png)

1. Drag a control onto the top or bottom half of a field to insert it before or after that field. Clicking a toolbox item inserts it after the selection. On a small screen, use **Add** and switch between **Layout** and **Properties**.
2. Select a control. **F2** focuses its label. Watch the preview change as you type. For a dropdown, use **+** to add a stored value and caption. Click the star to set or clear the default. Repeated captions are allowed. Each stored value must be unique.
3. **Ctrl+Enter** applies the properties as one tab edit. **Esc** discards pending properties. Selecting another field or saving also applies valid changes. If a property fails validation, fix it or choose **Reset**. **Ctrl+S** writes the tab to disk. Design and Code share **Ctrl+Z** and **Ctrl+Shift+Z**.
4. Drag a field to reorder it or use **Alt+Up** and **Alt+Down**. **Ctrl+D** duplicates the selection with a fresh key. Choose **Start page** to split before the selection or **Join pages** to remove that boundary. Reordering keeps the number of fields on each page.
5. Select **Rules** to connect fields. A date rule can require the first day to precede the last day. The second field shows the error message. Renaming a key updates the layout's rules. **Events** opens `on_submit` in `events.rv` so you can update your application code separately.

Use **Ctrl+F** on the canvas to jump to a field, page or rule. **Ctrl+1** selects the corresponding source rows. **Ctrl+4** follows the source selection back. **Ctrl+L** attaches those rows to Assistant. **Ctrl+I** targets the form tab for a proposed edit. Studio checks that selected replacements produce a readable form before applying them. If the tab changes while you're editing properties, **Reset** reloads the new layout.

The [project designer](toolchain.md#build-a-form-visually) remains available through **Ctrl+Shift+P → Run project designer**. It runs your project's `designer/` program. Save any edits inside that window before stopping it. Studio reloads clean tabs when it stops.

### Test the layout as you design

Press **F6** or choose **Try form**. Studio applies valid properties to the tab and starts a numbered **Form test** in Preview. It reads the current layout without saving, compiling or calling `on_submit`. The controls use Studio's styling. Run the project with **F5** to check its own rendering, event handlers and side effects.

![A local form test with an invalid pair of dates and an inline error](assets/rustv-studio-trial.png)

1. Enter a name and select a workshop. In a date field, press **Alt+Down**. Move by day with Left and Right, by week with Up and Down, or by month with Page Up and Page Down. **Enter** accepts the day. **Esc** keeps the previous text.
2. Set the last day equal to the first. Press **Ctrl+Enter** inside the form. The invalid field gets focus and the rule displays its message. For long dropdowns and repeated captions, the picker searches both captions and stored values. In a longer form, **Continue** checks the current page. **Back** keeps the answers. The final check visits all pages and rules.
3. Press **F8** to capture a note for this run. The screenshot includes visible answers and errors. For a text reference, **Ctrl+L** adds only the active field's definition, including any dropdown choices and defaults. **Ctrl+I** opens Design at that field and prepares a proposed edit.
4. Switch to **Design** with **Ctrl+4** and edit the label. **Ctrl+2** returns to the same test with its answers intact. **Reset** restores this run's defaults. **F6** starts a new run from the edited layout. Save any screenshots you want to keep before restarting.

## Find and edit code

Press **Ctrl+P** to find a file by name or path. Use **Ctrl+T** for a RustV symbol across the project or **Ctrl+Shift+O** for this file’s outline. **Alt+Left** and **Alt+Right** return to places you visited. The Explorer groups files by folder. Right-click a file or tab for its actions. A dot marks an unsaved tab. **Ctrl+Alt+O** searches just your open tabs and shows which ones have unsaved work. For a large group, use the arrows at the ends of the tab strip or cycle through all tabs with **Ctrl+Tab**.

- **Ctrl+Shift+F** searches project text, including unsaved tabs. Choose a match to jump to it. **F4** visits the next result and **Shift+F4** goes back. Search stops at 200 hits or 128 MiB of input. Use a longer query or turn on case or whole-word matching to narrow the results.
- **Ctrl+F** searches the active editor, chat, activity list, console, output or review preview. **Enter** or **F3** finds the next match, **Shift+F3** the previous one. In the editor, use **Ctrl+H** to replace one or all matches. One **Ctrl+Z** undoes a replacement across the tab.
- In RustV, type a dot after a module name for members or press **Ctrl+Space** to request completions. Use **Tab** to accept. An item marked **+ import** adds the import and the completion together. **Esc** closes the list.
- Use **F2** on a RustV name to preview a rename. **Ctrl+.** requests compiler fixes for a diagnostic. Review the affected files in **Edits**, then apply the changes to tabs. A stale file or editor blocks the batch. **Ctrl+Z** undoes the edits in one tab. **Ctrl+Shift+S** saves all tabs.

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

Press **Ctrl+comma** for View settings. Studio keeps text size, word wrap, the member suggestion preference and up to six recent project paths in `studio.json` under `$XDG_STATE_HOME/rustv` or `~/.local/state/rustv`. Turn off **Remember recent projects** to clear the list and stop recording paths. Removing a project from Recent leaves its files in place.

## Use Preview

**Run**, **Check**, **Test** and **Build** save edited tabs first. A conflicting disk change stops the save. **Check**, **Test** and **Build** show compiler output below the editor.

Press **Ctrl+Alt+2** to use the editor and preview together. Drag the divider to adjust the split. Studio stacks the panes in a narrow space. **Ctrl+2** gives the preview the full center area. Use **Ctrl+Alt+R** to edit arguments for the next run. Quote a value such as `"two words"` to pass it as one argument. Studio passes the strings directly without a shell. It clears the arguments when you change projects and omits them from the run record.

| Target | What to expect |
| --- | --- |
| Auto | Studio looks for Lantern, SDL and HTTP server code. Override the target for wrappers or unusual entry points. |
| Desktop | The app runs on a private X display. Studio shows the mapped window and forwards keyboard and pointer input. |
| Web | Print the loopback URL on a line by itself, such as `http://127.0.0.1:8080/`. Studio loads it in a fresh WebKitGTK view. Use Back, Forward or Reload. **Ctrl+Shift+M** selects a phone, tablet or custom viewport width between 240 and 4096 pixels. The viewport fits the available space. |
| Console | Read output and send input lines or EOF. You can capture the visible console after the process exits. |

The Web view restricts top-level navigation to the app’s origin. Web pages can still fetch external resources. Project programs run with your operating-system permissions. Use trusted projects. Studio does not provide an execution sandbox for your app.

## Review a run

In **Review**, pick a run and filter by **All**, **Open** or **Resolved**. Click a thumbnail to inspect a screenshot. Scroll to zoom toward the pin, drag to pan and press **Ctrl+0** to fit. The source link on a note opens the recorded editor line. Studio warns when the source may have changed. Your app can keep running while you inspect another run.

Press **F8** in Preview to freeze the visible app before typing. For web apps the PNG contains the visible web viewport, excluding the gutters and browser controls.

### Point out several issues on one screen

![A numbered box around two dates and an arrow pointing to a checkbox on a captured form](assets/rustv-studio-marks.png)

1. Click once with **Pin** (**Alt+1**) to place or move a single point. For several issues, choose **Box** (**Alt+2**) and drag across an area, or **Arrow** (**Alt+3**) and drag toward a target. Each screenshot can hold up to eight numbered marks and one pin.
2. Click a number beside **Describe** to start a line in the note or return to that line. The same number under the screenshot zooms to the mark. Scroll to zoom, use **Shift+drag** to pan while drawing and **Ctrl+0** to fit.
3. Use **Alt+Backspace** and **Alt+Shift+Backspace** to undo and redo marks. **Ctrl+Z** and **Ctrl+Shift+Z** edit the text independently. Hiding marks with **Alt+0** keeps them in the note.
4. **Ctrl+Enter** saves. **Save and attach to Assistant** also prepares the note for your next message. Preview the request to see each mark’s number and coordinates. These details stay in the text even with **Images** off. With **Images** on, the assistant receives the original PNG alongside the text.

**Copy** copies Markdown with relative screenshot links. **Ask Assistant** prepares a request for that run’s open notes. Use **+** on a card for just that note. **All runs** (**Ctrl+Shift+R**) searches earlier notes by text, file, date or run number. Try `#3` or a phrase from the note. Select open notes across runs to attach them together. You can inspect the outgoing request before sending.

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

The run records its command, target and a bounded snapshot of source hashes. The note includes the capture time, elapsed time, screenshot dimensions, editor location, resolution state and optional marks in pixels from the top left. Studio verifies the PNG digest when reopening or attaching the image. If capture fails, Studio leaves the note unsaved. Studio draws pins, boxes and arrows over the image when you view it. The saved PNG keeps its original pixels.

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

### Write and reuse prompts

The message field grows as you type. **Ctrl+Alt+M** expands it further. Press **Esc** in the message to restore its size. While a reply is running you can still see progress and choose **Stop**.

1. Type `/` at the start of a line. Try `/review` for notes, `/retest` for a pair of screenshots or `/test` for RustV tests. Choose a suggestion with **Up** or **Down**. **Enter** or **Tab** inserts editable text. **Esc** keeps the literal shortcut.
2. Attach the files or screenshots you want with `@`. The prompt itself adds no references, changes no permissions and sends nothing. Use **Ctrl+Z** to undo insertion.
3. Open **Prompt library** with **Ctrl+Alt+K**. Search, preview and insert at the caret. Selected message text is replaced. Use **New prompt**, **Duplicate**, or **From draft** to make a personal prompt. Select part of the draft first to save just that text.
4. Enter a shortcut like `signup`, a title and your instructions. **Ctrl+S** saves them. Use **F2** to edit a personal prompt, or **Delete** to remove it. Reopen the library to refresh changes from another window.

Studio keeps up to 64 personal prompts across your projects in `studio-prompts.json` alongside [view settings](#adjust-your-workspace). It stores the text you explicitly save, including any pasted content. Avoid saving secrets. Each prompt can contain 8 KiB of text.

### Use code from a reply

Click **Open code** above a fenced code block or press **Ctrl+Alt+C** to browse recent blocks in this chat. **Copy code** copies the original. **Attach** adds it to the draft. You can also select part of a reply, then open **Context → Chat** to attach that selection or choose from the last six blocks.

To try code, place the caret in a visible editor or select the text to replace. Open the block and choose **Review**. Check the destination line and **Diff** or **Result**. **Match spacing** can carry over indentation and prevent a duplicate line break. Turn it off to insert the original block.

Use **Insert into tab** or **Replace selection** to make one undoable edit. A change to the target file or its buffer invalidates the preview. You can still copy or attach the code. Inserting a reply never saves or executes the file.

### Attach references

Type `@` at the start of a word in the message. Keep typing to narrow the list, then use the arrow keys and **Enter** to attach a result. **Esc** keeps the literal text. Use **Ctrl+Space** to check several results before pressing Enter.

Choose **+ Context** or press **Ctrl+Shift+A** to see a preview as you browse. Search names, paths or descriptions and use **Up** and **Down** to preview a file, diff, symbol or screenshot. Click a row or press **Ctrl+Space** to check it. The checks survive switching groups and searching again. **Selected** shows all explicit references, including those already in your draft. Uncheck one to remove it. **Reset** restores the original checks. **Cancel** leaves the draft as it was.

![Choosing a RustV file and a verified screenshot in the context picker](assets/rustv-studio-context.png)

For three or more references, **Manage** opens the selected group. You can also remove an attachment with its **×**. The edit target, **Open notes** and **History** have separate controls.

- **Ctrl+L** attaches the selection or current file. **Ctrl+I** pins the current file as an edit target and includes your selection. You can now browse other files without changing the destination.
- Drag a file, tab, search result, diagnostic or open note thumbnail to Assistant. Ctrl-click a file or tab to attach it without switching files. Click an attached name to inspect the contents or screenshot.
- **Project symbols** lets you search declarations across files and attach the matching source lines.
- **Declarations** lets you attach one or more signatures from the active RustV file’s outline. Select the source yourself to include a function body.
- **Unsaved changes** includes the diff from the tab’s last saved version. After an Agent request, choose **Diff** to attach a file’s recorded changes.
- **Problems** supplies compiler diagnostics. A compiler quick fix previews local edits. The assistant action on a diagnostic opens the source and prepares a request.
- **Output** and **Console** attach up to the last 6,000 characters of compiler logs or app output. Check these for sensitive values before sending.

File references use the latest open buffer, including unsaved changes. Selected lines, output and diagnostics are snapshots. Each file or selection can use up to 128 KiB. A request can use 16 references and 512 KiB of text. Turn off **Open notes** to omit the selected run’s open notes. Attaching individual notes turns it off automatically. Combine notes from several runs and leave **Images** selected to attach the matching PNGs, up to 12 images totaling 16 MiB. Resolved notes stay out of requests.

**History** adds up to three recent exchanges with the same provider and model within 32 KiB. Press **Ctrl+Alt+N** for a new chat or **Ctrl+Alt+H** to switch between up to six chats in this project. Studio keeps drafts, references, pending edits and messages in the window. Switching chats resets approvals. If the selected run changed, review which notes are included. Switching projects or closing the window clears these conversations. Providers may keep their own records.

### Review and follow a request

Use the preview icon beside Send to inspect the outgoing text. Select a row under **Included** to jump to that exact section, even if names or note numbers repeat. Click a verified thumbnail to inspect the original. Use **Marks** to show or hide annotations. **Esc** returns to the text. **Ctrl+F** searches it. The request is checked again before sending.

After the first send, choose **Since last send** or press **Ctrl+2** in the preview. Select a changed file, review, setting, message or chat history. Switch between **Diff**, **Last sent** and **Current** with **Ctrl+3**, **Ctrl+4** and **Ctrl+5**. **All request text** includes the surrounding instructions. **Show in request** selects the current attachment. **Ctrl+1** returns to the outgoing request. Studio keeps the comparison local.

With the message field focused, **Ctrl+Enter** starts a request or opens its approval. **Chat** shows the conversation and recent public steps. **Activity** lists events with elapsed time. Click the warning indicator for details. **Changes** shows source diffs. Depending on the provider, a reply may arrive in chunks or as a completed message. The panel shows bytes received before a public update, a quiet timer after 15 seconds and usage counts when available.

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
- **Auto review** in Codex Agent mode also delegates tool approval decisions to [Codex automatic review](https://developers.openai.com/codex/cli/reference/). It uses the workspace-write sandbox. Project trust and provider configuration still matter.

To limit approval to the reviewed versions, select **Ask again when files change** beside **Remember approval in this chat**. Studio compares the contents of the edit target and each attached live file, including unsaved changes. A different version brings back the preview and names the change. This check covers files you attach or target for editing. Agent mode can access other files in the workspace.

Click the approval status beside **Reset** to inspect what the next request would include. You can check the scope even before typing a new message. A placeholder marks the empty draft. Close the preview to keep writing.

### Review and restore Agent changes

An Agent request authorizes direct changes. Stopping it leaves completed writes on disk. Studio compares up to 256 existing source files within 8 MiB and looks for new files. Other programs may have changed those files during the request. Use version control for a complete history.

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
| Open project, find file, create file | Ctrl+O, Ctrl+P, Ctrl+N |
| Save current tab, save all, reload, close tab | Ctrl+S, Ctrl+Shift+S, Ctrl+R, Ctrl+W |
| Find, replace, project search, go to line | Ctrl+F, Ctrl+H, Ctrl+Shift+F, Ctrl+G |
| Replace in project, next and previous result | Ctrl+Shift+H, F4, Shift+F4 |
| Compare text in a review, next change, previous change | Ctrl+backslash, F7, Shift+F7 |
| Complete, signature help, hover | Ctrl+Space, Ctrl+Shift+Space, Ctrl+K |
| Definition, references, outline, format | F12, Shift+F12, Ctrl+Shift+O, Ctrl+Shift+I |
| Comment, duplicate, move selected lines | Ctrl+/, Ctrl+Shift+D, Alt+Up or Alt+Down |
| Search open tabs | Ctrl+Alt+O |
| Switch tabs, previous tab | Ctrl+Tab, Ctrl+Shift+Tab |
| Check, test, build | Ctrl+Shift+B, Ctrl+Shift+T, Ctrl+B |
| Run, stop app, capture visible preview | F5, Shift+F5, F8 |
| Pin, draw a box, draw an arrow | Alt+1, Alt+2, Alt+3 |
| Hide or show marks, undo a mark | Alt+0, Alt+Backspace |
| Code, Preview, split, Assistant, Design | Ctrl+1, Ctrl+2, Ctrl+Alt+2, Ctrl+3, Ctrl+4 |
| In Design, edit properties, duplicate, apply | F2, Ctrl+D, Ctrl+Enter |
| Try form, check values, open date picker | F6, Ctrl+Enter, Alt+Down |
| Toggle review panel, explorer, output | Ctrl+J, Ctrl+backslash, Ctrl+grave |
| Attach selection, add context, prepare edit | Ctrl+L, Ctrl+Shift+A, Ctrl+I |
| Prompt library, expand message, insert a prompt | Ctrl+Alt+K, Ctrl+Alt+M, / |
| Inspect last sent request, toggle timeline | Ctrl+Alt+P, Ctrl+Shift+Y |
| Review code from chat | Ctrl+Alt+C |
| Restore modified files in a disk review, inspect one section | Alt+R, Ctrl+4 |
| Save note or send assistant request | Ctrl+Enter |
| Review or cancel an Ask follow-up | Ctrl+Alt+Enter |
| Show shortcuts | F1 |
