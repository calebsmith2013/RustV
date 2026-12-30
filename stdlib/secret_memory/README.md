# Secret byte storage

[The adapter](lib.rv) implements the wipe operations used by the TLS
libraries and the wrapper for owned secrets. Keep spare capacity separate
from initialized bytes when changing the vector implementation.

Run `python3 tools/contracts.py stdlib.secret_memory stdlib.pki_types --stage 2`
to exercise the byte operations and key containers.
