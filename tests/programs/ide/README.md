# Studio checks

Run `make check-ide` on Linux for the RustV [Studio](../../../tools/ide/README.md)
logic and native adapter checks. These cover [form layout edits and local page validation](form_layout.rv), navigation, search, file filters,
[replacement previews](replacements.rv), [partial restores](restore.rv), line
commands, [comparison alignment](alignment.rv), merge choices, language-server coordinates, simultaneous review
writes, [numbered marks](reviews.rv), older evidence links, attachment offsets, file version approvals,
[request comparison](request_changes.rv), parallel provider operations,
plan updates, [personal prompt storage](prompts.rv), [queued Ask context](outbox.rv), code block parsing and placement. Adapter tests include picker ranking, calendar navigation, copying across gaps, zoom coordinates and
pixel changes.
The Ollama fixture binds an ephemeral loopback port.

Run `G_DEBUG=fatal-criticals make check-ide-desktop` for the [desktop workflow](desktop/README.md), including the live reference picker.
It requires the [desktop libraries](../../../docs/studio.md#install-the-linux-desktop-libraries),
Xvfb, xauth and the combined developer kit. No provider account or downloaded
model is needed. The production executable never runs the fixture.
