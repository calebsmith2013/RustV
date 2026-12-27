# Structured errors

The [error API](../../../docs/api/error.md) attaches context, source
locations and causes to failed operations. [error.rv](error.rv) connects
the [core error operations](../../../core/error/) to the host.

- [error_host.rv](error_host.rv) shares immutable error details and retains the original system cause. The synchronous compiler also uses its [bootstrap projection](../../../bootstrap/values/).
- [error_io.rv](error_io.rv) translates native I/O failures and preserves an operating system error code when one is available. Web builds use a unit value for the native cause.

Run `make check-value-seeds` after changing the shared storage representation.
