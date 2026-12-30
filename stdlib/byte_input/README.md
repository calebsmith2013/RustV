# Borrowed TLS input

The SDK keeps [the reader](lib.rv) for native clients that borrow input.
[Certificate checks](../certificate_checks/README.md) now use their own DER spans. The
[byte cursor](../../core/bytes/input_cursor.rv) checks the requested
range before advancing. The caller decides how to interpret that range.

Run `python3 tools/contracts.py stdlib.input_cursor stdlib.byte_input --stage 2`
for empty reads, bounds and unconsumed input.
