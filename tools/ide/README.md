# RustV Studio

Studio is a RustV program. Run `make ide` on Linux and open
`build/lantern-developer/rustv ide`. The [Studio guide](../../docs/studio.md)
covers desktop libraries, review storage, assistant permissions and controls.

- [main.rv](main.rv) owns the session and dispatches actions. [views.rv](views.rv) builds the native interface. [commands.rv](commands.rv) presents the command palette.
- [project.rv](project.rv) discovers sources and handles checked writes. [editor.rv](editor.rv) owns tabs, shortcuts and navigation.
- [server.rv](server.rv), [protocol.rv](protocol.rv) and [features.rv](features.rv) connect the matching language server.
- [runner.rv](runner.rv) builds and runs a program in Preview. [notebook.rv](notebook.rv) freezes frames and compares notes. [reviews.rv](reviews.rv) publishes numbered runs and note directories.
- [chat.rv](chat.rv) handles requests and approvals. [references.rv](references.rv) and [context.rv](context.rv) select context. [assistant.rv](assistant.rv) launches providers. [activity.rv](activity.rv) and [progress.rv](progress.rv) handle public messages and status. [proposals.rv](proposals.rv) validates edits.
- [replies.rv](replies.rv) turns plain-text messages into styled spans and copyable code blocks. [changes.rv](changes.rv) monitors source edits in Agent mode and displays the live diff.
- [models.rv](models.rv) remembers separate model names for each provider and runs Ollama discovery in a background task.
- [platform.rv](platform.rv) declares the adapter interface. The [Linux implementation](linux/README.md) is written in native RustV.

Run [the Studio tests](../../tests/programs/ide/README.md) before changing the kit. [The build rules](../../mk/ide.mk) embed source assets and link against the same SDK as the compiler beside Studio.
