# Assertions and test fixtures

[adapter.rv](adapter.rv) connects [std test](../../../docs/api/test.md) to
the full and standalone SDKs. It reports scalar assertion failures, reads
fixtures on an I/O worker and records named events, time advances and the
selected branch of a channel operation. Keep payloads out of trace rows.

The [core test library](../../../core/test/README.md) defines assertion,
fixture and trace rules. The [task runtime](../task/README.md) owns the
clock. Run `make check-standalone-sdk` and
`python3 tests/stages/task_deadlines.py build/standalone-sdk/rustv`
from the repository root to check event ordering and replay failures.
