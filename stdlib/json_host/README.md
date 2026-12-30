# JSON for native Serde callers

The [entry point](lib.rv) connects the [RustV JSON scanner](../../core/json/json_scan.rv)
to Serde visitors and the [record writer](../modules/json/output.rv).
The default record profile works without this package.

- [Slice and stream reads](json_host_de.rv) borrow unescaped text from the caller.
  The reader interface returns owned data because its pages expire.
- [Raw values](json_host_raw.rv) retain the spelling of one validated JSON value.
- [Values](json_host_value.rv), [numbers](json_host_number.rv) and
  [indexing](json_host_index.rv) support native clients that exchange trees.
- [Error categories](json_host_error.rv) distinguish syntax, data, I/O and incomplete input.

Run `make check-serde-sdk` from the project root to compare the installed
host with the separately locked [reference](../../tests/library/json_compat.py).
See the [SDK guide](../../docs/toolchain.md) for compatibility limits.
