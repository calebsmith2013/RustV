# Filesystem and volume calls

These [native RustV](../../docs/native-projects.md) adapters supply the
operations shared by the compiler, the standard library and the Linux
pressure reader. Applications normally use the [system module](../../docs/api/system.md)
and the [filesystem module](../../docs/api/fs.md).

| Source | What it handles |
| --- | --- |
| [System interface](sys.rv) | Target selection and available, total and free bytes for the Windows volume containing a path |
| [Exclusive publication](publish.rv) | Install a staged file without replacing another publisher's destination |
| [Unix capacity](space.rv) | Block size, fragment size and six raw counters from `statvfs` |
| [Relative opens](open.rv) | A new file handle relative to a live directory descriptor, preserving native name bytes |
| [Linux filesystems](linux.rv) | The filesystem type of an open descriptor, with the target’s field width |
| [Linux attributes](attributes.rv) | Reading and replacing an extended attribute on an open file |

The [Unix open policy](../../core/fs/unix_open.rv) supplies the flags used
by scoped callers. A relative open alone does not restrict the caller to
a directory. The [mount policy](../../core/system/mount_table.rv) normalizes
capacity units. Keep those decisions separate from the native calls.

Run `make check-system` for the host checks and
`python3 tools/contracts.py stdlib.system_handles --stage 2 --cases 256`
for reproducible byte and error cases. The [contract guide](../../docs/contract-tests.md#check-filesystem-adapters)
explains which platform results are simulated.
