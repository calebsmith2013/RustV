# Compiler contracts

These suites exercise [individual compiler passes](../../../compiler/README.md).
Start with [argument bounds](bounds.rv), [callback analysis](callbacks.rv)
or [catalog handling](catalog.rv). Test both accepted and rejected forms
and compare the recorded diagnostic with the relevant input location.

The [native builder tests](native_builder.rv) run the RustV source
translator in [tools/native](../../../tools/native/README.md) on strings.
They distinguish keywords from raw and longer names, check byte spans
and compare the emitted bytes. Include both unchanged declaration order
and moved names. A moved name can change adjacent comment boundaries.

Run `python3 tools/contracts.py compiler --stage 2` after building stage 2.
Use [the coverage guide](../../../docs/contract-tests.md) for decisions
reached only by fixed examples.

[Task reports](task_report.rv) check the text of each process, parent and
wait line. [Runtime site tests](../../stages/runtime_sites.py) also compare
the command output with a fixed snapshot and check the original JSON bytes.
