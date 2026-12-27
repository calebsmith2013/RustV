# Return usage diagnostics

[The native RustV adapter](adapter.rv) provides the read-only CLI diagnostic record used by the [usage matcher](../../../core/docopt/README.md). Native commands and Playground programs load the same adapter. Its host function returns the requested message, exit status and choice of output stream without printing or exiting the process.

Start with [a usage pattern](../../../docs/api/docopt.md). The [contract tests](../../../tests/contracts/stdlib/docopt.rv) exercise the pattern parser and lookup functions.
