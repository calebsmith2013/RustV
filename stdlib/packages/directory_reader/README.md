# directory_reader

Visit a directory in batches. Import with `use sdk directory_reader;`.

[API guide](../../../docs/api/directory_reader.md) · [module index](../../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Inspect the first few files | `directory_reader.open`, `directory_reader.next`, `directory_reader.read_regular` |
| List names in an optional directory | `directory_reader.open_if_present`, `directory_reader.next_paths` |

Check [Cargo.toml](Cargo.toml) for the package boundary and [lib.rv](lib.rv) for the implementation. See the [SDK package index](../README.md) for the other bundled packages.

The [native checks](../../../tests/programs/packages/directory_reader_tests.rv)
exercise this adapter. Run `python3 tools/contracts.py stdlib.sdk_records --stage 2`
for [end-to-end package checks](../../../tests/contracts/stdlib/sdk_records.rv).

Check the package examples from the repository root with `python3 tests/sdk/docs_api.py --check` after building the native SDK.

The [RustV batch reader](../../../core/fs/directory_batch.rv) counts failed
observations and bounds the file-size probe. It shares [Unix open flags](../../../core/fs/unix_open.rv)
with the host counters. On Unix, sampling an unsupported target returns an
error before opening a file. Test it with
`python3 tools/contracts.py stdlib.directory_batch --stage 2`.
