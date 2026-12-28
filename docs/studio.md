# RustV Studio

Open a RustV project, try the real app, and press **F8** when you see something you want to change. Studio captures the app before you begin typing. The note, screenshot and optional pin stay together under the run that produced them.

Studio is part of the **0.1.0-dev** Linux developer kit and Linux release packaging. For the 0.0.9 downloads, follow the [command-line guide](toolchain.md).

![Sky Parade running in RustV Studio beside its review notes](assets/rustv-studio.png)

## Install the Linux desktop libraries

Use a Linux desktop with GTK 3, GtkSourceView 4, WebKitGTK 4.1, Cairo and XCB. Desktop forms, games and the visual designer also use Xvfb and the XTEST extension. On Debian systems with these packages, install the runtime libraries and desktop test tools together.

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

1. Choose **New → Game**. Give the new project a folder name such as `parade`. Studio generates a Lantern game and its tests.
2. Press **F5**. Choose **Preview** to return to the running app after editing. Click the sky to add a light. Press **F8** while the preview is visible.
3. Click the still image to mark a location. Type a specific observation such as “Make the newest light easier to spot against the clouds.” Press **Ctrl+Enter** to save the note with its screenshot.
4. Return to **Code**, change a color and press **F5** again. In **Review**, choose the previous run and press **Compare** on the note. The earlier image and pin appear beside the new live app. Capture another note or mark the old one **Resolved**. Use **Reopen** if the issue returns.

![An earlier screenshot and pin beside a later run of Sky Parade](assets/rustv-studio-compare.png)

