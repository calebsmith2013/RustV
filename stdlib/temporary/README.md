# Temporary handles

[Entry](lib.rv) owns an open handle and its original name. Use
`Entry::scratch` for a directory and `Entry::file` for a file.
`close` reports cleanup failures. `keep` transfers ownership of the name
to the caller. Dropping a live guard asks the [RustV file policy](../../core/fs/file_identity.rv)
to check the [entry identity](identity.rv) before removing anything.

[Anonymous files](anonymous.rv) provide seekable scratch storage.
[Named files](named.rv) can publish with replacement or require a new
destination. A collision does not trigger the hard-link fallback.
[Unix calls](unix.rv) keep native names when renaming files.
The [staging rules](../../core/fs/temporary_unix.rv) choose platform operations.

Run `make temporary-sources` to build the host and both test targets.
The [package tests](../../tests/programs/temporary/handles.rv) exercise cleanup, collisions and competing
publishers. The [integration test](../../tests/programs/temporary/README.md) checks calls to the
[system input provider](../modules/random/entropy.rv) from another package.

See the [filesystem API](../../docs/api/fs.md) for RustV callers.
