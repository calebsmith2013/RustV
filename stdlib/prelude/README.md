# Application prelude

[prelude.rv](prelude.rv) exports the runtime's task types and wraps common
asynchronous calls. The compiler selects [serial.rv](serial.rv) for a single
standalone application future and [parallel.rv](parallel.rv) for a parent
with worker tasks. The [executor](../runtime/) drives the selected entry
point. Hosted applications can use the shared runtime directly.

With the contract feature enabled, the prelude connects
[runtime_probes.rv](../../tests/contracts/runtime_probes.rv) to the test
runner. Trial markers bypass the blocking pool so they do not change the
worker behavior under test. See the [test guide](../../docs/contract-tests.md)
for the meaning of a first call, trial hit and uncovered line.