For a visual layout, choose **New → Desktop form** or **New → Web form**, then **Design**. Place controls, edit properties, connect events and save inside the [form designer](toolchain.md#build-a-form-visually). Switch to **Run** to try the app. Saving the designer writes `layout.form`. Studio reloads clean tabs when the designer stops. Save any layout changes before stopping the designer, switching projects or closing Studio.

To reopen a folder, a single source file or a project with Assistant visible, use one of these commands.

```sh
rustv ide parade
rustv ide parade/main.rv
rustv ide --assistant parade
```

## Use Preview

**Run**, **Check**, **Test** and **Build** save edited tabs first. Studio refuses to overwrite a file that changed on disk. Copy any edits you want to keep before using **Ctrl+R** to reload. **Check**, **Test** and **Build** show the compiler output below the editor.

| Target | What to expect |
| --- | --- |
| Auto | Studio looks for Lantern, SDL and HTTP server code. Override the target for wrappers or unusual entry points. |
| Desktop | The app runs on a private X display. Studio shows the mapped window and forwards keyboard and pointer input. |
| Web | Print the loopback URL on a line by itself, such as `http://127.0.0.1:8080/`. Studio loads it in a fresh WebKitGTK view. Use **Reload** after changing assets. |
| Console | Read output and send input lines or EOF. You can capture the visible console after the process exits. |

The Web view restricts top-level navigation to the app’s origin. Web pages can still fetch external resources. Project programs run with your operating-system permissions. Use trusted projects. Studio does not provide an execution sandbox for your app.

## Review a run

Choose a run in **Review**. The list survives closing the project. **Copy review** copies Markdown with relative screenshot links. **Ask assistant** prepares a request for open notes. Click the arrow on a single open note to attach just that observation. The current app can keep running while you inspect an older screenshot.

Each project has a `.rustv/studio/` directory with a local Git exclusion and a run counter. An example of the first run is shown below.

```text
run-1/
  run.json
  review.md
  note-1/
    note.json
    screen.png
```

The run records its command, target and a bounded snapshot of source hashes. The note includes the capture time, elapsed time, screenshot dimensions, editor location, resolution state and optional pin measured from the top left. Studio verifies the PNG digest when reopening or attaching the image. If capture fails, Studio leaves the note unsaved. The pin and comparison pane are overlays. They do not alter the saved PNG.

Keep the directory private if it contains personal data. A Git exclusion does not remove previously tracked files. Check screenshots, output and source before sharing. Studio stores reviews locally. An assistant runs only after you send a request.

## Work with an assistant

Open **Assistant** with **Ctrl+3**. Pick the provider, enter a model if needed, and choose the level of access. Studio remembers separate model names for each provider until you close the window. Press **Ctrl+Shift+P** and type a few words to search available commands, including assistant actions.

Choose **Effort** under the mode controls to adjust how the model responds. **Default** keeps the provider settings. Codex and Claude can request low, medium, high or extra high effort. Available levels depend on the model. In Ollama, **Quick** requests a direct answer using `think=false`. Return to Default if the installed model or CLI rejects a setting. Each provider keeps its own choice in this window. Changing effort requires fresh approval.

![A selected line of RustV, assistant progress and the live diff for a speed change](assets/rustv-studio-assistant.png)

This example uses a local fixture that sends Codex-format events. Click **Live changes** during an Agent request to follow source edits in **Inspector**. Studio watches folders containing the initial source snapshot. A final scan also checks for new files. The expand button in the panel header gives long answers more room. The document icon beside Copy copies a complete code block. Choose a block if the reply contains several.

| Mode | What happens |
| --- | --- |
| Ask | Get an explanation, review or plan. Studio requests a read-only session from supported CLIs. |
| Edit | Share the current editor buffer. Review the suggested replacements, uncheck any you want to skip, and choose **Apply selected**. Undo them together with Ctrl+Z or save with Ctrl+S. |
| Agent | Let Codex or Claude edit files on disk. Save open tabs first. Codex can also run commands. Review the changed files after completion, cancellation or failure. |

Choose **Add context** or type `@` at the start of a word. Filter by file name, select a result with the arrow keys and press Enter. For several references, check the items you want with **Ctrl+Space** or the mouse. The checks persist across searches in the picker. Press Enter to attach the checked items. Remove a reference with its **×**.

- **Ctrl+L** attaches the selection or current file. **Ctrl+I** prepares an edit.
- **Declarations** lets you attach one or more signatures from the active RustV file’s outline. Select the source yourself to include a function body.
- **Unsaved changes** includes the diff from the tab’s last saved version. After an Agent request, choose **Diff** to attach a file’s recorded changes.
- **Problems** supplies compiler diagnostics. **Fix** on an individual problem opens its source and prepares an edit.
- **Output** and **Console** attach up to the last 6,000 characters of compiler logs or app output. Check these for sensitive values before sending.

File references use the latest open buffer, including unsaved changes. Selected lines, output and diagnostics are snapshots. Each file or selection can use up to 128 KiB. A request can use 16 references and 512 KiB of text. Turn off **All notes** to omit the selected run’s open notes. Attaching individual notes turns it off automatically. Combine notes from several runs and leave **Images** selected to attach the matching PNGs, up to 12 images totaling 16 MiB. Resolved notes stay out of requests.

**History** adds up to three recent exchanges with the same provider and model within 32 KiB. The conversation and approvals are in memory. The **+** beside the model clears them and the attached references. Switching projects also clears them. An installed provider may retain its own records.

Use the preview icon beside Send to check the outgoing text, its size and the number of notes and screenshots. **Ctrl+Enter** sends it. The assistant shows elapsed time, public messages, tool activity, errors and available token counts. If data arrives before a public update, the panel shows the byte count. A quiet timer appears after 15 seconds without activity. **Stop** cancels the running process. The circular arrow restores the previous request for editing. An answer may arrive in chunks or as a completed message according to the provider.

### Choose approvals

- **Preview first** asks you to confirm each request. This is the default.
- **Auto send** asks once for the current context scope. Later sends still require a click or Ctrl+Enter. Reusing a file by name can send updated contents. A change of provider, model, mode, target or attachments requires fresh approval.
- **Auto apply** in Edit mode also applies a valid response without another prompt. It requires a matching original buffer. Undo with **Ctrl+Z**. It does not save the file.
- **Auto review** in Codex Agent mode also delegates tool approval decisions to [Codex automatic review](https://developers.openai.com/codex/cli/reference/). It uses the workspace-write sandbox. Project trust and provider configuration still matter.

An Agent request authorizes direct changes. Stopping it does not reverse completed writes. Studio compares up to 256 existing source files within 8 MiB and looks for new files. Other processes can also change those files. **Review disk changes** shows the differences. **Restore to editor** brings a modified file’s earlier contents into a clean tab if the disk and editor still match the observed result. Review and save separately. Use version control for the complete project history.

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
| Find and replace, next match, go to line | Ctrl+F, F3, Ctrl+G |
| Complete, signature help, hover | Ctrl+Space, Ctrl+Shift+Space, Ctrl+K |
| Definition, references, outline, format | F12, Shift+F12, Ctrl+Shift+O, Ctrl+Shift+I |
| Check, test, build | Ctrl+Shift+B, Ctrl+Shift+T, Ctrl+B |
| Run, stop app, capture visible preview | F5, Shift+F5, F8 |
| Code, Preview, Assistant | Ctrl+1, Ctrl+2, Ctrl+3 |
| Toggle review panel, explorer, output | Ctrl+J, Ctrl+backslash, Ctrl+grave |
| Attach selection, add context, prepare edit | Ctrl+L, Ctrl+Shift+A, Ctrl+I |
| Save note or send assistant request | Ctrl+Enter |
| Show shortcuts | F1 |
