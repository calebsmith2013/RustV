# Selectable SDK packages

A project can import a bundled package with `use sdk`. Each package
folder contains its manifest and a guide to its API. The
[package index](../../tools/sdk_packages.py) drives SDK assembly and
documentation.

- [SQLite](sqlite/README.md), [SQLite storage](sqlite_store/README.md) and [Gitbox storage](gitbox_storage/README.md).
- [Directory batches](directory_reader/README.md), [directory trees](directory_tree/README.md), [file metadata](file_metadata/README.md) and [temporary storage](temp_space/README.md).
- [Gzip](gzip/README.md), [ZIP](zip_writer/README.md) and [local HTTP](local_http/README.md).
- [Host](host_metrics/README.md), [clock](clock_metrics/README.md), [pressure](pressure_metrics/README.md), [volume](volume_metrics/README.md) and [Windows metrics](windows_metrics/README.md).

The [standalone SDK](../../docs/toolchain.md#use-packages-in-a-standalone-command) includes fourteen packages for files, archives, metrics, local HTTP and [SQLite](../sqlite_driver/README.md). Use the full SDK for Gitbox storage.

Fourteen packages use a RustV entry point named `lib.rv`.
[Gitbox storage](gitbox_storage/README.md) uses its own project sources.
The build uses [one bootstrap file](../../bootstrap/native_package.rs)
to load each generated entry point. Follow the [Test Lab guide](../../docs/contract-tests.md#measure-bundled-sdk-packages)
to check public functions and their runtime coverage.

See [package test programs](../../tests/programs/packages/README.md)
and the [API index](../../docs/api/README.md) for runnable examples and
the distinction between SDK packages and standard imports.
