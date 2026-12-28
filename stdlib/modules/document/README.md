# Document conversion

Both native SDKs expose this adapter. A standalone command can pass the full Linux SDK root to use the installed converters. Use `document.profile` to check availability first.

[document.rv](document.rv) discovers installed document converters and
runs the selected engine in an isolated workspace. The
[core module](../../../core/document/) selects the conversion plan and
interprets its output and timeout. Applications can inspect the installed
profile and choose an explicit timeout with `document.extract_for`.

Conversion depends on the SDK engines present on the target machine.
See the [document API](../../../docs/api/document.md) and run
`python3 tools/contracts.py stdlib.document`.
