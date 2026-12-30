# Borrowed TLS input

[The reader](lib.rv) borrows the input to a certificate parser. The
[byte cursor](../../core/bytes/input_cursor.rv) checks the requested
range before advancing. The caller decides how to interpret that range.

Run `python3 tools/contracts.py stdlib.input_cursor stdlib.byte_input --stage 2`
for empty reads, bounds and unconsumed input.
