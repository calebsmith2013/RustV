# Terminal bindings

[terminal.rv](terminal.rv) looks up the size of a selected standard stream
on Unix and Windows. Other targets can report unknown dimensions.
It also connects scoped interactive input to the [I/O adapters](../io/).
The [core terminal module](../../../core/terminal/) selects streams
and formats colors.

The [terminal API](../../../docs/api/terminal.md) documents the behavior
available to applications. Run `python3 tools/contracts.py stdlib.terminal`
for the public contracts.
