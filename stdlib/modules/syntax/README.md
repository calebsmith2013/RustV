# Syntax tree adapter

[adapter.rv](adapter.rv) keeps the source view alive until the scanner
finishes. It supplies the byte offsets, line numbers, depth and grammar
names used by [the tree API](../../../core/syntax/README.md). The caller
can read the same nodes with either the standalone or the full SDK.

Run `make check-standalone-sdk` for the [source indexer](../../../tests/programs/runtime/command_data.rv).
In a full build, run `python3 tools/contracts.py stdlib.syntax stdlib.syntax_inputs --stage 2`.
