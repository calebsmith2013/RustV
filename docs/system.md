# System utilities

Build the independent disk-budget example with `make compiler` and
`build/rustv1 build examples/space_budget.rv -o build/space_budget`. Run
`build/space_budget . 1000` to compare a directory's available blocks
with a threshold. The example reports path, status, available blocks and
bytes per block as CSV. Its exit status distinguishes successful reporting,
query errors and usage errors.

* `result<T>` carries a value or a text error. Construct either arm with
  `ok(value)` or `err(message)`. A statement such as
  `match query() { ok(v) { ... } err(e) { ... } }` handles both outcomes.
  Inside a result-returning function, postfix `?` propagates an error.
* `sorted_by(rows, key_function)` returns a stable sorted list. The function
  is called once per element, in input order, and may suspend.
* `args()` returns native paths, preserving non-Unicode OS arguments.
  `path(text)` converts text into a path. `path_text(path)` is fallible.
  `parse_int`, `text_split`, `text_join`, `csv_row`, `json_string`,
  `stdout_terminal` and `stderr` support command-line input and output.
  A unit main exits successfully. An integer main returns status 0–255,
  with an out-of-range value mapped to failure.
* [Directory batches](api/directory_reader.md) visit entries in filesystem
  order and read regular files up to a byte limit.
* [File metadata](api/file_metadata.md) reports the type, size, modification
  time and age of a supplied path without following a final symbolic link.
* [Linux clock synchronization](api/clock_metrics.md) reports the kernel
  state and flags without changing the system time.
* [Local volumes](api/volume_metrics.md) provides native roots for separate
  capacity probes on Linux, macOS and Windows. The result says whether it
  excluded any entries. A native path need not be representable as text.
* [Linux resource pressure](api/pressure_metrics.md) reads selected
  system stall counters and the calling process's group limits. Keep
  these sources separate when interpreting capacity.
* [Windows performance counters](api/windows_metrics.md) sample selected
  CPU, memory and disk readings in a single local query. Each reading
  can be absent.
* On Linux, `mounts()` returns `result<list<Mount>>` from the current mount
  namespace. Mount records contain id, parent, major, minor, root, target,
  source and filesystem kind.
* On Linux, macOS and Windows, `space(path)` queries the volume of an existing
  file or directory. Multiply `available` by `unit` for bytes the caller may
  use. `space_with_timeout(path, milliseconds)` bounds the caller's wait and
  allows up to eight outstanding probes. A timed-out OS query holds its slot
  until it returns.
* Linux and macOS use the native `statvfs` block and inode counters. `unit`
  is the fragment size. `free` and `available` distinguish volume-wide and
  caller-available blocks. The SDK includes the compiled C adapter.
* Windows uses the wide-character `GetDiskFreeSpaceExW` API with a one-byte
  unit. `blocks` is the caller's total quota, `free` is volume-wide free space
  and `available` accounts for the caller's quota. The three inode counters
  are zero on Windows. [Microsoft file API](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getdiskfreespaceexw)

## Interpret a space report

The [disk-budget example](../examples/space_budget.rv) compares
`info.available` with a threshold in **blocks**. The last CSV field gives
the size of one block in bytes. With a size of 4,096, a threshold of 1,000
asks whether the caller can allocate at least 4,096,000 bytes.

The program reports `below minimum` as a successful measurement. A script
can use the exit status to decide whether it obtained a measurement at all.

| Exit status | Meaning |
| --- | --- |
| `0` | Read the CSV status field to see whether the directory has enough space. |
| `1` | Read the error on standard error. The number, path or filesystem query failed. |
| `2` | Supply both a directory and a minimum block count. |

For multiple directories, keep paths in their native form until you
[format the output](api/fs.md). Use [typed command-line arguments](cli.md)
to validate the threshold once before starting any queries.
