# URL adapter

[adapter.rv](adapter.rv) connects the [URL parser](../../../core/url/README.md)
to the same Unicode normalization tables in standalone, hosted and WebAssembly
programs. It also exposes address, network and path segment conversions.

Use [the URL guide](../../../docs/api/url.md) for application examples.
Run `make check-standalone-sdk` to resolve an internationalized domain in a
relocated installation and `python3 tools/contracts.py stdlib.url --stage 2`
to exercise the full API.
