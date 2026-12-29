# Studio checks

Run `make check-ide` on Linux for the RustV [Studio](../../../tools/ide/README.md)
logic and native adapter checks. These cover navigation, search, line
commands, merge choices, language-server coordinates, simultaneous review
writes, image integrity, attachment offsets, approval scope and provider
events. Adapter tests include picker ranking and zoom coordinates.
The Ollama fixture binds an ephemeral loopback port.

Run `make check-ide-desktop` for the [desktop workflow](desktop/README.md).
It requires the [desktop libraries](../../../docs/studio.md#install-the-linux-desktop-libraries),
Xvfb, xauth and the combined developer kit. No provider account or downloaded
model is needed. The production executable never runs the fixture.
