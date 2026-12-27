# Encoding adapters

Use [encoding](../../../docs/api/encoding.md) to move between text, bytes
and protocol encodings. [encoding_values.rv](encoding_values.rv) connects
UTF-8, base64, hexadecimal, integer and UTF-16 conversions to the
[portable routines](../../../core/encoding/). The standalone library
uses this smaller surface directly.

[encoding.rv](encoding.rv) adds the full SDK's digest and authenticated
message functions. Both profiles use the [streaming digest adapters](../hash/).
Run `make check-standalone-sdk` to check the smaller import surface and
`python3 tools/contracts.py stdlib.encoding` for the complete API.
