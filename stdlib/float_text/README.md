# Floating-point text for the optional JSON host

[The buffer adapter](lib.rv) forwards 32-bit and 64-bit values to
[the shared formatter](../../core/csv/csv_float.rv). CSV and JSON both use
[the shortest-decimal conversion](../../core/text/decimal_shortest.rv).
The JSON adapter keeps a plus sign on positive exponents.

Run `python3 tools/contracts.py stdlib.float_text stdlib.state_files --stage 2`
from the project root for round trips, signed zero and notation boundaries.
