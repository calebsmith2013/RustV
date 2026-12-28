# Studio checks

Run `make check-ide` on Linux for the RustV [Studio](../../../tools/ide/README.md)
model and native adapter checks. These exercise project boundaries, file
conflicts, language-server positions, simultaneous review writes, image
integrity, context selection, provider events and edit validation.
The Ollama fixture binds an ephemeral loopback port.

Run `make check-ide-desktop` for the [desktop workflow](desktop/README.md).
It requires the [desktop libraries](../../../docs/studio.md#install-the-linux-desktop-libraries),
Xvfb, xauth and the combined developer kit. No provider account or downloaded
model is needed. The production executable never runs the fixture.
