# Filesystem operations

Paths, file stamps, file streams and operating system integration connect
[the RustV fs sources](../../../core/fs/README.md) to the native SDK.

- [`fs_paths.rs`](fs_paths.rs)
- [`file_stamp.rs`](file_stamp.rs)
- [`file_stream.rs`](file_stream.rs)

See [the fs API](../../../docs/api/fs.md) for caller-visible
behavior and [the adapter index](../README.md) for shared build inputs.

[Linux calls](inotify.rs) connect the [inotify reader](watch_linux.rs)
to the system. See [the event policy](../../../core/fs/inotify.rv)
and [live tests](../../../tests/programs/storage/watch_linux.rs).

On the BSDs, [the snapshot policy](../../../core/fs/watch_snapshot.rv)
controls registrations and rescans. [The watcher](watch_bsd.rs) owns
files and [the kqueue adapter](kqueue.rs) submits their descriptors.
