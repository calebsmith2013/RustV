# Byte and text programs

Programs for byte searches, segment boundaries, editing and identifier behavior.

- [`byte_runs.rv`](byte_runs.rv)
- [`byte_search.rv`](byte_search.rv)
- [`editing.rv`](editing.rv)
- [`identifiers.rv`](identifiers.rv)

The native RustV [byte oracles](byte_oracles.rv) check slice searches, segment
boundaries and UTF-8 conversions. The [decimal reference](decimal_text.rv)
compares floating-point conversions and the [escape probe](escape_steps.rv)
compares the RustV scanner with the bootstrap decoder, including how much
input each consumes on error.

[Program index](../README.md) · [Test drivers](../../README.md)
