# Compatibility consumers

[public_api.rv](public_api.rv) checks the interface available to Rust
callers, [cli.rv](cli.rv) exercises the command line and [exports.rv](exports.rv)
checks exported data. The [client build](../README.md) translates these
to three external Rust test binaries named `public_api`, `cli` and `exports`.
Run the same tests against the exported package to check it in isolation.
