# Exact decimal amounts

Import `use std decimal as d;` to parse, compare, total, multiply, divide
and allocate amounts. Preserve the original scale or choose a rounding
rule. A signed value has at most 38 coefficient digits and 38 fractional
places. Currency, display separators and units belong to the application.

- [API guide and rounding table](../../docs/api/decimal.md)
- [CSV invoice and payment split](../../examples/invoice.rv)
- [Representation, arithmetic and rounding](decimal.rv)
- [Contract tests](../../tests/contracts/stdlib/decimal.rv)

Run `build/rustv1 run examples/invoice.rv` or
`python3 tools/contracts.py stdlib.decimal --stage 2` from a built checkout.

For floating-point input and output, see [text conversion](../text/README.md).
