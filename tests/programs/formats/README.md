# Structured data

Archive, packet, encryption and delimited-record fixtures.

- [Snapshot comparisons](json_snapshots.rv) check [wire records](record_wire_host.rv) and [replays](replay_json.rv) against a [version 1 schema](replay_reference.rv). Run `make check-serde-sdk`.
- [Compiler receipt digests](digest_driver.rv) check cloned state and streamed writes. Run `make check-bootstrap-fixtures`.
- [`archive_writer.rv`](archive_writer.rv)
- [`binary_packets.rv`](binary_packets.rv)
- [`byte_comparison.rv`](byte_comparison.rv) checks equal buffers and full HMAC tags on the native and web targets.
- [`compression.rv`](compression.rv) exchanges gzip members with [zlib](../../library/compression.py) and checks block bounds.
- [`compression_buffers.rv`](compression_buffers.rv) checks gzip, raw Snappy and Zstandard with native and browser runtimes.
- [`crypto.rv`](crypto.rv)
- [`csv_records.rv`](csv_records.rv)
- [`snappy.rv`](snappy.rv) checks raw block limits and overlapping copies.
- [`zstandard.rv`](zstandard.rv) checks streaming, page bounds and partial errors. Run both with `make check-codecs`.

[Program index](../README.md) · [Test drivers](../../README.md)
