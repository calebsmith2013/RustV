# RustV Studio

Studio is a RustV program. Run `make ide` on Linux and open
`build/lantern-developer/rustv ide`. The [Studio guide](../../docs/studio.md)
covers desktop libraries, review storage, assistant permissions and controls.

- [main.rv](main.rv) owns the event loop. [views.rv](views.rv), [layout.rv](layout.rv) and [start.rv](start.rv) build the responsive workspace. [shortcuts.rv](shortcuts.rv) registers the bindings shown in F1.
- [project.rv](project.rv) handles project discovery and checked writes. [editor.rv](editor.rv), [navigation.rv](navigation.rv) and [search_panel.rv](search_panel.rv) manage tabs, file navigation and background search. [external.rv](external.rv) detects outside changes. [merge_review.rv](merge_review.rv) previews and rechecks conflict choices before updating a tab.
- [dual_source.rv](dual_source.rv) selects the two review snapshots. [alignment.rv](alignment.rv) matches lines and words on a worker. [dual_view.rv](dual_view.rv) keeps the parent review open as you compare them.
- [replacements.rv](replacements.rv) prepares literal project edits. [replace_review.rv](replace_review.rv) previews checked matches. [project_undo.rv](project_undo.rv) guards grouped undo and redo for these changes and compiler edits.
- [server.rv](server.rv), [protocol.rv](protocol.rv) and [designer.rv](designer.rv) manage the compiler service. [completions.rv](completions.rv) filters suggestions as you type. [refactor.rv](refactor.rv) previews compiler edits using [workspace_edits.rv](workspace_edits.rv).
- [canvas.rv](canvas.rv) shares the `layout.form` tab with [canvas_views.rv](canvas_views.rv) and [canvas_properties.rv](canvas_properties.rv). [form_layout.rv](form_layout.rv) uses `std forms` for structural edits and validates the same format as the generated project designer.
- [form_trial.rv](form_trial.rv) holds local test data. [trial_run.rv](trial_run.rv) records the tested layout and connects the active field to Review, Design and Assistant. [trial_view.rv](trial_view.rv) and [calendar.rv](calendar.rv) build the controls.
- [runner.rv](runner.rv) builds and runs programs. [browser.rv](browser.rv) sizes a WebKit viewport. [notebook.rv](notebook.rv) freezes frames. [annotations.rv](annotations.rv) edits a draft’s overlays and links numbered lines. [callouts.rv](callouts.rv) validates coordinates and stores undo state. [retest.rv](retest.rv) compares them. [reviews.rv](reviews.rv) stores linked notes. [gallery.rv](gallery.rv) and [archive.rv](archive.rv) load thumbnails and search past runs.
- [chat.rv](chat.rv) and [threads.rv](threads.rv) control conversations. [approval.rv](approval.rv) handles the preview and the last sent request. [request_changes.rv](request_changes.rv) compares their sections and [request_compare.rv](request_compare.rv) displays the result. [assistant.rv](assistant.rv) passes the approved input to the provider.
- [followup.rv](followup.rv) handles the one-shot Ask queue. [outbox.rv](outbox.rv) binds its exact draft and optional answer to the active job.
- [prompts.rv](prompts.rv) keeps personal prompts separate from chats, approvals and project state. [prompt_panel.rv](prompt_panel.rv) previews and edits the library. Slash suggestions insert plain text as one undo action.
- [mentions.rv](mentions.rv) and [context_picker.rv](context_picker.rv) share suggestions from [references.rv](references.rv). [context.rv](context.rv) resolves notes, approval scope and chat history.
- [models.rv](models.rv) keeps provider settings and queries Ollama on request. [activity.rv](activity.rv) and [progress.rv](progress.rv) handle public events. [worklog.rv](worklog.rv) pairs concurrent tools for [timeline_panel.rv](timeline_panel.rv). [replies.rv](replies.rv) formats answers. [block_panel.rv](block_panel.rv) previews placement of complete reply blocks with [blocks.rv](blocks.rv). [links.rv](links.rv) resolves only paths in the project.
- [proposals.rv](proposals.rv) and [edit_review.rv](edit_review.rv) validate and preview proposed edits. [changes.rv](changes.rv) and [file_review.rv](file_review.rv) track and display disk changes. [restore.rv](restore.rv) prepares the selected sections for the same preview and undo path as project replacements.
- [platform.rv](platform.rv) declares the adapter interface. The [Linux implementation](linux/README.md) is written in native RustV.

Run [the Studio tests](../../tests/programs/ide/README.md) before changing the kit. [The build rules](../../mk/ide.mk) embed source assets and link against the same SDK as the compiler beside Studio.
