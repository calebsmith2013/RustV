# Buffers for native I/O

The [RustV adapter](lib.rv) supplies the `bytes` interfaces used by
the [shared host](../shared_runtime/README.md) I/O extension traits and the optional web parser. The
[window rules](../../core/bytes/buffer_window.rv) decide when a queue
can reuse its consumed prefix and validate the bounds of a transfer.

- `Bytes` shares immutable storage with independent read positions.
- `BytesMut` owns a contiguous queue. Reading advances its cursor.
  Reserving space can reclaim the consumed prefix.
- `BufMut` exposes spare capacity through `UninitSlice`. A writer may
  advance only over bytes it has initialized.

Run `python3 tools/contracts.py stdlib.buffer_window stdlib.async_bytes --stage 2`
from the project root to check all supported integer and floating-point
widths, fragmented transfers, and buffer reuse.
