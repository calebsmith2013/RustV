# Integer text for native callers

[The adapter](lib.rv) lends callers a slice of a stack buffer. The
[decimal conversion](../../core/json/integer_digits.rv) supports signed
and unsigned integers up to 128 bits, including the smallest negative value.

Run `python3 tools/contracts.py stdlib.integer_digits stdlib.integer_text --stage 2`
to check decimal boundaries and buffer reuse.
