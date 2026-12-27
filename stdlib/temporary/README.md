# Temporary handles

[lib.rs](lib.rs) connects RustV file policy to native handles.
[Anonymous files](anonymous.rs) and [named entries](named.rs) have
different lifetimes. Exercise both with [tests.rs](tests.rs).
The [integration test](tests/README.md) checks the exported entropy provider
and the boundaries of its output slice. See [the filesystem API](../../docs/api/fs.md) for RustV callers.

[Unix calls](unix.rs) pass native names to the OS for exclusive rename
and fill random buffers on Linux and Android. The [RustV staging rules](../../core/fs/temporary_unix.rv)
select the ABI and distinguish unavailable operations from failed installs.
