# Bundled package programs

Programs that import SDK packages to inspect directories, files and system metrics or to compress data.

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
- [Temporary storage](temp_space_tests.rv) checks cleanup and replacement paths.
- [ZIP](zip_writer_tests.rv) checks archive layout and member validation.

Run `make check-standard` from the repository root. See also the
[public function trials](../../../docs/contract-tests.md#measure-bundled-sdk-packages).

[Program index](../README.md) · [Test drivers](../../README.md)
