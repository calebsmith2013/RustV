# Clock bindings

[time.rv](time.rv) reads wall time from the host and elapsed time from
the clock of the running task. Both readings retain seconds and the
nanosecond remainder. Elapsed time uses a stored starting point.

The [core time sources](../../../core/time/) convert those readings and
format dates. See the [time API](../../../docs/api/time.md) for examples.
Run `python3 tools/contracts.py stdlib.time stdlib.time_zones` to check
round trips and zone offsets.
