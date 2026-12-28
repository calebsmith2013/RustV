# Runtime and tool programs

Fixtures for command parsing, terminal streams, structured errors and the Test Lab index. The contract recipe supplies the dashboard sources for the index test.

- [Data producer](portable_data.rv) and [host consumer](portable_consumer.rv) exchange an observation and its database key using a kit with `--data-libs`.
- [Catalog lookup](catalog_index.rv), [JSON](driver_json.rv) and [compiler arguments](emit_options.rv) compare the seed with generated code in `make check-bootstrap-fixtures`.
- [Application starters](starters.rv) compare the embedded examples, project guides and collision handling from the seed and both compiler stages with `make check-app-starters`.
- [Executor checks](executor/) exercise blocking jobs, timer queues, child tasks and wake handling.
- [Module checks](modules/) cover the portable SDK, TCP, socket I/O and private adapter fixtures.
- [`socket_pair_tests.rv`](socket_pair_tests.rv) provides bounded byte streams for HTTP, WebSocket and socket unit tests.
- [`command_data.rv`](command_data.rv) indexes source files and prepares a parameterized query in the standalone SDK.
- [`command_assets.rv`](command_assets.rv) checks streamed and parallel file digests, missing converters and isolated desktop previews.
- [`command_media.rv`](command_media.rv) creates a QR image and packs a PNG and empty WAV into an archive.
- [`command_records.rv`](command_records.rv) checks local messages, a compressed typed snapshot, saved records and stream limits. Run both examples in the fixture created by `make check-standalone-sdk`.
- [`command_tools.rv`](command_tools.rv) parses arguments and a settings file, filters a name and writes a buffered stream to a compressed archive.
- [`cli_parser.rv`](cli_parser.rv)
- [Filesystem probes](probes.rv) exercise descriptor ownership after renames,
  Linux attribute buffers and volume queries. Run `make check-system`.
- [Unix filesystem counter layout](space_layout.c)
- [Windows private file layout](private_layout.c)
- [Windows file watcher layout](watch_layout.c)
- [`console_io.rv`](console_io.rv) and the [Windows layout check](console_layout.c)
- [Compiled worker boundaries and fresh launches](worker_limits.rv)
- [`detailed_errors.rv`](detailed_errors.rv)
- [`test_lab_index.rv`](test_lab_index.rv)

[Program index](../README.md) · [Test drivers](../../README.md)

[Unix process ABI](unix_process.c) checks user and group identifiers, host
name queries, and the descriptor layout used by the worker timeout.

[Linux inotify](inotify_layout.c) checks watch masks, descriptor flags,
lookup errors and field offsets against the target headers.

[BSD kqueue](kqueue_layout.c) checks the event buffer, flags, timeout
and count types used by the vnode watcher against native headers.

[Unix terminals](tty_layout.c) checks the echo flag, window request,
termios storage and call signatures against Linux and macOS headers.
