# Windows performance samples

[Counter sampling](counters.rv) shares the interval across all selected groups.
Each field retains its own validity. A timed-out native worker occupies its
slot until the provider returns.
[Provider tests](../../../../tests/programs/packages/windows_metrics_sample_tests.rv)
cover invalid readings, missing groups and stalled calls.
See [performance counters](../README.md) for the public interface.
