# Bundled package programs

Programs that import SDK packages to inspect directories, files and system metrics or to compress data.

- [Standalone SDK](standalone.rv) checks seven packages together. Run `build/standalone-sdk/rustv run tests/programs/packages/standalone.rv` after `make standalone-sdk`. It uses a temporary directory and a single loopback request.
- [`clock_metrics.rv`](clock_metrics.rv) and the [Linux clock layout check](clock_layout.c)
- [`directory_reader.rv`](directory_reader.rv)
- [`file_metadata.rv`](file_metadata.rv)
- [`pressure_metrics.rv`](pressure_metrics.rv) and the [Linux filesystem layout check](pressure_linux.c)
- [`host_metrics.rv`](host_metrics.rv) with [Linux flag](host_linux.c), [macOS layout](host_layout.c) and [Windows layout](host_windows.c) checks
- [`windows_metrics.rv`](windows_metrics.rv) and the [Windows performance counter layout check](performance_layout.c)
- [`temp_space.rv`](temp_space.rv) and the [Windows](temporary_layout.c) and [Unix](temporary_unix.c) staging checks
- [`volume_metrics.rv`](volume_metrics.rv) and the [macOS mount layout check](mount_layout.c)
- [`gzip.rv`](gzip.rv)

## Native package checks

These RustV modules run inside their packages so they can inspect private state.

- [Directory traversal](directory_tree_tests.rv) checks batches and cursor state.
- [Gzip](gzip_tests.rv) checks member handling and decode limits.
- [Directory cursors](directory_reader_tests.rv) and [file dates](file_metadata_tests.rv) cover file samples, shared cursor state and clocks.
- [Loopback](local_http_tests.rv) checks request limits, handler lifetimes and shutdown.
- [SQLite upgrades](sqlite_migrations.rv) check deferred constraints, transaction budgets and denied schema statements.
- [SQLite cells](sqlite_tests.rv) and [SQLite transactions](sqlite_store_tests.rv) check statement shape, scalar values, byte budgets and counts.
- [Clock state](clock_metrics_tests.rv) compares state values, leap seconds and missing readings.
- [Host counters](host_metrics_tests.rv) include [Linux records](host_metrics_linux_tests.rv) and [short UTF-8 reads](sample_text_tests.rv).
- [Pressure](pressure_metrics_tests.rv) uses [directory handles](pressure_metrics_linux_tests.rv) and [a simulated cgroup hierarchy](pressure_metrics_scope_tests.rv).
- [Volume roots](volume_metrics_tests.rv) include [Linux mount filtering](volume_metrics_linux_tests.rv), [Darwin records](volume_metrics_macos_tests.rv) and [Windows drive types](volume_metrics_windows_tests.rv).
- [Performance groups](windows_metrics_tests.rv) share a [sampling interval](windows_metrics_sample_tests.rv).
- [Temporary storage](temp_space_tests.rv) checks cleanup and replacement paths.
- [ZIP](zip_writer_tests.rv) checks archive layout and member validation.

Run `make check-standard` from the repository root. See also the
[public function trials](../../../docs/contract-tests.md#measure-bundled-sdk-packages).

[Program index](../README.md) · [Test drivers](../../README.md)
