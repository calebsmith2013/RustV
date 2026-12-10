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
* On Linux, `mounts()` returns `result<list<Mount>>` from the current mount
  namespace. Mount records contain id, parent, major, minor, root, target,
  source and filesystem kind. `space(path)` returns `result<Space>`.
  Block counts distinguish free and unprivileged-available space, with
  fragment size in `unit`; inode counts have the same distinction.
  `space_with_timeout(path, milliseconds)` bounds the caller's wait. A
  timed-out kernel query retains its worker slot until the syscall returns.
  Up to eight timed probes can be outstanding.
* The Linux build uses the system C compiler, archiver and libc headers for
  a small statvfs adapter. The host SDK includes the compiled adapter.
  Generated programs link the adapter at build time. Filesystem discovery
  and space queries on other hosts currently return an unsupported error.

### What dysk requires from a language

The studied dysk CLI manifest identifies version 3.8.2. Its runner reads
mounts, handles optional per-volume statistics, narrows the list by path or
filter, sorts it and chooses a writer. The reusable operations above support
that data flow. [Manifest](https://github.com/Canop/dysk/blob/main/cli/Cargo.toml) ·
[Runner](https://github.com/Canop/dysk/blob/main/cli/src/lib.rs)

| Upstream dependency | Capability it motivates | RustV coverage |
| --- | --- | --- |
| lfs-core | Mount discovery, capacity, device identity, fallible remote probes | Linux mount records and bounded capacity probes. Device labels, richer disk metadata and other OS backends remain open. |
| clap, clap-help | Typed arguments, validation, usage and styled help | OS arguments, parsing, terminal detection, diagnostic output and exit status. Declarative CLI schemas remain open. |
| bet | Parse and evaluate caller-supplied boolean filters | Records, lists, recoverable errors and short-circuit operators can support a parser. The expression grammar belongs to the application. |
| file-size | Parse and format quantities with explicit units | Raw counters and integer conversion. Unit-aware formatting remains open. |
| serde, serde_json | Structured data output | JSON string escaping and native JSON parsing used by the GLB runtime. The public JSON module supports typed record encoding and decoding. |
| termimad | Human-readable, terminal-sensitive layout | Terminal detection. Unicode-width table layout and styled help remain open. |

Stable key sorting is exercised independently of column selection. CSV row
encoding handles quotes, separators and line breaks. Upstream also uses
clap_complete, clap_mangen, serde and toml for build-time packaging.
[Sorting](https://github.com/Canop/dysk/blob/main/cli/src/sorting.rs) ·
[Filters](https://github.com/Canop/dysk/blob/main/cli/src/filter.rs) ·
[CSV writer](https://github.com/Canop/dysk/blob/main/cli/src/csv.rs) ·
[Build script](https://github.com/Canop/dysk/blob/main/build.rs)
