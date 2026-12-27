# File and local transport tests

These native RustV tests compile inside the SDK with its private types.
Run the module tests after building the generated bindings. The
[verification guide](../../../../PROJECT-CONTEXT/verification.md)
describes the SDK environment.

| Test | What it checks |
| --- | --- |
| [Input blocks](input_blocks.rv) | Byte boundaries, short reads and end of input |
| [Local input](local_input.rv) | Framing, read limits and timeouts on local sockets |
| [Socket output](net_output_tests.rv) | Partial writes, invalid counts, flush and shutdown errors |
| [Socket readiness](socket_ready.rv) | Notification, cancellation and reuse of readiness registrations |
| [WebSockets](net_websocket_tests.rv) | Buffered upgrades, fragments, control replies and interrupted writes |
| [Windows local pipes](local_pipe.rv) | Interrupted accepts and reads, partial writes and disconnects |

The [command adapters](../../../../stdlib/modules/command/README.md) share
these transports across the standalone and hosted libraries.
