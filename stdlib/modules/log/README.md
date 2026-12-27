# Task-aware logging

[log.rv](log.rv) asks the runtime for the current trace task identifier and
passes it to the [core logger](../../../core/log/). The identifier is optional.
An application can log before a task has started.

See the [log API](../../../docs/api/log.md) for output and formatting controls.
Run `python3 tools/contracts.py stdlib.log` to check the public calls.
