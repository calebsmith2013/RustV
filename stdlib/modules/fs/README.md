# Filesystem operations

Paths, file stamps, file streams and operating system integration connect
[the RustV fs sources](../../../core/fs/README.md) to the native SDK.

- [`fs_paths.rv`](fs_paths.rv)
- [`file_stamp.rv`](file_stamp.rv)
- [`file_stream.rv`](file_stream.rv)

See [the fs API](../../../docs/api/fs.md) for caller-visible
behavior and [the adapter index](../README.md) for shared build inputs.

[Linux calls](inotify.rv) connect the [inotify reader](watch_linux.rv)
to the system. See [the event policy](../../../core/fs/inotify.rv)
and [live tests](../../../tests/programs/storage/watch_linux.rs).

On the BSDs, [the snapshot policy](../../../core/fs/watch_snapshot.rv)
controls registrations and rescans. [The watcher](watch_bsd.rv) owns
files and [the kqueue adapter](kqueue.rv) submits their descriptors.
