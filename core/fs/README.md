# fs

Work with paths and files. Import with `use std fs;`.

[API guide](../../docs/api/fs.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Print a native path | `fs.display` |
| Join names and display paths | `fs.join`, `fs.join_path`, `fs.empty` |
| Locate an application asset | `fs.application_dir` |
| Split a filename | `fs.parent`, `fs.file_name`, `fs.file_stem` |
| Derive related names | `fs.append_os`, `fs.sibling`, `fs.with_file_name` |
| Distinguish entries from their targets | `fs.entry_exists`, `fs.link_kind`, `fs.exists` |
| List a directory | `fs.entries`, `fs.child_directories`, `fs.directory` |
| Walk a project tree | `fs.walk_regular`, `fs.scoped_file_info`, `fs.read_scoped_regular` |
| Compare whole-file reads | `fs.read_bounded`, `fs.read_regular_bounded`, `fs.digest` |
| Create a file only once | `fs.create_dirs`, `fs.checked_join`, `fs.create_text` |
| Choose replacement permissions | `fs.replace_text`, `fs.replace_text_with_mode`, `fs.replace_text_preserving_mode` |
| Detect changes before publishing | `fs.lock_dir`, `fs.file_stamp`, `fs.read_stamped` |
| Remove only files created by the example | `fs.lock`, `fs.remove_file`, `fs.remove_stamped` |
| Stream a file in the background | `fs.lines`, `fs.chunks` |
| Watch for edits | `fs.watcher`, `fs.watch_paths`, `fs.watch_change` |
| Inspect a large binary file | `fs.read_range_stamped`, `fs.find_stamped`, `fs.sha256_stamped` |
| Load a small UTF-8 file | `fs.read_text_bounded` |
| Own a temporary directory | `fs.temporary`, `fs.temporary_in`, `fs.keep_dir` |
| Publish a complete directory | `fs.publish_dir`, `fs.build_dir` |
| Copy files and trees | `fs.copy_file`, `fs.copy_tree` |
| Edit a text file transactionally | `fs.update_text` |
| Read bytes with a structured error | `fs.read_bounded_detailed` |

## Source files

[`directory_batch.rv`](directory_batch.rv) checks batch sizes and regular file
reads for the [directory reader](../../stdlib/packages/directory_reader/).
It shares link classification and whole-second ages with the metadata package
through [entry_times.rv](entry_times.rv).

[`fs.rv`](fs.rv) [`file_identity.rv`](file_identity.rv) [`fs_lexical.rv`](fs_lexical.rv) [`fs_paths.rv`](fs_paths.rv) [`fs_read.rv`](fs_read.rv) [View all sources](.)

[Unix staging](temporary_unix.rv) selects flags for identity checks,
anonymous files and exclusive publication. [Shared open flags](unix_open.rv)
also serve directory and system samples.

## Tests

[`stdlib.fs`](../../tests/contracts/stdlib/fs.rv) · [`stdlib.fs_bounds`](../../tests/contracts/stdlib/fs_bounds.rv) · [`stdlib.filesystem`](../../tests/contracts/stdlib/filesystem.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.fs stdlib.fs_bounds stdlib.filesystem --stage 2
python3 tools/contracts.py stdlib.directory_batch --stage 2
```
