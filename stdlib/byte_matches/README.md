# Byte searches for JSON and the web parser

[The RustV adapter](lib.rv) borrows byte slices from the optional Serde
host and the web parser. [The search functions](../../core/bytes/matching_bytes.rv)
skip complete blocks and locate the matching byte with a word mask.
The same interface provides reverse search, iteration and counting.

Run `python3 tools/contracts.py stdlib.matching_bytes stdlib.byte_matches --stage 2`
from the project root to check unaligned inputs, empty slices and the last
incomplete block.
