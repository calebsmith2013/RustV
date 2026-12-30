# Studio checks

Run `make check-ide` on Linux for the RustV [Studio](../../../tools/ide/README.md)
logic and native adapter checks. These cover [form edits, outline searches and dropdown ordering](form_layout.rv), [project files, Studio symbols, starter contents, folder limits, web assets, split server output, loopback URLs and saved routes](project.rv), [launch excerpts, retry modes and diagnostic locations](launch.rv), [project home, folder scopes, tab order, reopen history and review gallery selection](navigation.rv), search, file filters,
[bounded Unicode matches, search history and replacement previews](replacements.rv), [partial restores](restore.rv), line
commands, [comparison alignment](alignment.rv), merge choices, [diagnostic links, order and identity](problems.rv), [file addresses, relative line jumps and language-server coordinates](locator.rv),
[completion and parameter hints](protocol.rv), [saved-source warnings and fixes](lint.rv), [MCP scope, pagination and redaction](mcp.rv), simultaneous review
writes, [settings links, migration, merging, per-chat resets and viewport dimensions](settings.rv), [numbered marks](reviews.rv), older evidence links, attachment offsets, [chat quotes, shared file versions and concurrent writer approvals](context.rv),
[request comparison](request_changes.rv), [parallel provider operations, quiet periods and bounded plans](activity.rv), [terminal reordering, split restarts, background exits, reviewed pastes and selected context](shells.rv), [personal prompt storage](prompts.rv), [queued Ask context](outbox.rv), code block parsing and placement. Adapter tests include picker ranking, calendar navigation, copying across gaps, zoom coordinates and
pixel changes.
The Ollama fixture binds an ephemeral loopback port.

Run `G_DEBUG=fatal-criticals make check-ide-desktop` for the [desktop workflow](desktop/README.md), including the live reference picker.
It requires the [desktop libraries](../../../docs/studio.md#install-the-linux-desktop-libraries),
Xvfb, xauth and the combined developer kit. No provider account or downloaded
model is needed. The production executable never runs the fixture.
