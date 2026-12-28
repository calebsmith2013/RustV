# Storage programs

File operations, change stamps, stream behavior and migration inputs.

- [`developer_git.rv`](developer_git.rv) compares the commit, index and worktree with a relocated developer kit.
- [`file_ops.rv`](file_ops.rv)
- [`file_stamp.rv`](file_stamp.rv)
- [`file_streams.rv`](file_streams.rv)
- [`schema_migration.rv`](schema_migration.rv)
- [`standalone_files.rv`](standalone_files.rv) exercises local sockets, typed records, compression and saves in an isolated standalone kit.

[Native paths](native_paths.rv) check platform spelling and scoped reads.
[Watch events](watch_events.rv) share the [Linux live tests](watch_linux.rv).
[Cancellation](io_cancel.rv) checks file and listener lifetimes when a
host drops a pending operation.

[Program index](../README.md) · [Test drivers](../../README.md)
