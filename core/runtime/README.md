# Shared runtime support

[Record values](record_values.rv) preserve the shape and numeric widths
of typed values crossing format boundaries. The SDK also uses helpers
here for tasks, service requests, storage and process I/O. The
[worker protocol](worker_messages.rv) decodes launch arguments and owns the
stream budgets and download metadata for [compiled web apps](../../web/runtime/README.md).

Use [the library recipes](../../mk/library.mk) to see which callers
compile each file. Keep source basenames unique across the
[standard library](../README.md), including helpers used by several targets.
