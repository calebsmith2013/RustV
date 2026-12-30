# TLS byte comparison

[The adapter](lib.rv) handles public lengths and empty slices. For
nonempty slices of equal length, it calls the comparison routine in the
linked provider.

Run `python3 tools/contracts.py stdlib.tls_compare stdlib.net_tls --stage 2`
to check the adapter and TLS calls.
