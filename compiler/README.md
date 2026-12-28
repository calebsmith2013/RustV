# Compiler passes written in RustV

Follow a program through [tokenization](scanner.rv), [syntax](syntax.rv),
[type inference](inference.rv), [deferred reads](deferred_reads.rv),
[type diagnostics](type_diagnostics.rv) and [instruction selection](instructions.rv).
[Calls](calls.rv), [callbacks](callbacks.rv), [cleanup](cleanup.rv) and
[ABI handling](abi.rv) have dedicated passes. The [bootstrap driver](../bootstrap/README.md)
builds and invokes these passes. [Embedded imports](embedded.rv) select the
transitive standard modules needed by each synchronous program.

Run `make check-language` for language behavior. For a specific pass,
find a [compiler contract](../tests/contracts/compiler/README.md) and run
it through [Test Lab](../tools/test_lab/README.md). Use
`make check-bootstrap` to check agreement between stages. See the
[architecture notes](../PROJECT-CONTEXT/architecture.md) for dependencies.

[Build reuse](build_reuse.rv) checks executable identity, build records
and tool overrides for the bundled Linux compiler.

[Native entry points](entrypoints.rv) select the scheduler, imported
interfaces, SDK location helper and application wrapper. The [native host option](../docs/native-projects.md#build-a-native-rustv-program)
links a native entry point to the standard SDK. [Program checks](../tests/contracts/compiler/entrypoints.rv)
exercise partial modules, serial and parallel applications, hosts and engine builds.
[Target checks](targets.rv) combine the installed command module list with
[operations that need extra providers](../bootstrap/standalone.api).

[Source locations](source_sites.rv) maps token offsets to lines and columns
for errors, runtime frames and test failures. A callback captures its
reference site. [The contracts](../tests/contracts/compiler/source_sites.rv)
check ordering, path quoting and synchronous and asynchronous frames.

[Call values](call_values.rv) emits typed option, result and record constructors
and preserves argument order for sorting by stored or inline callbacks.
[Compiler checks](../tests/contracts/compiler/call_values.rv) exercise both
synchronous and asynchronous output.

[Invocations](invocations.rv) plans and emits calls, numeric widenings and
loop views. [Dispatch checks](../tests/contracts/compiler/dispatch.rv)
cover callback forwarding, default arguments and nested call locations.

[Read-only calls](reads.rv) takes list lengths and tests option and result
fields in place. [Borrow checks](../tests/contracts/compiler/borrowed.rv)
cover local vectors, shared lists and arguments with side effects.

[Subscripts](subscripts.rv) chooses between owned and borrowed list reads,
emits text and collection slices and copies projected fields when required.
[Subscript checks](../tests/contracts/compiler/subscripts.rv) cover incomplete
input, offset effects, local lists and inclusive bounds.

[Assignments](assignments.rv) evaluates indices and right-hand sides before
borrowing destinations. [Assignment checks](../tests/contracts/compiler/assignments.rv)
cover nested targets, checked operations, guards and source locations.

[Collection updates](mutations.rv) preserves argument order and text aliases.
[Mutation checks](../tests/contracts/compiler/mutations.rv) exercise every
built-in update and guard the conditional counter optimization.

[Task reports](task_report.rv) format the process summary, parent chains,
source locations and waits shown by `rustv tasks`. The driver reads one
bounded snapshot and handles the `--json` pass-through.
