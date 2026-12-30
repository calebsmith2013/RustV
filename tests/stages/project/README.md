# Project command checks

Run `make check-project-tools` from the repository root. The tests exercise the same RustV sources that the driver embeds. `env_test.rv` covers keyboard events, masked display data and stale file rejection. `mcp_test.rv` checks session ordering, ranked API search, exact name batches, argument bounds, resource isolation and redaction.

On Linux and macOS, [console.rv](console.rv) drives the embedded editor over a pseudo-terminal. It checks the active and restored terminal modes, key handling, masked display, cancellation and explicit save using a temporary project.

The final check creates a temporary RustV project, writes a synthetic setting through the editor and sends `requests.jsonl` to the server. `replies.rv` verifies the response IDs, metadata, installed signatures and public fields, guide lookup and refusal of arbitrary file access. The test never reads a developer's project configuration.
