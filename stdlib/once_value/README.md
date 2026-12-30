# One-time initialization

[The host adapter](lib.rv) supports the initialization calls used by the
TLS provider and browser bindings. The shared cell and local lazy value
have different ownership and synchronization requirements.

Run `python3 tools/contracts.py stdlib.once_value --stage 2` to check
initialization and reuse.
