# Unicode identifiers

[The RustV lookup](../../core/unicode/identifier_ranges.rv) reads
[XID_Start and XID_Continue](https://unicode.org/reports/tr31/) for
the SDK's native token readers. [The bridge](lib.rv) accepts a Rust
character. The Unicode 18 data comes from [the table generator](../../tools/unicode_tables.py)
under [the Unicode license](../../core/unicode/LICENSE.unicode.txt).

After building the Serde SDK, run `python3 tests/library/identifier_properties.py`
for an exhaustive comparison with the bootstrap importer's dependency.
Run `python3 tools/contracts.py stdlib.identifier_ranges stdlib.identifier --stage 2`
to test bounds, packing and the linked interface.
