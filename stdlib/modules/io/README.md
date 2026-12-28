# Input and output

Handle ownership, local I/O and read and write operations connect
[the RustV io sources](../../../core/io/README.md) to the native SDK.

[`io.save_file`](../../../docs/api/io.md#save-a-file) uses the same
staging and commit operations as a streamed write. The browser runtime
offers the bytes to the user instead of opening a local file.

- [Bounded reads and early stops](read_prefix.rv)
- [First lines and bounded UTF-8 samples](sample_text.rv) for host and pressure reports
- [`io_handle.rv`](io_handle.rv)
- [`io_local.rv`](io_local.rv)
- [`io_read.rv`](io_read.rv)
- [`io_write.rv`](io_write.rv)

[Input blocks](input_blocks.rv) and [output blocks](output_blocks.rv)
lend slices to the RustV stream loops and preserve the original system
error across callbacks. The [Zstandard adapter](../../zstd/README.md)
uses the same code for files and in-memory buffers.

See [the io API](../../../docs/api/io.md) for caller-visible
behavior and [the adapter index](../README.md) for shared build inputs.

[Unix terminal calls](../../../native/terminal/unix.rv) use the window and echo policy
in [io_read.rv](../../../core/io/io_read.rv). Keep the original mode
record intact until the private prompt returns or unwinds.
